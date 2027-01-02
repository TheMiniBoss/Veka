//! # Veka
//!
//! User interface library for Windows and macOS, usable from Rust, C, C++, C#, Unreal and Unity. Organized in
//! modules, as Apple's frameworks:
//!
//! | Module | Contenu |
//! |---|---|
//! | [`foundation`] | geometry, colors, time |
//! | [`graphics`] | shapes, draw list |
//! | [`text`] | fonts, text layout |
//! | [`ui`] | views, state, layout, controls |
//! | [`lang`] | the `.vk` language: views in a file, hot reloaded |
//! | [`app`] | native windows: `App::new().window(title, view).run()` |
//!
//! ```
//! use veka::prelude::*;
//!
//! fn compteur() -> impl View {
//!     let mut clics = State::new(0);
//!     VStack![spacing: 16;
//!         Text("Bonjour Veka").font(Font::Title),
//!         Button(format!("Clics : {clics}"), move || clics += 1),
//!     ]
//!     .padding(24)
//! }
//! # let _ = component(compteur);
//! ```

#[cfg(feature = "app")]
pub use veka_app as app;
#[cfg(feature = "app")]
pub use veka_app::{
    ActivationPolicy, App, Chrome, HostFormat, ImageRenderer, LiveImage, PaperSize, PrintOptions,
    SystemBackdrop, Window, print, window_gpu, window_handle,
};
pub use veka_charts as charts;
pub use veka_foundation as foundation;
pub use veka_graphics as graphics;
pub use veka_lang as lang;
pub use veka_symbols as symbols;
pub use veka_text as text;
pub use veka_ui as ui;

pub use veka_ui::{HStack, VStack, ZStack};

pub mod version;

/// `use veka::prelude::*;`: all it takes to write views.
pub mod prelude {
    #[cfg(feature = "app")]
    pub use veka_app::{
        ActivationPolicy, App, Chrome, ImageRenderer, PaperSize, PrintOptions, SystemBackdrop, Window,
    };
    // Named here, this `Chart` comes before the one of `veka_ui::prelude`: it takes marks, or numbers for
    // the simple curve.
    pub use veka_charts::{
        AreaMark, BarMark, Chart, LineMark, Mark, PointMark, RectangleMark, RuleMarkX, RuleMarkY, SectorMark,
    };
    pub use veka_ui::prelude::*;
}
