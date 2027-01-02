//! The values of the language, and their conversion to the values of Veka's schema.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use veka_anima::{Animation, Edge, Transition};
use veka_colora::{
    AngularGradient, EllipticalGradient, Hierarchy, Ink, LinearGradient, MeshGradient, Paint, RadialGradient,
    Theme, Token, UnitPoint,
};
use veka_foundation::Color;
use veka_ui::TimelineState;
use veka_ui::schema::{Value, ValueType};

/// The entries of a dictionary.
pub type Dict = indexmap::IndexMap<DictKey, Val>;

/// A key of a dictionary.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DictKey {
    Bool(bool),
    Int(i64),
    Str(Rc<str>),
}

impl DictKey {
    /// The key a value makes: a text, an integer or a boolean.
    pub fn of(v: &Val) -> Option<DictKey> {
        Some(match v {
            Val::Bool(b) => DictKey::Bool(*b),
            Val::Int(i) => DictKey::Int(*i),
            Val::Str(s) => DictKey::Str(s.clone()),
            _ => return None,
        })
    }

    pub fn to_val(&self) -> Val {
        match self {
            DictKey::Bool(b) => Val::Bool(*b),
            DictKey::Int(i) => Val::Int(*i),
            DictKey::Str(s) => Val::Str(s.clone()),
        }
    }
}

impl fmt::Display for DictKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_val().fmt(f)
    }
}

/// A `.vk` value: what expressions compute, and the data of the host (`model`).
///
/// ```
/// use veka_lang::Val;
/// let article = Val::record([("nom", Val::from("Épée")), ("prix", Val::from(12))]);
/// let model = Val::record([("articles", Val::from(vec![article]))]);
/// assert_eq!(model.get("articles").and_then(|a| a.index(0)).and_then(|a| a.get("prix")), Some(Val::Int(12)));
/// ```
#[derive(Clone, Debug, Default)]
pub enum Val {
    /// `nil`, and what an action gives.
    #[default]
    Unit,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Color(Color),
    Paint(Paint),
    /// `.name`, `.name(args)`, `.name.other(…)`: interpreted according to what the place it goes to expects.
    Sym(Rc<Sym>),
    Array(Rc<Vec<Val>>),
    /// `lo..<hi` (fin exclue).
    Range(i64, i64),
    Theme(Arc<Theme>),
    /// `{ name: value, … }`, in the order it is written.
    Record(Rc<Vec<(Rc<str>, Val)>>),
    /// `["Paris": 18, "Oslo": -2]`, in the order its keys were added.
    Dict(Rc<Dict>),
    /// A `@Timeline` (or a `@Clock`) of the view.
    Timeline(TimelineState),
    /// `$name`: a `@State` read and written by a view (`.focused($focus)`, `TextField(text: $name)`).
    Binding(veka_ui::schema::Binding),
    /// A decoded image (`loadImage("logo.png")`).
    Image(veka_ui::ImageData),
    /// Lines and curves to draw in a `Canvas` (`Path.circle(…)`, `Path.polygon(…)`).
    Path(Arc<veka_ui::Path>),
    /// A gesture for `.gesture(…)` (`DragGesture().onChanged { … }`).
    Gesture(Rc<veka_ui::views::Gesture>),
    /// An instance of an `@Observable class`, shared by the views it is given to.
    Object(Obj),
    /// The `content` of `.scrollTransition { content, phase in … }` and `.visualEffect`: its
    /// `.opacity`, `.scaleEffect`, `.rotationEffect`, `.offset` make another.
    Effect(veka_ui::views::VisualEffect),
}

/// An instance of an `@Observable class`: its fields, and the views that read each of them (they are
/// evaluated again when it changes).
#[derive(Clone)]
pub struct Obj(Rc<ObjInner>);

struct ObjInner {
    class: Rc<str>,
    fields: std::cell::RefCell<Vec<(Rc<str>, Val)>>,
    /// The fields that can be `nil`.
    optional: Vec<bool>,
    registrar: veka_ui::ObservationRegistrar,
}

impl Obj {
    /// A field whose value is `nil` takes any value later.
    pub fn new(class: &str, fields: Vec<(Rc<str>, Val)>) -> Obj {
        let optional = fields.iter().map(|(_, v)| matches!(v, Val::Unit)).collect();
        Self::with_optional(class, fields, optional)
    }

    /// As [`new`](Self::new); `optional` says, for each field, whether it can be `nil`.
    pub(crate) fn with_optional(class: &str, fields: Vec<(Rc<str>, Val)>, optional: Vec<bool>) -> Obj {
        Obj(Rc::new(ObjInner {
            class: Rc::from(class),
            optional,
            fields: std::cell::RefCell::new(fields),
            registrar: veka_ui::ObservationRegistrar::new(),
        }))
    }

    /// The name of its class.
    pub fn class(&self) -> &str {
        &self.0.class
    }

    /// The value of a field; the view being evaluated is noted as its reader.
    pub fn get(&self, name: &str) -> Option<Val> {
        let fields = self.0.fields.borrow();
        let i = fields.iter().position(|(k, _)| &**k == name)?;
        self.0.registrar.access(Some(i as u32));
        Some(fields[i].1.clone())
    }

    /// Changes a field (of the same type); the views that read it are evaluated again.
    pub fn set(&self, name: &str, v: Val) -> Result<(), String> {
        let i = {
            let mut fields = self.0.fields.borrow_mut();
            let Some(i) = fields.iter().position(|(k, _)| &**k == name) else {
                return Err(format!("`{}` has no field `{name}`", self.0.class));
            };
            let old = &fields[i].1;
            let v = old.keep_float(v);
            if !old.takes(&v, self.0.optional[i]) {
                return Err(format!(
                    "`{}.{name}` is a {}, it cannot take a {}",
                    self.0.class,
                    old.type_name(),
                    v.type_name()
                ));
            }
            if *old == v {
                return Ok(());
            }
            fields[i].1 = v;
            i
        };
        self.0.registrar.changed(Some(i as u32));
        Ok(())
    }

    /// Its fields, without noting the view being evaluated as a reader.
    pub fn fields_untracked(&self) -> Vec<(Rc<str>, Val)> {
        self.0.fields.borrow().clone()
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.fields.borrow().iter().any(|(k, _)| **k == *name)
    }

    /// The names of its fields.
    pub fn field_names(&self) -> Vec<Rc<str>> {
        self.0.fields.borrow().iter().map(|(k, _)| k.clone()).collect()
    }

    pub fn ptr_eq(&self, other: &Obj) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for Obj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct(&self.0.class);
        for (k, v) in self.0.fields.borrow().iter() {
            d.field(k, v);
        }
        d.finish()
    }
}

