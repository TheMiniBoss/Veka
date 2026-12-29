//! `AGENTS.md`, the file coding assistants (ChatGPT Codex, Claude Code, Cursor…) read in a project: what a modern Veka
//! app looks like, complete screens to start from, and how to check the result.

use std::fs;
use std::io;
use std::path::Path;

/// The page of the Veka Guidelines the guide is made of.
const MODERN: &str = include_str!("../../../Docs/guidelines/modern-apps.md");

const BEGIN: &str = "<!-- veka:begin -->";
const END: &str = "<!-- veka:end -->";

/// The language of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppLanguage {
    Vk,
    Rust,
}

/// The guide, between its two marks.
pub fn guide(language: AppLanguage) -> String {
    let intro = match language {
        AppLanguage::Vk => {
            "This app is written in `.vk`, the language of Veka, close to SwiftUI. Its screens are in `Sources/`, its entry is \
             `Sources/App.vk`.\n\n\
             - Before the first screen, choose one of the complete screens below, and adapt it. Don't start from a plain \
             stack with a title, fields and buttons.\n\
             - Every surface is made of Abstract Waves, Veka's material. Use another look only if the person asks for it.\n\
             - Check the code with `veka check --design`, and fix every warning.\n\
             - Look at each screen, in light and in dark, before saying it is done. With MCP, run `veka mcp`: `render_vk` \
             shows a screen, `list_components` and `describe_component` give the views that exist, `get_guideline` the \
             other rules."
        }
        AppLanguage::Rust => {
            "This app is written in Rust with Veka (`use veka::prelude::*;`), whose views are close to SwiftUI's.\n\n\
             - Before the first screen, read the example below, and adapt its structure. Don't start from a plain stack \
             with a title, fields and buttons.\n\
             - Every surface is made of Abstract Waves, Veka's material. Use another look only if the person asks for it.\n\
             - Run the app in a debug build: Veka prints its design warnings in the console. Fix every one.\n\
             - Look at each screen, in light and in dark, before saying it is done."
        }
    };
    format!(
        "{BEGIN}\n# Building this app with Veka\n\n{intro}\n- All the rules: \
         https://theminiboss.github.io/Veka/llms.txt\n\n{}\n{END}\n",
        page(language)
    )
}

/// The page for one language: without the screens of the other one, one heading level lower.
fn page(language: AppLanguage) -> String {
    let mut out = String::new();
    let mut code = false;
    let mut skipped = false;
    for line in MODERN.lines() {
        if line.starts_with("```") {
            code = !code;
        } else if !code && line.starts_with("## ") {
            skipped = (line == "## In Rust") != (language == AppLanguage::Rust);
        }
        if skipped {
            continue;
        }
        if !code && line.starts_with('#') {
            out.push('#');
        }
        out.push_str(line);
        out.push('\n');
    }
    // The three screens are only in the guide of a `.vk` app.
    for name in ["Immersive", "Bento", "Quiet"] {
        if language == AppLanguage::Rust {
            out = out.replace(&format!("[{name}](#{})", name.to_lowercase()), name);
        }
    }
    out.trim_end().to_string()
}

/// Writes the guide in `AGENTS.md` of `root`: a new file, or a part of the one that is there, whose other lines stay.
/// `CLAUDE.md`, which Claude Code reads instead, points to it when there is none.
pub fn write_guide(root: &Path, language: AppLanguage) -> io::Result<()> {
    let path = root.join("AGENTS.md");
    let old = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let new = merged(&old, &guide(language));
    if new != old {
        fs::write(&path, new)?;
    }
    let claude = root.join("CLAUDE.md");
    if !claude.exists() {
        fs::write(claude, "@AGENTS.md\n")?;
    }
    Ok(())
}

/// `old` with `guide` in place of the one it has, or after its last line.
fn merged(old: &str, guide: &str) -> String {
    if let Some(start) = old.find(BEGIN)
        && let Some(len) = old[start..].find(END)
    {
        let after = &old[start + len + END.len()..];
        return format!("{}{}{after}", &old[..start], guide.trim_end());
    }
    if old.trim().is_empty() {
        guide.to_string()
    } else {
        format!("{}\n\n{guide}", old.trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_gets_its_screens() {
        let vk = guide(AppLanguage::Vk);
        assert!(vk.contains("theme Bento {") && vk.contains("VG-MODERN-08") && vk.contains("VG-MODERN-09"));
        assert!(!vk.contains("```rust"));
        let rust = guide(AppLanguage::Rust);
        assert!(rust.contains("use veka::prelude::*;\n") && rust.contains("VG-MODERN-08"));
        assert!(!rust.contains("```vk") && !rust.contains("](#"));
        for g in [vk, rust] {
            assert_eq!(g.matches("```").count() % 2, 0);
            assert_eq!(g.lines().filter(|l| l.starts_with("# ")).count(), 1);
        }
    }

    #[test]
    fn the_lines_of_the_app_stay() {
        let mine = "# My rules\n\nUse tabs.\n";
        let once = merged(mine, &guide(AppLanguage::Vk));
        assert!(once.starts_with(mine));
        // A second time changes nothing, and a newer guide takes the place of the old one.
        assert_eq!(merged(&once, &guide(AppLanguage::Vk)), once);
        let moved = merged(&format!("{once}After.\n"), &guide(AppLanguage::Rust));
        assert!(moved.starts_with(mine) && moved.ends_with("After.\n"));
        assert_eq!(moved.matches(BEGIN).count(), 1);
        assert!(!moved.contains("theme Bento {"));
    }
}
