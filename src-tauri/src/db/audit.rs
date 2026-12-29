//! Append-only audit log.
//!
//! Triggers refuse updates and deletes. Each entry also hashes its predecessor,
//! so editing the file outside the application breaks the chain visibly.

use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqliteConnection;

use super::{Db, now};
use crate::error::AppResult;
use crate::model::{AuditEntry, AuditVerification};

const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ScopeCreated,
    ScopeUpdated,
    ScopeActivated,
    ScopeDeactivated,
    ScopeDeleted,
    SettingsUpdated,
    EngagementCreated,
    PlanGenerated,
    PlanChangesRequested,
    PlanRejected,
    PlanApproved,
    ExecutionStarted,
    ExecutionPaused,
    ExecutionResumed,
    ExecutionStopped,
    EngagementCompleted,
    EngagementFailed,
    Blocked,
    ReportExported,
}

impl Action {
    fn as_str(self) -> &'static str {
        match self {
            Self::ScopeCreated => "scope_created",
            Self::ScopeUpdated => "scope_updated",
            Self::ScopeActivated => "scope_activated",
            Self::ScopeDeactivated => "scope_deactivated",
            Self::ScopeDeleted => "scope_deleted",
            Self::SettingsUpdated => "settings_updated",
            Self::EngagementCreated => "engagement_created",
            Self::PlanGenerated => "plan_generated",
            Self::PlanChangesRequested => "plan_changes_requested",
            Self::PlanRejected => "plan_rejected",
            Self::PlanApproved => "plan_approved",
            Self::ExecutionStarted => "execution_started",
            Self::ExecutionPaused => "execution_paused",
            Self::ExecutionResumed => "execution_resumed",
            Self::ExecutionStopped => "execution_stopped",
            Self::EngagementCompleted => "engagement_completed",
            Self::EngagementFailed => "engagement_failed",
            Self::Blocked => "action_blocked",
            Self::ReportExported => "report_exported",
        }
    }
}

pub struct Event<'a> {
    pub action: Action,
    pub engagement_id: Option<&'a str>,
    pub scope_id: Option<&'a str>,
    pub summary: String,
    pub detail: Value,
}

