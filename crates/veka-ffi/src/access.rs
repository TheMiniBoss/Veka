//! Accessibility: what screen readers (VoiceOver, Narrator) say of a view and what they can do with it, with
//! the names of SwiftUI. Every view already says what it is; these functions change or complete it. In host
//! mode, `veka_host_set_native_window` plugs screen readers into the host's window.

use std::ffi::{CString, c_char, c_void};

use veka_ui::views::{
    AccessibilityAdjustmentDirection, AccessibilityChildBehavior, AccessibilityHeadingLevel,
    AccessibilityTraits,
};

use crate::host::{VekaHost, host_ref};
use crate::value::VekaActionFn;
use crate::{VekaContext, VekaElement, boxed, context, guard, string, take};

/// A trait of `veka_accessibility_add_traits` (combine them with `|`).
pub const VEKA_TRAIT_BUTTON: u32 = 1;
pub const VEKA_TRAIT_HEADER: u32 = 1 << 1;
pub const VEKA_TRAIT_SELECTED: u32 = 1 << 2;
pub const VEKA_TRAIT_LINK: u32 = 1 << 3;
pub const VEKA_TRAIT_IMAGE: u32 = 1 << 4;
pub const VEKA_TRAIT_STATIC_TEXT: u32 = 1 << 5;
pub const VEKA_TRAIT_TOGGLE: u32 = 1 << 6;
pub const VEKA_TRAIT_MODAL: u32 = 1 << 7;
pub const VEKA_TRAIT_SEARCH_FIELD: u32 = 1 << 8;
pub const VEKA_TRAIT_UPDATES_FREQUENTLY: u32 = 1 << 9;

/// What becomes of the views inside one made an element (`veka_accessibility_element`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAccessibilityChildren {
    /// They are not read: the element says only its own label.
    Ignore,
    /// Their texts make the element's label.
    Combine,
    /// They stay elements of their own, inside this one.
    Contain,
}

/// A swipe up (`increment` true) or down on an adjustable element.
pub type VekaAdjustFn =
    Option<unsafe extern "C" fn(cx: *mut VekaContext, increment: bool, user: *mut c_void)>;

/// Takes `element`, gives it back changed by `f`.
unsafe fn change(
    element: *mut VekaElement,
    f: impl FnOnce(veka_ui::Element) -> Result<veka_ui::Element, String>,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API (an element given by Veka, not consumed).
        let e = unsafe { take(element) }?;
        Ok(boxed(f(e)?))
    })
}

/// What a screen reader says for the view instead of its content: name an icon-only button by its action.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_label(
    element: *mut VekaElement,
    label: *const c_char,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            Ok(e.accessibility_label(string(label, "veka_accessibility_label")?))
        })
    }
}

/// What using the view does, said after its label ("Moves the file to the Trash").
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_hint(
    element: *mut VekaElement,
    hint: *const c_char,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            Ok(e.accessibility_hint(string(hint, "veka_accessibility_hint")?))
        })
    }
}

/// The value said after the label ("50 %"), when the view's own does not say it well.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_value(
    element: *mut VekaElement,
    value: *const c_char,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            Ok(e.accessibility_value(string(value, "veka_accessibility_value")?))
        })
    }
}

/// Adds traits (`VEKA_TRAIT_HEADER | …`) to what the view says it is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_add_traits(
    element: *mut VekaElement,
    traits: u32,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            Ok(e.accessibility_add_traits(AccessibilityTraits(traits)))
        })
    }
}

/// Removes traits from what the view says it is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_remove_traits(
    element: *mut VekaElement,
    traits: u32,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            Ok(e.accessibility_remove_traits(AccessibilityTraits(traits)))
        })
    }
}

/// Hides the view and what it holds from screen readers (a decoration).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_hidden(
    element: *mut VekaElement,
    hidden: bool,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { change(element, |e| Ok(e.accessibility_hidden(hidden))) }
}

/// Makes the view one element for screen readers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_element(
    element: *mut VekaElement,
    children: VekaAccessibilityChildren,
) -> *mut VekaElement {
    let children = match children {
        VekaAccessibilityChildren::Ignore => AccessibilityChildBehavior::Ignore,
        VekaAccessibilityChildren::Combine => AccessibilityChildBehavior::Combine,
        VekaAccessibilityChildren::Contain => AccessibilityChildBehavior::Contain,
    };
    // SAFETY: contract of the API.
    unsafe { change(element, |e| Ok(e.accessibility_element(children))) }
}

/// An action a screen reader offers for the view in its menu ("Delete"). `callback` and `user` stay valid
/// as long as the interface.
// `user` is only given back to the C's own function.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_action(
    element: *mut VekaElement,
    name: *const c_char,
    callback: VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            let name = string(name, "veka_accessibility_action")?;
            let cb = callback.ok_or("veka_accessibility_action: NULL function")?;
            let user = user as usize;
            // SAFETY: function and `user` valid as long as the interface (contract of the API).
            Ok(e.accessibility_action(name, move || cb(context(), user as *mut c_void)))
        })
    }
}

/// What a swipe up or down does on the view: it becomes adjustable, as a slider.
// `user` is only given back to the C's own function.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_adjustable_action(
    element: *mut VekaElement,
    callback: VekaAdjustFn,
    user: *mut c_void,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            let cb = callback.ok_or("veka_accessibility_adjustable_action: NULL function")?;
            let user = user as usize;
            Ok(e.accessibility_adjustable_action(move |d| {
                let up = d == AccessibilityAdjustmentDirection::Increment;
                // SAFETY: function and `user` valid as long as the interface (contract of the API).
                cb(context(), up, user as *mut c_void)
            }))
        })
    }
}

