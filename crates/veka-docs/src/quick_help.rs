//! Quick Help: what the view or modifier named at a place of a `.vk` is.

use std::sync::OnceLock;

use veka_tooling::{ComponentInfo, ComponentKind};

/// The short help of a view or a modifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickHelp {
    /// Its page in the documentation: `view/Button`, `modifier/padding`.
    pub id: String,
    /// `Button`, `.padding`.
    pub title: String,
    /// `View` or `Modifier`.
    pub kind: &'static str,
    pub summary: String,
    /// The names of its parameters, separated by commas.
    pub params: String,
}

/// The view or modifier named at `offset` (in bytes) of the `.vk` source `code`, if there is one there.
pub fn quick_help(code: &str, offset: usize) -> Option<QuickHelp> {
    static COMPONENTS: OnceLock<Vec<ComponentInfo>> = OnceLock::new();
    let (name, after_dot) = name_at(code, offset)?;
    let wanted = if after_dot {
        ComponentKind::Modifier
    } else {
        ComponentKind::View
    };
    let found = COMPONENTS
        .get_or_init(veka_tooling::components)
        .iter()
        .find(|c| c.kind == wanted && c.name == name)?;
    let (prefix, title, kind) = if after_dot {
        ("modifier", format!(".{name}"), "Modifier")
    } else {
        ("view", name.to_string(), "View")
    };
    Some(QuickHelp {
        id: format!("{prefix}/{name}"),
        title,
        kind,
        summary: crate::pages::sentence(&found.doc),
        params: found
            .params
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    })
}

/// The name at `offset`, and whether it is written as a modifier, after a dot that follows a view. A value of
/// an option (`.title` in `.font(.title)`) is neither.
fn name_at(code: &str, offset: usize) -> Option<(&str, bool)> {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut at = offset.min(code.len());
    while !code.is_char_boundary(at) {
        at -= 1;
    }
    let start = code[..at]
        .char_indices()
        .rev()
        .find(|(_, c)| !is_name(*c))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let end = code[at..].find(|c| !is_name(c)).map_or(code.len(), |i| at + i);
    if start >= end {
        return None;
    }
    let Some(before) = code[..start].strip_suffix('.') else {
        return Some((&code[start..end], false));
    };
    let value = before
        .trim_end_matches([' ', '\t'])
        .ends_with(['(', ':', ',', '=', '?', '[']);
    (!value).then(|| (&code[start..end], true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_under_the_click_gives_its_help() {
        let code = "VStack {\n    Text(\"Hi\")\n        .padding(8)\n        .font(.title)\n}";
        let at = |needle: &str| code.find(needle).unwrap() + 1;
        assert_eq!(quick_help(code, at("Text")).unwrap().id, "view/Text");
        let padding = quick_help(code, at("padding")).unwrap();
        assert_eq!(
            (padding.id.as_str(), padding.title.as_str(), padding.kind),
            ("modifier/padding", ".padding", "Modifier")
        );
        assert!(padding.summary.ends_with('.'), "{}", padding.summary);
        // Just after the word still counts.
        let end = code.find("Text").unwrap() + 4;
        assert_eq!(quick_help(code, end).unwrap().id, "view/Text");
        // A value of an option, a text and empty places are no help.
        assert_eq!(quick_help(code, at("title")), None);
        assert_eq!(quick_help(code, at("Hi")), None);
        assert_eq!(quick_help(code, code.len()), None);
        assert_eq!(quick_help("é.é", 1), None);
    }
}
