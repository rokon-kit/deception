//! Follows running engagements and records what they produce.

use chrono::DateTime;
use serde_json::{Value, json};

use super::{BackendEvent, LiveEvent, Service, plan};
use crate::db::audit::Action;
use crate::db::{engagements, findings as store, now};
use crate::error::AppResult;
use crate::findings;
use crate::mcp::RunStatus;
use crate::model::{Engagement, EngagementStatus, GraphView, Phase, TranscriptEntry};

const WATCH_SECONDS: u8 = 4;
const ASK_TOOL: &str = "ask_user_question";

impl Service {
    /// One monitoring step for a planning or executing engagement.
    pub async fn tick(&self, engagement: &Engagement) -> AppResult<()> {
        let (phase, thread) = match engagement.status {
            EngagementStatus::Planning => (Phase::Planning, engagement.planning_thread_id.as_deref()),
            EngagementStatus::Executing => (Phase::Execution, engagement.execution_thread_id.as_deref()),
            _ => return Ok(()),
        };
        // No thread yet: the start request is still in flight.
        let Some(thread) = thread else { return Ok(()) };

        // Status first. Read the other way round, messages written between the
        // two calls would be missed on the final step.
        let status = self.api.status(thread).await?.status;
        self.sync_transcript(engagement, phase, thread).await?;
        if status.is_active() || matches!(status, RunStatus::None | RunStatus::Unknown) {
            return Ok(());
        }
        if phase == Phase::Execution {
            self.sync_findings(&engagement.id).await?;
        }

        let _guard = self.transition.lock().await;
        // The operator may have acted while the calls above were running.
        let current = engagements::get(&mut *self.db.pool().acquire().await?, &engagement.id).await?;
        if current != *engagement {
            return Ok(());
        }
        match phase {
            Phase::Planning => self.finish_planning(&current, status).await,
            Phase::Execution => self.finish_execution(&current, status).await,
        }
    }

    async fn finish_planning(&self, engagement: &Engagement, status: RunStatus) -> AppResult<()> {
        if matches!(status, RunStatus::Error | RunStatus::Timeout) {
            return self.fail(engagement, "The planner ended with an error. See the log for its last messages.").await;
        }
        let transcript = engagements::transcript(&self.db, &engagement.id, Phase::Planning).await?;
        // A paused question ends the run without a tool result after the call.
        if transcript.last().is_some_and(|last| last.tool_calls.iter().any(|call| call == ASK_TOOL)) {
            let question = self.questions.lock().await.get(&engagement.id).cloned();
            let note = question.unwrap_or_else(|| {
                "The planner asked a question, but Decepticon did not expose its text. Send any missing detail, or ask it to continue with stated assumptions.".into()
            });
            let mut conn = self.db.pool().acquire().await?;
            engagements::set_status(&mut conn, &engagement.id, EngagementStatus::PlanInput, Some(&note)).await?;
            self.changed(&engagement.id);
            return Ok(());
        }
        let narrative = transcript
            .iter()
            .rev()
            .find(|entry| entry.role == "assistant" && !entry.text.trim().is_empty())
            .map(|entry| entry.text.clone())
            .unwrap_or_default();
        let content = plan::read(self.stack.as_ref(), engagement, narrative).await?;
        let wrote_documents = content.documents.iter().any(|d| d.from_this_run && d.name != "roe.json");
        if content.narrative.is_empty() && !wrote_documents {
            return self.fail(engagement, "The planner finished without producing a plan.").await;
        }
        self.store_plan(engagement, &content).await
    }

    async fn finish_execution(&self, engagement: &Engagement, status: RunStatus) -> AppResult<()> {
        let target = &engagement.target;
        let (next, note, action, summary) = match status {
            RunStatus::Success => {
                let open = self.objectives(engagement).await?.iter().filter(|o| o.is_open()).count();
                if open == 0 {
                    (
                        EngagementStatus::Completed,
                        None,
                        Action::EngagementCompleted,
                        format!("Completed the engagement on {target}"),
                    )
                } else {
                    let note = format!(
                        "Decepticon ended its turn with {open} open objectives. Resume to continue, or stop to close."
                    );
                    (
                        EngagementStatus::Paused,
                        Some(note),
                        Action::ExecutionPaused,
                        format!("Execution against {target} ended its turn early"),
                    )
                }
            }
            RunStatus::Interrupted => (
                EngagementStatus::Paused,
                Some("The run was interrupted outside this application.".into()),
                Action::ExecutionPaused,
                format!("Execution against {target} was interrupted"),
            ),
            _ => (
                EngagementStatus::Failed,
                Some("Decepticon's run ended with an error. See the log for its last messages.".into()),
                Action::EngagementFailed,
                format!("Execution against {target} failed"),
            ),
        };
        let detail = json!({ "run_status": format!("{status:?}").to_lowercase(), "note": note });
        self.transition_to(engagement, next, note.as_deref(), action, summary, detail).await
    }

    async fn sync_transcript(&self, engagement: &Engagement, phase: Phase, thread: &str) -> AppResult<()> {
        let mut next = engagements::next_transcript_index(&self.db, &engagement.id, phase).await?;
        loop {
            let page = self.api.transcript(thread, next).await?;
            let entries: Vec<_> = page
                .messages
                .into_iter()
                .filter(|message| message.index >= next)
                .map(|message| TranscriptEntry {
                    phase,
                    idx: message.index,
                    role: message.role,
                    text: message.text,
                    tool_calls: message.tool_calls,
                    name: message.name,
                    seen_at: now(),
                })
                .collect();
            let Some(last) = entries.last().map(|entry| entry.idx) else { return Ok(()) };
            engagements::add_transcript(&self.db, &engagement.id, &entries).await?;
            self.events.emit(BackendEvent::TranscriptAppended { id: engagement.id.clone(), entries });
            next = last + 1;
            if next >= page.total {
                return Ok(());
            }
        }
    }

