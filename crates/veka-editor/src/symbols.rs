//! Veka Symbols in Veka Editor: its page in the editor's window (Tools > Symbols), the symbols of the editor's
//! Library, and the copy into a project of the user's symbols that its code draws. The page is
//! `veka_symbols_view`, which Veka shows too.

use std::path::Path;

use veka::lang::Val;
use veka::ui::Element;
use veka_symbols_view::{grid_names, is_custom, load_user_symbols, user_symbols_dir};

/// The page in the editor's `.vk`: `PluginView(name: "editor.Symbols")`.
pub const EDITOR_PAGE: &str = "editor.Symbols";

/// The symbols the editor's Library lists at once; a search narrows them.
const LIBRARY_LIMIT: usize = 60;

/// The page, for the editor's window (`System::view_in`).
pub fn editor_view(name: &str) -> Option<Result<Element, String>> {
    (name == EDITOR_PAGE).then(|| Ok(veka_symbols_view::page()))
}

/// The editor's functions about symbols (`System::call`): `editorSymbols(query)`, the symbols of the
/// Library, and `writeFile`, which first copies into the project the user's symbols the code draws. The
/// write itself is left to the file functions (`None`).
pub fn editor_call(name: &str, args: &[Val]) -> Option<Result<Val, String>> {
    match (name, args) {
        ("editorSymbols", [Val::Str(query)]) => {
            load_user_symbols();
            let names = grid_names(query, "");
            let more = names.len().saturating_sub(LIBRARY_LIMIT);
            let items: Vec<Val> = names
                .into_iter()
                .take(LIBRARY_LIMIT)
                .map(|n| {
                    let custom = is_custom(&n);
                    // What the Library drags and inserts.
                    let id = format!("{}:{n}", if custom { "custom" } else { "symbol" });
                    Val::record([
                        ("id", Val::Str(id.into())),
                        ("name", Val::Str(n.into())),
                        ("custom", Val::Bool(custom)),
                    ])
                })
                .collect();
            Some(Ok(Val::record([
                ("items", Val::from(items)),
                ("more", Val::Int(more as i64)),
            ])))
        }
        ("writeFile", [Val::Str(path), Val::Str(code)]) => {
            if let Some(dir) = user_symbols_dir() {
                ship_custom_symbols(Path::new(&**path), code, &dir);
            }
            None
        }
        _ => None,
    }
}

/// Copies into the project of `file` the symbols of the user's library (`user_dir`) that `code` draws
/// with `Image(symbol:)`, so that the app ships them. A symbol already in the project stays as it is.
pub fn ship_custom_symbols(file: &Path, code: &str, user_dir: &Path) {
    let Some(project) = file.parent().and_then(veka_project::Project::find_for) else {
        return;
    };
    let dir = project.symbols_dir();
    for rest in code.split("symbol: \"").skip(1) {
        let mut name = rest.split('"').next().unwrap_or_default();
        if name.contains(['/', '\\']) {
            continue;
        }
        // `my.logo.circle` is `my.logo` with a variant.
        while !name.is_empty() {
            let file_name = format!("{name}.vkglyph");
            let source = user_dir.join(&file_name);
            if source.is_file() {
                let target = dir.join(&file_name);
                if !target.exists() && std::fs::create_dir_all(&dir).is_ok() {
                    // A copy that fails leaves the save go on: the preview still has the symbol.
                    let _ = std::fs::copy(&source, &target);
                }
                break;
            }
            name = name.rsplit_once('.').map_or("", |(head, _)| head);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_of_the_user_library_ships_with_the_project() {
        let tmp = std::env::temp_dir().join(format!("veka-ship-symbols-{}", std::process::id()));
        let user = tmp.join("user");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("my.logo.vkglyph"), "mine").unwrap();
        std::fs::write(user.join("my.mark.vkglyph"), "new").unwrap();
        let project = veka_project::Project::create(&tmp, "Ship", veka_project::Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        let shipped = project.symbols_dir();
        ship_custom_symbols(&file, "Image(systemName: \"bell\")", &user);
        assert!(!shipped.join("bell.vkglyph").exists());
        std::fs::create_dir_all(&shipped).unwrap();
        std::fs::write(shipped.join("my.mark.vkglyph"), "kept").unwrap();
        ship_custom_symbols(
            &file,
            "VStack {\n    Image(symbol: \"my.logo.circle\")\n    Image(symbol: \"my.mark\")\n}",
            &user,
        );
        assert_eq!(
            std::fs::read_to_string(shipped.join("my.logo.vkglyph")).unwrap(),
            "mine"
        );
        assert_eq!(
            std::fs::read_to_string(shipped.join("my.mark.vkglyph")).unwrap(),
            "kept"
        );
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
