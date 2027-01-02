//! Completion and hover of a `.vk` text, even half written: the context is read on the text before the cursor
//! (open parentheses, call under way, parameter aimed at), not on a complete tree.

use crate::Packages;
use veka_lang::ast::{Item, Module, TypeName, ViewDecl};
use veka_project::Signature;
use veka_ui::schema::{Entry, EntryKind, Schema, ValueType};

/// The kind of a suggestion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionKind {
    View,
    Modifier,
    Param,
    EnumValue,
    Variable,
    Function,
    Keyword,
    Attribute,
    /// A block of code to fill in: `insert` holds fields, `${1:Title}`, `${2:…}`, and `$0`, where the caret
    /// ends (a `$` before anything else is written as is).
    Snippet,
}

/// Une proposition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    /// What the list shows.
    pub label: String,
    pub kind: CompletionKind,
    /// The text that replaces what is typed already (see [`CompletionList::start_col`]).
    pub insert: String,
    /// A short detail (type of a parameter…).
    pub detail: String,
    pub doc: String,
    /// The add-on to import for it (`@author/name`), when the file does not yet.
    pub import: Option<String>,
}

/// The suggestions at a place of the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompletionList {
    /// Column (from 1, in characters) where what the user typed already starts: `insert` replaces the text
    /// from this column to the cursor.
    pub start_col: u32,
    pub items: Vec<Completion>,
}

/// An explanation on hover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hover {
    /// En Markdown.
    pub text: String,
    /// The hovered word: line, start and end column (excluded).
    pub line: u32,
    pub start_col: u32,
    pub end_col: u32,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The text up to the cursor (`line` and `col` from 1, in characters) and the rest of the line.
fn split_at(source: &str, line: u32, col: u32) -> Option<(String, String)> {
    let mut before = String::new();
    let mut l = 1;
    let mut it = source.chars().peekable();
    while l < line {
        let c = it.next()?;
        before.push(c);
        if c == '\n' {
            l += 1;
        }
    }
    let mut after = String::new();
    for (c_idx, c) in (1..).zip(it) {
        if c == '\n' {
            break;
        }
        if c_idx < col {
            before.push(c);
        } else {
            after.push(c);
        }
    }
    Some((before, after))
}

/// The snippets written where a view or a statement starts: name, code (see [`CompletionKind::Snippet`]),
/// and what it writes.
const BODY_SNIPPETS: &[(&str, &str, &str)] = &[
    (
        "button",
        "Button(\"${1:Title}\") {\n    $0\n}",
        "a button and its action",
    ),
    ("text", "Text(\"${1:Text}\")$0", "a text"),
    (
        "vstack",
        "VStack(spacing: .${1:medium}) {\n    $0\n}",
        "views one under the other",
    ),
    (
        "hstack",
        "HStack(spacing: .${1:medium}) {\n    $0\n}",
        "views side by side",
    ),
    ("zstack", "ZStack {\n    $0\n}", "views on top of each other"),
    ("list", "List {\n    $0\n}", "rows people scroll and select"),
    (
        "foreach",
        "ForEach(${1:items}) { ${2:item} in\n    $0\n}",
        "one view for each item of a list",
    ),
    (
        "if",
        "if ${1:condition} {\n    $0\n}",
        "views shown when a condition holds",
    ),
    (
        "ifelse",
        "if ${1:condition} {\n    $2\n} else {\n    $0\n}",
        "views for a condition, others otherwise",
    ),
    (
        "nav",
        "NavigationStack {\n    $0\n}",
        "a stack of pages with a back button",
    ),
    (
        "toggle",
        "Toggle(\"${1:Label}\", isOn: $${2:isOn})$0",
        "a switch bound to a value",
    ),
    (
        "textfield",
        "TextField(\"${1:Placeholder}\", text: $${2:text})$0",
        "a field bound to a text value",
    ),
    (
        "state",
        "@State var ${1:name} = ${2:value}$0",
        "a value of the view",
    ),
];

/// The snippets of an action or a function.
const ACTION_SNIPPETS: &[(&str, &str, &str)] = &[
    (
        "for",
        "for ${1:item} in ${2:items} {\n    $0\n}",
        "does something for each item",
    ),
    (
        "while",
        "while ${1:condition} {\n    $0\n}",
        "does something as long as a condition holds",
    ),
    ("var", "var ${1:name} = ${2:0}$0", "a local value that can change"),
];

/// The snippets of an action, a function or a body.
const SWITCH: (&str, &str, &str) = (
    "switch",
    "switch ${1:value} {\ncase ${2:1}:\n    $0\ndefault:\n    \n}",
    "one choice among several values",
);

/// The snippets written at the top level of a file.
const TOP_SNIPPETS: &[(&str, &str, &str)] = &[
    ("view", "view ${1:Name} {\n    $0\n}", "a view"),
    (
        "func",
        "func ${1:name}(${2:value}: ${3:Int}) -> ${4:Int} {\n    $0\n}",
        "a function",
    ),
    ("import", "import \"${1:File}.vk\"$0", "the views of another file"),
    (
        "window",
        "window ${1:Main}(title: \"${2:Title}\") {\n    $0\n}",
        "a window",
    ),
];

fn snippets(list: &[(&str, &str, &str)]) -> Vec<Completion> {
    list.iter()
        .map(|(name, code, doc)| item(name, CompletionKind::Snippet, code, "snippet", doc))
        .collect()
}

/// A snippet's code as written, and its fields in order (bytes in that text): `$1`, `$2`…, then `$0`, where
/// the caret ends (at the end when it has none).
pub fn expand_snippet(code: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let mut out = String::new();
    let mut fields: Vec<(u32, std::ops::Range<usize>)> = Vec::new();
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match chars.peek() {
            Some('{') => {
                chars.next();
                let number: String = std::iter::from_fn(|| chars.next_if(char::is_ascii_digit)).collect();
                let mut text = String::new();
                if chars.next_if_eq(&':').is_some() {
                    text = std::iter::from_fn(|| chars.next_if(|c| *c != '}')).collect();
                }
                chars.next_if_eq(&'}');
                let start = out.len();
                out.push_str(&text);
                fields.push((number.parse().unwrap_or(0), start..out.len()));
            }
            Some(d) if d.is_ascii_digit() => {
                let n = chars.next().and_then(|d| d.to_digit(10)).unwrap_or(0);
                fields.push((n, out.len()..out.len()));
            }
            _ => out.push('$'),
        }
    }
    if !fields.iter().any(|(n, _)| *n == 0) {
        fields.push((0, out.len()..out.len()));
    }
    // `$0` last, the others by number.
    fields.sort_by_key(|(n, _)| if *n == 0 { u32::MAX } else { *n });
    (out, fields.into_iter().map(|(_, r)| r).collect())
}

