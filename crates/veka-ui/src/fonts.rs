//! Fonts an app brings (TTF, OTF, collections), from a file or bytes, fonts merged into every text
//! (a symbol font) and the font of code: every surface of the thread uses them.
//!
//! ```no_run
//! let familles = veka_ui::register_font_file("Ressources/Inter.ttf").unwrap();
//! veka_ui::merge_font(&veka_ui::register_font_file("Ressources/Symboles.ttf").unwrap()[0]);
//! ```

use std::cell::RefCell;
use std::sync::Arc;

use veka_text::{SystemFonts, TextSystem};

#[derive(Default)]
struct Registry {
    fonts: Vec<Arc<Vec<u8>>>,
    merged: Vec<String>,
    monospace: Option<String>,
    system: Option<SystemFonts>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::default();
}

/// Adds a font from its bytes; returns the families it holds (the names for `Font::custom`). Empty when
/// the bytes are not a font.
pub fn register_font(data: Vec<u8>) -> Vec<String> {
    let data = Arc::new(data);
    let families = TextSystem::empty().register_font_data(data.clone());
    if !families.is_empty() {
        REGISTRY.with(|r| r.borrow_mut().fonts.push(data));
        crate::state::wake_all();
    }
    families
}

/// Adds a font from a file; returns its families.
pub fn register_font_file(path: impl AsRef<std::path::Path>) -> std::io::Result<Vec<String>> {
    let families = register_font(std::fs::read(path)?);
    if families.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "not a font"));
    }
    Ok(families)
}

/// Merges `family` into every text: its glyphs serve for the characters the text's font lacks, as the
/// icons of a symbol font next to the letters.
pub fn merge_font(family: &str) {
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        if !r.merged.iter().any(|f| f == family) {
            r.merged.push(family.to_owned());
        }
    });
    crate::state::wake_all();
}

/// Sets the family of monospaced text (`.monospaced()`, code). Veka's apps start with the system's.
pub fn set_monospace_font(family: &str) {
    REGISTRY.with(|r| r.borrow_mut().monospace = Some(family.to_owned()));
    crate::state::wake_all();
}

/// Sets how the system's fonts are read, for the characters no registered font has (Arabic, emoji…). Veka's
/// apps set it on Windows and macOS.
pub fn set_system_fonts(read: SystemFonts) {
    REGISTRY.with(|r| r.borrow_mut().system = Some(read));
    crate::state::wake_all();
}

/// What a text system has taken: `(fonts, merged, monospace, system fonts)`.
pub(crate) type Applied = (usize, usize, Option<String>, bool);

/// Brings `text` up to date with the registry; true when something was added.
pub(crate) fn apply(text: &mut TextSystem, applied: &mut Applied) -> bool {
    REGISTRY.with(|r| {
        let r = r.borrow();
        if (r.fonts.len(), r.merged.len(), r.system.is_some()) == (applied.0, applied.1, applied.3)
            && r.monospace == applied.2
        {
            return false;
        }
        for f in &r.fonts[applied.0..] {
            text.register_font_data(f.clone());
        }
        for m in &r.merged[applied.1..] {
            text.add_fallback_family(m.as_str());
        }
        if let Some(family) = &r.monospace {
            text.set_monospace_family(family.as_str());
        }
        if let Some(read) = r.system {
            text.set_system_fonts(read);
        }
        *applied = (
            r.fonts.len(),
            r.merged.len(),
            r.monospace.clone(),
            r.system.is_some(),
        );
        true
    })
}

/// A text system with the fonts of the app, to measure a text outside a surface exactly as a surface lays it
/// out: the embedded fonts, plus everything registered, merged or set in this module.
#[derive(Debug, Default)]
pub struct AppTextSystem {
    text: TextSystem,
    applied: Applied,
}

impl AppTextSystem {
    /// The text system, brought up to date with the app's fonts; true when they changed since the last call,
    /// so what was measured before no longer holds.
    pub fn get(&mut self) -> (&mut TextSystem, bool) {
        let changed = apply(&mut self.text, &mut self.applied);
        (&mut self.text, changed)
    }
}

/// A family name kept for the life of the program, so that `Font` stays `Copy`.
pub(crate) fn intern(name: &str) -> &'static str {
    thread_local! {
        static NAMES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }
    NAMES.with(|n| {
        let mut n = n.borrow_mut();
        if let Some(s) = n.iter().find(|s| **s == name) {
            return *s;
        }
        let s: &'static str = Box::leak(name.to_owned().into_boxed_str());
        n.push(s);
        s
    })
}
