//! `List` (step 11): a lazy list with the style of the system's lists, sections, a selection (one or several
//! rows) and deletion from the keyboard.

use std::any::Any;
use std::collections::HashSet;
use std::rc::Rc;

use veka_colora::{Paint, Token};
use veka_foundation::{Insets, Key as KeyCode, Modifiers, Rect, Size};
use veka_graphics::{CornerRadii, Shape};

use crate::element::{Element, Key};
use crate::layout::{Alignment, Axis};
use crate::primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal,
};
use crate::state::State;
use crate::views::{Bind, ForEach, IntoRows, ScrollAxes, ScrollViewPrim, ScrollViewProxy, lazy_stack};

/// Margins of a row.
const ROW_PADDING: Insets = Insets::new(6.0, 12.0, 6.0, 12.0);
/// Minimum height of a row.
const ROW_MIN: f32 = 32.0;
/// Margins of a section header.
const HEADER_PADDING: Insets = Insets::new(14.0, 12.0, 6.0, 12.0);
/// `.inset`: the margin around the groups.
const INSET_MARGIN: f32 = 16.0;

/// The style of a list, as SwiftUI's `.listStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListStyle {
    /// Rows from edge to edge, separated by a thin line.
    #[default]
    Plain,
    /// Each section in a group with rounded corners, on the background of the window.
    Inset,
    /// The rows of a sidebar: no lines between them, the chosen one a capsule. The sidebar of a
    /// `NavigationSplitView` has it by itself.
    Sidebar,
}

/// The selection of a list: read and written by functions (a `State`, a state of `.vk` or C).
#[derive(Clone)]
pub enum ListSelection {
    None,
    /// One row at most.
    Single {
        get: Rc<dyn Fn() -> Option<Key>>,
        set: Rc<dyn Fn(Option<Key>)>,
    },
    /// Several rows (Shift and ⌘ or Ctrl).
    Multi {
        get: Rc<dyn Fn() -> HashSet<Key>>,
        set: Rc<dyn Fn(HashSet<Key>)>,
    },
}

impl ListSelection {
    /// One row, in a `State<Option<Key>>`.
    pub fn single(state: State<Option<Key>>) -> Self {
        ListSelection::Single {
            get: Rc::new(move || state.try_with(Clone::clone).flatten()),
            set: Rc::new(move |v| {
                if state.is_alive() && state.try_with(|s| *s != v).unwrap_or(false) {
                    state.set(v);
                }
            }),
        }
    }

    /// Several rows, in a `State<HashSet<Key>>`.
    pub fn multi(state: State<HashSet<Key>>) -> Self {
        ListSelection::Multi {
            get: Rc::new(move || state.try_with(Clone::clone).unwrap_or_default()),
            set: Rc::new(move |v| {
                if state.is_alive() && state.try_with(|s| *s != v).unwrap_or(false) {
                    state.set(v);
                }
            }),
        }
    }

    fn selected(&self) -> HashSet<Key> {
        match self {
            ListSelection::None => HashSet::new(),
            ListSelection::Single { get, .. } => get().into_iter().collect(),
            ListSelection::Multi { get, .. } => get(),
        }
    }

    fn set(&self, keys: HashSet<Key>) {
        match self {
            ListSelection::None => {}
            ListSelection::Single { set, .. } => set(keys.into_iter().next()),
            ListSelection::Multi { set, .. } => set(keys),
        }
    }

    fn is_some(&self) -> bool {
        !matches!(self, ListSelection::None)
    }
}

impl From<State<Option<Key>>> for ListSelection {
    fn from(s: State<Option<Key>>) -> Self {
        ListSelection::single(s)
    }
}

impl From<State<HashSet<Key>>> for ListSelection {
    fn from(s: State<HashSet<Key>>) -> Self {
        ListSelection::multi(s)
    }
}

/// A section: a header, rows and a footer, as SwiftUI's `Section`.
#[derive(Clone)]
pub struct Section {
    pub header: Option<Element>,
    pub footer: Option<Element>,
    pub rows: Vec<ForEach>,
}

/// A section with a title: `Section("Fruits", vec![ForEach(…)])`, or `Section!["Fruits"; …]`.
pub fn Section(title: impl Into<String>, rows: Vec<ForEach>) -> Section {
    let title = title.into();
    Section {
        header: (!title.is_empty()).then(|| crate::views::Text(title)),
        footer: None,
        rows,
    }
}

impl Section {
    /// A text under the section.
    pub fn footer(mut self, text: impl Into<String>) -> Section {
        self.footer = Some(crate::views::Text(Into::<String>::into(text)));
        self
    }
}

/// A piece of a list: rows or a section.
// A list has few parts, built once per evaluation: boxing its sections would gain nothing.
#[allow(clippy::large_enum_variant)]
pub enum ListPart {
    Rows(ForEach),
    Section(Section),
}

/// What can be put in a `List`: a view, a [`ForEach`], a [`Section`] or sections.
pub trait IntoListPart {
    fn into_list_parts(self) -> Vec<ListPart>;
}

impl IntoListPart for Section {
    fn into_list_parts(self) -> Vec<ListPart> {
        vec![ListPart::Section(self)]
    }
}

