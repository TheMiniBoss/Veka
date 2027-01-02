//! The keyboard, the focus and the text fields (step 9).
//!
//! Keys have the same names as in `.vk`: `"return"`, `"escape"`, `"tab"`, `"upArrow"`, `"f1"`… or a character
//! (`"r"`). Modifiers are `VEKA_MODIFIER_*` bits; `VEKA_MODIFIER_COMMAND` is ⌘ on the Mac and Ctrl elsewhere.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::rc::Rc;

use veka_ui::State;
use veka_ui::schema::{Binding, Params, Value};

use crate::value::{VekaActionFn, action};
use crate::{VekaContext, VekaElement, VekaState, build_boxed, guard, string};

/// Maj.
pub const VEKA_MODIFIER_SHIFT: u32 = 1;
/// Ctrl, on every platform.
pub const VEKA_MODIFIER_CONTROL: u32 = 2;
/// Alt (⌥ on the Mac).
pub const VEKA_MODIFIER_OPTION: u32 = 4;
/// ⌘ on the Mac, Ctrl elsewhere: a single shortcut for both.
pub const VEKA_MODIFIER_COMMAND: u32 = 16;

fn handle(s: *mut VekaState) -> Result<u64, String> {
    if s.is_null() {
        return Err("NULL state".into());
    }
    Ok(s as usize as u64)
}

thread_local! {
    /// The text returned by `veka_state_get_string`, kept until the next call.
    static LAST_STRING: RefCell<CString> = RefCell::new(CString::default());
}

/// Creates a text state (the first time) or finds the same one again (the next times).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_state_new_string(
    _cx: *mut VekaContext,
    initial: *const c_char,
) -> *mut VekaState {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let initial = unsafe { string(initial, "veka_state_new_string") }?.to_owned();
        Ok(State::new(initial).to_bits() as usize as *mut VekaState)
    })
}

/// The text of the state, in UTF-8. Valid until the next call of `veka_state_get_string`.
#[unsafe(no_mangle)]
pub extern "C" fn veka_state_get_string(_cx: *mut VekaContext, s: *mut VekaState) -> *const c_char {
    guard(std::ptr::null(), || {
        let text = State::<String>::from_bits(handle(s)?).get();
        let text = CString::new(text.replace('\0', " ")).unwrap_or_default();
        Ok(LAST_STRING.with(|l| {
            *l.borrow_mut() = text;
            l.borrow().as_ptr()
        }))
    })
}

/// Changes the text: the view will be rebuilt before the next frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_state_set_string(
    _cx: *mut VekaContext,
    s: *mut VekaState,
    value: *const c_char,
) {
    guard((), || {
        let state = State::<String>::from_bits(handle(s)?);
        // SAFETY: contract of the API.
        let value = unsafe { string(value, "veka_state_set_string") }?;
        state.set(value.to_owned());
        Ok(())
    })
}

/// Binds a text state (`veka_state_new_string`) to the schema.
pub(crate) fn string_binding(s: *mut VekaState) -> Result<Binding, String> {
    let state = State::<String>::from_bits(handle(s)?);
    Ok(Binding {
        get: Rc::new(move || {
            Value::String(Rc::from(if state.is_alive() {
                state.get()
            } else {
                String::new()
            }))
        }),
        set: Rc::new(move |v| {
            if let Value::String(t) = v {
                state.set(t.to_string());
            }
        }),
    })
}

/// Binds an integer state (`veka_state_new_int`) to the schema.
pub(crate) fn int_binding(s: *mut VekaState) -> Result<Binding, String> {
    let state = State::<i64>::from_bits(handle(s)?);
    Ok(Binding {
        get: Rc::new(move || Value::Int(if state.is_alive() { state.get() } else { 0 })),
        set: Rc::new(move |v| {
            if let Value::Int(n) = v {
                state.set(n);
            }
        }),
    })
}

unsafe fn field(name: &str, placeholder: *const c_char, text: *mut VekaState) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let mut params = Params::new().with("text", Value::Binding(string_binding(text)?));
        if !placeholder.is_null() {
            // SAFETY: contract of the API.
            let p = unsafe { string(placeholder, name) }?;
            params = params.with("placeholder", Value::String(Rc::from(p)));
        }
        build_boxed(name, params, vec![])
    })
}

