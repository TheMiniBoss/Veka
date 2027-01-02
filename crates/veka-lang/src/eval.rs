//! The interpreter: a `.vk` view is a composed view of Veka whose body walks the tree of the file. The schema
//! builds the views, and the actions become `Action`s.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::rc::Rc;
use std::sync::Arc;

use veka_colora::{Paint, Theme, Token};
use veka_ui::schema::{Children, EntryKind, Params, Schema, Value, ValueType};
use veka_ui::{Action, Element, Key, State, TimelineState, with_animation};

pub(crate) use crate::ast::*;
use crate::value::{Sym, Val, gradient, to_animation, to_paint, to_param};
use crate::{Diagnostic, Span};

pub(crate) type Vars = HashMap<String, Val, BuildHasherDefault<FxHasher>>;

/// Evaluated arguments: on the stack up to 4.
type ArgVals = smallvec::SmallVec<[(Option<String>, Val); 4]>;

type R<T> = Result<T, Diagnostic>;

/// The last results of a pure function, at a call site: by exact arguments. Small and bounded: past that, it
/// starts again from an empty table.
#[derive(Default)]
pub(crate) struct Memo {
    map: HashMap<[ArgKey; MEMO_ARGS], Val, BuildHasherDefault<FxHasher>>,
}

const MEMO_MAX: usize = 4096;
/// Past 4 arguments, nothing is remembered (the key stays on the stack).
const MEMO_ARGS: usize = 4;

impl Memo {
    fn key(args: &[(Option<String>, Val)]) -> Option<[ArgKey; MEMO_ARGS]> {
        if args.len() > MEMO_ARGS {
            return None;
        }
        let mut key = [const { ArgKey::Unit }; MEMO_ARGS];
        for (k, (_, v)) in key.iter_mut().zip(args) {
            *k = ArgKey::of(v)?;
        }
        Some(key)
    }
}

/// An argument compared bit by bit (floats by their bits: `0.1 + 0.2` is not `0.3`).
#[derive(Clone, PartialEq, Eq, Hash)]
enum ArgKey {
    Unit,
    Bool(bool),
    Int(i64),
    Float(u64),
    Str(Rc<str>),
}

impl ArgKey {
    fn of(v: &Val) -> Option<ArgKey> {
        Some(match v {
            Val::Unit => ArgKey::Unit,
            Val::Bool(b) => ArgKey::Bool(*b),
            Val::Int(i) => ArgKey::Int(*i),
            Val::Float(f) => ArgKey::Float(f.to_bits()),
            Val::Str(s) => ArgKey::Str(s.clone()),
            _ => return None,
        })
    }
}

/// What a called name stands for (kept per call site).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Callee {
    /// A function of the file; `pure`: it can be remembered.
    Func { pure: bool },
    /// A function of the view or of the class around.
    Method,
    /// A base function (or an error, reported at each call).
    Other,
}

/// A constant expression: literals, symbols, and what combines only them (operations, pure functions of the
/// file, base functions). No name is read in it: a variable can hide anything.
fn is_const(module: &Module, e: &Expr) -> bool {
    let k = |e: &Expr| is_const(module, e);
    if is_translated(e) {
        return false;
    }
    match &e.kind {
        ExprKind::Nil
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Color(_)
        | ExprKind::Symbol(_) => true,
        ExprKind::Dict(items) => items.iter().all(|(a, b)| k(a) && k(b)),
        ExprKind::Ident(_) | ExprKind::Binding(_) => false,
        ExprKind::Str(parts) => parts.iter().all(|p| match p {
            StrPart::Text(_) => true,
            StrPart::Expr(e) => k(e),
        }),
        ExprKind::Array(items) => items.iter().all(k),
        ExprKind::Record(fields) => fields.iter().all(|(_, e)| k(e)),
        ExprKind::Index { recv, index } => k(recv) && k(index),
        ExprKind::Range { lo, hi, .. } => k(lo) && k(hi),
        ExprKind::Unary { expr, .. } => k(expr),
        ExprKind::Binary { lhs, rhs, .. } => k(lhs) && k(rhs),
        ExprKind::Ternary { cond, then, els } => k(cond) && k(then) && k(els),
        ExprKind::Member { recv, .. } => k(recv),
        ExprKind::Call {
            callee,
            args,
            trailing,
        } => {
            trailing.is_none()
                && args.iter().all(|a| k(&a.value))
                && match &callee.kind {
                    ExprKind::Symbol(_) => true,
                    ExprKind::Member { recv, .. } => k(recv),
                    ExprKind::Ident(n) => match module.func(n) {
                        Some(f) => func_is_pure(module, f, 0),
                        // The system (files, dialogs, `launchFiles()`) changes outside the file. A class
                        // gives a new object at each call.
                        None => {
                            module.timeline(n).is_none()
                                && module.class(n).is_none()
                                && n != "model"
                                && !is_system(n)
                                && !is_method(module, n)
                        }
                    },
                    _ => false,
                }
        }
    }
}

/// Whether a view or a class of the file has a function `name`.
fn is_method(module: &Module, name: &str) -> bool {
    module.views().any(|v| v.funcs.iter().any(|f| f.name == name))
        || module.classes().any(|c| c.funcs.iter().any(|f| f.name == name))
}

/// `prefix.Name`: a view of a plugin (a capital letter after a plugin's prefix).
fn is_plugin_view_name(recv: &Expr, name: &str) -> bool {
    matches!(&recv.kind, ExprKind::Ident(p)
        if name.starts_with(|c: char| c.is_ascii_uppercase()) && crate::is_plugin_prefix(p))
}

/// The prefix of the environment and preference keys of `.vk` (apart from those of the host).
pub(crate) const ENV_PREFIX: &str = "vk:";
/// The value of `@Environment(\.undoManager) var undo`: the history of the window (or of the part of it
/// under `.undo_manager`), found when it is used.
pub(crate) const UNDO_MANAGER: &str = "\u{0}UndoManager";

/// The language of the view being evaluated (its locale and string table), kept for its actions: a text
/// that an action writes is translated as the view's own texts are.
#[derive(Clone)]
pub(crate) struct Language {
    locale: Option<veka_ui::Locale>,
    table: Option<Rc<str>>,
}

impl Language {
    pub(crate) fn of_the_view() -> Self {
        Language {
            locale: veka_ui::Environment::get::<veka_ui::LocaleKey>(),
            table: veka_ui::Environment::get::<veka_ui::StringTableKey>(),
        }
    }

    fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        veka_ui::with_language(self.locale.clone(), self.table.clone(), f)
    }
}

/// The preference of a subtree: the last value given in it (`Void` when none is).
fn last_value() -> veka_ui::views::Reducer {
    veka_ui::views::Reducer {
        reduce: Rc::new(|values| {
            let last = values
                .iter()
                .rev()
                .find_map(|v| v.downcast_ref::<Val>().filter(|v| **v != Val::Unit).cloned());
            Rc::new(last.unwrap_or_default())
        }),
        same: Rc::new(|a, b| match (a.downcast_ref::<Val>(), b.downcast_ref::<Val>()) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }),
    }
}

/// The modifiers of shared data: models in the environment and preferences.
pub(crate) const DATA_MODIFIERS: &[&str] = &[
    "environment",
    "preference",
    "onPreferenceChange",
    "overlayPreferenceValue",
    "backgroundPreferenceValue",
];

/// A system function or `source(…)`: their result depends on the disk or the host, never constant.
fn is_system(n: &str) -> bool {
    n == "source" || n == "screens" || SYSTEM_FNS.contains(&n) || EFFECT_FNS.contains(&n)
}

/// The built-in functions that act, or read what changes outside the file: each call runs again, even
/// with constant arguments (never computed once and kept).
const EFFECT_FNS: &[&str] = &[
    "openURL",
    "postNotification",
    "requestNotificationAuthorization",
    "setClipboard",
    "setClipboardText",
    "clipboardText",
    "clipboardData",
    "clipboardHas",
    "registerFont",
    "mergeFont",
    "cancelDrag",
    "openContextMenu",
    "donateTipEvent",
    "invalidateTip",
    "resetTips",
    "showAllTipsForTesting",
    "setTipFrequency",
];

/// A text read from the string catalogs in the language of the view (`String(localized:)`, and an
/// interpolation in an app that has catalogs): it changes with the language, so it is never kept.
fn is_translated(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Call { callee, args, .. } => {
            matches!(&callee.kind, ExprKind::Ident(n) if n == "String")
                && args
                    .first()
                    .is_some_and(|a| a.label.as_deref() == Some("localized"))
        }
        ExprKind::Str(parts) => {
            veka_ui::has_string_catalogs() && parts.iter().any(|p| matches!(p, StrPart::Expr(_)))
        }
        _ => false,
    }
}

/// A function is pure if neither it nor those it calls read `model` (the host's data, which change). The rest
/// of what it sees (parameters, `let`, themes, `pi`) is fixed.
fn func_is_pure(module: &Module, f: &FuncDecl, depth: u32) -> bool {
    fn expr(module: &Module, e: &Expr, depth: u32) -> bool {
        let all = |es: &mut dyn Iterator<Item = &Expr>| {
            let mut ok = true;
            for e in es {
                ok &= expr(module, e, depth);
            }
            ok
        };
        if is_translated(e) {
            return false;
        }
        match &e.kind {
            // `model`: the host's data; a plugin's prefix: its functions answer from outside the file.
            ExprKind::Ident(n) => {
                n != "model" && !EFFECT_FNS.contains(&n.as_str()) && !crate::is_plugin_prefix(n)
            }
            // A function receives no view state.
            ExprKind::Binding(_) => false,
            ExprKind::Dict(items) => all(&mut items.iter().flat_map(|(k, v)| [k, v])),
            ExprKind::Nil
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Color(_)
            | ExprKind::Symbol(_) => true,
            ExprKind::Str(parts) => parts.iter().all(|p| match p {
                StrPart::Text(_) => true,
                StrPart::Expr(e) => expr(module, e, depth),
            }),
            ExprKind::Array(items) => all(&mut items.iter()),
            ExprKind::Record(fields) => all(&mut fields.iter().map(|(_, e)| e)),
            ExprKind::Index { recv, index } => expr(module, recv, depth) && expr(module, index, depth),
            ExprKind::Range { lo, hi, .. } => expr(module, lo, depth) && expr(module, hi, depth),
            ExprKind::Unary { expr: x, .. } => expr(module, x, depth),
            ExprKind::Binary { lhs, rhs, .. } => expr(module, lhs, depth) && expr(module, rhs, depth),
            ExprKind::Ternary { cond, then, els } => {
                expr(module, cond, depth) && expr(module, then, depth) && expr(module, els, depth)
            }
            ExprKind::Member { recv, .. } => expr(module, recv, depth),
            ExprKind::Call {
                callee,
                args,
                trailing,
            } => {
                if trailing.is_some() {
                    return false;
                }
                let callee_ok = match &callee.kind {
                    ExprKind::Ident(n) => match module.func(n) {
                        Some(g) => func_is_pure(module, g, depth + 1),
                        None => n != "model" && !is_system(n) && module.class(n).is_none(),
                    },
                    _ => expr(module, callee, depth),
                };
                callee_ok && all(&mut args.iter().map(|a| &a.value))
            }
        }
    }
    // A deep recursion: it is not remembered (the real error comes when it runs).
    if depth > 16 {
        return false;
    }
    fn stmts(module: &Module, body: &[Stmt], depth: u32) -> bool {
        let value = |e: &Expr| expr(module, e, depth);
        let block = |b: &[Stmt]| stmts(module, b, depth);
        body.iter().all(|st| match st {
            Stmt::Let { value: v, .. } | Stmt::Var { value: v, .. } | Stmt::Expr(v) => value(v),
            Stmt::If { cond, then, els, .. } => {
                value(cond) && block(then) && els.as_deref().is_none_or(block)
            }
            Stmt::Assign { target, value: v, .. } => value(target) && value(v),
            Stmt::For { seq: e, body, .. } | Stmt::While { cond: e, body, .. } => value(e) && block(body),
            Stmt::Switch {
                value: v,
                cases,
                default,
                ..
            } => {
                value(v)
                    && cases
                        .iter()
                        .all(|c| c.patterns.iter().all(value) && block(&c.body))
                    && default.as_deref().is_none_or(block)
            }
            Stmt::Return { value: v, .. } => v.as_ref().is_none_or(value),
            Stmt::Break { .. } | Stmt::Continue { .. } => true,
            Stmt::Emit { .. } => false,
        })
    }
    stmts(module, &f.body, depth)
}

/// A fast hash (rustc's): the keys are small and do not come from outside.
#[derive(Default)]
pub(crate) struct FxHasher(u64);

impl std::hash::Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().expect("8 bytes")));
        }
        for &b in chunks.remainder() {
            self.add(u64::from(b));
        }
    }
    fn write_u8(&mut self, i: u8) {
        self.add(u64::from(i));
    }
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    fn write_i64(&mut self, i: i64) {
        self.add(i as u64);
    }
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

