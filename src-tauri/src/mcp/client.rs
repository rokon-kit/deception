use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::{
    DecepticonApi, EngagementState, FindingsResult, RunHandle, StartRequest, StartResult, StatusResult, ToolCaller,
    Transcript, WatchResult,
};
use crate::error::{AppError, AppResult};

const START: &str = "decepticon_start_engagement";
const STATUS: &str = "decepticon_engagement_status";
const FINDINGS: &str = "decepticon_engagement_findings";
const CANCEL: &str = "decepticon_cancel_engagement";
const SEND: &str = "decepticon_send_message";
const TRANSCRIPT: &str = "decepticon_transcript";
const STATE: &str = "decepticon_engagement_state";
const WATCH: &str = "decepticon_watch";
const REQUIRED: [&str; 8] = [START, STATUS, FINDINGS, CANCEL, SEND, TRANSCRIPT, STATE, WATCH];

const TRANSCRIPT_PAGE: u8 = 100;
const WATCH_EVENTS: u8 = 60;

/// Typed wrapper over a [`ToolCaller`].
pub struct Client<C> {
    caller: C,
}

impl<C: ToolCaller> Client<C> {
    pub fn new(caller: C) -> Self {
        Self { caller }
    }

    async fn call<T: DeserializeOwned>(&self, tool: &'static str, arguments: Value) -> AppResult<T> {
        let arguments = match arguments {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        let result = self.caller.call(tool, arguments).await?;
        serde_json::from_value(result).map_err(|e| AppError::Contract(format!("{tool}: {e}")))
    }
}

#[async_trait]
impl<C: ToolCaller> DecepticonApi for Client<C> {
    async fn check_contract(&self) -> AppResult<()> {
        let names = self.caller.tool_names().await?;
        let missing: Vec<_> = REQUIRED.into_iter().filter(|tool| !names.iter().any(|name| name == tool)).collect();
        if missing.is_empty() {
            return Ok(());
        }
        Err(AppError::Contract(format!("the MCP server does not offer {}", missing.join(", "))))
    }

    /// `workspace_path` is never sent. It exists in 2.2.2 but not on `main`,
    /// and its default, `/workspace`, is what a bound stack requires.
    async fn start_engagement(&self, request: StartRequest) -> AppResult<StartResult> {
        let result: StartResult = self
            .call(
                START,
                json!({
                    "targets": [request.target],
                    "instruction": request.instruction,
                    "scan_mode": request.scan_mode,
                    "engagement_name": request.engagement_name,
                    "assistant": request.assistant,
                    "out_of_scope": request.out_of_scope,
                }),
            )
            .await?;
        if result.engagement_name != request.engagement_name || result.assistant != request.assistant {
            return Err(AppError::Contract(format!(
                "asked for {} on {}, got {} on {}",
                request.assistant, request.engagement_name, result.assistant, result.engagement_name,
            )));
        }
        Ok(result)
    }

    async fn status(&self, thread_id: &str) -> AppResult<StatusResult> {
        self.call(STATUS, json!({ "thread_id": thread_id })).await
    }

    async fn transcript(&self, thread_id: &str, after_index: i64) -> AppResult<Transcript> {
        self.call(TRANSCRIPT, json!({ "thread_id": thread_id, "after_index": after_index, "limit": TRANSCRIPT_PAGE }))
            .await
    }

    async fn state(&self, thread_id: &str) -> AppResult<EngagementState> {
        self.call(STATE, json!({ "thread_id": thread_id })).await
    }

    async fn watch(&self, thread_id: &str, max_seconds: u8) -> AppResult<WatchResult> {
        self.call(WATCH, json!({ "thread_id": thread_id, "max_seconds": max_seconds, "max_events": WATCH_EVENTS }))
            .await
    }

    async fn send_message(&self, thread_id: &str, message: &str, assistant: &'static str) -> AppResult<RunHandle> {
        // The server reads a leading `/model` as a command, not as text.
        if message.trim_start().starts_with('/') {
            return Err(AppError::Validation("Messages cannot start with a slash command.".into()));
        }
        self.call(SEND, json!({ "thread_id": thread_id, "message": message, "assistant": assistant })).await
    }