// --- Reading of the context ------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct Frame {
    open: char,
    /// The caller of a parenthesis: `Text` in `Text(`, `padding` in `.padding(`.
    callee: Option<String>,
    /// The name before its dot, for a parenthesis: `lyoka` in `lyoka.Camera(`.
    qualifier: Option<String>,
    /// The view a block belongs to: `Scene` in `Scene(speed: 1) {`, with its qualifier.
    block_of: Option<(Option<String>, String)>,
    /// The last call closed at this level.
    last_call: Option<(Option<String>, String)>,
    /// Labels given already, and number of arguments without a label.
    labels: Vec<String>,
    positional: usize,
    /// The label of the argument under way (`spacing:` typed).
    current_label: Option<String>,
    /// The last word read at this level.
    last_word: String,
    /// The parameters of a closure (`{ item in`), and for `ForEach(items) { item in`, `items`.
    params: Vec<String>,
    each_of: Option<String>,
}

struct Scan {
    stack: Vec<Frame>,
    in_string: bool,
}

/// The name that ends at `end` (excluded), with the one before its dot: `lyoka.Scene`.
fn name_before(chars: &[char], end: usize) -> Option<(Option<String>, String)> {
    let start = |end: usize| {
        let mut i = end;
        while i > 0 && is_word(chars[i - 1]) {
            i -= 1;
        }
        i
    };
    let s = start(end);
    if s == end {
        return None;
    }
    let name = chars[s..end].iter().collect();
    let dot = s > 0 && chars[s - 1] == '.';
    let q = if dot { start(s - 1) } else { s };
    let qualifier = (dot && q < s - 1).then(|| chars[q..s - 1].iter().collect());
    Some((qualifier, name))
}

