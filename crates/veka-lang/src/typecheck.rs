//! The analysis of values at load: what the schema expects (type, enum value, number of arguments) against
//! what is written, and unknown variable names.
//!
//! Careful: only certain values are checked (literals: booleans, numbers, texts without interpolation,
//! colors, `.name`), with the same conversion as at run time (`to_schema`), so never an error here that run
//! time would not have given. An uncertain type is not an error.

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

/// The value of a literal expression, otherwise `None`.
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
        // The content of a `window` does not have the names of the window: it is not checked here.
        if v.name.starts_with(crate::program::WINDOW_VIEW) {
            continue;
        }
        let mut cx = Cx {
            module,
            schema,
            known: &known,
            owner: &v.name,
            out: &mut out,
            canvas: Vec::new(),
        };
        for s in v.funcs.iter().flat_map(|f| &f.body) {
            cx.stmt(s);
        }
        for s in &v.body {
            cx.stmt(s);
        }
    }
    for c in module.classes() {
        let mut cx = Cx {
            module,
            schema,
            known: &known,
            owner: &c.name,
            out: &mut out,
            canvas: Vec::new(),
        };
        for s in c.funcs.iter().flat_map(|f| &f.body) {
            cx.stmt(s);
        }
    }
    out
}

/// All the names that a variable can mean in the file. Without order nor scope: better not to report a name
/// than to be wrong.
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
                    v.funcs.iter().for_each(|f| self.func(f));
                    self.stmts(&v.body);
                }
                Item::Func(f) => self.func(f),
                Item::Theme(t) => {
                    self.names.insert(t.name.clone());
                }
                Item::Timeline(t) => {
                    self.names.insert(t.name.clone());
                    // Events are written as names: `.onTimelineEvent(p, beat)`.
                    self.names.extend(t.events.iter().map(|(_, n)| n.clone()));
                    self.names.extend(t.tracks.iter().map(|k| k.name.clone()));
                }
                Item::Window(w) => {
                    self.names.insert(w.name.clone());
                    self.stmts(&w.body);
                }
                Item::Class(c) => {
                    self.names.insert(c.name.clone());
                    self.names.extend(c.fields.iter().map(|s| s.name.clone()));
                    c.funcs.iter().for_each(|f| self.func(f));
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

    fn func(&mut self, f: &FuncDecl) {
        self.names.insert(f.name.clone());
        self.names.extend(f.params.iter().map(|(n, _)| n.to_string()));
        self.stmts(&f.body);
    }

    fn stmts(&mut self, list: &[Stmt]) {
        for s in list {
            match s {
                Stmt::For { names, seq, body, .. } => {
                    self.names.extend(names.iter().map(|n| n.to_string()));
                    self.expr(seq);
                    self.stmts(body);
                }
                Stmt::While { cond, body, .. } => {
                    self.expr(cond);
                    self.stmts(body);
                }
                Stmt::Switch {
                    value,
                    cases,
                    default,
                    ..
                } => {
                    self.expr(value);
                    for c in cases {
                        c.patterns.iter().for_each(|p| self.expr(p));
                        self.stmts(&c.body);
                    }
                    self.stmts(default.as_deref().unwrap_or(&[]));
                }
                Stmt::Break { .. } | Stmt::Continue { .. } => {}
                Stmt::Let { name, value, .. } | Stmt::Var { name, value, .. } => {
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
                Stmt::Emit { value, .. } | Stmt::Return { value, .. } => {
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

    /// The parameters of closures.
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

/// Calls `f` on the direct subexpressions of `e` (not in closures).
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
        ExprKind::Dict(items) => {
            for (k, v) in items {
                f(k);
                f(v);
            }
        }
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
    /// The view or the class checked, for the messages.
    owner: &'a str,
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
            Stmt::Let { value, .. } | Stmt::Var { value, .. } => self.expr(value),
            Stmt::For { seq: e, body, .. } | Stmt::While { cond: e, body, .. } => {
                self.expr(e);
                body.iter().for_each(|s| self.stmt(s));
            }
            Stmt::Switch {
                value,
                cases,
                default,
                ..
            } => {
                self.expr(value);
                for c in cases {
                    c.patterns.iter().for_each(|p| self.expr(p));
                    c.body.iter().for_each(|s| self.stmt(s));
                }
                default.iter().flatten().for_each(|s| self.stmt(s));
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Emit { value, .. } | Stmt::Return { value, .. } => {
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
                // The name called is not a variable; a modifier reads on its receiver.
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
                "`label: { … }`: only a `Button` has a label, after its action",
            ));
        } else if let Some(a) = args.iter().find(|a| a.label.as_deref() != Some("role")) {
            self.out
                .push(err(a.value.span, "`Button`: a title or `label: { … }`, not both"));
        }
    }

    /// A lowercase variable name that exists nowhere in the file.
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
            format!("unknown `{n}` in `{}`{}", self.owner, suggest(n, names)),
        ));
    }

    /// The arguments of a schema call: number, duplicates, and type of the literal values.
    fn args(&mut self, entry: &Entry, args: &[Arg]) {
        let mut given: Vec<&str> = Vec::new();
        let mut positional = entry.params.iter().filter(|p| p.ty != ValueType::Action);
        for a in args {
            let spec = match &a.label {
                // A misnamed parameter is reported already by the analysis of names.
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
                                .push(err(a.value.span, format!("`{}`: too many arguments", entry.name)));
                            return;
                        }
                    }
                },
            };
            if given.contains(&spec.name) {
                self.out.push(err(
                    a.value.span,
                    format!("`{}`: `{}` is given twice", entry.name, spec.name),
                ));
                continue;
            }
            given.push(spec.name);
            let Some(v) = literal(&a.value) else { continue };
            // A paint may be a token (`.Pink`): only literals that are not are checked.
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
                        "unknown `.{}`{}; possible: {}",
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
                self.out.push(err(a.value.span, format!("`{}`: {m}", spec.name)));
            }
        }
    }
}
