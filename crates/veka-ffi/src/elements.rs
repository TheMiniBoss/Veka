//! The elements: primitives, stacks and modifiers. All go through the schema.

use std::ffi::{c_char, c_void};
use std::rc::Rc;

use veka_ui::schema::{Params, Value};

use crate::value::{VekaActionFn, VekaColor, VekaParam, action, params};
use crate::{VekaElement, boxed, build_boxed, guard, string, take, take_all};

fn num(v: f32) -> Value {
    Value::Float(v as f64)
}

fn color(c: VekaColor) -> Value {
    Value::Color(c.into())
}

/// A modifier on `element` (consumed).
pub(crate) unsafe fn modify(element: *mut VekaElement, name: &str, params: Params) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API (element given by Veka, not consumed).
        let child = unsafe { take(element) }?;
        build_boxed(name, params, vec![child])
    })
}

// --- Direct access to the schema -------------------------------------------------------------

/// Builds any component of the schema by its name (`"VStack"`, `"Text"`…). The children are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_element(
    name: *const c_char,
    params_ptr: *const VekaParam,
    params_count: usize,
    children: *const *mut VekaElement,
    children_count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(children, children_count) }?;
        let name = unsafe { string(name, "name") }?;
        let params = unsafe { params(params_ptr, params_count) }?;
        build_boxed(name, params, children)
    })
}

/// Applies any modifier of the schema by its name (`"padding"`, `"fill"`…). `element` is consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_modifier(
    element: *mut VekaElement,
    name: *const c_char,
    params_ptr: *const VekaParam,
    params_count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let child = unsafe { take(element) }?;
        let name = unsafe { string(name, "name") }?;
        let params = unsafe { params(params_ptr, params_count) }?;
        build_boxed(name, params, vec![child])
    })
}

/// Frees an element that was given to nobody.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_element_free(element: *mut VekaElement) {
    if !element.is_null() {
        // SAFETY: contract of the API.
        drop(unsafe { take(element) });
    }
}

// --- Primitives ------------------------------------------------------------------------------

/// Text (UTF-8, copied), translated by the loaded catalogs (`veka_strings_load`) when they have it;
/// `veka_text_verbatim` never is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text(content: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let content = unsafe { string(content, "veka_text") }?;
        Ok(boxed(veka_ui::views::Text(content)))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_rectangle() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("Rectangle", Params::new(), vec![])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_rounded_rect(corner_radius: f32) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed(
            "RoundedRectangle",
            Params::new().with("cornerRadius", num(corner_radius)),
            vec![],
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_capsule() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("Capsule", Params::new(), vec![])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_circle() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("Circle", Params::new(), vec![])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn veka_ellipse() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("Ellipse", Params::new(), vec![])
    })
}

/// Flexible space in a stack.
#[unsafe(no_mangle)]
pub extern "C" fn veka_spacer() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("Spacer", Params::new(), vec![])
    })
}

/// Button: `action` is called at each click with `user`. NULL: the button does nothing (the "Cancel" button
/// of a `veka_alert`, for instance).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_button(
    title: *const c_char,
    callback: VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let title = unsafe { string(title, "veka_button") }?;
        let params = Params::new().with("title", Value::String(Rc::from(title))).with(
            "action",
            Value::Action(match callback {
                Some(_) => action(callback, user)?,
                None => veka_ui::Action::new(|| {}),
            }),
        );
        build_boxed("Button", params, vec![])
    })
}

// --- Piles -----------------------------------------------------------------------------------

unsafe fn stack(
    name: &str,
    spacing: Option<f32>,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let children = unsafe { take_all(items, count) }?;
        let mut params = Params::new();
        if let Some(s) = spacing {
            params = params.with("spacing", num(s));
        }
        build_boxed(name, params, children)
    })
}

/// Vertical stack. The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_vstack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { stack("VStack", Some(spacing), items, count) }
}

/// Horizontal stack. The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_hstack(
    spacing: f32,
    items: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { stack("HStack", Some(spacing), items, count) }
}

/// Stack in depth (the first element is at the back). The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_zstack(items: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { stack("ZStack", None, items, count) }
}

// --- Modifiers -------------------------------------------------------------------------------

/// Same margin on the four sides.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_padding(element: *mut VekaElement, all: f32) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "padding", Params::new().with("all", num(all))) }
}

