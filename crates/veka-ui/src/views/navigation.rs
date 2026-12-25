//! Navigation, as in SwiftUI: a toolbar whose items have a place (`ToolbarItem`), `NavigationStack` with
//! its links and destinations, `NavigationSplitView`, and `.searchable`.
//!
//! The toolbar is drawn by the outermost view that has one (a `.toolbar`, a `NavigationStack`, a
//! `NavigationSplitView` or a `.searchable`): the items, titles and search fields of the views inside it go
//! up into its bar, as SwiftUI's window toolbar.
//!
//! ```
//! # use veka_ui::prelude::*;
//! let app = component(|| {
//!     NavigationStack(
//!         VStack![
//!             NavigationLink("Waves", "waves".to_string()),
//!             NavigationLink("Notes", "notes".to_string()),
//!         ]
//!         .navigation_title("Files")
//!         .navigation_destination(|name: String| Text(format!("The file {name}")).navigation_title(name)),
//!     )
//! });
//! ```

use std::any::{Any, TypeId};
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Insets, Key, Modifiers, Rect, Size};
use veka_graphics::{CornerRadii, Shape};

use crate::element::{Element, View, component};
use crate::layout::{Alignment, Axis};
use crate::primitive::{EventCx, LayoutCx, PaintCx, Primitive, Proposal, TickResult};
use crate::state::State;
use crate::tree::{NodeId, Tree};
use crate::views::controls::hide;
use crate::views::data_flow::{EnvironmentKey, with_values_above};
use crate::views::{Bind, ButtonStyle, Material, SystemImage, Text, stack, stack_aligned};
use crate::{Environment, Flex, Font, Weight};

// --- Toolbar -----------------------------------------------------------------------------------------

/// Where an item of the toolbar goes, as SwiftUI's `ToolbarItemPlacement`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarItemPlacement {
    /// In the middle of the bar, after the others; those that do not fit go into its « … » menu.
    #[default]
    Automatic,
    /// At the start of the bar, before the title (the back button, the sidebar button).
    Navigation,
    /// In the center of the bar.
    Principal,
    /// At the end of the bar: the main action of the view.
    PrimaryAction,
}

impl ToolbarItemPlacement {
    pub const NAMES: [&'static str; 4] = ["automatic", "navigation", "principal", "primaryAction"];

    pub fn from_name(name: &str) -> Option<ToolbarItemPlacement> {
        Some(match name {
            "automatic" => ToolbarItemPlacement::Automatic,
            "navigation" => ToolbarItemPlacement::Navigation,
            "principal" => ToolbarItemPlacement::Principal,
            "primaryAction" => ToolbarItemPlacement::PrimaryAction,
            _ => return None,
        })
    }
}

/// The primitive of `ToolbarItem`: the place of an item in the toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarItemPrim(pub ToolbarItemPlacement);

impl Primitive for ToolbarItemPrim {
    fn name(&self) -> &'static str {
        "ToolbarItem"
    }
}

/// An item of a toolbar at its place, as SwiftUI's `ToolbarItem(placement:)`.
#[allow(non_snake_case)]
pub fn ToolbarItem(placement: ToolbarItemPlacement, content: impl View) -> Element {
    content.into_element().wrap(ToolbarItemPrim(placement))
}

/// Several items of a toolbar at the same place, side by side, as SwiftUI's `ToolbarItemGroup`.
#[allow(non_snake_case)]
pub fn ToolbarItemGroup(placement: ToolbarItemPlacement, items: Vec<Element>) -> Element {
    stack(Axis::Horizontal, Some(8.0), items).wrap(ToolbarItemPrim(placement))
}

/// What a bar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    /// A toolbar; `always`: even when it has nothing to show (a `.toolbar`).
    Toolbar { always: bool },
    /// Only the search field of a `.searchable(placement: .sidebar)`, at the top of the view.
    Search,
}

/// The primitive of a view with a toolbar. Its children: its bar and the view. The outermost one draws the
/// bar with the items of the views inside it; the others give theirs to it.
#[derive(Clone)]
pub struct ToolbarPrim {
    pub items: Rc<Vec<Element>>,
    pub kind: BarKind,
}

impl std::fmt::Debug for ToolbarPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Toolbar({} items, {:?})", self.items.len(), self.kind)
    }
}

impl PartialEq for ToolbarPrim {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.items, &other.items) && self.kind == other.kind
    }
}

impl ToolbarPrim {
    /// This one draws its bar (it is the outermost, or it is a search field at the top of a view).
    fn draws(&self, env: &Environment) -> bool {
        self.kind == BarKind::Search || env.toolbar_depth <= 1
    }
}

impl Primitive for ToolbarPrim {
    fn name(&self) -> &'static str {
        "toolbar"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        if self.kind == BarKind::Search {
            return false;
        }
        env.toolbar_depth = env.toolbar_depth.saturating_add(1);
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let ch = cx.children();
        let (Some(&bar), Some(&view)) = (ch.first(), ch.get(1)) else {
            return Size::ZERO;
        };
        if !self.draws(cx.env()) {
            // Its items go into the bar above: the view alone.
            return cx.measure(view, p);
        }
        let bar_h = cx.measure(bar, Proposal::new(p.width, None)).height;
        let s = cx.measure(
            view,
            Proposal::new(p.width, p.height.map(|h| (h - bar_h).max(0.0))),
        );
        // It takes all the room it is offered, as a window's content.
        Size::new(p.width.unwrap_or(s.width), p.height.unwrap_or(s.height + bar_h))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let ch = cx.children();
        let (Some(&bar), Some(&view)) = (ch.first(), ch.get(1)) else {
            return;
        };
        if !self.draws(cx.env()) {
            hide(cx, bar, rect.origin);
            cx.place(view, rect);
            return;
        }
        let measured = cx.measure(bar, Proposal::new(Some(rect.width()), None)).height;
        // The height the bar had once built (the first time, the view had not built what goes in it).
        let h = cx
            .state_and_text::<ToolbarState, _>(|st, _, _| st.bar_height)
            .unwrap_or(measured);
        // The view in the rest, centered (as a frame that fills the room).
        let room = Rect::new(rect.x(), rect.y() + h, rect.width(), (rect.height() - h).max(0.0));
        let s = cx.measure(view, Proposal::exact(room.size));
        let s = Size::new(s.width.min(room.width()), s.height.min(room.height()));
        cx.place(
            view,
            Rect::new(
                room.x() + (room.width() - s.width) * 0.5,
                room.y() + (room.height() - s.height) * 0.5,
                s.width,
                s.height,
            ),
        );
        // The bar last: it reads what the view built (the pages of a stack, their titles).
        cx.place(bar, Rect::new(rect.x(), rect.y(), rect.width(), h));
        let content = cx.children_of(bar).first().copied();
        let built = content.map_or(0.0, |c| {
            cx.measure(c, Proposal::new(Some(rect.width()), None)).height
        });
        let changed = cx.state_and_text::<ToolbarState, _>(|st, _, _| {
            let changed = (built - h).abs() > 0.5;
            st.bar_height = Some(built);
            changed
        });
        if changed {
            cx.request_relayout();
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<ToolbarState>::default()
    }
}

