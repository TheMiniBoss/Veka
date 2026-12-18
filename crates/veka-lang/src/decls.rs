//! The declarations of a `.vk` file, with their place in its text: each view written in the body of a
//! view or a window (`Text("a").padding()`, `VStack { … }`, `lyoka.Scene { … }`), from its name to the end
//! of its modifiers. Veka Editor uses them to link the code, the preview and the panels of plugins.

use std::collections::HashMap;
use std::ops::Range;

use crate::Span;
use crate::ast::{Expr, ExprKind, Item, Stmt};
use crate::lexer::{Locations, Tok, Token};

/// A view written in the file: its name, its bytes in the text (with its arguments, its content and its
/// modifiers), and the line and column (from 1) where it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub range: Range<usize>,
    pub line: u32,
    pub column: u32,
    /// Its place in the tree of declarations: the indices from the root, `"0.2.1"` (the second view of
    /// the content of the third view of the first one). It holds until the text changes above it.
    pub id: String,
    /// The index of its parent in the list of `declarations`, if it has one.
    pub parent: Option<usize>,
}

/// A declaration and the tokens it spans.
struct Found {
    decl: Declaration,
    /// Its name (the last token of `prefix.Name`), and its last token.
    name_tok: usize,
    last_tok: usize,
}

/// The tokens of a text, and the bytes of each.
struct Text {
    tokens: Vec<Token>,
    loc: Locations,
}

impl Text {
    fn bytes(&self, i: usize) -> Option<Range<usize>> {
        let t = &self.tokens.get(i)?.span;
        self.loc.ranges.get(&(t.line, t.col)).cloned()
    }

    fn punct(&self, i: usize, p: &str) -> bool {
        matches!(self.tokens.get(i).map(|t| &t.tok), Some(Tok::Punct(q)) if *q == p)
    }
}

/// The declarations of `source`, in the order of the text (a parent before its children).
pub fn declarations(source: &str) -> Vec<Declaration> {
    analyze(source).1.into_iter().map(|f| f.decl).collect()
}

fn analyze(source: &str) -> (Text, Vec<Found>) {
    let mut loc = Locations::default();
    let (tokens, errors) = crate::lexer::scan(source, Span::START, Some(&mut loc));
    let (module, _) = crate::parser::parse_tokens((tokens.clone(), errors));
    let loc = loc;
    let mut starts = Vec::new();
    for item in &module.items {
        match item {
            Item::View(v) => stmts(&v.body, &mut starts),
            Item::Window(w) => stmts(&w.body, &mut starts),
            _ => {}
        }
    }
    let at: HashMap<(u32, u32), usize> = tokens
        .iter()
        .enumerate()
        .map(|(i, t)| ((t.span.line, t.span.col), i))
        .collect();
    let mut out: Vec<Found> = starts
        .into_iter()
        .filter_map(|(name, span)| {
            let first = *at.get(&(span.line, span.col))?;
            // A plugin's view starts at its prefix (its place is the one of its name).
            let head = match first.checked_sub(2).map(|p| (&tokens[p], &tokens[p + 1].tok)) {
                Some((p, Tok::Punct("."))) if name.contains('.') && matches!(p.tok, Tok::Ident(_)) => p.span,
                _ => span,
            };
            let start = loc.ranges.get(&(head.line, head.col))?.start;
            let last = chain_end(&tokens, first);
            let t = &tokens[last].span;
            let end = loc.ranges.get(&(t.line, t.col))?.end;
            Some(Found {
                decl: Declaration {
                    name,
                    range: start..end,
                    line: span.line,
                    column: span.col,
                    id: String::new(),
                    parent: None,
                },
                name_tok: first,
                last_tok: last,
            })
        })
        .collect();
    out.sort_by_key(|f| (f.decl.range.start, std::cmp::Reverse(f.decl.range.end)));
    out.dedup_by(|a, b| a.decl == b.decl);
    // The tree: a declaration's parent is the closest one before it whose text holds it.
    let mut open: Vec<usize> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut roots = 0;
    for i in 0..out.len() {
        let r = out[i].decl.range.clone();
        while let Some(&p) = open.last()
            && !(out[p].decl.range.start <= r.start && r.end <= out[p].decl.range.end)
        {
            open.pop();
        }
        let (parent, index) = match open.last() {
            Some(&p) => {
                counts[p] += 1;
                (Some(p), counts[p] - 1)
            }
            None => {
                roots += 1;
                (None, roots - 1)
            }
        };
        out[i].decl.id = match parent {
            Some(p) => format!("{}.{index}", out[p].decl.id),
            None => index.to_string(),
        };
        out[i].decl.parent = parent;
        counts.push(0);
        open.push(i);
    }
    (Text { tokens, loc }, out)
}

