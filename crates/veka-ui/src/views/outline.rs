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
use crate::views::{Bind, Rectangle, Spacer, Text, stack, stack_aligned};
use veka_anima::Animation;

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

/// Le chevron qui tourne : `›` replié, `⌄` déplié (un quart de tour).
fn chevron(open: bool) -> Element {
    Text("›")
        .font(Font::Body)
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
        label: Text(title),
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
            .on_tap(move || set(!is_open));
            let mut parts = vec![header];
            if is_open {
                parts.push(
                    stack_aligned(Axis::Vertical, Alignment::Leading, Some(4.0), content.clone())
                        .padding_insets(Insets::new(0.0, CONTENT_INDENT, 0.0, 0.0)),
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
}

impl<T> OutlineGroupView<T> {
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
        } = self;
        component(move || {
            let open = State::new(HashSet::<Key>::new());
            // Les nœuds que l'utilisateur a changés : avec `expanded(true)`, c'est l'inverse du départ.
            let flipped = open.get();
            let mut rows = Vec::new();
            let walk = Walk {
                children: &children,
                row: &row,
                id: id.as_deref(),
                indent,
                open_all,
                flipped: &flipped,
                state: open,
            };
            walk.items(&roots, 0, "", &mut rows);
            stack_aligned(Axis::Vertical, Alignment::Leading, Some(0.0), rows)
        })
    }
}

/// Le parcours qui construit les lignes visibles.
struct Walk<'a, T> {
    children: &'a Children<T>,
    row: &'a Rc<dyn Fn(&T) -> Element>,
    id: Option<&'a NodeId<T>>,
    indent: f32,
    open_all: bool,
    flipped: &'a HashSet<Key>,
    state: State<HashSet<Key>>,
}

impl<T: Clone + 'static> Walk<'_, T> {
    fn items(&self, items: &[T], depth: usize, path: &str, out: &mut Vec<Element>) {
        for (i, item) in items.iter().enumerate() {
            let here = if path.is_empty() {
                i.to_string()
            } else {
                format!("{path}/{i}")
            };
            let key = self
                .id
                .and_then(|f| f(item))
                .unwrap_or_else(|| Key::Str(here.clone().into()));
            let kids = (self.children)(item);
            let is_open = !kids.is_empty() && (self.open_all != self.flipped.contains(&key));
            let state = self.state;
            let toggle_key = key.clone();
            let lead = if kids.is_empty() {
                Rectangle().fill(Color::Clear).frame(CHEVRON_WIDTH, CHEVRON_WIDTH)
            } else {
                chevron(is_open).on_tap(move || {
                    with_animation(Animation::smooth(), || {
                        state.update(|s| {
                            if !s.remove(&toggle_key) {
                                s.insert(toggle_key.clone());
                            }
                        });
                    });
                })
            };
            let line = stack(Axis::Horizontal, Some(4.0), vec![lead, (self.row)(item)])
                .padding_insets(Insets::new(0.0, depth as f32 * self.indent, 0.0, 0.0))
                .id(key);
            out.push(line);
            if is_open {
                self.items(&kids, depth + 1, &here, out);
            }
        }
    }
}