/// The state of a view with a toolbar: the height of its bar once built.
#[derive(Default)]
pub struct ToolbarState {
    bar_height: Option<f32>,
}

/// What the views inside a toolbar give to it.
#[derive(Default)]
struct Gathered {
    items: Vec<Element>,
    title: Option<String>,
    search: Option<SearchablePrim>,
    suggestions: Option<Rc<Vec<Element>>>,
}

fn prim<P: 'static>(tree: &Tree, id: NodeId) -> Option<&P> {
    (tree.nodes[id].prim.as_ref() as &dyn Any).downcast_ref::<P>()
}

/// Walks the subtree of `id` (only what is on screen: the top page of a stack, not the content of a sheet).
fn gather(tree: &Tree, id: NodeId, search_only: bool, out: &mut Gathered) {
    let children: Vec<NodeId> = tree.live_children_iter(id).collect();
    if let Some(t) = prim::<ToolbarPrim>(tree, id) {
        if t.kind == BarKind::Search {
            // A search field of its own: what is inside goes to the toolbar, not its field.
            if !search_only && let Some(&marked) = children.get(1) {
                // Below the marks of its field and of its suggestions.
                let mut below: Vec<NodeId> = tree.live_children_iter(marked).collect();
                while let [only] = below[..]
                    && prim::<SearchSuggestionsPrim>(tree, only).is_some()
                {
                    below = tree.live_children_iter(only).collect();
                }
                for c in below {
                    gather(tree, c, search_only, out);
                }
            }
            return;
        }
        if !search_only {
            out.items.extend(t.items.iter().cloned());
        }
        if let Some(&v) = children.get(1) {
            gather(tree, v, search_only, out);
        }
        return;
    }
    if let Some(s) = prim::<StackPrim>(tree, id) {
        let _ = s;
        let top = tree.nodes[id]
            .state
            .downcast_ref::<StackState>()
            .map_or(0, |s| s.depth);
        if let Some(&page) = children.get(top) {
            gather(tree, page, search_only, out);
        }
        return;
    }
    if prim::<super::present::PresentPrim>(tree, id).is_some() {
        if let Some(&v) = children.first() {
            gather(tree, v, search_only, out);
        }
        return;
    }
    if !search_only && let Some(t) = prim::<NavigationTitlePrim>(tree, id) {
        out.title = Some(t.0.clone());
    }
    if let Some(s) = prim::<SearchablePrim>(tree, id) {
        out.search = Some(s.clone());
    }
    if let Some(s) = prim::<SearchSuggestionsPrim>(tree, id) {
        out.suggestions = Some(s.0.clone());
    }
    for c in children {
        gather(tree, c, search_only, out);
    }
}

/// The height of a toolbar (without its line).
const BAR_HEIGHT: f32 = 40.0;

/// The bar of a [`ToolbarPrim`]: built during the layout from what the view gives.
#[derive(Clone, Debug, PartialEq)]
pub struct BarPrim;

impl BarPrim {
    fn build(&self, cx: &mut LayoutCx<'_>) -> Option<NodeId> {
        let me = cx.node;
        let parent = cx.tree.nodes[me].parent?;
        let toolbar = prim::<ToolbarPrim>(cx.tree, parent)?.clone();
        let view = cx.tree.live_children_iter(parent).nth(1)?;
        if !toolbar.draws(cx.env()) {
            // Its items are in the bar above.
            for c in cx.children() {
                cx.remove_child(c);
            }
            cx.set_children(Vec::new());
            return None;
        }
        let mut g = Gathered::default();
        if toolbar.kind != BarKind::Search {
            g.items.extend(toolbar.items.iter().cloned());
        }
        gather(cx.tree, view, toolbar.kind == BarKind::Search, &mut g);
        let element = with_values_above(cx.tree, me, || bar_element(toolbar.kind, g));
        let child = match cx.children().first() {
            Some(&c) => cx.update_child(c, element),
            None => cx.insert_child(element),
        };
        for extra in cx.children().into_iter().skip(1) {
            cx.remove_child(extra);
        }
        cx.set_children(vec![child]);
        Some(child)
    }
}

impl Primitive for BarPrim {
    fn name(&self) -> &'static str {
        "ToolbarBar"
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        match self.build(cx) {
            Some(c) => {
                let s = cx.measure(c, Proposal::new(p.width, None));
                Size::new(p.width.unwrap_or(s.width), s.height)
            }
            None => Size::ZERO,
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        if let Some(c) = self.build(cx) {
            cx.place(c, rect);
        }
    }
}

