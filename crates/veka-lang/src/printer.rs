//! The printer: [`Module`] → canonical text (4 spaces, one modifier per line). Reading the printed text again
//! gives the same tree (tested): the editor relies on it.

use std::fmt::Write;

use veka_foundation::Color;

use crate::ast::*;

/// The canonical text of a module.
pub fn print(module: &Module) -> String {
    let mut p = Printer { out: String::new() };
    for (i, item) in module.items.iter().enumerate() {
        if i > 0 {
            p.out.push('\n');
        }
        match item {
            Item::View(v) => p.view(v),
            Item::Theme(t) => p.theme(t),
            Item::Func(f) => p.func(f, 0),
            Item::Timeline(t) => p.timeline(t),
            Item::Window(w) => {
                let keyword = if w.document { "documentGroup" } else { "window" };
                let _ = write!(p.out, "{keyword} {}", w.name);
                if !w.args.is_empty() {
                    p.call_rest(&w.args, None, 0);
                }
                p.out.push(' ');
                p.block(&w.body, 0);
                p.out.push('\n');
            }
            Item::Class(c) => {
                let _ = writeln!(p.out, "@Observable class {} {{", c.name);
                for f in &c.fields {
                    let _ = write!(p.out, "    var {}", f.name);
                    if let Some(t) = &f.ty {
                        let _ = write!(p.out, ": {}", type_text(t));
                    }
                    p.out.push_str(" = ");
                    p.expr(&f.init, 0, 1);
                    p.out.push('\n');
                }
                p.funcs(&c.funcs, !c.fields.is_empty());
                p.out.push_str("}\n");
            }
            Item::Import(d) => {
                let _ = write!(p.out, "import \"{}\"", escape(&d.path));
                if let Some(a) = &d.alias {
                    let _ = write!(p.out, " as {a}");
                }
                p.out.push('\n');
            }
            Item::Use(u) => {
                let _ = writeln!(p.out, "use {}", u.prefix);
            }
        }
    }
    p.out
}

/// The text of an expression.
pub fn print_expr(e: &Expr) -> String {
    let mut p = Printer { out: String::new() };
    p.expr(e, 0, 0);
    p.out
}

struct Printer {
    out: String,
}

fn pad(n: usize) -> String {
    " ".repeat(n * 4)
}

impl Printer {
    fn view(&mut self, v: &ViewDecl) {
        let _ = writeln!(self.out, "view {} {{", v.name);
        for p in &v.params {
            let _ = write!(self.out, "    @Param var {}", p.name);
            if let Some(t) = &p.ty {
                let _ = write!(self.out, ": {}", type_text(t));
            }
            if let Some(d) = &p.default {
                self.out.push_str(" = ");
                self.expr(d, 0, 1);
            }
            self.out.push('\n');
        }
        for s in &v.slots {
            let _ = writeln!(self.out, "    @Slot {s}");
        }
        for e in &v.events {
            let _ = write!(self.out, "    @Event {}", e.name);
            if let Some(t) = &e.ty {
                let _ = write!(self.out, "({})", type_text(t));
            }
            self.out.push('\n');
        }
        for e in &v.environments {
            if e.ty.starts_with('\\') {
                let _ = writeln!(self.out, "    @Environment({}) var {}", e.ty, e.name);
            } else {
                let _ = writeln!(self.out, "    @Environment({}.self) var {}", e.ty, e.name);
            }
        }
        for (attr, list) in [("State", &v.states), ("Timeline", &v.timelines)] {
            for s in list {
                match &s.storage {
                    Some(st) => {
                        let attr = if st.scene { "SceneStorage" } else { "AppStorage" };
                        let _ = write!(self.out, "    @{attr}({:?}) var {}", st.key, s.name);
                    }
                    None => {
                        let _ = write!(self.out, "    @{attr} var {}", s.name);
                    }
                }
                if let Some(t) = &s.ty {
                    let _ = write!(self.out, ": {}", type_text(t));
                }
                self.out.push_str(" = ");
                self.expr(&s.init, 0, 1);
                self.out.push('\n');
            }
        }
        for c in &v.clocks {
            let _ = writeln!(self.out, "    @Clock var {c}");
        }
        let decls = v.params.len()
            + v.slots.len()
            + v.events.len()
            + v.states.len()
            + v.environments.len()
            + v.timelines.len()
            + v.clocks.len();
        self.funcs(&v.funcs, decls > 0);
        if decls + v.funcs.len() > 0 && !v.body.is_empty() {
            self.out.push('\n');
        }
        for s in &v.body {
            self.stmt(s, 1);
        }
        self.out.push_str("}\n");
    }

