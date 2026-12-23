//! L'autocomplétion et le survol d'un texte `.vk`, même à moitié écrit : le contexte est lu sur le texte
//! avant le curseur (parenthèses ouvertes, appel en cours, paramètre visé), pas sur un arbre complet.

use veka_ui::schema::{Entry, EntryKind, Schema, ValueType};

/// La sorte d'une proposition.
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
    /// Ce qu'on affiche dans la liste.
    pub label: String,
    pub kind: CompletionKind,
    /// Le texte qui remplace ce qui est déjà tapé (voir [`CompletionList::start_col`]).
    pub insert: String,
    /// Une courte précision (type d'un paramètre…).
    pub detail: String,
    pub doc: String,
}

/// Les propositions à un endroit du texte.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompletionList {
    /// Colonne (à partir de 1, en caractères) où commence ce que l'utilisateur a déjà tapé : `insert`
    /// remplace le texte de cette colonne au curseur.
    pub start_col: u32,
    pub items: Vec<Completion>,
}

/// Une explication au survol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hover {
    /// En Markdown.
    pub text: String,
    /// Le mot survolé : ligne, colonne de début et de fin (exclue).
    pub line: u32,
    pub start_col: u32,
    pub end_col: u32,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Le texte jusqu'au curseur (`line` et `col` à partir de 1, en caractères) et le reste de la ligne.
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

// --- Lecture du contexte ---------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct Frame {
    open: char,
    /// L'appelant d'une parenthèse : `Text` dans `Text(`, `padding` dans `.padding(`.
    callee: Option<String>,
    is_modifier: bool,
    /// Libellés déjà donnés, et nombre d'arguments sans libellé.
    labels: Vec<String>,
    positional: usize,
    /// Le libellé de l'argument en cours (`spacing:` tapé).
    current_label: Option<String>,
    /// Le dernier mot lu à ce niveau.
    last_word: String,
    /// The parameters of a closure (`{ item in`), and for `ForEach(items) { item in`, `items`.
    params: Vec<String>,
    each_of: Option<String>,
}

struct Scan {
    stack: Vec<Frame>,
    in_string: bool,
}

