//! Fonts of the app (a file or bytes), a font merged into all others, the size of text, and vibrance.

use std::ffi::{CString, c_char};
use std::rc::Rc;

use veka_ui::schema::{Params, Value};

use crate::elements::modify;
use crate::{VekaElement, guard, string};

thread_local! {
    static FAMILY: std::cell::RefCell<CString> = std::cell::RefCell::default();
}

fn first_family(families: Vec<String>) -> *const c_char {
    let name = families.into_iter().next().unwrap_or_default().replace('\0', " ");
    FAMILY.with(|f| {
        *f.borrow_mut() = CString::new(name).unwrap_or_default();
        f.borrow().as_ptr()
    })
}

/// Registers the font file at `path` (TTF, OTF or a collection). Returns its first family, for
/// `veka_font_custom`, or `""` when the file can't be read or isn't a font. Valid until the next call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font_register_file(path: *const c_char) -> *const c_char {
    guard(c"".as_ptr(), || {
        // SAFETY: API contract.
        let path = unsafe { string(path, "veka_font_register_file") }?;
        Ok(first_family(
            veka_ui::register_font_file(path).unwrap_or_default(),
        ))
    })
}

/// Registers a font from `len` bytes of `data` (copied). Returns its first family, or `""`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font_register(data: *const u8, len: usize) -> *const c_char {
    guard(c"".as_ptr(), || {
        if data.is_null() || len == 0 {
            return Err("veka_font_register: data NULL".into());
        }
        // SAFETY: `len` bytes (API contract).
        let bytes = unsafe { std::slice::from_raw_parts(data, len) }.to_vec();
        Ok(first_family(veka_ui::register_font(bytes)))
    })
}

/// Merges `family` into every font: its glyphs (emoji, symbols, another script) fill their gaps.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font_merge(family: *const c_char) {
    guard((), || {
        // SAFETY: API contract.
        veka_ui::merge_font(unsafe { string(family, "veka_font_merge") }?);
        Ok(())
    })
}

/// The text of the content in `family` (registered with `veka_font_register*`) at `size` points; it grows
/// with the size of text like the styles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font_custom(
    element: *mut VekaElement,
    family: *const c_char,
    size: f32,
) -> *mut VekaElement {
    // SAFETY: API contract.
    let family: &str = unsafe { string(family, "veka_font_custom") }.unwrap_or_default();
    let params = Params::new()
        .with("custom", Value::String(Rc::from(family)))
        .with("size", Value::Float(size as f64));
    // SAFETY: API contract.
    unsafe { modify(element, "font", params) }
}

/// The size of text a person chose (SwiftUI's `DynamicTypeSize`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaDynamicTypeSize {
    XSmall,
    Small,
    Medium,
    Large,
    XLarge,
    XxLarge,
    XxxLarge,
    Accessibility1,
    Accessibility2,
    Accessibility3,
    Accessibility4,
    Accessibility5,
}

/// The size of text of the content: its text styles and custom fonts follow it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_dynamic_type_size(
    element: *mut VekaElement,
    size: VekaDynamicTypeSize,
) -> *mut VekaElement {
    let name = veka_ui::DynamicTypeSize::ALL[size as usize].name();
    let params = Params::new().with("size", Value::Enum(Rc::from(name)));
    // SAFETY: API contract.
    unsafe { modify(element, "dynamicTypeSize", params) }
}

/// How much color and life the content shows (Veka Guidelines « Color and life »).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVibrance {
    /// Dense tools: no ambient background, softer matter.
    Calm,
    /// The default: a light ambient background, color for the main action and the selection.
    Balanced,
    /// Welcome screens, games: a stronger ambient background, controls colored at rest.
    Vivid,
}

/// The vibrance of the content.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vibrance(
    element: *mut VekaElement,
    vibrance: VekaVibrance,
) -> *mut VekaElement {
    let name = veka_ui::Vibrance::NAMES[vibrance as usize];
    let params = Params::new().with("level", Value::Enum(Rc::from(name)));
    // SAFETY: API contract.
    unsafe { modify(element, "vibrance", params) }
}

/// A slow, soft background of the app's spectrum behind the content (nothing when calm).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_ambient_background(element: *mut VekaElement) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe { modify(element, "ambientBackground", Params::new()) }
}

/// A task runs in the content while `working` is true: its Abstract Waves surfaces flow and take their color.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_working(element: *mut VekaElement, working: bool) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe {
        modify(
            element,
            "working",
            Params::new().with("isWorking", Value::Bool(working)),
        )
    }
}

/// The Abstract Waves surfaces of the content bloom once each time `value` changes (pass a counter of
/// finished actions, for example).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_celebrate(element: *mut VekaElement, value: i64) -> *mut VekaElement {
    // SAFETY: API contract.
    unsafe {
        modify(
            element,
            "celebrate",
            Params::new().with("value", Value::Int(value)),
        )
    }
}