    fn theme(&mut self, t: &ThemeDecl) {
        let _ = write!(self.out, "theme {}", t.name);
        if let Some(p) = &t.parent {
            let _ = write!(self.out, ": {p}");
        }
        self.out.push_str(" {\n");
        for e in &t.entries {
            let _ = write!(self.out, "    {}: ", e.token);
            self.expr(&e.light, 0, 1);
            if let Some(d) = &e.dark {
                self.out.push_str(" / ");
                self.expr(d, 0, 1);
            }
            self.out.push('\n');
        }
        self.out.push_str("}\n");
    }

    /// The functions of a view or a class, an empty line between them.
    fn funcs(&mut self, funcs: &[FuncDecl], after: bool) {
        for (i, f) in funcs.iter().enumerate() {
            if after || i > 0 {
                self.out.push('\n');
            }
            self.out.push_str(&pad(1));
            self.func(f, 1);
        }
    }

    fn func(&mut self, f: &FuncDecl, indent: usize) {
        let _ = write!(self.out, "func {}(", f.name);
        for (i, (n, t)) in f.params.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            self.out.push_str(n);
            if let Some(t) = t {
                let _ = write!(self.out, ": {}", type_text(t));
            }
        }
        self.out.push(')');
        if let Some(t) = &f.ret {
            let _ = write!(self.out, " -> {}", type_text(t));
        }
        self.out.push(' ');
        self.block(&f.body, indent);
        self.out.push('\n');
    }

    fn timeline(&mut self, t: &TimelineDecl) {
        let _ = write!(self.out, "timeline {}", t.name);
        if !t.args.is_empty() {
            self.call_rest(&t.args, None, 0);
        }
        self.out.push_str(" {\n");
        for tr in &t.tracks {
            let _ = write!(self.out, "    track {} {{ ", tr.name);
            for (i, k) in tr.keys.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(" ; ");
                }
                self.expr(&k.time, 7, 1);
                self.out.push_str(": ");
                self.expr(&k.value, 0, 1);
                if let Some(c) = &k.curve {
                    let _ = write!(self.out, " .{c}");
                }
            }
            self.out.push_str(" }\n");
        }
        for (time, name) in &t.events {
            self.out.push_str("    event ");
            self.expr(time, 7, 1);
            let _ = writeln!(self.out, " {name}");
        }
        self.out.push_str("}\n");
    }

    fn block(&mut self, body: &[Stmt], indent: usize) {
        self.out.push_str("{\n");
        for s in body {
            self.stmt(s, indent + 1);
        }
        self.out.push_str(&pad(indent));
        self.out.push('}');
    }

    fn stmt(&mut self, s: &Stmt, indent: usize) {
        self.out.push_str(&pad(indent));
        match s {
            Stmt::Expr(e) => self.chain(e, indent),
            Stmt::If { cond, then, els, .. } => self.if_stmt(cond, then, els.as_deref(), indent),
            Stmt::Emit { name, value, .. } => {
                let _ = write!(self.out, "emit {name}");
                if let Some(v) = value {
                    self.out.push('(');
                    self.expr(v, 0, indent);
                    self.out.push(')');
                }
            }
            Stmt::Let { name, value, .. } => {
                let _ = write!(self.out, "let {name} = ");
                self.expr(value, 0, indent);
            }
            Stmt::Assign {
                target, op, value, ..
            } => {
                self.expr(target, 0, indent);
                let _ = write!(self.out, " {} ", op.text());
                self.expr(value, 0, indent);
            }
            Stmt::Var { name, ty, value, .. } => {
                let _ = write!(self.out, "var {name}");
                if let Some(t) = ty {
                    let _ = write!(self.out, ": {}", type_text(t));
                }
                self.out.push_str(" = ");
                self.expr(value, 0, indent);
            }
            Stmt::For { names, seq, body, .. } => {
                match names.as_slice() {
                    [one] => {
                        let _ = write!(self.out, "for {one} in ");
                    }
                    names => {
                        let _ = write!(self.out, "for ({}) in ", names.join(", "));
                    }
                }
                self.condition(seq, indent);
                self.out.push(' ');
                self.block(body, indent);
            }
            Stmt::While { cond, body, .. } => {
                self.out.push_str("while ");
                self.condition(cond, indent);
                self.out.push(' ');
                self.block(body, indent);
            }
            Stmt::Switch {
                value,
                cases,
                default,
                ..
            } => {
                self.out.push_str("switch ");
                self.condition(value, indent);
                self.out.push_str(" {\n");
                for c in cases {
                    self.out.push_str(&pad(indent));
                    self.out.push_str("case ");
                    for (i, p) in c.patterns.iter().enumerate() {
                        if i > 0 {
                            self.out.push_str(", ");
                        }
                        // A ternary has a `:` too.
                        self.expr(p, 1, indent);
                    }
                    self.out.push_str(":\n");
                    for s in &c.body {
                        self.stmt(s, indent + 1);
                    }
                }
                if let Some(body) = default {
                    self.out.push_str(&pad(indent));
                    self.out.push_str("default:\n");
                    for s in body {
                        self.stmt(s, indent + 1);
                    }
                }
                self.out.push_str(&pad(indent));
                self.out.push('}');
            }
            Stmt::Break { .. } => self.out.push_str("break"),
            Stmt::Continue { .. } => self.out.push_str("continue"),
            Stmt::Return { value, .. } => {
                self.out.push_str("return");
                if let Some(v) = value {
                    self.out.push(' ');
                    self.expr(v, 0, indent);
                }
            }
        }
        self.out.push('\n');
    }

    /// An expression before `{`: in parentheses if it holds a closure, which would take the block.
    fn condition(&mut self, e: &Expr, indent: usize) {
        let paren = has_closure(e);
        if paren {
            self.out.push('(');
        }
        self.expr(e, 0, indent);
        if paren {
            self.out.push(')');
        }
    }

    fn if_stmt(&mut self, cond: &Expr, then: &[Stmt], els: Option<&[Stmt]>, indent: usize) {
        self.out.push_str("if ");
        self.condition(cond, indent);
        self.out.push(' ');
        self.block(then, indent);
        if let Some(els) = els {
            self.out.push_str(" else ");
            match els {
                [Stmt::If { cond, then, els, .. }] => self.if_stmt(cond, then, els.as_deref(), indent),
                _ => self.block(els, indent),
            }
        }
    }

    /// A view and its modifiers, one per line.
    fn chain(&mut self, e: &Expr, indent: usize) {
        let mut mods = Vec::new();
        let mut base = e;
        loop {
            match &base.kind {
                ExprKind::Call {
                    callee,
                    args,
                    trailing,
                } if matches!(callee.kind, ExprKind::Member { .. }) => {
                    let ExprKind::Member { recv, name } = &callee.kind else {
                        unreachable!()
                    };
                    if !is_view_like(recv) {
                        break;
                    }
                    mods.push((name.as_str(), Some((args.as_slice(), trailing.as_ref()))));
                    base = recv;
                }
                ExprKind::Member { recv, name } if is_view_like(recv) => {
                    mods.push((name.as_str(), None));
                    base = recv;
                }
                _ => break,
            }
        }
        self.expr(base, 0, indent);
        for (name, call) in mods.into_iter().rev() {
            self.out.push('\n');
            self.out.push_str(&pad(indent + 1));
            let _ = write!(self.out, ".{name}");
            if let Some((args, trailing)) = call {
                self.call_rest(args, trailing, indent + 1);
            }
        }
    }

    fn call_rest(&mut self, args: &[Arg], trailing: Option<&Closure>, indent: usize) {
        if !args.is_empty() || trailing.is_none() {
            self.out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                if let Some(l) = &a.label {
                    let _ = write!(self.out, "{l}: ");
                }
                self.expr(&a.value, 0, indent);
            }
            self.out.push(')');
        }
        if let Some(c) = trailing {
            self.out.push_str(" {");
            if !c.params.is_empty() {
                let _ = write!(self.out, " {} in", c.params.join(", "));
            }
            self.out.push('\n');
            for s in c.body.iter() {
                self.stmt(s, indent + 1);
            }
            self.out.push_str(&pad(indent));
            self.out.push('}');
            if let Some(label) = &c.label {
                self.out.push_str(" label: {\n");
                for s in label.iter() {
                    self.stmt(s, indent + 1);
                }
                self.out.push_str(&pad(indent));
                self.out.push('}');
            }
        }
    }

    /// `min`: minimum precedence without parentheses.
    fn expr(&mut self, e: &Expr, min: u8, indent: usize) {
        match &e.kind {
            ExprKind::Nil => self.out.push_str("nil"),
            ExprKind::Dict(items) => {
                self.out.push('[');
                if items.is_empty() {
                    self.out.push(':');
                }
                for (i, (k, v)) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    // A ternary has a `:` too.
                    self.expr(k, 1, indent);
                    self.out.push_str(": ");
                    self.expr(v, 0, indent);
                }
                self.out.push(']');
            }
            ExprKind::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            ExprKind::Int(v) => {
                let _ = write!(self.out, "{v}");
            }
            ExprKind::Float(v) => self.out.push_str(&float_text(*v)),
            ExprKind::Str(parts) => {
                self.out.push('"');
                for p in parts {
                    match p {
                        StrPart::Text(t) => self.out.push_str(&escape(t)),
                        StrPart::Expr(e) => {
                            self.out.push_str("\\(");
                            self.expr(e, 0, indent);
                            self.out.push(')');
                        }
                    }
                }
                self.out.push('"');
            }
            ExprKind::Color(c) => self.out.push_str(&color_text(*c)),
            ExprKind::Ident(n) => self.out.push_str(n),
            ExprKind::Binding(n) => {
                self.out.push('$');
                self.out.push_str(n);
            }
            ExprKind::Symbol(n) => {
                let _ = write!(self.out, ".{n}");
            }
            ExprKind::Array(items) => {
                self.out.push('[');
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    self.expr(it, 0, indent);
                }
                self.out.push(']');
            }
            ExprKind::Record(fields) => {
                self.out.push_str("{ ");
                for (i, (n, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    let _ = write!(self.out, "{n}: ");
                    self.expr(v, 0, indent);
                }
                self.out.push_str(" }");
            }
            ExprKind::Index { recv, index } => {
                self.expr(recv, 8, indent);
                self.out.push('[');
                self.expr(index, 0, indent);
                self.out.push(']');
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let paren = min > 4;
                if paren {
                    self.out.push('(');
                }
                self.expr(lo, 5, indent);
                self.out.push_str(if *inclusive { "..." } else { "..<" });
                self.expr(hi, 5, indent);
                if paren {
                    self.out.push(')');
                }
            }
            ExprKind::Unary { op, expr } => {
                self.out.push_str(match op {
                    UnaryOp::Neg => "-",
                    UnaryOp::Not => "!",
                });
                self.expr(expr, 7, indent);
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let prec = op.precedence();
                let paren = prec < min;
                if paren {
                    self.out.push('(');
                }
                self.expr(lhs, prec, indent);
                let _ = write!(self.out, " {} ", op.text());
                self.expr(rhs, prec + 1, indent);
                if paren {
                    self.out.push(')');
                }
            }
            ExprKind::Ternary { cond, then, els } => {
                let paren = min > 0;
                if paren {
                    self.out.push('(');
                }
                self.expr(cond, 1, indent);
                self.out.push_str(" ? ");
                self.expr(then, 0, indent);
                self.out.push_str(" : ");
                self.expr(els, 0, indent);
                if paren {
                    self.out.push(')');
                }
            }
            ExprKind::Member { recv, name } => {
                self.expr(recv, 8, indent);
                let _ = write!(self.out, ".{name}");
            }
            ExprKind::Call {
                callee,
                args,
                trailing,
            } => {
                self.expr(callee, 8, indent);
                self.call_rest(args, trailing.as_ref(), indent);
            }
        }
    }
}

