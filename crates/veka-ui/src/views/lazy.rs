//! Piles paresseuses (étape 11) : `LazyVStack` et `LazyHStack` ne construisent que les lignes proches de
//! la zone visible de la `ScrollView` qui les contient. Les autres n'ont ni nœud ni état.

use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

use veka_foundation::{Rect, Size};

use crate::element::{Element, Key};
use crate::layout::{Alignment, Axis, DEFAULT_SPACING};
use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::tree::NodeId;
use crate::views::data_flow::{values_above, with_values_noted};

/// Longueur supposée d'une ligne quand aucune n'a encore été mesurée.
const FIRST_ESTIMATE: f32 = 44.0;

/// Des lignes construites à la demande : `ForEach(données, |d| ligne(d))`, comme `ForEach` de SwiftUI.
/// Dans une `LazyVStack`, seule la ligne `i` qui va se voir est construite.
#[derive(Clone)]
pub struct ForEach {
    pub(crate) count: usize,
    pub(crate) build: Rc<dyn Fn(usize) -> Element>,
}

impl std::fmt::Debug for ForEach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ForEach({})", self.count)
    }
}

/// Une ligne par élément de `data`. L'identité d'une ligne est son `.id(…)`, sinon sa place.
pub fn ForEach<T: 'static>(
    data: impl IntoIterator<Item = T>,
    row: impl Fn(&T) -> Element + 'static,
) -> ForEach {
    let data: Rc<Vec<T>> = Rc::new(data.into_iter().collect());
    ForEach {
        count: data.len(),
        build: Rc::new(move |i| row(&data[i])),
    }
}

impl ForEach {
    /// `count` lignes, construites par `build(i)` (sert au C et au `.vk`).
    pub fn from_fn(count: usize, build: impl Fn(usize) -> Element + 'static) -> ForEach {
        ForEach {
            count,
            build: Rc::new(build),
        }
    }

    /// Les lignes de plusieurs morceaux, à la suite.
    pub fn chain(parts: Vec<ForEach>) -> ForEach {
        // Un morceau vide n'a pas de place : sans lui, chaque ligne trouve le sien.
        let parts: Vec<ForEach> = parts.into_iter().filter(|p| p.count > 0).collect();
        if parts.len() == 1 {
            return parts.into_iter().next().expect("un morceau");
        }
        let mut starts = Vec::with_capacity(parts.len());
        let mut count = 0;
        for p in &parts {
            starts.push(count);
            count += p.count;
        }
        ForEach {
            count,
            build: Rc::new(move |i| {
                let k = starts.partition_point(|&s| s <= i) - 1;
                (parts[k].build)(i - starts[k])
            }),
        }
    }
}

impl From<Element> for ForEach {
    fn from(e: Element) -> Self {
        ForEach::from_fn(1, move |_| e.clone())
    }
}

/// L'identité d'une ligne : son `.id(…)`, sinon l'endroit où `.vk` l'écrit, sinon sa place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum RowId {
    Site(u64),
    Key(Key),
    Index(usize),
}

fn row_id(e: &Element, i: usize) -> RowId {
    // A row has a site only without an `.id()`; in a list, its key is then its position.
    e.site
        .map(RowId::Site)
        .or_else(|| e.key.clone().map(RowId::Key))
        .unwrap_or(RowId::Index(i))
}

/// Le primitive de `LazyVStack` et `LazyHStack`.
#[derive(Clone)]
pub struct LazyStack {
    pub axis: Axis,
    pub spacing: crate::Gap,
    pub alignment: Alignment,
    pub rows: ForEach,
}

impl std::fmt::Debug for LazyStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyStack")
            .field("axis", &self.axis)
            .field("rows", &self.rows)
            .finish()
    }
}

/// L'état d'une pile paresseuse : les longueurs mesurées et les lignes construites.
#[derive(Default)]
pub struct LazyState {
    spacing: f32,
    /// La longueur de chaque ligne sur l'axe de la pile, si elle a été mesurée.
    lengths: Vec<Option<f32>>,
    measured_sum: f64,
    measured: usize,
    /// La plus grande largeur (en travers) mesurée.
    cross: f32,
    /// Les lignes construites, dans l'ordre : place, identité, nœud.
    built: Vec<(usize, RowId, NodeId)>,
    /// Les lignes de la dernière construction (pour savoir si les données ont changé).
    build: Option<Rc<dyn Fn(usize) -> Element>>,
    /// A `LazyVGrid`: its rows for a number of columns and the cells they were made from.
    grid: Option<GridRows>,
}

