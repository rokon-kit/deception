//! Finds targets mentioned in free text.
//!
//! The goal and plan feedback are plain language, but they reach an autonomous
//! agent. Naming a host there would be a way around the approved-scopes list,
//! so anything that looks like a target and is not covered by the selected
//! scope is refused.

use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use super::Target;

/// Last labels treated as a domain. Kept short on purpose: `node.js` and
/// `report.pdf` are normal words in a goal, not hosts.
const DOMAIN_SUFFIXES: [&str; 40] = [
    "com", "net", "org", "io", "dev", "app", "ai", "co", "cloud", "tech", "info", "biz", "me", "xyz", "online", "site",
    "shop", "gov", "mil", "edu", "int", "uk", "de", "fr", "nl", "eu", "us", "ca", "au", "in", "bd", "jp", "kr", "cn",
    "ru", "br", "local", "internal", "lan", "test",
];

static URLS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"(?i)\b[a-z][a-z0-9+.-]*://[^\s<>"'`)\]]+"#).ok());
static TOKENS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)[a-z0-9*][a-z0-9.*:_-]*(?:/\d{1,3}\b)?").ok());

/// Targets named in `text` that `scope` does not cover, in order, deduplicated.
pub fn foreign_targets(text: &str, scope: &Target) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut check = |candidate: &str| {
        let outside = match Target::parse_pattern(candidate) {
            Ok(target) => !scope.covers(&target),
            // It looked like a host but does not parse: refuse rather than guess.
            Err(_) => true,
        };
        if outside && !found.iter().any(|seen| seen == candidate) {
            found.push(candidate.to_owned());
        }
    };

    let mut rest = text.to_owned();
    if let Some(urls) = URLS.as_ref() {
        for found_url in urls.find_iter(text) {
            match Url::parse(found_url.as_str()).ok().and_then(|url| url.host_str().map(str::to_owned)) {
                Some(host) => check(host.trim_matches(|c| c == '[' || c == ']')),
                None => check(found_url.as_str()),
            }
        }
        rest = urls.replace_all(text, " ").into_owned();
    }
    if let Some(tokens) = TOKENS.as_ref() {
        for token in tokens.find_iter(&rest) {
            let token = token.as_str().trim_end_matches(['.', ':', '-', '_']);
            if let Some(host) = host_like(token) {
                check(host);
            }
        }
    }
    found
}

/// Returns the host part when `token` looks like an address or domain.
fn host_like(token: &str) -> Option<&str> {
    if token.parse::<std::net::IpAddr>().is_ok() || token.parse::<ipnet::IpNet>().is_ok() {
        return Some(token);
    }
    // Strip a port: 10.0.0.1:8080, app.example.com:443.
    let host = token.split(':').next().unwrap_or(token);
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Some(host);
    }
    let (name, suffix) = host.rsplit_once('.')?;
    let known = DOMAIN_SUFFIXES.contains(&suffix.to_ascii_lowercase().as_str());
    (known && !name.is_empty()).then_some(host)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn foreign(text: &str, scope: &str) -> Vec<String> {
        foreign_targets(text, &Target::parse(scope).unwrap())
    }

    #[test]
    fn plain_language_passes() {
        for text in [
            "Check the login flow for injection and weak session handling.",
            "It runs node.js 22.1 and nginx 1.25.3; see report.pdf, e.g. section 4.2.",
            "Focus on OWASP Top 10: A01, A03. Ignore denial of service.",
            "",
        ] {
            assert_eq!(foreign(text, "10.0.0.5"), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn the_selected_target_may_be_named() {
        assert!(foreign("Test https://app.example.com:8443/login first", "app.example.com").is_empty());
        assert!(foreign("Start with 10.0.0.7:8080 and 10.0.0.9", "10.0.0.0/24").is_empty());
    }

    #[test]
    fn other_targets_are_reported_once() {
        assert_eq!(
            foreign("Also hit 10.0.1.4, evil.com and https://evil.com/x. Then 10.0.1.4!", "10.0.0.0/24"),
            vec!["evil.com", "10.0.1.4"],
        );
        assert_eq!(foreign("scan 192.168.0.0/16", "192.168.0.0/24"), vec!["192.168.0.0/16"]);
        assert_eq!(foreign("try *.example.com", "www.example.com"), vec!["*.example.com"]);
    }

    #[test]
    fn disguised_addresses_are_still_caught() {
        // 2130706433 is 127.0.0.1 written as one integer.
        assert_eq!(foreign("and http://2130706433/", "10.0.0.5"), vec!["127.0.0.1"]);
        assert_eq!(foreign("and ssh://2130706433/", "10.0.0.5"), vec!["2130706433"]);
        assert_eq!(foreign("and http://0x7f.1/", "10.0.0.5"), vec!["127.0.0.1"]);
        assert_eq!(foreign("http://10.0.0.5@evil.com/", "10.0.0.5"), vec!["evil.com"]);
    }
}
