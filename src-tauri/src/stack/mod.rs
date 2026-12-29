//! What the local Decepticon stack is actually set up to do.
//!
//! MCP does not expose this, yet it decides what may be touched. The launcher
//! binds a stack to one engagement and the runtime enforces the
//! `plan/roe.json` in that workspace, whatever targets an MCP call names.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use tokio::process::Command;
use tokio::time::timeout;

use crate::error::{AppError, AppResult};

const EXEC_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_FILES: usize = 500;

/// Prints two named variables and the RoE, read where the runtime reads it.
/// Nothing else from the container's environment is requested.
const PROBE: &str = r#"printf '%s\n%s\n' "$DECEPTICON_RUNTIME_ENGAGEMENT" "$DECEPTICON_MODEL_PROFILE"; cat /workspace/plan/roe.json 2>/dev/null || true"#;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StackSnapshot {
    /// The one engagement this stack can run.
    pub engagement: Option<String>,
    pub model_profile: Option<String>,
    /// Raw `roe.json`.
    pub roe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceFile {
    pub name: String,
    pub text: String,
    pub modified: DateTime<Utc>,
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait Stack: Send + Sync {
    async fn snapshot(&self) -> AppResult<StackSnapshot>;
    /// Files directly inside `plan/`.
    async fn plan_files(&self, engagement: &str) -> AppResult<Vec<WorkspaceFile>>;
    /// Markdown files directly inside `findings/`.
    async fn finding_files(&self, engagement: &str) -> AppResult<Vec<WorkspaceFile>>;
}

pub struct LocalStack {
    home: PathBuf,
    container: String,
}

impl LocalStack {
    pub fn from_env() -> Self {
        let home = decepticon_home();
        // Same rule as the launcher's `ContainerName`.
        let container = match std::env::var("DECEPTICON_STACK_NAME") {
            Ok(stack) if is_engagement_label(stack.trim()) => format!("decepticon-{}-langgraph", stack.trim()),
            _ => "decepticon-langgraph".into(),
        };
        Self { home, container }
    }

    fn workspace(&self, engagement: &str) -> AppResult<PathBuf> {
        if !is_engagement_label(engagement) {
            return Err(AppError::Validation("That is not a valid Decepticon engagement name.".into()));
        }
        Ok(self.home.join("workspace").join(engagement))
    }
}

/// Where the launcher keeps its configuration and workspaces.
pub fn decepticon_home() -> PathBuf {
    std::env::var_os("DECEPTICON_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".decepticon")))
        .unwrap_or_else(|| PathBuf::from(".decepticon"))
}

#[async_trait]
impl Stack for LocalStack {
    async fn snapshot(&self) -> AppResult<StackSnapshot> {
        let run = Command::new("docker").args(["exec", &self.container, "sh", "-c", PROBE]).kill_on_drop(true).output();
        let output = timeout(EXEC_TIMEOUT, run)
            .await
            .map_err(|_| AppError::Unreachable("Docker did not answer in time".into()))?
            .map_err(|e| AppError::Unreachable(format!("could not run docker: {e}")))?;
        if !output.status.success() {
            return Err(AppError::Unreachable(format!(
                "the container {} is not running. Start it with `decepticon start`",
                self.container,
            )));
        }
        Ok(parse_probe(&String::from_utf8_lossy(&output.stdout)))
    }

    async fn plan_files(&self, engagement: &str) -> AppResult<Vec<WorkspaceFile>> {
        read_files(&self.workspace(engagement)?.join("plan"), |name| {
            name.ends_with(".json") || name == ".planning-draft-ready"
        })
        .await
    }

    async fn finding_files(&self, engagement: &str) -> AppResult<Vec<WorkspaceFile>> {
        read_files(&self.workspace(engagement)?.join("findings"), |name| name.ends_with(".md")).await
    }
}

fn parse_probe(output: &str) -> StackSnapshot {
    let mut parts = output.splitn(3, '\n');
    let mut next = || parts.next().map(str::trim).filter(|part| !part.is_empty()).map(str::to_owned);
    StackSnapshot { engagement: next().filter(|name| is_engagement_label(name)), model_profile: next(), roe: next() }
}

/// Decepticon's own rule: `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`.
fn is_engagement_label(label: &str) -> bool {
    label.len() <= 128
        && label.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && label.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Reads matching regular files. The agent writes this directory, so symlinks
/// are skipped: they could point anywhere on the host.
async fn read_files(dir: &Path, wanted: impl Fn(&str) -> bool + Send) -> AppResult<Vec<WorkspaceFile>> {
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut files = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if !wanted(&name) || files.len() >= MAX_FILES {
            continue;
        }
        let metadata = tokio::fs::symlink_metadata(entry.path()).await?;
        if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES {
            tracing::warn!(file = %name, "skipping a workspace entry that is not a small regular file");
            continue;
        }
        let bytes = tokio::fs::read(entry.path()).await?;
        files.push(WorkspaceFile {
            name,
            text: String::from_utf8_lossy(&bytes).into_owned(),
            modified: metadata.modified()?.into(),
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_probe() {
        assert_eq!(
            parse_probe("lab-one\neco\n{\n  \"machine_enforcement\": {}\n}\n"),
            StackSnapshot {
                engagement: Some("lab-one".into()),
                model_profile: Some("eco".into()),
                roe: Some("{\n  \"machine_enforcement\": {}\n}".into()),
            },
        );
        assert_eq!(parse_probe("\n\n"), StackSnapshot::default());
        assert_eq!(parse_probe("../../etc\neco\n").engagement, None);
    }

    #[tokio::test]
    async fn reads_only_regular_files_in_the_named_workspace() {
        let home = tempfile::tempdir().unwrap();
        let findings = home.path().join("workspace/lab-one/findings");
        std::fs::create_dir_all(findings.join("evidence.md")).unwrap();
        std::fs::write(findings.join("FIND-001.md"), "one").unwrap();
        std::fs::write(findings.join("notes.txt"), "no").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/hostname", findings.join("FIND-002.md")).unwrap();
        let stack = LocalStack { home: home.path().into(), container: "c".into() };
        let files = stack.finding_files("lab-one").await.unwrap();
        assert_eq!(files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["FIND-001.md"]);
        assert!(stack.finding_files("absent").await.unwrap().is_empty());
        for name in ["../lab-one", "", ".hidden", "a/b"] {
            assert!(stack.plan_files(name).await.is_err(), "{name}");
        }
    }

    #[tokio::test]
    #[ignore = "needs a running Decepticon stack"]
    async fn live_snapshot_is_readable() {
        let snapshot = LocalStack::from_env().snapshot().await.unwrap();
        assert!(snapshot.engagement.is_some());
        crate::scope::RoeSnapshot::parse(&snapshot.roe.unwrap()).unwrap();
    }
}
