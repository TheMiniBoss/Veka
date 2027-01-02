//! When there is not enough room: `ViewThatFits` shows the first of its variants that fits, and an
//! `OverflowStack` (the row of a `.toolbar` too) moves the items that do not fit into a « … » menu.
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn view() -> impl View {
//! OverflowStack(None, vec![
//!     Button("Cut", || {}),
//!     Button("Copy", || {}),
//!     Button("Paste", || {}).overflow_priority(OverflowPriority::Never),
//! ])
//! # }
//! ```

use std::any::Any;

use veka_foundation::{Point, Rect, Size};

use crate::element::Element;
use crate::layout::{Alignment, Axis, Stack};
use crate::primitive::{LayoutCx, PaintCx, Primitive, Proposal};
use crate::tree::NodeId;
use crate::views::ScrollAxes;
use crate::views::controls::hide;

/// How long an item of an `OverflowStack` stays in the row when room runs out, like SwiftUI's
/// `layoutPriority`: the lowest goes into the « … » menu first. `Never`: it always stays in the row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverflowPriority {
    Value(f32),
    Never,
}

impl Default for OverflowPriority {
    fn default() -> Self {
        OverflowPriority::Value(0.0)
    }
}

impl From<f32> for OverflowPriority {
    fn from(v: f32) -> Self {
        OverflowPriority::Value(v)
    }
}

impl From<f64> for OverflowPriority {
    fn from(v: f64) -> Self {
        OverflowPriority::Value(v as f32)
    }
}

impl From<i32> for OverflowPriority {
    fn from(v: i32) -> Self {
        OverflowPriority::Value(v as f32)
    }
}

/// The wrapper of `.overflow_priority(…)`: transparent, read by the `OverflowStack` around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverflowPriorityPrim(pub OverflowPriority);

impl Primitive for OverflowPriorityPrim {
    fn name(&self) -> &'static str {
        "overflowPriority"
    }
}

impl Element {
    /// How long this item stays in the row of an `OverflowStack` (or a `.toolbar`) when room runs out:
    /// the lowest priority goes into the « … » menu first (0 by default). `OverflowPriority::Never` keeps it.
    pub fn overflow_priority(self, priority: impl Into<OverflowPriority>) -> Element {
        self.wrap(OverflowPriorityPrim(priority.into()))
    }
}

// --- ViewThatFits ------------------------------------------------------------------------------------

/// The primitive of `ViewThatFits`: its children are the variants, from the largest to the smallest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewThatFitsPrim {
    pub axes: ScrollAxes,
}

/// The variant shown (set at layout).
#[derive(Default)]
pub struct ViewThatFitsState {
    chosen: Option<NodeId>,
}

impl ViewThatFitsState {
    /// Whether the variant `child` is the one shown: the others are neither read nor focused.
    pub(crate) fn shows(&self, child: NodeId) -> bool {
        self.chosen == Some(child)
    }
}

impl ViewThatFitsPrim {
    /// The first child whose ideal size fits `p` on the axes, otherwise the last one.
    fn choose(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Option<NodeId> {
        let children = cx.children();
        let ideal = Proposal::new(
            if self.axes.horizontal { None } else { p.width },
            if self.axes.vertical { None } else { p.height },
        );
        let fits = |have: Option<f32>, need: f32| have.is_none_or(|h| !h.is_finite() || need <= h + 0.5);
        for &c in &children {
            let s = cx.measure(c, ideal);
            if (!self.axes.horizontal || fits(p.width, s.width))
                && (!self.axes.vertical || fits(p.height, s.height))
            {
                return Some(c);
            }
        }
        children.last().copied()
    }
}

impl Primitive for ViewThatFitsPrim {
    fn name(&self) -> &'static str {
        "ViewThatFits"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<ViewThatFitsState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        match self.choose(cx, p) {
            Some(c) => cx.measure(c, p),
            None => Size::ZERO,
        }
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let chosen = self.choose(cx, Proposal::exact(rect.size));
        // Told first: a sheet in a variant that is not shown stays closed.
        cx.state_and_text(|st: &mut ViewThatFitsState, _, _| st.chosen = chosen);
        for c in cx.children() {
            if Some(c) == chosen {
                let s = cx.measure(c, Proposal::exact(rect.size));
                cx.place(c, rect.centered(s));
            } else {
                hide(cx, c, rect.origin);
            }
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        if let Some(c) = cx.state::<ViewThatFitsState>().chosen {
            cx.paint_child(c);
        }
    }
}

/// The first of `variants` that fits the room on `axes` at its ideal size, otherwise the last one, like
/// SwiftUI's `ViewThatFits(in:)`. Give the largest first: `ViewThatFits(Axis::Horizontal, vec![row, menu])`.
/// Every variant keeps its state; only the one shown is drawn and takes the pointer.
pub fn ViewThatFits(axes: impl Into<ScrollAxes>, variants: Vec<Element>) -> Element {
    Element::new(ViewThatFitsPrim { axes: axes.into() }, variants)
}

// --- OverflowStack -----------------------------------------------------------------------------------

/// What an `OverflowStack` knows about an item, read from its element.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ItemInfo {
    /// It can become a line of the menu (a button, a toggle, a picker, a menu, a divider).
    foldable: bool,
    divider: bool,
    spacer: bool,
    priority: OverflowPriority,
    /// After a `Spacer`: in the trailing group, folded after the leading one.
    trailing: bool,
}