/// The view of a bar: the items at their places, the title, the search field, and a line under it.
fn bar_element(kind: BarKind, g: Gathered) -> Element {
    let all = Flex::new().max(f32::INFINITY);
    let field = g.search.map(|s| search_field(s, g.suggestions));
    if kind == BarKind::Search {
        return match field {
            Some(f) => f.padding_hv(10, 6).frame_flex(all, Flex::new()),
            None => Spacer0(),
        };
    }
    if kind == (BarKind::Toolbar { always: false })
        && g.items.is_empty()
        && g.title.is_none()
        && field.is_none()
    {
        // Nothing to show (a stack on its first page without a title): no bar.
        return Spacer0();
    }
    let (mut navigation, mut principal, mut automatic, mut primary) = (vec![], vec![], vec![], vec![]);
    for item in g.items {
        match item.primitive::<ToolbarItemPrim>().map(|p| p.0) {
            Some(ToolbarItemPlacement::Navigation) => navigation.push(item),
            Some(ToolbarItemPlacement::Principal) => principal.push(item),
            Some(ToolbarItemPlacement::PrimaryAction) => primary.push(item),
            _ => automatic.push(item),
        }
    }
    let plain = navigation.is_empty() && principal.is_empty() && primary.is_empty() && g.title.is_none();
    let row = if plain && field.is_none() {
        // Only items without a place: as the toolbar always was, left to right.
        crate::views::OverflowStack(Some(8.0), automatic)
    } else {
        let mut row = navigation;
        if let Some(t) = g.title {
            row.push(
                Text(t)
                    .font(Font::Headline)
                    .font_weight(Weight::SemiBold)
                    .line_limit(1),
            );
        }
        row.push(crate::views::OverflowStack(Some(8.0), automatic).frame_flex(all, Flex::new()));
        row.extend(primary);
        row.extend(field);
        let row = stack(Axis::Horizontal, Some(8.0), row);
        if principal.is_empty() {
            row
        } else {
            row.overlay(stack(Axis::Horizontal, Some(8.0), principal))
        }
    };
    stack(
        Axis::Vertical,
        Some(0.0),
        vec![
            row.padding_hv(12, 6).frame_flex(all, Flex::new().min(BAR_HEIGHT)),
            crate::views::Divider(),
        ],
    )
}

/// A key that runs `action` from anywhere in the window, with nothing on screen.
pub(crate) fn shortcut(key: Key, modifiers: Modifiers, action: impl FnMut() + 'static) -> Element {
    Spacer0()
        .on_tap(action)
        .keyboard_shortcut(key, modifiers)
        .allows_hit_testing(false)
}

/// An empty view of no size.
#[allow(non_snake_case)]
fn Spacer0() -> Element {
    stack(Axis::Horizontal, Some(0.0), vec![])
}

fn toolbar_view(view: Element, items: Vec<Element>, kind: BarKind) -> Element {
    let key = view.id_key().cloned();
    let mut e = Element::new(
        ToolbarPrim {
            items: Rc::new(items),
            kind,
        },
        vec![Element::new(BarPrim, vec![]), view],
    );
    if let Some(k) = key {
        e = e.id(k);
    }
    e
}

impl Element {
    /// Une barre d'outils au-dessus de la vue, comme `.toolbar` de SwiftUI : les `items` sont rangés de
    /// gauche à droite, un `Spacer()` pousse les suivants à droite. Ceux qui ne tiennent pas passent dans
    /// un menu « … » au bout de la barre (voir [`OverflowStack`](crate::views::OverflowStack)).
    ///
    /// A [`ToolbarItem`] goes to its place (`Navigation` at the start, `Principal` in the center,
    /// `PrimaryAction` at the end). Inside a view that already has a toolbar (a `NavigationStack`, a
    /// `NavigationSplitView`, another `.toolbar`), the items go into that bar instead.
    pub fn toolbar(self, items: Vec<Element>) -> Element {
        toolbar_view(self, items, BarKind::Toolbar { always: true })
    }

    /// The title of the view in the toolbar around it, as SwiftUI's `.navigationTitle`. In a
    /// `NavigationStack`, the title of the page on top.
    pub fn navigation_title(self, title: impl Into<String>) -> Element {
        self.wrap(NavigationTitlePrim(crate::localization::localized(title.into())))
    }
}

/// The primitive of `.navigation_title`.
#[derive(Clone, Debug, PartialEq)]
pub struct NavigationTitlePrim(pub String);

impl Primitive for NavigationTitlePrim {
    fn name(&self) -> &'static str {
        "navigationTitle"
    }
}

// --- NavigationStack ---------------------------------------------------------------------------------

/// A path of values of any types, as SwiftUI's `NavigationPath`: each value is a page of a
/// `NavigationStackWith`, shown by the `.navigation_destination` of its type.
#[derive(Clone, Default)]
pub struct NavigationPath {
    items: Vec<Rc<dyn Any>>,
}

impl std::fmt::Debug for NavigationPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NavigationPath({} values)", self.items.len())
    }
}

impl PartialEq for NavigationPath {
    fn eq(&self, other: &Self) -> bool {
        self.items.len() == other.items.len()
            && self.items.iter().zip(&other.items).all(|(a, b)| Rc::ptr_eq(a, b))
    }
}

impl NavigationPath {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a page on top.
    pub fn push<T: 'static>(&mut self, value: T) {
        self.items.push(Rc::new(value));
    }

    /// Adds a value already shared (what a `NavigationLink` gives).
    pub fn push_any(&mut self, value: Rc<dyn Any>) {
        self.items.push(value);
    }

    /// Removes the `k` pages on top (all if there are fewer).
    pub fn remove_last(&mut self, k: usize) {
        let n = self.items.len().saturating_sub(k);
        self.items.truncate(n);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The value of the page `i` (from the bottom), if it is a `T`.
    pub fn get<T: 'static>(&self, i: usize) -> Option<&T> {
        self.items.get(i)?.downcast_ref::<T>()
    }

    /// The values, from the bottom.
    pub fn values(&self) -> &[Rc<dyn Any>] {
        &self.items
    }
}

