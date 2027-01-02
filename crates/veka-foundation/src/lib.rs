//! # Veka Foundation
//!
//! Base types shared by all the modules of Veka: geometry, colors, time, window notions.
//!
//! This module depends on no system API: it compiles everywhere, WebAssembly included.

mod color;
mod cursor;
mod drag;
mod geometry;
mod key;
pub mod menu;
mod notification;
pub mod startup;
mod system;
mod time;
mod window;

pub use color::{Color, ColorScheme, linear_to_srgb, srgb_to_linear};
pub use cursor::Cursor;
pub use drag::{DropOffer, DropOperation, DropOperations};
pub use geometry::{Insets, Point, Rect, Size, Transform2D, Vector};
pub use key::{Key, Modifiers, NAMED_KEYS, ScrollPhase, parse_shortcut_id, shortcut_id, shortcut_label};
pub use notification::{Notification, NotificationAction, NotificationResponse};
pub use system::{AppProgress, LoginItemStatus, SystemError};
pub use time::Instant;
pub use window::{RegionKind, Screen, WindowAction, WindowControl, WindowInfo, WindowLevel, WindowRegion};
