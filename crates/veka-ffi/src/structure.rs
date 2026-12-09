//! Step 14, structure, in C: `veka_table`.

use std::ffi::{c_char, c_void};

use veka_ui::views::{self, ListSelection};
use veka_ui::{Element, Key, View};

use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, string, take};

/// A column of `veka_table`. Widths of 0 take the defaults (120 points, from 40 to 1000); the same `min`,
/// `width` and `max` give a fixed width.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaTableColumn {
    pub title: *const c_char,
    pub min_width: f32,
    pub width: f32,
    pub max_width: f32,
    /// A click on its header sorts the rows with the `compare` function of the table.
    pub sortable: bool,
    /// Above 0, the column stretches: it takes `weight` shares of the width left by the fixed columns
    /// (`min_width` stays its minimum). 0: none (without any weight, the last column stretches).
    pub weight: f32,
}

/// Builds the cell of row `row` in column `column`.
pub type VekaCellFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        row: usize,
        column: usize,
        user: *mut c_void,
    ) -> *mut VekaElement,
>;

/// Compares rows `a` and `b` in column `column`: negative, 0 or positive.
pub type VekaCompareFn =
    Option<unsafe extern "C" fn(a: usize, b: usize, column: usize, user: *mut c_void) -> i32>;

/// A table of `rows` rows in `count` columns, like SwiftUI's `Table`: a fixed header, columns resized by
/// dragging their edge, a sort by a click on a sortable header, alternating rows. `cell(cx, row, column,
/// user)` builds a cell (only the visible rows are built); `compare` (NULL: no sort) orders two rows in a
/// column. `selection`: an integer state holding the chosen row (-1: none), or NULL. A row is known by its
/// number. `user` must stay valid as long as the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_table(
    rows: usize,
    columns: *const VekaTableColumn,
    count: usize,
    cell: VekaCellFn,
    compare: VekaCompareFn,
    user: *mut c_void,
    selection: *mut VekaState,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let cell = cell.ok_or("veka_table: cell function NULL")?;
        if columns.is_null() || count == 0 {
            return Err("veka_table: no columns".into());
        }
        let user = user as usize;
        let mut cols = Vec::with_capacity(count);
        for c in 0..count {
            // SAFETY: `count` columns (API contract).
            let spec = unsafe { *columns.add(c) };
            // SAFETY: a C string (API contract).
            let title = unsafe { string(spec.title, "title") }?;
            let mut col = views::TableColumn(title, move |&row: &usize| -> Element {
                // SAFETY: function and `user` given by the C code, valid as long as the view exists.
                let e = unsafe { cell(context(), row, c, user as *mut c_void) };
                // SAFETY: an element returned by the C code (API contract).
                unsafe { take(e) }.unwrap_or_else(|_| {
                    crate::set_error("veka_table: the cell is NULL");
                    views::Text("")
                })
            });
            if spec.min_width > 0.0 || spec.width > 0.0 || spec.max_width > 0.0 {
                let min = if spec.min_width > 0.0 {
                    spec.min_width
                } else {
                    40.0
                };
                let max = if spec.max_width > 0.0 {
                    spec.max_width
                } else {
                    1000.0
                };
                let width = if spec.width > 0.0 { spec.width } else { 120.0 };
                col = if min == max && width == min {
                    col.width(width)
                } else {
                    col.width_range(min, width, max)
                };
            }
            if spec.weight > 0.0 {
                col = col.weight(spec.weight);
            }
            if spec.sortable
                && let Some(compare) = compare
            {
                col = col.sort_by(move |a: &usize, b: &usize| {
                    // SAFETY: function and `user` given by the C code.
                    unsafe { compare(*a, *b, c, user as *mut c_void) }.cmp(&0)
                });
            }
            cols.push(col);
        }
        let mut table = views::Table(0..rows, |&i: &usize| Key::Int(i as i64), cols);
        if !selection.is_null() {
            table = table.selection(ListSelection::from_binding(crate::keyboard::int_binding(
                selection,
            )?));
        }
        Ok(boxed(table.into_element()))
    })
}

