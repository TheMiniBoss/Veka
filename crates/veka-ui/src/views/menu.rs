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
use veka_graphics::Paint;

use crate::element::{Action, Element, Key};
use crate::env::Font;
use crate::layout::{Axis, Flex};
use crate::primitive::{DismissOverlay, EventCx, EventResult, LayoutCx, PaintCx, Primitive, Proposal};
use crate::tree::{NodeId, Tree};
use crate::views::controls::{beside, hide, menu_layer, menu_room, menu_size, menu_y};
use crate::views::{
    Bind, ButtonPrim, Divider, DividerPrim, MenuItemPrim, MenuMessage, PickerPrim, PickerStyle, Rectangle,
    Spacer, TextPrim, stack,
};

/// Les actions des lignes d'un menu : `None` pour un filet ou un texte.
pub(crate) type Actions = Rc<Vec<Option<Action>>>;

/// The items of a menu with its sections opened: a [`Section`](crate::views::Section) gives a separator
/// (but at the top), its title as a line that is not chosen, then its rows.
pub(crate) fn flatten(items: Vec<Element>) -> Vec<Element> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(sec) = item.primitive::<crate::views::SectionRows>() {
            let sec = sec.0.clone();
            if !out.is_empty() {
                out.push(Divider());
            }
            if let Some(h) = sec.header {
                out.push(h.font(Font::Caption).foreground(Token::Gray));
            }
            for rows in sec.rows {
                for i in 0..rows.count {
                    out.extend(flatten(vec![(rows.build)(i)]));
                }
            }
        } else {
            out.push(item);
        }
    }
    out
}

/// The check of a menu line, drawn (the fonts of Veka have no `✓`). Named `Checkmark` when it shows,
/// `CheckmarkOff` when it only keeps the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckmarkPrim {
    pub on: bool,
}

impl Primitive for CheckmarkPrim {
    fn name(&self) -> &'static str {
        if self.on { "Checkmark" } else { "CheckmarkOff" }
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, _p: Proposal) -> Size {
        Size::new(10.0, 14.0)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if !self.on {
            return;
        }
        let env = cx.env().clone();
        let color = env.color(&env.foreground);
        let c = rect.center();
        let mut path = veka_graphics::Path::new();
        path.move_to(Point::new(c.x - 4.0, c.y + 0.5))
            .line_to(Point::new(c.x - 1.2, c.y + 3.3))
            .line_to(Point::new(c.x + 4.0, c.y - 3.5));
        let style = veka_graphics::StrokeStyle {
            cap: veka_graphics::LineCap::Round,
            join: veka_graphics::LineJoin::Round,
            ..veka_graphics::StrokeStyle::new(1.7)
        };
        cx.list().stroke_path(std::sync::Arc::new(path), color, style);
    }
}

/// A drawn check, shown when `on`; it keeps its room either way.
pub(crate) fn checkmark(on: bool) -> Element {
    Element::new(CheckmarkPrim { on }, Vec::new())
}

/// The room between a title and what sits at the trailing edge of its line (a shortcut, an arrow): at least
/// 24 points, and all the room left in a wider menu.
fn trailing_spacer() -> Element {
    Element::new(crate::layout::Spacer { min_length: 24.0 }, Vec::new())
}

/// A line of a menu: its label on the leading side and, if any, a shortcut on the trailing side.
fn line(label: Element, shortcut: Option<String>, check: Option<bool>) -> Element {
    let mut parts = Vec::with_capacity(4);
    if let Some(on) = check {
        parts.push(checkmark(on).frame_width(12));
    }
    parts.push(label);
    if let Some(s) = shortcut {
        parts.push(trailing_spacer());
        parts.push(crate::views::Text(s).foreground(Token::Gray));
    }
    if parts.len() == 1 {
        return parts.pop().expect("a label");
    }
    stack(Axis::Horizontal, Some(6.0), parts)
}

