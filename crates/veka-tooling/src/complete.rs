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
        ValueType::Material => "material (.abstractWaves(…))".into(),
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
        _ => None,
    }
}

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
    let schema = Schema::builtin();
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

    let variables = |nm: &Names| -> Vec<Completion> {
        let mut v: Vec<Completion> = nm
            .vars
            .iter()
            .map(|n| item(n, CompletionKind::Variable, n, "", ""))
            .collect();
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
        if member {
            list.items = entries(&schema, EntryKind::Modifier);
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

fn filter(items: &mut Vec<Completion>, prefix: &str) {
    let p = prefix.to_lowercase();
    items.retain(|i| p.is_empty() || i.label.trim_start_matches('.').to_lowercase().contains(&p));
    items.sort_by(|a, b| {
        let starts = |i: &Completion| i.label.trim_start_matches('.').to_lowercase().starts_with(&p);
        starts(b).cmp(&starts(a)).then_with(|| a.label.cmp(&b.label))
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
    let schema = Schema::builtin();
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
