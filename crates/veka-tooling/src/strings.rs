//! `veka strings`: fills the `.vktrad` catalog of a project with the texts of its code, as Xcode fills a
//! `.xcstrings` when it builds.
//!
//! The texts are those given to the views that show them (`Text("…")`, `Button("…")`, `Label`,
//! `navigationTitle`…), in the `.vk` files and the Rust files. An interpolation (`"\(n) files"`) gives the
//! key `"%@ files"`, which is also what Veka looks up when the value is not text. A text already in the
//! catalog keeps its translations; one no longer in the code is marked `stale`, as Xcode does, and kept.
//!
//! A `.vktrad` is the JSON of a `.xcstrings`: importing one copies its translations in, exporting writes
//! the catalog under that extension, for the tools of Apple and the translation services.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// The functions and modifiers whose first text is shown to the user.
const VK_NAMES: &[&str] = &[
    "Text",
    "Button",
    "Label",
    "Toggle",
    "Section",
    "GroupBox",
    "Panel",
    "Menu",
    "navigationTitle",
    "TextField",
    "SecureField",
    "TextEditor",
    "Picker",
    "Stepper",
    "Slider",
    "LabeledContent",
    "DisclosureGroup",
    "ColorPicker",
    "DatePicker",
    "NavigationLink",
    "tabItem",
    "accessibilityLabel",
    "accessibilityHint",
    "help",
    "alert",
    "confirmationDialog",
    "CommandMenu",
    "Link",
    "ContentUnavailableView",
    "ShareLink",
];

/// The same in Rust (`Text("…")`, `.navigation_title("…")`, `LocalizedStringKey::new("…")`).
const RUST_NAMES: &[&str] = &[
    "Text",
    "Button",
    "Label",
    "Toggle",
    "Section",
    "Menu",
    "navigation_title",
    "TextField",
    "SecureField",
    "Picker",
    "Stepper",
    "LabeledContent",
    "DisclosureGroup",
    "ColorPicker",
    "DatePicker",
    "NavigationLink",
    "tab_item",
    "accessibility_label",
    "accessibility_hint",
    "help",
    "alert",
    "CommandMenu",
    "TitleBar",
    "LocalizedStringKey::new",
    "localized_format",
    "translation",
];

/// What `veka strings` did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StringsReport {
    /// The catalog written.
    pub catalog: PathBuf,
    /// Texts found in the code.
    pub found: usize,
    /// Texts new in the catalog.
    pub added: usize,
    /// Texts of the catalog no longer in the code (marked `stale`).
    pub stale: usize,
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The texts of `.vk` source: the first string written right after `Name(` for a name of [`VK_NAMES`].
pub fn vk_strings(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // Comments.
        if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if chars[i] == '"' {
            // A string not after a name: skipped whole.
            i = skip_string(&chars, i, true).0;
            continue;
        }
        if is_ident(chars[i]) && (i == 0 || !is_ident(chars[i - 1])) {
            let start = i;
            while i < chars.len() && is_ident(chars[i]) {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            if !VK_NAMES.contains(&name.as_str()) {
                continue;
            }
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if chars.get(j) != Some(&'(') {
                continue;
            }
            j += 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                let (end, key) = skip_string(&chars, j, true);
                if let Some(key) = key.filter(|k| !k.trim().is_empty()) {
                    out.push(key);
                }
                i = end;
            }
            continue;
        }
        i += 1;
    }
    out
}

