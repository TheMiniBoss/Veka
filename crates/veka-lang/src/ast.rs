//! The tree of a `.vk` file. Positions (`Span`) do not count in comparisons: two equal trees describe the
//! same thing, wherever it is written.

use std::rc::Rc;

use veka_foundation::Color;

/// A position in the file (line and column from 1).
#[derive(Clone, Copy, Debug, Default, Eq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}

impl PartialEq for Span {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Span {
    pub const START: Span = Span { line: 1, col: 1 };
}

impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// A file: its views and its themes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Module {
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    View(ViewDecl),
    Theme(ThemeDecl),
    Func(FuncDecl),
    Timeline(TimelineDecl),
    Import(ImportDecl),
    Use(UseDecl),
    Window(WindowDecl),
    Class(ClassDecl),
}

impl Module {
    pub fn views(&self) -> impl Iterator<Item = &ViewDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::View(v) => Some(v),
            _ => None,
        })
    }

    pub fn view(&self, name: &str) -> Option<&ViewDecl> {
        self.views().find(|v| v.name == name)
    }

    pub fn themes(&self) -> impl Iterator<Item = &ThemeDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Theme(t) => Some(t),
            _ => None,
        })
    }

    pub fn funcs(&self) -> impl Iterator<Item = &FuncDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Func(f) => Some(f),
            _ => None,
        })
    }

    pub fn func(&self, name: &str) -> Option<&FuncDecl> {
        self.funcs().find(|f| f.name == name)
    }

    pub fn timelines(&self) -> impl Iterator<Item = &TimelineDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Timeline(t) => Some(t),
            _ => None,
        })
    }

    pub fn timeline(&self, name: &str) -> Option<&TimelineDecl> {
        self.timelines().find(|t| t.name == name)
    }

    pub fn windows(&self) -> impl Iterator<Item = &WindowDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Window(w) => Some(w),
            _ => None,
        })
    }

    pub fn window(&self, name: &str) -> Option<&WindowDecl> {
        self.windows().find(|w| w.name == name)
    }

    pub fn classes(&self) -> impl Iterator<Item = &ClassDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Class(c) => Some(c),
            _ => None,
        })
    }

    pub fn class(&self, name: &str) -> Option<&ClassDecl> {
        self.classes().find(|c| c.name == name)
    }

    pub fn imports(&self) -> impl Iterator<Item = &ImportDecl> {
        self.items.iter().filter_map(|i| match i {
            Item::Import(d) => Some(d),
            _ => None,
        })
    }
}

/// `@Observable class Document { var title = "Notes" ; var pages = 1 }`: a model shared by several views
/// (`.environment(doc)`, `@Environment(Document.self) var doc`). The views that read a field are evaluated
/// again when it changes.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDecl {
    pub name: String,
    pub fields: Vec<StateDecl>,
    /// Its functions: they read and change its fields.
    pub funcs: Vec<FuncDecl>,
    pub span: Span,
}

/// `@Environment(Document.self) var doc`: the model put above the view by `.environment(doc)`.
#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentDecl {
    pub name: String,
    pub ty: String,
    pub span: Span,
}

/// `import "buttons.vk"`, or `import "buttons.vk" as B`: its names are then written `B.Name`.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportDecl {
    pub path: String,
    pub alias: Option<String>,
    pub span: Span,
}

/// `use lyoka`: the views of the plugin `lyoka` are written without their prefix in this file (`Scene(…)`
/// for `lyoka.Scene(…)`); the full name still works.
#[derive(Clone, Debug, PartialEq)]
pub struct UseDecl {
    pub prefix: String,
    pub span: Span,
}

/// `window Settings(title: "Settings", width: 420, height: 300) { Settings() }`: a window declared once,
/// opened by `openWindow(id: "Settings")` (as SwiftUI's `Window`).
#[derive(Clone, Debug, PartialEq)]
pub struct WindowDecl {
    pub name: String,
    pub args: Vec<Arg>,
    pub body: Vec<Stmt>,
    pub span: Span,
    /// `documentGroup Note(types: ["note"]) { … }`: the windows of the documents of the `@Observable class
    /// Note`, as SwiftUI's `DocumentGroup`.
    pub document: bool,
}

