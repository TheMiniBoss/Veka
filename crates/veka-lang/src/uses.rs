//! `use lyoka`: the views of an activated plugin written without their prefix.
//!
//! In a file with `use lyoka`, `Scene(…) { … }` becomes `lyoka.Scene(…) { … }` before anything else reads
//! the file, so the editor, `veka check` and the app resolve it the same way, and the plugin receives the
//! full name. A view of the file (or of an import) wins over a plugin's. A name two used plugins have, or a
//! used plugin and Veka itself, is an error that asks for the full name. Files without `use` are unchanged.

use std::collections::HashSet;

use veka_ui::schema::Schema;

use crate::Diagnostic;
use crate::ast::{Expr, ExprKind, Item, Module};

/// Views of Veka that are not in the schema (the evaluator handles them by name).
const SPECIAL_VIEWS: &[&str] = &[
    "ForEach",
    "GeometryReader",
    "Image",
    "OutlineGroup",
    "ScrollViewReader",
    "Slot",
    "Table",
    "TableColumn",
    "Text",
    "VkPreview",
    "PluginView",
    "Canvas",
];

/// Whether `name` is a view of Veka that the schema does not list (`Text`, `ForEach`…).
pub fn is_special_view(name: &str) -> bool {
    SPECIAL_VIEWS.contains(&name)
}

/// Rewrites the short names of the plugins the file `use`s, in its first `own` items (the others come from
/// imports, already resolved). Returns the errors: a `use` of a plugin that is not activated, and the
/// ambiguous names.
pub(crate) fn resolve(module: &mut Module, own: usize, schema: &Schema) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for item in &module.items[..own] {
        if let Item::Use(u) = item {
            if !crate::is_plugin_prefix(&u.prefix) {
                errors.push(Diagnostic::error(
                    u.span,
                    format!(
                        "`use {}` : aucun plugin activé dans ce projet n'a le préfixe `{}`",
                        u.prefix, u.prefix
                    ),
                ));
            } else if !used.contains(&u.prefix) {
                used.push(u.prefix.clone());
            }
        }
    }
    if used.is_empty() {
        return errors;
    }
    // The names of the file (and of its imports): they win.
    let local: HashSet<String> = module
        .items
        .iter()
        .filter_map(|i| match i {
            Item::View(v) => Some(v.name.clone()),
            Item::Func(f) => Some(f.name.clone()),
            Item::Timeline(t) => Some(t.name.clone()),
            Item::Class(c) => Some(c.name.clone()),
            _ => None,
        })
        .collect();
    let builtin = |n: &str| SPECIAL_VIEWS.contains(&n) || schema.get(n).is_some();
    crate::imports::each_item_expr(&mut module.items[..own], &mut |e: &mut Expr| {
        // A call's callee is visited too: `Scene(…)` is rewritten through its `Scene`.
        let target = e;
        let ExprKind::Ident(name) = &target.kind else {
            return;
        };
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) || local.contains(name) {
            return;
        }
        let owners: Vec<&String> = used.iter().filter(|p| crate::is_plugin_view(p, name)).collect();
        match owners.as_slice() {
            [] => {}
            [p] if builtin(name) => errors.push(Diagnostic::error(
                target.span,
                format!(
                    "`{name}` est une vue de Veka et de `{p}` : écrivez `{p}.{name}` pour celle du plugin"
                ),
            )),
            [p] => {
                let span = target.span;
                target.kind = ExprKind::Member {
                    recv: Box::new(Expr {
                        kind: ExprKind::Ident((*p).clone()),
                        span,
                        cache: Default::default(),
                    }),
                    name: name.clone(),
                };
            }
            many => {
                let full: Vec<String> = many.iter().map(|p| format!("`{p}.{name}`")).collect();
                errors.push(Diagnostic::error(
                    target.span,
                    format!(
                        "`{name}` est une vue de plusieurs plugins ({}) : écrivez son nom complet",
                        full.join(", ")
                    ),
                ));
            }
        }
    });
    errors
}