/// The text of a `Text` or of a `Label`, under its modifiers, or what a screen reader says of the view;
/// `""` without one.
pub(crate) fn text_of(e: &Element) -> String {
    if let Some(t) = e.primitive::<TextPrim>() {
        return t.content.clone();
    }
    if let Some(l) = e
        .primitive::<crate::views::AccessibilityPrim>()
        .and_then(|a| a.label.clone())
    {
        return l;
    }
    e.children()
        .iter()
        .map(text_of)
        .find(|t| !t.is_empty())
        .unwrap_or_default()
}

/// The shortcut of an item, as menus show it on this platform.
fn shortcut_text(k: &crate::views::KeyboardShortcut) -> String {
    veka_foundation::shortcut_label(k.key, k.modifiers, cfg!(target_os = "macos"))
}

/// Le menu (la couche) et les actions de ses lignes, à partir des vues :
/// - un `Button` devient une ligne qu'on choisit, avec son raccourci à droite s'il en a un
///   (`.keyboard_shortcut`, qui marche aussi menu fermé) ;
/// - un `Toggle`, une ligne cochée ou non, qui l'inverse ;
/// - un `Menu`, un sous-menu qui s'ouvre au survol ;
/// - un `Picker`, un sous-menu de ses choix, le choix courant coché ;
/// - une `Section`, un filet, son titre et ses lignes ;
/// - un `Divider`, un filet ; `.disabled(true)`, une ligne pâle qu'on ne choisit pas ;
/// - le reste, une ligne de texte qu'on ne choisit pas.
pub(crate) fn menu_rows(items: Vec<Element>) -> (Element, Actions) {
    let items = flatten(items);
    let mut rows = Vec::with_capacity(items.len());
    let mut inert = Vec::with_capacity(items.len());
    let mut actions = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        // The wrappers that a menu reads: a shortcut, a disabled line.
        let mut item = item;
        let mut shortcut = None;
        // A shortcut that the line only shows (a command of the system, run by the system or the host).
        let mut hint_only = false;
        let mut disabled = false;
        // `.role(ButtonRole::Destructive)`: the line's label takes the danger color.
        let mut destructive = false;
        // A `.help` on the item: the row keeps it (a tooltip on a submenu row too).
        let mut help = None;
        loop {
            if let Some(k) = item.primitive::<crate::views::KeyboardShortcut>() {
                if *k != crate::views::KeyboardShortcut::NONE {
                    shortcut = Some(k.clone());
                }
            } else if let Some(h) = item.primitive::<crate::views::MenuShortcutHint>() {
                shortcut = Some(crate::views::KeyboardShortcut {
                    key: h.key,
                    modifiers: h.modifiers,
                });
                hint_only = true;
            } else if item.primitive::<crate::views::StandardCommandMark>().is_some() {
                // Read by the menu bar of the system.
            } else if let Some(d) = item.primitive::<crate::views::DisabledPrim>() {
                disabled |= d.disabled;
            } else if let Some(r) = item.primitive::<crate::views::ButtonRoleMark>() {
                destructive |= r.0 == crate::views::ButtonRole::Destructive;
            } else if let Some(h) = item.primitive::<crate::views::HelpPrim>() {
                help.get_or_insert_with(|| h.clone());
            } else if item.primitive::<crate::views::OverflowPriorityPrim>().is_some()
                || item.primitive::<crate::views::EnvModifier>().is_some()
                || item.primitive::<crate::layout::Frame>().is_some()
                || item.primitive::<crate::layout::FlexFrame>().is_some()
            {
                // Read by an `OverflowStack`, or the look or size of a control in a row: not of a line.
            } else {
                break;
            }
            match item.children().first() {
                Some(c) => item = c.clone(),
                None => break,
            }
        }
        let item_row = |label: Element, action: Option<Action>, check: Option<bool>| {
            let row = Element::new(
                MenuItemPrim {
                    index: i,
                    inert: disabled,
                    fill: shortcut.is_some(),
                    action: action.clone().filter(|_| !disabled),
                },
                vec![line(label, shortcut.as_ref().map(shortcut_text), check)],
            );
            let row = match shortcut {
                Some(k) if !disabled && !hint_only => row.wrap(k.clone()),
                _ => row,
            };
            if disabled {
                row.opacity(crate::views::DISABLED_OPACITY)
            } else {
                row
            }
        };
        if item.primitive::<DividerPrim>().is_some() {
            rows.push(Divider().padding_hv(0, 3));
            inert.push(true);
            actions.push(None);
        } else if let Some(b) = item.primitive::<ButtonPrim>() {
            let mut label = item
                .children()
                .first()
                .cloned()
                .unwrap_or_else(|| crate::views::Text(""));
            if destructive {
                label = Element::new(
                    DestructivePrim { index: i },
                    vec![label.foreground(Token::Danger)],
                );
            }
            let a = b.action.clone();
            rows.push(item_row(label, Some(a.clone()), None));
            inert.push(disabled);
            actions.push((!disabled).then_some(a));
        } else if let Some(t) = item.primitive::<crate::views::TogglePrim>() {
            let on = (t.is_on.get)();
            let set = t.is_on.set.clone();
            let a = Action::new(move || set(!on));
            let label = item
                .children()
                .first()
                .cloned()
                .unwrap_or_else(|| crate::views::Text(""));
            rows.push(item_row(label, Some(a.clone()), Some(on)));
            inert.push(disabled);
            actions.push((!disabled).then_some(a));
        } else if let Some(sub) = item.primitive::<MenuButtonPrim>() {
            let title = sub.title.clone();
            rows.push(submenu(i, title, sub.items.clone(), disabled));
            inert.push(disabled);
            actions.push(None);
        } else if let Some(p) = item.primitive::<PickerPrim>() {
            // Its children: the label, a text per choice, the chevron and the menu.
            let ch = item.children();
            let labels: Vec<String> = ch[1..ch.len().saturating_sub(2)].iter().map(text_of).collect();
            let current = (p.index.get)();
            let choices = labels
                .into_iter()
                .enumerate()
                .map(|(k, l)| {
                    let set = p.index.set.clone();
                    let on = current == Some(k);
                    Element::new(
                        crate::views::TogglePrim {
                            is_on: Bind::new(move || on, move |_| set(Some(k))),
                            mixed: false,
                        },
                        vec![crate::views::Text(l)],
                    )
                })
                .collect();
            let title = ch.first().map(text_of).unwrap_or_default();
            rows.push(submenu(i, title, choices, disabled));
            inert.push(disabled);
            actions.push(None);
        } else {
            rows.push(Element::new(
                MenuItemPrim {
                    index: i,
                    inert: true,
                    fill: false,
                    action: None,
                },
                vec![item],
            ));
            inert.push(true);
            actions.push(None);
        }
        if let Some(h) = help
            && let Some(last) = rows.pop()
        {
            rows.push(last.wrap(h));
        }
    }
    let menu = menu_layer(None, inert, rows);
    (menu, Rc::new(actions))
}