    async fn cancel(&self, thread_id: &str) -> AppResult<bool> {
        let reply: String = self.call(CANCEL, json!({ "thread_id": thread_id })).await?;
        Ok(reply.starts_with("cancelled"))
    }

    async fn findings(&self, engagement_name: &str) -> AppResult<FindingsResult> {
        self.call(FINDINGS, json!({ "engagement_name": engagement_name, "include_sarif": true })).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::mcp::{MockToolCaller, ORCHESTRATOR, PLANNER, RunStatus};
    use crate::model::ScanMode;

    fn replying(tool: &'static str, expected: Value, reply: Value) -> Client<MockToolCaller> {
        let mut caller = MockToolCaller::new();
        caller
            .expect_call()
            .once()
            .withf(move |name, arguments| name == tool && Value::Object(arguments.clone()) == expected)
            .return_once(move |_, _| Ok(reply));
        Client::new(caller)
    }

    fn request() -> StartRequest {
        StartRequest {
            target: "10.0.0.5".into(),
            instruction: "Plan only".into(),
            scan_mode: ScanMode::Quick,
            engagement_name: "lab-one".into(),
            assistant: PLANNER,
            out_of_scope: vec!["10.0.0.1".into()],
        }
    }

    fn started(assistant: &str) -> Value {
        json!({
            "engagement_name": "lab-one", "thread_id": "t1", "run_id": "r1", "assistant": assistant,
            "status": "pending", "langgraph_url": "http://localhost:2024", "workspace_path": "/workspace",
        })
    }

    #[tokio::test]
    async fn start_sends_exactly_the_shared_arguments() {
        let expected = json!({
            "targets": ["10.0.0.5"], "instruction": "Plan only", "scan_mode": "quick",
            "engagement_name": "lab-one", "assistant": "soundwave", "out_of_scope": ["10.0.0.1"],
        });
        let client = replying(START, expected, started("soundwave"));
        assert_eq!(client.start_engagement(request()).await.unwrap().thread_id, "t1");
    }

    #[tokio::test]
    async fn start_refuses_a_different_assistant() {
        let mut caller = MockToolCaller::new();
        caller.expect_call().return_once(|_, _| Ok(started(ORCHESTRATOR)));
        let error = Client::new(caller).start_engagement(request()).await.unwrap_err();
        assert!(matches!(error, AppError::Contract(_)));
    }

    #[tokio::test]
    async fn decodes_status_including_unknown_values() {
        for (raw, status) in [("none", RunStatus::None), ("running", RunStatus::Running), ("new", RunStatus::Unknown)] {
            let client = replying(
                STATUS,
                json!({ "thread_id": "t1" }),
                json!({ "thread_id": "t1", "run_id": null, "status": raw, "findings_available": false }),
            );
            assert_eq!(client.status("t1").await.unwrap().status, status);
        }
    }

    #[tokio::test]
    async fn cancel_reads_the_text_reply() {
        for (reply, cancelled) in [("cancelled r1", true), ("no active run to cancel", false)] {
            let client = replying(CANCEL, json!({ "thread_id": "t1" }), json!(reply));
            assert_eq!(client.cancel("t1").await.unwrap(), cancelled);
        }
    }

    #[tokio::test]
    async fn slash_commands_never_reach_the_server() {
        let client = Client::new(MockToolCaller::new());
        let result = client.send_message("t1", "  /model other/model go", ORCHESTRATOR).await;
        assert!(matches!(result, Err(AppError::Validation(_))));
    }

    #[tokio::test]
    async fn contract_check_names_missing_tools() {
        let mut caller = MockToolCaller::new();
        caller
            .expect_tool_names()
            .return_once(|| Ok(REQUIRED.iter().filter(|t| **t != WATCH).map(ToString::to_string).collect()));
        let error = Client::new(caller).check_contract().await.unwrap_err();
        assert!(error.to_string().contains(WATCH));
    }

    #[tokio::test]
    async fn malformed_results_are_contract_errors() {
        let client = replying(STATE, json!({ "thread_id": "t1" }), json!({ "values": [] }));
        assert!(matches!(client.state("t1").await, Err(AppError::Contract(_))));
    }
}
