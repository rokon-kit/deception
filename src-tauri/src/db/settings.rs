use serde_json::json;

use super::Db;
use super::audit::{self, Action, Event};
use crate::error::AppResult;
use crate::model::Settings;

const KEY: &str = "preferences";

pub async fn get(db: &Db) -> AppResult<Settings> {
    let stored = sqlx::query_scalar!("SELECT value FROM settings WHERE key = ?", KEY).fetch_optional(db.pool()).await?;
    // Preferences are not safety relevant, so an unreadable value falls back.
    Ok(stored.and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default())
}

pub async fn set(db: &Db, actor: &str, settings: &Settings) -> AppResult<()> {
    let value = serde_json::to_string(settings)?;
    let mut tx = db.write().await?;
    sqlx::query!(
        "INSERT INTO settings (key, value) VALUES (?, ?)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        KEY,
        value,
    )
    .execute(&mut *tx)
    .await?;
    audit::append(
        &mut tx,
        actor,
        Event {
            action: Action::SettingsUpdated,
            engagement_id: None,
            scope_id: None,
            summary: "Changed the default run settings".into(),
            detail: json!(settings),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db::testing;
    use crate::model::{ModelProfile, ScanMode};

    #[tokio::test]
    async fn round_trips_with_defaults() {
        let (db, _dir) = testing::db().await;
        assert_eq!(get(&db).await.unwrap(), Settings::default());
        let changed = Settings { default_model_profile: ModelProfile::Test, default_scan_mode: ScanMode::Quick };
        set(&db, "t", &changed).await.unwrap();
        assert_eq!(get(&db).await.unwrap(), changed);
    }
}
