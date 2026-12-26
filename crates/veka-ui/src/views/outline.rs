//! `DisclosureGroup` (un titre qui replie son contenu) et `OutlineGroup` (un arbre dont chaque
//! nœud se déplie), avec les noms de SwiftUI.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! DisclosureGroup("Fichiers", vec![Text("a.vk"), Text("b.vk")])
//! # }
//! ```

use std::collections::HashSet;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Color, Insets};

use crate::element::{Element, Key, View, component};
use crate::env::Font;
use crate::layout::{Alignment, Axis};
use crate::state::{State, with_animation};
use crate::views::{
    Bind, ForEach, ListPart, ListSelection, Rectangle, ScrollViewProxy, Spacer, Text, list, stack,
    stack_aligned,
};
use veka_anima::{Animation, Transition};

/// Les enfants d'un nœud.
type Children<T> = Rc<dyn Fn(&T) -> Vec<T>>;
/// L'identité d'un nœud (`None` : sa place dans l'arbre).
type NodeId<T> = dyn Fn(&T) -> Option<Key>;

/// La largeur de la colonne du chevron.
const CHEVRON_WIDTH: f32 = 14.0;
/// Le retrait d'un niveau de `OutlineGroup`, en points.
const INDENT: f32 = 16.0;
/// Le retrait du contenu d'un `DisclosureGroup`, en points.
const CONTENT_INDENT: f32 = 14.0;

/// The chevron that turns: to the right when folded, down when unfolded. A symbol, not a character: characters
/// are drawn upright whatever turns them.
fn chevron(open: bool) -> Element {
    crate::views::SystemImage("chevron.right")
        .font(Font::Caption)
        .foreground(Token::Foreground.secondary())
        .frame(CHEVRON_WIDTH, CHEVRON_WIDTH)
        .rotation_effect(if open { 90.0 } else { 0.0 })
        .animation(Some(Animation::smooth()), open)
}

/// Un titre, avec un chevron, qui montre ou cache son contenu, comme `DisclosureGroup` de SwiftUI.
///
/// `DisclosureGroup("Fichiers", vec![…])` garde son état tout seul (replié au départ) ;
/// `.is_expanded(état)` le relie à un état, `.expanded(true)` le déplie au départ.
#[allow(non_snake_case)]
pub fn DisclosureGroup(title: impl Into<String>, content: Vec<Element>) -> DisclosureGroupView {
    DisclosureGroupView {
        label: Text(Into::<String>::into(title)),
        content,
        expanded: None,
        open: false,
    }
}

/// Un `DisclosureGroup` en cours d'écriture.
#[derive(Clone)]
pub struct DisclosureGroupView {
    label: Element,
    content: Vec<Element>,
    expanded: Option<Bind<bool>>,
    open: bool,
}

impl DisclosureGroupView {
    /// Une vue quelconque à la place du titre.
    pub fn label(mut self, label: impl View) -> Self {
        self.label = label.into_element();
        self
    }

    /// Relie l'ouverture à un état (`State<bool>`, ou un `Bind`).
    pub fn is_expanded(mut self, expanded: impl Into<Bind<bool>>) -> Self {
        self.expanded = Some(expanded.into());
        self
    }

    /// Déplié au départ (sans état relié).
    pub fn expanded(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
}

impl View for DisclosureGroupView {
    fn into_element(self) -> Element {
        let DisclosureGroupView {
            label,
            content,
            expanded,
            open,
        } = self;
        component(move || {
            // Toujours créé, relié ou non : les états d'une vue gardent leur ordre d'appel.
            let own = State::new(open);
            let (is_open, set): (bool, Rc<dyn Fn(bool)>) = match &expanded {
                Some(b) => ((b.get)(), b.set.clone()),
                None => (own.get(), Rc::new(move |v| own.set(v))),
            };
            let header = stack(
                Axis::Horizontal,
                Some(4.0),
                vec![chevron(is_open), label.clone(), Spacer()],
            )
            .on_tap(move || with_animation(Animation::snappy(), || set(!is_open)));
            let mut parts = vec![header];
            if is_open {
                parts.push(
                    stack_aligned(Axis::Vertical, Alignment::Leading, Some(4.0), content.clone())
                        .padding_insets(Insets::new(0.0, CONTENT_INDENT, 0.0, 0.0))
                        // It comes from under its title.
                        .transition(Transition::offset(0.0, -8.0).combined(Transition::opacity())),
                );
            }
            stack_aligned(Axis::Vertical, Alignment::Leading, Some(4.0), parts)
        })
    }
}

/// Un arbre dont chaque nœud se déplie, comme `OutlineGroup` de SwiftUI : `roots` sont les nœuds du
/// premier niveau, `children` donne les enfants d'un nœud (aucun : une feuille) et `row` dessine un nœud.
/// Seuls les nœuds dépliés sont construits.
///
/// ```
/// # use veka_ui::prelude::*;
/// #[derive(Clone)]
/// struct Noeud { nom: String, enfants: Vec<Noeud> }
/// # fn vue(racine: Vec<Noeud>) -> impl View {
/// OutlineGroup(racine, |n| n.enfants.clone(), |n| Text(n.nom.clone()))
/// # }
/// ```
///
/// Les nœuds sont retrouvés par leur place dans l'arbre ; `.id(…)` leur donne une identité qui survit
/// aux changements de l'arbre (un chemin de fichier, par exemple).
#[allow(non_snake_case)]
pub fn OutlineGroup<T: Clone + 'static>(
    roots: Vec<T>,
    children: impl Fn(&T) -> Vec<T> + 'static,
    row: impl Fn(&T) -> Element + 'static,
) -> OutlineGroupView<T> {
    OutlineGroupView {
        roots,
        children: Rc::new(children),
        row: Rc::new(row),
        id: None,
        indent: INDENT,
        open_all: false,
        expanded: None,
        selection: ListSelection::None,
        reveal: None,
    }
}

