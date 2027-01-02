//! # Veka Platform macOS
//!
//! Veka's macOS platform, written directly on AppKit (`objc2` crates):
//!
//! - `NSApplication` and its delegate, which sends `Resumed` at launch;
//! - one `NSWindow` per window, with an `NSView` of ours (flipped space: origin at the top left);
//! - mouse with an `NSTrackingArea` (hover and exit);
//! - Retina scale through `backingScaleFactor`, followed by `viewDidChangeBackingProperties`;
//! - redraw on demand: `setNeedsDisplay` then `drawRect:`.
//!
//! wgpu creates its `CAMetalLayer` from the view. On other systems, the crate is empty.

#[cfg(target_os = "macos")]
mod access;
#[cfg(target_os = "macos")]
mod dialog;
#[cfg(target_os = "macos")]
mod dock;
#[cfg(target_os = "macos")]
mod fetch;
#[cfg(target_os = "macos")]
mod hotkeys;
#[cfg(target_os = "macos")]
mod locale;
#[cfg(target_os = "macos")]
mod login;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod notify;
#[cfg(target_os = "macos")]
mod print;
#[cfg(target_os = "macos")]
mod secrets;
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
pub use dock::{set_app_badge, set_app_progress};
#[cfg(target_os = "macos")]
pub use fetch::{FetchDone, fetch_url};
#[cfg(target_os = "macos")]
pub use hotkeys::{register_hotkey, unregister_hotkey};
#[cfg(target_os = "macos")]
pub use login::{login_item, set_login_item};
#[cfg(target_os = "macos")]
pub use mac::{
    MacPlatform, MacWindow, clipboard_rtf, clipboard_text, let_pointer_through, open_url, pages_view,
    screens, set_clipboard_rtf, set_clipboard_text, set_page_shortcuts,
};
#[cfg(target_os = "macos")]
pub use print::print_pdf;
#[cfg(target_os = "macos")]
pub use secrets::{secret, set_secret};
#[cfg(target_os = "macos")]
pub use share::share;
#[cfg(target_os = "macos")]
pub use spell::{spell_check, spell_learn, spell_suggestions};

#[cfg(target_os = "macos")]
pub use access::NativeAccess;
