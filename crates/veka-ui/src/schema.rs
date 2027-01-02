//! Le schéma : chaque primitive et chaque modifier de Veka y est déclaré, avec ses paramètres typés.
//!
//! C'est la règle « rien n'est réservé au Rust » (`Docs/VEKA_ETAPE1.md` §5.7) : tout ce que le Rust
//! construit peut aussi être construit **à partir de données** (nom + paramètres), le chemin que
//! prendront les fichiers `.vk`, l'interface C et les autres langages.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use veka_anima::{Animation, Transition};
use veka_colora::{ColorScheme, Paint, Theme};
use veka_foundation::{Color, Size, WindowControl};
use veka_graphics::{CornerRadii, Shader, Shape, report_shader_error};
use veka_text::Weight;

use crate::element::{Action, Element};
use crate::env::{DynamicTypeSize, Font};
use crate::layout::{Alignment, Axis, DEFAULT_SPACER_MIN, DEFAULT_SPACING, Spacer, Stack};
use crate::views;
use crate::window;

/// Une valeur de paramètre.
#[derive(Clone, Debug)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(Rc<str>),
    Color(Color),
    /// Une peinture Colora : couleur, jeton ou dégradé.
    Paint(Paint),
    /// Un thème Colora.
    Theme(Arc<Theme>),
    /// Une valeur d'énumération par son nom (`"title"`, `"leading"`…).
    Enum(Rc<str>),
    Action(Action),
    /// Une spec d'animation Anima (courbe ou ressort).
    Animation(Animation),
    Timed(Animation, crate::DurationToken),
    /// Une transition d'entrée et de sortie.
    Transition(Transition),
    /// Un état lu et écrit par la vue (`$nom` en `.vk`), comme un `Binding` de SwiftUI (étape 9).
    Binding(Binding),
    /// Un tableau de valeurs simples (la sélection multiple d'une `List`).
    Array(Rc<[Value]>),
    /// A material of the Veka Material System (`.abstractWaves(...)`).
    Material(Rc<views::Material>),
}

/// Un état lu et écrit par une vue (`.focused($focus)`, `TextField(text: $nom)`), sous forme de valeurs
/// simples du schéma.
#[derive(Clone)]
pub struct Binding {
    pub get: Rc<dyn Fn() -> Value>,
    pub set: Rc<dyn Fn(Value)>,
}

impl fmt::Debug for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Binding({:?})", (self.get)())
    }
}

impl Value {
    /// L'empreinte d'une valeur simple (pour `animation` et `matchedGeometryEffect`).
    pub fn key(&self) -> u64 {
        match self {
            Value::Bool(b) => views::value_key(&(0u8, *b)),
            // Un entier et le même nombre en flottant ont la même empreinte.
            Value::Int(i) => views::value_key(&(1u8, (*i as f64).to_bits())),
            Value::Float(f) => views::value_key(&(1u8, f.to_bits())),
            Value::String(s) | Value::Enum(s) => views::value_key(&(2u8, &**s)),
            Value::Color(c) => views::value_key(&(3u8, [c.r, c.g, c.b, c.a].map(f32::to_bits))),
            Value::Array(a) => views::value_key(&(4u8, a.iter().map(Value::key).collect::<Vec<_>>())),
            _ => 0,
        }
    }
}

/// Type d'un paramètre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueType {
    Bool,
    Number,
    String,
    Color,
    /// Une peinture : accepte aussi une couleur.
    Paint,
    Theme,
    Enum(&'static [&'static str]),
    Action,
    Animation,
    Transition,
    /// A material (`.abstractWaves(...)`).
    Material,
    /// Un état lu et écrit par la vue (`$nom`).
    Binding,
    /// Une valeur simple quelconque (booléen, nombre, texte, couleur), comparée par empreinte.
    Any,
    /// A weight: a name (`.bold`, one of [`WEIGHTS`]) or any number from 1 to 1000 (`550`), so that a
    /// slider can set it.
    Weight,
}

/// Un paramètre déclaré.
#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub name: &'static str,
    pub ty: ValueType,
    pub required: bool,
    pub doc: &'static str,
}

/// Children accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Children {
    None,
    /// Exactement un : l'élément modifié (pour les modifiers).
    One,
    Many,
}

/// Primitive ou modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Primitive,
    Modifier,
}

/// Paramètres reçus. Les noms du schéma sont `'static` : les passer par [`with_static`](Self::with_static)
/// n'alloue pas.
#[derive(Clone, Debug, Default)]
pub struct Params(pub Vec<(Cow<'static, str>, Value)>);

impl Params {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, name: &str, value: Value) -> Self {
        self.0.push((Cow::Owned(name.to_owned()), value));
        self
    }

    /// Comme [`with`](Self::with), pour un nom du schéma (sans allocation).
    pub fn with_static(mut self, name: &'static str, value: Value) -> Self {
        self.0.push((Cow::Borrowed(name), value));
        self
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    fn corner(&self, name: &str) -> views::CornerRadius {
        self.enumeration(name)
            .and_then(views::CornerRadius::named)
            .unwrap_or_else(|| views::CornerRadius::Points(self.number(name).unwrap_or_default()))
    }
    fn gap(&self, name: &str) -> Option<crate::Gap> {
        self.number(name)
            .map(crate::Gap::Points)
            .or_else(|| crate::Spacing::named(self.enumeration(name)?).map(Into::into))
    }
    pub fn number(&self, name: &str) -> Option<f32> {
        match self.get(name)? {
            Value::Int(i) => Some(*i as f32),
            Value::Float(f) => Some(*f as f32),
            _ => None,
        }
    }

    pub fn string(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn bool(&self, name: &str) -> Option<bool> {
        match self.get(name)? {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn enumeration(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Value::Enum(s) | Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn color(&self, name: &str) -> Option<Color> {
        match self.get(name)? {
            Value::Color(c) => Some(*c),
            _ => None,
        }
    }

    /// Une peinture (une couleur en est une).
    pub fn paint(&self, name: &str) -> Option<Paint> {
        match self.get(name)? {
            Value::Color(c) => Some(Paint::Solid(*c)),
            Value::Paint(p) => Some(p.clone()),
            _ => None,
        }
    }

    pub fn theme(&self, name: &str) -> Option<Arc<Theme>> {
        match self.get(name)? {
            Value::Theme(t) => Some(t.clone()),
            _ => None,
        }
    }

    pub fn action(&self, name: &str) -> Option<Action> {
        match self.get(name)? {
            Value::Action(a) => Some(a.clone()),
            _ => None,
        }
    }

    pub fn animation(&self, name: &str) -> Option<Animation> {
        match self.get(name)? {
            Value::Animation(a) | Value::Timed(a, _) => Some(*a),
            _ => None,
        }
    }

    pub fn material(&self, name: &str) -> Option<views::Material> {
        match self.get(name)? {
            Value::Material(m) => Some((**m).clone()),
            _ => None,
        }
    }

    pub fn binding(&self, name: &str) -> Option<Binding> {
        match self.get(name)? {
            Value::Binding(b) => Some(b.clone()),
            _ => None,
        }
    }

    /// Une touche : un nom (`"return"`, `".escape"`) ou un caractère (`"s"`).
    pub fn key(&self, name: &str) -> Option<veka_foundation::Key> {
        let text = match self.get(name)? {
            Value::String(s) | Value::Enum(s) => s.clone(),
            _ => return None,
        };
        // The dot of `.escape` is not part of the name; a dot alone is the key itself (Cmd+.).
        let name = text.strip_prefix('.').filter(|n| !n.is_empty());
        veka_foundation::Key::from_name(name.unwrap_or(&text))
    }

    pub fn transition(&self, name: &str) -> Option<Transition> {
        match self.get(name)? {
            Value::Transition(t) => Some(t.clone()),
            _ => None,
        }
    }
}

/// Erreur de construction depuis des données.
#[derive(Clone, Debug, PartialEq)]
pub enum SchemaError {
    Unknown(String),
    MissingParam {
        entry: &'static str,
        param: &'static str,
    },
    WrongType {
        entry: &'static str,
        param: String,
    },
    UnknownParam {
        entry: &'static str,
        param: String,
    },
    Children {
        entry: &'static str,
        expected: Children,
        got: usize,
    },
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemaError::Unknown(n) => write!(f, "unknown component or modifier: `{n}`"),
            SchemaError::MissingParam { entry, param } => {
                write!(f, "`{entry}`: the parameter `{param}` is missing")
            }
            SchemaError::WrongType { entry, param } => write!(f, "`{entry}`: wrong type for `{param}`"),
            SchemaError::UnknownParam { entry, param } => {
                write!(f, "`{entry}`: unknown parameter `{param}`")
            }
            SchemaError::Children { entry, expected, got } => {
                write!(f, "`{entry}`: {expected:?} children expected, {got} received")
            }
        }
    }
}

impl std::error::Error for SchemaError {}

/// How an entry builds its element from its parameters and its children.
pub type BuildFn = fn(&Params, Vec<Element>) -> Element;

/// Une entrée du schéma.
#[derive(Clone)]
pub struct Entry {
    pub name: &'static str,
    pub kind: EntryKind,
    pub params: &'static [ParamSpec],
    pub children: Children,
    pub doc: &'static str,
    pub build: BuildFn,
}

impl Entry {
    /// The same contextual token validation is used by .vk, C and plugins.
    pub fn accepts_token(&self, param: &str, name: &str) -> bool {
        match (self.name, param) {
            ("Grid", "horizontalSpacing" | "verticalSpacing")
            | ("LazyVGrid", "spacing" | "columnSpacing")
            | ("padding", "all" | "horizontal" | "vertical")
            | ("VStack" | "HStack" | "LazyVStack" | "LazyHStack" | "OverflowStack", "spacing") => {
                crate::Spacing::named(name).is_some()
            }
            ("cornerRadius", "radius") | ("RoundedRectangle", "cornerRadius") => {
                views::CornerRadius::named(name).is_some()
            }
            ("material", "material") => name == "panel" || crate::Thickness::named(name).is_some(),
            ("background", "paint") => background_material(name).is_some(),
            ("animation", "spec") => crate::DurationToken::named(name).is_some(),
            _ => false,
        }
    }
}
impl fmt::Debug for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .finish()
    }
}

/// `.background(.regularMaterial)`: the blurred material of this name, as SwiftUI writes it.
fn background_material(name: &str) -> Option<crate::Thickness> {
    crate::Thickness::named(name.strip_suffix("Material")?)
}

/// Le registre.
#[derive(Clone, Debug, Default)]
pub struct Schema {
    entries: HashMap<&'static str, Entry>,
}

impl Schema {
    /// Le schéma avec tous les composants et modifiers de Veka.
    pub fn builtin() -> Self {
        let mut s = Self::default();
        for e in builtin_entries() {
            s.register(e);
        }
        s
    }

    /// Ajoute (ou remplace) une entrée : un composant écrit par l'utilisateur s'enregistre ainsi.
    pub fn register(&mut self, entry: Entry) {
        self.entries.insert(entry.name, entry);
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.get(name)
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }

    /// Construit un élément à partir de données, en vérifiant paramètres et enfants.
    pub fn build(&self, name: &str, params: Params, children: Vec<Element>) -> Result<Element, SchemaError> {
        let entry = self
            .get(name)
            .ok_or_else(|| SchemaError::Unknown(name.to_owned()))?;
        Self::build_entry(entry, params, children)
    }

    /// Comme [`build`](Self::build), avec l'entrée déjà trouvée (un interpréteur la garde d'une fois sur
    /// l'autre).
    pub fn build_entry(
        entry: &Entry,
        params: Params,
        children: Vec<Element>,
    ) -> Result<Element, SchemaError> {
        for spec in entry.params {
            match params.get(spec.name) {
                None if spec.required => {
                    return Err(SchemaError::MissingParam {
                        entry: entry.name,
                        param: spec.name,
                    });
                }
                None => {}
                Some(Value::Enum(token)) if entry.accepts_token(spec.name, token) => {}
                Some(v) if !type_matches(spec.ty, v) => {
                    return Err(SchemaError::WrongType {
                        entry: entry.name,
                        param: spec.name.to_owned(),
                    });
                }
                Some(_) => {}
            }
        }
        if let Some((n, _)) = params
            .0
            .iter()
            .find(|(n, _)| !entry.params.iter().any(|p| p.name == n))
        {
            return Err(SchemaError::UnknownParam {
                entry: entry.name,
                param: n.to_string(),
            });
        }
        let ok = match entry.children {
            Children::None => children.is_empty(),
            Children::One => children.len() == 1,
            Children::Many => true,
        };
        if !ok {
            return Err(SchemaError::Children {
                entry: entry.name,
                expected: entry.children,
                got: children.len(),
            });
        }
        Ok((entry.build)(&params, children))
    }
}

fn type_matches(ty: ValueType, v: &Value) -> bool {
    match (ty, v) {
        (ValueType::Bool, Value::Bool(_))
        | (ValueType::Number, Value::Int(_) | Value::Float(_))
        | (ValueType::String, Value::String(_))
        | (ValueType::Color, Value::Color(_))
        | (ValueType::Paint, Value::Color(_) | Value::Paint(_))
        | (ValueType::Theme, Value::Theme(_))
        | (ValueType::Action, Value::Action(_))
        | (ValueType::Animation, Value::Animation(_) | Value::Timed(..))
        | (ValueType::Transition, Value::Transition(_))
        | (ValueType::Material, Value::Material(_))
        | (ValueType::Binding, Value::Binding(_))
        | (
            ValueType::Any,
            Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::String(_)
            | Value::Enum(_)
            | Value::Color(_)
            | Value::Array(_)
            | Value::Binding(_),
        ) => true,
        // A name ending with `:` takes a value after it (`numericText.value:12`).
        (ValueType::Enum(names), Value::Enum(s) | Value::String(s)) => names
            .iter()
            .any(|n| *n == &**s || (n.ends_with(':') && s.starts_with(n) && s.len() > n.len())),
        (ValueType::Weight, Value::Int(_) | Value::Float(_)) => true,
        (ValueType::Weight, Value::Enum(s) | Value::String(s)) => WEIGHTS.contains(&&**s),
        _ => false,
    }
}

/// Les valeurs de `.scrollIndicators`.
const SCROLL_INDICATORS: &[&str] = &["automatic", "visible", "hidden", "never"];
/// Les valeurs de `.scrollBounceBehavior`.
const PICKER_STYLES: &[&str] = &["segmented", "menu"];
const CONTENT_MODES: &[&str] = &["fit", "fill"];
const INTERPOLATIONS: &[&str] = &["none", "low", "medium", "high", "auto"];
const CODE_SYNTAXES: &[&str] = &["vk", "none"];
const LIST_STYLES: &[&str] = &["plain", "inset", "insetGrouped", "sidebar"];
const SCROLL_BOUNCES: &[&str] = &["always", "automatic", "basedOnSize", "never"];
const CONTEXT_TARGETS: &[&str] = &["all", "background"];
const UNIT_POINTS: &[&str] = &[
    "topLeading",
    "top",
    "topTrailing",
    "leading",
    "center",
    "trailing",
    "bottomLeading",
    "bottom",
    "bottomTrailing",
];

/// A `UnitPoint` by its name (`top`, `bottomTrailing`…).
pub fn unit_point(name: &str) -> Option<veka_colora::UnitPoint> {
    use veka_colora::UnitPoint as U;
    Some(match name {
        "topLeading" => U::TOP_LEADING,
        "top" => U::TOP,
        "topTrailing" => U::TOP_TRAILING,
        "leading" => U::LEADING,
        "center" => U::CENTER,
        "trailing" => U::TRAILING,
        "bottomLeading" => U::BOTTOM_LEADING,
        "bottom" => U::BOTTOM,
        "bottomTrailing" => U::BOTTOM_TRAILING,
        _ => return None,
    })
}

/// `url: "https://…"` or `url: $address`.
fn web_url(p: &Params) -> views::Bind<String> {
    match p.binding("url") {
        Some(b) => {
            let (get, set) = (b.get.clone(), b.set.clone());
            views::Bind::new(
                move || value_text(&get()),
                move |t: String| set(Value::String(t.into())),
            )
        }
        None => {
            let url = p.get("url").map(value_text).unwrap_or_default();
            views::Bind::new(move || url.clone(), |_| {})
        }
    }
}

/// `profile: "Work"`, `private: true`.
fn web_profile(p: &Params) -> crate::web::WebProfile {
    use crate::web::WebProfile;
    match p.string("profile") {
        _ if p.bool("private") == Some(true) => WebProfile::private(),
        Some(name) => WebProfile::named(name),
        None => WebProfile::default(),
    }
}

/// Les styles de `.textFieldStyle`.
const FIELD_STYLES: &[&str] = &["roundedBorder", "plain", "automatic"];

/// Un `TextField` ou un `SecureField` relié à un état du schéma.
const NUMBER_FORMATS: &[&str] = &["number", "percent", "integer"];
const CHANNEL_RANGES: &[&str] = &["byte", "unit"];

/// `TextField("X", value: $x, format: .number)`.
fn number_field(p: &Params) -> Element {
    let b = p.binding("value").expect("checked by the caller");
    let mut format = match p.enumeration("format") {
        Some("percent") => views::NumberFormat::percent(),
        Some("integer") => views::NumberFormat::integer(),
        _ => views::NumberFormat::number(),
    };
    if let Some(d) = p.number("precision") {
        format = format.precision(d.clamp(0.0, 12.0) as u8);
    }
    if let Some((lo, hi)) = range_param(p, "in") {
        format = format.range(lo..=hi);
    }
    if let Some(step) = p.number("dragStep") {
        format = format.draggable(f64::from(step));
    }
    // A whole-number state stays whole.
    if matches!((b.get)(), Value::Int(_))
        && format.style == views::NumberStyle::Number
        && format.precision.is_none()
    {
        format.style = views::NumberStyle::Integer;
    }
    views::value_field(
        crate::localization::localized(p.string("placeholder").unwrap_or_default().to_owned()),
        number_bind(b),
        format,
    )
}

/// `.textSelection($sel)`: `[start, end]` in bytes, or `[]` while nothing is known.
fn selection_bind(b: Binding) -> views::Bind<Option<std::ops::Range<usize>>> {
    let (get, set) = (b.get.clone(), b.set.clone());
    views::Bind::new(
        move || match get() {
            Value::Array(a) if a.len() == 2 => {
                let n = |v: &Value| value_number(v).map(|n| n.max(0.0) as usize);
                Some(n(&a[0])?..n(&a[1])?)
            }
            _ => None,
        },
        move |r: Option<std::ops::Range<usize>>| {
            let v = match r {
                Some(r) => Value::Array(Rc::from(vec![
                    Value::Int(r.start as i64),
                    Value::Int(r.end as i64),
                ])),
                None => Value::Array(Rc::from(Vec::new())),
            };
            set(v);
        },
    )
}

/// `TextEditor(text: $notes, markdown: true)`.
fn markdown_editor(p: &Params) -> Element {
    let Some(b) = p.binding("text") else {
        return views::Text("TextEditor: `text:` is expected");
    };
    let (get, set) = (b.get.clone(), b.set.clone());
    let text = views::Bind::new(
        move || match get() {
            Value::String(s) => s.to_string(),
            _ => String::new(),
        },
        move |text: String| {
            if !matches!(&(b.get)(), Value::String(s) if **s == *text) {
                set(Value::String(Rc::from(text)));
            }
        },
    );
    views::MarkdownEditor(text)
}

fn text_field(p: &Params, secure: bool, multiline: bool) -> Element {
    let Some(b) = p.binding("text") else {
        return views::Text("TextField: `text:` or `value:` is expected");
    };
    let get = b.get.clone();
    let set = b.set.clone();
    let prim = views::TextFieldPrim {
        // As `TextField(_:)` in Rust: translated, unless worked out by the code (`untranslated`).
        placeholder: crate::localization::localized(p.string("placeholder").unwrap_or_default().to_owned()),
        get: Rc::new(move || match get() {
            Value::String(s) => s.to_string(),
            _ => String::new(),
        }),
        set: Rc::new(move |text: String| {
            if !matches!(&(b.get)(), Value::String(s) if **s == *text) {
                set(Value::String(Rc::from(text)));
            }
        }),
        secure,
        multiline,
        deferred: false,
        number_drag: None,
    };
    if multiline {
        views::text_editor_element(prim)
    } else {
        Element::new(prim, Vec::new())
    }
}

/// Le primitive de `.focused` à partir d'un état du schéma.
fn focus_binding(b: Binding, equals: Option<Value>) -> views::FocusBinding {
    let get = b.get.clone();
    match equals {
        // Un booléen.
        None => views::FocusBinding {
            is_on: Rc::new(move || matches!(get(), Value::Bool(true))),
            set: Rc::new(move |on| {
                if !matches!((b.get)(), Value::Bool(v) if v == on) {
                    (b.set)(Value::Bool(on));
                }
            }),
        },
        // Une valeur : l'état la prend avec le focus, et revient à « rien » (texte vide, 0, faux) sans.
        Some(want) => {
            let key = want.key();
            let empty = match want {
                Value::String(_) | Value::Enum(_) => Value::String(Rc::from("")),
                Value::Int(_) | Value::Float(_) => Value::Int(0),
                _ => Value::Bool(false),
            };
            views::FocusBinding {
                is_on: Rc::new(move || get().key() == key),
                set: Rc::new(move |on| {
                    let now = (b.get)().key() == key;
                    if on && !now {
                        (b.set)(want.clone());
                    } else if !on && now {
                        (b.set)(empty.clone());
                    }
                }),
            }
        }
    }
}

/// Les modificateurs d'un raccourci : `.command` par défaut, ou les noms écrits (`[.command, .shift]`).
fn modifiers(v: Option<&Value>) -> veka_foundation::Modifiers {
    use veka_foundation::Modifiers as M;
    let text = match v {
        None => return M::COMMAND,
        Some(Value::String(s) | Value::Enum(s)) => s.clone(),
        // `[.command, .shift]`, `[]` : aucun.
        Some(Value::Array(a)) => Rc::from(
            a.iter()
                .filter_map(|v| match v {
                    Value::String(s) | Value::Enum(s) => Some(s.to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" "),
        ),
        Some(_) => return M::COMMAND,
    };
    let mut m = M::NONE;
    for (name, bit) in [
        ("command", M::COMMAND),
        ("shift", M::SHIFT),
        ("option", M::ALT),
        ("control", M::CONTROL),
    ] {
        if text.contains(name) {
            m |= bit;
        }
    }
    m
}

const fn p(name: &'static str, ty: ValueType, required: bool, doc: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        ty,
        required,
        doc,
    }
}

const REDACTION_REASONS: &[&str] = &["placeholder", "privacy", "none"];

const ALIGNMENTS: &[&str] = &[
    "leading",
    "center",
    "trailing",
    "top",
    "bottom",
    "firstTextBaseline",
    "lastTextBaseline",
];
/// The axes of `.gridCellUnsizedAxes`.
const UNSIZED_AXES: &[&str] = &["horizontal", "vertical", "both"];
/// The alignments on both axes, as SwiftUI's `Alignment` (`.topLeading`…).
const ALIGNMENTS_2D: &[&str] = &[
    "topLeading",
    "top",
    "topTrailing",
    "leading",
    "center",
    "trailing",
    "bottomLeading",
    "bottom",
    "bottomTrailing",
];
const FONTS: &[&str] = &[
    "largeTitle",
    "title",
    "title2",
    "title3",
    "headline",
    "body",
    "callout",
    "subheadline",
    "footnote",
    "caption",
    "caption2",
];
const DYNAMIC_TYPE_SIZES: &[&str] = &[
    "xSmall",
    "small",
    "medium",
    "large",
    "xLarge",
    "xxLarge",
    "xxxLarge",
    "accessibility1",
    "accessibility2",
    "accessibility3",
    "accessibility4",
    "accessibility5",
];
/// The replace transitions of symbols, and `identity` (none).
const CONTENT_TRANSITIONS: &[&str] = &[
    "numericText",
    "numericText.countsDown",
    "numericText.value:",
    "opacity",
    "interpolate",
    "replace",
    "replace.downUp",
    "replace.upUp",
    "replace.offUp",
    "replace.byLayer",
    "replace.wholeSymbol",
    "replace.magic",
    "identity",
];

const SYMBOL_VARIANTS: &[&str] = &[
    "none",
    "fill",
    "circle",
    "square",
    "rectangle",
    "slash",
    "circle.fill",
    "square.fill",
    "rectangle.fill",
    "slash.fill",
    "slash.circle",
    "slash.square",
    "slash.circle.fill",
    "slash.square.fill",
];

const SYMBOL_RENDERING_MODES: &[&str] = &["monochrome", "hierarchical", "palette", "multicolor"];

/// The names of weights (`.fontWeight(.bold)`).
/// The patterns of an underline or a strikethrough.
pub const LINE_PATTERNS: &[&str] = &["solid", "dot", "dash", "dashDot", "dashDotDot"];
/// The truncation modes (`.truncationMode`).
pub const TRUNCATIONS: &[&str] = &["head", "middle", "tail"];
/// The alignments of the lines of a text (`.multilineTextAlignment`).
pub const TEXT_ALIGNMENTS: &[&str] = &["leading", "center", "trailing"];

const LINE_PARAMS: &[ParamSpec] = &[
    p("isActive", ValueType::Bool, false, "`false` draws no line"),
    p(
        "pattern",
        ValueType::Enum(LINE_PATTERNS),
        false,
        "`.solid` (default), `.dot`, `.dash`, `.dashDot`, `.dashDotDot`",
    ),
    p(
        "color",
        ValueType::Paint,
        false,
        "the color of the line (the text's by default)",
    ),
];

/// The pattern and the color of `.underline` or `.strikethrough`.
fn text_line(p: &Params) -> (views::LinePattern, Option<Color>) {
    let pattern = p
        .enumeration("pattern")
        .and_then(views::LinePattern::named)
        .unwrap_or_default();
    let color = match p.paint("color") {
        Some(Paint::Solid(c)) => Some(c),
        Some(other) => Some(crate::env::Environment::default().color(&other)),
        Option::None => Option::None,
    };
    (pattern, color)
}

pub const WEIGHTS: &[&str] = &[
    "thin",
    "ultraLight",
    "light",
    "regular",
    "medium",
    "semibold",
    "bold",
    "heavy",
    "black",
];

/// Axes given as `.horizontal`, `.vertical` or `[.horizontal, .vertical]`; `default` when absent.
fn axes_param(p: &Params, name: &str, default: views::ScrollAxes) -> views::ScrollAxes {
    let joined: Option<Rc<str>> = match p.get(name) {
        Some(Value::Array(a)) => Some(Rc::from(
            a.iter()
                .filter_map(|v| match v {
                    Value::String(s) | Value::Enum(s) => Some(s.to_string()),
                    _ => Option::None,
                })
                .collect::<Vec<_>>()
                .join(" "),
        )),
        Some(Value::String(s) | Value::Enum(s)) => Some(s.clone()),
        _ => Option::None,
    };
    match joined.as_ref() {
        Some(s) if s.contains("all") || s.contains("both") => views::ScrollAxes::BOTH,
        Some(s) => views::ScrollAxes {
            horizontal: s.contains("horizontal"),
            vertical: s.contains("vertical") || !s.contains("horizontal"),
        },
        _ => default,
    }
}

/// The `alignment` parameter on both axes (`.center` by default).
fn alignment_2d(params: &Params) -> views::Alignment2D {
    params
        .enumeration("alignment")
        .and_then(views::Alignment2D::named)
        .unwrap_or(views::Alignment2D::CENTER)
}

/// The views of a trailing block, in layers (`.overlay { A; B }`).
fn layers(mut items: Vec<Element>) -> Element {
    if items.len() == 1 {
        return items.remove(0);
    }
    stack(Axis::Depth, &Params::new(), items)
}

fn alignment(params: &Params) -> Alignment {
    alignment_named(params.enumeration("alignment").unwrap_or("center"))
}

/// An alignment on one axis by its `.vk` name (`top` is `leading`, `bottom` is `trailing`).
fn alignment_named(name: &str) -> Alignment {
    match name {
        "leading" | "top" => Alignment::Leading,
        "trailing" | "bottom" => Alignment::Trailing,
        "firstTextBaseline" => Alignment::FirstTextBaseline,
        "lastTextBaseline" => Alignment::LastTextBaseline,
        _ => Alignment::Center,
    }
}

fn weight(name: &str) -> Weight {
    match name {
        "thin" => Weight::Thin,
        "ultraLight" => Weight::ExtraLight,
        "light" => Weight::Light,
        "medium" => Weight::Medium,
        "semibold" => Weight::SemiBold,
        "bold" => Weight::Bold,
        "heavy" => Weight::ExtraBold,
        "black" => Weight::Black,
        _ => Weight::Regular,
    }
}

const STACK_PARAMS: &[ParamSpec] = &[
    p(
        "spacing",
        ValueType::Number,
        false,
        "space between the children (8 by default)",
    ),
    p(
        "alignment",
        ValueType::Enum(ALIGNMENTS),
        false,
        "alignment on the cross axis",
    ),
];
const NO_PARAMS: &[ParamSpec] = &[];

fn stack(axis: Axis, params: &Params, children: Vec<Element>) -> Element {
    Element::new(
        Stack {
            axis,
            spacing: params.gap("spacing").unwrap_or(DEFAULT_SPACING),
            alignment: alignment(params),
        },
        children,
    )
}

fn lazy(axis: Axis, params: &Params, children: Vec<Element>) -> Element {
    views::lazy_stack(
        axis,
        params.gap("spacing").unwrap_or(DEFAULT_SPACING),
        alignment(params),
        children.into_iter().map(views::ForEach::from_child).collect(),
    )
}

fn value_number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

/// Une plage du schéma : `0...100` (deux nombres) ; `None` sans plage.
fn range_param(p: &Params, name: &str) -> Option<(f64, f64)> {
    match p.get(name)? {
        Value::Array(a) if a.len() == 2 => Some((value_number(&a[0])?, value_number(&a[1])?)),
        _ => None,
    }
}

/// A simple value as text (`LabeledContent(value:)`).
fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) | Value::Enum(s) => s.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Bool(b) => b.to_string(),
        other => format!("{other:?}"),
    }
}

