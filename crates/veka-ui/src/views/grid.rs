//! `Grid` and `GridRow`, as in SwiftUI: a grid built all at once whose columns take the width of their
//! widest cell, and the cell modifiers `.grid_cell_columns`, `.grid_column_alignment`,
//! `.grid_cell_anchor` and `.grid_cell_unsized_axes`.

use veka_foundation::{Rect, Size};

use crate::element::Element;
use crate::layout::{Alignment, Axis, DEFAULT_SPACING};
use crate::primitive::{LayoutCx, Primitive, Proposal};
use crate::tree::{self, NodeId};

use super::layout_modifiers::Alignment2D;

/// The axes on which a cell takes no part in the size of its column or row
/// (`.grid_cell_unsized_axes`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct UnsizedAxes {
    pub horizontal: bool,
    pub vertical: bool,
}

impl UnsizedAxes {
    pub const HORIZONTAL: Self = Self {
        horizontal: true,
        vertical: false,
    };
    pub const VERTICAL: Self = Self {
        horizontal: false,
        vertical: true,
    };
    pub const BOTH: Self = Self {
        horizontal: true,
        vertical: true,
    };
}

/// What the cell modifiers say about a view of a grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridCell {
    /// The number of columns it spans (1 by default).
    pub columns: Option<usize>,
    /// The horizontal alignment of its whole column.
    pub column_alignment: Option<Alignment>,
    /// Where it goes in its cell, instead of the grid's or the row's alignment.
    pub anchor: Option<Alignment2D>,
    pub unsized_axes: Option<UnsizedAxes>,
}

impl GridCell {
    /// `self`, with what it leaves unset taken from `inner`.
    fn or(self, inner: GridCell) -> GridCell {
        GridCell {
            columns: self.columns.or(inner.columns),
            column_alignment: self.column_alignment.or(inner.column_alignment),
            anchor: self.anchor.or(inner.anchor),
            unsized_axes: self.unsized_axes.or(inner.unsized_axes),
        }
    }
}

/// The primitive of a cell modifier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridCellModifier(pub GridCell);

impl Primitive for GridCellModifier {
    fn name(&self) -> &'static str {
        let c = &self.0;
        if c.columns.is_some() {
            "gridCellColumns"
        } else if c.column_alignment.is_some() {
            "gridColumnAlignment"
        } else if c.anchor.is_some() {
            "gridCellAnchor"
        } else {
            "gridCellUnsizedAxes"
        }
    }

    fn grid_cell(&self) -> Option<GridCell> {
        Some(self.0)
    }
}

/// The cell information of a view: on it, or on the modifiers around its content.
pub(crate) fn grid_cell_of(t: &tree::Tree, mut id: NodeId) -> GridCell {
    let mut out = GridCell::default();
    loop {
        let node = &t.nodes[id];
        if let Some(c) = node.prim.grid_cell() {
            out = out.or(c);
        }
        let modifier = node.prim.name().starts_with(|c: char| c.is_ascii_lowercase());
        match (modifier, node.children.as_slice()) {
            (true, [only]) => id = *only,
            _ => return out,
        }
    }
}

/// The primitive of [`Grid`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridPrim {
    pub alignment: Alignment2D,
    pub horizontal_spacing: crate::Gap,
    pub vertical_spacing: crate::Gap,
}

/// The primitive of [`GridRow`]: in a grid, its children are the cells of a row; elsewhere, a `HStack`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridRowPrim {
    /// The vertical alignment of its cells (`Leading`: top).
    pub alignment: Option<Alignment>,
}

/// A cell placed by the grid.
struct Cell {
    id: NodeId,
    column: usize,
    span: usize,
    info: GridCell,
}

/// A row: its cells, or one view across all the columns.
struct Row {
    id: NodeId,
    alignment: Option<Alignment>,
    cells: Vec<Cell>,
    /// A view that is not a `GridRow`: it spans every column.
    whole: bool,
}

struct Plan {
    columns: Vec<f32>,
    rows: Vec<f32>,
    grid: Vec<Row>,
}

impl GridPrim {
    fn rows(&self, cx: &LayoutCx<'_>) -> (Vec<Row>, usize) {
        let mut rows = Vec::new();
        let mut count = 0;
        for id in cx.children() {
            let node = &cx.tree.nodes[id];
            if let Some(r) = (node.prim.as_ref() as &dyn std::any::Any).downcast_ref::<GridRowPrim>() {
                let mut column = 0;
                let mut cells = Vec::new();
                for c in cx.tree.live_children(id) {
                    let info = grid_cell_of(cx.tree, c);
                    let span = info.columns.unwrap_or(1).max(1);
                    cells.push(Cell {
                        id: c,
                        column,
                        span,
                        info,
                    });
                    column += span;
                }
                count = count.max(column);
                rows.push(Row {
                    id,
                    alignment: r.alignment,
                    cells,
                    whole: false,
                });
            } else {
                rows.push(Row {
                    id,
                    alignment: None,
                    cells: vec![Cell {
                        id,
                        column: 0,
                        span: 0,
                        info: grid_cell_of(cx.tree, id),
                    }],
                    whole: true,
                });
            }
        }
        for r in rows.iter_mut().filter(|r| r.whole) {
            r.cells[0].span = count.max(1);
        }
        (rows, count)
    }

