//! Findings across all engagements, with full-text search.

use super::{Db, new_id, now, timestamp};
use crate::error::AppResult;
use crate::findings::Discovered;
use crate::model::{AttackGraph, DailyFindings, Finding, FindingFilter, FindingSource, Severity, SeverityCount};

const MAX_RESULTS: i64 = 1_000;

/// Inserts new findings and refreshes known ones. Returns how many are new.
pub async fn upsert(db: &Db, engagement_id: &str, found: &[Discovered]) -> AppResult<usize> {
    let mut tx = db.write().await?;
    let mut added = 0;
    for finding in found {
        let id = new_id();
        let seen = now();
        let first_seen = finding.found_at.map(timestamp).unwrap_or_else(|| seen.clone());
        let stored_id = sqlx::query_scalar!(
            r#"INSERT INTO findings
                (id, engagement_id, source, source_key, title, severity, kind, asset, description,
                 evidence, remediation, cwe, cve, verification, first_seen, last_seen)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (engagement_id, source, source_key) DO UPDATE SET
                title = excluded.title, severity = excluded.severity, kind = excluded.kind,
                asset = excluded.asset, description = excluded.description,
                evidence = excluded.evidence, remediation = excluded.remediation,
                cwe = excluded.cwe, cve = excluded.cve, verification = excluded.verification,
                last_seen = excluded.last_seen
             RETURNING id AS "id!""#,
            id,
            engagement_id,
            finding.source,
            finding.source_key,
            finding.title,
            finding.severity,
            finding.kind,
            finding.asset,
            finding.description,
            finding.evidence,
            finding.remediation,
            finding.cwe,
            finding.cve,
            finding.verification,
            first_seen,
            seen,
        )
        .fetch_one(&mut *tx)
        .await?;
        added += usize::from(stored_id == id);
    }
    tx.commit().await?;
    Ok(added)
}

pub async fn search(db: &Db, filter: &FindingFilter) -> AppResult<Vec<Finding>> {
    let query = fts_query(&filter.query);
    let severities = serde_json::to_string(&filter.severities)?;
    let any_severity = filter.severities.is_empty();
    Ok(sqlx::query_as!(
        Finding,
        r#"SELECT f.id, f.engagement_id, e.scope_name AS engagement_name,
                  f.source AS "source: FindingSource", f.title, f.severity AS "severity: Severity",
                  f.kind, f.asset, f.description, f.evidence, f.remediation, f.cwe, f.cve,
                  f.verification, f.first_seen, f.last_seen
             FROM findings f JOIN engagements e ON e.id = f.engagement_id
            WHERE (?1 IS NULL OR f.rowid IN (SELECT rowid FROM findings_fts WHERE findings_fts MATCH ?1))
              AND (?2 OR f.severity IN (SELECT value FROM json_each(?3)))
              AND (?4 IS NULL OR f.engagement_id = ?4)
            ORDER BY CASE f.severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1 WHEN 'medium' THEN 2
                                     WHEN 'low' THEN 3 ELSE 4 END, f.first_seen DESC
            LIMIT ?5"#,
        query,
        any_severity,
        severities,
        filter.engagement_id,
        MAX_RESULTS,
    )
    .fetch_all(db.pool())
    .await?)
}

/// Turns what the operator typed into a prefix search. Every word is quoted,
/// so FTS operators in the input are matched literally.
fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|word| word.replace('"', ""))
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(|word| format!("\"{word}\"*"))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

pub async fn count_by_severity(db: &Db) -> AppResult<Vec<SeverityCount>> {
    Ok(sqlx::query_as!(
        SeverityCount,
        r#"SELECT severity AS "severity: Severity", COUNT(*) AS "count!: i64" FROM findings GROUP BY severity"#,
    )
    .fetch_all(db.pool())
    .await?)
}

pub async fn per_day(db: &Db, since_day: &str) -> AppResult<Vec<DailyFindings>> {
    Ok(sqlx::query_as!(
        DailyFindings,
        r#"SELECT substr(first_seen, 1, 10) AS "day!: String", severity AS "severity: Severity",
                  COUNT(*) AS "count!: i64"
             FROM findings WHERE first_seen >= ? GROUP BY 1, 2 ORDER BY 1"#,
        since_day,
    )
    .fetch_all(db.pool())
    .await?)
}

