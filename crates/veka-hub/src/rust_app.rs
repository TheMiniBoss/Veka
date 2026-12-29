//! Adds Veka to a Rust app: one line in its `Cargo.toml`, on the tag of the latest Release, and the guide of coding
//! assistants in its `AGENTS.md`.

use std::path::Path;

use toml_edit::{DocumentMut, Item, Table, value};

const NO_MANIFEST: &str = "There is no Cargo.toml here. Choose the folder of a Rust app.";
const WORKSPACE: &str = "This folder is a workspace. Choose the folder of one of its apps.";
const UNREADABLE: &str = "This Cargo.toml can't be read.";
const OTHER_SOURCE: &str = "This app already gets Veka from another place. Its Cargo.toml hasn't changed.";

/// Writes the dependency on Veka in the `Cargo.toml` of `folder`, or moves the one it has to `tag`, and answers the
/// name of the app. Everything else in the file stays as it is.
pub(crate) fn add_veka(folder: &Path, git: &str, tag: Option<&str>) -> Result<String, String> {
    let path = folder.join("Cargo.toml");
    if !path.is_file() {
        return Err(NO_MANIFEST.into());
    }
    let source = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (written, name) = with_veka(&source, git, tag)?;
    if written != source {
        std::fs::write(&path, written).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    // Veka is added even if the guide can't be written.
    let _ = veka_project::agents::write_guide(folder, veka_project::agents::AppLanguage::Rust);
    Ok(name)
}

fn with_veka(source: &str, git: &str, tag: Option<&str>) -> Result<(String, String), String> {
    let mut manifest: DocumentMut = source.parse().map_err(|_| UNREADABLE.to_string())?;
    let Some(package) = manifest.get("package") else {
        return Err(if manifest.contains_key("workspace") {
            WORKSPACE
        } else {
            UNREADABLE
        }
        .into());
    };
    let name = package
        .get("name")
        .and_then(Item::as_str)
        .ok_or(UNREADABLE)?
        .to_string();
    let dependencies = manifest
        .entry("dependencies")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or(UNREADABLE)?;
    match dependencies.get_mut("veka") {
        None => {
            let mut line = toml_edit::InlineTable::new();
            line.insert("git", git.into());
            if let Some(tag) = tag {
                line.insert("tag", tag.into());
            }
            dependencies.insert("veka", value(line));
        }
        Some(veka) => {
            // Its features stay. A path, a branch or the workspace's version is the app's own choice.
            let ours = veka
                .get("git")
                .and_then(Item::as_str)
                .is_some_and(|g| same_repository(g, git));
            let table = veka.as_table_like_mut().filter(|t| {
                ours && !["branch", "rev", "path", "workspace"]
                    .iter()
                    .any(|key| t.contains_key(key))
            });
            let table = table.ok_or(OTHER_SOURCE)?;
            if let Some(tag) = tag.filter(|tag| table.get("tag").and_then(Item::as_str) != Some(tag)) {
                table.insert("tag", value(tag));
            }
        }
    }
    Ok((manifest.to_string(), name))
}

/// `https://github.com/TheMiniBoss/Veka` and `https://github.com/theminiboss/veka.git` are one repository.
fn same_repository(a: &str, b: &str) -> bool {
    let plain = |url: &str| {
        let url = url.trim_end_matches('/').to_lowercase();
        url.strip_suffix(".git").map(String::from).unwrap_or(url)
    };
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIT: &str = "https://github.com/TheMiniBoss/Veka";
    const APP: &str = "[package]\nname = \"radio\" # my app\n";

    #[test]
    fn the_line_is_added_and_the_rest_stays() {
        let line = format!("veka = {{ git = \"{GIT}\", tag = \"v1\" }}\n");
        let (written, name) = with_veka(APP, GIT, Some("v1")).unwrap();
        assert_eq!(name, "radio");
        assert_eq!(written, format!("{APP}\n[dependencies]\n{line}"));

        let source =
            format!("{APP}\n[dependencies]\nserde = \"1\" # JSON\n\n[profile.release]\nlto = true\n");
        let (written, _) = with_veka(&source, GIT, Some("v1")).unwrap();
        assert_eq!(written, source.replace("# JSON\n", &format!("# JSON\n{line}")));
        // A second time changes nothing.
        assert_eq!(with_veka(&written, GIT, Some("v1")).unwrap().0, written);
    }

    #[test]
    fn a_line_already_there_moves_to_the_release() {
        for old in [
            format!("[dependencies]\nveka = {{ git = \"{GIT}\", tag = \"v1\", features = [\"app\"] }}\n"),
            "[dependencies.veka]\ngit = \"https://github.com/theminiboss/veka.git\"\ntag = \"v1\"\n"
                .to_string(),
        ] {
            let source = format!("{APP}\n{old}");
            let (written, _) = with_veka(&source, GIT, Some("v2")).unwrap();
            assert_eq!(written, source.replace("\"v1\"", "\"v2\""));
            // Without a known Release, the tag stays.
            assert_eq!(with_veka(&source, GIT, None).unwrap().0, source);
        }
    }

    #[test]
    fn what_can_t_be_changed_is_said() {
        for own in ["{ path = \"../veka\" }", "{ workspace = true }", "\"1\""] {
            let source = format!("{APP}\n[dependencies]\nveka = {own}\n");
            assert_eq!(with_veka(&source, GIT, Some("v1")).unwrap_err(), OTHER_SOURCE);
        }
        assert_eq!(
            with_veka("[workspace]\nmembers = []\n", GIT, None).unwrap_err(),
            WORKSPACE
        );
        assert_eq!(with_veka("[package", GIT, None).unwrap_err(), UNREADABLE);
        assert_eq!(
            add_veka(Path::new("/nowhere"), GIT, None).unwrap_err(),
            NO_MANIFEST
        );
    }
}