/// `func name(a: Int, b: Float) -> Float { … ; expression }`. At the top of a file, it only sees its
/// parameters. In a view or an `@Observable class`, it also reads and changes their states or fields.
#[derive(Clone, Debug, PartialEq)]
pub struct FuncDecl {
    pub name: String,
    pub params: Vec<(Rc<str>, Option<TypeName>)>,
    pub ret: Option<TypeName>,
    /// What it does; its value is the one of `return`, or of its last line.
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `timeline Nom(loop: true, length: 0.9) { track nom { 0: 1 .easeOut ; 0.5: 2 } ; event 0.15 nom }`.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineDecl {
    pub name: String,
    pub args: Vec<Arg>,
    pub tracks: Vec<TrackDecl>,
    pub events: Vec<(Expr, String)>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackDecl {
    pub name: String,
    pub keys: Vec<KeyDecl>,
}

/// `temps: valeur .courbe`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyDecl {
    pub time: Expr,
    pub value: Expr,
    pub curve: Option<String>,
}

/// `view Nom { @State var … ; corps }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewDecl {
    pub name: String,
    /// `@Param var nom: Type = défaut`.
    pub params: Vec<ParamDecl>,
    /// `@Slot nom`.
    pub slots: Vec<String>,
    /// `@Event nom(Type)`.
    pub events: Vec<EventDecl>,
    pub states: Vec<StateDecl>,
    /// `@Environment(Document.self) var doc`.
    pub environments: Vec<EnvironmentDecl>,
    /// `@Timeline var p = Pulsation(autoplay: true)`.
    pub timelines: Vec<StateDecl>,
    /// `@Clock var t`.
    pub clocks: Vec<String>,
    /// `func add() { count += 1 }`: called by the actions and the body of the view.
    pub funcs: Vec<FuncDecl>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// `@State var nom: Type = valeur`.
#[derive(Clone, Debug, PartialEq)]
pub struct StateDecl {
    pub name: String,
    pub ty: Option<TypeName>,
    pub init: Expr,
    pub span: Span,
    /// `@AppStorage("key")` or `@SceneStorage("key")`: kept in the app's settings.
    pub storage: Option<StorageDecl>,
}

/// Where a `@AppStorage("key")` / `@SceneStorage("key")` state is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct StorageDecl {
    /// `@SceneStorage`: one value per window.
    pub scene: bool,
    pub key: String,
}

/// `@Param var name: Type = default` (without a default: the caller must give it).
#[derive(Clone, Debug, PartialEq)]
pub struct ParamDecl {
    pub name: String,
    pub ty: Option<TypeName>,
    pub default: Option<Expr>,
    pub span: Span,
}

/// `@Event name(Type)` or `@Event name`.
#[derive(Clone, Debug, PartialEq)]
pub struct EventDecl {
    pub name: String,
    pub ty: Option<TypeName>,
    pub span: Span,
}

/// A type written in the file: `Int`, `[Int]`…
#[derive(Clone, Debug, PartialEq)]
pub enum TypeName {
    Named(String),
    Array(Box<TypeName>),
    /// `[String: Int]`.
    Dict(Box<TypeName>, Box<TypeName>),
    /// `String?`: a text, or `nil`.
    Optional(Box<TypeName>),
}

/// `theme Nom { Jeton: clair / sombre ; métrique: nombre }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDecl {
    pub name: String,
    pub parent: Option<String>,
    pub entries: Vec<ThemeEntry>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeEntry {
    /// `Tint`, `Marque.Fond`.
    pub token: String,
    pub light: Expr,
    pub dark: Option<Expr>,
    pub span: Span,
}

