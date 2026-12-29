//! Reads the knowledge graph over Neo4j's HTTP API.
//!
//! Queries mirror `middleware/kg_internal/store.py`: every node and edge has an
//! `engagement` property, and reads must filter on it.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, redirect};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use url::Url;

use super::graph::{GraphSource, RawEdge, RawGraph, RawNode};
use crate::error::{AppError, AppResult};
use crate::stack::decepticon_home;

const NODES: &str = "MATCH (n) WHERE n.engagement = $engagement \
    RETURN labels(n)[0], n.key, n.label, properties(n) LIMIT 5000";
const EDGES: &str = "MATCH (s)-[r]->(d) \
    WHERE s.engagement = $engagement AND d.engagement = $engagement AND r.engagement = $engagement \
    RETURN labels(s)[0], s.key, type(r), labels(d)[0], d.key LIMIT 10000";

const DEFAULT_PORT: u16 = 7474;

pub struct Neo4jHttp {
    client: Client,
    /// Fixed connection for tests; otherwise read from Decepticon's `.env`.
    fixed: Option<Connection>,
}

#[derive(Clone)]
struct Connection {
    url: Url,
    password: String,
}

#[derive(Deserialize)]
struct Reply {
    results: Vec<Table>,
    errors: Vec<CypherError>,
}

#[derive(Deserialize)]
struct Table {
    data: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    row: Vec<Value>,
}

#[derive(Deserialize)]
struct CypherError {
    code: String,
}

impl Neo4jHttp {
    pub fn new() -> AppResult<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|e| AppError::Unreachable(e.to_string()))?;
        Ok(Self { client, fixed: None })
    }

    #[cfg(test)]
    fn with_connection(url: &str, password: &str) -> AppResult<Self> {
        let url = url.parse().map_err(|_| AppError::Validation("bad url".into()))?;
        Ok(Self { fixed: Some(Connection { url, password: password.into() }), ..Self::new()? })
    }

    async fn connection(&self) -> AppResult<Connection> {
        if let Some(fixed) = &self.fixed {
            return Ok(fixed.clone());
        }
        let env = tokio::fs::read_to_string(decepticon_home().join(".env")).await.map_err(|_| {
            AppError::Unreachable("Decepticon's .env could not be read, so Neo4j has no password".into())
        })?;
        connection_from_env(&env)
    }
}

/// Takes the two Neo4j entries from Decepticon's `.env`. The password is used
/// for the request and then dropped: never stored, logged or sent to the UI.
fn connection_from_env(env: &str) -> AppResult<Connection> {
    let value = |key: &str| {
        env.lines()
            .filter_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))
            .map(|value| value.trim().trim_matches(['"', '\'']).to_owned())
            .rfind(|value| !value.is_empty())
    };
    let password = value("NEO4J_PASSWORD")
        .ok_or_else(|| AppError::Unreachable("Decepticon's .env has no NEO4J_PASSWORD".into()))?;
    let port = value("NEO4J_HTTP_PORT").and_then(|port| port.parse::<u16>().ok()).unwrap_or(DEFAULT_PORT);
    // Loopback only, matching the port binding in docker-compose.yml.
    let url = Url::parse(&format!("http://127.0.0.1:{port}/")).map_err(|e| AppError::Unreachable(e.to_string()))?;
    Ok(Connection { url, password })
}

#[async_trait]
impl GraphSource for Neo4jHttp {
    async fn fetch(&self, engagement: &str) -> AppResult<RawGraph> {
        let connection = self.connection().await?;
        let url = connection.url.join("db/neo4j/tx/commit").map_err(|e| AppError::Unreachable(e.to_string()))?;
        let statement = |cypher: &str| json!({ "statement": cypher, "parameters": { "engagement": engagement } });
        let response = self
            .client
            .post(url)
            .basic_auth("neo4j", Some(&connection.password))
            .header("Access-Mode", "READ")
            .json(&json!({ "statements": [statement(NODES), statement(EDGES)] }))
            .send()
            .await
            .map_err(|_| AppError::Unreachable("Neo4j did not answer on this computer".into()))?;
        match response.status().as_u16() {
            200..=299 => {}
            401 | 403 => return Err(AppError::Unreachable("Neo4j refused the password in Decepticon's .env".into())),
            status => return Err(AppError::Unreachable(format!("Neo4j answered with HTTP {status}"))),
        }
        let reply: Reply = response.json().await.map_err(|e| AppError::Contract(format!("Neo4j: {e}")))?;
        if let Some(error) = reply.errors.first() {
            return Err(AppError::Contract(format!("Neo4j reported {}", error.code)));
        }
        let [nodes, edges] = reply.results.as_slice() else {
            return Err(AppError::Contract("Neo4j returned the wrong number of results".into()));
        };
        Ok(RawGraph {
            nodes: nodes.data.iter().filter_map(|row| node(&row.row)).collect(),
            edges: edges.data.iter().filter_map(|row| edge(&row.row)).collect(),
        })
    }
}

