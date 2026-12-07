//! `Canvas { ctx, size in … }` and `Path.…` in `.vk`.

use veka_graphics::DrawCommand;
use veka_lang::Program;
use veka_ui::prelude::*;

fn commands(src: &str) -> Vec<DrawCommand> {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame().commands.clone()
}

#[test]
fn le_canvas_dessine_en_vk() {
    let c = commands(
        "view Vue {
    @State var points = [[0, 0], [50, 80], [100, 20]]
    Canvas { ctx, size in
        ctx.stroke(Path.line(from: [0, size.height / 2], to: [size.width, size.height / 2]), .gray, lineWidth: 2)
        ForEach(points) { p in
            ctx.fill(Path.circle(x: p[0], y: p[1], radius: 4), .blue)
        }
        ctx.drawLayer {
            ctx.translate(x: 10, y: 10)
            ctx.stroke(Path.polyline(points), .red, lineWidth: 1, dash: [4, 2], lineCap: .round)
        }
        if size.width > 100 {
            ctx.drawText(\"large\", x: 4, y: 4)
        }
    }
}
",
    );
    let fills = c
        .iter()
        .filter(|c| matches!(c, DrawCommand::FillPath { .. }))
        .count();
    let strokes: Vec<_> = c
        .iter()
        .filter_map(|c| match c {
            DrawCommand::StrokePath { style, .. } => Some(style.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(fills, 3, "{c:?}");
    assert_eq!(strokes.len(), 2);
    assert_eq!(strokes[0].width, 2.0);
    assert_eq!(strokes[1].dash, vec![4.0, 2.0]);
    assert_eq!(strokes[1].cap, LineCap::Round);
    assert!(c.iter().any(|c| matches!(c, DrawCommand::Glyphs { .. })), "{c:?}");
    // The `translate` of the layer stops at its end.
    let push = c
        .iter()
        .filter(|c| matches!(c, DrawCommand::PushTransform(_)))
        .count();
    let pop = c
        .iter()
        .filter(|c| matches!(c, DrawCommand::PopTransform))
        .count();
    assert_eq!(push, pop);
}

#[test]
fn un_chemin_est_une_valeur() {
    let c = commands(
        "view Vue {
    Canvas { ctx, size in
        let trou = Path.join([Path.rect(x: 0, y: 0, width: 50, height: 50), Path.circle(x: 25, y: 25, radius: 10)])
        ctx.fill(trou, .black, rule: .evenOdd)
    }
}
",
    );
    assert!(
        c.iter().any(|c| matches!(
            c,
            DrawCommand::FillPath {
                rule: FillRule::EvenOdd,
                ..
            }
        )),
        "{c:?}"
    );
}