impl IntoListPart for Vec<Section> {
    fn into_list_parts(self) -> Vec<ListPart> {
        self.into_iter().map(ListPart::Section).collect()
    }
}

impl<T: IntoRows> IntoListPart for T {
    fn into_list_parts(self) -> Vec<ListPart> {
        vec![ListPart::Rows(self.into_rows())]
    }
}

/// What a row is in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    Row,
    Header,
    Footer,
}

/// The primitive of a row: its margins, its background, its thin line and its selection.
#[derive(Clone)]
pub struct ListRowPrim {
    kind: RowKind,
    /// The identity of the row (for the selection).
    key: Key,
    /// The place of the row in the whole list.
    index: usize,
    /// First and last row of its section.
    first: bool,
    last: bool,
    selected: bool,
    /// Its list has a selection: a screen reader can choose the row.
    selectable: bool,
    /// The selection of its list, read when the row is dragged.
    selection: ListSelection,
}

impl std::fmt::Debug for ListRowPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ListRow({:?})", self.key)
    }
}

impl PartialEq for ListRowPrim {
    fn eq(&self, o: &Self) -> bool {
        self.kind == o.kind
            && self.key == o.key
            && self.index == o.index
            && self.first == o.first
            && self.last == o.last
            && self.selected == o.selected
            && self.selectable == o.selectable
    }
}

impl ListRowPrim {
    /// What moves when this row is dragged: the chosen rows, or this one alone when it is not one of them.
    fn dragged(&self) -> Vec<Key> {
        let chosen = self.selection.selected();
        if chosen.contains(&self.key) {
            in_order(chosen)
        } else {
            vec![self.key.clone()]
        }
    }

    fn padding(&self) -> Insets {
        match self.kind {
            RowKind::Row => ROW_PADDING,
            RowKind::Header | RowKind::Footer => HEADER_PADDING,
        }
    }

    /// The area of the row, without the margin of the groups (`.inset`).
    fn body(&self, env: &crate::env::Environment, rect: Rect) -> Rect {
        if env.list_style == ListStyle::Inset {
            rect.inset(Insets::new(0.0, INSET_MARGIN, 0.0, INSET_MARGIN))
        } else {
            rect
        }
    }
}

/// A right click on a row, sent to its list: the row is chosen (if it is not already), then the request
/// goes on, marked as on a row.
#[derive(Clone, Debug)]
struct RowContext {
    index: usize,
    key: Key,
    request: Option<crate::views::ContextRequest>,
}

/// A click that a row reports once the button is released.
#[derive(Clone, Debug)]
struct RowClick {
    index: usize,
    key: Key,
    /// The row was already chosen, maybe with others that a drag would have moved with it: only now is it alone.
    choose: bool,
    /// The second click of a double click.
    open: bool,
}

