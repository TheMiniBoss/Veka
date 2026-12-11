//! Symbols through the C API.

use veka::*;
use veka_ui::prelude::*;

#[test]
fn symbols_from_c() {
    let e = unsafe {
        let star = veka_image_system(c"star.fill".as_ptr());
        let wifi = veka_variable_value(veka_image_system(c"wifi".as_ptr()), 0.5);
        let wifi = veka_symbol_rendering_mode(wifi, VekaSymbolRenderingMode::Palette);
        let red = VekaColor {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let blue = VekaColor {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        };
        let wifi = veka_foreground_style(wifi, red, blue, blue);
        let bell = veka_symbol_variant(veka_image_system(c"bell".as_ptr()), c"circle.fill".as_ptr());
        let label = veka_label(c"Favorites".as_ptr(), c"heart".as_ptr());
        let items = [star, wifi, bell, label];
        element_from_c(veka_vstack(0.0, items.as_ptr(), items.len()))
    }
    .expect("an element");
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.rects_of("SystemImage").len(), 4);
    assert!(s.texts().iter().any(|t| t == "Favorites"));
}