/// Skips the string starting at `at` (a `"`); returns where it ends and its key: its text, each
/// interpolation `\(…)` as `%@` when `vk`, and `%` written `%%`.
fn skip_string(chars: &[char], at: usize, vk: bool) -> (usize, Option<String>) {
    let mut key = String::new();
    let mut i = at + 1;
    while i < chars.len() {
        match chars[i] {
            '"' => return (i + 1, Some(key)),
            '\\' if vk && chars.get(i + 1) == Some(&'(') => {
                let mut depth = 0;
                i += 1;
                while i < chars.len() {
                    match chars[i] {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                key.push_str("%@");
            }
            '\\' => {
                match chars.get(i + 1) {
                    Some('n') => key.push('\n'),
                    Some('t') => key.push('\t'),
                    Some(&c) => key.push(c),
                    None => {}
                }
                i += 1;
            }
            '%' => key.push_str("%%"),
            c => key.push(c),
        }
        i += 1;
    }
    (i, None)
}

/// The texts of Rust source: the first string literal right after `Name(` for a name of
/// [`RUST_NAMES`]. `format!` texts are not (they are not looked up).
pub fn rust_strings(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for name in RUST_NAMES {
        let pattern = format!("{name}(");
        let mut from = 0;
        while let Some(pos) = source[from..].find(&pattern) {
            let at = from + pos;
            from = at + pattern.len();
            let before = source[..at].chars().next_back();
            if before.is_some_and(|c| is_ident(c) || c == ':') && !name.contains("::") {
                continue;
            }
            let rest = source[from..].trim_start();
            if !rest.starts_with('"') {
                continue;
            }
            let chars: Vec<char> = rest.chars().collect();
            let (_, key) = skip_string(&chars, 0, false);
            if let Some(key) = key.filter(|k| !k.trim().is_empty()) {
                // In Rust, `%` is written as it is in a key.
                out.push(key.replace("%%", "%"));
            }
        }
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "node_modules" {
                walk(&p, out);
            }
        } else if name.ends_with(".vk") || name.ends_with(".rs") {
            out.push(p);
        }
    }
}

/// Every text of the `.vk` and `.rs` files under `dir`, sorted, once each.
pub fn extract(dir: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    walk(dir, &mut files);
    let mut out = BTreeSet::new();
    for f in files {
        let Ok(source) = fs::read_to_string(&f) else {
            continue;
        };
        let found = if f.extension().is_some_and(|e| e == "vk") {
            vk_strings(&source)
        } else {
            rust_strings(&source)
        };
        out.extend(found);
    }
    out
}

fn read_catalog(path: &Path) -> Result<Map<String, Value>, String> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    match serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))? {
        Value::Object(m) => Ok(m),
        _ => Err(format!("{}: not a catalog", path.display())),
    }
}

fn write_catalog(path: &Path, catalog: &Map<String, Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(catalog).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

/// Puts `keys` in the catalog at `catalog` (made if needed, source language `en`), with an empty slot
/// for each of `languages`. Its other texts are marked `stale`.
pub fn update_catalog(
    catalog: &Path,
    keys: &BTreeSet<String>,
    languages: &[String],
) -> Result<StringsReport, String> {
    let mut root = read_catalog(catalog)?;
    root.entry("sourceLanguage").or_insert_with(|| json!("en"));
    root.entry("version").or_insert_with(|| json!("1.0"));
    let strings = root
        .entry("strings")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("`strings` is not an object")?;
    let mut report = StringsReport {
        catalog: catalog.to_path_buf(),
        found: keys.len(),
        ..Default::default()
    };
    for key in keys {
        let entry = strings.entry(key.clone()).or_insert_with(|| {
            report.added += 1;
            json!({})
        });
        let Some(entry) = entry.as_object_mut() else {
            continue;
        };
        if entry.get("extractionState").and_then(Value::as_str) == Some("stale") {
            entry.remove("extractionState");
        }
        let locs = entry
            .entry("localizations")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(locs) = locs.as_object_mut() {
            for lang in languages {
                locs.entry(lang.clone())
                    .or_insert_with(|| json!({ "stringUnit": { "state": "new", "value": "" } }));
            }
        }
    }
    for (key, entry) in strings.iter_mut() {
        if !keys.contains(key)
            && let Some(e) = entry.as_object_mut()
        {
            e.insert("extractionState".into(), json!("stale"));
            report.stale += 1;
        }
    }
    write_catalog(catalog, &root)?;
    Ok(report)
}

/// Copies the translations of the `.xcstrings` (or `.vktrad`) at `from` into the catalog at `catalog`: a
/// translation there wins over an empty one here. Returns how many translations were copied.
pub fn import_catalog(catalog: &Path, from: &Path) -> Result<usize, String> {
    let other = read_catalog(from)?;
    let mut root = read_catalog(catalog)?;
    if !root.contains_key("sourceLanguage") {
        root.insert(
            "sourceLanguage".into(),
            other.get("sourceLanguage").cloned().unwrap_or(json!("en")),
        );
    }
    root.entry("version").or_insert_with(|| json!("1.0"));
    let strings = root
        .entry("strings")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("`strings` is not an object")?;
    let mut copied = 0;
    for (key, entry) in other
        .get("strings")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Some(their_locs) = entry.get("localizations").and_then(Value::as_object) else {
            continue;
        };
        let mine = strings.entry(key.clone()).or_insert_with(|| json!({}));
        let Some(mine) = mine.as_object_mut() else {
            continue;
        };
        let locs = mine
            .entry("localizations")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(locs) = locs.as_object_mut() else {
            continue;
        };
        for (lang, loc) in their_locs {
            let empty = locs
                .get(lang)
                .and_then(|l| l.pointer("/stringUnit/value"))
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
                && locs.get(lang).and_then(|l| l.get("variations")).is_none();
            if empty {
                locs.insert(lang.clone(), loc.clone());
                copied += 1;
            }
        }
    }
    write_catalog(catalog, &root)?;
    Ok(copied)
}