/// The date of a `DatePicker` from the text of its state: `2026-12-12`, `14:30` or `2026-12-12 14:30`.
fn parse_date_value(text: &str) -> Option<crate::DateTime> {
    let t = text.trim();
    crate::DateTime::parse(t)
        .or_else(|| crate::Time::parse(t).map(|time| crate::DateTime::new(crate::Date::default(), time)))
}

/// What a `DatePicker` shows from the text of its state: a time, a date, or both.
fn date_components_of(text: &str) -> views::DatePickerComponents {
    let t = text.trim();
    match (t.contains('-'), t.contains(':')) {
        (true, true) => views::DatePickerComponents::ALL,
        (false, true) => views::DatePickerComponents::HOUR_AND_MINUTE,
        _ => views::DatePickerComponents::DATE,
    }
}

/// The names of `VideoProjection` and `VideoStereo`, after « what the file says ».
const VIDEO_PROJECTIONS: &[&str] = &[
    "automatic",
    "flat",
    "vr180",
    "vr360",
    "fisheye180",
    "fisheye190",
    "fisheye200",
    "fisheye220",
];
const VIDEO_STEREOS: &[&str] = &["automatic", "mono", "sideBySide", "topBottom"];

/// The parameters of `VideoPlayer` and `VideoView`.
const VIDEO_PARAMS: &[ParamSpec] = &[
    p(
        "url",
        ValueType::String,
        true,
        "a file (beside the `.vk`, or a whole path) or an address (`https://`)",
    ),
    p("autoplay", ValueType::Bool, false, "plays as soon as it shows"),
    p("loops", ValueType::Bool, false, "starts again at its end"),
    p("muted", ValueType::Bool, false, "without its sound"),
    p(
        "projection",
        ValueType::Enum(VIDEO_PROJECTIONS),
        false,
        "how the picture is made (`.automatic` by default: what the name of the file says)",
    ),
    p(
        "stereo",
        ValueType::Enum(VIDEO_STEREOS),
        false,
        "where the pictures of the two eyes are (`.automatic` by default)",
    ),
    p(
        "isPlaying",
        ValueType::Binding,
        false,
        "a true or false state: whether it plays",
    ),
    p(
        "time",
        ValueType::Binding,
        false,
        "a number state: where it is, in seconds",
    ),
    p("volume", ValueType::Binding, false, "a number state, from 0 to 1"),
    p(
        "rate",
        ValueType::Binding,
        false,
        "a number state: its speed (1 is normal)",
    ),
    p(
        "duration",
        ValueType::Binding,
        false,
        "a number state that the video writes: its length, in seconds",
    ),
    p("onEnded", ValueType::Action, false, "what to do at its end"),
];

fn video_options(p: &Params) -> views::VideoOptions {
    let yes = |name| p.bool(name) == Some(true);
    let number = |name| p.binding(name).map(number_bind);
    views::VideoOptions {
        url: p.string("url").unwrap_or_default().to_owned(),
        autoplay: yes("autoplay"),
        loops: yes("loops"),
        muted: yes("muted"),
        projection: p
            .enumeration("projection")
            .and_then(crate::VideoProjection::from_name),
        stereo: p.enumeration("stereo").and_then(crate::VideoStereo::from_name),
        is_playing: p.binding("isPlaying").map(|b| {
            let (get, set) = (b.get, b.set);
            views::Bind::new(
                move || matches!(get(), Value::Bool(true)),
                move |v| set(Value::Bool(v)),
            )
        }),
        time: number("time"),
        volume: number("volume"),
        rate: number("rate"),
        duration: number("duration"),
        on_ended: p.action("onEnded"),
    }
}

/// The text a `DatePicker` writes in its state.
fn format_date_value(d: crate::DateTime, c: views::DatePickerComponents) -> String {
    match (c.date, c.hour_and_minute) {
        (true, true) => format!("{} {}", d.date, d.time),
        (false, true) => d.time.to_string(),
        _ => d.date.to_string(),
    }
}

/// Un état nombre du schéma, vu comme un `f64`.
fn number_bind(b: Binding) -> views::Bind<f64> {
    let (get, set) = (b.get.clone(), b.set.clone());
    views::Bind::new(
        move || value_number(&get()).unwrap_or(0.0),
        move |v: f64| {
            // Un état entier reste entier.
            let new = match (b.get)() {
                Value::Int(_) => Value::Int(v.round() as i64),
                _ => Value::Float(v),
            };
            if (b.get)().key() != new.key() {
                set(new);
            }
        },
    )
}

/// Le `Picker` du schéma : chaque enfant est un choix, son texte est le libellé et son `.tag(…)` (ou
/// `.id(…)`) la valeur ; sans étiquette, la valeur est le libellé.
fn picker(p: &Params, children: Vec<Element>) -> Element {
    let b = p.binding("selection").expect("checked by the schema");
    let mut values = Vec::new();
    for c in &children {
        let label = views::menu::text_of(c);
        let v = match c.id_key() {
            Some(crate::Key::Int(i)) => Value::Int(*i),
            Some(crate::Key::Str(s)) => Value::String(s.clone()),
            None => Value::String(Rc::from(label.as_str())),
        };
        values.push(v);
    }
    let values = Rc::new(values);
    let (v1, v2) = (values.clone(), values);
    let get = b.get.clone();
    let index = views::Bind::new(
        move || {
            let cur = get().key();
            v1.iter().position(|v| v.key() == cur)
        },
        move |i: Option<usize>| {
            if let Some(v) = i.and_then(|i| v2.get(i)) {
                (b.set)(v.clone());
            }
        },
    );
    let e = views::picker_of(p.string("title").unwrap_or_default().to_owned(), children, index);
    match p.enumeration("style") {
        Some("menu") => e.picker_style(views::PickerStyle::Menu),
        _ => e,
    }
}

/// Le `TabView` du schéma : chaque enfant est un onglet, son titre vient de `.tabItem("…")` et sa valeur
/// de `.tag(…)` (sinon sa place).
fn tab_view(p: &Params, children: Vec<Element>) -> Element {
    let b = p.binding("selection").expect("checked by the schema");
    let mut titles = Vec::new();
    let mut values = Vec::new();
    for (i, c) in children.iter().enumerate() {
        let (title, key) = views::tab_parts(c, i);
        let v = match key {
            Some(crate::Key::Int(i)) => Value::Int(i),
            Some(crate::Key::Str(s)) => Value::String(s),
            None => Value::Int(i as i64),
        };
        titles.push(title);
        values.push(v);
    }
    let values = Rc::new(values);
    let (v1, v2) = (values.clone(), values);
    let get = b.get.clone();
    let index = views::Bind::new(
        move || {
            let cur = get().key();
            v1.iter().position(|v| v.key() == cur)
        },
        move |i: Option<usize>| {
            if let Some(v) = i.and_then(|i| v2.get(i)) {
                (b.set)(v.clone());
            }
        },
    );
    views::tab_view_element(titles, children, index)
}

const SHADER: ParamSpec = p(
    "shader",
    ValueType::String,
    true,
    "the WGSL source, often `source(\"file.wgsl\")`",
);
const SHADER_FUNCTION: ParamSpec = p("function", ValueType::String, false, "`effect` by default");
const SHADER_ARGS: ParamSpec = p(
    "args",
    ValueType::Any,
    false,
    "the function's other parameters: numbers (`f32`), `[x, y]` (`vec2f`), colors (`vec4f`)",
);
const SHADER_PARAMS: &[ParamSpec] = &[SHADER, SHADER_FUNCTION, SHADER_ARGS];
const SHADER_PARAMS_OFFSET: &[ParamSpec] = &[
    SHADER,
    SHADER_FUNCTION,
    SHADER_ARGS,
    p(
        "maxSampleOffset",
        ValueType::Number,
        false,
        "how far around the view the effect draws, in points",
    ),
];

fn sample_offset(p: &Params) -> Size {
    let d = p.number("maxSampleOffset").unwrap_or(0.0);
    Size::new(d, d)
}

fn shader_from(p: &Params) -> Shader {
    let mut shader = Shader::new(p.string("shader").unwrap_or_default());
    if let Some(name) = p.string("function") {
        shader = shader.function(name);
    }
    let args = match p.get("args") {
        Some(Value::Array(a)) => a.to_vec(),
        Some(v) => vec![v.clone()],
        None => Vec::new(),
    };
    let number = |v: &Value| match v {
        Value::Int(i) => Some(*i as f32),
        Value::Float(f) => Some(*f as f32),
        _ => None,
    };
    for arg in &args {
        shader = match arg {
            Value::Color(c) => shader.color(*c),
            Value::Array(a) if a.len() == 2 && a.iter().all(|v| number(v).is_some()) => shader.float2(
                number(&a[0]).unwrap_or_default(),
                number(&a[1]).unwrap_or_default(),
            ),
            v => match number(v) {
                Some(n) => shader.float(n),
                None => {
                    report_shader_error("`args:` takes numbers, `[x, y]` pairs and colors (`#RRGGBB`)");
                    shader
                }
            },
        };
    }
    shader
}

/// What `TipView` and `.popoverTip` take.
const TIP_PARAMS: &[ParamSpec] = &[
    p(
        "id",
        ValueType::String,
        true,
        "names the tip: what is known of it is kept under this name",
    ),
    p("title", ValueType::String, true, "its title"),
    p("message", ValueType::String, false, "its text"),
    p("image", ValueType::String, false, "a symbol"),
    p(
        "event",
        ValueType::String,
        false,
        "shown once this event was donated `count` times",
    ),
    p("count", ValueType::Number, false, "1 by default"),
    p(
        "actionTitle",
        ValueType::String,
        false,
        "a button under the message",
    ),
    p("action", ValueType::Action, false, "what the button does"),
    p(
        "maxDisplayCount",
        ValueType::Number,
        false,
        "after this many launches, it is not shown again",
    ),
];

fn tip_from(p: &Params) -> views::Tip {
    let id = p.string("id").unwrap_or_default();
    let mut tip = views::Tip::new(id, p.string("title").unwrap_or_default());
    if let Some(m) = p.string("message") {
        tip = tip.message(m);
    }
    if let Some(i) = p.string("image") {
        tip = tip.image(i);
    }
    if let Some(e) = p.string("event") {
        tip = tip.after_event(e, p.number("count").map_or(1, |n| n.max(0.0) as u32));
    }
    if let Some(t) = p.string("actionTitle") {
        tip = tip.action("action", t);
    }
    if let Some(a) = p.action("action") {
        tip = tip.on_action(move |_| a.call());
    }
    if let Some(n) = p.number("maxDisplayCount") {
        tip = tip.max_display_count(n.max(0.0) as u32);
    }
    tip
}

/// La vue modifiée, puis les éléments du bloc (`.contextMenu { … }`).
fn split_first(children: Vec<Element>) -> (Element, Vec<Element>) {
    let mut it = children.into_iter();
    let first = it.next().expect("the modified view (checked by the schema)");
    (first, it.collect())
}

/// L'état booléen `isPresented` d'un `.sheet` ou d'un `.popover`.
/// The `placement:` of a `ToolbarItem`.
fn toolbar_placement(p: &Params) -> views::ToolbarItemPlacement {
    p.enumeration("placement")
        .and_then(views::ToolbarItemPlacement::from_name)
        .unwrap_or_default()
}

/// The path of a `NavigationStack(path: $path)`: a list state whose values are the pages.
fn path_access(b: Binding) -> views::PathAccess {
    let list = |v: Value| match v {
        Value::Array(a) => a.to_vec(),
        _ => Vec::new(),
    };
    let (g1, g2, g3) = (b.get.clone(), b.get.clone(), b.get.clone());
    let (s1, s2) = (b.set.clone(), b.set.clone());
    views::PathAccess {
        get: Rc::new(move || {
            list(g1())
                .into_iter()
                .map(|v| Rc::new(v) as Rc<dyn std::any::Any>)
                .collect()
        }),
        push: Rc::new(move |v| {
            if let Some(v) = v.downcast_ref::<Value>() {
                let mut a = list(g2());
                a.push(v.clone());
                s1(Value::Array(Rc::from(a)));
            }
        }),
        truncate: Rc::new(move |n| {
            let mut a = list(g3());
            if n < a.len() {
                a.truncate(n);
                s2(Value::Array(Rc::from(a)));
            }
        }),
    }
}

/// The traits of `.accessibilityAddTraits`, by their names in SwiftUI.
const ACCESSIBILITY_TRAITS: &[&str] = &[
    "isButton",
    "isHeader",
    "isSelected",
    "isLink",
    "isImage",
    "isStaticText",
    "isToggle",
    "isModal",
    "isSearchField",
    "updatesFrequently",
];
const ACCESSIBILITY_CHILDREN: &[&str] = &["ignore", "combine", "contain"];
const ACCESSIBILITY_HEADINGS: &[&str] = &["unspecified", "h1", "h2", "h3", "h4", "h5", "h6"];

fn access_traits(p: &Params) -> views::AccessibilityTraits {
    p.enumeration("traits")
        .and_then(views::AccessibilityTraits::from_name)
        .unwrap_or_default()
}

/// A boolean binding under `name`.
fn bool_bind_named(p: &Params, name: &str) -> views::Bind<bool> {
    let b = p.binding(name).expect("checked by the schema");
    let (get, set) = (b.get.clone(), b.set.clone());
    views::Bind::new(
        move || matches!(get(), Value::Bool(true)),
        move |v| set(Value::Bool(v)),
    )
}

fn bool_bind(p: &Params) -> views::Bind<bool> {
    let b = p.binding("isPresented").expect("checked by the schema");
    let (get, set) = (b.get.clone(), b.set.clone());
    views::Bind::new(
        move || matches!(get(), Value::Bool(true)),
        move |v| set(Value::Bool(v)),
    )
}

/// Un seul élément : le premier, ou une pile verticale.
fn group(mut items: Vec<Element>) -> Element {
    if items.len() == 1 {
        return items.remove(0);
    }
    stack(Axis::Vertical, &Params::new(), items)
}

fn one(children: Vec<Element>) -> Element {
    children
        .into_iter()
        .next()
        .expect("one child (checked by the schema)")
}

