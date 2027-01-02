//! Data that flows through the tree, as in SwiftUI: custom environment values (`EnvironmentKey`), shared
//! models put in the environment (`environment_object`), and preferences that children give to their
//! ancestors (`PreferenceKey`).

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use veka_foundation::{Rect, Size};

use crate::element::Element;
use crate::env::Environment;
use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::shared::Shared;
use crate::tree::{NodeId, Tree};

// --- Environment values --------------------------------------------------------------------------

/// A value put in the environment of a subtree and read by any view inside it, as SwiftUI's
/// `EnvironmentKey`.
///
/// ```
/// # use veka_ui::prelude::*;
/// struct Compact;
/// impl EnvironmentKey for Compact {
///     type Value = bool;
///     fn default_value() -> bool { false }
/// }
///
/// fn row() -> impl View {
///     let compact = Environment::get::<Compact>();
///     Text("Row").padding(if compact { 2 } else { 8 })
/// }
/// let view = VStack![component(row)].environment::<Compact>(true);
/// ```
pub trait EnvironmentKey: 'static {
    type Value: Clone + 'static;
    /// The value of a view that has none above it.
    fn default_value() -> Self::Value;
    /// Two values that are the same: the views that read them may be kept as they are. To write (`a == b`)
    /// for a value put around many views.
    fn same(_a: &Self::Value, _b: &Self::Value) -> bool {
        false
    }
}

/// The key of an environment value: a type, or a name (for bindings: C, `.vk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvKey {
    Type(TypeId),
    Named(Rc<str>),
}

/// The primitive of `.environment::<K>(…)`, `.environment_object(…)` and `.environment_named(…)`.
#[derive(Clone)]
pub struct EnvValue {
    pub key: EnvKey,
    pub value: Rc<dyn Any>,
    /// Two values that are the same (the views that read them are not evaluated again).
    pub same: fn(&dyn Any, &dyn Any) -> bool,
}

impl std::fmt::Debug for EnvValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EnvValue({:?})", self.key)
    }
}

impl PartialEq for EnvValue {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && (Rc::ptr_eq(&self.value, &other.value) || (self.same)(&*self.value, &*other.value))
    }
}

impl Primitive for EnvValue {
    fn name(&self) -> &'static str {
        "environment"
    }
}

pub(crate) type EnvValues = Rc<Vec<EnvValue>>;

/// A view that reads `a` shows the same when it reads `b`.
pub(crate) fn same_values(a: &EnvValues, b: &EnvValues) -> bool {
    Rc::ptr_eq(a, b) || a == b
}

thread_local! {
    /// The values above the view being evaluated, the nearest first.
    static VALUES: RefCell<EnvValues> = RefCell::new(Rc::new(Vec::new()));
}

/// The environment values above `id` (and on it), the nearest first.
pub(crate) fn values_above(tree: &Tree, id: NodeId) -> EnvValues {
    let mut out: Vec<EnvValue> = Vec::new();
    let mut n = Some(id);
    while let Some(i) = n {
        let node = &tree.nodes[i];
        if let Some(v) = (node.prim.as_ref() as &dyn Any).downcast_ref::<EnvValue>()
            && !out.iter().any(|o| o.key == v.key)
        {
            out.push(v.clone());
        }
        n = node.parent;
    }
    Rc::new(out)
}

/// Runs `f` (the code of a view) with the environment values above `id`.
pub(crate) fn with_values_above<R>(tree: &Tree, id: NodeId, f: impl FnOnce() -> R) -> R {
    with_values_noted(tree, id, values_above(tree, id), f)
}

/// Runs `f` (the code of a view that `id` builds during layout) with `values` as the environment values.
pub(crate) fn with_values_noted<R>(tree: &Tree, id: NodeId, values: EnvValues, f: impl FnOnce() -> R) -> R {
    let (r, outside) = crate::state::watch_outside(|| with_values(values, f));
    if outside {
        tree.note_outside(id);
    }
    r
}

/// Runs `f` (the code of a view) with `values` as the environment values.
pub(crate) fn with_values<R>(values: EnvValues, f: impl FnOnce() -> R) -> R {
    let prev = VALUES.with(|v| v.replace(values));
    let r = f();
    VALUES.with(|v| v.replace(prev));
    r
}

