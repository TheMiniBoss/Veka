//! # Veka
//!
//! Bibliothèque d'interface utilisateur pour Windows et macOS, utilisable depuis Rust, C, C++, C#,
//! Unreal et Unity. Organisée en modules, à la manière des frameworks d'Apple :
//!
//! | Module | Contenu |
//! |---|---|
//! | [`foundation`] | géométrie, couleurs, temps |
//! | [`graphics`] | formes, liste de dessin |
//! | [`text`] | polices, mise en page du texte |
//! | [`ui`] | vues, état, layout, contrôles |
//! | [`lang`] | le langage `.vk` : des vues dans un fichier, relues à chaud |
//! | [`app`] | fenêtres natives : `App::new().window(titre, vue).run()` |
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

/// `use veka::prelude::*;` : tout ce qu'il faut pour écrire des vues.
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