/// The innermost declaration whose text holds the byte `offset` (its end included: the cursor just after
/// `Text("a")` is still in it).
pub fn declaration_at(source: &str, offset: usize) -> Option<Declaration> {
    declarations(source)
        .into_iter()
        .filter(|d| d.range.start <= offset && offset <= d.range.end)
        .min_by_key(|d| d.range.len())
}

/// The argument `label` of the declaration `id` as written (`"[0, 1, 2]"`), if it has one.
pub fn argument_text(source: &str, id: &str, label: &str) -> Option<String> {
    let (text, found) = analyze(source);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let (_, args) = arguments(&text, f)?;
    let (_, value) = args.into_iter().find(|(l, _)| l.as_deref() == Some(label))?;
    Some(source[value].to_string())
}

/// Sets the argument `label` of the declaration `id` to `value` (`.vk` code), adding it at the end of its
/// arguments when it has none. `None`: no such declaration, or the text would no longer read.
pub fn set_argument(source: &str, id: &str, label: &str, value: &str) -> Option<String> {
    let (text, found) = analyze(source);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let (edit, with) = match arguments(&text, f) {
        Some((parens, args)) => match args.iter().find(|(l, _)| l.as_deref() == Some(label)) {
            Some((_, v)) => (v.clone(), value.to_string()),
            None => match args.last() {
                Some((_, last)) => (last.end..last.end, format!(", {label}: {value}")),
                None => (parens.start + 1..parens.end - 1, format!("{label}: {value}")),
            },
        },
        None => {
            let end = text.bytes(f.name_tok)?.end;
            (end..end, format!("({label}: {value})"))
        }
    };
    checked(source, edit, &with)
}

/// Writes `code` (one view, `.vk`) as the child `index` of the declaration `id`, on its own line (at the
/// end when `index` is past its children). `None`: no such declaration, or the text would no longer read.
pub fn insert_child(source: &str, id: &str, index: usize, code: &str) -> Option<String> {
    let (text, found) = analyze(source);
    let at = found.iter().position(|f| f.decl.id == id)?;
    let f = &found[at];
    let children: Vec<&Found> = found.iter().filter(|c| c.decl.parent == Some(at)).collect();
    let pad = indent(source, f.decl.range.start);
    let inner = format!("{pad}    ");
    if let Some(c) = children.get(index) {
        let line = line_start(source, c.decl.range.start);
        let pad = indent(source, c.decl.range.start);
        return checked(source, line..line, &format!("{pad}{code}\n"));
    }
    if let Some(c) = children.last() {
        let pad = indent(source, c.decl.range.start);
        let end = c.decl.range.end;
        return checked(source, end..end, &format!("\n{pad}{code}"));
    }
    // No child yet: inside its braces, or in new ones after its arguments.
    match content_braces(&text, f) {
        Some(braces) => checked(
            source,
            braces.start + 1..braces.end - 1,
            &format!("\n{inner}{code}\n{pad}"),
        ),
        None => {
            let end = match arguments(&text, f) {
                Some((parens, _)) => parens.end,
                None => text.bytes(f.name_tok)?.end,
            };
            checked(source, end..end, &format!(" {{\n{inner}{code}\n{pad}}}"))
        }
    }
}