/// Runs `f` with the value of `K` set to `value`, the other values unchanged.
pub(crate) fn with_value<K: EnvironmentKey, R>(value: K::Value, f: impl FnOnce() -> R) -> R {
    let mut values = vec![EnvValue {
        key: EnvKey::Type(TypeId::of::<K>()),
        value: Rc::new(value),
        same: same_key::<K>,
    }];
    VALUES.with(|v| values.extend(v.borrow().iter().cloned()));
    with_values(Rc::new(values), f)
}

fn lookup(key: &EnvKey) -> Option<Rc<dyn Any>> {
    VALUES.with(|v| v.borrow().iter().find(|v| v.key == *key).map(|v| v.value.clone()))
}

impl Environment {
    /// The value of `K` for the view being evaluated (inside a `component`), or `K`'s default.
    pub fn get<K: EnvironmentKey>() -> K::Value {
        lookup(&EnvKey::Type(TypeId::of::<K>()))
            .and_then(|v| v.downcast_ref::<K::Value>().cloned())
            .unwrap_or_else(K::default_value)
    }

    /// The shared model of type `T` put above the view being evaluated (`.environment_object`), as
    /// SwiftUI's `@Environment(Model.self)`.
    pub fn object<T: 'static>() -> Option<Shared<T>> {
        lookup(&EnvKey::Type(TypeId::of::<Shared<T>>())).and_then(|v| v.downcast_ref::<Shared<T>>().cloned())
    }

    /// The value put under `name` above the view being evaluated (`.environment_named`).
    pub fn named(name: &str) -> Option<Rc<dyn Any>> {
        lookup(&EnvKey::Named(Rc::from(name)))
    }
}

fn same_eq<T: PartialEq + 'static>(a: &dyn Any, b: &dyn Any) -> bool {
    match (a.downcast_ref::<T>(), b.downcast_ref::<T>()) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn same_key<K: EnvironmentKey>(a: &dyn Any, b: &dyn Any) -> bool {
    match (a.downcast_ref::<K::Value>(), b.downcast_ref::<K::Value>()) {
        (Some(a), Some(b)) => K::same(a, b),
        _ => false,
    }
}

fn never_same(_: &dyn Any, _: &dyn Any) -> bool {
    false
}

impl Element {
    /// Puts `value` in the environment of this view and the views inside it (`Environment::get::<K>()`).
    pub fn environment<K: EnvironmentKey>(self, value: K::Value) -> Element {
        self.wrap(EnvValue {
            key: EnvKey::Type(TypeId::of::<K>()),
            value: Rc::new(value),
            same: same_key::<K>,
        })
    }

    /// Puts a shared model in the environment of this view and the views inside it
    /// (`Environment::object::<T>()`), as SwiftUI's `.environment(model)`.
    pub fn environment_object<T: 'static>(self, model: Shared<T>) -> Element {
        self.wrap(EnvValue {
            key: EnvKey::Type(TypeId::of::<Shared<T>>()),
            value: Rc::new(model),
            same: same_eq::<Shared<T>>,
        })
    }

    /// Puts `value` under `name` in the environment (for bindings: C, `.vk`).
    pub fn environment_named(self, name: &str, value: Rc<dyn Any>) -> Element {
        self.environment_named_with(name, value, never_same)
    }

    /// [`environment_named`](Self::environment_named), with what tells whether two values are the same.
    #[doc(hidden)]
    pub fn environment_named_with(
        self,
        name: &str,
        value: Rc<dyn Any>,
        same: fn(&dyn Any, &dyn Any) -> bool,
    ) -> Element {
        self.wrap(EnvValue {
            key: EnvKey::Named(Rc::from(name)),
            value,
            same,
        })
    }
}

// --- Preferences ---------------------------------------------------------------------------------

/// A value that views give to their ancestors, as SwiftUI's `PreferenceKey`: the values of a subtree are
/// combined with `reduce`, in the order of the tree.
///
/// ```
/// # use veka_ui::prelude::*;
/// struct Title;
/// impl PreferenceKey for Title {
///     type Value = String;
///     fn default_value() -> String { String::new() }
///     fn reduce(value: &mut String, next: String) { if !next.is_empty() { *value = next } }
/// }
///
/// let view = VStack![Text("Page").preference::<Title>("Settings".into())]
///     .on_preference_change::<Title>(|title| println!("title: {title}"));
/// ```
pub trait PreferenceKey: 'static {
    type Value: Clone + PartialEq + 'static;
    /// The value of a subtree that gives none.
    fn default_value() -> Self::Value;
    /// Adds `next` (the value of the next view in the tree) to `value`.
    fn reduce(value: &mut Self::Value, next: Self::Value);
}