/// A line that opens a menu of `items` on its trailing side, when the pointer is over it.
fn submenu(index: usize, title: String, items: Vec<Element>, disabled: bool) -> Element {
    let (menu, actions) = menu_rows(items);
    let label = stack(
        Axis::Horizontal,
        Some(6.0),
        vec![
            crate::views::Text(title),
            trailing_spacer(),
            crate::views::Text("›").foreground(Token::Gray),
        ],
    );
    let row = Element::new(
        SubmenuPrim {
            index,
            actions,
            disabled,
        },
        vec![label, menu],
    );
    if disabled {
        row.opacity(crate::views::DISABLED_OPACITY)
    } else {
        row
    }
}

/// The state of a submenu's line, in Abstract Waves: its menu growing out of it.
#[derive(Default)]
pub struct SubmenuState {
    morph: super::morph::Morph,
    row: Rect,
}

/// A line of a menu that opens another menu (its second child) beside it while it is highlighted.
#[derive(Clone)]
pub struct SubmenuPrim {
    index: usize,
    actions: Actions,
    disabled: bool,
}

impl std::fmt::Debug for SubmenuPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Submenu({}, {})", self.index, self.actions.len())
    }
}

/// Is the line `index` highlighted in the menu around `node` (the nearest `Menu` above)?
fn line_highlighted(tree: &Tree, node: NodeId, index: usize) -> bool {
    let mut at = tree.nodes[node].parent;
    while let Some(id) = at {
        let node = &tree.nodes[id];
        if node.prim.name() == "Menu" {
            return node
                .state
                .downcast_ref::<crate::views::MenuState>()
                .is_some_and(|st| st.highlight() == Some(index));
        }
        at = node.parent;
    }
    false
}

