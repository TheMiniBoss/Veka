//! Icon Creator: the icon of an app, from a background and layers (symbols, SVG and images) with a Liquid
//! Glass look, as Apple's Icon Composer. A tool of Veka (**Tools** page). See `Docs/VEKA_ICON_CREATOR.md`.

mod compose;
mod export;
mod model;
mod render;

pub use compose::{Picture, compose, mac_framed, mac_tile_side};
pub use export::{
    ASSETS_DIR, ICO_FILE, ICO_SIZES, ICON_FILE, PNG_FILE, ico, png_file, replaced, write_icons,
};
pub use model::{Background, Icon, Kind, Layer, Rgb};
pub use render::Renderer;
