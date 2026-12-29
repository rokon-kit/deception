//! Parses canonical finding documents.
//!
//! Decepticon 2.2.2 writes `FIND-001.md` or `high_01_slug.md`, both Markdown
//! with YAML frontmatter (`skills/shared/finding-protocol/SKILL.md`).

use serde_norway::{Mapping, Value};

use super::Discovered;
use crate::model::{FindingSource, Severity};
use crate::stack::WorkspaceFile;

/// Returns `None` for files that are not findings, and for results Decepticon
/// itself marked as refuted or negative.
pub fn parse(file: &WorkspaceFile) -> Option<Discovered> {
    let stem = file.name.strip_suffix(".md")?;
    let named_severity = stem.split_once('_').and_then(|(first, _)| Severity::parse(first));
    let is_legacy = stem.starts_with("FIND-");
    if !is_legacy && matches!(named_severity, None | Some(Severity::Info)) {
        return None;
    }

    let (meta, body) = split_frontmatter(&file.text);
    if text(&meta, &["result_kind"]).is_some_and(|kind| kind != "vulnerability")
        || text(&meta, &["verification_status"]).as_deref() == Some("false_positive")
    {
        return None;
    }

    let title = text(&meta, &["title"]).or_else(|| heading(body)).unwrap_or_else(|| stem.replace(['_', '-'], " "));
    Some(Discovered {
        source: FindingSource::Workspace,
        source_key: text(&meta, &["id"]).unwrap_or_else(|| stem.to_owned()),
        title,
        severity: text(&meta, &["severity"])
            .and_then(|raw| Severity::parse(&raw))
            .or(named_severity)
            .unwrap_or(Severity::Medium),
        kind: "Finding".into(),
        asset: text(&meta, &["affected_target", "location"]).map(|raw| locator(&raw)).unwrap_or_default(),
        description: section(body, &["description", "summary"]).unwrap_or_default(),
        evidence: section(body, &["evidence", "steps to reproduce", "proof"]).unwrap_or_default(),
        remediation: section(body, &["remediation", "recommendation", "mitigation", "fix"]).unwrap_or_default(),
        cwe: text(&meta, &["cwe"]).unwrap_or_default(),
        cve: text(&meta, &["cve"]).unwrap_or_default(),
        verification: text(&meta, &["verification_status", "confidence"]).unwrap_or_else(|| "unverified".into()),
        found_at: Some(file.modified),
    })
}

fn split_frontmatter(raw: &str) -> (Mapping, &str) {
    let Some(rest) = raw.strip_prefix("---").and_then(|rest| rest.split_once('\n')).map(|(_, rest)| rest) else {
        return (Mapping::new(), raw);
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            let yaml = rest.get(..offset).unwrap_or_default();
            let body = rest.get(offset + line.len()..).unwrap_or_default();
            // Agents write invalid YAML now and then; the body is still useful.
            return (serde_norway::from_str(yaml).unwrap_or_default(), body);
        }
        offset += line.len();
    }
    (Mapping::new(), raw)
}

/// First non-empty value among `keys`; lists are joined.
fn text(meta: &Mapping, keys: &[&str]) -> Option<String> {
    fn scalar(value: &Value) -> Option<String> {
        match value {
            Value::String(s) => Some(s.trim().to_owned()),
            Value::Number(n) => Some(n.to_string()),
            Value::Sequence(items) => Some(items.iter().filter_map(scalar).collect::<Vec<_>>().join(", ")),
            _ => None,
        }
    }
    keys.iter().filter_map(|key| meta.get(*key)).filter_map(scalar).find(|value| !value.is_empty())
}

/// Drops the outer scheme of a typed locator: `http:https://x` -> `https://x`.
fn locator(raw: &str) -> String {
    const SCHEMES: [&str; 8] = ["http", "net", "code", "pkg", "cloud", "identity", "mobile", "device"];
    match raw.split_once(':') {
        Some((scheme, value)) if SCHEMES.contains(&scheme) && !value.starts_with("//") => value.to_owned(),
        _ => raw.to_owned(),
    }
}