/// The rows of a grid, kept while the width and the cells stay the same (so the rows built are kept too).
struct GridRows {
    column_spacing: f32,
    widths: Vec<f32>,
    cells: Rc<dyn Fn(usize) -> Element>,
    rows: ForEach,
}

impl LazyState {
    fn estimate(&self) -> f32 {
        if self.measured == 0 {
            FIRST_ESTIMATE
        } else {
            (self.measured_sum / self.measured as f64) as f32
        }
    }

    fn length(&self, i: usize) -> f32 {
        self.lengths[i].unwrap_or_else(|| self.estimate())
    }

    fn set_length(&mut self, i: usize, len: f32) -> bool {
        match self.lengths[i] {
            Some(old) if (old - len).abs() < 0.01 => false,
            Some(old) => {
                self.measured_sum += (len - old) as f64;
                self.lengths[i] = Some(len);
                true
            }
            None => {
                self.measured_sum += len as f64;
                self.measured += 1;
                self.lengths[i] = Some(len);
                true
            }
        }
    }

    /// Le début de la ligne `i`, depuis le début de la pile.
    fn start_of(&self, i: usize, spacing: f32) -> f32 {
        let est = self.estimate();
        let mut at = 0.0;
        for j in 0..i.min(self.lengths.len()) {
            at += self.lengths[j].unwrap_or(est) + spacing;
        }
        at
    }

    fn total(&self, spacing: f32) -> f32 {
        let n = self.lengths.len();
        if n == 0 {
            return 0.0;
        }
        self.start_of(n, spacing) - spacing
    }
}

fn main_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Vertical { s.height } else { s.width }
}

fn cross_of(axis: Axis, s: Size) -> f32 {
    if axis == Axis::Vertical { s.width } else { s.height }
}

/// Début et longueur d'un rectangle sur l'axe.
fn span(axis: Axis, r: Rect) -> (f32, f32) {
    if axis == Axis::Vertical {
        (r.y(), r.height())
    } else {
        (r.x(), r.width())
    }
}

impl LazyStack {
    fn proposal(&self, cross: Option<f32>) -> Proposal {
        if self.axis == Axis::Vertical {
            Proposal::new(cross, None)
        } else {
            Proposal::new(None, cross)
        }
    }
}

