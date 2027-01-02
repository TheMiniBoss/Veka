//! L'arbre d'un fichier `.vk`. Les positions (`Span`) ne comptent pas dans les comparaisons : deux
//! arbres égaux décrivent la même chose, où qu'elle soit écrite.

use std::rc::Rc;

use veka_foundation::Color;

/// Une position dans le fichier (ligne et colonne à partir de 1).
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

/// Un fichier : ses vues et ses thèmes.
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
    pub span: Span,
}

/// `@Environment(Document.self) var doc`: the model put above the view by `.environment(doc)`.
#[derive(Clone, Debug, PartialEq)]
pub struct EnvironmentDecl {
    pub name: String,
    pub ty: String,
    pub span: Span,
}

/// `import "boutons.vk"`, ou `import "boutons.vk" as B` : ses noms s'écrivent alors `B.Nom`.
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

/// `window Reglages(title: "Réglages", width: 420, height: 300) { Reglages() }` : une fenêtre
/// déclarée une fois, ouverte par `openWindow(id: "Reglages")` (comme `Window` de SwiftUI).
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

/// `func nom(a: Int, b: Float) -> Float { … ; expression }` : une fonction pure.
#[derive(Clone, Debug, PartialEq)]
pub struct FuncDecl {
    pub name: String,
    pub params: Vec<(Rc<str>, Option<TypeName>)>,
    pub ret: Option<TypeName>,
    /// Des `let`, puis l'expression rendue.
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

/// `@Param var nom: Type = défaut` (sans défaut : l'appelant doit le donner).
#[derive(Clone, Debug, PartialEq)]
pub struct ParamDecl {
    pub name: String,
    pub ty: Option<TypeName>,
    pub default: Option<Expr>,
    pub span: Span,
}

/// `@Event nom(Type)` ou `@Event nom`.
#[derive(Clone, Debug, PartialEq)]
pub struct EventDecl {
    pub name: String,
    pub ty: Option<TypeName>,
    pub span: Span,
}

/// Un type écrit dans le fichier : `Int`, `[Int]`…
#[derive(Clone, Debug, PartialEq)]
pub enum TypeName {
    Named(String),
    Array(Box<TypeName>),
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

/// Une instruction : dans un corps de vue, elle donne des vues ; dans une action, elle agit.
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
        /// Partagé : poser la variable n'alloue pas.
        name: Rc<str>,
        value: Expr,
        span: Span,
    },
    /// `emit nom(valeur)` (dans une action).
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
    /// Ce que l'interpréteur retient de ce nœud d'une évaluation à l'autre (voir [`Cache`]).
    pub cache: Cache,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Vec<StrPart>),
    Color(Color),
    Ident(String),
    /// `$nom` : un `@State` passé à une vue qui le lit et l'écrit.
    Binding(String),
    /// `.nom` : énumération, jeton, animation… selon l'endroit.
    Symbol(String),
    Array(Vec<Expr>),
    /// `{ x: 1, y: 2 }`.
    Record(Vec<(String, Expr)>),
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

/// `{ a, b in … }` après un appel.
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
        }
    }

    /// Plus grand : lie plus fort.
    pub fn precedence(self) -> u8 {
        match self {
            BinaryOp::Or => 1,
            BinaryOp::And => 2,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => 3,
            BinaryOp::Add | BinaryOp::Sub => 5,
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => 6,
        }
    }
}

/// Ce que l'interpréteur apprend d'un nœud à sa première évaluation et garde pour les suivantes : la
/// place d'une variable, la valeur d'une expression constante, l'entrée du schéma d'un appel, les
/// résultats d'une fonction pure. L'arbre est refait à chaque rechargement : le cache repart vide.
///
/// Il ne compte pas dans les comparaisons, et une copie de l'arbre repart vide.
/// En boîte : l'arbre reste compact (le cache n'est lu qu'à l'évaluation).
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
    /// Variable locale : sa distance au sommet de la pile des locales, plus 1 (0 : pas encore vue).
    pub(crate) back: std::cell::Cell<u32>,
    /// Expression constante : sa valeur (`None` : elle ne l'est pas).
    pub(crate) konst: std::cell::OnceCell<Option<crate::value::Val>>,
    /// Appel d'une vue ou d'un modifier du schéma.
    pub(crate) entry: std::cell::OnceCell<Option<veka_ui::schema::Entry>>,
    /// Appel d'une fonction du fichier : ses derniers résultats.
    pub(crate) memo: std::cell::RefCell<crate::eval::Memo>,
    /// Appel par un nom : fonction du fichier (mémorisable ou non) ou fonction de base.
    pub(crate) callee: std::cell::OnceCell<crate::eval::Callee>,
    /// `VkPreview(…)` : le fichier compilé et ses erreurs, gardés d'une évaluation à l'autre.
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
