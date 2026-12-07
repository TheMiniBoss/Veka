//! La version de Veka.
//!
//! - [`VERSION`] : `majeur.mineur.fix`, choisie à la main dans le `Cargo.toml` du dépôt.
//! - [`build()`] : `AAMMJJ.N` (date à l'heure de Paris, puis le numéro de la Release ce jour-là), donné par
//!   le workflow des Releases dans la variable `VEKA_BUILD`. Absent d'une compilation locale.
//!
//! Affichage : `v1.0.2 (260801.2)`, `v2.3 (261214.1)` (le `.0` final est omis), `v0.1 (dev)` en local.

/// `majeur.mineur.fix`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `AAMMJJ.N`, ou `None` hors des Releases.
pub fn build() -> Option<&'static str> {
    option_env!("VEKA_BUILD").filter(|b| !b.is_empty())
}

/// `v0.1 (261207.1)` : la version de ce programme, pour l'utilisateur.
pub fn display() -> String {
    display_of(VERSION, build())
}

/// `v1.0.2 (260801.2)`, `v2.3 (261214.1)`, `v0.1 (dev)` sans build.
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
    fn le_fix_nul_est_omis() {
        assert_eq!(display_of("1.0.2", Some("260801.2")), "v1.0.2 (260801.2)");
        assert_eq!(display_of("2.3.0", Some("261214.1")), "v2.3 (261214.1)");
        assert_eq!(display_of("1.0.0", Some("261214.1")), "v1.0 (261214.1)");
        assert_eq!(display_of("0.1.0", None), "v0.1 (dev)");
    }
}
