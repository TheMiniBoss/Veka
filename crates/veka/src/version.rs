//! The Veka version.
//!
//! - [`VERSION`]: `major.minor.fix`, set by hand in the repository's `Cargo.toml`.
//! - [`build()`]: `YYMMDD.N` (the date in Paris time, then the Release's number on that day), given by the
//!   Releases workflow in the `VEKA_BUILD` variable. Absent from a local build.
//!
//! Display: `v1.0.2 (260801.2)`, `v2.3 (261214.1)` (a trailing `.0` is dropped), `v0.1 (dev)` locally.

/// `major.minor.fix`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `YYMMDD.N`, or `None` outside Releases.
pub fn build() -> Option<&'static str> {
    option_env!("VEKA_BUILD").filter(|b| !b.is_empty())
}

/// `v0.1 (261207.1)`: this program's version, for the user.
pub fn display() -> String {
    display_of(VERSION, build())
}

/// `v1.0.2 (260801.2)`, `v2.3 (261214.1)`, `v0.1 (dev)` without a build.
pub fn display_of(version: &str, build: Option<&str>) -> String {
    let short = version
        .strip_suffix(".0")
        .filter(|v| v.contains('.'))
        .unwrap_or(version);
    format!("v{short} ({})", build.unwrap_or("dev"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_fix_is_dropped() {
        assert_eq!(display_of("1.0.2", Some("260801.2")), "v1.0.2 (260801.2)");
        assert_eq!(display_of("2.3.0", Some("261214.1")), "v2.3 (261214.1)");
        assert_eq!(display_of("1.0.0", Some("261214.1")), "v1.0 (261214.1)");
        assert_eq!(display_of("0.1.0", None), "v0.1 (dev)");
    }
}