impl Val {
    /// Un enregistrement.
    pub fn record<K: Into<Rc<str>>>(fields: impl IntoIterator<Item = (K, Val)>) -> Val {
        Val::Record(Rc::new(fields.into_iter().map(|(k, v)| (k.into(), v)).collect()))
    }

    /// The field `name` of a record.
    pub fn get(&self, name: &str) -> Option<Val> {
        match self {
            Val::Record(r) => r.iter().find(|(k, _)| &**k == name).map(|(_, v)| v.clone()),
            _ => None,
        }
    }

    /// `v` in place of `self`: a `Float` stays a `Float` when it is given an integer.
    pub(crate) fn keep_float(&self, v: Val) -> Val {
        match (self, v) {
            (Val::Float(_), Val::Int(i)) => Val::Float(i as f64),
            (_, v) => v,
        }
    }

    /// An empty value of the same type, without copying what a list or a dictionary holds.
    pub(crate) fn kind(&self) -> Val {
        match self {
            Val::Array(_) => Val::Array(Rc::default()),
            Val::Dict(_) => Val::Dict(Rc::default()),
            v => v.clone(),
        }
    }

    /// Whether a variable of this value takes `v`: the same type, or `nil` before or after if it is
    /// `optional`.
    pub(crate) fn takes(&self, v: &Val, optional: bool) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(v)
            || (optional && (matches!(self, Val::Unit) || matches!(v, Val::Unit)))
    }

    /// The same value for the host and the plugins, which have no dictionaries: each one is a record.
    pub(crate) fn without_dicts(&self) -> Val {
        fn any(v: &Val) -> bool {
            match v {
                Val::Dict(_) => true,
                Val::Array(a) => a.iter().any(any),
                Val::Record(r) => r.iter().any(|(_, v)| any(v)),
                _ => false,
            }
        }
        if !any(self) {
            return self.clone();
        }
        match self {
            Val::Dict(d) => Val::record(d.iter().map(|(k, v)| (k.to_string(), v.without_dicts()))),
            Val::Array(a) => Val::Array(Rc::new(a.iter().map(Val::without_dicts).collect())),
            Val::Record(r) => Val::Record(Rc::new(
                r.iter().map(|(k, v)| (k.clone(), v.without_dicts())).collect(),
            )),
            v => v.clone(),
        }
    }

    /// How many elements an array, a range or a dictionary has.
    pub fn count(&self) -> Option<usize> {
        match self {
            Val::Dict(d) => Some(d.len()),
            Val::Array(a) => Some(a.len()),
            Val::Range(lo, hi) => Some(hi.saturating_sub(*lo).max(0) as usize),
            _ => None,
        }
    }

    /// The element `i` of an array.
    pub fn index(&self, i: usize) -> Option<Val> {
        match self {
            Val::Array(a) => a.get(i).cloned(),
            Val::Range(lo, hi) => {
                (*lo + i as i64 >= *lo && (*lo + i as i64) < *hi).then(|| Val::Int(*lo + i as i64))
            }
            _ => None,
        }
    }

    /// A record with the field `name` replaced (or added).
    pub fn with(&self, name: &str, value: Val) -> Val {
        let mut fields = match self {
            Val::Record(r) => (**r).clone(),
            _ => Vec::new(),
        };
        match fields.iter_mut().find(|(k, _)| &**k == name) {
            Some(f) => f.1 = value,
            None => fields.push((name.into(), value)),
        }
        Val::Record(Rc::new(fields))
    }
}

impl From<bool> for Val {
    fn from(v: bool) -> Self {
        Val::Bool(v)
    }
}
impl From<i64> for Val {
    fn from(v: i64) -> Self {
        Val::Int(v)
    }
}
impl From<i32> for Val {
    fn from(v: i32) -> Self {
        Val::Int(v as i64)
    }
}
impl From<f64> for Val {
    fn from(v: f64) -> Self {
        Val::Float(v)
    }
}
impl From<f32> for Val {
    fn from(v: f32) -> Self {
        Val::Float(v as f64)
    }
}
impl From<&str> for Val {
    fn from(v: &str) -> Self {
        Val::Str(v.into())
    }
}
impl From<String> for Val {
    fn from(v: String) -> Self {
        Val::Str(v.into())
    }
}
impl From<Color> for Val {
    fn from(v: Color) -> Self {
        Val::Color(v)
    }
}
impl From<Vec<Val>> for Val {
    fn from(v: Vec<Val>) -> Self {
        Val::Array(Rc::new(v))
    }
}

/// A symbol and what was applied to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sym {
    pub name: String,
    pub args: Option<Vec<(Option<String>, Val)>>,
    /// `.combined(…)`, `.delay(…)`, `.secondary`…
    pub chain: Vec<(String, Option<ArgList>)>,
}

impl Val {
    /// A view given `other` in place of `self` shows the same. Stricter than `==`: `1` and `1.0` are not
    /// written the same way, and what a view reads through its value (a binding, a timeline) may have
    /// changed since.
    pub(crate) fn shows_same(&self, other: &Val) -> bool {
        use Val::*;
        let same_args = |a: &ArgList, b: &ArgList| {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|((la, a), (lb, b))| la == lb && a.shows_same(b))
        };
        let same_opt = |a: &Option<ArgList>, b: &Option<ArgList>| match (a, b) {
            (Some(a), Some(b)) => same_args(a, b),
            (None, None) => true,
            _ => false,
        };
        match (self, other) {
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a.to_bits() == b.to_bits(),
            (Int(_) | Float(_), _) | (Timeline(_) | Binding(_) | Gesture(_), _) => false,
            (Array(a), Array(b)) => {
                Rc::ptr_eq(a, b) || (a.len() == b.len() && a.iter().zip(&**b).all(|(a, b)| a.shows_same(b)))
            }
            (Record(a), Record(b)) => {
                Rc::ptr_eq(a, b)
                    || (a.len() == b.len()
                        && a.iter()
                            .zip(&**b)
                            .all(|((ka, a), (kb, b))| ka == kb && a.shows_same(b)))
            }
            (Dict(a), Dict(b)) => {
                Rc::ptr_eq(a, b)
                    || (a.len() == b.len()
                        && a.iter()
                            .zip(&**b)
                            .all(|((ka, a), (kb, b))| ka == kb && a.shows_same(b)))
            }
            (Sym(a), Sym(b)) => {
                Rc::ptr_eq(a, b)
                    || (a.name == b.name
                        && same_opt(&a.args, &b.args)
                        && a.chain.len() == b.chain.len()
                        && a.chain
                            .iter()
                            .zip(&b.chain)
                            .all(|((na, a), (nb, b))| na == nb && same_opt(a, b)))
            }
            _ => self == other,
        }
    }
}