impl Primitive for ListRowPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        let mut info = crate::access::AccessInfo::new(accesskit::Role::ListItem);
        info.selected = Some(self.selected);
        // A click at the row's centre, as for a pointer: the list chooses it.
        if self.selectable && self.kind == RowKind::Row {
            info.actions = vec![accesskit::Action::Click];
        }
        Some(info)
    }

    fn message(&self, _cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        if self.kind != RowKind::Row {
            return EventResult::default();
        }
        let request = if let Some(r) = message.downcast_ref::<crate::views::ContextRequest>() {
            Some(crate::views::ContextRequest { on_row: true, ..*r })
        } else if message.is::<crate::views::ContextOpened>() {
            None
        } else {
            return EventResult::default();
        };
        EventResult {
            handled: true,
            message: Some(Rc::new(RowContext {
                index: self.index,
                key: self.key.clone(),
                request,
            })),
            ..Default::default()
        }
    }

    fn name(&self) -> &'static str {
        match self.kind {
            RowKind::Row => "ListRow",
            RowKind::Header => "ListHeader",
            RowKind::Footer => "ListFooter",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self.kind {
            RowKind::Row if self.selected => {
                env.foreground = Token::White.into();
                true
            }
            RowKind::Row => false,
            RowKind::Header | RowKind::Footer => {
                env.font = crate::env::Font::Subheadline;
                env.foreground = Token::Gray.into();
                true
            }
        }
    }

    fn hit_shape(&self) -> Option<Shape> {
        (self.kind == RowKind::Row).then_some(Shape::Rectangle)
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let margin = if cx.env().list_style == ListStyle::Inset {
            2.0 * INSET_MARGIN
        } else {
            0.0
        };
        let pad = self.padding();
        let inner = Proposal::new(p.width.map(|w| (w - margin - pad.horizontal()).max(0.0)), None);
        let s = cx
            .children()
            .first()
            .map_or(Size::ZERO, |&c| cx.measure(c, inner));
        let min = if self.kind == RowKind::Row { ROW_MIN } else { 0.0 };
        Size::new(
            p.width.unwrap_or(s.width + pad.horizontal() + margin),
            (s.height + pad.vertical()).max(min),
        )
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let body = self.body(cx.env(), rect).inset(self.padding());
        if let Some(&c) = cx.children().first() {
            let s = cx.measure(c, Proposal::new(Some(body.width()), None));
            // The content on the left, vertically centered, as a list row.
            let y = Alignment::Center.offset(body.y(), body.height(), s.height);
            cx.place(
                c,
                Rect::new(body.x(), y, body.width().min(s.width.max(body.width())), s.height),
            );
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        let inset = env.list_style == ListStyle::Inset;
        let body = self.body(&env, rect);
        if self.kind == RowKind::Row {
            // The background of the group (`.inset`): rounded corners at the top of the first row, at the
            // bottom of the last one.
            if inset {
                let r = super::corners::card(&env);
                let radii = CornerRadii {
                    top_left: if self.first { r } else { 0.0 },
                    top_right: if self.first { r } else { 0.0 },
                    bottom_left: if self.last { r } else { 0.0 },
                    bottom_right: if self.last { r } else { 0.0 },
                };
                let bg = env.color(&Paint::from(Token::Background));
                cx.list().fill(Shape::RoundedRectangle(radii), body, bg);
            }
            if env.list_alternating && !self.selected && self.index % 2 == 1 {
                let shade = env.color(&Paint::from(Token::Fill)).opacity(0.5);
                cx.list().fill(Shape::Rectangle, body, shade);
            }
            if self.selected {
                let accent = env.color(&env.accent);
                let sel = if inset {
                    body
                } else {
                    body.inset(Insets::new(1.0, 4.0, 1.0, 4.0))
                };
                let card = super::corners::card(&env);
                let shape = if inset {
                    Shape::RoundedRectangle(CornerRadii {
                        top_left: if self.first { card } else { 0.0 },
                        top_right: if self.first { card } else { 0.0 },
                        bottom_left: if self.last { card } else { 0.0 },
                        bottom_right: if self.last { card } else { 0.0 },
                    })
                } else if env.list_style == ListStyle::Sidebar {
                    // It follows the corners of the sidebar's panel, which it sits 8 points inside of.
                    let corner = super::corners::nested(super::PANEL_RADIUS, 8.0, sel);
                    Shape::RoundedRectangle(CornerRadii::all(corner))
                } else {
                    let corner = super::corners::fit(super::corners::SMALL, sel);
                    Shape::RoundedRectangle(CornerRadii::all(corner))
                };
                cx.list().fill(shape, sel, accent);
            } else if !self.last && !env.list_alternating && env.list_style != ListStyle::Sidebar {
                // The thin line under the row, aligned with the text.
                let sep = env.color(&Paint::from(Token::Separator));
                let line = Rect::new(
                    body.x() + ROW_PADDING.leading,
                    body.max_y() - 0.5,
                    body.width() - ROW_PADDING.leading,
                    0.5,
                );
                cx.list().fill(Shape::Rectangle, line, sep);
            }
        }
        cx.paint_children();
        // Where a moved row will go.
        if let Some(after) = cx.state::<RowState>().after {
            let y = if after { body.max_y() - 1.0 } else { body.y() - 1.0 };
            let line = Rect::new(body.x() + 4.0, y, body.width() - 8.0, 2.0);
            let accent = env.color(&env.accent);
            cx.list().fill(Shape::Capsule, line, accent);
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<RowState>::default()
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        // The click is taken here; the `List` (which has the focus) chooses the rows.
        let movable = cx.env().on_move.is_some();
        let source = cx.env().row_drag.clone();
        let opens = cx.env().on_primary_action.is_some();
        let (plain, now) = (cx.modifiers().is_empty(), cx.now());
        let st = cx.state::<RowState>();
        match event {
            PointerEvent::Down { position } if self.kind == RowKind::Row => {
                let late = source.is_some() && plain && self.selected;
                CLICKED.with(|c| c.set((self.selectable && !late).then_some(self.index)));
                st.down = (movable || source.is_some()).then_some(position);
                st.press = Some(Press {
                    at: position,
                    late,
                    plain,
                });
                EventResult {
                    handled: true,
                    ..Default::default()
                }
            }
            // `.on_move`: past a few points, the row is dragged.
            PointerEvent::Move { position, .. } => match st.down {
                Some(d) if (position.x - d.x).hypot(position.y - d.y) >= 4.0 => {
                    *st = RowState::default();
                    let mut payload = crate::views::Payload { items: Vec::new() };
                    if let Some(f) = source {
                        payload = (f.0)(self.dragged());
                    }
                    if movable {
                        payload =
                            payload.with(crate::views::DragItem::new(LIST_ROW_KIND, key_bytes(&self.key)));
                    }
                    EventResult {
                        handled: true,
                        claim: true,
                        drag: (!payload.items.is_empty()).then_some(payload),
                        ..Default::default()
                    }
                }
                _ => EventResult::default(),
            },
            PointerEvent::Up { inside, .. } => {
                st.down = None;
                let Some(press) = st.press.take().filter(|_| inside) else {
                    return EventResult::default();
                };
                let second = st.click.take().is_some_and(|(p, t)| {
                    now - t <= super::gestures::MULTI_CLICK
                        && (press.at.x - p.x).hypot(press.at.y - p.y) <= super::gestures::CLICK_SLOP
                });
                if press.plain && !second {
                    st.click = Some((press.at, now));
                }
                let open = opens && press.plain && second;
                if !open && !press.late {
                    return EventResult::default();
                }
                EventResult {
                    handled: true,
                    message: Some(Rc::new(RowClick {
                        index: self.index,
                        key: self.key.clone(),
                        choose: press.late,
                        open,
                    })),
                    ..Default::default()
                }
            }
            _ => EventResult::default(),
        }
    }

    fn cancel_pointer(&self, cx: &mut EventCx<'_>) {
        // A gesture inside the row took the press.
        let st = cx.state::<RowState>();
        (st.down, st.press, st.click) = (None, None, None);
    }

    fn accepts_drop(
        &self,
        cx: &EventCx<'_>,
        payload: &crate::views::Payload,
        _at: veka_foundation::Point,
    ) -> bool {
        self.kind == RowKind::Row
            && cx.env().on_move.is_some()
            && payload.items.iter().any(|i| &*i.kind == LIST_ROW_KIND)
    }

    fn drop_event(
        &self,
        cx: &mut EventCx<'_>,
        event: crate::views::DropEvent,
        payload: &crate::views::Payload,
    ) -> EventResult {
        use crate::views::DropEvent;
        let rect = cx.rect();
        let on_move = cx.env().on_move.clone();
        let st = cx.state::<RowState>();
        let edge = |p: veka_foundation::Point| p.y >= rect.y() + rect.height() * 0.5;
        let mut r = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        match event {
            DropEvent::Over(p) => st.after = Some(edge(p)),
            DropEvent::Exited => st.after = None,
            DropEvent::Dropped(p) => {
                st.after = None;
                let moved: Vec<Key> = payload
                    .items
                    .iter()
                    .filter(|i| &*i.kind == LIST_ROW_KIND)
                    .filter_map(|i| key_of_bytes(&i.data))
                    .filter(|k| *k != self.key)
                    .collect();
                if let Some(f) = on_move
                    && !moved.is_empty()
                {
                    let (target, after) = (self.key.clone(), edge(p));
                    r.action = Some(crate::element::Action::new(move || {
                        (f.0)(moved.clone(), target.clone(), after)
                    }));
                }
            }
        }
        r
    }
}

/// The kind of a list row being moved (`.on_move`).
const LIST_ROW_KIND: &str = "veka/list-row";

fn key_bytes(k: &Key) -> Vec<u8> {
    match k {
        Key::Int(i) => format!("i{i}").into_bytes(),
        Key::Str(s) => format!("s{s}").into_bytes(),
    }
}

fn key_of_bytes(b: &[u8]) -> Option<Key> {
    let s = std::str::from_utf8(b).ok()?;
    match s.split_at_checked(1)? {
        ("i", n) => n.parse().ok().map(Key::Int),
        ("s", t) => Some(Key::Str(Rc::from(t))),
        _ => None,
    }
}

/// A press on a row, until the button is released.
struct Press {
    at: veka_foundation::Point,
    /// The row is chosen at the release (see [`RowClick::choose`]).
    late: bool,
    /// Without Shift, ⌘ or Ctrl.
    plain: bool,
}

/// A row's press (to drag it) and the drop indicator over it: above (`false`) or below (`true`).
#[derive(Default)]
pub struct RowState {
    down: Option<veka_foundation::Point>,
    press: Option<Press>,
    /// The last click, for a double click.
    click: Option<(veka_foundation::Point, f64)>,
    after: Option<bool>,
}

thread_local! {
    /// The last row clicked, read by the `List` that contains it (the row takes the click, the list keeps the
    /// selection and the focus).
    static CLICKED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The primitive of `List`: the selection, the keyboard and the background. Its child is a `ScrollView`.
#[derive(Clone)]
pub struct ListPrim {
    /// All the rows (headers included), one after the other.
    rows: ForEach,
    selection: ListSelection,
}

impl std::fmt::Debug for ListPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "List({})", self.rows.count)
    }
}

