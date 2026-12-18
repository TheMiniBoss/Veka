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
}

/// The declarations of `source`, in the order of the text (a parent before its children).
pub fn declarations(source: &str) -> Vec<Declaration> {
    let mut loc = Locations::default();
    let (tokens, errors) = crate::lexer::scan(source, Span::START, Some(&mut loc));
    let (module, _) = crate::parser::parse_tokens((tokens.clone(), errors));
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
    let mut out: Vec<Declaration> = starts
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
            Some(Declaration {
                name,
                range: start..end,
                line: span.line,
                column: span.col,
            })
        })
        .collect();
    out.sort_by_key(|d| (d.range.start, std::cmp::Reverse(d.range.end)));
    out.dedup();
    out
}

/// The innermost declaration whose text holds the byte `offset` (its end included: the cursor just after
/// `Text("a")` is still in it).
pub fn declaration_at(source: &str, offset: usize) -> Option<Declaration> {
    declarations(source)
        .into_iter()
        .filter(|d| d.range.start <= offset && offset <= d.range.end)
        .min_by_key(|d| d.range.len())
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
    }
}
