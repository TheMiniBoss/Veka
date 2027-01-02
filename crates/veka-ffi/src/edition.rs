//! Step 14, editing: `.disabled`, number fields, end of editing, text selection, numeric colors, sheets
//! that refuse to close.

use std::ffi::{c_char, c_void};

use veka_ui::View;
use veka_ui::schema::{Params, Value};
use veka_ui::views::{self, Bind, NumberFormat};

use crate::state::state;
use crate::{VekaContext, VekaElement, VekaState, boxed, context, guard, take};

/// The views inside `element` take no clicks, keys, focus, drops or shortcuts, and are drawn lighter
/// (`true`). Their tooltips still show.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_disabled(element: *mut VekaElement, disabled: bool) -> *mut VekaElement {
    let params = Params::new().with("disabled", Value::Bool(disabled));
    // SAFETY: contract of the API.
    unsafe { crate::elements::modify(element, "disabled", params) }
}

/// How a number field shows its number.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaNumberStyle {
    /// `12.5`.
    Number,
    /// `50%` for 0.5.
    Percent,
    /// A whole number.
    Integer,
}

/// The format of a number field. Start from `veka_number_format()`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VekaNumberFormat {
    pub style: VekaNumberStyle,
    /// Digits after the decimal point; -1: as many as needed.
    pub precision: i32,
    /// The values allowed, from `min` to `max`.
    pub has_range: bool,
    pub min: f64,
    pub max: f64,
    /// Dragging the field sideways changes the value by this much per point (a click types in it);
    /// 0: not draggable.
    pub drag_step: f64,
}

/// A plain number, no fixed precision, no range.
#[unsafe(no_mangle)]
pub extern "C" fn veka_number_format() -> VekaNumberFormat {
    VekaNumberFormat {
        style: VekaNumberStyle::Number,
        precision: -1,
        has_range: false,
        min: 0.0,
        max: 0.0,
        drag_step: 0.0,
    }
}

fn number_format(f: &VekaNumberFormat) -> NumberFormat {
    let mut n = match f.style {
        VekaNumberStyle::Number => NumberFormat::number(),
        VekaNumberStyle::Percent => NumberFormat::percent(),
        VekaNumberStyle::Integer => NumberFormat::integer(),
    };
    if f.precision >= 0 {
        n = n.precision(f.precision.min(12) as u8);
    }
    if f.has_range {
        n = n.range(f.min..=f.max);
    }
    if f.drag_step > 0.0 {
        n = n.draggable(f.drag_step);
    }
    n
}

/// A field that edits a number state (`veka_state_new_number`), like SwiftUI's
/// `TextField(value:format:)`: the value is written at the end of editing (Enter, another click, Tab);
/// text that is not a number, or Escape, gives the last value back. `format` NULL: a plain number.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_number_field(
    placeholder: *const c_char,
    value: *mut VekaState,
    format: *const VekaNumberFormat,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let placeholder = unsafe { optional_string(placeholder) };
        let s = state::<f64>(value)?;
        // SAFETY: NULL or a valid format (contract of the API).
        let f = unsafe { format.as_ref() }
            .copied()
            .unwrap_or_else(|| veka_number_format());
        Ok(boxed(views::TextFieldValue(placeholder, s, number_format(&f))))
    })
}

/// As `veka_number_field`, for a whole-number state (`veka_state_new_int`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_int_field(
    placeholder: *const c_char,
    value: *mut VekaState,
    format: *const VekaNumberFormat,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let placeholder = unsafe { optional_string(placeholder) };
        let s = state::<i64>(value)?;
        // SAFETY: NULL or a valid format (contract of the API).
        let mut f = unsafe { format.as_ref() }
            .copied()
            .unwrap_or_else(|| veka_number_format());
        if f.style == VekaNumberStyle::Number {
            f.style = VekaNumberStyle::Integer;
        }
        Ok(boxed(views::TextFieldValue(placeholder, s, number_format(&f))))
    })
}

