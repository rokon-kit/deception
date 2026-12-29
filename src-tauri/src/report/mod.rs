//! Engagement reports.
//!
//! [`build`] turns stored data into blocks; [`markdown`] and [`pdf`] render the
//! same blocks, so both formats always say the same thing.

mod advice;
mod layout;
mod markdown;
mod pdf;

pub use markdown::render as markdown;
pub use pdf::render as pdf;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{AuditEntry, EngagementDetail, EngagementStatus, Finding, Severity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ReportFormat {
    Markdown,
    Pdf,
}

impl ReportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Pdf => "pdf",
        }
    }
}

/// Text inside blocks is always plain. Much of it was written by an agent that
/// had just read hostile systems, so renderers escape it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Title(String),
    Heading(String),
    Finding { severity: Severity, title: String },
    Paragraph(String),
    Label(String),
    Fields(Vec<(String, String)>),
    Table { header: Vec<String>, rows: Vec<Vec<String>> },
    Code(String),
    Note(String),
}

pub struct ReportData<'a> {
    pub detail: &'a EngagementDetail,
    pub findings: &'a [Finding],
    pub audit: &'a [AuditEntry],
    pub generated_at: &'a str,
}

pub fn build(data: &ReportData<'_>) -> Vec<Block> {
    let engagement = &data.detail.engagement;
    let mut findings: Vec<&Finding> = data.findings.iter().collect();
    findings.sort_by(|a, b| b.severity.cmp(&a.severity).then_with(|| a.title.cmp(&b.title)));

    let mut blocks = vec![
        Block::Title(format!("Security report: {}", engagement.scope_name)),
        Block::Fields(vec![
            field("Target", &engagement.target),
            field("Authorization", &engagement.authorization_ref),
            field("Goal", &engagement.goal),
            field("Outcome", status_text(engagement.status)),
            field("Started", &when(engagement.execution_started_at.as_deref())),
            field("Finished", &when(engagement.finished_at.as_deref())),
            field(
                "Depth and models",
                &format!("{} scan, {} profile", scan(engagement), engagement.model_profile.as_str()),
            ),
            field("Generated", &when(Some(data.generated_at))),
        ]),
        Block::Heading("Summary".into()),
        Block::Paragraph(summary(engagement.status, &findings)),
    ];
    if let Some(note) = &engagement.status_note {
        blocks.push(Block::Paragraph(note.clone()));
    }
    blocks.push(Block::Note(
        "Findings were recorded by an autonomous agent. Confirm each one before acting on it, and do not read an \
         empty list as proof that the target is secure."
            .into(),
    ));

    if !findings.is_empty() {
        blocks.push(Block::Heading("Findings".into()));
        blocks.push(Block::Table {
            header: ["Severity", "Finding", "Where", "Verification"].map(Into::into).to_vec(),
            rows: findings
                .iter()
                .map(|f| {
                    vec![capitalize(f.severity.as_str()), f.title.clone(), or_dash(&f.asset), f.verification.clone()]
                })
                .collect(),
        });
        blocks.push(Block::Heading("Details and remediation".into()));
        blocks.extend(findings.iter().flat_map(|finding| details(finding)));
    }

    blocks.push(Block::Heading("Authorization and approval".into()));
    match &data.detail.approval {
        Some(approval) => blocks.push(Block::Fields(vec![
            field("Approved by", &approval.approved_by),
            field("Approved at", &when(Some(&approval.approved_at))),
            field("Statement", &approval.statement),
            field("Plan SHA-256", &approval.plan_digest),
        ])),
        None => blocks.push(Block::Paragraph("No plan was approved, so nothing was executed.".into())),
    }
    if let Some(plan) = data.detail.plan.as_ref().filter(|plan| !plan.content.narrative.is_empty()) {
        blocks.push(Block::Label(format!("Plan summary (revision {})", plan.revision)));
        blocks.push(Block::Paragraph(plan.content.narrative.clone()));
    }

    blocks.push(Block::Heading("Timeline".into()));
    blocks.push(Block::Table {
        header: ["Time", "By", "Event"].map(Into::into).to_vec(),
        rows: data.audit.iter().map(|e| vec![when(Some(&e.at)), e.actor.clone(), e.summary.clone()]).collect(),
    });
    blocks
}

