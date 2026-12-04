//! `Menu`, `.contextMenu`, `.toolbar` et `TabView`, avec les noms de SwiftUI. Les menus sont dessinés
//! par Veka dans la fenêtre (les menus du système viendront plus tard).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! Menu("Fichier", vec![
//!     Button("Ouvrir…", || {}),
//!     Divider(),
//!     Button("Quitter", || {}),
//! ])
//! # }
//! ```

use std::any::Any;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Point, Rect, Size};

use crate::element::{Action, Element, Key};
use crate::env::Font;
use crate::layout::{Axis, Flex};
use crate::primitive::{DismissOverlay, EventCx, EventResult, LayoutCx, Primitive, Proposal};
use crate::views::controls::hide;
use crate::views::{
    Bind, ButtonPrim, Divider, DividerPrim, MenuItemPrim, MenuMessage, MenuPrim, PickerPrim, PickerStyle,
    Rectangle, Spacer, TextPrim, stack,
};

/// Les actions des lignes d'un menu : `None` pour un filet ou un texte.
type Actions = Rc<Vec<Option<Action>>>;

/// Le menu (la couche) et les actions de ses lignes, à partir des vues : un `Button` devient une ligne
/// qu'on choisit, un `Divider` un filet, le reste une ligne de texte qu'on ne choisit pas.
fn menu_rows(items: Vec<Element>) -> (Element, Actions) {
    let mut rows = Vec::with_capacity(items.len());
    let mut inert = Vec::with_capacity(items.len());
    let mut actions = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        if item.primitive::<DividerPrim>().is_some() {
            rows.push(Divider().padding_hv(0, 3));
            inert.push(true);
            actions.push(None);
        } else if let Some(b) = item.primitive::<ButtonPrim>() {
            let label = item
                .children()
                .first()
                .cloned()
                .unwrap_or_else(|| crate::views::Text(""));
            actions.push(Some(b.action.clone()));
            rows.push(Element::new(
                MenuItemPrim {
                    index: i,
                    inert: false,
                },
                vec![label],
            ));
            inert.push(false);
        } else {
            rows.push(Element::new(
                MenuItemPrim {
                    index: i,
                    inert: true,
                },
                vec![item],
            ));
            inert.push(true);
            actions.push(None);
        }
    }
    let menu = Element::new(MenuPrim { current: None, inert }, rows);
    (menu, Rc::new(actions))
}

fn run(actions: &Actions, i: usize) -> Option<Action> {
    actions.get(i).and_then(|a| a.clone())
}

/// Un bouton qui ouvre un menu, comme `Menu` de SwiftUI. Les `Button` du contenu sont les lignes, les
/// `Divider` des filets.
#[allow(non_snake_case)]
pub fn Menu(title: impl Into<String>, items: Vec<Element>) -> Element {
    let (menu, actions) = menu_rows(items);
    let index = Bind::new(
        || Some(0usize),
        move |i: Option<usize>| {
            if let Some(a) = i.and_then(|i| run(&actions, i)) {
                a.call();
            }
        },
    );
    Element::new(
        PickerPrim {
            index,
            style: PickerStyle::Menu,
        },
        vec![
            crate::views::Text(""),
            crate::views::Text(title),
            crate::views::Text("⌄").font(Font::Caption),
            menu,
        ],
    )
}

/// Le primitive de `.context_menu` : ses enfants sont la vue et le menu.
#[derive(Clone)]
pub struct ContextMenuPrim {
    actions: Actions,
}

impl std::fmt::Debug for ContextMenuPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ContextMenu({})", self.actions.len())
    }
}

/// L'état d'un menu contextuel : ouvert, et où (le point du clic).
#[derive(Default)]
pub struct ContextMenuState {
    open: bool,
    anchor: Point,
}

/// Le message d'un clic droit, envoyé de la vue sous le pointeur vers ses parents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextRequest {
    pub position: Point,
}

impl Primitive for ContextMenuPrim {
    fn name(&self) -> &'static str {
        "contextMenu"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<ContextMenuState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        match cx.children().first() {
            Some(&c) => cx.measure(c, p),
            None => Size::ZERO,
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let ch = cx.children();
        let (Some(&content), Some(&menu)) = (ch.first(), ch.get(1)) else {
            return;
        };
        cx.place(content, rect);
        let (open, anchor) = cx.state_and_text::<ContextMenuState, _>(|st, _, _| (st.open, st.anchor));
        if open {
            // Au point du clic, sans sortir de la fenêtre.
            let win = cx.window_rect();
            let s = cx.measure(menu, Proposal::new(None, None));
            let x = anchor.x.min(win.max_x() - s.width).max(win.x());
            let y = anchor.y.min(win.max_y() - s.height).max(win.y());
            let r = Rect::new(x, y, s.width, s.height);
            cx.measure(menu, Proposal::exact(r.size));
            cx.place(menu, r);
        } else {
            hide(cx, menu, rect.origin);
        }
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let st = cx.state::<ContextMenuState>();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            relayout: true,
            ..Default::default()
        };
        if let Some(c) = message.downcast_ref::<ContextRequest>() {
            st.open = true;
            st.anchor = c.position;
        } else if message.is::<DismissOverlay>() {
            st.open = false;
        } else if let Some(MenuMessage::Choose(i)) = message.downcast_ref::<MenuMessage>() {
            st.open = false;
            r.action = run(&self.actions, *i);
        } else {
            return EventResult::default();
        }
        r
    }
}