impl Primitive for LazyStack {
    fn name(&self) -> &'static str {
        if self.axis == Axis::Vertical {
            "LazyVStack"
        } else {
            "LazyHStack"
        }
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<LazyState>::default()
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let axis = self.axis;
        let spacing = self.spacing.resolve(cx);
        let count = self.rows.count;
        cx.state_and_text(|st: &mut LazyState, _, _| {
            st.lengths.resize(count, None);
            let main = st.total(spacing);
            let cross = if axis == Axis::Vertical { p.width } else { p.height };
            let cross = cross.unwrap_or(st.cross);
            if axis == Axis::Vertical {
                Size::new(cross, main)
            } else {
                Size::new(main, cross)
            }
        })
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let axis = self.axis;
        let spacing = self.spacing.resolve(cx);
        let count = self.rows.count;
        let (start, len) = span(axis, rect);
        // La zone à construire : la vue qui défile, plus une vue de chaque côté.
        let scroll = cx.scroll_ancestor().map(|s| (s.viewport(), s.offset()));
        let (lo, hi, view_start) = match scroll {
            Some((v, _)) => {
                let (vs, vl) = span(axis, v);
                (vs - vl - start, vs + 2.0 * vl - start, vs - start)
            }
            None => (0.0, len, 0.0),
        };
        let (changed, range, anchor) = {
            let build = self.rows.build.clone();
            cx.state_and_text(|st: &mut LazyState, _, _| {
                st.lengths.resize(count, None);
                let changed = !st.build.as_ref().is_some_and(|b| Rc::ptr_eq(b, &build));
                st.build = Some(build);
                // Les lignes dont une partie tombe dans `lo..hi`.
                let est = st.estimate();
                let mut at = 0.0;
                let mut first = count;
                let mut last = 0;
                let mut anchor = None;
                for i in 0..count {
                    let l = st.lengths[i].unwrap_or(est);
                    if at + l >= lo && first == count {
                        first = i;
                    }
                    // La première ligne visible : elle ne doit pas bouger à l'écran.
                    if anchor.is_none() && at + l > view_start {
                        anchor = Some((i, at));
                    }
                    if at > hi {
                        break;
                    }
                    last = i;
                    at += l + spacing;
                }
                (
                    changed,
                    first.min(count)..(last + 1).max(first).min(count),
                    anchor,
                )
            })
        };
        // Les lignes construites qu'on garde, par identité.
        let built = cx.state_and_text(|st: &mut LazyState, _, _| std::mem::take(&mut st.built));
        let mut by_index: HashMap<usize, (RowId, NodeId)> = HashMap::new();
        let mut by_id: HashMap<RowId, NodeId> = HashMap::new();
        for (i, id, n) in built {
            by_index.insert(i, (id.clone(), n));
            by_id.insert(id, n);
        }
        let mut rows = Vec::with_capacity(range.len());
        // Rows are built here, during layout: they read the environment above the container (language,
        // string table, models), like the views built at once.
        let values = values_above(cx.tree, cx.node);
        for i in range.clone() {
            // Les mêmes données : une ligne déjà là est gardée telle quelle.
            if !changed && let Some((id, n)) = by_index.get(&i).cloned() {
                by_id.remove(&id);
                rows.push((i, id, n));
                continue;
            }
            let element = with_values_noted(cx.tree, cx.node, values.clone(), || (self.rows.build)(i));
            let id = row_id(&element, i);
            let node = match by_id.remove(&id) {
                Some(n) => cx.update_child(n, element),
                None => cx.insert_child(element),
            };
            rows.push((i, id, node));
        }
        // Les lignes trop loin : détruites, avec leur état.
        for (_, n) in by_id {
            cx.remove_child(n);
        }
        cx.set_children(rows.iter().map(|r| r.2).collect());
        // Mesure des lignes construites.
        let cross_len = cross_of(axis, rect.size);
        let proposal = self.proposal(Some(cross_len));
        let mut grew = false;
        let mut sizes = Vec::with_capacity(rows.len());
        for &(i, _, n) in &rows {
            let s = cx.measure(n, proposal);
            sizes.push(s);
            let (main, cross) = (main_of(axis, s), cross_of(axis, s));
            grew |= cx.state_and_text(|st: &mut LazyState, _, _| {
                st.cross = st.cross.max(cross);
                st.set_length(i, main)
            });
        }
        // Les lignes au-dessus de la première visible ont pu changer de taille : la vue qui défile suit,
        // pour que rien ne saute à l'écran.
        let mut delta = 0.0;
        if let Some((a, before)) = anchor {
            let after = cx.state_and_text(|st: &mut LazyState, _, _| st.start_of(a, spacing));
            delta = after - before;
            let at_top = scroll.is_none_or(|(_, o)| if axis == Axis::Vertical { o.y } else { o.x } <= 0.0);
            if delta.abs() > 0.01 && !at_top {
                let i = if axis == Axis::Vertical { 1 } else { 0 };
                if let Some(s) = cx.scroll_ancestor() {
                    s.shift(i, delta);
                }
            } else {
                delta = 0.0;
            }
        }
        if grew {
            cx.request_relayout();
        }
        // Placement.
        let origin = start - delta;
        let mut at = rows.first().map_or(0.0, |r| {
            cx.state_and_text(|st: &mut LazyState, _, _| st.start_of(r.0, spacing))
        });
        for (k, &(i, _, n)) in rows.iter().enumerate() {
            let s = sizes[k];
            let l = cx.state_and_text(|st: &mut LazyState, _, _| st.length(i));
            let r = if axis == Axis::Vertical {
                let x = self.alignment.offset(rect.x(), rect.width(), s.width);
                Rect::new(x, origin + at, s.width, l)
            } else {
                let y = self.alignment.offset(rect.y(), rect.height(), s.height);
                Rect::new(origin + at, y, l, s.height)
            };
            cx.place(n, r);
            at += l + spacing;
        }
        cx.state_and_text(|st: &mut LazyState, _, _| {
            st.spacing = spacing;
            st.built = rows
        });
    }

    fn find_key(&self, state: &dyn Any, rect: Rect, key: &Key) -> Option<Rect> {
        let st = state.downcast_ref::<LazyState>()?;
        let i = (0..self.rows.count).find(|&i| {
            let e = (self.rows.build)(i);
            match &e.key {
                Some(k) => k == key,
                None => *key == Key::Int(i as i64),
            }
        })?;
        let est = st.estimate();
        let at = (0..i)
            .map(|j| st.lengths.get(j).copied().flatten().unwrap_or(est) + st.spacing)
            .sum::<f32>();
        let l = st.lengths.get(i).copied().flatten().unwrap_or(est);
        Some(if self.axis == Axis::Vertical {
            Rect::new(rect.x(), rect.y() + at, rect.width(), l)
        } else {
            Rect::new(rect.x() + at, rect.y(), l, rect.height())
        })
    }
}

