//! The declarations of a `.vk` file, with their place in its text: each view written in the body of a
//! view or a window (`Text("a").padding()`, `VStack { … }`, `lyoka.Scene { … }`), from its name to the end
//! of its modifiers. Veka Editor uses them to link the code, the preview and the panels of plugins.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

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
    /// The `view` or `window` it is written in.
    pub view: String,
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
    analyze(source).1.iter().map(|f| f.decl.clone()).collect()
}

/// The tokens of a source and its declarations.
type Analysis = (Text, Vec<Found>);

/// [`analyze_source`], remembered for the last few sources: an editor asks about the same code many
/// times for each change (the declaration at the caret, its arguments, its modifiers…).
fn analyze(source: &str) -> Rc<Analysis> {
    const KEPT: usize = 4;
    thread_local! {
        static LAST: RefCell<Vec<(Rc<str>, Rc<Analysis>)>> = const { RefCell::new(Vec::new()) };
    }
    if let Some(found) = LAST.with_borrow_mut(|last| {
        let i = last.iter().position(|(s, _)| **s == *source)?;
        let hit = last.remove(i);
        let found = hit.1.clone();
        last.push(hit);
        Some(found)
    }) {
        return found;
    }
    let found = Rc::new(analyze_source(source));
    LAST.with_borrow_mut(|last| {
        if last.len() == KEPT {
            last.remove(0);
        }
        last.push((source.into(), found.clone()));
    });
    found
}