    fn span_width(&self, cx: &LayoutCx<'_>, columns: &[f32], from: usize, span: usize) -> f32 {
        let end = (from + span).min(columns.len());
        columns[from.min(end)..end].iter().sum::<f32>()
            + self.horizontal_spacing.resolve(cx) * span.saturating_sub(1) as f32
    }

    fn plan(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Plan {
        let (grid, count) = self.rows(cx);
        let mut columns = vec![0.0f32; count];
        let mut flexible = vec![false; count];
        let ideal =
            |cx: &mut LayoutCx<'_>, id| tree::measure(cx.tree, cx.text, id, Proposal::new(None, None));
        // The widest cell of each column (single cells first, then those that span several).
        for pass in [false, true] {
            for row in grid.iter().filter(|r| !r.whole) {
                for cell in row.cells.iter().filter(|c| (c.span > 1) == pass) {
                    if cell.info.unsized_axes.is_some_and(|u| u.horizontal) {
                        continue;
                    }
                    let w = ideal(cx, cell.id).width;
                    if cell.span == 1 {
                        columns[cell.column] = columns[cell.column].max(w);
                        let wide = tree::measure(
                            cx.tree,
                            cx.text,
                            cell.id,
                            Proposal::new(Some(f32::INFINITY), None),
                        );
                        flexible[cell.column] |= wide.width > w + 0.5;
                    } else {
                        let have = self.span_width(cx, &columns, cell.column, cell.span);
                        if w > have && cell.column + cell.span <= count {
                            columns[cell.column + cell.span - 1] += w - have;
                        }
                    }
                }
            }
        }
        // The width proposed: the flexible columns share what is left, or every column shrinks.
        if let Some(w) = p.width.filter(|w| w.is_finite() && count > 0) {
            let total = self.span_width(cx, &columns, 0, count);
            let n = flexible.iter().filter(|&&f| f).count();
            if w > total && n > 0 {
                let extra = (w - total) / n as f32;
                for (c, f) in columns.iter_mut().zip(&flexible) {
                    if *f {
                        *c += extra;
                    }
                }
            } else if w < total {
                // Too narrow: a column that fits in its share keeps its width, the widest ones shrink (a
                // short name keeps its line, a long description wraps), as the views of an `HStack`.
                let mut room =
                    (w - self.horizontal_spacing.resolve(cx) * count.saturating_sub(1) as f32).max(0.0);
                let mut order: Vec<usize> = (0..count).collect();
                order.sort_by(|&a, &b| columns[a].total_cmp(&columns[b]));
                for (k, &i) in order.iter().enumerate() {
                    columns[i] = columns[i].min(room / (count - k) as f32);
                    room -= columns[i];
                }
            }
        }
        let mut rows = Vec::with_capacity(grid.len());
        for row in &grid {
            let mut h = 0.0f32;
            for cell in &row.cells {
                if cell.info.unsized_axes.is_some_and(|u| u.vertical) {
                    continue;
                }
                let w = self.span_width(cx, &columns, cell.column, cell.span);
                let s = tree::measure(cx.tree, cx.text, cell.id, Proposal::new(Some(w), None));
                h = h.max(s.height);
            }
            rows.push(h);
        }
        Plan { columns, rows, grid }
    }

    fn size(&self, cx: &LayoutCx<'_>, plan: &Plan) -> Size {
        let n = plan.columns.len();
        let w = self.span_width(cx, &plan.columns, 0, n);
        let h = plan.rows.iter().sum::<f32>()
            + self.vertical_spacing.resolve(cx) * plan.rows.len().saturating_sub(1) as f32;
        Size::new(w, h)
    }
}

impl Primitive for GridPrim {
    fn name(&self) -> &'static str {
        "Grid"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let plan = self.plan(cx, p);
        self.size(cx, &plan)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        let plan = self.plan(cx, Proposal::new(Some(rect.width()), Some(rect.height())));
        let size = self.size(cx, &plan);
        let origin = self.alignment.place(rect, size).origin;
        // The alignment of each column, from its first cell that gives one.
        let mut column_alignment = vec![None; plan.columns.len()];
        for row in &plan.grid {
            for cell in &row.cells {
                if let Some(a) = cell.info.column_alignment
                    && cell.column < column_alignment.len()
                {
                    column_alignment[cell.column].get_or_insert(a);
                }
            }
        }
        let mut lefts = Vec::with_capacity(plan.columns.len());
        let mut x = origin.x;
        for w in &plan.columns {
            lefts.push(x);
            x += w + self.horizontal_spacing.resolve(cx);
        }
        let mut y = origin.y;
        for (row, &h) in plan.grid.iter().zip(&plan.rows) {
            let width = self.span_width(cx, &plan.columns, 0, plan.columns.len());
            if !row.whole {
                tree::place(cx.tree, cx.text, row.id, Rect::new(origin.x, y, width, h));
            }
            for cell in &row.cells {
                let w = self.span_width(cx, &plan.columns, cell.column, cell.span);
                let left = lefts.get(cell.column).copied().unwrap_or(origin.x);
                let slot = Rect::new(left, y, w, h);
                let s = tree::measure(cx.tree, cx.text, cell.id, Proposal::new(Some(w), Some(h)));
                let alignment = cell.info.anchor.unwrap_or(Alignment2D::new(
                    column_alignment
                        .get(cell.column)
                        .copied()
                        .flatten()
                        .unwrap_or(self.alignment.horizontal),
                    row.alignment.unwrap_or(self.alignment.vertical),
                ));
                tree::place(cx.tree, cx.text, cell.id, alignment.place(slot, s));
            }
            y += h + self.vertical_spacing.resolve(cx);
        }
    }
}