pub async fn save_graph(db: &Db, engagement_id: &str, graph: &AttackGraph) -> AppResult<()> {
    let json = serde_json::to_string(graph)?;
    let at = now();
    sqlx::query!(
        "INSERT INTO graph_snapshots (engagement_id, graph, captured_at) VALUES (?, ?, ?)
         ON CONFLICT (engagement_id) DO UPDATE SET graph = excluded.graph, captured_at = excluded.captured_at",
        engagement_id,
        json,
        at,
    )
    .execute(db.pool())
    .await?;
    Ok(())
}

pub async fn load_graph(db: &Db, engagement_id: &str) -> AppResult<Option<(AttackGraph, String)>> {
    let row = sqlx::query!("SELECT graph, captured_at FROM graph_snapshots WHERE engagement_id = ?", engagement_id)
        .fetch_optional(db.pool())
        .await?;
    row.map(|row| Ok((serde_json::from_str(&row.graph)?, row.captured_at))).transpose()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db::{engagements, testing};
    use crate::model::{ModelProfile, NewEngagement, ScanMode};

    async fn engagement(db: &Db) -> String {
        let scope = testing::scope(db, "Lab", "10.0.0.5").await;
        let input = NewEngagement {
            scope_id: scope.id.clone(),
            goal: "g".into(),
            model_profile: ModelProfile::Eco,
            scan_mode: ScanMode::Quick,
        };
        let mut tx = db.write().await.unwrap();
        let id = engagements::insert(&mut tx, &scope, "lab-one", &input).await.unwrap().id;
        tx.commit().await.unwrap();
        id
    }

    fn found(key: &str, title: &str, severity: Severity) -> Discovered {
        Discovered {
            source: FindingSource::Workspace,
            source_key: key.into(),
            title: title.into(),
            severity,
            kind: "Vulnerability".into(),
            asset: "10.0.0.5:8080".into(),
            description: "Reachable without \"auth\"".into(),
            ..Discovered::default()
        }
    }

    async fn titles(db: &Db, query: &str, severities: &[Severity]) -> Vec<String> {
        let filter = FindingFilter { query: query.into(), severities: severities.to_vec(), engagement_id: None };
        search(db, &filter).await.unwrap().into_iter().map(|f| f.title).collect()
    }

    #[tokio::test]
    async fn upserts_searches_and_filters() {
        let (db, _dir) = testing::db().await;
        let id = engagement(&db).await;
        let first = [
            found("FIND-001", "SQL injection in login", Severity::High),
            found("FIND-002", "Remote code execution", Severity::Critical),
            found("FIND-003", "Verbose banner", Severity::Info),
        ];
        assert_eq!(upsert(&db, &id, &first).await.unwrap(), 3);
        // The same finding, re-rated: updated in place and re-indexed.
        assert_eq!(upsert(&db, &id, &[found("FIND-003", "Version banner", Severity::Low)]).await.unwrap(), 0);

        assert_eq!(titles(&db, "", &[]).await, ["Remote code execution", "SQL injection in login", "Version banner"]);
        assert_eq!(titles(&db, "inject", &[]).await, ["SQL injection in login"]);
        assert_eq!(titles(&db, "verbose", &[]).await, Vec::<String>::new());
        assert_eq!(
            titles(&db, "", &[Severity::Low, Severity::Critical]).await,
            ["Remote code execution", "Version banner"]
        );
        assert_eq!(titles(&db, "10.0.0.5 banner", &[]).await, ["Version banner"]);
        let counts = count_by_severity(&db).await.unwrap();
        assert_eq!(counts.iter().map(|c| c.count).sum::<i64>(), 3);
        assert_eq!(per_day(&db, "2000-01-01").await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn search_syntax_is_never_interpreted() {
        let (db, _dir) = testing::db().await;
        let id = engagement(&db).await;
        upsert(&db, &id, &[found("a", "SQL injection", Severity::High)]).await.unwrap();
        for query in ["\"", "*", "NOT", "title:sql OR", "(", "a AND", "^", "NEAR(", "'; DROP TABLE findings; --"] {
            titles(&db, query, &[]).await;
        }
        assert_eq!(titles(&db, "\"sql", &[]).await, ["SQL injection"]);
    }
}