/// Puts `obj` in the environment of `view`, under `key`.
pub(crate) fn give_object(view: veka_ui::Element, key: &str, obj: Obj) -> veka_ui::Element {
    view.environment_named_with(
        key,
        Rc::new(Val::Object(obj)),
        |a, b| matches!((a.downcast_ref::<Val>(), b.downcast_ref::<Val>()), (Some(a), Some(b)) if a == b),
    )
}

impl PartialEq for Val {
    fn eq(&self, other: &Val) -> bool {
        use Val::*;
        match (self, other) {
            (Unit, Unit) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Int(a), Float(b)) | (Float(b), Int(a)) => (*a as f64) == *b,
            (Float(a), Float(b)) => a == b,
            (Str(a), Str(b)) => a == b,
            (Color(a), Color(b)) => a == b,
            (Paint(a), Paint(b)) => a == b,
            (Sym(a), Sym(b)) => a == b,
            (Array(a), Array(b)) => a == b,
            (Range(a, b), Range(c, d)) => a == c && b == d,
            (Theme(a), Theme(b)) => Arc::ptr_eq(a, b),
            (Record(a), Record(b)) => a == b,
            (Dict(a), Dict(b)) => a == b,
            (Timeline(a), Timeline(b)) => a.to_bits() == b.to_bits(),
            (Binding(a), Binding(b)) => Rc::ptr_eq(&a.get, &b.get),
            (Path(a), Path(b)) => a == b,
            (Gesture(a), Gesture(b)) => Rc::ptr_eq(a, b),
            (Effect(a), Effect(b)) => a == b,
            (Object(a), Object(b)) => a.ptr_eq(b),
            _ => false,
        }
    }
}

impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Val::Unit => Ok(()),
            Val::Bool(b) => write!(f, "{b}"),
            Val::Int(v) => write!(f, "{v}"),
            Val::Float(v) => {
                if v.fract() == 0.0 && v.abs() < 1e15 {
                    write!(f, "{v:.1}")
                } else {
                    write!(f, "{v}")
                }
            }
            Val::Str(s) => f.write_str(s),
            Val::Color(c) => write!(f, "{c:?}"),
            Val::Sym(s) => write!(f, ".{}", s.name),
            Val::Array(a) => {
                f.write_str("[")?;
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_str("]")
            }
            Val::Range(a, b) => write!(f, "{a}..<{b}"),
            Val::Paint(_) => f.write_str("<paint>"),
            Val::Image(i) => write!(f, "<image {}×{}>", i.width, i.height),
            Val::Object(o) => write!(f, "<{}>", o.class()),
            Val::Path(p) => write!(f, "<path {}>", p.elements.len()),
            Val::Gesture(g) => write!(f, "<{g:?}>"),
            Val::Effect(_) => f.write_str("<effect>"),
            Val::Theme(t) => write!(f, "<theme {}>", t.name),
            Val::Record(r) => {
                f.write_str("{ ")?;
                for (i, (k, v)) in r.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str(" }")
            }
            Val::Dict(d) if d.is_empty() => f.write_str("[:]"),
            Val::Dict(d) => {
                f.write_str("[")?;
                for (i, (k, v)) in d.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str("]")
            }
            Val::Timeline(_) => f.write_str("<timeline>"),
            Val::Binding(_) => f.write_str("<binding>"),
        }
    }
}

impl Val {
    /// The name of the type, for messages and `@State var x: Type`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Val::Unit => "nil",
            Val::Dict(_) => "Dictionary",
            Val::Bool(_) => "Bool",
            Val::Int(_) => "Int",
            Val::Float(_) => "Float",
            Val::Str(_) => "String",
            Val::Color(_) => "Color",
            Val::Paint(_) => "Paint",
            Val::Sym(_) => "Symbol",
            Val::Array(_) => "Array",
            Val::Range(..) => "Range",
            Val::Theme(_) => "Theme",
            Val::Record(_) => "Record",
            Val::Timeline(_) => "Timeline",
            Val::Binding(_) => "Binding",
            Val::Image(_) => "Image",
            Val::Path(_) => "Path",
            Val::Gesture(_) => "Gesture",
            Val::Effect(_) => "VisualEffect",
            Val::Object(_) => "Object",
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Val::Int(v) => Some(*v as f64),
            Val::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Val::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The elements of a collection (`ForEach`).
    pub fn items(&self) -> Option<Vec<Val>> {
        match self {
            Val::Array(a) => Some(a.to_vec()),
            Val::Range(lo, hi) => Some((*lo..*hi).map(Val::Int).collect()),
            // As in Swift: `pair.key`, `pair.value`.
            Val::Dict(d) => Some(
                d.iter()
                    .map(|(k, v)| Val::record([("key", k.to_val()), ("value", v.clone())]))
                    .collect(),
            ),
            _ => None,
        }
    }

    pub(crate) fn sym(&self) -> Option<&Sym> {
        match self {
            Val::Sym(s) => Some(s),
            _ => None,
        }
    }

    /// The name of a simple symbol (`.leading`) or a string.
    pub fn enum_name(&self) -> Option<&str> {
        match self {
            Val::Sym(s) if s.args.is_none() && s.chain.is_empty() => Some(&s.name),
            Val::Str(s) => Some(s),
            _ => None,
        }
    }
}

pub type Args = [(Option<String>, Val)];
/// Evaluated arguments: `(label, value)`.
pub type ArgList = Vec<(Option<String>, Val)>;

fn arg<'a>(args: &'a Args, i: usize, label: &str) -> Option<&'a Val> {
    args.iter()
        .find(|(l, _)| l.as_deref() == Some(label))
        .map(|(_, v)| v)
        .or_else(|| args.iter().filter(|(l, _)| l.is_none()).nth(i).map(|(_, v)| v))
}

fn num(args: &Args, i: usize, label: &str) -> Option<f32> {
    arg(args, i, label).and_then(Val::as_f64).map(|v| v as f32)
}

fn hierarchy(name: &str) -> Option<Hierarchy> {
    Some(match name {
        "primary" => Hierarchy::Primary,
        "secondary" => Hierarchy::Secondary,
        "tertiary" => Hierarchy::Tertiary,
        "quaternary" => Hierarchy::Quaternary,
        _ => return None,
    })
}

