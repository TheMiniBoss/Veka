//! The indentation of a `TextEditor`: Tab and Shift+Tab, the line break that keeps (or increases) the indent,
//! and the closing brace that goes back to the level of the opening line.
//!
//! Pure functions on (text, selection in bytes): they tell what to replace and where to put the selection,
//! and the field applies it all in a single change (undone at once).

use std::ops::Range;

/// One level of indent: four spaces.
pub const UNIT: &str = "    ";

/// A change: replace `replace` with `with`, then select `select` (bytes of the new text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub replace: Range<usize>,
    pub with: String,
    pub select: Range<usize>,
}

fn line_start(text: &str, i: usize) -> usize {
    text[..i].rfind('\n').map_or(0, |p| p + 1)
}

fn line_end(text: &str, i: usize) -> usize {
    text[i..].find('\n').map_or(text.len(), |p| i + p)
}

/// The blanks at the start of `s`.
fn leading(s: &str) -> &str {
    &s[..s.len() - s.trim_start_matches([' ', '\t']).len()]
}

/// Removes one level of indent at the start of the line: a tab, or up to four spaces.
fn dedent(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix('\t') {
        return rest;
    }
    let spaces = line.len() - line.trim_start_matches(' ').len();
    &line[spaces.min(UNIT.len())..]
}

/// Tab (`back`: Shift+Tab). Without a selection over several lines, Tab writes one level of indent in place
/// of the selection; otherwise (or with Shift) each line touched moves forward or back by one level.
pub fn tab(text: &str, sel: Range<usize>, back: bool) -> Change {
    let multi = text[sel.clone()].contains('\n');
    if !back && !multi {
        let at = sel.start + UNIT.len();
        return Change {
            replace: sel,
            with: UNIT.to_string(),
            select: at..at,
        };
    }
    let start = line_start(text, sel.start);
    // A selection that ends at the very start of a line does not touch this line.
    let last = if sel.end > sel.start && line_start(text, sel.end) == sel.end {
        sel.end - 1
    } else {
        sel.end
    };
    let end = line_end(text, last.max(start));
    let old = &text[start..end];
    let lines: Vec<String> = old
        .split('\n')
        .map(|l| {
            if back {
                dedent(l).to_string()
            } else if l.trim().is_empty() {
                l.to_string()
            } else {
                format!("{UNIT}{l}")
            }
        })
        .collect();
    let with = lines.join("\n");
    let select = if sel.is_empty() {
        // Shift+Tab without a selection: the cursor follows its line.
        let removed = old.len() - with.len();
        let at = sel.start.saturating_sub(removed).max(start);
        at..at
    } else {
        start..start + with.len()
    };
    Change {
        replace: start..end,
        with,
        select,
    }
}

fn closer_of(open: char) -> Option<char> {
    match open {
        '{' => Some('}'),
        '(' => Some(')'),
        '[' => Some(']'),
        _ => None,
    }
}

/// Return: the new line keeps the indent of the line of the cursor. In code (`code`), after `{`, `(` or `[`
/// it moves forward by one level; if the closing one follows the cursor, it goes to its own line, at the
/// level of the opening one.
pub fn enter(text: &str, sel: Range<usize>, code: bool) -> Change {
    let start = line_start(text, sel.start);
    let indent = leading(&text[start..sel.start]).to_string();
    let open = code
        .then(|| text[start..sel.start].trim_end().chars().last())
        .flatten()
        .and_then(closer_of);
    let Some(close) = open else {
        let with = format!("\n{indent}");
        let at = sel.start + with.len();
        return Change {
            replace: sel,
            with,
            select: at..at,
        };
    };
    let inner = format!("{indent}{UNIT}");
    let after = &text[sel.end..line_end(text, sel.end)];
    let rest = after.trim_start_matches([' ', '\t']);
    if rest.starts_with(close) {
        let blanks = after.len() - rest.len();
        let head = format!("\n{inner}");
        let at = sel.start + head.len();
        Change {
            replace: sel.start..sel.end + blanks,
            with: format!("{head}\n{indent}"),
            select: at..at,
        }
    } else {
        let with = format!("\n{inner}");
        let at = sel.start + with.len();
        Change {
            replace: sel,
            with,
            select: at..at,
        }
    }
}

/// A closing one (`}`, `)`, `]`) typed at the start of a line (after blanks only) moves back by one level.
pub fn close(text: &str, sel: Range<usize>, c: char) -> Option<Change> {
    if !matches!(c, '}' | ')' | ']') {
        return None;
    }
    let start = line_start(text, sel.start);
    let before = &text[start..sel.start];
    if before.is_empty() || !before.trim().is_empty() {
        return None;
    }
    let with = format!("{}{c}", dedent(before));
    let at = start + with.len();
    Some(Change {
        replace: start..sel.end,
        with,
        select: at..at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, c: &Change) -> String {
        format!("{}{}{}", &text[..c.replace.start], c.with, &text[c.replace.end..])
    }

    #[test]
    fn tab_inserts_a_level() {
        let c = tab("ab", 1..1, false);
        assert_eq!(apply("ab", &c), "a    b");
        assert_eq!(c.select, 5..5);
    }

    #[test]
    fn tab_indents_and_dedents_selected_lines() {
        let t = "a\nb\n\nc\nd";
        // From "a" to the start of "c": "c" is not touched, the empty line stays empty.
        let c = tab(t, 0..5, false);
        assert_eq!(apply(t, &c), "    a\n    b\n\nc\nd");
        let t2 = apply(t, &c);
        assert_eq!(&t2[c.select.clone()], "    a\n    b\n");
        let back = tab(&t2, c.select.clone(), true);
        assert_eq!(apply(&t2, &back), t);
    }

    #[test]
    fn shift_tab_moves_the_cursor_with_its_line() {
        let t = "x\n      y";
        let c = tab(t, 9..9, true);
        assert_eq!(apply(t, &c), "x\n  y");
        assert_eq!(c.select, 5..5);
        // Nothing to remove: nothing changes.
        let c = tab("y", 0..0, true);
        assert_eq!(apply("y", &c), "y");
    }

    #[test]
    fn enter_keeps_indent() {
        let t = "    Text(\"a\")";
        let c = enter(t, t.len()..t.len(), true);
        assert_eq!(apply(t, &c), "    Text(\"a\")\n    ");
        assert_eq!(c.select.start, apply(t, &c).len());
    }

    #[test]
    fn enter_after_brace_indents_and_splits_the_pair() {
        let t = "view App {}";
        let c = enter(t, 10..10, true);
        let r = apply(t, &c);
        assert_eq!(r, "view App {\n    \n}");
        assert_eq!(c.select, 15..15);
        // Without a closing one behind: only one more level.
        let t = "  VStack {  ";
        let c = enter(t, t.len()..t.len(), true);
        assert_eq!(apply(t, &c), "  VStack {  \n      ");
        // Outside code: the indent is kept, without one more level.
        let t = "  liste {";
        let c = enter(t, t.len()..t.len(), false);
        assert_eq!(apply(t, &c), "  liste {\n  ");
    }

    #[test]
    fn closing_brace_dedents() {
        let t = "a {\n        ";
        let c = close(t, t.len()..t.len(), '}').unwrap();
        assert_eq!(apply(t, &c), "a {\n    }");
        assert_eq!(c.select.start, apply(t, &c).len());
        assert!(close("x }", 2..2, '}').is_none());
        assert!(close("\n", 1..1, '}').is_none());
        assert!(close("    ", 4..4, 'a').is_none());
    }
}