/// How a stack reads and changes its path, whatever its type.
#[derive(Clone)]
pub struct PathAccess {
    pub get: Rc<dyn Fn() -> Vec<Rc<dyn Any>>>,
    pub push: Rc<dyn Fn(Rc<dyn Any>)>,
    pub truncate: Rc<dyn Fn(usize)>,
}

impl PathAccess {
    /// A path of values of one type.
    pub fn typed<T: Clone + 'static>(path: Bind<Vec<T>>) -> Self {
        let (g1, g2, g3) = (path.get.clone(), path.get.clone(), path.get.clone());
        let (s1, s2) = (path.set.clone(), path.set.clone());
        PathAccess {
            get: Rc::new(move || g1().into_iter().map(|v| Rc::new(v) as Rc<dyn Any>).collect()),
            push: Rc::new(move |v: Rc<dyn Any>| {
                if let Some(v) = v.downcast_ref::<T>() {
                    let mut p = g2();
                    p.push(v.clone());
                    s1(p);
                }
            }),
            truncate: Rc::new(move |n| {
                let mut p = g3();
                if n < p.len() {
                    p.truncate(n);
                    s2(p);
                }
            }),
        }
    }

    /// A [`NavigationPath`].
    pub fn erased(path: Bind<NavigationPath>) -> Self {
        let (g1, g2, g3) = (path.get.clone(), path.get.clone(), path.get.clone());
        let (s1, s2) = (path.set.clone(), path.set.clone());
        PathAccess {
            get: Rc::new(move || g1().items),
            push: Rc::new(move |v| {
                let mut p = g2();
                p.push_any(v);
                s1(p);
            }),
            truncate: Rc::new(move |n| {
                let mut p = g3();
                if n < p.len() {
                    p.items.truncate(n);
                    s2(p);
                }
            }),
        }
    }
}

/// What the views of a `NavigationStack` use to move in it: `Environment::get::<NavigatorKey>()` inside a
/// `component`. Outside a stack, it does nothing.
#[derive(Clone, Default)]
pub struct Navigator {
    path: Option<PathAccess>,
}

impl Navigator {
    /// Shows the page of `value` on top.
    pub fn push<T: 'static>(&self, value: T) {
        self.push_any(Rc::new(value));
    }

    pub fn push_any(&self, value: Rc<dyn Any>) {
        if let Some(p) = &self.path {
            (p.push)(value);
        }
    }

    /// Goes back one page, as the back button.
    pub fn pop(&self) {
        if let Some(p) = &self.path {
            let n = (p.get)().len();
            if n > 0 {
                (p.truncate)(n - 1);
            }
        }
    }

    /// Goes back to the first page.
    pub fn pop_to_root(&self) {
        if let Some(p) = &self.path {
            (p.truncate)(0);
        }
    }

    /// The number of pages over the first one (0 outside a stack).
    pub fn depth(&self) -> usize {
        self.path.as_ref().map_or(0, |p| (p.get)().len())
    }

    /// Inside a `NavigationStack`.
    pub fn is_active(&self) -> bool {
        self.path.is_some()
    }
}

/// The environment value of the nearest `NavigationStack`.
pub struct NavigatorKey;

impl EnvironmentKey for NavigatorKey {
    type Value = Navigator;
    fn default_value() -> Navigator {
        Navigator::default()
    }
}

/// A stack of pages, as SwiftUI's `NavigationStack`, with its own path: `NavigationLink`s push pages,
/// the back button of the toolbar (⌘[, ⌘← or Alt+←) goes back.
#[allow(non_snake_case)]
pub fn NavigationStack(root: impl View) -> Element {
    let root = root.into_element();
    component(move || {
        let path = State::new(NavigationPath::new());
        navigation_stack(PathAccess::erased(Bind::from(path)), root.clone())
    })
}

/// A `NavigationStack` whose path (values of one type) is kept by the app, as
/// `NavigationStack(path: $path)`.
#[allow(non_snake_case)]
pub fn NavigationStackPath<T: Clone + 'static>(path: impl Into<Bind<Vec<T>>>, root: impl View) -> Element {
    navigation_stack(PathAccess::typed(path.into()), root.into_element())
}

/// A `NavigationStack` whose path is a [`NavigationPath`] kept by the app (values of several types).
#[allow(non_snake_case)]
pub fn NavigationStackWith(path: impl Into<Bind<NavigationPath>>, root: impl View) -> Element {
    navigation_stack(PathAccess::erased(path.into()), root.into_element())
}

/// A `NavigationStack` from the access to its path (bindings).
pub fn navigation_stack(access: PathAccess, root: Element) -> Element {
    component(move || {
        let depth = (access.get)().len();
        let nav = Navigator {
            path: Some(access.clone()),
        };
        let mut items = Vec::new();
        if depth > 0 {
            items.push(ToolbarItem(
                ToolbarItemPlacement::Navigation,
                back_button(nav.clone()),
            ));
        }
        let pages = Element::new(
            StackPrim {
                access: access.clone(),
                root: root.clone(),
            },
            vec![],
        )
        .environment::<NavigatorKey>(nav);
        toolbar_view(pages, items, BarKind::Toolbar { always: false })
    })
}

/// What a button of the navigation does, in the language of the view being evaluated.
fn navigation_word(english: &str) -> String {
    crate::localization::translation(&format!("navigation.{english}")).unwrap_or_else(|| english.to_string())
}

/// The back button of a stack: ⌘[, ⌘← or Alt+← too.
fn back_button(nav: Navigator) -> Element {
    let (a, b) = (nav.clone(), nav);
    let (b2, b3) = (b.clone(), b.clone());
    let name = navigation_word("Back");
    crate::views::ButtonWith(SystemImage("chevron.backward"), move || a.pop())
        .button_style(ButtonStyle::Plain)
        .accessibility_label(name.clone())
        .help(name)
        .keyboard_shortcut(Key::Character('['), Modifiers::COMMAND)
        .overlay(shortcut(Key::ArrowLeft, Modifiers::ALT, move || b2.pop()))
        // ⌘← as well: on an AZERTY keyboard, `[` needs Option and Shift, so ⌘[ is out of reach.
        .overlay(shortcut(Key::ArrowLeft, Modifiers::COMMAND, move || b3.pop()))
}