/// Removes the declaration `id` (with its line, when nothing else is written on it). `None`: no such
/// declaration, or the text would no longer read.
pub fn remove(source: &str, id: &str) -> Option<String> {
    let (_, found) = analyze(source);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let r = f.decl.range.clone();
    let start = line_start(source, r.start);
    let end = source[r.end..].find('\n').map_or(source.len(), |n| r.end + n);
    let alone = source[start..r.start].trim().is_empty() && source[r.end..end].trim().is_empty();
    let edit = if alone {
        start..(end + 1).min(source.len())
    } else {
        r
    };
    checked(source, edit, "")
}

/// `source` with `range` replaced by `with`, if it still reads as well as before (no new error).
fn checked(source: &str, range: Range<usize>, with: &str) -> Option<String> {
    let mut out = String::with_capacity(source.len() + with.len());
    out.push_str(&source[..range.start]);
    out.push_str(with);
    out.push_str(&source[range.end..]);
    let errors = |t: &str| crate::parser::parse(t).1.len();
    (errors(&out) <= errors(source)).then_some(out)
}

fn line_start(source: &str, at: usize) -> usize {
    source[..at].rfind('\n').map_or(0, |n| n + 1)
}

/// The spaces before the first character of the line of `at`.
fn indent(source: &str, at: usize) -> String {
    let line = &source[line_start(source, at)..];
    line.chars().take_while(|c| *c == ' ' || *c == '\t').collect()
}

/// The parentheses of a declaration's arguments (bytes, both included), and each argument: its label and
/// the bytes of its value.
#[allow(clippy::type_complexity)]
fn arguments(text: &Text, f: &Found) -> Option<(Range<usize>, Vec<(Option<String>, Range<usize>)>)> {
    let open = f.name_tok + 1;
    if !text.punct(open, "(") {
        return None;
    }
    let close = matching(text, open)?;
    let mut args = Vec::new();
    let mut i = open + 1;
    while i < close {
        // One argument: up to a comma at its own depth.
        let mut j = i;
        let mut depth = 0i32;
        while j < close {
            match &text.tokens[j].tok {
                Tok::Punct("(" | "[" | "{") => depth += 1,
                Tok::Punct(")" | "]" | "}") => depth -= 1,
                Tok::Punct(",") if depth == 0 => break,
                _ => {}
            }
            j += 1;
        }
        let (label, from) = match (&text.tokens[i].tok, text.punct(i + 1, ":")) {
            (Tok::Ident(l), true) => (Some(l.clone()), i + 2),
            _ => (None, i),
        };
        if from < j {
            let a = text.bytes(from)?.start;
            let b = text.bytes(j - 1)?.end;
            args.push((label, a..b));
        }
        i = j + 1;
    }
    Some((text.bytes(open)?.start..text.bytes(close)?.end, args))
}

/// The braces of a declaration's content (bytes, both included), right after its name or arguments.
fn content_braces(text: &Text, f: &Found) -> Option<Range<usize>> {
    let mut i = f.name_tok + 1;
    if text.punct(i, "(") {
        i = matching(text, i)? + 1;
    }
    if !text.punct(i, "{") || i > f.last_tok {
        return None;
    }
    let close = matching(text, i)?;
    Some(text.bytes(i)?.start..text.bytes(close)?.end)
}

/// The token that closes the bracket opening at `open`.
fn matching(text: &Text, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (j, t) in text.tokens.iter().enumerate().skip(open) {
        match &t.tok {
            Tok::Punct("(" | "[" | "{") => depth += 1,
            Tok::Punct(")" | "]" | "}") => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            Tok::Eof => return None,
            _ => {}
        }
    }
    None
}

