//! # Veka Platform Windows
//!
//! La plateforme Windows de Veka, écrite directement sur Win32 (crate `windows` de Microsoft) :
//!
//! - une classe de fenêtre et une `WndProc` qui traduit les messages en [`PlatformEvent`](veka_platform::PlatformEvent) ;
//! - une boucle `GetMessageW`, qui dort au repos (0 % CPU) ;
//! - DPI Per-Monitor V2 : l'échelle suit l'écran de la fenêtre (`WM_DPICHANGED`) ;
//! - souris avec `TrackMouseEvent` pour savoir quand le pointeur sort ;
//! - redessin à la demande : `InvalidateRect` puis `WM_PAINT` ;
//! - horloge `QueryPerformanceCounter`.
//!
//! Sur les autres systèmes, la crate est vide.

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
mod locale;
#[cfg(windows)]
mod notify;
#[cfg(windows)]
mod presses;
#[cfg(windows)]
mod print;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod share;
#[cfg(windows)]
mod spell;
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
pub use locale::read_locale;
#[cfg(windows)]
pub use print::{RenderPage, print_bitmaps};
#[cfg(windows)]
pub use screen::screens;
#[cfg(windows)]
pub use share::share;
#[cfg(windows)]
pub use spell::{spell_check, spell_learn, spell_suggestions};
#[cfg(windows)]
pub use text::{clipboard_rtf, clipboard_text, open_url, set_clipboard_rtf, set_clipboard_text};
#[cfg(windows)]
pub use win::{Win32Window, WindowsPlatform, held_modifiers, key_of, set_cursor, wheel_units};

#[cfg(windows)]
pub use access::NativeAccess;