/// Une pile paresseuse : `LazyVStack![ForEach(0..100_000, |i| ligne(*i))]` dans une `ScrollView`.
pub fn lazy_stack(
    axis: Axis,
    spacing: impl Into<crate::Gap>,
    alignment: Alignment,
    parts: Vec<ForEach>,
) -> Element {
    Element::new(
        LazyStack {
            axis,
            spacing: spacing.into(),
            alignment,
            rows: ForEach::chain(parts),
        },
        Vec::new(),
    )
}

/// Ce qu'on peut mettre dans une `LazyVStack` : une vue (une ligne) ou un [`ForEach`] (des lignes).
pub trait IntoRows {
    fn into_rows(self) -> ForEach;
}

impl IntoRows for ForEach {
    fn into_rows(self) -> ForEach {
        self
    }
}

impl<V: crate::element::View> IntoRows for V {
    fn into_rows(self) -> ForEach {
        ForEach::from(self.into_element())
    }
}

/// Un [`ForEach`] rangé dans un `Element`, pour passer par une liste d'enfants (le schéma, le `.vk`, le C) :
/// une pile paresseuse le reconnaît et ne construit ses lignes qu'à la demande. Ailleurs, il ne dessine rien.
#[derive(Clone, Debug)]
pub struct LazyRows(pub ForEach);

impl Primitive for LazyRows {
    fn name(&self) -> &'static str {
        "ForEach"
    }
}

impl ForEach {
    /// Le range dans un `Element` (voir [`LazyRows`]).
    pub fn into_element(self) -> Element {
        Element::new(LazyRows(self), Vec::new())
    }

    /// Un enfant d'une liste : ses lignes s'il porte un [`LazyRows`], sinon lui seul.
    pub fn from_child(e: Element) -> ForEach {
        match e.primitive::<LazyRows>() {
            Some(r) => r.0.clone().flatten().written_in(e.site_around()),
            None => ForEach::from(e),
        }
    }

    /// These rows, known to be written in `site` (the `ForEach` or the `Section` that holds them), so that
    /// the rows of two of them are told apart.
    pub(crate) fn written_in(self, site: Option<u64>) -> ForEach {
        let Some(site) = site else { return self };
        ForEach::from_fn(self.count, move |i| {
            let mut e = (self.build)(i);
            e.add_site(site);
            e
        })
    }

    /// Des `ForEach` dans un `ForEach` (`ForEach(noms) { n in ForEach(…) }`) : les lignes de chacun, à la
    /// suite. Les lignes du dehors sont construites tout de suite (il y en a peu), celles du dedans
    /// restent paresseuses.
    pub fn flatten(self) -> ForEach {
        const MAX_OUTER: usize = 4096;
        if self.count == 0 || self.count > MAX_OUTER || (self.build)(0).primitive::<LazyRows>().is_none() {
            return self;
        }
        ForEach::chain(
            (0..self.count)
                .map(|i| ForEach::from_child((self.build)(i)))
                .collect(),
        )
    }
}

// --- `LazyVGrid` ------------------------------------------------------------------------------------

/// The size of a column of a [`LazyVGrid`], as SwiftUI's `GridItem`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridItem {
    /// Always this width.
    Fixed(f32),
    /// Shares the width left with the other flexible columns, between `min` and `max`.
    Flexible { min: f32, max: f32 },
    /// As many columns as fit, each at least `min` wide (and at most `max`).
    Adaptive { min: f32, max: f32 },
}

impl GridItem {
    pub fn fixed(width: f32) -> GridItem {
        GridItem::Fixed(width)
    }

    /// Flexible, from 10 points to no limit.
    pub fn flexible() -> GridItem {
        GridItem::Flexible {
            min: 10.0,
            max: f32::INFINITY,
        }
    }

    pub fn flexible_range(min: f32, max: f32) -> GridItem {
        GridItem::Flexible { min, max }
    }

    /// As many columns as fit, each at least `min` wide.
    pub fn adaptive(min: f32) -> GridItem {
        GridItem::Adaptive {
            min,
            max: f32::INFINITY,
        }
    }

