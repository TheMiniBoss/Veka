//! `Table`: rows in columns, with a fixed header, columns resized by dragging their edge, a sort by clicking
//! a header, alternating rows and the selection of a `List` (whose lazy rows it uses).
//!
//! ```
//! # use veka_ui::prelude::*;
//! #[derive(Clone)]
//! struct Fichier { nom: String, taille: u64 }
//! # fn vue() -> impl View {
//! component(|| {
//!     let choisi = State::new(None::<Key>);
//!     let fichiers = vec![Fichier { nom: "a.png".into(), taille: 12 }];
//!     Table(fichiers, |f: &Fichier| Key::from(f.nom.as_str()), vec![
//!         TableColumn("Nom", |f: &Fichier| Text(f.nom.clone())).sort_by(|a, b| a.nom.cmp(&b.nom)),
//!         TableColumn("Taille", |f: &Fichier| Text(f.taille.to_string())).width(80),
//!     ])
//!     .selection(choisi)
//! })
//! # }
//! ```

use std::cmp::Ordering;
use std::rc::Rc;

use veka_colora::Token;
use veka_foundation::{Cursor, Point, Rect, Size};
use veka_graphics::Shape;

use crate::element::{Element, Key, View, component};
use crate::env::Font;
use crate::layout::{Alignment, Axis, Flex, FlexFrame};
use crate::state::State;
use crate::views::{DragGesture, ForEach, ListSelection, Rectangle, Text, list, stack};

/// The space between the edge of the table and the first column, as in a `List` row.
const EDGE: f32 = 12.0;
/// The width of the handle between two headers.
const HANDLE: f32 = 8.0;
/// The space between two columns.
const GAP: f32 = 8.0;

/// How two rows compare in a column.
type Compare<T> = Rc<dyn Fn(&T, &T) -> Ordering>;

/// A column of a [`Table`]: its title, how a row shows in it, its width, and how rows compare in it.
pub struct TableColumn<T> {
    title: String,
    cell: Rc<dyn Fn(&T) -> Element>,
    width: f32,
    min: f32,
    max: f32,
    /// Stretched: shares the width left by the other columns with the other stretched ones.
    weight: Option<f32>,
    compare: Option<Compare<T>>,
}

impl<T> Clone for TableColumn<T> {
    fn clone(&self) -> Self {
        TableColumn {
            title: self.title.clone(),
            cell: self.cell.clone(),
            width: self.width,
            min: self.min,
            max: self.max,
            weight: self.weight,
            compare: self.compare.clone(),
        }
    }
}

/// A column titled `title`, where each row shows as `cell(row)`. 120 points wide, from 40 to 1000.
#[allow(non_snake_case)]
pub fn TableColumn<T: 'static>(
    title: impl Into<String>,
    cell: impl Fn(&T) -> Element + 'static,
) -> TableColumn<T> {
    TableColumn {
        title: title.into(),
        cell: Rc::new(cell),
        width: 120.0,
        min: 40.0,
        max: 1000.0,
        weight: None,
        compare: None,
    }
}

impl<T: 'static> TableColumn<T> {
    /// A fixed width: it cannot be resized.
    pub fn width(mut self, width: impl crate::views::Length) -> Self {
        let w = width.points();
        (self.width, self.min, self.max) = (w, w, w);
        self
    }

    /// Its width at first, and how far it can be resized.
    pub fn width_range(mut self, min: f32, ideal: f32, max: f32) -> Self {
        (self.min, self.width, self.max) = (min, ideal.clamp(min, max.max(min)), max.max(min));
        self
    }

    /// Stretched: the column takes `weight` shares of the width left by the fixed columns (a column of
    /// weight 2 is twice as wide as one of weight 1), never less than its minimum (`width_range`, 40 by
    /// default). Dragging its edge changes its weight. Without any weight, the last column stretches.
    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = Some(weight.max(0.01));
        self
    }

    /// A click on its header sorts the rows with `compare` (again: the other way).
    pub fn sort_by(mut self, compare: impl Fn(&T, &T) -> Ordering + 'static) -> Self {
        self.compare = Some(Rc::new(compare));
        self
    }

    /// A click on its header sorts the rows by `key(row)`.
    pub fn sort_by_key<K: Ord>(self, key: impl Fn(&T) -> K + 'static) -> Self {
        self.sort_by(move |a, b| key(a).cmp(&key(b)))
    }
}

/// The sort of a table: the column and the direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableSort {
    pub column: usize,
    pub ascending: bool,
}