/// Fixed colors (`.blue`), as `Color::Blue` in Rust: they do not follow the theme.
pub fn fixed_color(name: &str) -> Option<Color> {
    Some(match name {
        "clear" => Color::Clear,
        "black" => Color::Black,
        "white" => Color::White,
        "gray" => Color::Gray,
        "red" => Color::Red,
        "orange" => Color::Orange,
        "yellow" => Color::Yellow,
        "green" => Color::Green,
        "teal" => Color::Teal,
        "blue" => Color::Blue,
        "indigo" => Color::Indigo,
        "purple" => Color::Purple,
        "pink" => Color::Pink,
        _ => return None,
    })
}

/// A Colora token: `.Accent`, `.Blue.secondary`, `.Brand.Background`; or a fixed color: `.blue`.
fn token_ink(s: &Sym) -> Result<Ink, String> {
    if s.args.is_some() {
        return Err(format!("`.{}(…)` is not a color", s.name));
    }
    // The `.opacity(…)` at the end, on any color (several multiply).
    let mut chain = s.chain.as_slice();
    let mut opacity = 1.0;
    while let [rest @ .., (m, Some(a))] = chain
        && m == "opacity"
    {
        opacity *= num(a, 0, "opacity").ok_or("`.opacity(…)` takes a number")?;
        chain = rest;
    }
    if let Some(c) = fixed_color(&s.name) {
        if !chain.is_empty() {
            return Err(format!(
                "`.{}` is a fixed color: only `.opacity(…)` follows it",
                s.name
            ));
        }
        return Ok(Ink::Color(c.opacity(opacity)));
    }
    let mut name = match s.name.as_str() {
        "success" => "Success".to_owned(),
        "warning" => "Warning".to_owned(),
        "danger" => "Danger".to_owned(),
        _ => s.name.clone(),
    };
    let mut h = Hierarchy::Primary;
    for (i, (part, args)) in chain.iter().enumerate() {
        if args.is_some() {
            return Err(format!(
                "`.{part}(…)`: only `.opacity(…)`, at the end, follows a color"
            ));
        }
        match hierarchy(part) {
            Some(x) if i + 1 == chain.len() => h = x,
            _ => {
                name.push('.');
                name.push_str(part);
            }
        }
    }
    if !name.chars().next().is_some_and(char::is_uppercase) {
        return Err(format!(
            "`.{name}`: a color token starts with a capital (`.Accent`, `.Blue`)"
        ));
    }
    Ok(Token::named(&name).hierarchy(h).opacity(opacity))
}

pub fn to_ink(v: &Val) -> Result<Ink, String> {
    match v {
        Val::Color(c) => Ok(Ink::Color(*c)),
        Val::Sym(s) => token_ink(s),
        _ => Err(format!("a color or a token is expected, found {}", v.type_name())),
    }
}

pub fn to_paint(v: &Val) -> Result<Paint, String> {
    match v {
        Val::Paint(p) => Ok(p.clone()),
        Val::Color(c) => Ok(Paint::Solid(*c)),
        Val::Sym(s) => token_ink(s).map(Paint::from),
        _ => Err(format!(
            "a color, a token or a gradient is expected, found {}",
            v.type_name()
        )),
    }
}

/// A point by its name (`.topLeading`) or by its place in the view (`[0.2, 1]`, from its top left corner).
pub fn to_unit_point(v: &Val) -> Result<UnitPoint, String> {
    if let Val::Array(p) = v
        && let [x, y] = p.as_ref().as_slice()
        && let (Some(x), Some(y)) = (x.as_f64(), y.as_f64())
    {
        return Ok(UnitPoint::new(x as f32, y as f32));
    }
    let name = v
        .enum_name()
        .ok_or("a point is expected (`.topLeading`, `.center`, `[0.2, 1]`…)")?;
    unit_point(name).ok_or_else(|| format!("unknown point `.{name}`"))
}

/// The point of a name (`topLeading`).
pub fn unit_point(name: &str) -> Option<UnitPoint> {
    Some(match name {
        "topLeading" => UnitPoint::TOP_LEADING,
        "top" => UnitPoint::TOP,
        "topTrailing" => UnitPoint::TOP_TRAILING,
        "leading" => UnitPoint::LEADING,
        "center" => UnitPoint::CENTER,
        "trailing" => UnitPoint::TRAILING,
        "bottomLeading" => UnitPoint::BOTTOM_LEADING,
        "bottom" => UnitPoint::BOTTOM,
        "bottomTrailing" => UnitPoint::BOTTOM_TRAILING,
        _ => return None,
    })
}

fn to_edge(v: &Val) -> Result<Edge, String> {
    Ok(
        match v.enum_name().ok_or("an edge is expected (`.top`, `.leading`…)")? {
            "top" => Edge::Top,
            "bottom" => Edge::Bottom,
            "leading" => Edge::Leading,
            "trailing" => Edge::Trailing,
            n => return Err(format!("unknown edge `.{n}`")),
        },
    )
}

pub fn to_animation(v: &Val) -> Result<Animation, String> {
    let s = v
        .sym()
        .ok_or_else(|| format!("an animation is expected (`.smooth`…), found {}", v.type_name()))?;
    let a: &Args = s.args.as_deref().unwrap_or(&[]);
    let d = |i| num(a, i, "duration").unwrap_or(0.35);
    let mut anim = match s.name.as_str() {
        "smooth" => Animation::smooth(),
        "snappy" => Animation::snappy(),
        "bouncy" => Animation::bouncy(),
        "default" => Animation::default(),
        "linear" => Animation::linear(d(0)),
        "easeIn" => Animation::ease_in(d(0)),
        "easeOut" => Animation::ease_out(d(0)),
        "easeInOut" => Animation::ease_in_out(d(0)),
        "circEaseIn" => Animation::circ_ease_in(d(0)),
        "circEaseOut" => Animation::circ_ease_out(d(0)),
        "circEaseInOut" => Animation::circ_ease_in_out(d(0)),
        "timingCurve" => Animation::timing_curve(
            num(a, 0, "x1").unwrap_or(0.25),
            num(a, 1, "y1").unwrap_or(0.1),
            num(a, 2, "x2").unwrap_or(0.25),
            num(a, 3, "y2").unwrap_or(1.0),
            num(a, 4, "duration").unwrap_or(0.35),
        ),
        "spring" => Animation::spring(
            num(a, 0, "response").unwrap_or(0.5),
            num(a, 1, "damping").unwrap_or(0.825),
        ),
        "interpolatingSpring" => Animation::interpolating_spring(
            num(a, 0, "mass").unwrap_or(1.0),
            num(a, 1, "stiffness").unwrap_or(170.0),
            num(a, 2, "damping").unwrap_or(15.0),
        ),
        n => return Err(format!("unknown animation `.{n}`")),
    };
    for (m, args) in &s.chain {
        let a: &Args = args.as_deref().unwrap_or(&[]);
        let rev = arg(a, 1, "autoreverses").and_then(Val::as_bool).unwrap_or(false);
        anim = match m.as_str() {
            "delay" => anim.delay(num(a, 0, "seconds").unwrap_or(0.0)),
            "speed" => anim.speed(num(a, 0, "speed").unwrap_or(1.0)),
            "repeatCount" | "repeat" => anim.repeat(num(a, 0, "count").unwrap_or(1.0).max(0.0) as u32, rev),
            "repeatForever" => {
                anim.repeat_forever(arg(a, 0, "autoreverses").and_then(Val::as_bool).unwrap_or(false))
            }
            n => return Err(format!("unknown `.{n}` on an animation")),
        };
    }
    Ok(anim)
}

