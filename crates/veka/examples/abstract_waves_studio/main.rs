//! Abstract Waves Studio: the material and every control of Veka, to see and tune them.
//!
//! - **Material**: every value of the material on a live preview laid out like the Flow 6.0 prototype; copy
//!   the settings as JSON (the Flow studio's format) or paste a JSON to load it.
//! - **The controls** (once the Design Lab): one at a time, in Abstract Waves, classic or both; normal, large
//!   or in a use case (simple, medium, complex); on a dark, light or colored background, with a tint,
//!   enabled or disabled. On the right, their tuning: the public look (`ControlLook`: clarity, relief,
//!   roundness, bounce) for every control or one kind, and Veka's internals; copy / paste it as JSON.
//!
//! `cargo run --example abstract_waves_studio`.

mod lab;
mod scenes;
mod settings;
mod studio;
mod tuning;

use veka::prelude::*;

#[allow(dead_code)]
fn main() {
    let window = Window::new("Abstract Waves Studio").size(Size::new(1440.0, 880.0));
    if let Err(e) = App::new().window_with(window, studio::studio).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