/// The state of a `List`: the row that a Shift selection starts from, and the last one chosen.
#[derive(Default)]
pub struct ListState {
    anchor: Option<usize>,
    cursor: Option<usize>,
}

impl ListPrim {
    /// The row `i`, if it is one (not a header), and its identity.
    fn row_key(&self, i: usize) -> Option<Key> {
        let e = (self.rows.build)(i);
        e.primitive::<ListRowPrim>()
            .filter(|r| r.kind == RowKind::Row)
            .map(|r| r.key.clone())
    }

    /// The place of the chosen row: first the one known, otherwise it is looked for.
    fn index_of(&self, hint: Option<usize>, key: &Key) -> Option<usize> {
        if let Some(i) = hint.filter(|&i| i < self.rows.count)
            && self.row_key(i).as_ref() == Some(key)
        {
            return Some(i);
        }
        (0..self.rows.count).find(|&i| self.row_key(i).as_ref() == Some(key))
    }

    /// The next (or previous) row, skipping the headers.
    fn step(&self, from: usize, down: bool) -> Option<(usize, Key)> {
        let mut i = from;
        loop {
            i = if down {
                (i + 1 < self.rows.count).then_some(i + 1)?
            } else {
                i.checked_sub(1)?
            };
            if let Some(k) = self.row_key(i) {
                return Some((i, k));
            }
        }
    }