/// A single-line text field, bound to a text state. `placeholder` may be NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_field(
    placeholder: *const c_char,
    text: *mut VekaState,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { field("TextField", placeholder, text) }
}

/// A password field: dots instead of the characters, without copying.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_secure_field(
    placeholder: *const c_char,
    text: *mut VekaState,
) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { field("SecureField", placeholder, text) }
}

/// A text over several lines, bound to a text state: Return goes to the next line, lines wrap at the width,
/// and the view scrolls to follow the cursor. It takes the room proposed: `veka_frame` sets its size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_editor(text: *mut VekaState) -> *mut VekaElement {
    // SAFETY: contract of the API; a NULL placeholder is not read.
    unsafe { field("TextEditor", std::ptr::null(), text) }
}

/// As `veka_text_editor`, on a text written in Markdown and shown with its styles: bold, italic,
/// strikethrough and links. ⌘B and ⌘I (Ctrl on Windows) change them, and what is typed is written back
/// to the state as Markdown.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_rich_text_editor(markdown: *mut VekaState) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let params = Params::new()
            .with("text", Value::Binding(string_binding(markdown)?))
            .with("markdown", Value::Bool(true));
        build_boxed("TextEditor", params, vec![])
    })
}

/// The « Format » menu of rich text editors (Bold, Italic, Underline, Strikethrough), to give to
/// `veka_commands` with the other menus.
#[unsafe(no_mangle)]
pub extern "C" fn veka_format_menu() -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        build_boxed("TextFormattingCommands", Params::new(), vec![])
    })
}

/// Applies a modifier; the element is consumed even if `params` failed.
unsafe fn modify(element: *mut VekaElement, name: &str, params: Result<Params, String>) -> *mut VekaElement {
    match params {
        // SAFETY: contract of the API.
        Ok(p) => unsafe { crate::elements::modify(element, name, p) },
        Err(e) => {
            // SAFETY: the element is consumed even on error.
            unsafe { crate::veka_element_free(element) };
            crate::set_error(e);
            std::ptr::null_mut()
        }
    }
}

/// Action when Return is pressed in a field of the subtree.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_submit(
    element: *mut VekaElement,
    callback: VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let params = action(callback, user).map(|a| Params::new().with("action", Value::Action(a)));
    // SAFETY: contract of the API.
    unsafe { modify(element, "onSubmit", params) }
}

/// Fields of the subtree without a frame (`true`), or with the rounded frame (`false`, by default).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_text_field_plain(element: *mut VekaElement, plain: bool) -> *mut VekaElement {
    let style = if plain { "plain" } else { "roundedBorder" };
    let params = Params::new().with("style", Value::Enum(Rc::from(style)));
    // SAFETY: contract of the API.
    unsafe { modify(element, "textFieldStyle", Ok(params)) }
}

/// The language of highlighted code (`veka_code_highlighting`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaCodeSyntax {
    /// No highlighting.
    None,
    /// Veka's `.vk`.
    Vk,
}

/// The code of the `TextEditor`s of the subtree is highlighted in the given language.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_code_highlighting(
    element: *mut VekaElement,
    syntax: VekaCodeSyntax,
) -> *mut VekaElement {
    let name = match syntax {
        VekaCodeSyntax::None => "none",
        VekaCodeSyntax::Vk => "vk",
    };
    let params = Params::new().with("syntax", Value::Enum(Rc::from(name)));
    // SAFETY: contract of the API.
    unsafe { modify(element, "codeHighlighting", Ok(params)) }
}

/// The fields of the subtree are read-only (`true`): the text can be selected and copied, not changed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_read_only(element: *mut VekaElement, read_only: bool) -> *mut VekaElement {
    let params = Params::new().with("readOnly", Value::Bool(read_only));
    // SAFETY: contract of the API.
    unsafe { modify(element, "readOnly", Ok(params)) }
}