impl FxHasher {
    fn add(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

/// What the evaluation shares: the file, the schema, the built themes.
pub(crate) struct Shared {
    pub module: Rc<Module>,
    pub schema: Rc<Schema>,
    pub themes: HashMap<String, Arc<Theme>>,
    /// Reads the `import`s and the `source(…)`s.
    pub loader: Option<Rc<crate::program::Loader>>,
    /// The texts already read by `source(…)` (read again at the next reload).
    pub sources: RefCell<HashMap<String, Result<Rc<str>, String>>>,
    /// The views written in the file itself (not imported), whose views carry the place of their
    /// declaration when `marks` is on (a preview where declarations are picked).
    pub own_views: std::collections::HashSet<String>,
    pub marks: std::cell::Cell<bool>,
}

impl Shared {
    /// `source("x.vk")`: the text of a file, read by the loader of the imports.
    pub(crate) fn source(&self, path: &str) -> Result<Rc<str>, String> {
        if let Some(r) = self.sources.borrow().get(path) {
            return r.clone();
        }
        let r = match &self.loader {
            Some(load) => load(path).map(Rc::from),
            None => Err("this host does not read files".to_string()),
        };
        self.sources.borrow_mut().insert(path.to_string(), r.clone());
        r
    }
}

/// An event callback (`.on(buy) { price in … }`).
pub(crate) type Handler = Rc<dyn Fn(Val)>;

/// The callbacks given to a view (`.on(event) { … }`), by event. Shared with the contexts of the view: they
/// change without evaluating it again.
pub(crate) type Handlers = Rc<RefCell<HashMap<String, Handler>>>;

/// What the host shares with all the views: its data and its event callback.
#[derive(Default)]
pub(crate) struct Host {
    pub model: RefCell<Val>,
    /// The system functions (files, dialogs), given by the host; absent in the core without an OS.
    pub system: RefCell<Option<Rc<dyn crate::System>>>,
    /// The folder of the file, given to the views of plugins (`System::view_in`).
    pub source_dir: RefCell<Option<std::path::PathBuf>>,
    #[allow(clippy::type_complexity)]
    pub on_event: RefCell<Option<Rc<dyn Fn(&str, &str, &Val)>>>,
}

impl Host {
    /// The functions of the host. What they return changes without Veka knowing: the view that asks for them
    /// is always evaluated again with the view around it.
    fn system(&self) -> Option<Rc<dyn crate::System>> {
        veka_ui::reads_outside();
        self.system.borrow().clone()
    }
}

/// The content of a `@Slot`, evaluated where the caller is.
#[derive(Clone)]
pub(crate) enum SlotVal {
    Body(Box<Cx>, Rc<Vec<Stmt>>),
    Expr(Box<Cx>, Rc<Expr>),
}

/// What the caller gives to a view of the file.
#[derive(Clone, Default)]
pub(crate) struct Instance {
    pub params: Vars,
    pub slots: HashMap<String, SlotVal>,
    pub handlers: Handlers,
}

impl Instance {
    /// A view made from `new` shows the same as the one made from `self`, which takes its callbacks.
    pub fn same(&self, new: &Self) -> bool {
        // What a slot shows comes from the view that gives it.
        let same = self.slots.is_empty()
            && new.slots.is_empty()
            && self.params.len() == new.params.len()
            && self
                .params
                .iter()
                .all(|(k, v)| new.params.get(k).is_some_and(|n| v.shows_same(n)))
            && {
                let (a, b) = (self.handlers.borrow(), new.handlers.borrow());
                a.len() == b.len() && a.keys().all(|k| b.contains_key(k))
            };
        // Copied, as `new` may be shown at several places.
        if same && !Rc::ptr_eq(&self.handlers, &new.handlers) {
            let handlers = new.handlers.borrow().clone();
            self.handlers.replace(handlers);
        }
        same
    }
}

/// Builds a view of the file.
pub(crate) type ViewFn = Rc<dyn Fn(&str, Instance) -> Element>;

/// The `.onTimelineEvent` callbacks noted during an evaluation: `(timeline, event, callback)`.
pub(crate) type TimelineHandlers = Rc<RefCell<Vec<(TimelineState, Option<String>, Handler)>>>;

/// The evaluation context of a view (or of an action).
#[derive(Clone)]
pub(crate) struct Cx {
    pub shared: Rc<Shared>,
    /// The states of the view (absent while their initial values are computed).
    pub vars: Option<State<Vars>>,
    /// The states already computed during the initialization.
    pub pre: Rc<Vars>,
    /// `let`, parameters of `ForEach` and of closures, timelines and clocks.
    pub locals: Vec<(Rc<str>, Val)>,
    /// The views of the file, to build some from a body.
    pub views: ViewFn,
    pub host: Rc<Host>,
    /// The view being evaluated (for `emit`).
    pub view: Rc<str>,
    pub params: Rc<Vars>,
    pub slots: Rc<HashMap<String, SlotVal>>,
    pub handlers: Handlers,
    pub tl_handlers: TimelineHandlers,
    /// Depth of the function calls (against endless recursion).
    pub depth: u32,
    /// `.phaseAnimator(…) { content, phase in content.… }`: the view named by the closure's first parameter.
    pub content_view: Option<(Rc<str>, Element)>,
    /// The language of the view (`None` outside a view), for the closures that run later.
    pub language: Option<Language>,
    /// The `var`s among the locals: the others do not change.
    pub muts: Vec<Mutable>,
    /// How many locals come first that the whole view sees: its timelines and clocks.
    pub view_locals: usize,
    /// The object whose function runs.
    pub object: Option<crate::Obj>,
    /// Whether an action runs: a view does not change its states while it is described.
    pub acting: bool,
}

/// A `var` of an action or of a function.
#[derive(Clone)]
pub(crate) struct Mutable {
    /// Its place in the locals.
    at: usize,
    optional: bool,
}

impl Cx {
    /// Runs the statements of a closure that runs later (an action, `.onChange`, a gesture), in the language
    /// of its view.
    fn act(&mut self, stmts: &[Stmt]) -> R<()> {
        self.acting = true;
        match self.language.clone() {
            Some(language) => language.run(|| self.exec(stmts)),
            None => self.exec(stmts),
        }
    }
}

impl Cx {
    /// A context without a view (themes, initial values).
    pub fn root(shared: Rc<Shared>, host: Rc<Host>, views: ViewFn) -> Self {
        Self::bare(shared, host, views, Rc::new(RefCell::new(Vec::new())))
    }

    /// As [`root`](Self::root), with a given list of timeline callbacks.
    fn bare(shared: Rc<Shared>, host: Rc<Host>, views: ViewFn, tl_handlers: TimelineHandlers) -> Self {
        // The empty parts are shared: a function call (often, at each frame) does not allocate.
        struct Empty {
            vars: Rc<Vars>,
            name: Rc<str>,
            slots: Rc<HashMap<String, SlotVal>>,
            handlers: Handlers,
        }
        thread_local! {
            static EMPTY: Empty = Empty {
                vars: Rc::new(Vars::default()),
                name: Rc::from(""),
                slots: Rc::new(HashMap::new()),
                handlers: Handlers::default(),
            };
        }
        let (vars, name, slots, handlers) = EMPTY.with(|e| {
            (
                e.vars.clone(),
                e.name.clone(),
                e.slots.clone(),
                e.handlers.clone(),
            )
        });
        Cx {
            shared,
            vars: None,
            pre: vars.clone(),
            locals: Vec::new(),
            views,
            host,
            view: name,
            params: vars,
            slots,
            handlers,
            tl_handlers,
            depth: 0,
            content_view: None,
            language: None,
            muts: Vec::new(),
            view_locals: 0,
            object: None,
            acting: false,
        }
    }
}

/// How the expressions of a block are run.
enum How<'a, 'g> {
    /// In an action: each one acts.
    Action,
    /// In a function or a closure that gives a value: the last one is its value.
    Value,
    /// In a `Canvas`: each one draws.
    Canvas(&'a mut veka_ui::views::GraphicsContext<'g>),
}

/// What comes after a statement.
enum Flow {
    /// The next one; with the value of this one, if it has one.
    Next(Option<Val>),
    Break,
    Continue,
    Return(Val),
}

/// A part of a value, on the way to what changes in it.
enum Step<'a> {
    Field(&'a str),
    Index(Val),
}

/// The functions that act, without a value.
const ACTIONS: &[&str] = &[
    "withUndo",
    "withAnimation",
    "openWindow",
    "dismissWindow",
    "showWindow",
    "hideWindow",
    "setWindowFrame",
];

/// The methods that change the value they are called on.
const MUTATORS: &[&str] = &[
    "append",
    "insert",
    "remove",
    "removeLast",
    "removeFirst",
    "removeAll",
    "removeValue",
    "toggle",
];

const NOT_ACTING: &str =
    "a view does not change its states while it is described: do it in an action (`Button { … }`)";

fn wrong_type(name: &str, old: &Val, new: &Val, span: Span) -> Diagnostic {
    err(
        span,
        format!(
            "`{name}` is a {}, it cannot take a {}",
            old.type_name(),
            new.type_name()
        ),
    )
}

/// Changes a field of a shared object, or a part of it.
fn change_field(
    o: &crate::Obj,
    path: &[(Step<'_>, Span)],
    acting: bool,
    span: Span,
    f: &mut dyn FnMut(&mut Val) -> R<()>,
) -> R<()> {
    let Some(((Step::Field(name), at), rest)) = path.split_first() else {
        return Err(err(span, format!("`[…]` does not apply to a `{}`", o.class())));
    };
    let mut v = member(&Val::Object(o.clone()), name, None).map_err(|m| err(*at, m))?;
    // The field of an object in this field: this one does not change.
    if let Val::Object(inner) = &v
        && !rest.is_empty()
    {
        return change_field(inner, rest, acting, span, f);
    }
    if !acting {
        return Err(err(span, NOT_ACTING));
    }
    change_in(&mut v, rest, acting, span, f)?;
    o.set(name, v).map_err(|m| err(span, m))
}

/// Changes the part of `v` at the end of `path`.
fn change_in(
    v: &mut Val,
    path: &[(Step<'_>, Span)],
    acting: bool,
    span: Span,
    f: &mut dyn FnMut(&mut Val) -> R<()>,
) -> R<()> {
    let Some(((step, at), rest)) = path.split_first() else {
        return f(v);
    };
    match (v, step) {
        (Val::Object(o), _) => change_field(o, path, acting, span, f),
        (Val::Array(a), Step::Index(Val::Int(i))) => {
            let len = a.len();
            let slot = usize::try_from(*i).ok().filter(|i| *i < len);
            let Some(i) = slot else {
                return Err(err(*at, format!("index {i} out of the array ({len} elements)")));
            };
            change_in(&mut Rc::make_mut(a)[i], rest, acting, span, f)
        }
        (Val::Dict(d), Step::Index(k)) => {
            let key = dict_key(k, *at)?;
            let d = Rc::make_mut(d);
            if !rest.is_empty() && !d.contains_key(&key) {
                return Err(err(*at, format!("no key `{key}` in the dictionary")));
            }
            let r = change_in(d.entry(key.clone()).or_default(), rest, acting, span, f);
            // `ages["Ana"] = nil` removes the key.
            if matches!(d.get(&key), Some(Val::Unit)) {
                d.shift_remove(&key);
            }
            r
        }
        (Val::Record(r), step) => {
            let (name, written) = match step {
                Step::Field(n) => (*n, true),
                Step::Index(Val::Str(s)) => (&**s, false),
                Step::Index(_) => return Err(err(*at, "the name of a field is expected")),
            };
            let r = Rc::make_mut(r);
            let i = match r.iter().position(|(k, _)| **k == *name) {
                Some(i) => i,
                None if written || !rest.is_empty() => {
                    return Err(err(
                        *at,
                        format!("no field `{name}`{}", suggest(name, r.iter().map(|(k, _)| &**k))),
                    ));
                }
                None => {
                    r.push((Rc::from(name), Val::Unit));
                    r.len() - 1
                }
            };
            change_in(&mut r[i].1, rest, acting, span, f)
        }
        (v, Step::Field(n)) => Err(err(
            *at,
            format!("a {} has no field `{n}` to change", v.type_name()),
        )),
        (v, Step::Index(_)) => Err(err(*at, format!("`[…]` does not apply to a {}", v.type_name()))),
    }
}

/// How long a loop may hold the app, in seconds: past that, it is taken for an endless one.
const LOOP_LIMIT: u64 = 5;

/// The time since the outermost loop that runs started.
struct LoopTime {
    outermost: bool,
}

#[derive(Clone, Copy)]
struct LoopStart {
    /// A browser has no clock here: only the turns count there.
    #[cfg(not(target_arch = "wasm32"))]
    at: std::time::Instant,
    turns: u32,
}

impl LoopStart {
    fn now() -> Self {
        LoopStart {
            #[cfg(not(target_arch = "wasm32"))]
            at: std::time::Instant::now(),
            turns: 0,
        }
    }

    /// Whether the loops have run for too long. The clock is only read once in a while.
    fn too_long(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.turns.is_multiple_of(256) && self.at.elapsed().as_secs() >= LOOP_LIMIT;
        #[cfg(target_arch = "wasm32")]
        return self.turns > 10_000_000;
    }
}

thread_local! {
    static LOOP: std::cell::Cell<Option<LoopStart>> = const { std::cell::Cell::new(None) };
}

impl LoopTime {
    fn start() -> Self {
        let outermost = LOOP.get().is_none();
        if outermost {
            LOOP.set(Some(LoopStart::now()));
        }
        LoopTime { outermost }
    }

    /// Counts a turn; an error if the loops have run for too long.
    fn check(&self, span: Span) -> R<()> {
        let Some(mut l) = LOOP.get() else { return Ok(()) };
        l.turns = l.turns.wrapping_add(1);
        LOOP.set(Some(l));
        if l.too_long() {
            return Err(err(
                span,
                format!(
                    "this loop still runs after {LOOP_LIMIT} seconds: it is stopped (is its condition always true?)"
                ),
            ));
        }
        Ok(())
    }
}

impl Drop for LoopTime {
    fn drop(&mut self) {
        if self.outermost {
            LOOP.set(None);
        }
    }
}

fn err(span: Span, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::error(span, msg)
}

/// The edit distance (for "did you mean").
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(!ca.eq_ignore_ascii_case(cb));
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

pub(crate) fn suggest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> String {
    let best = candidates
        .map(|c| (distance(name, c), c))
        .filter(|(d, c)| *d <= 2.max(c.len() / 3))
        .min_by_key(|(d, _)| *d);
    match best {
        Some((_, c)) => format!("; did you mean `{c}`?"),
        None => String::new(),
    }
}

impl Cx {
    /// As [`lookup`](Self::lookup), noting in `back` the place of a local: at the same place of the file, it
    /// is at the same distance from the top of the stack (checked by its name).
    fn lookup_at(&self, name: &str, back: &std::cell::Cell<u32>) -> Option<Val> {
        let b = back.get() as usize;
        if b > 0
            && let Some(i) = self.locals.len().checked_sub(b)
            && *self.locals[i].0 == *name
        {
            return Some(self.locals[i].1.clone());
        }
        if let Some(i) = self.locals.iter().rposition(|(n, _)| &**n == name) {
            back.set((self.locals.len() - i) as u32);
            return Some(self.locals[i].1.clone());
        }
        self.lookup_outer(name)
    }

    fn lookup(&self, name: &str) -> Option<Val> {
        if let Some((_, v)) = self.locals.iter().rev().find(|(n, _)| &**n == name) {
            return Some(v.clone());
        }
        self.lookup_outer(name)
    }

    /// What is not a local: states, parameters, themes, `model`, `pi`.
    fn lookup_outer(&self, name: &str) -> Option<Val> {
        if let Some(v) = self.object.as_ref().and_then(|o| o.get(name)) {
            return Some(v);
        }
        if let Some(v) = self.pre.get(name) {
            return Some(v.clone());
        }
        if let Some(v) = self.params.get(name) {
            return Some(v.clone());
        }
        if let Some(v) = self.vars.and_then(|s| s.with(|m| m.get(name).cloned())) {
            return Some(v);
        }
        if let Some(t) = self.shared.themes.get(name) {
            return Some(Val::Theme(t.clone()));
        }
        match name {
            "model" => Some(self.host.model.borrow().clone()),
            "pi" => Some(Val::Float(std::f64::consts::PI)),
            _ => None,
        }
    }

    /// `$name`: the `@State` read and written by a view, as simple values of the schema.
    fn binding(&self, name: &str, span: Span) -> R<Val> {
        // `$doc.text`: a field of an `@Observable` object, read and written by the control.
        if let Some((base, field)) = name.split_once('.') {
            let Some(Val::Object(obj)) = self.lookup(base) else {
                return Err(err(
                    span,
                    format!("`${name}`: `{base}` is not an `@Observable` object"),
                ));
            };
            if field.contains('.') || obj.get(field).is_none() {
                return Err(err(
                    span,
                    format!("`${name}`: `{}` has no field `{field}`", obj.class()),
                ));
            }
            let (o1, o2) = (obj.clone(), obj);
            let (f1, f2): (Rc<str>, Rc<str>) = (Rc::from(field), Rc::from(field));
            return Ok(Val::Binding(veka_ui::schema::Binding {
                get: Rc::new(move || {
                    o1.get(&f1)
                        .map(|v| crate::value::to_simple(&v))
                        .unwrap_or(veka_ui::schema::Value::Bool(false))
                }),
                set: Rc::new(move |v| {
                    let Some(old) = o2
                        .fields_untracked()
                        .into_iter()
                        .find(|(k, _)| *k == f2)
                        .map(|(_, v)| v)
                    else {
                        return;
                    };
                    if let Some(new) = crate::value::from_simple(&v, &old) {
                        let _ = o2.set(&f2, new);
                    }
                }),
            }));
        }
        if !self.is_state(name) {
            return Err(err(
                span,
                format!("`${name}`: `{name}` is not a `@State` of this view"),
            ));
        }
        let vars = self.vars.expect("is_state");
        let (n1, n2): (Rc<str>, Rc<str>) = (Rc::from(name), Rc::from(name));
        let get = move || {
            if !vars.is_alive() {
                return veka_ui::schema::Value::Bool(false);
            }
            vars.with(|m| m.get(&*n1).map(crate::value::to_simple))
                .unwrap_or(veka_ui::schema::Value::Bool(false))
        };
        let set = move |v: veka_ui::schema::Value| {
            if !vars.is_alive() {
                return;
            }
            let Some(old) = vars.with(|m| m.get(&*n2).cloned()) else {
                return;
            };
            let new = crate::value::from_simple(&v, &old);
            if let Some(new) = new.filter(|n| *n != old) {
                vars.update(|m| {
                    m.insert(n2.to_string(), new);
                });
            }
        };
        Ok(Val::Binding(veka_ui::schema::Binding {
            get: Rc::new(get),
            set: Rc::new(set),
        }))
    }

    fn is_state(&self, name: &str) -> bool {
        self.vars.is_some_and(|s| s.with(|m| m.contains_key(name)))
            && !self.locals.iter().any(|(n, _)| &**n == name)
    }

    // --- Expressions ---------------------------------------------------------------------------

    pub fn eval(&self, e: &Expr) -> R<Val> {
        match e.cache.konst.get() {
            Some(Some(v)) => Ok(v.clone()),
            Some(None) => self.eval_raw(e),
            None => {
                // First evaluation: a constant expression is computed once and for all.
                let k = if is_const(&self.shared.module, e) {
                    self.eval_raw(e).ok()
                } else {
                    None
                };
                let _ = e.cache.konst.set(k.clone());
                match k {
                    Some(v) => Ok(v),
                    None => self.eval_raw(e),
                }
            }
        }
    }

    fn eval_raw(&self, e: &Expr) -> R<Val> {
        let span = e.span;
        Ok(match &e.kind {
            ExprKind::Nil => Val::Unit,
            ExprKind::Dict(items) => {
                let mut d = crate::value::Dict::with_capacity(items.len());
                for (k, v) in items {
                    d.insert(dict_key(&self.eval(k)?, k.span)?, self.eval(v)?);
                }
                Val::Dict(Rc::new(d))
            }
            ExprKind::Bool(b) => Val::Bool(*b),
            ExprKind::Int(v) => Val::Int(*v),
            ExprKind::Float(v) => Val::Float(*v),
            ExprKind::Color(c) => Val::Color(*c),
            ExprKind::Str(parts) => {
                let mut s = String::new();
                let interpolated = parts.iter().any(|p| matches!(p, StrPart::Expr(_)));
                if interpolated && veka_ui::has_string_catalogs() {
                    // `"\(n) files"` is translated by the key `"%lld files"`, as in SwiftUI, or `"%@ files"`
                    // (what `veka strings` writes, not knowing the types).
                    let mut key = String::new();
                    let mut generic = String::new();
                    let mut args = Vec::new();
                    for p in parts {
                        match p {
                            StrPart::Text(t) => {
                                s.push_str(t);
                                key.push_str(&t.replace('%', "%%"));
                                generic.push_str(&t.replace('%', "%%"));
                            }
                            StrPart::Expr(e) => {
                                let v = self.eval(e)?;
                                s.push_str(&v.to_string());
                                let arg = match v {
                                    Val::Int(i) => veka_ui::FormatArg::Int(i),
                                    Val::Float(f) => veka_ui::FormatArg::Float(f),
                                    other => veka_ui::FormatArg::Text(other.to_string()),
                                };
                                key.push_str(arg.specifier());
                                generic.push_str("%@");
                                args.push(arg);
                            }
                        }
                    }
                    if veka_ui::translation(&key).is_some() {
                        s = veka_ui::localized_format(&key, &args);
                    } else if generic != key && veka_ui::translation(&generic).is_some() {
                        s = veka_ui::localized_format(&generic, &args);
                    }
                    return Ok(Val::Str(Rc::from(s)));
                }
                for p in parts {
                    match p {
                        StrPart::Text(t) => s.push_str(t),
                        StrPart::Expr(e) => s.push_str(&self.eval(e)?.to_string()),
                    }
                }
                Val::Str(Rc::from(s))
            }
            ExprKind::Ident(n) => self.lookup_at(n, &e.cache.back).ok_or_else(|| {
                let mut names: Vec<String> = self.locals.iter().map(|(n, _)| n.to_string()).collect();
                names.extend(self.pre.keys().cloned());
                names.extend(self.params.keys().cloned());
                if let Some(s) = self.vars {
                    s.with(|m| names.extend(m.keys().cloned()));
                }
                err(
                    span,
                    format!("unknown `{n}`{}", suggest(n, names.iter().map(String::as_str))),
                )
            })?,
            ExprKind::Symbol(n) => Val::Sym(Rc::new(Sym {
                name: n.clone(),
                args: None,
                chain: Vec::new(),
            })),
            ExprKind::Binding(n) => self.binding(n, span)?,
            ExprKind::Array(items) => {
                Val::Array(Rc::new(items.iter().map(|i| self.eval(i)).collect::<R<_>>()?))
            }
            ExprKind::Record(fields) => Val::Record(Rc::new(
                fields
                    .iter()
                    .map(|(n, e)| Ok((Rc::from(n.as_str()), self.eval(e)?)))
                    .collect::<R<_>>()?,
            )),
            ExprKind::Index { recv, index } => {
                let r = self.eval(recv)?;
                let i = self.eval(index)?;
                match (&r, &i) {
                    (Val::Array(_) | Val::Range(..), Val::Int(k)) => {
                        let len = r.count().unwrap_or(0);
                        usize::try_from(*k).ok().and_then(|k| r.index(k)).ok_or_else(|| {
                            err(index.span, format!("index {k} out of the array ({len} elements)"))
                        })?
                    }
                    // A key that is not there: `nil`.
                    (Val::Record(_), Val::Str(k)) => r.get(k).unwrap_or_default(),
                    (Val::Dict(d), k) => d.get(&dict_key(k, index.span)?).cloned().unwrap_or_default(),
                    _ => {
                        return Err(err(
                            span,
                            format!(
                                "`[…]`: an array and an integer are expected, found {} and {}",
                                r.type_name(),
                                i.type_name()
                            ),
                        ));
                    }
                }
            }
            ExprKind::Range { lo, hi, inclusive } => {
                let int = |e: &Expr| -> R<i64> {
                    match self.eval(e)? {
                        Val::Int(v) => Ok(v),
                        v => Err(err(
                            e.span,
                            format!("a range goes from an integer to another, found {}", v.type_name()),
                        )),
                    }
                };
                // `0.0...1.0`: a range of numbers (for `Slider`), kept as its two bounds.
                if *inclusive {
                    let (a, b) = (self.eval(lo)?, self.eval(hi)?);
                    if matches!(a, Val::Float(_)) || matches!(b, Val::Float(_)) {
                        let num = |v: &Val, e: &Expr| {
                            v.as_f64().ok_or_else(|| {
                                err(e.span, format!("a number is expected, found {}", v.type_name()))
                            })
                        };
                        return Ok(Val::Array(Rc::new(vec![
                            Val::Float(num(&a, lo)?),
                            Val::Float(num(&b, hi)?),
                        ])));
                    }
                }
                let (lo, hi) = (int(lo)?, int(hi)?);
                Val::Range(lo, if *inclusive { hi + 1 } else { hi })
            }
            ExprKind::Unary { op, expr } => {
                let v = self.eval(expr)?;
                match (op, v) {
                    (UnaryOp::Neg, Val::Int(i)) => Val::Int(-i),
                    (UnaryOp::Neg, Val::Float(f)) => Val::Float(-f),
                    (UnaryOp::Not, Val::Bool(b)) => Val::Bool(!b),
                    (op, v) => {
                        return Err(err(
                            span,
                            format!(
                                "`{}` does not apply to {}",
                                if *op == UnaryOp::Neg { "-" } else { "!" },
                                v.type_name()
                            ),
                        ));
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                // `&&` and `||` evaluate their right side only if needed.
                if matches!(op, BinaryOp::And | BinaryOp::Or) {
                    let l = self.bool(lhs)?;
                    return Ok(Val::Bool(match op {
                        BinaryOp::And => l && self.bool(rhs)?,
                        _ => l || self.bool(rhs)?,
                    }));
                }
                if *op == BinaryOp::Coalesce {
                    return match self.eval(lhs)? {
                        Val::Unit => self.eval(rhs),
                        v => Ok(v),
                    };
                }
                let (l, r) = (self.eval(lhs)?, self.eval(rhs)?);
                binary(*op, &l, &r).map_err(|m| err(span, m))?
            }
            ExprKind::Ternary { cond, then, els } => {
                if self.bool(cond)? {
                    self.eval(then)?
                } else {
                    self.eval(els)?
                }
            }
            ExprKind::Member { recv, name } => {
                let r = self.eval(recv)?;
                member(&r, name, None).map_err(|m| err(span, m))?
            }
            ExprKind::Call {
                callee,
                args,
                trailing,
            } => {
                if let Some(c) = trailing {
                    if let ExprKind::Member { recv, name } = &callee.kind
                        && args.is_empty()
                    {
                        let r = self.eval(recv)?;
                        if let Val::Gesture(g) = &r {
                            return crate::gestures::with_callback(g, name, self.handler(c))
                                .map_err(|m| err(span, m));
                        }
                        return self.closure_method(r, name, c, span);
                    }
                    return Err(err(span, "a closure `{ }` has no value here"));
                }
                let mut vals = ArgVals::new();
                self.args_into(args, &mut vals)?;
                let args = vals;
                match &callee.kind {
                    ExprKind::Symbol(n) => Val::Sym(Rc::new(Sym {
                        name: n.clone(),
                        args: Some(args.into_vec()),
                        chain: Vec::new(),
                    })),
                    ExprKind::Member { recv, name } => {
                        // `Path.circle(…)`: a path, unless `Path` is a local name.
                        if let ExprKind::Ident(p) = &recv.kind
                            && p == "Path"
                            && self.lookup_at(p, &recv.cache.back).is_none()
                        {
                            return crate::canvas::path_value(name, &args).map_err(|m| err(span, m));
                        }
                        // `prefix.name(…)`: a function of a plugin, unless `prefix` is a local name.
                        if let ExprKind::Ident(p) = &recv.kind
                            && crate::is_plugin_prefix(p)
                            && self.lookup_at(p, &recv.cache.back).is_none()
                        {
                            let full = format!("{p}.{name}");
                            let Some(system) = self.host.system() else {
                                return Err(err(
                                    span,
                                    format!("`{full}`: plugins are not loaded in this host"),
                                ));
                            };
                            let values: Vec<Val> = args.iter().map(|(_, v)| v.without_dicts()).collect();
                            return match system.call(&full, &values) {
                                Some(r) => r.map_err(|m| err(span, format!("`{full}`: {m}"))),
                                None => Err(err(
                                    span,
                                    format!("`{full}`: the plugin `{p}` has no function `{name}`"),
                                )),
                            };
                        }
                        let r = self.eval(recv)?;
                        if let Val::Object(o) = &r {
                            return self.call_method(o, name, args, span);
                        }
                        member(&r, name, Some(args.into_vec())).map_err(|m| err(span, m))?
                    }
                    ExprKind::Ident(n) => {
                        let shared = self.shared.clone();
                        let module = &shared.module;
                        // A function of the file or of the base: decided once per call site.
                        let callee = *e.cache.callee.get_or_init(|| {
                            if self.own_func(n).is_some() {
                                return Callee::Method;
                            }
                            match module.func(n) {
                                Some(f) => Callee::Func {
                                    pure: func_is_pure(module, f, 0),
                                },
                                None => Callee::Other,
                            }
                        });
                        if matches!(callee, Callee::Method)
                            && let Some(f) = self.own_func(n)
                        {
                            return self.call_own(f, args, span);
                        }
                        if let Callee::Func { pure } = callee {
                            // Pure: same arguments, same result (only `let`s and a value).
                            let key = Memo::key(&args).filter(|_| pure);
                            if let Some(key) = &key
                                && let Some(v) = e.cache.memo.borrow().map.get(key)
                            {
                                return Ok(v.clone());
                            }
                            let f = module.func(n).expect("found at the first call");
                            let v = self.call_func(f, args, span)?;
                            if let Some(key) = key {
                                let mut memo = e.cache.memo.borrow_mut();
                                if memo.map.len() >= MEMO_MAX {
                                    memo.map.clear();
                                }
                                memo.map.insert(key, v.clone());
                            }
                            return Ok(v);
                        }
                        if shared.module.timeline(n).is_some() {
                            return Err(err(
                                span,
                                format!("`{n}` is a timeline: `@Timeline var x = {n}(…)`"),
                            ));
                        }
                        if let Some(class) = shared.module.class(n) {
                            return self.instantiate(class, args.into_vec(), span);
                        }
                        if crate::gestures::GESTURES.contains(&n.as_str()) {
                            return crate::gestures::gesture_value(n, &args).map_err(|m| err(span, m));
                        }
                        if n == "source" {
                            return match args.as_slice() {
                                [(None, Val::Str(path))] => shared
                                    .source(path)
                                    .map(Val::Str)
                                    .map_err(|m| err(span, format!("`source(\"{path}\")`: {m}"))),
                                _ => Err(err(span, "`source(\"file.vk\")`: a path is expected")),
                            };
                        }
                        if SYSTEM_FNS.contains(&n.as_str()) {
                            let Some(system) = self.host.system() else {
                                return Err(err(
                                    span,
                                    format!(
                                        "`{n}` is only available in a native Veka app (not in this host)"
                                    ),
                                ));
                            };
                            let values: Vec<Val> = args.iter().map(|(_, v)| v.without_dicts()).collect();
                            return match system.call(n, &values) {
                                Some(r) => r.map_err(|m| err(span, format!("`{n}`: {m}"))),
                                None => Err(err(span, format!("`{n}`: not supported by this host"))),
                            };
                        }
                        builtin(n, &args).map_err(|m| {
                            if m.starts_with("fonction `") {
                                let funcs = shared.module.funcs().map(|f| f.name.as_str());
                                err(
                                    span,
                                    format!("{m}{}", suggest(n, funcs.chain(BUILTINS.iter().copied()))),
                                )
                            } else {
                                err(span, m)
                            }
                        })?
                    }
                    _ => return Err(err(span, "only names can be called")),
                }
            }
        })
    }

    /// `array.filter { x in … }`, `.map`, `.first(where:)`…: the closure is evaluated for each element.
    fn closure_method(&self, r: Val, name: &str, c: &Closure, span: Span) -> R<Val> {
        let items = match r {
            Val::Array(a) => a,
            r => match r.items() {
                Some(v) => Rc::new(v),
                None => {
                    return Err(err(
                        span,
                        format!("`.{name} {{ … }}`: an array is expected, found {}", r.type_name()),
                    ));
                }
            },
        };
        let mut cx = self.clone();
        let mark = cx.locals.len();
        let mut call = |v: &Val| -> R<Val> {
            if let Some(p) = c.params.first() {
                cx.locals.push((p.clone(), v.clone()));
            }
            let r = cx.closure_value(&c.body, span);
            cx.locals.truncate(mark);
            r
        };
        let test = |v: Val| {
            v.as_bool().ok_or_else(|| {
                err(
                    span,
                    format!("`.{name}`: the closure must give `true` or `false`"),
                )
            })
        };
        Ok(match name {
            "filter" => {
                let mut out = Vec::new();
                for v in items.iter() {
                    if test(call(v)?)? {
                        out.push(v.clone());
                    }
                }
                Val::Array(Rc::new(out))
            }
            "map" => Val::Array(Rc::new(items.iter().map(&mut call).collect::<R<Vec<_>>>()?)),
            // Each element gives an array; all of them end to end.
            "flatMap" => {
                let mut out = Vec::new();
                for v in items.iter() {
                    match call(v)? {
                        Val::Array(a) => out.extend(a.iter().cloned()),
                        v => {
                            return Err(err(
                                span,
                                format!(
                                    "`.flatMap`: the closure must give an array, not {}",
                                    v.type_name()
                                ),
                            ));
                        }
                    }
                }
                Val::Array(Rc::new(out))
            }
            "contains" | "allSatisfy" => {
                let all = name == "allSatisfy";
                let mut found = all;
                for v in items.iter() {
                    if test(call(v)?)? != all {
                        found = !all;
                        break;
                    }
                }
                Val::Bool(found)
            }
            "count" => {
                let mut n = 0;
                for v in items.iter() {
                    if test(call(v)?)? {
                        n += 1;
                    }
                }
                Val::Int(n)
            }
            _ => {
                return Err(err(
                    span,
                    format!("unknown `.{name} {{ … }}` (filter, map, flatMap, contains, allSatisfy, count)"),
                ));
            }
        })
    }

    /// The value of a closure's body: the one of its last line, or of `return`.
    fn closure_value(&mut self, body: &[Stmt], span: Span) -> R<Val> {
        // Most closures are one expression.
        if let [Stmt::Expr(e)] = body {
            return self.eval(e);
        }
        match self.run(body, &mut How::Value)? {
            Flow::Next(None) => Err(err(span, "the closure gives no value")),
            Flow::Next(Some(v)) | Flow::Return(v) => Ok(v),
            Flow::Break | Flow::Continue => Ok(Val::Unit),
        }
    }

    /// The function `name` of the view being evaluated, or of the object whose function runs.
    fn own_func(&self, name: &str) -> Option<&FuncDecl> {
        let module = &self.shared.module;
        let funcs = match &self.object {
            Some(o) => &module.class(o.class())?.funcs,
            None => &module.view(&self.view)?.funcs,
        };
        funcs.iter().find(|f| f.name == name)
    }

    /// `load()` in a view or a class that has this function: it sees the states of the view, or the fields of
    /// the object, and not the locals of its caller.
    fn call_own(&self, f: &FuncDecl, args: ArgVals, span: Span) -> R<Val> {
        let mut cx = self.clone();
        cx.locals.truncate(self.view_locals);
        cx.muts.clear();
        if let Some(o) = &self.object {
            cx.locals.push((Rc::from("self"), Val::Object(o.clone())));
        }
        cx.run_func(f, args, self.depth, span)
    }

    /// `store.load()`: a function of the class of `o`.
    fn call_method(&self, o: &crate::Obj, name: &str, args: ArgVals, span: Span) -> R<Val> {
        let class = self.shared.module.class(o.class());
        let funcs = class.map_or(&[][..], |c| &c.funcs);
        let Some(f) = funcs.iter().find(|f| f.name == name) else {
            return Err(err(
                span,
                format!(
                    "`{}` has no function `{name}`{}",
                    o.class(),
                    suggest(name, funcs.iter().map(|f| f.name.as_str()))
                ),
            ));
        };
        let mut cx = Cx::bare(
            self.shared.clone(),
            self.host.clone(),
            self.views.clone(),
            self.tl_handlers.clone(),
        );
        cx.object = Some(o.clone());
        cx.acting = self.acting;
        cx.language = self.language.clone();
        cx.locals.push((Rc::from("self"), Val::Object(o.clone())));
        cx.run_func(f, args, self.depth, span)
    }

    /// A function of the file: it sees only its parameters (and the other functions).
    fn call_func(&self, f: &FuncDecl, args: ArgVals, span: Span) -> R<Val> {
        // A function notes no callbacks: it shares the caller's list (without allocating).
        let mut cx = Cx::bare(
            self.shared.clone(),
            self.host.clone(),
            self.views.clone(),
            self.tl_handlers.clone(),
        );
        cx.locals.reserve(f.params.len() + f.body.len());
        cx.acting = self.acting;
        cx.run_func(f, args, self.depth, span)
    }

    /// Runs `f` in `self`, made for it, called at the depth `depth`.
    fn run_func(&mut self, f: &FuncDecl, args: ArgVals, depth: u32, span: Span) -> R<Val> {
        if depth > 64 {
            return Err(err(
                span,
                format!("`{}`: too many nested calls (endless recursion?)", f.name),
            ));
        }
        if args.len() != f.params.len() {
            return Err(err(
                span,
                format!(
                    "`{}` takes {} argument(s), {} given",
                    f.name,
                    f.params.len(),
                    args.len()
                ),
            ));
        }
        self.depth = depth + 1;
        for ((name, ty), (label, v)) in f.params.iter().zip(args) {
            if label.as_ref().is_some_and(|l| **l != **name) {
                return Err(err(
                    span,
                    format!("`{}`: the parameter `{name}` is expected here", f.name),
                ));
            }
            let v = check_type(ty, v, span)?;
            self.locals.push((name.clone(), v));
        }
        let result = match self.run(&f.body, &mut How::Value)? {
            Flow::Next(v) => v.unwrap_or_default(),
            Flow::Return(v) => v,
            Flow::Break | Flow::Continue => Val::Unit,
        };
        check_type(&f.ret, result, span)
    }

    fn bool(&self, e: &Expr) -> R<bool> {
        match self.eval(e)? {
            Val::Bool(b) => Ok(b),
            v => Err(err(
                e.span,
                format!("a boolean is expected, found {} ({v})", v.type_name()),
            )),
        }
    }

    /// The evaluated arguments, on the stack up to 4 (most calls).
    fn args(&self, args: &[Arg]) -> R<ArgVals> {
        let mut out = ArgVals::new();
        self.args_into(args, &mut out)?;
        Ok(out)
    }

    /// As [`args`](Self::args), into `out` (without copying the list on return).
    fn args_into(&self, args: &[Arg], out: &mut ArgVals) -> R<()> {
        for a in args {
            out.push((a.label.clone(), self.eval(&a.value)?));
        }
        Ok(())
    }

    // --- Vues ----------------------------------------------------------------------------------

    /// A body: the views it gives.
    pub fn body(&mut self, stmts: &[Stmt]) -> R<Vec<Element>> {
        let mut out = Vec::new();
        self.body_into(stmts, &mut out)?;
        Ok(out)
    }

    /// As [`body`](Self::body), adding to `out` (a `ForEach` fills a single list).
    fn body_into(&mut self, stmts: &[Stmt], out: &mut Vec<Element>) -> R<()> {
        let mark = self.locals.len();
        for (i, s) in stmts.iter().enumerate() {
            self.stmt_into(i, s, out)?;
        }
        self.locals.truncate(mark);
        Ok(())
    }

    /// The views of the statement number `i` of a body. They are told where they are written, so that they
    /// keep their state when the statements before them give more or fewer views. Both branches of an
    /// `if` are written at its place.
    fn stmt_into(&mut self, i: usize, s: &Stmt, out: &mut Vec<Element>) -> R<()> {
        let start = out.len();
        match s {
            Stmt::Expr(e) => {
                if let ExprKind::Call {
                    callee,
                    args,
                    trailing,
                } = &e.kind
                    && matches!(&callee.kind, ExprKind::Ident(n) if n == "ForEach")
                {
                    self.for_each(e.span, args, trailing.as_ref(), out)?;
                } else if let ExprKind::Call { callee, trailing, .. } = &e.kind
                    && matches!(&callee.kind, ExprKind::Ident(n) if n == "ScrollViewReader")
                {
                    // `ScrollViewReader { proxy in … }`: the content, with `proxy.scrollTo(…)`.
                    let body = trailing.as_ref().ok_or_else(|| {
                        err(
                            e.span,
                            "`ScrollViewReader { proxy in … }`: the closure is missing",
                        )
                    })?;
                    let mark = self.locals.len();
                    if let Some(p) = body.params.first() {
                        self.locals.push((p.clone(), Val::Str(Rc::from(SCROLL_PROXY))));
                    }
                    let r = self.body_into(&body.body, out);
                    self.locals.truncate(mark);
                    r?;
                } else if let Some(name) = slot_name(e) {
                    out.extend(self.slot(name, e.span)?);
                } else {
                    out.push(self.element(e)?);
                }
            }
            Stmt::If { cond, then, els, .. } => {
                if self.bool(cond)? {
                    self.body_into(then, out)?;
                } else if let Some(els) = els {
                    self.body_into(els, out)?;
                }
            }
            Stmt::Switch {
                value,
                cases,
                default,
                ..
            } => {
                if let Some(body) = self.case(value, cases, default.as_deref())? {
                    self.body_into(body, out)?;
                }
            }
            Stmt::Let { name, value, .. } => {
                let v = self.eval(value)?;
                self.locals.push((name.clone(), v));
            }
            Stmt::For { span, .. } => return Err(err(*span, FOR_IN_VIEW)),
            Stmt::Assign { span, .. }
            | Stmt::Emit { span, .. }
            | Stmt::Var { span, .. }
            | Stmt::While { span, .. }
            | Stmt::Break { span }
            | Stmt::Continue { span }
            | Stmt::Return { span, .. } => {
                return Err(err(
                    *span,
                    "a view does not act while it is described: do it in an action (`Button { … }`)",
                ));
            }
        }
        for e in &mut out[start..] {
            e.add_site(i as u64);
        }
        Ok(())
    }

    /// The content of `Slot(name)` (nothing if the caller gave none).
    fn slot(&self, name: &str, span: Span) -> R<Vec<Element>> {
        let declared = self
            .shared
            .module
            .view(&self.view)
            .is_some_and(|v| v.slots.iter().any(|s| s == name));
        if !declared {
            return Err(err(span, format!("`{name}` is not a `@Slot` of this view")));
        }
        match self.slots.get(name) {
            None => Ok(Vec::new()),
            Some(SlotVal::Body(cx, body)) => cx.as_ref().clone().body(body),
            Some(SlotVal::Expr(cx, e)) => Ok(vec![cx.as_ref().clone().element(e)?]),
        }
    }

    /// The body of a lazy stack: a `ForEach` is not unrolled, its rows are evaluated one by one, when they
    /// are about to show.
    fn lazy_body(&mut self, stmts: &[Stmt]) -> R<Vec<Element>> {
        let mark = self.locals.len();
        let mut out = Vec::new();
        let r = (|| {
            for (i, s) in stmts.iter().enumerate() {
                if let Stmt::Expr(e) = s
                    && let ExprKind::Call {
                        callee,
                        args,
                        trailing,
                    } = &e.kind
                    && matches!(&callee.kind, ExprKind::Ident(n) if n == "ForEach")
                {
                    let mut rows = self.lazy_for_each(e.span, args, trailing.as_ref())?;
                    rows.add_site(i as u64);
                    out.push(rows);
                } else {
                    self.stmt_into(i, s, &mut out)?;
                }
            }
            Ok(())
        })();
        self.locals.truncate(mark);
        r.map(|()| out)
    }

    /// A `ForEach` whose rows are evaluated on demand.
    fn lazy_for_each(&mut self, span: Span, args: &[Arg], trailing: Option<&Closure>) -> R<Element> {
        let body = trailing.ok_or_else(|| err(span, "`ForEach(…) { item in … }`: the closure is missing"))?;
        let coll = args
            .first()
            .ok_or_else(|| err(span, "`ForEach`: a collection is expected"))?;
        // A range is not copied: row `i` computes its value.
        let items = match self.eval(&coll.value)? {
            Val::Range(lo, hi) => Items::Range(lo, hi.max(lo)),
            v => Items::Array(Rc::new(v.items().ok_or_else(|| {
                err(coll.value.span, "`ForEach` goes through an array or a range")
            })?)),
        };
        let count = items.len();
        let body = Rc::new(body.clone());
        let cx = self.clone();
        let row = move |i: usize| {
            let mut cx = cx.clone();
            if let Some(p) = body.params.first() {
                cx.locals.push((p.clone(), items.get(i)));
            }
            if let Some(p) = body.params.get(1) {
                cx.locals.push((p.clone(), Val::Int(i as i64)));
            }
            // A `ForEach` in the row stays lazy (the stack puts its rows one after another).
            let mut e = match cx.lazy_body(&body.body) {
                Ok(mut out) if out.len() == 1 && !several(&body.body, true) => out.pop().expect("a line"),
                Ok(out) => veka_ui::views::stack(veka_ui::Axis::Vertical, Some(0.0), out),
                Err(d) => {
                    let text = d.to_string();
                    crate::program::report(d);
                    veka_ui::views::Text(text)
                }
            };
            // A record with an `id` field gives its identity to the row (as `Identifiable`).
            if !e.has_id() {
                match items.get(i).get("id") {
                    Some(Val::Int(k)) => e = e.id(k),
                    Some(Val::Str(k)) => e = e.id(Key::Str(k)),
                    _ => {}
                }
            }
            // Else the row is known by its turn (a row with an `id` ignores this).
            e.add_site(i as u64);
            e
        };
        Ok(veka_ui::views::ForEach::from_fn(count, row).into_element())
    }

    fn for_each(
        &mut self,
        span: Span,
        args: &[Arg],
        trailing: Option<&Closure>,
        out: &mut Vec<Element>,
    ) -> R<()> {
        let body = trailing.ok_or_else(|| err(span, "`ForEach(…) { item in … }`: the closure is missing"))?;
        let coll = args
            .first()
            .ok_or_else(|| err(span, "`ForEach`: a collection is expected"))?;
        let items = self.eval(&coll.value)?;
        let count = items
            .count()
            .ok_or_else(|| err(coll.value.span, "`ForEach` goes through an array or a range"))?;
        for i in 0..count {
            let v = items.index(i).expect("an index under the count");
            let mark = self.locals.len();
            if let Some(p) = body.params.first() {
                self.locals.push((p.clone(), v));
            }
            if let Some(p) = body.params.get(1) {
                self.locals.push((p.clone(), Val::Int(i as i64)));
            }
            let start = out.len();
            let r = self.body_into(&body.body, out);
            self.locals.truncate(mark);
            r?;
            for e in &mut out[start..] {
                e.add_site(i as u64);
            }
        }
        Ok(())
    }

    /// Une expression qui décrit une vue.
    /// A view of a declaration of the file itself carries its place when the program marks them
    /// (`Program::set_source_marks`).
    fn marked(&self, e: Element, span: Span) -> Element {
        if self.shared.marks.get() && self.shared.own_views.contains(&*self.view) {
            e.source_mark(veka_ui::views::SourcePos {
                line: span.line,
                col: span.col,
            })
        } else {
            e
        }
    }

    pub fn element(&mut self, e: &Expr) -> R<Element> {
        let mut handlers = Vec::new();
        self.element_h(e, &mut handlers)
    }

    /// As [`element`](Self::element); the `.on(…)`s noted on the way go to the view of the file they follow.
    fn element_h(&mut self, e: &Expr, handlers: &mut Vec<(String, Span, Handler)>) -> R<Element> {
        let span = e.span;
        match &e.kind {
            ExprKind::Ident(n) if self.content_view.as_ref().is_some_and(|(c, _)| c.as_ref() == n) => {
                Ok(self
                    .content_view
                    .as_ref()
                    .map(|(_, v)| v.clone())
                    .expect("the content view"))
            }
            ExprKind::Ident(n) => {
                let v = self.entry_or_view(n, &[], None, handlers, span, &e.cache)?;
                Ok(self.marked(v, span))
            }
            ExprKind::Call {
                callee,
                args,
                trailing,
            } => match &callee.kind {
                ExprKind::Ident(n)
                    if n == "Canvas" && handlers.is_empty() && self.shared.module.view(n).is_none() =>
                {
                    let c = trailing
                        .as_ref()
                        .ok_or_else(|| err(span, "`Canvas { ctx, size in … }`: the closure is missing"))?;
                    Ok(self.canvas(c))
                }
                ExprKind::Ident(n)
                    if n == "GeometryReader"
                        && handlers.is_empty()
                        && self.shared.module.view(n).is_none() =>
                {
                    let c = trailing.as_ref().ok_or_else(|| {
                        err(span, "`GeometryReader { proxy in … }`: the closure is missing")
                    })?;
                    Ok(self.geometry_reader(c))
                }
                ExprKind::Ident(n)
                    if n == "AsyncImage"
                        && trailing.is_some()
                        && handlers.is_empty()
                        && self.shared.module.view(n).is_none() =>
                {
                    let c = trailing.as_ref().expect("a closure");
                    let v = self.async_image(args, c, span)?;
                    Ok(self.marked(v, span))
                }
                ExprKind::Ident(n) => {
                    let v = self.entry_or_view(n, args, trailing.as_ref(), handlers, span, &e.cache)?;
                    Ok(self.marked(v, span))
                }
                ExprKind::Member { recv, name } if name == "on" => {
                    let event = match args.first().map(|a| &a.value.kind) {
                        Some(ExprKind::Ident(ev)) if args.len() == 1 => ev.clone(),
                        _ => {
                            return Err(err(
                                callee.span,
                                "`.on(event) { value in … }`: the name of an event is expected",
                            ));
                        }
                    };
                    let c = trailing
                        .as_ref()
                        .ok_or_else(|| err(callee.span, "`.on(…)`: the closure `{ … }` is missing"))?;
                    handlers.push((event, callee.span, self.handler(c)));
                    self.element_h(recv, handlers)
                }
                ExprKind::Member { recv, name } if name == "onTimelineEvent" => {
                    let tl = match args.first() {
                        Some(a) => match self.eval(&a.value)? {
                            Val::Timeline(t) => t,
                            v => {
                                return Err(err(
                                    a.value.span,
                                    format!("a `@Timeline` is expected, found {}", v.type_name()),
                                ));
                            }
                        },
                        None => {
                            return Err(err(callee.span, "`.onTimelineEvent(timeline, event) { … }`"));
                        }
                    };
                    let filter = match args.get(1).map(|a| &a.value.kind) {
                        Some(ExprKind::Ident(n)) => Some(n.clone()),
                        None => None,
                        Some(_) => {
                            return Err(err(
                                callee.span,
                                "`.onTimelineEvent`: the name of an event is expected",
                            ));
                        }
                    };
                    let c = trailing.as_ref().ok_or_else(|| {
                        err(
                            callee.span,
                            "`.onTimelineEvent(…)`: the closure `{ … }` is missing",
                        )
                    })?;
                    let h = self.handler(c);
                    self.tl_handlers.borrow_mut().push((tl, filter, h));
                    self.element_h(recv, handlers)
                }
                ExprKind::Member { recv, name } if self.is_plugin_view(recv, name) => {
                    let v = self.plugin_view(recv, name, args, trailing.as_ref(), span)?;
                    Ok(self.marked(v, span))
                }
                ExprKind::Member { recv, name } => {
                    let child = self.element_h(recv, handlers)?;
                    self.modifier(child, name, args, trailing.as_ref(), callee.span, &e.cache)
                }
                _ => Err(err(span, "a view is expected")),
            },
            ExprKind::Member { recv, name } if self.is_plugin_view(recv, name) => {
                let v = self.plugin_view(recv, name, &[], None, span)?;
                Ok(self.marked(v, span))
            }
            ExprKind::Member { recv, name } => {
                let child = self.element_h(recv, handlers)?;
                self.modifier(child, name, &[], None, span, &e.cache)
            }
            ExprKind::Ternary { cond, then, els } => {
                if self.bool(cond)? {
                    self.element_h(then, handlers)
                } else {
                    self.element_h(els, handlers)
                }
            }
            _ => Err(err(span, "a view is expected (`Text(…)`, `VStack { … }`…)")),
        }
    }

    /// `prefix.Name`: a view of a plugin (a capital letter; `prefix` is a plugin's and not a local name).
    fn is_plugin_view(&self, recv: &Expr, name: &str) -> bool {
        matches!(&recv.kind, ExprKind::Ident(p)
            if name.starts_with(|c: char| c.is_ascii_uppercase())
                && crate::is_plugin_prefix(p)
                && self.lookup_at(p, &recv.cache.back).is_none())
    }

    /// `dock.Space(layout: $disposition) { … }`: the plugin builds the view from its arguments (values and
    /// `$` bindings, with their labels) and the views of the block.
    fn plugin_view(
        &mut self,
        recv: &Expr,
        name: &str,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Element> {
        let ExprKind::Ident(p) = &recv.kind else {
            return Err(err(span, "a view is expected"));
        };
        let full = format!("{p}.{name}");
        let Some(system) = self.host.system() else {
            return Err(err(
                span,
                format!("`{full}`: plugins are not loaded in this host"),
            ));
        };
        let mut values = Vec::with_capacity(args.len());
        for a in args {
            values.push((a.label.clone(), self.eval(&a.value)?));
        }
        let children = match trailing {
            Some(c) => self.body(&c.body)?,
            None => Vec::new(),
        };
        let dir = self.host.source_dir.borrow().clone();
        match system.view_in(&full, &values, children, dir.as_deref()) {
            Some(r) => r.map_err(|m| err(span, format!("`{full}`: {m}"))),
            None => Err(err(
                span,
                format!("`{full}`: the plugin `{p}` has no view `{name}`"),
            )),
        }
    }

    /// `PluginView(name: "lyoka.Inspector")`: the view of a plugin named by a value (a panel of the editor),
    /// without arguments.
    fn plugin_view_named(&mut self, args: &[Arg], span: Span) -> R<Element> {
        let full = match args {
            [a] if matches!(a.label.as_deref(), None | Some("name")) => match self.eval(&a.value)? {
                Val::Str(s) => s.to_string(),
                v => {
                    return Err(err(
                        a.value.span,
                        format!("`PluginView(name:)`: a name is expected, found {}", v.type_name()),
                    ));
                }
            },
            _ => return Err(err(span, "`PluginView(name: \"prefix.Vue\")`")),
        };
        let Some(system) = self.host.system() else {
            return Err(err(
                span,
                format!("`{full}`: plugins are not loaded in this host"),
            ));
        };
        let dir = self.host.source_dir.borrow().clone();
        match system.view_in(&full, &[], Vec::new(), dir.as_deref()) {
            Some(r) => r.map_err(|m| err(span, format!("`{full}`: {m}"))),
            None => Err(err(span, format!("`{full}`: no plugin has this view"))),
        }
    }

    /// A closure `{ value in … }` that acts in this context.
    fn handler(&self, c: &Closure) -> Handler {
        let cx = self.clone();
        let body = c.body.clone();
        let param = c.params.first().cloned();
        Rc::new(move |v| {
            let mut cx = cx.clone();
            if let Some(p) = &param {
                cx.locals.push((p.clone(), v));
            }
            if let Err(d) = cx.act(&body) {
                crate::program::report(d);
            }
        })
    }

    /// `Item(title: …, price: …) { content of the slot }`: what the caller gives to a view of the file.
    fn instance(
        &mut self,
        decl: &ViewDecl,
        args: &[Arg],
        trailing: Option<&Closure>,
        handlers: &mut Vec<(String, Span, Handler)>,
    ) -> R<Instance> {
        let mut inst = Instance::default();
        let mut positional = decl.params.iter();
        for a in args {
            let name = match &a.label {
                Some(l) => l.clone(),
                None => match positional.find(|p| !inst.params.contains_key(&p.name)) {
                    Some(p) => p.name.clone(),
                    None => return Err(err(a.value.span, format!("`{}`: too many arguments", decl.name))),
                },
            };
            if let Some(p) = decl.params.iter().find(|p| p.name == name) {
                if inst.params.contains_key(&name) {
                    return Err(err(
                        a.value.span,
                        format!("`{}`: `{name}` is given twice", decl.name),
                    ));
                }
                let v = self.eval(&a.value)?;
                let v = check_type(&p.ty, v, a.value.span)
                    .map_err(|d| err(d.span, format!("`{}`: `{name}`: {}", decl.name, d.message)))?;
                inst.params.insert(name, v);
            } else if decl.slots.contains(&name) {
                inst.slots.insert(
                    name,
                    SlotVal::Expr(Box::new(self.clone()), Rc::new(a.value.clone())),
                );
            } else {
                let names = decl
                    .params
                    .iter()
                    .map(|p| p.name.as_str())
                    .chain(decl.slots.iter().map(String::as_str));
                return Err(err(
                    a.value.span,
                    format!(
                        "`{}` has no parameter `{name}`{}",
                        decl.name,
                        suggest(&name, names)
                    ),
                ));
            }
        }
        if let Some(c) = trailing {
            let Some(first) = decl.slots.first() else {
                return Err(err(
                    c_span(c, a_span(args)),
                    format!("`{}` has no `@Slot`: no `{{ … }}`", decl.name),
                ));
            };
            inst.slots.insert(
                first.clone(),
                SlotVal::Body(Box::new(self.clone()), c.body.clone()),
            );
        }
        for p in &decl.params {
            if p.default.is_none() && !inst.params.contains_key(&p.name) {
                return Err(err(
                    a_span(args),
                    format!("`{}`: the parameter `{}` is missing", decl.name, p.name),
                ));
            }
        }
        for (name, at, h) in handlers.drain(..) {
            if !decl.events.iter().any(|e| e.name == name) {
                let names = decl.events.iter().map(|e| e.name.as_str());
                return Err(err(
                    at,
                    format!("`{}` has no `@Event {name}`{}", decl.name, suggest(&name, names)),
                ));
            }
            inst.handlers.borrow_mut().insert(name, h);
        }
        Ok(inst)
    }

    fn modifier(
        &mut self,
        child: Element,
        name: &str,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
        cache: &Cache,
    ) -> R<Element> {
        // The entry of the schema, found once for this site.
        if let Some(Some(entry)) = cache.entry.get()
            && entry.kind == EntryKind::Modifier
        {
            return self.build(entry, args, trailing, vec![child], span);
        }
        if name == "onChange" {
            let c = trailing.ok_or_else(|| {
                err(
                    span,
                    "`.onChange(of: value) { new in … }`: the closure is missing",
                )
            })?;
            let a = args
                .first()
                .ok_or_else(|| err(span, "`.onChange(of: …)`: the value to watch is missing"))?;
            let value = self.eval(&a.value)?;
            let key = veka_ui::views::value_key(&value.to_string());
            let cx = self.clone();
            let body = Rc::new(c.clone());
            return Ok(child.on_change(key, move || {
                let mut cx = cx.clone();
                if let Some(p) = body.params.first() {
                    cx.locals.push((p.clone(), value.clone()));
                }
                if let Err(d) = cx.act(&body.body) {
                    crate::program::report(d);
                }
            }));
        }
        // `.onOpenURL { url in … }`: what a click on a link of the views inside does, instead of the browser.
        if name == "onOpenURL" {
            let c = trailing.ok_or_else(|| err(span, "`.onOpenURL { url in … }`: the closure is missing"))?;
            let h = self.handler_n(c);
            return Ok(child.on_open_url(move |url| h(vec![Val::Str(Rc::from(url))])));
        }
        if DATA_MODIFIERS.contains(&name) {
            return self.data_modifier(child, name, args, trailing, span);
        }
        if name == "navigationDestination" {
            return self.navigation_destination(child, args, trailing, span);
        }
        if name == "phaseAnimator" {
            return self.phase_animator(child, args, trailing, span);
        }
        // `.accessibilityAdjustableAction { direction in … }`: `direction` is `.increment` or `.decrement`.
        if name == "accessibilityAdjustableAction" {
            let c = trailing.ok_or_else(|| {
                err(
                    span,
                    "`.accessibilityAdjustableAction { direction in … }`: the closure is missing",
                )
            })?;
            let cx = self.clone();
            let c = Rc::new(c.clone());
            return Ok(child.accessibility_adjustable_action(move |d| {
                let mut cx = cx.clone();
                if let Some(p) = c.params.first() {
                    let name = match d {
                        veka_ui::views::AccessibilityAdjustmentDirection::Increment => "increment",
                        veka_ui::views::AccessibilityAdjustmentDirection::Decrement => "decrement",
                    };
                    cx.locals.push((
                        p.clone(),
                        Val::Sym(Rc::new(Sym {
                            name: name.into(),
                            args: None,
                            chain: Vec::new(),
                        })),
                    ));
                }
                if let Err(e) = cx.act(&c.body) {
                    crate::program::report(e);
                }
            }));
        }
        if let Some(e) = self.gesture_modifier(&child, name, args, trailing, span)? {
            return Ok(e);
        }
        if let Some(e) = self.drag_modifier(&child, name, args, trailing, span)? {
            return Ok(e);
        }
        if name == "sourcePicker" {
            return self.source_picker(child, args, trailing, span);
        }
        if name == "onSourceDrop" {
            return self.source_drop(child, args, trailing, span);
        }
        if name == "onCursorChange" || name == "onOptionClick" {
            // `.onCursorChange { c in … }`, and `.onOptionClick { c in … }` with the place clicked.
            let c =
                trailing.ok_or_else(|| err(span, "`.onCursorChange { c in … }`: the closure is missing"))?;
            let cx = self.clone();
            let body = Rc::new(c.clone());
            let run = move |info: veka_ui::views::CursorInfo| {
                let mut cx = cx.clone();
                if let Some(p) = body.params.first() {
                    let n = |v: usize| Val::Int(v as i64);
                    let f = |v: f32| Val::Float(f64::from(v));
                    cx.locals.push((
                        p.clone(),
                        Val::record([
                            ("line", n(info.line)),
                            ("column", n(info.column)),
                            ("offset", n(info.offset)),
                            ("x", f(info.rect.x())),
                            ("y", f(info.rect.y())),
                            ("width", f(info.rect.width())),
                            ("height", f(info.rect.height())),
                        ]),
                    ));
                }
                if let Err(d) = cx.act(&body.body) {
                    crate::program::report(d);
                }
            };
            return Ok(if name == "onOptionClick" {
                child.on_option_click(run)
            } else {
                child.on_cursor_change(run)
            });
        }
        if name == "onDelete" {
            let c = trailing.ok_or_else(|| err(span, "`.onDelete { ids in … }`: the closure is missing"))?;
            let cx = self.clone();
            let body = Rc::new(c.clone());
            return Ok(child.on_delete(move |keys| {
                let mut cx = cx.clone();
                let ids: Vec<Val> = keys
                    .into_iter()
                    .map(|k| match k {
                        Key::Int(i) => Val::Int(i),
                        Key::Str(s) => Val::Str(s),
                    })
                    .collect();
                if let Some(p) = body.params.first() {
                    cx.locals.push((p.clone(), Val::Array(Rc::new(ids))));
                }
                if let Err(d) = cx.act(&body.body) {
                    crate::program::report(d);
                }
            }));
        }
        if name == "id" || name == "tag" {
            let a = args
                .first()
                .ok_or_else(|| err(span, "`.id(…)`: an identifier is expected"))?;
            let key = match self.eval(&a.value)? {
                Val::Int(i) => Key::Int(i),
                Val::Str(s) => Key::Str(s),
                v => Key::Str(Rc::from(v.to_string())),
            };
            return Ok(child.id(key));
        }
        let shared = self.shared.clone();
        match shared.schema.get(name) {
            Some(entry) if entry.kind == EntryKind::Modifier => {
                let _ = cache.entry.set(Some(entry.clone()));
                self.build(entry, args, trailing, vec![child], span)
            }
            Some(_) => Err(err(span, format!("`{name}` is a view, not a modifier"))),
            None => {
                let mods = shared
                    .schema
                    .entries()
                    .filter(|e| e.kind == EntryKind::Modifier)
                    .map(|e| e.name);
                Err(err(
                    span,
                    format!(
                        "unknown modifier `.{name}`{}",
                        suggest(
                            name,
                            mods.chain([
                                "id",
                                "tag",
                                "onDelete",
                                "onOpenURL",
                                "onCursorChange",
                                "onOptionClick",
                                "sourcePicker",
                                "onSourceDrop",
                                "onChange",
                                "navigationDestination",
                            ])
                            .chain(DATA_MODIFIERS.iter().copied())
                            .chain(crate::gestures::MODIFIERS.iter().copied())
                            .chain(crate::gestures::DRAG_MODIFIERS.iter().copied())
                        )
                    ),
                ))
            }
        }
    }

    /// `.sourcePicker(picking: on, selected: place) { place in … }`: while `picking`, a click in the subtree
    /// (without ⌥ or Alt held, which uses the preview) picks the innermost declaration of a previewed file
    /// (`VkPreview`) and gives its place
    /// (`{ line, column, chain }`, `chain` from it up to the outermost declaration that contains it); the
    /// declaration at `selected` is outlined.
    fn source_picker(
        &mut self,
        child: Element,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Element> {
        let c = trailing.ok_or_else(|| {
            err(
                span,
                "`.sourcePicker(picking: …) { place in … }`: the closure is missing",
            )
        })?;
        let mut picking = true;
        let mut selected = None;
        let mut flagged = Vec::new();
        let mut frame = None;
        for a in args {
            match a.label.as_deref() {
                Some("picking") => picking = self.bool(&a.value)?,
                Some("selected") => selected = source_pos(&self.eval(&a.value)?),
                // `flagged: [place]`: declarations outlined in the warning color (design check findings).
                Some("flagged") => {
                    if let Val::Array(items) = self.eval(&a.value)? {
                        flagged = items.iter().filter_map(source_pos).collect();
                    }
                }
                // `frame: $rect`: `[x, y, width, height]` of the selected declaration in the window, `[]` for
                // none.
                Some("frame") => {
                    if let Val::Binding(b) = self.eval(&a.value)? {
                        frame = Some(b);
                    }
                }
                l => {
                    return Err(err(
                        a.value.span,
                        format!(
                            "`.sourcePicker` has no parameter `{}` (picking, selected, flagged, frame)",
                            l.unwrap_or("_")
                        ),
                    ));
                }
            }
        }
        let cx = self.clone();
        let body = Rc::new(c.clone());
        let place = |pos: &veka_ui::views::SourcePos| {
            Val::record([
                ("line", Val::Int(i64::from(pos.line))),
                ("column", Val::Int(i64::from(pos.col))),
            ])
        };
        Ok(child.source_picker_framed(
            picking,
            selected,
            flagged,
            move |chain| {
                let Some(pos) = chain.first() else { return };
                let mut cx = cx.clone();
                if let Some(p) = body.params.first() {
                    // `{ line, column, chain }`: `chain` lists the picked declaration then the ones that
                    // contain it (`chain[1]` is its parent), each as `{ line, column }`.
                    let picked = Val::record([
                        ("line", Val::Int(i64::from(pos.line))),
                        ("column", Val::Int(i64::from(pos.col))),
                        ("chain", Val::Array(Rc::new(chain.iter().map(place).collect()))),
                    ]);
                    cx.locals.push((p.clone(), picked));
                }
                if let Err(d) = cx.act(&body.body) {
                    crate::program::report(d);
                }
            },
            move |rect| {
                if let Some(b) = &frame {
                    let v = |n: f32| Val::Float(n.into());
                    let rect = rect.map_or(Vec::new(), |r| {
                        vec![v(r.x()), v(r.y()), v(r.width()), v(r.height())]
                    });
                    (b.set)(Val::Array(Rc::new(rect)).to_binding());
                }
            },
        ))
    }

    /// `.onSourceDrop(for: ["veka.view"]) { items, place in … }`: drops on the declarations of a previewed
    /// file (`VkPreview`). The declaration under the pointer is outlined with an insertion line, and a drop
    /// gives the items (as texts) and its place: `{ line, column, chain, edge }`, as `.sourcePicker` gives,
    /// with `edge` `"before"`, `"after"` (along its parent stack) or `"inside"` (an empty container). No
    /// declaration there: `line` and `column` are 0, `chain` is empty and `edge` is `"inside"`.
    fn source_drop(
        &mut self,
        child: Element,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Element> {
        let mut kinds: Vec<Rc<str>> = Vec::new();
        for a in args {
            match a.label.as_deref() {
                Some("for") => {
                    kinds = match self.eval(&a.value)? {
                        Val::Array(xs) => xs
                            .iter()
                            .map(|v| match v {
                                Val::Str(s) => s.clone(),
                                v => Rc::from(v.to_string()),
                            })
                            .collect(),
                        Val::Str(s) => vec![s],
                        v => {
                            return Err(err(
                                a.value.span,
                                format!(
                                    "`.onSourceDrop(for:)`: a kind or a list of kinds is expected, not {}",
                                    v.type_name()
                                ),
                            ));
                        }
                    };
                }
                l => {
                    return Err(err(
                        a.value.span,
                        format!("`.onSourceDrop` has no parameter `{}` (for)", l.unwrap_or("_")),
                    ));
                }
            }
        }
        let c = trailing.ok_or_else(|| {
            err(
                span,
                "`.onSourceDrop(for: …) { items, place in … }`: the closure is missing",
            )
        })?;
        let h = self.handler_n(c);
        let kinds: Vec<&str> = kinds.iter().map(|k| &**k).collect();
        let pos = |p: &veka_ui::views::SourcePos| {
            [
                ("line", Val::Int(i64::from(p.line))),
                ("column", Val::Int(i64::from(p.col))),
            ]
        };
        Ok(child.on_source_drop(&kinds, move |items, place| {
            let items = items
                .iter()
                .map(|i| Val::Str(Rc::from(i.as_text().unwrap_or_default())))
                .collect();
            let [line, column] = place
                .chain
                .first()
                .map(pos)
                .unwrap_or([("line", Val::Int(0)), ("column", Val::Int(0))]);
            let chain = place.chain.iter().map(|p| Val::record(pos(p))).collect();
            let place = Val::record([
                line,
                column,
                ("chain", Val::Array(Rc::new(chain))),
                ("edge", Val::Str(Rc::from(place.edge.as_str()))),
            ]);
            h(vec![Val::Array(Rc::new(items)), place]);
        }))
    }

    /// `.gesture(g)`, `.onHover { inside in … }`, `.onScrollWheel { w in … }`… (`None`: not one of them).
    fn gesture_modifier(
        &mut self,
        child: &Element,
        name: &str,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Option<Element>> {
        use crate::gestures as g;
        if !g::MODIFIERS.contains(&name) {
            return Ok(None);
        }
        let child = child.clone();
        if name.ends_with("esture") {
            let a = args.first().ok_or_else(|| {
                err(
                    span,
                    format!("`.{name}(…)`: a gesture is expected (`DragGesture()…`)"),
                )
            })?;
            let gesture = match self.eval(&a.value)? {
                Val::Gesture(g) => (*g).clone(),
                v => {
                    return Err(err(
                        a.value.span,
                        format!("`.{name}(…)`: a gesture is expected, found {}", v.type_name()),
                    ));
                }
            };
            return Ok(Some(match name {
                "highPriorityGesture" => child.high_priority_gesture(gesture),
                "simultaneousGesture" => child.simultaneous_gesture(gesture),
                _ => child.gesture(gesture),
            }));
        }
        let c =
            trailing.ok_or_else(|| err(span, format!("`.{name} {{ v in … }}`: the closure is missing")))?;
        let h = self.handler(c);
        Ok(Some(match name {
            "onHover" => child.on_hover(move |inside| h(Val::Bool(inside))),
            "onContinuousHover" => child.on_continuous_hover(move |p| h(g::hover(p))),
            "onScrollWheel" => child.on_scroll_wheel(move |w| h(g::wheel(w))),
            _ => child.on_geometry_change(move |r| h(g::rect(r))),
        }))
    }

    /// `.navigationDestination(for: String.self) { value in … }`: the page of a value pushed in the
    /// `NavigationStack` around (`for:` keeps the values of a type: `String`, `Int`, `Double`, `Bool`).
    fn navigation_destination(
        &mut self,
        child: Element,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Element> {
        let c = trailing.ok_or_else(|| {
            err(
                span,
                "`.navigationDestination(for: String.self) { value in … }`: the closure is missing",
            )
        })?;
        let ty = match args.iter().find(|a| a.label.as_deref() == Some("for")) {
            Some(a) => match &a.value.kind {
                ExprKind::Member { recv, name } if name == "self" => match &recv.kind {
                    ExprKind::Ident(t) if ["String", "Int", "Double", "Bool"].contains(&t.as_str()) => {
                        Some(t.clone())
                    }
                    _ => None,
                },
                _ => None,
            }
            .ok_or_else(|| {
                err(
                    a.value.span,
                    "`for:`: `String.self`, `Int.self`, `Double.self` or `Bool.self`",
                )
            })
            .map(Some)?,
            None => None,
        };
        let cx = self.clone();
        let body = Rc::new(c.clone());
        Ok(
            child.navigation_destination_any(std::any::TypeId::of::<veka_ui::schema::Value>(), move |v| {
                let v = Val::from_binding(v.downcast_ref::<veka_ui::schema::Value>()?);
                let fits = matches!(
                    (ty.as_deref(), &v),
                    (None, _)
                        | (Some("String"), Val::Str(_))
                        | (Some("Int"), Val::Int(_))
                        | (Some("Double"), Val::Float(_) | Val::Int(_))
                        | (Some("Bool"), Val::Bool(_))
                );
                if !fits {
                    return None;
                }
                let mut cx = cx.clone();
                if let Some(p) = body.params.first() {
                    cx.locals.push((p.clone(), v));
                }
                Some(match cx.lazy_body(&body.body) {
                    Ok(mut out) if out.len() == 1 && !several(&body.body, true) => out.pop().expect("a page"),
                    Ok(out) => veka_ui::views::stack(veka_ui::Axis::Vertical, Some(0.0), out),
                    Err(d) => {
                        let text = d.to_string();
                        crate::program::report(d);
                        veka_ui::views::Text(text)
                    }
                })
            }),
        )
    }

    /// A closure `{ a, b in … }` that takes several values.
    fn handler_n(&self, c: &Closure) -> Rc<dyn Fn(Vec<Val>)> {
        let cx = self.clone();
        let body = c.body.clone();
        let params = c.params.clone();
        Rc::new(move |vals| {
            let mut cx = cx.clone();
            for (p, v) in params.iter().zip(vals) {
                cx.locals.push((p.clone(), v));
            }
            if let Err(d) = cx.act(&body) {
                crate::program::report(d);
            }
        })
    }

    /// `.draggable("texte", kind: "sorte") { aperçu }`, `.dropDestination(for: ["sorte"], isTargeted: $cible) { items,
    /// location in … }`, `.help("…")`, `.onMove { ids, cible, apres in … }` (`None`: not one of them).
    fn drag_modifier(
        &mut self,
        child: &Element,
        name: &str,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Option<Element>> {
        use crate::gestures as g;
        use veka_ui::views::Payload;
        // `.onKeyPress { press in … }`: any key, given as `press.key` (`"a"`, `"return"`, `"f5"`),
        // `press.shortcut` (`"ctrl+shift+s"`), `press.label` (as shown) and `press.shift`, `press.control`,
        // `press.alt`, `press.meta`.
        if name == "onKeyPress"
            && args.is_empty()
            && let Some(c) = trailing
        {
            let h = self.handler_n(c);
            return Ok(Some(child.clone().on_any_key_press(move |press| {
                h(vec![g::key_press_val(press)]);
                veka_ui::views::KeyPressResult::Handled
            })));
        }
        if !g::DRAG_MODIFIERS.contains(&name) {
            return Ok(None);
        }
        let child = child.clone();
        let labelled = |l: &str| args.iter().find(|a| a.label.as_deref() == Some(l));
        let first = || args.iter().find(|a| a.label.is_none());
        let text = |cx: &mut Self, a: &Arg| -> R<Rc<str>> {
            Ok(match cx.eval(&a.value)? {
                Val::Str(s) => s,
                v => Rc::from(v.to_string()),
            })
        };
        Ok(Some(match name {
            "draggable" => {
                let a = first().ok_or_else(|| err(span, "`.draggable(…)`: a value is expected"))?;
                let data = text(self, a)?;
                let kind = match labelled("kind") {
                    Some(k) => text(self, k)?,
                    None => Rc::from(veka_ui::views::TEXT_KIND),
                };
                let payload = Payload::new(&kind, data.as_bytes());
                // `.draggable("…") { Label(…) }`: the view under the pointer during the drag.
                match trailing {
                    Some(c) => {
                        let mut views = self.body(&c.body)?;
                        let preview = if views.len() == 1 {
                            views.pop().expect("a view")
                        } else {
                            veka_ui::views::stack(veka_ui::Axis::Depth, None, views)
                        };
                        child.draggable_preview(payload, preview)
                    }
                    None => child.draggable(payload),
                }
            }
            "help" => {
                let a = first().ok_or_else(|| err(span, "`.help(…)`: a text or a view is expected"))?;
                // A view (`Image(…)`, `HStack { … }`) shows as it is; anything else as a text.
                let view = match &a.value.kind {
                    ExprKind::Call { .. } => self.element(&a.value).ok(),
                    _ => None,
                };
                match view {
                    Some(v) => child.help_view(v),
                    None => {
                        let t = text(self, a)?;
                        child.help(t.to_string())
                    }
                }
            }
            "dropAccepts" => {
                let c = trailing.ok_or_else(|| {
                    err(span, "`.dropAccepts { items, location in … }`: the closure is missing (it gives `true` or `false`)")
                })?;
                let cx = self.clone();
                let c = Rc::new(c.clone());
                child.drop_accepts(move |items, at| {
                    let mut cx = cx.clone();
                    let items = items
                        .iter()
                        .map(|i| Val::Str(Rc::from(i.as_text().unwrap_or_default())))
                        .collect();
                    for (p, v) in c
                        .params
                        .iter()
                        .zip([Val::Array(Rc::new(items)), g::point_val(at)])
                    {
                        cx.locals.push((p.clone(), v));
                    }
                    match cx.closure_value(&c.body, span) {
                        Ok(v) => v.as_bool().unwrap_or(false),
                        Err(d) => {
                            crate::program::report(d);
                            false
                        }
                    }
                })
            }
            // `.dragOperations(["move", "copy"])` of a source, `.dropOperations([…])` of a destination.
            "dragOperations" | "dropOperations" => {
                let a = first().ok_or_else(|| {
                    err(
                        span,
                        format!("`.{name}([\"copy\", \"move\", \"link\"])`: a list of operations is missing"),
                    )
                })?;
                let list = match self.eval(&a.value)? {
                    Val::Array(xs) => xs.to_vec(),
                    v => vec![v],
                };
                let mut operations = Vec::new();
                for v in &list {
                    operations.push(g::operation_of(v).flatten().ok_or_else(|| {
                        err(
                            a.value.span,
                            format!("`.{name}`: `{v}` is not an operation (\"copy\", \"move\" or \"link\")"),
                        )
                    })?);
                }
                if name == "dragOperations" {
                    child.drag_operations(&operations)
                } else {
                    child.drop_operations(&operations)
                }
            }
            // `.behindWindow(picture, screens()[0].frame)`: what the materials of the window bend.
            "behindWindow" => {
                let mut given = args.iter().filter(|a| a.label.is_none());
                let (Some(image), Some(frame)) = (given.next(), given.next()) else {
                    return Err(err(
                        span,
                        "`.behindWindow(image, frame)`: an image and its frame on the screen (`screens()[0].frame`) are needed",
                    ));
                };
                let picture = match self.eval(&image.value)? {
                    Val::Image(i) => i,
                    v => {
                        return Err(err(
                            image.value.span,
                            format!(
                                "`.behindWindow`: an image (`loadImage(…)`) is needed, not {}",
                                v.type_name()
                            ),
                        ));
                    }
                };
                let place = self.eval(&frame.value)?;
                let side = |name: &str| {
                    place.get(name).and_then(|v| v.as_f64()).ok_or_else(|| {
                        err(
                            frame.value.span,
                            "`.behindWindow`: the frame needs `x`, `y`, `width` and `height` (`screens()[0].frame`)",
                        )
                    })
                };
                let [x, y, w, h] =
                    [side("x")?, side("y")?, side("width")?, side("height")?].map(|v| v as f32);
                child.behind_window(&picture, veka_ui::Rect::new(x, y, w, h))
            }
            // `.onDragEnded { operation in … }`: `"copy"`, `"move"`, `"link"` or `"none"`.
            "onDragEnded" => {
                let c = trailing
                    .ok_or_else(|| err(span, "`.onDragEnded { operation in … }`: the closure is missing"))?;
                let h = self.handler_n(c);
                child.on_drag_ended(move |o| h(vec![g::operation_val(o)]))
            }
            // `.dropOperation { items, location, requested, allowed in "move" }` (`"none"` refuses).
            "dropOperation" => {
                let c = trailing.ok_or_else(|| {
                    err(span, "`.dropOperation { items, location, requested, allowed in … }`: the closure is missing (it gives \"copy\", \"move\", \"link\" or \"none\")")
                })?;
                let cx = self.clone();
                let c = Rc::new(c.clone());
                child.drop_operation(move |p| {
                    let mut cx = cx.clone();
                    let items = p
                        .items
                        .iter()
                        .map(|i| Val::Str(Rc::from(i.as_text().unwrap_or_default())))
                        .collect();
                    let allowed = p
                        .offer
                        .allowed
                        .iter()
                        .map(|o| g::operation_val(Some(o)))
                        .collect();
                    for (p, v) in c.params.iter().zip([
                        Val::Array(Rc::new(items)),
                        g::point_val(p.location),
                        g::operation_val(p.offer.requested),
                        Val::Array(Rc::new(allowed)),
                    ]) {
                        cx.locals.push((p.clone(), v));
                    }
                    let answer = cx.closure_value(&c.body, span).and_then(|v| {
                        g::operation_of(&v)
                            .ok_or_else(|| err(span, format!("`.dropOperation`: `{v}` is not an operation")))
                    });
                    answer.unwrap_or_else(|d| {
                        crate::program::report(d);
                        None
                    })
                })
            }
            // `.dropHint { items, location in "Attacher \(items[0]) à Pièce" }`, or `.refused("raison")`
            // to refuse there and say why; `""` shows nothing.
            "dropHint" => {
                let c = trailing.ok_or_else(|| {
                    err(span, "`.dropHint { items, location in … }`: the closure is missing (it gives a text or `.refused(\"reason\")`)")
                })?;
                let cx = self.clone();
                let c = Rc::new(c.clone());
                child.drop_hint(move |items, at| {
                    let mut cx = cx.clone();
                    let items = items
                        .iter()
                        .map(|i| Val::Str(Rc::from(i.as_text().unwrap_or_default())))
                        .collect();
                    for (p, v) in c
                        .params
                        .iter()
                        .zip([Val::Array(Rc::new(items)), g::point_val(at)])
                    {
                        cx.locals.push((p.clone(), v));
                    }
                    match cx.closure_value(&c.body, span) {
                        Ok(Val::Sym(s)) if s.name == "refused" => {
                            let why = match s.args.as_deref() {
                                Some([(_, Val::Str(t)), ..]) => t.to_string(),
                                Some([(_, v), ..]) => v.to_string(),
                                _ => String::new(),
                            };
                            Some(veka_ui::views::DropHint::Refused(why))
                        }
                        Ok(Val::Unit) => None,
                        Ok(Val::Str(t)) if t.is_empty() => None,
                        Ok(v) => Some(veka_ui::views::DropHint::Label(v.to_string())),
                        Err(d) => {
                            crate::program::report(d);
                            None
                        }
                    }
                })
            }
            "onEditingChanged" => {
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        "`.onEditingChanged { editing in … }`: the closure is missing",
                    )
                })?;
                let h = self.handler_n(c);
                child.on_editing_changed(move |editing| h(vec![Val::Bool(editing)]))
            }
            // `.scrollTransition { content, phase in content.opacity(phase.isIdentity ? 1 : 0.3) }` and
            // `.visualEffect { content, proxy in content.offset(y: proxy.scrollView.minY * -0.5) }`: an effect
            // that follows the scroll or the frame.
            "scrollTransition" | "visualEffect" => {
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        format!("`.{name} {{ content, … in … }}`: the closure is missing"),
                    )
                })?;
                let cx = self.clone();
                let body = c.body.clone();
                let params = c.params.clone();
                let run = move |vals: Vec<Val>| -> Option<veka_ui::views::VisualEffect> {
                    let mut cx = cx.clone();
                    for (p, v) in params.iter().zip(vals) {
                        cx.locals.push((p.clone(), v));
                    }
                    match cx.closure_value(&body, span) {
                        Ok(Val::Effect(e)) => Some(e),
                        Ok(v) => {
                            crate::program::report(err(
                                span,
                                format!(
                                    "the closure must give `content` with modifiers, not {}",
                                    v.type_name()
                                ),
                            ));
                            None
                        }
                        Err(d) => {
                            crate::program::report(d);
                            None
                        }
                    }
                };
                if name == "scrollTransition" {
                    let axis = match labelled("axis") {
                        Some(a) => match self.eval(&a.value)? {
                            Val::Sym(s) if s.name == "horizontal" => Some(veka_ui::Axis::Horizontal),
                            Val::Sym(s) if s.name == "vertical" => Some(veka_ui::Axis::Vertical),
                            v => {
                                return Err(err(
                                    a.value.span,
                                    format!(
                                        "`.scrollTransition(axis:)`: `.horizontal` or `.vertical`, not {v}"
                                    ),
                                ));
                            }
                        },
                        None => None,
                    };
                    child.scroll_transition_axis(axis, move |e, phase| {
                        let phase = Val::record([
                            ("value", Val::Float(phase.value as f64)),
                            ("isIdentity", Val::Bool(phase.is_identity())),
                        ]);
                        run(vec![Val::Effect(e), phase]).unwrap_or(e)
                    })
                } else {
                    child.visual_effect(move |e, proxy| {
                        run(vec![Val::Effect(e), proxy_val(proxy)]).unwrap_or(e)
                    })
                }
            }
            // `.onScrollVisibilityChange(threshold: 0.5) { visible in … }`.
            "onScrollVisibilityChange" => {
                let threshold = match labelled("threshold").or_else(first) {
                    Some(a) => self.eval(&a.value)?.as_f64().unwrap_or(0.5) as f32,
                    None => 0.5,
                };
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        "`.onScrollVisibilityChange { visible in … }`: the closure is missing",
                    )
                })?;
                let h = self.handler_n(c);
                child.on_scroll_visibility_change(threshold, move |v| h(vec![Val::Bool(v)]))
            }
            // `.scrollPosition(id: $row)`: the id (`.id(…)`, a number or a text) of the view at the start.
            "scrollPosition" => {
                let b = match labelled("id").or_else(first) {
                    Some(a) => match self.eval(&a.value)? {
                        Val::Binding(b) => b,
                        v => {
                            return Err(err(
                                a.value.span,
                                format!(
                                    "`.scrollPosition(id:)`: a state is expected (`$name`), not {}",
                                    v.type_name()
                                ),
                            ));
                        }
                    },
                    None => return Err(err(span, "`.scrollPosition(id: $name)`: the state is missing")),
                };
                use veka_ui::schema::Value;
                let (get, set) = (b.get.clone(), b.set.clone());
                let bind = veka_ui::views::Bind::new(
                    move || match get() {
                        Value::Int(i) => Some(veka_ui::Key::Int(i)),
                        Value::Float(f) => Some(veka_ui::Key::Int(f as i64)),
                        Value::String(s) => Some(veka_ui::Key::Str(s)),
                        _ => None,
                    },
                    move |k: Option<veka_ui::Key>| match k {
                        Some(veka_ui::Key::Int(i)) => set(Value::Int(i)),
                        Some(veka_ui::Key::Str(s)) => set(Value::String(s)),
                        None => {}
                    },
                );
                child.scroll_position(bind)
            }
            // `.fileImporter(isPresented: $show, allowedContentTypes: ["png", "jpg"],
            // allowsMultipleSelection: true) { paths in … }`: the Open dialog of the system.
            // `.fileExporter(isPresented: $show, text: notes, defaultFilename: "notes.txt") { path in … }`:
            // the Save dialog, then the text written there.
            "fileImporter" | "fileExporter" => {
                let presented = match labelled("isPresented") {
                    Some(a) => match self.eval(&a.value)? {
                        Val::Binding(b) => b,
                        v => {
                            return Err(err(
                                a.value.span,
                                format!(
                                    "`.{name}(isPresented:)`: a state is expected (`$name`), not {}",
                                    v.type_name()
                                ),
                            ));
                        }
                    },
                    None => {
                        return Err(err(
                            span,
                            format!("`.{name}(isPresented: $show)`: the state is missing"),
                        ));
                    }
                };
                let (get, set) = (presented.get.clone(), presented.set.clone());
                let shown = veka_ui::views::Bind::new(
                    move || matches!(get(), veka_ui::schema::Value::Bool(true)),
                    move |v| set(veka_ui::schema::Value::Bool(v)),
                );
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        format!("`.{name}(…) {{ path in … }}`: the closure is missing"),
                    )
                })?;
                let h = self.handler_n(c);
                let path_val =
                    |p: &std::path::Path| Val::Str(Rc::from(p.to_string_lossy().replace('\\', "/")));
                if name == "fileImporter" {
                    let mut exts: Vec<String> = Vec::new();
                    if let Some(a) = labelled("allowedContentTypes") {
                        match self.eval(&a.value)? {
                            Val::Array(items) => exts.extend(items.iter().map(|v| match v {
                                Val::Str(s) => s.to_string(),
                                v => v.to_string(),
                            })),
                            Val::Str(s) => exts.push(s.to_string()),
                            _ => {}
                        }
                    }
                    let allowed = exts
                        .iter()
                        .map(|e| veka_ui::ContentType::new(e.to_uppercase(), &[e.as_str()]))
                        .collect();
                    let multiple = match labelled("allowsMultipleSelection") {
                        Some(a) => self.eval(&a.value)?.as_bool().unwrap_or(false),
                        None => false,
                    };
                    child.file_importer(shown, allowed, multiple, move |r| {
                        if let Ok(paths) = r {
                            h(vec![Val::Array(Rc::new(
                                paths.iter().map(|p| path_val(p)).collect(),
                            ))]);
                        }
                    })
                } else {
                    let content = match labelled("text") {
                        Some(a) => text(self, a)?,
                        None => {
                            return Err(err(span, "`.fileExporter(text: …)`: the text to save is missing"));
                        }
                    };
                    let name_arg = match labelled("defaultFilename") {
                        Some(a) => text(self, a)?.to_string(),
                        None => "Untitled.txt".to_owned(),
                    };
                    let ext = std::path::Path::new(&name_arg)
                        .extension()
                        .map(|e| e.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "txt".to_owned());
                    let kind = veka_ui::ContentType::new(ext.to_uppercase(), &[ext.as_str()]);
                    child.file_exporter_bytes(
                        shown,
                        move || Ok(content.as_bytes().to_vec()),
                        kind,
                        name_arg,
                        move |r| match r {
                            Ok(p) => h(vec![path_val(&p)]),
                            Err(e) => eprintln!("Veka: `.fileExporter`: {e}"),
                        },
                    )
                }
            }
            // `.onDropMove { items, location in … }`: each move of a drag the destinations take.
            "onDropMove" => {
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        "`.onDropMove { items, location in … }`: the closure is missing",
                    )
                })?;
                let h = self.handler_n(c);
                child.on_drop_move(move |items, at| {
                    let items = items
                        .iter()
                        .map(|i| Val::Str(Rc::from(i.as_text().unwrap_or_default())))
                        .collect();
                    h(vec![Val::Array(Rc::new(items)), g::point_val(at)]);
                })
            }
            // `.contextMenuAccepts { location in … }`: `false` opens no context menu there.
            "contextMenuAccepts" => {
                let c = trailing.ok_or_else(|| {
                    err(span, "`.contextMenuAccepts { location in … }`: the closure is missing (it gives `true` or `false`)")
                })?;
                let cx = self.clone();
                let c = Rc::new(c.clone());
                child.context_menu_accepts(move |at| {
                    let mut cx = cx.clone();
                    if let Some(p) = c.params.first() {
                        cx.locals.push((p.clone(), g::point_val(at)));
                    }
                    match cx.closure_value(&c.body, span) {
                        Ok(v) => v.as_bool().unwrap_or(false),
                        Err(d) => {
                            crate::program::report(d);
                            false
                        }
                    }
                })
            }
            // `.onRightClick { location in … }`: before the context menu around opens.
            "onRightClick" => {
                let c = trailing
                    .ok_or_else(|| err(span, "`.onRightClick { location in … }`: the closure is missing"))?;
                let h = self.handler_n(c);
                child.on_right_click(move |at| h(vec![g::point_val(at)]))
            }
            "onScrollGeometryChange" => {
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        "`.onScrollGeometryChange { g in … }`: the closure is missing",
                    )
                })?;
                let h = self.handler_n(c);
                child.on_scroll_geometry_change(move |g| h(vec![g::scroll_geometry_val(g)]))
            }
            "onMove" => {
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        "`.onMove { ids, target, after in … }`: the closure is missing",
                    )
                })?;
                let h = self.handler_n(c);
                child.on_move(move |keys, target, after| {
                    let ids = keys.into_iter().map(g::key_val).collect();
                    h(vec![
                        Val::Array(Rc::new(ids)),
                        g::key_val(target),
                        Val::Bool(after),
                    ]);
                })
            }
            _ => {
                let kinds: Vec<Rc<str>> = match labelled("for") {
                    None => Vec::new(),
                    Some(a) => match self.eval(&a.value)? {
                        Val::Array(xs) => xs
                            .iter()
                            .map(|v| match v {
                                Val::Str(s) => s.clone(),
                                v => Rc::from(v.to_string()),
                            })
                            .collect(),
                        Val::Str(s) => vec![s],
                        v => {
                            return Err(err(
                                a.value.span,
                                format!(
                                    "`.dropDestination(for:)`: a kind or a list of kinds is expected, not {}",
                                    v.type_name()
                                ),
                            ));
                        }
                    },
                };
                let targeted = match labelled("isTargeted") {
                    None => None,
                    Some(a) => match self.eval(&a.value)? {
                        Val::Binding(b) => Some(b),
                        v => {
                            return Err(err(
                                a.value.span,
                                format!(
                                    "`.dropDestination(isTargeted:)`: a state is expected (`$name`), not {}",
                                    v.type_name()
                                ),
                            ));
                        }
                    },
                };
                let c = trailing.ok_or_else(|| {
                    err(
                        span,
                        "`.dropDestination(for: …) { items, location in … }`: the closure is missing",
                    )
                })?;
                let h = self.handler_n(c);
                let kinds: Vec<&str> = kinds.iter().map(|k| &**k).collect();
                let on_drop = move |items: Vec<veka_ui::views::DragItem>, at| {
                    let items = items
                        .iter()
                        .map(|i| Val::Str(Rc::from(i.as_text().unwrap_or_default())))
                        .collect();
                    let operation = g::operation_val(Some(veka_ui::views::drop_operation()));
                    h(vec![Val::Array(Rc::new(items)), g::point_val(at), operation]);
                };
                match targeted {
                    Some(b) => child.drop_destination_targeted(&kinds, on_drop, move |t| {
                        (b.set)(veka_ui::schema::Value::Bool(t))
                    }),
                    None => child.drop_destination(&kinds, on_drop),
                }
            }
        }))
    }

    /// A path that is not a whole one starts from the folder of the `.vk`.
    fn beside_the_file(&self, url: &mut veka_ui::schema::Value) {
        if let veka_ui::schema::Value::String(s) = url
            && !s.is_empty()
            && !s.contains("://")
            && let Some(dir) = &*self.host.source_dir.borrow()
        {
            *s = dir.join(&**s).to_string_lossy().into();
        }
    }

    /// `Image("logo.png")` (read by the system of the host) or `Image(image)` (a value of `loadImage`).
    fn image_view(&mut self, args: &[Arg], span: Span) -> R<Element> {
        let a = args
            .first()
            .ok_or_else(|| err(span, "`Image(…)`: a path or an image is expected"))?;
        // `Image(systemName: "star.fill", variableValue: 0.5)`: a symbol; `Image(symbol: "my.logo")`: a
        // custom one (a `.vkglyph` of the project).
        if matches!(a.label.as_deref(), Some("systemName" | "symbol")) {
            let mut params = veka_ui::schema::Params::new();
            for arg in args {
                let name = match arg.label.as_deref() {
                    Some("systemName" | "symbol") => "name",
                    Some("variableValue") => "variableValue",
                    other => {
                        return Err(err(
                            span,
                            format!(
                                "`Image(systemName:)`: unknown parameter `{}` (possible: systemName, symbol, variableValue)",
                                other.unwrap_or("without a name")
                            ),
                        ));
                    }
                };
                let value = match self.eval(&arg.value)? {
                    Val::Str(s) => veka_ui::schema::Value::String(s),
                    Val::Int(i) => veka_ui::schema::Value::Float(i as f64),
                    Val::Float(f) => veka_ui::schema::Value::Float(f),
                    v => {
                        return Err(err(
                            arg.value.span,
                            format!("`Image(systemName:)`: `{name}` cannot be {}", v.type_name()),
                        ));
                    }
                };
                params = params.with_static(name, value);
            }
            let shared = self.shared.clone();
            return shared
                .schema
                .build("SystemImage", params, Vec::new())
                .map_err(|e| err(span, e.to_string()));
        }
        let image = match self.eval(&a.value)? {
            Val::Image(i) => i,
            Val::Str(path) => {
                // The file named in the code is a part of the app, which does not change.
                let system = match &a.value.kind {
                    ExprKind::Str(parts) if parts.iter().all(|p| matches!(p, StrPart::Text(_))) => {
                        self.host.system.borrow().clone()
                    }
                    _ => self.host.system(),
                };
                let Some(system) = system else {
                    return Err(err(
                        span,
                        "`Image(path)` is only available in a native Veka app (not in this host)",
                    ));
                };
                match system.call("loadImage", &[Val::Str(path)]) {
                    Some(Ok(Val::Image(i))) => i,
                    Some(Ok(_)) => return Err(err(span, "`loadImage` did not give an image")),
                    Some(Err(m)) => return Err(err(span, format!("`Image`: {m}"))),
                    None => return Err(err(span, "`Image`: not supported by this host")),
                }
            }
            v => {
                return Err(err(
                    span,
                    format!(
                        "`Image(…)`: a path or an image is expected, not {}",
                        v.type_name()
                    ),
                ));
            }
        };
        let mut scale = 1.0f32;
        for arg in &args[1..] {
            if arg.label.as_deref() != Some("scale") {
                continue;
            }
            match self.eval(&arg.value)? {
                Val::Int(i) => scale = i as f32,
                Val::Float(f) => scale = f as f32,
                v => {
                    return Err(err(
                        arg.value.span,
                        format!(
                            "`Image(image, scale:)`: a number is expected, not {}",
                            v.type_name()
                        ),
                    ));
                }
            }
        }
        Ok(veka_ui::views::ImageScaled(image, scale))
    }

    fn entry_or_view(
        &mut self,
        name: &str,
        args: &[Arg],
        trailing: Option<&Closure>,
        handlers: &mut Vec<(String, Span, Handler)>,
        span: Span,
        cache: &Cache,
    ) -> R<Element> {
        // A primitive of the schema already seen here (so the name is not a view of the file).
        if let Some(Some(entry)) = cache.entry.get()
            && entry.kind == EntryKind::Primitive
            && handlers.is_empty()
        {
            return self.build(entry, args, trailing, Vec::new(), span);
        }
        let shared = self.shared.clone();
        if let Some(decl) = shared.module.view(name) {
            let inst = self.instance(decl, args, trailing, handlers)?;
            return Ok((self.views)(name, inst));
        }
        if let Some((ev, at, _)) = handlers.first() {
            return Err(err(
                *at,
                format!("`.on({ev})`: `{name}` sends no events (only a view of the file can)"),
            ));
        }
        if name == "PluginView" {
            return self.plugin_view_named(args, span);
        }
        if name == "VkPreview" {
            let vals = self.args(args)?;
            let system = self.host.system();
            let dir = self.host.source_dir.borrow().clone();
            // The previewed app reads its own translations, not those of the app showing it.
            return crate::program::preview(&shared, system, dir, &vals, cache)
                .map(|e| e.string_table(None))
                .map_err(|m| err(span, m));
        }
        if name == "Image" {
            return self.image_view(args, span);
        }
        if name == "OutlineGroup" {
            return self.outline_group(args, trailing, span);
        }
        if name == "Table" {
            return self.table(args, trailing, span);
        }
        if name == "Slot" {
            let Some(slot) = slot_name_args(args) else {
                return Err(err(span, "`Slot(name)`: the name of a `@Slot` is expected"));
            };
            let varies = matches!(self.slots.get(slot), Some(SlotVal::Body(_, body)) if several(body, false));
            let mut items = self.slot(slot, span)?;
            return Ok(match items.len() {
                1 if !varies => items.pop().expect("one element"),
                _ => shared
                    .schema
                    .build("VStack", Params::new(), items)
                    .map_err(|e| err(span, e.to_string()))?,
            });
        }
        match shared.schema.get(name) {
            Some(entry) if entry.kind == EntryKind::Primitive => {
                let _ = cache.entry.set(Some(entry.clone()));
                self.build(entry, args, trailing, Vec::new(), span)
            }
            Some(_) => Err(err(
                span,
                format!("`{name}` is a modifier: write `.{name}(…)` after a view"),
            )),
            None => {
                let views = shared.module.views().map(|v| v.name.as_str());
                let prims = shared
                    .schema
                    .entries()
                    .filter(|e| e.kind == EntryKind::Primitive)
                    .map(|e| e.name);
                Err(err(
                    span,
                    format!("unknown view `{name}`{}", suggest(name, prims.chain(views))),
                ))
            }
        }
    }

    /// `OutlineGroup(data, children: .children) { node in … }`: a tree whose nodes unfold. `selection:
    /// $choice` shows it in a list whose rows are selected, `expanded: $open` (an array of identities) keeps
    /// the open nodes, and `reveal: $target` opens the parents of a node and scrolls to it. The data are
    /// records; the field `children:` (`.children` by default) gives the children of a node, and a field `id`
    /// (or that of `id:`) its identity.
    fn outline_group(&mut self, args: &[Arg], trailing: Option<&Closure>, span: Span) -> R<Element> {
        let body = trailing.ok_or_else(|| {
            err(
                span,
                "`OutlineGroup(data, children: .children) { node in … }`: the closure is missing",
            )
        })?;
        let mut data = None;
        let (mut kids, mut id) = (Rc::<str>::from("children"), Rc::<str>::from("id"));
        let (mut indent, mut expanded) = (None, false);
        let (mut open_items, mut selection, mut reveal) = (None, None, None);
        for a in args {
            let field = |cx: &Self, what: &str| -> R<Rc<str>> {
                let v = cx.eval(&a.value)?;
                v.enum_name().map(Rc::from).ok_or_else(|| {
                    err(
                        a.value.span,
                        format!("`{what}:`: the name of a field is expected (`.{what}`)"),
                    )
                })
            };
            match a.label.as_deref() {
                None if data.is_none() => data = Some(self.eval(&a.value)?),
                Some("children") => kids = field(self, "children")?,
                Some("id") => id = field(self, "id")?,
                Some("indent") => {
                    indent = Some(
                        self.eval(&a.value)?
                            .as_f64()
                            .ok_or_else(|| err(a.value.span, "`indent:`: a number is expected"))?
                            as f32,
                    );
                }
                Some("expanded") => match self.eval(&a.value)? {
                    Val::Binding(b) => open_items = Some(veka_ui::views::Bind::keys_from_binding(b)),
                    v => {
                        expanded = v.as_bool().ok_or_else(|| {
                            err(
                                a.value.span,
                                "`expanded:`: `true`, `false` or an array state (`$open`) is expected",
                            )
                        })?;
                    }
                },
                Some("selection") => match self.eval(&a.value)? {
                    Val::Binding(b) => selection = Some(veka_ui::views::ListSelection::from_binding(b)),
                    _ => return Err(err(a.value.span, "`selection:`: a state is expected (`$choice`)")),
                },
                Some("reveal") => match self.eval(&a.value)? {
                    Val::Binding(b) => reveal = Some(veka_ui::views::Bind::key_from_binding(b)),
                    _ => return Err(err(a.value.span, "`reveal:`: a state is expected (`$target`)")),
                },
                Some(l) => {
                    return Err(err(
                        a.value.span,
                        format!(
                            "`OutlineGroup` has no parameter `{l}`{}",
                            suggest(
                                l,
                                ["children", "id", "indent", "expanded", "selection", "reveal"].into_iter()
                            )
                        ),
                    ));
                }
                None => return Err(err(a.value.span, "`OutlineGroup`: too many arguments")),
            }
        }
        let data = data.ok_or_else(|| err(span, "`OutlineGroup`: a collection is expected"))?;
        let roots = data
            .items()
            .ok_or_else(|| err(span, "`OutlineGroup` goes through an array of records"))?;
        let body = Rc::new(body.clone());
        let cx = self.clone();
        let children = move |v: &Val| v.get(&kids).and_then(|c| c.items()).unwrap_or_default();
        let row = move |v: &Val| {
            let mut cx = cx.clone();
            if let Some(p) = body.params.first() {
                cx.locals.push((p.clone(), v.clone()));
            }
            match cx.body(&body.body) {
                Ok(mut out) if out.len() == 1 && !several(&body.body, false) => out.pop().expect("a line"),
                Ok(out) => veka_ui::views::stack(veka_ui::Axis::Vertical, Some(0.0), out),
                Err(d) => {
                    let text = d.to_string();
                    crate::program::report(d);
                    veka_ui::views::Text(text)
                }
            }
        };
        let key = move |v: &Val| match v.get(&id) {
            Some(Val::Int(k)) => Some(Key::Int(k)),
            Some(Val::Str(k)) => Some(Key::Str(k)),
            _ => None,
        };
        let mut g = veka_ui::views::OutlineGroup(roots, children, row)
            .id(key)
            .expanded(expanded);
        if let Some(i) = indent {
            g = g.indent(i);
        }
        if let Some(o) = open_items {
            g = g.expanded_items(o);
        }
        if let Some(sel) = selection {
            g = g.selection(sel);
        }
        if let Some(r) = reveal {
            g = g.reveal(r);
        }
        Ok(veka_ui::View::into_element(g))
    }

    /// `Table(data, selection: $choice, id: .name) { TableColumn("Name", value: .name) … }`: rows in columns.
    /// A `value:` column shows this field and sorts by it; its closure `{ row in … }`, if it has one, gives
    /// the cell. `.width(80)` sets its width, `.width(min:, ideal:, max:)` bounds it.
    fn table(&mut self, args: &[Arg], trailing: Option<&Closure>, span: Span) -> R<Element> {
        use veka_ui::views::{ListSelection, Table};
        let body = trailing.ok_or_else(|| {
            err(
                span,
                "`Table(data) { TableColumn(\"Name\", value: .name) … }`: the columns are missing",
            )
        })?;
        let (mut data, mut selection, mut id, mut alternating) = (None, ListSelection::None, None, true);
        let mut grid = (false, false);
        for a in args {
            match a.label.as_deref() {
                None if data.is_none() => data = Some(self.eval(&a.value)?),
                Some("selection") => match self.eval(&a.value)? {
                    Val::Binding(b) => selection = ListSelection::from_binding(b),
                    _ => return Err(err(a.value.span, "`selection:`: a state is expected (`$choice`)")),
                },
                Some("id") => {
                    id = Some(Rc::<str>::from(self.eval(&a.value)?.enum_name().ok_or_else(
                        || err(a.value.span, "`id:`: the name of a field is expected (`.name`)"),
                    )?));
                }
                Some("alternatingRows") => {
                    alternating = self.eval(&a.value)?.as_bool().ok_or_else(|| {
                        err(a.value.span, "`alternatingRows:`: `true` or `false` is expected")
                    })?;
                }
                // `gridLines: .vertical`, `.horizontal`, `.both` or `.none`: lines between the cells.
                Some("gridLines") => {
                    grid = match self.eval(&a.value)?.enum_name() {
                        Some("vertical") => (true, false),
                        Some("horizontal") => (false, true),
                        Some("both") => (true, true),
                        Some("none") => (false, false),
                        _ => {
                            return Err(err(
                                a.value.span,
                                "`gridLines:`: `.vertical`, `.horizontal`, `.both` or `.none` is expected",
                            ));
                        }
                    };
                }
                Some(l) => {
                    return Err(err(
                        a.value.span,
                        format!(
                            "`Table` has no parameter `{l}`{}",
                            suggest(l, ["selection", "id", "alternatingRows", "gridLines"].into_iter())
                        ),
                    ));
                }
                None => return Err(err(a.value.span, "`Table`: too many arguments")),
            }
        }
        let data = data.ok_or_else(|| err(span, "`Table`: a collection is expected"))?;
        let rows = data
            .items()
            .ok_or_else(|| err(span, "`Table` goes through an array of records"))?;
        let mut columns = Vec::new();
        for stmt in body.body.iter() {
            let Stmt::Expr(e) = stmt else {
                return Err(err(span, "`Table { … }`: only `TableColumn(…)`s"));
            };
            columns.push(self.table_column(e)?);
        }
        let key = move |v: &Val| match id.as_ref().and_then(|f| v.get(f)) {
            Some(Val::Int(k)) => Key::Int(k),
            Some(Val::Str(k)) => Key::Str(k),
            Some(other) => Key::Str(Rc::from(other.to_string())),
            None => Key::Str(Rc::from(v.to_string())),
        };
        Ok(Table(rows, key, columns)
            .selection(selection)
            .alternating_rows(alternating)
            .grid_lines(grid.0, grid.1))
    }

    /// A `TableColumn("Name", value: .field) { row in … }`, with its `.width(…)`s.
    fn table_column(&mut self, e: &Expr) -> R<veka_ui::views::TableColumn<Val>> {
        let hint = "`TableColumn(\"Title\", value: .field) { row in … }` is expected";
        match &e.kind {
            ExprKind::Call {
                callee,
                args,
                trailing,
            } => match &callee.kind {
                // `.weight(2)`: the column stretches, sharing the width left by weight.
                ExprKind::Member { recv, name } if name == "weight" => {
                    let col = self.table_column(recv)?;
                    let a = args
                        .first()
                        .ok_or_else(|| err(e.span, "`.weight(…)`: a number is expected"))?;
                    let w = self
                        .eval(&a.value)?
                        .as_f64()
                        .ok_or_else(|| err(a.value.span, "`.weight`: a number is expected"))?;
                    Ok(col.weight(w as f32))
                }
                ExprKind::Member { recv, name } if name == "width" => {
                    let col = self.table_column(recv)?;
                    let mut nums = [None, None, None];
                    for a in args {
                        let v = self
                            .eval(&a.value)?
                            .as_f64()
                            .ok_or_else(|| err(a.value.span, "`.width`: a number is expected"))?
                            as f32;
                        let slot = match a.label.as_deref() {
                            None => 1,
                            Some("min") => 0,
                            Some("ideal") => 1,
                            Some("max") => 2,
                            Some(l) => {
                                return Err(err(
                                    a.value.span,
                                    format!("`.width` has no parameter `{l}` (min, ideal, max)"),
                                ));
                            }
                        };
                        nums[slot] = Some(v);
                    }
                    Ok(match nums {
                        [None, Some(w), None] if args.iter().all(|a| a.label.is_none()) => col.width(w),
                        [min, ideal, max] => {
                            let min = min.unwrap_or(40.0);
                            let max = max.unwrap_or(1000.0);
                            col.width_range(min, ideal.unwrap_or(min.max(120.0).min(max)), max)
                        }
                    })
                }
                ExprKind::Ident(n) if n == "TableColumn" => {
                    let (mut title, mut field) = (None, None);
                    for a in args {
                        match a.label.as_deref() {
                            None if title.is_none() => title = Some(self.eval(&a.value)?.to_string()),
                            Some("value") => {
                                field = Some(Rc::<str>::from(self.eval(&a.value)?.enum_name().ok_or_else(
                                    || {
                                        err(
                                            a.value.span,
                                            "`value:`: the name of a field is expected (`.name`)",
                                        )
                                    },
                                )?));
                            }
                            _ => return Err(err(a.value.span, hint)),
                        }
                    }
                    let title = title.ok_or_else(|| err(e.span, hint))?;
                    let cell: Rc<dyn Fn(&Val) -> Element> = match (trailing, field.clone()) {
                        (Some(body), _) => {
                            let body = Rc::new(body.clone());
                            let cx = self.clone();
                            Rc::new(move |v: &Val| {
                                let mut cx = cx.clone();
                                if let Some(p) = body.params.first() {
                                    cx.locals.push((p.clone(), v.clone()));
                                }
                                match cx.body(&body.body) {
                                    Ok(mut out) if out.len() == 1 && !several(&body.body, false) => {
                                        out.pop().expect("a cell")
                                    }
                                    Ok(out) => veka_ui::views::stack(veka_ui::Axis::Horizontal, None, out),
                                    Err(d) => {
                                        let text = d.to_string();
                                        crate::program::report(d);
                                        veka_ui::views::Text(text)
                                    }
                                }
                            })
                        }
                        (None, Some(f)) => Rc::new(move |v: &Val| {
                            veka_ui::views::Text(v.get(&f).unwrap_or_default().to_string())
                        }),
                        (None, None) => return Err(err(e.span, hint)),
                    };
                    let mut col = veka_ui::views::TableColumn(title, move |v: &Val| cell(v));
                    if let Some(f) = field {
                        col = col.sort_by(move |a, b| {
                            compare_vals(&a.get(&f).unwrap_or_default(), &b.get(&f).unwrap_or_default())
                        });
                    }
                    Ok(col)
                }
                _ => Err(err(e.span, hint)),
            },
            _ => Err(err(e.span, hint)),
        }
    }

    /// Builds an entry of the schema: arguments, closure (action or children).
    fn build(
        &mut self,
        entry: &veka_ui::schema::Entry,
        args: &[Arg],
        trailing: Option<&Closure>,
        mut children: Vec<Element>,
        span: Span,
    ) -> R<Element> {
        let mut params = Params(Vec::with_capacity(args.len() + usize::from(trailing.is_some())));
        // The parameters already given, by name (a small list on the stack).
        let mut given: smallvec::SmallVec<[&str; 8]> = smallvec::SmallVec::new();
        let mut positional = entry.params.iter().filter(|p| p.ty != ValueType::Action);
        let mut verbatim = false;
        // `Button { … } label: { … }`: the drawing of the button, side by side when it has several views.
        if let Some(label) = trailing.and_then(|c| c.label.as_deref()) {
            let views = self.body(label)?;
            children = if several(label, false) || views.len() != 1 {
                vec![veka_ui::views::stack(veka_ui::Axis::Horizontal, None, views)]
            } else {
                views
            };
        }
        for a in args {
            let spec = match &a.label {
                Some(l) => entry.params.iter().find(|p| p.name == l).ok_or_else(|| {
                    err(
                        a.value.span,
                        format!(
                            "`{}` has no parameter `{l}`{}",
                            entry.name,
                            suggest(l, entry.params.iter().map(|p| p.name))
                        ),
                    )
                })?,
                // As in SwiftUI, only a string written as it is reads as Markdown: a value (a variable,
                // an interpolation) goes to `verbatim`.
                None if entry.name == "Text" && !given.contains(&"content") && !is_plain_string(&a.value) => {
                    given.push("content");
                    entry
                        .params
                        .iter()
                        .find(|p| p.name == "verbatim")
                        .expect("Text has verbatim")
                }
                None => loop {
                    match positional.next() {
                        Some(p) if given.contains(&p.name) => continue,
                        Some(p) => break p,
                        None => {
                            return Err(err(a.value.span, format!("`{}`: too many arguments", entry.name)));
                        }
                    }
                },
            };
            if given.contains(&spec.name) {
                return Err(err(
                    a.value.span,
                    format!("`{}`: `{}` is given twice", entry.name, spec.name),
                ));
            }
            given.push(spec.name);
            // As in SwiftUI, a title written as it is is translated, a value (a variable, an interpolation)
            // is shown as it is: `Button(item.name)` never becomes a translation of the item's name.
            if spec.ty == ValueType::String
                && entry
                    .params
                    .iter()
                    .find(|p| p.ty == ValueType::String)
                    .is_some_and(|p| p.name == spec.name)
                && !is_plain_string(&a.value)
            {
                verbatim = true;
            }
            let v = self.eval(&a.value)?;
            let mut value =
                to_param(&v, entry, spec).map_err(|m| err(a.value.span, format!("`{}`: {m}", spec.name)))?;
            if spec.name == "url" && matches!(entry.name, "VideoPlayer" | "VideoView") {
                self.beside_the_file(&mut value);
            }
            params = params.with_static(spec.name, value);
        }
        if let Some(c) = trailing {
            let action = entry
                .params
                .iter()
                .find(|p| p.ty == ValueType::Action && !given.contains(&p.name));
            match action {
                Some(p) => {
                    params = params.with_static(p.name, Value::Action(self.action(c)));
                }
                None if matches!(
                    entry.name,
                    "LazyVStack" | "LazyHStack" | "LazyVGrid" | "List" | "Section"
                ) =>
                {
                    children = self.lazy_body(&c.body)?;
                }
                None if entry.children == Children::Many && entry.kind == EntryKind::Primitive => {
                    children = self.body(&c.body)?;
                }
                // `.contextMenu { … }`, `.toolbar { … }`: the modified view, then the elements of the block.
                None if entry.children == Children::Many && entry.kind == EntryKind::Modifier => {
                    children.extend(self.body(&c.body)?);
                }
                None => return Err(err(span, format!("`{}` takes no `{{ … }}`", entry.name))),
            }
        }
        let build = || Schema::build_entry(entry, params, children).map_err(|e| err(span, e.to_string()));
        if verbatim {
            veka_ui::untranslated(build)
        } else {
            build()
        }
    }

    // --- Actions -------------------------------------------------------------------------------

    fn action(&self, c: &Closure) -> veka_ui::Action {
        let cx = self.clone();
        let body = c.body.clone();
        Action::new(move || {
            let mut cx = cx.clone();
            if let Err(d) = cx.act(&body) {
                crate::program::report(d);
            }
        })
    }

    /// `Canvas { ctx, size in … }` : la fermeture dessine à chaque mise en page.
    /// `GeometryReader { proxy in … }`: the content is evaluated during the layout, with `proxy.size`,
    /// `proxy.frame` (in the window) and `proxy.named.<space>` (in a `.coordinateSpace("space")`).
    fn geometry_reader(&self, c: &Closure) -> Element {
        let cx = self.clone();
        let c = Rc::new(c.clone());
        veka_ui::views::GeometryReader(move |p| {
            let mut cx = cx.clone();
            if let Some(name) = c.params.first() {
                let proxy = proxy_val(p);
                cx.locals.push((name.clone(), proxy));
            }
            match cx.lazy_body(&c.body) {
                Ok(mut out) if out.len() == 1 && !several(&c.body, true) => out.pop().expect("a view"),
                Ok(out) => veka_ui::views::stack(veka_ui::Axis::Depth, None, out),
                Err(d) => {
                    let text = d.to_string();
                    crate::program::report(d);
                    veka_ui::views::Text(text)
                }
            }
        })
    }

    /// `AsyncImage(url: u) { phase in … }`: the content of each phase, with `phase.isEmpty`,
    /// `phase.isSuccess`, `phase.isFailure`, `phase.image` (for `Image(phase.image)`) and `phase.error`.
    fn async_image(&mut self, args: &[Arg], c: &Closure, span: Span) -> R<Element> {
        let (mut url, mut scale, mut animated) = (None, 1.0f32, false);
        for a in args {
            let v = self.eval(&a.value)?;
            match (a.label.as_deref(), v) {
                (Some("url") | None, Val::Str(u)) => url = Some(u.to_string()),
                (Some("scale"), Val::Int(i)) => scale = i as f32,
                (Some("scale"), Val::Float(f)) => scale = f as f32,
                (Some("animated"), Val::Bool(b)) => animated = b,
                (label, v) => {
                    return Err(err(
                        a.value.span,
                        format!(
                            "`AsyncImage(url:scale:animated:)`: `{}` cannot be {}",
                            label.unwrap_or("url"),
                            v.type_name()
                        ),
                    ));
                }
            }
        }
        let url = url.ok_or_else(|| {
            err(
                span,
                "`AsyncImage(url: …) { phase in … }`: the address is missing",
            )
        })?;
        let animation = animated.then(veka_ui::Animation::default);
        let cx = self.clone();
        let c = Rc::new(c.clone());
        Ok(veka_ui::component(move || {
            let load = if url.trim().is_empty() {
                veka_ui::ImageLoad::Loading
            } else {
                veka_ui::load_image(&url, animation)
            };
            let (state, image, error) = match load {
                veka_ui::ImageLoad::Loading => ("empty", Val::Unit, ""),
                veka_ui::ImageLoad::Loaded(i) => ("success", Val::Image(i), ""),
                veka_ui::ImageLoad::Failed(ref e) => ("failure", Val::Unit, e.as_str()),
            };
            let phase = Val::record([
                ("isEmpty", Val::Bool(state == "empty")),
                ("isSuccess", Val::Bool(state == "success")),
                ("isFailure", Val::Bool(state == "failure")),
                ("image", image),
                ("error", Val::Str(Rc::from(error))),
                ("scale", Val::Float(scale as f64)),
            ]);
            let mut cx = cx.clone();
            if let Some(name) = c.params.first() {
                cx.locals.push((name.clone(), phase));
            }
            let e = match cx.lazy_body(&c.body) {
                Ok(mut out) if out.len() == 1 && !several(&c.body, true) => out.pop().expect("a view"),
                Ok(out) => veka_ui::views::stack(veka_ui::Axis::Depth, None, out),
                Err(d) => {
                    let text = d.to_string();
                    crate::program::report(d);
                    veka_ui::views::Text(text)
                }
            };
            if state == "success" && animation.is_some() {
                e.transition(veka_ui::Transition::opacity())
            } else {
                e
            }
        }))
    }

    /// `Document(title: "Plan")`: a new object, its fields at their value or the one given.
    pub(crate) fn instantiate(
        &self,
        class: &ClassDecl,
        args: Vec<(Option<String>, Val)>,
        span: Span,
    ) -> R<Val> {
        let mut fields: Vec<(Rc<str>, Val)> = Vec::with_capacity(class.fields.len());
        let optional = class
            .fields
            .iter()
            .map(|f| matches!(f.init.kind, ExprKind::Nil) || matches!(f.ty, Some(TypeName::Optional(_))))
            .collect();
        for f in &class.fields {
            let v = self.eval(&f.init)?;
            fields.push((Rc::from(f.name.as_str()), check_type(&f.ty, v, f.init.span)?));
        }
        for (label, v) in args {
            let Some(label) = label else {
                return Err(err(
                    span,
                    format!(
                        "`{}(field: value)`: each value has the name of its field",
                        class.name
                    ),
                ));
            };
            let Some(slot) = fields.iter_mut().find(|(k, _)| **k == *label) else {
                return Err(err(
                    span,
                    format!(
                        "`{}` has no field `{label}`{}",
                        class.name,
                        suggest(&label, class.fields.iter().map(|f| f.name.as_str()))
                    ),
                ));
            };
            slot.1 = match (&slot.1, v) {
                (Val::Float(_), Val::Int(i)) => Val::Float(i as f64),
                (_, v) => v,
            };
        }
        Ok(Val::Object(crate::value::Obj::with_optional(
            &class.name,
            fields,
            optional,
        )))
    }

    /// `.environment(doc)`, `.preference("titre", valeur)`, `.onPreferenceChange("titre") { v in … }`,
    /// `.overlayPreferenceValue("titre") { v in … }`.
    fn data_modifier(
        &mut self,
        child: Element,
        name: &str,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Element> {
        use veka_ui::views::EnvKey;
        if name == "environment" {
            return match args {
                [a] if a.label.is_none() => match self.eval(&a.value)? {
                    Val::Object(o) => {
                        let key = format!("{ENV_PREFIX}{}", o.class());
                        Ok(crate::value::give_object(child, &key, o))
                    }
                    v => Err(err(
                        a.value.span,
                        format!(
                            "`.environment(object)`: an `@Observable` object is expected, found {}",
                            v.type_name()
                        ),
                    )),
                },
                _ => Err(err(
                    span,
                    "`.environment(object)`: an `@Observable` object is expected",
                )),
            };
        }
        let key = match args.first() {
            Some(a) if a.label.is_none() => match self.eval(&a.value)? {
                Val::Str(s) => EnvKey::Named(Rc::from(format!("{ENV_PREFIX}{s}"))),
                v => {
                    return Err(err(
                        a.value.span,
                        format!(
                            "`.{name}(\"name\", …)`: the name of the preference is expected, found {}",
                            v.type_name()
                        ),
                    ));
                }
            },
            _ => {
                return Err(err(
                    span,
                    format!("`.{name}(\"name\", …)`: the name of the preference is missing"),
                ));
            }
        };
        if name == "preference" {
            let value = match args.get(1) {
                Some(a) => self.eval(&a.value)?,
                None => return Err(err(span, "`.preference(\"name\", value)`: the value is missing")),
            };
            return Ok(child.preference_keyed(key, Rc::new(value)));
        }
        let c = trailing.ok_or_else(|| {
            err(
                span,
                format!("`.{name}(\"name\") {{ v in … }}`: the closure is missing"),
            )
        })?;
        if name == "onPreferenceChange" {
            let h = self.handler(c);
            return Ok(child.on_preference_change_keyed(key, last_value(), move |v| {
                if let Some(v) = v.downcast_ref::<Val>() {
                    h(v.clone());
                }
            }));
        }
        let cx = self.clone();
        let c = Rc::new(c.clone());
        let content = move |v: &dyn std::any::Any| {
            let mut cx = cx.clone();
            if let Some(p) = c.params.first() {
                cx.locals
                    .push((p.clone(), v.downcast_ref::<Val>().cloned().unwrap_or_default()));
            }
            match cx.lazy_body(&c.body) {
                Ok(mut out) if out.len() == 1 && !several(&c.body, true) => out.pop().expect("a view"),
                Ok(out) => veka_ui::views::stack(veka_ui::Axis::Depth, None, out),
                Err(d) => {
                    let text = d.to_string();
                    crate::program::report(d);
                    veka_ui::views::Text(text)
                }
            }
        };
        let reader = Element::new(
            veka_ui::views::PreferenceReader {
                key,
                reducer: last_value(),
                content: Rc::new(content),
            },
            vec![],
        );
        Ok(if name == "overlayPreferenceValue" {
            child.overlay(reader)
        } else {
            child.background_view(reader)
        })
    }

    /// `.phaseAnimator([1.0, 1.4, 1.0], trigger: n, animation: .snappy) { content, phase in
    /// content.scaleEffect(phase) }`: the phases played once per change of `trigger`, or in a loop without
    /// it. One animation for every phase (`.smooth` by default).
    fn phase_animator(
        &mut self,
        child: Element,
        args: &[Arg],
        trailing: Option<&Closure>,
        span: Span,
    ) -> R<Element> {
        let usage =
            "`.phaseAnimator([…], trigger: value, animation: .snappy) { content, phase in content.… }`";
        let c = trailing.ok_or_else(|| err(span, format!("{usage}: the closure is missing")))?;
        let mut phases = None;
        let mut trigger = None;
        let mut animation = veka_ui::Animation::default();
        for a in args {
            match a.label.as_deref() {
                None | Some("phases") => match self.eval(&a.value)? {
                    Val::Array(items) => phases = Some(items.iter().cloned().collect::<Vec<Val>>()),
                    v => {
                        return Err(err(
                            a.value.span,
                            format!("{usage}: a list of phases is expected, found {}", v.type_name()),
                        ));
                    }
                },
                Some("trigger") => trigger = Some(self.eval(&a.value)?.to_string()),
                Some("animation") => {
                    let v = self.eval(&a.value)?;
                    animation = crate::value::to_animation(&v).map_err(|m| err(a.value.span, m))?;
                }
                Some(l) => return Err(err(a.value.span, format!("{usage}: unknown `{l}:`"))),
            }
        }
        let phases = phases.ok_or_else(|| err(span, format!("{usage}: the list of phases is missing")))?;
        let cx = self.clone();
        let c = Rc::new(c.clone());
        Ok(child.phase_animator(
            phases,
            trigger,
            move |content, phase: &Val| {
                let mut cx = cx.clone();
                let mut params = c.params.iter();
                if let Some(p) = params.next() {
                    cx.content_view = Some((p.clone(), content));
                }
                if let Some(p) = params.next() {
                    cx.locals.push((p.clone(), phase.clone()));
                }
                match cx.body(&c.body) {
                    Ok(mut out) if out.len() == 1 && !several(&c.body, false) => out.pop().expect("a view"),
                    Ok(out) => veka_ui::views::stack(veka_ui::Axis::Depth, None, out),
                    Err(d) => {
                        let text = d.to_string();
                        crate::program::report(d);
                        veka_ui::views::Text(text)
                    }
                }
            },
            move |_| animation,
        ))
    }

    fn canvas(&self, c: &Closure) -> Element {
        let cx = self.clone();
        let c = Rc::new(c.clone());
        veka_ui::views::Canvas(move |g, size| {
            let mut cx = cx.clone();
            if let Some(p) = c.params.first() {
                cx.locals
                    .push((p.clone(), Val::Str(Rc::from(crate::canvas::CANVAS_CTX))));
            }
            if let Some(p) = c.params.get(1) {
                let size = Val::record([
                    ("width", Val::Float(size.width as f64)),
                    ("height", Val::Float(size.height as f64)),
                ]);
                cx.locals.push((p.clone(), size));
            }
            if let Err(d) = cx.canvas_exec(&c.body, g) {
                crate::program::report(d);
            }
        })
    }

    /// The body of a `Canvas`: `ctx.…(…)`, `let`s, `if`s and `ForEach`s.
    fn canvas_exec(&mut self, stmts: &[Stmt], g: &mut veka_ui::views::GraphicsContext<'_>) -> R<()> {
        self.run(stmts, &mut How::Canvas(g)).map(|_| ())
    }

    fn canvas_expr(&mut self, e: &Expr, g: &mut veka_ui::views::GraphicsContext<'_>) -> R<()> {
        let span = e.span;
        let ExprKind::Call {
            callee,
            args,
            trailing,
        } = &e.kind
        else {
            return Err(err(
                span,
                "a drawing is expected (`ctx.fill(…)`, `ctx.stroke(…)`…)",
            ));
        };
        match &callee.kind {
            ExprKind::Ident(n) if n == "ForEach" => {
                let body = trailing
                    .as_ref()
                    .ok_or_else(|| err(span, "`ForEach(…) { item in … }`: the closure is missing"))?;
                let coll = args
                    .first()
                    .ok_or_else(|| err(span, "`ForEach`: a collection is expected"))?;
                let items = self
                    .eval(&coll.value)?
                    .items()
                    .ok_or_else(|| err(coll.value.span, "`ForEach` goes through an array or a range"))?;
                for (i, v) in items.into_iter().enumerate() {
                    let mark = self.locals.len();
                    if let Some(p) = body.params.first() {
                        self.locals.push((p.clone(), v));
                    }
                    if let Some(p) = body.params.get(1) {
                        self.locals.push((p.clone(), Val::Int(i as i64)));
                    }
                    let r = self.canvas_exec(&body.body, g);
                    self.locals.truncate(mark);
                    r?;
                }
                Ok(())
            }
            ExprKind::Member { recv, name }
                if matches!(&recv.kind, ExprKind::Ident(c)
                    if matches!(self.lookup(c), Some(Val::Str(s)) if &*s == crate::canvas::CANVAS_CTX)) =>
            {
                if name == "drawLayer" {
                    let body = trailing
                        .as_ref()
                        .ok_or_else(|| err(span, "`ctx.drawLayer { … }`: the closure is missing"))?;
                    let opacity = match args.iter().find(|a| a.label.as_deref() == Some("opacity")) {
                        Some(a) => self.eval(&a.value)?.as_f64().ok_or_else(|| {
                            err(a.value.span, "`ctx.drawLayer(opacity:)`: a number is expected")
                        })? as f32,
                        None => 1.0,
                    };
                    let mark = self.locals.len();
                    if let Some(p) = body.params.first() {
                        self.locals
                            .push((p.clone(), Val::Str(Rc::from(crate::canvas::CANVAS_CTX))));
                    }
                    let mut r = Ok(());
                    if opacity < 1.0 {
                        g.layer(veka_ui::BlendMode::Normal, opacity, |g| {
                            r = self.canvas_exec(&body.body, g)
                        });
                    } else {
                        g.scope(|g| r = self.canvas_exec(&body.body, g));
                    }
                    self.locals.truncate(mark);
                    return r;
                }
                if trailing.is_some() {
                    return Err(err(span, format!("`ctx.{name}` takes no closure")));
                }
                let args = self.args(args)?;
                crate::canvas::context_call(g, name, &args).map_err(|m| err(span, m))
            }
            _ => Err(err(
                span,
                "a drawing is expected (`ctx.fill(…)`, `ctx.stroke(…)`…)",
            )),
        }
    }

    /// Runs the statements of an action.
    pub fn exec(&mut self, stmts: &[Stmt]) -> R<()> {
        self.run(stmts, &mut How::Action).map(|_| ())
    }

    /// Runs statements. What they declare ends with them.
    fn run(&mut self, stmts: &[Stmt], how: &mut How<'_, '_>) -> R<Flow> {
        let mark = self.locals.len();
        let r = self.run_all(stmts, how);
        self.end_scope(mark);
        r
    }

    /// Forgets the locals declared since there were `mark` of them.
    fn end_scope(&mut self, mark: usize) {
        self.locals.truncate(mark);
        while self.muts.last().is_some_and(|m| m.at >= mark) {
            self.muts.pop();
        }
    }

    fn run_all(&mut self, stmts: &[Stmt], how: &mut How<'_, '_>) -> R<Flow> {
        let mut last = None;
        for s in stmts {
            let flow = match s {
                Stmt::Expr(e) => Flow::Next(match how {
                    How::Action => {
                        self.exec_expr(e)?;
                        None
                    }
                    How::Canvas(g) => {
                        self.canvas_expr(e, g)?;
                        None
                    }
                    How::Value if self.acts(e) => {
                        self.exec_expr(e)?;
                        None
                    }
                    How::Value => Some(self.eval(e)?),
                }),
                Stmt::If { cond, then, els, .. } => {
                    if self.bool(cond)? {
                        self.run(then, how)?
                    } else if let Some(els) = els {
                        self.run(els, how)?
                    } else {
                        Flow::Next(None)
                    }
                }
                Stmt::Switch {
                    value,
                    cases,
                    default,
                    ..
                } => match self.case(value, cases, default.as_deref())? {
                    Some(body) => match self.run(body, how)? {
                        // `break` leaves the `switch`, not the loop around.
                        Flow::Break => Flow::Next(None),
                        flow => flow,
                    },
                    None => Flow::Next(None),
                },
                Stmt::For {
                    names,
                    seq,
                    body,
                    span,
                } => self.for_loop(names, seq, body, *span, how)?,
                Stmt::While { cond, body, span } => {
                    let time = LoopTime::start();
                    let mut flow = Flow::Next(None);
                    while self.bool(cond)? {
                        time.check(*span)?;
                        match self.run(body, how)? {
                            Flow::Break => break,
                            r @ Flow::Return(_) => {
                                flow = r;
                                break;
                            }
                            Flow::Next(_) | Flow::Continue => {}
                        }
                    }
                    flow
                }
                Stmt::Break { .. } => Flow::Break,
                Stmt::Continue { .. } => Flow::Continue,
                Stmt::Return { value, .. } => Flow::Return(match value {
                    Some(e) => self.eval(e)?,
                    None => Val::Unit,
                }),
                Stmt::Let { name, value, .. } => {
                    let v = self.eval(value)?;
                    self.locals.push((name.clone(), v));
                    Flow::Next(None)
                }
                Stmt::Var {
                    name,
                    ty,
                    value,
                    span,
                } => {
                    let v = check_type(ty, self.eval(value)?, *span)?;
                    self.muts.push(Mutable {
                        at: self.locals.len(),
                        optional: matches!(v, Val::Unit) || matches!(ty, Some(TypeName::Optional(_))),
                    });
                    self.locals.push((name.clone(), v));
                    Flow::Next(None)
                }
                Stmt::Emit { name, value, span } => {
                    self.emit(name, value.as_ref(), *span)?;
                    Flow::Next(None)
                }
                Stmt::Assign {
                    target,
                    op,
                    value,
                    span,
                } => {
                    self.assign(target, *op, value, *span)?;
                    Flow::Next(None)
                }
            };
            match flow {
                Flow::Next(v) => last = v,
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Next(last))
    }

    fn for_loop(
        &mut self,
        names: &[Rc<str>],
        seq: &Expr,
        body: &[Stmt],
        span: Span,
        how: &mut How<'_, '_>,
    ) -> R<Flow> {
        let items = match self.eval(seq)? {
            Val::Range(lo, hi) => Items::Range(lo, hi.max(lo)),
            Val::Array(a) => Items::Array(a),
            Val::Str(s) => Items::Array(Rc::new(s.chars().map(|c| Val::from(c.to_string())).collect())),
            v => Items::Array(Rc::new(v.items().ok_or_else(|| {
                err(
                    seq.span,
                    format!(
                        "`for` goes through an array, a range, a dictionary or a text, not a {}",
                        v.type_name()
                    ),
                )
            })?)),
        };
        let time = LoopTime::start();
        for i in 0..items.len() {
            time.check(span)?;
            let item = items.get(i);
            let mark = self.locals.len();
            match names {
                [one] => self.locals.push((one.clone(), item)),
                names => {
                    let parts: Option<Vec<Val>> = match &item {
                        Val::Record(r) if r.len() == names.len() => {
                            Some(r.iter().map(|(_, v)| v.clone()).collect())
                        }
                        Val::Array(a) if a.len() == names.len() => Some(a.to_vec()),
                        _ => None,
                    };
                    let parts = parts.ok_or_else(|| {
                        err(
                            span,
                            "`for (a, b) in …` goes through a dictionary, or a list of pairs (`list.enumerated()`)",
                        )
                    })?;
                    self.locals.extend(names.iter().cloned().zip(parts));
                }
            }
            let flow = self.run(body, how);
            self.end_scope(mark);
            match flow? {
                Flow::Break => break,
                r @ Flow::Return(_) => return Ok(r),
                Flow::Next(_) | Flow::Continue => {}
            }
        }
        Ok(Flow::Next(None))
    }

    /// The statements of the first `case` that has the value, otherwise those of `default`.
    fn case<'s>(
        &self,
        value: &Expr,
        cases: &'s [Case],
        default: Option<&'s [Stmt]>,
    ) -> R<Option<&'s [Stmt]>> {
        let v = self.eval(value)?;
        for c in cases {
            for p in &c.patterns {
                let found = match &p.kind {
                    // `case 1..<5`, `case 0.0...0.5`: what is between the bounds.
                    ExprKind::Range { lo, hi, inclusive } => {
                        let last = if *inclusive { BinaryOp::Le } else { BinaryOp::Lt };
                        let is = |op, a: &Val, b: &Val| {
                            binary(op, a, b)
                                .map(|r| r == Val::Bool(true))
                                .map_err(|m| err(p.span, m))
                        };
                        v != Val::Unit
                            && is(BinaryOp::Le, &self.eval(lo)?, &v)?
                            && is(last, &v, &self.eval(hi)?)?
                    }
                    _ => self.eval(p)? == v,
                };
                if found {
                    return Ok(Some(&c.body));
                }
            }
        }
        Ok(default)
    }

    /// Whether `e` is a call that acts, in the body of a function: `list.append(x)`, `withAnimation { … }`.
    fn acts(&self, e: &Expr) -> bool {
        let ExprKind::Call { callee, .. } = &e.kind else {
            return false;
        };
        match &callee.kind {
            ExprKind::Ident(n) => {
                ACTIONS.contains(&n.as_str())
                    && self.own_func(n).is_none()
                    && self.shared.module.func(n).is_none()
            }
            ExprKind::Member { recv, name } => {
                let receiver = match &recv.kind {
                    ExprKind::Ident(n) => self.lookup(n),
                    _ => None,
                };
                match receiver {
                    Some(Val::Timeline(_)) => true,
                    Some(Val::Object(_)) => false,
                    Some(Val::Str(s)) if &*s == UNDO_MANAGER || &*s == SCROLL_PROXY => true,
                    _ => MUTATORS.contains(&name.as_str()),
                }
            }
            _ => false,
        }
    }

    fn emit(&mut self, name: &str, value: Option<&Expr>, span: Span) -> R<()> {
        let declared = self
            .shared
            .module
            .view(&self.view)
            .is_some_and(|v| v.events.iter().any(|e| e.name == name));
        if !declared {
            return Err(err(span, format!("`{name}` is not an `@Event` of this view")));
        }
        if !self.acting {
            return Err(err(span, NOT_ACTING));
        }
        let v = match value {
            Some(e) => self.eval(e)?,
            None => Val::Unit,
        };
        let handler = self.handlers.borrow().get(name).cloned();
        if let Some(h) = handler {
            h(v);
        } else if let Some(f) = self.host.on_event.borrow().clone() {
            f(&self.view, name, &v.without_dicts());
        }
        Ok(())
    }

    /// `target = value`, `target += value`…
    fn assign(&mut self, target: &Expr, op: AssignOp, value: &Expr, span: Span) -> R<()> {
        let v = self.eval(value)?;
        let op = match op {
            AssignOp::Set => None,
            AssignOp::Add => Some(BinaryOp::Add),
            AssignOp::Sub => Some(BinaryOp::Sub),
            AssignOp::Mul => Some(BinaryOp::Mul),
            AssignOp::Div => Some(BinaryOp::Div),
        };
        self.change(target, span, &mut |old| {
            let new = match op {
                None => v.clone(),
                Some(op) => binary(op, old, &v).map_err(|m| err(span, m))?,
            };
            *old = old.keep_float(new);
            Ok(())
        })
    }

    /// Changes what `target` names: a `var`, a state, a field (`doc.title`), an element (`ages["Ana"]`,
    /// `list[0].name`).
    fn change(&mut self, target: &Expr, span: Span, f: &mut dyn FnMut(&mut Val) -> R<()>) -> R<()> {
        // From the variable to what changes in it.
        let mut path = Vec::new();
        let mut root = target;
        let name = loop {
            root = match &root.kind {
                ExprKind::Ident(n) => break n,
                ExprKind::Index { recv, index } => {
                    path.push((Step::Index(self.eval(index)?), index.span));
                    recv
                }
                ExprKind::Member { recv, name } => {
                    path.push((Step::Field(name), root.span));
                    recv
                }
                _ => return Err(err(span, "only a state or a `var` can change (`name = …`)")),
            };
        };
        path.reverse();
        let acting = self.acting;
        let local = self.locals.iter().rposition(|(n, _)| **n == **name);
        let owner = match local {
            Some(i) => Some(self.locals[i].1.clone()),
            None => self.lookup_outer(name),
        };
        // A shared object: its field changes, not the variable.
        if let Some(Val::Object(o)) = &owner
            && !path.is_empty()
        {
            return change_field(o, &path, acting, span, f);
        }
        drop(owner);
        if let Some(i) = local {
            let Some(m) = self.muts.iter().find(|m| m.at == i) else {
                return Err(err(
                    span,
                    format!("`{name}` cannot change: declare it with `var` in the action, or as a `@State`"),
                ));
            };
            let slot = &mut self.locals[i].1;
            if !path.is_empty() {
                return change_in(slot, &path, acting, span, f);
            }
            // In place, for a list that grows in a loop; put back as it was if the type is wrong.
            let old = match &*slot {
                Val::Array(_) | Val::Dict(_) | Val::Str(_) => None,
                v => Some(v.clone()),
            };
            let kind = slot.kind();
            f(slot)?;
            if !kind.takes(slot, m.optional) {
                let e = wrong_type(name, &kind, slot, span);
                *slot = old.unwrap_or(kind);
                return Err(e);
            }
            return Ok(());
        }
        if let Some(o) = self.object.clone()
            && o.has(name)
        {
            path.insert(0, (Step::Field(name), target.span));
            return change_field(&o, &path, acting, span, f);
        }
        let Some(old) = self
            .vars
            .filter(|s| s.is_alive())
            .and_then(|s| s.with(|m| m.get(name).cloned()))
        else {
            return Err(err(span, format!("`{name}` is not a `@State` of this view")));
        };
        if !acting {
            return Err(err(span, NOT_ACTING));
        }
        let mut new = old.clone();
        change_in(&mut new, &path, acting, span, f)?;
        self.set(name, old, new, span)
    }

    /// Gives the state `name` its new value.
    fn set(&self, name: &str, old: Val, v: Val, span: Span) -> R<()> {
        let v = old.keep_float(v);
        let decl = self
            .shared
            .module
            .view(&self.view)
            .and_then(|d| d.states.iter().find(|s| s.name == name));
        let optional = decl.is_some_and(|s| {
            matches!(s.init.kind, ExprKind::Nil) || matches!(s.ty, Some(TypeName::Optional(_)))
        });
        if !old.takes(&v, optional) {
            return Err(wrong_type(name, &old, &v, span));
        }
        // From `nil`, the written type decides.
        let v = match (&old, decl) {
            (Val::Unit, Some(d)) => check_type(&d.ty, v, span)?,
            _ => v,
        };
        // The same value: nothing changes, the views that read it are not evaluated again.
        if v == old {
            return Ok(());
        }
        if let Some(vars) = self.vars {
            vars.update(|m| {
                m.insert(name.to_owned(), v);
            });
        }
        Ok(())
    }

    fn exec_expr(&mut self, e: &Expr) -> R<()> {
        let span = e.span;
        let ExprKind::Call {
            callee,
            args,
            trailing,
        } = &e.kind
        else {
            return Err(err(
                span,
                "an action is expected (`x = …`, `x.toggle()`, `withAnimation { … }`)",
            ));
        };
        match &callee.kind {
            // `withUndo("Rename") { title = new }`: the changes of the closure are one step of the history.
            ExprKind::Ident(n) if n == "withUndo" => {
                let args = self.args(args)?;
                let name = match args.as_slice() {
                    [] => String::new(),
                    [(None, Val::Str(s))] => s.to_string(),
                    _ => {
                        return Err(err(
                            span,
                            "`withUndo(\"Name\") { … }`: the name of the step is expected",
                        ));
                    }
                };
                let body = trailing
                    .as_ref()
                    .ok_or_else(|| err(span, "`withUndo { … }`: the closure is missing"))?;
                let before = Snapshot::take(self);
                self.exec(&body.body)?;
                let changes = before.changes();
                if !changes.is_empty() {
                    register_changes(&veka_ui::UndoManager::current(), Rc::from(name), changes);
                }
                Ok(())
            }
            ExprKind::Ident(n) if n == "withAnimation" => {
                let spec = match args.first() {
                    Some(a) => to_animation(&self.eval(&a.value)?).map_err(|m| err(a.value.span, m))?,
                    None => veka_anima::Animation::default(),
                };
                let body = trailing
                    .as_ref()
                    .ok_or_else(|| err(span, "`withAnimation { … }`: the closure is missing"))?;
                with_animation(spec, || self.exec(&body.body))
            }
            // The clipboard: a call that writes, as an action.
            ExprKind::Ident(n)
                if matches!(
                    n.as_str(),
                    "setClipboard"
                        | "setClipboardText"
                        | "registerFont"
                        | "mergeFont"
                        | "cancelDrag"
                        | "openContextMenu"
                        | "openURL"
                        | "donateTipEvent"
                        | "invalidateTip"
                        | "resetTips"
                        | "showAllTipsForTesting"
                        | "setTipFrequency"
                        | "postNotification"
                        | "requestNotificationAuthorization"
                ) =>
            {
                self.eval(e)?;
                Ok(())
            }
            // A function of the host system (`showDocumentation`, `writeFile`…): its result is dropped.
            ExprKind::Ident(n) if SYSTEM_FNS.contains(&n.as_str()) => {
                self.eval(e)?;
                Ok(())
            }
            ExprKind::Ident(n) if n == "openWindow" || n == "dismissWindow" => {
                let args = self.args(args)?;
                let id = match args.as_slice() {
                    [] if n == "dismissWindow" => None,
                    [(Some(l), Val::Str(id))] if l == "id" => Some(id.to_string()),
                    _ => {
                        return Err(err(
                            span,
                            format!("`{n}(id: \"Name\")`: the name of a `window` is expected"),
                        ));
                    }
                };
                match id {
                    Some(id) if n == "openWindow" => {
                        // A name close to a `window` of the file: a typing mistake. Otherwise the window may
                        // come from the host (`App::window_group`): it decides.
                        if self.shared.module.window(&id).is_none() {
                            let hint = suggest(&id, self.shared.module.windows().map(|w| w.name.as_str()));
                            if !hint.is_empty() {
                                return Err(err(span, format!("unknown window `{id}`{hint}")));
                            }
                        }
                        veka_ui::window::open_window(id);
                    }
                    Some(id) => veka_ui::window::dismiss_window_id(id),
                    None => veka_ui::window::dismiss_window(),
                }
                Ok(())
            }
            ExprKind::Ident(n) if n == "showWindow" || n == "hideWindow" => {
                match self.args(args)?.as_slice() {
                    [(Some(l), Val::Str(id))] if l == "id" => {
                        if n == "showWindow" {
                            veka_ui::window::show_window(id.to_string());
                        } else {
                            veka_ui::window::hide_window(id.to_string());
                        }
                        Ok(())
                    }
                    _ => Err(err(
                        span,
                        format!("`{n}(id: \"Name\")`: the name of a `window` is expected"),
                    )),
                }
            }
            ExprKind::Ident(n) if n == "setWindowFrame" => {
                let args = self.args(args)?;
                let num = |i: usize, label: &str| {
                    let (l, v) = args.get(i)?;
                    (l.as_deref() == Some(label))
                        .then(|| v.as_f64())?
                        .map(|n| n as f32)
                };
                // `screen: s.id`, last: the screen whose coordinates these are.
                let screen = match args.get(5) {
                    Some((Some(l), Val::Str(s))) if l == "screen" => Some(s.to_string()),
                    _ => None,
                };
                let frame = (args.len() == 5 + usize::from(screen.is_some()))
                    .then(|| {
                        Some(veka_ui::Rect::new(
                            num(1, "x")?,
                            num(2, "y")?,
                            num(3, "width")?,
                            num(4, "height")?,
                        ))
                    })
                    .flatten();
                match (args.first(), frame) {
                    (Some((Some(l), Val::Str(id))), Some(frame)) if l == "id" => {
                        let screens = veka_ui::window::screens();
                        match screen.and_then(|s| screens.iter().find(|o| o.id == s)) {
                            Some(s) => veka_ui::window::set_window_frame_on(id.to_string(), s, frame),
                            None => veka_ui::window::set_window_frame(id.to_string(), frame),
                        }
                        Ok(())
                    }
                    _ => Err(err(
                        span,
                        "`setWindowFrame(id: \"Name\", x: 0, y: 0, width: 400, height: 80)` is expected (and `screen: s.id` if needed)",
                    )),
                }
            }
            // A function of the view, of the class or of the file: its value is dropped.
            ExprKind::Ident(n) if self.own_func(n).is_some() || self.shared.module.func(n).is_some() => {
                self.eval(e).map(|_| ())
            }
            ExprKind::Member { recv, name } => {
                if let ExprKind::Ident(p) = &recv.kind
                    && crate::is_plugin_prefix(p)
                    && self.lookup(p).is_none()
                {
                    return self.eval(e).map(|_| ());
                }
                match self.eval(recv)? {
                    Val::Str(s) if &*s == UNDO_MANAGER => {
                        return self.undo_method(name, args, trailing.as_ref(), span);
                    }
                    Val::Str(s) if &*s == SCROLL_PROXY => {
                        return scroll_to(name, &self.args(args)?).map_err(|m| err(span, m));
                    }
                    Val::Timeline(tl) => {
                        return timeline_method(tl, name, &self.args(args)?).map_err(|m| err(span, m));
                    }
                    Val::Object(o) => {
                        let args = self.args(args)?;
                        return self.call_method(&o, name, args, span).map(|_| ());
                    }
                    _ => {}
                }
                let args = self.args(args)?;
                self.change(recv, span, &mut |v| {
                    mutate(v, name, &args).map_err(|m| err(span, m))
                })
            }
            _ => Err(err(
                span,
                "an action is expected (`x = …`, `x.toggle()`, `withAnimation { … }`)",
            )),
        }
    }
}