/// Rows in columns, like SwiftUI's `Table`: `Table(rows, |r| key, columns)`. Build it with [`Table`].
pub struct TableView<T> {
    rows: Rc<Vec<T>>,
    id: Rc<dyn Fn(&T) -> Key>,
    columns: Rc<Vec<TableColumn<T>>>,
    selection: ListSelection,
    sort: Option<crate::views::Bind<Option<TableSort>>>,
    alternating: bool,
}

/// A table of `rows`, each known by `id(row)` (for the selection), shown in `columns`.
#[allow(non_snake_case)]
pub fn Table<T: Clone + 'static>(
    rows: impl IntoIterator<Item = T>,
    id: impl Fn(&T) -> Key + 'static,
    columns: Vec<TableColumn<T>>,
) -> TableView<T> {
    TableView {
        rows: Rc::new(rows.into_iter().collect()),
        id: Rc::new(id),
        columns: Rc::new(columns),
        selection: ListSelection::None,
        sort: None,
        alternating: true,
    }
}

impl<T: Clone + 'static> TableView<T> {
    /// The selected rows, as in a `List` (`State<Option<Key>>` or `State<HashSet<Key>>`).
    pub fn selection(mut self, selection: impl Into<ListSelection>) -> Self {
        self.selection = selection.into();
        self
    }

    /// The sort, kept in a state of the app (otherwise the table keeps it itself).
    pub fn sort_order(mut self, sort: impl Into<crate::views::Bind<Option<TableSort>>>) -> Self {
        self.sort = Some(sort.into());
        self
    }

    /// Every other row shaded (`true` by default).
    pub fn alternating_rows(mut self, on: bool) -> Self {
        self.alternating = on;
        self
    }

    /// Lines between the cells, like the grid of an `NSTableView`: `vertical` between the columns,
    /// `horizontal` under each row (independent of the alternating rows). Same as
    /// `.table_grid_lines(vertical, horizontal)` around the table.
    pub fn grid_lines(self, vertical: bool, horizontal: bool) -> Element {
        self.into_element().table_grid_lines(vertical, horizontal)
    }

    /// `f` gets the size of every column when the person has resized one (at the release), to keep them:
    /// given back as the columns' widths and weights, they restore the table. Same as
    /// `.on_table_column_resize(f)` around the table.
    pub fn on_column_resize(self, f: impl Fn(&[TableColumnSize]) + 'static) -> Element {
        self.into_element().on_table_column_resize(f)
    }
}

/// The size of a column after the person resized the table: its `width` in points, and its `weight` when it
/// stretches (0 otherwise). Given back to `TableColumn::width` and `TableColumn::weight` (or
/// `VekaTableColumn` in C), they restore it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TableColumnSize {
    pub width: f32,
    pub weight: f32,
}

/// What `.on_table_column_resize` calls.
#[derive(Clone)]
#[allow(clippy::type_complexity)]
pub struct OnColumnResize(pub Rc<dyn Fn(&[TableColumnSize])>);

impl PartialEq for OnColumnResize {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for OnColumnResize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnColumnResize")
    }
}

/// The primitive of `.on_table_column_resize`.
#[derive(Clone, Debug, PartialEq)]
struct TableResizePrim(OnColumnResize);

impl crate::primitive::Primitive for TableResizePrim {
    fn name(&self) -> &'static str {
        "onTableColumnResize"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.on_table_column_resize = Some(self.0.clone());
        true
    }
}

/// The lines between the cells of the tables in a subtree: vertical, horizontal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableGridLines {
    pub vertical: bool,
    pub horizontal: bool,
}

/// The primitive of `.table_grid_lines`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TableGridPrim(TableGridLines);

impl crate::primitive::Primitive for TableGridPrim {
    fn name(&self) -> &'static str {
        "tableGridLines"
    }

    fn update_env(&self, env: &mut crate::env::EnvironmentEdit<'_>) -> bool {
        env.table_grid = self.0;
        true
    }
}

impl Element {
    /// Lines between the cells of the tables in the subtree: `vertical` between the columns, `horizontal`
    /// under each row (independent of the alternating rows).
    pub fn table_grid_lines(self, vertical: bool, horizontal: bool) -> Element {
        self.wrap(TableGridPrim(TableGridLines { vertical, horizontal }))
    }

    /// `f` gets the size of every column of the tables in the subtree when the person has resized one (at
    /// the release), to keep them (see [`TableColumnSize`]).
    pub fn on_table_column_resize(self, f: impl Fn(&[TableColumnSize]) + 'static) -> Element {
        self.wrap(TableResizePrim(OnColumnResize(Rc::new(f))))
    }
}

