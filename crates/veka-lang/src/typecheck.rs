//! L'analyse des valeurs au chargement : ce que le schéma attend (type, valeur d'une énumération,
//! nombre d'arguments) contre ce qui est écrit, et les noms de variables inconnus.
//!
//! Prudente : seules les valeurs sûres sont vérifiées (littéraux : booléens, nombres, textes sans
//! interpolation, couleurs, `.nom`), avec la même conversion que l'exécution (`to_schema`), donc jamais
//! une erreur ici que l'exécution n'aurait pas donnée. Un type incertain n'est pas une erreur.

use std::collections::HashSet;
use std::rc::Rc;

use veka_ui::schema::{Entry, EntryKind, Schema, ValueType};

use crate::ast::*;
use crate::eval::{SYSTEM_FNS, suggest};
use crate::value::{Sym, Val, to_param};
use crate::{Diagnostic, Span};

fn err(span: Span, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::error(span, msg)
}

/// La valeur d'une expression littérale, sinon `None`.
fn literal(e: &Expr) -> Option<Val> {
    Some(match &e.kind {
        ExprKind::Bool(b) => Val::Bool(*b),
        ExprKind::Int(i) => Val::Int(*i),
        ExprKind::Float(f) => Val::Float(*f),
        ExprKind::Color(c) => Val::Color(*c),
        ExprKind::Str(parts) => {
            let mut s = String::new();
            for p in parts {
                match p {
                    StrPart::Text(t) => s.push_str(t),
                    StrPart::Expr(_) => return None,
                }
            }
            Val::Str(Rc::from(s))
        }
        ExprKind::Symbol(n) => Val::Sym(Rc::new(Sym {
            name: n.clone(),
            args: None,
            chain: Vec::new(),
        })),
        _ => return None,
    })
}

pub(crate) fn check(module: &Module, schema: &Schema) -> Vec<Diagnostic> {
    let mut known = Known::default();
    known.collect(module);
    let mut out = Vec::new();
    for v in module.views() {
        // Le contenu d'une `window` n'a pas les noms de la fenêtre : on ne le vérifie pas ici.
        if v.name.starts_with(crate::program::WINDOW_VIEW) {
            continue;
        }
        let mut cx = Cx {
            module,
            schema,
            known: &known,
            view: v,
            out: &mut out,
            canvas: Vec::new(),
        };
        for s in &v.body {
            cx.stmt(s);
        }
    }
    out
}

/// Tous les noms qu'une variable peut désigner dans le fichier. Sans ordre ni portée : on préfère ne
/// pas signaler un nom plutôt que se tromper.
#[derive(Default)]
struct Known {
    names: HashSet<String>,
}

impl Known {
    fn collect(&mut self, m: &Module) {
        for item in &m.items {
            match item {
                Item::View(v) => {
                    self.names.insert(v.name.clone());
                    self.names.extend(v.params.iter().map(|p| p.name.clone()));
                    self.names.extend(v.slots.iter().cloned());
                    self.names.extend(v.events.iter().map(|e| e.name.clone()));
                    self.names.extend(v.states.iter().map(|s| s.name.clone()));
                    self.names.extend(v.environments.iter().map(|e| e.name.clone()));
                    self.names.extend(v.timelines.iter().map(|s| s.name.clone()));
                    self.names.extend(v.clocks.iter().cloned());
                    self.stmts(&v.body);
                }
                Item::Func(f) => {
                    self.names.insert(f.name.clone());
                    self.names.extend(f.params.iter().map(|(n, _)| n.to_string()));
                    self.stmts(&f.body);
                }
                Item::Theme(t) => {
                    self.names.insert(t.name.clone());
                }
                Item::Timeline(t) => {
                    self.names.insert(t.name.clone());
                    // Les événements s'écrivent comme des noms : `.onTimelineEvent(p, battement)`.
                    self.names.extend(t.events.iter().map(|(_, n)| n.clone()));
                    self.names.extend(t.tracks.iter().map(|k| k.name.clone()));
                }
                Item::Window(w) => {
                    self.names.insert(w.name.clone());
                    self.stmts(&w.body);
                }
                Item::Class(c) => {
                    self.names.insert(c.name.clone());
                }
                Item::Import(i) => {
                    if let Some(a) = &i.alias {
                        self.names.insert(a.clone());
                    }
                }
                Item::Use(_) => {}
            }
        }
    }

