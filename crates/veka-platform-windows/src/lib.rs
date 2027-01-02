//! # Veka Platform Windows
//!
//! Veka's Windows platform, written directly on Win32 (Microsoft's `windows` crate):
//!
//! - a window class and a `WndProc` that turns messages into
//!   [`PlatformEvent`](veka_platform::PlatformEvent)s;
//! - a `GetMessageW` loop, which sleeps at rest (0 % CPU);
//! - DPI Per-Monitor V2: the scale follows the screen of the window (`WM_DPICHANGED`);
//! - the mouse with `TrackMouseEvent`, to know when the pointer leaves;
//! - drawing on demand: `InvalidateRect` then `WM_PAINT`;
//! - horloge `QueryPerformanceCounter`.
//!
//! On other systems, the crate is empty.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod assoc;
#[cfg(windows)]
mod dialog;
#[cfg(windows)]
mod drag;
#[cfg(windows)]
mod fetch;
#[cfg(windows)]
mod hotkeys;
#[cfg(windows)]
mod locale;
#[cfg(windows)]
mod login;
#[cfg(windows)]
mod notify;
#[cfg(windows)]
mod presses;
#[cfg(windows)]
mod print;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod secrets;
#[cfg(windows)]
mod share;
#[cfg(windows)]
mod spell;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod text;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod win;

#[cfg(windows)]
pub use assoc::register_document_types;
#[cfg(windows)]
pub use dialog::{choose_folder_dialog, open_file_dialog, open_files_dialog, save_file_dialog};
#[cfg(windows)]
pub use fetch::{FetchDone, fetch_url};
#[cfg(windows)]
pub use hotkeys::{register_hotkey, unregister_hotkey};
#[cfg(windows)]
pub use locale::read_locale;
#[cfg(windows)]
pub use login::{login_item, set_login_item};
#[cfg(windows)]
pub use print::{RenderPage, print_bitmaps};
#[cfg(windows)]
pub use screen::screens;
#[cfg(windows)]
pub use secrets::{secret, set_secret};
#[cfg(windows)]
pub use share::share;
#[cfg(windows)]
pub use spell::{spell_check, spell_learn, spell_suggestions};
#[cfg(windows)]
pub use taskbar::{set_app_badge, set_app_progress};
#[cfg(windows)]
pub use text::{clipboard_rtf, clipboard_text, open_url, set_clipboard_rtf, set_clipboard_text};
#[cfg(windows)]
pub use win::{Win32Window, WindowsPlatform, held_modifiers, key_of, set_cursor, wheel_units};

#[cfg(windows)]
pub use access::NativeAccess;
