//! Named imports: `import "buttons.vk" as B`.
//!
//! The names of the imported file (views, functions, timelines) take the prefix `B.`; its calls to its own
//! names are rewritten in the same way. In the importing file, `B.Button(…)` becomes a call to the name
//! `B.Button`. Themes stay shared by all the files.

use std::collections::HashSet;
use std::rc::Rc;

use crate::ast::{Expr, ExprKind, Item, Module, Stmt, StrPart};

/// In the importing file: `B.Name(…)` (or `B.Name` alone) becomes a call to `B.Name`.
pub(crate) fn resolve_aliases(module: &mut Module) {
    let aliases: HashSet<String> = module.imports().filter_map(|i| i.alias.clone()).collect();
    if aliases.is_empty() {
        return;
    }
    let qualified = |e: &Expr| match &e.kind {
        ExprKind::Member { recv, name } => match &recv.kind {
            ExprKind::Ident(a) if aliases.contains(a) => Some(format!("{a}.{name}")),
            _ => None,
        },
        _ => None,
    };
    each_expr(module, &mut |e| {
        if let ExprKind::Call { callee, .. } = &mut e.kind {
            if let Some(n) = qualified(callee) {
                callee.kind = ExprKind::Ident(n);
            }
        } else if let Some(n) = qualified(e)
            && n.rsplit('.')
                .next()
                .is_some_and(|l| l.starts_with(char::is_uppercase))
        {
            e.kind = ExprKind::Ident(n);
        }
    });
}

/// In the file imported as `alias`: its names and the calls to its names take the prefix.
pub(crate) fn prefix(module: &mut Module, alias: &str) {
    let mut local = HashSet::new();
    for item in &mut module.items {
        let name = match item {
            Item::View(v) => &mut v.name,
            Item::Func(f) => &mut f.name,
            Item::Timeline(t) => &mut t.name,
            Item::Class(c) => &mut c.name,
            // Themes and windows stay shared: `openWindow(id: "Settings")`.
            Item::Theme(_) | Item::Import(_) | Item::Use(_) | Item::Window(_) => continue,
        };
        local.insert(name.clone());
        *name = format!("{alias}.{name}");
    }
    let rename = |n: &mut String| {
        if local.contains(n.as_str()) {
            *n = format!("{alias}.{n}");
        }
    };
    each_expr(module, &mut |e| match &mut e.kind {
        ExprKind::Call { callee, .. } => {
            if let ExprKind::Ident(n) = &mut callee.kind {
                rename(n);
            }
        }
        // A view without parentheses: `Title`.
        ExprKind::Ident(n) if n.starts_with(char::is_uppercase) => rename(n),
        _ => {}
    });
}

/// The functions a file calls by name (`readFile(…)`), with their position: to check the permissions
/// an add-on declares.
pub fn called_functions(mut module: Module) -> Vec<(String, crate::Span)> {
    let mut out = Vec::new();
    each_expr(&mut module, &mut |e| {
        if let ExprKind::Call { callee, .. } = &e.kind
            && let ExprKind::Ident(n) = &callee.kind
        {
            out.push((n.clone(), e.span));
        }
    });
    out
}

/// The path of an import written in the file loaded as `parent`. In an add-on (`@author/name…`), a
/// relative path is relative to the add-on's folder: `"Particles.vk"` becomes `"@author/name/Particles.vk"`.
pub fn nested_path(parent: &str, path: &str) -> String {
    if path.starts_with('@') {
        return path.to_string();
    }
    match parent.strip_prefix('@') {
        Some(rest) => {
            let id: Vec<&str> = rest.splitn(3, '/').take(2).collect();
            format!("@{}/{path}", id.join("/"))
        }
        None => path.to_string(),
    }
}

/// Each expression of the file, once (parents before their children).
fn each_expr(module: &mut Module, f: &mut dyn FnMut(&mut Expr)) {
    each_item_expr(&mut module.items, f);
}