fn node(row: &[Value]) -> Option<RawNode> {
    let [kind, key, label, props] = row else { return None };
    Some(RawNode {
        kind: kind.as_str()?.to_owned(),
        key: key.as_str()?.to_owned(),
        label: label.as_str().unwrap_or_default().to_owned(),
        props: props.as_object().cloned().unwrap_or_else(Map::new),
    })
}

fn edge(row: &[Value]) -> Option<RawEdge> {
    let [source_kind, source_key, kind, target_kind, target_key] = row else { return None };
    Some(RawEdge {
        source: format!("{}:{}", source_kind.as_str()?, source_key.as_str()?),
        target: format!("{}:{}", target_kind.as_str()?, target_key.as_str()?),
        kind: kind.as_str()?.to_owned(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use wiremock::matchers::{basic_auth, body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    async fn answering(response: ResponseTemplate) -> (MockServer, Neo4jHttp) {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/db/neo4j/tx/commit"))
            .and(basic_auth("neo4j", "pw"))
            .and(header("Access-Mode", "READ"))
            .and(body_partial_json(json!({ "statements": [{ "parameters": { "engagement": "lab-one" } }] })))
            .respond_with(response)
            .mount(&server)
            .await;
        let neo4j = Neo4jHttp::with_connection(&server.uri(), "pw").unwrap();
        (server, neo4j)
    }

    #[tokio::test]
    async fn reads_nodes_and_edges() {
        let body = json!({
            "results": [
                { "columns": [], "data": [
                    { "row": ["Host", "10.0.0.5", "web", { "os": "linux" }] },
                    { "row": ["Vulnerability", "sqli", null, { "severity": "high" }] },
                    { "row": [null, "orphan", "x", {}] },
                ]},
                { "columns": [], "data": [{ "row": ["Host", "10.0.0.5", "HAS_VULN", "Vulnerability", "sqli"] }] },
            ],
            "errors": [],
        });
        let (_server, neo4j) = answering(ResponseTemplate::new(200).set_body_json(body)).await;
        let graph = neo4j.fetch("lab-one").await.unwrap();
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges[0].target, "Vulnerability:sqli");
    }

    #[tokio::test]
    async fn explains_failures_without_leaking_the_password() {
        for response in [
            ResponseTemplate::new(401),
            ResponseTemplate::new(302).insert_header("location", "http://192.0.2.1/"),
            ResponseTemplate::new(200).set_body_json(json!({ "results": [], "errors": [{ "code": "Neo.X" }] })),
            ResponseTemplate::new(200).set_body_string("nonsense"),
        ] {
            let (_server, neo4j) = answering(response).await;
            let error = neo4j.fetch("lab-one").await.unwrap_err();
            assert!(!error.to_string().contains("pw"), "{error}");
        }
    }

    #[test]
    fn reads_only_the_neo4j_settings() {
        let connection = connection_from_env(
            "OPENAI_API_KEY=sk\n#NEO4J_PASSWORD=old\nBHCE_NEO4J_PASSWORD=other\nNEO4J_PASSWORD='s3cret'\nNEO4J_HTTP_PORT=7575\n",
        )
        .unwrap();
        assert_eq!(connection.password, "s3cret");
        assert_eq!(connection.url.as_str(), "http://127.0.0.1:7575/");
        assert!(connection_from_env("NEO4J_PASSWORD=\n").is_err());
    }

    /// Against a disposable Neo4j seeded by `tests/fixtures/seed.cypher`.
    #[tokio::test]
    #[ignore = "needs NEO4J_TEST_URL and NEO4J_TEST_PASSWORD"]
    async fn live_queries_match_a_real_database() {
        let url = std::env::var("NEO4J_TEST_URL").unwrap();
        let password = std::env::var("NEO4J_TEST_PASSWORD").unwrap();
        let graph = Neo4jHttp::with_connection(&url, &password).unwrap().fetch("lab-one").await.unwrap();
        assert_eq!((graph.nodes.len(), graph.edges.len()), (4, 3), "other engagements must not leak in");
        let found = crate::findings::from_graph(&graph);
        assert_eq!(found[0].asset, "http 8080/tcp");
        assert!(found[0].found_at.is_some());
    }
}