fn details(finding: &Finding) -> Vec<Block> {
    let mut blocks = vec![Block::Finding { severity: finding.severity, title: finding.title.clone() }];
    let fields: Vec<_> = [
        ("Where", &finding.asset),
        ("CWE", &finding.cwe),
        ("CVE", &finding.cve),
        ("Verification", &finding.verification),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(name, value)| field(name, value))
    .collect();
    blocks.push(Block::Fields(fields));
    if !finding.description.is_empty() {
        blocks.push(Block::Paragraph(finding.description.clone()));
    }
    if !finding.evidence.is_empty() {
        blocks.push(Block::Label("Evidence".into()));
        blocks.push(Block::Code(finding.evidence.clone()));
    }
    if finding.remediation.is_empty() {
        blocks.push(Block::Label("Remediation (general guidance, not from Decepticon)".into()));
        blocks.push(Block::Paragraph(advice::general(&finding.cwe, &finding.cve).into()));
    } else {
        blocks.push(Block::Label("Remediation".into()));
        blocks.push(Block::Paragraph(finding.remediation.clone()));
    }
    blocks
}

fn summary(status: EngagementStatus, findings: &[&Finding]) -> String {
    let outcome = match status {
        EngagementStatus::Completed => "Decepticon completed the approved plan",
        EngagementStatus::Stopped => "The engagement was stopped before it completed",
        EngagementStatus::Failed => "The engagement failed before it completed",
        EngagementStatus::Rejected => return "The plan was rejected, so nothing was tested.".into(),
        EngagementStatus::Planning | EngagementStatus::PlanInput | EngagementStatus::PlanReady => {
            return "The engagement is still being planned. Nothing was tested.".into();
        }
        EngagementStatus::Executing | EngagementStatus::Paused => {
            "The engagement is still open, so this report is partial"
        }
    };
    if findings.is_empty() {
        return format!("{outcome}. No findings were recorded.");
    }
    let counts: Vec<_> = Severity::DESCENDING
        .into_iter()
        .filter_map(|severity| {
            let count = findings.iter().filter(|f| f.severity == severity).count();
            (count > 0).then(|| format!("{count} {}", severity.as_str()))
        })
        .collect();
    let noun = if findings.len() == 1 { "finding was" } else { "findings were" };
    format!("{outcome}. {} {noun} recorded: {}.", findings.len(), counts.join(", "))
}

fn status_text(status: EngagementStatus) -> &'static str {
    match status {
        EngagementStatus::Planning => "Planning",
        EngagementStatus::PlanInput => "Waiting for the operator",
        EngagementStatus::PlanReady => "Waiting for plan review",
        EngagementStatus::Rejected => "Plan rejected",
        EngagementStatus::Executing => "Running",
        EngagementStatus::Paused => "Paused",
        EngagementStatus::Completed => "Completed",
        EngagementStatus::Failed => "Failed",
        EngagementStatus::Stopped => "Stopped",
    }
}

fn scan(engagement: &crate::model::Engagement) -> &'static str {
    match engagement.scan_mode {
        crate::model::ScanMode::Quick => "Quick",
        crate::model::ScanMode::Standard => "Standard",
        crate::model::ScanMode::Deep => "Deep",
    }
}

fn field(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), or_dash(value))
}

fn or_dash(value: &str) -> String {
    if value.is_empty() { "-".into() } else { value.to_owned() }
}

fn when(at: Option<&str>) -> String {
    at.and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
        .map_or_else(|| "-".into(), |at| at.format("%Y-%m-%d %H:%M UTC").to_string())
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
