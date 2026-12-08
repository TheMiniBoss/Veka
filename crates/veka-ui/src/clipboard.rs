//! Le presse-papiers (étape 9). L'hôte (l'app native) branche celui du système ; sans lui, un
//! presse-papiers interne au fil sert (tests, moteurs de jeu qui n'en donnent pas).

use std::cell::RefCell;
use std::rc::Rc;

/// Un presse-papiers de texte, et de données typées si le système les garde.
pub trait Clipboard {
    fn get(&self) -> Option<String>;
    fn set(&self, text: &str);

    /// The data of `kind` (`"krampus/actor"`) on the clipboard, when the system keeps typed data.
    fn get_data(&self, _kind: &str) -> Option<Vec<u8>> {
        None
    }

    /// Puts `text` and typed `data` on the clipboard; false when the system keeps text only (Veka then
    /// keeps the data itself, valid while the text it wrote is still there).
    fn set_data(&self, _text: Option<&str>, _data: &[(String, Vec<u8>)]) -> bool {
        false
    }
}

/// What goes on the clipboard: text for every app, and typed data for the apps that know its kind
/// (`"krampus/actor"`, `"image/png"`…).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardContent {
    pub text: Option<String>,
    pub data: Vec<(String, Vec<u8>)>,
}

impl ClipboardContent {
    /// Text only.
    pub fn text(text: impl Into<String>) -> Self {
        ClipboardContent {
            text: Some(text.into()),
            data: Vec::new(),
        }
    }

    /// Adds data of `kind`.
    pub fn with_data(mut self, kind: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        self.data.push((kind.into(), data.into()));
        self
    }
}

#[derive(Default)]
struct Internal(RefCell<Option<String>>);

impl Clipboard for Internal {
    fn get(&self) -> Option<String> {
        self.0.borrow().clone()
    }

    fn set(&self, text: &str) {
        *self.0.borrow_mut() = Some(text.to_owned());
    }
}

thread_local! {
    static CLIPBOARD: RefCell<Rc<dyn Clipboard>> = RefCell::new(Rc::new(Internal::default()));
    /// Typed data Veka keeps for a clipboard of text only, with the text written with it.
    static TYPED: RefCell<Option<ClipboardContent>> = const { RefCell::new(None) };
}

/// Branche le presse-papiers du système pour ce fil.
pub fn set_clipboard(clipboard: Rc<dyn Clipboard>) {
    CLIPBOARD.with(|c| *c.borrow_mut() = clipboard);
}

/// Le texte du presse-papiers.
pub fn clipboard_text() -> Option<String> {
    let c = CLIPBOARD.with(|c| c.borrow().clone());
    c.get()
}

/// Met du texte dans le presse-papiers.
pub fn set_clipboard_text(text: &str) {
    let c = CLIPBOARD.with(|c| c.borrow().clone());
    c.set(text);
    TYPED.with(|t| *t.borrow_mut() = None);
}

/// Puts `content` on the clipboard: its text for every app, its typed data for the apps that read it.
pub fn write_clipboard(content: ClipboardContent) {
    let c = CLIPBOARD.with(|c| c.borrow().clone());
    let native = c.set_data(content.text.as_deref(), &content.data);
    if !native {
        // The text marks the data: another copy replaces it, and the data with it.
        c.set(content.text.as_deref().unwrap_or(""));
    }
    TYPED.with(|t| *t.borrow_mut() = (!native && !content.data.is_empty()).then_some(content));
}

/// The data of `kind` on the clipboard, if any.
pub fn clipboard_data(kind: &str) -> Option<Vec<u8>> {
    let c = CLIPBOARD.with(|c| c.borrow().clone());
    if let Some(d) = c.get_data(kind) {
        return Some(d);
    }
    let kept = TYPED.with(|t| t.borrow().clone())?;
    if c.get().unwrap_or_default() != kept.text.unwrap_or_default() {
        return None;
    }
    kept.data.into_iter().find(|(k, _)| k == kind).map(|(_, d)| d)
}

/// Is there data of `kind` on the clipboard?
pub fn clipboard_has(kind: &str) -> bool {
    clipboard_data(kind).is_some()
}