impl Cx {
    /// `undo.register("Rename") { … }`, `undo.group("Move") { … }`, `undo.undo()`, `undo.redo()`,
    /// `undo.removeAll()`.
    fn undo_method(&mut self, method: &str, args: &[Arg], trailing: Option<&Closure>, span: Span) -> R<()> {
        let undo = veka_ui::UndoManager::current();
        let args = self.args(args)?;
        let name = || match args.as_slice() {
            [] => Ok(String::new()),
            [(None, Val::Str(s))] => Ok(s.to_string()),
            _ => Err(err(
                span,
                format!("`undo.{method}(\"Name\") {{ … }}`: the name of the step is expected"),
            )),
        };
        let body = || {
            trailing.ok_or_else(|| err(span, format!("`undo.{method}`: the closure `{{ … }}` is missing")))
        };
        match method {
            "register" => {
                let name = name()?;
                let action = self.action(body()?);
                undo.register(name, move || action.call());
            }
            "group" => {
                let name = name()?;
                let body = body()?;
                undo.group(name, || self.exec(&body.body))?;
            }
            "undo" | "redo" | "removeAll" if args.is_empty() => match method {
                "undo" => {
                    undo.undo();
                }
                "redo" => {
                    undo.redo();
                }
                _ => undo.remove_all(),
            },
            _ => {
                return Err(err(
                    span,
                    format!(
                        "unknown `undo.{method}`{} (`register`, `group`, `undo`, `redo`, `removeAll`)",
                        suggest(
                            method,
                            ["register", "group", "undo", "redo", "removeAll"].into_iter()
                        )
                    ),
                ));
            }
        }
        Ok(())
    }
}