/// A material of the Veka Material System: `.abstractWaves(amplitude: 2, waveSize: 81, …)`, `.panel(…)`, the
/// matter of panels, or `.regular(…)` and the other levels of the blurred material, with the settings given.
pub fn to_material(v: &Val) -> Result<veka_ui::views::Material, String> {
    use veka_ui::{CornerRadii, Shape};
    let s = v.sym().ok_or_else(|| {
        format!(
            "material expected (`.regular`, `.panel` or `.abstractWaves(...)`), found {}",
            v.type_name()
        )
    })?;
    let a: &Args = s.args.as_deref().unwrap_or(&[]);
    if let Some((m, _)) = s.chain.first() {
        return Err(format!("`.{m}`: unknown on a material"));
    }
    match s.name.as_str() {
        name @ ("abstractWaves" | "panel" | "ultraThin" | "thin" | "regular" | "thick" | "ultraThick") => {
            const KNOWN: &[&str] = &[
                "amplitude",
                "waveSize",
                "speed",
                "intensity",
                "refraction",
                "dispersion",
                "highlight",
                "magnification",
                "blur",
                "opacity",
                "shape",
                "cornerRadius",
                "spectrum",
                "palette",
                "chroma",
                "interactive",
                "elastic",
                "frequency",
                "bend",
                "foldHeight",
                "fiberHeight",
                "fiberFrequency",
                "bezelHeight",
                "bezelWidth",
                "pressure",
                "pulse",
                "pulseSpeed",
                "pulseWidth",
                "pulseDecay",
                "reflection",
                "reflectionOffset",
                "shininess",
                "specular",
                "rim",
                "shadow",
                "tint",
                "veil",
                "clarity",
                "lens",
                "edgeRefraction",
                "edgeWidth",
                "foldLight",
                "edgeLight",
            ];
            for x in a.iter() {
                match x.0.as_deref() {
                    Some(l) if KNOWN.contains(&l) => {}
                    Some(l) => {
                        return Err(format!("`.{name}`: unknown setting `{l}` ({})", KNOWN.join(", ")));
                    }
                    None => return Err(format!("`.{name}`: settings are named (`amplitude: 0.65`)")),
                }
            }
            let mut w = match (name, veka_ui::Thickness::named(name)) {
                ("panel", _) => veka_ui::views::Material::panel(),
                (_, Some(level)) => veka_ui::views::Material::level(level),
                _ => veka_ui::views::Material::abstract_waves(),
            };
            let set = |label: &str, f: &mut f32| {
                if let Some(v) = num(a, usize::MAX, label) {
                    *f = v;
                }
            };
            set("amplitude", &mut w.amplitude);
            set("waveSize", &mut w.wave_size);
            set("speed", &mut w.speed);
            set("intensity", &mut w.intensity);
            set("refraction", &mut w.refraction);
            set("dispersion", &mut w.dispersion);
            set("highlight", &mut w.highlight);
            set("magnification", &mut w.magnification);
            set("blur", &mut w.blur);
            set("opacity", &mut w.opacity);
            let t = &mut w.tuning;
            for (label, f) in [
                ("frequency", &mut t.frequency),
                ("bend", &mut t.bend),
                ("foldHeight", &mut t.fold_height),
                ("fiberHeight", &mut t.fiber_height),
                ("fiberFrequency", &mut t.fiber_frequency),
                ("bezelHeight", &mut t.bezel_height),
                ("bezelWidth", &mut t.bezel_width),
                ("pressure", &mut t.pressure),
                ("pulse", &mut t.pulse),
                ("pulseSpeed", &mut t.pulse_speed),
                ("pulseWidth", &mut t.pulse_width),
                ("pulseDecay", &mut t.pulse_decay),
                ("reflection", &mut t.reflection),
                ("reflectionOffset", &mut t.reflection_offset),
                ("shininess", &mut t.shininess),
                ("specular", &mut t.specular),
                ("rim", &mut t.rim),
                ("shadow", &mut t.shadow),
                ("tint", &mut t.tint),
                ("veil", &mut t.veil),
                ("clarity", &mut t.clarity),
                ("lens", &mut t.lens),
                ("edgeRefraction", &mut t.edge_refraction),
                ("edgeWidth", &mut t.edge_width),
                ("foldLight", &mut t.fold_light),
                ("edgeLight", &mut t.edge_light),
            ] {
                set(label, f);
            }
            let corner = num(a, usize::MAX, "cornerRadius");
            let shape = match arg(a, usize::MAX, "shape").and_then(Val::enum_name) {
                Some("rectangle") => Some(Shape::Rectangle),
                Some("capsule") => Some(Shape::Capsule),
                Some("circle") => Some(Shape::Circle),
                Some("ellipse") => Some(Shape::Ellipse),
                Some("roundedRectangle") | None => {
                    corner.map(|r| Shape::RoundedRectangle(CornerRadii::all(r)))
                }
                Some(n) => {
                    return Err(format!(
                        "unknown shape `.{n}` (.rectangle, .roundedRectangle, .capsule, .circle, .ellipse)"
                    ));
                }
            };
            w.shape = shape.or(w.shape);
            if let Some(v) = arg(a, usize::MAX, "spectrum") {
                w.spectrum = Some(to_paint(v).map_err(|e| format!("`spectrum`: {e}"))?);
            }
            if let Some(v) = arg(a, usize::MAX, "palette") {
                let n = v.enum_name().unwrap_or("");
                w.palette = Some(veka_ui::views::WavesPalette::from_name(n).ok_or_else(|| {
                    format!(
                        "unknown palette `.{n}` ({})",
                        veka_ui::views::WavesPalette::NAMES
                            .map(|n| format!(".{n}"))
                            .join(", ")
                    )
                })?);
            }
            if let Some(v) = arg(a, usize::MAX, "chroma") {
                let n = v.enum_name().unwrap_or("");
                w.chroma = veka_ui::views::Chroma::from_name(n)
                    .ok_or_else(|| format!("unknown chroma `.{n}` (.always, .focus, .monochrome)"))?;
            }
            if let Some(v) = arg(a, usize::MAX, "interactive") {
                w.interactive = v.as_bool().ok_or("`interactive`: `true` or `false` expected")?;
            }
            if let Some(v) = arg(a, usize::MAX, "elastic") {
                w.elastic = v.as_bool().ok_or("`elastic`: `true` or `false` expected")?;
            }
            Ok(w.into())
        }
        n => Err(format!(
            "unknown material `.{n}` (.ultraThin, .thin, .regular, .thick, .ultraThick, .panel, .abstractWaves)"
        )),
    }
}

