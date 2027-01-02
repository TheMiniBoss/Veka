//! Opt-in design diagnostics for a single source file. Never execute user code.
use crate::{
    Diagnostic, Span,
    ast::{Arg, Expr, ExprKind as E, Stmt, StrPart},
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};
use veka_ui::{Radius, Spacing};

#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: &'static str,
    pub diagnostic: Diagnostic,
    /// UTF-8 bytes in the original buffer, suitable for a text selection.
    pub range: Range<usize>,
    pub replacement: Option<String>,
}

pub fn check(source: &str, allow: &[String]) -> Vec<Finding> {
    let mut locations = crate::lexer::Locations::default();
    let tokens = crate::lexer::scan(source, Span::START, Some(&mut locations));
    let (module, errors) = crate::parser::parse_tokens(tokens);
    if !errors.is_empty() {
        return vec![];
    }
    // Validate local expressions before proposing edits. Imports are resolved by
    // the host's normal program check and must never receive offsets in this file.
    let schema = veka_charts::schema::schema();
    let invalid: HashSet<_> = crate::typecheck::check(&module, &schema)
        .into_iter()
        .filter(Diagnostic::is_error)
        .map(|d| (d.span.line, d.span.col))
        .collect();
    let mut ignored = HashMap::new();
    if source.contains("veka:") {
        for (line, offset) in locations.comments {
            let comment = source[offset + 2..].lines().next().unwrap_or("").trim();
            if let Some(ids) = comment
                .strip_prefix("veka: allow(")
                .and_then(|s| s.strip_suffix(')'))
            {
                let before = source[..offset].rsplit('\n').next().unwrap_or("");
                let target = line + u32::from(before.trim().is_empty());
                ignored.insert(target, ids.split(',').map(str::trim).collect::<Vec<_>>());
            }
        }
    }
    let mut pass = Pass {
        allow,
        ignored,
        ranges: locations.ranges,
        invalid,
        out: vec![],
    };
    for body in module
        .views()
        .map(|v| &v.body)
        .chain(module.windows().map(|w| &w.body))
    {
        pass.block(body, &mut Screen::default());
    }
    pass.out.sort_by_key(|f| f.range.start);
    pass.out
}

struct Pass<'a> {
    allow: &'a [String],
    ignored: HashMap<u32, Vec<&'a str>>,
    ranges: HashMap<(u32, u32), Range<usize>>,
    out: Vec<Finding>,
    invalid: HashSet<(u32, u32)>,
}

#[derive(Default, Clone)]
struct Screen {
    prominent: bool,
    fonts: HashSet<String>,
    always: bool,
    accent: Option<String>,
    spectrum: Option<String>,
    celebrations: HashSet<String>,
    destructive: Option<Span>,
    cancel: bool,
    closes: bool,
    binding: Option<String>,
    toolbar: Option<usize>,
    /// Inside `.accessibilityLabel(…)`: the button has its name.
    named: bool,
}

impl Screen {
    /// Another way this screen can be: it has what either has.
    fn or(&mut self, other: Screen) {
        self.prominent |= other.prominent;
        self.always |= other.always;
        self.accent = self.accent.take().or(other.accent);
        self.spectrum = self.spectrum.take().or(other.spectrum);
        self.celebrations.extend(other.celebrations);
        self.destructive = self.destructive.or(other.destructive);
        self.cancel |= other.cancel;
        self.closes |= other.closes;
        self.toolbar = self.toolbar.max(other.toolbar);
        if other.fonts.len() > self.fonts.len() {
            self.fonts = other.fonts;
        }
    }
}

