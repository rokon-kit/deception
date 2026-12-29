//! Checks that what Decepticon would really do matches what was approved.
//!
//! This exists because the MCP call is not authoritative. In 2.2.2,
//! `decepticon_start_engagement` writes an RoE to a directory the runtime does
//! not read, while the runtime enforces the RoE of the workspace the launcher
//! bound. Both have to agree with the approved scopes before anything runs.

use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use super::Service;
use crate::db::audit::{self, Action, Event};
use crate::db::{engagements, scopes};
use crate::error::{AppError, AppResult};
use crate::model::{Engagement, ModelProfile, Scope};
use crate::scope::{RoeSnapshot, Target};
use crate::stack::StackSnapshot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Check {
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Preflight {
    pub ready: bool,
    pub checks: Vec<Check>,
    /// Engagement the stack is bound to.
    pub decepticon_engagement: Option<String>,
    pub active_profile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ConnectionStatus {
    pub connected: bool,
    pub message: String,
    /// Engagement the stack is bound to.
    pub engagement: Option<String>,
    pub model_profile: Option<String>,
}

/// Proof that every check passed. Only [`Service::evaluate`] can make one.
pub(super) struct Cleared {
    pub engagement: String,
    pub roe: RoeSnapshot,
}

#[derive(Default)]
struct Checks(Vec<Check>);

impl Checks {
    /// Records the outcome and hands the value on when it passed.
    fn add<T>(&mut self, label: &str, outcome: Result<(T, String), String>) -> Option<T> {
        let (value, passed, detail) = match outcome {
            Ok((value, detail)) => (Some(value), true, detail),
            Err(detail) => (None, false, detail),
        };
        self.0.push(Check { label: label.into(), passed, detail });
        value
    }
}

impl Service {
    pub async fn connection_status(&self) -> ConnectionStatus {
        let (contract, snapshot) = tokio::join!(self.api.check_contract(), self.stack.snapshot());
        let snapshot = snapshot.unwrap_or_default();
        ConnectionStatus {
            connected: contract.is_ok(),
            message: contract.err().map_or_else(|| "Connected".into(), |error| error.to_string()),
            engagement: snapshot.engagement,
            model_profile: snapshot.model_profile,
        }
    }

    /// What the New Engagement screen shows.
    pub async fn preflight(&self, scope_id: &str, profile: ModelProfile) -> AppResult<Preflight> {
        let scope = scopes::get(&mut *self.db.pool().acquire().await?, scope_id).await?;
        Ok(self.evaluate(&scope, profile, None).await?.0)
    }

    /// Runs every check for a new engagement and refuses, on record, if one fails.
    pub(super) async fn gate(
        &self,
        scope: &Scope,
        profile: ModelProfile,
        existing: Option<&Engagement>,
    ) -> AppResult<Cleared> {
        let (report, cleared) = self.evaluate(scope, profile, existing).await?;
        if let Some(cleared) = cleared {
            return Ok(cleared);
        }
        let reasons: Vec<_> = report.checks.iter().filter(|c| !c.passed).map(|c| c.detail.as_str()).collect();
        let reasons = reasons.join(" ");
        audit::record(
            &self.db,
            &self.operator,
            Event {
                action: Action::Blocked,
                engagement_id: existing.map(|e| e.id.as_str()),
                scope_id: Some(&scope.id),
                summary: format!("Refused to run against {}", scope.target),
                detail: json!({ "reasons": reasons }),
            },
        )
        .await?;
        Err(AppError::Blocked(reasons))
    }

    /// The same gate for an engagement that already exists.
    pub(super) async fn gate_existing(&self, engagement: &Engagement) -> AppResult<Cleared> {
        let scope = scopes::get(&mut *self.db.pool().acquire().await?, &engagement.scope_id).await?;
        self.gate(&scope, engagement.model_profile, Some(engagement)).await
    }

    async fn evaluate(
        &self,
        scope: &Scope,
        profile: ModelProfile,
        existing: Option<&Engagement>,
    ) -> AppResult<(Preflight, Option<Cleared>)> {
        let mut checks = Checks::default();

        let scope_ok = checks.add("Scope is approved", check_scope(scope, existing));

        let open = engagements::open_one(&self.db).await?;
        let free = checks.add("No other engagement is open", match open {
            Some(open) if Some(&open.id) != existing.map(|e| &e.id) => Err(format!(
                "An engagement on \"{}\" is still open. Finish or stop it first: the stack holds one plan at a time.",
                open.scope_name,
            )),
            _ => Ok(((), "The stack is free.".into())),
        });

        let connected = checks.add(
            "Decepticon answers over MCP",
            match self.api.check_contract().await {
                Ok(()) => Ok(((), "All required tools are available.".into())),
                Err(error) => Err(format!("{error}.")),
            },
        );

        let snapshot = checks.add(
            "Stack configuration is readable",
            match self.stack.snapshot().await {
                Ok(snapshot) => Ok((snapshot, "Read from the running container.".into())),
                Err(error) => Err(format!("{error}.")),
            },
        );
        let snapshot = snapshot.unwrap_or_default();

        let bound = checks.add("Stack is bound to an engagement", check_binding(&snapshot, existing));
        let approved = scopes::active_targets(&self.db).await?;
        let roe = checks.add("Enforced scope matches the approved scope", check_roe(&snapshot, scope, &approved));
        let profile_ok = checks.add("Model profile is active", check_profile(&snapshot, profile));

        let cleared = match (scope_ok, free, connected, bound, roe, profile_ok) {
            (Some(()), Some(()), Some(()), Some(engagement), Some(roe), Some(())) => Some(Cleared { engagement, roe }),
            _ => None,
        };
        let report = Preflight {
            ready: cleared.is_some(),
            checks: checks.0,
            decepticon_engagement: snapshot.engagement,
            active_profile: snapshot.model_profile,
        };
        Ok((report, cleared))
    }
}

type Outcome<T> = Result<(T, String), String>;

fn check_scope(scope: &Scope, existing: Option<&Engagement>) -> Outcome<()> {
    if !scope.active {
        return Err(format!("The scope \"{}\" is deactivated.", scope.name));
    }
    let edited = existing.is_some_and(|e| e.target != scope.target || e.authorization_ref != scope.authorization_ref);
    if edited {
        return Err(format!(
            "The scope \"{}\" was edited after this engagement was created. Start a new engagement.",
            scope.name,
        ));
    }
    Ok(((), format!("{} under \"{}\".", scope.target, scope.authorization_ref)))
}

fn check_binding(snapshot: &StackSnapshot, existing: Option<&Engagement>) -> Outcome<String> {
    let Some(bound) = snapshot.engagement.clone() else {
        return Err("The stack is not bound to an engagement. Run `decepticon start` and create or pick one.".into());
    };
    match existing {
        Some(engagement) if engagement.decepticon_name != bound => Err(format!(
            "The stack has switched from \"{}\" to \"{bound}\". Switch it back with `decepticon serve --engagement {}`.",
            engagement.decepticon_name, engagement.decepticon_name,
        )),
        _ => Ok((bound.clone(), format!("Bound to \"{bound}\"."))),
    }
}

fn check_roe(snapshot: &StackSnapshot, scope: &Scope, approved: &[Target]) -> Outcome<RoeSnapshot> {
    let raw =
        snapshot.roe.as_deref().ok_or("The stack has no plan/roe.json, so nothing says what Decepticon may touch.")?;
    let roe = RoeSnapshot::parse(raw).map_err(|e| e.to_string())?;
    let target = Target::parse(&scope.target).map_err(|e| e.to_string())?;
    let listed = roe.in_scope.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    if !roe.permits(&target) {
        return Err(format!(
            "The stack's rules of engagement allow {listed}, not {target}. Create a Decepticon engagement for {target} with `decepticon start`.",
        ));
    }
    let unapproved = roe.unapproved(approved);
    if !unapproved.is_empty() {
        let names = unapproved.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        return Err(format!(
            "The stack's rules of engagement also allow {names}, which is not an active approved scope.",
        ));
    }
    if !roe.is_open_at(Utc::now()) {
        return Err("The authorized time window in the rules of engagement is not open now.".into());
    }
    Ok((roe, format!("Decepticon enforces: {listed}.")))
}

/// The profile is fixed when the stack starts; MCP cannot change it.
fn check_profile(snapshot: &StackSnapshot, wanted: ModelProfile) -> Outcome<()> {
    let wanted = wanted.as_str();
    match snapshot.model_profile.as_deref() {
        Some(active) if active.eq_ignore_ascii_case(wanted) => Ok(((), format!("The stack runs \"{active}\"."))),
        Some(active) => Err(format!(
            "The stack runs the \"{active}\" profile. Pick it here, or set DECEPTICON_MODEL_PROFILE={wanted} in Decepticon's .env and restart the stack.",
        )),
        None => Err("The stack does not report its model profile.".into()),
    }
}
