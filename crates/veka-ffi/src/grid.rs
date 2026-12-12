//! Grids, text baselines, alignment guides, `GeometryReader`, coordinate spaces and custom layouts.

use std::any::TypeId;
use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_ui::Alignment;
use veka_ui::Element;
use veka_ui::prelude::Proposal;
use veka_ui::views::{
    AnyLayout, CoordinateSpace, GeometryProxy, GeometryReader, Grid, GridRow, GridRowWith, GridWith, Layout,
    LayoutSubviews, LayoutValue, UnsizedAxes, ViewDimensions,
};
use veka_ui::{Point, Rect, Size};

use crate::gestures::with;
use crate::layout::VekaAlignment2d;
use crate::lazy::VekaAlignment;
use veka_ui::schema::{Params, Value};

use crate::{VekaElement, boxed, build_boxed, guard, string, take, take_all};

/// A vertical alignment: the cross axis of a `HStack` or of a grid row, with the text baselines.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVerticalAlignment {
    Top,
    Center,
    Bottom,
    /// The first line of text of each view is on the same line.
    FirstTextBaseline,
    /// The last line of text of each view is on the same line.
    LastTextBaseline,
}

impl From<VekaVerticalAlignment> for Alignment {
    fn from(a: VekaVerticalAlignment) -> Self {
        match a {
            VekaVerticalAlignment::Top => Alignment::Leading,
            VekaVerticalAlignment::Center => Alignment::Center,
            VekaVerticalAlignment::Bottom => Alignment::Trailing,
            VekaVerticalAlignment::FirstTextBaseline => Alignment::FirstTextBaseline,
            VekaVerticalAlignment::LastTextBaseline => Alignment::LastTextBaseline,
        }
    }
}

fn horizontal(a: VekaAlignment) -> Alignment {
    match a {
        VekaAlignment::Leading => Alignment::Leading,
        VekaAlignment::Center => Alignment::Center,
        VekaAlignment::Trailing => Alignment::Trailing,
    }
}

fn alignment_2d(a: VekaAlignment2d) -> veka_ui::views::Alignment2D {
    veka_ui::views::Alignment2D::ALL[a as usize].0
}

/// A size.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaSize {
    pub width: f32,
    pub height: f32,
}

/// A rectangle: its top leading corner and its size.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl From<Rect> for VekaRect {
    fn from(r: Rect) -> Self {
        VekaRect {
            x: r.x(),
            y: r.y(),
            width: r.size.width,
            height: r.size.height,
        }
    }
}

/// The space proposed to a view. A negative value proposes nothing on that axis (the view takes its
/// ideal size); `INFINITY` asks for its largest size.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaProposal {
    pub width: f32,
    pub height: f32,
}

impl From<VekaProposal> for Proposal {
    fn from(p: VekaProposal) -> Self {
        let axis = |v: f32| (v >= 0.0).then_some(v);
        Proposal {
            width: axis(p.width),
            height: axis(p.height),
        }
    }
}

impl From<Proposal> for VekaProposal {
    fn from(p: Proposal) -> Self {
        VekaProposal {
            width: p.width.unwrap_or(-1.0),
            height: p.height.unwrap_or(-1.0),
        }
    }
}

/// The size of a view and its text baselines (from its top; its height when it has no text).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VekaViewDimensions {
    pub width: f32,
    pub height: f32,
    pub first_text_baseline: f32,
    pub last_text_baseline: f32,
}

impl From<ViewDimensions> for VekaViewDimensions {
    fn from(d: ViewDimensions) -> Self {
        VekaViewDimensions {
            width: d.width,
            height: d.height,
            first_text_baseline: d.first_text_baseline,
            last_text_baseline: d.last_text_baseline,
        }
    }
}

// --- Stacks on baselines -------------------------------------------------------------------------