pub fn to_transition(v: &Val) -> Result<Transition, String> {
    let s = v
        .sym()
        .ok_or_else(|| format!("a transition is expected (`.opacity`…), found {}", v.type_name()))?;
    let a: &Args = s.args.as_deref().unwrap_or(&[]);
    let need = |i: usize, label: &str| {
        arg(a, i, label).ok_or_else(|| format!("`.{}`: `{label}` is missing", s.name))
    };
    let mut t = match s.name.as_str() {
        "opacity" => Transition::opacity(),
        "identity" => Transition::identity(),
        "slide" => Transition::slide(),
        "scale" => Transition::scale(num(a, 0, "scale").unwrap_or(0.0)),
        "move" => Transition::move_edge(to_edge(need(0, "edge")?)?),
        "push" => Transition::push(to_edge(need(0, "from")?)?),
        "offset" => Transition::offset(num(a, 0, "x").unwrap_or(0.0), num(a, 1, "y").unwrap_or(0.0)),
        "blur" => Transition::blur(num(a, 0, "radius").unwrap_or(8.0)),
        "zoom" => Transition::zoom_key(to_simple(need(0, "sourceID")?).key()),
        "asymmetric" => Transition::asymmetric(
            to_transition(need(0, "insertion")?)?,
            to_transition(need(1, "removal")?)?,
        ),
        n => return Err(format!("unknown transition `.{n}`")),
    };
    for (m, args) in &s.chain {
        let a: &Args = args.as_deref().unwrap_or(&[]);
        t = match m.as_str() {
            "combined" => t.combined(to_transition(
                arg(a, 0, "with").ok_or("`.combined`: a transition is expected")?,
            )?),
            n => return Err(format!("unknown `.{n}` on a transition")),
        };
    }
    Ok(t)
}

/// Colora's gradients: `LinearGradient([.Blue, .Teal], from: .top, to: .bottom)`…
pub fn gradient(name: &str, a: &Args) -> Option<Result<Paint, String>> {
    if !matches!(
        name,
        "LinearGradient" | "RadialGradient" | "EllipticalGradient" | "AngularGradient" | "MeshGradient"
    ) {
        return None;
    }
    let inks = || -> Result<Vec<Ink>, String> {
        let list = arg(a, 0, "colors").ok_or("a list of colors is expected")?;
        list.items()
            .ok_or("a list of colors is expected")?
            .iter()
            .map(to_ink)
            .collect()
    };
    let point = |label: &str| arg(a, usize::MAX, label).map(to_unit_point).transpose();
    // The default values are those of Rust: a missing argument changes nothing.
    let r = (|| -> Result<Paint, String> {
        Ok(match name {
            "LinearGradient" => {
                let mut g = LinearGradient::new(inks()?);
                if let Some(p) = point("from")? {
                    g = g.from(p);
                }
                if let Some(p) = point("to")? {
                    g = g.to(p);
                }
                g.into()
            }
            "RadialGradient" => {
                let mut g = RadialGradient::new(inks()?, num(a, 1, "radius").unwrap_or(100.0));
                if let Some(p) = point("center")? {
                    g = g.center(p);
                }
                if let Some(r) = num(a, usize::MAX, "startRadius") {
                    g = g.start_radius(r);
                }
                g.into()
            }
            "EllipticalGradient" => {
                let mut g = EllipticalGradient::new(inks()?);
                if let Some(p) = point("center")? {
                    g = g.center(p);
                }
                g.into()
            }
            "AngularGradient" => {
                let mut g = AngularGradient::new(inks()?);
                if let Some(p) = point("center")? {
                    g = g.center(p);
                }
                let (start, end) = (num(a, usize::MAX, "startAngle"), num(a, usize::MAX, "endAngle"));
                if start.is_some() || end.is_some() {
                    g = g.angles(start.unwrap_or(0.0), end.unwrap_or(360.0));
                }
                g.into()
            }
            "MeshGradient" => {
                let w = num(a, 0, "width").ok_or("`width` is missing")? as usize;
                let h = num(a, 1, "height").ok_or("`height` is missing")? as usize;
                let list = arg(a, 2, "colors")
                    .and_then(Val::items)
                    .ok_or("a list of colors is expected")?;
                let inks: Vec<Ink> = list.iter().map(to_ink).collect::<Result<_, _>>()?;
                let m = MeshGradient::grid(w, h, inks);
                if !m.is_valid() {
                    return Err(format!("MeshGradient: {w} × {h} points are expected"));
                }
                m.into()
            }
            _ => unreachable!(),
        })
    })();
    Some(r)
}

/// A simple value of the schema (for a `$name`): boolean, number, text, color.
pub(crate) fn to_simple(v: &Val) -> Value {
    match v {
        Val::Bool(b) => Value::Bool(*b),
        Val::Int(i) => Value::Int(*i),
        Val::Float(f) => Value::Float(*f),
        Val::Str(s) => Value::String(s.clone()),
        Val::Color(c) => Value::Color(*c),
        Val::Array(a) => Value::Array(a.iter().map(to_simple).collect()),
        other => Value::String(Rc::from(other.to_string())),
    }
}

impl Val {
    /// What a `$` binding gives (`Binding.get`), as a value: a boolean, a number, a text, a color or a
    /// list of them (anything else is `()`).
    pub fn from_binding(v: &Value) -> Val {
        match v {
            Value::Bool(b) => Val::Bool(*b),
            Value::Int(i) => Val::Int(*i),
            Value::Float(f) => Val::Float(*f),
            Value::String(s) | Value::Enum(s) => Val::Str(s.clone()),
            Value::Color(c) => Val::Color(*c),
            Value::Array(a) => Val::Array(Rc::new(a.iter().map(Val::from_binding).collect())),
            _ => Val::Unit,
        }
    }

