//! The system's fonts, on Windows and macOS, for the characters Veka's font (and the app's) lacks: Arabic,
//! Hebrew, Chinese, Japanese, Korean, emoji and symbols. Veka's core does not look at the system, so the app
//! gives it this way of reading them.

/// Gives every text of this thread the system's fonts, for the characters no other font has. They are only
/// read at the first text that needs them. Apps started by Veka have them already; on Linux it does nothing.
pub fn install_system_fonts() {
    #[cfg(any(windows, target_os = "macos"))]
    {
        thread_local! {
            static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if !DONE.replace(true) {
            veka_ui::set_system_fonts(collection);
        }
    }
}

/// The system's fonts, with its own fallbacks for each script.
#[cfg(any(windows, target_os = "macos"))]
fn collection() -> parley::fontique::Collection {
    use parley::fontique::{Collection, CollectionOptions, FallbackKey, FamilyId, Script};

    /// Families holding the symbols (⌘, ⇧, ✓…) that the system's Latin fallback lacks.
    const SYMBOLS: &[&str] = if cfg!(windows) {
        &["Segoe UI", "Segoe UI Symbol"]
    } else {
        &["Apple Symbols", "Menlo"]
    };

    thread_local! {
        // Reading the list of the system's fonts takes a moment: once per thread, then shared.
        static SYSTEM: std::cell::OnceCell<Collection> = const { std::cell::OnceCell::new() };
    }
    let read = || {
        let mut fonts = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        // Symbols alone count as Latin text: their families follow the system's own Latin fallback, and
        // so come after the emoji font (parley tries it before any fallback).
        let latin = FallbackKey::new(Script::from_bytes(*b"Latn"), None);
        let mut families: Vec<FamilyId> = fonts.fallback_families(latin).collect();
        families.extend(SYMBOLS.iter().filter_map(|name| fonts.family_id(name)));
        fonts.set_fallbacks(latin, families.into_iter());
        fonts
    };
    SYSTEM.with(|system| system.get_or_init(read).clone())
}

/// The systems whose fonts Veka reads.
#[cfg(all(test, any(windows, target_os = "macos")))]
mod tests {
    use veka_foundation::Size;
    use veka_graphics::{DrawCommand, DrawList};
    use veka_ui::prelude::*;
    use veka_ui::{Surface, VStack};

    fn drawn(view: impl View) -> DrawList {
        super::install_system_fonts();
        let mut surface = Surface::new(view);
        surface.resize(Size::new(600.0, 100.0), 1.0);
        surface.frame().clone()
    }

    #[test]
    fn the_system_fonts_draw_what_vekas_font_lacks() {
        // One script or set of symbols per text.
        for text in [
            "مرحبا بالعالم",
            "שלום",
            "中文界面",
            "日本語のテキスト",
            "한국어",
            "😀👍🏽👨‍👩‍👧",
            "⌘⇧⌥⌃⌫↩✓→",
        ] {
            let list = drawn(Text(text));
            assert!(
                !list.glyphs.is_empty() && list.glyphs.iter().all(|g| g.id != 0),
                "{text}"
            );
        }
    }

    /// Reading the system's fonts for one text leaves Latin letters in Veka's.
    #[test]
    fn latin_text_keeps_vekas_font() {
        let list = drawn(VStack![Text("Veka"), Text("Veka 中文")]);
        let fonts: Vec<u64> = list
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Glyphs(run) => Some(list.fonts[run.font.0 as usize].key),
                _ => None,
            })
            .collect();
        // "Veka", then "Veka " and "中文" of the second text.
        assert_eq!(fonts.len(), 3, "{fonts:?}");
        assert_eq!(fonts[0], fonts[1]);
        assert_ne!(fonts[1], fonts[2]);
    }
}