fn symbol(e: &Expr) -> Option<&str> {
    if let E::Symbol(name) = &e.kind {
        Some(name)
    } else {
        None
    }
}
fn arg<'a>(args: &'a [Arg], label: &str) -> Option<&'a Expr> {
    args.iter()
        .find(|a| a.label.as_deref() == Some(label))
        .map(|a| &a.value)
}
fn first(args: &[Arg]) -> Option<&Expr> {
    args.first().map(|a| &a.value)
}
fn text(e: &Expr) -> Option<&str> {
    if let E::Str(parts) = &e.kind {
        return match parts.as_slice() {
            [] => Some(""),
            [StrPart::Text(s)] => Some(s),
            _ => None,
        };
    }
    None
}
fn number(e: &Expr) -> Option<f64> {
    match e.kind {
        E::Int(i) => Some(i as f64),
        E::Float(n) => Some(n),
        _ => None,
    }
}
fn closes(body: &[Stmt], binding: &str) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Assign { target, value, .. } => {
            matches!(&target.kind, E::Ident(id) if id==binding) && matches!(value.kind, E::Bool(false))
        }
        Stmt::Expr(e) => {
            let E::Call { callee, .. } = &e.kind else {
                return false;
            };
            let E::Member { recv, name } = &callee.kind else {
                return false;
            };
            name == "toggle" && matches!(&recv.kind,E::Ident(id) if id==binding)
        }
        Stmt::If { then, els, .. } => {
            closes(then, binding) || els.as_ref().is_some_and(|b| closes(b, binding))
        }
        Stmt::Switch { cases, default, .. } => {
            cases.iter().any(|c| closes(&c.body, binding))
                || default.as_ref().is_some_and(|b| closes(b, binding))
        }
        _ => false,
    })
}

/// The views that say nothing by themselves: what is in them may.
const SILENT: &[&str] = &[
    "Canvas",
    "Capsule",
    "Circle",
    "Divider",
    "Ellipse",
    "ForEach",
    "GeometryReader",
    "Grid",
    "Group",
    "HStack",
    "Image",
    "Path",
    "Rectangle",
    "RoundedRectangle",
    "Spacer",
    "UnevenRoundedRectangle",
    "VStack",
    "ZStack",
];

/// Whether views may show a text: any view but the [`SILENT`] ones, or an `.accessibilityLabel`.
fn shows_text(body: &[Stmt]) -> bool {
    fn view(e: &Expr) -> bool {
        match &e.kind {
            E::Call { callee, trailing, .. } => {
                matches!(&callee.kind, E::Ident(n) if !SILENT.contains(&n.as_str()))
                    || matches!(&callee.kind, E::Member { recv, name } if name == "accessibilityLabel" || view(recv))
                    || trailing.as_ref().is_some_and(|c| shows_text(&c.body))
            }
            E::Member { recv, .. } => view(recv),
            E::Ternary { then, els, .. } => view(then) && view(els),
            _ => false,
        }
    }
    body.iter().any(|s| match s {
        Stmt::Expr(e) => view(e),
        Stmt::If { then, els, .. } => shows_text(then) || els.as_deref().is_some_and(shows_text),
        Stmt::Switch { cases, default, .. } => {
            cases.iter().any(|c| shows_text(&c.body)) || default.as_deref().is_some_and(shows_text)
        }
        _ => false,
    })
}

/// The name of a view, under its modifiers.
fn view_name(e: &Expr) -> Option<&str> {
    let E::Call { callee, .. } = &e.kind else {
        return None;
    };
    match &callee.kind {
        E::Ident(n) => Some(n),
        E::Member { recv, .. } => view_name(recv),
        _ => None,
    }
}

/// The call that makes a view, under its modifiers.
fn view_call(e: &Expr) -> Option<(&str, &Expr)> {
    let E::Call { callee, .. } = &e.kind else {
        return None;
    };
    match &callee.kind {
        E::Ident(n) => Some((n, e)),
        E::Member { recv, .. } => view_call(recv),
        _ => None,
    }
}