unsafe fn optional_string(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: a C string (contract of the API).
    unsafe { std::ffi::CStr::from_ptr(p) }
        .to_string_lossy()
        .into_owned()
}

/// `editing` is `true` when a text field begins editing (takes the focus), `false` when it ends.
pub type VekaEditingFn = Option<unsafe extern "C" fn(cx: *mut VekaContext, editing: bool, user: *mut c_void)>;

/// Calls `changed` when a text field of `element` begins or ends editing (one undo step per edit).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_editing_changed(
    element: *mut VekaElement,
    changed: VekaEditingFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let user = user as usize;
    let attach = move |e: veka_ui::Element| match changed {
        Some(f) => e.on_editing_changed(move |editing| {
            // SAFETY: function and `user` given by the C (contract of the API).
            unsafe { f(context(), editing, user as *mut c_void) }
        }),
        None => e,
    };
    // SAFETY: contract of the API.
    unsafe { crate::gestures::with(element, attach) }
}

/// The selection of the text fields of `element`, both ways, in two whole-number states: its start and
/// end in bytes of the text (equal: the cursor; -1 while nothing is known). Set both to select by code.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_selection(
    element: *mut VekaElement,
    start: *mut VekaState,
    end: *mut VekaState,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let (a, b) = (state::<i64>(start)?, state::<i64>(end)?);
        // SAFETY: contract of the API.
        let e = unsafe { take(element) }?;
        let bind = Bind::new(
            move || {
                let (s, e) = (a.get(), b.get());
                (s >= 0 && e >= s).then_some(s as usize..e as usize)
            },
            move |r: Option<std::ops::Range<usize>>| {
                let (s, e) = r.map_or((-1, -1), |r| (r.start as i64, r.end as i64));
                if a.get() != s {
                    a.set(s);
                }
                if b.get() != e {
                    b.set(e);
                }
            },
        );
        Ok(boxed(e.text_selection(bind)))
    })
}

/// The numbers typed in a color picker.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaChannelRange {
    /// 0 to 255 (hue in degrees, saturation and brightness in percent).
    Byte,
    /// 0 to 1.
    Unit,
}

/// As `veka_color_picker`, with the numbers of its fields in `range`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_color_picker_range(
    title: *const c_char,
    selection: *mut VekaState,
    with_opacity: bool,
    range: VekaChannelRange,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let title = unsafe { optional_string(title) };
        let s = state::<veka_foundation::Color>(selection)?;
        let range = match range {
            VekaChannelRange::Byte => views::ChannelRange::Byte,
            VekaChannelRange::Unit => views::ChannelRange::Unit,
        };
        Ok(boxed(
            views::ColorPicker(title, Bind::from(s))
                .supports_opacity(with_opacity)
                .channel_range(range)
                .into_element(),
        ))
    })
}

/// As `veka_color_picker_range`, with the channels' number fields in the row beside the swatch (for an
/// inspector); a click on the swatch opens the panel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_color_picker_inline(
    title: *const c_char,
    selection: *mut VekaState,
    with_opacity: bool,
    range: VekaChannelRange,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let title = unsafe { optional_string(title) };
        let s = state::<veka_foundation::Color>(selection)?;
        let range = match range {
            VekaChannelRange::Byte => views::ChannelRange::Byte,
            VekaChannelRange::Unit => views::ChannelRange::Unit,
        };
        Ok(boxed(
            views::ColorPicker(title, Bind::from(s))
                .supports_opacity(with_opacity)
                .channel_range(range)
                .inline_components(true)
                .into_element(),
        ))
    })
}

/// Put on the content of a sheet or popover: Escape and a click beside it no longer close it (`true`),
/// only its state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_interactive_dismiss_disabled(
    element: *mut VekaElement,
    disabled: bool,
) -> *mut VekaElement {
    let params = Params::new().with("disabled", Value::Bool(disabled));
    // SAFETY: contract of the API.
    unsafe { crate::elements::modify(element, "interactiveDismissDisabled", params) }
}
