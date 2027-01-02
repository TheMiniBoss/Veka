//! The `.vk` examples: `cargo run --example vk -- counter` (or `colora`, `anima`, `canvas`, `fireworks`, `backdrop`,
//! `blend_modes`, `keyboard`, `windows`, `curve_editor`…).
//!
//! Change the file `examples/vk/<name>.vk` while the window is open: it updates when the file is saved,
//! without losing its states. An error shows in a red banner.

use veka::prelude::*;

fn main() {
    let name = std::env::args().nth(1).unwrap_or_else(|| "counter".into());
    let (view, size) = match name.as_str() {
        "counter" => ("Counter", Size::new(480.0, 320.0)),
        "colora" => ("Colora", Size::new(680.0, 520.0)),
        "anima" => ("Anima", Size::new(860.0, 720.0)),
        "fireworks" => ("Fireworks", Size::new(640.0, 200.0)),
        "backdrop" => ("Backdrop", Size::new(720.0, 420.0)),
        "blend_modes" => ("BlendModes", Size::new(980.0, 600.0)),
        "keyboard" => ("KeyboardDemo", Size::new(560.0, 360.0)),
        "sign_up_form" => ("SignUpForm", Size::new(420.0, 520.0)),
        "contacts" => ("Contacts", Size::new(420.0, 640.0)),
        "controls" => ("Controls", Size::new(520.0, 520.0)),
        "windows" => ("Windows", Size::new(460.0, 260.0)),
        "panels" => ("Panels", Size::new(980.0, 600.0)),
        "sheets" => ("Sheets", Size::new(640.0, 420.0)),
        "images" => ("Images", Size::new(760.0, 360.0)),
        "menus" => ("Menus", Size::new(560.0, 360.0)),
        "overflow" => ("Overflow", Size::new(900.0, 420.0)),
        "files" => ("Files", Size::new(640.0, 560.0)),
        "abstract_waves" => ("AbstractWaves", Size::new(760.0, 565.0)),
        "abstract_waves_custom" => ("AbstractWavesCustom", Size::new(720.0, 600.0)),
        "canvas" => ("CurveSample", Size::new(520.0, 520.0)),
        "curve_editor" => ("CurveEditor", Size::new(900.0, 600.0)),
        "inspector" => ("Inspector", Size::new(560.0, 640.0)),
        "symbols" => ("Symbols", Size::new(700.0, 660.0)),
        "symbol_effects" => ("SymbolEffects", Size::new(560.0, 460.0)),
        _ => {
            eprintln!(
                "Veka: unknown example `{name}` (counter, colora, anima, fireworks, backdrop, blend_modes, keyboard, sign_up_form, contacts, controls, windows, panels, menus, overflow, sheets, images, abstract_waves, abstract_waves_custom, canvas, curve_editor, inspector, symbols, symbol_effects)"
            );
            std::process::exit(2);
        }
    };
    let path = format!("{}/examples/vk/{name}.vk", env!("CARGO_MANIFEST_DIR"));
    let window = Window::new(format!("{view} (.vk)")).size(size);
    if let Err(e) = App::new().window_vk_with(window, path, view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
