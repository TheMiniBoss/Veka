//! `Canvas` : ce qu'il dessine arrive dans la liste, à sa place, avec ses transformations.

use std::cell::Cell;
use std::rc::Rc;

use veka_graphics::DrawCommand;
use veka_graphics::foundation::Transform2D;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn frame(view: Element) -> (Surface, Vec<DrawCommand>) {
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 200.0), 1.0);
    let cmds = s.frame().commands.clone();
    (s, cmds)
}

#[test]
fn le_canvas_dessine_a_sa_place() {
    let taille = Rc::new(Cell::new(Size::ZERO));
    let t = taille.clone();
    let view = VStack![
        Rectangle().frame(10, 30),
        Canvas(move |ctx, size| {
            t.set(size);
            ctx.fill(Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)), Color::Red);
            ctx.scope(|ctx| {
                ctx.translate(5.0, 0.0);
                ctx.clip(Rect::new(0.0, 0.0, 50.0, 50.0));
                ctx.stroke(Path::line(Point::ZERO, Point::new(20.0, 0.0)), Token::Accent, 2.0);
            });
            ctx.draw_text("0.5", Point::new(0.0, 20.0));
        })
        .frame(120, 80)
    ];
    let (s, cmds) = frame(view);
    assert_eq!(taille.get(), Size::new(120.0, 80.0));
    assert_eq!(s.rects_of("Canvas")[0].size, Size::new(120.0, 80.0));
    // Le repère du canvas : son coin en haut à gauche.
    let at = s.rects_of("Canvas")[0].origin;
    let i = cmds
        .iter()
        .position(|c| matches!(c, DrawCommand::FillPath { .. }))
        .expect("fill");
    assert_eq!(
        cmds[i - 1],
        DrawCommand::PushTransform(Transform2D::translation(at.x, at.y))
    );
    // Le trait est dans sa portée (déplacé, découpé), et sa couleur est résolue (pas de jeton).
    let j = cmds
        .iter()
        .position(|c| matches!(c, DrawCommand::StrokePath { .. }))
        .expect("stroke");
    assert!(matches!(cmds[j - 2], DrawCommand::PushTransform(_)));
    assert!(matches!(cmds[j - 1], DrawCommand::PushClip { .. }));
    assert!(matches!(cmds[j + 1], DrawCommand::PopClip));
    assert!(matches!(cmds[j + 2], DrawCommand::PopTransform));
    let DrawCommand::StrokePath { paint, .. } = &cmds[j] else {
        unreachable!()
    };
    assert!(matches!(paint, Paint::Solid(_)), "{paint:?}");
    // Le texte : des glyphes après le trait, puis la fin du repère.
    assert!(cmds[j..].iter().any(|c| matches!(c, DrawCommand::Glyphs(_))));
}

#[test]
fn une_image_teintee_dans_un_canvas() {
    let img = ImageData::from_rgba(2, 2, vec![255; 16]).unwrap();
    let view = Canvas(move |ctx, _| {
        ctx.draw_image(&img, Rect::new(0.0, 0.0, 10.0, 10.0));
        ctx.draw_image_tinted(
            &img,
            Rect::new(10.0, 0.0, 10.0, 10.0),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            ImageFilter::Nearest,
            Color::Red,
        );
    })
    .frame(40, 40);
    let (_, cmds) = frame(view);
    let tints: Vec<_> = cmds
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Image { tint, .. } => Some(*tint),
            _ => None,
        })
        .collect();
    assert_eq!(tints, [Color::White, Color::Red]);
}

#[test]
fn un_graphique_trace_ses_series_sa_grille_et_ses_reperes() {
    let chart = Chart([10.0, 20.0, f32::NAN, 15.0, 30.0])
        .series([5.0, 6.0], Token::Orange)
        .rule(16.7, Token::Green)
        .area(true)
        .grid(2);
    assert_eq!(chart.range(), (0.0, 33.0));
    let (_, cmds) = frame(chart.into_element().frame(200, 100));
    let strokes = cmds
        .iter()
        .filter(|c| matches!(c, DrawCommand::StrokePath { .. }))
        .count();
    let fills = cmds
        .iter()
        .filter(|c| matches!(c, DrawCommand::FillPath { .. }))
        .count();
    let glyphs = cmds
        .iter()
        .filter(|c| matches!(c, DrawCommand::Glyphs(_)))
        .count();
    // 3 grid lines, 2 runs of the first series, 1 line of the second, 1 rule.
    assert_eq!(strokes, 3 + 2 + 1 + 1);
    // The area under each run of two points or more.
    assert_eq!(fills, 2);
    // The 3 grid values.
    assert!(glyphs >= 3, "{glyphs}");
    // Without labels, nothing written; a fixed range.
    let quiet = Chart([1.0, 2.0]).labels(false).y_range(0.0, 4.0);
    assert_eq!(quiet.range(), (0.0, 4.0));
    let (_, cmds) = frame(quiet.into_element().frame(200, 100));
    assert!(!cmds.iter().any(|c| matches!(c, DrawCommand::Glyphs(_))));
}

/// A canvas is a drawing: the press goes to the button that holds it, as for a shape or a text.
#[test]
fn a_canvas_in_a_button_lets_the_click_through() {
    let clicks = Rc::new(Cell::new(0));
    let c = clicks.clone();
    let fill = |ctx: &mut GraphicsContext<'_>, size: Size| {
        ctx.fill(
            Path::rect(Rect::new(0.0, 0.0, size.width, size.height)),
            Color::Red,
        );
    };
    let mut s = Surface::new(ButtonWith(Canvas(fill).frame(80, 40), move || c.set(c.get() + 1)));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    let at = s.rects_of("Canvas")[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position: at });
    s.handle(InputEvent::PointerDown { position: at, button });
    s.handle(InputEvent::PointerUp { position: at, button });
    assert_eq!(clicks.get(), 1);
}