/// Un `OutlineGroup` en cours d'écriture.
pub struct OutlineGroupView<T> {
    roots: Vec<T>,
    children: Children<T>,
    row: Rc<dyn Fn(&T) -> Element>,
    id: Option<Rc<NodeId<T>>>,
    indent: f32,
    open_all: bool,
    expanded: Option<Bind<HashSet<Key>>>,
    selection: ListSelection,
    reveal: Option<Bind<Option<Key>>>,
}

impl<T> OutlineGroupView<T> {
    /// The nodes open, kept in a state of the app (by their identity): the app opens and closes them
    /// itself, and keeps them as they are when the view is rebuilt. `expanded(true)` is then ignored.
    pub fn expanded_items(mut self, open: impl Into<Bind<HashSet<Key>>>) -> Self {
        self.expanded = Some(open.into());
        self
    }

    /// The rows can be chosen, as in a `List` (`State<Option<Key>>` or `State<HashSet<Key>>`): the tree is
    /// then shown in a list, which scrolls, with the keyboard of a list.
    pub fn selection(mut self, selection: impl Into<ListSelection>) -> Self {
        self.selection = selection.into();
        self
    }

    /// When the app puts a node's identity in `target`, its parents open and the view scrolls to it; then
    /// `target` goes back to `None`.
    pub fn reveal(mut self, target: impl Into<Bind<Option<Key>>>) -> Self {
        self.reveal = Some(target.into());
        self
    }
    /// L'identité d'un nœud (`None` : sa place dans l'arbre, `0/2/1`).
    pub fn id(mut self, id: impl Fn(&T) -> Option<Key> + 'static) -> Self {
        self.id = Some(Rc::new(id));
        self
    }

    /// Le retrait de chaque niveau, en points (16 par défaut).
    pub fn indent(mut self, points: f32) -> Self {
        self.indent = points;
        self
    }

    /// Tous les nœuds sont dépliés au départ.
    pub fn expanded(mut self, open: bool) -> Self {
        self.open_all = open;
        self
    }
}

impl<T: Clone + 'static> View for OutlineGroupView<T> {
    fn into_element(self) -> Element {
        let OutlineGroupView {
            roots,
            children,
            row,
            id,
            indent,
            open_all,
            expanded,
            selection,
            reveal,
        } = self;
        component(move || {
            let own = State::new(HashSet::<Key>::new());
            // Counts the changes made to a state of the app, which may not be watched (a C array).
            let tick = State::new(0u64);
            tick.get();
            // Without a state of the app: the nodes the user changed (with `expanded(true)`, the reverse of
            // the start). With one: the nodes open.
            let open = match &expanded {
                Some(b) => Opened::App(b.clone(), tick),
                None => Opened::Own {
                    flipped: own,
                    open_all,
                },
            };
            let shown = open.current();
            let mut rows = Vec::new();
            let walk = Walk {
                children: &children,
                row: &row,
                id: id.as_deref(),
                indent,
                shown: &shown,
                open: &open,
            };
            walk.items(&roots, 0, "", &mut rows);
            let mut e = if matches!(selection, ListSelection::None) {
                stack_aligned(Axis::Vertical, Alignment::Leading, Some(0.0), rows)
            } else {
                let rows = Rc::new(rows);
                let body = ForEach::from_fn(rows.len(), move |i| rows[i].clone());
                list(selection.clone(), vec![ListPart::Rows(body)])
            };
            if let Some(target) = &reveal {
                let (target, open, roots, children, id) = (
                    target.clone(),
                    open.clone(),
                    roots.clone(),
                    children.clone(),
                    id.clone(),
                );
                // Reads the target when it runs: the wrappers stay the same, so the list keeps its scroll.
                let go = move || {
                    let Some(key) = (target.get)() else { return };
                    let mut path = Vec::new();
                    if find(&roots, &key, &children, id.as_deref(), "", &mut path) {
                        for k in &path {
                            open.set(k, true);
                        }
                        ScrollViewProxy.scroll_to(key.clone(), None);
                    }
                    (target.set)(None);
                };
                let now = (reveal.as_ref().expect("a target").get)();
                // When the view appears with a target, then each time the target changes.
                let go2 = go.clone();
                e = e.on_appear(go2).on_change(now, go);
            }
            e
        })
    }
}