/// A horizontal stack whose children are aligned vertically: top, center, bottom or on their first or
/// last text baseline. A negative `spacing` takes the default one. The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hstack_vertical(
    spacing: f32,
    alignment: VekaVerticalAlignment,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let name = match alignment {
            VekaVerticalAlignment::Top => "top",
            VekaVerticalAlignment::Center => "center",
            VekaVerticalAlignment::Bottom => "bottom",
            VekaVerticalAlignment::FirstTextBaseline => "firstTextBaseline",
            VekaVerticalAlignment::LastTextBaseline => "lastTextBaseline",
        };
        let mut params = Params::new().with("alignment", Value::Enum(Rc::from(name)));
        if spacing >= 0.0 {
            params = params.with("spacing", Value::Float(spacing as f64));
        }
        build_boxed("HStack", params, children)
    })
}

// --- Grids ---------------------------------------------------------------------------------------

/// A grid: each element is a row (`veka_grid_row`) or a view across all the columns (a divider). The
/// columns take the width of their widest cell. A negative spacing takes the default one. The `count`
/// elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid(
    alignment: VekaAlignment2d,
    horizontal_spacing: f32,
    vertical_spacing: f32,
    rows: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let rows = unsafe { take_all(rows, count) }?;
        if alignment == VekaAlignment2d::Center && horizontal_spacing < 0.0 && vertical_spacing < 0.0 {
            return Ok(boxed(Grid(rows)));
        }
        let default = 8.0;
        let h = if horizontal_spacing >= 0.0 {
            horizontal_spacing
        } else {
            default
        };
        let v = if vertical_spacing >= 0.0 {
            vertical_spacing
        } else {
            default
        };
        Ok(boxed(GridWith(alignment_2d(alignment), h, v, rows)))
    })
}

/// A row of a grid: one element per cell, aligned as the grid says. The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid_row(cells: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let cells = unsafe { take_all(cells, count) }?;
        Ok(boxed(GridRow(cells)))
    })
}

/// A row of a grid whose cells are aligned vertically as `alignment` says. The `count` elements are
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid_row_aligned(
    alignment: VekaVerticalAlignment,
    cells: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let cells = unsafe { take_all(cells, count) }?;
        Ok(boxed(GridRowWith(alignment.into(), cells)))
    })
}

/// The cell spans `columns` columns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid_cell_columns(element: *mut VekaElement, columns: u32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.grid_cell_columns(columns.max(1) as usize)) }
}

/// The horizontal alignment of the whole column of the cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid_column_alignment(
    element: *mut VekaElement,
    alignment: VekaAlignment,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.grid_column_alignment(horizontal(alignment))) }
}

/// Where the view goes in its cell, instead of the grid's or the row's alignment.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid_cell_anchor(
    element: *mut VekaElement,
    anchor: VekaAlignment2d,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.grid_cell_anchor(alignment_2d(anchor))) }
}

/// The view does not size its column (`horizontal`) or its row (`vertical`): it takes what the others
/// give (a divider).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_grid_cell_unsized_axes(
    element: *mut VekaElement,
    horizontal: bool,
    vertical: bool,
) -> *mut VekaElement {
    let axes = match (horizontal, vertical) {
        (true, true) => UnsizedAxes::BOTH,
        (true, false) => UnsizedAxes::HORIZONTAL,
        (false, true) => UnsizedAxes::VERTICAL,
        (false, false) => UnsizedAxes::default(),
    };
    // SAFETY: contract of the API.
    unsafe { with(element, |e| e.grid_cell_unsized_axes(axes)) }
}

// --- Alignment guides ----------------------------------------------------------------------------

/// Where an alignment falls in a view, from its dimensions (from its leading edge or its top).
pub type VekaGuideFn = Option<unsafe extern "C" fn(dimensions: VekaViewDimensions, user: *mut c_void) -> f32>;

