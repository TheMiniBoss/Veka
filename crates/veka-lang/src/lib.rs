//! Le langage `.vk` de Veka : une interface décrite dans un fichier texte, relue à chaud.
//!
//! ```text
//! view Compteur {
//!     @State var clics = 0
//!
//!     VStack(spacing: 16) {
//!         Text("Bonjour Veka")
//!             .font(.title)
//!         Button("Clics : \(clics)") {
//!             clics += 1
//!         }
//!     }
//!     .padding(24)
//! }
//! ```
//!
//! [`Program`] charge un fichier et donne ses vues comme des [`Element`](veka_ui::Element) ;
//! [`Program::reload`] remplace le fichier sans perdre les états. Le parseur ([`parse`]) et
//! l'imprimeur ([`print`]) sont publics : relire le texte imprimé redonne le même arbre.

pub mod ast;
mod canvas;
mod decls;
pub mod design;
mod eval;
mod gestures;
mod imports;
mod lexer;
mod parser;
mod printer;
mod program;
mod typecheck;
mod uses;
mod value;
mod view_symbols;
mod window;

pub use ast::Span;
pub use decls::{
    Declaration, Modifier, StateInfo, Step, action as action_steps, add_event, add_state, argument_text,
    declaration_at, declarations, duplicate as duplicate_declaration, insert_child, listen_screen, modifiers,
    move_to as move_declaration, remove as remove_declaration, remove_modifier, route_screen, set_action,
    set_argument, set_modifier, sheet_screen, states as view_states, step as action_step,
};
pub use imports::{called_functions, nested_path};
pub use parser::{parse, parse_expr};
pub use printer::{print, print_expr};
pub use program::{Program, WindowArgs};
pub use uses::is_special_view;
pub use value::{Obj, Val};
pub use window::window_settings;

/// The `.vk` prefixes of the loaded plugins (`sfml` for `sfml.loadTexture(path)`), for the whole process:
/// plugins are loaded once, when Veka starts.
static PLUGIN_PREFIXES: std::sync::RwLock<std::collections::BTreeSet<String>> =
    std::sync::RwLock::new(std::collections::BTreeSet::new());

/// Makes `prefix.name(…)` a call of the system function `"prefix.name"` ([`System::call`]), for every
/// program made after this: the functions of a plugin. A local name `prefix` still wins.
pub fn add_plugin_prefix(prefix: &str) {
    if let Ok(mut p) = PLUGIN_PREFIXES.write() {
        p.insert(prefix.to_string());
    }
}

/// The names of the views of each plugin prefix (`lyoka` → `Scene`, `Camera`…), for `use lyoka`.
static PLUGIN_VIEWS: std::sync::RwLock<
    std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
> = std::sync::RwLock::new(std::collections::BTreeMap::new());

/// Gives the views of the plugin `prefix` (from `views` of its manifest, or those it registered): a file
/// with `use prefix` can then write `Scene(…)` for `prefix.Scene(…)`. Also adds the prefix.
pub fn add_plugin_views<S: AsRef<str>>(prefix: &str, views: impl IntoIterator<Item = S>) {
    add_plugin_prefix(prefix);
    if let Ok(mut p) = PLUGIN_VIEWS.write() {
        p.entry(prefix.to_string())
            .or_default()
            .extend(views.into_iter().map(|v| v.as_ref().to_string()));
    }
}

/// Whether the plugin `prefix` has the view `name` ([`add_plugin_views`]).
pub fn is_plugin_view(prefix: &str, name: &str) -> bool {
    PLUGIN_VIEWS
        .read()
        .is_ok_and(|p| p.get(prefix).is_some_and(|v| v.contains(name)))
}

/// Whether `name` is the prefix of a plugin ([`add_plugin_prefix`]).
pub fn is_plugin_prefix(name: &str) -> bool {
    PLUGIN_PREFIXES.read().is_ok_and(|p| p.contains(name))
}

/// Les fonctions système d'un `.vk` (`readFile`, `listDir`, dialogues…) : le cœur n'a aucun appel système, c'est
/// l'hôte (une app native) qui les fournit. `call` rend `None` pour une fonction qu'il ne connaît pas.
pub trait System {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>>;

    /// A view of a plugin, `prefix.Name(label: value, …) { children }` (`name` is `"prefix.Name"`): its
    /// arguments with their labels, and the views of its trailing block. `None`: no such view.
    fn view(
        &self,
        _name: &str,
        _args: &[(Option<String>, Val)],
        _children: Vec<veka_ui::Element>,
    ) -> Option<Result<veka_ui::Element, String>> {
        None
    }

    /// Like [`view`](Self::view), for a view written in a file of the folder `source_dir` (given by
    /// [`Program::set_source_dir`](crate::Program::set_source_dir)): what a plugin resolves its relative
    /// resources from. By default, [`view`](Self::view).
    fn view_in(
        &self,
        name: &str,
        args: &[(Option<String>, Val)],
        children: Vec<veka_ui::Element>,
        source_dir: Option<&std::path::Path>,
    ) -> Option<Result<veka_ui::Element, String>> {
        let _ = source_dir;
        self.view(name, args, children)
    }
}

/// Gravité d'un [`Diagnostic`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// Une erreur (ou un avertissement) à une position du fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
    pub severity: Severity,
}

impl Diagnostic {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
            severity: Severity::Error,
        }
    }

    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
            severity: Severity::Warning,
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} : {}", self.span, self.message)
    }
}

impl std::error::Error for Diagnostic {}
