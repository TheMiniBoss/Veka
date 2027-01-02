//! Lazy stacks and lists (step 11): `veka_lazy_vstack`, `veka_lazy_hstack`, `veka_for_each`, `veka_list` and
//! `veka_section`, plus aligned stacks.

use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_ui::schema::{Params, Value};
use veka_ui::views::ForEach;

use crate::{VekaContext, VekaElement, boxed, build_boxed, context, guard, string, take, take_all};

fn num(v: f32) -> Value {
    Value::Float(v as f64)
}

/// Builds the row `index` of a `veka_for_each`. Returns an element (consumed by Veka).
pub type VekaRowFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, index: usize, user: *mut c_void) -> *mut VekaElement>;

/// `count` rows built on demand by `row(cx, i, user)`, to put in `veka_lazy_vstack` or `veka_lazy_hstack`:
/// only the rows near the visible area are built, when they are about to show. `user` must stay valid as long
/// as the view exists.
#[unsafe(no_mangle)]
pub extern "C" fn veka_for_each(count: usize, row: VekaRowFn, user: *mut c_void) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let row = row.ok_or("veka_for_each: NULL function")?;
        let user = user as usize;
        let rows = ForEach::from_fn(count, move |i| {
            // SAFETY: function and `user` come from C, valid as long as the view exists.
            let e = unsafe { row(context(), i, user as *mut c_void) };
            // SAFETY: element returned by C (contract of the API).
            unsafe { take(e) }.unwrap_or_else(|_| {
                crate::set_error("veka_for_each: the row is NULL");
                veka_ui::views::Text("")
            })
        });
        Ok(boxed(rows.into_element()))
    })
}

unsafe fn lazy(name: &str, spacing: f32, items: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let params = Params::new().with("spacing", num(spacing));
        build_boxed(name, params, children)
    })
}

/// Lazy vertical stack: in a `veka_scroll_view`, only the rows near the visible area are built. The `count`
/// elements (views or `veka_for_each`) are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_lazy_vstack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { lazy("LazyVStack", spacing, items, count) }
}

/// Lazy horizontal stack. The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_lazy_hstack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { lazy("LazyHStack", spacing, items, count) }
}

/// The alignment of the children of a stack on the cross axis (for a horizontal stack: `Leading` is the top
/// and `Trailing` the bottom).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAlignment {
    Leading,
    Center,
    Trailing,
}

impl VekaAlignment {
    fn name(self) -> &'static str {
        match self {
            VekaAlignment::Leading => "leading",
            VekaAlignment::Center => "center",
            VekaAlignment::Trailing => "trailing",
        }
    }
}

unsafe fn aligned(
    name: &str,
    spacing: f32,
    alignment: VekaAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let params = Params::new()
            .with("spacing", num(spacing))
            .with("alignment", Value::Enum(Rc::from(alignment.name())));
        build_boxed(name, params, children)
    })
}

/// Vertical stack whose children are aligned to the left, the center or the right. The `count` elements are
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vstack_aligned(
    spacing: f32,
    alignment: VekaAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { aligned("VStack", spacing, alignment, items, count) }
}

/// Horizontal stack whose children are aligned to the top, the center or the bottom. The `count` elements are
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hstack_aligned(
    spacing: f32,
    alignment: VekaAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { aligned("HStack", spacing, alignment, items, count) }
}

/// A list that scrolls and only builds the visible rows, with thin lines between the rows. `selection` is an
/// integer state (or NULL: no selection) equal to the identity of the chosen row (its `veka_id`, otherwise
/// its place), or -1 when nothing is chosen. The `count` elements (`veka_for_each`, `veka_section` or views)
/// are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_list(
    selection: *mut crate::VekaState,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let mut params = Params::new();
        if !selection.is_null() {
            params = params.with(
                "selection",
                Value::Binding(crate::keyboard::int_binding(selection)?),
            );
        }
        build_boxed("List", params, children)
    })
}

/// A section of `veka_list`: a title above the rows and a text below (NULL: none). The `count` elements are
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_section(
    header: *const c_char,
    footer: *const c_char,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let mut params = Params::new();
        if !header.is_null() {
            // SAFETY: contract of the API.
            let h = unsafe { string(header, "veka_section") }?;
            params = params.with("header", Value::String(Rc::from(h)));
        }
        if !footer.is_null() {
            // SAFETY: contract of the API.
            let f = unsafe { string(footer, "veka_section") }?;
            params = params.with("footer", Value::String(Rc::from(f)));
        }
        build_boxed("Section", params, children)
    })
}