    pub fn adaptive_range(min: f32, max: f32) -> GridItem {
        GridItem::Adaptive { min, max }
    }
}

/// The widths of the columns of `items` in `width`, `spacing` apart.
pub fn grid_column_widths(items: &[GridItem], width: f32, spacing: f32) -> Vec<f32> {
    // Adaptive items become as many flexible columns as fit in their share.
    let fixed: f32 = items
        .iter()
        .map(|i| match i {
            GridItem::Fixed(w) => *w,
            _ => 0.0,
        })
        .sum();
    let others = items.iter().filter(|i| !matches!(i, GridItem::Fixed(_))).count();
    let gaps = spacing * items.len().saturating_sub(1) as f32;
    let share = if others == 0 {
        0.0
    } else {
        ((width - fixed - gaps) / others as f32).max(0.0)
    };
    let mut cols: Vec<GridItem> = Vec::new();
    for item in items {
        match *item {
            GridItem::Adaptive { min, max } => {
                // Without a width to fill (measured for its ideal size), one column: not as many as an
                // infinite width holds.
                let n = if share.is_finite() {
                    (((share + spacing) / (min.max(1.0) + spacing)).floor() as usize).max(1)
                } else {
                    1
                };
                for _ in 0..n {
                    cols.push(GridItem::Flexible { min, max });
                }
            }
            other => cols.push(other),
        }
    }
    let gaps = spacing * cols.len().saturating_sub(1) as f32;
    let fixed: f32 = cols
        .iter()
        .map(|i| match i {
            GridItem::Fixed(w) => *w,
            _ => 0.0,
        })
        .sum();
    let mut left = (width - fixed - gaps).max(0.0);
    let mut flexible: Vec<usize> = (0..cols.len())
        .filter(|&k| !matches!(cols[k], GridItem::Fixed(_)))
        .collect();
    let mut widths: Vec<f32> = cols
        .iter()
        .map(|i| match i {
            GridItem::Fixed(w) => *w,
            _ => 0.0,
        })
        .collect();
    // Share what is left; a column held by its bound gives back the rest to the others.
    while !flexible.is_empty() {
        let each = left / flexible.len() as f32;
        let held = flexible.iter().position(|&k| {
            let (GridItem::Flexible { min, max } | GridItem::Adaptive { min, max }) = cols[k] else {
                return false;
            };
            each < min || each > max
        });
        match held {
            Some(pos) => {
                let k = flexible.remove(pos);
                let (GridItem::Flexible { min, max } | GridItem::Adaptive { min, max }) = cols[k] else {
                    unreachable!()
                };
                widths[k] = each.clamp(min, max);
                left = (left - widths[k]).max(0.0);
            }
            None => {
                for &k in &flexible {
                    widths[k] = each;
                }
                break;
            }
        }
    }
    widths
}

/// The primitive of [`LazyVGrid`]: the cells in rows of as many columns as its items give, built only
/// near the visible part of the scroll view, like a `LazyVStack` of rows.
#[derive(Clone)]
pub struct LazyGrid {
    pub columns: Vec<GridItem>,
    pub spacing: crate::Gap,
    pub column_spacing: crate::Gap,
    pub alignment: Alignment,
    pub cells: ForEach,
}

impl std::fmt::Debug for LazyGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyGrid")
            .field("columns", &self.columns)
            .field("cells", &self.cells)
            .finish()
    }
}