fn stmts(body: &[Stmt], out: &mut Vec<(String, Span)>) {
    for s in body {
        match s {
            Stmt::Expr(e) => view(e, out),
            Stmt::If { then, els, .. } => {
                stmts(then, out);
                if let Some(e) = els {
                    stmts(e, out);
                }
            }
            Stmt::Let { .. } | Stmt::Emit { .. } | Stmt::Assign { .. } => {}
        }
    }
}

fn capitalized(n: &str) -> bool {
    n.chars().next().is_some_and(char::is_uppercase)
}

/// A plugin's view: `prefix.Name`.
fn plugin_name(recv: &Expr, name: &str) -> Option<String> {
    match &recv.kind {
        ExprKind::Ident(p) if !capitalized(p) && capitalized(name) => Some(format!("{p}.{name}")),
        _ => None,
    }
}

/// An expression in the place of a view: the view it declares, and those of its content.
fn view(e: &Expr, out: &mut Vec<(String, Span)>) {
    match &e.kind {
        ExprKind::Ident(n) if capitalized(n) => out.push((n.clone(), e.span)),
        ExprKind::Member { recv, name } => match plugin_name(recv, name) {
            Some(n) => out.push((n, e.span)),
            None => view(recv, out),
        },
        ExprKind::Call { callee, trailing, .. } => {
            match &callee.kind {
                ExprKind::Ident(n) if capitalized(n) => out.push((n.clone(), e.span)),
                ExprKind::Member { recv, name } => match plugin_name(recv, name) {
                    Some(n) => out.push((n, e.span)),
                    // A modifier: the view it changes, and the views of its closure (`.overlay { … }`).
                    None => view(recv, out),
                },
                _ => {}
            }
            if let Some(c) = trailing {
                stmts(&c.body, out);
            }
        }
        ExprKind::Ternary { then, els, .. } => {
            view(then, out);
            view(els, out);
        }
        _ => {}
    }
}

