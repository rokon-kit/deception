//! The knowledge graph, independent of how it is fetched.
//!
//! Labels and relationship types follow `decepticon_core/types/kg.py`.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::DateTime;
use serde_json::{Map, Value};

use super::Discovered;
use crate::error::AppResult;
use crate::model::{AttackGraph, FindingSource, GraphEdge, GraphNode, Severity};

/// Node labels that are findings in their own right.
const FINDING_KINDS: [&str; 3] = ["Vulnerability", "Finding", "Misconfiguration"];
/// Labels that say where a finding is.
const ASSET_KINDS: [&str; 9] =
    ["Service", "URL", "Host", "Domain", "Container", "CloudResource", "Repository", "Contract", "ADComputer"];

#[derive(Debug, Clone, PartialEq)]
pub struct RawNode {
    /// Neo4j label.
    pub kind: String,
    /// Unique per label and engagement.
    pub key: String,
    pub label: String,
    pub props: Map<String, Value>,
}

impl RawNode {
    fn text(&self, names: &[&str]) -> String {
        names
            .iter()
            .filter_map(|name| match self.props.get(*name)? {
                Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .next()
            .unwrap_or_default()
    }

    fn severity(&self) -> Option<Severity> {
        Severity::parse(&self.text(&["severity"]))
    }

    fn id(&self) -> String {
        format!("{}:{}", self.kind, self.key)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
}

/// Edge endpoints are node ids in the `Label:key` form.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawGraph {
    pub nodes: Vec<RawNode>,
    pub edges: Vec<RawEdge>,
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait GraphSource: Send + Sync {
    /// Everything recorded for one engagement.
    async fn fetch(&self, engagement: &str) -> AppResult<RawGraph>;
}

pub fn view(raw: &RawGraph) -> AttackGraph {
    AttackGraph {
        nodes: raw
            .nodes
            .iter()
            .map(|node| GraphNode {
                id: node.id(),
                kind: node.kind.clone(),
                label: node.label.clone(),
                severity: node.severity(),
            })
            .collect(),
        edges: raw
            .edges
            .iter()
            .map(|edge| GraphEdge { source: edge.source.clone(), target: edge.target.clone(), kind: edge.kind.clone() })
            .collect(),
    }
}

pub fn discovered(raw: &RawGraph) -> Vec<Discovered> {
    let by_id: HashMap<String, &RawNode> = raw.nodes.iter().map(|node| (node.id(), node)).collect();
    raw.nodes
        .iter()
        .filter(|node| FINDING_KINDS.contains(&node.kind.as_str()))
        .map(|node| Discovered {
            source: FindingSource::Neo4j,
            source_key: node.id(),
            title: if node.label.is_empty() { node.key.clone() } else { node.label.clone() },
            // Decepticon's own SARIF export treats a missing severity as medium.
            severity: node.severity().unwrap_or(Severity::Medium),
            kind: node.kind.clone(),
            asset: asset(node, raw, &by_id),
            description: node.text(&["description", "summary"]),
            evidence: node.text(&["evidence", "poc", "evidence_pointer"]),
            remediation: node.text(&["remediation", "recommendation", "fix"]),
            cwe: node.text(&["cwe"]),
            cve: node.text(&["cve"]),
            verification: match node.text(&["verification_status", "status"]) {
                status if status.is_empty() => "unverified".into(),
                status => status,
            },
            found_at: node
                .props
                .get("lastupdated")
                .and_then(Value::as_i64)
                .and_then(|seconds| DateTime::from_timestamp(seconds, 0)),
        })
        .collect()
}

/// The most specific asset linked to the node, or whatever its properties say.
fn asset(node: &RawNode, raw: &RawGraph, by_id: &HashMap<String, &RawNode>) -> String {
    let id = node.id();
    raw.edges
        .iter()
        .filter_map(|edge| {
            if edge.target == id {
                by_id.get(&edge.source)
            } else if edge.source == id {
                by_id.get(&edge.target)
            } else {
                None
            }
        })
        .filter_map(|other| {
            let rank = ASSET_KINDS.iter().position(|kind| *kind == other.kind)?;
            Some((rank, other.label.clone()))
        })
        .min()
        .map(|(_, label)| label)
        .unwrap_or_else(|| node.text(&["location", "url", "affected_target", "host", "file"]))
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    pub fn node(kind: &str, key: &str, label: &str, props: Value) -> RawNode {
        let props = props.as_object().cloned().unwrap_or_default();
        RawNode { kind: kind.into(), key: key.into(), label: label.into(), props }
    }

    pub fn edge(source: &str, kind: &str, target: &str) -> RawEdge {
        RawEdge { source: source.into(), target: target.into(), kind: kind.into() }
    }

    pub fn sample() -> RawGraph {
        RawGraph {
            nodes: vec![
                node("Host", "10.0.0.5", "10.0.0.5", json!({})),
                node("Service", "10.0.0.5:80", "http/80", json!({})),
                node(
                    "Vulnerability",
                    "sqli",
                    "SQL injection",
                    json!({
                        "severity": "HIGH", "cwe": "CWE-89", "description": "d", "lastupdated": 1_760_000_000,
                    }),
                ),
                node("CVE", "CVE-2024-1", "CVE-2024-1", json!({ "severity": "critical" })),
                node("Misconfiguration", "hdr", "", json!({ "url": "https://x/" })),
            ],
            edges: vec![
                edge("Host:10.0.0.5", "EXPOSES", "Service:10.0.0.5:80"),
                edge("Host:10.0.0.5", "HAS_VULN", "Vulnerability:sqli"),
                edge("Service:10.0.0.5:80", "HAS_VULN", "Vulnerability:sqli"),
            ],
        }
    }

    #[test]
    fn turns_vulnerability_nodes_into_findings() {
        let found = discovered(&sample());
        assert_eq!(found.len(), 2, "a CVE is a reference, not a finding");
        assert_eq!(found[0].asset, "http/80", "the service is more specific than the host");
        assert_eq!(found[0].severity, Severity::High);
        assert_eq!(found[0].found_at.map(|at| at.timestamp()), Some(1_760_000_000));
        assert_eq!((found[1].title.as_str(), found[1].asset.as_str()), ("hdr", "https://x/"));
        assert_eq!(found[1].severity, Severity::Medium);
    }

    #[test]
    fn the_view_keeps_every_node_and_edge() {
        let view = view(&sample());
        assert_eq!((view.nodes.len(), view.edges.len()), (5, 3));
        assert_eq!(view.nodes[2].id, view.edges[1].target);
    }
}
