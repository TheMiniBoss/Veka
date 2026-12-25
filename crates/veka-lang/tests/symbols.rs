//! Symbols in `.vk`: `Image(systemName:)`, `Label`, and their modifiers.

use veka_graphics::{BlendMode, DrawCommand};
use veka_lang::Program;
use veka_ui::prelude::*;

fn render(src: &str) -> (Surface, Vec<DrawCommand>) {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 300.0), 1.0);
    let c = s.frame().commands.clone();
    (s, c)
}

#[test]
fn image_system_name_as_in_swiftui() {
    let (s, c) = render(
        "view Vue {\n    VStack {\n        Image(systemName: \"star.fill\")\n            .font(.largeTitle)\n            .imageScale(.large)\n        Label(\"Favorites\", systemImage: \"heart\")\n    }\n}\n",
    );
    let r = s.rects_of("SystemImage");
    assert_eq!(r.len(), 2);
    assert!((r[0].width() - 34.0 * 1.6).abs() < 0.01, "{r:?}");
    assert!(s.texts().iter().any(|t| t == "Favorites"));
    assert!(c.iter().any(|c| matches!(c, DrawCommand::FillPath { .. })));
}

#[test]
fn rendering_modes_variants_and_variable_value() {
    let (_, c) = render(
        "view Vue {\n    Image(systemName: \"wifi\", variableValue: 0.3)\n        .symbolRenderingMode(.hierarchical)\n        .foregroundStyle(.blue)\n}\n",
    );
    // The two bars that the value leaves off are dimmed, in one group.
    let groups: Vec<f32> = c
        .iter()
        .filter_map(|c| match c {
            DrawCommand::PushGroup { opacity, .. } => Some(*opacity),
            _ => None,
        })
        .collect();
    assert_eq!(groups, [0.25]);
    let (_, c) = render(
        "view Vue {\n    Image(systemName: \"airplane\")\n        .symbolVariant(.circle.fill)\n        .symbolRenderingMode(.monochrome)\n}\n",
    );
    assert!(c.iter().any(|c| matches!(
        c,
        DrawCommand::PushGroup {
            blend: BlendMode::DestinationOut,
            ..
        }
    )));
    let (_, c) = render(
        "view Vue {\n    Image(systemName: \"checkmark.circle\")\n        .symbolRenderingMode(.palette)\n        .foregroundStyle(.red, .blue)\n        .symbolColorRenderingMode(.gradient)\n        .symbolVariableValueMode(.draw)\n}\n",
    );
    assert!(
        c.iter().any(|c| matches!(
            c,
            DrawCommand::StrokePath {
                paint: Paint::Linear(_),
                ..
            }
        )),
        "{c:?}"
    );
}

#[test]
fn a_wrong_parameter_is_reported() {
    let p = Program::new("view Vue {\n    Image(systemName: \"star\", size: 3)\n}\n");
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(100.0, 100.0), 1.0);
    s.frame();
    assert!(
        !p.errors().is_empty() || s.texts().iter().any(|t| t.contains("size")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn symbol_effects_as_in_swiftui() {
    let (mut s, _) = render(
        "view Vue {\n    VStack {\n        Image(systemName: \"wifi\")\n            .symbolEffect(.variableColor.iterative.reversing, repeating: true)\n        Image(systemName: \"bell\")\n            .symbolEffect(.bounce.down.byLayer, value: 3, speed: 2)\n        Image(systemName: \"gearshape\")\n            .symbolEffect(.rotate, isActive: true, repeatCount: 2, delay: 0.5)\n        Image(systemName: \"star\")\n            .contentTransition(.symbolEffect(.replace.magic))\n    }\n}\n",
    );
    s.frame_at(veka_foundation::Instant::from_nanos(1_000_000_000));
    s.frame_at(veka_foundation::Instant::from_nanos(1_300_000_000));
    assert!(s.is_animating());
    let (_, c) = render(
        "view Vue {\n    Image(systemName: \"star\")\n        .symbolEffect(.disappear, isActive: true)\n}\n",
    );
    assert!(!c.iter().any(|c| matches!(c, DrawCommand::StrokePath { .. })));
    let p = Program::new("view Vue {\n    Image(systemName: \"star\")\n        .symbolEffect(.spin)\n}\n");
    assert!(!p.errors().is_empty());
}

#[test]
fn image_symbol_draws_a_custom_symbol() {
    let logo = veka_symbols::parse_vkglyph(
        "glyph \"lang.test.logo\" {\n  layer { style .fill\n path \"M4 4 H20 V20 H4 Z\" }\n}",
    )
    .unwrap()
    .remove(0);
    veka_symbols::register_symbol(logo).unwrap();
    let (s, c) = render("view Vue {\n    Image(symbol: \"lang.test.logo\")\n        .font(.largeTitle)\n}\n");
    assert_eq!(s.rects_of("SystemImage").len(), 1);
    assert!(c.iter().any(|c| matches!(c, DrawCommand::FillPath { .. })));
}