/// The fields of an `@Observable` object.
type Fields = Vec<(Rc<str>, Val)>;

/// The values of the view's states and of the `@Observable` objects it sees, before `withUndo` runs.
struct Snapshot {
    vars: Option<(State<Vars>, Vars)>,
    objects: Vec<(crate::Obj, Fields)>,
}

/// What `withUndo` changed: the old values, to put back.
struct Changes {
    vars: Option<State<Vars>>,
    states: Vec<(String, Val)>,
    fields: Vec<(crate::Obj, Rc<str>, Val)>,
}

impl Changes {
    fn is_empty(&self) -> bool {
        self.states.is_empty() && self.fields.is_empty()
    }

    /// Puts the old values back, and gives the ones it replaced.
    fn apply(&self) -> Changes {
        let mut back = Changes {
            vars: self.vars,
            states: Vec::new(),
            fields: Vec::new(),
        };
        if let Some(vars) = self.vars.filter(|v| v.is_alive()) {
            vars.update(|m| {
                for (k, v) in &self.states {
                    if let Some(now) = m.insert(k.clone(), v.clone()) {
                        back.states.push((k.clone(), now));
                    }
                }
            });
        }
        for (o, k, v) in &self.fields {
            let now = o
                .fields_untracked()
                .into_iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v);
            if let Some(now) = now
                && o.set(k, v.clone()).is_ok()
            {
                back.fields.push((o.clone(), k.clone(), now));
            }
        }
        back
    }
}

