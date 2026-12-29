//! Engagements, their plans, approvals and transcripts.

use sqlx::SqliteConnection;

use super::{Db, new_id, now};
use crate::error::{AppError, AppResult};
use crate::model::{
    Engagement, EngagementDetail, EngagementStatus, Environment, ModelProfile, NewEngagement, Phase, Plan,
    PlanApproval, PlanContent, ScanMode, Scope, TranscriptEntry,
};

macro_rules! select_engagements {
    ($tail:literal $(, $arg:expr)*) => {
        sqlx::query_as!(
            Engagement,
            r#"SELECT id, scope_id, scope_name, target, environment AS "environment: Environment",
                      authorization_ref, decepticon_name, goal,
                      model_profile AS "model_profile: ModelProfile", scan_mode AS "scan_mode: ScanMode",
                      status AS "status: EngagementStatus", status_note, planning_thread_id,
                      execution_thread_id, created_at, execution_started_at, finished_at
                 FROM engagements "# + $tail
            $(, $arg)*
        )
    };
}

pub async fn list(db: &Db) -> AppResult<Vec<Engagement>> {
    Ok(select_engagements!("ORDER BY created_at DESC").fetch_all(db.pool()).await?)
}

pub async fn recent(db: &Db, limit: i64) -> AppResult<Vec<Engagement>> {
    Ok(select_engagements!("ORDER BY created_at DESC LIMIT ?", limit).fetch_all(db.pool()).await?)
}

/// Engagements Decepticon may be working on right now.
pub async fn running(db: &Db) -> AppResult<Vec<Engagement>> {
    Ok(select_engagements!("WHERE status IN ('planning', 'executing') ORDER BY created_at")
        .fetch_all(db.pool())
        .await?)
}

/// An engagement that still occupies the stack. Decepticon binds one workspace
/// at a time, so two open engagements would overwrite each other's plan files.
pub async fn open_one(db: &Db) -> AppResult<Option<Engagement>> {
    Ok(select_engagements!(
        "WHERE status IN ('planning', 'plan_input', 'plan_ready', 'executing', 'paused')
         ORDER BY created_at LIMIT 1"
    )
    .fetch_optional(db.pool())
    .await?)
}

pub async fn get(conn: &mut SqliteConnection, id: &str) -> AppResult<Engagement> {
    select_engagements!("WHERE id = ?", id).fetch_optional(conn).await?.ok_or(AppError::NotFound("The engagement"))
}

pub async fn insert(
    conn: &mut SqliteConnection,
    scope: &Scope,
    decepticon_name: &str,
    input: &NewEngagement,
) -> AppResult<Engagement> {
    let id = new_id();
    let created_at = now();
    sqlx::query!(
        "INSERT INTO engagements
            (id, scope_id, scope_name, target, environment, authorization_ref, decepticon_name,
             goal, model_profile, scan_mode, status, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'planning', ?)",
        id,
        scope.id,
        scope.name,
        scope.target,
        scope.environment,
        scope.authorization_ref,
        decepticon_name,
        input.goal,
        input.model_profile,
        input.scan_mode,
        created_at,
    )
    .execute(&mut *conn)
    .await?;
    get(conn, &id).await
}