    /// Chooses the row `i`: alone, added (⌘ or Ctrl), or up to it from the anchor (Shift).
    fn choose(&self, st: &mut ListState, i: usize, key: Key, mods: Modifiers) {
        let multi = matches!(self.selection, ListSelection::Multi { .. });
        // ⌘ on the Mac, Ctrl elsewhere.
        let toggle = mods.contains(Modifiers::COMMAND);
        let range = mods.contains(Modifiers::SHIFT);
        let mut keys = if multi && (toggle || range) {
            self.selection.selected()
        } else {
            HashSet::new()
        };
        if multi
            && range
            && let Some(a) = st.anchor
        {
            let (lo, hi) = if a <= i { (a, i) } else { (i, a) };
            keys = (lo..=hi).filter_map(|j| self.row_key(j)).collect();
        } else if multi && toggle && keys.contains(&key) {
            keys.remove(&key);
            st.anchor = Some(i);
        } else {
            keys.insert(key.clone());
            st.anchor = Some(i);
        }
        st.cursor = Some(i);
        self.selection.set(keys);
        // La ligne choisie reste visible.
        ScrollViewProxy.scroll_to(key, None);
    }
}

impl Primitive for ListPrim {
    fn accessibility(
        &self,
        _: &dyn std::any::Any,
        _: &crate::env::Environment,
    ) -> Option<crate::access::AccessInfo> {
        Some(crate::access::AccessInfo::new(accesskit::Role::List))
    }

    fn name(&self) -> &'static str {
        "List"
    }

    // #16: a right click chooses the row under it (keeping the selection if the row is in it), then the
    // context menu opens.
    fn message(&self, cx: &mut EventCx<'_>, message: &dyn Any) -> EventResult {
        if let Some(click) = message.downcast_ref::<RowClick>() {
            if click.choose {
                let st = cx.state::<ListState>();
                self.choose(st, click.index, click.key.clone(), Modifiers::NONE);
            }
            let open = cx.env().on_primary_action.clone().filter(|_| click.open);
            return EventResult {
                handled: true,
                repaint: true,
                action: open.map(|f| {
                    let mut keys = in_order(self.selection.selected());
                    if !keys.contains(&click.key) {
                        keys = vec![click.key.clone()];
                    }
                    crate::element::Action::new(move || (f.0)(keys.clone()))
                }),
                ..Default::default()
            };
        }
        let Some(rc) = message.downcast_ref::<RowContext>() else {
            return EventResult::default();
        };
        if !self.selection.selected().contains(&rc.key) {
            self.choose(cx.state::<ListState>(), rc.index, rc.key.clone(), Modifiers::NONE);
        }
        EventResult {
            handled: true,
            repaint: true,
            message: rc.request.map(|r| Rc::new(r) as Rc<dyn Any>),
            ..Default::default()
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<ListState>::default()
    }

    fn focusable(&self) -> bool {
        self.selection.is_some()
    }

    fn hit_shape(&self) -> Option<Shape> {
        Some(Shape::Rectangle)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let env = cx.env().clone();
        let bg = if env.list_style == ListStyle::Inset {
            Token::WindowBackground
        } else {
            Token::Background
        };
        // A sidebar shows the ground it lies on.
        if !env.on_panel && env.list_style != ListStyle::Sidebar {
            cx.list()
                .fill(Shape::Rectangle, rect, env.color(&Paint::from(bg)));
        }
        cx.paint_children();
        if cx.is_focused() && self.selection.selected().is_empty() {
            crate::views::paint_focus_ring(cx, rect);
        }
    }

    fn pointer(&self, cx: &mut EventCx<'_>, event: PointerEvent) -> EventResult {
        // A row just took the click: the list chooses it (the focus comes with it).
        if let PointerEvent::Down { .. } = event
            && let Some(i) = CLICKED.with(|c| c.take())
            && let Some(key) = self.row_key(i)
        {
            let mods = cx.modifiers();
            self.choose(cx.state::<ListState>(), i, key, mods);
            return EventResult {
                handled: true,
                repaint: true,
                ..Default::default()
            };
        }
        EventResult::default()
    }

    fn key(&self, cx: &mut EventCx<'_>, event: &KeyEvent) -> EventResult {
        if !cx.is_focused() {
            return EventResult::default();
        }
        let handled = EventResult {
            handled: true,
            repaint: true,
            ..Default::default()
        };
        match event.key {
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let down = event.key == KeyCode::ArrowDown;
                let selected = self.selection.selected();
                let st = cx.state::<ListState>();
                let from = st
                    .cursor
                    .filter(|&c| self.row_key(c).is_some_and(|k| selected.contains(&k)));
                let from = from.or_else(|| selected.iter().next().and_then(|k| self.index_of(st.cursor, k)));
                let next = match from {
                    Some(f) => self.step(f, down),
                    // Nothing chosen: the first (or last) row.
                    None if down => self.row_key(0).map(|k| (0, k)).or_else(|| self.step(0, true)),
                    None => {
                        let last = self.rows.count.checked_sub(1);
                        last.and_then(|l| self.row_key(l).map(|k| (l, k)).or_else(|| self.step(l, false)))
                    }
                };
                if let Some((i, k)) = next {
                    // Shift extends the selection, without Shift only the new row is kept.
                    let mods = if event.modifiers.contains(Modifiers::SHIFT) {
                        Modifiers::SHIFT
                    } else {
                        Modifiers::NONE
                    };
                    self.choose(st, i, k, mods);
                }
                handled
            }
            KeyCode::Delete | KeyCode::Backspace if event.modifiers.without_shift().is_empty() => {
                let keys = self.selection.selected();
                match cx.env().on_delete.clone() {
                    Some(f) if !keys.is_empty() => {
                        let keys = in_order(keys);
                        let action = crate::element::Action::new(move || (f.0)(keys.clone()));
                        self.selection.set(HashSet::new());
                        EventResult {
                            action: Some(action),
                            ..handled
                        }
                    }
                    _ => EventResult::default(),
                }
            }
            KeyCode::Enter if event.modifiers.is_empty() && !event.repeat => {
                let keys = self.selection.selected();
                match cx.env().on_primary_action.clone() {
                    Some(f) if !keys.is_empty() => {
                        let keys = in_order(keys);
                        EventResult {
                            action: Some(crate::element::Action::new(move || (f.0)(keys.clone()))),
                            ..handled
                        }
                    }
                    _ => EventResult::default(),
                }
            }
            KeyCode::Escape if !self.selection.selected().is_empty() => {
                self.selection.set(HashSet::new());
                handled
            }
            _ => EventResult::default(),
        }
    }
}