/// Builds the page of a value (`None`: not of the type).
pub type PageFn = Rc<dyn Fn(&dyn Any) -> Option<Element>>;

/// The page of a value, given by the `.navigation_destination` of its type.
#[derive(Clone)]
pub struct DestinationPrim {
    pub type_id: TypeId,
    pub build: PageFn,
}

impl std::fmt::Debug for DestinationPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NavigationDestination({:?})", self.type_id)
    }
}

impl PartialEq for DestinationPrim {
    fn eq(&self, other: &Self) -> bool {
        self.type_id == other.type_id && Rc::ptr_eq(&self.build, &other.build)
    }
}

impl Primitive for DestinationPrim {
    fn name(&self) -> &'static str {
        "navigationDestination"
    }
}

impl Element {
    /// The page shown for a value of type `T` pushed in the `NavigationStack` around (by a
    /// `NavigationLink` or the path), as SwiftUI's `.navigationDestination(for:)`.
    pub fn navigation_destination<T: Clone + 'static>(
        self,
        page: impl Fn(T) -> Element + 'static,
    ) -> Element {
        self.wrap(DestinationPrim {
            type_id: TypeId::of::<T>(),
            build: Rc::new(move |v| v.downcast_ref::<T>().map(|v| page(v.clone()))),
        })
    }

    /// [`navigation_destination`](Self::navigation_destination) by a type known at run time (bindings).
    pub fn navigation_destination_any(
        self,
        type_id: TypeId,
        page: impl Fn(&dyn Any) -> Option<Element> + 'static,
    ) -> Element {
        self.wrap(DestinationPrim {
            type_id,
            build: Rc::new(page),
        })
    }
}

fn destinations(tree: &Tree, id: NodeId, out: &mut Vec<DestinationPrim>) {
    if let Some(d) = prim::<DestinationPrim>(tree, id) {
        out.push(d.clone());
    }
    for c in tree.live_children_iter(id) {
        destinations(tree, c, out);
    }
}

/// A row that shows the page of `value` in the `NavigationStack` around, as SwiftUI's
/// `NavigationLink(_:value:)`.
#[allow(non_snake_case)]
pub fn NavigationLink<T: Clone + 'static>(title: impl Into<String>, value: T) -> Element {
    NavigationLinkWith(Text(Into::<String>::into(title)), value)
}

/// A [`NavigationLink`] with any label.
#[allow(non_snake_case)]
pub fn NavigationLinkWith<T: Clone + 'static>(label: impl View, value: T) -> Element {
    navigation_link(label.into_element(), Rc::new(value))
}

/// A `NavigationLink` from a shared value (bindings).
pub fn navigation_link(label: Element, value: Rc<dyn Any>) -> Element {
    let row = stack(
        Axis::Horizontal,
        Some(8.0),
        vec![
            label,
            crate::views::Spacer(),
            SystemImage("chevron.right").foreground(Token::Foreground.secondary()),
        ],
    );
    let row = row.wrap(NavigationLinkPrim);
    component(move || {
        let nav = Environment::get::<NavigatorKey>();
        let v = value.clone();
        row.clone().on_tap(move || nav.push_any(v.clone()))
    })
}

/// The mark of a `NavigationLink` (for tests and the inspector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavigationLinkPrim;

impl Primitive for NavigationLinkPrim {
    fn name(&self) -> &'static str {
        "NavigationLink"
    }
}

/// How long a page takes to slide in or out (seconds).
const SLIDE: f64 = 0.32;

/// The primitive of `NavigationStack`: its pages, built during the layout (the first one, then one per
/// value of the path, by the destinations found in the pages under it).
#[derive(Clone)]
pub struct StackPrim {
    pub access: PathAccess,
    pub root: Element,
}

impl std::fmt::Debug for StackPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NavigationStack")
    }
}

/// The state of a stack: the page on top, and the slide in progress.
#[derive(Default)]
pub struct StackState {
    depth: usize,
    laid_out: bool,
    /// The page that was on top, when it began, and whether a page came on top (or left it).
    slide: Option<(usize, f64, bool)>,
    progress: f32,
}