pub async fn set_status(
    conn: &mut SqliteConnection,
    id: &str,
    status: EngagementStatus,
    note: Option<&str>,
) -> AppResult<()> {
    let finished_at = matches!(
        status,
        EngagementStatus::Completed | EngagementStatus::Failed | EngagementStatus::Stopped | EngagementStatus::Rejected
    )
    .then(now);
    sqlx::query!(
        "UPDATE engagements SET status = ?, status_note = ?, finished_at = ? WHERE id = ?",
        status,
        note,
        finished_at,
        id,
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn set_planning_thread(conn: &mut SqliteConnection, id: &str, thread_id: &str) -> AppResult<()> {
    sqlx::query!("UPDATE engagements SET planning_thread_id = ? WHERE id = ?", thread_id, id).execute(conn).await?;
    Ok(())
}

pub async fn set_execution_thread(conn: &mut SqliteConnection, id: &str, thread_id: &str) -> AppResult<()> {
    let started_at = now();
    sqlx::query!(
        "UPDATE engagements SET execution_thread_id = ?, execution_started_at = ? WHERE id = ?",
        thread_id,
        started_at,
        id,
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn latest_plan(conn: &mut SqliteConnection, engagement_id: &str) -> AppResult<Option<Plan>> {
    let row = sqlx::query!(
        "SELECT id, revision, digest, content, created_at FROM plans
          WHERE engagement_id = ? ORDER BY revision DESC LIMIT 1",
        engagement_id,
    )
    .fetch_optional(conn)
    .await?;
    row.map(|row| {
        Ok(Plan {
            id: row.id,
            revision: row.revision,
            digest: row.digest,
            content: serde_json::from_str(&row.content)?,
            created_at: row.created_at,
        })
    })
    .transpose()
}

/// Stores the next plan revision. An earlier approval no longer applies to it.
pub async fn add_plan(
    conn: &mut SqliteConnection,
    engagement_id: &str,
    digest: &str,
    content: &PlanContent,
) -> AppResult<i64> {
    let revision = sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(revision), 0) + 1 AS "next!: i64" FROM plans WHERE engagement_id = ?"#,
        engagement_id,
    )
    .fetch_one(&mut *conn)
    .await?;
    let id = new_id();
    let content = serde_json::to_string(content)?;
    let created_at = now();
    sqlx::query!(
        "INSERT INTO plans (id, engagement_id, revision, digest, content, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        id,
        engagement_id,
        revision,
        digest,
        content,
        created_at,
    )
    .execute(conn)
    .await?;
    Ok(revision)
}

pub async fn approval(
    conn: &mut SqliteConnection,
    engagement_id: &str,
    digest: &str,
) -> AppResult<Option<PlanApproval>> {
    Ok(sqlx::query_as!(
        PlanApproval,
        "SELECT plan_digest, approved_by, statement, approved_at FROM plan_approvals
          WHERE engagement_id = ? AND plan_digest = ?",
        engagement_id,
        digest,
    )
    .fetch_optional(conn)
    .await?)
}

pub async fn approve_plan(
    conn: &mut SqliteConnection,
    engagement_id: &str,
    plan: &Plan,
    approved_by: &str,
    statement: &str,
) -> AppResult<()> {
    let id = new_id();
    let approved_at = now();
    sqlx::query!(
        "INSERT INTO plan_approvals (id, engagement_id, plan_id, plan_digest, approved_by, statement, approved_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        id,
        engagement_id,
        plan.id,
        plan.digest,
        approved_by,
        statement,
        approved_at,
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn detail(db: &Db, id: &str) -> AppResult<EngagementDetail> {
    let mut conn = db.pool().acquire().await?;
    let engagement = get(&mut conn, id).await?;
    let plan = latest_plan(&mut conn, id).await?;
    let approval = match &plan {
        Some(plan) => approval(&mut conn, id, &plan.digest).await?,
        None => None,
    };
    Ok(EngagementDetail { engagement, plan, approval })
}

pub async fn next_transcript_index(db: &Db, engagement_id: &str, phase: Phase) -> AppResult<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COALESCE(MAX(idx), -1) + 1 AS "next!: i64"
             FROM transcript_entries WHERE engagement_id = ? AND phase = ?"#,
        engagement_id,
        phase,
    )
    .fetch_one(db.pool())
    .await?)
}

pub async fn add_transcript(db: &Db, engagement_id: &str, entries: &[TranscriptEntry]) -> AppResult<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let mut tx = db.write().await?;
    for entry in entries {
        let tool_calls = serde_json::to_string(&entry.tool_calls)?;
        sqlx::query!(
            "INSERT OR IGNORE INTO transcript_entries
                (engagement_id, phase, idx, role, text, tool_calls, name, seen_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            engagement_id,
            entry.phase,
            entry.idx,
            entry.role,
            entry.text,
            tool_calls,
            entry.name,
            entry.seen_at,
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn transcript(db: &Db, engagement_id: &str, phase: Phase) -> AppResult<Vec<TranscriptEntry>> {
    sqlx::query!(
        "SELECT idx, role, text, tool_calls, name, seen_at FROM transcript_entries
          WHERE engagement_id = ? AND phase = ? ORDER BY idx",
        engagement_id,
        phase,
    )
    .fetch_all(db.pool())
    .await?
    .into_iter()
    .map(|row| {
        Ok(TranscriptEntry {
            phase,
            idx: row.idx,
            role: row.role,
            text: row.text,
            tool_calls: serde_json::from_str(&row.tool_calls)?,
            name: row.name,
            seen_at: row.seen_at,
        })
    })
    .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db::testing;

    async fn engagement(db: &Db) -> Engagement {
        let scope = testing::scope(db, "Lab", "10.0.0.5").await;
        let input = NewEngagement {
            scope_id: scope.id.clone(),
            goal: "Check the login flow".into(),
            model_profile: ModelProfile::Eco,
            scan_mode: ScanMode::Quick,
        };
        let mut tx = db.write().await.unwrap();
        let engagement = insert(&mut tx, &scope, "lab-one", &input).await.unwrap();
        tx.commit().await.unwrap();
        engagement
    }

    fn content(narrative: &str) -> PlanContent {
        PlanContent { narrative: narrative.into(), documents: vec![], published: false }
    }

    /// The gate must hold even if the service layer is bypassed entirely.
    #[tokio::test]
    async fn the_database_refuses_execution_without_a_current_approval() {
        let (db, _dir) = testing::db().await;
        let engagement = engagement(&db).await;
        let mut conn = db.pool().acquire().await.unwrap();
        let refused = |result: AppResult<()>| {
            let message = result.unwrap_err().to_string();
            assert!(message.contains("requires approval"), "{message}");
        };
        for status in [EngagementStatus::Executing, EngagementStatus::Paused, EngagementStatus::Completed] {
            refused(set_status(&mut conn, &engagement.id, status, None).await);
        }

        add_plan(&mut conn, &engagement.id, "d1", &content("one")).await.unwrap();
        refused(set_status(&mut conn, &engagement.id, EngagementStatus::Executing, None).await);

        let plan = latest_plan(&mut conn, &engagement.id).await.unwrap().unwrap();
        approve_plan(&mut conn, &engagement.id, &plan, "tester", "ok").await.unwrap();
        set_status(&mut conn, &engagement.id, EngagementStatus::PlanReady, None).await.unwrap();

        // A newer revision invalidates the older approval.
        add_plan(&mut conn, &engagement.id, "d2", &content("two")).await.unwrap();
        refused(set_status(&mut conn, &engagement.id, EngagementStatus::Executing, None).await);
        assert!(approve_plan(&mut conn, &engagement.id, &plan, "tester", "ok").await.is_err());

        let plan = latest_plan(&mut conn, &engagement.id).await.unwrap().unwrap();
        assert_eq!(plan.revision, 2);
        approve_plan(&mut conn, &engagement.id, &plan, "tester", "ok").await.unwrap();
        set_status(&mut conn, &engagement.id, EngagementStatus::Executing, None).await.unwrap();
    }

    #[tokio::test]
    async fn approvals_plans_and_scope_are_immutable() {
        let (db, _dir) = testing::db().await;
        let engagement = engagement(&db).await;
        let mut conn = db.pool().acquire().await.unwrap();
        add_plan(&mut conn, &engagement.id, "d1", &content("one")).await.unwrap();
        let plan = latest_plan(&mut conn, &engagement.id).await.unwrap().unwrap();
        approve_plan(&mut conn, &engagement.id, &plan, "tester", "ok").await.unwrap();
        drop(conn);
        for sql in [
            "UPDATE plans SET content = '{}'",
            "DELETE FROM plans",
            "UPDATE plan_approvals SET approved_by = 'x'",
            "DELETE FROM plan_approvals",
            "UPDATE engagements SET target = '10.0.0.6'",
        ] {
            assert!(sqlx::query(sql).execute(db.pool()).await.is_err(), "{sql}");
        }
    }

    #[tokio::test]
    async fn transcript_is_incremental_and_idempotent() {
        let (db, _dir) = testing::db().await;
        let engagement = engagement(&db).await;
        let entry = |idx| TranscriptEntry {
            phase: Phase::Planning,
            idx,
            role: "assistant".into(),
            text: format!("m{idx}"),
            tool_calls: vec!["task(recon)".into()],
            name: None,
            seen_at: now(),
        };
        add_transcript(&db, &engagement.id, &[entry(0), entry(1)]).await.unwrap();
        add_transcript(&db, &engagement.id, &[entry(1), entry(2)]).await.unwrap();
        assert_eq!(next_transcript_index(&db, &engagement.id, Phase::Planning).await.unwrap(), 3);
        assert_eq!(next_transcript_index(&db, &engagement.id, Phase::Execution).await.unwrap(), 0);
        let stored = transcript(&db, &engagement.id, Phase::Planning).await.unwrap();
        assert_eq!(stored.len(), 3);
        assert_eq!(stored[2].tool_calls, ["task(recon)"]);
    }
}
