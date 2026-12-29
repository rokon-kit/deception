//! Approved scopes. Every change is audited in the same transaction.

use serde_json::json;
use sqlx::SqliteConnection;

use super::audit::{self, Action, Event};
use super::{Db, new_id, now};
use crate::error::{AppError, AppResult};
use crate::model::{Environment, Scope, ScopeInput};
use crate::scope::{Target, TargetKind};

const MIN_AUTHORIZATION_CHARS: usize = 8;

pub async fn list(db: &Db) -> AppResult<Vec<Scope>> {
    Ok(sqlx::query_as!(
        Scope,
        r#"SELECT id, name, target, target_kind AS "target_kind: TargetKind",
                  environment AS "environment: Environment", authorization_ref,
                  added_by, date_added, active AS "active: bool"
             FROM approved_scopes ORDER BY active DESC, name COLLATE NOCASE"#,
    )
    .fetch_all(db.pool())
    .await?)
}

pub async fn get(conn: &mut SqliteConnection, id: &str) -> AppResult<Scope> {
    sqlx::query_as!(
        Scope,
        r#"SELECT id, name, target, target_kind AS "target_kind: TargetKind",
                  environment AS "environment: Environment", authorization_ref,
                  added_by, date_added, active AS "active: bool"
             FROM approved_scopes WHERE id = ?"#,
        id,
    )
    .fetch_optional(conn)
    .await?
    .ok_or(AppError::NotFound("The scope"))
}

/// Targets of every active scope.
pub async fn active_targets(db: &Db) -> AppResult<Vec<Target>> {
    sqlx::query_scalar!("SELECT target FROM approved_scopes WHERE active = 1")
        .fetch_all(db.pool())
        .await?
        .iter()
        .map(|target| Target::parse(target))
        .collect()
}

pub async fn create(db: &Db, actor: &str, input: ScopeInput) -> AppResult<Scope> {
    let (input, target) = validate(input)?;
    let id = new_id();
    let date_added = now();
    let (target_text, kind) = (target.to_string(), target.kind());
    let mut tx = db.write().await?;
    check_name_is_free(&mut tx, &input.name, &id).await?;
    sqlx::query!(
        "INSERT INTO approved_scopes
            (id, name, target, target_kind, environment, authorization_ref, added_by, date_added, active)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1)",
        id,
        input.name,
        target_text,
        kind,
        input.environment,
        input.authorization_ref,
        actor,
        date_added,
    )
    .execute(&mut *tx)
    .await?;
    let scope = get(&mut tx, &id).await?;
    append(&mut tx, actor, Action::ScopeCreated, &scope, json!({ "after": snapshot(&scope) })).await?;
    tx.commit().await?;
    Ok(scope)
}

pub async fn update(db: &Db, actor: &str, id: &str, input: ScopeInput) -> AppResult<Scope> {
    let (input, target) = validate(input)?;
    let (target_text, kind) = (target.to_string(), target.kind());
    let mut tx = db.write().await?;
    let before = get(&mut tx, id).await?;
    check_name_is_free(&mut tx, &input.name, id).await?;
    sqlx::query!(
        "UPDATE approved_scopes
            SET name = ?, target = ?, target_kind = ?, environment = ?, authorization_ref = ?
          WHERE id = ?",
        input.name,
        target_text,
        kind,
        input.environment,
        input.authorization_ref,
        id,
    )
    .execute(&mut *tx)
    .await?;
    let after = get(&mut tx, id).await?;
    let detail = json!({ "before": snapshot(&before), "after": snapshot(&after) });
    append(&mut tx, actor, Action::ScopeUpdated, &after, detail).await?;
    tx.commit().await?;
    Ok(after)
}

pub async fn set_active(db: &Db, actor: &str, id: &str, active: bool) -> AppResult<Scope> {
    let mut tx = db.write().await?;
    let before = get(&mut tx, id).await?;
    if before.active == active {
        return Ok(before);
    }
    sqlx::query!("UPDATE approved_scopes SET active = ? WHERE id = ?", active, id).execute(&mut *tx).await?;
    let after = get(&mut tx, id).await?;
    let action = if active { Action::ScopeActivated } else { Action::ScopeDeactivated };
    append(&mut tx, actor, action, &after, json!({})).await?;
    tx.commit().await?;
    Ok(after)
}

/// Only scopes no engagement ever used can be deleted; the rest are evidence.
pub async fn delete(db: &Db, actor: &str, id: &str) -> AppResult<()> {
    let mut tx = db.write().await?;
    let scope = get(&mut tx, id).await?;
    let used =
        sqlx::query_scalar!("SELECT COUNT(*) FROM engagements WHERE scope_id = ?", id).fetch_one(&mut *tx).await?;
    if used > 0 {
        return Err(AppError::Validation(
            "This scope has engagements, so it stays on record. Deactivate it instead.".into(),
        ));
    }
    sqlx::query!("DELETE FROM approved_scopes WHERE id = ?", id).execute(&mut *tx).await?;
    append(&mut tx, actor, Action::ScopeDeleted, &scope, json!({ "before": snapshot(&scope) })).await?;
    tx.commit().await?;
    Ok(())
}

