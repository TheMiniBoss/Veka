//! `Canvas` : ce qu'il dessine arrive dans la liste, à sa place, avec ses transformations.

use std::cell::Cell;
use std::rc::Rc;

use veka_graphics::DrawCommand;
use veka_graphics::foundation::Transform2D;
use veka_ui::prelude::*;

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