impl Snapshot {
    fn take(cx: &Cx) -> Snapshot {
        let mut objects: Vec<(crate::Obj, Fields)> = Vec::new();
        let mut add = |v: &Val| {
            if let Val::Object(o) = v
                && !objects.iter().any(|(x, _)| x.ptr_eq(o))
            {
                objects.push((o.clone(), o.fields_untracked()));
            }
        };
        let vars = cx
            .vars
            .filter(|v| v.is_alive())
            .map(|v| (v, v.with(Clone::clone)));
        for v in vars.iter().flat_map(|(_, m)| m.values()) {
            add(v);
        }
        for v in cx.params.values() {
            add(v);
        }
        for (_, v) in &cx.locals {
            add(v);
        }
        Snapshot { vars, objects }
    }

    fn changes(self) -> Changes {
        let mut states = Vec::new();
        if let Some((vars, before)) = &self.vars {
            let now = vars.with(Clone::clone);
            for (k, old) in before {
                if now.get(k).is_some_and(|v| v != old) {
                    states.push((k.clone(), old.clone()));
                }
            }
        }
        let mut fields = Vec::new();
        for (o, before) in self.objects {
            let now = o.fields_untracked();
            for ((k, old), (_, new)) in before.into_iter().zip(now) {
                if old != new {
                    fields.push((o.clone(), k, old));
                }
            }
        }
        Changes {
            vars: self.vars.map(|(v, _)| v),
            states,
            fields,
        }
    }
}

