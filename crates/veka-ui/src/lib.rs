//! # Veka UI
//!
//! Declarative views, state, layout, controls. A view is a function that describes the interface; Veka
//! evaluates it again when its state changes and updates only what changed.
//!
//! ```
//! use veka_ui::prelude::*;
//!
//! fn compteur() -> impl View {
//!     let mut clics = State::new(0);
//!     VStack![spacing: 16;
//!         Text("Bonjour Veka").font(Font::Title),
//!         Button(format!("Clics : {clics}"), move || clics += 1),
//!     ]
//!     .padding(24)
//! }
//!
//! let mut surface = Surface::new(component(compteur));
//! surface.resize(Size::new(480.0, 320.0), 1.0);
//! let list = surface.frame();
//! assert!(!list.commands.is_empty());
//! ```
//!
//! This module depends on no system API: the window, the mouse and the drawing go through [`Surface`], which
//! the host (native app, game engine…) feeds.

pub mod access;
mod anim;
mod clipboard;
mod control_tuning;
mod date;
mod design_check;
pub mod document;
mod drift;
mod element;
mod env;
mod file_dialogs;
mod file_document;
mod fonts;
mod format;
mod image_loading;
mod layout;
mod locale;
mod localization;
pub mod macros;
mod main_thread;
mod notifications;
mod open_url;
mod primitive;
pub mod schema;
mod share;
mod shared;
mod spell;
mod state;
mod storage;
mod surface;
mod system;
mod timeline;
mod tree;
mod undo;
mod video;
pub mod views;
mod waves_field;
pub mod web;
pub mod window;

pub use clipboard::{
    Clipboard, ClipboardContent, clipboard_data, clipboard_has, clipboard_text, set_clipboard,
    set_clipboard_text, write_clipboard,
};
pub use control_tuning::{ControlInternals, ControlKind, ControlLook, ControlTuning};
pub use date::{
    Date, DateTime, LocalNowFn, MONTH_NAMES, Time, Weekday, days_in_month, is_leap_year, set_local_now,
};
pub use design_check::DesignWarning;
pub use element::{
    Action, Element, Key, View, component, component_tagged, component_with, component_with_data,
};
#[doc(hidden)]
pub use element::{ComponentProps, component_with_props};
pub use env::{BackdropQuality, DynamicTypeSize, Environment, Font, ThemeRef, Vibrance};
pub use file_dialogs::{
    ExportRequest, FileDialogRequest, ImportRequest, has_file_dialog_requests, take_file_dialog_requests,
};
pub use file_document::{ContentType, Document, FileDocument};
pub use fonts::{
    AppTextSystem, merge_font, register_font, register_font_file, set_monospace_font, set_system_fonts,
};
pub use format::{
    DateStyle, Formatted, LocaleFormatter, SystemFormats, first_weekday, format_currency, format_date,
    format_date_time, format_decimal, format_duration, format_integer, format_list, format_percent,
    format_time, month_names, separators, set_locale_formatter, uses_12_hour_clock, weekday_names,
};
pub use image_loading::{
    ImageFetchFn, ImageLoad, ImageRequest, ImageWaker, clear_image_cache, image_cache_size, load_image,
    prefetch_image, pump_image_loads, reload_image, set_image_cache_limit, set_image_fetcher,
    set_image_waker, take_image_requests,
};
pub use layout::{Alignment, Axis, Flex, Gap};
pub use locale::{
    LayoutDirection, Locale, LocaleKey, LocalePrim, PluralCategory, current_locale, plural_category,
    set_system_locale,
};
pub use localization::{
    FormatArg, LocalizedStringKey, StringCatalog, StringTableKey, Translation, Verbatim, add_string_catalog,
    add_string_catalog_to, clear_string_catalogs, format_pattern, has_string_catalogs, localized_format,
    localized_format_in, translation, untranslated, with_language,
};
pub use main_thread::{run_main_thread, run_on_main_thread, set_main_thread_waker};
pub use notifications::{
    Notification, NotificationAction, NotificationRequest, NotificationResponse, Notifications,
    deliver_notification_authorization, deliver_notification_response, take_notification_requests,
};
pub use open_url::{OpenUrlFn, open_url, set_open_url, take_opened_urls};
pub use primitive::{
    EventCx, EventResult, KeyEvent, LayoutCx, PaintCx, PointerEvent, Primitive, Proposal, ScrollEvent,
    ScrollResult, TextInput, TickResult,
};
pub use share::{ShareFn, ShareItem, ShareRequest, set_share, share, take_share_requests};
pub use shared::{ObservationRegistrar, Shared, SharedRemote};
pub use spell::{
    SpellChecker, SpellMenu, SpellTarget, WordListChecker, ignore_spelling, learn_spelling, misspelled,
    set_spell_checker, spell_checker, suggestions as spelling_suggestions,
};
pub use state::{State, with_animation};
#[doc(hidden)]
pub use state::{match_states_by_type, reads_outside};
pub use storage::{
    AppStorage, DefaultAppStorageKey, SceneStorage, Storable, StorageBackend, StorageValue, UserDefaults,
    app_data_dir, app_id, set_app_id, set_standard_defaults,
};
#[doc(hidden)]
pub use storage::{read_current as storage_read_current, writer_current as storage_writer_current};
pub use surface::{
    DRIFT_STEP, ExternalDrag, FLOW_STEP, InputEvent, Outside, PointerButton, Surface, WebPlace,
};
pub use system::{
    AppIcon, AppProgress, GlobalShortcut, GlobalShortcutPrim, LaunchAtLogin, LoginItemStatus, SecureStorage,
    SystemError, SystemServices, deliver_global_shortcut, press_global_shortcut, set_system_services,
};
pub use timeline::TimelineState;
pub use undo::{UndoManager, UndoManagerKey, break_typing_coalescing};
pub use veka_anima as anima;
pub use veka_anima::{Animation, Curve, Edge, Keyframe, Repeat, Timeline, Transition, TransitionEffect};
pub use veka_colora as colora;
pub use veka_colora::{
    AngularGradient, ColorAdjust, ColorScheme, ColorSpace, DurationToken, EllipticalGradient, Gradient,
    Hierarchy, Ink, LinearGradient, MeshGradient, MeshPoint, Paint, RadialGradient, Radius, Spacing, Stop,
    Theme, Thickness, Token, UnitPoint,
};
pub use veka_foundation::{
    Color, Insets, Point, Rect, RegionKind, Screen, Size, WindowAction, WindowControl, WindowInfo,
    WindowLevel, WindowRegion,
};
pub use veka_foundation::{DropOffer, DropOperation, DropOperations};
pub use veka_graphics::{
    BlendMode, CornerRadii, DrawList, FillRule, Image as ImageData, LineCap, LineJoin, MAX_SHADER_ARGS, Path,
    PathEl, Shader, ShaderArg, ShaderEffect, ShaderKind, Shape, StrokeStyle, WavesTuning, take_shader_errors,
};
pub use veka_text::SystemFonts;
pub use veka_text::{TextStyle, Weight};
pub use video::{
    Cue, Video, VideoBackend, VideoEngine, VideoEvent, VideoEvents, VideoLook, VideoMode, VideoPicture,
    VideoProjection, VideoStatus, VideoStereo, parse_subtitles, set_video_engine,
};

