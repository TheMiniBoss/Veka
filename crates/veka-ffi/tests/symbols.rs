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

#[test]
fn symbol_effects_from_c() {
    let e = unsafe {
        let wifi = veka_symbol_effect(
            veka_image_system(c"wifi".as_ptr()),
            c"variableColor.iterative".as_ptr(),
            true,
        );
        let bell = veka_symbol_effect_value(veka_image_system(c"bell".as_ptr()), c"bounce.down".as_ptr(), 3);
        let gear = veka_symbol_effect_with(
            veka_image_system(c"gearshape".as_ptr()),
            c"rotate".as_ptr(),
            true,
            2.0,
            -1,
            0.0,
        );
        let star =
            veka_content_transition_symbol(veka_image_system(c"star".as_ptr()), c"replace.magic".as_ptr());
        let items = [wifi, bell, gear, star];
        element_from_c(veka_vstack(0.0, items.as_ptr(), items.len()))
    }
    .expect("an element");
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 300.0), 1.0);
    s.frame_at(veka_foundation::Instant::from_nanos(1_000_000_000));
    s.frame_at(veka_foundation::Instant::from_nanos(1_200_000_000));
    assert_eq!(s.rects_of("SystemImage").len(), 4);
    assert!(s.is_animating());
    // An unknown effect is refused.
    let bad = unsafe { veka_symbol_effect(veka_image_system(c"wifi".as_ptr()), c"spin".as_ptr(), true) };
    assert!(bad.is_null());
}

#[test]
fn any_weight_and_scale_from_c() {
    let e = unsafe {
        let star = veka_font_weight_value(veka_image_system(c"star".as_ptr()), 650.0);
        element_from_c(veka_image_scale(star, VekaImageScale::Large))
    }
    .expect("an element");
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 200.0), 1.0);
    s.frame();
    // `.body` (17) at the large scale.
    assert!((s.rects_of("SystemImage")[0].width() - 17.0 * 1.6).abs() < 0.01);
}

#[test]
fn variable_draw_from_c() {
    let e = unsafe {
        let star = veka_variable_value(veka_image_system(c"star".as_ptr()), 0.5);
        element_from_c(veka_symbol_variable_value_mode(
            star,
            VekaSymbolVariableValueMode::Draw,
        ))
    }
    .expect("an element");
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 200.0), 1.0);
    let strokes = s
        .frame()
        .commands
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::StrokePath { .. }))
        .count();
    // The dimmed outline under its drawn half.
    assert_eq!(strokes, 2);
}

#[test]
fn custom_symbols_from_c() {
    let dir = std::env::temp_dir().join(format!("veka-ffi-glyphs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("logo.vkglyph");
    std::fs::write(
        &file,
        "glyph \"ffi.test.logo\" {\n  layer { path \"M4 4 L20 20\" }\n}\n",
    )
    .unwrap();
    let path = std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap();
    let wrong = std::ffi::CString::new(dir.join("none.vkglyph").to_string_lossy().as_bytes()).unwrap();
    let dir_c = std::ffi::CString::new(dir.to_string_lossy().as_bytes()).unwrap();
    unsafe {
        assert_eq!(veka_symbols_register_file(path.as_ptr()), 1);
        assert_eq!(veka_symbols_register_file(wrong.as_ptr()), -1);
        assert_eq!(veka_symbols_register_dir(dir_c.as_ptr()), 1);
    }
    let _ = std::fs::remove_dir_all(&dir);
    let e = unsafe { element_from_c(veka_image_symbol(c"ffi.test.logo".as_ptr())) }.expect("an element");
    let mut s = Surface::new(e);
    s.resize(Size::new(200.0, 200.0), 1.0);
    let strokes = s
        .frame()
        .commands
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::StrokePath { .. }))
        .count();
    assert_eq!(strokes, 1);
}