fn validate(input: ScopeInput) -> AppResult<(ScopeInput, Target)> {
    let name = input.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::Validation("Give the scope a name of up to 80 characters.".into()));
    }
    let authorization_ref = input.authorization_ref.trim().to_owned();
    if authorization_ref.chars().count() < MIN_AUTHORIZATION_CHARS {
        return Err(AppError::Validation(
            "Say what authorizes this testing: a contract, ticket or written approval.".into(),
        ));
    }
    let target = Target::parse(&input.target)?;
    Ok((ScopeInput { name, authorization_ref, ..input }, target))
}

async fn check_name_is_free(conn: &mut SqliteConnection, name: &str, id: &str) -> AppResult<()> {
    let taken = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM approved_scopes WHERE name = ? COLLATE NOCASE AND id <> ?",
        name,
        id,
    )
    .fetch_one(conn)
    .await?;
    if taken > 0 {
        return Err(AppError::Validation(format!("Another scope is already named \"{name}\".")));
    }
    Ok(())
}

fn snapshot(scope: &Scope) -> serde_json::Value {
    json!({
        "name": scope.name,
        "target": scope.target,
        "environment": scope.environment,
        "authorization_ref": scope.authorization_ref,
        "active": scope.active,
    })
}

async fn append(
    conn: &mut SqliteConnection,
    actor: &str,
    action: Action,
    scope: &Scope,
    detail: serde_json::Value,
) -> AppResult<()> {
    let verb = match action {
        Action::ScopeCreated => "Added",
        Action::ScopeUpdated => "Edited",
        Action::ScopeActivated => "Activated",
        Action::ScopeDeactivated => "Deactivated",
        _ => "Deleted",
    };
    audit::append(
        conn,
        actor,
        Event {
            action,
            engagement_id: None,
            scope_id: Some(&scope.id),
            summary: format!("{verb} scope \"{}\" ({})", scope.name, scope.target),
            detail,
        },
    )
    .await
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db::testing;

    #[tokio::test]
    async fn create_normalizes_and_audits() {
        let (db, _dir) = testing::db().await;
        let scope = testing::scope(&db, "  Lab net ", "10.0.0.9/24").await;
        assert_eq!(scope.name, "Lab net");
        assert_eq!(scope.target, "10.0.0.0/24");
        assert_eq!(scope.target_kind, TargetKind::Cidr);
        assert_eq!(scope.added_by, "tester");
        assert!(scope.active);
        let log = audit::list(&db, None, 10).await.unwrap();
        assert_eq!(log[0].action, "scope_created");
        assert_eq!(log[0].scope_id.as_deref(), Some(scope.id.as_str()));
    }

    #[tokio::test]
    async fn rejects_missing_authorization_and_duplicate_names() {
        let (db, _dir) = testing::db().await;
        testing::scope(&db, "Lab", "10.0.0.1").await;
        let mut input = testing::scope_input("Other", "10.0.0.2");
        input.authorization_ref = "  ok ".into();
        assert!(matches!(create(&db, "t", input).await, Err(AppError::Validation(_))));
        let clash = create(&db, "t", testing::scope_input("LAB", "10.0.0.3")).await;
        assert!(matches!(clash, Err(AppError::Validation(_))));
        assert_eq!(list(&db).await.unwrap().len(), 1);
        assert_eq!(audit::list(&db, None, 10).await.unwrap().len(), 1, "refused edits leave no trace");
    }

    #[tokio::test]
    async fn update_deactivate_and_delete_are_audited() {
        let (db, _dir) = testing::db().await;
        let scope = testing::scope(&db, "Lab", "10.0.0.1").await;
        let updated = update(&db, "t", &scope.id, testing::scope_input("Lab", "10.0.0.2")).await.unwrap();
        assert_eq!(updated.target, "10.0.0.2");
        assert!(!set_active(&db, "t", &scope.id, false).await.unwrap().active);
        assert!(active_targets(&db).await.unwrap().is_empty());
        delete(&db, "t", &scope.id).await.unwrap();
        assert!(matches!(delete(&db, "t", &scope.id).await, Err(AppError::NotFound(_))));
        let actions: Vec<_> = audit::list(&db, None, 10).await.unwrap().into_iter().map(|e| e.action).collect();
        assert_eq!(actions, ["scope_deleted", "scope_deactivated", "scope_updated", "scope_created"]);
    }
}
