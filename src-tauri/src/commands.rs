//! The complete surface the UI can reach. Commands stay thin: rules live in the
//! modules they call, so that they hold whatever the UI sends.

use std::sync::Arc;

use chrono::{Duration, Utc};
use serde_json::json;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

use crate::db::audit::{self, Action, Event};
use crate::db::{engagements, findings, now, scopes, settings};
use crate::engagement::{Activity, ConnectionStatus, Preflight, Service};
use crate::error::{AppError, AppResult};
use crate::model::{
    AuditEntry, AuditVerification, DashboardSummary, Engagement, EngagementDetail, EngagementStatus, Finding,
    FindingFilter, GraphView, ModelProfile, NewEngagement, Phase, Scope, ScopeInput, Settings, TranscriptEntry,
};
use crate::report::{self, ReportData, ReportFormat};

type App<'a> = State<'a, Arc<Service>>;

const RECENT_ENGAGEMENTS: i64 = 6;
const CHART_DAYS: i64 = 30;
const AUDIT_PAGE: i64 = 100;

// Settings: the only place where targets are entered.

#[tauri::command]
pub async fn list_scopes(app: App<'_>) -> AppResult<Vec<Scope>> {
    scopes::list(app.db()).await
}

#[tauri::command]
pub async fn create_scope(app: App<'_>, input: ScopeInput) -> AppResult<Scope> {
    scopes::create(app.db(), app.operator(), input).await
}

#[tauri::command]
pub async fn update_scope(app: App<'_>, id: String, input: ScopeInput) -> AppResult<Scope> {
    scopes::update(app.db(), app.operator(), &id, input).await
}

#[tauri::command]
pub async fn set_scope_active(app: App<'_>, id: String, active: bool) -> AppResult<Scope> {
    scopes::set_active(app.db(), app.operator(), &id, active).await
}

#[tauri::command]
pub async fn delete_scope(app: App<'_>, id: String) -> AppResult<()> {
    scopes::delete(app.db(), app.operator(), &id).await
}

#[tauri::command]
pub async fn get_settings(app: App<'_>) -> AppResult<Settings> {
    settings::get(app.db()).await
}

#[tauri::command]
pub async fn save_settings(app: App<'_>, settings: Settings) -> AppResult<()> {
    settings::set(app.db(), app.operator(), &settings).await
}

#[tauri::command]
pub async fn list_audit(app: App<'_>, before: Option<i64>) -> AppResult<Vec<AuditEntry>> {
    audit::list(app.db(), before, AUDIT_PAGE).await
}

#[tauri::command]
pub async fn verify_audit(app: App<'_>) -> AppResult<AuditVerification> {
    audit::verify(app.db()).await
}

// Overview

#[tauri::command]
pub async fn connection_status(app: App<'_>) -> AppResult<ConnectionStatus> {
    Ok(app.connection_status().await)
}

#[tauri::command]
pub async fn dashboard(app: App<'_>) -> AppResult<DashboardSummary> {
    let db = app.db();
    let all = engagements::list(db).await?;
    let count = |wanted: fn(EngagementStatus) -> bool| {
        i64::try_from(all.iter().filter(|e| wanted(e.status)).count()).unwrap_or(i64::MAX)
    };
    let since = (Utc::now() - Duration::days(CHART_DAYS - 1)).format("%Y-%m-%d").to_string();
    let approved = scopes::list(db).await?.iter().filter(|scope| scope.active).count();
    Ok(DashboardSummary {
        active_engagements: count(|status| status.is_running() || status == EngagementStatus::Paused),
        awaiting_review: count(|status| matches!(status, EngagementStatus::PlanReady | EngagementStatus::PlanInput)),
        approved_scopes: i64::try_from(approved).unwrap_or(i64::MAX),
        findings_by_severity: findings::count_by_severity(db).await?,
        findings_over_time: findings::per_day(db, &since).await?,
        recent_engagements: engagements::recent(db, RECENT_ENGAGEMENTS).await?,
    })
}

// Engagements

#[tauri::command]
pub async fn list_engagements(app: App<'_>) -> AppResult<Vec<Engagement>> {
    engagements::list(app.db()).await
}

#[tauri::command]
pub async fn get_engagement(app: App<'_>, id: String) -> AppResult<EngagementDetail> {
    engagements::detail(app.db(), &id).await
}

#[tauri::command]
pub async fn preflight(app: App<'_>, scope_id: String, model_profile: ModelProfile) -> AppResult<Preflight> {
    app.preflight(&scope_id, model_profile).await
}

