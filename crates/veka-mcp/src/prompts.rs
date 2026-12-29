//! MCP prompts: `design_screen`, the principles and required rules of the Veka Guidelines before an AI
//! writes a screen.

use serde_json::{Value, json};
use veka_tooling::guidelines::{self, RuleLevel};

pub fn definitions() -> Value {
    json!([{
        "name": "design_screen",
        "title": "Design a Veka screen",
        "description": "The Veka Guidelines' principles, required rules and tokens, then the steps to write, check and look at a .vk screen.",
        "arguments": [
            { "name": "task", "description": "What the screen is for (« edit a contact », « export a report »).", "required": false }
        ]
    }])
}

pub fn get(name: &str, args: &Value) -> Option<Value> {
    if name != "design_screen" {
        return None;
    }
    let task = args.get("task").and_then(Value::as_str).unwrap_or("").trim();
    Some(json!({
        "description": "Design a Veka screen with the Veka Guidelines",
        "messages": [{ "role": "user", "content": { "type": "text", "text": design_screen(task) } }]
    }))
}

/// The prompt's text, built from the guidelines themselves so it never drifts from them.
pub fn design_screen(task: &str) -> String {
    let mut out = String::new();
    if task.is_empty() {
        out.push_str("Design a screen for a Veka app (Windows and macOS) in `.vk`.\n\n");
    } else {
        out.push_str(&format!(
            "Design a screen for a Veka app (Windows and macOS) in `.vk`: {task}.\n\n"
        ));
    }
    if let Some(p) = guidelines::page("modern-apps") {
        out.push_str("## Start here\n\n");
        out.push_str(p.markdown.trim_start_matches("# Modern apps").trim());
        out.push_str("\n\n");
    }
    if let Some(p) = guidelines::page("principles") {
        out.push_str("## Principles\n\n");
        for line in p.markdown.lines().filter(|l| l.starts_with("### ")) {
            out.push_str(&format!("- {}\n", line.trim_start_matches("### ")));
        }
        out.push('\n');
    }
    out.push_str("## Required rules (must)\n\n");
    for r in guidelines::rules().iter().filter(|r| r.level == RuleLevel::Must) {
        out.push_str(&format!("- {} {}\n", r.id, r.statement));
    }
    out.push_str(
        "\n## Tokens\n\nUse tokens, not literal numbers or colors: spacing `.xxs` 2, `.xs` 4, `.small` 8, `.medium` 12, \
         `.large` 16, `.xl` 24, `.xxl` 32; radius `.small`, `.medium`, `.large`; colors by role (`.accent`, `.success`, \
         `.warning`, `.danger`, `.secondary` text). `list_tokens` gives every value.\n\n\
         ## Steps\n\n\
         1. Decide what people came to know or do, and start from the complete screen closest to it (Immersive, Bento or Quiet). Read the pages that fit with `get_guideline` \
         (`components`, `presentations`, `forms-and-feedback`, `states`…).\n\
         2. Pick components with `list_components` and `describe_component` (it lists the rules that name each one).\n\
         3. Give buttons their role: `.cancel`, `.destructive`, `.primary`; put sheet and form buttons in an `ActionRow`.\n\
         4. Run `check_vk` and fix every error and every design warning (each cites its rule; use its `fix` when given).\n\
         5. Look at the result with `render_vk`, in light and dark (`dark: true`). If it looks like a form of 2010 (VG-MODERN-08), start its structure again.\n",
    );
    out
}