fn scan(before: &str) -> Scan {
    let chars: Vec<char> = before.chars().collect();
    let mut stack: Vec<Frame> = Vec::new();
    // The last call closed outside any parenthesis or block.
    let mut last_call = None;
    let (mut in_str, mut line_comment, mut block_comment) = (false, false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if line_comment {
            line_comment = c != '\n';
        } else if block_comment {
            if c == '*' && next == Some('/') {
                block_comment = false;
                i += 1;
            }
        } else if in_str {
            if c == '\\' {
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else {
            match c {
                '/' if next == Some('/') => line_comment = true,
                '/' if next == Some('*') => block_comment = true,
                '"' => in_str = true,
                '(' | '{' | '[' => {
                    let mut f = Frame {
                        open: c,
                        ..Frame::default()
                    };
                    if c == '{' {
                        f.params = closure_params(&chars[i + 1..]);
                        f.each_of = for_each_source(&chars[..i]);
                        let end = chars[..i]
                            .iter()
                            .rposition(|c| !c.is_whitespace())
                            .map_or(0, |e| e + 1);
                        f.block_of = if end > 0 && chars[end - 1] == ')' {
                            stack.last().map_or(&last_call, |f| &f.last_call).clone()
                        } else {
                            name_before(&chars, end)
                        };
                    }
                    if c == '('
                        && let Some((qualifier, name)) = name_before(&chars, i)
                    {
                        f.callee = Some(name);
                        f.qualifier = qualifier;
                    }
                    stack.push(f);
                }
                ')' | '}' | ']' => {
                    let closed = stack.pop();
                    let call = closed.and_then(|f| f.callee.map(|n| (f.qualifier, n)));
                    match stack.last_mut() {
                        Some(f) => f.last_call = call,
                        None => last_call = call,
                    }
                }
                ',' => {
                    if let Some(f) = stack.last_mut() {
                        if f.current_label.is_none() {
                            f.positional += 1;
                        }
                        if let Some(l) = f.current_label.take() {
                            f.labels.push(l);
                        }
                        f.last_word.clear();
                    }
                }
                ':' => {
                    if let Some(f) = stack.last_mut()
                        && f.open == '('
                        && !f.last_word.is_empty()
                    {
                        f.current_label = Some(std::mem::take(&mut f.last_word));
                    }
                }
                c if is_word(c) => {
                    let start = i;
                    while i + 1 < chars.len() && is_word(chars[i + 1]) {
                        i += 1;
                    }
                    if let Some(f) = stack.last_mut() {
                        let word: String = chars[start..=i].iter().collect();
                        // `let total = …`, `for item in …`: a name from here on.
                        if matches!(f.last_word.as_str(), "let" | "var" | "for") {
                            f.params.push(word.clone());
                        }
                        f.last_word = word;
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    Scan {
        stack,
        in_string: in_str,
    }
}

/// Whether the caret is in an action or a function: `Button("Add") { … }`, `.onAppear { … }`, `func add() { … }`.
fn acts(scan: &Scan, names: &Names) -> bool {
    scan.stack.iter().any(|f| {
        f.block_of.as_ref().is_some_and(|(_, n)| {
            n == "Button"
                || n.strip_prefix("on")
                    .is_some_and(|r| r.starts_with(char::is_uppercase))
                || n == "withAnimation"
                || n == "withUndo"
                || names.funcs.contains(n)
        })
    })
}

/// The parameters written at the start of a closure: `item in`, `a, b in`.
fn closure_params(after: &[char]) -> Vec<String> {
    let text: String = after.iter().take(120).collect();
    let Some(end) = text.find(" in") else {
        return Vec::new();
    };
    let head = &text[..end];
    let after_in = text[end + 3..].chars().next();
    if after_in.is_some_and(is_word) || head.contains(['{', '}', '(', '"', '\n']) {
        return Vec::new();
    }
    let names: Vec<String> = head.split(',').map(|n| n.trim().to_string()).collect();
    if names.iter().all(|n| !n.is_empty() && n.chars().all(is_word)) {
        names
    } else {
        Vec::new()
    }
}

/// `items` when the text before a `{` ends with `ForEach(items)`.
fn for_each_source(before: &[char]) -> Option<String> {
    let text: String = before
        .iter()
        .rev()
        .take(200)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let text = text.trim_end();
    let inner = text.strip_suffix(')')?;
    let open = inner.rfind("ForEach(")?;
    let arg = inner[open + "ForEach(".len()..].trim();
    (!arg.is_empty() && arg.chars().all(is_word)).then(|| arg.to_string())
}

/// The fields of the record a state holds (`{ name: "", age: 0 }`), or of the first record of the list it
/// holds (`[{ name: "" }]`).
fn state_fields(module: &Module, line: u32, name: &str, each: bool) -> Vec<String> {
    use veka_lang::ast::ExprKind;
    let Some(v) = module.views().filter(|v| v.span.line <= line).last() else {
        return Vec::new();
    };
    let class = |ty: &str| {
        let c = module.class(ty)?;
        let fields = c.fields.iter().map(|f| f.name.clone());
        Some(fields.chain(c.funcs.iter().map(|f| f.name.clone())).collect())
    };
    if let Some(e) = v.environments.iter().find(|e| e.name == name) {
        return class(&e.ty).unwrap_or_default();
    }
    let Some(st) = v.states.iter().find(|s| s.name == name) else {
        return Vec::new();
    };
    // `@State var cart = Cart()`: the fields and the functions of the class.
    if let ExprKind::Call { callee, .. } = &st.init.kind
        && let ExprKind::Ident(ty) = &callee.kind
        && let Some(names) = class(ty)
    {
        return names;
    }
    let record = match (&st.init.kind, each) {
        (ExprKind::Record(f), false) => Some(f),
        (ExprKind::Array(items), true) => match items.first().map(|e| &e.kind) {
            Some(ExprKind::Record(f)) => Some(f),
            _ => None,
        },
        _ => None,
    };
    record
        .map(|f| f.iter().map(|(n, _)| n.clone()).collect())
        .unwrap_or_default()
}

/// The names visible at the position: views of the file and of its imports, variables of the current view.
struct Names {
    /// With what they take. A view imported under an alias has it: `Fw.Fireworks`.
    views: Vec<Signature>,
    /// The plugins the file `use`s.
    uses: Vec<String>,
    aliases: Vec<String>,
    vars: Vec<String>,
    funcs: Vec<String>,
}

thread_local! {
    /// The last file read for its names, without the line being typed: typing on one line reads it once.
    static PARSED: std::cell::RefCell<Option<(u64, std::rc::Rc<Module>)>> =
        const { std::cell::RefCell::new(None) };
    /// The imported files read for their names, by their text.
    static IMPORTED: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<Module>>> =
        std::cell::RefCell::default();
}

/// An imported file, read once as long as its text stays the same.
fn imported(text: String) -> std::rc::Rc<Module> {
    IMPORTED.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(m) = c.get(&text) {
            return m.clone();
        }
        // Edited files leave their earlier texts behind.
        if c.len() >= 64 {
            c.clear();
        }
        let m = std::rc::Rc::new(veka_lang::parse(&text).0);
        c.insert(text, m.clone());
        m
    })
}

fn type_label(ty: &TypeName) -> String {
    match ty {
        TypeName::Named(n) => n.clone(),
        TypeName::Array(t) => format!("[{}]", type_label(t)),
        TypeName::Dict(k, v) => format!("[{}: {}]", type_label(k), type_label(v)),
        TypeName::Optional(t) => format!("{}?", type_label(t)),
    }
}

/// What a view written in `.vk` takes: its `@Param`s, then its `@Slot`s.
fn view_signature(v: &ViewDecl, alias: Option<&str>) -> Signature {
    let params = v.params.iter().map(|p| {
        let ty = p.ty.as_ref().map(type_label).unwrap_or_default();
        (p.name.clone(), ty)
    });
    let slots = v.slots.iter().map(|s| (s.clone(), "view".to_string()));
    Signature {
        name: alias.map_or_else(|| v.name.clone(), |a| format!("{a}.{}", v.name)),
        params: params.chain(slots).collect(),
        ..Signature::default()
    }
}

/// The views the import of `path` gives, those of its own imports included.
pub(crate) fn imported_views(
    path: &str,
    alias: Option<&str>,
    loader: &dyn Fn(&str) -> Result<String, String>,
) -> Vec<Signature> {
    let mut views = Vec::new();
    let mut done = Vec::new();
    let mut todo = vec![(path.to_string(), alias.map(str::to_string))];
    while let Some(next) = todo.pop() {
        if done.contains(&next) {
            continue;
        }
        let (path, alias) = &next;
        if let Ok(text) = loader(path) {
            let m = imported(text);
            views.extend(m.views().map(|v| view_signature(v, alias.as_deref())));
            todo.extend(
                m.imports()
                    .map(|i| (veka_lang::nested_path(path, &i.path), i.alias.clone())),
            );
        }
        done.push(next);
    }
    views
}

/// `source` read as a module, its line `line` left empty (the line being typed, often half written; its
/// line breaks stay, so the other lines keep their numbers).
fn parsed(source: &str, line: u32) -> std::rc::Rc<Module> {
    use std::hash::{Hash, Hasher};
    let mut text = String::with_capacity(source.len());
    for (n, l) in (1..).zip(source.split('\n')) {
        if n > 1 {
            text.push('\n');
        }
        if n != line {
            text.push_str(l);
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let key = h.finish();
    PARSED.with(|p| {
        let mut p = p.borrow_mut();
        if let Some((k, m)) = p.as_ref()
            && *k == key
        {
            return m.clone();
        }
        let m = std::rc::Rc::new(veka_lang::parse(&text).0);
        *p = Some((key, m.clone()));
        m
    })
}

fn names(source: &str, line: u32, loader: &dyn Fn(&str) -> Result<String, String>) -> Names {
    let module = parsed(source, line);
    let mut views: Vec<Signature> = module.views().map(|v| view_signature(v, None)).collect();
    for imp in module.imports() {
        views.extend(imported_views(&imp.path, imp.alias.as_deref(), loader));
    }
    let uses = module.items.iter().filter_map(|i| match i {
        Item::Use(u) => Some(u.prefix.clone()),
        _ => None,
    });
    let uses = uses.collect();
    let aliases = module.imports().filter_map(|i| i.alias.clone()).collect();
    let mut vars = Vec::new();
    if let Some(v) = module.views().filter(|v| v.span.line <= line).last() {
        vars.extend(v.params.iter().map(|p| p.name.clone()));
        vars.extend(v.states.iter().map(|s| s.name.clone()));
        vars.extend(v.timelines.iter().map(|s| s.name.clone()));
        vars.extend(v.clocks.iter().cloned());
        vars.extend(v.slots.iter().cloned());
    }
    vars.extend(module.themes().map(|t| t.name.clone()));
    let mut funcs: Vec<String> = module.funcs().map(|f| f.name.clone()).collect();
    // The functions of the view or of the class the line is in.
    let own = module.items.iter().rev().find_map(|i| match i {
        Item::View(v) if v.span.line <= line => Some((&v.funcs, None)),
        Item::Class(c) if c.span.line <= line => Some((&c.funcs, Some(&c.fields))),
        _ => None,
    });
    if let Some((own, fields)) = own {
        funcs.extend(own.iter().map(|f| f.name.clone()));
        if let Some(fields) = fields {
            vars = fields.iter().map(|f| f.name.clone()).collect();
        }
    }
    Names {
        views,
        uses,
        aliases,
        vars,
        funcs,
    }
}

/// What a file can name of the packages of its project.
struct Scope<'a> {
    names: &'a Names,
    packages: &'a Packages,
    schema: &'a Schema,
}

impl<'a> Scope<'a> {
    /// The plugin of `prefix` (a local name of the same name wins).
    fn plugin(&self, prefix: &str) -> Option<&'a crate::PluginNames> {
        let p = self.packages.plugins.iter().find(|p| p.prefix == prefix)?;
        (!self.names.vars.iter().any(|v| v == prefix)).then_some(p)
    }

    /// The plugin whose view the file can write `name`, without its prefix (see `veka_lang`'s `use`).
    fn short(&self, name: &str) -> Option<&'a crate::PluginNames> {
        let taken = self.names.views.iter().any(|v| v.name == name)
            || self.schema.get(name).is_some()
            || veka_lang::is_special_view(name);
        let mut owners = self
            .packages
            .plugins
            .iter()
            .filter(|p| self.names.uses.contains(&p.prefix) && p.views.iter().any(|v| v.name == name));
        let owner = owners.next().filter(|_| !taken)?;
        owners.next().is_none().then_some(owner)
    }

    /// The plugin of a view, and its signature.
    fn plugin_view(
        &self,
        qualifier: Option<&str>,
        name: &str,
    ) -> Option<(&'a crate::PluginNames, &'a Signature)> {
        let p = match qualifier {
            Some(q) => self.plugin(q)?,
            None => self.short(name)?,
        };
        Some((p, p.views.iter().find(|v| v.name == name)?))
    }

    /// What a call takes that is not in the schema: a view of a plugin, of an import or of the file.
    fn signature(&self, qualifier: Option<&str>, name: &str) -> Option<&'a Signature> {
        if let Some((_, s)) = self.plugin_view(qualifier, name) {
            return Some(s);
        }
        let full = qualifier.map_or_else(|| name.to_string(), |q| format!("{q}.{name}"));
        if qualifier.is_none() && self.schema.get(name).is_some() {
            return None;
        }
        self.names.views.iter().find(|v| v.name == full)
    }

    /// The views of the plugins, as the file can write them.
    fn plugin_views(&self) -> Vec<Completion> {
        let mut out = Vec::new();
        for p in &self.packages.plugins {
            if self.plugin(&p.prefix).is_none() {
                continue;
            }
            for v in &p.views {
                let label = if self.short(&v.name).is_some() {
                    v.name.clone()
                } else {
                    format!("{}.{}", p.prefix, v.name)
                };
                out.push(signature_item(&label, CompletionKind::View, v, &p.prefix));
            }
        }
        out
    }

    /// The functions of the plugins: `hello.greet(`.
    fn plugin_functions(&self) -> Vec<Completion> {
        let plugins = self.packages.plugins.iter();
        plugins
            .filter(|p| self.plugin(&p.prefix).is_some())
            .flat_map(|p| {
                p.functions.iter().map(|f| {
                    let label = format!("{}.{}", p.prefix, f.name);
                    signature_item(&label, CompletionKind::Function, f, &p.prefix)
                })
            })
            .collect()
    }

    /// The views of the add-ons the file does not import yet: accepted, they add the import.
    fn addon_views(&self, module: &Module) -> Vec<Completion> {
        let addons = self.packages.addons.iter();
        addons
            .filter(|a| !module.imports().any(|i| i.path == a.path))
            .flat_map(|a| {
                a.views
                    .iter()
                    .filter(|v| !self.names.views.iter().any(|n| n.name == v.name))
                    // An aliased import inside the add-on is its own affair.
                    .filter(|v| !v.name.contains('.') && self.schema.get(&v.name).is_none())
                    .map(|v| Completion {
                        import: Some(a.path.clone()),
                        ..signature_item(&v.name, CompletionKind::View, v, &a.path)
                    })
            })
            .collect()
    }
}

/// A view or a function of a package, with what it takes, or else where it comes from.
fn signature_item(label: &str, kind: CompletionKind, s: &Signature, from: &str) -> Completion {
    // `("name", position)`: a text without a label shows as it is written.
    let first = s.unlabeled.iter().map(|(n, accepts)| match accepts.as_str() {
        "text" => format!("\"{n}\""),
        _ => n.clone(),
    });
    let names: Vec<String> = first.chain(s.params.iter().map(|(n, _)| n.clone())).collect();
    let detail = if names.is_empty() {
        from.to_string()
    } else {
        format!("({})", names.join(", "))
    };
    let insert = if kind == CompletionKind::Function {
        format!("{label}(")
    } else {
        label.to_string()
    };
    item(label, kind, &insert, &detail, &s.doc)
}

fn doc_params(entry: &Entry) -> String {
    entry
        .params
        .iter()
        .map(|p| {
            if p.required {
                format!("{}: {}", p.name, type_name(p.ty))
            } else {
                format!("{}?: {}", p.name, type_name(p.ty))
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn type_name(ty: ValueType) -> String {
    match ty {
        ValueType::Bool => "boolean".into(),
        ValueType::Number => "number".into(),
        ValueType::String => "text".into(),
        ValueType::Color => "color".into(),
        ValueType::Paint => "paint".into(),
        ValueType::Theme => "theme".into(),
        ValueType::Enum(v) => v.iter().map(|n| format!(".{n}")).collect::<Vec<_>>().join(" | "),
        ValueType::Action => "action { }".into(),
        ValueType::Animation => "animation".into(),
        ValueType::Transition => "transition".into(),
        ValueType::Material => {
            "material (.ultraThin | .thin | .regular | .thick | .ultraThick | .panel | .abstractWaves(…))"
                .into()
        }
        ValueType::Binding => "state ($name)".into(),
        ValueType::Any => "value".into(),
        ValueType::Weight => format!(
            "{} | 1…1000",
            type_name(ValueType::Enum(veka_ui::schema::WEIGHTS))
        ),
    }
}

/// The names a parameter takes (a weight takes numbers too).
fn enum_values(ty: ValueType) -> Option<&'static [&'static str]> {
    match ty {
        ValueType::Enum(v) => Some(v),
        ValueType::Weight => Some(veka_ui::schema::WEIGHTS),
        ValueType::Color | ValueType::Paint => Some(COLORS),
        _ => None,
    }
}

/// The colors proposed for a color or a paint: the semantic ones first (Veka Guidelines), then the system's.
const COLORS: &[&str] = &[
    "Foreground",
    "Foreground.secondary",
    "Tint",
    "Background",
    "WindowBackground",
    "Fill",
    "Separator",
    "Link",
    "Success",
    "Warning",
    "Danger",
    "Blue",
    "Green",
    "Orange",
    "Red",
    "Yellow",
    "Purple",
    "Pink",
    "Teal",
    "Gray",
    "White",
    "Black",
    "Clear",
];

fn item(label: &str, kind: CompletionKind, insert: &str, detail: &str, doc: &str) -> Completion {
    Completion {
        label: label.into(),
        kind,
        insert: insert.into(),
        detail: detail.into(),
        doc: doc.into(),
        import: None,
    }
}

fn entries(schema: &Schema, kind: EntryKind) -> Vec<Completion> {
    schema
        .entries()
        .filter(|e| e.kind == kind)
        .map(|e| {
            item(
                e.name,
                if kind == EntryKind::Primitive {
                    CompletionKind::View
                } else {
                    CompletionKind::Modifier
                },
                e.name,
                &format!("({})", doc_params(e)),
                e.doc,
            )
        })
        .collect()
}

/// The parameter aimed at by the argument under way of a schema call.
fn current_param<'a>(entry: &'a Entry, f: &Frame) -> Option<&'a veka_ui::schema::ParamSpec> {
    if let Some(l) = &f.current_label {
        return entry.params.iter().find(|p| p.name == l);
    }
    entry
        .params
        .iter()
        .filter(|p| p.ty != ValueType::Action && !f.labels.iter().any(|l| l == p.name))
        .nth(f.positional)
}

/// The suggestions at the cursor: `line` and `col` from 1, in characters. `loader` reads the `import`s (for
/// the imported views). Empty list in a text or a comment.
pub fn complete(
    source: &str,
    line: u32,
    col: u32,
    loader: impl Fn(&str) -> Result<String, String>,
) -> CompletionList {
    complete_in(source, line, col, loader, &Packages::default())
}

/// [`complete`], with the plugins and the add-ons of the file's project.
pub fn complete_in(
    source: &str,
    line: u32,
    col: u32,
    loader: impl Fn(&str) -> Result<String, String>,
    packages: &Packages,
) -> CompletionList {
    let schema = veka_charts::schema::schema();
    let Some((before, after)) = split_at(source, line, col) else {
        return CompletionList::default();
    };
    let sc = scan(&before);
    if sc.stack.is_empty()
        && let Some(list) = complete_package(&before, &after, col, packages)
    {
        return list;
    }
    let chars: Vec<char> = before.chars().collect();
    let mut p = chars.len();
    while p > 0 && is_word(chars[p - 1]) {
        p -= 1;
    }
    let prefix: String = chars[p..].iter().collect();
    let start_col = col - prefix.chars().count() as u32;
    let mut list = CompletionList {
        start_col,
        items: Vec::new(),
    };
    if sc.in_string || in_comment(&before) {
        return list;
    }
    let before_prefix = p.checked_sub(1).map(|i| chars[i]);
    let top = sc.stack.last();
    let nm = names(source, line, &loader);
    let scope = Scope {
        names: &nm,
        packages,
        schema: &schema,
    };

    let params: Vec<String> = sc.stack.iter().flat_map(|f| f.params.clone()).collect();
    let variables = |nm: &Names| -> Vec<Completion> {
        let mut v: Vec<Completion> = nm
            .vars
            .iter()
            .map(|n| item(n, CompletionKind::Variable, n, "", ""))
            .collect();
        v.extend(
            params
                .iter()
                .map(|n| item(n, CompletionKind::Variable, n, "parameter", "")),
        );
        v.extend(
            nm.funcs
                .iter()
                .map(|n| item(n, CompletionKind::Function, &format!("{n}("), "fonction", "")),
        );
        v.extend(scope.plugin_functions());
        v
    };

    if before_prefix == Some('@') {
        if sc.stack.len() == 1 && sc.stack[0].open == '{' {
            for (n, d) in [
                ("State", "var name = value: a state of the view"),
                ("Param", "var name = default: a setting given by the caller"),
                ("Slot", "name: a slot filled by the caller"),
                ("Event", "name(Type): an event the view emits"),
                ("Timeline", "var name = Curves(): a timeline"),
                ("Clock", "var name: the clock"),
            ] {
                let ins = if matches!(n, "State" | "Param" | "Timeline" | "Clock") && n != "Slot" {
                    format!("{n} var ")
                } else {
                    format!("{n} ")
                };
                list.items.push(item(n, CompletionKind::Attribute, &ins, "", d));
            }
        }
    } else if before_prefix == Some('.') {
        let dot = p - 1;
        let mut q = dot;
        while q > 0 && chars[q - 1].is_whitespace() {
            q -= 1;
        }
        let lc = q.checked_sub(1).map(|i| chars[i]);
        let member = match lc {
            Some(')' | '}' | ']' | '"') => true,
            Some(c) if is_word(c) => {
                // A view without parentheses (`Divider.padding`): modifier; a variable: a field.
                let mut w = q;
                while w > 0 && is_word(chars[w - 1]) {
                    w -= 1;
                }
                chars[w].is_uppercase()
            }
            _ => false,
        };
        // The word before the dot: a state that holds a record, or a `ForEach` item.
        let word: String = {
            let mut w = q;
            while w > 0 && is_word(chars[w - 1]) {
                w -= 1;
            }
            chars[w..q].iter().collect()
        };
        let fields = if member || word.is_empty() {
            Vec::new()
        } else {
            let module = parsed(source, line);
            let each = sc
                .stack
                .iter()
                .rev()
                .find(|f| f.params.first() == Some(&word))
                .and_then(|f| f.each_of.clone());
            match each {
                Some(list) => state_fields(&module, line, &list, true),
                None => state_fields(&module, line, &word, false),
            }
        };
        let plugin = scope.plugin(&word).filter(|_| q == dot);
        if let Some(p) = plugin {
            let of = |kind| move |s: &Signature| signature_item(&s.name, kind, s, &p.prefix);
            // A value goes in parentheses; elsewhere, a view does.
            if top.is_none_or(|f| f.open == '{') {
                list.items.extend(p.views.iter().map(of(CompletionKind::View)));
            }
            list.items
                .extend(p.functions.iter().map(of(CompletionKind::Function)));
        } else if q == dot && nm.aliases.contains(&word) {
            let views = nm.views.iter().filter_map(|v| {
                let name = v.name.strip_prefix(&word)?.strip_prefix('.')?;
                Some(signature_item(name, CompletionKind::View, v, &word))
            });
            list.items.extend(views);
        } else if member {
            list.items = entries(&schema, EntryKind::Modifier);
        } else if !fields.is_empty() {
            list.items = fields
                .iter()
                .map(|n| {
                    item(
                        n,
                        CompletionKind::Variable,
                        n,
                        "field",
                        &format!("the field `{n}` of `{word}`"),
                    )
                })
                .collect();
        } else if let Some(f) = top
            && f.open == '('
            && let Some(name) = &f.callee
            && let Some(entry) = schema.get(name)
            && let Some(ps) = current_param(entry, f)
            && let Some(values) = enum_values(ps.ty)
        {
            list.items = values
                .iter()
                .map(|v| item(v, CompletionKind::EnumValue, v, &type_name(ps.ty), ps.doc))
                .collect();
        }
    } else {
        match top {
            Some(f) if f.open == '(' => {
                let own = f
                    .callee
                    .as_deref()
                    .and_then(|n| scope.signature(f.qualifier.as_deref(), n));
                let callee = f
                    .callee
                    .as_deref()
                    .filter(|_| own.is_none())
                    .and_then(|n| schema.get(n));
                let after_label = f.current_label.is_some();
                let arg_start = {
                    let mut q = p;
                    while q > 0 && chars[q - 1].is_whitespace() {
                        q -= 1;
                    }
                    matches!(q.checked_sub(1).map(|i| chars[i]), Some('(' | ','))
                };
                if let Some(own) = own {
                    if arg_start {
                        // The next one without a label, while nothing with a label is written.
                        if f.labels.is_empty()
                            && let Some((n, accepts)) = own.unlabeled.get(f.positional)
                        {
                            let code = match accepts.as_str() {
                                "text" => format!("\"${{1:{n}}}\"$0"),
                                _ => format!("${{1:{n}}}$0"),
                            };
                            let doc = "Written first, without a label.";
                            list.items
                                .push(item(n, CompletionKind::Snippet, &code, accepts, doc));
                        }
                        let left = own.params.iter().filter(|(n, _)| !f.labels.contains(n));
                        list.items.extend(
                            left.map(|(n, ty)| item(n, CompletionKind::Param, &format!("{n}: "), ty, "")),
                        );
                    }
                    list.items.extend(variables(&nm));
                } else if let Some(entry) = callee {
                    if arg_start {
                        for ps in entry
                            .params
                            .iter()
                            .filter(|ps| ps.ty != ValueType::Action && !f.labels.iter().any(|l| l == ps.name))
                        {
                            list.items.push(item(
                                ps.name,
                                CompletionKind::Param,
                                &format!("{}: ", ps.name),
                                &type_name(ps.ty),
                                ps.doc,
                            ));
                        }
                    }
                    if after_label || arg_start {
                        if let Some(ps) = current_param(entry, f)
                            && let Some(values) = enum_values(ps.ty)
                        {
                            list.items.extend(values.iter().map(|v| {
                                item(
                                    &format!(".{v}"),
                                    CompletionKind::EnumValue,
                                    &format!(".{v}"),
                                    &type_name(ps.ty),
                                    ps.doc,
                                )
                            }));
                        }
                        list.items.extend(variables(&nm));
                    }
                } else {
                    list.items.extend(variables(&nm));
                }
            }
            Some(f) if f.open == '[' => list.items.extend(variables(&nm)),
            Some(f) if f.open == '{' => {
                let mut q = p;
                while q > 0 && chars[q - 1].is_whitespace() {
                    q -= 1;
                }
                let stmt_start = matches!(q.checked_sub(1).map(|i| chars[i]), Some('{' | '}' | ')' | ']'))
                    || q == 0
                    || chars[q..p].contains(&'\n');
                if stmt_start {
                    list.items = entries(&schema, EntryKind::Primitive);
                    list.items.extend(
                        nm.views
                            .iter()
                            .map(|v| item(&v.name, CompletionKind::View, &v.name, "view of the file", "")),
                    );
                    list.items.extend(scope.plugin_views());
                    list.items.extend(scope.addon_views(&parsed(source, line)));
                    for k in ["if", "let", "ForEach"] {
                        list.items.push(item(k, CompletionKind::Keyword, k, "", ""));
                    }
                    if acts(&sc, &nm) {
                        for k in ["return", "break", "continue"] {
                            list.items.push(item(k, CompletionKind::Keyword, k, "", ""));
                        }
                        list.items.extend(snippets(ACTION_SNIPPETS));
                    }
                    list.items.extend(snippets(&[SWITCH]));
                    list.items.extend(variables(&nm));
                    list.items.extend(snippets(BODY_SNIPPETS));
                } else {
                    list.items.extend(variables(&nm));
                }
            }
            None => {
                for (k, d) in [
                    ("view", "view Name { … }: a view"),
                    ("import", "import \"file.vk\": the views of another file"),
                    ("use", "use lyoka: the views of a plugin without their prefix"),
                    ("func", "func name(a: Int) -> Int { … }: a function"),
                    ("theme", "theme Name { … }: a color theme"),
                    ("window", "window Name(title: …) { … }: a window"),
                    ("timeline", "timeline Name { … }: a timeline"),
                ] {
                    list.items
                        .push(item(k, CompletionKind::Keyword, &format!("{k} "), "", d));
                }
                list.items.extend(snippets(TOP_SNIPPETS));
            }
            _ => {}
        }
    }
    // What a call of a package takes comes first in it, before the variables.
    let own_call = top.is_some_and(|f| {
        let name = f.callee.as_deref();
        name.is_some_and(|n| scope.signature(f.qualifier.as_deref(), n).is_some())
    });
    // In a block of a plugin (`Scene { … }`), its views come before Veka's.
    let block = top.and_then(|f| f.block_of.as_ref());
    let near = block.and_then(|(q, n)| scope.plugin_view(q.as_deref(), n));
    let near = |i: &Completion| match i.kind {
        // What goes first, without a label, then the others.
        CompletionKind::Snippet if own_call => 2,
        CompletionKind::Param if own_call => 1,
        CompletionKind::View => u8::from(near.is_some_and(|(p, _)| {
            let name = i.label.strip_prefix(&p.prefix).and_then(|n| n.strip_prefix('.'));
            name.is_some() || scope.short(&i.label).is_some_and(|o| o.prefix == p.prefix)
        })),
        _ => 0,
    };
    filter(&mut list.items, &prefix, &near);
    list
}

/// At the top level, the packages named by an `import "` or a `use` being typed.
fn complete_package(before: &str, after: &str, col: u32, packages: &Packages) -> Option<CompletionList> {
    let text = before.rsplit('\n').next()?.trim_start();
    let (typed, mut items) = if let Some(path) = text.strip_prefix("import \"") {
        let quote = if after.contains('"') { "" } else { "\"" };
        let paths = packages.addons.iter().map(|a| {
            let insert = format!("{}{quote}", a.path);
            item(&a.path, CompletionKind::View, &insert, "add-on", "")
        });
        (path, paths.collect::<Vec<_>>())
    } else {
        let prefix = text.strip_prefix("use ")?;
        let plugins = packages.plugins.iter().map(|p| {
            let doc = "Its views are then written without the prefix.";
            item(&p.prefix, CompletionKind::View, &p.prefix, "plugin", doc)
        });
        (prefix, plugins.collect())
    };
    if typed.contains(['"', ' ']) {
        return None;
    }
    filter(&mut items, typed, &|_| 0);
    Some(CompletionList {
        start_col: col - typed.chars().count() as u32,
        items,
    })
}

fn in_comment(before: &str) -> bool {
    let last = before.rsplit('\n').next().unwrap_or("");
    let mut in_str = false;
    let mut prev = ' ';
    for c in last.chars() {
        if c == '"' && prev != '\\' {
            in_str = !in_str;
        }
        if !in_str && c == '/' && prev == '/' {
            return true;
        }
        prev = c;
    }
    false
}

/// How well `label` matches what is typed (`typed`, in lower case): 4 starts with it, 3 its initials do
/// (`fgs` for `foregroundStyle`, `ns` for `NavigationStack`), 2 holds it, 1 holds its letters in order, 0 not
/// at all.
pub fn fuzzy_score(label: &str, typed: &str) -> u8 {
    let label = label.trim_start_matches('.');
    if typed.is_empty() {
        return 4;
    }
    let lower = label.to_lowercase();
    if lower.starts_with(typed) {
        return 4;
    }
    // The initials: the first letter, each capital, and each letter after `_` or `.`.
    let mut initials = String::new();
    let mut prev: Option<char> = None;
    for c in label.chars() {
        if prev.is_none() || c.is_uppercase() || matches!(prev, Some('_' | '.')) {
            initials.extend(c.to_lowercase());
        }
        prev = Some(c);
    }
    if initials.starts_with(typed) {
        return 3;
    }
    if lower.contains(typed) {
        return 2;
    }
    let mut rest = lower.chars();
    if typed.chars().all(|t| rest.any(|c| c == t)) {
        return 1;
    }
    0
}

/// Keeps what matches `prefix`, best first; among equal matches, those with the highest `near`.
fn filter(items: &mut Vec<Completion>, prefix: &str, near: &dyn Fn(&Completion) -> u8) {
    let p = prefix.to_lowercase();
    items.retain(|i| fuzzy_score(&i.label, &p) > 0);
    items.sort_by(|a, b| {
        let score = |i: &Completion| fuzzy_score(&i.label, &p);
        let exact = |i: &Completion| i.kind == CompletionKind::Snippet && i.label.to_lowercase() == p;
        exact(b)
            .cmp(&exact(a))
            .then_with(|| score(b).cmp(&score(a)))
            .then_with(|| near(b).cmp(&near(a)))
            .then_with(|| a.label.cmp(&b.label))
            .then_with(|| (b.kind == CompletionKind::Snippet).cmp(&(a.kind == CompletionKind::Snippet)))
    });
    items.dedup_by(|a, b| a.label == b.label && a.kind == b.kind);
}

/// The explanation of the word under the cursor: component, modifier, parameter or variable of the view.
pub fn hover(
    source: &str,
    line: u32,
    col: u32,
    loader: impl Fn(&str) -> Result<String, String>,
) -> Option<Hover> {
    let text: Vec<char> = source
        .lines()
        .nth(line.checked_sub(1)? as usize)?
        .chars()
        .collect();
    let idx = (col.checked_sub(1)? as usize).min(text.len());
    let mut s = idx;
    while s > 0 && is_word(text[s - 1]) {
        s -= 1;
    }
    let mut e = idx;
    while e < text.len() && is_word(text[e]) {
        e += 1;
    }
    if s == e {
        return None;
    }
    let word: String = text[s..e].iter().collect();
    let schema = veka_charts::schema::schema();
    let prev = s.checked_sub(1).map(|i| text[i]);
    let next_non_space = text[e..].iter().find(|c| !c.is_whitespace()).copied();
    let md = if next_non_space == Some(':') && prev != Some('.') {
        // A label: the parameter of the call that it is part of.
        let (before, _) = split_at(source, line, s as u32 + 1)?;
        let sc = scan(&before);
        let f = sc.stack.last()?;
        let entry = schema.get(f.callee.as_deref()?)?;
        let ps = entry.params.iter().find(|p| p.name == word)?;
        format!(
            "**{}**: {}{}\n\n{}",
            ps.name,
            type_name(ps.ty),
            if ps.required { "" } else { " (facultatif)" },
            ps.doc
        )
    } else if let Some(entry) = schema.get(&word)
        && ((prev == Some('.')) == (entry.kind == EntryKind::Modifier))
    {
        format!(
            "**{}{}**({})\n\n{}",
            if entry.kind == EntryKind::Modifier {
                "."
            } else {
                ""
            },
            entry.name,
            doc_params(entry),
            entry.doc
        )
    } else {
        let nm = names(source, line, &loader);
        if nm.views.iter().any(|v| v.name == word) {
            format!("**{word}**: view of the file")
        } else if nm.funcs.contains(&word) {
            format!("**{word}**: function of the file")
        } else if nm.vars.contains(&word) {
            format!("**{word}**: state, setting or name of the view")
        } else {
            return None;
        }
    };
    Some(Hover {
        text: md,
        line,
        start_col: s as u32 + 1,
        end_col: e as u32 + 1,
    })
}

#[cfg(test)]
mod snippet_tests {
    use super::*;

    #[test]
    fn snippets_expand_to_their_fields() {
        let (text, fields) = expand_snippet("Toggle(\"${1:Label}\", isOn: $${2:isOn})$0");
        assert_eq!(text, "Toggle(\"Label\", isOn: $isOn)");
        assert_eq!(fields, [8..13, 23..27, 28..28]);
        let (text, fields) = expand_snippet("if ${1:c} {\n    $0\n}");
        assert_eq!(&text[fields[0].clone()], "c");
        assert_eq!(fields[1], 11..11);
        let end = expand_snippet("List {}").1;
        assert_eq!((end.len(), end[0].clone()), (1, 7..7));
        // In a body, typing a snippet's name puts it first; at the top level, `view`.
        let src = "view A {\n    VStack {\n        butt";
        let list = complete(src, 3, 13, |_| Err(String::new()));
        assert!(
            list.items
                .iter()
                .any(|i| i.kind == CompletionKind::Snippet && i.label == "button")
        );
        let list = complete("vi", 1, 3, |_| Err(String::new()));
        assert_eq!(list.items[0].kind, CompletionKind::Snippet);
        assert_eq!(list.items[0].label, "view");
        let list = complete("view A {\n    if", 2, 7, |_| Err(String::new()));
        assert_eq!(
            (list.items[0].label.as_str(), list.items[0].kind),
            ("if", CompletionKind::Snippet)
        );
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;

    fn labels(src: &str) -> Vec<String> {
        let before = &src[..src.find('|').unwrap()];
        let source = src.replace('|', "");
        let line = before.matches('\n').count() as u32 + 1;
        let col = before.rsplit('\n').next().unwrap().chars().count() as u32 + 1;
        complete(&source, line, col, |_| Err(String::new()))
            .items
            .into_iter()
            .map(|i| i.label)
            .collect()
    }

    #[test]
    fn typed_letters_match_initials_and_letters_in_order() {
        assert_eq!(fuzzy_score("foregroundStyle", "fore"), 4);
        assert_eq!(fuzzy_score("foregroundStyle", "fs"), 3);
        assert_eq!(fuzzy_score("NavigationStack", "ns"), 3);
        assert_eq!(fuzzy_score("padding", "dd"), 2);
        assert_eq!(fuzzy_score("foregroundStyle", "fgs"), 1);
        assert_eq!(fuzzy_score("padding", "x"), 0);
        let v = labels("view A {\n    Text(\"a\").fs|\n}\n");
        assert!(v[..3].contains(&"foregroundStyle".to_string()), "{v:?}");
    }

    #[test]
    fn fields_of_records_and_of_for_each_items() {
        let src = "view A {\n    @State var user = { name: \"Ada\", age: 36 }\n    @State var people = [{ first: \"Ada\", last: \"L\" }]\n    Text(user.|)\n}\n";
        assert_eq!(labels(src), ["age", "name"]);
        let src = "view A {\n    @State var people = [{ first: \"Ada\", last: \"L\" }]\n    ForEach(people) { person in\n        Text(person.|)\n    }\n}\n";
        assert_eq!(labels(src), ["first", "last"]);
        // The item itself is a name of the closure.
        let src = "view A {\n    @State var people = [\"Ada\"]\n    ForEach(people) { person in\n        Text(pe|)\n    }\n}\n";
        assert!(labels(src).contains(&"person".to_string()), "{:?}", labels(src));
    }

    #[test]
    fn loops_come_in_actions_only() {
        let src = "view A {\n    @State var n = 0\n    Button(\"\") {\n        wh|\n    }\n}\n";
        assert_eq!(labels(src)[0], "while");
        let src = "view A {\n    func add() {\n        fo|\n    }\n}\n";
        assert!(labels(src).contains(&"for".to_string()), "{:?}", labels(src));
        let src = "view A {\n    VStack {\n        wh|\n    }\n}\n";
        assert!(!labels(src).contains(&"while".to_string()));
        // The name of a loop, and the function of the view.
        let src = "view A {\n    func add() { }\n    Button(\"\") {\n        for person in [1] {\n            pers|\n        }\n    }\n}\n";
        assert!(labels(src).contains(&"person".to_string()), "{:?}", labels(src));
        let src = "view A {\n    func addAll() { }\n    Button(\"\") {\n        addA|\n    }\n}\n";
        assert!(labels(src).contains(&"addAll".to_string()), "{:?}", labels(src));
    }

    #[test]
    fn fields_and_functions_of_a_class() {
        let src = "@Observable class Cart {\n    var items = []\n    func add() { }\n}\nview A {\n    @State var cart = Cart()\n    Text(cart.|)\n}\n";
        assert_eq!(labels(src), ["add", "items"]);
    }

    #[test]
    fn colors_start_with_the_semantic_ones() {
        let v = labels("view A {\n    Text(\"a\").foregroundStyle(.|)\n}\n");
        assert_eq!(v.first().map(String::as_str), Some("Background"), "{v:?}");
        assert!(
            v.contains(&"Tint".to_string()) && v.contains(&"Danger".to_string()),
            "{v:?}"
        );
    }
}

#[cfg(test)]
mod package_tests {
    use super::*;
    use crate::{AddonNames, PluginNames};

    fn signature(name: &str, params: &[(&str, &str)]) -> Signature {
        Signature {
            name: name.into(),
            params: params
                .iter()
                .map(|(n, t)| (n.to_string(), t.to_string()))
                .collect(),
            ..Signature::default()
        }
    }

    fn items(src: &str) -> Vec<Completion> {
        let packages = Packages {
            plugins: vec![PluginNames {
                prefix: "lyoka".into(),
                views: vec![
                    signature("Scene", &[("autoplay", "true or false")]),
                    Signature {
                        unlabeled: vec![("name".into(), "text".into())],
                        ..signature("Camera", &[("position", "[x, y, z]"), ("fieldOfView", "degrees")])
                    },
                    // Also a view of Veka.
                    signature("Divider", &[]),
                ],
                functions: vec![signature("version", &[])],
            }],
            addons: vec![AddonNames {
                path: "@veka/fireworks".into(),
                views: vec![signature("Fireworks", &[("rockets", "Int")])],
            }],
        };
        let loader = |path: &str| {
            match path {
            "@veka/fireworks" => Ok("import \"Sources/Spark.vk\"\nview Fireworks {\n    @Param var rockets: Int = 6\n    @Slot sky\n    Spark()\n}\n".to_string()),
            "@veka/fireworks/Sources/Spark.vk" => Ok("view Spark {\n    Divider()\n}\n".to_string()),
            _ => Err(String::new()),
        }
        };
        let before = &src[..src.find('|').unwrap()];
        let line = before.matches('\n').count() as u32 + 1;
        let col = before.rsplit('\n').next().unwrap().chars().count() as u32 + 1;
        complete_in(&src.replace('|', ""), line, col, loader, &packages).items
    }

    fn labels(src: &str) -> Vec<String> {
        items(src).into_iter().map(|i| i.label).collect()
    }

    #[test]
    fn views_of_a_plugin_with_and_without_use() {
        let first = |src: &str| labels(src).remove(0);
        assert_eq!(first("use lyoka\nview A {\n    Sce|\n}\n"), "Scene");
        assert!(labels("view A {\n    Sce|\n}\n").contains(&"lyoka.Scene".into()));
        assert_eq!(first("view A {\n    lyo|\n}\n"), "lyoka.Camera");
        assert_eq!(
            labels("view A {\n    lyoka.|\n}\n"),
            ["Camera", "Divider", "Scene", "version"]
        );
        // A name Veka has too keeps its prefix.
        let v = labels("use lyoka\nview A {\n    Div|\n}\n");
        assert!(
            v.contains(&"Divider".into()) && v.contains(&"lyoka.Divider".into()),
            "{v:?}"
        );
        // In its scene, the plugin's views come first.
        assert_eq!(
            first("use lyoka\nview A {\n    Scene(autoplay: true) {\n        C|\n    }\n}\n"),
            "Camera"
        );
        assert_eq!(
            first("view A {\n    lyoka.Scene {\n        |\n    }\n}\n"),
            "lyoka.Camera"
        );
    }

    #[test]
    fn arguments_and_functions_of_a_plugin() {
        for call in ["lyoka.Camera", "Camera"] {
            let v = items(&format!(
                "use lyoka\nview A {{\n    Scene {{\n        {call}(\"Eye\", position: [0, 1, 2], |)\n    }}\n}}\n"
            ));
            assert_eq!(
                (v[0].label.as_str(), v[0].insert.as_str(), v[0].detail.as_str()),
                ("fieldOfView", "fieldOfView: ", "degrees"),
                "{call}"
            );
            assert!(!v.iter().any(|i| i.label == "position"));
        }
        // What comes first, without a label, until it is written.
        let v = items("use lyoka\nview A {\n    Camera(|)\n}\n");
        assert_eq!(
            (v[0].label.as_str(), v[0].insert.as_str(), v[0].detail.as_str()),
            ("name", "\"${1:name}\"$0", "text")
        );
        assert!(!labels("use lyoka\nview A {\n    Camera(\"Eye\", |)\n}\n").contains(&"name".into()));
        let v = items("use lyoka\nview A {\n    Cam|\n}\n");
        assert_eq!(v[0].detail, "(\"name\", position, fieldOfView)");
        assert_eq!(labels("view A {\n    Text(lyoka.|)\n}\n"), ["version"]);
        let v = items("view A {\n    Text(ver|)\n}\n");
        assert!(v.iter().any(|i| i.insert == "lyoka.version("), "{v:?}");
        // A state of that name wins.
        assert!(labels("view A {\n    @State var lyoka = { a: 1 }\n    Text(lyoka.|)\n}\n") == ["a"]);
    }

    #[test]
    fn views_of_an_add_on() {
        // Not imported yet: the suggestion brings the import.
        let v = items("view A {\n    Firew|\n}\n");
        assert_eq!(
            (v[0].label.as_str(), v[0].import.as_deref()),
            ("Fireworks", Some("@veka/fireworks"))
        );
        let v = items("import \"@veka/fireworks\"\nview A {\n    Firew|\n}\n");
        assert_eq!((v.len(), v[0].import.as_deref()), (1, None));
        assert!(labels("import \"@veka/fireworks\"\nview A {\n    Spa|\n}\n").contains(&"Spark".into()));
        // Under an alias.
        let src = "import \"@veka/fireworks\" as Fw\nview A {\n    Fw.|\n}\n";
        assert_eq!(labels(src), ["Fireworks"]);
        let v = labels("import \"@veka/fireworks\" as Fw\nview A {\n    Fw.Fireworks(|)\n}\n");
        assert_eq!(v[..2], ["rockets", "sky"]);
    }

    #[test]
    fn packages_after_import_and_use() {
        let v = items("import \"|");
        assert_eq!(
            (v[0].label.as_str(), v[0].insert.as_str()),
            ("@veka/fireworks", "@veka/fireworks\"")
        );
        let v = items("import \"@veka/fi|\"\n");
        assert_eq!(v[0].insert, "@veka/fireworks");
        assert_eq!(labels("use |\nview A {}\n"), ["lyoka"]);
    }
}