fn heading(body: &str) -> Option<String> {
    let title = body.lines().find_map(|line| line.strip_prefix("# "))?.trim();
    // `# [CRITICAL] Title` -> `Title`
    let title = title.strip_prefix('[').and_then(|rest| rest.split_once(']')).map_or(title, |(_, rest)| rest.trim());
    (!title.is_empty()).then(|| title.to_owned())
}

/// Text under the first `##` heading that starts with one of `names`.
fn section(body: &str, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        let mut lines = body.lines();
        lines
            .by_ref()
            .find(|line| line.strip_prefix("## ").is_some_and(|title| title.trim().to_lowercase().starts_with(name)))?;
        let mut fenced = false;
        let text = lines
            .take_while(|line| {
                fenced ^= line.trim_start().starts_with("```");
                // A `# comment` inside a code block does not end the section.
                fenced || !(line.starts_with("## ") || line.starts_with("# "))
            })
            .collect::<Vec<_>>()
            .join("\n");
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn file(name: &str, text: &str) -> WorkspaceFile {
        WorkspaceFile { name: name.into(), text: text.into(), modified: Utc::now() }
    }

    const CANONICAL: &str = r#"---
id: FIND-001
severity: critical
result_kind: vulnerability
verification_status: verified
title: "SQL injection in login"
cwe: CWE-89
location: http:https://app.example.com/login
---

## Description
The `user` parameter reaches the query unescaped.

## Evidence
```bash
# not a heading
curl https://app.example.com/login
```

## Remediation
Use parameterized queries.
"#;

    #[test]
    fn parses_the_canonical_document() {
        let found = parse(&file("FIND-001.md", CANONICAL)).unwrap();
        assert_eq!(found.source_key, "FIND-001");
        assert_eq!(found.severity, Severity::Critical);
        assert_eq!(found.title, "SQL injection in login");
        assert_eq!(found.asset, "https://app.example.com/login");
        assert_eq!(found.cwe, "CWE-89");
        assert_eq!(found.verification, "verified");
        assert_eq!(found.remediation, "Use parameterized queries.");
        assert!(found.evidence.contains("# not a heading\ncurl"), "{}", found.evidence);
    }

    #[test]
    fn reads_the_versioned_name_and_exploit_template() {
        let text = "---\nseverity: HIGH\naffected_target: \"WEB01 (10.0.0.5)\"\nmitre: [T1003.001]\n---\n\n# [HIGH] Dump of LSASS\n";
        let found = parse(&file("high_01_lsass-dump.md", text)).unwrap();
        assert_eq!((found.title.as_str(), found.severity), ("Dump of LSASS", Severity::High));
        assert_eq!(found.asset, "WEB01 (10.0.0.5)");
        assert_eq!(found.source_key, "high_01_lsass-dump");
    }

    #[test]
    fn survives_missing_or_broken_frontmatter() {
        assert_eq!(
            parse(&file("medium_02_open-redirect.md", "no frontmatter")).unwrap().title,
            "medium 02 open redirect"
        );
        let broken = parse(&file("FIND-009.md", "---\ntitle: [unclosed\n---\n# Real title\n")).unwrap();
        assert_eq!(broken.title, "Real title");
        assert!(parse(&file("FIND-010.md", "---\nnever closed")).is_some());
    }

    #[test]
    fn skips_everything_that_is_not_a_standing_vulnerability() {
        for (name, text) in [
            ("info_observations-and-negative-results.md", ""),
            ("notes.md", ""),
            ("FIND-002.md", "---\nverification_status: false_positive\n---\n"),
            ("FIND-003.md", "---\nresult_kind: negative_result\n---\n"),
        ] {
            assert!(parse(&file(name, text)).is_none(), "{name}");
        }
    }
}