    /// The value given to a `$` binding (`Binding.set`); the state keeps its type.
    pub fn to_binding(&self) -> Value {
        to_simple(self)
    }
}

/// The inverse of [`to_simple`], with the type of the old value (`None`: different type).
pub(crate) fn from_simple(v: &Value, old: &Val) -> Option<Val> {
    let new = match v {
        Value::Bool(b) => Val::Bool(*b),
        Value::Int(i) => match old {
            Val::Float(_) => Val::Float(*i as f64),
            _ => Val::Int(*i),
        },
        Value::Float(f) => Val::Float(*f),
        Value::String(s) | Value::Enum(s) => Val::Str(s.clone()),
        Value::Color(c) => Val::Color(*c),
        Value::Array(a) => Val::Array(Rc::new(
            a.iter()
                .map(|v| match v {
                    Value::Bool(b) => Val::Bool(*b),
                    Value::Int(i) => Val::Int(*i),
                    Value::Float(f) => Val::Float(*f),
                    Value::String(s) | Value::Enum(s) => Val::Str(s.clone()),
                    Value::Color(c) => Val::Color(*c),
                    _ => Val::Unit,
                })
                .collect(),
        )),
        _ => return None,
    };
    (std::mem::discriminant(&new) == std::mem::discriminant(old)).then_some(new)
}