    fn stmts(&mut self, list: &[Stmt]) {
        for s in list {
            match s {
                Stmt::Let { name, value, .. } => {
                    self.names.insert(name.to_string());
                    self.expr(value);
                }
                Stmt::If { cond, then, els, .. } => {
                    self.expr(cond);
                    self.stmts(then);
                    if let Some(e) = els {
                        self.stmts(e);
                    }
                }
                Stmt::Expr(e) => self.expr(e),
                Stmt::Emit { value, .. } => {
                    if let Some(v) = value {
                        self.expr(v);
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    self.expr(target);
                    self.expr(value);
                }
            }
        }
    }

    /// Les paramètres des fermetures.
    fn expr(&mut self, e: &Expr) {
        each_child(e, &mut |c| self.expr(c));
        if let ExprKind::Call {
            trailing: Some(c), ..
        } = &e.kind
        {
            self.names.extend(c.params.iter().map(|p| p.to_string()));
            self.stmts(&c.body);
            self.stmts(c.label.as_deref().map_or(&[], Vec::as_slice));
        }
    }
}

/// Appelle `f` sur les sous-expressions directes de `e` (pas dans les fermetures).
fn each_child(e: &Expr, f: &mut impl FnMut(&Expr)) {
    match &e.kind {
        ExprKind::Str(parts) => {
            for p in parts {
                if let StrPart::Expr(x) = p {
                    f(x);
                }
            }
        }
        ExprKind::Array(items) => items.iter().for_each(f),
        ExprKind::Record(fields) => fields.iter().for_each(|(_, x)| f(x)),
        ExprKind::Index { recv, index } => {
            f(recv);
            f(index);
        }
        ExprKind::Range { lo, hi, .. } => {
            f(lo);
            f(hi);
        }
        ExprKind::Unary { expr, .. } => f(expr),
        ExprKind::Binary { lhs, rhs, .. } => {
            f(lhs);
            f(rhs);
        }
        ExprKind::Ternary { cond, then, els } => {
            f(cond);
            f(then);
            f(els);
        }
        ExprKind::Member { recv, .. } => f(recv),
        ExprKind::Call { callee, args, .. } => {
            f(callee);
            args.iter().for_each(|a| f(&a.value));
        }
        _ => {}
    }
}

struct Cx<'a> {
    module: &'a Module,
    schema: &'a Schema,
    known: &'a Known,
    view: &'a ViewDecl,
    out: &'a mut Vec<Diagnostic>,
    /// The `ctx` of the `Canvas { ctx, size in … }` around: its calls are drawings, not modifiers.
    canvas: Vec<String>,
}