/// The last token of the view that starts at `first`: its name (`prefix.Name`), its arguments, its content,
/// and its modifiers (`.padding()`, also on the next lines).
fn chain_end(t: &[Token], first: usize) -> usize {
    let punct = |i: usize, p: &str| matches!(t.get(i).map(|t| &t.tok), Some(Tok::Punct(q)) if *q == p);
    let ident = |i: usize| matches!(t.get(i).map(|t| &t.tok), Some(Tok::Ident(_)));
    let skip_newlines = |mut i: usize| {
        while matches!(t.get(i).map(|t| &t.tok), Some(Tok::Newline)) {
            i += 1;
        }
        i
    };
    // The closing token of the bracket that opens at `i`.
    let close = |i: usize, open: &str, shut: &str| {
        let mut depth = 0usize;
        for (j, tok) in t.iter().enumerate().skip(i) {
            match &tok.tok {
                Tok::Punct(p) if *p == open => depth += 1,
                Tok::Punct(p) if *p == shut => {
                    depth -= 1;
                    if depth == 0 {
                        return j;
                    }
                }
                Tok::Eof => return j.saturating_sub(1),
                _ => {}
            }
        }
        t.len().saturating_sub(1)
    };
    let mut last = first;
    // `prefix.Name`.
    if punct(first + 1, ".") && ident(first + 2) {
        last = first + 2;
    }
    // Its arguments and its content.
    if punct(last + 1, "(") {
        last = close(last + 1, "(", ")");
    }
    if punct(last + 1, "{") {
        last = close(last + 1, "{", "}");
    }
    // Its modifiers.
    loop {
        let dot = skip_newlines(last + 1);
        if !(punct(dot, ".") && ident(dot + 1)) {
            break;
        }
        last = dot + 1;
        if punct(last + 1, "(") {
            last = close(last + 1, "(", ")");
        }
        if punct(last + 1, "{") {
            last = close(last + 1, "{", "}");
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_cover_their_arguments_content_and_modifiers() {
        let src = "view App {\n    VStack(spacing: 4) {\n        Text(\"a\")\n            .padding()\n        lyoka.Scene { Camera(fov: 60) }\n    }\n    .frame(width: 10)\n}\n";
        let d = declarations(src);
        let names: Vec<&str> = d.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["VStack", "Text", "lyoka.Scene", "Camera"]);
        let text = |d: &Declaration| &src[d.range.clone()];
        assert!(text(&d[0]).starts_with("VStack(spacing: 4) {"));
        assert!(text(&d[0]).ends_with(".frame(width: 10)"));
        assert_eq!(text(&d[1]), "Text(\"a\")\n            .padding()");
        assert_eq!(text(&d[2]), "lyoka.Scene { Camera(fov: 60) }");
        assert_eq!(text(&d[3]), "Camera(fov: 60)");
        assert_eq!((d[1].line, d[1].column), (3, 9));
        // The innermost declaration under a byte.
        let at = src.find("fov").unwrap();
        assert_eq!(declaration_at(src, at).unwrap().name, "Camera");
        let at = src.find("padding").unwrap();
        assert_eq!(declaration_at(src, at).unwrap().name, "Text");
        assert_eq!(declaration_at(src, 0), None);
        // Their places in the tree.
        let ids: Vec<&str> = d.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["0", "0.0", "0.1", "0.1.0"]);
        assert_eq!(d[3].parent, Some(2));
    }

    const SCENE: &str = "view App {\n    lyoka.Scene {\n        lyoka.Model(path: \"a.glb\", position: [0, 0, 0])\n        lyoka.Light()\n    }\n    Text(\"x\")\n}\n";

    #[test]
    fn arguments_are_read_and_set() {
        assert_eq!(
            argument_text(SCENE, "0.0", "position").as_deref(),
            Some("[0, 0, 0]")
        );
        assert_eq!(argument_text(SCENE, "0.0", "scale"), None);
        let moved = set_argument(SCENE, "0.0", "position", "[1, 2, 3]").unwrap();
        assert!(
            moved.contains("lyoka.Model(path: \"a.glb\", position: [1, 2, 3])"),
            "{moved}"
        );
        // A new argument goes at the end; a view without parentheses gets them.
        let scaled = set_argument(SCENE, "0.0", "scale", "2").unwrap();
        assert!(scaled.contains("position: [0, 0, 0], scale: 2)"), "{scaled}");
        let lit = set_argument(SCENE, "0.1", "intensity", "0.5").unwrap();
        assert!(lit.contains("lyoka.Light(intensity: 0.5)"), "{lit}");
        let scene = set_argument(SCENE, "0", "fov", "60").unwrap();
        assert!(scene.contains("lyoka.Scene(fov: 60) {"), "{scene}");
        // A value that does not read is refused.
        assert_eq!(set_argument(SCENE, "0.0", "position", "[1, 2"), None);
        assert_eq!(set_argument(SCENE, "9", "position", "1"), None);
    }

    #[test]
    fn children_are_inserted_and_removed() {
        let added = insert_child(SCENE, "0", 99, "lyoka.Entity(name: \"e\")").unwrap();
        assert!(
            added.contains("        lyoka.Light()\n        lyoka.Entity(name: \"e\")\n    }"),
            "{added}"
        );
        let first = insert_child(SCENE, "0", 0, "lyoka.Camera()").unwrap();
        assert!(
            first.contains("{\n        lyoka.Camera()\n        lyoka.Model("),
            "{first}"
        );
        // A view without content gets braces.
        let inside = insert_child(SCENE, "0.1", 0, "lyoka.Shadow()").unwrap();
        assert!(
            inside.contains("        lyoka.Light() {\n            lyoka.Shadow()\n        }\n"),
            "{inside}"
        );
        let gone = remove(SCENE, "0.0").unwrap();
        assert_eq!(
            gone,
            "view App {\n    lyoka.Scene {\n        lyoka.Light()\n    }\n    Text(\"x\")\n}\n"
        );
        assert_eq!(insert_child(SCENE, "0", 0, "lyoka.Camera("), None);
    }
}