impl GridRowPrim {
    fn in_grid(cx: &LayoutCx<'_>) -> bool {
        cx.tree.nodes[cx.node]
            .parent
            .is_some_and(|p| cx.tree.nodes[p].prim.name() == "Grid")
    }

    fn stack(&self) -> crate::layout::Stack {
        crate::layout::Stack {
            axis: Axis::Horizontal,
            spacing: DEFAULT_SPACING,
            alignment: self.alignment.unwrap_or_default(),
        }
    }
}

impl Primitive for GridRowPrim {
    fn name(&self) -> &'static str {
        "GridRow"
    }

    fn size_that_fits(&self, cx: &mut LayoutCx<'_>, p: Proposal) -> Size {
        let children = cx.children();
        self.stack().size_of(cx, &children, p)
    }

    fn place(&self, cx: &mut LayoutCx<'_>, rect: Rect) {
        // In a grid, the grid places the cells.
        if Self::in_grid(cx) {
            return;
        }
        let children = cx.children();
        self.stack().place_children(cx, &children, rect);
    }
}

/// A grid: each child is a row ([`GridRow`]), or a view across all the columns (a `Divider`). The columns
/// take the width of their widest cell, as SwiftUI's `Grid`.
#[allow(non_snake_case)]
pub fn Grid(rows: Vec<Element>) -> Element {
    GridWith(Alignment2D::CENTER, DEFAULT_SPACING, DEFAULT_SPACING, rows)
}

/// A [`Grid`] with its cells' alignment and its spacings between columns and between rows.
#[allow(non_snake_case)]
pub fn GridWith(
    alignment: Alignment2D,
    horizontal_spacing: impl Into<crate::Gap>,
    vertical_spacing: impl Into<crate::Gap>,
    rows: Vec<Element>,
) -> Element {
    Element::new(
        GridPrim {
            alignment,
            horizontal_spacing: horizontal_spacing.into(),
            vertical_spacing: vertical_spacing.into(),
        },
        rows,
    )
}

/// A row of a [`Grid`]: one child per cell.
#[allow(non_snake_case)]
pub fn GridRow(cells: Vec<Element>) -> Element {
    Element::new(GridRowPrim { alignment: None }, cells)
}

/// A [`GridRow`] whose cells are aligned vertically (`Leading`: top, `Trailing`: bottom).
#[allow(non_snake_case)]
pub fn GridRowWith(alignment: Alignment, cells: Vec<Element>) -> Element {
    Element::new(
        GridRowPrim {
            alignment: Some(alignment),
        },
        cells,
    )
}

impl Element {
    /// In a [`Grid`], the cell spans `n` columns.
    pub fn grid_cell_columns(self, n: usize) -> Element {
        self.wrap(GridCellModifier(GridCell {
            columns: Some(n.max(1)),
            ..Default::default()
        }))
    }

    /// In a [`Grid`], every cell of this cell's column is aligned so (the first cell that says wins).
    pub fn grid_column_alignment(self, alignment: Alignment) -> Element {
        self.wrap(GridCellModifier(GridCell {
            column_alignment: Some(alignment),
            ..Default::default()
        }))
    }

    /// In a [`Grid`], where the view goes in its cell.
    pub fn grid_cell_anchor(self, anchor: Alignment2D) -> Element {
        self.wrap(GridCellModifier(GridCell {
            anchor: Some(anchor),
            ..Default::default()
        }))
    }

    /// In a [`Grid`], the view takes no part in the width of its column or the height of its row on
    /// these axes (a line under a row, for example).
    pub fn grid_cell_unsized_axes(self, axes: UnsizedAxes) -> Element {
        self.wrap(GridCellModifier(GridCell {
            unsized_axes: Some(axes),
            ..Default::default()
        }))
    }
}
