//! `Element` : la description légère d'un morceau d'interface.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::primitive::Primitive;

/// Identité explicite d'un élément parmi ses frères (listes).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Int(i64),
    Str(Rc<str>),
}

impl From<String> for Key {
    fn from(v: String) -> Self {
        Key::Str(v.into())
    }
}
impl From<i64> for Key {
    fn from(v: i64) -> Self {
        Key::Int(v)
    }
}
impl From<i32> for Key {
    fn from(v: i32) -> Self {
        Key::Int(v as i64)
    }
}
impl From<&str> for Key {
    fn from(v: &str) -> Self {
        Key::Str(v.into())
    }
}

/// Une action (clic d'un bouton…). Clonable ; l'appel passe par un `RefCell` (un seul à la fois).
#[derive(Clone)]
pub struct Action(Rc<RefCell<dyn FnMut()>>);

impl Action {
    pub fn new(f: impl FnMut() + 'static) -> Self {
        Self(Rc::new(RefCell::new(f)))
    }

    pub fn call(&self) {
        // Une action qui se relance elle-même est ignorée plutôt que de paniquer.
        if let Ok(mut f) = self.0.try_borrow_mut() {
            f();
        }
    }
}

impl PartialEq for Action {
    /// La même action (le même rappel), pas une action qui fait la même chose.
    fn eq(&self, other: &Action) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Action")
    }
}

#[derive(Clone)]
pub(crate) enum ElementKind {
    Primitive {
        prim: Rc<dyn Primitive>,
        children: Vec<Element>,
    },
    Component {
        render: Rc<dyn Fn() -> Element>,
        type_id: TypeId,
        /// Distingue des vues qui partagent la même fonction (vues d'un fichier `.vk`).
        tag: u64,
        name: &'static str,
        /// What the code that made the view attached to it ([`component_with_data`]).
        data: Option<Rc<dyn Any>>,
    },
}

/// Description d'un morceau d'interface : un primitive (avec ses enfants) ou une vue composée.
/// Le cloner est peu coûteux (les primitives et les vues sont partagés).
#[derive(Clone)]
pub struct Element {
    pub(crate) kind: ElementKind,
    pub(crate) key: Option<Key>,
    /// Where the view is written among its siblings (see [`Element::add_site`]). Never with a `key`.
    pub(crate) site: Option<u64>,
    /// The declaration of a previewed source this view is built from (`.source_mark`).
    pub(crate) source: Option<crate::views::PackedSource>,
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ElementKind::Primitive { prim, children } => {
                let mut t = f.debug_tuple(prim.name());
                for c in children {
                    t.field(c);
                }
                t.finish()
            }
            ElementKind::Component { name, .. } => write!(f, "component({name})"),
        }
    }
}

impl Element {
    /// The data attached to a view made by [`component_with_data`], without building it.
    pub fn component_data(&self) -> Option<&Rc<dyn Any>> {
        match &self.kind {
            ElementKind::Component { data, .. } => data.as_ref(),
            ElementKind::Primitive { .. } => None,
        }
    }

    /// Un primitive et ses enfants.
    pub fn new(prim: impl Primitive, children: Vec<Element>) -> Self {
        Self {
            kind: ElementKind::Primitive {
                prim: Rc::new(prim),
                children,
            },
            key: None,
            site: None,
            source: None,
        }
    }

    /// Enveloppe cet élément dans `prim` (c'est ainsi que sont faits les modifiers). L'identité
    /// (`.id()`) passe à l'enveloppe : c'est elle qui est rangée parmi les frères.
    pub fn wrap(mut self, prim: impl Primitive) -> Self {
        let key = self.key.take();
        let site = self.site.take();
        let mut e = Element::new(prim, vec![self]);
        e.key = key;
        e.site = site;
        e
    }

    /// L'identité de la vue (`.id(…)`), s'il y en a une.
    pub fn id_key(&self) -> Option<&Key> {
        self.key.as_ref()
    }

    /// La vue a une identité (`.id(…)`).
    pub fn has_id(&self) -> bool {
        self.key.is_some()
    }

    /// Identité explicite parmi les frères.
    pub fn id(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self.site = None;
        self
    }

