//! # Veka Platform macOS
//!
//! La plateforme macOS de Veka, écrite directement sur AppKit (crates `objc2`) :
//!
//! - `NSApplication` et son délégué, qui envoie `Resumed` au lancement ;
//! - une `NSWindow` par fenêtre, avec une `NSView` à nous (repère retourné : origine en haut à gauche) ;
//! - souris avec une `NSTrackingArea` (survol et sortie) ;
//! - échelle Retina par `backingScaleFactor`, suivie par `viewDidChangeBackingProperties` ;
//! - redessin à la demande : `setNeedsDisplay` puis `drawRect:`.
//!
//! wgpu crée sa couche `CAMetalLayer` à partir de la vue. Sur les autres systèmes, la crate est vide.

#[cfg(target_os = "macos")]
mod access;
#[cfg(target_os = "macos")]
mod dialog;
#[cfg(target_os = "macos")]
mod fetch;
#[cfg(target_os = "macos")]
mod locale;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod notify;
#[cfg(target_os = "macos")]
mod print;
#[cfg(target_os = "macos")]
mod share;
#[cfg(target_os = "macos")]
mod spell;
#[cfg(target_os = "macos")]
mod status;
#[cfg(target_os = "macos")]
mod vibrancy;

#[cfg(target_os = "macos")]
pub use dialog::{choose_folder_dialog, open_file_dialog, open_files_dialog, save_file_dialog};
#[cfg(target_os = "macos")]
pub use fetch::{FetchDone, fetch_url};
#[cfg(target_os = "macos")]
pub use mac::{
    MacPlatform, MacWindow, clipboard_rtf, clipboard_text, let_pointer_through, open_url, pages_view,
    screens, set_clipboard_rtf, set_clipboard_text, set_page_shortcuts,
};
#[cfg(target_os = "macos")]
pub use print::print_pdf;
#[cfg(target_os = "macos")]
pub use share::share;
#[cfg(target_os = "macos")]
pub use spell::{spell_check, spell_learn, spell_suggestions};

#[cfg(target_os = "macos")]
pub use access::NativeAccess;