/// Appends inside the caller's transaction, so an action and its record commit
/// together or not at all. The transaction must come from [`Db::write`].
pub async fn append(conn: &mut SqliteConnection, actor: &str, event: Event<'_>) -> AppResult<()> {
    let prev_hash = sqlx::query_scalar!("SELECT hash FROM audit_log ORDER BY seq DESC LIMIT 1")
        .fetch_optional(&mut *conn)
        .await?
        .unwrap_or_else(|| GENESIS.to_owned());
    let at = now();
    let action = event.action.as_str();
    let detail = event.detail.to_string();
    let hash = chain_hash(
        &prev_hash,
        &[
            Some(&at),
            Some(actor),
            Some(action),
            event.engagement_id,
            event.scope_id,
            Some(&event.summary),
            Some(&detail),
        ],
    );
    sqlx::query!(
        "INSERT INTO audit_log (at, actor, action, engagement_id, scope_id, summary, detail, prev_hash, hash)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        at,
        actor,
        action,
        event.engagement_id,
        event.scope_id,
        event.summary,
        detail,
        prev_hash,
        hash,
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Appends a single event in its own transaction.
pub async fn record(db: &Db, actor: &str, event: Event<'_>) -> AppResult<()> {
    let mut tx = db.write().await?;
    append(&mut tx, actor, event).await?;
    tx.commit().await?;
    Ok(())
}

/// Fields are length-prefixed so that no two different entries hash alike.
fn chain_hash(prev_hash: &str, fields: &[Option<&str>]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    for field in fields {
        match field {
            Some(value) => {
                hasher.update([1]);
                hasher.update((value.len() as u64).to_be_bytes());
                hasher.update(value.as_bytes());
            }
            None => hasher.update([0]),
        }
    }
    hex::encode(hasher.finalize())
}

/// Newest first. `before` pages backwards through older entries.
pub async fn list(db: &Db, before: Option<i64>, limit: i64) -> AppResult<Vec<AuditEntry>> {
    let before = before.unwrap_or(i64::MAX);
    let limit = limit.clamp(1, 500);
    Ok(sqlx::query_as!(
        AuditEntry,
        "SELECT seq, at, actor, action, engagement_id, scope_id, summary, detail, prev_hash, hash
           FROM audit_log WHERE seq < ? ORDER BY seq DESC LIMIT ?",
        before,
        limit,
    )
    .fetch_all(db.pool())
    .await?)
}

pub async fn for_engagement(db: &Db, engagement_id: &str) -> AppResult<Vec<AuditEntry>> {
    Ok(sqlx::query_as!(
        AuditEntry,
        "SELECT seq, at, actor, action, engagement_id, scope_id, summary, detail, prev_hash, hash
           FROM audit_log WHERE engagement_id = ? ORDER BY seq",
        engagement_id,
    )
    .fetch_all(db.pool())
    .await?)
}

pub async fn verify(db: &Db) -> AppResult<AuditVerification> {
    let entries = sqlx::query_as!(
        AuditEntry,
        "SELECT seq, at, actor, action, engagement_id, scope_id, summary, detail, prev_hash, hash
           FROM audit_log ORDER BY seq",
    )
    .fetch_all(db.pool())
    .await?;
    let mut expected_prev = GENESIS.to_owned();
    let mut first_bad_seq = None;
    for entry in &entries {
        let hash = chain_hash(
            &expected_prev,
            &[
                Some(&entry.at),
                Some(&entry.actor),
                Some(&entry.action),
                entry.engagement_id.as_deref(),
                entry.scope_id.as_deref(),
                Some(&entry.summary),
                Some(&entry.detail),
            ],
        );
        if entry.prev_hash != expected_prev || entry.hash != hash {
            first_bad_seq = Some(entry.seq);
            break;
        }
        expected_prev = hash;
    }
    Ok(AuditVerification {
        intact: first_bad_seq.is_none(),
        entries: i64::try_from(entries.len()).unwrap_or(i64::MAX),
        first_bad_seq,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::db::testing;

    fn event(summary: &str) -> Event<'static> {
        Event {
            action: Action::SettingsUpdated,
            engagement_id: None,
            scope_id: None,
            summary: summary.into(),
            detail: json!({ "n": summary }),
        }
    }

    #[tokio::test]
    async fn chains_entries_and_verifies() {
        let (db, _dir) = testing::db().await;
        for n in ["one", "two", "three"] {
            record(&db, "tester", event(n)).await.unwrap();
        }
        let entries = list(&db, None, 10).await.unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].summary, "three");
        assert_eq!(entries[0].prev_hash, entries[1].hash);
        assert_eq!(entries[2].prev_hash, GENESIS);
        assert_eq!(list(&db, Some(entries[1].seq), 10).await.unwrap().len(), 1);
        assert_eq!(verify(&db).await.unwrap(), AuditVerification { intact: true, entries: 3, first_bad_seq: None },);
    }

    #[tokio::test]
    async fn concurrent_appends_keep_one_chain() {
        let (db, _dir) = testing::db().await;
        let tasks: Vec<_> = (0..20)
            .map(|n| {
                let db = db.clone();
                tokio::spawn(async move { record(&db, "tester", event(&n.to_string())).await })
            })
            .collect();
        for task in tasks {
            task.await.unwrap().unwrap();
        }
        let result = verify(&db).await.unwrap();
        assert!(result.intact);
        assert_eq!(result.entries, 20);
    }

    #[tokio::test]
    async fn the_database_refuses_edits() {
        let (db, _dir) = testing::db().await;
        record(&db, "tester", event("one")).await.unwrap();
        for sql in ["UPDATE audit_log SET summary = 'x'", "DELETE FROM audit_log"] {
            let error = sqlx::query(sql).execute(db.pool()).await.unwrap_err();
            assert!(error.to_string().contains("append-only"), "{error}");
        }
    }

    #[tokio::test]
    async fn verification_finds_outside_tampering() {
        let (db, _dir) = testing::db().await;
        for n in ["one", "two", "three"] {
            record(&db, "tester", event(n)).await.unwrap();
        }
        // What someone with direct file access could do.
        sqlx::query("DROP TRIGGER audit_log_no_update").execute(db.pool()).await.unwrap();
        sqlx::query("UPDATE audit_log SET summary = 'edited' WHERE seq = 2").execute(db.pool()).await.unwrap();
        let result = verify(&db).await.unwrap();
        assert!(!result.intact);
        assert_eq!(result.first_bad_seq, Some(2));
    }
}