/// Converts a value for a schema parameter of type `ty`.
pub fn to_param(
    v: &Val,
    entry: &veka_ui::schema::Entry,
    spec: &veka_ui::schema::ParamSpec,
) -> Result<Value, String> {
    if let Val::Sym(_) = v
        && let Some(name) = v.enum_name()
        && entry.accepts_token(spec.name, name)
    {
        return Ok(Value::Enum(Rc::from(name)));
    }
    to_schema(v, spec.ty)
}
pub fn to_schema(v: &Val, ty: ValueType) -> Result<Value, String> {
    let wrong = || format!("{} is expected, found {} ({v})", type_label(ty), v.type_name());
    Ok(match ty {
        ValueType::Bool => Value::Bool(v.as_bool().ok_or_else(wrong)?),
        ValueType::Number => match v {
            Val::Int(i) => Value::Int(*i),
            Val::Float(f) => Value::Float(*f),
            // `.frame(maxWidth: .infinity)`.
            Val::Sym(s) if s.name == "infinity" && s.args.is_none() && s.chain.is_empty() => {
                Value::Float(f64::INFINITY)
            }
            _ => return Err(wrong()),
        },
        ValueType::String => match v {
            Val::Str(s) => Value::String(s.clone()),
            _ => return Err(wrong()),
        },
        ValueType::Color => match v {
            Val::Color(c) => Value::Color(*c),
            _ => return Err(wrong()),
        },
        ValueType::Paint => Value::Paint(to_paint(v)?),
        ValueType::Theme => match v {
            Val::Theme(t) => Value::Theme(t.clone()),
            _ => return Err(wrong()),
        },
        ValueType::Enum(names) => {
            // `.circle.fill`: a name with dots (the variants of symbols).
            let dotted_name = |s: &Sym| {
                (s.args.is_none() && s.chain.iter().all(|(_, a)| a.is_none())).then(|| {
                    std::iter::once(s.name.as_str())
                        .chain(s.chain.iter().map(|(n, _)| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(".")
                })
            };
            // `.numericText(countsDown: true)`, `.numericText(value: n)` (`.contentTransition(…)`).
            if let Val::Sym(s) = v
                && s.name == "numericText"
                && s.chain.is_empty()
                && names.contains(&"numericText")
            {
                let name = match s.args.as_deref() {
                    Option::None | Some([]) => "numericText".to_owned(),
                    Some([(Some(k), b)]) if k == "countsDown" => match b.as_bool() {
                        Some(true) => "numericText.countsDown".to_owned(),
                        Some(false) => "numericText".to_owned(),
                        Option::None => return Err(format!("`countsDown:` takes a boolean, found {b}")),
                    },
                    Some([(Some(k), n)]) if k == "value" => match n {
                        Val::Int(i) => format!("numericText.value:{i}"),
                        Val::Float(f) => format!("numericText.value:{f}"),
                        _ => return Err(format!("`value:` takes a number, found {n}")),
                    },
                    _ => {
                        return Err(
                            "`.numericText()`, `.numericText(countsDown:)` or `.numericText(value:)` is expected"
                                .to_owned(),
                        );
                    }
                };
                return Ok(Value::Enum(Rc::from(name)));
            }
            let dotted = match v {
                // `.symbolEffect(.replace.magic)` (`.contentTransition(…)`): the effect's name.
                Val::Sym(s) if s.name == "symbolEffect" && s.chain.is_empty() => match s.args.as_deref() {
                    Some([(None, Val::Sym(inner))]) => dotted_name(inner),
                    _ => None,
                },
                Val::Sym(s) => dotted_name(s),
                _ => None,
            };
            let n = match &dotted {
                Some(d) => d.as_str(),
                None => v.enum_name().ok_or_else(wrong)?,
            };
            if !names.contains(&n) {
                return Err(format!(
                    "unknown `.{n}`; possible: {}",
                    names
                        .iter()
                        .map(|n| format!(".{n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            Value::Enum(Rc::from(n))
        }
        ValueType::Animation => {
            let animation = to_animation(v)?;
            if let Some(s) = v.sym()
                && let Some(args) = s.args.as_deref()
                && matches!(
                    s.name.as_str(),
                    "linear"
                        | "easeIn"
                        | "easeOut"
                        | "easeInOut"
                        | "circEaseIn"
                        | "circEaseOut"
                        | "circEaseInOut"
                        | "timingCurve"
                )
                && let Some(Val::Sym(token)) =
                    arg(args, if s.name == "timingCurve" { 4 } else { 0 }, "duration")
            {
                let duration = veka_ui::DurationToken::named(&token.name)
                    .filter(|_| token.chain.is_empty() && token.args.is_none())
                    .ok_or_else(|| "Expected .quick, .standard or .slow".to_owned())?;
                Value::Timed(animation, duration)
            } else {
                Value::Animation(animation)
            }
        }
        ValueType::Transition => Value::Transition(to_transition(v)?),
        ValueType::Material => Value::Material(Rc::new(to_material(v)?)),
        ValueType::Weight => match v {
            Val::Int(i) => Value::Int(*i),
            Val::Float(f) => Value::Float(*f),
            _ => to_schema(v, ValueType::Enum(veka_ui::schema::WEIGHTS))?,
        },
        ValueType::Action => return Err("an action is written between `{ }`".into()),
        ValueType::Binding => match v {
            Val::Binding(b) => Value::Binding(b.clone()),
            _ => {
                return Err(format!(
                    "a state is expected (`$name`), found {} ({v})",
                    v.type_name()
                ));
            }
        },
        ValueType::Any => match v {
            Val::Range(lo, hi) => Value::Array(Rc::from([Value::Int(*lo), Value::Int(hi - 1)])),
            Val::Array(a) => Value::Array(a.iter().map(to_simple).collect()),
            Val::Bool(b) => Value::Bool(*b),
            Val::Int(i) => Value::Int(*i),
            Val::Float(f) => Value::Float(*f),
            Val::Str(s) => Value::String(s.clone()),
            Val::Color(c) => Value::Color(*c),
            Val::Binding(b) => Value::Binding(b.clone()),
            other => Value::String(Rc::from(other.to_string())),
        },
    })
}

fn type_label(ty: ValueType) -> &'static str {
    match ty {
        ValueType::Bool => "a boolean",
        ValueType::Number => "a number",
        ValueType::String => "a string",
        ValueType::Color => "a color",
        ValueType::Paint => "a paint",
        ValueType::Theme => "a theme",
        ValueType::Enum(_) => "a name (`.leading`…)",
        ValueType::Action => "an action",
        ValueType::Animation => "an animation",
        ValueType::Transition => "a transition",
        ValueType::Material => "a material (`.regular`, `.panel` or `.abstractWaves(...)`)",
        ValueType::Weight => "a weight (`.bold` or a number from 1 to 1000)",
        ValueType::Binding => "a state (`$name`)",
        ValueType::Any => "a value",
    }
}

/// A state's value as kept by `@AppStorage` (JSON): booleans, numbers, texts, colors, `.symbols`
/// without arguments, arrays and records of those. `None` for what cannot be kept.
pub(crate) fn to_storage(v: &Val) -> Option<veka_ui::StorageValue> {
    use veka_ui::{Storable, StorageValue as J};
    Some(match v {
        Val::Bool(b) => J::Bool(*b),
        Val::Int(i) => J::from(*i),
        Val::Float(f) => J::from(*f),
        Val::Str(s) => J::String(s.to_string()),
        Val::Color(c) => c.to_storage(),
        Val::Sym(s) if s.args.is_none() && s.chain.is_empty() => J::String(s.name.clone()),
        Val::Array(a) => J::Array(a.iter().map(to_storage).collect::<Option<_>>()?),
        Val::Record(r) => J::Object(
            r.iter()
                .map(|(k, v)| Some((k.to_string(), to_storage(v)?)))
                .collect::<Option<_>>()?,
        ),
        Val::Unit => J::Null,
        Val::Dict(d) if d.keys().all(|k| matches!(k, DictKey::Str(_))) => J::Object(
            d.iter()
                .map(|(k, v)| Some((k.to_string(), to_storage(v)?)))
                .collect::<Option<_>>()?,
        ),
        // The keys of a JSON object are texts: the others are kept as pairs.
        Val::Dict(d) => J::Array(
            d.iter()
                .map(|(k, v)| Some(J::Array(vec![to_storage(&k.to_val())?, to_storage(v)?])))
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    })
}

/// A value kept by `@AppStorage`, read back as the type of `like` (the state's default). `None` when it
/// is not of that type.
pub(crate) fn from_storage(j: &veka_ui::StorageValue, like: &Val) -> Option<Val> {
    use veka_ui::Storable;
    Some(match like {
        Val::Bool(_) => Val::Bool(j.as_bool()?),
        Val::Int(_) => Val::Int(i64::from_storage(j)?),
        Val::Float(_) => Val::Float(j.as_f64()?),
        Val::Str(_) => Val::Str(Rc::from(j.as_str()?)),
        Val::Color(_) => Val::Color(Color::from_storage(j)?),
        Val::Sym(s) if s.args.is_none() && s.chain.is_empty() => Val::Sym(Rc::new(Sym {
            name: j.as_str()?.to_owned(),
            args: None,
            chain: Vec::new(),
        })),
        Val::Array(a) => {
            let items = j.as_array()?;
            match a.first() {
                // The type of an empty array's items is not known: they are kept as they are.
                None => Val::Array(Rc::new(items.iter().map(from_json).collect())),
                Some(first) => Val::Array(Rc::new(
                    items
                        .iter()
                        .map(|i| from_storage(i, first))
                        .collect::<Option<_>>()?,
                )),
            }
        }
        Val::Record(r) => {
            let o = j.as_object()?;
            Val::Record(Rc::new(
                r.iter()
                    .map(|(k, v)| {
                        Some((
                            k.clone(),
                            o.get(&**k).and_then(|x| from_storage(x, v)).unwrap_or(v.clone()),
                        ))
                    })
                    .collect::<Option<_>>()?,
            ))
        }
        Val::Unit => from_json(j),
        Val::Dict(d) => {
            let like = d.values().next();
            let value = |j| match like {
                Some(v) => from_storage(j, v),
                None => Some(from_json(j)),
            };
            let pairs: Option<Dict> = match j {
                veka_ui::StorageValue::Object(o) => o
                    .iter()
                    .map(|(k, v)| Some((DictKey::Str(Rc::from(k.as_str())), value(v)?)))
                    .collect(),
                veka_ui::StorageValue::Array(a) => a
                    .iter()
                    .map(|p| match p.as_array()?.as_slice() {
                        [k, v] => Some((DictKey::of(&from_json(k))?, value(v)?)),
                        _ => None,
                    })
                    .collect(),
                _ => None,
            };
            Val::Dict(Rc::new(pairs?))
        }
        _ => return None,
    })
}

/// A JSON value as it is: an object is a record, `null` is `nil`.
pub(crate) fn from_json(j: &veka_ui::StorageValue) -> Val {
    use veka_ui::StorageValue as J;
    match j {
        J::Null => Val::Unit,
        J::Bool(b) => Val::Bool(*b),
        J::Number(n) => match n.as_i64() {
            Some(i) => Val::Int(i),
            None => Val::Float(n.as_f64().unwrap_or(f64::NAN)),
        },
        J::String(s) => Val::Str(Rc::from(s.as_str())),
        J::Array(a) => Val::Array(Rc::new(a.iter().map(from_json).collect())),
        J::Object(o) => Val::record(o.iter().map(|(k, v)| (k.as_str(), from_json(v)))),
    }
}