/// The red label of the destructive line `index`. While the line is highlighted, it is written like the
/// other highlighted lines, as macOS does: red on the highlight reads badly.
#[derive(Clone, Debug, PartialEq)]
struct DestructivePrim {
    index: usize,
}

impl Primitive for DestructivePrim {
    fn name(&self) -> &'static str {
        "DestructiveLine"
    }

    fn paint(&self, cx: &mut crate::primitive::PaintCx<'_>, _rect: Rect) {
        let start = cx.list().commands.len();
        cx.paint_children();
        if !line_highlighted(cx.tree, cx.node, self.index) {
            return;
        }
        let red = cx.env().resolve(&Paint::from(Token::Danger));
        let plain = cx.env().resolve(&cx.env().foreground);
        for command in &mut cx.list().commands[start..] {
            use veka_graphics::DrawCommand as D;
            let paint = match command {
                D::Glyphs(run) => &mut run.paint,
                D::FillShape { paint, .. }
                | D::StrokeShape { paint, .. }
                | D::FillPath { paint, .. }
                | D::StrokePath { paint, .. } => paint,
                _ => continue,
            };
            if *paint == red {
                *paint = plain.clone();
            }
        }
    }
}

impl Primitive for SubmenuPrim {
    fn name(&self) -> &'static str {
        "Submenu"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let s = cx
            .children()
            .first()
            .map_or(Size::ZERO, |&c| cx.measure(c, Proposal::new(None, None)));
        let pad = crate::views::controls::ITEM_PADDING;
        let w = s.width + pad.horizontal();
        Size::new(
            p.width
                .filter(|w| w.is_finite())
                .unwrap_or(w)
                .max(w.min(p.width.unwrap_or(w))),
            s.height + pad.vertical(),
        )
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let ch = cx.children();
        let (Some(&label), Some(&menu)) = (ch.first(), ch.get(1)) else {
            return;
        };
        let inner = rect.inset(crate::views::controls::ITEM_PADDING);
        let s = cx.measure(label, Proposal::new(None, None));
        cx.place(
            label,
            Rect::new(
                inner.x(),
                inner.y() + (inner.height() - s.height) * 0.5,
                inner.width().max(0.0),
                s.height,
            ),
        );
        // Scrolled out of its menu, the line takes its submenu away.
        let shown = cx
            .scroll_ancestor()
            .is_none_or(|s| s.viewport().intersection(&rect).is_some());
        let open =
            !self.disabled && shown && rect.width() > 0.0 && line_highlighted(cx.tree, cx.node, self.index);
        if open {
            // On the trailing side of the line, or the leading side if the window ends first.
            let (mut win, mut m) = menu_room(cx, menu, rect);
            // Without room on either side, it would hide the menu it comes from.
            if rect.max_x() + 2.0 + m.width > win.max_x()
                && rect.x() - m.width - 2.0 < win.x()
                && let Some(area) = cx.tree.overlay_area
            {
                win = area;
                m = menu_size(cx, menu, win.height());
            }
            let mut x = rect.max_x() + 2.0;
            if x + m.width > win.max_x() {
                x = (rect.x() - m.width - 2.0).max(win.x());
            }
            let y = menu_y(win, rect.y() - 4.0, m.height);
            let r = Rect::new(x, y, m.width, m.height);
            cx.measure(menu, Proposal::exact(r.size));
            cx.place(menu, r);
        } else {
            hide(cx, menu, rect.origin);
        }
        // Abstract Waves: the submenu grows out of its line.
        if cx.env().waves_controls() {
            let start = cx.state_and_text::<SubmenuState, _>(|st, _, _| {
                st.row = rect;
                st.morph.set_open(open)
            });
            if start {
                cx.request_tick();
            }
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<SubmenuState>::default()
    }