/// The element under the wrappers a menu line reads (a shortcut, `.disabled`, `.help`, a style…) and
/// under a `.frame`: a framed button, toggle or divider still folds.
fn core(e: &Element) -> (Element, OverflowPriority) {
    let mut item = e.clone();
    let mut priority = None;
    loop {
        if let Some(p) = item.primitive::<OverflowPriorityPrim>() {
            priority.get_or_insert(p.0);
        } else if item.primitive::<crate::views::KeyboardShortcut>().is_none()
            && item.primitive::<crate::views::DisabledPrim>().is_none()
            && item.primitive::<crate::views::HelpPrim>().is_none()
            && item.primitive::<crate::views::EnvModifier>().is_none()
            && item.primitive::<crate::layout::Frame>().is_none()
            && item.primitive::<crate::layout::FlexFrame>().is_none()
        {
            break;
        }
        match item.children().first() {
            Some(c) => item = c.clone(),
            None => break,
        }
    }
    (item, priority.unwrap_or_default())
}

fn infos(items: &[Element]) -> Vec<ItemInfo> {
    let mut trailing = false;
    items
        .iter()
        .map(|e| {
            let (c, priority) = core(e);
            let spacer = c.primitive::<crate::layout::Spacer>().is_some();
            let divider = c.primitive::<crate::views::DividerPrim>().is_some();
            let foldable = c.primitive::<crate::views::ButtonPrim>().is_some()
                || c.primitive::<crate::views::TogglePrim>().is_some()
                || c.primitive::<crate::views::MenuButtonPrim>().is_some()
                || c.primitive::<crate::views::PickerPrim>().is_some();
            let info = ItemInfo {
                foldable: foldable && priority != OverflowPriority::Never,
                divider,
                spacer,
                priority,
                trailing,
            };
            trailing |= spacer;
            info
        })
        .collect()
}

/// The primitive of `OverflowStack`: its children are the items, then the « … » button.
#[derive(Clone, Debug)]
pub struct OverflowStackPrim {
    pub spacing: crate::Gap,
    pub alignment: Alignment,
    items: Vec<ItemInfo>,
}

impl PartialEq for OverflowStackPrim {
    fn eq(&self, o: &Self) -> bool {
        self.spacing == o.spacing && self.alignment == o.alignment && self.items == o.items
    }
}

/// The items moved into the menu (set at layout).
#[derive(Default)]
pub struct OverflowStackState {
    hidden: Vec<NodeId>,
}

impl OverflowStackPrim {
    fn stack(&self) -> Stack {
        Stack {
            axis: Axis::Horizontal,
            spacing: self.spacing,
            alignment: self.alignment,
        }
    }