/// Registers the step that puts `changes` back, and whose own undo puts back what it replaced.
fn register_changes(undo: &veka_ui::UndoManager, name: Rc<str>, changes: Changes) {
    let manager = undo.clone();
    let n = name.clone();
    undo.register(&*name, move || {
        let back = changes.apply();
        register_changes(&manager, n.clone(), back);
    });
}

/// The value of `proxy` in `ScrollViewReader { proxy in … }`.
const SCROLL_PROXY: &str = "\u{0}ScrollViewProxy";

/// `proxy.scrollTo(id, anchor: .top)`.
fn scroll_to(method: &str, args: &[(Option<String>, Val)]) -> Result<(), String> {
    if method != "scrollTo" {
        return Err(format!(
            "unknown `proxy.{method}`: `proxy.scrollTo(id, anchor: .top)`"
        ));
    }
    let id = args
        .iter()
        .find(|(l, _)| l.is_none())
        .map(|(_, v)| v.clone())
        .ok_or("`scrollTo`: the identifier (`.id(…)`) of the view is expected")?;
    let key = match id {
        Val::Int(i) => veka_ui::Key::Int(i),
        Val::Str(s) => veka_ui::Key::Str(s),
        v => veka_ui::Key::Str(Rc::from(v.to_string())),
    };
    let anchor = match args.iter().find(|(l, _)| l.as_deref() == Some("anchor")) {
        Some((_, v)) => Some(crate::value::to_unit_point(v)?),
        None => None,
    };
    veka_ui::views::ScrollViewProxy.scroll_to(key, anchor);
    Ok(())
}

/// The methods that change a state: `toggle`, `append`, `insert`, `remove`…
fn mutate(v: &mut Val, method: &str, args: &[(Option<String>, Val)]) -> Result<(), String> {
    let pos = |i: usize| {
        args.iter()
            .filter(|(l, _)| l.is_none())
            .nth(i)
            .map(|(_, v)| v.clone())
    };
    let at = || -> Result<usize, String> {
        match args
            .iter()
            .find(|(l, _)| l.as_deref() == Some("at"))
            .map(|(_, v)| v)
        {
            Some(Val::Int(i)) if *i >= 0 => Ok(*i as usize),
            _ => Err(format!("`{method}`: `at:` (an index) is expected")),
        }
    };
    match (v, method) {
        (Val::Bool(b), "toggle") => *b = !*b,
        (Val::Str(s), "append") => {
            let more = pos(0).ok_or("`append`: a text is expected")?;
            *s = Rc::from(format!("{s}{more}"));
        }
        (Val::Dict(d), m) => match m {
            "removeValue" => {
                let key = match args {
                    [(Some(l), k)] if l == "forKey" => crate::value::DictKey::of(k),
                    _ => None,
                }
                .ok_or("`removeValue(forKey: key)`: a key is expected")?;
                Rc::make_mut(d).shift_remove(&key);
            }
            "removeAll" => Rc::make_mut(d).clear(),
            m => return Err(format!("unknown `{m}` on a dictionary (removeValue, removeAll)")),
        },
        (Val::Array(a), m) => {
            let a = Rc::make_mut(a);
            match m {
                "append" => a.push(pos(0).ok_or("`append`: a value is expected")?),
                "insert" => {
                    let i = at()?;
                    if i > a.len() {
                        return Err(format!(
                            "`insert`: index {i} out of the array ({} elements)",
                            a.len()
                        ));
                    }
                    a.insert(i, pos(0).ok_or("`insert`: a value is expected")?);
                }
                "remove" if !args.iter().any(|(l, _)| l.as_deref() == Some("ids")) => {
                    let i = at()?;
                    if i >= a.len() {
                        return Err(format!(
                            "`remove`: index {i} out of the array ({} elements)",
                            a.len()
                        ));
                    }
                    a.remove(i);
                }
                "removeLast" => {
                    a.pop();
                }
                "removeFirst" => {
                    if !a.is_empty() {
                        a.remove(0);
                    }
                }
                "removeAll" => a.clear(),
                // The elements whose value (or field `id`) is in `ids` (with `.onDelete`).
                "remove" if args.iter().any(|(l, _)| l.as_deref() == Some("ids")) => {
                    let ids = match args.iter().find(|(l, _)| l.as_deref() == Some("ids")) {
                        Some((_, Val::Array(ids))) => ids.clone(),
                        _ => return Err("`remove(ids:)`: an array of identifiers is expected".into()),
                    };
                    a.retain(|v| !ids.contains(&v.get("id").unwrap_or_else(|| v.clone())));
                }
                m => {
                    return Err(format!(
                        "unknown `{m}` on an array (append, insert, remove, removeLast…)"
                    ));
                }
            }
        }
        (v, m) => return Err(format!("unknown `{m}` on a {}", v.type_name())),
    }
    Ok(())
}

/// `p.play()`, `p.seek(0.5)`… in an action.
fn timeline_method(tl: TimelineState, name: &str, args: &[(Option<String>, Val)]) -> Result<(), String> {
    match name {
        "play" => tl.play(),
        "pause" => tl.pause(),
        "stop" => tl.stop(),
        "reverse" => tl.reverse(),
        "toggle" => {
            if tl.is_playing() {
                tl.pause()
            } else {
                tl.play()
            }
        }
        "seek" => {
            let t = args
                .first()
                .and_then(|(_, v)| v.as_f64())
                .ok_or("`seek`: a time (in seconds) is expected")?;
            tl.seek(t as f32)
        }
        n => {
            return Err(format!(
                "unknown `{n}` on a timeline (play, pause, stop, reverse, toggle, seek)"
            ));
        }
    }
    Ok(())
}

/// `recv.name` or `recv.name(args)`.
fn member(r: &Val, name: &str, args: Option<Vec<(Option<String>, Val)>>) -> Result<Val, String> {
    match r {
        Val::Effect(e) => effect_method(*e, name, args.as_deref().unwrap_or(&[])),
        Val::Str(s) if &**s == UNDO_MANAGER && args.is_none() => {
            let m = veka_ui::UndoManager::current();
            Ok(match name {
                "canUndo" => Val::Bool(m.can_undo()),
                "canRedo" => Val::Bool(m.can_redo()),
                "undoActionName" => Val::Str(Rc::from(m.undo_action_name().unwrap_or_default())),
                "redoActionName" => Val::Str(Rc::from(m.redo_action_name().unwrap_or_default())),
                "undoMenuItemTitle" => Val::Str(Rc::from(m.undo_menu_title())),
                "redoMenuItemTitle" => Val::Str(Rc::from(m.redo_menu_title())),
                "isUndoing" => Val::Bool(m.is_undoing()),
                "isRedoing" => Val::Bool(m.is_redoing()),
                _ => {
                    return Err(format!(
                        "unknown `undo.{name}` (`canUndo`, `canRedo`, `undoActionName`, `redoActionName`, \
                         `undoMenuItemTitle`, `redoMenuItemTitle`)"
                    ));
                }
            })
        }
        Val::Object(o) if args.is_none() => o.get(name).ok_or_else(|| {
            format!(
                "`{}` has no field `{name}`{}",
                o.class(),
                suggest(name, o.field_names().iter().map(|k| &**k))
            )
        }),
        Val::Dict(d) if args.is_none() => Ok(match name {
            "count" => Val::Int(d.len() as i64),
            "isEmpty" => Val::Bool(d.is_empty()),
            "keys" => Val::Array(Rc::new(d.keys().map(|k| k.to_val()).collect())),
            "values" => Val::Array(Rc::new(d.values().cloned().collect())),
            _ => {
                return Err(format!(
                    "unknown `{name}` on a dictionary (count, isEmpty, keys, values, or `[\"{name}\"]`)"
                ));
            }
        }),
        // The object of a JSON answer, whose keys are not known.
        Val::Record(f) if args.is_none() && name == "keys" && r.get(name).is_none() => Ok(Val::Array(
            Rc::new(f.iter().map(|(k, _)| Val::Str(k.clone())).collect()),
        )),
        Val::Record(_) if args.is_none() => r.get(name).ok_or_else(|| {
            let Val::Record(f) = r else { unreachable!() };
            format!("no field `{name}`{}", suggest(name, f.iter().map(|(k, _)| &**k)))
        }),
        Val::Timeline(t) if args.is_none() => Ok(match name {
            "time" => Val::Float(t.time() as f64),
            "duration" => Val::Float(t.duration() as f64),
            "isPlaying" => Val::Bool(t.is_playing()),
            "isReversed" => Val::Bool(t.is_reversed()),
            track => Val::Float(t.value(track) as f64),
        }),
        Val::Sym(s) => {
            let mut s = (**s).clone();
            s.chain.push((name.to_owned(), args));
            Ok(Val::Sym(Rc::new(s)))
        }
        // A color kept in a value, a parameter or a state; a gradient fades whole.
        Val::Color(_) | Val::Paint(_) if name == "opacity" => {
            let o = match args.unwrap_or_default().as_slice() {
                [(None, x)] => x.as_f64(),
                _ => None,
            }
            .ok_or("`.opacity(…)` takes a number")? as f32;
            Ok(match r {
                Val::Color(c) => Val::Color(c.opacity(o)),
                Val::Paint(p) => Val::Paint(p.opacity(o)),
                _ => unreachable!(),
            })
        }
        Val::Array(a) if args.is_none() => match name {
            "count" => Ok(Val::Int(a.len() as i64)),
            "isEmpty" => Ok(Val::Bool(a.is_empty())),
            "first" => Ok(a.first().cloned().unwrap_or_default()),
            "last" => Ok(a.last().cloned().unwrap_or_default()),
            _ => Err(format!(
                "unknown `{name}` on an array (count, isEmpty, first, last)"
            )),
        },
        Val::Array(a) if name == "contains" => {
            let x = args
                .and_then(|v| v.into_iter().next())
                .map(|(_, v)| v)
                .ok_or("`contains`: a value is expected")?;
            Ok(Val::Bool(a.contains(&x)))
        }
        // `for (i, x) in list.enumerated()`.
        Val::Array(a) if name == "enumerated" && args.as_ref().is_some_and(|v| v.is_empty()) => {
            Ok(Val::Array(Rc::new(
                a.iter()
                    .enumerate()
                    .map(|(i, v)| Val::record([("offset", Val::Int(i as i64)), ("element", v.clone())]))
                    .collect(),
            )))
        }
        Val::Array(a) if name == "sorted" && args.as_ref().is_none_or(|v| v.is_empty()) => {
            let mut v = (**a).clone();
            v.sort_by(compare);
            Ok(Val::Array(Rc::new(v)))
        }
        Val::Array(a) if name == "reversed" && args.as_ref().is_none_or(|v| v.is_empty()) => {
            Ok(Val::Array(Rc::new(a.iter().rev().cloned().collect())))
        }
        Val::Str(s)
            if args.as_ref().is_some_and(|v| v.is_empty())
                && matches!(name, "lowercased" | "uppercased" | "trimmed") =>
        {
            Ok(Val::Str(Rc::from(match name {
                "lowercased" => s.to_lowercase(),
                "uppercased" => s.to_uppercase(),
                _ => s.trim().to_owned(),
            })))
        }
        Val::Str(s) if matches!(name, "contains" | "hasPrefix" | "hasSuffix") => {
            let x = match args.and_then(|v| v.into_iter().next()).map(|(_, v)| v) {
                Some(Val::Str(x)) => x,
                _ => return Err(format!("`{name}`: a text is expected")),
            };
            Ok(Val::Bool(match name {
                "contains" => s.contains(&*x),
                "hasPrefix" => s.starts_with(&*x),
                _ => s.ends_with(&*x),
            }))
        }
        Val::Str(s) if name == "replacing" => {
            let a = args.unwrap_or_default();
            match a.as_slice() {
                [(None, Val::Str(from)), (Some(l), Val::Str(to))] if l == "with" => {
                    // As in Swift, an empty pattern replaces nothing.
                    Ok(Val::Str(Rc::from(if from.is_empty() {
                        s.to_string()
                    } else {
                        s.replace(&**from, to)
                    })))
                }
                _ => Err("`replacing(\"a\", with: \"b\")`: two texts are expected".into()),
            }
        }
        // `prefix(n)`: the first `n` characters, as Swift.
        Val::Str(s) if name == "prefix" => match args.unwrap_or_default().as_slice() {
            [(None, Val::Int(n))] if *n >= 0 => Ok(Val::Str(Rc::from(
                s.chars().take(*n as usize).collect::<String>(),
            ))),
            _ => Err("`prefix(n)` takes a whole number, 0 or more".into()),
        },
        Val::Str(s) if name == "first" && args.is_none() => Ok(Val::Str(Rc::from(
            s.chars().next().map(String::from).unwrap_or_default(),
        ))),
        Val::Str(s) if name == "count" && args.is_none() => Ok(Val::Int(s.chars().count() as i64)),
        Val::Str(s) if name == "isEmpty" && args.is_none() => Ok(Val::Bool(s.is_empty())),
        v => Err(format!("unknown `.{name}` on a {}", v.type_name())),
    }
}

/// The error of a `for` among views.
const FOR_IN_VIEW: &str =
    "`for` only goes in an action or a function: `ForEach(list) { x in … }` repeats views";

/// The key of a dictionary a value makes.
fn dict_key(v: &Val, span: Span) -> R<crate::value::DictKey> {
    crate::value::DictKey::of(v).ok_or_else(|| {
        err(
            span,
            format!(
                "the key of a dictionary is a text, an integer or a boolean, not a {}",
                v.type_name()
            ),
        )
    })
}

/// The values of a lazy `ForEach`.
enum Items {
    Range(i64, i64),
    Array(Rc<Vec<Val>>),
}

impl Items {
    fn len(&self) -> usize {
        match self {
            Items::Range(lo, hi) => (hi - lo) as usize,
            Items::Array(a) => a.len(),
        }
    }

    fn get(&self, i: usize) -> Val {
        match self {
            Items::Range(lo, _) => Val::Int(lo + i as i64),
            Items::Array(a) => a[i].clone(),
        }
    }
}

/// The order of `sorted()`: numbers, then texts (first without regard to case or accents).
fn compare(a: &Val, b: &Val) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (Val::Str(x), Val::Str(y)) => x.to_lowercase().cmp(&y.to_lowercase()).then_with(|| x.cmp(y)),
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            _ => a.to_string().cmp(&b.to_string()),
        },
    }
}

/// The names of the library (for "did you mean").
const BUILTINS: &[&str] = &[
    "screens",
    "openURL",
    "donateTipEvent",
    "invalidateTip",
    "resetTips",
    "showAllTipsForTesting",
    "setTipFrequency",
    "postNotification",
    "requestNotificationAuthorization",
    "withUndo",
    "clipboardText",
    "setClipboardText",
    "setClipboard",
    "clipboardData",
    "clipboardHas",
    "registerFont",
    "mergeFont",
    "cancelDrag",
    "openContextMenu",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "sqrt",
    "pow",
    "exp",
    "log",
    "floor",
    "ceil",
    "round",
    "abs",
    "min",
    "max",
    "clamp",
    "lerp",
    "random",
    "len",
    "format",
    "rgb",
    "rgba",
    "token",
    "String",
    "Int",
    "Float",
    "source",
    "joinPath",
    "fileName",
    "fileStem",
    "fileExtension",
    "parentPath",
    "vkDeclarations",
    "vkDeclarationAt",
    "vkErrors",
    "vkComponent",
    "vkModifierNames",
    "vkColorCode",
    "vkColorOf",
    "vkLiteral",
    "vkQuote",
    "vkViewSymbol",
    "vkTemplate",
    "vkStates",
    "vkAction",
    "vkStep",
    "vkArgument",
    "vkSetArgument",
    "vkPart",
    "vkWithPart",
    "vkNumberOf",
    "vkNumberCode",
    "vkPaint",
    "vkGradientCode",
    "vkInsertChild",
    "vkRemove",
    "vkDuplicate",
    "vkMove",
    "vkModifiers",
    "vkSetModifier",
    "vkRemoveModifier",
    "vkAddState",
    "vkRouteScreen",
    "vkSheetScreen",
    "vkAddEvent",
    "vkListenScreen",
    "readFile",
    "writeFile",
    "listDir",
    "createDir",
    "removePath",
    "renamePath",
    "fileExists",
    "isDirectory",
    "fileSize",
    "openFileDialog",
    "saveFileDialog",
    "chooseFolderDialog",
    "launchFiles",
    "openProject",
    "createProject",
    "fileTree",
    "appVersion",
    "updateStatus",
    "checkForUpdates",
    "installUpdate",
    "libraryPackages",
    "packageInfo",
    "installPackage",
    "uninstallPackage",
    "setPackageActive",
    "openLibrary",
    "openHub",
    "restartEditor",
    "editorLaunch",
    "exportPlan",
    "exportApp",
    "editorSymbols",
    "designCheck",
    "designFix",
    "designFixAll",
    "pluginPanels",
    "docsSections",
    "docsPage",
    "docsSearch",
    "docsResolve",
    "docsProject",
    "docsNewPage",
    "docsSave",
    "docsDelete",
    "documentationProject",
    "showDocumentation",
    "docsQuickHelp",
    "docsRequestSerial",
    "docsTakeRequest",
    "hubState",
    "hubOpen",
    "hubNew",
    "hubAdd",
    "hubAddRust",
    "hubForget",
    "hubNewFolder",
    "hubSkipEditor",
    "hubReveal",
    "hubWiki",
    "hubRemove",
    "hubCheck",
    "hubInstall",
    "hubUpdate",
    "hubLink",
    "libraryState",
    "libraryRefresh",
    "libraryInstall",
    "libraryAdd",
    "libraryAnswer",
    "libraryProject",
    "libraryRemove",
];

/// The functions that touch the system: the host provides them (`System`).
pub(crate) const SYSTEM_FNS: &[&str] = &[
    "readFile",
    "loadImage",
    "writeFile",
    "listDir",
    "createDir",
    "removePath",
    "renamePath",
    "fileExists",
    "isDirectory",
    "fileSize",
    "openFileDialog",
    "saveFileDialog",
    "chooseFolderDialog",
    "launchFiles",
    "openProject",
    "createProject",
    "fileTree",
    "appVersion",
    "updateStatus",
    "checkForUpdates",
    "installUpdate",
    "libraryPackages",
    "packageInfo",
    "installPackage",
    "uninstallPackage",
    "setPackageActive",
    "openLibrary",
    "openHub",
    "restartEditor",
    "editorLaunch",
    "exportPlan",
    "exportApp",
    "editorSymbols",
    "designCheck",
    "designFix",
    "designFixAll",
    "pluginPanels",
    "docsSections",
    "docsPage",
    "docsSearch",
    "docsResolve",
    "docsProject",
    "docsNewPage",
    "docsSave",
    "docsDelete",
    "documentationProject",
    "showDocumentation",
    "docsQuickHelp",
    "docsRequestSerial",
    "docsTakeRequest",
    "hubState",
    "hubOpen",
    "hubNew",
    "hubAdd",
    "hubAddRust",
    "hubForget",
    "hubNewFolder",
    "hubSkipEditor",
    "hubReveal",
    "hubWiki",
    "hubRemove",
    "hubCheck",
    "hubInstall",
    "hubUpdate",
    "hubLink",
    "libraryState",
    "libraryRefresh",
    "libraryInstall",
    "libraryAdd",
    "libraryAnswer",
    "libraryProject",
    "libraryRemove",
];

/// Paths: pure (text), so in the core. The separator stays `/`; `\\` is read as `/`.
fn path_fn(name: &str, args: &[(Option<String>, Val)]) -> Option<Result<Val, String>> {
    let strs: Result<Vec<String>, String> = args
        .iter()
        .map(|(_, v)| match v {
            Val::Str(s) => Ok(s.replace('\\', "/")),
            v => Err(format!("`{name}`: a text is expected, found {}", v.type_name())),
        })
        .collect();
    let one = |strs: Vec<String>| -> Result<String, String> {
        match strs.as_slice() {
            [s] => Ok(s.clone()),
            _ => Err(format!("`{name}(path)`: a path is expected")),
        }
    };
    let split = |s: &str| -> (String, String) {
        let t = s.trim_end_matches('/');
        match t.rfind('/') {
            Some(i) => (if i == 0 { "/".into() } else { t[..i].into() }, t[i + 1..].into()),
            None => (String::new(), t.into()),
        }
    };
    Some(strs.and_then(|strs| match name {
        "joinPath" => {
            let mut out = String::new();
            for s in strs.iter().filter(|s| !s.is_empty()) {
                if s.starts_with('/') || out.is_empty() {
                    if s.starts_with('/') {
                        out.clear();
                    }
                    out += s;
                } else {
                    out = format!("{}/{}", out.trim_end_matches('/'), s);
                }
            }
            Ok(Val::from(out.as_str()))
        }
        "fileName" => Ok(Val::from(split(&one(strs)?).1.as_str())),
        "parentPath" => Ok(Val::from(split(&one(strs)?).0.as_str())),
        "fileStem" | "fileExtension" => {
            let file = split(&one(strs)?).1;
            let (stem, ext) = match file.rfind('.') {
                Some(i) if i > 0 => (file[..i].to_string(), file[i + 1..].to_string()),
                _ => (file.clone(), String::new()),
            };
            Ok(Val::from(if name == "fileStem" { stem } else { ext }.as_str()))
        }
        _ => unreachable!(),
    }))
}

/// `random(seed)`: a number from 0 to 1, always the same for the same seed (SplitMix64).
pub(crate) fn random01(seed: &Val) -> f64 {
    let bits = match seed {
        Val::Int(i) => *i as u64,
        Val::Float(f) => f.to_bits(),
        Val::Bool(b) => *b as u64,
        Val::Str(s) => s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100_0000_01b3)
        }),
        _ => 0,
    };
    let mut z = bits.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// `format("%.1f €", x)` : `%d`, `%f`, `%.Nf`, `%s`, `%%`.