    fn paint(&self, cx: &mut crate::primitive::PaintCx<'_>, _rect: Rect) {
        cx.paint_children();
        let st = cx.state::<SubmenuState>();
        let (morph, row) = (st.morph, st.row);
        if !cx.env().waves_controls() || !morph.visible() {
            return;
        }
        if let Some(&menu) = cx.children().get(1) {
            let fade = cx.leaves(cx.rect_of(menu)) || cx.env().reduces_motion();
            let time = cx.list().waves.time;
            // The line's highlight is a capsule: the surface leaves it with its shape.
            let radius = row.height() * 0.5;
            super::morph::announce(menu, row, radius, morph.progress, fade, time);
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let (response, damping) = {
            let t = super::waves_controls::tune(cx.env(), crate::ControlKind::Menu);
            (t.response, t.damping)
        };
        let st = cx.state::<SubmenuState>();
        let active = st.morph.moving() && st.morph.step_with(now, response, damping);
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }

    fn hit_shape(&self) -> Option<veka_graphics::Shape> {
        Some(veka_graphics::Shape::Rectangle)
    }

    fn pointer(&self, _cx: &mut EventCx<'_>, event: crate::primitive::PointerEvent) -> EventResult {
        use crate::primitive::PointerEvent;
        let message: Option<Rc<dyn Any>> = match event {
            _ if self.disabled => None,
            PointerEvent::Move { inside: true, .. } => Some(Rc::new(MenuMessage::Hover(self.index))),
            _ => None,
        };
        EventResult {
            handled: true,
            relayout: message.is_some(),
            message,
            ..Default::default()
        }
    }

    fn message(&self, _cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        // A line of the submenu is chosen: its action, then the whole menu closes.
        if let Some(MenuMessage::Choose(i)) = message.downcast_ref::<MenuMessage>() {
            return EventResult {
                handled: true,
                action: run(&self.actions, *i),
                message: Some(Rc::new(MenuMessage::Choose(self.index))),
                ..Default::default()
            };
        }
        EventResult::default()
    }
}

fn run(actions: &Actions, i: usize) -> Option<Action> {
    actions.get(i).and_then(|a| a.clone())
}

/// What `Menu` is made of, kept so that a menu inside a menu becomes a submenu.
#[derive(Clone)]
pub struct MenuButtonPrim {
    pub(crate) title: String,
    pub(crate) items: Vec<Element>,
}

impl std::fmt::Debug for MenuButtonPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MenuButton({:?})", self.title)
    }
}

impl Primitive for MenuButtonPrim {
    fn name(&self) -> &'static str {
        "MenuButton"
    }
}

/// Un bouton qui ouvre un menu, comme `Menu` de SwiftUI. Les `Button` du contenu sont les lignes, les
/// `Divider` des filets ; un `Menu` dedans est un sous-menu, un `Toggle` une ligne cochée, un `Picker` un
/// sous-menu de ses choix, une `Section` un groupe avec son titre.
#[allow(non_snake_case)]
pub fn Menu(title: impl Into<String>, items: Vec<Element>) -> Element {
    menu_button(crate::localization::localized(title.into()), items, true)
}