/// `.on_delete`: called with the chosen rows when Delete (or ⌫) is pressed.
#[derive(Clone)]
pub struct OnDelete(pub Rc<dyn Fn(Vec<Key>)>);

impl PartialEq for OnDelete {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for OnDelete {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnDelete")
    }
}

/// `.on_move`: called with the rows moved, the row they were dropped on, and `true` if they go after
/// it (before it otherwise).
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct OnMove(pub Rc<dyn Fn(Vec<Key>, Key, bool)>);

impl PartialEq for OnMove {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for OnMove {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnMove")
    }
}

/// `.on_primary_action`: called with the chosen rows on a double click, or when Enter is pressed.
#[derive(Clone)]
pub struct OnPrimaryAction(pub Rc<dyn Fn(Vec<Key>)>);

impl PartialEq for OnPrimaryAction {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for OnPrimaryAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnPrimaryAction")
    }
}

/// `.row_draggable`: what a drag of rows carries.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct RowDrag(pub Rc<dyn Fn(Vec<Key>) -> crate::views::Payload>);

impl PartialEq for RowDrag {
    fn eq(&self, o: &Self) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for RowDrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RowDrag")
    }
}

/// The primitive of `.list_style`, `.on_delete`, `.on_move`, `.on_primary_action` and `.row_draggable`.
#[derive(Clone, Debug, PartialEq)]
pub enum ListEnv {
    Style(ListStyle),
    Alternating(bool),
    OnDelete(OnDelete),
    OnMove(OnMove),
    PrimaryAction(OnPrimaryAction),
    RowDrag(RowDrag),
}

impl Primitive for ListEnv {
    fn name(&self) -> &'static str {
        match self {
            ListEnv::Style(_) => "listStyle",
            ListEnv::Alternating(_) => "alternatingRowBackgrounds",
            ListEnv::OnDelete(_) => "onDelete",
            ListEnv::OnMove(_) => "onMove",
            ListEnv::PrimaryAction(_) => "onPrimaryAction",
            ListEnv::RowDrag(_) => "rowDraggable",
        }
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        match self {
            ListEnv::Style(s) => env.list_style = *s,
            ListEnv::Alternating(a) => env.list_alternating = *a,
            ListEnv::OnDelete(f) => env.on_delete = Some(f.clone()),
            ListEnv::OnMove(f) => env.on_move = Some(f.clone()),
            ListEnv::PrimaryAction(f) => env.on_primary_action = Some(f.clone()),
            ListEnv::RowDrag(f) => env.row_drag = Some(f.clone()),
        }
        true
    }
}

impl Element {
    /// The style of the lists of the subtree, as SwiftUI's `.listStyle`.
    pub fn list_style(self, style: ListStyle) -> Element {
        self.wrap(ListEnv::Style(style))
    }

    /// Every other row of the lists in the subtree is shaded, like SwiftUI's `.alternatingRowBackgrounds()`
    /// (a `Table` has it by default).
    pub fn alternating_row_backgrounds(self, on: bool) -> Element {
        self.wrap(ListEnv::Alternating(on))
    }

    /// Delete (or ⌫) deletes the chosen rows of a list of the subtree: `f` receives their identities, as
    /// SwiftUI's `.onDelete`.
    pub fn on_delete(self, f: impl Fn(Vec<Key>) + 'static) -> Element {
        self.wrap(ListEnv::OnDelete(OnDelete(Rc::new(f))))
    }

    /// The rows of the lists in the subtree can be dragged to another place: `f(moved, target, after)`
    /// gets the identities of the rows moved, the row they were dropped on, and `true` when they go after
    /// it. Like `.onMove` of SwiftUI, with identities.
    pub fn on_move(self, f: impl Fn(Vec<Key>, Key, bool) + 'static) -> Element {
        self.wrap(ListEnv::OnMove(OnMove(Rc::new(f))))
    }

