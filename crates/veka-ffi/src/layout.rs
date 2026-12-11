//! The small layout modifiers: a view in front of or behind another, a mask, the ideal size, the layout
//! priority, a position, the drawing order and the alignment in a frame.

use veka_ui::views::Alignment2D;

use crate::{VekaElement, boxed, guard, take};

/// An alignment on both axes, as SwiftUI's `Alignment`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAlignment2d {
    TopLeading,
    Top,
    TopTrailing,
    Leading,
    Center,
    Trailing,
    BottomLeading,
    Bottom,
    BottomTrailing,
}

fn alignment(a: VekaAlignment2d) -> Alignment2D {
    Alignment2D::ALL[a as usize].0
}

/// Applies `f` to `element` (consumed).
unsafe fn modify(
    element: *mut VekaElement,
    f: impl FnOnce(veka_ui::Element) -> veka_ui::Element,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(f(e)))
    })
}

/// Applies `f` to `element` and `view` (both consumed).
unsafe fn modify_with(
    element: *mut VekaElement,
    view: *mut VekaElement,
    f: impl FnOnce(veka_ui::Element, veka_ui::Element) -> veka_ui::Element,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: API contract.
        let v = unsafe { take(view) }?;
        let e = unsafe { take(element) }?;
        Ok(boxed(f(e, v)))
    })
}

/// `view` in front of `element`, at its size and aligned in it (a badge: `VEKA_ALIGNMENT2D_TOP_TRAILING`).
/// Both are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_overlay(
    element: *mut VekaElement,
    view: *mut VekaElement,
    alignment_: VekaAlignment2d,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify_with(element, view, |e, v| e.overlay_aligned(alignment(alignment_), v)) }
}

/// `view` behind `element`, at its size and aligned in it (`veka_background` fills a color). Both are
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_background_view(
    element: *mut VekaElement,
    view: *mut VekaElement,
    alignment_: VekaAlignment2d,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe {
        modify_with(element, view, |e, v| {
            e.background_view_aligned(alignment(alignment_), v)
        })
    }
}

/// `element` shows only where `mask` is opaque; `mask` is proposed the size of `element`. Both are
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_mask(
    element: *mut VekaElement,
    mask: *mut VekaElement,
    alignment_: VekaAlignment2d,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify_with(element, mask, |e, m| e.mask_aligned(alignment(alignment_), m)) }
}

/// `element` takes its ideal size on the chosen axes, whatever is proposed (a text that does not wrap).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_fixed_size(
    element: *mut VekaElement,
    horizontal: bool,
    vertical: bool,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify(element, |e| e.fixed_size_axes(horizontal, vertical)) }
}

/// In a stack, the views of higher priority get their space first (0 by default).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_layout_priority(element: *mut VekaElement, priority: f32) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify(element, |e| e.layout_priority(priority)) }
}

/// Puts the center of `element` at (`x`, `y`) of the space proposed, which it all takes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_position(element: *mut VekaElement, x: f32, y: f32) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify(element, |e| e.position(x, y)) }
}

/// Among its siblings, a view of higher index is drawn above and takes the pointer first (0 by default).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_z_index(element: *mut VekaElement, index: f32) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify(element, |e| e.z_index(index)) }
}

/// How the content is aligned in the last `veka_frame` of `element` (centered by default).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_frame_alignment(
    element: *mut VekaElement,
    alignment_: VekaAlignment2d,
) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify(element, |e| e.frame_alignment(alignment(alignment_))) }
}