    /// Used by `.vk`: says where the view is written, so that it keeps its state when the views written
    /// before it come and go (an `if`, a `ForEach` that grows). `part` is its place at one level (a
    /// statement, a turn of a loop), around the place it already has. A view with an `.id()` does without.
    #[doc(hidden)]
    pub fn add_site(&mut self, part: u64) {
        if self.key.is_none() {
            let mut h = std::hash::DefaultHasher::new();
            std::hash::Hash::hash(&(part, self.site), &mut h);
            self.site = Some(std::hash::Hasher::finish(&h));
        }
    }

    /// The place that the views this one holds, such as the rows of a `ForEach`, are written in.
    pub(crate) fn site_around(&self) -> Option<u64> {
        self.site.or_else(|| {
            self.key.as_ref().map(|k| {
                let mut h = std::hash::DefaultHasher::new();
                std::hash::Hash::hash(k, &mut h);
                std::hash::Hasher::finish(&h)
            })
        })
    }

    /// Les enfants d'un élément primitif (rien pour une vue composée).
    pub fn children(&self) -> &[Element] {
        match &self.kind {
            ElementKind::Primitive { children, .. } => children,
            ElementKind::Component { .. } => &[],
        }
    }

    /// Le primitive, s'il y en a un et s'il est du type `P`.
    pub fn primitive<P: Primitive>(&self) -> Option<&P> {
        match &self.kind {
            ElementKind::Primitive { prim, .. } => (prim.as_ref() as &dyn Any).downcast_ref::<P>(),
            ElementKind::Component { .. } => None,
        }
    }

    /// Remplace le primitive s'il est du type `P` (sert aux modifiers propres à un type, comme `fill`).
    pub(crate) fn map_primitive<P: Primitive + Clone>(self, f: impl FnOnce(P) -> P) -> Result<Self, Self> {
        if let Some(p) = self.primitive::<P>() {
            let new = f(p.clone());
            let ElementKind::Primitive { children, .. } = self.kind else {
                unreachable!()
            };
            return Ok(Element {
                kind: ElementKind::Primitive {
                    prim: Rc::new(new),
                    children,
                },
                key: self.key,
                site: self.site,
                source: self.source,
            });
        }
        Err(self)
    }

    /// Noms de tous les primitives de l'arbre (les vues composées ne sont pas déroulées).
    pub fn primitive_names(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        fn walk(e: &Element, out: &mut Vec<&'static str>) {
            if let ElementKind::Primitive { prim, children } = &e.kind {
                out.push(prim.name());
                children.iter().for_each(|c| walk(c, out));
            }
        }
        walk(self, &mut out);
        out
    }
}

/// Tout ce qui peut devenir un [`Element`]. Une vue s'écrit `fn ma_vue() -> impl View`.
pub trait View {
    fn into_element(self) -> Element;
}

impl View for Element {
    fn into_element(self) -> Element {
        self
    }
}

/// Une vue composée avec son propre état : la fonction est ré-appelée quand cet état change.
///
/// ```
/// # use veka_ui::prelude::*;
/// fn ligne() -> impl View { Text("Bonjour") }
/// let e = VStack![component(ligne), component(ligne)];
/// ```
pub fn component<F, V>(render: F) -> Element
where
    F: Fn() -> V + 'static,
    V: View,
{
    Element {
        kind: ElementKind::Component {
            render: Rc::new(move || render().into_element()),
            type_id: TypeId::of::<F>(),
            tag: 0,
            name: std::any::type_name::<F>(),
            data: None,
        },
        key: None,
        site: None,
        source: None,
    }
}

/// Comme [`component`], pour des vues décrites par des données (un fichier `.vk`) : deux vues de même
/// `tag` sont la même vue (elles gardent leurs états), deux `tag` différents ne le sont jamais.
pub fn component_tagged(tag: u64, name: &'static str, render: impl Fn() -> Element + 'static) -> Element {
    component_with_data(tag, name, None, render)
}

/// Comme [`component_tagged`], avec des données que l'on relit sur l'élément sans construire la vue
/// ([`Element::component_data`]) : les arguments d'une vue de plugin, lus par la vue qui la contient.
pub fn component_with_data(
    tag: u64,
    name: &'static str,
    data: Option<Rc<dyn Any>>,
    render: impl Fn() -> Element + 'static,
) -> Element {
    Element {
        kind: ElementKind::Component {
            render: Rc::new(render),
            type_id: TypeId::of::<ComponentTagged>(),
            tag,
            name,
            data,
        },
        key: None,
        site: None,
        source: None,
    }
}

struct ComponentTagged;
