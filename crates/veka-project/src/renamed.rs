//! Plugins that changed id. Projects, `veka.lock` and packages written with the former id are read as
//! the current one, so they keep working; what Veka writes has the current id.

/// (former id, current id): plugins that became official, and ship with Veka.
const RENAMED: [(&str, &str); 1] = [("theminiboss/lyoka", "veka/lyoka")];

/// The current id of the plugin `id`: itself, unless it was renamed.
pub fn current_id(id: &str) -> &str {
    RENAMED
        .iter()
        .find(|(former, _)| *former == id)
        .map_or(id, |(_, current)| current)
}

/// The author shown for the plugin `id` (as its manifest writes it): `Veka` once the plugin is official,
/// also in the packages published before.
pub(crate) fn current_author(id: &str, author: String) -> String {
    let current = current_id(id);
    if current != id && current.starts_with("veka/") {
        "Veka".into()
    } else {
        author
    }
}