fn scan(before: &str) -> Scan {
    let chars: Vec<char> = before.chars().collect();
    let mut stack: Vec<Frame> = Vec::new();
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
                    }
                    if c == '(' {
                        let mut j = i;
                        while j > 0 && is_word(chars[j - 1]) {
                            j -= 1;
                        }
                        if j < i {
                            f.callee = Some(chars[j..i].iter().collect());
                            f.is_modifier = j > 0 && chars[j - 1] == '.';
                        }
                    }
                    stack.push(f);
                }
                ')' | '}' | ']' => {
                    stack.pop();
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
                        f.last_word = chars[start..=i].iter().collect();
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
fn state_fields(module: &veka_lang::ast::Module, line: u32, name: &str, each: bool) -> Vec<String> {
    use veka_lang::ast::ExprKind;
    let Some(v) = module.views().filter(|v| v.span.line <= line).last() else {
        return Vec::new();
    };
    let Some(st) = v.states.iter().find(|s| s.name == name) else {
        return Vec::new();
    };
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

/// Les noms visibles à la position : vues du fichier et de ses imports, variables de la vue en cours.
struct Names {
    views: Vec<String>,
    vars: Vec<String>,
    funcs: Vec<String>,
}

thread_local! {
    /// The last file read for its names, without the line being typed: typing on one line reads it once.
    static PARSED: std::cell::RefCell<Option<(u64, std::rc::Rc<veka_lang::ast::Module>)>> =
        const { std::cell::RefCell::new(None) };
}

/// `source` read as a module, its line `line` left empty (the line being typed, often half written; its
/// line breaks stay, so the other lines keep their numbers).
fn parsed(source: &str, line: u32) -> std::rc::Rc<veka_lang::ast::Module> {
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
    let mut views: Vec<String> = module.views().map(|v| v.name.clone()).collect();
    for imp in module.imports() {
        if let Ok(text) = loader(&imp.path) {
            let (m, _) = veka_lang::parse(&text);
            for v in m.views() {
                views.push(match &imp.alias {
                    Some(a) => format!("{a}.{}", v.name),
                    None => v.name.clone(),
                });
            }
        }
    }
    let mut vars = Vec::new();
    if let Some(v) = module.views().filter(|v| v.span.line <= line).last() {
        vars.extend(v.params.iter().map(|p| p.name.clone()));
        vars.extend(v.states.iter().map(|s| s.name.clone()));
        vars.extend(v.timelines.iter().map(|s| s.name.clone()));
        vars.extend(v.clocks.iter().cloned());
        vars.extend(v.slots.iter().cloned());
    }
    vars.extend(module.themes().map(|t| t.name.clone()));
    let funcs = module.funcs().map(|f| f.name.clone()).collect();
    Names { views, vars, funcs }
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
        ValueType::Bool => "booléen".into(),
        ValueType::Number => "nombre".into(),
        ValueType::String => "texte".into(),
        ValueType::Color => "couleur".into(),
        ValueType::Paint => "peinture".into(),
        ValueType::Theme => "thème".into(),
        ValueType::Enum(v) => v.iter().map(|n| format!(".{n}")).collect::<Vec<_>>().join(" | "),
        ValueType::Action => "action { }".into(),
        ValueType::Animation => "animation".into(),
        ValueType::Transition => "transition".into(),
        ValueType::Material => "material (.panel | .abstractWaves(…))".into(),
        ValueType::Binding => "état ($nom)".into(),
        ValueType::Any => "valeur".into(),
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

/// Le paramètre visé par l'argument en cours d'un appel du schéma.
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

/// Les propositions au curseur : `line` et `col` à partir de 1, en caractères. `loader` lit les
/// `import` (pour les vues importées). Liste vide dans un texte ou un commentaire.
pub fn complete(
    source: &str,
    line: u32,
    col: u32,
    loader: impl Fn(&str) -> Result<String, String>,
) -> CompletionList {
    let schema = veka_charts::schema::schema();
    let Some((before, _)) = split_at(source, line, col) else {
        return CompletionList::default();
    };
    let sc = scan(&before);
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
                .map(|n| item(n, CompletionKind::Variable, n, "paramètre", "")),
        );
        v.extend(
            nm.funcs
                .iter()
                .map(|n| item(n, CompletionKind::Function, &format!("{n}("), "fonction", "")),
        );
        v
    };

    if before_prefix == Some('@') {
        if sc.stack.len() == 1 && sc.stack[0].open == '{' {
            for (n, d) in [
                ("State", "var nom = valeur : un état de la vue"),
                ("Param", "var nom = défaut : un réglage donné par l'appelant"),
                ("Slot", "nom : un emplacement rempli par l'appelant"),
                ("Event", "nom(Type) : un événement émis par la vue"),
                ("Timeline", "var nom = Courbes() : une timeline"),
                ("Clock", "var nom : l'horloge"),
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
                // Une vue sans parenthèses (`Divider.padding`) : modificateur ; une variable : un champ.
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
        if member {
            list.items = entries(&schema, EntryKind::Modifier);
        } else if !fields.is_empty() {
            list.items = fields
                .iter()
                .map(|n| {
                    item(
                        n,
                        CompletionKind::Variable,
                        n,
                        "champ",
                        &format!("le champ `{n}` de `{word}`"),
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
                let callee = f.callee.as_deref().and_then(|n| schema.get(n));
                let after_label = f.current_label.is_some();
                let arg_start = {
                    let mut q = p;
                    while q > 0 && chars[q - 1].is_whitespace() {
                        q -= 1;
                    }
                    matches!(q.checked_sub(1).map(|i| chars[i]), Some('(' | ','))
                };
                if let Some(entry) = callee {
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
                            .map(|v| item(v, CompletionKind::View, v, "vue du fichier", "")),
                    );
                    for k in ["if", "let", "ForEach"] {
                        list.items.push(item(k, CompletionKind::Keyword, k, "", ""));
                    }
                    list.items.extend(variables(&nm));
                    list.items.extend(snippets(BODY_SNIPPETS));
                } else {
                    list.items.extend(variables(&nm));
                }
            }
            None => {
                for (k, d) in [
                    ("view", "view Nom { … } : une vue"),
                    ("import", "import \"fichier.vk\" : les vues d'un autre fichier"),
                    ("func", "func nom(a: Int) -> Int { … } : une fonction"),
                    ("theme", "theme Nom { … } : un thème de couleurs"),
                    ("window", "window Nom(title: …) { … } : une fenêtre"),
                    ("timeline", "timeline Nom { … } : une timeline"),
                ] {
                    list.items
                        .push(item(k, CompletionKind::Keyword, &format!("{k} "), "", d));
                }
                list.items.extend(snippets(TOP_SNIPPETS));
            }
            _ => {}
        }
    }
    filter(&mut list.items, &prefix);
    list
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

fn filter(items: &mut Vec<Completion>, prefix: &str) {
    let p = prefix.to_lowercase();
    items.retain(|i| fuzzy_score(&i.label, &p) > 0);
    items.sort_by(|a, b| {
        let score = |i: &Completion| fuzzy_score(&i.label, &p);
        let exact = |i: &Completion| i.kind == CompletionKind::Snippet && i.label.to_lowercase() == p;
        exact(b)
            .cmp(&exact(a))
            .then_with(|| score(b).cmp(&score(a)))
            .then_with(|| a.label.cmp(&b.label))
            .then_with(|| (b.kind == CompletionKind::Snippet).cmp(&(a.kind == CompletionKind::Snippet)))
    });
    items.dedup_by(|a, b| a.label == b.label && a.kind == b.kind);
}

/// L'explication du mot sous le curseur : composant, modificateur, paramètre ou variable de la vue.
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
        // Un libellé : le paramètre de l'appel dont il fait partie.
        let (before, _) = split_at(source, line, s as u32 + 1)?;
        let sc = scan(&before);
        let f = sc.stack.last()?;
        let entry = schema.get(f.callee.as_deref()?)?;
        let ps = entry.params.iter().find(|p| p.name == word)?;
        format!(
            "**{}** : {}{}\n\n{}",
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
        if nm.views.contains(&word) {
            format!("**{word}** : vue du fichier")
        } else if nm.funcs.contains(&word) {
            format!("**{word}** : fonction du fichier")
        } else if nm.vars.contains(&word) {
            format!("**{word}** : état, réglage ou nom de la vue")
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
    fn colors_start_with_the_semantic_ones() {
        let v = labels("view A {\n    Text(\"a\").foregroundStyle(.|)\n}\n");
        assert_eq!(v.first().map(String::as_str), Some("Background"), "{v:?}");
        assert!(
            v.contains(&"Tint".to_string()) && v.contains(&"Danger".to_string()),
            "{v:?}"
        );
    }
}