/// A statement: in the body of a view, it gives views; in an action, it acts.
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    If {
        cond: Expr,
        then: Vec<Stmt>,
        els: Option<Vec<Stmt>>,
        span: Span,
    },
    Let {
        /// Shared: setting the variable does not allocate.
        name: Rc<str>,
        value: Expr,
        span: Span,
    },
    /// `emit name(value)` (in an action).
    Emit {
        name: String,
        value: Option<Expr>,
        span: Span,
    },
    /// `cible = valeur`, `cible += valeur`…
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
        span: Span,
    },
    /// `var total = 0`, `var names: [String] = []`: a local value that can change (in an action or a
    /// function).
    Var {
        name: Rc<str>,
        ty: Option<TypeName>,
        value: Expr,
        span: Span,
    },
    /// `for x in list { … }`, `for (key, value) in dictionary { … }`.
    For {
        /// One name, or two for the parts of each element.
        names: Vec<Rc<str>>,
        seq: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `while condition { … }`.
    While {
        cond: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `switch value { case 1, 2: … default: … }`.
    Switch {
        value: Expr,
        cases: Vec<Case>,
        default: Option<Vec<Stmt>>,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    /// `return`, `return value`.
    Return {
        value: Option<Expr>,
        span: Span,
    },
}

/// `case 1, 2, 5...9: …`.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub patterns: Vec<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
}

impl AssignOp {
    pub fn text(self) -> &'static str {
        match self {
            AssignOp::Set => "=",
            AssignOp::Add => "+=",
            AssignOp::Sub => "-=",
            AssignOp::Mul => "*=",
            AssignOp::Div => "/=",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
    /// What the interpreter remembers of this node from one evaluation to the next (see [`Cache`]).
    pub cache: Cache,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// `nil`: no value.
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<StrPart>),
    Color(Color),
    Ident(String),
    /// `$name`: a `@State` passed to a view that reads and writes it.
    Binding(String),
    /// `.name`: enum, token, animation… depending on the place.
    Symbol(String),
    Array(Vec<Expr>),
    /// `{ x: 1, y: 2 }`.
    Record(Vec<(String, Expr)>),
    /// `["Paris": 18, "Oslo": -2]`, `[:]`.
    Dict(Vec<(Expr, Expr)>),
    /// `a[i]`.
    Index {
        recv: Box<Expr>,
        index: Box<Expr>,
    },
    Range {
        lo: Box<Expr>,
        hi: Box<Expr>,
        inclusive: bool,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    Member {
        recv: Box<Expr>,
        name: String,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
        trailing: Option<Closure>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum StrPart {
    Text(String),
    Expr(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    pub label: Option<String>,
    pub value: Expr,
}

/// `{ a, b in … }` after a call.
#[derive(Clone, Debug, PartialEq)]
pub struct Closure {
    pub params: Rc<[Rc<str>]>,
    /// Shared: an action or a row keeps it to run it later, each time its view is evaluated.
    pub body: Rc<Vec<Stmt>>,
    /// `Button { … } label: { … }`: the views the button shows, after its action.
    pub label: Option<Rc<Vec<Stmt>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    /// `a ?? b`: `a`, or `b` when `a` is `nil`.
    Coalesce,
}

impl BinaryOp {
    pub fn text(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
            BinaryOp::Coalesce => "??",
        }
    }

    /// Plus grand : lie plus fort.
    pub fn precedence(self) -> u8 {
        match self {
            BinaryOp::Or => 1,
            BinaryOp::And => 2,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => 3,
            BinaryOp::Coalesce => 4,
            BinaryOp::Add | BinaryOp::Sub => 5,
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => 6,
        }
    }
}

/// What the interpreter learns of a node at its first evaluation and keeps for the next ones: the place of a
/// variable, the value of a constant expression, the schema entry of a call, the results of a pure function.
/// The tree is made again at each reload: the cache starts empty again.
///
/// It does not count in comparisons, and a copy of the tree starts empty. Boxed: the tree stays compact (the
/// cache is only read during evaluation).
#[derive(Default)]
pub struct Cache(Box<CacheData>);

impl std::ops::Deref for Cache {
    type Target = CacheData;
    fn deref(&self) -> &CacheData {
        &self.0
    }
}

#[derive(Default)]
pub struct CacheData {
    /// Local variable: its distance to the top of the stack of locals, plus 1 (0: not seen yet).
    pub(crate) back: std::cell::Cell<u32>,
    /// Constant expression: its value (`None`: it is not constant).
    pub(crate) konst: std::cell::OnceCell<Option<crate::value::Val>>,
    /// Call of a view or of a modifier of the schema.
    pub(crate) entry: std::cell::OnceCell<Option<veka_ui::schema::Entry>>,
    /// Call of a function of the file: its last results.
    pub(crate) memo: std::cell::RefCell<crate::eval::Memo>,
    /// Call by a name: function of the file (that can be memoized or not) or base function.
    pub(crate) callee: std::cell::OnceCell<crate::eval::Callee>,
    /// `VkPreview(…)`: the compiled file and its errors, kept from one evaluation to the next.
    pub(crate) preview: std::rc::Rc<std::cell::RefCell<Option<Box<crate::program::Preview>>>>,
}

impl Clone for Cache {
    /// A copy starts empty, except for the compiled preview: a closure is copied each time its view is
    /// evaluated, and the preview holds the state of the previewed app.
    fn clone(&self) -> Self {
        let mut copy = Cache::default();
        copy.0.preview = self.preview.clone();
        copy
    }
}

impl PartialEq for Cache {
    fn eq(&self, _: &Cache) -> bool {
        true
    }
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cache")
    }
}
