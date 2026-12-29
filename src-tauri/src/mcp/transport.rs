use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RoleClient, RunningService, ServiceError};
use rmcp::transport::TokioChildProcess;
use rmcp::{Peer, ServiceExt};
use serde_json::{Map, Value};
use tokio::sync::Mutex;
use tokio::time::timeout;

use super::ToolCaller;
use crate::error::{AppError, AppResult};
use crate::process::server;
use crate::stack::decepticon_home;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Longer than the server's own 60 second limit, so its error arrives first.
const CALL_TIMEOUT: Duration = Duration::from_secs(75);

/// Runs `decepticon mcp serve` as a child process and talks MCP over its pipes.
/// The connection is opened on first use and reopened after it drops.
pub struct StdioCaller {
    program: PathBuf,
    arguments: Vec<String>,
    session: Mutex<Option<RunningService<RoleClient, ()>>>,
}

impl StdioCaller {
    pub fn new(program: PathBuf, arguments: Vec<String>) -> Self {
        Self { program, arguments, session: Mutex::new(None) }
    }

    pub fn launcher() -> Self {
        Self::new(find_launcher(), vec!["mcp".into(), "serve".into()])
    }

    async fn peer(&self) -> AppResult<Peer<RoleClient>> {
        let mut session = self.session.lock().await;
        if let Some(running) = session.as_ref().filter(|running| !running.is_transport_closed()) {
            return Ok(running.peer().clone());
        }
        let (transport, _) = TokioChildProcess::builder(server(&self.program, &self.arguments))
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| AppError::Unreachable(format!("could not run {}: {e}", self.program.display())))?;
        let running = timeout(CONNECT_TIMEOUT, ().serve(transport))
            .await
            .map_err(|_| AppError::Unreachable("the MCP server did not answer in time".into()))?
            .map_err(|_| {
                AppError::Unreachable(
                    "the MCP server closed the connection. Is the stack running? Try `decepticon status`".into(),
                )
            })?;
        let peer = running.peer().clone();
        *session = Some(running);
        Ok(peer)
    }
}

#[async_trait]
impl ToolCaller for StdioCaller {
    /// Never retries: a start request that timed out may still have started.
    async fn call(&self, tool: &'static str, arguments: Map<String, Value>) -> AppResult<Value> {
        let peer = self.peer().await?;
        let request = CallToolRequestParams::new(tool).with_arguments(arguments);
        let result = timeout(CALL_TIMEOUT, peer.call_tool(request))
            .await
            .map_err(|_| AppError::Unreachable(format!("{tool} did not answer in time")))?
            .map_err(service_error)?;
        decode(tool, result)
    }

    async fn tool_names(&self) -> AppResult<Vec<String>> {
        let peer = self.peer().await?;
        let tools = timeout(CALL_TIMEOUT, peer.list_all_tools())
            .await
            .map_err(|_| AppError::Unreachable("tools/list did not answer in time".into()))?
            .map_err(service_error)?;
        Ok(tools.into_iter().map(|tool| tool.name.into_owned()).collect())
    }
}

fn service_error(error: ServiceError) -> AppError {
    match error {
        ServiceError::McpError(error) => AppError::Tool(error.message.into_owned()),
        other => AppError::Unreachable(other.to_string()),
    }
}

