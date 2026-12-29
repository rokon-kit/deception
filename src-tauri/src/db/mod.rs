//! SQLite persistence. All queries are checked against the schema at compile
//! time; multi-step writes take a connection so they can share a transaction.

pub mod audit;
pub mod engagements;
pub mod findings;
pub mod scopes;
pub mod settings;

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Sqlite, SqlitePool, Transaction};

use crate::error::AppResult;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Clone)]
pub struct Db {
    pool: SqlitePool,
}

impl Db {
    pub async fn open(path: &Path) -> AppResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new().max_connections(4).connect_with(options).await?;
        MIGRATOR.run(&pool).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Takes the write lock up front. The audit chain reads the last hash and
    /// then appends, so two writers must never interleave.
    pub async fn write(&self) -> AppResult<Transaction<'static, Sqlite>> {
        Ok(self.pool.begin_with("BEGIN IMMEDIATE").await?)
    }
}

/// RFC 3339 in UTC. Sorts chronologically as text.
pub fn timestamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn now() -> String {
    timestamp(Utc::now())
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub mod testing {
    use super::{Db, scopes};
    use crate::model::{Environment, Scope, ScopeInput};

    pub async fn db() -> (Db, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("test.db")).await.unwrap();
        (db, dir)
    }

    pub fn scope_input(name: &str, target: &str) -> ScopeInput {
        ScopeInput {
            name: name.into(),
            target: target.into(),
            environment: Environment::Lab,
            authorization_ref: "SOW-2026-014, signed by the lab owner".into(),
        }
    }

    pub async fn scope(db: &Db, name: &str, target: &str) -> Scope {
        scopes::create(db, "tester", scope_input(name, target)).await.unwrap()
    }
}