/// The handle of a resizable column: it takes the pointer over its whole width and shows the left-right
/// arrows.
#[derive(Debug, PartialEq)]
struct ResizeHandle;

impl crate::primitive::Primitive for ResizeHandle {
    fn name(&self) -> &'static str {
        "TableColumnHandle"
    }

    fn hits_before_children(&self, _state: &dyn std::any::Any, rect: Rect, p: Point) -> bool {
        rect.contains(p)
    }

    fn cursor_at(&self, _state: &dyn std::any::Any, rect: Rect, p: Point) -> Option<Cursor> {
        rect.contains(p).then_some(Cursor::ResizeHorizontal)
    }
}

/// How a column takes its width in a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnSize {
    Fixed(f32),
    Weighted { weight: f32, min: f32 },
}

/// The widths of the columns in `width` (the handles and gaps taken out): the fixed ones first, then the
/// rest shared by weight, each stretched one at least its minimum.
pub fn table_column_widths(sizes: &[ColumnSize], width: f32) -> Vec<f32> {
    let n = sizes.len();
    let between = n.saturating_sub(1) as f32;
    let mut rest = width - between * (HANDLE + GAP);
    let mut weights = 0.0;
    for s in sizes {
        match s {
            ColumnSize::Fixed(w) => rest -= w,
            ColumnSize::Weighted { weight, .. } => weights += weight,
        }
    }
    // A column whose share falls under its minimum keeps the minimum; the others share what is left.
    let mut pinned = vec![false; n];
    loop {
        let mut changed = false;
        for (i, s) in sizes.iter().enumerate() {
            if let ColumnSize::Weighted { weight, min } = *s
                && !pinned[i]
                && weights > 0.0
                && rest.max(0.0) * weight / weights < min
            {
                pinned[i] = true;
                rest -= min;
                weights -= weight;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    sizes
        .iter()
        .enumerate()
        .map(|(i, s)| match *s {
            ColumnSize::Fixed(w) => w,
            ColumnSize::Weighted { min, .. } if pinned[i] => min,
            ColumnSize::Weighted { weight, min } => (rest.max(0.0) * weight / weights.max(1e-6)).max(min),
        })
        .collect()
}

/// The widths of the columns as the header drew them, and the width of the row.
type Drawn = Rc<std::cell::RefCell<(Vec<f32>, f32)>>;

/// Where the header keeps the `.on_table_column_resize` of its place (read at the end of a resize).
type Report = Rc<std::cell::RefCell<Option<OnColumnResize>>>;

/// A row of the table (the header, or one row): its cells take the widths of the columns, with a handle
/// between two of them. The header tells the widths it drew (to resize a stretched column).
struct ColumnsRow {
    sizes: Rc<Vec<ColumnSize>>,
    drawn: Option<Drawn>,
    report: Option<Report>,
}

impl crate::primitive::Primitive for ColumnsRow {
    fn name(&self) -> &'static str {
        "TableRow"
    }

    fn size_that_fits(&self, cx: &mut crate::primitive::LayoutCx<'_>, p: crate::primitive::Proposal) -> Size {
        let least: f32 = self
            .sizes
            .iter()
            .map(|s| match s {
                ColumnSize::Fixed(w) => *w,
                ColumnSize::Weighted { min, .. } => *min,
            })
            .sum::<f32>()
            + self.sizes.len().saturating_sub(1) as f32 * (HANDLE + GAP);
        let width = p.width.unwrap_or(least).max(least);
        let widths = table_column_widths(&self.sizes, width);
        let mut height: f32 = 0.0;
        for (k, c) in cx.children().into_iter().enumerate() {
            let w = if k % 2 == 1 {
                HANDLE
            } else {
                widths.get(k / 2).copied().unwrap_or(0.0)
            };
            height = height.max(
                cx.measure(c, crate::primitive::Proposal::new(Some(w), p.height))
                    .height,
            );
        }
        Size::new(width, height)
    }

    fn place(&self, cx: &mut crate::primitive::LayoutCx<'_>, rect: Rect) {
        let widths = table_column_widths(&self.sizes, rect.width());
        if let Some(d) = &self.drawn {
            *d.borrow_mut() = (widths.clone(), rect.width());
        }
        if let Some(r) = &self.report {
            *r.borrow_mut() = cx.env().on_table_column_resize.clone();
        }
        let mut x = rect.x();
        for (k, c) in cx.children().into_iter().enumerate() {
            let w = if k % 2 == 1 {
                HANDLE
            } else {
                widths.get(k / 2).copied().unwrap_or(0.0)
            };
            let s = cx.measure(c, crate::primitive::Proposal::new(Some(w), Some(rect.height())));
            let y = rect.y() + (rect.height() - s.height) / 2.0;
            cx.place(c, Rect::new(x, y, w, s.height));
            x += w + GAP / 2.0;
        }
    }

    fn paint(&self, cx: &mut crate::primitive::PaintCx<'_>, rect: Rect) {
        cx.paint_children();
        let grid = cx.env().table_grid;
        if !grid.vertical && !grid.horizontal {
            return;
        }
        let color = cx.env().color(&veka_colora::Paint::from(Token::Separator));
        // The row's padding above and below: the lines meet from one row to the next.
        let (top, bottom) = (rect.y() - PAD_Y, rect.max_y() + PAD_Y);
        if grid.vertical {
            let widths = table_column_widths(&self.sizes, rect.width());
            let mut x = rect.x();
            for w in widths.iter().take(widths.len().saturating_sub(1)) {
                x += w + GAP / 2.0;
                let line = Rect::new(x + HANDLE / 2.0 - 0.5, top, 1.0, bottom - top);
                cx.list().fill(Shape::Rectangle, line, color);
                x += HANDLE + GAP / 2.0;
            }
        }
        if grid.horizontal && self.drawn.is_none() {
            let line = Rect::new(rect.x() - EDGE, bottom - 0.5, rect.width() + 2.0 * EDGE, 1.0);
            cx.list().fill(Shape::Rectangle, line, color);
        }
    }
}

/// The space above and below the cells of a row (as a `List` row and the header).
const PAD_Y: f32 = 6.0;

/// The weight that gives the stretched column `i` the width `target` in a row `row_width` wide, the other
/// weights kept.
fn weight_for(sizes: &[ColumnSize], i: usize, target: f32, row_width: f32) -> f32 {
    let ColumnSize::Weighted { weight, .. } = sizes[i] else {
        return target;
    };
    let others: f32 = sizes
        .iter()
        .enumerate()
        .filter(|(k, _)| *k != i)
        .map(|(_, s)| match s {
            ColumnSize::Weighted { weight, .. } => *weight,
            ColumnSize::Fixed(_) => 0.0,
        })
        .sum();
    let current = table_column_widths(sizes, row_width);
    // The width the stretched columns share now.
    let shared: f32 = sizes
        .iter()
        .zip(&current)
        .filter(|(s, _)| matches!(s, ColumnSize::Weighted { .. }))
        .map(|(_, w)| w)
        .sum();
    if others <= 0.0 || shared <= target + 1.0 {
        return weight;
    }
    (target * others / (shared - target)).max(0.01)
}

/// A cell: its content on the leading side, as wide as its column.
fn cell(content: Element) -> Element {
    content.wrap(FlexFrame {
        width: Flex::new().min(0.0).max(f32::INFINITY),
        height: Flex::new(),
        alignment: Alignment::Leading.into(),
    })
}

impl<T: Clone + 'static> View for TableView<T> {
    fn into_element(self) -> Element {
        let TableView {
            rows,
            id,
            columns,
            selection,
            sort,
            alternating,
        } = self;
        component(move || {
            // A width for a fixed or resizable column, a weight for a stretched one.
            let widths = State::new(
                columns
                    .iter()
                    .map(|c| c.weight.unwrap_or(c.width))
                    .collect::<Vec<f32>>(),
            );
            let drawn = State::new(Rc::new(std::cell::RefCell::new((Vec::<f32>::new(), 0.0f32))));
            let drawn = drawn.get();
            let report = State::new(Report::default()).get();
            let own_sort = State::new(None::<TableSort>);
            let sort = sort.clone().unwrap_or_else(|| own_sort.into());
            let current = (sort.get)();
            let w = widths.get();
            let last = columns.len().saturating_sub(1);
            let weighted = columns.iter().any(|c| c.weight.is_some());
            let sizes: Rc<Vec<ColumnSize>> = Rc::new(
                columns
                    .iter()
                    .enumerate()
                    .map(|(i, c)| match c.weight {
                        Some(_) => ColumnSize::Weighted {
                            weight: w[i],
                            min: c.min,
                        },
                        // Without any weight, the last column stretches from its width.
                        None if !weighted && i == last && c.max >= 1000.0 => ColumnSize::Weighted {
                            weight: 1.0,
                            min: w[i],
                        },
                        None => ColumnSize::Fixed(w[i]),
                    })
                    .collect(),
            );

            // The header: titles, a sort arrow, and handles to resize.
            let mut head = Vec::new();
            for (i, c) in columns.iter().enumerate() {
                let arrow = match current {
                    Some(s) if s.column == i => {
                        if s.ascending {
                            " ▲"
                        } else {
                            " ▼"
                        }
                    }
                    _ => "",
                };
                let mut title = Text(format!("{}{arrow}", c.title))
                    .font(Font::Subheadline)
                    .foreground(Token::Gray);
                if c.compare.is_some() {
                    let set = sort.set.clone();
                    title = title.on_tap(move || {
                        let ascending = !matches!(current, Some(s) if s.column == i && s.ascending);
                        set(Some(TableSort { column: i, ascending }));
                    });
                }
                head.push(cell(title));
                if i < last {
                    let resizable = c.min < c.max;
                    let mut handle = stack(
                        Axis::Depth,
                        None,
                        vec![Rectangle().fill(Token::Separator).frame(1, 14)],
                    )
                    .frame(HANDLE, 18);
                    if resizable {
                        // The drag is measured from the handle, which moves with the width: the new width is
                        // the one drawn plus the distance from the handle.
                        let (min, max) = (c.min, c.max);
                        let stretched = matches!(sizes[i], ColumnSize::Weighted { .. });
                        let (sizes, drawn) = (sizes.clone(), drawn.clone());
                        let fallback = w[i];
                        let (ended_drawn, report) = (drawn.clone(), report.clone());
                        let weights: Vec<bool> = sizes
                            .iter()
                            .enumerate()
                            .map(|(k, s)| {
                                matches!(s, ColumnSize::Weighted { .. }) && columns[k].weight.is_some()
                            })
                            .collect();
                        handle = handle.wrap(ResizeHandle).gesture(
                            DragGesture::new()
                                .minimum_distance(0.0)
                                .on_ended(move |_| {
                                    let Some(f) = report.borrow().clone() else {
                                        return;
                                    };
                                    let (drawn_widths, _) = ended_drawn.borrow().clone();
                                    let all = widths.get();
                                    let sizes: Vec<TableColumnSize> = all
                                        .iter()
                                        .enumerate()
                                        .map(|(k, &v)| {
                                            if weights[k] {
                                                TableColumnSize {
                                                    width: drawn_widths.get(k).copied().unwrap_or(0.0),
                                                    weight: v,
                                                }
                                            } else {
                                                TableColumnSize {
                                                    width: v,
                                                    weight: 0.0,
                                                }
                                            }
                                        })
                                        .collect();
                                    (f.0)(&sizes);
                                })
                                .on_changed(move |v| {
                                    // The widths of the last layout, where the handle is now.
                                    let (drawn_widths, row_width) = drawn.borrow().clone();
                                    let shown = drawn_widths.get(i).copied().unwrap_or(fallback);
                                    let mut all = widths.get();
                                    let target = (shown + v.translation.x).clamp(min, max);
                                    if stretched {
                                        all[i] = weight_for(&sizes, i, target, row_width);
                                    } else {
                                        all[i] = target;
                                    }
                                    widths.set(all);
                                }),
                        );
                    }
                    head.push(handle);
                }
            }
            let header = Element::new(
                ColumnsRow {
                    sizes: sizes.clone(),
                    drawn: Some(drawn.clone()),
                    report: Some(report.clone()),
                },
                head,
            )
            .padding_insets(veka_foundation::Insets::new(6.0, EDGE, 6.0, EDGE));

            // The rows, sorted.
            let mut order: Vec<usize> = (0..rows.len()).collect();
            if let Some(s) = current
                && let Some(cmp) = columns.get(s.column).and_then(|c| c.compare.clone())
            {
                order.sort_by(|&a, &b| {
                    let o = cmp(&rows[a], &rows[b]);
                    if s.ascending { o } else { o.reverse() }
                });
            }
            let (rows2, columns2, id2, sizes2) = (rows.clone(), columns.clone(), id.clone(), sizes.clone());
            let body = ForEach::from_fn(order.len(), move |k| {
                let row = &rows2[order[k]];
                let mut cells = Vec::new();
                for (i, c) in columns2.iter().enumerate() {
                    cells.push(cell((c.cell)(row)));
                    if i < last {
                        cells.push(Rectangle().fill(veka_foundation::Color::Clear).frame(HANDLE, 1));
                    }
                }
                let mut e = Element::new(
                    ColumnsRow {
                        sizes: sizes2.clone(),
                        drawn: None,
                        report: None,
                    },
                    cells,
                );
                e.key = Some(id2(row));
                e
            });
            let table = list(selection.clone(), vec![crate::views::ListPart::Rows(body)])
                .alternating_row_backgrounds(alternating);
            stack(
                Axis::Vertical,
                Some(0.0),
                vec![header, crate::views::Divider(), table],
            )
        })
    }
}