    /// Forwards a few seconds of the live sub-agent stream to the UI.
    pub async fn tail(&self, engagement: &Engagement) -> AppResult<()> {
        let thread = match engagement.status {
            EngagementStatus::Planning => engagement.planning_thread_id.as_deref(),
            EngagementStatus::Executing => engagement.execution_thread_id.as_deref(),
            _ => None,
        };
        let Some(thread) = thread else { return Ok(()) };
        let watched = self.api.watch(thread, WATCH_SECONDS).await?;
        if let Some(question) = watched.events.iter().rev().find_map(|event| question(&event.data)) {
            self.questions.lock().await.insert(engagement.id.clone(), question);
        }
        let at = now();
        let events: Vec<_> = watched
            .events
            .into_iter()
            .map(|event| LiveEvent { kind: event.event, data: event.data, at: at.clone() })
            .collect();
        if !events.is_empty() {
            self.events.emit(BackendEvent::LiveActivity { id: engagement.id.clone(), events });
        }
        Ok(())
    }

    /// The relationship graph: live from Neo4j while the engagement is open, and
    /// the stored copy otherwise, because the stack may have moved on.
    pub async fn graph(&self, id: &str) -> AppResult<GraphView> {
        let engagement = engagements::get(&mut *self.db.pool().acquire().await?, id).await?;
        let stale_reason = match engagement.status {
            EngagementStatus::Executing | EngagementStatus::Paused => {
                match self.graph.fetch(&engagement.decepticon_name).await {
                    Ok(raw) => {
                        let graph = findings::graph_view(&raw);
                        store::save_graph(&self.db, id, &graph).await?;
                        return Ok(GraphView { graph, captured_at: Some(now()), stale_reason: None });
                    }
                    Err(error) => Some(error.to_string()),
                }
            }
            _ => None,
        };
        let (graph, captured_at) = store::load_graph(&self.db, id).await?.unzip();
        Ok(GraphView { graph: graph.unwrap_or_default(), captured_at, stale_reason })
    }

    /// Reads every findings source. A source that fails is skipped with a
    /// warning, so that Neo4j being down does not hide workspace findings.
    pub async fn sync_findings(&self, id: &str) -> AppResult<usize> {
        let engagement = engagements::get(&mut *self.db.pool().acquire().await?, id).await?;
        let Some(started) =
            engagement.execution_started_at.as_deref().and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        else {
            return Ok(0);
        };
        let name = &engagement.decepticon_name;
        let mut found = Vec::new();
        match self.stack.finding_files(name).await {
            Ok(files) => found.extend(files.iter().filter_map(findings::from_file)),
            Err(error) => tracing::warn!(%error, "could not read workspace findings"),
        }
        match self.graph.fetch(name).await {
            Ok(raw) => {
                found.extend(findings::from_graph(&raw));
                if !raw.nodes.is_empty() {
                    store::save_graph(&self.db, id, &findings::graph_view(&raw)).await?;
                }
            }
            Err(error) => tracing::warn!(%error, "could not read the knowledge graph"),
        }
        match self.api.findings(name).await {
            Ok(result) => found.extend(result.sarif.as_ref().map(findings::from_sarif).unwrap_or_default()),
            Err(error) => tracing::warn!(%error, "could not read findings over MCP"),
        }
        // Workspaces are reused, so leave out what earlier runs recorded. Whole
        // seconds, because that is the graph's resolution.
        found.retain(|finding| finding.found_at.is_none_or(|at| at.timestamp() >= started.timestamp()));
        let found = findings::merge(found);
        if found.is_empty() {
            return Ok(0);
        }
        let added = store::upsert(&self.db, id, &found).await?;
        self.events.emit(BackendEvent::FindingsChanged { id: id.to_owned() });
        Ok(added)
    }
}

/// Extracts the text from an `ask_user_question` stream event. The server cuts
/// long events short, so incomplete JSON has to work too.
fn question(data: &str) -> Option<String> {
    if !data.contains(ASK_TOOL) {
        return None;
    }
    if let Ok(event) = serde_json::from_str::<Value>(data) {
        return event.get("question").and_then(Value::as_str).map(str::to_owned);
    }
    let (_, rest) = data.split_once("\"question\": \"")?;
    let end = rest.find("\", \"").unwrap_or(rest.len());
    let raw = rest.get(..end)?;
    Some(serde_json::from_str(&format!("\"{raw}\"")).unwrap_or_else(|_| raw.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::question;

    #[test]
    fn extracts_questions_from_whole_and_cut_events() {
        let whole = r#"{"type": "ask_user_question", "question": "Which \"depth\"?", "header": "Depth"}"#;
        assert_eq!(question(whole).as_deref(), Some("Which \"depth\"?"));
        let cut = r#"{"type": "ask_user_question", "question": "Which \"depth\"?", "header": "De…"#;
        assert_eq!(question(cut).as_deref(), Some("Which \"depth\"?"));
        let cut_inside = r#"{"type": "ask_user_question", "question": "Which dep…"#;
        assert_eq!(question(cut_inside).as_deref(), Some("Which dep…"));
        assert_eq!(question(r#"{"type": "subagent_start"}"#), None);
    }
}
