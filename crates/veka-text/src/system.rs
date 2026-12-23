//! The system's fonts, on Windows and macOS: only for the characters Veka's font (and the app's) lacks.

#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn collection() -> Option<parley::fontique::Collection> {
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
    Some(SYSTEM.with(|system| system.get_or_init(read).clone()))
}

/// Elsewhere, only the fonts given in bytes.
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn collection() -> Option<parley::fontique::Collection> {
    None
}
