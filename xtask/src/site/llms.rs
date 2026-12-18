//! `llms.txt` and `llms-full.txt` (<https://llmstxt.org>): the Veka Guidelines for AIs that do not use
//! the MCP server. Built from `Docs/guidelines/`, the same Markdown `veka-mcp` serves.

use std::fs;
use std::path::Path;

use super::{BASE_URL, write};

/// Writes `llms.txt`, `llms-full.txt` and `guidelines/<page>.md` into `out`.
pub fn build(root: &Path, out: &Path) -> Result<(), String> {
    let dir = root.join("Docs/guidelines");
    let mut pages = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "md") {
            let slug = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            pages.push((slug, text));
        }
    }
    // The overview first, then by order of the overview's links, then by name.
    let overview = pages
        .iter()
        .find(|p| p.0 == "README")
        .map(|p| p.1.clone())
        .ok_or("Docs/guidelines/README.md is missing")?;
    let rank = |slug: &str| {
        if slug == "README" {
            0
        } else {
            overview
                .find(&format!("({slug}.md)"))
                .map_or(usize::MAX, |i| i + 1)
        }
    };
    pages.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));

    let mut index = String::from(
        "# Veka\n\n\
         > Veka is a Rust UI library for Windows and macOS, used from Rust, C, C++, C#, Unreal and Unity, with a \
         SwiftUI-like declarative language (`.vk`). The Veka Guidelines say how to design a coherent Veka app; each \
         rule has a permanent id (`VG-BUTTON-03`) and a level (must or should).\n\n\
         With the MCP server (`veka mcp`), use the `design_screen` prompt and the `list_guidelines`, \
         `get_guideline`, `list_tokens` and `check_vk` tools instead of these files.\n\n\
         ## Veka Guidelines\n\n",
    );
    let mut full = String::from("# Veka Guidelines\n\n");
    for (slug, text) in &pages {
        let title = text
            .lines()
            .find_map(|l| l.strip_prefix("# "))
            .unwrap_or(slug)
            .trim();
        let rules: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("### "))
            .filter_map(|l| l.split_once(' ').map(|(id, _)| id))
            .filter(|id| id.starts_with("VG-"))
            .collect();
        let summary = if rules.is_empty() {
            String::new()
        } else {
            format!(": {}", rules.join(", "))
        };
        index.push_str(&format!("- [{title}]({BASE_URL}guidelines/{slug}.md){summary}\n"));
        write(
            &out.join("guidelines").join(format!("{slug}.md")),
            &links(text, ""),
        )?;
        full.push_str(&links(text, &format!("{BASE_URL}guidelines/")));
        full.push_str("\n\n");
    }
    index.push_str(&format!(
        "\n## Optional\n\n- [All the guidelines in one file]({BASE_URL}llms-full.txt)\n\
         - [Veka Design Check](https://github.com/TheMiniBoss/Veka/blob/main/Docs/DESIGN_CHECK.md): the rules checked automatically\n"
    ));
    write(&out.join("llms.txt"), &index)?;
    write(&out.join("llms-full.txt"), &full)?;
    Ok(())
}

/// Rewrites the relative links of a guidelines page: a sibling page gets `sibling` in front, a file of
/// `Docs/` (`../DESIGN_CHECK.md`) points to GitHub. Absolute links and anchors stay.
fn links(text: &str, sibling: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("](") {
        out.push_str(&rest[..i + 2]);
        rest = &rest[i + 2..];
        let end = rest.find(')').unwrap_or(rest.len());
        let target = &rest[..end];
        if target.starts_with("../") {
            // Relative to Docs/guidelines in the repository.
            let mut base = vec!["Docs", "guidelines"];
            let mut path = target;
            while let Some(p) = path.strip_prefix("../") {
                base.pop();
                path = p;
            }
            base.push(path);
            out.push_str("https://github.com/TheMiniBoss/Veka/blob/main/");
            out.push_str(&base.join("/"));
        } else if target.contains(':') || target.starts_with('#') || target.starts_with('/') {
            out.push_str(target);
        } else {
            out.push_str(sibling);
            out.push_str(target);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn links() {
        assert_eq!(
            super::links(
                "[a](b.md) [c](../D.md) [i](../../site/i.png) [e](https://x) [f](#g)",
                "U/"
            ),
            "[a](U/b.md) [c](https://github.com/TheMiniBoss/Veka/blob/main/Docs/D.md) \
             [i](https://github.com/TheMiniBoss/Veka/blob/main/site/i.png) [e](https://x) [f](#g)"
        );
    }
}
