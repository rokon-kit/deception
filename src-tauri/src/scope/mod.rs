//! Targets: parsing, normalization and containment.
//!
//! Containment follows Decepticon's own matcher
//! (`decepticon_core/types/roe.py`): hosts compare by equality, CIDRs by
//! membership, and `*.` matches exactly one DNS label.

mod mentions;
mod roe;

pub use mentions::foreign_targets;
pub use roe::RoeSnapshot;

use std::net::IpAddr;

use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult};

/// Widest networks accepted as a scope. Larger blocks are almost always typos.
const MIN_PREFIX_V4: u8 = 16;
const MIN_PREFIX_V6: u8 = 48;

/// Cloud metadata endpoints Decepticon always refuses.
const FORBIDDEN_HOSTS: [&str; 5] =
    ["169.254.169.254", "100.100.100.200", "fd00:ec2::254", "metadata.google.internal", "metadata.azure.com"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
#[ts(export)]
pub enum TargetKind {
    Ip,
    Cidr,
    Domain,
    Wildcard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pattern {
    Net(IpNet),
    Host(String),
    /// Base domain of a `*.` pattern.
    Wildcard(String),
}

/// A normalized target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pattern: Pattern,
    kind: TargetKind,
}

impl Target {
    /// Parse what an operator typed into the approved-scopes form.
    pub fn parse(raw: &str) -> AppResult<Self> {
        let target = Self::parse_pattern(raw)?;
        target.check_reasonable()?;
        Ok(target)
    }

    /// Parse without the breadth limits, for patterns that already exist in an
    /// RoE and only need to be compared.
    pub(crate) fn parse_pattern(raw: &str) -> AppResult<Self> {
        let value = raw.trim();
        if value.is_empty() {
            return Err(invalid("Enter an IP address, CIDR range or domain."));
        }
        if value.contains("://") || value.contains('@') {
            return Err(invalid(
                "Enter only the host. Decepticon authorizes whole hosts, so a URL would look narrower than it is.",
            ));
        }
        if value.chars().any(|c| c.is_whitespace() || c == ',') {
            return Err(invalid("Enter one target per scope."));
        }
        if let Ok(ip) = value.parse::<IpAddr>() {
            return Ok(Self { pattern: Pattern::Net(IpNet::from(ip)), kind: TargetKind::Ip });
        }
        if value.contains('/') {
            let net = value
                .parse::<IpNet>()
                .map_err(|_| invalid("That is not a valid CIDR range (example: 10.20.0.0/24)."))?;
            return Ok(Self { pattern: Pattern::Net(net.trunc()), kind: TargetKind::Cidr });
        }
        if value.contains(':') {
            return Err(invalid("Leave out the port. Decepticon authorizes a host on all ports."));
        }
        let host = value.trim_end_matches('.').to_ascii_lowercase();
        if let Some(base) = host.strip_prefix("*.") {
            check_hostname(base)?;
            if !base.contains('.') {
                return Err(invalid("A wildcard needs a registered domain (example: *.example.com)."));
            }
            return Ok(Self { pattern: Pattern::Wildcard(base.to_owned()), kind: TargetKind::Wildcard });
        }
        check_hostname(&host)?;
        Ok(Self { pattern: Pattern::Host(host), kind: TargetKind::Domain })
    }

    fn check_reasonable(&self) -> AppResult<()> {
        if FORBIDDEN_HOSTS.contains(&self.to_string().as_str()) {
            return Err(invalid("Cloud metadata endpoints can never be in scope."));
        }
        if let Pattern::Net(net) = &self.pattern {
            let addr = net.addr();
            if addr.is_unspecified() || addr.is_multicast() {
                return Err(invalid("That address does not identify a testable host."));
            }
            let min = if addr.is_ipv4() { MIN_PREFIX_V4 } else { MIN_PREFIX_V6 };
            if net.prefix_len() < min {
                return Err(AppError::Validation(format!("That range is too broad. Use /{min} or narrower.",)));
            }
        }
        Ok(())
    }

    pub fn kind(&self) -> TargetKind {
        self.kind
    }

    /// True when everything `other` can match is also matched by `self`.
    pub fn covers(&self, other: &Self) -> bool {
        match (&self.pattern, &other.pattern) {
            (Pattern::Net(a), Pattern::Net(b)) => a.contains(b),
            (Pattern::Host(a), Pattern::Host(b)) | (Pattern::Wildcard(a), Pattern::Wildcard(b)) => a == b,
            (Pattern::Wildcard(base), Pattern::Host(host)) => host
                .strip_suffix(base.as_str())
                .and_then(|rest| rest.strip_suffix('.'))
                .is_some_and(|label| !label.is_empty() && !label.contains('.')),
            _ => false,
        }
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.pattern {
            Pattern::Net(net) if self.kind == TargetKind::Ip => write!(f, "{}", net.addr()),
            Pattern::Net(net) => write!(f, "{net}"),
            Pattern::Host(host) => f.write_str(host),
            Pattern::Wildcard(base) => write!(f, "*.{base}"),
        }
    }
}

fn invalid(message: &str) -> AppError {
    AppError::Validation(message.to_owned())
}

fn check_hostname(host: &str) -> AppResult<()> {
    let label_ok = |label: &str| {
        (1..=63).contains(&label.len())
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    // An all-numeric last label is a mistyped IP address, never a DNS name.
    let numeric_tail = host.rsplit('.').next().is_some_and(|last| last.bytes().all(|b| b.is_ascii_digit()));
    if host.len() > 253 || numeric_tail || !host.split('.').all(label_ok) {
        return Err(invalid("That is not a valid IP address, CIDR range or domain. Use punycode for non-ASCII names."));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn t(raw: &str) -> Target {
        Target::parse(raw).unwrap()
    }

    #[test]
    fn normalizes_each_kind() {
        for (raw, normal, kind) in [
            (" 10.0.0.5 ", "10.0.0.5", TargetKind::Ip),
            ("10.0.0.5/24", "10.0.0.0/24", TargetKind::Cidr),
            ("App.Example.COM.", "app.example.com", TargetKind::Domain),
            ("*.Example.com", "*.example.com", TargetKind::Wildcard),
            ("2001:db8::1", "2001:db8::1", TargetKind::Ip),
            ("juice-shop", "juice-shop", TargetKind::Domain),
        ] {
            let target = t(raw);
            assert_eq!(target.to_string(), normal);
            assert_eq!(target.kind(), kind);
        }
    }

    #[test]
    fn rejects_ambiguous_or_dangerous_input() {
        for raw in [
            "",
            "   ",
            "https://example.com/admin",
            "example.com:8443",
            "example.com/admin",
            "user@example.com",
            "a.com b.com",
            "a.com,b.com",
            "*",
            "*.com",
            "*.*.example.com",
            "exa mple.com",
            "-bad.example.com",
            "example..com",
            "10.0.0.256",
            "0.0.0.0/0",
            "10.0.0.0/8",
            "::/0",
            "224.0.0.1",
            "0.0.0.0",
            "169.254.169.254",
            "metadata.google.internal",
            "exämple.com",
        ] {
            assert!(Target::parse(raw).is_err(), "{raw:?} should be rejected");
        }
    }

    #[test]
    fn containment_matches_decepticon_semantics() {
        assert!(t("10.0.0.0/24").covers(&t("10.0.0.7")));
        assert!(t("10.0.0.0/24").covers(&t("10.0.0.128/25")));
        assert!(!t("10.0.0.0/25").covers(&t("10.0.0.0/24")));
        assert!(t("example.com").covers(&t("example.com")));
        assert!(!t("example.com").covers(&t("www.example.com")));
        assert!(t("*.example.com").covers(&t("www.example.com")));
        assert!(!t("*.example.com").covers(&t("example.com")), "a wildcard excludes its apex");
        assert!(!t("*.example.com").covers(&t("a.b.example.com")), "a wildcard is one label deep");
        assert!(!t("*.example.com").covers(&t("evilexample.com")));
        assert!(!t("10.0.0.1").covers(&t("example.com")));
    }
}