/// Where the views `wanted` picks are written, in `body`: of the branches of an `if`, the one with the most. `deep`
/// also looks in the stacks, but never in another `ForEach` nor in a menu, whose lines don't show.
fn places(body: &[Stmt], deep: bool, wanted: &dyn Fn(&str, &Expr) -> bool) -> Vec<Span> {
    let mut out = Vec::new();
    for stmt in body {
        match stmt {
            Stmt::Expr(e) => {
                let Some((name, call)) = view_call(e) else {
                    continue;
                };
                if wanted(name, call) {
                    out.push(call.span);
                } else if deep
                    && matches!(name, "HStack" | "VStack" | "ZStack" | "Group" | "GroupBox")
                    && let E::Call {
                        trailing: Some(c), ..
                    } = &call.kind
                {
                    out.extend(places(&c.body, deep, wanted));
                }
            }
            Stmt::If { then, els, .. } => {
                let a = places(then, deep, wanted);
                let b = els.as_ref().map_or_else(Vec::new, |b| places(b, deep, wanted));
                out.extend(if b.len() > a.len() { b } else { a });
            }
            Stmt::Switch { cases, default, .. } => {
                let bodies = cases.iter().map(|c| &c.body).chain(default);
                out.extend(
                    bodies
                        .map(|b| places(b, deep, wanted))
                        .max_by_key(Vec::len)
                        .unwrap_or_default(),
                );
            }
            _ => {}
        }
    }
    out
}

/// A button whose title is a word: not a symbol, nor the key of a calculator.
fn word_button(name: &str, call: &Expr) -> bool {
    let E::Call { args, .. } = &call.kind else {
        return false;
    };
    name == "Button"
        && arg(args, "systemImage").is_none()
        && args
            .first()
            .filter(|a| matches!(a.label.as_deref(), None | Some("title")))
            .and_then(|a| text(&a.value))
            .is_some_and(|t| t.chars().count() > 2)
}

fn divider(name: &str, _: &Expr) -> bool {
    name == "Divider"
}

/// `.gray`, or `.gray.opacity(0.2)`.
fn plain_gray(e: &Expr) -> bool {
    match &e.kind {
        E::Symbol(n) => n.eq_ignore_ascii_case("gray"),
        E::Member { recv, .. } => plain_gray(recv),
        E::Call { callee, .. } => plain_gray(callee),
        _ => false,
    }
}

fn status_shape(e: &Expr) -> bool {
    let E::Call { callee, .. } = &e.kind else {
        return false;
    };
    matches!(&callee.kind,E::Ident(n) if matches!(n.as_str(),"Circle"|"Rectangle"|"Capsule"))
}