/// A view (or a modified view): its modifiers go to the next lines.
pub(crate) fn is_view_like(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(n) => n.chars().next().is_some_and(char::is_uppercase),
        ExprKind::Call { callee, .. } => is_view_like(callee),
        ExprKind::Member { recv, .. } => is_view_like(recv),
        _ => false,
    }
}

/// Whether a closure would open at the level of `e` (not inside parentheses or brackets).
fn has_closure(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call { callee, trailing, .. } => trailing.is_some() || has_closure(callee),
        ExprKind::Member { recv, .. } | ExprKind::Index { recv, .. } => has_closure(recv),
        ExprKind::Unary { expr, .. } => has_closure(expr),
        ExprKind::Binary { lhs, rhs, .. } => has_closure(lhs) || has_closure(rhs),
        ExprKind::Range { lo, hi, .. } => has_closure(lo) || has_closure(hi),
        ExprKind::Ternary { cond, then, els } => has_closure(cond) || has_closure(then) || has_closure(els),
        _ => false,
    }
}

pub(crate) fn escape(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn type_text(t: &TypeName) -> String {
    match t {
        TypeName::Named(n) => n.clone(),
        TypeName::Array(t) => format!("[{}]", type_text(t)),
        TypeName::Dict(k, v) => format!("[{}: {}]", type_text(k), type_text(v)),
        TypeName::Optional(t) => format!("{}?", type_text(t)),
    }
}

fn float_text(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    }
}

fn color_text(c: Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    let rgb = (b(c.r) << 16) | (b(c.g) << 8) | b(c.b);
    if c.a >= 1.0 {
        format!("#{rgb:06X}")
    } else {
        format!("#{rgb:06X}{:02X}", b(c.a))
    }
}