/// Writes the catalog at `catalog` as the `.xcstrings` (or any name) at `to`.
pub fn export_catalog(catalog: &Path, to: &Path) -> Result<(), String> {
    let root = read_catalog(catalog)?;
    write_catalog(to, &root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vk_texts() {
        let src = r#"view App {
    @State var n = 2
    VStack {
        Text("Hello")   // Text("Not this")
        Button("Save") { n += 1 }
        Text("\(n) files, 100%")
        Text(name)
        let x = "Not shown"
        Toggle( "Wi-Fi", isOn: $wifi)
    }
    .navigationTitle("Home")
}"#;
        assert_eq!(
            vk_strings(src),
            vec!["Hello", "Save", "%@ files, 100%%", "Wi-Fi", "Home"]
        );
    }

    #[test]
    fn rust_texts() {
        let src = r#"
            VStack![Text("Hello"), Button("Save", || {}), Text(format!("{n}"))]
                .navigation_title("Home");
            let k = LocalizedStringKey::new("%lld files").arg(n);
            let not = MyText("Nope");
        "#;
        assert_eq!(rust_strings(src), vec!["Hello", "Save", "Home", "%lld files"]);
    }

    #[test]
    fn catalog_update_keeps_translations() {
        let dir = std::env::temp_dir().join(format!("veka-strings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let cat = dir.join("Localizable.vktrad");
        let keys: BTreeSet<String> = ["Hello".to_string(), "Save".to_string()].into();
        let r = update_catalog(&cat, &keys, &["fr".into()]).unwrap();
        assert_eq!((r.found, r.added, r.stale), (2, 2, 0));
        // A translator fills one in.
        let mut root = read_catalog(&cat).unwrap();
        root["strings"]["Hello"]["localizations"]["fr"] =
            json!({ "stringUnit": { "state": "translated", "value": "Bonjour" } });
        write_catalog(&cat, &root).unwrap();
        let keys: BTreeSet<String> = ["Hello".to_string(), "Quit".to_string()].into();
        let r = update_catalog(&cat, &keys, &["fr".into()]).unwrap();
        assert_eq!((r.found, r.added, r.stale), (2, 1, 1));
        let root = read_catalog(&cat).unwrap();
        assert_eq!(
            root["strings"]["Hello"]["localizations"]["fr"]["stringUnit"]["value"],
            "Bonjour"
        );
        assert_eq!(root["strings"]["Save"]["extractionState"], "stale");
        // It reads as a catalog of Veka.
        let c = veka_ui::StringCatalog::load(&cat).unwrap();
        assert_eq!(c.languages(), vec!["fr"]);
        // Export, then import into an empty catalog.
        let x = dir.join("Out.xcstrings");
        export_catalog(&cat, &x).unwrap();
        let other = dir.join("Other.vktrad");
        assert_eq!(import_catalog(&other, &x).unwrap(), 3);
        let c = veka_ui::StringCatalog::load(&other).unwrap();
        assert!(c.strings["Hello"].contains_key("fr"));
        let _ = fs::remove_dir_all(&dir);
    }
}
