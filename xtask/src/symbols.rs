//! `cargo xtask symbols <dir>`: rebuilds `crates/veka-symbols/data/tabler.txt` from the npm package
//! `@tabler/icons` unpacked in `<dir>` (`npm pack @tabler/icons && tar xzf tabler-icons-*.tgz`, then
//! `<dir>` is `package`).
//!
//! One line per icon: `name \t category \t tags \t outline paths \t filled paths`, the tags joined by
//! `,` and each style's SVG path data joined by `|` (empty when the icon has no such style). In the
//! outline style a path is stroked, unless it starts with `F` (filled only) or `B` (filled and stroked);
//! the filled style's paths are all filled.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

pub fn symbols(args: &[String]) -> ExitCode {
    let Some(dir) = args.first() else {
        eprintln!("usage : cargo xtask symbols <the unpacked @tabler/icons package>");
        return ExitCode::FAILURE;
    };
    match build(Path::new(dir)) {
        Ok(n) => {
            println!("✓ {n} symbols written to crates/veka-symbols/data/tabler.txt");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The path data of each node of one icon (`[["path", {"d": "…"}], …]`).
fn paths(nodes: Option<&Value>) -> Result<String, String> {
    let Some(nodes) = nodes.and_then(Value::as_array) else {
        return Ok(String::new());
    };
    let mut out = Vec::new();
    for node in nodes {
        let kind = node.get(0).and_then(Value::as_str).unwrap_or("");
        let attrs = node.get(1).cloned().unwrap_or(Value::Null);
        let d = match kind {
            "path" => attrs.get("d").and_then(Value::as_str).unwrap_or("").to_owned(),
            other => return Err(format!("unsupported SVG element `{other}`")),
        };
        let filled = attrs.get("fill").and_then(Value::as_str) == Some("currentColor");
        let stroked = attrs.get("stroke").and_then(Value::as_str) != Some("none");
        let mark = match (filled, stroked) {
            (true, true) => "B",
            (true, false) => "F",
            _ => "",
        };
        out.push(format!(
            "{mark}{}",
            d.split_whitespace().collect::<Vec<_>>().join(" ")
        ));
    }
    Ok(out.join("|"))
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', ',', '|'], " ").trim().to_owned()
}

fn build(dir: &Path) -> Result<usize, String> {
    let icons = read_json(&dir.join("icons.json"))?;
    let outline = read_json(&dir.join("tabler-nodes-outline.json"))?;
    let filled = read_json(&dir.join("tabler-nodes-filled.json"))?;
    let version = read_json(&dir.join("package.json"))?
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_owned();
    let icons = icons.as_object().ok_or("icons.json: an object expected")?;
    let mut names: Vec<&String> = icons.keys().collect();
    names.sort();
    let mut text = format!(
        "# Tabler Icons {version} (MIT, see TABLER_LICENSE), converted by `cargo xtask symbols`.\n\
         # name\\tcategory\\ttags\\toutline paths\\tfilled paths\n"
    );
    let mut n = 0;
    for name in names {
        let icon = &icons[name];
        let category = clean(icon.get("category").and_then(Value::as_str).unwrap_or(""));
        let tags: Vec<String> = icon
            .get("tags")
            .and_then(Value::as_array)
            .map(|t| {
                t.iter()
                    .map(|v| match v {
                        Value::String(s) => clean(s),
                        other => clean(&other.to_string()),
                    })
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let o = paths(outline.get(name.as_str())).map_err(|e| format!("{name}: {e}"))?;
        let f = paths(filled.get(name.as_str())).map_err(|e| format!("{name}: {e}"))?;
        if o.is_empty() && f.is_empty() {
            continue;
        }
        text.push_str(&format!("{name}\t{category}\t{}\t{o}\t{f}\n", tags.join(",")));
        n += 1;
    }
    let out = crate::root().join("crates/veka-symbols/data");
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    fs::write(out.join("tabler.txt"), text).map_err(|e| e.to_string())?;
    fs::copy(dir.join("LICENSE"), out.join("TABLER_LICENSE")).map_err(|e| e.to_string())?;
    Ok(n)
}