fn guide(f: VekaGuideFn, user: *mut c_void) -> Result<impl Fn(ViewDimensions) -> f32 + 'static, String> {
    let f = f.ok_or("alignment guide: NULL function")?;
    let user = user as usize;
    // SAFETY: function and `user` given by the C, valid while the view exists.
    Ok(move |d: ViewDimensions| unsafe { f(d.into(), user as *mut c_void) })
}

/// Moves the x point by which the view is aligned in a vertical stack for `alignment`: `f` gives it
/// from the view's dimensions, from its leading edge. `user` must stay valid while the view exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_horizontal_alignment_guide(
    element: *mut VekaElement,
    alignment: VekaAlignment,
    f: VekaGuideFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let g = guide(f, user)?;
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.horizontal_alignment_guide(horizontal(alignment), g)))
    })
}

/// Moves the y point by which the view is aligned in a horizontal stack for `alignment` (a baseline
/// too): `f` gives it from the view's dimensions, from its top. `user` must stay valid while the view
/// exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vertical_alignment_guide(
    element: *mut VekaElement,
    alignment: VekaVerticalAlignment,
    f: VekaGuideFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let g = guide(f, user)?;
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.vertical_alignment_guide(alignment.into(), g)))
    })
}

// --- GeometryReader ------------------------------------------------------------------------------

/// What a geometry reader tells its content (valid during the call of its function).
#[repr(C)]
pub struct VekaGeometryProxy {
    _private: [u8; 0],
}

/// Builds the content of a geometry reader from what it is given.
pub type VekaGeometryReaderFn =
    Option<unsafe extern "C" fn(proxy: *const VekaGeometryProxy, user: *mut c_void) -> *mut VekaElement>;

/// A view that takes the space it is offered and builds its content from it with `build`, during the
/// layout, each time its size or place changes. The content is put at its top leading corner. `user`
/// must stay valid while the view exists.
#[unsafe(no_mangle)]
pub extern "C" fn veka_geometry_reader(build: VekaGeometryReaderFn, user: *mut c_void) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let build = build.ok_or("veka_geometry_reader: NULL function")?;
        let user = user as usize;
        Ok(boxed(GeometryReader(move |proxy| {
            let p = proxy as *const GeometryProxy as *const VekaGeometryProxy;
            // SAFETY: function and `user` given by the C; `p` lives during the call.
            let e = unsafe { build(p, user as *mut c_void) };
            // SAFETY: an element given by Veka (or NULL, which shows nothing).
            unsafe { take(e) }.unwrap_or_else(|_| veka_ui::views::Spacer().frame(0.0, 0.0))
        })))
    })
}

unsafe fn proxy<'a>(p: *const VekaGeometryProxy) -> Option<&'a GeometryProxy> {
    // SAFETY: NULL or the proxy given to a `VekaGeometryReaderFn`, during its call.
    unsafe { (p as *const GeometryProxy).as_ref() }
}

/// The size the reader is given.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_geometry_size(proxy: *const VekaGeometryProxy) -> VekaSize {
    // SAFETY: contract of the API.
    match unsafe { self::proxy(proxy) } {
        Some(p) => VekaSize {
            width: p.size().width,
            height: p.size().height,
        },
        None => VekaSize::default(),
    }
}

/// The reader's frame in the window (`space` NULL), in its own space (`space` ""), or in the nearest
/// view around it marked with `veka_coordinate_space(space)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_geometry_frame(
    proxy: *const VekaGeometryProxy,
    space: *const c_char,
) -> VekaRect {
    guard(VekaRect::default(), || {
        // SAFETY: contract of the API.
        let p = unsafe { self::proxy(proxy) }.ok_or("veka_geometry_frame: NULL proxy")?;
        let space = if space.is_null() {
            CoordinateSpace::Global
        } else {
            // SAFETY: contract of the API.
            match unsafe { string(space, "veka_geometry_frame") }? {
                "" => CoordinateSpace::Local,
                name => CoordinateSpace::named(name),
            }
        };
        Ok(p.frame(space).into())
    })
}

