//! Backend of the Decepticon Console desktop application.
//!
//! The backend owns every rule, the database and all communication with
//! Decepticon. The UI only calls the functions in [`commands`].

mod commands;
mod db;
mod engagement;
mod error;
mod findings;
mod mcp;
mod model;
mod process;
mod report;
mod scope;
mod stack;

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager};
use tracing_subscriber::EnvFilter;

use crate::db::Db;
use crate::engagement::{BackendEvent, EventSink, Service};
use crate::error::AppResult;
use crate::findings::Neo4jHttp;
use crate::mcp::{Client, StdioCaller};
use crate::stack::LocalStack;

/// The one event name the UI listens to.
const EVENT: &str = "backend-event";

struct WindowEvents(AppHandle);

impl EventSink for WindowEvents {
    fn emit(&self, event: BackendEvent) {
        if let Err(error) = self.0.emit(EVENT, event) {
            tracing::warn!(%error, "could not notify the window");
        }
    }
}

/// Audit entries name the operating-system user, which the UI cannot change.
fn operator() -> String {
    ["USER", "LOGNAME", "USERNAME"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "unknown".into())
}

async fn build_service(app: &AppHandle) -> AppResult<Service> {
    let directory = app.path().app_data_dir().map_err(|e| std::io::Error::other(e.to_string()))?;
    tokio::fs::create_dir_all(&directory).await?;
    let db = Db::open(&directory.join("console.db")).await?;
    Ok(Service::new(
        db,
        Arc::new(Client::new(StdioCaller::launcher())),
        Arc::new(LocalStack::from_env()),
        Arc::new(Neo4jHttp::new()?),
        Arc::new(WindowEvents(app.clone())),
        operator(),
    ))
}

/// Starts the application and returns when the last window closes.
pub fn run() -> tauri::Result<()> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,decepticon_console_lib=info"));
    tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let service = Arc::new(tauri::async_runtime::block_on(build_service(app.handle()))?);
            app.manage(Arc::clone(&service));
            tauri::async_runtime::spawn(engagement::monitor(service));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_scopes,
            commands::create_scope,
            commands::update_scope,
            commands::set_scope_active,
            commands::delete_scope,
            commands::get_settings,
            commands::save_settings,
            commands::list_audit,
            commands::verify_audit,
            commands::connection_status,
            commands::dashboard,
            commands::list_engagements,
            commands::get_engagement,
            commands::preflight,
            commands::create_engagement,
            commands::approve_and_execute,
            commands::request_plan_changes,
            commands::reject_plan,
            commands::pause_engagement,
            commands::resume_engagement,
            commands::stop_engagement,
            commands::get_transcript,
            commands::get_activity,
            commands::search_findings,
            commands::sync_findings,
            commands::get_graph,
            commands::preview_report,
            commands::export_report,
        ])
        .run(tauri::generate_context!())
}