fn analyze_source(source: &str) -> (Text, Vec<Found>) {
    let mut loc = Locations::default();
    let (tokens, errors) = crate::lexer::scan(source, Span::START, Some(&mut loc));
    let (module, _) = crate::parser::parse_tokens((tokens.clone(), errors));
    let loc = loc;
    let mut starts = Vec::new();
    let mut owners: Vec<String> = Vec::new();
    for item in &module.items {
        let before = starts.len();
        let owner = match item {
            Item::View(v) => {
                stmts(&v.body, &mut starts);
                &v.name
            }
            Item::Window(w) => {
                stmts(&w.body, &mut starts);
                &w.name
            }
            _ => continue,
        };
        owners.extend(std::iter::repeat_n(owner.clone(), starts.len() - before));
    }
    let at: HashMap<(u32, u32), usize> = tokens
        .iter()
        .enumerate()
        .map(|(i, t)| ((t.span.line, t.span.col), i))
        .collect();
    let mut out: Vec<Found> = starts
        .into_iter()
        .zip(owners)
        .filter_map(|((name, span), view)| {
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
                    view,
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

/// Whether an argument has the label asked: `""` names the first argument written without a label
/// (`Text("Hi")`).
fn labelled(l: &Option<String>, label: &str) -> bool {
    match l {
        Some(l) => l == label,
        None => label.is_empty(),
    }
}

/// The argument `label` of the declaration `id` as written (`"[0, 1, 2]"`), if it has one (`""`: its first
/// argument without a label).
pub fn argument_text(source: &str, id: &str, label: &str) -> Option<String> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let (_, args) = arguments(text, f)?;
    let (_, value) = args.into_iter().find(|(l, _)| labelled(l, label))?;
    Some(source[value].to_string())
}

/// Sets the argument `label` of the declaration `id` to `value` (`.vk` code), adding it at the end of its
/// arguments when it has none (`""`: its first argument without a label, added first). `None`: no such
/// declaration, or the text would no longer read.
pub fn set_argument(source: &str, id: &str, label: &str, value: &str) -> Option<String> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let (edit, with) = match arguments(text, f) {
        Some((parens, args)) => match args.iter().find(|(l, _)| labelled(l, label)) {
            Some((_, v)) => (v.clone(), value.to_string()),
            None if label.is_empty() => match args.is_empty() {
                false => (parens.start + 1..parens.start + 1, format!("{value}, ")),
                true => (parens.start + 1..parens.end - 1, value.to_string()),
            },
            None => match args.last() {
                Some((_, last)) => (last.end..last.end, format!(", {label}: {value}")),
                None => (parens.start + 1..parens.end - 1, format!("{label}: {value}")),
            },
        },
        None => {
            let end = text.bytes(f.name_tok)?.end;
            match label {
                "" => (end..end, format!("({value})")),
                _ => (end..end, format!("({label}: {value})")),
            }
        }
    };
    checked(source, edit, &with)
}

/// The parts of the arguments of a modifier as written between its parentheses (`width: 20, height: 40`):
/// each label and its value. `None`: they don't read as arguments.
fn argument_parts(written: &str) -> Option<Vec<(Option<String>, String)>> {
    if written.trim().is_empty() {
        return Some(Vec::new());
    }
    let source = format!("view A {{\n    Text({written})\n}}\n");
    let analysis = analyze(&source);
    let (text, found) = (&analysis.0, &analysis.1);
    let (_, args) = arguments(text, found.iter().find(|f| f.decl.id == "0")?)?;
    Some(
        args.into_iter()
            .map(|(l, v)| (l, source[v].trim().to_string()))
            .collect(),
    )
}

/// The value `label` in the arguments of a modifier (`""`: the first one without a label).
pub fn part(written: &str, label: &str) -> Option<String> {
    argument_parts(written)?
        .into_iter()
        .find(|(l, _)| labelled(l, label))
        .map(|(_, v)| v)
}

/// The arguments of a modifier with `label` set to `value`, or without it when `value` is empty. `None`:
/// they don't read as arguments.
pub fn with_part(written: &str, label: &str, value: &str) -> Option<String> {
    let mut parts = argument_parts(written)?;
    let value = value.trim();
    match parts.iter().position(|(l, _)| labelled(l, label)) {
        Some(i) if value.is_empty() => drop(parts.remove(i)),
        Some(i) => parts[i].1 = value.to_string(),
        None if value.is_empty() => {}
        None if label.is_empty() => parts.insert(0, (None, value.to_string())),
        None => parts.push((Some(label.to_string()), value.to_string())),
    }
    let out: Vec<String> = parts
        .into_iter()
        .map(|(l, v)| match l {
            Some(l) => format!("{l}: {v}"),
            None => v,
        })
        .collect();
    let out = out.join(", ");
    argument_parts(&out)?;
    Some(out)
}

/// Writes `code` (one view, `.vk`) as the child `index` of the declaration `id`, on its own line (at the
/// end when `index` is past its children); the next lines of `code` get the indentation of the child. `None`: no such declaration, or the text would no longer read.
pub fn insert_child(source: &str, id: &str, index: usize, code: &str) -> Option<String> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let at = found.iter().position(|f| f.decl.id == id)?;
    let f = &found[at];
    let children: Vec<&Found> = found.iter().filter(|c| c.decl.parent == Some(at)).collect();
    let pad = indent(source, f.decl.range.start);
    let inner = format!("{pad}    ");
    if let Some(c) = children.get(index) {
        let line = line_start(source, c.decl.range.start);
        let pad = indent(source, c.decl.range.start);
        let code = reindent(code, &pad);
        return checked(source, line..line, &format!("{pad}{code}\n"));
    }
    if let Some(c) = children.last() {
        let pad = indent(source, c.decl.range.start);
        let code = reindent(code, &pad);
        let end = c.decl.range.end;
        return checked(source, end..end, &format!("\n{pad}{code}"));
    }
    let code = reindent(code, &inner);
    // No child yet: inside its braces, or in new ones after its arguments.
    match content_braces(text, f) {
        Some(braces) => checked(
            source,
            braces.start + 1..braces.end - 1,
            &format!("\n{inner}{code}\n{pad}"),
        ),
        None => {
            let end = match arguments(text, f) {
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
    let analysis = analyze(source);
    let (_, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    checked(source, whole_lines(source, f.decl.range.clone()), "")
}

/// A modifier of a declaration: `.padding(8)`, `.overlay { … }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modifier {
    pub name: String,
    /// Its bytes in the text, from its `.` to its last parenthesis or brace.
    pub range: Range<usize>,
    /// Its arguments as written, without the parentheses (`""` when it has none).
    pub arguments: String,
}

/// A modifier and the bytes of its parentheses (both included), if it has some.
struct ModifierAt {
    modifier: Modifier,
    name_end: usize,
    parens: Option<Range<usize>>,
}

/// The modifiers of a declaration, in the order of the text.
fn modifiers_at(source: &str, text: &Text, f: &Found) -> Option<Vec<ModifierAt>> {
    let mut i = f.name_tok;
    if text.punct(i + 1, ".") && matches!(text.tokens.get(i + 2).map(|t| &t.tok), Some(Tok::Ident(_))) {
        i += 2;
    }
    if text.punct(i + 1, "(") {
        i = matching(text, i + 1)?;
    }
    if text.punct(i + 1, "{") {
        i = matching(text, i + 1)?;
    }
    let mut out = Vec::new();
    while i < f.last_tok {
        let mut dot = i + 1;
        while matches!(text.tokens.get(dot).map(|t| &t.tok), Some(Tok::Newline)) {
            dot += 1;
        }
        let Some(Tok::Ident(name)) = text.tokens.get(dot + 1).map(|t| &t.tok) else {
            break;
        };
        if !text.punct(dot, ".") || dot + 1 > f.last_tok {
            break;
        }
        let name_end = text.bytes(dot + 1)?.end;
        let mut last = dot + 1;
        let mut parens = None;
        if text.punct(last + 1, "(") {
            let close = matching(text, last + 1)?;
            parens = Some(text.bytes(last + 1)?.start..text.bytes(close)?.end);
            last = close;
        }
        if text.punct(last + 1, "{") {
            last = matching(text, last + 1)?;
        }
        let range = text.bytes(dot)?.start..text.bytes(last)?.end;
        let arguments = parens
            .as_ref()
            .map(|p| source[p.start + 1..p.end - 1].trim().to_string())
            .unwrap_or_default();
        out.push(ModifierAt {
            modifier: Modifier {
                name: name.clone(),
                range,
                arguments,
            },
            name_end,
            parens,
        });
        i = last;
    }
    Some(out)
}

/// The modifiers of the declaration `id`, in the order of the text. `None`: no such declaration.
pub fn modifiers(source: &str, id: &str) -> Option<Vec<Modifier>> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    Some(
        modifiers_at(source, text, f)?
            .into_iter()
            .map(|m| m.modifier)
            .collect(),
    )
}

/// Sets the arguments of the modifier `name` of the declaration `id` to `arguments` (`.vk` code, without
/// the parentheses), adding the modifier on a new line after its last one when it has none. `None`: no
/// such declaration, or the text would no longer read.
pub fn set_modifier(source: &str, id: &str, name: &str, arguments: &str) -> Option<String> {
    if !identifier(name) {
        return None;
    }
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let mods = modifiers_at(source, text, f)?;
    if let Some(m) = mods.iter().find(|m| m.modifier.name == name) {
        return match &m.parens {
            Some(p) => checked(source, p.start + 1..p.end - 1, arguments),
            None => checked(source, m.name_end..m.name_end, &format!("({arguments})")),
        };
    }
    let pad = indent(source, f.decl.range.start);
    let end = f.decl.range.end;
    checked(source, end..end, &format!("\n{pad}    .{name}({arguments})"))
}

/// Removes the modifier `name` of the declaration `id` (with its line, when nothing else is written on
/// it). `None`: no such declaration or modifier, or the text would no longer read.
pub fn remove_modifier(source: &str, id: &str, name: &str) -> Option<String> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let mods = modifiers_at(source, text, f)?;
    let m = mods.iter().find(|m| m.modifier.name == name)?;
    checked(source, whole_lines(source, m.modifier.range.clone()), "")
}

/// Writes a copy of the declaration `id` right after it. The new text and the id of the copy. `None`: no
/// such declaration, or the text would no longer read.
pub fn duplicate(source: &str, id: &str) -> Option<(String, String)> {
    let analysis = analyze(source);
    let (_, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let r = f.decl.range.clone();
    let pad = indent(source, r.start);
    let out = checked(source, r.end..r.end, &format!("\n{pad}{}", &source[r]))?;
    Some((out, next_sibling(id)?))
}

/// Moves the declaration `id` into the declaration `parent`, where it becomes its child `index` (the last
/// one when `index` is past its children). The new text and the new id of the declaration. `None`: no such
/// declaration, a move into itself, or the text would no longer read.
pub fn move_to(source: &str, id: &str, parent: &str, index: usize) -> Option<(String, String)> {
    if parent == id || parent.starts_with(&format!("{id}.")) {
        return None;
    }
    let analysis = analyze(source);
    let (_, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    if !found.iter().any(|f| f.decl.id == parent) {
        return None;
    }
    let r = f.decl.range.clone();
    // Its text, without the indentation of its first line on the next ones.
    let pad = indent(source, r.start);
    let code = source[r]
        .split('\n')
        .map(|l| l.strip_prefix(pad.as_str()).unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n");
    let without = remove(source, id)?;
    let parent = after_removal(parent, id)?;
    let analysis = analyze(&without);
    let (_, found) = (&analysis.0, &analysis.1);
    let p = found.iter().position(|f| f.decl.id == parent)?;
    let count = found.iter().filter(|c| c.decl.parent == Some(p)).count();
    let out = insert_child(&without, &parent, index, &code)?;
    Some((out, format!("{parent}.{}", index.min(count))))
}

/// Writes `@State var name = value` in the view `view`, after its other properties. `None`: no such view,
/// a name that is not an identifier or already used in the view, or the text would no longer read.
pub fn add_state(source: &str, view: &str, name: &str, value: &str) -> Option<String> {
    add_state_line(source, view, name, &format!("@State var {name} = {value}"))
}

/// Writes the property `line` (`@State var name…`) in the view `view`, after its other properties.
fn add_state_line(source: &str, view: &str, name: &str, line: &str) -> Option<String> {
    if !identifier(name) {
        return None;
    }
    let (module, _) = crate::parser::parse(source);
    let v = module.items.iter().find_map(|i| match i {
        Item::View(v) if v.name == view => Some(v),
        _ => None,
    })?;
    let used = v
        .states
        .iter()
        .map(|s| s.name.as_str())
        .chain(v.params.iter().map(|p| p.name.as_str()))
        .chain(v.timelines.iter().map(|t| t.name.as_str()))
        .chain(v.environments.iter().map(|e| e.name.as_str()))
        .chain(v.clocks.iter().map(String::as_str))
        .chain(v.slots.iter().map(String::as_str));
    if used.into_iter().any(|n| n == name) {
        return None;
    }
    let analysis = analyze(source);
    let (text, _) = (&analysis.0, &analysis.1);
    let t = &text.tokens;
    let is = |i: usize, s: &str| matches!(t.get(i).map(|t| &t.tok), Some(Tok::Ident(n)) if n == s);
    let head = (0..t.len()).find(|&i| is(i, "view") && is(i + 1, view) && text.punct(i + 2, "{"))?;
    let open = head + 2;
    // After the properties written at the top of its body (`@State`, `@Param`…), one per line.
    let mut i = open + 1;
    let mut after = None;
    loop {
        while matches!(t.get(i).map(|t| &t.tok), Some(Tok::Newline)) {
            i += 1;
        }
        if !matches!(t.get(i).map(|t| &t.tok), Some(Tok::Attr(_))) {
            break;
        }
        let first = i;
        let mut depth = 0i32;
        while let Some(tok) = t.get(i) {
            match &tok.tok {
                Tok::Punct("(" | "[" | "{") => depth += 1,
                Tok::Punct(")" | "]" | "}") => depth -= 1,
                Tok::Newline if depth <= 0 => break,
                Tok::Eof => break,
                _ => {}
            }
            i += 1;
        }
        after = Some((first, i - 1));
    }
    match after {
        Some((first, last)) => {
            let pad = indent(source, text.bytes(first)?.start);
            let end = text.bytes(last)?.end;
            checked(source, end..end, &format!("\n{pad}{line}"))
        }
        None => {
            let pad = indent(source, text.bytes(head)?.start);
            let at = text.bytes(open)?.end;
            checked(source, at..at, &format!("\n{pad}    {line}"))
        }
    }
}

/// A `@State` of a view: its name, its first value as written, and what kind of value it holds ("text",
/// "number", "bool", "list", "record" or "other").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateInfo {
    pub name: String,
    pub value: String,
    pub kind: &'static str,
}

/// The `@State` values of the view `view`, in the order of the text. `None`: no such view.
pub fn states(source: &str, view: &str) -> Option<Vec<StateInfo>> {
    let (module, _) = crate::parser::parse(source);
    let v = module.items.iter().find_map(|i| match i {
        Item::View(v) if v.name == view => Some(v),
        _ => None,
    })?;
    let lines: Vec<&str> = source.split('\n').collect();
    Some(
        v.states
            .iter()
            .map(|st| {
                let line = lines
                    .get(st.span.line.saturating_sub(1) as usize)
                    .copied()
                    .unwrap_or("");
                let after = line
                    .find(&format!("var {}", st.name))
                    .map(|at| &line[at..])
                    .and_then(|l| l.find('=').map(|e| l[e + 1..].trim().to_string()))
                    .unwrap_or_default();
                let kind = match &st.init.kind {
                    ExprKind::Str(_) => "text",
                    ExprKind::Int(_) | ExprKind::Float(_) => "number",
                    ExprKind::Bool(_) => "bool",
                    ExprKind::Array(_) => "list",
                    ExprKind::Record(_) => "record",
                    _ => "other",
                };
                StateInfo {
                    name: st.name.clone(),
                    value: after,
                    kind,
                }
            })
            .collect(),
    )
}

/// A step of an action (a statement of a Button's closure), as Veka Editor shows it: `kind` is "set"
/// (`target = value`), "add" (`target += value`), "subtract" (`target -= value`), "toggle"
/// (`target = !target`), "push" (`target.append(value)`, a page of a navigation path), "back"
/// (`target.removeLast()`), "link" (`openURL(value)`), "close" (`emit close`, which closes the sheet
/// the screen is shown in) or "custom" (anything else, kept as written in
/// `code`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub kind: &'static str,
    pub target: String,
    pub value: String,
    pub code: String,
}

/// What the statement `code` does, as a [`Step`].
pub fn step(code: &str) -> Step {
    let custom = Step {
        kind: "custom",
        target: String::new(),
        value: String::new(),
        code: code.to_string(),
    };
    if code.contains('\n') {
        return custom;
    }
    let (tokens, errors) = crate::lexer::scan(code, Span::START, None);
    if !errors.is_empty() {
        return custom;
    }
    let t: Vec<&Tok> = tokens
        .iter()
        .map(|t| &t.tok)
        .filter(|t| !matches!(t, Tok::Newline | Tok::Eof))
        .collect();
    let ident = |i: usize| match t.get(i) {
        Some(Tok::Ident(n)) => Some(n.as_str()),
        _ => None,
    };
    let punct = |i: usize, p: &str| matches!(t.get(i), Some(Tok::Punct(q)) if *q == p);
    let make = |kind: &'static str, target: &str, value: &str| Step {
        kind,
        target: target.to_string(),
        value: value.trim().to_string(),
        code: code.to_string(),
    };
    // Between the first `(` and the last `)`.
    let inner = || {
        let (a, b) = (code.find('(')?, code.rfind(')')?);
        (a < b).then(|| &code[a + 1..b])
    };
    let Some(first) = ident(0) else {
        return custom;
    };
    if first == "emit" && ident(1) == Some("close") && t.len() == 2 {
        return make("close", "", "");
    }
    // A screen shown as a page goes to another one, or back (see `listen_screen`).
    if first == "emit" && ident(1) == Some("back") && t.len() == 2 {
        return make("back", "", "");
    }
    if first == "emit" && ident(1) == Some("go") && punct(2, "(") && punct(t.len() - 1, ")") {
        return inner().map_or(custom.clone(), |v| make("push", "", v));
    }
    if first == "openURL" && punct(1, "(") && punct(t.len() - 1, ")") {
        return inner().map_or(custom.clone(), |v| make("link", "", v));
    }
    if punct(1, ".") && t.len() >= 5 && punct(3, "(") && punct(t.len() - 1, ")") {
        return match ident(2) {
            Some("append") => inner().map_or(custom.clone(), |v| make("push", first, v)),
            Some("removeLast") if t.len() == 5 => make("back", first, ""),
            _ => custom,
        };
    }
    if t.len() >= 3 {
        for (op, kind) in [("=", "set"), ("+=", "add"), ("-=", "subtract")] {
            if punct(1, op) {
                let at = code.find(op).unwrap_or(0) + op.len();
                if kind == "set" && t.len() == 4 && punct(2, "!") && ident(3) == Some(first) {
                    return make("toggle", first, "");
                }
                return make(kind, first, &code[at..]);
            }
        }
    }
    custom
}

/// The statements of the action of the declaration `id` (the closure written after it, as a Button's), each
/// as a [`Step`], with comments and statements over several lines kept as "custom" steps. `None`: no such
/// declaration, or it has no closure.
pub fn action(source: &str, id: &str) -> Option<Vec<Step>> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let braces = content_braces(text, f)?;
    let body = &source[braces.start + 1..braces.end - 1];
    let (tokens, _) = crate::lexer::scan(body, Span::START, None);
    let mut delta: HashMap<u32, i32> = HashMap::new();
    for t in &tokens {
        let d = match t.tok {
            Tok::Punct("(" | "[" | "{") => 1,
            Tok::Punct(")" | "]" | "}") => -1,
            _ => 0,
        };
        *delta.entry(t.span.line).or_default() += d;
    }
    let mut steps = Vec::new();
    let mut group: Vec<&str> = Vec::new();
    let mut depth = 0;
    for (i, line) in body.split('\n').enumerate() {
        if group.is_empty() && line.trim().is_empty() {
            continue;
        }
        group.push(line);
        depth += delta.get(&(i as u32 + 1)).copied().unwrap_or(0);
        if depth <= 0 {
            steps.push(step(&dedent(&group)));
            group.clear();
            depth = 0;
        }
    }
    if !group.is_empty() {
        steps.push(step(&dedent(&group)));
    }
    Some(steps)
}