/// Imposed size. A negative value leaves this dimension free.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_frame(element: *mut VekaElement, width: f32, height: f32) -> *mut VekaElement {
    let mut params = Params::new();
    if width >= 0.0 {
        params = params.with("width", num(width));
    }
    if height >= 0.0 {
        params = params.with("height", num(height));
    }
    // SAFETY: contract of the API.
    unsafe { modify(element, "frame", params) }
}

/// Fills a shape.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_fill(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "fill", Params::new().with("paint", color(c))) }
}

/// Strokes the outline of a shape.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_stroke(
    element: *mut VekaElement,
    c: VekaColor,
    line_width: f32,
) -> *mut VekaElement {
    let params = Params::new()
        .with("paint", color(c))
        .with("lineWidth", num(line_width));
    // SAFETY: contract of the API.
    unsafe { modify(element, "stroke", params) }
}

/// Color of the text and of the unfilled shapes of the content.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_foreground(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe {
        modify(
            element,
            "foregroundStyle",
            Params::new().with("primary", color(c)),
        )
    }
}

/// Accent color (buttons…).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_tint(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "tint", Params::new().with("paint", color(c))) }
}

/// Colored background behind the content.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_background(element: *mut VekaElement, c: VekaColor) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "background", Params::new().with("paint", color(c))) }
}

/// Text style.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaFont {
    LargeTitle,
    Title,
    Title2,
    Title3,
    Headline,
    Body,
    Callout,
    Subheadline,
    Footnote,
    Caption,
    Caption2,
}

impl VekaFont {
    fn name(self) -> &'static str {
        match self {
            VekaFont::LargeTitle => "largeTitle",
            VekaFont::Title => "title",
            VekaFont::Title2 => "title2",
            VekaFont::Title3 => "title3",
            VekaFont::Headline => "headline",
            VekaFont::Body => "body",
            VekaFont::Callout => "callout",
            VekaFont::Subheadline => "subheadline",
            VekaFont::Footnote => "footnote",
            VekaFont::Caption => "caption",
            VekaFont::Caption2 => "caption2",
        }
    }
}

/// Weight of the text.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWeight {
    Thin,
    UltraLight,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

impl VekaWeight {
    fn name(self) -> &'static str {
        match self {
            VekaWeight::Thin => "thin",
            VekaWeight::UltraLight => "ultraLight",
            VekaWeight::Light => "light",
            VekaWeight::Regular => "regular",
            VekaWeight::Medium => "medium",
            VekaWeight::Semibold => "semibold",
            VekaWeight::Bold => "bold",
            VekaWeight::Heavy => "heavy",
            VekaWeight::Black => "black",
        }
    }
}

/// Style of the text of the content.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font(element: *mut VekaElement, font: VekaFont) -> *mut VekaElement {
    let params = Params::new().with("style", Value::Enum(Rc::from(font.name())));
    // SAFETY: contract of the API.
    unsafe { modify(element, "font", params) }
}

/// Weight of the text of the content.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font_weight(element: *mut VekaElement, weight: VekaWeight) -> *mut VekaElement {
    let params = Params::new().with("weight", Value::Enum(Rc::from(weight.name())));
    // SAFETY: contract of the API.
    unsafe { modify(element, "fontWeight", params) }
}

/// Any weight of the content, from 1 to 1000 (400 regular, 700 bold): symbols follow it continuously.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_font_weight_value(element: *mut VekaElement, weight: f32) -> *mut VekaElement {
    let params = Params::new().with("weight", Value::Float(weight as f64));
    // SAFETY: the API's contract.
    unsafe { modify(element, "fontWeight", params) }
}

/// The size of symbols next to their text.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaImageScale {
    Small,
    Medium,
    Large,
}

/// The size of the symbols of `element` (consumed) next to their text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_scale(
    element: *mut VekaElement,
    scale: VekaImageScale,
) -> *mut VekaElement {
    let name = match scale {
        VekaImageScale::Small => "small",
        VekaImageScale::Medium => "medium",
        VekaImageScale::Large => "large",
    };
    let params = Params::new().with("scale", Value::Enum(Rc::from(name)));
    // SAFETY: the API's contract.
    unsafe { modify(element, "imageScale", params) }
}

/// How a variable value shows on symbols.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSymbolVariableValueMode {
    /// Layers light up one after the other.
    Color,
    /// The variable layers (or, without them, the whole outline) draw themselves up to the value.
    Draw,
}