impl Primitive for StackPrim {
    fn name(&self) -> &'static str {
        "NavigationStack"
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<StackState>::default()
    }

    fn size_that_fits(&self, _cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        Size::new(p.width.unwrap_or(400.0), p.height.unwrap_or(300.0))
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let values = (self.access.get)();
        let me = cx.node;
        let old = cx.children();
        let mut pages = Vec::with_capacity(values.len() + 1);
        let root = match old.first() {
            Some(&c) => cx.update_child(c, self.root.clone()),
            None => cx.insert_child(self.root.clone()),
        };
        pages.push(root);
        for (i, v) in values.iter().enumerate() {
            let mut found = Vec::new();
            for &p in &pages {
                destinations(cx.tree, p, &mut found);
            }
            let ty = (**v).type_id();
            let element = with_values_above(cx.tree, me, || {
                found
                    .iter()
                    .rev()
                    .filter(|d| d.type_id == ty)
                    .find_map(|d| (d.build)(&**v))
                    .unwrap_or_else(Spacer0)
            });
            let page = match old.get(i + 1) {
                Some(&c) => cx.update_child(c, element),
                None => cx.insert_child(element),
            };
            pages.push(page);
        }
        for &extra in old.iter().skip(values.len() + 1) {
            cx.remove_child(extra);
        }
        cx.set_children(pages.clone());
        let depth = values.len();
        let reduce = cx.env().reduces_motion();
        let tick = cx.state_and_text::<StackState, _>(|st, _, _| {
            let start = st.laid_out && st.depth != depth && !reduce;
            if start {
                // The time is set by the first tick.
                st.slide = Some((st.depth, f64::NAN, depth > st.depth));
                st.progress = 0.0;
            } else if st.depth != depth {
                st.slide = None;
            }
            st.depth = depth;
            st.laid_out = true;
            start
        });
        if tick {
            cx.request_tick();
        }
        let (slide, p) = cx.state_and_text::<StackState, _>(|st, _, _| (st.slide, st.progress));
        let w = rect.width();
        let ease = 1.0 - (1.0 - p).powi(3);
        for (i, &page) in pages.iter().enumerate() {
            let at = match slide {
                _ if i == depth => match slide {
                    // A page comes on top from the right; going back, the page under slides back from the left.
                    Some((_, _, true)) => w * (1.0 - ease),
                    Some((_, _, false)) => -0.3 * w * (1.0 - ease),
                    None => 0.0,
                },
                Some((from, _, true)) if i == from => -0.3 * w * ease,
                // The pages under keep their size (and their layout), far to the right: they are not
                // painted, and the stack takes no clicks outside itself.
                _ => rect.width() * 3.0 + 10_000.0,
            };
            cx.place(page, Rect::new(rect.x() + at, rect.y(), w, rect.height()));
        }
    }

    fn tick(&self, cx: &mut EventCx<'_>) -> TickResult {
        let now = cx.now();
        let st = cx.state::<StackState>();
        let Some((from, start, push)) = st.slide else {
            return TickResult::default();
        };
        let start = if start.is_nan() { now } else { start };
        let p = ((now - start) / SLIDE).clamp(0.0, 1.0) as f32;
        st.progress = p;
        st.slide = if p >= 1.0 { None } else { Some((from, start, push)) };
        TickResult {
            moved: true,
            repaint: true,
            active: p < 1.0,
            ..Default::default()
        }
    }

    fn clips_hits(&self) -> bool {
        true
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let st = cx.state::<StackState>();
        let (depth, slide) = (st.depth, st.slide);
        let ch = cx.children();
        let Some((from, _, push)) = slide else {
            if let Some(&top) = ch.get(depth) {
                cx.paint_child(top);
            }
            return;
        };
        // While a page slides, each page is cut to its own part of the frame: the page on the right
        // (the one pushed, or the one leaving) starts at its left edge, the other ends there. Nothing
        // is filled, so the pages keep the background they are drawn on.
        let (left, right) = if push { (from, depth) } else { (depth, from) };
        let (Some(&l), Some(&r)) = (ch.get(left), ch.get(right)) else {
            return;
        };
        let edge = cx.tree.nodes[r]
            .layout_rect
            .x()
            .clamp(rect.x(), rect.x() + rect.width());
        let parts = [
            (l, Rect::new(rect.x(), rect.y(), edge - rect.x(), rect.height())),
            (
                r,
                Rect::new(edge, rect.y(), rect.x() + rect.width() - edge, rect.height()),
            ),
        ];
        for (c, clip) in parts {
            cx.list().push(veka_graphics::DrawCommand::PushClip {
                shape: Shape::Rectangle,
                rect: clip,
            });
            cx.paint_child(c);
            cx.list().push(veka_graphics::DrawCommand::PopClip);
        }
    }
}

// --- NavigationSplitView -----------------------------------------------------------------------------

/// Which columns of a `NavigationSplitView` are shown, as SwiftUI's `NavigationSplitViewVisibility`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationSplitViewVisibility {
    /// All the columns (Veka has room for them on a desktop).
    #[default]
    Automatic,
    /// All the columns.
    All,
    /// Two columns: the content and the detail (with three), the sidebar and the detail (with two).
    DoubleColumn,
    /// The detail alone.
    DetailOnly,
}

impl NavigationSplitViewVisibility {
    pub const NAMES: [&'static str; 4] = ["automatic", "all", "doubleColumn", "detailOnly"];

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "automatic" => Self::Automatic,
            "all" => Self::All,
            "doubleColumn" => Self::DoubleColumn,
            "detailOnly" => Self::DetailOnly,
            _ => return None,
        })
    }
}

/// The mark of `.navigation_split_view_column_width`: the column keeps its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnWidthPrim;

impl Primitive for ColumnWidthPrim {
    fn name(&self) -> &'static str {
        "navigationSplitViewColumnWidth"
    }
}

impl Element {
    /// The width of a column of a `NavigationSplitView` (put on the column's view), as SwiftUI's
    /// `.navigationSplitViewColumnWidth(min:ideal:max:)`.
    pub fn navigation_split_view_column_width(self, min: f32, ideal: f32, max: f32) -> Element {
        self.frame_flex(
            Flex::new().min(min).ideal(ideal).max(max),
            Flex::new().max(f32::INFINITY),
        )
        .wrap(ColumnWidthPrim)
    }
}

/// Columns side by side: a sidebar, an optional content column and a detail, as SwiftUI's
/// `NavigationSplitView`. Build it with [`NavigationSplitView`].
#[derive(Clone)]
pub struct NavigationSplitViewView {
    sidebar: Element,
    content: Option<Element>,
    detail: Element,
    visibility: Option<Bind<NavigationSplitViewVisibility>>,
    toggle: bool,
}

/// A sidebar and a detail, as SwiftUI's `NavigationSplitView { sidebar } detail: { detail }`; a button of
/// the toolbar hides the sidebar. `.content(view)` adds a middle column, `.column_visibility(state)` keeps
/// which columns are shown.
#[allow(non_snake_case)]
pub fn NavigationSplitView(sidebar: impl View, detail: impl View) -> NavigationSplitViewView {
    NavigationSplitViewView {
        sidebar: sidebar.into_element(),
        content: None,
        detail: detail.into_element(),
        visibility: None,
        toggle: true,
    }
}

impl NavigationSplitViewView {
    /// A middle column, between the sidebar and the detail.
    pub fn content(mut self, content: impl View) -> Self {
        self.content = Some(content.into_element());
        self
    }