/// All it takes to write views: `use veka_ui::prelude::*;`.
pub mod prelude {
    pub use crate::primitive::Proposal;
    pub use crate::views::*;
    pub use crate::web::{WebExtension, WebPage, WebProfile};
    pub use crate::window::{
        TitleBar, TitleBarStyle, TitleBarWith, WindowActionExt, WindowButton, WindowButtonWith,
        WindowControls, WindowControlsOf, WindowControlsWith, capture_behind_window, dismiss_window,
        dismiss_window_id, hide_window, open_window, perform_window_action, screens, set_window_frame,
        set_window_frame_on, show_window,
    };
    pub use crate::{
        Alignment, AngularGradient, AppIcon, AppProgress, AppStorage, Axis, BackdropQuality, BlendMode,
        Color, ColorScheme, ColorSpace, ControlKind, ControlLook, ControlTuning, CornerRadii, Date,
        DateStyle, DateTime, Document, DurationToken, Element, EllipticalGradient, Environment, FillRule,
        Flex, Font, Formatted, GlobalShortcut, Gradient, Hierarchy, ImageData, Ink, Insets, Key,
        LaunchAtLogin, LayoutDirection, LineCap, LineJoin, LinearGradient, Locale, LocalizedStringKey,
        MeshGradient, Notification, Notifications, Paint, Path, Point, RadialGradient, Radius, Rect,
        SceneStorage, Screen, SecureStorage, Shader, Shape, ShareItem, Shared, Size, Spacing, State, Stop,
        StrokeStyle, Surface, Theme, Thickness, Time, Token, UndoManager, UnitPoint, UserDefaults, Verbatim,
        View, Weekday, Weight, WindowAction, WindowControl, WindowInfo, WindowLevel, component,
        component_with,
    };
    pub use crate::{Animation, Curve, Edge, Keyframe, Timeline, TimelineState, Transition, with_animation};
    pub use crate::{
        HSplitView, HStack, LazyHStack, LazyVStack, List, ScrollView, Section, VSplitView, VStack, ZStack,
    };
    pub use crate::{Video, VideoLook, VideoMode, VideoProjection, VideoStatus, VideoStereo};
    pub use veka_foundation::{DropOperation, Key as KeyEquivalent, Modifiers, ScrollPhase, Vector};
}
