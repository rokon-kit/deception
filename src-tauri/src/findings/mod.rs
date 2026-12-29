//! Collects findings from the three places Decepticon leaves them.
//!
//! 1. `findings/*.md` in the workspace, the canonical record.
//! 2. The Neo4j knowledge graph, which also yields the relationship graph.
//! 3. SARIF from `decepticon_engagement_findings`. In 2.2.2 that tool reads a
//!    path the installed stack does not mount, so it is usually empty.

mod graph;
mod neo4j;
mod sarif;
mod workspace;

pub use graph::{GraphSource, discovered as from_graph, view as graph_view};
#[cfg(test)]
pub use graph::{MockGraphSource, RawGraph};
pub use neo4j::Neo4jHttp;
pub use sarif::parse as from_sarif;
pub use workspace::parse as from_file;

use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::model::{FindingSource, Severity};

/// A finding as read from one source, before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovered {
    pub source: FindingSource,
    /// Stable within the source; identifies the finding on the next sync.
    pub source_key: String,
    pub title: String,
    pub severity: Severity,
    pub kind: String,
    pub asset: String,
    pub description: String,
    pub evidence: String,
    pub remediation: String,
    pub cwe: String,
    pub cve: String,
    pub verification: String,
    pub found_at: Option<DateTime<Utc>>,
}

impl Default for Discovered {
    fn default() -> Self {
        Self {
            source: FindingSource::Workspace,
            source_key: String::new(),
            title: String::new(),
            severity: Severity::Medium,
            kind: "Finding".into(),
            asset: String::new(),
            description: String::new(),
            evidence: String::new(),
            remediation: String::new(),
            cwe: String::new(),
            cve: String::new(),
            verification: "unverified".into(),
            found_at: None,
        }
    }
}

/// Keeps one record per finding when several sources report it. The richest
/// source wins: workspace, then Neo4j, then SARIF.
pub fn merge(mut found: Vec<Discovered>) -> Vec<Discovered> {
    found.sort_by_key(|finding| finding.source);
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(|finding| {
            let id = normalize(&finding.source_key);
            let title = normalize(&finding.title);
            // `insert` for both, so that either one matches later duplicates.
            let (new_id, new_title) = (seen.insert(id), seen.insert(title));
            new_id && new_title
        })
        .collect()
}

fn normalize(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: FindingSource, key: &str, title: &str) -> Discovered {
        Discovered { source, source_key: key.into(), title: title.into(), ..Discovered::default() }
    }

    #[test]
    fn merges_duplicates_and_prefers_the_workspace() {
        let merged = merge(vec![
            found(FindingSource::Mcp, "m1", "SQL Injection in login"),
            found(FindingSource::Neo4j, "vuln::sqli", "SQL injection in login!"),
            found(FindingSource::Neo4j, "FIND-002", "Different wording"),
            found(FindingSource::Neo4j, "vuln::xss", "Stored XSS"),
            found(FindingSource::Workspace, "FIND-001", "SQL injection in login"),
            found(FindingSource::Workspace, "FIND-002", "Open redirect"),
        ]);
        let keys: Vec<_> = merged.iter().map(|f| f.source_key.as_str()).collect();
        assert_eq!(keys, ["FIND-001", "FIND-002", "vuln::xss"]);
    }
}