impl Cx<'_> {
    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Expr(e) => self.expr(e),
            Stmt::If { cond, then, els, .. } => {
                self.expr(cond);
                then.iter().for_each(|s| self.stmt(s));
                els.iter().flatten().for_each(|s| self.stmt(s));
            }
            Stmt::Let { value, .. } => self.expr(value),
            Stmt::Emit { value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Stmt::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Ident(n) => self.ident(n, e.span),
            ExprKind::Call {
                callee,
                args,
                trailing,
            } => {
                // Le nom appelé n'est pas une variable ; un modificateur se lit sur son récepteur.
                match &callee.kind {
                    ExprKind::Ident(n) => {
                        if self.module.view(n).is_none()
                            && let Some(entry) = self.schema.get(n)
                            && entry.kind == EntryKind::Primitive
                        {
                            self.args(entry, args);
                        }
                    }
                    ExprKind::Member { recv, name } => {
                        self.expr(recv);
                        let drawing = matches!(&recv.kind, ExprKind::Ident(r) if self.canvas.contains(r));
                        if !drawing
                            && !matches!(
                                name.as_str(),
                                "id" | "tag"
                                    | "on"
                                    | "onTimelineEvent"
                                    | "onDelete"
                                    | "onOpenURL"
                                    | "onCursorChange"
                                    | "onOptionClick"
                                    | "sourcePicker"
                                    | "onSourceDrop"
                                    | "onChange"
                            )
                            && let Some(entry) = self.schema.get(name)
                            && entry.kind == EntryKind::Modifier
                        {
                            self.args(entry, args);
                        }
                    }
                    _ => self.expr(callee),
                }
                for a in args {
                    self.expr(&a.value);
                }
                if let Some(c) = trailing {
                    let canvas = matches!(&callee.kind, ExprKind::Ident(n) if n == "Canvas" && self.module.view(n).is_none())
                        || matches!(&callee.kind, ExprKind::Member { recv, name }
                            if name == "drawLayer" && matches!(&recv.kind, ExprKind::Ident(r) if self.canvas.contains(r)));
                    let mark = self.canvas.len();
                    if canvas && let Some(p) = c.params.first() {
                        self.canvas.push(p.to_string());
                    }
                    c.body.iter().for_each(|s| self.stmt(s));
                    self.canvas.truncate(mark);
                    if let Some(label) = &c.label {
                        self.label(callee, args);
                        label.iter().for_each(|s| self.stmt(s));
                    }
                }
            }
            _ => each_child(e, &mut |c| self.expr(c)),
        }
    }

    /// `Button { … } label: { … }`: only a button without a title takes a label.
    fn label(&mut self, callee: &Expr, args: &[Arg]) {
        let button =
            matches!(&callee.kind, ExprKind::Ident(n) if n == "Button" && self.module.view(n).is_none());
        if !button {
            self.out.push(err(
                callee.span,
                "`label: { … }` : seul un `Button` a un label, après son action",
            ));
        } else if let Some(a) = args.iter().find(|a| a.label.as_deref() != Some("role")) {
            self.out.push(err(
                a.value.span,
                "`Button` : un titre ou `label: { … }`, pas les deux",
            ));
        }
    }

    /// Un nom de variable en minuscule qui n'existe nulle part dans le fichier.
    fn ident(&mut self, n: &str, span: Span) {
        let lower = n.chars().next().is_some_and(char::is_lowercase);
        if !lower
            || self.known.names.contains(n)
            || matches!(n, "model" | "pi" | "random" | "self")
            || SYSTEM_FNS.contains(&n)
            || crate::is_plugin_prefix(n)
        {
            return;
        }
        let names = self.known.names.iter().map(String::as_str);
        self.out.push(err(
            span,
            format!("`{n}` inconnu dans `{}`{}", self.view.name, suggest(n, names)),
        ));
    }

    /// Les arguments d'un appel du schéma : nombre, doublons, et type des valeurs littérales.
    fn args(&mut self, entry: &Entry, args: &[Arg]) {
        let mut given: Vec<&str> = Vec::new();
        let mut positional = entry.params.iter().filter(|p| p.ty != ValueType::Action);
        for a in args {
            let spec = match &a.label {
                // Un paramètre mal nommé est déjà signalé par l'analyse des noms.
                Some(l) => match entry.params.iter().find(|p| p.name == l) {
                    Some(p) => p,
                    None => continue,
                },
                None => loop {
                    match positional.next() {
                        Some(p) if given.contains(&p.name) => continue,
                        Some(p) => break p,
                        None => {
                            self.out
                                .push(err(a.value.span, format!("`{}` : trop d'arguments", entry.name)));
                            return;
                        }
                    }
                },
            };
            if given.contains(&spec.name) {
                self.out.push(err(
                    a.value.span,
                    format!("`{}` : `{}` donné deux fois", entry.name, spec.name),
                ));
                continue;
            }
            given.push(spec.name);
            let Some(v) = literal(&a.value) else { continue };
            // Une peinture peut être un jeton (`.Pink`) : seuls les littéraux qui n'en sont pas se vérifient.
            let checkable = match spec.ty {
                ValueType::Bool
                | ValueType::Number
                | ValueType::String
                | ValueType::Color
                | ValueType::Binding
                | ValueType::Enum(_)
                | ValueType::Weight => true,
                ValueType::Paint => matches!(v, Val::Bool(_) | Val::Int(_) | Val::Float(_) | Val::Str(_)),
                _ => false,
            };
            if !checkable {
                continue;
            }
            if let Err(m) = to_param(&v, entry, spec) {
                let m = match (spec.ty, &v) {
                    (ValueType::Enum(names), Val::Sym(s)) if !names.contains(&s.name.as_str()) => format!(
                        "`.{}` inconnu{} ; possibles : {}",
                        s.name,
                        suggest(&s.name, names.iter().copied()),
                        names
                            .iter()
                            .map(|n| format!(".{n}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    _ => m,
                };
                self.out.push(err(a.value.span, format!("`{}` : {m}", spec.name)));
            }
        }
    }
}