    /// Opens the chosen rows of the lists and tables in the subtree: `f` gets their identities on a double click,
    /// and when Enter is pressed. As the `primaryAction` of SwiftUI's `.contextMenu(forSelectionType:)`.
    pub fn on_primary_action(self, f: impl Fn(Vec<Key>) + 'static) -> Element {
        self.wrap(ListEnv::PrimaryAction(OnPrimaryAction(Rc::new(f))))
    }

    /// The rows of the lists and tables in the subtree can be dragged, to another view or another app: `f` gets the
    /// identities of the rows that move (all the chosen ones when the row under the pointer is one of them) and
    /// gives what the drag carries.
    pub fn row_draggable(self, f: impl Fn(Vec<Key>) -> crate::views::Payload + 'static) -> Element {
        self.wrap(ListEnv::RowDrag(RowDrag(Rc::new(f))))
    }
}

/// Wraps rows in [`ListRowPrim`]s, from the place `start` in the list.
fn wrap_rows(
    rows: ForEach,
    kind: RowKind,
    start: usize,
    selected: Rc<HashSet<Key>>,
    selection: ListSelection,
) -> ForEach {
    let n = rows.count;
    ForEach::from_fn(n, move |i| {
        let mut e = (rows.build)(i);
        let index = start + i;
        // Only without an `.id()`: the row is then known by it rather than by its position.
        let site = e.site;
        let key = e.key.take().unwrap_or(Key::Int(index as i64));
        let row = ListRowPrim {
            kind,
            selected: kind == RowKind::Row && selected.contains(&key),
            key: key.clone(),
            index,
            first: i == 0,
            last: i + 1 == n,
            selectable: selection.is_some(),
            selection: selection.clone(),
        };
        let mut w = Element::new(row, vec![e]);
        w.key = Some(key);
        w.site = site;
        w
    })
}

/// A list: `List![ForEach(…)]`, `List![selection: chosen; Section!["Fruits"; …]]`. It scrolls and only builds
/// the visible rows, as SwiftUI's `List`.
pub fn list(selection: ListSelection, parts: Vec<ListPart>) -> Element {
    // Read here: the view that makes the list is evaluated again when the selection changes.
    let selected = Rc::new(selection.selected());
    let mut all = Vec::new();
    let mut at = 0;
    let push = |rows: ForEach, kind: RowKind, all: &mut Vec<ForEach>, at: &mut usize| {
        let n = rows.count;
        all.push(wrap_rows(rows, kind, *at, selected.clone(), selection.clone()));
        *at += n;
    };
    // The rows out of a section, one after the other, make a section without a title.
    let mut loose = Vec::new();
    for part in parts {
        match part {
            ListPart::Rows(r) => loose.push(r),
            ListPart::Section(s) => {
                if !loose.is_empty() {
                    push(
                        ForEach::chain(std::mem::take(&mut loose)),
                        RowKind::Row,
                        &mut all,
                        &mut at,
                    );
                }
                if let Some(h) = s.header {
                    push(
                        ForEach::from(h.id(Key::Str(format!("\u{0}header {at}").into()))),
                        RowKind::Header,
                        &mut all,
                        &mut at,
                    );
                }
                push(ForEach::chain(s.rows), RowKind::Row, &mut all, &mut at);
                if let Some(f) = s.footer {
                    push(
                        ForEach::from(f.id(Key::Str(format!("\u{0}pied {at}").into()))),
                        RowKind::Footer,
                        &mut all,
                        &mut at,
                    );
                }
            }
        }
    }
    if !loose.is_empty() {
        push(ForEach::chain(loose), RowKind::Row, &mut all, &mut at);
    }
    let rows = ForEach::chain(all);
    let stack = lazy_stack(Axis::Vertical, Some(0.0), Alignment::Leading, vec![rows.clone()]);
    let scroll = Element::new(
        ScrollViewPrim {
            axes: ScrollAxes::VERTICAL,
            on_offset: None,
            on_geometry: None,
            fill_viewport: false,
            position: None,
        },
        vec![stack],
    );
    Element::new(ListPrim { rows, selection }, vec![scroll])
}

/// A [`Section`] stored in an `Element`, to go through a list of children (the schema, `.vk`, C). Anywhere
/// but in a `List`, it draws nothing.
#[derive(Clone)]
pub struct SectionRows(pub Section);

impl std::fmt::Debug for SectionRows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Section")
    }
}

impl Primitive for SectionRows {
    fn name(&self) -> &'static str {
        "Section"
    }
}

impl SectionRows {
    /// The section, its rows known to be written in `site` (see `ForEach::written_in`).
    pub(crate) fn written_in(&self, site: Option<u64>) -> Section {
        self.0.clone().written_in(site)
    }
}

impl Section {
    pub(crate) fn written_in(mut self, site: Option<u64>) -> Section {
        self.rows = self.rows.into_iter().map(|r| r.written_in(site)).collect();
        self
    }

    /// Stores it in an `Element` (see [`SectionRows`]).
    pub fn into_element(self) -> Element {
        Element::new(SectionRows(self), Vec::new())
    }
}

