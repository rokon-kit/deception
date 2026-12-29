//! The Rules of Engagement file Decepticon enforces at runtime.

use chrono::{DateTime, Utc};
use serde_json::Value;

use super::Target;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeWindow {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

/// The parts of `plan/roe.json` that decide what Decepticon may touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoeSnapshot {
    pub in_scope: Vec<Target>,
    pub out_of_scope: Vec<String>,
    pub windows: Vec<TimeWindow>,
}

impl RoeSnapshot {
    /// Fails closed: anything that cannot be understood is an error, because an
    /// entry we skip is an entry Decepticon might still honour.
    pub fn parse(raw: &str) -> AppResult<Self> {
        let document: Value = serde_json::from_str(raw).map_err(|e| unreadable(&e.to_string()))?;
        let rules = document
            .get("machine_enforcement")
            .and_then(Value::as_object)
            .ok_or_else(|| unreadable("it has no machine_enforcement block"))?;

        let in_scope = entries(rules.get("in_scope"))?
            .iter()
            .map(|entry| {
                Target::parse_pattern(&host_of(entry))
                    .map_err(|_| unreadable(&format!("in-scope entry {entry:?} is not a host or range")))
            })
            .collect::<AppResult<Vec<_>>>()?;
        if in_scope.is_empty() {
            // Decepticon treats an empty allowlist as allow-by-default.
            return Err(unreadable("its in-scope list is empty"));
        }

        let windows = match rules.get("authorized_windows") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items.iter().map(window).collect::<AppResult<Vec<_>>>()?,
            Some(_) => return Err(unreadable("authorized_windows is not a list")),
        };

        Ok(Self { in_scope, out_of_scope: entries(rules.get("out_of_scope"))?, windows })
    }

    /// No windows means the RoE sets no time limit.
    pub fn is_open_at(&self, now: DateTime<Utc>) -> bool {
        self.windows.is_empty() || self.windows.iter().any(|w| w.start <= now && now <= w.end)
    }

    /// Whether the RoE lets Decepticon work on any part of `target`.
    pub fn permits(&self, target: &Target) -> bool {
        self.in_scope.iter().any(|rule| rule.covers(target) || target.covers(rule))
    }

    /// In-scope entries that none of `approved` covers.
    pub fn unapproved<'a>(&'a self, approved: &[Target]) -> Vec<&'a Target> {
        self.in_scope.iter().filter(|rule| !approved.iter().any(|scope| scope.covers(rule))).collect()
    }
}

fn unreadable(reason: &str) -> AppError {
    AppError::Blocked(format!("Decepticon's rules of engagement cannot be verified: {reason}."))
}

/// Entries are strings or `{"target": "..."}` objects.
fn entries(value: Option<&Value>) -> AppResult<Vec<String>> {
    let items = match value {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => return Err(unreadable("a scope list has the wrong type")),
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .or_else(|| item.get("target").and_then(Value::as_str))
                .map(str::to_owned)
                .ok_or_else(|| unreadable("a scope entry has the wrong type"))
        })
        .collect()
}

/// `https://host/` rules are enforced on the host alone.
fn host_of(entry: &str) -> String {
    let host = if entry.contains("://") { url::Url::parse(entry).ok() } else { None };
    host.and_then(|url| url.host_str().map(str::to_owned)).unwrap_or_else(|| entry.to_owned())
}

fn window(value: &Value) -> AppResult<TimeWindow> {
    let (start, end) = match value {
        Value::Array(pair) if pair.len() == 2 => (pair.first(), pair.get(1)),
        other => (other.get("start"), other.get("end")),
    };
    let parse = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
            .map(|at| at.with_timezone(&Utc))
            .ok_or_else(|| unreadable("an authorized window has an invalid date"))
    };
    Ok(TimeWindow { start: parse(start)?, end: parse(end)? })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const LAUNCHER_ROE: &str = r#"{
        "engagement_name": "lab-one",
        "machine_enforcement": {
            "in_scope": ["10.10.0.5", {"target": "https://app.example.com/", "type": "host"}],
            "out_of_scope": ["10.10.0.1"],
            "authorized_windows": [{"start": "2026-01-01T00:00:00Z", "end": "2026-01-08T00:00:00Z"}]
        }
    }"#;

    fn t(raw: &str) -> Target {
        Target::parse(raw).unwrap()
    }

    #[test]
    fn reads_the_launcher_format() {
        let roe = RoeSnapshot::parse(LAUNCHER_ROE).unwrap();
        assert_eq!(roe.in_scope, vec![t("10.10.0.5"), t("app.example.com")]);
        assert_eq!(roe.out_of_scope, vec!["10.10.0.1"]);
        assert!(roe.is_open_at("2026-01-02T00:00:00Z".parse().unwrap()));
        assert!(!roe.is_open_at("2026-01-09T00:00:00Z".parse().unwrap()));
    }

    #[test]
    fn finds_entries_nobody_approved() {
        let roe = RoeSnapshot::parse(LAUNCHER_ROE).unwrap();
        assert_eq!(roe.unapproved(&[t("10.10.0.0/24")]), vec![&t("app.example.com")]);
        assert!(roe.unapproved(&[t("10.10.0.0/24"), t("*.example.com")]).is_empty());
        assert!(roe.permits(&t("10.10.0.0/24")));
        assert!(!roe.permits(&t("10.10.0.6")));
    }

    #[test]
    fn fails_closed_on_anything_unclear() {
        for raw in [
            "",
            "{}",
            r#"{"machine_enforcement": []}"#,
            r#"{"machine_enforcement": {}}"#,
            r#"{"machine_enforcement": {"in_scope": []}}"#,
            r#"{"machine_enforcement": {"in_scope": "10.0.0.1"}}"#,
            r#"{"machine_enforcement": {"in_scope": [7]}}"#,
            r#"{"machine_enforcement": {"in_scope": ["*"]}}"#,
            r#"{"machine_enforcement": {"in_scope": ["10.0.0.1"], "authorized_windows": [{"start": "soon"}]}}"#,
        ] {
            assert!(RoeSnapshot::parse(raw).is_err(), "{raw}");
        }
    }
}