impl Element {
    /// Un menu qui s'ouvre au clic droit sur la vue, comme `.contextMenu` de SwiftUI.
    pub fn context_menu(mut self, items: Vec<Element>) -> Element {
        let (menu, actions) = menu_rows(items);
        let key = self.key.take();
        let mut e = Element::new(ContextMenuPrim { actions }, vec![self, menu]);
        e.key = key;
        e
    }

    /// Une barre d'outils au-dessus de la vue, comme `.toolbar` de SwiftUI : les `items` sont rangés de
    /// gauche à droite, un `Spacer()` pousse les suivants à droite.
    pub fn toolbar(self, items: Vec<Element>) -> Element {
        let all = Flex::new().max(f32::INFINITY);
        let bar = stack(Axis::Horizontal, Some(8.0), items)
            .padding_hv(12, 6)
            .frame_flex(all, Flex::new());
        stack(
            Axis::Vertical,
            Some(0.0),
            vec![bar, Divider(), self.frame_flex(all, all)],
        )
    }
}

// --- TabView -----------------------------------------------------------------------------------------

/// Le titre d'un onglet : `.tab_item("Fichiers")`.
#[derive(Clone, Debug, PartialEq)]
pub struct TabItemPrim {
    pub title: String,
}

impl Primitive for TabItemPrim {
    fn name(&self) -> &'static str {
        "tabItem"
    }
}

impl Element {
    /// Le titre de l'onglet que cette vue remplit dans un `TabView`, comme `.tabItem` de SwiftUI.
    pub fn tab_item(self, title: impl Into<String>) -> Element {
        self.wrap(TabItemPrim { title: title.into() })
    }
}

/// Des onglets : une barre de titres et la vue de l'onglet choisi, comme `TabView` de SwiftUI.
/// Chaque onglet est un triplet (valeur de `selection`, titre, vue). Seule la vue choisie est construite.
#[allow(non_snake_case)]
pub fn TabView<T: Clone + PartialEq + 'static>(
    selection: impl Into<Bind<T>>,
    tabs: impl IntoIterator<Item = (T, impl Into<String>, Element)>,
) -> Element {
    let sel = selection.into();
    let (mut values, mut titles, mut contents) = (Vec::new(), Vec::new(), Vec::new());
    for (v, t, c) in tabs {
        values.push(v);
        titles.push(t.into());
        contents.push(c);
    }
    let values = Rc::new(values);
    let (v1, v2) = (values.clone(), values);
    let get = sel.get.clone();
    let index = Bind::new(
        move || {
            let cur = get();
            v1.iter().position(|v| *v == cur)
        },
        move |i: Option<usize>| {
            if let Some(v) = i.and_then(|i| v2.get(i)) {
                (sel.set)(v.clone());
            }
        },
    );
    tab_view_element(titles, contents, index)
}

/// Un `TabView` à partir des titres, des vues et de la place de l'onglet choisi (le `.vk`, le C).
pub fn tab_view_element(titles: Vec<String>, contents: Vec<Element>, index: Bind<Option<usize>>) -> Element {
    let current = (index.get)().filter(|&i| i < contents.len());
    let mut tabs = Vec::with_capacity(titles.len());
    for (i, title) in titles.into_iter().enumerate() {
        let on = current == Some(i);
        let set = index.set.clone();
        let label = crate::views::Text(title)
            .foreground(if on { Token::Foreground } else { Token::Placeholder })
            .padding_hv(12, 6);
        let line = Rectangle()
            .fill(if on { Token::Accent } else { Token::Clear })
            .frame_height(2);
        tabs.push(stack(Axis::Vertical, Some(0.0), vec![label, line]).on_tap(move || set(Some(i))));
    }
    tabs.push(Spacer());
    let all = Flex::new().max(f32::INFINITY);
    let bar = stack(Axis::Horizontal, Some(0.0), tabs).frame_flex(all, Flex::new());
    let body = current
        .and_then(|i| contents.into_iter().nth(i))
        .unwrap_or_else(|| crate::views::Text(""));
    stack(
        Axis::Vertical,
        Some(0.0),
        vec![bar, Divider(), body.frame_flex(all, all)],
    )
}

/// Le titre et la valeur d'un onglet d'après sa vue : `.tab_item(…)` (sinon son texte) et `.id(…)`.
pub fn tab_parts(e: &Element, index: usize) -> (String, Option<Key>) {
    let title = e
        .primitive::<TabItemPrim>()
        .map(|t| t.title.clone())
        .or_else(|| e.primitive::<TextPrim>().map(|t| t.content.clone()))
        .unwrap_or_else(|| format!("Onglet {}", index + 1));
    (title, e.id_key().cloned())
}