    /// Without the sidebar button of the toolbar (`false`), as SwiftUI's
    /// `.toolbar(removing: .sidebarToggle)`: for a split view shown inside another one, which has its own.
    pub fn sidebar_toggle(mut self, shown: bool) -> Self {
        self.toggle = shown;
        self
    }

    /// Which columns are shown, kept by the app (the sidebar button changes it).
    pub fn column_visibility(mut self, visibility: impl Into<Bind<NavigationSplitViewVisibility>>) -> Self {
        self.visibility = Some(visibility.into());
        self
    }
}

impl View for NavigationSplitViewView {
    fn into_element(self) -> Element {
        component(move || {
            let own = State::new(NavigationSplitViewVisibility::Automatic);
            // The sidebar comes out of its button; a split view inside another one has its own.
            let source = State::new_with(|| {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                format!("veka.sidebar.{n}")
            })
            .get();
            let vis = self.visibility.clone().unwrap_or_else(|| Bind::from(own));
            let v = (vis.get)();
            let three = self.content.is_some();
            use NavigationSplitViewVisibility as V;
            let (sidebar_on, content_on) = match v {
                V::Automatic | V::All => (true, true),
                V::DoubleColumn => (!three, true),
                V::DetailOnly => (false, false),
            };
            let width = |e: &Element, min: f32, ideal: f32, max: f32| {
                if e.primitive::<ColumnWidthPrim>().is_some() {
                    e.clone()
                } else {
                    e.clone().navigation_split_view_column_width(min, ideal, max)
                }
            };
            let mut columns = Vec::new();
            if sidebar_on {
                columns.push(
                    width(&self.sidebar, 160.0, 220.0, 400.0)
                        .wrap(SidebarPrim)
                        .transition(veka_anima::Transition::zoom(&source))
                        .id("sidebar"),
                );
            }
            if let Some(c) = &self.content
                && content_on
            {
                columns.push(width(c, 200.0, 280.0, 480.0).id("content"));
            }
            columns.push(
                self.detail
                    .clone()
                    .frame_flex(
                        Flex::new().min(200.0).max(f32::INFINITY),
                        Flex::new().max(f32::INFINITY),
                    )
                    .id("detail"),
            );
            let toggle = {
                let vis = vis.clone();
                let hides = match (vis.get)() {
                    V::Automatic | V::All => true,
                    V::DoubleColumn => !three,
                    V::DetailOnly => false,
                };
                let name = navigation_word(if hides { "Hide Sidebar" } else { "Show Sidebar" });
                crate::views::ButtonWith(SystemImage("sidebar.left"), move || {
                    let now = (vis.get)();
                    let shown = match now {
                        V::Automatic | V::All => true,
                        V::DoubleColumn => !three,
                        V::DetailOnly => false,
                    };
                    (vis.set)(match (shown, three) {
                        (true, true) => V::DoubleColumn,
                        (true, false) => V::DetailOnly,
                        (false, _) => V::All,
                    });
                })
                .button_style(ButtonStyle::Plain)
                .accessibility_label(name.clone())
                .help(name)
                .matched_transition_source(&source)
            };
            let items = self
                .toggle
                .then(|| ToolbarItem(ToolbarItemPlacement::Navigation, toggle));
            toolbar_view(
                crate::views::HSplitView(columns)
                    .animation(veka_anima::Animation::snappy(), (sidebar_on, content_on)),
                items.into_iter().collect(),
                BarKind::Toolbar { always: false },
            )
        })
    }
}

/// Points between the sidebar's panel and the edges of its column, and between the panel and its content.
const PANEL_MARGIN: f32 = 8.0;
const PANEL_PADDING: f32 = 4.0;
const PANEL_RADIUS: f32 = 18.0;

/// The sidebar of a `NavigationSplitView`: a search field `.sidebar` goes at its top. In Abstract Waves it
/// floats on a still panel of matter ([`Material::panel`]) inside its column: the column keeps the width the
/// app asked for, and the panel's margins come out of the sidebar, never out of the content beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarPrim;

impl SidebarPrim {
    /// Its panel, for a sidebar laid out in `rect`, and the radius of its corners.
    pub(super) fn panel(rect: Rect) -> (Rect, f32) {
        let m = PANEL_MARGIN;
        (rect.inset(Insets::new(m, m, m, m)), PANEL_RADIUS)
    }

    fn inset(env: &Environment) -> f32 {
        if env.waves_controls() {
            PANEL_MARGIN + PANEL_PADDING
        } else {
            0.0
        }
    }
}

impl Primitive for SidebarPrim {
    fn name(&self) -> &'static str {
        "Sidebar"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        if !env.waves_controls() {
            return false;
        }
        if env.list_style == crate::views::ListStyle::Plain {
            env.list_style = crate::views::ListStyle::Sidebar;
        }
        env.on_panel = true;
        true
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let inset = Self::inset(cx.env());
        let inner = rect.inset(Insets::new(inset, inset, inset, inset));
        for c in cx.children() {
            if inset > 0.0 {
                cx.measure(c, Proposal::exact(inner.size));
            }
            cx.place(c, inner);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if cx.env().waves_controls() {
            crate::views::material::paint_matter(
                cx,
                Shape::RoundedRectangle(CornerRadii::all(PANEL_RADIUS)),
                Self::panel(rect).0,
                &Material::panel(),
            );
        }
        cx.paint_children();
    }
}

// --- Search ------------------------------------------------------------------------------------------

/// Where `.searchable` puts its field, as SwiftUI's `SearchFieldPlacement`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchFieldPlacement {
    /// In the toolbar.
    #[default]
    Automatic,
    /// In the toolbar, at its end.
    Toolbar,
    /// At the top of the view (the sidebar of a `NavigationSplitView`).
    Sidebar,
}