/// A `Menu` whose button is a `Label`: with `.label_style(LabelStyle::IconOnly)`, a circle that holds the
/// symbol alone, as SwiftUI's `Menu("More", systemImage: "ellipsis")`.
#[allow(non_snake_case)]
pub fn MenuWithIcon(
    title: impl Into<String>,
    system_image: impl Into<String>,
    items: Vec<Element>,
) -> Element {
    let title = crate::localization::localized(title.into());
    let label = crate::views::Label(title.clone(), system_image);
    menu_button_of(title, label, items, true)
}

/// A `Menu`, with or without the chevron after its title.
pub(crate) fn menu_button(title: String, items: Vec<Element>, indicator: bool) -> Element {
    let label = crate::views::Text(title.clone());
    menu_button_of(title, label, items, indicator)
}

fn menu_button_of(title: String, label: Element, items: Vec<Element>, indicator: bool) -> Element {
    let kept = MenuButtonPrim {
        title,
        items: items.clone(),
    };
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
            indicator,
        },
        vec![
            crate::views::Text(""),
            label,
            crate::views::Text("⌄").font(Font::Caption),
            menu,
        ],
    )
    .wrap(kept)
}

/// Le primitive de `.context_menu` : ses enfants sont la vue et le menu.
#[derive(Clone)]
pub struct ContextMenuPrim {
    actions: Actions,
    target: ContextMenuTarget,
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
    /// Abstract Waves: the menu grows out of the point of the click, and back.
    morph: super::morph::Morph,
    menu_rect: Rect,
}

/// Le message d'un clic droit, envoyé de la vue sous le pointeur vers ses parents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextRequest {
    pub position: Point,
    /// A row of a list is under the pointer (it was chosen on the way): a menu `.background` lets it pass.
    pub on_row: bool,
}

/// Sent up by a context menu that opens: the list row it is in gets chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextOpened;

/// Where a `.context_menu` opens, as SwiftUI's `.contextMenu(on:)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContextMenuTarget {
    /// Anywhere in the view.
    #[default]
    All,
    /// Only beside the rows of a list in the view (its background).
    Background,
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
            let at = Rect::new(anchor.x, anchor.y, 0.0, 0.0);
            let (win, s) = menu_room(cx, menu, rect);
            let x = anchor.x.min(win.max_x() - s.width).max(win.x());
            // Out of the window: above the point without room under it, as the menus of the system.
            let y = if win == cx.window_rect() {
                menu_y(win, anchor.y, s.height)
            } else {
                beside(win, at, 0.0, s.height)
            };
            let r = Rect::new(x, y, s.width, s.height);
            cx.measure(menu, Proposal::exact(r.size));
            cx.place(menu, r);
            cx.state_and_text::<ContextMenuState, _>(|st, _, _| st.menu_rect = r);
        } else {
            hide(cx, menu, rect.origin);
        }
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let waves = cx.env().waves_controls();
        let st = cx.state::<ContextMenuState>();
        let mut r = EventResult {
            handled: true,
            repaint: true,
            relayout: true,
            ..Default::default()
        };
        if let Some(c) = message.downcast_ref::<ContextRequest>() {
            if c.on_row && self.target == ContextMenuTarget::Background {
                return EventResult::default();
            }
            st.open = true;
            st.anchor = c.position;
            r.message = Some(Rc::new(ContextOpened));
        } else if message.is::<DismissOverlay>() {
            st.open = false;
        } else if let Some(MenuMessage::Choose(i)) = message.downcast_ref::<MenuMessage>() {
            st.open = false;
            r.action = run(&self.actions, *i);
        } else {
            return EventResult::default();
        }
        if waves {
            let open = st.open;
            r.animate = st.morph.set_open(open);
        }
        r
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        cx.paint_children();
        let st = cx.state::<ContextMenuState>();
        let (morph, anchor, open, menu_rect) = (st.morph, st.anchor, st.open, st.menu_rect);
        if !cx.env().waves_controls() || !morph.visible() {
            return;
        }
        // A drop of matter at the point of the click grows into the menu, and back.
        let from = Rect::new(anchor.x - 8.0, anchor.y - 8.0, 16.0, 16.0);
        let out = cx.leaves(menu_rect);
        let fade = out || cx.env().reduces_motion();
        let Some(&menu) = cx.children().get(1) else {
            return;
        };
        if !open && out {
            // Gone at once, with the window it was in.
        } else if !open {
            let m = super::morph::MorphFrame::new(from, 8.0, morph.progress, fade);
            crate::tree::paint_above(cx, |cx| {
                super::waves_controls::menu_ghost(cx, &m, menu, menu_rect);
            });
        } else {
            let time = cx.list().waves.time;
            super::morph::announce(menu, from, 8.0, morph.progress, fade, time);
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> crate::primitive::TickResult {
        let now = cx.now();
        let (response, damping) = {
            let t = super::waves_controls::tune(cx.env(), crate::ControlKind::Menu);
            (t.response, t.damping)
        };
        let st = cx.state::<ContextMenuState>();
        let active = st.morph.moving() && st.morph.step_with(now, response, damping);
        crate::primitive::TickResult {
            repaint: true,
            active,
            ..Default::default()
        }
    }
}