/// How a variable value shows on the symbols of `element` (consumed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_variable_value_mode(
    element: *mut VekaElement,
    mode: VekaSymbolVariableValueMode,
) -> *mut VekaElement {
    let name = match mode {
        VekaSymbolVariableValueMode::Color => "color",
        VekaSymbolVariableValueMode::Draw => "draw",
    };
    let params = Params::new().with("mode", Value::Enum(Rc::from(name)));
    // SAFETY: the API's contract.
    unsafe { modify(element, "symbolVariableValueMode", params) }
}

/// Calls `callback` when the content is tapped (clicked).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_tap(
    element: *mut VekaElement,
    callback: VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let params = match action(callback, user) {
        Ok(a) => Params::new().with("action", Value::Action(a)),
        Err(e) => {
            // SAFETY: the element is consumed even on error.
            unsafe { crate::veka_element_free(element) };
            crate::set_error(e);
            return std::ptr::null_mut();
        }
    };
    // SAFETY: contract of the API.
    unsafe { modify(element, "onTapGesture", params) }
}

// --- Windows drawn by Veka -------------------------------------------------------------------

/// A window button.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaWindowControl {
    Close,
    Minimize,
    Maximize,
    Fullscreen,
}

impl VekaWindowControl {
    fn name(self) -> &'static str {
        match self {
            VekaWindowControl::Close => "close",
            VekaWindowControl::Minimize => "minimize",
            VekaWindowControl::Maximize => "maximize",
            VekaWindowControl::Fullscreen => "fullscreen",
        }
    }
}

/// The view moves the window when it is dragged (double-click: zoom).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_window_drag_area(element: *mut VekaElement) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "windowDragArea", Params::new()) }
}

/// The view becomes the button `control` of the window.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_window_control(
    element: *mut VekaElement,
    control: VekaWindowControl,
) -> *mut VekaElement {
    let params = Params::new().with("control", Value::Enum(Rc::from(control.name())));
    // SAFETY: contract of the API.
    unsafe { modify(element, "windowControl", params) }
}

/// A window button drawn by Veka, in the style of the system.
#[unsafe(no_mangle)]
pub extern "C" fn veka_window_button(control: VekaWindowControl) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed(
            "WindowButton",
            Params::new().with("control", Value::Enum(Rc::from(control.name()))),
            vec![],
        )
    })
}

/// The buttons of the window together, in the style of the system: the traffic lights of macOS (close,
/// minimize, zoom: full screen, maximize with ⌥) or the buttons of Windows. For a custom title bar.
#[unsafe(no_mangle)]
pub extern "C" fn veka_window_controls() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("WindowControls", Params::new(), vec![])
    })
}

/// A ready-made title bar (title and buttons placed as on the system).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_title_bar(title: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let title = unsafe { string(title, "veka_title_bar") }?;
        build_boxed(
            "TitleBar",
            Params::new().with("title", Value::String(Rc::from(title))),
            vec![],
        )
    })
}

// --- Symbols ---------------------------------------------------------------------------------

/// A symbol by its name (UTF-8, copied), as `Image(systemName:)`: `"star.fill"`, `"wifi"`,
/// `"brand.github"`. An unknown name draws nothing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_system(name: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let name = unsafe { string(name, "veka_image_system") }?;
        build_boxed(
            "SystemImage",
            Params::new().with("name", Value::String(Rc::from(name))),
            vec![],
        )
    })
}

/// A custom symbol by its name (UTF-8, copied), as `Image(symbol:)` in `.vk`: one of a `.vkglyph` file
/// added with `veka_symbols_register_file` or `veka_symbols_register_dir`. An unknown name draws nothing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_symbol(name: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let name = unsafe { string(name, "veka_image_symbol") }?;
        build_boxed(
            "SystemImage",
            Params::new().with("name", Value::String(Rc::from(name))),
            vec![],
        )
    })
}

/// Adds the custom symbols of a `.vkglyph` file (path in UTF-8). Returns how many, or -1 if the file
/// cannot be read or is wrong (`veka_last_error` says why).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbols_register_file(path: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: the API's contract.
        let path = unsafe { string(path, "veka_symbols_register_file") }?;
        veka_symbols::register_file(std::path::Path::new(&path)).map(|n| n.len() as i32)
    })
}