/// Names the space of `element` for the geometry readers inside it (`veka_geometry_frame`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_coordinate_space(
    element: *mut VekaElement,
    name: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let name = unsafe { string(name, "veka_coordinate_space") }?.to_owned();
        let e = unsafe { take(element) }?;
        Ok(boxed(e.coordinate_space(name)))
    })
}

// --- Custom layouts ------------------------------------------------------------------------------

/// The subviews of a custom layout (valid during the call of its functions).
#[repr(C)]
pub struct VekaSubviews {
    _private: [u8; 0],
}

/// The size of a custom layout for `proposal`.
pub type VekaLayoutSizeFn = Option<
    unsafe extern "C" fn(proposal: VekaProposal, subviews: *mut VekaSubviews, user: *mut c_void) -> VekaSize,
>;

/// Places every subview of a custom layout in `bounds` (its frame in the window).
pub type VekaLayoutPlaceFn = Option<
    unsafe extern "C" fn(
        bounds: VekaRect,
        proposal: VekaProposal,
        subviews: *mut VekaSubviews,
        user: *mut c_void,
    ),
>;

/// The kind of a layout chosen at run time.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaLayoutKind {
    HStack,
    VStack,
    ZStack,
}

struct CLayout {
    size: unsafe extern "C" fn(VekaProposal, *mut VekaSubviews, *mut c_void) -> VekaSize,
    place: unsafe extern "C" fn(VekaRect, VekaProposal, *mut VekaSubviews, *mut c_void),
    user: usize,
}

fn subviews_ptr(s: &mut LayoutSubviews<'_, '_>) -> *mut VekaSubviews {
    s as *mut LayoutSubviews<'_, '_> as *mut VekaSubviews
}

impl Layout for CLayout {
    type Cache = ();

    fn size_that_fits(&self, proposal: Proposal, subviews: &mut LayoutSubviews, _: &mut ()) -> Size {
        // SAFETY: function and `user` given by the C; the subviews live during the call.
        let s = unsafe { (self.size)(proposal.into(), subviews_ptr(subviews), self.user as *mut c_void) };
        Size::new(s.width.max(0.0), s.height.max(0.0))
    }

    fn place_subviews(&self, bounds: Rect, proposal: Proposal, subviews: &mut LayoutSubviews, _: &mut ()) {
        // SAFETY: function and `user` given by the C; the subviews live during the call.
        unsafe {
            (self.place)(
                bounds.into(),
                proposal.into(),
                subviews_ptr(subviews),
                self.user as *mut c_void,
            )
        };
    }
}

/// A container that measures and places its subviews with `size` and `place`, as SwiftUI's `Layout`.
/// What they keep between calls (a cache) goes behind `user`, which must stay valid while the view
/// exists. The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_custom_layout(
    size: VekaLayoutSizeFn,
    place: VekaLayoutPlaceFn,
    user: *mut c_void,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let size = size.ok_or("veka_custom_layout: NULL size function")?;
        let place = place.ok_or("veka_custom_layout: NULL place function")?;
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let layout = CLayout {
            size,
            place,
            user: user as usize,
        };
        Ok(boxed(layout.view(children)))
    })
}

/// A stack whose kind is chosen at run time, as SwiftUI's `AnyLayout`: going from one kind to another
/// (in `veka_with_animation`) keeps the subviews and their state and moves them to their new place.
/// `alignment` is on the cross axis (both for a `ZStack`); a negative `spacing` takes the default one.
/// The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_any_layout(
    kind: VekaLayoutKind,
    alignment: VekaAlignment,
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let a = horizontal(alignment);
        let spacing = (spacing >= 0.0).then_some(spacing);
        let layout = match kind {
            VekaLayoutKind::HStack => AnyLayout::hstack(a, spacing),
            VekaLayoutKind::VStack => AnyLayout::vstack(a, spacing),
            VekaLayoutKind::ZStack => AnyLayout::zstack(a),
        };
        Ok(boxed(layout.view(children)))
    })
}

