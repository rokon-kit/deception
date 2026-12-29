//! Types shared by the database, the service layer and the UI. TypeScript
//! definitions are generated from these, so the two sides cannot drift apart.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::scope::TargetKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum Environment {
    Production,
    Staging,
    Development,
    Lab,
}

/// Decepticon's `DECEPTICON_MODEL_PROFILE` presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum ModelProfile {
    Eco,
    Max,
    Test,
}

impl ModelProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eco => "eco",
            Self::Max => "max",
            Self::Test => "test",
        }
    }
}

/// `scan_mode` of `decepticon_start_engagement`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum ScanMode {
    Quick,
    Standard,
    Deep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
#[ts(export)]
pub enum EngagementStatus {
    Planning,
    /// The planner stopped to ask the operator something.
    PlanInput,
    PlanReady,
    Rejected,
    Executing,
    Paused,
    Completed,
    Failed,
    Stopped,
}

impl EngagementStatus {
    /// States in which Decepticon may be doing work right now.
    pub fn is_running(self) -> bool {
        matches!(self, Self::Planning | Self::Executing)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub const DESCENDING: [Self; 5] = [Self::Critical, Self::High, Self::Medium, Self::Low, Self::Info];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Info => "info",
        }
    }

    /// Decepticon writes both `info` and `informational`, in any case.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "critical" => Some(Self::Critical),
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "low" => Some(Self::Low),
            "info" | "informational" | "none" => Some(Self::Info),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum FindingSource {
    /// `findings/*.md` in the engagement workspace.
    Workspace,
    Neo4j,
    /// SARIF returned by `decepticon_engagement_findings`.
    Mcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum Phase {
    Planning,
    Execution,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Scope {
    pub id: String,
    pub name: String,
    pub target: String,
    pub target_kind: TargetKind,
    pub environment: Environment,
    pub authorization_ref: String,
    pub added_by: String,
    pub date_added: String,
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct ScopeInput {
    pub name: String,
    pub target: String,
    pub environment: Environment,
    pub authorization_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Engagement {
    pub id: String,
    pub scope_id: String,
    pub scope_name: String,
    pub target: String,
    pub environment: Environment,
    pub authorization_ref: String,
    /// The engagement name Decepticon's stack is bound to.
    pub decepticon_name: String,
    pub goal: String,
    pub model_profile: ModelProfile,
    pub scan_mode: ScanMode,
    pub status: EngagementStatus,
    pub status_note: Option<String>,
    pub planning_thread_id: Option<String>,
    pub execution_thread_id: Option<String>,
    pub created_at: String,
    pub execution_started_at: Option<String>,
    pub finished_at: Option<String>,
}

/// What the operator may choose. There is deliberately no target field.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewEngagement {
    pub scope_id: String,
    pub goal: String,
    pub model_profile: ModelProfile,
    pub scan_mode: ScanMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanDocument {
    /// File name inside `plan/`, for example `conops.json`.
    pub name: String,
    #[ts(type = "unknown")]
    pub content: Value,
    /// False when the file predates this engagement.
    pub from_this_run: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanContent {
    /// The planner's own closing summary.
    pub narrative: String,
    pub documents: Vec<PlanDocument>,
    /// Decepticon validated and published this exact bundle.
    pub published: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Plan {
    pub id: String,
    #[ts(type = "number")]
    pub revision: i64,
    pub digest: String,
    pub content: PlanContent,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PlanApproval {
    pub plan_digest: String,
    pub approved_by: String,
    pub statement: String,
    pub approved_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct EngagementDetail {
    pub engagement: Engagement,
    pub plan: Option<Plan>,
    pub approval: Option<PlanApproval>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TranscriptEntry {
    pub phase: Phase,
    #[ts(type = "number")]
    pub idx: i64,
    pub role: String,
    pub text: String,
    pub tool_calls: Vec<String>,
    pub name: Option<String>,
    pub seen_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Finding {
    pub id: String,
    pub engagement_id: String,
    pub engagement_name: String,
    pub source: FindingSource,
    pub title: String,
    pub severity: Severity,
    pub kind: String,
    pub asset: String,
    pub description: String,
    pub evidence: String,
    pub remediation: String,
    pub cwe: String,
    pub cve: String,
    pub verification: String,
    pub first_seen: String,
    pub last_seen: String,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct FindingFilter {
    pub query: String,
    pub severities: Vec<Severity>,
    pub engagement_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AuditEntry {
    #[ts(type = "number")]
    pub seq: i64,
    pub at: String,
    pub actor: String,
    pub action: String,
    pub engagement_id: Option<String>,
    pub scope_id: Option<String>,
    pub summary: String,
    /// JSON object, kept as text so its hash can be recomputed.
    pub detail: String,
    pub prev_hash: String,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AuditVerification {
    pub intact: bool,
    #[ts(type = "number")]
    pub entries: i64,
    #[ts(type = "number | null")]
    pub first_bad_seq: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Settings {
    pub default_model_profile: ModelProfile,
    pub default_scan_mode: ScanMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self { default_model_profile: ModelProfile::Eco, default_scan_mode: ScanMode::Standard }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SeverityCount {
    pub severity: Severity,
    #[ts(type = "number")]
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DailyFindings {
    /// `YYYY-MM-DD`, UTC.
    pub day: String,
    pub severity: Severity,
    #[ts(type = "number")]
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DashboardSummary {
    #[ts(type = "number")]
    pub active_engagements: i64,
    #[ts(type = "number")]
    pub awaiting_review: i64,
    #[ts(type = "number")]
    pub approved_scopes: i64,
    pub findings_by_severity: Vec<SeverityCount>,
    pub findings_over_time: Vec<DailyFindings>,
    pub recent_engagements: Vec<Engagement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GraphNode {
    pub id: String,
    /// Neo4j label, for example `Host` or `Vulnerability`.
    pub kind: String,
    pub label: String,
    pub severity: Option<Severity>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    /// Neo4j relationship type, for example `HAS_VULN`.
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AttackGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct GraphView {
    pub graph: AttackGraph,
    pub captured_at: Option<String>,
    /// Set when Neo4j could not be read and `graph` is the stored copy.
    pub stale_reason: Option<String>,
}