/// Replaces the statements of the action of the declaration `id` with `lines` (`.vk` statements, each on
/// its own lines, indented one step inside the closure). `None`: no such declaration, no closure, or the
/// text would no longer read.
pub fn set_action(source: &str, id: &str, lines: &[String]) -> Option<String> {
    let analysis = analyze(source);
    let (text, found) = (&analysis.0, &analysis.1);
    let f = found.iter().find(|f| f.decl.id == id)?;
    let braces = content_braces(text, f)?;
    let pad = indent(source, f.decl.range.start);
    let inner = format!("{pad}    ");
    let mut body = String::from("\n");
    for l in lines.iter().filter(|l| !l.trim().is_empty()) {
        body.push_str(&inner);
        body.push_str(&reindent(l.trim_end(), &inner));
        body.push('\n');
    }
    body.push_str(&pad);
    checked(source, braces.start + 1..braces.end - 1, &body)
}

/// Prepares the view `view` (the entry screen of an app) to show the screen `screen`, written in `file` (a
/// path from the entry file), when its name is pushed on the navigation path: by a `NavigationLink("…",
/// value: "Screen")` in any screen it shows, or a step `path.append("Screen")` of its own actions. Each part
/// is written only when it is missing: `import "file"`, `@State var path: [String] = []`, a
/// `NavigationStack(path: $path)` around its body, and in its `.navigationDestination(for: String.self)`,
/// a branch `if screen == "Screen" { Screen() }`. Returns the new text and the id that the declaration
/// `id` takes in it (its body moves into the `NavigationStack`). `None`: no such view, `path` already holds
/// something else than a list, or the text would no longer read.
pub fn route_screen(
    source: &str,
    view: &str,
    screen: &str,
    file: &str,
    id: &str,
) -> Option<(String, String)> {
    if !identifier(screen) || file.is_empty() || file.contains(['"', '\\', '\n']) {
        return None;
    }
    let mut out = add_import(source, file)?;
    let mut id = id.to_string();
    // The navigation path.
    match states(&out, view)?.iter().find(|s| s.name == "path") {
        Some(s) if s.kind != "list" => return None,
        Some(_) => {}
        None => out = add_state_line(&out, view, "path", "@State var path: [String] = []")?,
    }
    // The NavigationStack around the body.
    let analysis = analyze(&out);
    let (text, found) = (&analysis.0, &analysis.1);
    let roots: Vec<usize> = (0..found.len())
        .filter(|&i| found[i].decl.parent.is_none() && found[i].decl.view == view)
        .collect();
    let first = *roots.first()?;
    let stack = if roots.len() == 1 && found[first].decl.name == "NavigationStack" {
        let f = &found[first];
        let bound = arguments(text, f).is_some_and(|(_, a)| a.iter().any(|(l, _)| labelled(l, "path")));
        if !bound {
            out = set_argument(&out, &f.decl.id, "path", "$path")?;
        }
        f.decl.id.clone()
    } else {
        let last = *roots.last()?;
        let start = line_start(&out, found[first].decl.range.start);
        let end = found[last].decl.range.end;
        let pad = indent(&out, found[first].decl.range.start);
        let shift = if roots.len() == 1 { "    " } else { "        " };
        let body = out[start..end]
            .split('\n')
            .map(|l| {
                if l.trim().is_empty() {
                    String::new()
                } else {
                    format!("{shift}{l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let wrapped = if roots.len() == 1 {
            format!("{pad}NavigationStack(path: $path) {{\n{body}\n{pad}}}")
        } else {
            format!("{pad}NavigationStack(path: $path) {{\n{pad}    VStack {{\n{body}\n{pad}    }}\n{pad}}}")
        };
        let k: usize = found[first].decl.id.parse().ok()?;
        id = rewrapped(&id, k, roots.len());
        out = checked(&out, start..end, &wrapped)?;
        k.to_string()
    };
    // The branch of the screen in the destination of the pages.
    let analysis = analyze(&out);
    let (text, found) = (&analysis.0, &analysis.1);
    let s = found.iter().position(|f| f.decl.id == stack)?;
    let range = found[s].decl.range.clone();
    let t = &text.tokens;
    let destination = (1..t.len()).find(|&i| {
        matches!(&t[i].tok, Tok::Ident(n) if n == "navigationDestination")
            && text.punct(i - 1, ".")
            && text.bytes(i).is_some_and(|b| range.contains(&b.start))
            && text.punct(i + 1, "(")
            && matching(text, i + 1)
                .and_then(|c| Some(text.bytes(i + 1)?.start..text.bytes(c)?.end))
                .is_some_and(|a| out[a].contains("String.self"))
    });
    let branch =
        |pad: &str, param: &str| format!("{pad}if {param} == \"{screen}\" {{\n{pad}    {screen}()\n{pad}}}");
    match destination {
        Some(i) => {
            let open = matching(text, i + 1)? + 1;
            if !text.punct(open, "{") {
                return None;
            }
            let close = matching(text, open)?;
            let param = match (&t.get(open + 1)?.tok, &t.get(open + 2)?.tok) {
                (Tok::Ident(p), Tok::Ident(k)) if k == "in" => p.clone(),
                _ => return None,
            };
            let closure = text.bytes(open)?.start..text.bytes(close)?.end;
            if out[closure].contains(&format!("{param} == \"{screen}\"")) {
                return Some((out, id));
            }
            let end = text.bytes(close)?.start;
            let at = line_start(&out, end);
            if !out[at..end].trim().is_empty() {
                return None;
            }
            let pad = format!("{}    ", indent(&out, end));
            out = checked(&out, at..at, &format!("{}\n", branch(&pad, &param)))?;
        }
        None => {
            let c = found.iter().find(|c| c.decl.parent == Some(s))?;
            let pad = indent(&out, c.decl.range.start);
            let end = c.decl.range.end;
            let inner = format!("{pad}    ");
            let m = format!(
                "\n{pad}.navigationDestination(for: String.self) {{ screen in\n{}\n{pad}}}",
                branch(&inner, "screen")
            );
            out = checked(&out, end..end, &m)?;
        }
    }
    Some((out, id))
}

/// `source` with `import "file"` after its other imports (as it is when it has it already).
fn add_import(source: &str, file: &str) -> Option<String> {
    let import = format!("import \"{file}\"");
    if source.lines().any(|l| l.trim() == import) {
        return Some(source.to_string());
    }
    let mut pos = 0;
    let mut after = None;
    for l in source.split_inclusive('\n') {
        pos += l.len();
        if l.trim_start().starts_with("import ") {
            after = Some(pos);
        }
    }
    match after {
        Some(at) if source[..at].ends_with('\n') => checked(source, at..at, &format!("{import}\n")),
        Some(at) => checked(source, at..at, &format!("\n{import}")),
        None => checked(source, 0..0, &format!("{import}\n\n")),
    }
}

/// `source` where the view `view` declares the event `name` (`@Event close`, or with the type of its value,
/// `go(String)`), as it is when it does already.
pub fn add_event(source: &str, view: &str, event: &str) -> Option<String> {
    let name = event.split('(').next().unwrap_or_default().trim();
    let (module, _) = crate::parser::parse(source);
    let v = module.items.iter().find_map(|i| match i {
        Item::View(v) if v.name == view => Some(v),
        _ => None,
    })?;
    if v.events.iter().any(|e| e.name == name) {
        return Some(source.to_string());
    }
    add_state_line(source, view, name, &format!("@Event {event}"))
}

/// In the destination of the pages of the entry view (see [`route_screen`]), the screen `screen` is
/// listened to: `go` pushes the page it names (`.on(go) { page in path.append(page) }`) and `back` takes
/// the last one away (`.on(back) { path.removeLast() }`), for each of `events` it isn't listened to for
/// yet. So a screen shown as a page goes to another one, or back, with `emit go("Detail")` and
/// `emit back`. `None` when the screen has no branch there.
pub fn listen_screen(source: &str, screen: &str, events: &[&str]) -> Option<String> {
    if !identifier(screen) {
        return None;
    }
    let call = format!("{screen}()");
    let mut pos = 0;
    let mut previous: Option<&str> = None;
    let mut found = None;
    for l in source.split_inclusive('\n') {
        if l.trim() == call
            && previous.is_some_and(|p| p.trim_end().ends_with(&format!("== \"{screen}\" {{")))
        {
            found = Some(pos);
            break;
        }
        previous = Some(l);
        pos += l.len();
    }
    let start = found?;
    let pad = indent(source, start);
    let after = source[start..].find('\n').map(|i| start + i + 1)?;
    // The modifiers already under the call: the lines indented more than it.
    let mut end = after;
    for l in source[after..].split_inclusive('\n') {
        if !l.trim().is_empty() && l.chars().take_while(|c| *c == ' ').count() <= pad.len() {
            break;
        }
        end += l.len();
    }
    let written = &source[after..end];
    let mut add = String::new();
    for e in events {
        if written.contains(&format!(".on({e})")) {
            continue;
        }
        match *e {
            "go" => add.push_str(&format!(
                "{pad}    .on(go) {{ page in\n{pad}        path.append(page)\n{pad}    }}\n"
            )),
            "back" => add.push_str(&format!(
                "{pad}    .on(back) {{\n{pad}        path.removeLast()\n{pad}    }}\n"
            )),
            _ => return None,
        }
    }
    if add.is_empty() {
        return Some(source.to_string());
    }
    checked(source, end..end, &add)
}

/// The view `view` shows the screen `screen` (written in `file`, or in the same file when `file` is
/// empty) in a sheet: the import, `@State var show<Screen> = false` and, after the body,
/// `.sheet(isPresented: $show<Screen>) { Screen().on(close) { show<Screen> = false } }`. Gives the code
/// and the value a step sets to `true` to open it; the screen declares `@Event close` (see [`add_event`]).
pub fn sheet_screen(source: &str, view: &str, screen: &str, file: &str) -> Option<(String, String)> {
    if !identifier(screen) || file.contains(['"', '\\', '\n']) {
        return None;
    }
    let mut out = if file.is_empty() {
        source.to_string()
    } else {
        add_import(source, file)?
    };
    let shown = format!("show{screen}");
    match states(&out, view)?.iter().find(|s| s.name == shown) {
        Some(s) if s.kind != "bool" => return None,
        Some(_) if out.contains(&format!("isPresented: ${shown})")) => return Some((out, shown)),
        Some(_) => {}
        None => out = add_state_line(&out, view, &shown, &format!("@State var {shown} = false"))?,
    }
    let analysis = analyze(&out);
    let (_, found) = (&analysis.0, &analysis.1);
    let last = found
        .iter()
        .rfind(|f| f.decl.parent.is_none() && f.decl.view == view)?;
    let pad = indent(&out, last.decl.range.start);
    let end = last.decl.range.end;
    let m = format!(
        "\n{pad}.sheet(isPresented: ${shown}) {{\n{pad}    {screen}()\n{pad}        .on(close) {{\n{pad}            {shown} = false\n{pad}        }}\n{pad}}}"
    );
    out = checked(&out, end..end, &m)?;
    Some((out, shown))
}

/// The id that the declaration `id` takes once the `n` roots from the root `k` are put in a
/// `NavigationStack` (in a `VStack` in it when there are several).
fn rewrapped(id: &str, k: usize, n: usize) -> String {
    let (head, rest) = match id.split_once('.') {
        Some((h, r)) => (h, format!(".{r}")),
        None => (id, String::new()),
    };
    let Ok(r) = head.parse::<usize>() else {
        return id.to_string();
    };
    if r < k {
        id.to_string()
    } else if r < k + n {
        match n {
            1 => format!("{k}.0{rest}"),
            _ => format!("{k}.0.{}{rest}", r - k),
        }
    } else {
        format!("{}{rest}", r + 1 - n)
    }
}

/// `lines` joined, without the indentation they all share.
fn dedent(lines: &[&str]) -> String {
    let common = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|l| {
            if l.len() >= common {
                &l[common..]
            } else {
                l.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_string()
}

/// `code` with `pad` before each of its lines after the first one (empty lines stay empty).
fn reindent(code: &str, pad: &str) -> String {
    code.split('\n')
        .enumerate()
        .map(|(i, l)| {
            if i == 0 || l.is_empty() {
                l.to_string()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `name` can name a state or a modifier: a letter or `_`, then letters, digits or `_`.
fn identifier(name: &str) -> bool {
    let mut c = name.chars();
    c.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && c.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `range`, widened to its whole lines when nothing else is written on them.
fn whole_lines(source: &str, r: Range<usize>) -> Range<usize> {
    let start = line_start(source, r.start);
    let end = source[r.end..].find('\n').map_or(source.len(), |n| r.end + n);
    if source[start..r.start].trim().is_empty() && source[r.end..end].trim().is_empty() {
        // The line break before it, so that a declaration at the end of a file leaves no empty line.
        match start.checked_sub(1) {
            Some(nl) if end == source.len() => nl..end,
            _ => start..(end + 1).min(source.len()),
        }
    } else {
        r
    }
}

/// The id of the declaration right after `id` among its siblings.
fn next_sibling(id: &str) -> Option<String> {
    let (head, last) = match id.rsplit_once('.') {
        Some((h, l)) => (Some(h), l),
        None => (None, id),
    };
    let n: usize = last.parse().ok()?;
    Some(match head {
        Some(h) => format!("{h}.{}", n + 1),
        None => (n + 1).to_string(),
    })
}

/// The id that `target` takes once the declaration `removed` is gone (`None` if it was inside it).
fn after_removal(target: &str, removed: &str) -> Option<String> {
    let t: Vec<&str> = target.split('.').collect();
    let r: Vec<&str> = removed.split('.').collect();
    if t.len() >= r.len() && t[..r.len()] == r[..] {
        return None;
    }
    let depth = r.len() - 1;
    let mut out: Vec<String> = t.iter().map(|s| s.to_string()).collect();
    if t.len() > depth && t[..depth] == r[..depth] {
        let (ti, ri): (usize, usize) = (t[depth].parse().ok()?, r[depth].parse().ok()?);
        if ti > ri {
            out[depth] = (ti - 1).to_string();
        }
    }
    Some(out.join("."))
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
            Stmt::Switch { cases, default, .. } => {
                for c in cases {
                    stmts(&c.body, out);
                }
                stmts(default.as_deref().unwrap_or(&[]), out);
            }
            // They only go in actions and functions.
            _ => {}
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
                stmts(c.label.as_deref().map_or(&[], Vec::as_slice), out);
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
        // `Button { … } label: { … }`.
        if matches!(t.get(last + 1).map(|t| &t.tok), Some(Tok::Ident(n)) if n == "label")
            && punct(last + 2, ":")
            && punct(last + 3, "{")
        {
            last = close(last + 3, "{", "}");
        }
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
        // The view each one is written in.
        assert!(d.iter().all(|d| d.view == "App"));
    }

    #[test]
    fn a_button_covers_its_label() {
        let src = "view App {\n    Button { save() } label: {\n        Circle()\n    }\n    .padding()\n    Text(\"b\")\n}\n";
        let d = declarations(src);
        let names: Vec<&str> = d.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Button", "Circle", "Text"]);
        assert!(src[d[0].range.clone()].ends_with(".padding()"));
        assert_eq!(d[1].parent, Some(0));
    }

    const SCENE: &str = "view App {\n    lyoka.Scene {\n        lyoka.Model(path: \"a.glb\", position: [0, 0, 0])\n        lyoka.Light()\n    }\n    Text(\"x\")\n}\n";

    #[test]
    fn the_parts_of_a_modifier_are_read_and_set() {
        let frame = "width: 20, maxHeight: .infinity";
        assert_eq!(part(frame, "width").as_deref(), Some("20"));
        assert_eq!(part(frame, "height"), None);
        assert_eq!(part("[1, 2], shape: .capsule", "").as_deref(), Some("[1, 2]"));
        assert_eq!(with_part("", "width", "20").as_deref(), Some("width: 20"));
        assert_eq!(
            with_part(frame, "height", "8").as_deref(),
            Some("width: 20, maxHeight: .infinity, height: 8")
        );
        assert_eq!(
            with_part(frame, "width", "").as_deref(),
            Some("maxHeight: .infinity")
        );
        assert_eq!(
            with_part("shape: .capsule", "", ".Tint").as_deref(),
            Some(".Tint, shape: .capsule")
        );
        assert_eq!(with_part("20", "", "").as_deref(), Some(""));
        assert_eq!(with_part("20", "", "(1"), None);
    }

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
        // The first argument without a label.
        let hi = "view A {\n    Text(\"Hi\").padding()\n    Image(systemName: \"star\")\n}\n";
        assert_eq!(argument_text(hi, "0", "").as_deref(), Some("\"Hi\""));
        let bye = set_argument(hi, "0", "", "\"Bye\"").unwrap();
        assert!(bye.contains("Text(\"Bye\").padding()"), "{bye}");
        let star = set_argument(hi, "1", "", "\"x\"").unwrap();
        assert!(star.contains("Image(\"x\", systemName: \"star\")"), "{star}");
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

    const SCREEN: &str = "view Home {\n    @State var count = 0\n\n    VStack {\n        Text(\"Hi\")\n            .font(.title)\n            .padding()\n        HStack {\n            Button(\"Add\") {\n                count += 1\n            }\n        }\n    }\n}\n";

    #[test]
    fn modifiers_are_read_set_and_removed() {
        let m = modifiers(SCREEN, "0.0").unwrap();
        let names: Vec<&str> = m.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["font", "padding"]);
        assert_eq!(m[0].arguments, ".title");
        assert_eq!(&SCREEN[m[1].range.clone()], ".padding()");
        assert_eq!(modifiers(SCREEN, "0.1").unwrap(), []);
        // An existing modifier gets new arguments; a new one goes on its own line after the last one.
        let big = set_modifier(SCREEN, "0.0", "font", ".largeTitle").unwrap();
        assert!(
            big.contains("Text(\"Hi\")\n            .font(.largeTitle)\n"),
            "{big}"
        );
        let padded = set_modifier(SCREEN, "0.0", "padding", "16").unwrap();
        assert!(padded.contains(".padding(16)\n"), "{padded}");
        let red = set_modifier(SCREEN, "0.0", "foregroundStyle", ".red").unwrap();
        assert!(
            red.contains("            .padding()\n            .foregroundStyle(.red)\n        HStack"),
            "{red}"
        );
        let framed = set_modifier(SCREEN, "0.1", "frame", "width: 100").unwrap();
        assert!(
            framed.contains("        }\n            .frame(width: 100)\n    }"),
            "{framed}"
        );
        assert_eq!(set_modifier(SCREEN, "0.0", "font", ".title("), None);
        assert_eq!(set_modifier(SCREEN, "0.0", "no such", "1"), None);
        // Removing one takes its line.
        let plain = remove_modifier(SCREEN, "0.0", "font").unwrap();
        assert!(
            plain.contains("Text(\"Hi\")\n            .padding()\n        HStack"),
            "{plain}"
        );
        assert_eq!(remove_modifier(SCREEN, "0.0", "frame"), None);
        // An inline modifier.
        let inline = "view A {\n    Text(\"a\").bold().padding()\n}\n";
        assert_eq!(
            remove_modifier(inline, "0", "bold").unwrap(),
            "view A {\n    Text(\"a\").padding()\n}\n"
        );
    }

    #[test]
    fn declarations_are_duplicated_and_moved() {
        let (two, id) = duplicate(SCREEN, "0.0").unwrap();
        assert_eq!(id, "0.1");
        assert!(
            two.contains("            .padding()\n        Text(\"Hi\")\n            .font(.title)\n            .padding()\n        HStack"),
            "{two}"
        );
        assert_eq!(declarations(&two)[2].name, "Text");
        // Down one place among its siblings.
        let (down, id) = move_to(SCREEN, "0.0", "0", 1).unwrap();
        assert_eq!(id, "0.1");
        assert!(
            down.contains("    VStack {\n        HStack {\n            Button(\"Add\") {\n                count += 1\n            }\n        }\n        Text(\"Hi\")\n            .font(.title)\n            .padding()\n    }"),
            "{down}"
        );
        // Into another container, reindented; the target's id moves up once the view is gone.
        let (into, id) = move_to(SCREEN, "0.0", "0.1", 0).unwrap();
        assert_eq!(id, "0.0.0");
        assert!(
            into.contains("        HStack {\n            Text(\"Hi\")\n                .font(.title)\n                .padding()\n            Button(\"Add\")"),
            "{into}"
        );
        // Out of a container, and past the end.
        let (out, id) = move_to(SCREEN, "0.1.0", "0", 9).unwrap();
        assert_eq!(id, "0.2");
        assert!(
            out.contains("        HStack {\n        }\n        Button(\"Add\") {\n            count += 1\n        }\n    }"),
            "{out}"
        );
        // Never into itself.
        assert_eq!(move_to(SCREEN, "0", "0.1", 0), None);
        assert_eq!(move_to(SCREEN, "0.1", "0.1", 0), None);
        assert_eq!(move_to(SCREEN, "0.0", "7", 0), None);
    }

    #[test]
    fn states_are_added() {
        let two = add_state(SCREEN, "Home", "name", "\"\"").unwrap();
        assert!(
            two.starts_with(
                "view Home {\n    @State var count = 0\n    @State var name = \"\"\n\n    VStack {"
            ),
            "{two}"
        );
        let first = add_state("view A {\n    Text(\"a\")\n}\n", "A", "on", "false").unwrap();
        assert_eq!(first, "view A {\n    @State var on = false\n    Text(\"a\")\n}\n");
        assert_eq!(add_state(SCREEN, "Home", "count", "1"), None);
        assert_eq!(add_state(SCREEN, "Home", "2x", "1"), None);
        assert_eq!(add_state(SCREEN, "Other", "x", "1"), None);
        assert_eq!(add_state(SCREEN, "Home", "x", "[1,"), None);
    }

    #[test]
    fn identifiers_follow_removals() {
        assert_eq!(after_removal("0.2.1", "0.1").as_deref(), Some("0.1.1"));
        assert_eq!(after_removal("0.1", "0.2").as_deref(), Some("0.1"));
        assert_eq!(after_removal("1", "0").as_deref(), Some("0"));
        assert_eq!(after_removal("0.1.3", "0.1.0").as_deref(), Some("0.1.2"));
        assert_eq!(after_removal("0.1.0", "0.1"), None);
        assert_eq!(next_sibling("0.4").as_deref(), Some("0.5"));
    }

    #[test]
    fn actions_read_and_write_as_steps() {
        let src = "view App {\n    @State var count = 0\n    @State var name = \"Ada\"\n    @State var on = false\n    @State var path = []\n    VStack {\n        Button(\"Go\") {\n            count += 1\n            on = !on\n            // keep me\n            path.append(\"Detail\")\n            if on {\n                name = \"B\"\n            }\n        }\n    }\n}\n";
        let st = states(src, "App").unwrap();
        let kinds: Vec<(&str, &str, &str)> = st
            .iter()
            .map(|s| (s.name.as_str(), s.value.as_str(), s.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("count", "0", "number"),
                ("name", "\"Ada\"", "text"),
                ("on", "false", "bool"),
                ("path", "[]", "list")
            ]
        );
        let steps = action(src, "0.0").unwrap();
        let k: Vec<&str> = steps.iter().map(|s| s.kind).collect();
        assert_eq!(k, ["add", "toggle", "custom", "push", "custom"]);
        assert_eq!(
            (steps[0].target.as_str(), steps[0].value.as_str()),
            ("count", "1")
        );
        assert_eq!(steps[3].value, "\"Detail\"");
        assert_eq!(steps[4].code, "if on {\n    name = \"B\"\n}");
        assert_eq!(step("openURL(\"https://a.b\")").kind, "link");
        assert_eq!(step("path.removeLast()").kind, "back");
        assert_eq!(step("name = \"x\"").value, "\"x\"");
        // Rewritten: each step on its lines, inside the closure, the rest of the file as it was.
        let lines: Vec<String> = vec!["count = 0".into(), steps[4].code.clone()];
        let out = set_action(src, "0.0", &lines).unwrap();
        assert!(
            out.contains("        Button(\"Go\") {\n            count = 0\n            if on {\n                name = \"B\"\n            }\n        }\n    }\n}"),
            "{out}"
        );
        assert_eq!(action(&out, "0.0").unwrap().len(), 2);
        let empty = set_action(src, "0.0", &[]).unwrap();
        assert!(empty.contains("Button(\"Go\") {\n        }"), "{empty}");
    }

    #[test]
    fn screens_are_routed_from_the_entry_view() {
        let home = "view App {\n    @State var count = 0\n\n    VStack {\n        Text(\"Hi\")\n        Button(\"Go\") {\n        }\n    }\n    .padding()\n}\n";
        let (once, id) = route_screen(home, "App", "Detail", "Detail.vk", "0.1").unwrap();
        assert_eq!(id, "0.0.1");
        assert_eq!(
            once,
            "import \"Detail.vk\"\n\nview App {\n    @State var count = 0\n    @State var path: [String] = []\n\n    NavigationStack(path: $path) {\n        VStack {\n            Text(\"Hi\")\n            Button(\"Go\") {\n            }\n        }\n        .padding()\n        .navigationDestination(for: String.self) { screen in\n            if screen == \"Detail\" {\n                Detail()\n            }\n        }\n    }\n}\n"
        );
        assert_eq!(declarations(&once)[3].id, id);
        assert_eq!(declarations(&once)[3].name, "Button");
        // A second screen: one more import and one more branch; the same screen again changes nothing.
        let (twice, same) = route_screen(&once, "App", "Settings", "Settings.vk", "0.0.1").unwrap();
        assert_eq!(same, "0.0.1");
        assert!(
            twice.starts_with("import \"Detail.vk\"\nimport \"Settings.vk\"\n\nview App {"),
            "{twice}"
        );
        assert!(
            twice.contains("            if screen == \"Detail\" {\n                Detail()\n            }\n            if screen == \"Settings\" {\n                Settings()\n            }\n        }\n"),
            "{twice}"
        );
        assert_eq!(
            route_screen(&twice, "App", "Detail", "Detail.vk", "").unwrap().0,
            twice
        );
        let whole = format!(
            "{}view Detail {{\n    Text(\"D\")\n}}\nview Settings {{\n    Text(\"S\")\n}}\n",
            twice.replace("import \"Detail.vk\"\nimport \"Settings.vk\"\n", "")
        );
        assert!(crate::Program::new(&whole).errors().is_empty());
        // Several views in the body go in a VStack; ids after them follow.
        let two = "view App {\n    Text(\"A\")\n    Text(\"B\")\n}\n";
        let (out, id) = route_screen(two, "App", "Detail", "Detail.vk", "1").unwrap();
        assert_eq!(id, "0.0.1");
        assert!(out.contains("    NavigationStack(path: $path) {\n        VStack {\n            Text(\"A\")\n            Text(\"B\")\n        }\n        .navigationDestination"), "{out}");
        // A path that is not a list, and a screen name that is not a name.
        assert_eq!(
            route_screen(
                "view App {\n    @State var path = 0\n    Text(\"A\")\n}\n",
                "App",
                "D",
                "D.vk",
                ""
            ),
            None
        );
        assert_eq!(route_screen(home, "App", "my screen", "x.vk", ""), None);
        assert_eq!(rewrapped("3.1", 1, 2), "2.1");
        assert_eq!(rewrapped("0", 1, 2), "0");
    }

    #[test]
    fn screens_open_in_a_sheet_and_close_themselves() {
        let home =
            "view App {\n    VStack {\n        Button(\"Info\") {\n        }\n    }\n    .padding()\n}\n";
        let (once, shown) = sheet_screen(home, "App", "Info", "Info.vk").unwrap();
        assert_eq!(shown, "showInfo");
        assert_eq!(
            once,
            "import \"Info.vk\"\n\nview App {\n    @State var showInfo = false\n    VStack {\n        Button(\"Info\") {\n        }\n    }\n    .padding()\n    .sheet(isPresented: $showInfo) {\n        Info()\n            .on(close) {\n                showInfo = false\n            }\n    }\n}\n"
        );
        // The same sheet again changes nothing.
        assert_eq!(sheet_screen(&once, "App", "Info", "Info.vk").unwrap().0, once);
        let info = "view Info {\n    Button(\"Done\") {\n        emit close\n    }\n}\n";
        let info = add_event(info, "Info", "close").unwrap();
        assert_eq!(
            info,
            "view Info {\n    @Event close\n    Button(\"Done\") {\n        emit close\n    }\n}\n"
        );
        assert_eq!(add_event(&info, "Info", "close").unwrap(), info);
        let whole = format!("{}{info}", once.replace("import \"Info.vk\"\n\n", ""));
        assert!(crate::Program::new(&whole).errors().is_empty(), "{whole}");
        assert_eq!(step("emit close").kind, "close");
        // A value of another kind under that name, and a screen name that is not a name.
        assert_eq!(
            sheet_screen(
                "view App {\n    @State var showInfo = 0\n    Text(\"A\")\n}\n",
                "App",
                "Info",
                ""
            ),
            None
        );
        assert_eq!(sheet_screen(home, "App", "my info", ""), None);
    }

    #[test]
    fn a_page_goes_to_another_page_and_back_with_events() {
        let home = "view App {\n    VStack {\n        Text(\"Hi\")\n    }\n}\n";
        let (routed, _) = route_screen(home, "App", "Detail", "Detail.vk", "").unwrap();
        let (routed, _) = route_screen(&routed, "App", "More", "More.vk", "").unwrap();
        let once = listen_screen(&routed, "Detail", &["go"]).unwrap();
        assert!(
            once.contains("            if screen == \"Detail\" {\n                Detail()\n                    .on(go) { page in\n                        path.append(page)\n                    }\n            }\n            if screen == \"More\" {"),
            "{once}"
        );
        // Back is added under go; asking again changes nothing.
        let twice = listen_screen(&once, "Detail", &["go", "back"]).unwrap();
        assert!(
            twice.contains("                    .on(go) { page in\n                        path.append(page)\n                    }\n                    .on(back) {\n                        path.removeLast()\n                    }\n            }\n"),
            "{twice}"
        );
        assert_eq!(listen_screen(&twice, "Detail", &["back", "go"]).unwrap(), twice);
        assert_eq!(listen_screen(&twice, "Nowhere", &["go"]), None);
        let detail = add_event("view Detail {\n    Text(\"D\")\n}\n", "Detail", "go(String)").unwrap();
        let detail = add_event(&detail, "Detail", "back").unwrap();
        assert_eq!(
            detail,
            "view Detail {\n    @Event go(String)\n    @Event back\n    Text(\"D\")\n}\n"
        );
        let whole = format!(
            "{}{detail}view More {{\n    Text(\"M\")\n}}\n",
            twice.replace("import \"Detail.vk\"\nimport \"More.vk\"\n\n", "")
        );
        assert!(crate::Program::new(&whole).errors().is_empty(), "{whole}");
        assert_eq!(step("emit go(\"More\")").kind, "push");
        assert_eq!(step("emit go(\"More\")").value, "\"More\"");
        assert_eq!(step("emit back").kind, "back");
    }
}
