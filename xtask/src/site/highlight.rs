//! A tiny build-time syntax highlighter for the code blocks of the website.
//!
//! It only knows what the documentation needs: comments, strings, numbers, keywords, types, calls and the
//! `@Attributes` of `.vk`. Everything else is printed as is. The output is HTML-escaped.

use super::esc;

struct Lang {
    keywords: &'static [&'static str],
    line_comment: &'static str,
    attributes: bool,
}

const RUST: &[&str] = &[
    "fn", "let", "mut", "use", "pub", "struct", "enum", "impl", "trait", "for", "in", "if", "else", "match",
    "move", "return", "mod", "const", "static", "self", "Self", "as", "where", "loop", "while", "true",
    "false", "unsafe", "crate", "dyn", "type",
];
const VK: &[&str] = &[
    "view", "import", "var", "let", "func", "if", "else", "for", "in", "return", "true", "false", "struct",
    "enum", "timeline", "model", "nil",
];
const C: &[&str] = &[
    "int", "void", "const", "char", "float", "double", "unsigned", "static", "struct", "enum", "typedef",
    "return", "if", "else", "for", "while", "sizeof", "NULL", "true", "false", "bool", "size_t", "uint32_t",
    "uint8_t", "int32_t", "include", "define",
];
const CSHARP: &[&str] = &[
    "using",
    "namespace",
    "class",
    "public",
    "private",
    "static",
    "void",
    "var",
    "new",
    "return",
    "if",
    "else",
    "foreach",
    "for",
    "in",
    "int",
    "float",
    "string",
    "bool",
    "true",
    "false",
    "null",
    "this",
    "readonly",
];
const SHELL: &[&str] = &["cd", "git", "cargo", "cmake", "veka", "sudo", "export", "echo"];

fn lang(name: &str) -> Option<Lang> {
    let (keywords, line_comment, attributes) = match name {
        "rust" | "rs" => (RUST, "//", false),
        "vk" => (VK, "//", true),
        "c" | "cpp" | "c++" | "h" => (C, "//", false),
        "csharp" | "cs" | "c#" => (CSHARP, "//", false),
        "sh" | "bash" | "shell" | "powershell" | "ps1" => (SHELL, "#", false),
        "toml" | "ini" => (&[][..], "#", false),
        "json" => (&["true", "false", "null"][..], "\u{0}", false),
        _ => return None,
    };
    Some(Lang {
        keywords,
        line_comment,
        attributes,
    })
}

fn span(out: &mut String, class: &str, text: &str) {
    out.push_str("<span class=\"");
    out.push_str(class);
    out.push_str("\">");
    out.push_str(&esc(text));
    out.push_str("</span>");
}

/// Highlights `code` as `name`; unknown languages are only escaped.
pub fn highlight(name: &str, code: &str) -> String {
    let Some(lang) = lang(&name.to_ascii_lowercase()) else {
        return esc(code);
    };
    let chars: Vec<char> = code.chars().collect();
    let mut out = String::with_capacity(code.len() * 2);
    let mut i = 0;
    let comment: Vec<char> = lang.line_comment.chars().collect();
    while i < chars.len() {
        let c = chars[i];
        // Line comment.
        if chars[i..].starts_with(&comment) {
            let end = chars[i..]
                .iter()
                .position(|&x| x == '\n')
                .map_or(chars.len(), |p| i + p);
            span(&mut out, "c", &chars[i..end].iter().collect::<String>());
            i = end;
        // Block comment (C-like languages).
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            let mut end = i + 2;
            while end < chars.len() && !(chars[end] == '*' && chars.get(end + 1) == Some(&'/')) {
                end += 1;
            }
            let end = (end + 2).min(chars.len());
            span(&mut out, "c", &chars[i..end].iter().collect::<String>());
            i = end;
        // String.
        } else if c == '"' {
            let mut end = i + 1;
            while end < chars.len() && chars[end] != '"' && chars[end] != '\n' {
                end += if chars[end] == '\\' { 2 } else { 1 };
            }
            let end = (end + 1).min(chars.len());
            span(&mut out, "s", &chars[i..end].iter().collect::<String>());
            i = end;
        // Number.
        } else if c.is_ascii_digit() {
            let mut end = i;
            while end < chars.len()
                && (chars[end].is_ascii_alphanumeric() || chars[end] == '.' || chars[end] == '_')
            {
                end += 1;
            }
            span(&mut out, "n", &chars[i..end].iter().collect::<String>());
            i = end;
        // `@State`, `@Param`: attributes of `.vk`.
        } else if lang.attributes && c == '@' {
            let mut end = i + 1;
            while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
                end += 1;
            }
            span(&mut out, "a", &chars[i..end].iter().collect::<String>());
            i = end;
        } else if c.is_alphabetic() || c == '_' {
            let mut end = i;
            while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
                end += 1;
            }
            let word: String = chars[i..end].iter().collect();
            let after = chars.get(end).copied();
            let before = if i > 0 { chars[i - 1] } else { ' ' };
            if lang.keywords.contains(&word.as_str()) {
                span(&mut out, "k", &word);
            } else if after == Some('(') || (before == '.' && after == Some('!')) {
                span(&mut out, "f", &word);
            } else if word.chars().next().is_some_and(char::is_uppercase) {
                span(&mut out, "t", &word);
            } else {
                out.push_str(&esc(&word));
            }
            i = end;
        } else {
            out.push_str(&esc(&c.to_string()));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_vk() {
        let html = highlight("vk", "@State var n = 0 // x");
        assert!(html.contains("<span class=\"a\">@State</span>"));
        assert!(html.contains("<span class=\"k\">var</span>"));
        assert!(html.contains("<span class=\"c\">// x</span>"));
    }

    #[test]
    fn escapes_unknown_languages() {
        assert_eq!(highlight("text", "a < b"), "a &lt; b");
    }
}