unsafe fn subviews<'a>(s: *mut VekaSubviews) -> Option<&'a mut LayoutSubviews<'a, 'a>> {
    // SAFETY: NULL or the subviews given to a layout function, during its call.
    unsafe { (s as *mut LayoutSubviews<'a, 'a>).as_mut() }
}

/// The number of subviews.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_subviews_count(subviews: *mut VekaSubviews) -> usize {
    // SAFETY: contract of the API.
    unsafe { self::subviews(subviews) }.map_or(0, |s| s.len())
}

/// Measures subview `index` for `proposal`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_subview_size_that_fits(
    subviews: *mut VekaSubviews,
    index: usize,
    proposal: VekaProposal,
) -> VekaSize {
    // SAFETY: contract of the API.
    match unsafe { self::subviews(subviews) } {
        Some(s) if index < s.len() => {
            let size = s.size_that_fits(index, proposal.into());
            VekaSize {
                width: size.width,
                height: size.height,
            }
        }
        _ => VekaSize::default(),
    }
}

/// The size and text baselines of subview `index` for `proposal`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_subview_dimensions(
    subviews: *mut VekaSubviews,
    index: usize,
    proposal: VekaProposal,
) -> VekaViewDimensions {
    // SAFETY: contract of the API.
    match unsafe { self::subviews(subviews) } {
        Some(s) if index < s.len() => s.dimensions(index, proposal.into()).into(),
        _ => VekaViewDimensions::default(),
    }
}

/// Places subview `index`: its `anchor` point goes to (`x`, `y`) in the window, at its size for
/// `proposal`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_subview_place(
    subviews: *mut VekaSubviews,
    index: usize,
    x: f32,
    y: f32,
    anchor: VekaAlignment2d,
    proposal: VekaProposal,
) {
    // SAFETY: contract of the API.
    if let Some(s) = unsafe { self::subviews(subviews) }
        && index < s.len()
    {
        s.place(index, Point::new(x, y), alignment_2d(anchor), proposal.into());
    }
}

/// The layout priority of subview `index` (0 by default).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_subview_priority(subviews: *mut VekaSubviews, index: usize) -> f32 {
    // SAFETY: contract of the API.
    match unsafe { self::subviews(subviews) } {
        Some(s) if index < s.len() => s.priority(index),
        _ => 0.0,
    }
}

/// The key of the values given by `veka_layout_value`.
struct CLayoutValue;

/// The value subview `index` gives for `key` (`veka_layout_value`), or `fallback`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_subview_value(
    subviews: *mut VekaSubviews,
    index: usize,
    key: *const c_char,
    fallback: f32,
) -> f32 {
    guard(fallback, || {
        // SAFETY: contract of the API.
        let key = unsafe { string(key, "veka_subview_value") }?;
        let Some(s) = (unsafe { self::subviews(subviews) }) else {
            return Ok(fallback);
        };
        if index >= s.len() {
            return Ok(fallback);
        }
        let found = s
            .values_of(index, TypeId::of::<CLayoutValue>())
            .into_iter()
            .find_map(|v| {
                v.downcast_ref::<(String, f32)>()
                    .filter(|(k, _)| k == key)
                    .map(|(_, v)| *v)
            });
        Ok(found.unwrap_or(fallback))
    })
}

/// A value the view gives to the custom layout around it, read with `veka_subview_value(key)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_layout_value(
    element: *mut VekaElement,
    key: *const c_char,
    value: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let key = unsafe { string(key, "veka_layout_value") }?.to_owned();
        let e: Element = unsafe { take(element) }?;
        Ok(boxed(e.wrap(LayoutValue {
            key: TypeId::of::<CLayoutValue>(),
            value: Rc::new((key, value)),
        })))
    })
}