/// The order in which screen readers go through views of the same container: the higher first.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_sort_priority(
    element: *mut VekaElement,
    priority: f64,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { change(element, |e| Ok(e.accessibility_sort_priority(priority))) }
}

/// Makes the view a heading of `level` (1 to 6; 0: unspecified).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_heading(
    element: *mut VekaElement,
    level: u32,
) -> *mut VekaElement {
    use AccessibilityHeadingLevel as H;
    let level = match level {
        1 => H::H1,
        2 => H::H2,
        3 => H::H3,
        4 => H::H4,
        5 => H::H5,
        6 => H::H6,
        _ => H::Unspecified,
    };
    // SAFETY: contract of the API.
    unsafe { change(element, |e| Ok(e.accessibility_heading(level))) }
}

/// A name for tests and automation, never said.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_accessibility_identifier(
    element: *mut VekaElement,
    identifier: *const c_char,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        change(element, |e| {
            Ok(e.accessibility_identifier(string(identifier, "veka_accessibility_identifier")?))
        })
    }
}

// --- Host mode -------------------------------------------------------------------------------

/// Plugs screen readers into the host's window: its `HWND` on Windows (forward `WM_GETOBJECT` to
/// `veka_host_handle_wm_getobject`), its `NSView` on macOS. `x`, `y`: where Veka's area is in that window,
/// in points. Call it once, before the window is first focused if possible. Nothing on other systems.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_set_native_window(
    host: *mut VekaHost,
    native: *mut c_void,
    x: f32,
    y: f32,
) -> i32 {
    guard(-1, || {
        if native.is_null() {
            return Err("veka_host_set_native_window: NULL window".into());
        }
        // SAFETY: contract of the API (a valid window, alive as long as the host).
        unsafe { host_ref(host)?.set_native_window(native, veka_ui::Point::new(x, y)) };
        Ok(0)
    })
}

/// Answers `WM_GETOBJECT` of the host's window (Windows): `true` and `*result` to return from the window
/// procedure, `false` to give the message to `DefWindowProc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_handle_wm_getobject(
    host: *mut VekaHost,
    wparam: usize,
    lparam: isize,
    result: *mut isize,
) -> bool {
    guard(false, || {
        let Some(r) = host_ref(host)?.handle_wm_getobject(wparam, lparam) else {
            return Ok(false);
        };
        // SAFETY: contract of the API (`result` writable or NULL).
        if let Some(out) = unsafe { result.as_mut() } {
            *out = r;
        }
        Ok(true)
    })
}

/// A node of the tree given to screen readers (`veka_host_accessibility_nodes`), for hosts that add it to
/// their own. The texts stay valid until the next call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaAccessNode {
    pub id: u64,
    /// The node it is in (0: the root).
    pub parent: u64,
    /// What it is: "Button", "Label", "Slider"… (AccessKit's roles).
    pub role: *const c_char,
    pub label: *const c_char,
    pub value: *const c_char,
    /// Where it is in Veka's area, in points.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

thread_local! {
    static TEXTS: std::cell::RefCell<Vec<CString>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Writes up to `capacity` nodes of Veka's tree for screen readers in `out` (NULL to count them) and
/// returns how many there are. A view the host shows over its own takes a click of the screen reader with
/// `veka_host_event`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_host_accessibility_nodes(
    host: *mut VekaHost,
    out: *mut VekaAccessNode,
    capacity: usize,
) -> usize {
    guard(0, || {
        let update = host_ref(host)?.surface().accessibility_update();
        let root = update.tree.as_ref().map(|t| t.root);
        let mut parents = std::collections::HashMap::new();
        for (id, n) in &update.nodes {
            for c in n.children() {
                parents.insert(c.0, if Some(*id) == root { 0 } else { id.0 });
            }
        }
        let nodes: Vec<_> = update.nodes.iter().filter(|(id, _)| Some(*id) != root).collect();
        if out.is_null() {
            return Ok(nodes.len());
        }
        let c = |s: &str| CString::new(s.replace('\0', " ")).unwrap_or_default();
        TEXTS.with(|t| {
            let mut texts = t.borrow_mut();
            texts.clear();
            for (i, (id, n)) in nodes.iter().take(capacity).enumerate() {
                let role = c(&format!("{:?}", n.role()));
                let label = c(n.label().unwrap_or(""));
                let value = c(n.value().unwrap_or(""));
                let b = n.bounds().unwrap_or_default();
                let node = VekaAccessNode {
                    id: id.0,
                    parent: parents.get(&id.0).copied().unwrap_or(0),
                    role: role.as_ptr(),
                    label: label.as_ptr(),
                    value: value.as_ptr(),
                    x: b.x0 as f32,
                    y: b.y0 as f32,
                    width: (b.x1 - b.x0) as f32,
                    height: (b.y1 - b.y0) as f32,
                };
                texts.extend([role, label, value]);
                // SAFETY: `capacity` nodes writable (contract of the API).
                unsafe { out.add(i).write(node) };
            }
        });
        Ok(nodes.len())
    })
}

/// The screen reader says `text`: for what changes without the focus moving there ("Saved", "3 results").
/// `urgent`: at once, for an error that stops the task; otherwise after what it is saying.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_announce(text: *const c_char, urgent: bool) {
    guard((), || {
        // SAFETY: contract of the API.
        let text = unsafe { crate::string(text, "veka_announce") }?;
        let priority = if urgent {
            veka_ui::AnnouncementPriority::High
        } else {
            veka_ui::AnnouncementPriority::Default
        };
        veka_ui::announce_with(text, priority);
        Ok(())
    });
}
