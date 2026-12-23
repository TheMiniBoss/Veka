//! The guides of the website, in English (`site/content/en/docs`), built into the crate: `guides.rs` lists them.

use std::path::Path;

const DOCS: &str = "../../site/content/en/docs";

fn main() {
    println!("cargo:rerun-if-changed={DOCS}");
    let mut files = Vec::new();
    list(Path::new(DOCS), "", &mut files);
    files.sort();
    let mut out = String::from("const SOURCES: &[(&str, &str)] = &[\n");
    for name in files {
        let path = format!("/{DOCS}/{name}.md");
        out.push_str(&format!(
            "    ({name:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {path:?}))),\n"
        ));
    }
    out.push_str("];\n");
    let dir = std::env::var_os("OUT_DIR").expect("OUT_DIR");
    std::fs::write(Path::new(&dir).join("guides.rs"), out).expect("guides.rs");
}

/// The Markdown files under `dir`, as `start/install`.
fn list(dir: &Path, prefix: &str, files: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir)
        .expect("the guides of the website")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() {
            list(&entry.path(), &format!("{prefix}{name}/"), files);
        } else if let Some(stem) = name.strip_suffix(".md") {
            files.push(format!("{prefix}{stem}"));
        }
    }
}