/// The key of a preference: a type, or a name (for bindings).
pub type PreferenceKeyId = EnvKey;

/// The primitive of `.preference::<K>(…)`: the value of this view and of the views inside it.
#[derive(Clone)]
pub struct PreferenceValue {
    pub key: PreferenceKeyId,
    pub value: Rc<dyn Any>,
}

impl std::fmt::Debug for PreferenceValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PreferenceValue({:?})", self.key)
    }
}

impl PartialEq for PreferenceValue {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && Rc::ptr_eq(&self.value, &other.value)
    }
}

impl Primitive for PreferenceValue {
    fn name(&self) -> &'static str {
        "preference"
    }
}

/// The values of `key` in the subtree of `id`, in the order of the tree. A `.preference` gives the value
/// of its whole subtree.
pub(crate) fn collect(tree: &Tree, id: NodeId, key: &PreferenceKeyId, out: &mut Vec<Rc<dyn Any>>) {
    let node = &tree.nodes[id];
    if let Some(p) = (node.prim.as_ref() as &dyn Any).downcast_ref::<PreferenceValue>()
        && p.key == *key
    {
        out.push(p.value.clone());
        return;
    }
    for c in tree.live_children_iter(id) {
        collect(tree, c, key, out);
    }
}

/// Combines the values of a subtree into one.
pub type ReduceFn = Rc<dyn Fn(Vec<Rc<dyn Any>>) -> Rc<dyn Any>>;
/// Tells whether two values are the same.
pub type SameFn = Rc<dyn Fn(&dyn Any, &dyn Any) -> bool>;
/// What `.on_preference_change` does with a value.
pub type PreferenceAction = Rc<dyn Fn(&dyn Any)>;
/// The view `.overlay_preference_value` builds from a value.
pub type PreferenceContent = Rc<dyn Fn(&dyn Any) -> Element>;

/// Combines the values of a subtree into one, and tells two values apart.
#[derive(Clone)]
pub struct Reducer {
    pub reduce: ReduceFn,
    pub same: SameFn,
}

impl Reducer {
    pub fn of<K: PreferenceKey>() -> Self {
        Reducer {
            reduce: Rc::new(|values| {
                let mut v = K::default_value();
                for x in values {
                    if let Some(x) = x.downcast_ref::<K::Value>() {
                        K::reduce(&mut v, x.clone());
                    }
                }
                Rc::new(v)
            }),
            same: Rc::new(same_eq::<K::Value>),
        }
    }
}

/// The primitive of `.on_preference_change::<K>(…)`.
#[derive(Clone)]
pub struct OnPreferenceChange {
    pub key: PreferenceKeyId,
    pub reducer: Reducer,
    pub action: PreferenceAction,
}

impl std::fmt::Debug for OnPreferenceChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OnPreferenceChange({:?})", self.key)
    }
}

impl PartialEq for OnPreferenceChange {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && Rc::ptr_eq(&self.action, &other.action)
    }
}

impl Primitive for OnPreferenceChange {
    fn name(&self) -> &'static str {
        "onPreferenceChange"
    }
}

/// The value an `.on_preference_change` saw last.
struct SeenPreference(Rc<dyn Any>);

/// Calls the `.on_preference_change` actions of the tree whose value changed (and the first time). The
/// actions are returned, to be called once the tree is no longer borrowed.
pub(crate) fn preference_changes(tree: &mut Tree, root: NodeId) -> Vec<Box<dyn FnOnce()>> {
    let watchers = tree.marked(root, crate::tree::marks::PREFERENCE);
    let mut calls: Vec<Box<dyn FnOnce()>> = Vec::new();
    for id in watchers {
        let prim = tree.nodes[id].prim.clone();
        let Some(w) = (prim.as_ref() as &dyn Any).downcast_ref::<OnPreferenceChange>() else {
            continue;
        };
        let mut values = Vec::new();
        for c in tree.live_children_iter(id) {
            collect(tree, c, &w.key, &mut values);
        }
        let value = (w.reducer.reduce)(values);
        let node = &mut tree.nodes[id];
        let changed = match node.state.downcast_ref::<SeenPreference>() {
            Some(seen) => !(w.reducer.same)(&*seen.0, &*value),
            None => true,
        };
        if changed {
            node.state = Box::new(SeenPreference(value.clone()));
            let action = w.action.clone();
            calls.push(Box::new(move || action(&*value)));
        }
    }
    calls
}

