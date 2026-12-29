//! Decepticon's MCP interface.
//!
//! Tool names and shapes come from `packages/decepticon/decepticon/mcp_server`
//! at v2.2.2, and were compared with `tools/list` on a running 2.2.2 server.
//! See `docs/decepticon-interface.md`.

mod client;
mod transport;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Map, Value};

pub use client::Client;
pub use transport::StdioCaller;

use crate::error::AppResult;
use crate::model::ScanMode;

/// Decepticon's planning graph. It has no shell and can only write `plan/`.
pub const PLANNER: &str = "soundwave";
/// Decepticon's execution orchestrator.
pub const ORCHESTRATOR: &str = "decepticon";

/// Calls one MCP tool and returns its structured result.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ToolCaller: Send + Sync {
    async fn call(&self, tool: &'static str, arguments: Map<String, Value>) -> AppResult<Value>;
    async fn tool_names(&self) -> AppResult<Vec<String>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRequest {
    pub target: String,
    pub instruction: String,
    pub scan_mode: ScanMode,
    pub engagement_name: String,
    pub assistant: &'static str,
    pub out_of_scope: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StartResult {
    pub engagement_name: String,
    pub thread_id: String,
    pub run_id: String,
    pub assistant: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RunHandle {
    pub thread_id: String,
    pub run_id: String,
}

/// LangGraph run status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    Pending,
    Running,
    Success,
    Error,
    Timeout,
    Interrupted,
    /// The thread has no run.
    None,
    #[serde(other)]
    Unknown,
}

impl RunStatus {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Running)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StatusResult {
    pub thread_id: String,
    pub run_id: Option<String>,
    pub status: RunStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TranscriptMessage {
    pub index: i64,
    pub role: String,
    pub text: String,
    pub tool_calls: Vec<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Transcript {
    pub run_status: RunStatus,
    pub total: i64,
    pub next_index: i64,
    pub messages: Vec<TranscriptMessage>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EngagementState {
    pub run_status: RunStatus,
    pub values: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct StreamEvent {
    pub event: String,
    /// Compact JSON, cut at about 600 characters by the server.
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WatchResult {
    pub run_status: RunStatus,
    pub events: Vec<StreamEvent>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FindingsResult {
    pub available: bool,
    pub result_count: i64,
    pub sarif: Option<Value>,
}

/// The Decepticon operations this application uses.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DecepticonApi: Send + Sync {
    /// Connects and confirms that every tool this application needs exists.
    async fn check_contract(&self) -> AppResult<()>;
    async fn start_engagement(&self, request: StartRequest) -> AppResult<StartResult>;
    async fn status(&self, thread_id: &str) -> AppResult<StatusResult>;
    async fn transcript(&self, thread_id: &str, after_index: i64) -> AppResult<Transcript>;
    async fn state(&self, thread_id: &str) -> AppResult<EngagementState>;
    async fn watch(&self, thread_id: &str, max_seconds: u8) -> AppResult<WatchResult>;
    async fn send_message(&self, thread_id: &str, message: &str, assistant: &'static str) -> AppResult<RunHandle>;
    /// Returns false when nothing was running.
    async fn cancel(&self, thread_id: &str) -> AppResult<bool>;
    async fn findings(&self, engagement_name: &str) -> AppResult<FindingsResult>;
}
