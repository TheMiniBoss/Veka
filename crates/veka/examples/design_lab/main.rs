//! Design Lab: the controls of Veka, one at a time, to test them one by one. Pick a control on the left
//! (or Previous / Next), choose the look (Abstract Waves, Classic, or both side by side), the background,
//! the tint, and whether it is disabled; the list at the bottom says what to check.
//! `cargo run --example design_lab`.

mod lab;

use veka::prelude::*;

#[allow(dead_code)]
fn main() {
    let window = Window::new("Veka Design Lab").size(Size::new(1100.0, 720.0));
    if let Err(e) = App::new().window_with(window, lab::lab).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