/// Builds a view from the value of a preference in the view it is laid over (`.overlay_preference_value`)
/// or under (`.background_preference_value`).
#[derive(Clone)]
pub struct PreferenceReader {
    pub key: PreferenceKeyId,
    pub reducer: Reducer,
    pub content: PreferenceContent,
}

impl std::fmt::Debug for PreferenceReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PreferenceReader({:?})", self.key)
    }
}

impl PartialEq for PreferenceReader {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && Rc::ptr_eq(&self.content, &other.content)
    }
}

impl Primitive for PreferenceReader {
    fn name(&self) -> &'static str {
        "PreferenceReader"
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        Size::new(p.width.unwrap_or(0.0), p.height.unwrap_or(0.0))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        // The value of the view it decorates: its siblings.
        let me = cx.node;
        let mut values = Vec::new();
        if let Some(parent) = cx.tree.nodes[me].parent {
            let siblings: Vec<NodeId> = cx.tree.live_children_iter(parent).filter(|&c| c != me).collect();
            for s in siblings {
                collect(cx.tree, s, &self.key, &mut values);
            }
        }
        let value = (self.reducer.reduce)(values);
        let element = with_values_above(cx.tree, me, || (self.content)(&*value));
        let child = match cx.children().first() {
            Some(&c) => cx.update_child(c, element),
            None => cx.insert_child(element),
        };
        for extra in cx.children().into_iter().skip(1) {
            cx.remove_child(extra);
        }
        cx.set_children(vec![child]);
        let s = cx.measure(child, Proposal::exact(rect.size));
        let at = Rect::new(
            rect.x() + (rect.width() - s.width) * 0.5,
            rect.y() + (rect.height() - s.height) * 0.5,
            s.width,
            s.height,
        );
        cx.place(child, at);
    }
}

impl Element {
    /// Gives `value` for `K` to the ancestors (instead of the values of the views inside this one).
    pub fn preference<K: PreferenceKey>(self, value: K::Value) -> Element {
        self.preference_keyed(EnvKey::Type(TypeId::of::<K>()), Rc::new(value))
    }

    /// [`preference`](Self::preference) by a key built at run time (bindings).
    pub fn preference_keyed(self, key: PreferenceKeyId, value: Rc<dyn Any>) -> Element {
        self.wrap(PreferenceValue { key, value })
    }

    /// Calls `action` with the value of `K` in this view (the values of the views inside it, combined),
    /// once it is known and each time it changes, after the frame is laid out.
    pub fn on_preference_change<K: PreferenceKey>(self, action: impl Fn(K::Value) + 'static) -> Element {
        self.on_preference_change_keyed(EnvKey::Type(TypeId::of::<K>()), Reducer::of::<K>(), move |v| {
            if let Some(v) = v.downcast_ref::<K::Value>() {
                action(v.clone());
            }
        })
    }

    /// [`on_preference_change`](Self::on_preference_change) by a key built at run time (bindings).
    pub fn on_preference_change_keyed(
        self,
        key: PreferenceKeyId,
        reducer: Reducer,
        action: impl Fn(&dyn Any) + 'static,
    ) -> Element {
        self.wrap(OnPreferenceChange {
            key,
            reducer,
            action: Rc::new(action),
        })
    }

    /// A view built from the value of `K` in this view, laid over it at its size (centered).
    pub fn overlay_preference_value<K: PreferenceKey>(
        self,
        content: impl Fn(K::Value) -> Element + 'static,
    ) -> Element {
        self.overlay(preference_reader::<K>(content))
    }

    /// A view built from the value of `K` in this view, behind it at its size (centered).
    pub fn background_preference_value<K: PreferenceKey>(
        self,
        content: impl Fn(K::Value) -> Element + 'static,
    ) -> Element {
        self.background_view(preference_reader::<K>(content))
    }
}

fn preference_reader<K: PreferenceKey>(content: impl Fn(K::Value) -> Element + 'static) -> Element {
    Element::new(
        PreferenceReader {
            key: EnvKey::Type(TypeId::of::<K>()),
            reducer: Reducer::of::<K>(),
            content: Rc::new(move |v| match v.downcast_ref::<K::Value>() {
                Some(v) => content(v.clone()),
                None => content(K::default_value()),
            }),
        },
        vec![],
    )
}