fn format_text(fmt: &str, args: &[Val]) -> Result<String, String> {
    let mut out = String::new();
    let mut it = fmt.chars().peekable();
    let mut next = args.iter();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut prec = None;
        if it.peek() == Some(&'.') {
            it.next();
            let mut digits = String::new();
            while let Some(d) = it.peek().filter(|d| d.is_ascii_digit()) {
                digits.push(*d);
                it.next();
            }
            prec = digits.parse::<usize>().ok();
        }
        let spec = it.next().ok_or("`format`: `%` at the end of the text")?;
        if spec == '%' {
            out.push('%');
            continue;
        }
        let v = next.next().ok_or("`format`: not enough values")?;
        match spec {
            'd' => out.push_str(&format!(
                "{}",
                v.as_f64().ok_or("`%d`: a number is expected")?.round() as i64
            )),
            'f' => out.push_str(&format!(
                "{:.*}",
                prec.unwrap_or(6),
                v.as_f64().ok_or("`%f`: a number is expected")?
            )),
            's' => out.push_str(&v.to_string()),
            c => return Err(format!("`format`: unknown `%{c}` (%d, %f, %.2f, %s, %%)")),
        }
    }
    Ok(out)
}

/// Maths: `None` if `name` is not one of them.
fn math(name: &str, args: &[(Option<String>, Val)]) -> Option<Result<Val, String>> {
    let n = |i: usize| -> Result<f64, String> {
        args.get(i)
            .and_then(|(_, v)| v.as_f64())
            .ok_or_else(|| format!("`{name}`: a number is expected as argument {}", i + 1))
    };
    let one = |f: fn(f64) -> f64| n(0).map(|x| Val::Float(f(x)));
    Some(match name {
        "sin" => one(f64::sin),
        "cos" => one(f64::cos),
        "tan" => one(f64::tan),
        "asin" => one(f64::asin),
        "acos" => one(f64::acos),
        "atan" => one(f64::atan),
        "sqrt" => one(f64::sqrt),
        "exp" => one(f64::exp),
        "log" => one(f64::ln),
        "atan2" => (|| Ok(Val::Float(n(0)?.atan2(n(1)?))))(),
        "pow" => (|| Ok(Val::Float(n(0)?.powf(n(1)?))))(),
        "floor" | "ceil" | "round" => n(0).map(|x| {
            Val::Int(match name {
                "floor" => x.floor(),
                "ceil" => x.ceil(),
                _ => x.round(),
            } as i64)
        }),
        "clamp" => match args {
            [(_, Val::Int(x)), (_, Val::Int(lo)), (_, Val::Int(hi))] => {
                Ok(Val::Int((*x).clamp(*lo, (*hi).max(*lo))))
            }
            _ => (|| {
                let (x, lo, hi) = (n(0)?, n(1)?, n(2)?);
                Ok(Val::Float(x.max(lo).min(hi.max(lo))))
            })(),
        },
        "lerp" => (|| {
            let (a, b, t) = (n(0)?, n(1)?, n(2)?);
            Ok(Val::Float(a + (b - a) * t))
        })(),
        "random" => match args.len() {
            1 => Ok(Val::Float(random01(&args[0].1))),
            3 => (|| {
                let (lo, hi) = (n(1)?, n(2)?);
                Ok(Val::Float(lo + (hi - lo) * random01(&args[0].1)))
            })(),
            _ => Err("`random(seed)` or `random(seed, min, max)`".into()),
        },
        "len" => match args.first().map(|a| &a.1) {
            Some(Val::Str(s)) => Ok(Val::Int(s.chars().count() as i64)),
            Some(v) => v
                .items()
                .map(|i| Val::Int(i.len() as i64))
                .ok_or_else(|| format!("`len`: an array is expected, found {}", v.type_name())),
            None => Err("`len(array)`".into()),
        },
        "format" => match args.split_first() {
            Some(((_, Val::Str(f)), rest)) => {
                let rest: Vec<Val> = rest.iter().map(|(_, v)| v.clone()).collect();
                format_text(f, &rest).map(|s| Val::Str(s.into()))
            }
            _ => Err("`format(\"%.1f\", x)`: a format text is expected".into()),
        },
        _ => return None,
    })
}

/// A parameter's name as a title for people: `systemImage` → "System image".
fn title_of(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

thread_local! {
    /// The schema of the views and modifiers, for `vkComponent`.
    static SCHEMA: veka_ui::schema::Schema = veka_charts::schema::schema();
}

/// Les fonctions de base.
/// Opens `url` when its scheme is `http`, `https` or `mailto`: true when something opened it.
fn open_url_checked(url: &str) -> Result<bool, String> {
    let scheme = url.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
    match scheme.as_deref() {
        Some("http" | "https" | "mailto") => Ok(veka_ui::open_url(url)),
        _ => Err(format!(
            "`openURL(\"{url}\")`: only http, https and mailto addresses open"
        )),
    }
}

fn builtin(name: &str, args: &[(Option<String>, Val)]) -> Result<Val, String> {
    if let Some(p) = gradient(name, args) {
        return p.map(Val::Paint);
    }
    if let Some(r) = math(name, args) {
        return r;
    }
    if matches!(
        name,
        "joinPath" | "fileName" | "fileStem" | "fileExtension" | "parentPath"
    ) {
        return path_fn(name, args).expect("path function");
    }
    let n = |i: usize| -> Result<f64, String> {
        args.get(i)
            .and_then(|(_, v)| v.as_f64())
            .ok_or_else(|| format!("`{name}`: a number is expected as argument {}", i + 1))
    };
    let f = |v: f64| v as f32;
    let text_arg = |i: usize| -> Result<String, String> {
        match args.get(i) {
            Some((_, Val::Str(s))) => Ok(s.to_string()),
            Some((_, v)) => Ok(v.to_string()),
            None => Err(format!("`{name}`: a text is expected as argument {}", i + 1)),
        }
    };
    Ok(match name {
        "vkDeclarations" => Val::from(
            crate::decls::declarations(&text_arg(0)?)
                .iter()
                .map(declaration_val)
                .collect::<Vec<_>>(),
        ),
        "vkDeclarationAt" => {
            let source = text_arg(0)?;
            let found = if args.len() >= 3 {
                // `vkDeclarationAt(code, line, column)`: the declaration that starts there.
                let (line, column) = (n(1)? as u32, n(2)? as u32);
                crate::decls::declarations(&source)
                    .into_iter()
                    .find(|d| d.line == line && d.column == column)
            } else {
                let at = usize::try_from(n(1)? as i64).unwrap_or(0);
                crate::decls::declaration_at(&source, at)
            };
            match found {
                Some(d) => declaration_val(&d),
                None => declaration_val(&crate::decls::Declaration {
                    name: String::new(),
                    range: 0..0,
                    line: 0,
                    column: 0,
                    id: String::new(),
                    parent: None,
                    view: String::new(),
                }),
            }
        }
        // `vkErrors(code)`: the errors that keep the text from reading, `{ line, column, offset, message }`.
        "vkErrors" => {
            let source = text_arg(0)?;
            let (_, errors) = crate::parser::parse(&source);
            Val::from(
                errors
                    .iter()
                    .filter(|d| d.is_error())
                    .map(|d| {
                        let (line, column) = (d.span.line.max(1), d.span.col.max(1));
                        let start: usize = source
                            .split_inclusive('\n')
                            .take(line as usize - 1)
                            .map(str::len)
                            .sum();
                        let offset = start
                            + source[start.min(source.len())..]
                                .chars()
                                .take(column as usize - 1)
                                .map(char::len_utf8)
                                .sum::<usize>();
                        Val::record([
                            ("line", Val::Int(i64::from(line))),
                            ("column", Val::Int(i64::from(column))),
                            ("offset", Val::Int(offset.min(source.len()) as i64)),
                            ("message", Val::from(d.message.as_str())),
                        ])
                    })
                    .collect::<Vec<_>>(),
            )
        }
        // `vkComponent(name)`: a view or a modifier of Veka, from the schema: `{ name, kind, params }`, each
        // parameter `{ name, type, values, required, index }` (`kind` is `""` for an unknown name).
        // `vkModifierNames(query, limit)`: the names of the modifiers a view can take that contain `query`
        // (any case), those that start with it first, then in alphabetical order; at most `limit` (0: all).
        "vkModifierNames" => {
            let query = match args.first() {
                Some((_, Val::Str(q))) => q.trim().to_lowercase(),
                _ => String::new(),
            };
            let limit = n(1).map_or(0, |v| v.max(0.0) as usize);
            SCHEMA.with(|schema| {
                let mut names: Vec<&str> = schema
                    .entries()
                    .filter(|e| e.kind == EntryKind::Modifier && e.name.to_lowercase().contains(&query))
                    .map(|e| e.name)
                    .collect();
                names.sort_unstable_by_key(|n| (!n.to_lowercase().starts_with(&query), n.to_lowercase()));
                names.dedup();
                if limit > 0 {
                    names.truncate(limit);
                }
                Val::Array(Rc::new(names.into_iter().map(Val::from).collect()))
            })
        }
        // `vkColorCode(color)`: the code of a color, `rgb(0.2, 0.5, 1)` (`rgba(…)` when it is see-through).
        "vkColorCode" => {
            let Some((_, Val::Color(c))) = args.first() else {
                return Err("`vkColorCode(color)`: a color".into());
            };
            Val::from(color_code(*c))
        }
        // `vkColorOf(code)`: the color that `rgb(…)` or `rgba(…)` with numbers, or `#2A7FFF`, writes; black
        // otherwise.
        "vkColorOf" => {
            let code = text_arg(0)?;
            Val::Color(written_color(&code).unwrap_or(veka_foundation::Color::Black))
        }
        // `vkPart(arguments, label)`: the value `label` in the arguments of a modifier (`width: 20, height: 8`;
        // `""`: the first one without a label), or an empty text.
        "vkPart" => Val::from(crate::decls::part(&text_arg(0)?, &text_arg(1)?).unwrap_or_default()),
        // `vkWithPart(arguments, label, value)`: the same arguments with `label` set to `value`, or without it
        // when `value` is empty.
        "vkWithPart" => {
            let written = text_arg(0)?;
            let changed = crate::decls::with_part(&written, &text_arg(1)?, &text_arg(2)?);
            Val::from(changed.unwrap_or_else(|| written.to_string()))
        }
        // `vkNumberOf(code, family)`: the number a value stands for, for a slider: `12`, `.medium` in "spacing"
        // or "radius", `.title` in "font", `.bold` in "weight"; `0` for anything else.
        "vkNumberOf" => {
            let (code, family) = (text_arg(0)?, text_arg(1)?);
            Val::Float(f64::from(written_number(&code, &family).unwrap_or(0.0)))
        }
        // `vkNumberCode(x)`: a number as people write it: `28`, `0.5`.
        "vkNumberCode" => Val::from(short(n(0).unwrap_or(0.0) as f32)),
        // `vkPaint(code)`: what a color setting shows: `{ kind, first, second, angle }` with kind "none", "token",
        // "color", "gradient" (two colors along a line, `angle` in degrees, 0 upward) or "other".
        "vkPaint" => {
            let code = text_arg(0)?;
            let black = veka_foundation::Color::Black;
            let (kind, first, second, angle) = if code.trim().is_empty() {
                ("none", black, black, 180.0)
            } else if let Some(c) = written_color(&code) {
                ("color", c, c, 180.0)
            } else if let Some((a, b, angle)) = written_gradient(&code) {
                ("gradient", a, b, angle)
            } else if matches!(
                crate::parser::parse_expr(code.trim()).map(|e| e.kind),
                Ok(ExprKind::Symbol(_) | ExprKind::Member { .. })
            ) {
                ("token", black, black, 180.0)
            } else {
                ("other", black, black, 180.0)
            };
            Val::record([
                ("kind", Val::from(kind)),
                ("first", Val::Color(first)),
                ("second", Val::Color(second)),
                ("angle", Val::Float(f64::from(angle))),
            ])
        }
        // `vkGradientCode(first, second, angle)`: the code of a gradient between two colors, along `angle`
        // (degrees, 0 upward, clockwise).
        "vkGradientCode" => {
            let (Some((_, Val::Color(a))), Some((_, Val::Color(b)))) = (args.first(), args.get(1)) else {
                return Err("`vkGradientCode(first, second, angle)`: two colors and an angle".into());
            };
            let (dx, dy) = (n(2).unwrap_or(180.0) as f32).to_radians().sin_cos();
            let at = |x: f32, y: f32| format!("[{}, {}]", short(0.5 + x / 2.0), short(0.5 - y / 2.0));
            Val::from(format!(
                "LinearGradient(colors: [{}, {}], from: {}, to: {})",
                color_code(*a),
                color_code(*b),
                at(-dx, -dy),
                at(dx, dy)
            ))
        }
        "vkComponent" => {
            let name = text_arg(0)?;
            // `Image` is built by the language (a symbol or a picture), not by the schema.
            const IMAGE: &[veka_ui::schema::ParamSpec] = &[veka_ui::schema::ParamSpec {
                name: "systemName",
                ty: veka_ui::schema::ValueType::String,
                required: false,
                doc: "the symbol's name",
            }];
            SCHEMA.with(|schema| {
                let entry = schema.get(&name);
                let kind = match entry.map(|e| e.kind) {
                    _ if name == "Image" => "view",
                    Some(veka_ui::schema::EntryKind::Primitive) => "view",
                    Some(veka_ui::schema::EntryKind::Modifier) => "modifier",
                    None => "",
                };
                let params: Vec<Val> = if name == "Image" {
                    Some(IMAGE)
                } else {
                    entry.map(|e| e.params)
                }
                .unwrap_or_default()
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    use veka_ui::schema::ValueType as T;
                    let (ty, values): (&str, Vec<Val>) = match p.ty {
                        T::Bool => ("bool", vec![]),
                        T::Number => ("number", vec![]),
                        T::String => ("string", vec![]),
                        T::Color | T::Paint => ("color", vec![]),
                        T::Enum(v) => ("enum", v.iter().map(|s| Val::from(*s)).collect()),
                        T::Weight => (
                            "enum",
                            veka_ui::schema::WEIGHTS.iter().map(|s| Val::from(*s)).collect(),
                        ),
                        T::Action => ("action", vec![]),
                        T::Binding => ("binding", vec![]),
                        _ => ("other", vec![]),
                    };
                    Val::record([
                        ("name", Val::from(p.name)),
                        ("title", Val::from(title_of(p.name).as_str())),
                        ("type", Val::from(ty)),
                        ("values", Val::from(values)),
                        ("required", Val::Bool(p.required)),
                        ("index", Val::Int(i as i64)),
                    ])
                })
                .collect();
                Val::record([
                    ("name", Val::from(name.as_str())),
                    ("kind", Val::from(kind)),
                    ("params", Val::from(params)),
                ])
            })
        }
        // `vkLiteral(code)`: what a value written in `.vk` is, for an editor field: `{ kind, value }` with kind
        // "string" (value: the text, unescaped), "number", "bool", "symbol" (value without the `.`), "none"
        // (nothing written) or "expression" (anything else: a state, a computation…).
        "vkLiteral" => {
            let code = text_arg(0)?;
            let code = code.trim();
            let (kind, value) = match crate::parser::parse_expr(code).map(|e| e.kind) {
                _ if code.is_empty() => ("none", String::new()),
                // A text, with the values it shows (`"\\(count) clicks"`) written `{count}`.
                Ok(ExprKind::Str(parts))
                    if parts.iter().all(|p| match p {
                        crate::ast::StrPart::Text(_) => true,
                        crate::ast::StrPart::Expr(e) => matches!(e.kind, ExprKind::Ident(_)),
                    }) =>
                {
                    (
                        "string",
                        parts
                            .iter()
                            .map(|p| match p {
                                crate::ast::StrPart::Text(t) => t.clone(),
                                crate::ast::StrPart::Expr(e) => match &e.kind {
                                    ExprKind::Ident(n) => format!("{{{n}}}"),
                                    _ => String::new(),
                                },
                            })
                            .collect(),
                    )
                }
                Ok(ExprKind::Int(_) | ExprKind::Float(_)) => ("number", code.to_string()),
                Ok(ExprKind::Unary { expr, .. })
                    if matches!(expr.kind, ExprKind::Int(_) | ExprKind::Float(_)) =>
                {
                    ("number", code.to_string())
                }
                Ok(ExprKind::Bool(b)) => ("bool", b.to_string()),
                Ok(ExprKind::Symbol(n)) => ("symbol", n),
                _ => ("expression", code.to_string()),
            };
            Val::record([("kind", Val::from(kind)), ("value", Val::from(value.as_str()))])
        }
        // `vkTemplate(text, names)`: as `vkQuote`, with `{name}` showing the value `name` when it is one of
        // `names` (`"{count} clicks"` gives `"\\(count) clicks"`); other braces stay as written.
        "vkTemplate" => {
            let t = text_arg(0)?;
            let names: Vec<String> = match args.get(1) {
                Some((_, Val::Array(a))) => a.iter().map(|v| v.to_string()).collect(),
                _ => Vec::new(),
            };
            let mut out = String::from("\"");
            let mut rest: &str = &t;
            while let Some(c) = rest.chars().next() {
                if c == '{'
                    && let Some(close) = rest.find('}')
                    && names.iter().any(|n| *n == rest[1..close])
                {
                    out.push_str(&format!("\\({})", &rest[1..close]));
                    rest = &rest[close + 1..];
                    continue;
                }
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    _ => out.push(c),
                }
                rest = &rest[c.len_utf8()..];
            }
            out.push('"');
            Val::from(out.as_str())
        }
        // `vkViewSymbol(name)`: the symbol that stands for a view (`"Button"` → `"hand.tap"`).
        "vkViewSymbol" => Val::from(crate::view_symbols::view_symbol(&text_arg(0)?)),
        // `vkQuote(text)`: a `.vk` string literal that reads as `text` (`"Say \"hi\""`).
        "vkQuote" => {
            let t = text_arg(0)?;
            let mut out = String::from("\"");
            for c in t.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    _ => out.push(c),
                }
            }
            out.push('"');
            Val::from(out.as_str())
        }
        // `vkStates(code, view)`: the `@State` values of a view, `{ name, value, kind }` (kind: "text",
        // "number", "bool", "list", "record" or "other").
        "vkStates" => Val::from(
            crate::decls::states(&text_arg(0)?, &text_arg(1)?)
                .unwrap_or_default()
                .into_iter()
                .map(|st| {
                    Val::record([
                        ("name", Val::from(st.name.as_str())),
                        ("value", Val::from(st.value.as_str())),
                        ("kind", Val::from(st.kind)),
                    ])
                })
                .collect::<Vec<_>>(),
        ),
        // `vkAction(code, id)`: the steps of a declaration's action, `{ ok, steps }`, each step
        // `{ index, kind, target, value, code }`; `vkStep(line)`: what one statement does.
        "vkAction" | "vkStep" => {
            let step = |(i, s): (usize, crate::decls::Step)| {
                Val::record([
                    ("index", Val::Int(i as i64)),
                    ("kind", Val::from(s.kind)),
                    ("target", Val::from(s.target.as_str())),
                    ("value", Val::from(s.value.as_str())),
                    ("code", Val::from(s.code.as_str())),
                ])
            };
            if name == "vkStep" {
                step((0, crate::decls::step(&text_arg(0)?)))
            } else {
                let found = crate::decls::action(&text_arg(0)?, &text_arg(1)?);
                Val::record([
                    ("ok", Val::Bool(found.is_some())),
                    (
                        "steps",
                        Val::from(
                            found
                                .unwrap_or_default()
                                .into_iter()
                                .enumerate()
                                .map(step)
                                .collect::<Vec<_>>(),
                        ),
                    ),
                ])
            }
        }
        "vkArgument" => Val::from(
            crate::decls::argument_text(&text_arg(0)?, &text_arg(1)?, &text_arg(2)?).unwrap_or_default(),
        ),
        "vkModifiers" => Val::from(
            crate::decls::modifiers(&text_arg(0)?, &text_arg(1)?)
                .unwrap_or_default()
                .into_iter()
                .map(|m| {
                    Val::record([
                        ("name", Val::from(m.name.as_str())),
                        ("arguments", Val::from(m.arguments.as_str())),
                        ("start", Val::Int(m.range.start as i64)),
                        ("end", Val::Int(m.range.end as i64)),
                    ])
                })
                .collect::<Vec<_>>(),
        ),
        "vkSetArgument" | "vkInsertChild" | "vkRemove" | "vkDuplicate" | "vkMove" | "vkSetModifier"
        | "vkRemoveModifier" | "vkAddState" | "vkSetAction" | "vkRouteScreen" | "vkSheetScreen"
        | "vkAddEvent" | "vkListenScreen" => {
            let source = text_arg(0)?;
            let index = |i: usize| n(i).map(|v| usize::try_from(v as i64).unwrap_or(0));
            let same = |out: Option<String>, id: String| out.map(|o| (o, id));
            let done = match name {
                "vkSetArgument" => {
                    let id = text_arg(1)?;
                    same(
                        crate::decls::set_argument(&source, &id, &text_arg(2)?, &text_arg(3)?),
                        id,
                    )
                }
                "vkInsertChild" => {
                    let (id, at) = (text_arg(1)?, index(2)?);
                    let count = crate::decls::declarations(&source)
                        .iter()
                        .filter(|d| d.id.rsplit_once('.').map(|(p, _)| p) == Some(id.as_str()))
                        .count();
                    let child = format!("{id}.{}", at.min(count));
                    same(crate::decls::insert_child(&source, &id, at, &text_arg(3)?), child)
                }
                "vkRemove" => same(crate::decls::remove(&source, &text_arg(1)?), String::new()),
                "vkDuplicate" => crate::decls::duplicate(&source, &text_arg(1)?),
                "vkMove" => crate::decls::move_to(&source, &text_arg(1)?, &text_arg(2)?, index(3)?),
                "vkSetModifier" => {
                    let id = text_arg(1)?;
                    same(
                        crate::decls::set_modifier(&source, &id, &text_arg(2)?, &text_arg(3)?),
                        id,
                    )
                }
                "vkRemoveModifier" => {
                    let id = text_arg(1)?;
                    same(crate::decls::remove_modifier(&source, &id, &text_arg(2)?), id)
                }
                // `vkRouteScreen(code, view, screen, file, id)`: the entry view shows the screen `screen`
                // (written in `file`) when its name is pushed; `id` is where the declaration `id` went.
                "vkRouteScreen" => crate::decls::route_screen(
                    &source,
                    &text_arg(1)?,
                    &text_arg(2)?,
                    &text_arg(3)?,
                    &text_arg(4)?,
                ),
                // `vkSheetScreen(code, view, screen, file)`: `view` shows `screen` in a sheet; `id` is the
                // value to set to `true` to open it.
                "vkSheetScreen" => {
                    crate::decls::sheet_screen(&source, &text_arg(1)?, &text_arg(2)?, &text_arg(3)?)
                }
                // `vkListenScreen(code, screen, events)`: the entry view's page `screen` is listened to
                // for `go` and `back` (see `listen_screen`).
                "vkListenScreen" => {
                    let events: Vec<String> = match args.get(2) {
                        Some((_, Val::Array(a))) => a.iter().map(|v| v.to_string()).collect(),
                        _ => Vec::new(),
                    };
                    let events: Vec<&str> = events.iter().map(String::as_str).collect();
                    same(
                        crate::decls::listen_screen(&source, &text_arg(1)?, &events),
                        String::new(),
                    )
                }
                // `vkAddEvent(code, view, event)`: `view` declares `@Event event` (`close`, `go(String)`).
                "vkAddEvent" => same(
                    crate::decls::add_event(&source, &text_arg(1)?, &text_arg(2)?),
                    String::new(),
                ),
                "vkSetAction" => {
                    let id = text_arg(1)?;
                    let lines: Vec<String> = match args.get(2) {
                        Some((_, Val::Array(a))) => a
                            .iter()
                            .map(|v| match v {
                                Val::Str(t) => t.to_string(),
                                v => v.to_string(),
                            })
                            .collect(),
                        _ => return Err("`vkSetAction`: a list of lines is expected as argument 3".into()),
                    };
                    same(crate::decls::set_action(&source, &id, &lines), id)
                }
                _ => same(
                    crate::decls::add_state(&source, &text_arg(1)?, &text_arg(2)?, &text_arg(3)?),
                    String::new(),
                ),
            };
            let (ok, code, id) = match done {
                Some((code, id)) => (true, code, id),
                None => (false, source, String::new()),
            };
            Val::record([
                ("ok", Val::Bool(ok)),
                ("code", Val::from(code.as_str())),
                ("id", Val::from(id.as_str())),
            ])
        }
        // The screens: `for s in screens() { … s.frame.width … }`. The view is evaluated again when they change.
        "screens" => {
            let rect = |r: veka_ui::Rect| {
                Val::record([
                    ("x", Val::from(f64::from(r.x()))),
                    ("y", Val::from(f64::from(r.y()))),
                    ("width", Val::from(f64::from(r.width()))),
                    ("height", Val::from(f64::from(r.height()))),
                ])
            };
            Val::from(
                veka_ui::window::screens()
                    .into_iter()
                    .map(|s| {
                        Val::record([
                            ("id", Val::from(s.id.as_str())),
                            ("name", Val::from(s.name.as_str())),
                            ("frame", rect(s.frame)),
                            ("workArea", rect(s.work_area)),
                            ("scale", Val::from(f64::from(s.scale))),
                            ("primary", Val::Bool(s.primary)),
                        ])
                    })
                    .collect::<Vec<_>>(),
            )
        }
        "clipboardText" => Val::from(veka_ui::clipboard_text().unwrap_or_default()),
        "setClipboardText" => {
            veka_ui::set_clipboard_text(&text_arg(0)?);
            Val::Unit
        }
        // `openURL("https://veka.dev")`: a step of an action that opens a web address, as `openURL` of
        // SwiftUI. The app opens it in the system's browser, a host with its own function, a test keeps it.
        "openURL" => {
            let url = match args {
                [(None, Val::Str(s))] => s.to_string(),
                _ => return Err("`openURL(\"https://…\")`: an address is expected".into()),
            };
            Val::Bool(open_url_checked(&url)?)
        }
        // Tips (TipKit): `donateTipEvent("opened")`, `invalidateTip("fav")`, `resetTips()`,
        // `setTipFrequency(.daily)`.
        "donateTipEvent" => {
            veka_ui::views::Tips::donate(&text_arg(0)?);
            Val::Unit
        }
        "invalidateTip" => {
            veka_ui::views::Tips::invalidate(
                &text_arg(0)?,
                veka_ui::views::TipInvalidationReason::ActionPerformed,
            );
            Val::Unit
        }
        "resetTips" => {
            veka_ui::views::Tips::reset_datastore();
            Val::Unit
        }
        "showAllTipsForTesting" => {
            veka_ui::views::Tips::show_all_tips_for_testing();
            Val::Unit
        }
        "setTipFrequency" => {
            let name = match args {
                [(None, Val::Sym(s))] => s.name.clone(),
                [(None, Val::Str(s))] => s.to_string(),
                _ => String::new(),
            };
            let frequency = veka_ui::views::TipFrequency::from_name(name.trim_start_matches('.'))
                .ok_or("`setTipFrequency(.daily)`: .immediate, .hourly, .daily, .weekly or .monthly")?;
            veka_ui::views::Tips::set_frequency(frequency);
            Val::Unit
        }
        // `postNotification(title: "Done", body: "photos.zip is ready", subtitle: "Export", id: "export")`:
        // a notification of the system (written to the log when run by `cargo run`).
        "postNotification" => {
            let get = |l: &str| {
                args.iter()
                    .find(|(k, _)| k.as_deref() == Some(l))
                    .map(|(_, v)| match v {
                        Val::Str(s) => s.to_string(),
                        v => v.to_string(),
                    })
            };
            let Some(title) = get("title") else {
                return Err("`postNotification(title: \"…\", body: \"…\")`: a title is expected".into());
            };
            let mut n = veka_ui::Notification::new(title, get("body").unwrap_or_default())
                .subtitle(get("subtitle").unwrap_or_default());
            if let Some(id) = get("id") {
                n = n.id(id);
            }
            veka_ui::Notifications::post(n);
            Val::Unit
        }
        // `requestNotificationAuthorization()`: asks the user once whether the app may post notifications.
        "requestNotificationAuthorization" => {
            veka_ui::Notifications::request_authorization(|_| {});
            Val::Unit
        }
        // `setClipboard(text: "Lampe", kind: "krampus/actor", data: "{…}")`.
        "setClipboard" => {
            let get = |l: &str| {
                args.iter()
                    .find(|(k, _)| k.as_deref() == Some(l))
                    .map(|(_, v)| match v {
                        Val::Str(s) => s.to_string(),
                        v => v.to_string(),
                    })
            };
            let mut c = veka_ui::ClipboardContent {
                text: get("text"),
                data: Vec::new(),
            };
            if let (Some(k), Some(d)) = (get("kind"), get("data")) {
                c = c.with_data(k, d.into_bytes());
            }
            veka_ui::write_clipboard(c);
            Val::Unit
        }
        "clipboardData" => Val::from(
            veka_ui::clipboard_data(&text_arg(0)?)
                .map(|d| String::from_utf8_lossy(&d).into_owned())
                .unwrap_or_default(),
        ),
        "clipboardHas" => Val::Bool(veka_ui::clipboard_has(&text_arg(0)?)),
        // `registerFont("Inter.ttf")`: the family it adds (for `.font(custom:)`), "" when it fails.
        "registerFont" => Val::from(
            veka_ui::register_font_file(text_arg(0)?)
                .ok()
                .and_then(|f| f.into_iter().next())
                .unwrap_or_default(),
        ),
        // `mergeFont("Noto Emoji")`: its glyphs fill the gaps of every font.
        "mergeFont" => {
            veka_ui::merge_font(&text_arg(0)?);
            Val::Unit
        }
        // `openContextMenu()`: the context menu under the pointer opens, as with a right click;
        // `openContextMenu(x, y)` at a point of the window.
        "openContextMenu" => {
            let at = match (args.first(), args.get(1)) {
                (Some((_, x)), Some((_, y))) => match (x.as_f64(), y.as_f64()) {
                    (Some(x), Some(y)) => Some(veka_foundation::Point::new(x as f32, y as f32)),
                    _ => None,
                },
                _ => None,
            };
            veka_ui::views::open_context_menu(at);
            Val::Unit
        }
        // `cancelDrag()`: the drag in progress stops, as with Escape.
        "cancelDrag" => {
            veka_ui::views::cancel_drag();
            Val::Unit
        }
        "rgb" => Val::Color(veka_foundation::Color::rgb(f(n(0)?), f(n(1)?), f(n(2)?))),
        "rgba" => Val::Color(veka_foundation::Color::rgba(
            f(n(0)?),
            f(n(1)?),
            f(n(2)?),
            f(n(3)?),
        )),
        "token" => match args.first() {
            Some((_, Val::Str(s))) => Val::Paint(Paint::from(Token::named(s))),
            _ => return Err("`token(\"Name\")`: the name of a token is expected".into()),
        },
        "min" | "max" => {
            let (a, b) = (args.first().map(|x| &x.1), args.get(1).map(|x| &x.1));
            match (a, b) {
                (Some(Val::Int(a)), Some(Val::Int(b))) => {
                    Val::Int(if name == "min" { *a.min(b) } else { *a.max(b) })
                }
                _ => {
                    let (a, b) = (n(0)?, n(1)?);
                    Val::Float(if name == "min" { a.min(b) } else { a.max(b) })
                }
            }
        }
        "abs" => match args.first().map(|x| &x.1) {
            Some(Val::Int(i)) => Val::Int(i.abs()),
            _ => Val::Float(n(0)?.abs()),
        },
        // `String(localized: "Padding")`: the text in the language of the view, from the string catalogs, as
        // SwiftUI's; a text worked out by the code (`Text(row.title)`) is not translated otherwise.
        "String" if args.first().is_some_and(|x| x.0.as_deref() == Some("localized")) => {
            let text = args[0].1.to_string();
            Val::Str(Rc::from(veka_ui::translation(&text).unwrap_or(text)))
        }
        "String" => Val::Str(Rc::from(
            args.first().map(|x| x.1.to_string()).unwrap_or_default(),
        )),
        // A text that is not a number gives `nil`, as in Swift.
        "Int" if matches!(args.first(), Some((_, Val::Str(_)))) => {
            args[0].1.to_string().trim().parse().map_or(Val::Unit, Val::Int)
        }
        "Float" if matches!(args.first(), Some((_, Val::Str(_)))) => {
            args[0].1.to_string().trim().parse().map_or(Val::Unit, Val::Float)
        }
        "Int" => Val::Int(n(0)? as i64),
        "Float" => Val::Float(n(0)?),
        _ => return Err(format!("unknown function `{name}`")),
    })
}