/// Adds the custom symbols of every `.vkglyph` file of a folder (path in UTF-8). Returns how many; if a
/// file could not be read, the others are still added and `veka_last_error` names it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbols_register_dir(path: *const c_char) -> i32 {
    guard(-1, || {
        // SAFETY: the API's contract.
        let path = unsafe { string(path, "veka_symbols_register_dir") }?;
        let (names, errors) = veka_symbols::register_dir(std::path::Path::new(&path));
        if !errors.is_empty() {
            crate::set_error(errors.join("\n"));
        }
        Ok(names.len() as i32)
    })
}

/// A white symbol on a rounded tile of a color, as the icons of a settings list or a sidebar.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_tile(system_image: *const c_char, c: VekaColor) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let image = unsafe { string(system_image, "veka_symbol_tile") }?;
        build_boxed(
            "SymbolTile",
            Params::new()
                .with("systemImage", Value::String(Rc::from(image)))
                .with("color", color(c)),
            vec![],
        )
    })
}

/// A symbol and a title side by side (UTF-8, copied), as `Label(_:systemImage:)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_label(title: *const c_char, system_image: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let title = unsafe { string(title, "veka_label") }?;
        let image = unsafe { string(system_image, "veka_label") }?;
        build_boxed(
            "Label",
            Params::new()
                .with("title", Value::String(Rc::from(title)))
                .with("systemImage", Value::String(Rc::from(image))),
            vec![],
        )
    })
}

/// How much of a symbol's variable layers show, from 0 to 1 (`element` from `veka_image_system`,
/// consumed). Another element is given back as it is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_variable_value(element: *mut VekaElement, value: f32) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let e = unsafe { take(element) }?;
        Ok(boxed(e.variable_value(value)))
    })
}

/// How the layers of symbols are colored.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaSymbolRenderingMode {
    Monochrome,
    Hierarchical,
    Palette,
    Multicolor,
}

/// How the layers of the symbols of `element` (consumed) are colored. For `Palette`, give the colors
/// with `veka_foreground_style`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_rendering_mode(
    element: *mut VekaElement,
    mode: VekaSymbolRenderingMode,
) -> *mut VekaElement {
    let name = match mode {
        VekaSymbolRenderingMode::Monochrome => "monochrome",
        VekaSymbolRenderingMode::Hierarchical => "hierarchical",
        VekaSymbolRenderingMode::Palette => "palette",
        VekaSymbolRenderingMode::Multicolor => "multicolor",
    };
    let params = Params::new().with("mode", Value::Enum(Rc::from(name)));
    // SAFETY: the API's contract.
    unsafe { modify(element, "symbolRenderingMode", params) }
}

/// Variants added to the symbols of `element` (consumed), by name: `"fill"`, `"circle.fill"`,
/// `"slash"`, `"none"`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_variant(
    element: *mut VekaElement,
    variant: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let variant = unsafe { string(variant, "veka_symbol_variant") }?;
        let child = unsafe { take(element) }?;
        build_boxed(
            "symbolVariant",
            Params::new().with("variant", Value::Enum(Rc::from(variant))),
            vec![child],
        )
    })
}

/// An effect on the symbols of `element` (consumed), by its name as in SwiftUI (`"bounce"`,
/// `"variableColor.iterative.reversing"`, `"wiggle.clockwise"`, `"rotate.byLayer"`, `"drawOn"`…), while
/// `is_active` is true (a state effect such as `"disappear"` stays applied).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_effect(
    element: *mut VekaElement,
    effect: *const c_char,
    is_active: bool,
) -> *mut VekaElement {
    // SAFETY: the API's contract.
    unsafe { veka_symbol_effect_with(element, effect, is_active, 1.0, 0, 0.0) }
}

/// An effect that plays once each time `value` changes (a counter, a hash of what changed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_effect_value(
    element: *mut VekaElement,
    effect: *const c_char,
    value: u64,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let effect = unsafe { string(effect, "veka_symbol_effect_value") }?;
        let child = unsafe { take(element) }?;
        build_boxed(
            "symbolEffect",
            Params::new()
                .with("effect", Value::Enum(Rc::from(effect)))
                .with("value", Value::Int(value as i64)),
            vec![child],
        )
    })
}