impl Pass<'_> {
    fn warn(&mut self, rule: &'static str, span: Span, message: &str, replace: Option<&str>) {
        if self.allow.iter().any(|id| id == rule)
            || self
                .ignored
                .get(&span.line)
                .is_some_and(|ids| ids.contains(&rule))
        {
            return;
        }
        let Some(range) = self.ranges.get(&(span.line, span.col)).cloned() else {
            return;
        };
        let replacement = replace
            .filter(|_| !self.invalid.contains(&(span.line, span.col)))
            .map(|s| format!(".{s}"));
        let diagnostic = Diagnostic::warning(span, format!("{rule} {message}"));
        self.out.push(Finding {
            rule,
            diagnostic,
            range,
            replacement,
        });
    }

    fn block(&mut self, body: &[Stmt], screen: &mut Screen) {
        for stmt in body {
            match stmt {
                Stmt::Expr(e) => self.expr(e, screen, false),
                Stmt::If { then, els, .. } => {
                    // Mutually exclusive alternatives never compete with each other.
                    let mut other = screen.clone();
                    self.block(then, screen);
                    if let Some(els) = els {
                        self.block(els, &mut other);
                    }
                    screen.or(other);
                }
                Stmt::Switch { cases, default, .. } => {
                    let before = screen.clone();
                    for body in cases.iter().map(|c| &c.body).chain(default) {
                        let mut other = before.clone();
                        self.block(body, &mut other);
                        screen.or(other);
                    }
                }
                _ => {}
            }
        }
    }

    /// What makes a screen look like an old form: buttons on every row, walls of buttons, lines everywhere.
    fn dated(&mut self, name: &str, body: &[Stmt]) {
        match name {
            "ForEach" => {
                if let Some(&at) = places(body, true, &word_button).get(1) {
                    self.warn(
                        "VG-MODERN-03",
                        at,
                        "Repeated buttons look dated. Open the row with a click and put its actions in .contextMenu or a … Menu.",
                        None,
                    );
                }
                if let Some(&at) = places(body, true, &divider).first() {
                    self.warn(
                        "VG-MODERN-05",
                        at,
                        "A line under every row looks dated. Separate the rows with space.",
                        None,
                    );
                }
            }
            "HStack" => {
                if let Some(&at) = places(body, false, &word_button).get(3) {
                    self.warn(
                        "VG-MODERN-04",
                        at,
                        "A wall of buttons looks dated. Keep the main action and move the others to the toolbar or a menu.",
                        None,
                    );
                }
            }
            "VStack" => {
                if let Some(&at) = places(body, false, &divider).get(2) {
                    self.warn(
                        "VG-MODERN-05",
                        at,
                        "A screen cut by lines looks dated. Group with space and tiles.",
                        None,
                    );
                }
            }
            _ => {}
        }
    }

    fn expr(&mut self, e: &Expr, s: &mut Screen, emphasized: bool) {
        // Animation chains accept both .repeatForever and .repeatForever().
        if let E::Member { recv, name } = &e.kind {
            if name == "repeatForever" {
                self.warn(
                    "VG-MOTION-01",
                    e.span,
                    "Stop looping motion when work ends. Keep idle content still.",
                    None,
                );
            }
            self.expr(recv, s, emphasized);
            return;
        }
        let E::Call {
            callee,
            args,
            trailing,
        } = &e.kind
        else {
            return;
        };
        let (name, recv) = match &callee.kind {
            E::Ident(n) | E::Symbol(n) => (n.as_str(), None),
            E::Member { recv, name } => (name.as_str(), Some(recv.as_ref())),
            _ => return,
        };
        let at = callee.span;
        let value = first(args).and_then(symbol);
        let prominent = name == "buttonStyle" && value == Some("prominent");
        let primary = name == "Button" && arg(args, "role").and_then(symbol) == Some("primary");
        if (prominent || primary) && !emphasized && std::mem::replace(&mut s.prominent, true) {
            self.warn(
                "VG-BUTTON-01",
                at,
                "Keep one prominent action in this screen or sheet.",
                None,
            );
        }
        if let Some(base) = recv {
            let named = s.named;
            s.named |= name == "accessibilityLabel";
            self.expr(base, s, emphasized || prominent);
            s.named = named;
        }
        for a in args {
            let label = a.label.as_deref();
            let v = &a.value;
            let spacing = match name {
                "padding" => matches!(label, None | Some("all" | "horizontal" | "vertical")),
                "VStack" | "HStack" | "LazyVStack" | "LazyHStack" | "OverflowStack" => {
                    label.is_none() || label == Some("spacing")
                }
                "Grid" | "LazyVGrid" => matches!(
                    label,
                    Some("spacing" | "columnSpacing" | "horizontalSpacing" | "verticalSpacing")
                ),
                _ => false,
            };
            let radius = matches!(
                (name, label),
                ("cornerRadius", None | Some("radius")) | ("RoundedRectangle", None | Some("cornerRadius"))
            );
            if let Some(n) = number(v) {
                // No distance, a tile of a mosaic and the one giant text of a screen have no token.
                if (spacing && n == 0.0) || (radius && n > 16.0) {
                } else if spacing || radius {
                    let key = if spacing {
                        Spacing::ALL
                            .iter()
                            .find(|t| t.fallback() as f64 == n)
                            .map(|t| t.key())
                    } else {
                        Radius::ALL
                            .iter()
                            .find(|t| t.fallback() as f64 == n)
                            .map(|t| t.key())
                    };
                    let token = key.and_then(|k| k.split_once('.').map(|(_, n)| n));
                    let family = if spacing { "spacing" } else { "radius" };
                    let msg = token.map_or_else(
                        || format!("Choose a {family} token for this distance."),
                        |t| format!("Use .{t} for this {family}."),
                    );
                    self.warn(
                        if spacing { "VG-SPACING-01" } else { "VG-RADIUS-01" },
                        v.span,
                        &msg,
                        token,
                    );
                } else if name == "font" && matches!(label, None | Some("size")) && n < 40.0 {
                    self.warn(
                        "VG-TYPE-01",
                        v.span,
                        "Choose a semantic text style for this size.",
                        None,
                    );
                }
            }
            if matches!(v.kind, E::Color(_))
                && matches!(
                    name,
                    "foregroundStyle" | "tint" | "fill" | "stroke" | "background" | "accentColor"
                )
            {
                self.warn(
                    "VG-COLOR-04",
                    v.span,
                    "Use a Colora color role or theme token.",
                    None,
                );
            }
            if name == "abstractWaves"
                && matches!(label, Some("palette" | "spectrum"))
                && let Some(palette) = symbol(v)
                && s.spectrum.get_or_insert_with(|| palette.into()) != palette
            {
                self.warn("VG-COLOR-02", v.span, "Use one spectrum for the app.", None);
            }
            if name == "abstractWaves"
                && label == Some("chroma")
                && symbol(v) == Some("always")
                && !emphasized
                && std::mem::replace(&mut s.always, true)
            {
                self.warn(
                    "VG-COLOR-01",
                    v.span,
                    "Use focus chroma for secondary surfaces in balanced layouts.",
                    None,
                );
            }
            if matches!(
                name,
                "material"
                    | "materialGroup"
                    | "animation"
                    | "symbolEffect"
                    | "repeatForever"
                    | "linear"
                    | "easeInOut"
            ) {
                self.expr(v, s, emphasized);
            }
        }
        if name == "font"
            && let Some(style) = value
            && s.fonts.insert(style.into())
            && s.fonts.len() == 4
        {
            self.warn("VG-TYPE-02", at, "Try three text levels in this view.", None);
        }
        if name == "tint"
            && let Some(tint) = value
            && !matches!(
                tint,
                "success" | "warning" | "danger" | "Success" | "Warning" | "Danger"
            )
            && s.accent.get_or_insert_with(|| tint.into()) != tint
        {
            self.warn(
                "VG-COLOR-02",
                at,
                "Keep one accent across related controls.",
                None,
            );
        }
        if name == "fill"
            && matches!(
                value,
                Some("success" | "warning" | "danger" | "Success" | "Warning" | "Danger")
            )
            && recv.is_some_and(status_shape)
        {
            self.warn(
                "VG-COLOR-03",
                at,
                "Check that this status marker has a label or symbol.",
                None,
            );
        }
        if name == "symbolEffect"
            && value == Some("bounce")
            && let Some(trigger) = arg(args, "value")
            && !s.celebrations.insert(crate::print_expr(trigger))
        {
            self.warn(
                "VG-MOTION-02",
                at,
                "Use a single celebration for this change.",
                None,
            );
        }
        if name == "ignoreReduceMotion" {
            self.warn(
                "VG-MOTION-03",
                at,
                "Keep feedback usable with reduced motion.",
                None,
            );
        }
        if name == "repeatForever"
            || (name == "symbolEffect"
                && arg(args, "value").is_none()
                && arg(args, "isActive").is_none()
                && arg(args, "repeatCount").is_none()
                && matches!(value, Some("bounce" | "rotate" | "pulse" | "wiggle" | "breathe")))
        {
            self.warn(
                "VG-MOTION-01",
                at,
                "Stop looping motion when work ends. Keep idle content still.",
                None,
            );
        }
        if name == "background"
            && first(args).is_some_and(plain_gray)
            && recv
                .and_then(view_name)
                .is_some_and(|n| matches!(n, "VStack" | "HStack" | "ZStack"))
        {
            self.warn(
                "VG-MODERN-06",
                at,
                "A flat gray box looks dated. Lay this group on .material(.panel) or on a color of your theme.",
                None,
            );
        }
        if matches!(name, "backdropBlur" | "backdropEffect" | "backdropEffectGroup")
            || recv.is_some_and(|r| matches!(&r.kind, E::Ident(n) if n == "glass"))
        {
            self.warn(
                "VG-MODERN-09",
                at,
                "Abstract Waves is the look of a Veka app. Use .material(.panel) or .material(.abstractWaves()), unless another look was asked for.",
                None,
            );
        }
        let body = trailing.as_ref().map_or(&[][..], |c| c.body.as_slice());
        self.dated(name, body);
        if name == "Button" {
            let role = arg(args, "role").and_then(symbol);
            if role == Some("destructive") {
                s.destructive = Some(at)
            }
            if role == Some("cancel") {
                s.cancel = true;
            }
            let title =
                arg(args, "title").or_else(|| args.first().filter(|a| a.label.is_none()).map(|a| &a.value));
            if let Some(label) = trailing.as_ref().and_then(|c| c.label.as_deref()) {
                // Its own drawing: a text in it, or `.accessibilityLabel`, names it.
                if !s.named && !shows_text(label) {
                    self.warn(
                        "VG-BUTTON-02",
                        at,
                        "Give this button a meaningful text label, or an `.accessibilityLabel`.",
                        None,
                    );
                }
                self.block(label, s);
            } else if title.is_none() || title.and_then(text).is_some_and(|t| t.trim().is_empty()) {
                self.warn(
                    "VG-BUTTON-02",
                    at,
                    "Give this button a meaningful text label.",
                    None,
                );
            } else if title.and_then(text).is_some_and(|t| {
                matches!(
                    t.trim().to_ascii_lowercase().as_str(),
                    "ok" | "yes" | "no" | "oui" | "non"
                )
            }) {
                self.warn(
                    "VG-WRITING-01",
                    at,
                    "Name the action with a verb, such as Save.",
                    None,
                );
            }
            if let Some(binding) = &s.binding {
                s.closes |= closes(body, binding);
            }
            if let Some(count) = &mut s.toolbar {
                *count += 1;
                if *count == 6 {
                    self.warn(
                        "VG-TOOLBAR-01",
                        at,
                        "Move occasional commands into an overflow menu.",
                        None,
                    );
                }
            }
            return;
        }
        match name {
            "alert" | "confirmationDialog" | "sheet" | "popover" | "Menu" | "contextMenu" => {
                let mut panel = Screen::default();
                if name == "sheet"
                    && let Some(Expr {
                        kind: E::Binding(id), ..
                    }) = arg(args, "isPresented").or_else(|| first(args))
                {
                    panel.binding = Some(id.clone());
                }
                self.block(body, &mut panel);
                if matches!(name, "alert" | "confirmationDialog")
                    && let Some(span) = panel.destructive
                    && !panel.cancel
                {
                    self.warn(
                        "VG-ALERT-02",
                        span,
                        "Add a Cancel button with role .cancel.",
                        None,
                    );
                }
                if name == "sheet" && panel.binding.is_some() && !panel.closes {
                    self.warn(
                        "VG-SHEET-01",
                        at,
                        "Provide a visible button that dismisses this sheet.",
                        None,
                    );
                }
            }
            "TabView" => {
                for tab in body {
                    self.block(std::slice::from_ref(tab), &mut Screen::default());
                }
            }
            "toolbar" => {
                let old = s.toolbar.replace(0);
                self.block(body, s);
                s.toolbar = old;
            }
            _ => self.block(body, s),
        }
    }
}