pub(crate) fn binary(op: BinaryOp, l: &Val, r: &Val) -> Result<Val, String> {
    use BinaryOp::*;
    let bad = || format!("`{}` between {} and {}", op.text(), l.type_name(), r.type_name());
    Ok(match (op, l, r) {
        (Coalesce, Val::Unit, b) => b.clone(),
        (Coalesce, a, _) => a.clone(),
        (Eq, a, b) => Val::Bool(a == b),
        (Ne, a, b) => Val::Bool(a != b),
        (Add, Val::Str(a), b) => Val::Str(Rc::from(format!("{a}{b}"))),
        (Add, a, Val::Str(b)) => Val::Str(Rc::from(format!("{a}{b}"))),
        (Add, Val::Array(a), Val::Array(b)) => {
            Val::Array(Rc::new(a.iter().chain(b.iter()).cloned().collect()))
        }
        (Lt | Le | Gt | Ge, Val::Str(a), Val::Str(b)) => Val::Bool(match op {
            Lt => a < b,
            Le => a <= b,
            Gt => a > b,
            _ => a >= b,
        }),
        (_, Val::Int(a), Val::Int(b)) => match op {
            Add => Val::Int(a.wrapping_add(*b)),
            Sub => Val::Int(a.wrapping_sub(*b)),
            Mul => Val::Int(a.wrapping_mul(*b)),
            Div if *b == 0 => return Err("division by zero".into()),
            Div => Val::Int(a / b),
            Rem if *b == 0 => return Err("division by zero".into()),
            Rem => Val::Int(a.rem_euclid(*b)),
            Lt => Val::Bool(a < b),
            Le => Val::Bool(a <= b),
            Gt => Val::Bool(a > b),
            Ge => Val::Bool(a >= b),
            _ => return Err(bad()),
        },
        (_, a, b) => {
            let (Some(a), Some(b)) = (a.as_f64(), b.as_f64()) else {
                return Err(bad());
            };
            match op {
                Add => Val::Float(a + b),
                Sub => Val::Float(a - b),
                Mul => Val::Float(a * b),
                Div => Val::Float(a / b),
                Rem => Val::Float(a.rem_euclid(b)),
                Lt => Val::Bool(a < b),
                Le => Val::Bool(a <= b),
                Gt => Val::Bool(a > b),
                Ge => Val::Bool(a >= b),
                _ => return Err(bad()),
            }
        }
    })
}

/// Builds the themes of the file (in order: a parent before its children).
pub(crate) fn themes(module: &Module, schema: &Rc<Schema>) -> (HashMap<String, Arc<Theme>>, Vec<Diagnostic>) {
    let mut out: HashMap<String, Arc<Theme>> = HashMap::new();
    let mut errors = Vec::new();
    let decls: Vec<&ThemeDecl> = module.themes().collect();
    let mut left: Vec<&ThemeDecl> = decls.clone();
    while !left.is_empty() {
        let before = left.len();
        left.retain(|t| {
            let parent = match &t.parent {
                Some(p) => match out.get(p) {
                    Some(p) => Some(p.clone()),
                    None if decls.iter().any(|d| &d.name == p) => return true,
                    None => {
                        errors.push(err(t.span, format!("unknown parent theme `{p}`")));
                        None
                    }
                },
                None => None,
            };
            let cx = Cx::root(
                Rc::new(Shared {
                    module: Rc::new(Module::default()),
                    schema: schema.clone(),
                    themes: out.clone(),
                    loader: None,
                    sources: RefCell::default(),
                    own_views: Default::default(),
                    marks: Default::default(),
                }),
                Rc::new(Host::default()),
                Rc::new(|_, _| veka_ui::views::Text("")),
            );
            let mut theme = Theme::new(t.name.clone());
            if let Some(p) = parent {
                theme = theme.parent(p);
            }
            for e in &t.entries {
                let light = match cx.eval(&e.light) {
                    Ok(v) => v,
                    Err(d) => {
                        errors.push(d);
                        continue;
                    }
                };
                if let (Some(v), None) = (light.as_f64(), &e.dark) {
                    theme = theme.metric(e.token.clone(), v as f32);
                    continue;
                }
                let paint = |v: &Val, at: Span| to_paint(v).map_err(|m| err(at, m));
                let dark = match &e.dark {
                    Some(d) => cx.eval(d).and_then(|v| paint(&v, d.span)),
                    None => paint(&light, e.light.span),
                };
                match (paint(&light, e.light.span), dark) {
                    (Ok(l), Ok(d)) => theme = theme.color(Token::named(&e.token), l, d),
                    (Err(x), _) | (_, Err(x)) => errors.push(x),
                }
            }
            out.insert(t.name.clone(), Arc::new(theme));
            false
        });
        if left.len() == before {
            for t in &left {
                errors.push(err(
                    t.span,
                    format!("theme `{}`: its parents form a loop", t.name),
                ));
            }
            break;
        }
    }
    (out, errors)
}

/// Whether the number of views of a body can change while some of them stay. Such a body is always
/// stacked: a view alone in it would otherwise move when another one appears, and lose its state.
/// `lazy`: a `ForEach` of the body itself is one view, its rows being built later.
pub(crate) fn several(stmts: &[Stmt], lazy: bool) -> bool {
    let mut views = stmts.iter().filter(|s| !matches!(s, Stmt::Let { .. }));
    let first = views.next();
    if views.next().is_some() {
        return true;
    }
    match first {
        Some(Stmt::If { then, els, .. }) => {
            several(then, false) || els.as_deref().is_some_and(|els| several(els, false))
        }
        Some(Stmt::Switch { cases, default, .. }) => {
            cases.iter().any(|c| several(&c.body, false))
                || default.as_deref().is_some_and(|d| several(d, false))
        }
        Some(Stmt::Expr(e)) => match &e.kind {
            _ if slot_name(e).is_some() => true,
            ExprKind::Call { callee, trailing, .. } => match &callee.kind {
                ExprKind::Ident(n) if n == "ForEach" => !lazy,
                ExprKind::Ident(n) if n == "ScrollViewReader" => {
                    trailing.as_ref().is_some_and(|c| several(&c.body, false))
                }
                _ => false,
            },
            _ => false,
        },
        _ => false,
    }
}

/// `Slot(name)` in a body.
fn slot_name(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Call {
            callee,
            args,
            trailing: None,
        } if matches!(&callee.kind, ExprKind::Ident(n) if n == "Slot") => slot_name_args(args),
        _ => None,
    }
}

fn slot_name_args(args: &[Arg]) -> Option<&str> {
    match args {
        [Arg { label: None, value }] => match &value.kind {
            ExprKind::Ident(n) => Some(n),
            _ => None,
        },
        _ => None,
    }
}

fn a_span(args: &[Arg]) -> Span {
    args.first().map_or(Span::START, |a| a.value.span)
}

fn c_span(c: &Closure, fallback: Span) -> Span {
    match c.body.first() {
        Some(Stmt::Expr(e)) => e.span,
        _ => fallback,
    }
}

/// Builds the `Timeline` of a declaration; `args` (of `@Timeline var p = Name(…)`) replaces its settings.
/// Returns `autoplay` too.
pub(crate) fn build_timeline(cx: &Cx, decl: &TimelineDecl, args: &[Arg]) -> R<(veka_anima::Timeline, bool)> {
    use veka_anima::{Curve, Keyframe, Timeline};
    let mut tl = Timeline::new();
    let mut autoplay = false;
    for a in decl.args.iter().chain(args) {
        let v = cx.eval(&a.value)?;
        let num = || {
            v.as_f64()
                .map(|x| x as f32)
                .ok_or_else(|| err(a.value.span, "a number is expected"))
        };
        match a.label.as_deref() {
            Some("loop") | Some("looping") => {
                tl = tl.looping(
                    v.as_bool()
                        .ok_or_else(|| err(a.value.span, "`true` or `false` is expected"))?,
                )
            }
            Some("length") => tl = tl.length(num()?),
            Some("speed") => tl = tl.speed(num()?),
            Some("autoplay") => {
                autoplay = v
                    .as_bool()
                    .ok_or_else(|| err(a.value.span, "`true` or `false` is expected"))?
            }
            other => {
                return Err(err(
                    a.value.span,
                    format!(
                        "timeline: unknown setting `{}` (loop, length, speed, autoplay)",
                        other.unwrap_or("?")
                    ),
                ));
            }
        }
    }
    for tr in &decl.tracks {
        let mut keys = Vec::new();
        for k in &tr.keys {
            let t = cx
                .eval(&k.time)?
                .as_f64()
                .ok_or_else(|| err(k.time.span, "a time is expected"))?;
            let v = cx
                .eval(&k.value)?
                .as_f64()
                .ok_or_else(|| err(k.value.span, "a value is expected"))?;
            let mut key = Keyframe::new(t as f32, v as f32);
            if let Some(c) = &k.curve {
                key = key.curve(match c.as_str() {
                    "linear" => Curve::Linear,
                    "easeIn" => Curve::EaseIn,
                    "easeOut" => Curve::EaseOut,
                    "easeInOut" => Curve::EaseInOut,
                    "circEaseIn" => Curve::CircEaseIn,
                    "circEaseOut" => Curve::CircEaseOut,
                    _ => Curve::CircEaseInOut,
                });
            }
            keys.push(key);
        }
        tl = tl.track(tr.name.clone(), keys);
    }
    for (t, name) in &decl.events {
        let t = cx
            .eval(t)?
            .as_f64()
            .ok_or_else(|| err(t.span, "a time is expected"))?;
        tl = tl.event(t as f32, name.clone());
    }
    Ok((tl, autoplay))
}

/// Checks (and converts) the initial value of a state against its written type.
pub(crate) fn check_type(ty: &Option<TypeName>, v: Val, span: Span) -> Result<Val, Diagnostic> {
    let Some(ty) = ty else { return Ok(v) };
    fn ok(ty: &TypeName, v: &Val) -> bool {
        match (ty, v) {
            (TypeName::Array(t), Val::Array(items)) => items.iter().all(|i| ok(t, i)),
            (TypeName::Array(_), _) => false,
            (TypeName::Dict(tk, tv), Val::Dict(d)) => d.iter().all(|(k, v)| ok(tk, &k.to_val()) && ok(tv, v)),
            (TypeName::Dict(..), _) => false,
            (TypeName::Optional(t), v) => matches!(v, Val::Unit) || ok(t, v),
            (TypeName::Named(n), Val::Object(o)) => o.class() == n,
            (TypeName::Named(n), v) => match n.as_str() {
                "Int" => matches!(v, Val::Int(_)),
                "Float" | "Double" => matches!(v, Val::Float(_) | Val::Int(_)),
                "Bool" => matches!(v, Val::Bool(_)),
                "String" => matches!(v, Val::Str(_)),
                // `.blue` and `.Accent` too: a token stays one, so it follows the theme.
                "Color" => matches!(v, Val::Color(_) | Val::Sym(_)) && crate::value::to_ink(v).is_ok(),
                _ => true,
            },
        }
    }
    fn conv(ty: &TypeName, v: Val) -> Val {
        match (ty, v) {
            (TypeName::Named(n), Val::Int(i)) if n == "Float" || n == "Double" => Val::Float(i as f64),
            (TypeName::Named(n), v @ Val::Sym(_)) if n == "Color" => match crate::value::to_ink(&v) {
                Ok(veka_ui::Ink::Color(c)) => Val::Color(c),
                _ => v,
            },
            (TypeName::Array(t), Val::Array(items)) => {
                Val::Array(Rc::new(items.iter().cloned().map(|i| conv(t, i)).collect()))
            }
            (TypeName::Dict(_, t), Val::Dict(d)) => Val::Dict(Rc::new(
                d.iter().map(|(k, v)| (k.clone(), conv(t, v.clone()))).collect(),
            )),
            (TypeName::Optional(t), v) => conv(t, v),
            (_, v) => v,
        }
    }
    if !ok(ty, &v) {
        return Err(err(
            span,
            format!(
                "value of type `{}`, `{}` is expected",
                v.type_name(),
                crate::printer::type_text(ty)
            ),
        ));
    }
    Ok(conv(ty, v))
}

/// The analysis at loading: unknown views and entries, misnamed parameters.
pub(crate) fn check(module: &Module, schema: &Schema) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for v in module.views() {
        if !seen.insert(v.name.as_str()) {
            out.push(err(v.span, format!("view `{}` is declared twice", v.name)));
        }
        let mut states = std::collections::HashSet::new();
        for s in &v.states {
            if !states.insert(s.name.as_str()) {
                out.push(err(s.span, format!("state `{}` is declared twice", s.name)));
            }
        }
        check_funcs(&v.funcs, &v.states, module, &mut out);
        for s in &v.body {
            check_stmt(s, module, schema, &mut out);
        }
    }
    for c in module.classes() {
        check_funcs(&c.funcs, &c.fields, module, &mut out);
    }
    out.extend(crate::typecheck::check(module, schema));
    out
}

/// The functions of a view or of a class: their names are their own.
fn check_funcs(funcs: &[FuncDecl], vars: &[StateDecl], module: &Module, out: &mut Vec<Diagnostic>) {
    for (i, f) in funcs.iter().enumerate() {
        if funcs[..i].iter().any(|g| g.name == f.name) || vars.iter().any(|s| s.name == f.name) {
            out.push(err(f.span, format!("`{}` is declared twice", f.name)));
        } else if module.func(&f.name).is_some() {
            out.push(err(
                f.span,
                format!(
                    "`{}` is already a function of the file: give it another name",
                    f.name
                ),
            ));
        }
    }
}

fn check_stmt(s: &Stmt, module: &Module, schema: &Schema, out: &mut Vec<Diagnostic>) {
    match s {
        Stmt::Expr(e) => check_view_expr(e, module, schema, out),
        Stmt::If { then, els, .. } => {
            for s in then.iter().chain(els.iter().flatten()) {
                check_stmt(s, module, schema, out);
            }
        }
        Stmt::Switch { cases, default, .. } => {
            for s in cases.iter().flat_map(|c| &c.body).chain(default.iter().flatten()) {
                check_stmt(s, module, schema, out);
            }
        }
        Stmt::Let { .. } => {}
        Stmt::For { span, .. } => out.push(err(*span, FOR_IN_VIEW)),
        Stmt::Var { span, .. } => out.push(err(
            *span,
            "`var` only goes in an action or a function (`let`, or `@State var` for a state)",
        )),
        Stmt::While { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::Return { span, .. } => out.push(err(
            *span,
            "loops and `return` only go in an action or a function",
        )),
        Stmt::Assign { span, .. } => out.push(err(*span, "an assignment only goes in an action")),
        Stmt::Emit { span, .. } => out.push(err(*span, "`emit` only goes in an action")),
    }
}

/// An expression in the place of a view: `Name(…)`, `view.modifier(…)`.
fn check_view_expr(e: &Expr, module: &Module, schema: &Schema, out: &mut Vec<Diagnostic>) {
    let labels = |name: &str, args: &[Arg], out: &mut Vec<Diagnostic>| {
        let Some(entry) = schema.get(name) else { return };
        for a in args {
            if let Some(l) = &a.label
                && !entry.params.iter().any(|p| p.name == l)
            {
                let names = entry.params.iter().map(|p| p.name);
                out.push(err(
                    a.value.span,
                    format!("`{name}` has no parameter `{l}`{}", suggest(l, names)),
                ));
            }
        }
    };
    let known = |name: &str| {
        name == "Slot"
            || name == "Canvas"
            || name == "GeometryReader"
            || name == "VkPreview"
            || name == "PluginView"
            || name == "OutlineGroup"
            || name == "Table"
            || name == "Image"
            || module.view(name).is_some()
            || schema.get(name).is_some()
    };
    let unknown = |name: &str, span: Span, out: &mut Vec<Diagnostic>| {
        let views = module.views().map(|v| v.name.as_str());
        let prims = schema
            .entries()
            .filter(|e| e.kind == EntryKind::Primitive)
            .map(|e| e.name);
        out.push(err(
            span,
            format!("unknown view `{name}`{}", suggest(name, prims.chain(views))),
        ));
    };
    match &e.kind {
        ExprKind::Ident(n) if n.starts_with(char::is_uppercase) && !known(n) => unknown(n, e.span, out),
        ExprKind::Call {
            callee,
            args,
            trailing,
        } => match &callee.kind {
            // Its closure draws: no views in it.
            ExprKind::Ident(n) if n == "Canvas" && module.view(n).is_none() => {}
            ExprKind::Ident(n)
                if n == "ForEach"
                    || n == "withAnimation"
                    || n == "withUndo"
                    || n == "ScrollViewReader"
                    || n == "GeometryReader"
                    || n == "AsyncImage"
                    || n == "OutlineGroup" =>
            {
                if let Some(c) = trailing {
                    for s in c.body.iter() {
                        check_stmt(s, module, schema, out);
                    }
                }
            }
            // Its closure lists columns, whose own closures are cells.
            ExprKind::Ident(n) if n == "Table" && module.view(n).is_none() => {
                for s in trailing.iter().flat_map(|c| c.body.iter()) {
                    let mut col = match s {
                        Stmt::Expr(e) => e,
                        _ => continue,
                    };
                    while let ExprKind::Call { callee, trailing, .. } = &col.kind {
                        match &callee.kind {
                            ExprKind::Member { recv, .. } => col = recv,
                            _ => {
                                for s in trailing.iter().flat_map(|c| c.body.iter()) {
                                    check_stmt(s, module, schema, out);
                                }
                                break;
                            }
                        }
                    }
                }
            }
            ExprKind::Ident(n) => {
                if !known(n) {
                    unknown(n, callee.span, out);
                    return;
                }
                labels(n, args, out);
                if let (Some(c), Some(_)) = (trailing, module.view(n)) {
                    for s in c.body.iter() {
                        check_stmt(s, module, schema, out);
                    }
                }
                for s in trailing
                    .iter()
                    .flat_map(|c| c.label.iter().flat_map(|l| l.iter()))
                {
                    check_stmt(s, module, schema, out);
                }
                if let Some(c) = trailing
                    && schema.get(n).is_some_and(|e| e.children != Children::None)
                    && !schema
                        .get(n)
                        .is_some_and(|e| e.params.iter().any(|p| p.ty == ValueType::Action))
                {
                    for s in c.body.iter() {
                        check_stmt(s, module, schema, out);
                    }
                }
            }
            // `prefix.Name(…) { … }`: a view of a plugin; its block holds views.
            ExprKind::Member { recv, name } if is_plugin_view_name(recv, name) => {
                for s in trailing.iter().flat_map(|c| c.body.iter()) {
                    check_stmt(s, module, schema, out);
                }
            }
            ExprKind::Member { recv, name } => {
                check_view_expr(recv, module, schema, out);
                if matches!(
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
                        | "navigationDestination"
                        | "phaseAnimator"
                        | "accessibilityAdjustableAction"
                ) || crate::gestures::MODIFIERS.contains(&name.as_str())
                    || DATA_MODIFIERS.contains(&name.as_str())
                    || crate::gestures::DRAG_MODIFIERS.contains(&name.as_str())
                {
                    return;
                }
                match schema.get(name) {
                    Some(entry) if entry.kind == EntryKind::Modifier => labels(name, args, out),
                    _ => {
                        let mods = schema
                            .entries()
                            .filter(|e| e.kind == EntryKind::Modifier)
                            .map(|e| e.name);
                        out.push(err(
                            callee.span,
                            format!("unknown modifier `.{name}`{}", suggest(name, mods)),
                        ));
                    }
                }
            }
            _ => {}
        },
        ExprKind::Member { recv, name } if is_plugin_view_name(recv, name) => {}
        ExprKind::Member { recv, name } if crate::printer::is_view_like(recv) => {
            check_view_expr(recv, module, schema, out);
            if schema.get(name).is_none_or(|e| e.kind != EntryKind::Modifier) && name != "id" && name != "tag"
            {
                let mods = schema
                    .entries()
                    .filter(|e| e.kind == EntryKind::Modifier)
                    .map(|e| e.name);
                out.push(err(
                    e.span,
                    format!("unknown modifier `.{name}`{}", suggest(name, mods)),
                ));
            }
        }
        ExprKind::Ternary { then, els, .. } => {
            check_view_expr(then, module, schema, out);
            check_view_expr(els, module, schema, out);
        }
        _ => {}
    }
}

/// A number of at most three decimals, as people write it.
fn short(x: f32) -> String {
    let t = format!("{x:.3}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-0" {
        "0".into()
    } else {
        t.into()
    }
}

/// The code of a color: `rgb(0.2, 0.5, 1)`, or `rgba(…)` when it is see-through.
fn color_code(c: veka_foundation::Color) -> String {
    let n = |x: f32| short(x.clamp(0.0, 1.0));
    if c.a < 0.999 {
        format!("rgba({}, {}, {}, {})", n(c.r), n(c.g), n(c.b), n(c.a))
    } else {
        format!("rgb({}, {}, {})", n(c.r), n(c.g), n(c.b))
    }
}

/// A number written in the code (`-2.5`).
fn literal_number(e: &Expr) -> Option<f32> {
    match &e.kind {
        ExprKind::Int(i) => Some(*i as f32),
        ExprKind::Float(x) => Some(*x as f32),
        ExprKind::Unary { expr, .. } => match expr.kind {
            ExprKind::Int(_) | ExprKind::Float(_) => literal_number(expr).map(|x| -x),
            _ => None,
        },
        _ => None,
    }
}

/// The color an expression writes with numbers only (`rgb(…)`, `rgba(…)`, `#2A7FFF`).
fn color_literal(e: &Expr) -> Option<veka_foundation::Color> {
    match &e.kind {
        ExprKind::Color(c) => Some(*c),
        ExprKind::Call {
            callee,
            args,
            trailing: None,
        } => {
            let values: Option<Vec<f32>> = args
                .iter()
                .map(|a| {
                    if a.label.is_none() {
                        literal_number(&a.value)
                    } else {
                        None
                    }
                })
                .collect();
            match (&callee.kind, values.as_deref()) {
                (ExprKind::Ident(f), Some(&[r, g, b])) if f == "rgb" => {
                    Some(veka_foundation::Color::rgb(r, g, b))
                }
                (ExprKind::Ident(f), Some(&[r, g, b, a])) if f == "rgba" => {
                    Some(veka_foundation::Color::rgba(r, g, b, a))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn written_color(code: &str) -> Option<veka_foundation::Color> {
    color_literal(&crate::parser::parse_expr(code.trim()).ok()?)
}

/// The two colors and the angle (degrees, 0 upward) of `LinearGradient(colors: [a, b], from: …, to: …)`.
fn written_gradient(code: &str) -> Option<(veka_foundation::Color, veka_foundation::Color, f32)> {
    let ExprKind::Call {
        callee,
        args,
        trailing: None,
    } = crate::parser::parse_expr(code.trim()).ok()?.kind
    else {
        return None;
    };
    if !matches!(&callee.kind, ExprKind::Ident(f) if f == "LinearGradient") {
        return None;
    }
    let named = |label: &str| {
        args.iter()
            .find(|a| a.label.as_deref() == Some(label))
            .map(|a| &a.value)
    };
    let list = named("colors").or_else(|| args.first().filter(|a| a.label.is_none()).map(|a| &a.value))?;
    let ExprKind::Array(colors) = &list.kind else {
        return None;
    };
    let [a, b] = colors.as_slice() else { return None };
    let point = |label: &str, or: [f32; 2]| match named(label).map(|e| &e.kind) {
        None => Some(or),
        Some(ExprKind::Array(p)) => match p.as_slice() {
            [x, y] => Some([literal_number(x)?, literal_number(y)?]),
            _ => None,
        },
        Some(ExprKind::Symbol(s)) => {
            let p = crate::value::unit_point(s)?;
            Some([p.x, p.y])
        }
        _ => None,
    };
    let (from, to) = (point("from", [0.5, 0.0])?, point("to", [0.5, 1.0])?);
    let angle = (to[0] - from[0]).atan2(from[1] - to[1]).to_degrees();
    Some((
        color_literal(a)?,
        color_literal(b)?,
        angle.rem_euclid(360.0).round(),
    ))
}

/// The number a written value stands for in its family of tokens ("spacing", "radius", "font", "weight").
fn written_number(code: &str, family: &str) -> Option<f32> {
    let e = crate::parser::parse_expr(code.trim()).ok()?;
    if let Some(x) = literal_number(&e) {
        return Some(x);
    }
    let ExprKind::Symbol(name) = &e.kind else {
        return None;
    };
    let is = |key: &str| key.rsplit('.').next() == Some(name.as_str());
    match family {
        "spacing" => veka_ui::Spacing::ALL
            .iter()
            .find(|t| is(t.key()))
            .map(|t| t.fallback()),
        "radius" => veka_ui::Radius::ALL
            .iter()
            .find(|t| is(t.key()))
            .map(|t| t.fallback()),
        "font" => veka_ui::Font::from_name(name).map(|f| f.size()),
        "weight" => Some(match name.as_str() {
            "thin" => 100.0,
            "ultraLight" => 200.0,
            "light" => 300.0,
            "regular" => 400.0,
            "medium" => 500.0,
            "semibold" => 600.0,
            "bold" => 700.0,
            "heavy" => 800.0,
            "black" => 900.0,
            _ => return None,
        }),
        _ => None,
    }
}

/// The order of two values of a `Table` column: numbers by value, the rest by their text.
fn compare_vals(a: &Val, b: &Val) -> std::cmp::Ordering {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) if !matches!(a, Val::Bool(_)) => x.total_cmp(&y),
        _ => a.to_string().cmp(&b.to_string()),
    }
}

/// A string literal without interpolation.
fn is_plain_string(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Str(parts) if parts.iter().all(|p| matches!(p, StrPart::Text(_))))
}

/// A place `{ line, column }` (from 1) of a previewed source, or `None`.
fn source_pos(v: &Val) -> Option<veka_ui::views::SourcePos> {
    let n = |k: &str| match v.get(k) {
        Some(Val::Int(i)) if i > 0 => u32::try_from(i).ok(),
        _ => None,
    };
    Some(veka_ui::views::SourcePos {
        line: n("line")?,
        col: n("column")?,
    })
}

/// A declaration of a `.vk` text for the language: `{ name, id, start, end, line, column }` (bytes, and the
/// place from 1; an empty name for none).
fn declaration_val(d: &crate::decls::Declaration) -> Val {
    let n = |v: usize| Val::Int(v as i64);
    Val::record([
        ("name", Val::from(d.name.as_str())),
        ("id", Val::from(d.id.as_str())),
        // Its parent's id (`""` at the root) and its place among its siblings.
        ("parent", Val::from(d.id.rsplit_once('.').map_or("", |(p, _)| p))),
        (
            "index",
            n(d.id.rsplit('.').next().and_then(|i| i.parse().ok()).unwrap_or(0)),
        ),
        ("view", Val::from(d.view.as_str())),
        ("start", n(d.range.start)),
        ("end", n(d.range.end)),
        ("line", Val::Int(i64::from(d.line))),
        ("column", Val::Int(i64::from(d.column))),
    ])
}

/// `content.opacity(0.5)`, `.scaleEffect(0.8)`, `.scaleEffect(x: 1, y: 0.5)`, `.rotationEffect(.degrees(10))`,
/// `.offset(x: 0, y: 20)` in `.scrollTransition` and `.visualEffect`.
fn effect_method(
    e: veka_ui::views::VisualEffect,
    name: &str,
    args: &[(Option<String>, Val)],
) -> Result<Val, String> {
    let num = |v: &Val| -> Option<f32> {
        match v {
            Val::Int(i) => Some(*i as f32),
            Val::Float(f) => Some(*f as f32),
            // `.degrees(10)`, `.radians(0.2)`.
            Val::Sym(s) => {
                let first = s.args.as_ref()?.first()?;
                let n = match &first.1 {
                    Val::Int(i) => *i as f32,
                    Val::Float(f) => *f as f32,
                    _ => return None,
                };
                Some(if s.name == "radians" { n.to_degrees() } else { n })
            }
            _ => None,
        }
    };
    let labelled = |l: &str| {
        args.iter()
            .find(|(k, _)| k.as_deref() == Some(l))
            .and_then(|(_, v)| num(v))
    };
    let first = || args.iter().find(|(k, _)| k.is_none()).and_then(|(_, v)| num(v));
    Ok(Val::Effect(match name {
        "opacity" => e.opacity(first().ok_or("`.opacity(…)`: a number is expected")?),
        "scaleEffect" => match first() {
            Some(s) => e.scale_effect(s),
            None => e.scale_effect_xy(labelled("x").unwrap_or(1.0), labelled("y").unwrap_or(1.0)),
        },
        "rotationEffect" => {
            e.rotation_effect(first().ok_or("`.rotationEffect(.degrees(…))`: an angle is expected")?)
        }
        "offset" => e.offset(labelled("x").unwrap_or(0.0), labelled("y").unwrap_or(0.0)),
        _ => {
            return Err(format!(
                "unknown `.{name}` on an effect (opacity, scaleEffect, rotationEffect, offset)"
            ));
        }
    }))
}

/// A frame for `.vk`: `x`, `y`, `width`, `height`, `minX` … `maxY`.
fn frame_val(r: veka_ui::Rect) -> Val {
    Val::record([
        ("x", Val::Float(r.x() as f64)),
        ("y", Val::Float(r.y() as f64)),
        ("width", Val::Float(r.width() as f64)),
        ("height", Val::Float(r.height() as f64)),
        ("minX", Val::Float(r.x() as f64)),
        ("minY", Val::Float(r.y() as f64)),
        ("midX", Val::Float(r.center().x as f64)),
        ("midY", Val::Float(r.center().y as f64)),
        ("maxX", Val::Float(r.max_x() as f64)),
        ("maxY", Val::Float(r.max_y() as f64)),
    ])
}

/// A `GeometryProxy` for `.vk`: `size`, `frame` (in the window), `scrollView` (in its scroll view) and
/// `named.<space>`.
fn proxy_val(p: &veka_ui::views::GeometryProxy) -> Val {
    use veka_ui::views::CoordinateSpace;
    let named = Val::record(
        p.space_names()
            .into_iter()
            .map(|n| {
                let r = p.frame(CoordinateSpace::named(n.clone()));
                (n, frame_val(r))
            })
            .collect::<Vec<_>>(),
    );
    let size = p.size();
    Val::record([
        (
            "size",
            Val::record([
                ("width", Val::Float(size.width as f64)),
                ("height", Val::Float(size.height as f64)),
            ]),
        ),
        ("frame", frame_val(p.frame(CoordinateSpace::Global))),
        ("scrollView", frame_val(p.frame(CoordinateSpace::ScrollView))),
        ("named", named),
    ])
}

#[cfg(test)]
mod path_tests {
    use super::*;

    fn run(name: &str, args: &[&str]) -> String {
        let args: Vec<_> = args.iter().map(|a| (None, Val::from(*a))).collect();
        builtin(name, &args).unwrap().to_string()
    }

    #[test]
    fn paths() {
        assert_eq!(run("joinPath", &["a", "b", "c.vk"]), "a/b/c.vk");
        assert_eq!(run("joinPath", &["a/", "/b"]), "/b");
        assert_eq!(run("joinPath", &["", "x"]), "x");
        assert_eq!(run("fileName", &["C:\\Projets\\App\\App.veka"]), "App.veka");
        assert_eq!(run("parentPath", &["a/b/c.vk"]), "a/b");
        assert_eq!(run("parentPath", &["c.vk"]), "");
        assert_eq!(run("parentPath", &["/c.vk"]), "/");
        assert_eq!(run("fileStem", &["a/b.tar.gz"]), "b.tar");
        assert_eq!(run("fileExtension", &["a/b.tar.gz"]), "gz");
        assert_eq!(run("fileExtension", &["a/.cache"]), "");
        assert!(builtin("fileName", &[]).is_err());
    }
}
