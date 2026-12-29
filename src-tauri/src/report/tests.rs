#![allow(clippy::unwrap_used)]

use super::layout::{Face, Fonts, Op, PAGE, paginate};
use super::*;
use crate::model::{Engagement, Environment, FindingSource, ModelProfile, Plan, PlanApproval, PlanContent, ScanMode};

fn engagement(status: EngagementStatus) -> Engagement {
    Engagement {
        id: "e1".into(),
        scope_id: "s1".into(),
        scope_name: "Billing staging".into(),
        target: "billing.staging.example.com".into(),
        environment: Environment::Staging,
        authorization_ref: "SOW-2026-014".into(),
        decepticon_name: "billing".into(),
        goal: "Check the login flow".into(),
        model_profile: ModelProfile::Eco,
        scan_mode: ScanMode::Standard,
        status,
        status_note: None,
        planning_thread_id: None,
        execution_thread_id: None,
        created_at: "2026-12-01T10:00:00Z".into(),
        execution_started_at: Some("2026-12-01T10:30:00Z".into()),
        finished_at: Some("2026-12-01T12:00:00Z".into()),
    }
}

fn finding(severity: Severity, title: &str) -> Finding {
    Finding {
        id: title.into(),
        engagement_id: "e1".into(),
        engagement_name: "Billing staging".into(),
        source: FindingSource::Workspace,
        title: title.into(),
        severity,
        kind: "Finding".into(),
        asset: "https://billing.staging.example.com/login".into(),
        description: "The user parameter reaches the query unescaped.".into(),
        evidence: "$ curl -s https://billing.staging.example.com/login\n    HTTP/1.1 500 Internal Server Error".into(),
        remediation: String::new(),
        cwe: "CWE-89".into(),
        cve: String::new(),
        verification: "verified".into(),
        first_seen: "2026-12-01T11:00:00Z".into(),
        last_seen: "2026-12-01T11:00:00Z".into(),
    }
}

fn blocks(status: EngagementStatus, findings: &[Finding]) -> Vec<Block> {
    let detail = EngagementDetail {
        engagement: engagement(status),
        plan: Some(Plan {
            id: "p".into(),
            revision: 2,
            digest: "ab".repeat(32),
            content: PlanContent {
                narrative: "Map the login flow, then test it.".into(),
                documents: vec![],
                published: true,
            },
            created_at: "2026-12-01T10:10:00Z".into(),
        }),
        approval: Some(PlanApproval {
            plan_digest: "ab".repeat(32),
            approved_by: "alice".into(),
            statement: "I reviewed plan revision 2.".into(),
            approved_at: "2026-12-01T10:29:00Z".into(),
        }),
    };
    let audit = [AuditEntry {
        seq: 1,
        at: "2026-12-01T10:29:00Z".into(),
        actor: "alice".into(),
        action: "plan_approved".into(),
        engagement_id: Some("e1".into()),
        scope_id: None,
        summary: "Approved plan revision 2".into(),
        detail: "{}".into(),
        prev_hash: String::new(),
        hash: String::new(),
    }];
    build(&ReportData { detail: &detail, findings, audit: &audit, generated_at: "2026-12-02T08:00:00Z" })
}

#[test]
fn markdown_lists_findings_by_severity_with_remediation() {
    let mut fixed = finding(Severity::Critical, "Remote code execution");
    fixed.remediation = "Upgrade to 4.2.".into();
    let text = markdown(&blocks(EngagementStatus::Completed, &[finding(Severity::Low, "Banner"), fixed]));
    assert!(text.contains("2 findings were recorded: 1 critical, 1 low."), "{text}");
    assert!(text.find("Remote code execution") < text.find("Banner"));
    assert!(text.contains("**Remediation**\n\nUpgrade to 4.2."), "{text}");
    assert!(
        text.contains("**Remediation (general guidance, not from Decepticon)**\n\nUse parameterized queries"),
        "{text}"
    );
    assert!(text.contains("- **Approved by:** alice"), "{text}");
}

#[test]
fn an_unfinished_or_rejected_engagement_never_reads_as_a_clean_result() {
    let rejected = markdown(&blocks(EngagementStatus::Rejected, &[]));
    assert!(rejected.contains("nothing was tested"), "{rejected}");
    let stopped = markdown(&blocks(EngagementStatus::Stopped, &[]));
    assert!(stopped.contains("stopped before it completed. No findings were recorded."), "{stopped}");
}

#[test]
fn pdf_layout_stays_on_the_page() {
    let mut long = finding(Severity::High, &"Very long title ".repeat(20));
    long.evidence = format!("{}\n\u{4f60}\u{597d}", "x".repeat(900));
    let many: Vec<_> = (0..30).map(|i| finding(Severity::Medium, &format!("Finding {i}"))).chain([long]).collect();
    let fonts = Fonts::load().unwrap();
    let pages = paginate(&blocks(EngagementStatus::Completed, &many), &fonts);
    assert!(pages.len() > 5);
    for op in pages.iter().flatten() {
        let (right, bottom) = match op {
            Op::Text { x, y, face, size, text, .. } => {
                assert_eq!(fonts.wrap(text, *face, *size, PAGE.0 - x - 40.0).len().max(1), 1, "overflows: {text}");
                (*x, *y)
            }
            Op::Rect { x, y, width, height, .. } => (x + width, y + height),
        };
        assert!(right <= PAGE.0 && bottom <= PAGE.1, "{op:?}");
    }
    let text = |c| pages.iter().flatten().any(|op| matches!(op, Op::Text { text, .. } if text.contains(c)));
    assert!(text("??") && !text("\u{4f60}"), "missing glyphs are replaced");
}

#[test]
fn wrapping_keeps_every_character() {
    let fonts = Fonts::load().unwrap();
    let url = format!("https://example.com/{}", "a".repeat(300));
    let lines = fonts.wrap(&format!("see {url} now"), Face::Regular, 10.0, 200.0);
    assert_eq!(lines.concat().replace(' ', ""), format!("see{url}now"));
}

#[test]
fn pdf_is_written() {
    let bytes = pdf(&blocks(
        EngagementStatus::Completed,
        &[finding(Severity::Critical, "SQL injection"), finding(Severity::Low, "Banner")],
    ))
    .unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    if let Some(path) = std::env::var_os("REPORT_SAMPLE") {
        std::fs::write(path, bytes).unwrap();
    }
}

/// The UI preview parses this file in its own tests, so the two stay in step.
/// Run with `UPDATE_GOLDEN=1` after an intended change.
#[test]
fn markdown_matches_the_sample_the_preview_is_tested_with() {
    let mut fixed = finding(Severity::Critical, "Reads *any* invoice | id=1 <b>");
    fixed.remediation = "Check the owner.\n- Return 404\n# not a heading".into();
    fixed.evidence = "```\nfenced\n```".into();
    let text = markdown(&blocks(EngagementStatus::Completed, &[fixed, finding(Severity::Low, "Banner")]));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/test/report-sample.md");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}
