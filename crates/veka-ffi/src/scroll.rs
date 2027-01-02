//! Scrolling (step 10): `ScrollView`, its settings and `scroll_to`.

use std::ffi::c_char;
use std::rc::Rc;

use veka_ui::schema::{Params, Value};

use crate::colora::VekaUnitPoint;
use crate::{VekaElement, guard, string};

/// Scrolls vertically.
pub const VEKA_SCROLL_VERTICAL: u32 = 1;
/// Scrolls horizontally.
pub const VEKA_SCROLL_HORIZONTAL: u32 = 2;

/// The scroll bars.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaScrollIndicators {
    /// While scrolling and on hover.
    Automatic,
    /// Always, when the content is larger.
    Visible,
    Hidden,
}

/// The elastic edges.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaScrollBounce {
    /// Always (by default).
    Always,
    /// Only when the content is larger.
    BasedOnSize,
    /// Never: scrolling stops dead at the edges.
    Never,
}

/// A view that scrolls: `axes` is `VEKA_SCROLL_VERTICAL`, `VEKA_SCROLL_HORIZONTAL` or both. `content` is
/// consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_view(axes: u32, content: *mut VekaElement) -> *mut VekaElement {
    let mut names = Vec::new();
    if axes & VEKA_SCROLL_HORIZONTAL != 0 {
        names.push("horizontal");
    }
    if axes & VEKA_SCROLL_VERTICAL != 0 || names.is_empty() {
        names.push("vertical");
    }
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { crate::take(content) }?;
        let params = Params::new().with("axes", Value::String(Rc::from(names.join(" "))));
        crate::build_boxed("ScrollView", params, vec![child])
    })
}

/// The bars of the views that scroll in the subtree.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_indicators(
    element: *mut VekaElement,
    visibility: VekaScrollIndicators,
) -> *mut VekaElement {
    let v = match visibility {
        VekaScrollIndicators::Automatic => "automatic",
        VekaScrollIndicators::Visible => "visible",
        VekaScrollIndicators::Hidden => "hidden",
    };
    let params = Params::new().with("visibility", Value::Enum(Rc::from(v)));
    // SAFETY: contract of the API.
    unsafe { crate::elements::modify(element, "scrollIndicators", params) }
}

/// The views that scroll in the subtree no longer move (`true`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_disabled(element: *mut VekaElement, disabled: bool) -> *mut VekaElement {
    let params = Params::new().with("disabled", Value::Bool(disabled));
    // SAFETY: contract of the API.
    unsafe { crate::elements::modify(element, "scrollDisabled", params) }
}

/// The elastic edges of the views that scroll in the subtree.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_bounce(
    element: *mut VekaElement,
    bounce: VekaScrollBounce,
) -> *mut VekaElement {
    let v = match bounce {
        VekaScrollBounce::Always => "always",
        VekaScrollBounce::BasedOnSize => "basedOnSize",
        VekaScrollBounce::Never => "never",
    };
    let params = Params::new().with("behavior", Value::Enum(Rc::from(v)));
    // SAFETY: contract of the API.
    unsafe { crate::elements::modify(element, "scrollBounceBehavior", params) }
}

/// Scrolls to the view that has `veka_id(…, id)`, its point `anchor` aligned with the same point of the view
/// that scrolls. Animated in `veka_with_animation`. To call in an action.
#[unsafe(no_mangle)]
pub extern "C" fn veka_scroll_to(id: i64, anchor: VekaUnitPoint) {
    veka_ui::views::ScrollViewProxy.scroll_to(id, Some(anchor.into()));
}

/// As `veka_scroll_to`, with a text identifier (`.id("top")` in `.vk`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_scroll_to_named(id: *const c_char, anchor: VekaUnitPoint) {
    guard((), || {
        // SAFETY: contract of the API.
        let id = unsafe { string(id, "veka_scroll_to_named") }?;
        veka_ui::views::ScrollViewProxy.scroll_to(id, Some(anchor.into()));
        Ok(())
    })
}
