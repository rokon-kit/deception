//! The engagement lifecycle.
//!
//! ```text
//! planning -> plan_ready -> (operator approves) -> executing <-> paused
//!    ^  \-> plan_input        \-> rejected             \-> completed | failed | stopped
//!    \------- operator replies or asks for changes
//! ```
//!
//! [`Service::approve_and_execute`] is the only path from a plan to execution.

mod activity;
mod instructions;
mod monitor;
mod plan;
mod preflight;
mod progress;

#[cfg(test)]
mod tests;

pub use activity::Activity;
pub use monitor::run as monitor;
pub use preflight::{ConnectionStatus, Preflight};

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;
use serde_json::json;
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::db::audit::{self, Action, Event};
use crate::db::{Db, engagements, scopes};
use crate::error::{AppError, AppResult};
use crate::findings::GraphSource;
use crate::mcp::{DecepticonApi, ORCHESTRATOR, PLANNER, StartRequest, StartResult};
use crate::model::{Engagement, EngagementStatus, NewEngagement, TranscriptEntry};
use crate::scope::{Target, foreign_targets};
use crate::stack::Stack;

const MAX_GOAL_CHARS: usize = 4_000;

/// Pushed to the UI. Payloads are hints; the UI refetches what it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum BackendEvent {
    EngagementChanged { id: String },
    TranscriptAppended { id: String, entries: Vec<TranscriptEntry> },
    LiveActivity { id: String, events: Vec<LiveEvent> },
    FindingsChanged { id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LiveEvent {
    /// `custom`, `updates` or `messages`.
    pub kind: String,
    pub data: String,
    pub at: String,
}

pub trait EventSink: Send + Sync {
    fn emit(&self, event: BackendEvent);
}

pub struct Service {
    db: Db,
    api: Arc<dyn DecepticonApi>,
    stack: Arc<dyn Stack>,
    graph: Arc<dyn GraphSource>,
    events: Arc<dyn EventSink>,
    /// The operating-system user. Never supplied by the UI.
    operator: String,
    /// Serializes state changes between the operator and the monitor.
    transition: Mutex<()>,
    /// Last question the planner asked, by engagement. MCP only exposes it on
    /// the live stream.
    questions: Mutex<HashMap<String, String>>,
}

impl Service {
    pub fn new(
        db: Db,
        api: Arc<dyn DecepticonApi>,
        stack: Arc<dyn Stack>,
        graph: Arc<dyn GraphSource>,
        events: Arc<dyn EventSink>,
        operator: String,
    ) -> Self {
        Self {
            db,
            api,
            stack,
            graph,
            events,
            operator,
            transition: Mutex::new(()),
            questions: Mutex::new(HashMap::new()),
        }
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    pub fn operator(&self) -> &str {
        &self.operator
    }

    /// Creates an engagement and asks Decepticon's planner for a plan. The
    /// planner has no shell and cannot touch the target.
    pub async fn create(&self, mut input: NewEngagement) -> AppResult<Engagement> {
        let _guard = self.transition.lock().await;
        input.goal = input.goal.trim().to_owned();
        let scope = scopes::get(&mut *self.db.pool().acquire().await?, &input.scope_id).await?;
        check_text(&input.goal, "goal", &scope.target)?;
        let cleared = self.gate(&scope, input.model_profile, None).await?;

        let mut tx = self.db.write().await?;
        let engagement = engagements::insert(&mut tx, &scope, &cleared.engagement, &input).await?;
        audit::append(
            &mut tx,
            &self.operator,
            Event {
                action: Action::EngagementCreated,
                engagement_id: Some(&engagement.id),
                scope_id: Some(&scope.id),
                summary: format!("Created an engagement on \"{}\" ({})", scope.name, scope.target),
                detail: json!({
                    "target": scope.target,
                    "environment": scope.environment,
                    "authorization_ref": scope.authorization_ref,
                    "goal": input.goal,
                    "model_profile": input.model_profile,
                    "scan_mode": input.scan_mode,
                    "decepticon_engagement": cleared.engagement,
                    "enforced_scope": cleared.roe.in_scope.iter().map(ToString::to_string).collect::<Vec<_>>(),
                }),
            },
        )
        .await?;
        tx.commit().await?;

        let instruction = instructions::planning(&engagement);
        let started = match self.start(&engagement, PLANNER, instruction, cleared.roe.out_of_scope).await {
            Ok(started) => started,
            Err(error) => {
                self.fail(&engagement, &start_failure(&error)).await?;
                return Err(error);
            }
        };
        let mut conn = self.db.pool().acquire().await?;
        engagements::set_planning_thread(&mut conn, &engagement.id, &started.thread_id).await?;
        let engagement = engagements::get(&mut conn, &engagement.id).await?;
        self.changed(&engagement.id);
        Ok(engagement)
    }

    /// The plan-review gate. Every condition is checked again here, whatever
    /// the UI showed, and the approval is on record before anything starts.
    pub async fn approve_and_execute(&self, id: &str, plan_digest: &str, acknowledged: bool) -> AppResult<Engagement> {
        let _guard = self.transition.lock().await;
        if !acknowledged {
            return Err(AppError::Validation("Confirm that you reviewed the plan first.".into()));
        }
        let (engagement, plan) = {
            let mut conn = self.db.pool().acquire().await?;
            let engagement = engagements::get(&mut conn, id).await?;
            let plan = engagements::latest_plan(&mut conn, id).await?;
            (engagement, plan)
        };
        let plan = plan
            .filter(|_| engagement.status == EngagementStatus::PlanReady)
            .ok_or_else(|| AppError::Blocked("This engagement has no plan waiting for review.".into()))?;
        if plan.digest != plan_digest {
            return Err(AppError::Blocked("The plan changed after you opened it. Review the current version.".into()));
        }
        // The agent can still write plan/, so compare with what is there now.
        let current = plan::read(self.stack.as_ref(), &engagement, plan.content.narrative.clone()).await?;
        if plan::digest(&current)? != plan.digest {
            self.store_plan(&engagement, &current).await?;
            return Err(AppError::Blocked(
                "The plan files changed on disk after this plan was shown. Review the new version.".into(),
            ));
        }
        let cleared = self.gate_existing(&engagement).await?;

        let statement = format!(
            "I reviewed plan revision {} and authorize Decepticon to test {} under \"{}\".",
            plan.revision, engagement.target, engagement.authorization_ref,
        );
        let mut tx = self.db.write().await?;
        // A start that failed after approval can be retried on the same plan.
        if engagements::approval(&mut tx, id, &plan.digest).await?.is_none() {
            engagements::approve_plan(&mut tx, id, &plan, &self.operator, &statement).await?;
            audit::append(
                &mut tx,
                &self.operator,
                Event {
                    action: Action::PlanApproved,
                    engagement_id: Some(id),
                    scope_id: Some(&engagement.scope_id),
                    summary: format!("Approved plan revision {} for {}", plan.revision, engagement.target),
                    detail: json!({ "plan_digest": plan.digest, "revision": plan.revision, "statement": statement }),
                },
            )
            .await?;
        }
        tx.commit().await?;

        let instruction = instructions::execution(&engagement, &plan);
        let started = match self.start(&engagement, ORCHESTRATOR, instruction, cleared.roe.out_of_scope).await {
            Ok(started) => started,
            // Refused outright: nothing runs, so the operator may retry.
            Err(error @ AppError::Tool(_)) => return Err(error),
            Err(error) => {
                self.fail(&engagement, &start_failure(&error)).await?;
                return Err(error);
            }
        };
        if let Err(error) = self.record_execution(&engagement, &plan.digest, &started).await {
            // An execution this application cannot account for must not continue.
            if let Err(cancel) = self.api.cancel(&started.thread_id).await {
                tracing::error!(%cancel, "could not cancel an unrecorded execution");
            }
            return Err(error);
        }
        self.changed(id);
        engagements::get(&mut *self.db.pool().acquire().await?, id).await
    }

    async fn record_execution(&self, engagement: &Engagement, digest: &str, started: &StartResult) -> AppResult<()> {
        let mut tx = self.db.write().await?;
        engagements::set_execution_thread(&mut tx, &engagement.id, &started.thread_id).await?;
        engagements::set_status(&mut tx, &engagement.id, EngagementStatus::Executing, None).await?;
        audit::append(
            &mut tx,
            &self.operator,
            Event {
                action: Action::ExecutionStarted,
                engagement_id: Some(&engagement.id),
                scope_id: Some(&engagement.scope_id),
                summary: format!("Started execution against {}", engagement.target),
                detail: json!({ "thread_id": started.thread_id, "run_id": started.run_id, "plan_digest": digest }),
            },
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Sends feedback, or an answer, to the planner. It then writes a new plan
    /// revision, which needs its own approval.
    pub async fn request_plan_changes(&self, id: &str, message: &str) -> AppResult<()> {
        let _guard = self.transition.lock().await;
        let engagement = self.expect(id, &[EngagementStatus::PlanReady, EngagementStatus::PlanInput]).await?;
        let message = message.trim();
        check_text(message, "message", &engagement.target)?;
        self.gate_existing(&engagement).await?;
        let thread = thread(engagement.planning_thread_id.as_deref())?;
        self.api.send_message(thread, &instructions::revision(message), PLANNER).await?;
        self.questions.lock().await.remove(id);
        self.transition_to(
            &engagement,
            EngagementStatus::Planning,
            None,
            Action::PlanChangesRequested,
            "Sent a message to the planner".into(),
            json!({ "message": message }),
        )
        .await
    }

    pub async fn reject_plan(&self, id: &str) -> AppResult<()> {
        let _guard = self.transition.lock().await;
        let engagement = self.expect(id, &[EngagementStatus::PlanReady, EngagementStatus::PlanInput]).await?;
        self.transition_to(
            &engagement,
            EngagementStatus::Rejected,
            None,
            Action::PlanRejected,
            format!("Rejected the plan for {}", engagement.target),
            json!({}),
        )
        .await
    }

    /// MCP has no pause. Cancelling the run keeps LangGraph's checkpoint, so
    /// [`Self::resume`] can continue on the same thread.
    pub async fn pause(&self, id: &str) -> AppResult<()> {
        let _guard = self.transition.lock().await;
        let engagement = self.expect(id, &[EngagementStatus::Executing]).await?;
        if !self.api.cancel(thread(engagement.execution_thread_id.as_deref())?).await? {
            return Err(AppError::Validation("The run had already ended. Its status will update shortly.".into()));
        }
        self.transition_to(
            &engagement,
            EngagementStatus::Paused,
            Some("Paused by the operator."),
            Action::ExecutionPaused,
            format!("Paused execution against {}", engagement.target),
            json!({}),
        )
        .await
    }

    pub async fn resume(&self, id: &str) -> AppResult<()> {
        let _guard = self.transition.lock().await;
        let engagement = self.expect(id, &[EngagementStatus::Paused, EngagementStatus::Failed]).await?;
        let thread = thread(engagement.execution_thread_id.as_deref())?;
        self.gate_existing(&engagement).await?;
        self.api.send_message(thread, &instructions::resume(&engagement), ORCHESTRATOR).await?;
        self.transition_to(
            &engagement,
            EngagementStatus::Executing,
            None,
            Action::ExecutionResumed,
            format!("Resumed execution against {}", engagement.target),
            json!({}),
        )
        .await
    }

    /// Ends the engagement. It is only reported as stopped once Decepticon has
    /// accepted the cancellation.
    pub async fn stop(&self, id: &str) -> AppResult<()> {
        let _guard = self.transition.lock().await;
        let engagement = self
            .expect(id, &[EngagementStatus::Planning, EngagementStatus::Executing, EngagementStatus::Paused])
            .await?;
        let current = engagement.execution_thread_id.as_deref().or(engagement.planning_thread_id.as_deref());
        let cancelled = match current {
            Some(thread) => self.api.cancel(thread).await?,
            None => false,
        };
        self.transition_to(
            &engagement,
            EngagementStatus::Stopped,
            Some("Stopped by the operator."),
            Action::ExecutionStopped,
            format!("Stopped the engagement on {}", engagement.target),
            json!({ "run_was_active": cancelled }),
        )
        .await
    }

    async fn start(
        &self,
        engagement: &Engagement,
        assistant: &'static str,
        instruction: String,
        out_of_scope: Vec<String>,
    ) -> AppResult<StartResult> {
        self.api
            .start_engagement(StartRequest {
                target: engagement.target.clone(),
                instruction,
                scan_mode: engagement.scan_mode,
                engagement_name: engagement.decepticon_name.clone(),
                assistant,
                out_of_scope,
            })
            .await
    }

    async fn expect(&self, id: &str, allowed: &[EngagementStatus]) -> AppResult<Engagement> {
        let engagement = engagements::get(&mut *self.db.pool().acquire().await?, id).await?;
        if allowed.contains(&engagement.status) {
            return Ok(engagement);
        }
        Err(AppError::Blocked("That is not possible in the engagement's current state.".into()))
    }

    async fn transition_to(
        &self,
        engagement: &Engagement,
        status: EngagementStatus,
        note: Option<&str>,
        action: Action,
        summary: String,
        detail: serde_json::Value,
    ) -> AppResult<()> {
        let mut tx = self.db.write().await?;
        engagements::set_status(&mut tx, &engagement.id, status, note).await?;
        audit::append(
            &mut tx,
            &self.operator,
            Event {
                action,
                engagement_id: Some(&engagement.id),
                scope_id: Some(&engagement.scope_id),
                summary,
                detail,
            },
        )
        .await?;
        tx.commit().await?;
        self.changed(&engagement.id);
        Ok(())
    }

    async fn fail(&self, engagement: &Engagement, note: &str) -> AppResult<()> {
        self.transition_to(
            engagement,
            EngagementStatus::Failed,
            Some(note),
            Action::EngagementFailed,
            format!("The engagement on {} failed", engagement.target),
            json!({ "reason": note }),
        )
        .await
    }

    fn changed(&self, id: &str) {
        self.events.emit(BackendEvent::EngagementChanged { id: id.to_owned() });
    }
}

fn thread(id: Option<&str>) -> AppResult<&str> {
    id.ok_or_else(|| AppError::Blocked("Decepticon never started a run for this step.".into()))
}

/// A lost reply does not prove that nothing started, so say so.
fn start_failure(error: &AppError) -> String {
    match error {
        AppError::Tool(_) => error.to_string(),
        _ => format!(
            "{error}. The run may have started anyway: check `decepticon engagements` and cancel it with `decepticon cancel` if so.",
        ),
    }
}

/// Free text reaches an autonomous agent, so it must not name another target.
fn check_text(text: &str, what: &str, target: &str) -> AppResult<()> {
    if text.is_empty() {
        return Err(AppError::Validation(format!("Write a {what} first.")));
    }
    if text.chars().count() > MAX_GOAL_CHARS {
        return Err(AppError::Validation(format!("Keep the {what} under {MAX_GOAL_CHARS} characters.")));
    }
    let foreign = foreign_targets(text, &Target::parse(target)?);
    if foreign.is_empty() {
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "The {what} names {}, which is outside the selected scope. Targets are only added under Settings.",
        foreign.join(", "),
    )))
}