/// FastMCP wraps lists and strings as `{"result": ...}`; objects are sent as is.
fn decode(tool: &str, result: CallToolResult) -> AppResult<Value> {
    let text = result
        .content
        .iter()
        .filter_map(|block| block.as_text().map(|text| text.text.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
    if result.is_error == Some(true) {
        return Err(AppError::Tool(text));
    }
    let value = match result.structured_content {
        Some(value) => value,
        None => serde_json::from_str(&text)
            .map_err(|_| AppError::Contract(format!("{tool} returned no structured result")))?,
    };
    Ok(match value {
        Value::Object(mut map) if map.len() == 1 && map.contains_key("result") => {
            map.remove("result").unwrap_or(Value::Null)
        }
        other => other,
    })
}

/// Desktop launchers often start apps with a minimal `PATH`, so the usual
/// install locations are tried too. `DECEPTICON_BIN` overrides the search.
fn find_launcher() -> PathBuf {
    if let Some(path) = std::env::var_os("DECEPTICON_BIN") {
        return PathBuf::from(path);
    }
    let name = if cfg!(windows) { "decepticon.exe" } else { "decepticon" };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(usual_directories(std::env::home_dir(), decepticon_home()))
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Where Decepticon's own installers put the launcher: `~/.local/bin` on Linux
/// and macOS, `bin` inside its home directory on Windows.
fn usual_directories(home: Option<PathBuf>, decepticon_home: PathBuf) -> Vec<PathBuf> {
    home.into_iter()
        .flat_map(|home| [home.join(".local/bin"), home.join("bin")])
        .chain([decepticon_home.join("bin"), "/usr/local/bin".into(), "/opt/homebrew/bin".into()])
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::mcp::{Client, DecepticonApi, ORCHESTRATOR, RunStatus, StartRequest};
    use crate::model::ScanMode;

    fn fake_server() -> Client<StdioCaller> {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp_server.py");
        Client::new(StdioCaller::new("python3".into(), vec!["-I".into(), script.into()]))
    }

    fn start(name: &str) -> StartRequest {
        StartRequest {
            target: "10.0.0.5".into(),
            instruction: String::new(),
            scan_mode: ScanMode::Standard,
            engagement_name: name.into(),
            assistant: ORCHESTRATOR,
            out_of_scope: vec![],
        }
    }

    #[tokio::test]
    async fn speaks_mcp_to_a_real_process() {
        let client = fake_server();
        client.check_contract().await.unwrap();
        assert_eq!(client.start_engagement(start("lab-one")).await.unwrap().thread_id, "thread-1");
        assert_eq!(client.status("thread-1").await.unwrap().status, RunStatus::Running);
        assert!(client.cancel("thread-1").await.unwrap(), "string results are unwrapped");
    }

    #[tokio::test]
    async fn tool_errors_keep_their_message() {
        let error = fake_server().start_engagement(start("other")).await.unwrap_err();
        assert!(matches!(&error, AppError::Tool(message) if message.contains("bound to engagement")), "{error}");
    }

    #[tokio::test]
    async fn reconnects_after_the_server_exits() {
        let client = fake_server();
        assert!(client.status("crash").await.is_err());
        assert_eq!(client.status("thread-1").await.unwrap().status, RunStatus::Running);
    }

    #[tokio::test]
    async fn a_missing_launcher_is_reported_as_unreachable() {
        let client = Client::new(StdioCaller::new("/nonexistent/decepticon".into(), vec![]));
        assert!(matches!(client.check_contract().await, Err(AppError::Unreachable(_))));
    }

    #[test]
    fn looks_where_the_installers_put_the_launcher() {
        let directories = usual_directories(Some("home".into()), PathBuf::from("home/.decepticon"));
        for expected in ["home/.local/bin", "home/.decepticon/bin"] {
            assert!(directories.contains(&PathBuf::from(expected)), "{expected}");
        }
    }

    #[test]
    fn decodes_text_only_results() {
        let result: CallToolResult =
            serde_json::from_value(json!({ "content": [{ "type": "text", "text": "{\"a\": 1}" }] })).unwrap();
        assert_eq!(decode("t", result).unwrap(), json!({ "a": 1 }));
    }

    /// Read-only check against the stack on this machine:
    /// `cargo test -- --ignored live_`
    #[tokio::test]
    #[ignore = "needs a running Decepticon stack"]
    async fn live_contract_matches() {
        Client::new(StdioCaller::launcher()).check_contract().await.unwrap();
    }
}