/// Every other row of the lists in the subtree is shaded (`on`), or none (a table has it by default).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_alternating_row_backgrounds(
    element: *mut VekaElement,
    on: bool,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.alternating_row_backgrounds(on)))
    })
}

/// Lines between the cells of the tables in `element`: `vertical` between the columns, `horizontal` under
/// each row, independent of the alternating rows (`veka_alternating_row_backgrounds`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_table_grid_lines(
    element: *mut VekaElement,
    vertical: bool,
    horizontal: bool,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.table_grid_lines(vertical, horizontal)))
    })
}

/// The size of a column after the person resized its table: its `width` in points, and its `weight` when it
/// stretches (0 otherwise). Given back as the `width` and `weight` of its `VekaTableColumn`, they restore it
/// (a stretched one: its `weight`; another one: its `width`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct VekaTableColumnSize {
    pub width: f32,
    pub weight: f32,
}

/// Receives the sizes of the `count` columns of a table (valid during the call).
pub type VekaTableColumnsFn = Option<
    unsafe extern "C" fn(
        cx: *mut VekaContext,
        sizes: *const VekaTableColumnSize,
        count: usize,
        user: *mut c_void,
    ),
>;

/// `callback` gets the size of every column of the tables in `element` when the person has resized one (at
/// the release), so that the host keeps them (in its settings) and gives them back to `veka_table` at the
/// next start. `user` must stay valid as long as the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_table_on_column_resize(
    element: *mut VekaElement,
    callback: VekaTableColumnsFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_table_on_column_resize: function NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_table_column_resize(move |sizes| {
            let c: Vec<VekaTableColumnSize> = sizes
                .iter()
                .map(|s| VekaTableColumnSize {
                    width: s.width,
                    weight: s.weight,
                })
                .collect();
            // SAFETY: function and `user` given by the C code; the sizes live for the call.
            unsafe { callback(context(), c.as_ptr(), c.len(), user as *mut c_void) };
        })))
    })
}

/// The scroll views of the subtree start at the point (`x`, `y`) of their content, from (0, 0) at the top
/// left to (1, 1) at the bottom right; at the bottom (`y` = 1), a view at the end stays there when its
/// content grows, like a console.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_default_scroll_anchor(
    element: *mut VekaElement,
    x: f32,
    y: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.default_scroll_anchor(veka_ui::UnitPoint::new(x, y))))
    })
}

/// What a scroll view shows of its content.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct VekaScrollGeometry {
    /// How far the content has moved (positive: up or to the left).
    pub offset_x: f32,
    pub offset_y: f32,
    pub content_width: f32,
    pub content_height: f32,
    /// The size of the view.
    pub width: f32,
    pub height: f32,
    /// The bottom of the content is in view.
    pub at_bottom: bool,
}

/// Receives the geometry of a scroll view (valid during the call).
pub type VekaScrollGeometryFn = Option<
    unsafe extern "C" fn(cx: *mut VekaContext, geometry: *const VekaScrollGeometry, user: *mut c_void),
>;

/// `callback` is called when the offset of a scroll view or a list (`element`), the size of its content or
/// its own size change. `user` must stay valid as long as the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_scroll_geometry(
    element: *mut VekaElement,
    callback: VekaScrollGeometryFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_on_scroll_geometry: function NULL")?;
        let user = user as usize;
        Ok(boxed(e.on_scroll_geometry_change(move |g| {
            let c = VekaScrollGeometry {
                offset_x: g.content_offset.x,
                offset_y: g.content_offset.y,
                content_width: g.content_size.width,
                content_height: g.content_size.height,
                width: g.container_size.width,
                height: g.container_size.height,
                at_bottom: g.is_at_bottom(),
            };
            // SAFETY: function and `user` given by the C code.
            unsafe { callback(context(), &c, user as *mut c_void) };
        })))
    })
}