/// The look of lists.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaListStyle {
    /// Rows from edge to edge (by default).
    Plain,
    /// Each section in a group with rounded corners.
    Inset,
    /// The rows of a sidebar: no lines between them, the chosen one a capsule.
    Sidebar,
}

/// The style of the lists of the subtree.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_list_style(
    element: *mut VekaElement,
    style: VekaListStyle,
) -> *mut VekaElement {
    let v = match style {
        VekaListStyle::Plain => "plain",
        VekaListStyle::Inset => "inset",
        VekaListStyle::Sidebar => "sidebar",
    };
    let params = Params::new().with("style", Value::Enum(Rc::from(v)));
    // SAFETY: contract of the API.
    unsafe { crate::elements::modify(element, "listStyle", params) }
}

/// Receives the identities of the rows to delete (`count` integers, valid during the call).
pub type VekaDeleteFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, ids: *const i64, count: usize, user: *mut c_void)>;

/// Delete (or ⌫) in a list of the subtree calls `callback` with the identities of the chosen rows, in order.
/// Rows identified by a text (in `.vk`) are not passed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_delete(
    element: *mut VekaElement,
    callback: VekaDeleteFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_on_delete: NULL function")?;
        let user = user as usize;
        Ok(boxed(e.on_delete(move |keys| {
            let ids = integers(&keys);
            // SAFETY: function and `user` come from C, valid as long as the view exists.
            unsafe { callback(context(), ids.as_ptr(), ids.len(), user as *mut c_void) };
        })))
    })
}

/// Receives the identities of the rows to open (`count` integers, valid during the call).
pub type VekaRowsFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, ids: *const i64, count: usize, user: *mut c_void)>;

/// A double click on a row of a list or table of the subtree, or Enter, calls `callback` with the identities of the
/// chosen rows, in order. Rows identified by a text (in `.vk`) are not passed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_primary_action(
    element: *mut VekaElement,
    callback: VekaRowsFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let callback = callback.ok_or("veka_on_primary_action: NULL function")?;
        let user = user as usize;
        Ok(boxed(e.on_primary_action(move |keys| {
            let ids = integers(&keys);
            // SAFETY: function and `user` come from C, valid as long as the view exists.
            unsafe { callback(context(), ids.as_ptr(), ids.len(), user as *mut c_void) };
        })))
    })
}

/// The identities of rows that C can read.
pub(crate) fn integers(keys: &[veka_ui::Key]) -> Vec<i64> {
    keys.iter()
        .filter_map(|k| match k {
            veka_ui::Key::Int(i) => Some(*i),
            veka_ui::Key::Str(_) => None,
        })
        .collect()
}

/// How a column of a `veka_lazy_vgrid` takes its width.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaGridItemKind {
    /// Always `min` wide.
    Fixed,
    /// A share of the width left, between `min` and `max`.
    Flexible,
    /// As many columns as fit, each between `min` and `max`.
    Adaptive,
}

/// A column of a `veka_lazy_vgrid` (`max` ≤ 0: no limit).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaGridItem {
    pub kind: VekaGridItemKind,
    pub min: f32,
    pub max: f32,
}

/// A lazy vertical grid: the `count` elements (views or `veka_for_each`, consumed) fill rows of the
/// `column_count` columns; in a `veka_scroll_view`, only the rows near the visible part are built.
/// `spacing` is between rows, `column_spacing` between columns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_lazy_vgrid(
    columns: *const VekaGridItem,
    column_count: usize,
    spacing: f32,
    column_spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        if columns.is_null() || column_count == 0 {
            return Err("veka_lazy_vgrid: no column".into());
        }
        // SAFETY: `column_count` columns (contract of the API).
        let columns = unsafe { std::slice::from_raw_parts(columns, column_count) };
        let max = |m: f32| if m > 0.0 { m } else { f32::INFINITY };
        let columns = columns
            .iter()
            .map(|c| match c.kind {
                VekaGridItemKind::Fixed => veka_ui::views::GridItem::fixed(c.min),
                VekaGridItemKind::Flexible => veka_ui::views::GridItem::flexible_range(c.min, max(c.max)),
                VekaGridItemKind::Adaptive => veka_ui::views::GridItem::adaptive_range(c.min, max(c.max)),
            })
            .collect();
        let cells = ForEach::chain(children.into_iter().map(ForEach::from_child).collect());
        let grid = veka_ui::views::LazyVGrid(columns, cells)
            .spacing(spacing)
            .column_spacing(column_spacing);
        Ok(boxed(veka_ui::View::into_element(grid)))
    })
}