#[tauri::command]
pub async fn create_engagement(app: App<'_>, input: NewEngagement) -> AppResult<Engagement> {
    app.create(input).await
}

#[tauri::command]
pub async fn approve_and_execute(
    app: App<'_>,
    id: String,
    plan_digest: String,
    acknowledged: bool,
) -> AppResult<Engagement> {
    app.approve_and_execute(&id, &plan_digest, acknowledged).await
}

#[tauri::command]
pub async fn request_plan_changes(app: App<'_>, id: String, message: String) -> AppResult<()> {
    app.request_plan_changes(&id, &message).await
}

#[tauri::command]
pub async fn reject_plan(app: App<'_>, id: String) -> AppResult<()> {
    app.reject_plan(&id).await
}

#[tauri::command]
pub async fn pause_engagement(app: App<'_>, id: String) -> AppResult<()> {
    app.pause(&id).await
}

#[tauri::command]
pub async fn resume_engagement(app: App<'_>, id: String) -> AppResult<()> {
    app.resume(&id).await
}

#[tauri::command]
pub async fn stop_engagement(app: App<'_>, id: String) -> AppResult<()> {
    app.stop(&id).await
}

#[tauri::command]
pub async fn get_transcript(app: App<'_>, id: String, phase: Phase) -> AppResult<Vec<TranscriptEntry>> {
    engagements::transcript(app.db(), &id, phase).await
}

#[tauri::command]
pub async fn get_activity(app: App<'_>, id: String) -> AppResult<Activity> {
    app.activity(&id).await
}

// Findings and reports

#[tauri::command]
pub async fn search_findings(app: App<'_>, filter: FindingFilter) -> AppResult<Vec<Finding>> {
    findings::search(app.db(), &filter).await
}

#[tauri::command]
pub async fn sync_findings(app: App<'_>, id: String) -> AppResult<usize> {
    app.sync_findings(&id).await
}

#[tauri::command]
pub async fn get_graph(app: App<'_>, id: String) -> AppResult<GraphView> {
    app.graph(&id).await
}

#[tauri::command]
pub async fn preview_report(app: App<'_>, id: String) -> AppResult<String> {
    Ok(report::markdown(&report_blocks(&app, &id).await?.1))
}

/// Saves a report where the operator chooses. The dialog runs here, so the UI
/// never handles a file path. Returns the path, or `None` when cancelled.
#[tauri::command]
pub async fn export_report(
    handle: AppHandle,
    app: App<'_>,
    id: String,
    format: ReportFormat,
) -> AppResult<Option<String>> {
    let (name, blocks) = report_blocks(&app, &id).await?;
    let bytes = match format {
        ReportFormat::Markdown => report::markdown(&blocks).into_bytes(),
        ReportFormat::Pdf => report::pdf(&blocks)?,
    };
    let extension = format.extension();
    let (sender, receiver) = oneshot::channel();
    handle
        .dialog()
        .file()
        .set_title("Save report")
        .set_file_name(format!("{name}.{extension}"))
        .add_filter(extension.to_uppercase(), &[extension])
        .save_file(move |path| {
            // The receiver is only gone if the command itself was dropped.
            let _ = sender.send(path);
        });
    let Some(path) = receiver.await.ok().flatten() else { return Ok(None) };
    let path = path.into_path().map_err(|e| AppError::Report(e.to_string()))?;
    tokio::fs::write(&path, bytes).await?;
    audit::record(
        app.db(),
        app.operator(),
        Event {
            action: Action::ReportExported,
            engagement_id: Some(&id),
            scope_id: None,
            summary: format!("Exported a {} report", extension.to_uppercase()),
            detail: json!({ "path": path }),
        },
    )
    .await?;
    Ok(Some(path.display().to_string()))
}

async fn report_blocks(app: &Service, id: &str) -> AppResult<(String, Vec<report::Block>)> {
    let db = app.db();
    let detail = engagements::detail(db, id).await?;
    let filter = FindingFilter { engagement_id: Some(id.to_owned()), ..FindingFilter::default() };
    let found = findings::search(db, &filter).await?;
    let log = audit::for_engagement(db, id).await?;
    let generated_at = now();
    let blocks =
        report::build(&ReportData { detail: &detail, findings: &found, audit: &log, generated_at: &generated_at });
    let date = detail.engagement.created_at.get(..10).unwrap_or_default();
    let name: String = detail
        .engagement
        .scope_name
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    Ok((format!("report-{}-{date}", name.trim_matches('-')), blocks))
}