impl LazyGrid {
    /// The rows for `width`, kept in the state while the columns and the cells stay the same.
    fn stack(&self, cx: &mut LayoutCx<'_>, width: Option<f32>) -> LazyStack {
        let columns = self.columns.clone();
        let (spacing, column_spacing) = (self.spacing, self.column_spacing.resolve(cx));
        let cells = self.cells.clone();
        let alignment = self.alignment;
        let rows = cx.state_and_text(|st: &mut LazyState, _, _| {
            let width = width.unwrap_or(st.cross);
            let widths = grid_column_widths(&columns, width, column_spacing);
            if let Some(g) = &st.grid
                && g.column_spacing == column_spacing
                && g.widths == widths
                && Rc::ptr_eq(&g.cells, &cells.build)
            {
                return g.rows.clone();
            }
            let n = widths.len().max(1);
            let count = cells.count.div_ceil(n);
            let total = cells.count;
            let build = cells.build.clone();
            let w = Rc::new(widths.clone());
            let rows = ForEach::from_fn(count, move |r| {
                let mut row = Vec::with_capacity(n);
                let mut key = None;
                for c in 0..n {
                    let i = r * n + c;
                    let cell = if i < total {
                        let e = build(i);
                        if c == 0 {
                            key = e.key.clone();
                        }
                        e
                    } else {
                        crate::views::stack(Axis::Horizontal, Some(0.0), Vec::new())
                    };
                    row.push(cell.wrap(crate::layout::Frame {
                        width: Some(w[c]),
                        height: None,
                        alignment: alignment.into(),
                    }));
                }
                let mut e = crate::views::stack(Axis::Horizontal, Some(column_spacing), row);
                e.key = key;
                e
            });
            st.grid = Some(GridRows {
                column_spacing,
                widths,
                cells: cells.build.clone(),
                rows: rows.clone(),
            });
            rows
        });
        LazyStack {
            axis: Axis::Vertical,
            spacing,
            alignment: Alignment::Leading,
            rows,
        }
    }
}

impl Primitive for LazyGrid {
    fn name(&self) -> &'static str {
        "LazyVGrid"
    }

    fn create_state(&self) -> Box<dyn Any> {
        Box::<LazyState>::default()
    }

    fn manages_children(&self) -> bool {
        true
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let stack = self.stack(cx, p.width);
        let s = stack.size_that_fits(cx, p);
        // Its width: what the columns take when nothing is proposed.
        let width = p.width.unwrap_or_else(|| {
            let w = grid_column_widths(&self.columns, 0.0, self.column_spacing.resolve(cx));
            w.iter().sum::<f32>() + self.column_spacing.resolve(cx) * w.len().saturating_sub(1) as f32
        });
        cx.state_and_text(|st: &mut LazyState, _, _| st.cross = st.cross.max(width));
        Size::new(width, s.height)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let stack = self.stack(cx, Some(rect.width()));
        stack.place(cx, rect);
    }

    fn find_key(&self, state: &dyn Any, rect: Rect, key: &Key) -> Option<Rect> {
        let st = state.downcast_ref::<LazyState>()?;
        let g = st.grid.as_ref()?;
        let n = g.widths.len().max(1);
        let i = (0..self.cells.count).find(|&i| {
            let e = (self.cells.build)(i);
            match &e.key {
                Some(k) => k == key,
                None => *key == Key::Int(i as i64),
            }
        })?;
        let row = i / n;
        let est = st.estimate();
        let at = (0..row)
            .map(|j| st.lengths.get(j).copied().flatten().unwrap_or(est) + st.spacing)
            .sum::<f32>();
        let l = st.lengths.get(row).copied().flatten().unwrap_or(est);
        let x = (0..i % n).map(|c| g.widths[c] + g.column_spacing).sum::<f32>();
        Some(Rect::new(rect.x() + x, rect.y() + at, g.widths[i % n], l))
    }
}

/// A lazy vertical grid, as SwiftUI's `LazyVGrid`: the cells fill rows of columns given by
/// [`GridItem`]s, and only the rows near the visible part of the `ScrollView` are built.
/// `LazyVGrid(vec![GridItem::adaptive(80.0)], ForEach(0..1000, |i| case(*i)))`.
#[allow(non_snake_case)]
pub fn LazyVGrid(columns: Vec<GridItem>, cells: impl IntoRows) -> LazyVGridView {
    LazyVGridView {
        grid: LazyGrid {
            columns,
            spacing: DEFAULT_SPACING,
            column_spacing: DEFAULT_SPACING,
            alignment: Alignment::Center,
            cells: cells.into_rows(),
        },
    }
}

/// A [`LazyVGrid`] being written.
#[derive(Clone, Debug)]
pub struct LazyVGridView {
    grid: LazyGrid,
}

impl LazyVGridView {
    /// The space between rows.
    pub fn spacing(mut self, spacing: impl Into<crate::Gap>) -> Self {
        self.grid.spacing = spacing.into();
        self
    }

    /// The space between columns.
    pub fn column_spacing(mut self, spacing: impl Into<crate::Gap>) -> Self {
        self.grid.column_spacing = spacing.into();
        self
    }

    /// Where a cell sits in its column (centered by default).
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.grid.alignment = alignment;
        self
    }
}

impl crate::element::View for LazyVGridView {
    fn into_element(self) -> Element {
        Element::new(self.grid, Vec::new())
    }
}