/// The primitive of `.on_right_click(f)`: `f(location)` on a right click in the view, before a context
/// menu around it opens.
#[derive(Clone)]
pub struct RightClickPrim(pub Rc<std::cell::RefCell<dyn FnMut(Point)>>);

impl std::fmt::Debug for RightClickPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RightClick")
    }
}

impl Primitive for RightClickPrim {
    fn name(&self) -> &'static str {
        "onRightClick"
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let Some(c) = message.downcast_ref::<ContextRequest>() else {
            return EventResult::default();
        };
        let rect = cx.rect();
        let at = Point::new(c.position.x - rect.x(), c.position.y - rect.y());
        let f = self.0.clone();
        EventResult {
            handled: true,
            action: Some(Action::new(move || {
                if let Ok(mut f) = f.try_borrow_mut() {
                    f(at);
                }
            })),
            // The request goes on to the context menu around.
            message: Some(Rc::new(*c)),
            ..Default::default()
        }
    }
}

/// The primitive of `.context_menu_accepts(f)`: a right click where `f(location)` is `false` opens no menu.
#[derive(Clone)]
pub struct ContextAcceptsPrim(pub Rc<dyn Fn(Point) -> bool>);

impl std::fmt::Debug for ContextAcceptsPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ContextAccepts")
    }
}

impl Primitive for ContextAcceptsPrim {
    fn name(&self) -> &'static str {
        "contextMenuAccepts"
    }

    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        let Some(c) = message.downcast_ref::<ContextRequest>() else {
            return EventResult::default();
        };
        let rect = cx.rect();
        let at = Point::new(c.position.x - rect.x(), c.position.y - rect.y());
        EventResult {
            handled: true,
            // Refused: the request stops here, no menu opens.
            message: (self.0)(at).then(|| Rc::new(*c) as Rc<dyn Any>),
            ..Default::default()
        }
    }
}

/// The primitive of `.context_menu_on_release(on)`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ContextOnReleasePrim(bool);

impl Primitive for ContextOnReleasePrim {
    fn name(&self) -> &'static str {
        "contextMenuOnRelease"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.context_on_release = self.0;
        true
    }
}

thread_local! {
    static CONTEXT_OPEN: std::cell::Cell<Option<Option<Point>>> = const { std::cell::Cell::new(None) };
}

