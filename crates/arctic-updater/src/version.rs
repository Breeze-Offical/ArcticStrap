//! Strict semantic version parsing and comparison for anti-downgrade checks.

use std::cmp::Ordering;
use std::fmt;

use arctic_core::{ArcticError, Result};
use serde::{Deserialize, Serialize};

/// Parsed semantic version (`MAJOR.MINOR.PATCH[-PRERELEASE]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SemVer {
    /// Major version component.
    pub major: u64,
    /// Minor version component.
    pub minor: u64,
    /// Patch version component.
    pub patch: u64,
    /// Optional prerelease identifier (e.g. `alpha.1`, `rc.2`).
    pub prerelease: Option<String>,
}

impl SemVer {
    /// Parses a strict `MAJOR.MINOR.PATCH[-PRERELEASE]` version string.
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        let (core, prerelease) = match trimmed.split_once('-') {
            Some((c, pre)) => {
                if pre.is_empty()
                    || !pre
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
                {
                    return Err(ArcticError::Update(format!(
                        "invalid SemVer prerelease in {raw:?}"
                    )));
                }
                (c, Some(pre.to_string()))
            }
            None => (trimmed, None),
        };

        let mut parts = core.split('.');
        let major = parse_part(parts.next(), raw)?;
        let minor = parse_part(parts.next(), raw)?;
        let patch = parse_part(parts.next(), raw)?;
        if parts.next().is_some() {
            return Err(ArcticError::Update(format!(
                "invalid SemVer {raw:?}: expected exactly 3 numeric components"
            )));
        }

        Ok(Self {
            major,
            minor,
            patch,
            prerelease,
        })
    }

    /// Returns `true` if this version carries a prerelease suffix.
    pub fn is_prerelease(&self) -> bool {
        self.prerelease.is_some()
    }
}

fn parse_part(part: Option<&str>, raw: &str) -> Result<u64> {
    let text = part.ok_or_else(|| ArcticError::Update(format!("invalid SemVer {raw:?}")))?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ArcticError::Update(format!(
            "invalid numeric component {text:?} in SemVer {raw:?}"
        )));
    }
    text.parse::<u64>()
        .map_err(|_| ArcticError::Update(format!("overflow in SemVer component {text:?}")))
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                // Per SemVer 2.0.0: a stable release has higher precedence than a prerelease.
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_prerelease(a, b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut ai = a.split('.');
    let mut bi = b.split('.');
    loop {
        match (ai.next(), bi.next()) {
            (Some(la), Some(lb)) => {
                let ord = match (la.parse::<u64>(), lb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => la.cmp(lb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

impl TryFrom<String> for SemVer {
    type Error = ArcticError;

    fn try_from(value: String) -> Result<Self> {
        Self::parse(&value)
    }
}

impl From<SemVer> for String {
    fn from(version: SemVer) -> Self {
        version.to_string()
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.prerelease {
            Some(pre) => write!(f, "{}.{}.{}-{pre}", self.major, self.minor, self.patch),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_stable_and_prerelease_versions() {
        let alpha = SemVer::parse("1.2.0-alpha.1").unwrap();
        let beta = SemVer::parse("1.2.0-beta.2").unwrap();
        let stable = SemVer::parse("1.2.0").unwrap();
        let next = SemVer::parse("1.2.1").unwrap();
        assert!(alpha < beta);
        assert!(beta < stable);
        assert!(stable < next);
    }

    #[test]
    fn rejects_invalid_semver() {
        assert!(SemVer::parse("1.2").is_err());
        assert!(SemVer::parse("v1.2.3").is_err());
        assert!(SemVer::parse("1.2.3-").is_err());
        assert!(SemVer::parse("1.2.3.4").is_err());
    }
}