/// Where the open nodes are kept.
#[derive(Clone)]
enum Opened {
    App(Bind<HashSet<Key>>, State<u64>),
    Own {
        flipped: State<HashSet<Key>>,
        open_all: bool,
    },
}

/// The nodes open now, as a set to read while building the rows.
enum Shown {
    Open(HashSet<Key>),
    Flipped(HashSet<Key>, bool),
}

impl Shown {
    fn is_open(&self, key: &Key) -> bool {
        match self {
            Shown::Open(s) => s.contains(key),
            Shown::Flipped(s, all) => *all != s.contains(key),
        }
    }
}

impl Opened {
    fn current(&self) -> Shown {
        match self {
            Opened::App(b, _) => Shown::Open((b.get)()),
            Opened::Own { flipped, open_all } => Shown::Flipped(flipped.get(), *open_all),
        }
    }

    fn set(&self, key: &Key, on: bool) {
        match self {
            Opened::App(b, tick) => {
                let mut s = (b.get)();
                let changed = if on { s.insert(key.clone()) } else { s.remove(key) };
                if changed {
                    (b.set)(s);
                    tick.update(|t| *t += 1);
                }
            }
            Opened::Own { flipped, open_all } => {
                // Flipped when its state differs from the start.
                let flip = on != *open_all;
                if flipped.get().contains(key) != flip {
                    flipped.update(|s| {
                        if flip {
                            s.insert(key.clone());
                        } else {
                            s.remove(key);
                        }
                    });
                }
            }
        }
    }
}

/// The identity of a node at `here` (its place in the tree, `0/2/1`, without `.id`).
fn key_of<T>(item: &T, id: Option<&NodeId<T>>, here: &str) -> Key {
    id.and_then(|f| f(item))
        .unwrap_or_else(|| Key::Str(here.to_string().into()))
}

fn place(path: &str, i: usize) -> String {
    if path.is_empty() {
        i.to_string()
    } else {
        format!("{path}/{i}")
    }
}

/// Finds `target` under `items`: `path` gets the identities of its parents, from the top.
fn find<T>(
    items: &[T],
    target: &Key,
    children: &Children<T>,
    id: Option<&NodeId<T>>,
    path_here: &str,
    path: &mut Vec<Key>,
) -> bool {
    for (i, item) in items.iter().enumerate() {
        let here = place(path_here, i);
        let key = key_of(item, id, &here);
        if &key == target {
            return true;
        }
        path.push(key);
        if find(&children(item), target, children, id, &here, path) {
            return true;
        }
        path.pop();
    }
    false
}

/// Le parcours qui construit les lignes visibles.
struct Walk<'a, T> {
    children: &'a Children<T>,
    row: &'a Rc<dyn Fn(&T) -> Element>,
    id: Option<&'a NodeId<T>>,
    indent: f32,
    shown: &'a Shown,
    open: &'a Opened,
}

impl<T: Clone + 'static> Walk<'_, T> {
    fn items(&self, items: &[T], depth: usize, path: &str, out: &mut Vec<Element>) {
        for (i, item) in items.iter().enumerate() {
            let here = place(path, i);
            let key = key_of(item, self.id, &here);
            let kids = (self.children)(item);
            let is_open = !kids.is_empty() && self.shown.is_open(&key);
            let open = self.open.clone();
            let toggle_key = key.clone();
            let lead = if kids.is_empty() {
                Rectangle().fill(Color::Clear).frame(CHEVRON_WIDTH, CHEVRON_WIDTH)
            } else {
                chevron(is_open).on_tap(move || {
                    with_animation(Animation::smooth(), || open.set(&toggle_key, !is_open));
                })
            };
            let mut line = stack(Axis::Horizontal, Some(4.0), vec![lead, (self.row)(item)])
                .padding_insets(Insets::new(0.0, depth as f32 * self.indent, 0.0, 0.0))
                .id(key.clone());
            line.key = Some(key);
            out.push(line);
            if is_open {
                self.items(&kids, depth + 1, &here, out);
            }
        }
    }
}
