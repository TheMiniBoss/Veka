//! # Veka Foundation
//!
//! Types de base partagés par tous les modules de Veka : géométrie, couleurs, temps, notions de fenêtre.
//!
//! Ce module ne dépend d'aucune API système : il compile partout, y compris en WebAssembly.

mod color;
mod cursor;
mod drag;
mod geometry;
mod key;
pub mod menu;
mod notification;
pub mod startup;
mod time;
mod window;

pub use color::{Color, ColorScheme, linear_to_srgb, srgb_to_linear};
pub use cursor::Cursor;
pub use drag::{DropOffer, DropOperation, DropOperations};
pub use geometry::{Insets, Point, Rect, Size, Transform2D, Vector};
pub use key::{Key, Modifiers, NAMED_KEYS, ScrollPhase, parse_shortcut_id, shortcut_id, shortcut_label};
pub use notification::{Notification, NotificationAction, NotificationResponse};
pub use time::Instant;
pub use window::{RegionKind, Screen, WindowAction, WindowControl, WindowInfo, WindowLevel, WindowRegion};
