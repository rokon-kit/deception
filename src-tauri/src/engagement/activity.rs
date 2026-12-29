//! What Decepticon is working on: objectives from the OPPLAN and specialists
//! from the orchestrator's `task(...)` calls.

use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::Service;
use crate::db::engagements;
use crate::error::AppResult;
use crate::model::{Engagement, EngagementStatus, Phase, TranscriptEntry};

/// One OPPLAN objective (`decepticon_core/types/engagement.py`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Objective {
    pub id: String,
    pub title: String,
    /// `recon`, `initial-access`, `post-exploit`, `c2`, `exfiltration` or `reporting`.
    pub phase: String,
    /// `pending`, `in-progress`, `completed`, `blocked` or `cancelled`.
    #[serde(default = "pending")]
    pub status: String,
    #[serde(default)]
    pub owner: String,
}

fn pending() -> String {
    "pending".into()
}

impl Objective {
    pub fn is_open(&self) -> bool {
        !matches!(self.status.as_str(), "completed" | "cancelled")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AgentActivity {
    pub name: String,
    #[ts(type = "number")]
    pub dispatches: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Activity {
    pub objectives: Vec<Objective>,
    pub agents: Vec<AgentActivity>,
    pub current_phase: Option<String>,
}

impl Service {
    pub async fn activity(&self, id: &str) -> AppResult<Activity> {
        let engagement = engagements::get(&mut *self.db.pool().acquire().await?, id).await?;
        if engagement.execution_thread_id.is_none() {
            return Ok(Activity::default());
        }
        let transcript = engagements::transcript(&self.db, id, Phase::Execution).await?;
        let objectives = self.objectives(&engagement).await?;
        let running = engagement.status == EngagementStatus::Executing;
        let phase_of = |status: &str| objectives.iter().find(|o| o.status == status).map(|o| o.phase.clone());
        let current_phase = phase_of("in-progress").or_else(|| phase_of("pending"));
        Ok(Activity { agents: agents(&transcript, running), current_phase, objectives })
    }

    /// Prefers `plan/opplan.json`. The MCP state tool replaces values over
    /// 2,000 characters with a placeholder, which any real OPPLAN exceeds.
    pub(super) async fn objectives(&self, engagement: &Engagement) -> AppResult<Vec<Objective>> {
        let started = engagement.execution_started_at.as_deref().and_then(|at| DateTime::parse_from_rfc3339(at).ok());
        let files = self.stack.plan_files(&engagement.decepticon_name).await?;
        let opplan = files
            .iter()
            // An older file belongs to a previous run in the same workspace.
            .find(|file| file.name == "opplan.json" && started.is_some_and(|started| file.modified >= started))
            .and_then(|file| serde_json::from_str::<Value>(&file.text).ok());
        if let Some(opplan) = opplan {
            return Ok(parse_objectives(opplan.get("objectives")));
        }
        let is_open = matches!(engagement.status, EngagementStatus::Executing | EngagementStatus::Paused);
        let (true, Some(thread)) = (is_open, engagement.execution_thread_id.as_deref()) else {
            return Ok(Vec::new());
        };
        // Progress display only: an unreachable server means "nothing to show".
        Ok(self
            .api
            .state(thread)
            .await
            .map(|state| parse_objectives(state.values.get("objectives")))
            .unwrap_or_default())
    }
}

fn parse_objectives(value: Option<&Value>) -> Vec<Objective> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| serde_json::from_value(item.clone()).ok())
        .collect()
}

/// `task(recon)` -> `recon`
fn dispatched(call: &str) -> Option<&str> {
    call.strip_prefix("task(")?.strip_suffix(')')
}

fn agents(transcript: &[TranscriptEntry], running: bool) -> Vec<AgentActivity> {
    let mut agents: Vec<AgentActivity> = Vec::new();
    // Specialists still working: dispatched, with no `task` result yet.
    let mut waiting: Vec<&str> = Vec::new();
    for entry in transcript {
        let calls: Vec<&str> = entry.tool_calls.iter().filter_map(|call| dispatched(call)).collect();
        if !calls.is_empty() {
            waiting.clone_from(&calls);
        }
        for name in calls {
            match agents.iter_mut().find(|agent| agent.name == name) {
                Some(agent) => agent.dispatches += 1,
                None => agents.push(AgentActivity { name: name.to_owned(), dispatches: 1, active: false }),
            }
        }
        if entry.role == "tool" && entry.name.as_deref() == Some("task") && !waiting.is_empty() {
            waiting.remove(0);
        }
    }
    for agent in &mut agents {
        agent.active = running && waiting.contains(&agent.name.as_str());
    }
    agents
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn entry(idx: i64, role: &str, name: Option<&str>, calls: &[&str]) -> TranscriptEntry {
        TranscriptEntry {
            phase: Phase::Execution,
            idx,
            role: role.into(),
            text: String::new(),
            tool_calls: calls.iter().map(ToString::to_string).collect(),
            name: name.map(str::to_owned),
            seen_at: String::new(),
        }
    }

    #[test]
    fn tracks_which_specialists_are_still_working() {
        let transcript = [
            entry(0, "assistant", None, &["task(recon)"]),
            entry(1, "tool", Some("task"), &[]),
            entry(2, "assistant", None, &["commit_opplan", "task(recon)", "task(exploit)"]),
            entry(3, "tool", Some("commit_opplan"), &[]),
            entry(4, "tool", Some("task"), &[]),
        ];
        let summary = |running| {
            agents(&transcript, running).into_iter().map(|a| (a.name, a.dispatches, a.active)).collect::<Vec<_>>()
        };
        assert_eq!(summary(true), [("recon".into(), 2, false), ("exploit".into(), 1, true)]);
        assert!(summary(false).iter().all(|(_, _, active)| !active));
    }

    #[test]
    fn skips_objectives_it_cannot_read() {
        let parsed = parse_objectives(Some(&json!([
            { "id": "1", "title": "Map services", "phase": "recon", "status": "in-progress", "priority": 1 },
            { "id": "2", "title": "Default status", "phase": "reporting" },
            { "unexpected": true },
        ])));
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].status, "pending");
        assert!(parse_objectives(Some(&json!("<5120 chars omitted>"))).is_empty());
    }
}