/// Every expression of `items`, outermost first.
pub(crate) fn each_item_expr(items: &mut [Item], f: &mut dyn FnMut(&mut Expr)) {
    for item in items {
        match item {
            Item::View(v) => {
                for p in &mut v.params {
                    if let Some(d) = &mut p.default {
                        expr(d, f);
                    }
                }
                for s in v.states.iter_mut().chain(&mut v.timelines) {
                    expr(&mut s.init, f);
                }
                for d in &mut v.funcs {
                    stmts(&mut d.body, f);
                }
                stmts(&mut v.body, f);
            }
            Item::Func(d) => stmts(&mut d.body, f),
            Item::Timeline(t) => {
                for a in &mut t.args {
                    expr(&mut a.value, f);
                }
                for k in t.tracks.iter_mut().flat_map(|t| &mut t.keys) {
                    expr(&mut k.time, f);
                    expr(&mut k.value, f);
                }
                for (e, _) in &mut t.events {
                    expr(e, f);
                }
            }
            Item::Theme(t) => {
                for e in &mut t.entries {
                    expr(&mut e.light, f);
                    if let Some(d) = &mut e.dark {
                        expr(d, f);
                    }
                }
            }
            Item::Window(w) => {
                for a in &mut w.args {
                    expr(&mut a.value, f);
                }
                stmts(&mut w.body, f);
            }
            Item::Class(c) => {
                for s in &mut c.fields {
                    expr(&mut s.init, f);
                }
                for d in &mut c.funcs {
                    stmts(&mut d.body, f);
                }
            }
            Item::Import(_) | Item::Use(_) => {}
        }
    }
}

fn stmts(list: &mut [Stmt], f: &mut dyn FnMut(&mut Expr)) {
    for s in list {
        match s {
            Stmt::Expr(e) => expr(e, f),
            Stmt::If { cond, then, els, .. } => {
                expr(cond, f);
                stmts(then, f);
                if let Some(els) = els {
                    stmts(els, f);
                }
            }
            Stmt::Let { value, .. } | Stmt::Var { value, .. } => expr(value, f),
            Stmt::For { seq: e, body, .. } | Stmt::While { cond: e, body, .. } => {
                expr(e, f);
                stmts(body, f);
            }
            Stmt::Switch {
                value,
                cases,
                default,
                ..
            } => {
                expr(value, f);
                for c in cases {
                    for p in &mut c.patterns {
                        expr(p, f);
                    }
                    stmts(&mut c.body, f);
                }
                if let Some(body) = default {
                    stmts(body, f);
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Emit { value, .. } | Stmt::Return { value, .. } => {
                if let Some(v) = value {
                    expr(v, f);
                }
            }
            Stmt::Assign { target, value, .. } => {
                expr(target, f);
                expr(value, f);
            }
        }
    }
}

fn expr(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
    f(e);
    match &mut e.kind {
        ExprKind::Str(parts) => {
            for p in parts {
                if let StrPart::Expr(e) = p {
                    expr(e, f);
                }
            }
        }
        ExprKind::Array(items) => {
            for e in items {
                expr(e, f);
            }
        }
        ExprKind::Record(fields) => {
            for (_, e) in fields {
                expr(e, f);
            }
        }
        ExprKind::Dict(items) => {
            for (k, v) in items {
                expr(k, f);
                expr(v, f);
            }
        }
        ExprKind::Index { recv, index } => {
            expr(recv, f);
            expr(index, f);
        }
        ExprKind::Range { lo, hi, .. } => {
            expr(lo, f);
            expr(hi, f);
        }
        ExprKind::Unary { expr: e, .. } => expr(e, f),
        ExprKind::Binary { lhs, rhs, .. } => {
            expr(lhs, f);
            expr(rhs, f);
        }
        ExprKind::Ternary { cond, then, els } => {
            expr(cond, f);
            expr(then, f);
            expr(els, f);
        }
        ExprKind::Member { recv, .. } => expr(recv, f),
        ExprKind::Call {
            callee,
            args,
            trailing,
        } => {
            expr(callee, f);
            for a in args {
                expr(&mut a.value, f);
            }
            if let Some(c) = trailing {
                stmts(Rc::make_mut(&mut c.body).as_mut_slice(), f);
                if let Some(label) = &mut c.label {
                    stmts(Rc::make_mut(label).as_mut_slice(), f);
                }
            }
        }
        ExprKind::Nil
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Color(_)
        | ExprKind::Ident(_)
        | ExprKind::Binding(_)
        | ExprKind::Symbol(_) => {}
    }
}
