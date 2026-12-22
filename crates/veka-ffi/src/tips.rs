//! Tips (TipKit) in C: a bubble that shows the user a feature, once. What is known of a tip is kept in
//! the app's settings under its id.

use std::ffi::{c_char, c_void};

use veka_ui::views::{Tip, TipFrequency, TipInvalidationReason, TipView, Tips};

use crate::{VekaElement, boxed, guard, string, take};

/// The button of a tip was clicked; `id` is the tip's (UTF-8, valid during the call).
pub type VekaTipActionFn = Option<unsafe extern "C" fn(id: *const c_char, user: *mut c_void)>;

/// A tip: its texts, its button and the rules that decide when it is shown. A field left to 0 or NULL is
/// not used; `id` and `title` are required. The strings are copied.
#[repr(C)]
pub struct VekaTip {
    /// Names the tip in the settings.
    pub id: *const c_char,
    pub title: *const c_char,
    pub message: *const c_char,
    /// A symbol.
    pub image: *const c_char,
    /// A button under the message, with `action`.
    pub action_title: *const c_char,
    pub action: VekaTipActionFn,
    pub user: *mut c_void,
    /// Shown once this event was donated `event_count` times (0 means 1).
    pub event: *const c_char,
    pub event_count: u32,
    /// True: a rule of yours does not pass yet.
    pub hidden: bool,
    /// Invalidated after this many launches (0: no limit).
    pub max_display_count: u32,
    /// Not held back by `veka_tips_frequency`.
    pub ignores_frequency: bool,
}

/// Why a tip is not shown any more.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTipInvalidationReason {
    ActionPerformed = 0,
    Closed = 1,
}

/// How often a new tip may appear.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaTipFrequency {
    Immediate = 0,
    Hourly = 1,
    Daily = 2,
    Weekly = 3,
    Monthly = 4,
}

/// # Safety
/// `tip` is NULL or a `VekaTip` whose strings are valid during the call.
unsafe fn tip_of(tip: *const VekaTip, what: &str) -> Result<Tip, String> {
    // SAFETY: contract of the API.
    let t = unsafe { tip.as_ref() }.ok_or_else(|| format!("{what}: NULL tip"))?;
    // SAFETY: contract of the API.
    let required = |s: *const c_char| unsafe { string(s, what) };
    let optional = |s: *const c_char| (!s.is_null()).then(|| required(s)).transpose();
    let id = required(t.id)?;
    let mut tip = Tip::new(id, required(t.title)?);
    if let Some(m) = optional(t.message)? {
        tip = tip.message(m);
    }
    if let Some(i) = optional(t.image)? {
        tip = tip.image(i);
    }
    if let Some(title) = optional(t.action_title)? {
        tip = tip.action("action", title);
    }
    if let Some(f) = t.action {
        let user = t.user as usize;
        let id = std::ffi::CString::new(id.replace('\0', "")).unwrap_or_default();
        tip = tip.on_action(move |_| {
            // SAFETY: function and `user` given by the C; `id` lives during the call.
            unsafe { f(id.as_ptr(), user as *mut c_void) }
        });
    }
    if let Some(e) = optional(t.event)? {
        tip = tip.after_event(e, t.event_count.max(1));
    }
    tip = tip.rule(!t.hidden);
    if t.max_display_count > 0 {
        tip = tip.max_display_count(t.max_display_count);
    }
    if t.ignores_frequency {
        tip = tip.ignores_display_frequency();
    }
    Ok(tip)
}

/// The tip in the page: nothing while it is not to be shown.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tip_view(tip: *const VekaTip) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        Ok(boxed(TipView(unsafe { tip_of(tip, "veka_tip_view") }?)))
    })
}

/// The tip in a popover on `element` (consumed). A click beside it closes it for good.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_popover_tip(
    element: *mut VekaElement,
    tip: *const VekaTip,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let element = unsafe { take(element) }?;
        // SAFETY: contract of the API.
        Ok(boxed(
            element.popover_tip(unsafe { tip_of(tip, "veka_popover_tip") }?),
        ))
    })
}

/// Counts one more `event`, for the tips that wait for it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tip_donate(event: *const c_char) {
    guard((), || {
        // SAFETY: contract of the API.
        Tips::donate(unsafe { string(event, "veka_tip_donate") }?);
        Ok(())
    })
}

/// The tip `id` is not shown again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tip_invalidate(id: *const c_char, reason: VekaTipInvalidationReason) {
    guard((), || {
        let reason = match reason {
            VekaTipInvalidationReason::ActionPerformed => TipInvalidationReason::ActionPerformed,
            VekaTipInvalidationReason::Closed => TipInvalidationReason::Closed,
        };
        // SAFETY: contract of the API.
        Tips::invalidate(unsafe { string(id, "veka_tip_invalidate") }?, reason);
        Ok(())
    })
}

/// At most one new tip per `frequency`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_tips_frequency(frequency: VekaTipFrequency) {
    Tips::set_frequency(match frequency {
        VekaTipFrequency::Immediate => TipFrequency::Immediate,
        VekaTipFrequency::Hourly => TipFrequency::Hourly,
        VekaTipFrequency::Daily => TipFrequency::Daily,
        VekaTipFrequency::Weekly => TipFrequency::Weekly,
        VekaTipFrequency::Monthly => TipFrequency::Monthly,
    });
}

/// Forgets every tip and event: each tip is new again.
#[unsafe(no_mangle)]
pub extern "C" fn veka_tips_reset() {
    Tips::reset_datastore();
}

/// Shows every tip, whatever its rules and history.
#[unsafe(no_mangle)]
pub extern "C" fn veka_tips_show_all_for_testing() {
    Tips::show_all_tips_for_testing();
}