/// The text fields of the subtree check their spelling (`true`): the words the system's checker does
/// not know are underlined in red, and a right click on one offers its corrections.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_spell_checking(element: *mut VekaElement, on: bool) -> *mut VekaElement {
    let params = Params::new().with("spellChecking", Value::Bool(on));
    // SAFETY: the contract of the API.
    unsafe { modify(element, "spellChecking", Ok(params)) }
}

/// The view takes the keyboard focus (click, Tab).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_focusable(element: *mut VekaElement) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "focusable", Ok(Params::new())) }
}

/// Binds the focus to an integer state: the state is `value` when this subtree has the focus, and 0 when
/// nothing has it any more. Changing the state from the code gives the focus (as `@FocusState`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_focused(
    element: *mut VekaElement,
    focus: *mut VekaState,
    value: i64,
) -> *mut VekaElement {
    let params = int_binding(focus).map(|b| {
        Params::new()
            .with("binding", Value::Binding(b))
            .with("equals", Value::Int(value))
    });
    // SAFETY: contract of the API.
    unsafe { modify(element, "focused", params) }
}

/// Where the focus starts: when the view appears or its sheet opens, the integer state `focus` of `veka_focused`
/// takes `value`, unless a view already has the focus.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_default_focus(
    element: *mut VekaElement,
    focus: *mut VekaState,
    value: i64,
) -> *mut VekaElement {
    let params = int_binding(focus).map(|b| {
        Params::new()
            .with("binding", Value::Binding(b))
            .with("value", Value::Int(value))
    });
    // SAFETY: contract of the API.
    unsafe { modify(element, "defaultFocus", params) }
}

/// The focus starts on this view when it appears, when its sheet opens or when Tab enters its
/// `veka_focus_scope`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_prefers_default_focus(
    element: *mut VekaElement,
    prefers: bool,
) -> *mut VekaElement {
    let params = Params::new().with("prefers", Value::Bool(prefers));
    // SAFETY: contract of the API.
    unsafe { modify(element, "prefersDefaultFocus", Ok(params)) }
}

/// A group that Tab enters by its view with `veka_prefers_default_focus`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_focus_scope(element: *mut VekaElement) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "focusScope", Ok(Params::new())) }
}

/// The arrow keys move the focus between the views inside (a grid of cards), then to the nearest other
/// section.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_focus_section(element: *mut VekaElement) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { modify(element, "focusSection", Ok(Params::new())) }
}

fn key_params(key: *const c_char) -> Result<Params, String> {
    // SAFETY: contract of the API.
    let key = unsafe { string(key, "key") }?;
    if veka_ui::prelude::KeyEquivalent::from_name(key.trim_start_matches('.')).is_none() {
        return Err(format!("unknown key: \"{key}\""));
    }
    Ok(Params::new().with("key", Value::String(Rc::from(key))))
}

/// Action when a key is pressed (`"return"`, `"escape"`, `"r"`…), when this subtree has the focus or nothing
/// has it. The key is taken: it does not go further up.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_on_key_press(
    element: *mut VekaElement,
    key: *const c_char,
    callback: VekaActionFn,
    user: *mut c_void,
) -> *mut VekaElement {
    let params = key_params(key).and_then(|p| Ok(p.with("action", Value::Action(action(callback, user)?))));
    // SAFETY: contract of the API.
    unsafe { modify(element, "onKeyPress", params) }
}

/// Triggers the button of the subtree from anywhere in the window: `"escape"` and 0 to cancel, `"s"` and
/// `VEKA_MODIFIER_COMMAND` for ⌘S / Ctrl+S…
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_keyboard_shortcut(
    element: *mut VekaElement,
    key: *const c_char,
    modifiers: u32,
) -> *mut VekaElement {
    let mut names = Vec::new();
    for (bit, name) in [
        (VEKA_MODIFIER_COMMAND, "command"),
        (VEKA_MODIFIER_SHIFT, "shift"),
        (VEKA_MODIFIER_OPTION, "option"),
        (VEKA_MODIFIER_CONTROL, "control"),
    ] {
        if modifiers & bit != 0 {
            names.push(name);
        }
    }
    let params = key_params(key).map(|p| p.with("modifiers", Value::String(Rc::from(names.join(" ")))));
    // SAFETY: contract of the API.
    unsafe { modify(element, "keyboardShortcut", params) }
}