/// An effect while `is_active`, with its options: `speed` (1), `repeat_count` (0: the effect's own, -1:
/// again and again, n: n times) and `delay`, seconds between two plays.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_symbol_effect_with(
    element: *mut VekaElement,
    effect: *const c_char,
    is_active: bool,
    speed: f32,
    repeat_count: i32,
    delay: f32,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let effect = unsafe { string(effect, "veka_symbol_effect_with") }?;
        let child = unsafe { take(element) }?;
        let mut params = Params::new()
            .with("effect", Value::Enum(Rc::from(effect)))
            .with("isActive", Value::Bool(is_active))
            .with("speed", Value::Float(speed as f64));
        match repeat_count {
            n if n < 0 => params = params.with("repeating", Value::Bool(true)),
            0 => {}
            n => params = params.with("repeatCount", Value::Int(n as i64)),
        }
        if delay > 0.0 {
            params = params.with("delay", Value::Float(delay as f64));
        }
        build_boxed("symbolEffect", params, vec![child])
    })
}

/// How a symbol of `element` (consumed) whose name changes replaces the old one: `"replace"`,
/// `"replace.upUp"`, `"replace.offUp"`, `"replace.magic"`, or `"identity"` (at once).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_transition_symbol(
    element: *mut VekaElement,
    transition: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let transition = unsafe { string(transition, "veka_content_transition_symbol") }?;
        let child = unsafe { take(element) }?;
        build_boxed(
            "contentTransition",
            Params::new().with("transition", Value::Enum(Rc::from(transition))),
            vec![child],
        )
    })
}

/// How the content of `element` (consumed) shows a change, as `.contentTransition(_:)`: `"numericText"`,
/// `"numericText.countsDown"`, `"opacity"`, `"interpolate"`, `"identity"`, or a symbol replacement
/// (`"replace.magic"`…). For `.numericText(value:)`, see [`veka_content_transition_numeric_value`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_transition(
    element: *mut VekaElement,
    transition: *const c_char,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let transition = unsafe { string(transition, "veka_content_transition") }?;
        let child = unsafe { take(element) }?;
        build_boxed(
            "contentTransition",
            Params::new().with("transition", Value::Enum(Rc::from(transition))),
            vec![child],
        )
    })
}

/// Digits of `element` (consumed) that roll up when `value` grows and down when it shrinks, as
/// `.contentTransition(.numericText(value:))`: pass the number the text shows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_transition_numeric_value(
    element: *mut VekaElement,
    value: f64,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let child = unsafe { take(element) }?;
        let name = format!("numericText.value:{value}");
        build_boxed(
            "contentTransition",
            Params::new().with("transition", Value::Enum(Rc::from(name.as_str()))),
            vec![child],
        )
    })
}

/// The three styles of palette symbols: primary (also the foreground of the rest), secondary and
/// tertiary. `element` is consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_foreground_style(
    element: *mut VekaElement,
    primary: VekaColor,
    secondary: VekaColor,
    tertiary: VekaColor,
) -> *mut VekaElement {
    let params = Params::new()
        .with("primary", color(primary))
        .with("secondary", color(secondary))
        .with("tertiary", color(tertiary));
    // SAFETY: the API's contract.
    unsafe { modify(element, "foregroundStyle", params) }
}

/// The buttons of a sheet or a form, trailing and in the Veka order: cancel on the left, the primary
/// action on the right (`veka_button_role`). The `count` elements are consumed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_action_row(items: *const *mut VekaElement, count: usize) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let items = unsafe { take_all(items, count) }?;
        Ok(boxed(veka_ui::views::ActionRow(items)))
    })
}

/// An empty state (UTF-8, copied): a large symbol, a title, a description (may be NULL) and the `count`
/// buttons under it, which are consumed. As `ContentUnavailableView` of SwiftUI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_unavailable(
    title: *const c_char,
    system_image: *const c_char,
    description: *const c_char,
    actions: *const *mut VekaElement,
    count: usize,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let title = unsafe { string(title, "veka_content_unavailable") }?;
        let image = unsafe { string(system_image, "veka_content_unavailable") }?;
        let description = if description.is_null() {
            None
        } else {
            Some(unsafe { string(description, "veka_content_unavailable") }?)
        };
        let actions = unsafe { take_all(actions, count) }?;
        let mut v = veka_ui::views::ContentUnavailableView::new(title, image).actions(actions);
        if let Some(d) = description {
            v = v.description(d);
        }
        Ok(boxed(v.into_element()))
    })
}

/// No results for `text` (UTF-8, copied; may be empty), as `ContentUnavailableView.search(text:)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_content_unavailable_search(text: *const c_char) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: the API's contract.
        let text = unsafe { string(text, "veka_content_unavailable_search") }?;
        Ok(boxed(
            veka_ui::views::ContentUnavailableView::search(text).into_element(),
        ))
    })
}