    /// Which items stay in the row for a width of `width` (`None`: all of them).
    fn fit(&self, cx: &mut LayoutCx<'_>, items: &[NodeId], more: NodeId, p: Proposal) -> Vec<bool> {
        let n = items.len().min(self.items.len());
        let mut shown = vec![true; items.len()];
        let Some(width) = p.width.filter(|w| w.is_finite()) else {
            return shown;
        };
        let stack = self.stack();
        let ideal: Vec<f32> = items
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let spacer = self.items.get(i).is_some_and(|it| it.spacer);
                let main = if spacer { Some(0.0) } else { None };
                stack.measure(cx, c, Proposal::new(main, p.height)).width
            })
            .collect();
        let more_w = cx.measure(more, Proposal::new(None, p.height)).width;
        let spacing = self.spacing.resolve(cx);
        let total = |shown: &[bool], with_more: bool| {
            let count = shown.iter().filter(|&&s| s).count() + usize::from(with_more);
            let sum: f32 = ideal.iter().zip(shown).filter(|(_, s)| **s).map(|(w, _)| w).sum();
            sum + if with_more { more_w } else { 0.0 } + spacing * count.saturating_sub(1) as f32
        };
        if total(&shown, false) <= width + 0.5 {
            return shown;
        }
        // The lowest priority first; then the leading group before the trailing one; from the end.
        let mut order: Vec<usize> = (0..n).filter(|&i| self.items[i].foldable).collect();
        let rank = |i: usize| match self.items[i].priority {
            OverflowPriority::Value(v) => v,
            OverflowPriority::Never => f32::INFINITY,
        };
        order.sort_by(|&a, &b| {
            rank(a)
                .total_cmp(&rank(b))
                .then(self.items[a].trailing.cmp(&self.items[b].trailing))
                .then(b.cmp(&a))
        });
        for i in order {
            shown[i] = false;
            hide_lone_dividers(&self.items[..n], &mut shown);
            if total(&shown, true) <= width + 0.5 {
                break;
            }
        }
        shown
    }
}

/// A divider with no item left on one of its sides goes too. A spacer ends a side: a divider right before
/// or after one separates nothing.
fn hide_lone_dividers(items: &[ItemInfo], shown: &mut [bool]) {
    let n = items.len();
    let item_at = |shown: &[bool], i: usize| shown[i] && !items[i].divider && !items[i].spacer;
    for i in 0..n {
        if !items[i].divider || !shown[i] {
            continue;
        }
        let bound = |shown: &[bool], j: usize| items[j].spacer || (shown[j] && items[j].divider);
        let before = (0..i)
            .rev()
            .take_while(|&j| !bound(shown, j))
            .any(|j| item_at(shown, j));
        let after = (i + 1..n)
            .take_while(|&j| !bound(shown, j))
            .any(|j| item_at(shown, j));
        if !before || !after {
            shown[i] = false;
        }
    }
}

impl Primitive for OverflowStackPrim {
    fn name(&self) -> &'static str {
        "OverflowStack"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<OverflowStackState>::default()
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let children = cx.children();
        let Some((&more, items)) = children.split_last() else {
            return Size::ZERO;
        };
        let shown = self.fit(cx, items, more, p);
        let mut row: Vec<NodeId> = items
            .iter()
            .zip(&shown)
            .filter(|(_, s)| **s)
            .map(|(c, _)| *c)
            .collect();
        if shown.contains(&false) {
            row.push(more);
        }
        self.stack().size_of(cx, &row, p)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let children = cx.children();
        let Some((&more, items)) = children.split_last() else {
            return;
        };
        let shown = self.fit(cx, items, more, Proposal::exact(rect.size));
        let folded: Vec<usize> = (0..shown.len()).filter(|&i| !shown[i]).collect();
        if let Some(st) = cx.child_state::<OverflowMenuState>(more) {
            st.folded = folded.clone();
        }
        let mut row = Vec::with_capacity(items.len() + 1);
        let mut hidden = Vec::with_capacity(folded.len() + 1);
        for (&c, &s) in items.iter().zip(&shown) {
            if s {
                row.push(c);
            } else {
                hidden.push(c);
                hide(cx, c, rect.origin);
            }
        }
        if folded.is_empty() {
            hidden.push(more);
            hide(cx, more, Point::new(rect.max_x(), rect.y()));
        } else {
            row.push(more);
        }
        self.stack().place_children(cx, &row, rect);
        cx.state_and_text(|st: &mut OverflowStackState, _, _| st.hidden = hidden);
    }

    fn paint(&self, cx: &mut PaintCx<'_>, _rect: Rect) {
        let hidden = cx.state::<OverflowStackState>().hidden.clone();
        for c in cx.children() {
            if !hidden.contains(&c) {
                cx.paint_child(c);
            }
        }
    }
}

