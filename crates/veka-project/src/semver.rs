//! Versions `major.minor.patch` and requests on them: `^1.2` (compatible), `=1.2.0` (exact).
//!
//! `^` follows semver: below 1.0 the minor is the breaking part (`^0.4` accepts `0.4.x`, not `0.5`).
//! A request without an operator (`1.2`) means `^1.2`.

use std::fmt;

/// A version `major.minor.patch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self { major, minor, patch }
    }

    /// `1.2.0`; `1.2` and `1` are accepted too (missing parts are 0).
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.trim().split('.');
        let mut next = |required: bool| match parts.next() {
            None if !required => Some(0),
            None => None,
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => p.parse().ok(),
            Some(_) => None,
        };
        let v = Self::new(next(true)?, next(false)?, next(false)?);
        parts.next().is_none().then_some(v)
    }

    /// The version of Veka these crates belong to.
    pub fn veka() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("the workspace version")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A request on versions: `^1.2` or `=1.2.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionReq {
    /// `^1.2.0`: this version or a later one that keeps compatibility.
    Compatible(Version),
    /// `=1.2.0`: this version only.
    Exact(Version),
}

impl VersionReq {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some(v) = s.strip_prefix('=') {
            return Version::parse(v).map(Self::Exact);
        }
        Version::parse(s.strip_prefix('^').unwrap_or(s)).map(Self::Compatible)
    }

    pub fn matches(&self, v: Version) -> bool {
        match *self {
            Self::Exact(e) => v == e,
            Self::Compatible(base) => {
                if v < base {
                    return false;
                }
                if base.major > 0 {
                    v.major == base.major
                } else if base.minor > 0 {
                    v.major == 0 && v.minor == base.minor
                } else {
                    v.major == 0 && v.minor == 0 && v.patch == base.patch
                }
            }
        }
    }
}

impl fmt::Display for VersionReq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compatible(v) => write!(f, "^{v}"),
            Self::Exact(v) => write!(f, "={v}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn parse_versions() {
        assert_eq!(v("1.2.3"), Version::new(1, 2, 3));
        assert_eq!(v("1.2"), Version::new(1, 2, 0));
        assert_eq!(v("2"), Version::new(2, 0, 0));
        for bad in ["", "a", "1..2", "1.2.3.4", "-1", "1.x"] {
            assert!(Version::parse(bad).is_none(), "{bad}");
        }
        assert!(v("1.10.0") > v("1.9.9"));
    }

    #[test]
    fn requests() {
        let r = VersionReq::parse("^1.2").unwrap();
        assert!(r.matches(v("1.2.0")) && r.matches(v("1.9.1")));
        assert!(!r.matches(v("1.1.9")) && !r.matches(v("2.0.0")));
        let r = VersionReq::parse("0.4").unwrap();
        assert!(r.matches(v("0.4.7")) && !r.matches(v("0.5.0")) && !r.matches(v("0.3.0")));
        let r = VersionReq::parse("^0.0.3").unwrap();
        assert!(r.matches(v("0.0.3")) && !r.matches(v("0.0.4")));
        let r = VersionReq::parse("=1.2.0").unwrap();
        assert!(r.matches(v("1.2.0")) && !r.matches(v("1.2.1")));
        assert_eq!(r.to_string(), "=1.2.0");
        assert!(VersionReq::parse("~1").is_none());
    }
}
