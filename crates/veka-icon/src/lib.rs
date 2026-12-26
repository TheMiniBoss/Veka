//! Icon Creator: the icon of an app, from a background and layers (symbols, SVG and images) with a Liquid
//! Glass look, as Apple's Icon Composer. A tool of Veka (**Library** page). See `Docs/VEKA_ICON_CREATOR.md`.

mod compose;
mod export;
mod model;
mod page;
mod render;
mod session;

pub use compose::{Matter, Picture, compose, mac_framed, mac_tile_side};
pub use export::{
    ASSETS_DIR, ICO_FILE, ICO_SIZES, ICON_FILE, PNG_FILE, ico, png_file, replaced, write_icons,
};
pub use model::{Background, Icon, Kind, Layer, Rgb, WavesColors, WavesStyle};
pub use page::{load_strings, page};
pub use render::Renderer;
pub use session::{add_asset, open_project};