fn builtin_entries() -> Vec<Entry> {
    use Children::*;
    use EntryKind::*;
    vec![
        Entry {
            name: "VStack",
            kind: Primitive,
            params: STACK_PARAMS,
            children: Many,
            doc: "a vertical stack",
            build: |p, c| stack(Axis::Vertical, p, c),
        },
        Entry {
            name: "HStack",
            kind: Primitive,
            params: STACK_PARAMS,
            children: Many,
            doc: "a horizontal stack",
            build: |p, c| stack(Axis::Horizontal, p, c),
        },
        Entry {
            name: "LazyVStack",
            kind: Primitive,
            params: STACK_PARAMS,
            children: Many,
            doc: "a lazy vertical stack: in a `ScrollView`, only the rows near what is visible are built",
            build: |p, c| lazy(Axis::Vertical, p, c),
        },
        Entry {
            name: "LazyHStack",
            kind: Primitive,
            params: STACK_PARAMS,
            children: Many,
            doc: "a lazy horizontal stack",
            build: |p, c| lazy(Axis::Horizontal, p, c),
        },
        Entry {
            name: "Grid",
            kind: Primitive,
            params: const {
                &[
                    p(
                        "alignment",
                        ValueType::Enum(ALIGNMENTS_2D),
                        false,
                        "where the cells go in their slot (`.center` by default)",
                    ),
                    p(
                        "horizontalSpacing",
                        ValueType::Number,
                        false,
                        "space between the columns (8 by default)",
                    ),
                    p(
                        "verticalSpacing",
                        ValueType::Number,
                        false,
                        "space between the rows (8 by default)",
                    ),
                ]
            },
            children: Many,
            doc: "a grid: each child is a `GridRow`, or a view across all the columns; the columns take the width of their widest cell",
            build: |p, c| {
                views::GridWith(
                    alignment_2d(p),
                    p.gap("horizontalSpacing").unwrap_or(DEFAULT_SPACING),
                    p.gap("verticalSpacing").unwrap_or(DEFAULT_SPACING),
                    c,
                )
            },
        },
        Entry {
            name: "GridRow",
            kind: Primitive,
            params: const {
                &[p(
                    "alignment",
                    ValueType::Enum(ALIGNMENTS),
                    false,
                    "the vertical alignment of its cells (`.top`, `.center`, `.bottom`)",
                )]
            },
            children: Many,
            doc: "a row of a `Grid`: one child per cell",
            build: |p, c| match p.enumeration("alignment") {
                Some(a) => views::GridRowWith(alignment_named(a), c),
                Option::None => views::GridRow(c),
            },
        },
        Entry {
            name: "ViewThatFits",
            kind: Primitive,
            params: const {
                &[p(
                    "in",
                    ValueType::Any,
                    false,
                    "the axes on which the view must fit: `.horizontal`, `.vertical` or both (by default)",
                )]
            },
            children: Many,
            doc: "shows the first of its views that fits in the room at its ideal size, else the last; put the largest first (`ViewThatFits(in: .horizontal) { HStack { … } Menu(\"Actions\") { … } }`)",
            build: |p, c| views::ViewThatFits(axes_param(p, "in", views::ScrollAxes::BOTH), c),
        },
        Entry {
            name: "OverflowStack",
            kind: Primitive,
            params: STACK_PARAMS,
            children: Many,
            doc: "a horizontal stack that moves what doesn't fit into a « … » menu at its end: a `Button` becomes a row, a `Toggle` a checked row, a `Picker` or a `Menu` a submenu; other views stay in the line",
            build: |p, c| views::overflow_stack(p.gap("spacing").unwrap_or(DEFAULT_SPACING), alignment(p), c),
        },
        Entry {
            name: "LazyVGrid",
            kind: Primitive,
            params: const {
                &[
                    p(
                        "columns",
                        ValueType::Any,
                        false,
                        "the columns: a number for a fixed width, `.flexible` for a share of the room (`[120, .flexible, .flexible]`)",
                    ),
                    p(
                        "adaptive",
                        ValueType::Number,
                        false,
                        "as many columns as the room allows, each at least this wide",
                    ),
                    p("spacing", ValueType::Number, false, "space between rows (8)"),
                    p(
                        "columnSpacing",
                        ValueType::Number,
                        false,
                        "space between columns (8)",
                    ),
                    p(
                        "alignment",
                        ValueType::Enum(ALIGNMENTS),
                        false,
                        "where a cell sits in its column (center)",
                    ),
                ]
            },
            children: Many,
            doc: "a lazy vertical grid: `LazyVGrid(adaptive: 80) { ForEach(…) { … } }` in a `ScrollView`",
            build: |p, c| {
                let mut columns: Vec<views::GridItem> = match p.get("columns") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|v| match value_number(v) {
                            Some(w) => views::GridItem::fixed(w as f32),
                            _ => views::GridItem::flexible(),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                if let Some(min) = p.number("adaptive") {
                    columns.push(views::GridItem::adaptive(min));
                }
                if columns.is_empty() {
                    columns.push(views::GridItem::flexible());
                }
                let cells = views::ForEach::chain(c.into_iter().map(views::ForEach::from_child).collect());
                let mut g = views::LazyVGrid(columns, cells).alignment(alignment(p));
                if let Some(sp) = p.gap("spacing") {
                    g = g.spacing(sp);
                }
                if let Some(sp) = p.gap("columnSpacing") {
                    g = g.column_spacing(sp);
                }
                crate::View::into_element(g)
            },
        },
        Entry {
            name: "List",
            kind: Primitive,
            children: Many,
            doc: "a scrolling list that only builds the visible rows: `List(selection: $choice) { Section(\"Fruits\") { ForEach(…) { … } } }`; an array gives a multiple selection, a number or a text a single row (`-1` or `\"\"`: none)",
            params: const {
                &[p(
                    "selection",
                    ValueType::Binding,
                    false,
                    "the state of the selected row (its `.id`, else its position)",
                )]
            },
            build: |p, c| {
                let selection = p
                    .binding("selection")
                    .map_or(views::ListSelection::None, views::ListSelection::from_binding);
                views::list(selection, views::list_parts_from_children(c))
            },
        },
        Entry {
            name: "Section",
            kind: Primitive,
            children: Many,
            doc: "a section of a `List`, with a title and a footer",
            params: const {
                &[
                    p("header", ValueType::String, false, "title above the rows"),
                    p("footer", ValueType::String, false, "text under the rows"),
                ]
            },
            build: |p, c| {
                let mut s = views::Section(
                    p.string("header").unwrap_or_default(),
                    c.into_iter().map(views::ForEach::from_child).collect(),
                );
                if let Some(f) = p.string("footer") {
                    s = s.footer(f);
                }
                s.into_element()
            },
        },
        Entry {
            name: "Toggle",
            kind: Primitive,
            children: None,
            doc: "a switch with a label, bound to a boolean state (`Toggle(\"Wi-Fi\", isOn: $wifi)`)",
            params: const {
                &[
                    p("title", ValueType::String, false, "label"),
                    p("isOn", ValueType::Binding, true, "the bound state (`$wifi`)"),
                ]
            },
            build: |p, _| {
                let b = p.binding("isOn").expect("checked by the schema");
                let (get, set) = (b.get.clone(), b.set.clone());
                let bind = views::Bind::new(
                    move || matches!(get(), Value::Bool(true)),
                    move |v| set(Value::Bool(v)),
                );
                views::Toggle(p.string("title").unwrap_or_default(), bind)
            },
        },
        Entry {
            name: "ProgressView",
            kind: Primitive,
            children: None,
            doc: "progress of a task: a spinning wheel when unknown, a bar for `value` out of `total` (`ProgressView(\"Copying\", value: 3, total: 10)`)",
            params: const {
                &[
                    p("title", ValueType::String, false, "label above the bar"),
                    p("value", ValueType::Number, false, "how far it is (none: unknown)"),
                    p(
                        "total",
                        ValueType::Number,
                        false,
                        "the value of the end (1 by default)",
                    ),
                ]
            },
            build: |p, _| {
                let value = p.get("value").and_then(value_number);
                let total = p.get("total").and_then(value_number).unwrap_or(1.0);
                match p.string("title").filter(|t| !t.is_empty()) {
                    Some(t) => views::ProgressViewWith(views::Text(t.to_owned()), value, total),
                    Option::None => match value {
                        Some(v) => views::ProgressViewValue(v, total),
                        Option::None => views::ProgressView(),
                    },
                }
            },
        },
        Entry {
            name: "Gauge",
            kind: Primitive,
            children: None,
            doc: "a value in a range, with its labels (`Gauge(value: 0.4, in: 0...1, label: \"CPU\", currentValueLabel: \"40%\")`)",
            params: const {
                &[
                    p("value", ValueType::Number, true, "the value"),
                    p("in", ValueType::Any, false, "the range (`0...1` by default)"),
                    p("label", ValueType::String, false, "what it measures"),
                    p("currentValueLabel", ValueType::String, false, "the value as text"),
                    p(
                        "minimumValueLabel",
                        ValueType::String,
                        false,
                        "the text of the minimum",
                    ),
                    p(
                        "maximumValueLabel",
                        ValueType::String,
                        false,
                        "the text of the maximum",
                    ),
                ]
            },
            build: |p, _| {
                let (lo, hi) = range_param(p, "in").unwrap_or((0.0, 1.0));
                let t = |n: &str| p.string(n).map(|s| views::Text(s.to_owned()));
                views::GaugeWith(
                    p.get("value").and_then(value_number).unwrap_or(0.0),
                    lo..=hi,
                    t("label"),
                    t("currentValueLabel"),
                    t("minimumValueLabel"),
                    t("maximumValueLabel"),
                )
            },
        },
        Entry {
            name: "Link",
            kind: Primitive,
            children: None,
            doc: "a title in the accent color that opens a web address (`Link(\"Veka\", destination: \"https://veka.dev\")`); `.onOpenURL` around it decides instead",
            params: const {
                &[
                    p("title", ValueType::String, true, "the text of the link"),
                    p("destination", ValueType::String, true, "the address"),
                ]
            },
            build: |p, _| {
                views::Link(
                    p.string("title").unwrap_or_default(),
                    p.string("destination").unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "MarkdownView",
            kind: Primitive,
            children: None,
            doc: "a page of Markdown: headings, lists, code blocks with Copy (`tab` blocks as tabs), tables and callouts; `.onOpenURL { url in … }` decides what its links do (`ScrollView { MarkdownView(readFile(path)) }`)",
            params: const { &[p("text", ValueType::String, true, "the Markdown")] },
            build: |p, _| views::MarkdownView(p.string("text").unwrap_or_default()),
        },
        Entry {
            name: "AsyncImage",
            kind: Primitive,
            children: None,
            doc: "an image fetched from a web address by the system, kept in memory and shared: `AsyncImage(url: \"https://…/logo.png\", scale: 2)` shows a wheel until it is there; `animated: true` fades it in; `AsyncImage(url: u) { phase in if phase.isSuccess { Image(phase.image).resizable() } else if phase.isFailure { Text(phase.error) } else { ProgressView() } }` draws each phase",
            params: const {
                &[
                    p(
                        "url",
                        ValueType::String,
                        true,
                        "the address (`https://`, `file://`)",
                    ),
                    p(
                        "scale",
                        ValueType::Number,
                        false,
                        "pixels to a point: 2 for a Retina picture",
                    ),
                    p(
                        "animated",
                        ValueType::Bool,
                        false,
                        "the image fades in when it arrives",
                    ),
                ]
            },
            build: |p, _| {
                let mut v = views::AsyncImage(p.string("url").unwrap_or_default());
                if let Some(s) = p.number("scale") {
                    v = v.scale(s);
                }
                if p.bool("animated") == Some(true) {
                    v = v.animation(crate::Animation::default());
                }
                crate::element::View::into_element(v)
            },
        },
        Entry {
            name: "VideoPlayer",
            kind: Primitive,
            children: None,
            doc: "a video with its controls, flat or VR: `VideoPlayer(url: \"dive_360_TB.mp4\")`; its name tells how a VR video is made (`_180_SBS`, `_360_TB`, `_fisheye190`…), or `projection` and `stereo`; dragging looks around, the wheel zooms; `isPlaying: $p, time: $t` follow and drive it",
            params: VIDEO_PARAMS,
            build: |p, _| views::video_from_options(video_options(p), true),
        },
        Entry {
            name: "VideoView",
            kind: Primitive,
            children: None,
            doc: "the picture of a video without controls, to make one's own player: `VideoView(url: \"film.mp4\", isPlaying: $p, time: $t, duration: $d)`; the same parameters as `VideoPlayer`",
            params: VIDEO_PARAMS,
            build: |p, _| views::video_from_options(video_options(p), false),
        },
        Entry {
            name: "WebView",
            kind: Primitive,
            children: None,
            doc: "a web page, shown by the browser engine of the system: `WebView(url: \"https://veka.dev\")`, `WebView(url: $address, profile: \"Work\")`. Its cookies are kept from one launch to the next",
            params: const {
                &[
                    p(
                        "url",
                        ValueType::Any,
                        true,
                        "the address, or a bound state (`$address`) that follows the links clicked",
                    ),
                    p(
                        "profile",
                        ValueType::String,
                        false,
                        "a profile with its own cookies and extensions (the app's own by default)",
                    ),
                    p(
                        "private",
                        ValueType::Bool,
                        false,
                        "forgets everything once closed",
                    ),
                ]
            },
            build: |p, _| views::WebViewAt(web_url(p), web_profile(p)),
        },
        Entry {
            name: "WebBrowser",
            kind: Primitive,
            children: None,
            doc: "a web page under a bar with Back, Forward, Reload, the address, and the browser extensions of its profile, such as an ad blocker: `WebBrowser(url: $address)`",
            params: const {
                &[
                    p(
                        "url",
                        ValueType::Any,
                        true,
                        "the address, or a bound state (`$address`) that follows the links clicked",
                    ),
                    p(
                        "profile",
                        ValueType::String,
                        false,
                        "a profile with its own cookies and extensions (the app's own by default)",
                    ),
                    p(
                        "private",
                        ValueType::Bool,
                        false,
                        "forgets everything once closed",
                    ),
                    p(
                        "search",
                        ValueType::String,
                        false,
                        "where the words typed in the bar are searched: an address with `%s` in their place",
                    ),
                    p(
                        "extensions",
                        ValueType::Bool,
                        false,
                        "shows the button of the extensions (by default)",
                    ),
                ]
            },
            build: |p, _| {
                let search = p.string("search").unwrap_or(views::DEFAULT_SEARCH).to_owned();
                let extensions = p.bool("extensions").unwrap_or(true);
                views::WebBrowserAt(web_url(p), web_profile(p), move |b| {
                    b.search_engine(search.clone()).extensions(extensions)
                })
            },
        },
        Entry {
            name: "ShareLink",
            kind: Primitive,
            children: Many,
            doc: "a button that opens the system's share sheet: `ShareLink(item: \"https://veka.dev\")`, `ShareLink(\"Share\", item: text, subject: \"Veka\", message: \"Look\")`, `ShareLink(items: [a, b]) { Label(…) }`; an address is shared as a link, `file:///…` as a file, anything else as text",
            params: const {
                &[
                    p(
                        "title",
                        ValueType::String,
                        false,
                        "the label, with the share symbol (« Share » by default)",
                    ),
                    p("item", ValueType::Any, false, "what to share"),
                    p("items", ValueType::Any, false, "several things to share"),
                    p(
                        "subject",
                        ValueType::String,
                        false,
                        "a title for mail and messages",
                    ),
                    p(
                        "message",
                        ValueType::String,
                        false,
                        "a message that goes with the items",
                    ),
                ]
            },
            build: |p, c| {
                let mut items = Vec::new();
                for v in [p.get("item"), p.get("items")].into_iter().flatten() {
                    match v {
                        Value::Array(a) => {
                            items.extend(a.iter().map(|v| crate::ShareItem::from(value_text(v))))
                        }
                        v => items.push(crate::ShareItem::from(value_text(v))),
                    }
                }
                let mut link = views::ShareLinkItems(items);
                if let Some(s) = p.string("subject") {
                    link = link.subject(s);
                }
                if let Some(m) = p.string("message") {
                    link = link.message(m);
                }
                if let Some(t) = p.string("title") {
                    link = link.title(t);
                }
                let mut c = c;
                match c.len() {
                    0 => {}
                    1 => link = link.label(c.pop().expect("a label")),
                    _ => link = link.label(views::stack(Axis::Horizontal, Option::None, c)),
                }
                crate::element::View::into_element(link)
            },
        },
        Entry {
            name: "Form",
            kind: Primitive,
            children: Many,
            doc: "rows of settings: `Form { Toggle(\"Wi-Fi\", isOn: $wifi) Section(\"More\") { … } }`; the titles of the controls go in a column of labels (`.formStyle(.columns)`) or the rows in rounded groups (`.formStyle(.grouped)`)",
            params: &[],
            build: |_, c| views::Form(views::form_rows_from_children(c)),
        },
        Entry {
            name: "GroupBox",
            kind: Primitive,
            children: Many,
            doc: "content that belongs together, on a card: `GroupBox { Text(\"Meteo\") }`, with a title above it: `GroupBox(\"Account\") { … }`; in Abstract Waves the card is a still panel of matter",
            params: const { &[p("title", ValueType::String, false, "title above the content")] },
            build: |p, c| views::group_box(p.string("title").map(String::from), c),
        },
        Entry {
            name: "Panel",
            kind: Primitive,
            children: Many,
            doc: "the panel every app shares, for a navigator, an inspector, a console or a library: `Panel(\"Inspector\", isPresented: $open) { … }`, with its title, a Close button, and `PanelHeader { … }` for its own controls. It fills the place it is given on still matter; `floating: true` lays it over other content, as large as its own. `.transition(.zoom(sourceID: \"inspector\"))` brings it out of its button",
            params: const {
                &[
                    p("title", ValueType::String, false, "title at the top of the panel"),
                    p(
                        "isPresented",
                        ValueType::Binding,
                        false,
                        "bound state (`$open`): adds the Close button, which sets it to false",
                    ),
                    p(
                        "floating",
                        ValueType::Bool,
                        false,
                        "over other content: a denser surface with a shadow (false)",
                    ),
                    p(
                        "fullBleed",
                        ValueType::Bool,
                        false,
                        "the content goes to the edges, cut to the corners: a scene, an image (false)",
                    ),
                    p(
                        "margin",
                        ValueType::Number,
                        false,
                        "points around the panel (8); 4 between panels side by side",
                    ),
                ]
            },
            build: |p, c| {
                let mut panel = views::Panel::new(c)
                    .title(p.string("title").unwrap_or_default())
                    .floating(p.bool("floating").unwrap_or(false))
                    .full_bleed(p.bool("fullBleed").unwrap_or(false));
                if p.get("isPresented").is_some() {
                    panel = panel.is_presented(bool_bind(p));
                }
                if let Some(m) = p.number("margin") {
                    panel = panel.margin(m);
                }
                panel.into_element()
            },
        },
        Entry {
            name: "PanelHeader",
            kind: Primitive,
            children: Many,
            doc: "the controls of a `Panel`'s header (tabs, buttons), between its title and its Close button: `Panel(\"Files\") { PanelHeader { Button(\"Add\", systemImage: \"plus\") { … } } … }`",
            params: NO_PARAMS,
            build: |_, c| views::PanelHeader(c),
        },
        Entry {
            name: "ControlGroup",
            kind: Primitive,
            children: Many,
            doc: "buttons that act on the same thing, side by side in one frame: `ControlGroup { Button(\"Back\") {…} Button(\"Forward\") {…} }`; in a menu of the system, its buttons become lines",
            params: &[],
            build: |_, c| views::ControlGroup(c),
        },
        Entry {
            name: "controlSize",
            kind: Modifier,
            children: One,
            doc: "the size of the controls of the subtree: buttons, menus, pickers, steppers and fields of one size have the same height (20, 24, 32, 40 or 48 points), so a row of them is even; a button that holds only an icon is a circle of that size",
            params: const {
                &[p(
                    "size",
                    ValueType::Enum(&crate::views::ControlSize::NAMES),
                    true,
                    "`.mini`, `.small`, `.regular`, `.large` or `.extraLarge`",
                )]
            },
            build: |p, c| {
                let size = p
                    .enumeration("size")
                    .and_then(crate::views::ControlSize::from_name)
                    .unwrap_or_default();
                one(c).control_size(size)
            },
        },
        Entry {
            name: "controlGroupStyle",
            kind: Modifier,
            children: One,
            doc: "how the control groups of the subtree show their buttons: automatic (one frame), navigation, or palette (apart, without a frame)",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::ControlGroupStyle::NAMES),
                    true,
                    "`.automatic`, `.navigation` or `.palette`",
                )]
            },
            build: |p, c| {
                let style = p
                    .enumeration("style")
                    .and_then(crate::views::ControlGroupStyle::from_name)
                    .unwrap_or_default();
                one(c).control_group_style(style)
            },
        },
        Entry {
            name: "LabeledContent",
            kind: Primitive,
            children: Many,
            doc: "a value with its label: `LabeledContent(\"Version\", value: \"1.2\")` or `LabeledContent(\"Size\") { Text(…) }`; in a `Form`, the label goes in the column of labels",
            params: const {
                &[
                    p("title", ValueType::String, true, "the label"),
                    p("value", ValueType::Any, false, "the value, shown as text"),
                ]
            },
            build: |p, c| {
                let content = match p.get("value") {
                    Some(v) => views::Text(value_text(v)),
                    Option::None => match c.len() {
                        0 => views::Text(String::new()),
                        1 => c.into_iter().next().expect("one child"),
                        _ => views::stack(crate::layout::Axis::Horizontal, Option::None, c),
                    },
                };
                views::LabeledContent(p.string("title").unwrap_or_default(), content)
            },
        },
        Entry {
            name: "DatePicker",
            kind: Primitive,
            children: None,
            doc: "a date, a time or both, bound to a text state (`\"2026-12-12\"`, `\"14:30\"` or `\"2026-12-12 14:30\"`): `DatePicker(\"Start\", selection: $start, displayedComponents: .date)`",
            params: const {
                &[
                    p("title", ValueType::String, false, "label"),
                    p(
                        "selection",
                        ValueType::Binding,
                        true,
                        "the state, a text in ISO 8601 (`$start`)",
                    ),
                    p(
                        "displayedComponents",
                        ValueType::Enum(&["date", "hourAndMinute", "all"]),
                        false,
                        "`.date`, `.hourAndMinute` or `.all` (by default, from the text of the state)",
                    ),
                    p("from", ValueType::String, false, "the first date allowed"),
                    p("through", ValueType::String, false, "the last date allowed"),
                ]
            },
            build: |p, _| {
                let b = p.binding("selection").expect("checked by the schema");
                let current = match (b.get)() {
                    Value::String(s) => s.to_string(),
                    _ => String::new(),
                };
                let components = p
                    .enumeration("displayedComponents")
                    .and_then(views::DatePickerComponents::from_name)
                    .unwrap_or_else(|| date_components_of(&current));
                let (get, set) = (b.get.clone(), b.set.clone());
                let bind = views::Bind::new(
                    move || match get() {
                        Value::String(s) => parse_date_value(&s).unwrap_or_else(crate::DateTime::now),
                        _ => crate::DateTime::now(),
                    },
                    move |d: crate::DateTime| set(Value::String(format_date_value(d, components).into())),
                );
                let mut v = views::DatePicker(p.string("title").unwrap_or_default(), bind)
                    .displayed_components(components);
                if let Some(d) = p.string("from").and_then(parse_date_value) {
                    v = v.from(d);
                }
                if let Some(t) = p.string("through")
                    && let Some(mut d) = parse_date_value(t)
                {
                    // A day alone: up to its last minute.
                    if !t.contains(':') {
                        d.time = crate::Time::new(23, 59, 59).expect("a time");
                    }
                    v = v.through(d);
                }
                crate::View::into_element(v)
            },
        },
        Entry {
            name: "Slider",
            kind: Primitive,
            children: None,
            doc: "a slider bound to a number state (`Slider(value: $volume, in: 0...100, step: 5)`)",
            params: const {
                &[
                    p("value", ValueType::Binding, true, "the bound state (`$volume`)"),
                    p("in", ValueType::Any, false, "range (`0...1` by default)"),
                    p("step", ValueType::Number, false, "step"),
                    p(
                        "exactEntry",
                        ValueType::Bool,
                        false,
                        "a click without moving opens a field to type the value",
                    ),
                ]
            },
            build: |p, _| {
                let b = p.binding("value").expect("checked by the schema");
                let (lo, hi) = range_param(p, "in").unwrap_or((0.0, 1.0));
                let e = views::Slider(number_bind(b), lo..=hi);
                let e = match p.number("step") {
                    Some(s) => e.step(s as f64),
                    Option::None => e,
                };
                e.exact_entry(p.bool("exactEntry").unwrap_or(false))
            },
        },
        Entry {
            name: "Stepper",
            kind: Primitive,
            children: None,
            doc: "− and + buttons with a label, bound to a number state (`Stepper(\"Quantity\", value: $n, in: 0...10)`)",
            params: const {
                &[
                    p("title", ValueType::String, false, "label"),
                    p("value", ValueType::Binding, true, "the bound state (`$n`)"),
                    p("in", ValueType::Any, false, "range"),
                    p("step", ValueType::Number, false, "step (1 by default)"),
                ]
            },
            build: |p, _| {
                let b = p.binding("value").expect("checked by the schema");
                let (lo, hi) = range_param(p, "in").unwrap_or((f64::MIN, f64::MAX));
                Element::new(
                    views::StepperPrim {
                        value: number_bind(b),
                        lo,
                        hi,
                        step: p.number("step").map_or(1.0, |s| s as f64),
                    },
                    vec![views::Text(p.string("title").unwrap_or_default())],
                )
            },
        },
        Entry {
            name: "Picker",
            kind: Primitive,
            children: Many,
            doc: "a choice among texts or symbols, bound to a state (`Picker(\"Size\", selection: $s) { Text(\"Small\").tag(0) … }`); a choice may be a `Label`, its icon alone with `.labelStyle(.iconOnly)`, and have its own `.help`; `.pickerStyle(.menu)` for a menu",
            params: const {
                &[
                    p("title", ValueType::String, false, "label"),
                    p("selection", ValueType::Binding, true, "the bound state (`$s`)"),
                    p(
                        "style",
                        ValueType::Enum(PICKER_STYLES),
                        false,
                        "`segmented` (by default) or `menu`",
                    ),
                ]
            },
            build: |p, c| picker(p, c),
        },
        Entry {
            name: "Divider",
            kind: Primitive,
            params: NO_PARAMS,
            children: None,
            doc: "a separator line: horizontal in a `VStack`, vertical in an `HStack`",
            build: |_, _| views::Divider(),
        },
        Entry {
            name: "HSplitView",
            kind: Primitive,
            params: NO_PARAMS,
            children: Many,
            doc: "panes side by side, separated by handles that drag; `.frame(minWidth: 150, idealWidth: 220)` sizes a pane",
            build: |_, c| views::split_view(Axis::Horizontal, c),
        },
        Entry {
            name: "VSplitView",
            kind: Primitive,
            params: NO_PARAMS,
            children: Many,
            doc: "panes one above the other, separated by handles that drag",
            build: |_, c| views::split_view(Axis::Vertical, c),
        },
        Entry {
            name: "DisclosureGroup",
            kind: Primitive,
            params: const {
                &[
                    p("title", ValueType::String, true, "title"),
                    p(
                        "isExpanded",
                        ValueType::Binding,
                        false,
                        "the bound state (`$open`); without it, the group keeps its own state (closed at first)",
                    ),
                ]
            },
            children: Many,
            doc: "a title that shows or hides its content (`DisclosureGroup(\"Files\", isExpanded: $open) { … }`)",
            build: |p, c| {
                let mut g = views::DisclosureGroup(p.string("title").unwrap_or_default(), c);
                if let Some(b) = p.binding("isExpanded") {
                    let (get, set) = (b.get.clone(), b.set.clone());
                    g = g.is_expanded(views::Bind::new(
                        move || matches!(get(), Value::Bool(true)),
                        move |v| set(Value::Bool(v)),
                    ));
                }
                crate::View::into_element(g)
            },
        },
        Entry {
            name: "Menu",
            kind: Primitive,
            params: const {
                &[
                    p("title", ValueType::String, true, "title of the button"),
                    p(
                        "systemImage",
                        ValueType::String,
                        false,
                        "a symbol before the title; alone, in a circle, with `.labelStyle(.iconOnly)`",
                    ),
                ]
            },
            children: Many,
            doc: "a button that opens a menu: its `Button`s are the rows (with their `.keyboardShortcut` on the right), its `Divider`s separator lines, a `Menu` a submenu, a `Toggle` a checked row, a `Picker` a submenu of choices, a `Section` a titled group (`Menu(\"File\") { Button(\"Open\") { … } Divider() … }`)",
            build: |p, c| {
                let title = p.string("title").unwrap_or_default();
                match p.string("systemImage") {
                    Some(image) => views::MenuWithIcon(title, image, c),
                    Option::None => views::Menu(title, c),
                }
            },
        },
        Entry {
            name: "ShortcutRecorder",
            kind: Primitive,
            params: const {
                &[p(
                    "shortcut",
                    ValueType::Binding,
                    true,
                    "the text state of the shortcut (`\"ctrl+shift+s\"`, `\"\"`: none)",
                )]
            },
            children: None,
            doc: "a field that records a shortcut: a click, then the keys (with ⌘, Ctrl or Alt, or F1 to F24); Escape gives up, ⌫ clears",
            build: |p, _| {
                let Some(b) = p.binding("shortcut") else {
                    return views::Text("");
                };
                let (g, s) = (b.get, b.set);
                views::ShortcutRecorder(views::Bind::new(
                    move || match g() {
                        Value::String(t) => veka_foundation::parse_shortcut_id(&t),
                        _ => Option::None,
                    },
                    move |v: views::Shortcut| {
                        s(Value::String(Rc::from(
                            v.map(|(k, m)| veka_foundation::shortcut_id(k, m))
                                .unwrap_or_default(),
                        )))
                    },
                ))
            },
        },
        Entry {
            name: "TabView",
            kind: Primitive,
            params: const {
                &[p(
                    "selection",
                    ValueType::Binding,
                    true,
                    "the bound state (`$tab`)",
                )]
            },
            children: Many,
            doc: "tabs: each child has `.tabItem(\"Title\")` and `.tag(value)`; only the selected tab is built",
            build: |p, c| tab_view(p, c),
        },
        Entry {
            name: "tabItem",
            kind: Modifier,
            children: One,
            doc: "the title of the tab that the view fills in a `TabView`",
            params: const { &[p("title", ValueType::String, true, "title")] },
            build: |p, c| one(c).tab_item(p.string("title").unwrap_or_default()),
        },
        Entry {
            name: "alert",
            kind: Modifier,
            children: Many,
            doc: "an alert over the window while `isPresented` is true: `.alert(\"Delete?\", isPresented: $asking, message: \"…\") { Button(\"Delete\", role: .destructive) { … } Button(\"Cancel\", role: .cancel) {} }`; a button closes it, Enter runs the default one, Escape the cancel one",
            params: const {
                &[
                    p("title", ValueType::String, true, "the title"),
                    p(
                        "isPresented",
                        ValueType::Binding,
                        true,
                        "a boolean state (`$asking`)",
                    ),
                    p("message", ValueType::String, false, "the text under the title"),
                ]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                let actions = items
                    .iter()
                    .filter_map(views::AlertAction::from_element)
                    .collect();
                view.alert(
                    p.string("title").unwrap_or_default(),
                    bool_bind(p),
                    actions,
                    p.string("message"),
                )
            },
        },
        Entry {
            name: "confirmationDialog",
            kind: Modifier,
            children: Many,
            doc: "asks to confirm an action while `isPresented` is true: the buttons one under the other, the cancel one last (`titleVisibility: .hidden` hides the title)",
            params: const {
                &[
                    p("title", ValueType::String, true, "the title"),
                    p(
                        "isPresented",
                        ValueType::Binding,
                        true,
                        "a boolean state (`$asking`)",
                    ),
                    p(
                        "titleVisibility",
                        ValueType::Enum(&["automatic", "visible", "hidden"]),
                        false,
                        "`.hidden`: no title",
                    ),
                    p("message", ValueType::String, false, "the text under the title"),
                ]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                let actions = items
                    .iter()
                    .filter_map(views::AlertAction::from_element)
                    .collect();
                view.confirmation_dialog(
                    p.string("title").unwrap_or_default(),
                    p.enumeration("titleVisibility") != Some("hidden"),
                    bool_bind(p),
                    actions,
                    p.string("message"),
                )
            },
        },
        Entry {
            name: "contextMenu",
            kind: Modifier,
            children: Many,
            doc: "a menu that opens on a right click on the view (`.contextMenu { Button(\"Rename\") { … } }`); `on: .background`: only beside the rows of a list; the right click selects the row under the pointer",
            params: const {
                &[
                    p("on", ValueType::Enum(CONTEXT_TARGETS), false, "where it opens"),
                    p(
                        "onRelease",
                        ValueType::Bool,
                        false,
                        "opens on release, if the pointer didn't move",
                    ),
                ]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                let target = match p.enumeration("on") {
                    Some("background") => views::ContextMenuTarget::Background,
                    _ => views::ContextMenuTarget::All,
                };
                let e = view.context_menu_on(target, items);
                match p.bool("onRelease") {
                    Some(true) => e.context_menu_on_release(true),
                    _ => e,
                }
            },
        },
        Entry {
            name: "toolbar",
            kind: Modifier,
            children: Many,
            doc: "a toolbar above the view; a `Spacer()` pushes the next items to the right, and those that don't fit move into a « … » menu (`.toolbar { Button(\"Open\") { … } Spacer() … }`); a `ToolbarItem(placement:)` goes to its place, and inside a view that already has a toolbar the items go into that bar",
            params: NO_PARAMS,
            build: |_, c| {
                let (view, items) = split_first(c);
                view.toolbar(items)
            },
        },
        Entry {
            name: "commands",
            kind: Modifier,
            children: Many,
            doc: "the menus of the app, on the root view of the window: `CommandMenu(\"Tools\") { … }` adds a menu, `CommandGroup(after: .newItem) { … }` changes a standard one (`.commands { CommandMenu(\"Tools\") { Button(\"Count\") { … }.keyboardShortcut(\"k\") } }`); the menu bar of macOS shows them, `TitleBar` draws them on Windows",
            params: NO_PARAMS,
            build: |_, c| {
                let (view, items) = split_first(c);
                view.commands(items)
            },
        },
        Entry {
            name: "CommandMenu",
            kind: Primitive,
            params: const { &[p("title", ValueType::String, true, "the title of the menu")] },
            children: Many,
            doc: "a menu of the app in `.commands`, after the View menu; its lines are those of `Menu` (`Button`, `Toggle`, `Menu`, `Picker`, `Section`, `Divider`)",
            build: |p, c| views::CommandMenu(p.string("title").unwrap_or_default(), c),
        },
        Entry {
            name: "TextFormattingCommands",
            kind: Primitive,
            params: &[],
            children: None,
            doc: "the « Format » menu of rich text editors (Bold, Italic, Underline, Strikethrough), in `.commands`",
            build: |_, _| views::TextFormattingCommands().pop().expect("a menu"),
        },
        Entry {
            name: "CommandGroup",
            kind: Primitive,
            params: const {
                &[
                    p(
                        "replacing",
                        ValueType::Enum(&views::CommandGroupPlacement::NAMES),
                        false,
                        "the standard lines it replaces",
                    ),
                    p(
                        "before",
                        ValueType::Enum(&views::CommandGroupPlacement::NAMES),
                        false,
                        "the standard lines it goes before",
                    ),
                    p(
                        "after",
                        ValueType::Enum(&views::CommandGroupPlacement::NAMES),
                        false,
                        "the standard lines it goes after",
                    ),
                ]
            },
            children: Many,
            doc: "lines of `.commands` in a standard menu: `CommandGroup(after: .newItem) { … }`, `before:`, or `replacing:` (`replacing: .help` puts your own help)",
            build: |p, c| {
                let (position, placement) = [
                    (views::CommandGroupPosition::Replacing, "replacing"),
                    (views::CommandGroupPosition::Before, "before"),
                    (views::CommandGroupPosition::After, "after"),
                ]
                .into_iter()
                .find_map(|(pos, name)| {
                    p.enumeration(name)
                        .and_then(views::CommandGroupPlacement::from_name)
                        .map(|pl| (pos, pl))
                })
                .unwrap_or((
                    views::CommandGroupPosition::After,
                    views::CommandGroupPlacement::NewItem,
                ));
                views::CommandGroup(position, placement, c)
            },
        },
        Entry {
            name: "MenuBar",
            kind: Primitive,
            params: NO_PARAMS,
            children: None,
            doc: "the menus of `.commands` drawn by Veka as a bar of titles (`TitleBar` already shows it on Windows): a click opens a menu, Alt + its first letter or F10 too",
            build: |_, _| views::MenuBar(),
        },
        Entry {
            name: "ToolbarItem",
            kind: Primitive,
            params: const {
                &[p(
                    "placement",
                    ValueType::Enum(&views::ToolbarItemPlacement::NAMES),
                    false,
                    "`.navigation` at the start, `.principal` in the center, `.primaryAction` at the end",
                )]
            },
            children: Many,
            doc: "an item of `.toolbar` at its place (`ToolbarItem(placement: .primaryAction) { Button(\"New\") { … } }`)",
            build: |p, c| views::ToolbarItem(toolbar_placement(p), group(c)),
        },
        Entry {
            name: "ToolbarItemGroup",
            kind: Primitive,
            params: const {
                &[p(
                    "placement",
                    ValueType::Enum(&views::ToolbarItemPlacement::NAMES),
                    false,
                    "where the items go",
                )]
            },
            children: Many,
            doc: "several items of `.toolbar` side by side at the same place",
            build: |p, c| views::ToolbarItemGroup(toolbar_placement(p), c),
        },
        Entry {
            name: "accessibilityLabel",
            kind: Modifier,
            children: One,
            doc: "what a screen reader says for the view instead of its content: name an icon-only button by its action",
            params: const { &[p("label", ValueType::String, true, "the label, as said")] },
            build: |p, c| one(c).accessibility_label(p.string("label").unwrap_or_default()),
        },
        Entry {
            name: "accessibilityHint",
            kind: Modifier,
            children: One,
            doc: "what using the view does, said after its label (\"Moves the file to the Trash\")",
            params: const { &[p("hint", ValueType::String, true, "the hint, as said")] },
            build: |p, c| one(c).accessibility_hint(p.string("hint").unwrap_or_default()),
        },
        Entry {
            name: "accessibilityValue",
            kind: Modifier,
            children: One,
            doc: "the value a screen reader says after the label (\"50 %\"), when the view's own does not say it well",
            params: const { &[p("value", ValueType::String, true, "the value, as said")] },
            build: |p, c| one(c).accessibility_value(p.string("value").unwrap_or_default()),
        },
        Entry {
            name: "accessibilityAddTraits",
            kind: Modifier,
            children: One,
            doc: "adds a trait to what the view says it is (`.isHeader` on a title, `.isButton`…)",
            params: const {
                &[p(
                    "traits",
                    ValueType::Enum(ACCESSIBILITY_TRAITS),
                    true,
                    "the trait",
                )]
            },
            build: |p, c| one(c).accessibility_add_traits(access_traits(p)),
        },
        Entry {
            name: "accessibilityRemoveTraits",
            kind: Modifier,
            children: One,
            doc: "removes a trait from what the view says it is",
            params: const {
                &[p(
                    "traits",
                    ValueType::Enum(ACCESSIBILITY_TRAITS),
                    true,
                    "the trait",
                )]
            },
            build: |p, c| one(c).accessibility_remove_traits(access_traits(p)),
        },
        Entry {
            name: "accessibilityHidden",
            kind: Modifier,
            children: One,
            doc: "hides the view and what it holds from screen readers (a decoration)",
            params: const { &[p("hidden", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).accessibility_hidden(p.bool("hidden").unwrap_or(true)),
        },
        Entry {
            name: "accessibilityElement",
            kind: Modifier,
            children: One,
            doc: "makes the view one element for screen readers: `.combine` reads its texts in one go, `.contain` keeps them inside, `.ignore` says only its label",
            params: const {
                &[p(
                    "children",
                    ValueType::Enum(ACCESSIBILITY_CHILDREN),
                    false,
                    "what becomes of the views inside (`.ignore` by default)",
                )]
            },
            build: |p, c| {
                let b = p
                    .enumeration("children")
                    .and_then(views::AccessibilityChildBehavior::from_name)
                    .unwrap_or_default();
                one(c).accessibility_element(b)
            },
        },
        Entry {
            name: "accessibilityAction",
            kind: Modifier,
            children: One,
            doc: "an action a screen reader offers for the view in its menu (\"Delete\", \"Reply\")",
            params: const {
                &[
                    p("named", ValueType::String, true, "its name, as said"),
                    p("action", ValueType::Action, true, "what it does"),
                ]
            },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                one(c).accessibility_action(p.string("named").unwrap_or_default(), move || a.call())
            },
        },
        Entry {
            name: "accessibilitySortPriority",
            kind: Modifier,
            children: One,
            doc: "the order in which screen readers go through views of the same container: the higher first",
            params: const { &[p("priority", ValueType::Number, true, "0 by default")] },
            build: |p, c| one(c).accessibility_sort_priority(p.number("priority").unwrap_or(0.0) as f64),
        },
        Entry {
            name: "accessibilityHeading",
            kind: Modifier,
            children: One,
            doc: "makes the view a heading of this level (`.h1` for the title of the window)",
            params: const {
                &[p(
                    "level",
                    ValueType::Enum(ACCESSIBILITY_HEADINGS),
                    true,
                    "the level",
                )]
            },
            build: |p, c| {
                let level = p
                    .enumeration("level")
                    .and_then(views::AccessibilityHeadingLevel::from_name)
                    .unwrap_or(views::AccessibilityHeadingLevel::Unspecified);
                one(c).accessibility_heading(level)
            },
        },
        Entry {
            name: "accessibilityIdentifier",
            kind: Modifier,
            children: One,
            doc: "a name for tests and automation, never said",
            params: const { &[p("identifier", ValueType::String, true, "the identifier")] },
            build: |p, c| one(c).accessibility_identifier(p.string("identifier").unwrap_or_default()),
        },
        Entry {
            name: "accessibilityFocused",
            kind: Modifier,
            children: One,
            doc: "a boolean state true while the screen reader is on the view; setting it to true moves it there",
            params: const { &[p("focused", ValueType::Binding, true, "the state (`$onIt`)")] },
            build: |p, c| one(c).accessibility_focused(bool_bind_named(p, "focused")),
        },
        Entry {
            name: "navigationTitle",
            kind: Modifier,
            children: One,
            doc: "the title of the view in the toolbar around it (in a `NavigationStack`, the page on top)",
            params: const { &[p("title", ValueType::String, true, "the title")] },
            build: |p, c| one(c).navigation_title(p.string("title").unwrap_or_default()),
        },
        Entry {
            name: "NavigationStack",
            kind: Primitive,
            params: const {
                &[p(
                    "path",
                    ValueType::Binding,
                    false,
                    "a list state (`$path`) that keeps the values of the pages",
                )]
            },
            children: Many,
            doc: "a stack of pages: a `NavigationLink(\"Title\", value: v)` shows the page of `v` given by `.navigationDestination(for: String.self) { v in … }`; the back button of the toolbar, ⌘[ or Alt+← goes back",
            build: |p, c| match p.binding("path") {
                Some(b) => views::navigation_stack(path_access(b.clone()), group(c)),
                Option::None => views::NavigationStack(group(c)),
            },
        },
        Entry {
            name: "NavigationLink",
            kind: Primitive,
            params: const {
                &[
                    p("title", ValueType::String, false, "the text of the row"),
                    p("value", ValueType::Any, true, "the value of the page it shows"),
                ]
            },
            children: Many,
            doc: "a row that shows the page of `value` in the `NavigationStack` around; its views (if any) are its label",
            build: |p, c| {
                let label = if c.is_empty() {
                    views::Text(p.string("title").unwrap_or_default())
                } else {
                    group(c)
                };
                let value = p.get("value").cloned().unwrap_or(Value::Bool(false));
                views::navigation_link(label, Rc::new(value))
            },
        },
        Entry {
            name: "NavigationSplitView",
            kind: Primitive,
            params: const {
                &[
                    p(
                        "columnVisibility",
                        ValueType::Binding,
                        false,
                        "a text state: `\"all\"`, `\"doubleColumn\"`, `\"detailOnly\"`",
                    ),
                    p(
                        "sidebarToggle",
                        ValueType::Bool,
                        false,
                        "`false`: no sidebar button in the toolbar, for a split view inside another one",
                    ),
                ]
            },
            children: Many,
            doc: "columns side by side: its views are the sidebar and the detail, or the sidebar, the content and the detail; a button of the toolbar hides the sidebar",
            build: |p, mut c| {
                if c.len() < 2 {
                    return views::Text("NavigationSplitView: a sidebar and a detail");
                }
                let detail = c.pop().expect("two views");
                let content = (c.len() > 1).then(|| c.pop().expect("three views"));
                let mut v = views::NavigationSplitView(group(c), detail);
                if let Some(content) = content {
                    v = v.content(content);
                }
                v = v.sidebar_toggle(p.bool("sidebarToggle") != Some(false));
                if let Some(b) = p.binding("columnVisibility") {
                    let (get, set) = (b.get.clone(), b.set.clone());
                    v = v.column_visibility(views::Bind::new(
                        move || match get() {
                            Value::String(s) | Value::Enum(s) => {
                                views::NavigationSplitViewVisibility::from_name(&s).unwrap_or_default()
                            }
                            _ => views::NavigationSplitViewVisibility::Automatic,
                        },
                        move |v: views::NavigationSplitViewVisibility| {
                            let name = views::NavigationSplitViewVisibility::NAMES[v as usize];
                            set(Value::String(Rc::from(name)))
                        },
                    ));
                }
                crate::View::into_element(v)
            },
        },
        Entry {
            name: "navigationSplitViewColumnWidth",
            kind: Modifier,
            children: One,
            doc: "the width of a column of a `NavigationSplitView`",
            params: const {
                &[
                    p("min", ValueType::Number, true, "the smallest width"),
                    p("ideal", ValueType::Number, true, "the width at first"),
                    p("max", ValueType::Number, true, "the largest width"),
                ]
            },
            build: |p, c| {
                let n = |k| p.number(k).unwrap_or(0.0);
                one(c).navigation_split_view_column_width(n("min"), n("ideal"), n("max"))
            },
        },
        Entry {
            name: "searchable",
            kind: Modifier,
            children: One,
            doc: "a search field for a text state, in the toolbar (or `placement: .sidebar` at the top of the view); ⌘F goes to it",
            params: const {
                &[
                    p("text", ValueType::Binding, true, "the text state (`$query`)"),
                    p(
                        "placement",
                        ValueType::Enum(&views::SearchFieldPlacement::NAMES),
                        false,
                        "where the field goes",
                    ),
                    p(
                        "prompt",
                        ValueType::String,
                        false,
                        "the text shown while it is empty",
                    ),
                ]
            },
            build: |p, c| {
                let b = p.binding("text").expect("checked by the schema").clone();
                let (get, set) = (b.get.clone(), b.set.clone());
                let text = views::Bind::new(
                    move || match get() {
                        Value::String(s) => s.to_string(),
                        _ => String::new(),
                    },
                    move |t: String| set(Value::String(Rc::from(t))),
                );
                let placement = p
                    .enumeration("placement")
                    .and_then(views::SearchFieldPlacement::from_name)
                    .unwrap_or_default();
                one(c).searchable(text, placement, p.string("prompt").unwrap_or("Search"))
            },
        },
        Entry {
            name: "searchSuggestions",
            kind: Modifier,
            children: Many,
            doc: "suggestions under the search field of the `.searchable` around while one types (`.searchSuggestions { Text(\"Waves\").searchCompletion(\"Waves\") }`)",
            params: NO_PARAMS,
            build: |_, c| {
                let (view, items) = split_first(c);
                view.search_suggestions(items)
            },
        },
        Entry {
            name: "searchCompletion",
            kind: Modifier,
            children: One,
            doc: "the text a search suggestion puts in the field",
            params: const { &[p("text", ValueType::String, true, "the text")] },
            build: |p, c| one(c).search_completion(p.string("text").unwrap_or_default()),
        },
        Entry {
            name: "sheet",
            kind: Modifier,
            children: Many,
            doc: "a modal sheet in the middle of the window while the state is true (`.sheet(isPresented: $open) { … }`); Escape closes it",
            params: const {
                &[p(
                    "isPresented",
                    ValueType::Binding,
                    true,
                    "the bound state (`$open`)",
                )]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                view.sheet(bool_bind(p), group(items))
            },
        },
        Entry {
            name: "inspector",
            kind: Modifier,
            children: Many,
            doc: "a panel on the trailing side while the state is true (`.inspector(isPresented: $open) { … }`), for the details of the selection",
            params: const {
                &[p(
                    "isPresented",
                    ValueType::Binding,
                    true,
                    "bound state (`$open`)",
                )]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                view.inspector(bool_bind(p), group(items))
            },
        },
        Entry {
            name: "TipView",
            kind: Primitive,
            children: None,
            doc: "a tip in the page, as TipKit's: `TipView(id: \"fav\", title: \"Favorites\", message: \"Keep it at hand\", image: \"star\", event: \"opened\", count: 3)`; nothing once closed or invalidated (`invalidateTip(\"fav\")`)",
            params: TIP_PARAMS,
            build: |p, _| views::TipView(tip_from(p)),
        },
        Entry {
            name: "popoverTip",
            kind: Modifier,
            children: One,
            doc: "a tip in a popover on the view: `.popoverTip(id: \"share\", title: \"Share it\")`",
            params: TIP_PARAMS,
            build: |p, c| one(c).popover_tip(tip_from(p)),
        },
        Entry {
            name: "colorEffect",
            kind: Modifier,
            children: One,
            doc: "a WGSL shader that changes the color of each pixel: `.colorEffect(source(\"tint.wgsl\"), args: [0.5, #FF0000])`, the file holding `fn effect(position: vec2f, color: vec4f, …) -> vec4f`",
            params: SHADER_PARAMS,
            build: |p, c| one(c).color_effect(shader_from(p)),
        },
        Entry {
            name: "distortionEffect",
            kind: Modifier,
            children: One,
            doc: "a WGSL shader that moves the pixels: `.distortionEffect(source(\"wave.wgsl\"), args: [time], maxSampleOffset: 8)`, the file holding `fn effect(position: vec2f, …) -> vec2f`",
            params: SHADER_PARAMS_OFFSET,
            build: |p, c| one(c).distortion_effect(shader_from(p), sample_offset(p)),
        },
        Entry {
            name: "layerEffect",
            kind: Modifier,
            children: One,
            doc: "like `colorEffect`, where the shader also reads the view around the pixel with `layer(position)`",
            params: SHADER_PARAMS_OFFSET,
            build: |p, c| one(c).layer_effect(shader_from(p), sample_offset(p)),
        },
        Entry {
            name: "popover",
            kind: Modifier,
            children: Many,
            doc: "a popover under the view while the state is true (`.popover(isPresented: $open) { … }`); a click outside closes it",
            params: const {
                &[p(
                    "isPresented",
                    ValueType::Binding,
                    true,
                    "the bound state (`$open`)",
                )]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                view.popover(bool_bind(p), group(items))
            },
        },
        Entry {
            name: "ColorPicker",
            kind: Primitive,
            params: const {
                &[
                    p("title", ValueType::String, true, "label"),
                    p(
                        "selection",
                        ValueType::Binding,
                        true,
                        "the bound state (`$color`): a color (`rgb(0.2, 0.5, 1)`)",
                    ),
                    p(
                        "supportsOpacity",
                        ValueType::Bool,
                        false,
                        "with an opacity slider (by default)",
                    ),
                    p(
                        "channelRange",
                        ValueType::Enum(CHANNEL_RANGES),
                        false,
                        "the typed numbers: `.byte` (0 to 255, by default) or `.unit` (0 to 1)",
                    ),
                    p(
                        "inline",
                        ValueType::Bool,
                        false,
                        "the R, G, B, A fields in the row, next to the swatch (inspector)",
                    ),
                ]
            },
            children: None,
            doc: "a label and a swatch; a click opens ready-made colors and the R, G, B sliders (`ColorPicker(\"Background\", selection: $background)`)",
            build: |p, _| {
                let b = p.binding("selection").expect("checked by the schema");
                let (get, set) = (b.get.clone(), b.set.clone());
                let bind = views::Bind::new(
                    move || match get() {
                        Value::Color(c) => c,
                        _ => Color::Black,
                    },
                    move |c| set(Value::Color(c)),
                );
                let v = views::ColorPicker(p.string("title").unwrap_or_default(), bind)
                    .supports_opacity(p.bool("supportsOpacity").unwrap_or(true))
                    .channel_range(match p.enumeration("channelRange") {
                        Some("unit") => views::ChannelRange::Unit,
                        _ => views::ChannelRange::Byte,
                    })
                    .inline_components(p.bool("inline").unwrap_or(false));
                crate::View::into_element(v)
            },
        },
        Entry {
            name: "Chart",
            kind: Primitive,
            params: const {
                &[
                    p(
                        "values",
                        ValueType::Any,
                        true,
                        "the values, from left to right (`[16.1, 16.9, 33.0]`)",
                    ),
                    p("color", ValueType::Paint, false, "color of the line (blue)"),
                    p("area", ValueType::Bool, false, "fills the area under the line"),
                    p(
                        "rule",
                        ValueType::Number,
                        false,
                        "a horizontal reference line at this value",
                    ),
                    p(
                        "ruleColor",
                        ValueType::Paint,
                        false,
                        "color of the reference line (green)",
                    ),
                    p(
                        "min",
                        ValueType::Number,
                        false,
                        "value at the bottom (0 by default)",
                    ),
                    p(
                        "max",
                        ValueType::Number,
                        false,
                        "value at the top (a little above the maximum)",
                    ),
                    p(
                        "grid",
                        ValueType::Number,
                        false,
                        "intervals of the grid (4; 0 for none)",
                    ),
                    p(
                        "labels",
                        ValueType::Bool,
                        false,
                        "the values of the grid on the left (yes)",
                    ),
                    p("lineWidth", ValueType::Number, false, "thickness of the line (2)"),
                    p(
                        "selection",
                        ValueType::Binding,
                        false,
                        "the sample under the pointer (`$hovered`, a whole number, -1 for none)",
                    ),
                    p(
                        "tooltip",
                        ValueType::Bool,
                        false,
                        "marks the hovered sample with its values (yes)",
                    ),
                ]
            },
            children: None,
            doc: "a curve of values, with its grid and the tooltip of the hovered point (`Chart(values: times, rule: 16.7, area: true)`)",
            build: |p, _| {
                let values: Vec<f32> = match p.get("values") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|v| value_number(v).map_or(f32::NAN, |n| n as f32))
                        .collect(),
                    _ => Vec::new(),
                };
                let mut c = views::Chart(values);
                if let Some(paint) = p.paint("color") {
                    c = c.color(paint);
                }
                if let Some(y) = p.number("rule") {
                    c = c.rule(
                        y,
                        p.paint("ruleColor")
                            .unwrap_or_else(|| veka_colora::Token::Green.into()),
                    );
                }
                if p.number("min").is_some() || p.number("max").is_some() {
                    let (lo, hi) = c.range();
                    c = c.y_range(p.number("min").unwrap_or(lo), p.number("max").unwrap_or(hi));
                }
                if let Some(g) = p.number("grid") {
                    c = c.grid(g.max(0.0) as u32);
                }
                if let Some(w) = p.number("lineWidth") {
                    c = c.line_width(w);
                }
                if let Some(b) = p.binding("selection") {
                    let n = number_bind(b);
                    c = c.x_selection(views::Bind::new(
                        move || {
                            let v = (n.get)();
                            (v >= 0.0).then_some(v as usize)
                        },
                        move |i: Option<usize>| (n.set)(i.map_or(-1.0, |i| i as f64)),
                    ));
                }
                let c = c
                    .area(p.bool("area").unwrap_or(false))
                    .labels(p.bool("labels").unwrap_or(true))
                    .hover_tooltip(p.bool("tooltip").unwrap_or(true));
                crate::View::into_element(c)
            },
        },
        Entry {
            name: "resizable",
            kind: Modifier,
            children: One,
            doc: "the image takes the offered room (stretched)",
            params: NO_PARAMS,
            build: |_, c| one(c).resizable(),
        },
        Entry {
            name: "scaledToFit",
            kind: Modifier,
            children: One,
            doc: "the image takes the offered room keeping its proportions, all visible",
            params: NO_PARAMS,
            build: |_, c| one(c).scaled_to_fit(),
        },
        Entry {
            name: "scaledToFill",
            kind: Modifier,
            children: One,
            doc: "the image fills the offered room keeping its proportions (it is cropped)",
            params: NO_PARAMS,
            build: |_, c| one(c).scaled_to_fill(),
        },
        Entry {
            name: "interpolation",
            kind: Modifier,
            children: One,
            doc: "how an image's pixels are sampled at another size: `.none` (sharp pixels), `.low` / `.medium` / `.high` (smoothed, the default), `.auto` (smoothed when reduced, sharp at 100 % or more)",
            params: const {
                &[p(
                    "quality",
                    ValueType::Enum(INTERPOLATIONS),
                    true,
                    "`none`, `low`, `medium`, `high` or `auto`",
                )]
            },
            build: |p, c| {
                let filter = match p.enumeration("quality") {
                    Some("none") => views::ImageFilter::Nearest,
                    Some("auto") => views::ImageFilter::Auto,
                    _ => views::ImageFilter::Linear,
                };
                one(c).interpolation(filter)
            },
        },
        Entry {
            name: "aspectRatio",
            kind: Modifier,
            children: One,
            doc: "keeps the proportions of a resized image: `.aspectRatio(contentMode: .fit)`",
            params: const {
                &[p(
                    "contentMode",
                    ValueType::Enum(CONTENT_MODES),
                    true,
                    "`fit` or `fill`",
                )]
            },
            build: |p, c| {
                let mode = match p.enumeration("contentMode") {
                    Some("fill") => views::ContentMode::Fill,
                    _ => views::ContentMode::Fit,
                };
                one(c).resizable().aspect_ratio(mode)
            },
        },
        Entry {
            name: "ZStack",
            kind: Primitive,
            params: STACK_PARAMS,
            children: Many,
            doc: "children on top of each other",
            build: |p, c| stack(Axis::Depth, p, c),
        },
        Entry {
            name: "Spacer",
            kind: Primitive,
            children: None,
            doc: "flexible space",
            params: const { &[p("minLength", ValueType::Number, false, "smallest length")] },
            build: |p, _| {
                Element::new(
                    Spacer {
                        min_length: p.number("minLength").unwrap_or(DEFAULT_SPACER_MIN),
                    },
                    vec![],
                )
            },
        },
        Entry {
            name: "Text",
            kind: Primitive,
            children: None,
            doc: "a text; a string written as is is read as Markdown (`**bold**`, `*italic*`, `~~struck~~`, `` `code` ``, `[link](url)`), as in SwiftUI",
            params: const {
                &[
                    p("content", ValueType::String, false, "the text, in Markdown"),
                    p(
                        "verbatim",
                        ValueType::String,
                        false,
                        "the text as is (a computed value goes in unchanged)",
                    ),
                ]
            },
            build: |p, _| match (p.string("content"), p.string("verbatim")) {
                (Some(md), _) => views::Text(views::AttributedString::markdown(
                    &crate::localization::localized(md.to_string()),
                )),
                (Option::None, v) => views::Text(crate::Verbatim(v.unwrap_or_default())),
            },
        },
        Entry {
            name: "SystemImage",
            kind: Primitive,
            children: None,
            doc: "a symbol by its name, as `Image(systemName:)` (`star.fill`, `wifi`…)",
            params: const {
                &[
                    p("name", ValueType::String, true, "the symbol's name"),
                    p(
                        "variableValue",
                        ValueType::Number,
                        false,
                        "how much of its variable layers show, 0 to 1",
                    ),
                ]
            },
            build: |p, _| {
                let image = views::SystemImage(p.string("name").unwrap_or_default());
                if let Some(v) = p.number("variableValue") {
                    image.variable_value(v)
                } else {
                    image
                }
            },
        },
        Entry {
            name: "SymbolTile",
            kind: Primitive,
            children: None,
            doc: "a white symbol on a rounded tile of a color, as the icons of a settings list",
            params: const {
                &[
                    p("systemImage", ValueType::String, true, "the symbol's name"),
                    p("color", ValueType::Paint, true, "the tile's color"),
                ]
            },
            build: |p, _| {
                views::SymbolTile(
                    p.string("systemImage").unwrap_or_default(),
                    p.paint("color")
                        .unwrap_or_else(|| veka_colora::Token::Accent.into()),
                )
            },
        },
        Entry {
            name: "ActionRow",
            kind: Primitive,
            children: Many,
            doc: "the buttons of a sheet or a form, trailing and in the Veka order: cancel on the left, the primary action on the right",
            params: NO_PARAMS,
            build: |_, c| views::ActionRow(c),
        },
        Entry {
            name: "ContentUnavailableView",
            kind: Primitive,
            children: Many,
            doc: "an empty state: a large symbol, a title, a description and, as children, its buttons",
            params: const {
                &[
                    p(
                        "title",
                        ValueType::String,
                        false,
                        "the title (`No Results` with `search:`)",
                    ),
                    p("systemImage", ValueType::String, false, "the symbol's name"),
                    p("description", ValueType::String, false, "what to do next"),
                    p(
                        "search",
                        ValueType::String,
                        false,
                        "no results for this text, as `.search(text:)`",
                    ),
                ]
            },
            build: |p, c| {
                let v = match p.string("search") {
                    Some(t) => views::ContentUnavailableView::search(t),
                    Option::None => views::ContentUnavailableView::new(
                        p.string("title").unwrap_or_default(),
                        p.string("systemImage").unwrap_or("questionmark.circle"),
                    ),
                };
                let v = match p.string("description") {
                    Some(d) => v.description(d),
                    Option::None => v,
                };
                v.actions(c).into_element()
            },
        },
        Entry {
            name: "Label",
            kind: Primitive,
            children: None,
            doc: "a symbol and a title, as `Label(_:systemImage:)`",
            params: const {
                &[
                    p("title", ValueType::String, true, "the title"),
                    p("systemImage", ValueType::String, true, "the symbol's name"),
                ]
            },
            build: |p, _| {
                views::Label(
                    p.string("title").unwrap_or_default(),
                    p.string("systemImage").unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "Rectangle",
            kind: Primitive,
            params: NO_PARAMS,
            children: None,
            doc: "rectangle",
            build: |_, _| views::Rectangle(),
        },
        Entry {
            name: "RoundedRectangle",
            kind: Primitive,
            children: None,
            doc: "a rectangle with rounded corners",
            params: const { &[p("cornerRadius", ValueType::Number, true, "corner radius")] },
            build: |p, _| views::RoundedRectangle(p.corner("cornerRadius")),
        },
        Entry {
            name: "Capsule",
            kind: Primitive,
            params: NO_PARAMS,
            children: None,
            doc: "capsule",
            build: |_, _| views::Capsule(),
        },
        Entry {
            name: "Circle",
            kind: Primitive,
            params: NO_PARAMS,
            children: None,
            doc: "a circle",
            build: |_, _| views::Circle(),
        },
        Entry {
            name: "Ellipse",
            kind: Primitive,
            params: NO_PARAMS,
            children: None,
            doc: "ellipse",
            build: |_, _| views::Ellipse(),
        },
        Entry {
            name: "Button",
            kind: Primitive,
            children: Many,
            doc: "a button: `Button(\"Save\") { … }`, or with its own drawing `Button { … } label: { … }`",
            params: const {
                &[
                    p("title", ValueType::String, false, "label"),
                    p(
                        "role",
                        ValueType::Enum(&views::ButtonRole::NAMES),
                        false,
                        "`.cancel`, `.destructive` (red) or `.primary` (the main action, prominent), read by `.alert`, `.confirmationDialog` and `ActionRow`",
                    ),
                    p("action", ValueType::Action, true, "action on click"),
                    p(
                        "systemImage",
                        ValueType::String,
                        false,
                        "a symbol before the title, as `Button(\"Back\", systemImage: \"chevron.left\")`; `.labelStyle(.iconOnly)` shows it alone",
                    ),
                ]
            },
            build: |p, c| {
                let action = p.action("action").expect("checked by the schema");
                let label = match (p.string("title"), p.string("systemImage")) {
                    (Some(t), Some(symbol)) => views::Label(t, symbol),
                    (Some(t), Option::None) => views::Text(t),
                    (Option::None, _) => c.into_iter().next().unwrap_or_else(|| views::Text("")),
                };
                let b = Element::new(views::ButtonPrim { action }, vec![label]);
                match p.enumeration("role").and_then(views::ButtonRole::from_name) {
                    Some(r) if r != views::ButtonRole::None => b.role(r),
                    _ => b,
                }
            },
        },
        Entry {
            name: "TextField",
            kind: Primitive,
            children: None,
            doc: "a one-line text field bound to a state (`TextField(\"Name\", text: $name)`)",
            params: const {
                &[
                    p(
                        "placeholder",
                        ValueType::String,
                        false,
                        "text shown while the field is empty",
                    ),
                    p(
                        "text",
                        ValueType::Binding,
                        false,
                        "the bound text state (`$name`)",
                    ),
                    p(
                        "value",
                        ValueType::Binding,
                        false,
                        "or a number state (`$width`), written when editing ends",
                    ),
                    p(
                        "format",
                        ValueType::Enum(NUMBER_FORMATS),
                        false,
                        "with `value:`: `.number` (by default), `.percent` or `.integer`",
                    ),
                    p(
                        "precision",
                        ValueType::Number,
                        false,
                        "with `value:`: digits after the decimal point",
                    ),
                    p(
                        "in",
                        ValueType::Any,
                        false,
                        "with `value:`: the allowed values (`0...100`)",
                    ),
                    p(
                        "dragStep",
                        ValueType::Number,
                        false,
                        "with `value:`: dragging on the field changes the value by this much per point (a click to type)",
                    ),
                ]
            },
            build: |p, _| {
                if p.binding("value").is_some() {
                    number_field(p)
                } else {
                    text_field(p, false, false)
                }
            },
        },
        Entry {
            name: "SecureField",
            kind: Primitive,
            children: None,
            doc: "a password field: dots instead of characters, without copying",
            params: const {
                &[
                    p(
                        "placeholder",
                        ValueType::String,
                        false,
                        "text shown while the field is empty",
                    ),
                    p("text", ValueType::Binding, true, "the bound state (`$password`)"),
                ]
            },
            build: |p, _| text_field(p, true, false),
        },
        Entry {
            name: "TextEditor",
            kind: Primitive,
            children: None,
            doc: "text on several lines bound to a state (`TextEditor(text: $notes)`): Return starts a new line, lines wrap at the width, and the view scrolls to follow the cursor",
            params: const {
                &[
                    p("text", ValueType::Binding, true, "the bound state (`$notes`)"),
                    p(
                        "markdown",
                        ValueType::Bool,
                        false,
                        "the text is Markdown, shown with its styles: ⌘B and ⌘I change them",
                    ),
                ]
            },
            build: |p, _| {
                if p.bool("markdown") == Some(true) {
                    markdown_editor(p)
                } else {
                    text_field(p, false, true)
                }
            },
        },
        Entry {
            name: "ScrollView",
            kind: Primitive,
            children: Many,
            doc: "a scrolling view: `.vertical` (by default), `.horizontal` or `[.horizontal, .vertical]`",
            params: const {
                &[
                    p("axes", ValueType::Any, false, "the axes that scroll"),
                    p(
                        "showsIndicators",
                        ValueType::Bool,
                        false,
                        "scroll bars (true by default)",
                    ),
                ]
            },
            build: |p, c| {
                let axes = axes_param(p, "axes", views::ScrollAxes::VERTICAL);
                // Plusieurs enfants : une pile dans le sens du défilement, comme SwiftUI.
                let content = if c.len() == 1 {
                    one(c)
                } else {
                    let axis = if axes.vertical {
                        Axis::Vertical
                    } else {
                        Axis::Horizontal
                    };
                    Element::new(
                        Stack {
                            axis,
                            spacing: DEFAULT_SPACING,
                            alignment: Alignment::Center,
                        },
                        c,
                    )
                };
                let sv = views::scroll_view(axes, content);
                if p.bool("showsIndicators") == Some(false) {
                    sv.scroll_indicators(views::ScrollIndicators::Hidden)
                } else {
                    sv
                }
            },
        },
        // --- Modifiers ---
        Entry {
            name: "cornerRadius",
            kind: Modifier,
            children: One,
            doc: "Clip to a radius in points or .small, .medium, .large, .capsule or .concentric.",
            params: const { &[p("radius", ValueType::Number, true, "Corner radius or token")] },
            build: |p, c| one(c).corner_radius(p.corner("radius")),
        },
        Entry {
            name: "numeric",
            kind: Modifier,
            children: One,
            doc: "Use fixed-width digits for numeric columns.",
            params: NO_PARAMS,
            build: |_, c| one(c).numeric(),
        },
        Entry {
            name: "padding",
            kind: Modifier,
            children: One,
            doc: "margins",
            params: const {
                &[
                    p("all", ValueType::Number, false, "the four sides"),
                    p("horizontal", ValueType::Number, false, "left and right"),
                    p("vertical", ValueType::Number, false, "top and bottom"),
                ]
            },
            build: |p, c| {
                let all = p.gap("all").unwrap_or(crate::Gap::Points(0.));
                one(c).padding_hv(
                    p.gap("horizontal").unwrap_or(all),
                    p.gap("vertical").unwrap_or(all),
                )
            },
        },
        Entry {
            name: "frame",
            kind: Modifier,
            children: One,
            doc: "fixed size",
            params: const {
                &[
                    p("width", ValueType::Number, false, "width"),
                    p("height", ValueType::Number, false, "height"),
                    p("minWidth", ValueType::Number, false, "smallest width"),
                    p("idealWidth", ValueType::Number, false, "ideal width"),
                    p(
                        "maxWidth",
                        ValueType::Number,
                        false,
                        "largest width (`.infinity`: all the room)",
                    ),
                    p("minHeight", ValueType::Number, false, "smallest height"),
                    p("idealHeight", ValueType::Number, false, "ideal height"),
                    p(
                        "maxHeight",
                        ValueType::Number,
                        false,
                        "largest height (`.infinity`: all the room)",
                    ),
                    p(
                        "alignment",
                        ValueType::Enum(ALIGNMENTS_2D),
                        false,
                        "alignment of the content (`.topLeading`, `.bottom`…)",
                    ),
                ]
            },
            build: |p, c| {
                let mut e = one(c);
                if p.number("width").is_some() || p.number("height").is_some() {
                    e = e.wrap(crate::layout::Frame {
                        width: p.number("width"),
                        height: p.number("height"),
                        alignment: alignment_2d(p),
                    });
                }
                let flex = |min, ideal, max| crate::layout::Flex {
                    min: p.number(min),
                    ideal: p.number(ideal),
                    max: p.number(max),
                };
                let (width, height) = (
                    flex("minWidth", "idealWidth", "maxWidth"),
                    flex("minHeight", "idealHeight", "maxHeight"),
                );
                if width != crate::layout::Flex::default() || height != crate::layout::Flex::default() {
                    e = e.wrap(crate::layout::FlexFrame {
                        width,
                        height,
                        alignment: alignment_2d(p),
                    });
                }
                e
            },
        },
        Entry {
            name: "fill",
            kind: Modifier,
            children: One,
            doc: "fill of a shape",
            params: const {
                &[p(
                    "paint",
                    ValueType::Paint,
                    true,
                    "a color, a token or a gradient",
                )]
            },
            build: |p, c| one(c).fill(p.paint("paint").unwrap_or_default()),
        },
        Entry {
            name: "stroke",
            kind: Modifier,
            children: One,
            doc: "outline of a shape",
            params: const {
                &[
                    p("paint", ValueType::Paint, true, "a color, a token or a gradient"),
                    p("lineWidth", ValueType::Number, false, "thickness"),
                ]
            },
            build: |p, c| {
                one(c).stroke(
                    p.paint("paint").unwrap_or_default(),
                    p.number("lineWidth").unwrap_or(1.0),
                )
            },
        },
        Entry {
            name: "foregroundColor",
            kind: Modifier,
            children: One,
            doc: "color of the text and shapes",
            params: const {
                &[p(
                    "paint",
                    ValueType::Paint,
                    true,
                    "a color, a token or a gradient",
                )]
            },
            build: |p, c| one(c).foreground(p.paint("paint").unwrap_or_default()),
        },
        Entry {
            name: "foregroundStyle",
            kind: Modifier,
            children: One,
            doc: "the foreground style; two or three for the layers of palette symbols",
            params: const {
                &[
                    p("primary", ValueType::Paint, true, "color, token or gradient"),
                    p("secondary", ValueType::Paint, false, "secondary layers (palette)"),
                    p("tertiary", ValueType::Paint, false, "tertiary layers (palette)"),
                ]
            },
            build: |p, c| {
                let primary = p.paint("primary").unwrap_or_default();
                match (p.paint("secondary"), p.paint("tertiary")) {
                    (Some(s), Some(t)) => one(c).foreground_style3(primary, s, t),
                    (Some(s), Option::None) => one(c).foreground_style2(primary, s),
                    _ => one(c).foreground_style(primary),
                }
            },
        },
        Entry {
            name: "symbolVariant",
            kind: Modifier,
            children: One,
            doc: "variants added to the symbols (`.fill`, `.circle.fill`, `.slash`…)",
            params: const { &[p("variant", ValueType::Enum(SYMBOL_VARIANTS), true, "variants")] },
            build: |p, c| {
                one(c).symbol_variant(
                    p.enumeration("variant")
                        .and_then(views::SymbolVariants::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "symbolRenderingMode",
            kind: Modifier,
            children: One,
            doc: "how the layers of symbols are colored",
            params: const { &[p("mode", ValueType::Enum(SYMBOL_RENDERING_MODES), true, "mode")] },
            build: |p, c| {
                one(c).symbol_rendering_mode(
                    p.enumeration("mode")
                        .and_then(views::SymbolRenderingMode::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "symbolColorRenderingMode",
            kind: Modifier,
            children: One,
            doc: "flat colors or gradients for symbols",
            params: const { &[p("mode", ValueType::Enum(&["flat", "gradient"]), true, "mode")] },
            build: |p, c| {
                one(c).symbol_color_rendering_mode(
                    p.enumeration("mode")
                        .and_then(views::SymbolColorRenderingMode::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "symbolVariableValueMode",
            kind: Modifier,
            children: One,
            doc: "how a variable value shows: layers that light up or draw themselves",
            params: const { &[p("mode", ValueType::Enum(&["color", "draw"]), true, "mode")] },
            build: |p, c| {
                one(c).symbol_variable_value_mode(
                    p.enumeration("mode")
                        .and_then(views::SymbolVariableValueMode::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "symbolEffect",
            kind: Modifier,
            children: One,
            doc: "an effect on the symbols: always, while `isActive` is true, or once each time `value` changes (`.symbolEffect(.bounce, value: count)`, `.symbolEffect(.variableColor.iterative, isActive: loading)`)",
            params: const {
                &[
                    p(
                        "effect",
                        ValueType::Enum(views::SymbolEffect::NAMES),
                        true,
                        "the effect (`.bounce.down`, `.pulse`, `.variableColor.iterative.reversing`, `.wiggle.clockwise`, `.rotate.byLayer`, `.breathe`, `.drawOn`…)",
                    ),
                    p(
                        "value",
                        ValueType::Any,
                        false,
                        "plays once each time this value changes",
                    ),
                    p(
                        "isActive",
                        ValueType::Bool,
                        false,
                        "plays, or applies, while true",
                    ),
                    p("speed", ValueType::Number, false, "how fast (1)"),
                    p("repeatCount", ValueType::Number, false, "how many times it plays"),
                    p("repeating", ValueType::Bool, false, "plays again and again"),
                    p("delay", ValueType::Number, false, "seconds between two plays"),
                ]
            },
            build: |p, c| {
                let effect = p
                    .enumeration("effect")
                    .and_then(views::SymbolEffect::from_name)
                    .unwrap_or_else(views::SymbolEffect::bounce);
                let mut options = views::SymbolEffectOptions::default();
                if let Some(speed) = p.number("speed") {
                    options = options.speed(speed);
                }
                let delay = p.number("delay");
                let count = p.number("repeatCount").map(|n| n.max(1.0) as u32);
                if p.bool("repeating") == Some(false) {
                    options = options.non_repeating();
                } else if delay.is_some() || count.is_some() || p.bool("repeating") == Some(true) {
                    options = match (count, delay) {
                        (count, Some(d)) => options.periodic(count, d),
                        (Some(n), Option::None) => options.repeat(n),
                        (Option::None, Option::None) => options.repeating(),
                    };
                }
                let trigger = match (p.get("value"), p.bool("isActive")) {
                    (Some(v), _) => views::EffectTrigger::Value(v.key()),
                    (Option::None, active) => views::EffectTrigger::Active(active.unwrap_or(true)),
                };
                one(c).symbol_effect_spec(views::EffectSpec {
                    effect,
                    options,
                    trigger,
                })
            },
        },
        Entry {
            name: "contentTransition",
            kind: Modifier,
            children: One,
            doc: "how the content shows a change: digits that roll (`.contentTransition(.numericText())`, `.numericText(countsDown: true)`, `.numericText(value: n)`), a cross-fade of the text (`.opacity`), or how a symbol whose name changes replaces the old one (`.symbolEffect(.replace)`, `.replace.magic`: the layers both share stay)",
            params: const {
                &[p(
                    "transition",
                    ValueType::Enum(CONTENT_TRANSITIONS),
                    true,
                    "transition",
                )]
            },
            build: |p, c| match p
                .enumeration("transition")
                .and_then(views::ContentTransition::from_name)
            {
                Some(t) => one(c).content_transition(t),
                Option::None => one(c).wrap(views::SymbolEnv::ContentTransition(Option::None)),
            },
        },
        Entry {
            name: "imageScale",
            kind: Modifier,
            children: One,
            doc: "the size of symbols next to their text",
            params: const {
                &[p(
                    "scale",
                    ValueType::Enum(&["small", "medium", "large"]),
                    true,
                    "scale",
                )]
            },
            build: |p, c| {
                one(c).image_scale(
                    p.enumeration("scale")
                        .and_then(views::ImageScale::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "tint",
            kind: Modifier,
            children: One,
            doc: "accent color",
            params: const {
                &[p(
                    "paint",
                    ValueType::Paint,
                    true,
                    "a color, a token or a gradient",
                )]
            },
            build: |p, c| one(c).tint(p.paint("paint").unwrap_or_default()),
        },
        Entry {
            name: "font",
            kind: Modifier,
            children: One,
            doc: "a text style, or a font of the app: `.font(custom: \"Inter\", size: 17)`",
            params: const {
                &[
                    p("style", ValueType::Enum(FONTS), false, "style"),
                    p(
                        "custom",
                        ValueType::String,
                        false,
                        "a registered family (registerFont)",
                    ),
                    p(
                        "size",
                        ValueType::Number,
                        false,
                        "size in points, alone (`.font(size: 40)`) or of the custom font (17 by default)",
                    ),
                ]
            },
            build: |p, c| {
                let font = match p.string("custom") {
                    Some(family) => Font::custom(family, p.number("size").unwrap_or(17.0)),
                    _ => {
                        let style = p
                            .enumeration("style")
                            .and_then(Font::from_name)
                            .unwrap_or(Font::Body);
                        p.number("size").map_or(style, |size| Font::System {
                            size,
                            weight: style.weight(),
                        })
                    }
                };
                one(c).font(font)
            },
        },
        Entry {
            name: "dynamicTypeSize",
            kind: Modifier,
            children: One,
            doc: "the chosen text size (styles and custom fonts follow it)",
            params: const { &[p("size", ValueType::Enum(DYNAMIC_TYPE_SIZES), true, "size")] },
            build: |p, c| {
                one(c).dynamic_type_size(
                    p.enumeration("size")
                        .and_then(DynamicTypeSize::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "bold",
            kind: Modifier,
            children: One,
            doc: "bold text (`.fontWeight(.bold)`)",
            params: &[],
            build: |_, c| one(c).bold(),
        },
        Entry {
            name: "redacted",
            kind: Modifier,
            children: One,
            doc: "shows the texts and images as placeholders (`.redacted(reason: .placeholder)`), or only the views marked `.privacySensitive()` (`.privacy`); the views keep their size and still react",
            params: const {
                &[p(
                    "reason",
                    ValueType::Enum(REDACTION_REASONS),
                    true,
                    "`.placeholder` or `.privacy`",
                )]
            },
            build: |p, c| {
                let reason = p
                    .enumeration("reason")
                    .and_then(views::RedactionReasons::from_name)
                    .unwrap_or(views::RedactionReasons::NONE);
                one(c).redacted(reason)
            },
        },
        Entry {
            name: "unredacted",
            kind: Modifier,
            children: One,
            doc: "shows the view as it is, even inside `.redacted(…)`",
            params: &[],
            build: |_, c| one(c).unredacted(),
        },
        Entry {
            name: "privacySensitive",
            kind: Modifier,
            children: One,
            doc: "hides the view as a placeholder when the reason is `.redacted(reason: .privacy)`",
            params: &[],
            build: |_, c| one(c).privacy_sensitive(),
        },
        Entry {
            name: "italic",
            kind: Modifier,
            children: One,
            doc: "italic text (the family's italic, or slanted glyphs)",
            params: &[],
            build: |_, c| one(c).italic(),
        },
        Entry {
            name: "monospaced",
            kind: Modifier,
            children: One,
            doc: "text in the monospaced family",
            params: &[],
            build: |_, c| one(c).monospaced(),
        },
        Entry {
            name: "underline",
            kind: Modifier,
            children: One,
            doc: "underlined text",
            params: const { LINE_PARAMS },
            build: |p, c| {
                let (pattern, color) = text_line(p);
                if p.bool("isActive") == Some(false) {
                    one(c).wrap(views::TextModifier::Underline(Option::None))
                } else {
                    one(c).underline_styled(pattern, color)
                }
            },
        },
        Entry {
            name: "strikethrough",
            kind: Modifier,
            children: One,
            doc: "struck-through text",
            params: const { LINE_PARAMS },
            build: |p, c| {
                let (pattern, color) = text_line(p);
                if p.bool("isActive") == Some(false) {
                    one(c).wrap(views::TextModifier::Strikethrough(Option::None))
                } else {
                    one(c).strikethrough_styled(pattern, color)
                }
            },
        },
        Entry {
            name: "tracking",
            kind: Modifier,
            children: One,
            doc: "extra space after each character, in points",
            params: const { &[p("points", ValueType::Number, true, "the space")] },
            build: |p, c| one(c).tracking(p.number("points").unwrap_or(0.0)),
        },
        Entry {
            name: "kerning",
            kind: Modifier,
            children: One,
            doc: "like `tracking`",
            params: const { &[p("points", ValueType::Number, true, "the space")] },
            build: |p, c| one(c).kerning(p.number("points").unwrap_or(0.0)),
        },
        Entry {
            name: "baselineOffset",
            kind: Modifier,
            children: One,
            doc: "raises the text (lowers it when negative), in points",
            params: const { &[p("points", ValueType::Number, true, "the offset")] },
            build: |p, c| one(c).baseline_offset(p.number("points").unwrap_or(0.0)),
        },
        Entry {
            name: "lineLimit",
            kind: Modifier,
            children: One,
            doc: "at most `n` lines (`3`) or a range (`2...4`); a longer text ends with \"…\"",
            params: const {
                &[
                    p("limit", ValueType::Any, true, "a number of lines, or a range"),
                    p(
                        "reservesSpace",
                        ValueType::Bool,
                        false,
                        "takes the height of all the lines even when the text is shorter",
                    ),
                ]
            },
            build: |p, c| {
                let (max, min) = match p.get("limit") {
                    Some(Value::Array(a)) => match &a[..] {
                        [Value::Int(lo), Value::Int(hi)] => {
                            (Some((*hi).max(0) as usize), (*lo).max(0) as usize)
                        }
                        _ => (Option::None, 0),
                    },
                    _ => match p.number("limit") {
                        Some(n) => (Some(n.max(0.0) as usize), 0),
                        Option::None => (Option::None, 0),
                    },
                };
                let min = if p.bool("reservesSpace") == Some(true) {
                    max.unwrap_or(min)
                } else {
                    min
                };
                let e = one(c);
                match max {
                    Some(m) => e.line_limit(min..=m),
                    Option::None => e.line_limit(Option::<usize>::None),
                }
            },
        },
        Entry {
            name: "truncationMode",
            kind: Modifier,
            children: One,
            doc: "where a text too long for its lines loses its characters",
            params: const {
                &[p(
                    "mode",
                    ValueType::Enum(TRUNCATIONS),
                    true,
                    "`.head`, `.middle` or `.tail`",
                )]
            },
            build: |p, c| {
                let mode = p
                    .enumeration("mode")
                    .and_then(views::Truncation::named)
                    .unwrap_or_default();
                one(c).truncation_mode(mode)
            },
        },
        Entry {
            name: "multilineTextAlignment",
            kind: Modifier,
            children: One,
            doc: "how the lines of a text are aligned with each other",
            params: const {
                &[p(
                    "alignment",
                    ValueType::Enum(TEXT_ALIGNMENTS),
                    true,
                    "`.leading`, `.center` or `.trailing`",
                )]
            },
            build: |p, c| {
                let a = p
                    .enumeration("alignment")
                    .and_then(views::TextAlignment::named)
                    .unwrap_or_default();
                one(c).multiline_text_alignment(a)
            },
        },
        Entry {
            name: "lineSpacing",
            kind: Modifier,
            children: One,
            doc: "extra space between the lines of a text, in points",
            params: const { &[p("points", ValueType::Number, true, "the space")] },
            build: |p, c| one(c).line_spacing(p.number("points").unwrap_or(0.0)),
        },
        Entry {
            name: "minimumScaleFactor",
            kind: Modifier,
            children: One,
            doc: "the text may shrink down to this scale (0 to 1) before it is shortened",
            params: const { &[p("factor", ValueType::Number, true, "the smallest scale")] },
            build: |p, c| one(c).minimum_scale_factor(p.number("factor").unwrap_or(1.0)),
        },
        Entry {
            name: "gridCellColumns",
            kind: Modifier,
            children: One,
            doc: "in a `Grid`, the cell spans this many columns",
            params: const { &[p("count", ValueType::Number, true, "the number of columns")] },
            build: |p, c| one(c).grid_cell_columns(p.number("count").unwrap_or(1.0).max(1.0) as usize),
        },
        Entry {
            name: "gridColumnAlignment",
            kind: Modifier,
            children: One,
            doc: "in a `Grid`, aligns every cell of this cell's column",
            params: const {
                &[p(
                    "alignment",
                    ValueType::Enum(ALIGNMENTS),
                    true,
                    "`.leading`, `.center` or `.trailing`",
                )]
            },
            build: |p, c| one(c).grid_column_alignment(alignment(p)),
        },
        Entry {
            name: "gridCellAnchor",
            kind: Modifier,
            children: One,
            doc: "in a `Grid`, where the view goes in its cell",
            params: const {
                &[p(
                    "anchor",
                    ValueType::Enum(ALIGNMENTS_2D),
                    true,
                    "`.topLeading`, `.bottom`…",
                )]
            },
            build: |p, c| {
                let a = p
                    .enumeration("anchor")
                    .and_then(views::Alignment2D::named)
                    .unwrap_or(views::Alignment2D::CENTER);
                one(c).grid_cell_anchor(a)
            },
        },
        Entry {
            name: "gridCellUnsizedAxes",
            kind: Modifier,
            children: One,
            doc: "in a `Grid`, the view takes no part in the size of its column or row on these axes",
            params: const {
                &[p(
                    "axes",
                    ValueType::Enum(UNSIZED_AXES),
                    true,
                    "`.horizontal`, `.vertical` or `.both`",
                )]
            },
            build: |p, c| {
                let axes = match p.enumeration("axes") {
                    Some("vertical") => views::UnsizedAxes::VERTICAL,
                    Some("both") => views::UnsizedAxes::BOTH,
                    _ => views::UnsizedAxes::HORIZONTAL,
                };
                one(c).grid_cell_unsized_axes(axes)
            },
        },
        Entry {
            name: "coordinateSpace",
            kind: Modifier,
            children: One,
            doc: "names this view's coordinate space, for the `GeometryReader`s inside it (`proxy.named.<name>`)",
            params: const { &[p("name", ValueType::String, true, "the name of the space")] },
            build: |p, c| one(c).coordinate_space(p.string("name").unwrap_or_default()),
        },
        Entry {
            name: "alignmentGuide",
            kind: Modifier,
            children: One,
            doc: "moves the point by which the view is aligned in a stack: `.leading`, `.center` or `.trailing` in a `VStack`, `.top`, `.center`, `.bottom` or a baseline in a `HStack`",
            params: const {
                &[
                    p(
                        "alignment",
                        ValueType::Enum(ALIGNMENTS),
                        true,
                        "the alignment it changes",
                    ),
                    p(
                        "value",
                        ValueType::Number,
                        true,
                        "where it falls, in points from the view's leading edge or top",
                    ),
                ]
            },
            build: |p, c| {
                let name = p.enumeration("alignment").unwrap_or("center");
                let a = alignment_named(name);
                let v = p.number("value").unwrap_or(0.0);
                let e = one(c);
                match name {
                    "leading" | "trailing" => e.horizontal_alignment_guide(a, move |_| v),
                    "center" => e
                        .horizontal_alignment_guide(a, move |_| v)
                        .vertical_alignment_guide(a, move |_| v),
                    _ => e.vertical_alignment_guide(a, move |_| v),
                }
            },
        },
        Entry {
            name: "fontWeight",
            kind: Modifier,
            children: One,
            doc: "weight",
            params: const {
                &[p(
                    "weight",
                    ValueType::Weight,
                    true,
                    "weight: a name (`.bold`) or a number from 1 to 1000 (`550`, for a Slider)",
                )]
            },
            build: |p, c| {
                let w = match p.number("weight") {
                    Some(n) => Weight(n.clamp(1.0, 1000.0)),
                    Option::None => weight(p.enumeration("weight").unwrap_or("regular")),
                };
                one(c).font_weight(w)
            },
        },
        Entry {
            name: "background",
            kind: Modifier,
            children: Many,
            doc: "background: a color (`.background(.blue)`), a blurred material (`.background(.regularMaterial, shape: .capsule)`, from `.ultraThinMaterial` to `.ultraThickMaterial`) or a view of the size of the view (`.background(alignment: .top) { … }`)",
            params: const {
                &[
                    p("paint", ValueType::Paint, false, "a color, a token or a gradient"),
                    p(
                        "shape",
                        ValueType::Enum(BACKGROUND_SHAPES),
                        false,
                        "shape of the background (rectangle by default)",
                    ),
                    p(
                        "alignment",
                        ValueType::Enum(ALIGNMENTS_2D),
                        false,
                        "alignment of the background view (`.center` by default)",
                    ),
                ]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                if !items.is_empty() {
                    return view.background_view_aligned(alignment_2d(p), layers(items));
                }
                let c = vec![view];
                let shape = match p.enumeration("shape") {
                    Some("capsule") => Shape::Capsule,
                    Some("circle") => Shape::Circle,
                    Some("ellipse") => Shape::Ellipse,
                    _ => Shape::Rectangle,
                };
                if let Some(level) = p.enumeration("paint").and_then(background_material) {
                    return one(c).material(views::Material::level(level).shape(shape));
                }
                let paint = p.paint("paint").unwrap_or_default();
                one(c).background_shape(paint, shape)
            },
        },
        Entry {
            name: "theme",
            kind: Modifier,
            children: One,
            doc: "Colora theme of the subtree",
            params: const { &[p("theme", ValueType::Theme, true, "theme")] },
            build: |p, c| match p.theme("theme") {
                Some(t) => one(c).theme(t),
                Option::None => one(c),
            },
        },
        Entry {
            name: "vibrance",
            kind: Modifier,
            children: One,
            doc: "how much color and life the subtree shows: `.calm`, `.balanced` (default) or `.vivid`",
            params: const {
                &[p(
                    "level",
                    ValueType::Enum(&crate::env::Vibrance::NAMES),
                    true,
                    "level",
                )]
            },
            build: |p, c| {
                one(c).vibrance(
                    p.enumeration("level")
                        .and_then(crate::env::Vibrance::from_name)
                        .unwrap_or_default(),
                )
            },
        },
        Entry {
            name: "working",
            kind: Modifier,
            children: One,
            doc: "a task runs here: the Abstract Waves surfaces of the subtree flow and take their color",
            params: const { &[p("isWorking", ValueType::Bool, true, "whether the task runs")] },
            build: |p, c| one(c).working(p.bool("isWorking").unwrap_or(false)),
        },
        Entry {
            name: "celebrate",
            kind: Modifier,
            children: One,
            doc: "the Abstract Waves surfaces of the subtree bloom once each time `value` changes",
            params: const { &[p("value", ValueType::Any, true, "blooms when this value changes")] },
            build: |p, c| match p.get("value") {
                Some(v) => one(c).wrap(views::EnvModifier::Celebrate(v.key())),
                Option::None => one(c),
            },
        },
        Entry {
            name: "ambientBackground",
            kind: Modifier,
            children: One,
            doc: "a slow, soft background of the app's spectrum behind the content (none when calm)",
            params: &[],
            build: |_, c| one(c).ambient_background(),
        },
        Entry {
            name: "colorScheme",
            kind: Modifier,
            children: One,
            doc: "forces the light or dark appearance of the subtree",
            params: const { &[p("scheme", ValueType::Enum(SCHEMES), true, "mode")] },
            build: |p, c| {
                // `system` : comme le parent (rien n'est imposé).
                match p.enumeration("scheme") {
                    Some("dark") => one(c).color_scheme(ColorScheme::Dark),
                    Some("system") => one(c).wrap(views::EnvModifier::ParentColorScheme),
                    _ => one(c).color_scheme(ColorScheme::Light),
                }
            },
        },
        Entry {
            name: "locale",
            kind: Modifier,
            children: One,
            doc: "the language and region of the subtree (`.locale(\"fr\")`): translations, numbers, dates; empty: as the parent",
            params: const {
                &[p(
                    "identifier",
                    ValueType::String,
                    true,
                    "the identifier (`fr`, `en-US`), empty for the parent's",
                )]
            },
            build: |p, c| match p.string("identifier").map(str::trim).filter(|i| !i.is_empty()) {
                Some(id) => one(c).locale(crate::Locale::new(id)),
                Option::None => one(c).parent_locale(),
            },
        },
        Entry {
            name: "stringTable",
            kind: Modifier,
            children: One,
            doc: "the subtree reads its translations in the catalogs of this table (`.stringTable(\"editor\")`); empty: those of the app",
            params: const {
                &[p(
                    "name",
                    ValueType::String,
                    true,
                    "the table, empty for the app's",
                )]
            },
            build: |p, c| {
                let table = p.string("name").map(str::trim).filter(|t| !t.is_empty());
                one(c).string_table(table)
            },
        },
        Entry {
            name: "preferredColorScheme",
            kind: Modifier,
            children: One,
            doc: "light or dark appearance of the whole window, title bar included",
            params: const {
                &[p(
                    "scheme",
                    ValueType::Enum(SCHEMES),
                    true,
                    "appearance (system: the system's)",
                )]
            },
            build: |p, c| {
                let scheme = match p.enumeration("scheme") {
                    Some("dark") => Some(ColorScheme::Dark),
                    Some("light") => Some(ColorScheme::Light),
                    _ => Option::None,
                };
                one(c).preferred_color_scheme(scheme)
            },
        },
        adjust("brightness", "adds the value (-1 to 1) to each component"),
        adjust("contrast", "contrast (1 = unchanged)"),
        adjust("saturation", "saturation (0 = gray, 1 = unchanged)"),
        adjust("hueRotation", "hue rotation, in degrees"),
        adjust("grayscale", "grayscale (0 = unchanged, 1 = gray)"),
        // --- Anima ---
        Entry {
            name: "opacity",
            kind: Modifier,
            children: One,
            doc: "opacity (0 to 1), animatable",
            params: const { &[p("amount", ValueType::Number, true, "opacity")] },
            build: |p, c| one(c).opacity(p.number("amount").unwrap_or(1.0)),
        },
        Entry {
            name: "offset",
            kind: Modifier,
            children: One,
            doc: "moves the drawing without changing the layout, animatable",
            params: const {
                &[
                    p("x", ValueType::Number, false, "to the right"),
                    p("y", ValueType::Number, false, "downward"),
                ]
            },
            build: |p, c| one(c).offset(p.number("x").unwrap_or(0.0), p.number("y").unwrap_or(0.0)),
        },
        Entry {
            name: "overlay",
            kind: Modifier,
            children: Many,
            doc: "a view in front of the view, at its size (`.overlay(alignment: .topTrailing) { Badge() }`)",
            params: const {
                &[p(
                    "alignment",
                    ValueType::Enum(ALIGNMENTS_2D),
                    false,
                    "alignment (`.center` by default)",
                )]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                if items.is_empty() {
                    return view;
                }
                view.overlay_aligned(alignment_2d(p), layers(items))
            },
        },
        Entry {
            name: "mask",
            kind: Modifier,
            children: Many,
            doc: "the view shows only where the mask is opaque (`.mask { Circle() }`)",
            params: const {
                &[p(
                    "alignment",
                    ValueType::Enum(ALIGNMENTS_2D),
                    false,
                    "alignment of the mask (`.center` by default)",
                )]
            },
            build: |p, c| {
                let (view, items) = split_first(c);
                if items.is_empty() {
                    return view;
                }
                view.mask_aligned(alignment_2d(p), layers(items))
            },
        },
        Entry {
            name: "fixedSize",
            kind: Modifier,
            children: One,
            doc: "the view takes its ideal size, whatever room is offered (a text that doesn't wrap)",
            params: const {
                &[
                    p("horizontal", ValueType::Bool, false, "in width (yes by default)"),
                    p("vertical", ValueType::Bool, false, "in height (yes by default)"),
                ]
            },
            build: |p, c| {
                one(c).fixed_size_axes(
                    p.bool("horizontal").unwrap_or(true),
                    p.bool("vertical").unwrap_or(true),
                )
            },
        },
        Entry {
            name: "layoutPriority",
            kind: Modifier,
            children: One,
            doc: "in a stack, views with a higher priority get their room first (0 by default)",
            params: const { &[p("value", ValueType::Number, true, "priority")] },
            build: |p, c| one(c).layout_priority(p.number("value").unwrap_or(0.0)),
        },
        Entry {
            name: "position",
            kind: Modifier,
            children: One,
            doc: "puts the center of the view at (x, y) of the offered room, which it takes entirely",
            params: const {
                &[
                    p("x", ValueType::Number, false, "from the left"),
                    p("y", ValueType::Number, false, "from the top"),
                ]
            },
            build: |p, c| one(c).position(p.number("x").unwrap_or(0.0), p.number("y").unwrap_or(0.0)),
        },
        Entry {
            name: "zIndex",
            kind: Modifier,
            children: One,
            doc: "among its siblings, a view with a higher index is drawn above and gets the pointer first",
            params: const { &[p("value", ValueType::Number, true, "index (0 by default)")] },
            build: |p, c| one(c).z_index(p.number("value").unwrap_or(0.0)),
        },
        Entry {
            name: "scaleEffect",
            kind: Modifier,
            children: One,
            doc: "scales the drawing around its center, animatable",
            params: const {
                &[
                    p("scale", ValueType::Number, false, "both axes"),
                    p("x", ValueType::Number, false, "horizontal"),
                    p("y", ValueType::Number, false, "vertical"),
                ]
            },
            build: |p, c| {
                let s = p.number("scale").unwrap_or(1.0);
                one(c).scale_effect_xy(p.number("x").unwrap_or(s), p.number("y").unwrap_or(s))
            },
        },
        Entry {
            name: "rotationEffect",
            kind: Modifier,
            children: One,
            doc: "rotates the drawing around its center (degrees), animatable",
            params: const { &[p("degrees", ValueType::Number, true, "angle, clockwise")] },
            build: |p, c| one(c).rotation_effect(p.number("degrees").unwrap_or(0.0)),
        },
        Entry {
            name: "animation",
            kind: Modifier,
            children: One,
            doc: "animates the subtree when `value` changes",
            params: const {
                &[
                    p(
                        "spec",
                        ValueType::Animation,
                        false,
                        "the animation (none: do not animate)",
                    ),
                    p("value", ValueType::Any, true, "the watched value"),
                ]
            },
            build: |p, c| {
                let key = p.get("value").map_or(0, Value::key);
                one(c).wrap(views::AnimationPrim {
                    duration: match p.get("spec") {
                        Some(Value::Timed(_, d)) => Some(*d),
                        _ => p.enumeration("spec").and_then(crate::DurationToken::named),
                    },
                    spec: p.animation("spec").or_else(|| {
                        p.enumeration("spec")
                            .map(|_| Animation::ease_in_out(crate::DurationToken::Standard.fallback()))
                    }),
                    value: key,
                })
            },
        },
        Entry {
            name: "transition",
            kind: Modifier,
            children: One,
            doc: "how the view enters and leaves during an animation",
            params: const { &[p("transition", ValueType::Transition, true, "the transition")] },
            build: |p, c| one(c).transition(p.transition("transition").unwrap_or_default()),
        },
        Entry {
            name: "matchedTransitionSource",
            kind: Modifier,
            children: One,
            doc: "the control a panel comes out of: the panel has `.transition(.zoom(sourceID: …))` with the same `id`, grows out of the control when it enters and goes back into it when it leaves",
            params: const { &[p("id", ValueType::Any, true, "the shared identifier")] },
            build: |p, c| {
                let key = p.get("id").map_or(0, Value::key);
                one(c).wrap(views::TransitionSourcePrim { key })
            },
        },
        Entry {
            name: "matchedGeometryEffect",
            kind: Modifier,
            children: One,
            doc: "the view starts from the place of a view with the same `id` that disappears",
            params: const { &[p("id", ValueType::Any, true, "the shared identifier")] },
            build: |p, c| {
                let key = p.get("id").map_or(0, Value::key);
                one(c).wrap(views::MatchedGeometryPrim { key })
            },
        },
        Entry {
            name: "backdropBlur",
            kind: Modifier,
            children: One,
            doc: "blurs what is drawn behind the view",
            params: BACKDROP_PARAMS,
            build: |p, c| one(c).backdrop(backdrop_params(p, crate::views::BackdropBlur::default())),
        },
        Entry {
            name: "frostedGlass",
            kind: Modifier,
            children: One,
            doc: "frosted glass: strong blur, a tint of the window background, a little grain",
            params: BACKDROP_PARAMS,
            build: |p, c| one(c).backdrop(backdrop_params(p, crate::views::BackdropBlur::frosted())),
        },
        Entry {
            name: "glass",
            kind: Modifier,
            children: One,
            doc: "liquid glass (like Liquid Glass 27); in a glassGroup, gives its shape to the group",
            params: GLASS_PARAMS,
            build: |p, c| one(c).glass_with(glass_params(p)),
        },
        Entry {
            name: "glassGroup",
            kind: Modifier,
            children: One,
            doc: "one glass for the glass of the subtree, which merge like drops",
            params: GLASS_GROUP_PARAMS,
            build: |p, c| one(c).glass_group_with(p.number("smoothness").unwrap_or(16.0), glass_params(p)),
        },
        Entry {
            name: "material",
            kind: Modifier,
            children: One,
            doc: "places a material behind the view (Veka Material System): `.abstractWaves(...)`, a translucent, refractive, undulating matter whose wave field is shared by the window; a press dents it and sends a pulse. `.panel`: the still, neutral matter of sidebars, cards and toolbar capsules. `.ultraThin`, `.thin`, `.regular`, `.thick`, `.ultraThick`: a blurred material, whose neutral waves only bend what is behind, more and more opaque. All take the same settings (`.regular(cornerRadius: 16)`)",
            params: const {
                &[p(
                    "material",
                    ValueType::Material,
                    true,
                    "the material: `.abstractWaves(amplitude: 2, waveSize: 81, speed: 1.571, intensity: 1, refraction: 26.703, dispersion: 8, highlight: 1, magnification: 0, blur: 0, opacity: 1, spectrum: <color or gradient>, palette: .veka|.accent|.original|.amethyst|.ocean|.aurora|.sunset|.silver, chroma: .always|.focus|.monochrome, interactive: true, elastic: false (experimental: pressed, it swells and stretches toward the pointer), shape: .capsule|.circle|..., cornerRadius: 16, edgeRefraction: 9 (how far the edge bends what is beside it, in points), foldLight: 1 (how much the folds are seen), edgeLight: 1 (the light on the edge))`, every setting optional (the Veka palette by default, or the colors of `.tint`)",
                )]
            },
            build: |p, c| {
                if p.enumeration("material").is_some_and(|n| n == "panel") {
                    return one(c).material(views::Material::panel());
                }
                if let Some(t) = p.enumeration("material").and_then(crate::Thickness::named) {
                    return one(c).material_thickness(t);
                }
                match p.material("material") {
                    Some(m) => one(c).material(m),
                    Option::None => one(c),
                }
            },
        },
        Entry {
            name: "materialGroup",
            kind: Modifier,
            children: One,
            doc: "one surface of the material for the `material` and `glass` of the subtree, which fuse like drops; a `material` inside a member (a slider over a panel) stays a surface of its own, drawn over the group",
            params: const {
                &[
                    p("material", ValueType::Material, true, "the material of the group"),
                    p(
                        "smoothness",
                        ValueType::Number,
                        false,
                        "fusion distance, in points (18)",
                    ),
                ]
            },
            build: |p, c| match p.material("material") {
                Some(m) => one(c).material_group(p.number("smoothness").unwrap_or(18.0), m),
                Option::None => one(c),
            },
        },
        Entry {
            name: "materialUnion",
            kind: Modifier,
            children: One,
            doc: "experimental: in a `materialGroup`, the views with the same `id` make one shape, even apart; after `.material`",
            params: const { &[p("id", ValueType::Any, true, "the shared identifier")] },
            build: |p, c| one(c).material_union(p.get("id").map_or(0, Value::key)),
        },
        Entry {
            name: "materialID",
            kind: Modifier,
            children: One,
            doc: "experimental: names the shape of a view in a `materialGroup`: when it appears or disappears during an animation, its shape grows out of its neighbour and goes back into it; after `.material`",
            params: const { &[p("id", ValueType::Any, true, "the identifier of the shape")] },
            build: |p, c| one(c).material_id(p.get("id").map_or(0, Value::key)),
        },
        Entry {
            name: "materialTransition",
            kind: Modifier,
            children: One,
            doc: "experimental: how the shape of a view in a `materialGroup` enters and leaves: `.matchedGeometry` (grows out of a neighbour closer than the group's smoothness, the default), `.materialize` (condenses in place) or `.identity`; after `.material`",
            params: const {
                &[p(
                    "transition",
                    ValueType::Enum(&views::MaterialTransition::NAMES),
                    true,
                    "`.matchedGeometry`, `.materialize` or `.identity`",
                )]
            },
            build: |p, c| {
                let t = p
                    .enumeration("transition")
                    .and_then(views::MaterialTransition::from_name)
                    .unwrap_or_default();
                one(c).material_transition(t)
            },
        },
        Entry {
            name: "blendMode",
            kind: Modifier,
            children: One,
            doc: "blends the view with what is behind it (multiply, screen, overlay…)",
            params: const {
                &[p(
                    "mode",
                    ValueType::Enum(&veka_graphics::BlendMode::NAMES),
                    true,
                    "the blend mode",
                )]
            },
            build: |p, c| {
                let mode = p
                    .enumeration("mode")
                    .and_then(veka_graphics::BlendMode::from_name)
                    .unwrap_or_default();
                one(c).blend_mode(mode)
            },
        },
        Entry {
            name: "compositingGroup",
            kind: Modifier,
            children: One,
            doc: "draws the subtree apart: a following opacity applies to it as a whole",
            params: &[],
            build: |_, c| one(c).compositing_group(),
        },
        Entry {
            name: "liquidDistortion",
            kind: Modifier,
            children: One,
            doc: "the background ripples in the shape (water, heat)",
            params: const {
                &[
                    p(
                        "strength",
                        ValueType::Number,
                        false,
                        "displacement of the background, in points (8)",
                    ),
                    p(
                        "scale",
                        ValueType::Number,
                        false,
                        "size of the waves, in points (120)",
                    ),
                    p("speed", ValueType::Number, false, "1 = normal, 0 = still"),
                    p("shape", ValueType::Enum(BACKDROP_SHAPES), false, "shape"),
                    p("cornerRadius", ValueType::Number, false, "corner radius"),
                ]
            },
            build: |p, c| {
                one(c).liquid_distortion(
                    p.number("strength").unwrap_or(8.0),
                    p.number("scale").unwrap_or(120.0),
                    p.number("speed").unwrap_or(1.0),
                    shape_param(p).unwrap_or(Shape::Rectangle),
                )
            },
        },
        Entry {
            name: "ignoreReduceMotion",
            kind: Modifier,
            children: One,
            doc: "animates even if the system asks to reduce motion",
            params: NO_PARAMS,
            build: |_, c| one(c).ignore_reduce_motion(),
        },
        Entry {
            name: "backdropQuality",
            kind: Modifier,
            children: One,
            doc: "quality of the backdrop effects (blur, glass, materials) of the subtree: off, low or high",
            params: const {
                &[p(
                    "quality",
                    ValueType::Enum(&crate::env::BackdropQuality::NAMES),
                    true,
                    "`.off` (flat tones), `.low` (fewer texture reads) or `.high`",
                )]
            },
            build: |p, c| {
                let q = p
                    .enumeration("quality")
                    .and_then(crate::env::BackdropQuality::from_name)
                    .unwrap_or_default();
                one(c).backdrop_quality(q)
            },
        },
        Entry {
            name: "controlStyle",
            kind: Modifier,
            children: One,
            doc: "how the controls of the subtree are drawn: Abstract Waves (the default) or the classic look",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::env::ControlStyle::NAMES),
                    true,
                    "`.abstractWaves` (controls made of Veka's matter) or `.classic` (flat fills)",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::env::ControlStyle::from_name)
                    .unwrap_or_default();
                one(c).control_style(s)
            },
        },
        Entry {
            name: "buttonStyle",
            kind: Modifier,
            children: One,
            doc: "style of the buttons of the subtree: automatic (calm), prominent (the main action), plain or borderless",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::ButtonStyle::NAMES),
                    true,
                    "`.automatic`, `.prominent` (one per screen: the main action), `.plain` (no background) or `.borderless` (a toolbar's button: tight, a background only under the pointer)",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::views::ButtonStyle::from_name)
                    .unwrap_or_default();
                one(c).button_style(s)
            },
        },
        Entry {
            name: "progressViewStyle",
            kind: Modifier,
            children: One,
            doc: "how the progress views of the subtree look: automatic, linear (a bar) or circular (a ring)",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::ProgressViewStyle::NAMES),
                    true,
                    "`.automatic`, `.linear` or `.circular`",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::views::ProgressViewStyle::from_name)
                    .unwrap_or_default();
                one(c).progress_view_style(s)
            },
        },
        Entry {
            name: "gaugeStyle",
            kind: Modifier,
            children: One,
            doc: "how the gauges of the subtree look: linearCapacity (a bar) or accessoryCircular (an open ring)",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::GaugeStyle::NAMES),
                    true,
                    "`.linearCapacity` or `.accessoryCircular`",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::views::GaugeStyle::from_name)
                    .unwrap_or_default();
                one(c).gauge_style(s)
            },
        },
        Entry {
            name: "labelStyle",
            kind: Modifier,
            children: One,
            doc: "what the labels of the subtree show: their title and icon, the title only or the icon only",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::LabelStyle::NAMES),
                    true,
                    "`.automatic`, `.titleAndIcon`, `.titleOnly` or `.iconOnly`",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::views::LabelStyle::from_name)
                    .unwrap_or_default();
                one(c).label_style(s)
            },
        },
        Entry {
            name: "formStyle",
            kind: Modifier,
            children: One,
            doc: "how the forms of the subtree lay out their rows: columns (labels in a column) or grouped (rounded groups)",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::FormStyle::NAMES),
                    true,
                    "`.columns` or `.grouped`",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::views::FormStyle::from_name)
                    .unwrap_or_default();
                one(c).form_style(s)
            },
        },
        Entry {
            name: "datePickerStyle",
            kind: Modifier,
            children: One,
            doc: "how the date pickers of the subtree look: field (a segment per component) or graphical (a calendar in a popover)",
            params: const {
                &[p(
                    "style",
                    ValueType::Enum(&crate::views::DatePickerStyle::NAMES),
                    true,
                    "`.field` or `.graphical`",
                )]
            },
            build: |p, c| {
                let s = p
                    .enumeration("style")
                    .and_then(crate::views::DatePickerStyle::from_name)
                    .unwrap_or_default();
                one(c).date_picker_style(s)
            },
        },
        Entry {
            name: "onAppear",
            kind: Modifier,
            children: One,
            doc: "action when the view enters the interface",
            params: const { &[p("action", ValueType::Action, true, "action")] },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                one(c).wrap(views::OnAppearPrim { action: a })
            },
        },
        Entry {
            name: "onCloseRequest",
            kind: Modifier,
            children: One,
            doc: "action when the user wants to close the window (it stays open; `dismissWindow()` closes it)",
            params: const { &[p("action", ValueType::Action, true, "action")] },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                one(c).wrap(views::OnCloseRequestPrim { action: a })
            },
        },
        Entry {
            name: "onAnimationEnd",
            kind: Modifier,
            children: One,
            doc: "action when the animations of the subtree are over",
            params: const { &[p("action", ValueType::Action, true, "action")] },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                one(c).wrap(views::AnimationEndPrim { action: a })
            },
        },
        Entry {
            name: "onTapGesture",
            kind: Modifier,
            children: One,
            doc: "action on click",
            params: const {
                &[
                    p(
                        "count",
                        ValueType::Number,
                        false,
                        "number of clicks (2: double click)",
                    ),
                    p("action", ValueType::Action, true, "action"),
                ]
            },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                match p.number("count").map(|n| n.round() as u32) {
                    Some(n) if n > 1 => one(c).gesture(
                        views::SpatialTapGesture::new()
                            .count(n)
                            .on_ended(move |_| a.call()),
                    ),
                    _ => one(c).wrap(views::TapGesture { action: a }),
                }
            },
        },
        Entry {
            name: "contentShape",
            kind: Modifier,
            children: One,
            doc: "the shape that receives the pointer, spaces included",
            params: const {
                &[p(
                    "shape",
                    ValueType::Enum(BACKDROP_SHAPES),
                    false,
                    "shape (rectangle by default)",
                )]
            },
            build: |p, c| {
                let shape = match p.enumeration("shape") {
                    Some("capsule") => Shape::Capsule,
                    Some("circle") => Shape::Circle,
                    Some("ellipse") => Shape::Ellipse,
                    _ => Shape::Rectangle,
                };
                one(c).content_shape(shape)
            },
        },
        Entry {
            name: "allowsHitTesting",
            kind: Modifier,
            children: One,
            doc: "`false`: the view lets the pointer through to the views behind",
            params: const { &[p("enabled", ValueType::Bool, true, "false to let through")] },
            build: |p, c| one(c).allows_hit_testing(p.bool("enabled").unwrap_or(true)),
        },
        Entry {
            name: "focusable",
            kind: Modifier,
            children: One,
            doc: "the view takes the keyboard focus (click, Tab)",
            params: NO_PARAMS,
            build: |_, c| one(c).focusable(),
        },
        Entry {
            name: "focused",
            kind: Modifier,
            children: One,
            doc: "binds the focus to a state: a boolean, or a value with `equals`",
            params: const {
                &[
                    p("binding", ValueType::Binding, true, "the bound state (`$focus`)"),
                    p(
                        "equals",
                        ValueType::Any,
                        false,
                        "value of the state when this subtree has the focus",
                    ),
                ]
            },
            build: |p, c| {
                let b = p.binding("binding").expect("checked by the schema");
                one(c).wrap(focus_binding(b, p.get("equals").cloned()))
            },
        },
        Entry {
            name: "scrollIndicators",
            kind: Modifier,
            children: One,
            doc: "bars of scrolling views: `.automatic`, `.visible` or `.hidden`",
            params: const {
                &[p(
                    "visibility",
                    ValueType::Enum(SCROLL_INDICATORS),
                    true,
                    "visibility",
                )]
            },
            build: |p, c| {
                let v = match p.enumeration("visibility") {
                    Some("visible") => views::ScrollIndicators::Visible,
                    Some("hidden" | "never") => views::ScrollIndicators::Hidden,
                    _ => views::ScrollIndicators::Automatic,
                };
                one(c).scroll_indicators(v)
            },
        },
        Entry {
            name: "pickerStyle",
            kind: Modifier,
            children: One,
            doc: "style of a `Picker`: `.segmented` (by default) or `.menu`",
            params: const { &[p("style", ValueType::Enum(PICKER_STYLES), true, "style")] },
            build: |p, c| {
                let v = match p.enumeration("style") {
                    Some("menu") => views::PickerStyle::Menu,
                    _ => views::PickerStyle::Segmented,
                };
                one(c).picker_style(v)
            },
        },
        Entry {
            name: "listStyle",
            kind: Modifier,
            children: One,
            doc: "look of lists: `.plain` (by default), `.inset` (groups with rounded corners) or `.sidebar` (no lines between the rows, the chosen one a capsule; the sidebar of a `NavigationSplitView` has it by itself)",
            params: const { &[p("style", ValueType::Enum(LIST_STYLES), true, "style")] },
            build: |p, c| {
                let v = match p.enumeration("style") {
                    Some("inset" | "insetGrouped") => views::ListStyle::Inset,
                    Some("sidebar") => views::ListStyle::Sidebar,
                    _ => views::ListStyle::Plain,
                };
                one(c).list_style(v)
            },
        },
        Entry {
            name: "defaultScrollAnchor",
            kind: Modifier,
            children: One,
            doc: "where the scrolling views of the subtree start; `.bottom`: at the end, and they stay there as the content grows (a console)",
            params: const { &[p("anchor", ValueType::Enum(UNIT_POINTS), true, "point")] },
            build: |p, c| match p.enumeration("anchor").and_then(unit_point) {
                Some(u) => one(c).default_scroll_anchor(u),
                Option::None => one(c),
            },
        },
        Entry {
            name: "alternatingRowBackgrounds",
            kind: Modifier,
            children: One,
            doc: "every other row of the lists of the subtree is tinted",
            params: const { &[p("on", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).alternating_row_backgrounds(p.bool("on").unwrap_or(true)),
        },
        Entry {
            name: "overflowPriority",
            kind: Modifier,
            children: One,
            doc: "in an `OverflowStack` or a `.toolbar`: the lowest priority leaves first for the « … » menu (0 by default); `.never` always keeps it in the line",
            params: const { &[p("priority", ValueType::Any, true, "a number, or `.never`")] },
            build: |p, c| {
                let priority = match p.get("priority") {
                    Some(Value::String(s) | Value::Enum(s)) if s.trim_start_matches('.') == "never" => {
                        views::OverflowPriority::Never
                    }
                    _ => views::OverflowPriority::Value(p.number("priority").unwrap_or(0.0)),
                };
                one(c).overflow_priority(priority)
            },
        },
        Entry {
            name: "disabled",
            kind: Modifier,
            children: One,
            doc: "the views of the subtree take no click, keyboard or focus, and are paler; their tooltips stay",
            params: const { &[p("disabled", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).disabled(p.bool("disabled").unwrap_or(true)),
        },
        Entry {
            name: "textSelection",
            kind: Modifier,
            children: One,
            doc: "the selection of text fields, both ways: `[start, end]` in bytes (`[]`: unknown)",
            params: const {
                &[p(
                    "selection",
                    ValueType::Binding,
                    true,
                    "the bound state (`$selection`)",
                )]
            },
            build: |p, c| {
                let b = p.binding("selection").expect("checked by the schema");
                one(c).text_selection(selection_bind(b))
            },
        },
        Entry {
            name: "interactiveDismissDisabled",
            kind: Modifier,
            children: One,
            doc: "on the content of a sheet or popover: Escape and a click outside no longer close it",
            params: const { &[p("disabled", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).interactive_dismiss_disabled(p.bool("disabled").unwrap_or(true)),
        },
        Entry {
            name: "scrollDisabled",
            kind: Modifier,
            children: One,
            doc: "scrolling views no longer move",
            params: const { &[p("disabled", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).scroll_disabled(p.bool("disabled").unwrap_or(true)),
        },
        Entry {
            name: "scrollTargetBehavior",
            kind: Modifier,
            children: One,
            doc: "where the scroll views of the subtree stop after a gesture, the wheel or Page Down: `.paging` (a page at a time) or `.viewAligned` (on the edge of a view of `.scrollTargetLayout()`)",
            params: const {
                &[p(
                    "behavior",
                    ValueType::Enum(views::ScrollTargetBehavior::NAMES),
                    true,
                    "`.paging` or `.viewAligned`",
                )]
            },
            build: |p, c| match p
                .enumeration("behavior")
                .and_then(views::ScrollTargetBehavior::from_name)
            {
                Some(b) => one(c).scroll_target_behavior(b),
                Option::None => one(c),
            },
        },
        Entry {
            name: "scrollTargetLayout",
            kind: Modifier,
            children: One,
            doc: "the views of this container are where a `.viewAligned` scroll view stops, and the ids `.scrollPosition(id:)` names",
            params: &[],
            build: |_, c| one(c).scroll_target_layout(),
        },
        Entry {
            name: "scrollClipDisabled",
            kind: Modifier,
            children: One,
            doc: "the scroll views of the subtree draw their content past their edges (a shadow, a card that grows)",
            params: const { &[p("disabled", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).wrap(views::ScrollEnv::ClipDisabled(p.bool("disabled").unwrap_or(true))),
        },
        Entry {
            name: "contentMargins",
            kind: Modifier,
            children: One,
            doc: "space around the content of the scroll views of the subtree, inside their edges: the content scrolls under it",
            params: const {
                &[
                    p("all", ValueType::Number, false, "the four sides"),
                    p("horizontal", ValueType::Number, false, "leading and trailing"),
                    p("vertical", ValueType::Number, false, "top and bottom"),
                    p("top", ValueType::Number, false, "top"),
                    p("leading", ValueType::Number, false, "leading"),
                    p("bottom", ValueType::Number, false, "bottom"),
                    p("trailing", ValueType::Number, false, "trailing"),
                ]
            },
            build: |p, c| {
                let all = p.number("all").unwrap_or(0.0);
                let h = p.number("horizontal").unwrap_or(all);
                let v = p.number("vertical").unwrap_or(all);
                one(c).content_margins(crate::Insets {
                    top: p.number("top").unwrap_or(v),
                    leading: p.number("leading").unwrap_or(h),
                    bottom: p.number("bottom").unwrap_or(v),
                    trailing: p.number("trailing").unwrap_or(h),
                })
            },
        },
        Entry {
            name: "containerRelativeFrame",
            kind: Modifier,
            children: One,
            doc: "a size taken from the nearest scroll view (the window otherwise): on `axes`, `span` of `count` equal parts with `spacing` between them",
            params: const {
                &[
                    p(
                        "axes",
                        ValueType::Any,
                        true,
                        "`.horizontal`, `.vertical` or `[.horizontal, .vertical]`",
                    ),
                    p("count", ValueType::Number, false, "equal parts (1 by default)"),
                    p(
                        "span",
                        ValueType::Number,
                        false,
                        "parts the view takes (1 by default)",
                    ),
                    p(
                        "spacing",
                        ValueType::Number,
                        false,
                        "space between the parts (0 by default)",
                    ),
                ]
            },
            build: |p, c| {
                let axes = axes_param(p, "axes", views::ScrollAxes::BOTH);
                one(c).container_relative_frame(
                    axes,
                    p.number("count").unwrap_or(1.0).max(1.0) as u32,
                    p.number("span").unwrap_or(1.0).max(1.0) as u32,
                    p.number("spacing").unwrap_or(0.0),
                )
            },
        },
        Entry {
            name: "scrollBounceBehavior",
            kind: Modifier,
            children: One,
            doc: "elastic edges: `.always` (by default), `.basedOnSize` or `.never`",
            params: const { &[p("behavior", ValueType::Enum(SCROLL_BOUNCES), true, "behavior")] },
            build: |p, c| {
                let v = match p.enumeration("behavior") {
                    Some("basedOnSize") => views::ScrollBounce::BasedOnSize,
                    Some("never") => views::ScrollBounce::Never,
                    _ => views::ScrollBounce::Always,
                };
                one(c).scroll_bounce(v)
            },
        },
        Entry {
            name: "onSubmit",
            kind: Modifier,
            children: One,
            doc: "action when Return is pressed in a text field of the subtree",
            params: const { &[p("action", ValueType::Action, true, "action")] },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                one(c).wrap(views::FieldEnv::OnSubmit(a))
            },
        },
        Entry {
            name: "textFieldStyle",
            kind: Modifier,
            children: One,
            doc: "style of the text fields of the subtree: `.roundedBorder` (by default) or `.plain`",
            params: const { &[p("style", ValueType::Enum(FIELD_STYLES), true, "style")] },
            build: |p, c| {
                let plain = p.enumeration("style") == Some("plain");
                one(c).wrap(views::FieldEnv::Plain(plain))
            },
        },
        Entry {
            name: "codeHighlighting",
            kind: Modifier,
            children: One,
            doc: "colors the code of the `Text` and `TextEditor` views of the subtree: `.vk` (keywords, strings, numbers, comments…) or `.none`",
            params: const {
                &[
                    p("syntax", ValueType::Enum(CODE_SYNTAXES), true, "language"),
                    p(
                        "warnings",
                        ValueType::Any,
                        false,
                        "Warning ranges as [start, end] byte pairs",
                    ),
                ]
            },
            build: |p, c| {
                let syntax = match p.enumeration("syntax") {
                    Some("vk") => Some(views::CodeSyntax::Vk),
                    _ => Option::None,
                };
                let editor = one(c).code_highlighting(syntax);
                if let Some(Value::Array(items)) = p.get("warnings") {
                    let ranges = items
                        .iter()
                        .filter_map(|pair| {
                            let Value::Array(values) = pair else {
                                return Option::None;
                            };
                            let [Value::Int(start), Value::Int(end)] = values.as_ref() else {
                                return Option::None;
                            };
                            Some(usize::try_from(*start).ok()?..usize::try_from(*end).ok()?)
                        })
                        .collect();
                    editor.wrap(views::FieldEnv::Warnings(ranges))
                } else {
                    editor
                }
            },
        },
        Entry {
            name: "readOnly",
            kind: Modifier,
            children: One,
            doc: "read-only text fields in the subtree: the text can be selected and copied, not changed",
            params: const { &[p("readOnly", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).read_only(p.bool("readOnly").unwrap_or(true)),
        },
        Entry {
            name: "spellChecking",
            kind: Modifier,
            children: One,
            doc: "the text fields of the subtree underline in red the words the system's spell checker does not know, and a right click offers corrections",
            params: const { &[p("spellChecking", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).spell_checking(p.bool("spellChecking").unwrap_or(true)),
        },
        Entry {
            name: "editorDocument",
            kind: Modifier,
            children: One,
            doc: "the open document of an editor, for the panels of plugins: its text and selection (both ways), its file and its project",
            params: const {
                &[
                    p("text", ValueType::Binding, true, "the text of the file (`$code`)"),
                    p(
                        "selection",
                        ValueType::Binding,
                        true,
                        "its selection, `[start, end]` in bytes (`$selection`)",
                    ),
                    p("path", ValueType::String, true, "the file (empty: none)"),
                    p("project", ValueType::String, false, "the root of its project"),
                ]
            },
            build: |p, c| {
                let text = p.binding("text").expect("checked by the schema");
                let (get, set) = (text.get.clone(), text.set.clone());
                let text = views::Bind::new(
                    move || match get() {
                        Value::String(s) => s.to_string(),
                        _ => String::new(),
                    },
                    move |s: String| set(Value::String(s.into())),
                );
                let selection = selection_bind(p.binding("selection").expect("checked by the schema"));
                crate::document::set_editor_document(Some(crate::document::EditorDocument {
                    text,
                    selection,
                    path: p.string("path").unwrap_or_default().to_owned(),
                    project: p.string("project").unwrap_or_default().to_owned(),
                }));
                one(c)
            },
        },
        Entry {
            name: "windowUndo",
            kind: Modifier,
            children: One,
            doc: "the TextEditors of the subtree also take Undo and Redo of the window when the focus is elsewhere (the code of a document, undone from its preview)",
            params: const { &[p("windowUndo", ValueType::Bool, false, "true by default")] },
            build: |p, c| one(c).window_undo(p.bool("windowUndo").unwrap_or(true)),
        },
        Entry {
            name: "onKeyPress",
            kind: Modifier,
            children: One,
            doc: "action when a key is pressed (`.return`, `.escape`, `\"r\"`…), which takes it",
            params: const {
                &[
                    p("key", ValueType::Any, true, "key"),
                    p("action", ValueType::Action, true, "action"),
                ]
            },
            build: |p, c| {
                let a = p.action("action").expect("checked by the schema");
                let Some(key) = p.key("key") else { return one(c) };
                one(c).wrap(views::KeyPressPrim {
                    key: Some(key),
                    action: views::key_handled(a),
                })
            },
        },
        Entry {
            name: "keyboardShortcut",
            kind: Modifier,
            children: One,
            doc: "triggers the button from the keyboard (`.defaultAction`, `.cancelAction`, or a key and its modifiers)",
            params: const {
                &[
                    p(
                        "key",
                        ValueType::Any,
                        true,
                        "a key, `.defaultAction` or `.cancelAction`",
                    ),
                    p(
                        "modifiers",
                        ValueType::Any,
                        false,
                        "`.command` (by default), `.shift`, `.option`, `.control`, `[]`",
                    ),
                ]
            },
            build: |p, c| {
                let name = match p.get("key") {
                    Some(Value::String(s) | Value::Enum(s)) => s.trim_start_matches('.').to_owned(),
                    _ => String::new(),
                };
                let (key, modifiers) = match name.as_str() {
                    "defaultAction" => (
                        Some(veka_foundation::Key::Enter),
                        veka_foundation::Modifiers::NONE,
                    ),
                    "cancelAction" => (
                        Some(veka_foundation::Key::Escape),
                        veka_foundation::Modifiers::NONE,
                    ),
                    _ => (p.key("key"), modifiers(p.get("modifiers"))),
                };
                match key {
                    Some(key) => one(c).keyboard_shortcut(key, modifiers),
                    Option::None => one(c).wrap(views::KeyboardShortcut::NONE),
                }
            },
        },
        Entry {
            name: "windowDragArea",
            kind: Modifier,
            children: One,
            doc: "the area moves the window",
            params: NO_PARAMS,
            build: |_, c| one(c).window_drag_area(),
        },
        Entry {
            name: "windowControl",
            kind: Modifier,
            children: One,
            doc: "the view becomes a button of the window",
            params: const { &[p("control", ValueType::Enum(CONTROLS), true, "the button")] },
            build: |p, c| one(c).window_control(control(p)),
        },
        Entry {
            name: "WindowButton",
            kind: Primitive,
            children: None,
            doc: "a window button drawn by Veka",
            params: const {
                &[
                    p("control", ValueType::Enum(CONTROLS), true, "the button"),
                    p(
                        "style",
                        ValueType::Enum(TITLE_STYLES),
                        false,
                        "style (the system's by default)",
                    ),
                ]
            },
            build: |p, _| window::WindowButtonWith(control(p), title_style(p)),
        },
        Entry {
            name: "WindowControls",
            kind: Primitive,
            children: None,
            doc: "the buttons of the window together: traffic lights on macOS, Windows buttons on Windows",
            params: const {
                &[
                    p(
                        "style",
                        ValueType::Enum(TITLE_STYLES),
                        false,
                        "style (the system's by default)",
                    ),
                    p("close", ValueType::Bool, false, "close button (true by default)"),
                    p(
                        "minimize",
                        ValueType::Bool,
                        false,
                        "minimize button (true by default)",
                    ),
                    p(
                        "zoom",
                        ValueType::Enum(ZOOMS),
                        false,
                        "zoom button: full screen (⌥ maximizes), maximize, or none",
                    ),
                ]
            },
            build: |p, _| {
                let mut controls = Vec::new();
                if p.bool("close").unwrap_or(true) {
                    controls.push(WindowControl::Close);
                }
                if p.bool("minimize").unwrap_or(true) {
                    controls.push(WindowControl::Minimize);
                }
                match p.enumeration("zoom").unwrap_or("fullscreen") {
                    "maximize" => controls.push(WindowControl::Maximize),
                    "none" => {}
                    _ => controls.push(WindowControl::Fullscreen),
                }
                window::WindowControlsOf(title_style(p), controls)
            },
        },
        Entry {
            name: "TitleBar",
            kind: Primitive,
            children: None,
            doc: "a ready-made title bar",
            params: const {
                &[
                    p("title", ValueType::String, true, "title"),
                    p(
                        "style",
                        ValueType::Enum(TITLE_STYLES),
                        false,
                        "style (the system's by default)",
                    ),
                ]
            },
            build: |p, _| window::TitleBarWith(p.string("title").unwrap_or_default(), title_style(p)),
        },
    ]
}

const SCHEMES: &[&str] = &["light", "dark", "system"];
const BACKGROUND_SHAPES: &[&str] = &["rectangle", "capsule", "circle", "ellipse"];

const BACKDROP_SHAPES: &[&str] = &["rectangle", "roundedRectangle", "capsule", "circle", "ellipse"];

const BACKDROP_PARAMS: &[ParamSpec] = &[
    p("radius", ValueType::Number, false, "blur radius, in points"),
    p(
        "shape",
        ValueType::Enum(BACKDROP_SHAPES),
        false,
        "the clipping shape",
    ),
    p(
        "cornerRadius",
        ValueType::Number,
        false,
        "corner radius (roundedRectangle)",
    ),
    p("tint", ValueType::Paint, false, "tint mixed with the blur"),
    p(
        "tintAmount",
        ValueType::Number,
        false,
        "share of the tint, from 0 to 1",
    ),
    p("saturation", ValueType::Number, false, "1 = unchanged"),
    p("noise", ValueType::Number, false, "grain, from 0 to 1"),
];

const GLASS_STYLES: &[&str] = &["regular", "clear"];

macro_rules! glass_params {
    ($($extra:expr),*) => {
        &[
            $($extra,)*
            p("style", ValueType::Enum(GLASS_STYLES), false, "regular (by default) or clear"),
            p("clarity", ValueType::Number, false, "from 0 (tinted) to 1 (clear)"),
            p("tint", ValueType::Paint, false, "tint"),
            p("interactive", ValueType::Bool, false, "the highlight follows the pointer"),
            p("shape", ValueType::Enum(BACKDROP_SHAPES), false, "shape (capsule by default)"),
            p("cornerRadius", ValueType::Number, false, "corner radius"),
            p("refraction", ValueType::Number, false, "displacement of the background at the edge, in points"),
            p("bezel", ValueType::Number, false, "width of the curved edge, in points"),
            p("aberration", ValueType::Number, false, "color separation at the edge, from 0 to 1"),
            p("highlight", ValueType::Number, false, "highlight of the edge, from 0 to 1"),
            p("shadow", ValueType::Number, false, "drop shadow, from 0 to 1"),
        ]
    };
}

const GLASS_PARAMS: &[ParamSpec] = glass_params!();
const GLASS_GROUP_PARAMS: &[ParamSpec] = glass_params!(p(
    "smoothness",
    ValueType::Number,
    false,
    "fusion distance, in points (16)"
));

/// La forme donnée par `shape` et `cornerRadius`.
fn shape_param(p: &Params) -> Option<Shape> {
    let corner = p.number("cornerRadius");
    match p.enumeration("shape") {
        Some("rectangle") => Some(Shape::Rectangle),
        Some("capsule") => Some(Shape::Capsule),
        Some("circle") => Some(Shape::Circle),
        Some("ellipse") => Some(Shape::Ellipse),
        Some("roundedRectangle") => Some(Shape::RoundedRectangle(CornerRadii::all(corner.unwrap_or(16.0)))),
        _ => corner.map(|r| Shape::RoundedRectangle(CornerRadii::all(r))),
    }
}

/// Le matériau d'un verre (`glass`, `glassGroup`).
fn glass_params(p: &Params) -> crate::views::Glass {
    let mut g = match p.enumeration("style") {
        Some("clear") => crate::views::Glass::clear(),
        _ => crate::views::Glass::regular(),
    };
    if let Some(v) = p.number("clarity") {
        g.clarity = v;
    }
    // `tint: .clear` : pas de teinte (comme sans `tint`).
    if let Some(t) = p.paint("tint")
        && !matches!(t, veka_colora::Paint::Solid(c) if c.a == 0.0)
    {
        g.tint = Some(t);
    }
    if let Some(Value::Bool(b)) = p.get("interactive") {
        g.interactive = *b;
    }
    g.shape = shape_param(p).or(g.shape);
    if let Some(v) = p.number("refraction") {
        g.refraction = v;
    }
    if let Some(v) = p.number("bezel") {
        g.bezel = v;
    }
    if let Some(v) = p.number("aberration") {
        g.aberration = v;
    }
    if let Some(v) = p.number("highlight") {
        g.highlight = v;
    }
    if let Some(v) = p.number("shadow") {
        g.shadow = v;
    }
    g
}

/// Les réglages donnés par-dessus `base` (`backdropBlur`, `frostedGlass`).
fn backdrop_params(p: &Params, base: crate::views::BackdropBlur) -> crate::views::BackdropBlur {
    let mut b = base;
    if let Some(r) = p.number("radius") {
        b.radius = r;
    }
    if let Some(shape) = shape_param(p) {
        b.shape = shape;
    }
    if let Some(t) = p.paint("tint") {
        b.tint = t;
    }
    if let Some(a) = p.number("tintAmount") {
        b.tint_amount = a;
    }
    if let Some(v) = p.number("saturation") {
        b.saturation = v;
    }
    if let Some(v) = p.number("noise") {
        b.noise = v;
    }
    b
}

/// A color adjustment: a single parameter `amount`.
fn adjust(name: &'static str, doc: &'static str) -> Entry {
    // Le schéma veut une `fn` sans capture : chaque réglage a la sienne.
    let build: BuildFn = match name {
        "brightness" => |p, c| one(c).brightness(p.number("amount").unwrap_or(0.0)),
        "contrast" => |p, c| one(c).contrast(p.number("amount").unwrap_or(1.0)),
        "saturation" => |p, c| one(c).saturation(p.number("amount").unwrap_or(1.0)),
        "hueRotation" => |p, c| one(c).hue_rotation(p.number("amount").unwrap_or(0.0)),
        _ => |p, c| one(c).grayscale(p.number("amount").unwrap_or(1.0)),
    };
    Entry {
        name,
        kind: EntryKind::Modifier,
        children: Children::One,
        doc,
        params: const { &[p("amount", ValueType::Number, true, "the value")] },
        build,
    }
}

const CONTROLS: &[&str] = &["close", "minimize", "maximize", "fullscreen"];
const ZOOMS: &[&str] = &["fullscreen", "maximize", "none"];
const TITLE_STYLES: &[&str] = &["windows", "mac"];

fn control(p: &Params) -> WindowControl {
    p.enumeration("control")
        .and_then(WindowControl::from_name)
        .unwrap_or(WindowControl::Close)
}

fn title_style(p: &Params) -> window::TitleBarStyle {
    p.enumeration("style")
        .and_then(window::TitleBarStyle::from_name)
        .unwrap_or(window::TitleBarStyle::native())
}
