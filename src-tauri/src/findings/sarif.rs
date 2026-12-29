//! Reads the SARIF 2.1.0 document from `decepticon_engagement_findings`.

use serde_json::Value;

use super::Discovered;
use crate::model::{FindingSource, Severity};

pub fn parse(document: &Value) -> Vec<Discovered> {
    let text =
        |value: &Value, pointer: &str| value.pointer(pointer).and_then(Value::as_str).unwrap_or_default().to_owned();
    let mut found = Vec::new();
    for run in document.get("runs").and_then(Value::as_array).into_iter().flatten() {
        let rules = run.pointer("/tool/driver/rules").and_then(Value::as_array);
        for (index, result) in run.get("results").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let rule_id = text(result, "/ruleId");
            let title = rules
                .into_iter()
                .flatten()
                .find(|rule| rule.get("id").and_then(Value::as_str) == Some(&rule_id))
                .map(|rule| text(rule, "/shortDescription/text"))
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| rule_id.clone());
            let id = text(result, "/properties/decepticon-finding-id");
            let classification = rule_id.trim_start_matches("decepticon/");
            found.push(Discovered {
                source: FindingSource::Mcp,
                source_key: if id.is_empty() { format!("{rule_id}#{index}") } else { id },
                title,
                severity: severity(result),
                asset: text(result, "/locations/0/physicalLocation/artifactLocation/uri"),
                description: text(result, "/message/text"),
                cwe: classification.strip_prefix("CWE-").map(|_| classification.to_owned()).unwrap_or_default(),
                cve: classification.strip_prefix("CVE-").map(|_| classification.to_owned()).unwrap_or_default(),
                ..Discovered::default()
            });
        }
    }
    found
}

/// `level` merges critical and high, so the numeric score decides. These are
/// the exact values of `_LEVEL_MAP` in `sarif_export.py`.
fn severity(result: &Value) -> Severity {
    let score = result
        .pointer("/properties/security-severity")
        .and_then(|score| score.as_f64().or_else(|| score.as_str()?.parse().ok()));
    match score {
        Some(score) if score >= 9.0 => Severity::Critical,
        Some(score) if score >= 7.0 => Severity::High,
        Some(score) if score >= 4.0 => Severity::Medium,
        Some(score) if score > 0.0 => Severity::Low,
        Some(_) => Severity::Info,
        None => match result.get("level").and_then(Value::as_str) {
            Some("error") => Severity::High,
            Some("note") => Severity::Low,
            Some("none") => Severity::Info,
            _ => Severity::Medium,
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_decepticons_export() {
        let found = parse(&json!({ "version": "2.1.0", "runs": [{
            "tool": { "driver": { "rules": [
                { "id": "decepticon/CWE-89", "shortDescription": { "text": "SQL injection" } },
            ]}},
            "results": [
                { "ruleId": "decepticon/CWE-89", "level": "error", "message": { "text": "In login" },
                  "properties": { "security-severity": "10.0", "decepticon-finding-id": "abc" },
                  "locations": [{ "physicalLocation": { "artifactLocation": { "uri": "app/login.py" } } }] },
                { "ruleId": "decepticon/CVE-2024-1", "level": "note", "message": { "text": "m" } },
            ],
        }]}));
        assert_eq!(found[0].title, "SQL injection");
        assert_eq!(found[0].severity, Severity::Critical);
        assert_eq!((found[0].source_key.as_str(), found[0].asset.as_str()), ("abc", "app/login.py"));
        assert_eq!((found[1].cve.as_str(), found[1].severity), ("CVE-2024-1", Severity::Low));
        assert!(parse(&json!({})).is_empty());
    }
}