/// The « … » button of an `OverflowStack`: a menu of the items that did not fit, rebuilt at each layout.
#[derive(Clone)]
pub struct OverflowMenuPrim {
    items: Vec<Element>,
}

impl std::fmt::Debug for OverflowMenuPrim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OverflowMenu({})", self.items.len())
    }
}

/// Which items the menu holds (set by the `OverflowStack` before it places the button).
#[derive(Default)]
pub struct OverflowMenuState {
    folded: Vec<usize>,
    /// The size of the button.
    size: Option<Size>,
}

/// The title of the « … » button.
pub const OVERFLOW_TITLE: &str = "…";

impl OverflowMenuPrim {
    fn menu(&self, folded: &[usize]) -> Element {
        let mut lines: Vec<Element> = Vec::with_capacity(folded.len());
        let mut last_divider = true;
        for &i in folded {
            let Some(item) = self.items.get(i) else { continue };
            let divider = core(item).0.primitive::<crate::views::DividerPrim>().is_some();
            if divider && last_divider {
                continue;
            }
            last_divider = divider;
            lines.push(item.clone());
        }
        if last_divider {
            lines.pop_if(|l| core(l).0.primitive::<crate::views::DividerPrim>().is_some());
        }
        crate::views::menu::menu_button(OVERFLOW_TITLE.to_owned(), lines, false).help("More")
    }

    /// The menu, built now with what the state says; none while nothing is folded (the tree stays as the
    /// row shows it).
    fn sync(&self, cx: &mut LayoutCx<'_>) -> Option<NodeId> {
        let folded = cx.state_and_text(|st: &mut OverflowMenuState, _, _| st.folded.clone());
        let old = cx.children().first().copied();
        if folded.is_empty() {
            if let Some(c) = old {
                cx.remove_child(c);
                cx.set_children(Vec::new());
            }
            return None;
        }
        let menu = self.menu(&folded);
        let c = match old {
            Some(c) => cx.update_child(c, menu),
            None => cx.insert_child(menu),
        };
        cx.set_children(vec![c]);
        Some(c)
    }
}

impl Primitive for OverflowMenuPrim {
    fn name(&self) -> &'static str {
        "OverflowMenu"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<OverflowMenuState>::default()
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        if let Some(c) = cx.children().first().copied() {
            let s = cx.measure(c, p);
            cx.state_and_text(|st: &mut OverflowMenuState, _, _| st.size = Some(s));
            return s;
        }
        // Nothing folded: the size of the button, measured once on a button made for it.
        if let Some(s) = cx.state_and_text(|st: &mut OverflowMenuState, _, _| st.size) {
            return s;
        }
        let c = cx.insert_child(self.menu(&[]));
        let s = cx.measure(c, Proposal::IDEAL);
        cx.remove_child(c);
        cx.set_children(Vec::new());
        cx.state_and_text(|st: &mut OverflowMenuState, _, _| st.size = Some(s));
        s
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        if let Some(c) = self.sync(cx) {
            cx.measure(c, Proposal::exact(rect.size));
            cx.place(c, rect);
        }
    }
}

/// A row that moves the items that do not fit into a « … » menu at its end, like the toolbar of a macOS
/// window. A `Button` becomes a line of the menu (with its shortcut), a `Toggle` a checked line, a `Picker`
/// or a `Menu` a submenu, a `Divider` a separator. The other views (a text, a field, a slider) stay in the
/// row. The items with the lowest [`overflow_priority`](Element::overflow_priority) go first; at the same
/// priority, those before a `Spacer` go before those after it, from the end.
pub fn OverflowStack(spacing: Option<f32>, items: Vec<Element>) -> Element {
    overflow_stack(spacing, Alignment::Center, items)
}

/// An `OverflowStack` with an alignment on the vertical axis.
pub fn overflow_stack(spacing: impl Into<crate::Gap>, alignment: Alignment, items: Vec<Element>) -> Element {
    let infos = infos(&items);
    let more = Element::new(OverflowMenuPrim { items: items.clone() }, Vec::new());
    let mut children = items;
    children.push(more);
    Element::new(
        OverflowStackPrim {
            spacing: spacing.into(),
            alignment,
            items: infos,
        },
        children,
    )
}
