use veka_graphics::{BackdropEffect, CornerRadii, DrawCommand, MaterialKind, Shape};
use veka_lang::Program;
use veka_ui::prelude::*;

#[test]
fn inherited_metrics_and_explicit_numbers() {
    let theme = Theme::new("child")
        .parent(
            Theme::new("base")
                .metric("spacing.small", 21.)
                .metric("spacing.medium", 15.),
        )
        .metric("spacing.medium", 9.);
    let row = || Rectangle().frame(20, 10);
    for (view, gap) in [
        (VStack![row(), row()], 21.),
        (VStack![spacing:Spacing::Medium;row(),row()], 9.),
        (VStack![spacing:8;row(),row()], 8.),
    ] {
        let mut s = Surface::new(view.padding(Spacing::Medium).theme(theme.clone()));
        s.resize(Size::new(200., 200.), 1.);
        s.frame();
        let rows = s.rects_of("Rectangle");
        assert_eq!(rows[1].y() - rows[0].y(), 10. + gap);
        assert_eq!(s.rects_of("padding")[0].width(), 38.);
    }
}

#[test]
fn vk_resolves_local_tokens_at_layout_and_paint() {
    let p = Program::new(
        r#"theme Compact {
 spacing.small: 17
 spacing.medium: 6
 radius.large: 13
 material.thin: 0.41
 Danger: #FF0000
 }
 view Vue {
 VStack(spacing: .small) {
 Rectangle().fill(.danger).frame(width: 80, height: 40).cornerRadius(.concentric).padding(.medium).cornerRadius(.large)
 RoundedRectangle(cornerRadius: .small).fill(.warning).frame(width: 80, height: 40)
 Text("123").numeric().foregroundStyle(.success).material(.thin).animation(.quick, value: 1)
 }.theme(Compact)
 }"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400., 400.), 1.);
    s.frame();
    let a = s.rects_of("Rectangle")[0];
    let b = s.rects_of("RoundedRectangle")[0];
    assert_eq!(b.y() - a.y() - a.height(), 23.);
    assert!(s.draw_list().commands.iter().any(|cmd| {
        matches!(cmd, DrawCommand::Backdrop { effect: BackdropEffect::Material(m), .. }
                if matches!(&m.kind, MaterialKind::AbstractWaves(w) if (w.tuning.veil - 0.41).abs() < 0.001))
    }));
    for radius in [13., 7.] {
        assert!(s.draw_list().commands.iter().any(|cmd| {
            matches!(cmd, DrawCommand::PushClip { shape: Shape::RoundedRectangle(r), .. }
                if *r == CornerRadii::all(radius))
        }));
    }
    assert!(s.draw_list().commands.iter().any(
        |cmd| matches!(cmd, DrawCommand::FillShape{paint:Paint::Solid(c),..} if *c==Color::rgb(1.,0.,0.))
    ));
}

#[test]
fn tokens_are_contextual() {
    for modifier in ["padding(.quick)", "cornerRadius(.xxl)", "frame(width: .medium)"] {
        let p = Program::new(&format!("view Vue {{ Rectangle().{modifier} }}"));
        assert!(!p.errors().is_empty(), "{modifier}");
    }
}

#[test]
fn foundations_example_builds() {
    let docs = include_str!("../../../Docs/guidelines/README.md");
    let source = docs.split("```vk").nth(1).unwrap().split("```").next().unwrap();
    let program = Program::new(source);
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut surface = Surface::new(program.view("Receipt"));
    surface.resize(Size::new(300.0, 200.0), 1.0);
    surface.frame();
    assert_eq!(surface.rects_of("Text").len(), 2);
}

/// The waves of the surfaces a view draws.
fn waves(body: &str) -> Vec<(Shape, veka_graphics::AbstractWavesMaterial)> {
    let p = Program::new(&format!("view Vue {{ {body} }}"));
    assert!(p.errors().is_empty(), "{body}: {:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(200., 200.), 1.);
    s.frame();
    let of = |c: &DrawCommand| match c {
        DrawCommand::Backdrop {
            shape,
            effect: BackdropEffect::Material(m),
            ..
        } => match &m.kind {
            MaterialKind::AbstractWaves(w) => Some((*shape, *w)),
            _ => None,
        },
        _ => None,
    };
    s.draw_list().commands.iter().filter_map(of).collect()
}

#[test]
fn the_levels_of_the_blurred_material_cover_more_and_more() {
    let mut last = (0.0, 0.0);
    for level in ["ultraThin", "thin", "regular", "thick", "ultraThick"] {
        let m = waves(&format!("Text(\"A\").material(.{level})"));
        let [(_, w)] = m.as_slice() else {
            panic!("{level}: {m:?}")
        };
        // Neutral, still, and seen only by what it bends.
        assert_eq!(
            (w.chroma, w.speed, w.tuning.fold_light),
            (0.0, 0.0, 0.0),
            "{level}"
        );
        assert!(w.blur > last.0 && w.tuning.veil > last.1, "{level}: {last:?}");
        last = (w.blur, w.tuning.veil);
        // As SwiftUI writes it: the same material, square, or in a shape.
        let b = waves(&format!("Text(\"A\").background(.{level}Material)"));
        assert_eq!((b[0].0, b[0].1), (Shape::Rectangle, *w), "{level}");
        let c = waves(&format!(
            "Text(\"A\").background(.{level}Material, shape: .capsule)"
        ));
        assert_eq!(c[0].0, Shape::Capsule, "{level}");
    }
}

#[test]
fn a_blurred_material_takes_settings() {
    let m = waves("Text(\"A\").material(.regular(cornerRadius: 24, blur: 3))");
    assert_eq!(m[0].0, Shape::RoundedRectangle(CornerRadii::all(24.)));
    assert_eq!(m[0].1.blur, 3.0);
}

#[test]
fn metric_families_share_colora_inheritance() {
    let parent = Theme::new("base")
        .metric("duration.quick", 0.08)
        .metric("material.thick", 0.9);
    let theme = Theme::new("child").parent(parent).metric("radius.large", 20.);
    assert_eq!(DurationToken::Quick.resolve(Some(&theme)), 0.08);
    assert_eq!(Thickness::Thick.resolve(Some(&theme)), 0.9);
    assert_eq!(Radius::Large.resolve(Some(&theme)), 20.);
    assert_eq!(Spacing::Small.resolve(Some(&theme)), 8.);
}