/// The children of a list that come from the schema: sections (also in a `ForEach`, as `ForEach(letters) { l
/// in Section(l) { … } }`), lazy rows or views alone.
pub fn list_parts_from_children(children: Vec<Element>) -> Vec<ListPart> {
    let mut out = Vec::new();
    for e in children {
        if let Some(s) = e.primitive::<SectionRows>() {
            out.push(ListPart::Section(s.written_in(e.site_around())));
            continue;
        }
        let around = e.site_around();
        let rows = ForEach::from_child(e);
        // A `ForEach` of sections: all are built (their rows stay lazy).
        if rows.count > 0 && rows.count <= 4096 && (rows.build)(0).primitive::<SectionRows>().is_some() {
            for i in 0..rows.count {
                let e = (rows.build)(i);
                match e.primitive::<SectionRows>() {
                    Some(s) => {
                        let s = s.written_in(e.site_around()).written_in(around);
                        out.push(ListPart::Section(s));
                    }
                    None => out.push(ListPart::Rows(ForEach::from_child(e))),
                }
            }
        } else {
            out.push(ListPart::Rows(rows));
        }
    }
    out
}

fn key_to_value(k: &Key) -> crate::schema::Value {
    match k {
        Key::Int(i) => crate::schema::Value::Int(*i),
        Key::Str(s) => crate::schema::Value::String(s.clone()),
    }
}

fn value_to_key(v: &crate::schema::Value) -> Option<Key> {
    use crate::schema::Value;
    match v {
        Value::Int(i) if *i >= 0 => Some(Key::Int(*i)),
        Value::Float(f) if *f >= 0.0 => Some(Key::Int(*f as i64)),
        Value::String(s) | Value::Enum(s) if !s.is_empty() => Some(Key::Str(s.clone())),
        _ => None,
    }
}

impl ListSelection {
    /// The selection of a state of the schema (`$choice` in `.vk`, a C state): an array gives a multiple
    /// selection; a number or a text, a single row (`-1` or `""`: nothing chosen).
    pub fn from_binding(b: crate::schema::Binding) -> ListSelection {
        use crate::schema::Value;
        if let Value::Array(_) = (b.get)() {
            let (g, s) = (b.get.clone(), b.set.clone());
            return ListSelection::Multi {
                get: Rc::new(move || match g() {
                    Value::Array(a) => a.iter().filter_map(value_to_key).collect(),
                    _ => HashSet::new(),
                }),
                set: Rc::new(move |keys: HashSet<Key>| {
                    let mut keys: Vec<Key> = keys.into_iter().collect();
                    keys.sort_by(key_order);
                    s(Value::Array(keys.iter().map(key_to_value).collect()));
                }),
            };
        }
        let (g, s, g2) = (b.get.clone(), b.set.clone(), b.get);
        ListSelection::Single {
            get: Rc::new(move || value_to_key(&g())),
            set: Rc::new(move |k: Option<Key>| {
                let v = match k {
                    Some(k) => key_to_value(&k),
                    // "Nothing", in the type of the state.
                    None => match g2() {
                        Value::String(_) | Value::Enum(_) => Value::String(Rc::from("")),
                        Value::Float(_) => Value::Float(-1.0),
                        _ => Value::Int(-1),
                    },
                };
                if g2().key() != v.key() {
                    s(v);
                }
            }),
        }
    }
}

impl Bind<HashSet<Key>> {
    /// A set of identities kept in an array state of the schema (`$ouverts` in `.vk`), in order.
    pub fn keys_from_binding(b: crate::schema::Binding) -> Self {
        match ListSelection::from_binding(crate::schema::Binding {
            get: Rc::new({
                let g = b.get.clone();
                move || match g() {
                    v @ crate::schema::Value::Array(_) => v,
                    _ => crate::schema::Value::Array(Rc::from(Vec::new())),
                }
            }),
            set: b.set,
        }) {
            ListSelection::Multi { get, set } => Bind { get, set },
            _ => unreachable!("an array gives a set"),
        }
    }
}

impl Bind<Option<Key>> {
    /// An identity kept in a number or text state of the schema (`-1` or `""`: none).
    pub fn key_from_binding(b: crate::schema::Binding) -> Self {
        match ListSelection::from_binding(b) {
            ListSelection::Single { get, set } => Bind { get, set },
            ListSelection::Multi { get, set } => Bind {
                get: Rc::new(move || get().into_iter().next()),
                set: Rc::new(move |k: Option<Key>| set(k.into_iter().collect())),
            },
            ListSelection::None => unreachable!("a binding gives a selection"),
        }
    }
}

fn in_order(keys: HashSet<Key>) -> Vec<Key> {
    let mut keys: Vec<Key> = keys.into_iter().collect();
    keys.sort_by(key_order);
    keys
}

/// The order of identities: numbers, then texts.
fn key_order(a: &Key, b: &Key) -> std::cmp::Ordering {
    match (a, b) {
        (Key::Int(x), Key::Int(y)) => x.cmp(y),
        (Key::Str(x), Key::Str(y)) => x.cmp(y),
        (Key::Int(_), Key::Str(_)) => std::cmp::Ordering::Less,
        (Key::Str(_), Key::Int(_)) => std::cmp::Ordering::Greater,
    }
}