/// Opens the context menu of the view under `at` (window coordinates; `None`: under the pointer), as a
/// right click there would (`.on_right_click` and `.context_menu_accepts` run first). Call it from an
/// action; it takes effect at the end of the current event. Outside an event, use
/// `Surface::open_context_menu_at`.
pub fn open_context_menu(at: Option<Point>) {
    CONTEXT_OPEN.with(|c| c.set(Some(at)));
}

/// Takes the request of [`open_context_menu`].
pub(crate) fn take_context_open() -> Option<Option<Point>> {
    CONTEXT_OPEN.with(|c| c.take())
}

impl Element {
    /// A right click opens the context menus of the subtree on release, and only if the pointer did not
    /// move: a drag with the right button (an orbit in a viewport, a gesture that takes the button) opens
    /// none.
    pub fn context_menu_on_release(self, on: bool) -> Element {
        self.wrap(ContextOnReleasePrim(on))
    }

    /// `f(location)` says whether a right click there opens the context menu around (location in the view):
    /// `false` opens none (nothing selectable under the pointer). Put it inside `.context_menu`, with
    /// `.on_right_click` if it selects.
    pub fn context_menu_accepts(self, f: impl Fn(Point) -> bool + 'static) -> Element {
        self.wrap(ContextAcceptsPrim(Rc::new(f)))
    }

    /// `f(location)` on a right click in the view (location in the view), before the context menu around it
    /// opens: a viewport selects the object under the pointer, and the menu shows for it. Put it inside
    /// `.context_menu`: `viewport.on_right_click(|p| …).context_menu(items)`.
    pub fn on_right_click(self, f: impl FnMut(Point) + 'static) -> Element {
        self.wrap(RightClickPrim(Rc::new(std::cell::RefCell::new(f))))
    }

    /// Un menu qui s'ouvre au clic droit sur la vue, comme `.contextMenu` de SwiftUI.
    pub fn context_menu(self, items: Vec<Element>) -> Element {
        self.context_menu_on(ContextMenuTarget::All, items)
    }

    /// A context menu that opens only on `target`: `Background` keeps it to the space beside the rows of a
    /// list (each row may have its own), like `.contextMenu(on:)`.
    pub fn context_menu_on(mut self, target: ContextMenuTarget, items: Vec<Element>) -> Element {
        let (menu, actions) = menu_rows(items);
        let key = self.key.take();
        let mut e = Element::new(ContextMenuPrim { actions, target }, vec![self, menu]);
        e.key = key;
        e
    }
}

// --- TabView -----------------------------------------------------------------------------------------

/// Le titre d'un onglet : `.tab_item("Fichiers")`.
#[derive(Clone, Debug, PartialEq)]
pub struct TabItemPrim {
    pub title: String,
}

impl Primitive for TabItemPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::TabPanel).label(self.title.clone()))
    }

    fn name(&self) -> &'static str {
        "tabItem"
    }
}

impl Element {
    /// Le titre de l'onglet que cette vue remplit dans un `TabView`, comme `.tabItem` de SwiftUI.
    pub fn tab_item(self, title: impl Into<String>) -> Element {
        self.wrap(TabItemPrim {
            title: crate::localization::localized(title.into()),
        })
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
    // Abstract Waves: the tabs are a segmented capsule over the content, centered; the selection is a
    // knob that slides and turns into matter as it moves.
    let waves_bar = stack(
        Axis::Horizontal,
        Some(0.0),
        vec![
            Spacer(),
            super::controls::picker_element(String::new(), titles.clone(), index.clone()),
            Spacer(),
        ],
    )
    .padding_hv(12, 8);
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
    let classic_bar = stack(Axis::Vertical, Some(0.0), vec![bar, Divider()]);
    stack(
        Axis::Vertical,
        Some(0.0),
        vec![
            super::waves_controls::by_control_style(waves_bar.frame_flex(all, Flex::new()), classic_bar),
            body.frame_flex(all, all),
        ],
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
