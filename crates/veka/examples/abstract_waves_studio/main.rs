//! Abstract Waves Studio: tweak every value of the material on a live preview laid out like the Flow 6.0
//! prototype, then copy the settings as JSON (the Flow studio's format) or paste a JSON to load it.
//! `cargo run --example abstract_waves_studio`.

mod settings;
mod studio;

use veka::prelude::*;

#[allow(dead_code)]
fn main() {
    let window = Window::new("Abstract Waves Studio").size(Size::new(1240.0, 840.0));
    if let Err(e) = App::new().window_with(window, studio::studio).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