impl SearchFieldPlacement {
    pub const NAMES: [&'static str; 3] = ["automatic", "toolbar", "sidebar"];

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "automatic" => Self::Automatic,
            "toolbar" => Self::Toolbar,
            "sidebar" => Self::Sidebar,
            _ => return None,
        })
    }
}

/// The primitive of `.searchable`: its text, the text shown while it is empty, and its place.
#[derive(Clone)]
pub struct SearchablePrim {
    pub text: Bind<String>,
    pub prompt: String,
    pub placement: SearchFieldPlacement,
}

impl std::fmt::Debug for SearchablePrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Searchable({:?}, {:?})", self.prompt, self.placement)
    }
}

impl Primitive for SearchablePrim {
    fn name(&self) -> &'static str {
        "searchable"
    }
}

/// The primitive of `.search_suggestions`.
#[derive(Clone)]
pub struct SearchSuggestionsPrim(pub Rc<Vec<Element>>);

impl std::fmt::Debug for SearchSuggestionsPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SearchSuggestions({})", self.0.len())
    }
}

impl Primitive for SearchSuggestionsPrim {
    fn name(&self) -> &'static str {
        "searchSuggestions"
    }
}

/// The primitive of `.search_completion`: the text a suggestion puts in the field.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchCompletionPrim(pub String);

impl Primitive for SearchCompletionPrim {
    fn name(&self) -> &'static str {
        "searchCompletion"
    }
}

impl Element {
    /// A search field for `text`, as SwiftUI's `.searchable(text:placement:prompt:)`: in the toolbar
    /// around (one is made if there is none), or at the top of the view with `Sidebar`. ⌘F goes to it.
    pub fn searchable(
        self,
        text: impl Into<Bind<String>>,
        placement: SearchFieldPlacement,
        prompt: impl Into<String>,
    ) -> Element {
        let marked = self.wrap(SearchablePrim {
            text: text.into(),
            prompt: crate::localization::localized(prompt.into()),
            placement,
        });
        let kind = match placement {
            SearchFieldPlacement::Sidebar => BarKind::Search,
            _ => BarKind::Toolbar { always: false },
        };
        toolbar_view(marked, Vec::new(), kind)
    }

    /// Suggestions under the search field of the `.searchable` around while one types, as SwiftUI's
    /// `.searchSuggestions`. A suggestion with `.search_completion(text)` puts its text in the field.
    pub fn search_suggestions(self, suggestions: Vec<Element>) -> Element {
        self.wrap(SearchSuggestionsPrim(Rc::new(suggestions)))
    }

    /// The text a search suggestion puts in the field when it is chosen.
    pub fn search_completion(self, text: impl Into<String>) -> Element {
        self.wrap(SearchCompletionPrim(text.into()))
    }
}

/// The width of a search field in a toolbar.
const SEARCH_WIDTH: f32 = 200.0;

/// The field of a `.searchable`, with its suggestions under it while one types.
fn search_field(s: SearchablePrim, suggestions: Option<Rc<Vec<Element>>>) -> Element {
    let text = s.text;
    let prompt = s.prompt;
    let sidebar = s.placement == SearchFieldPlacement::Sidebar;
    component(move || {
        let focused = State::new(false);
        let open = State::new(false);
        let current = (text.get)();
        let field = stack(
            Axis::Horizontal,
            Some(6.0),
            vec![
                SystemImage("magnifyingglass").foreground(Token::Foreground.secondary()),
                Element::new(
                    crate::views::TextFieldPrim {
                        placeholder: prompt.clone(),
                        get: text.get.clone(),
                        set: {
                            let (get, set) = (text.get.clone(), text.set.clone());
                            Rc::new(move |t: String| {
                                if get() != t {
                                    set(t)
                                }
                            })
                        },
                        secure: false,
                        multiline: false,
                        deferred: false,
                        number_drag: None,
                    },
                    vec![],
                )
                .focused(focused)
                .on_change(current.clone(), move || {
                    if focused.get() {
                        open.set(true);
                    }
                })
                .on_submit(move || open.set(false)),
                // ⌘F goes to the field, from anywhere in the window.
                shortcut(Key::Character('f'), Modifiers::COMMAND, move || focused.set(true)),
            ],
        );
        let field = if sidebar {
            field.frame_flex(Flex::new().max(f32::INFINITY), Flex::new())
        } else {
            field.frame_width(SEARCH_WIDTH)
        };
        let list = suggestions.as_ref().filter(|s| !s.is_empty());
        match list {
            Some(list) if open.get() && !current.is_empty() => {
                let rows: Vec<Element> = list
                    .iter()
                    .map(|e| match e.primitive::<SearchCompletionPrim>() {
                        Some(c) => {
                            let done = c.0.clone();
                            let set = text.set.clone();
                            e.clone()
                                .frame_flex(Flex::new().max(f32::INFINITY), Flex::new())
                                .on_tap(move || {
                                    set(done.clone());
                                    open.set(false);
                                })
                        }
                        None => e.clone(),
                    })
                    .collect();
                let panel = stack_aligned(Axis::Vertical, Alignment::Leading, Some(6.0), rows)
                    .padding(8)
                    .frame_width(SEARCH_WIDTH + 20.0)
                    .background_shape(
                        Token::Background,
                        Shape::RoundedRectangle(veka_graphics::CornerRadii::all(10.0)),
                    )
                    .wrap(SuggestionsPanelPrim)
                    .overlay(shortcut(Key::Escape, Modifiers::NONE, move || open.set(false)));
                // Under the field.
                field.overlay_aligned(crate::views::Alignment2D::TOP_LEADING, panel.offset(-10.0, 34.0))
            }
            _ => field,
        }
    })
}

/// The mark of the panel of search suggestions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuggestionsPanelPrim;

impl Primitive for SuggestionsPanelPrim {
    fn name(&self) -> &'static str {
        "SearchSuggestions"
    }

    // Over everything, and first to take the pointer.
    fn is_overlay(&self) -> bool {
        true
    }
}
