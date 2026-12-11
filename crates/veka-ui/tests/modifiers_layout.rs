//! The small layout modifiers (SwiftUI plan, lot 1): `.overlay`, `.background_view`, `.mask`,
//! `.fixed_size`, `.layout_priority`, `.position`, `.z_index` and `.frame_alignment`.

use std::cell::Cell;
use std::rc::Rc;

use veka_graphics::{BlendMode, DrawCommand};
use veka_ui::prelude::*;
use veka_ui::views::Alignment2D;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn near(a: Rect, x: f32, y: f32, w: f32, h: f32) -> bool {
    (a.x() - x).abs() < 0.5
        && (a.y() - y).abs() < 0.5
        && (a.width() - w).abs() < 0.5
        && (a.height() - h).abs() < 0.5
}

#[test]
fn overlay_se_pose_sur_la_vue_a_sa_taille() {
    let s = surface(
        VStack![
            Rectangle()
                .frame(100, 50)
                .overlay_aligned(Alignment2D::TOP_TRAILING, Circle().frame(10, 10)),
            Spacer(),
        ]
        .padding(20),
        300.0,
        300.0,
    );
    let o = s.rects_of("overlay")[0];
    assert!(
        (o.width() - 100.0).abs() < 0.5 && (o.height() - 50.0).abs() < 0.5,
        "{o:?}"
    );
    let c = s.rects_of("Circle")[0];
    assert!(near(c, o.max_x() - 10.0, o.y(), 10.0, 10.0), "{c:?} dans {o:?}");
}

#[test]
fn background_view_est_dessine_derriere_et_a_la_taille() {
    let mut s = surface(
        VStack![
            Text("Hello")
                .padding(10)
                .background_view(RoundedRectangle(4).fill(Color::Blue)),
            Spacer(),
        ],
        300.0,
        300.0,
    );
    let b = s.rects_of("background")[0];
    let r = s.rects_of("RoundedRectangle")[0];
    assert!(near(r, b.x(), b.y(), b.width(), b.height()), "{r:?} / {b:?}");
    let list = s.frame();
    let fill = list
        .commands
        .iter()
        .position(|c| matches!(c, DrawCommand::FillShape { .. }))
        .unwrap();
    let glyphs = list
        .commands
        .iter()
        .position(|c| matches!(c, DrawCommand::Glyphs(_)))
        .unwrap();
    assert!(fill < glyphs, "le fond avant le texte");
}

#[test]
fn un_masque_isole_la_vue_et_garde_sa_forme() {
    let mut s = surface(
        VStack![Rectangle().frame(100, 100).mask(Circle()), Spacer()],
        300.0,
        300.0,
    );
    let list = s.frame();
    let modes: Vec<BlendMode> = list
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::PushGroup { blend, .. } => Some(*blend),
            _ => None,
        })
        .collect();
    // The view in a group of its own, and the mask in a "destination in" group inside it.
    assert!(
        modes.ends_with(&[BlendMode::Normal, BlendMode::DestinationIn]),
        "{modes:?}"
    );
    // The mask gets the view's size.
    let c = s.rects_of("Circle")[0];
    assert!((c.width() - 100.0).abs() < 0.5, "{c:?}");
}

#[test]
fn fixed_size_garde_le_texte_sur_une_ligne() {
    let long = "A sentence long enough to wrap";
    let s = surface(
        VStack![
            Text(long).frame_width(60),
            Text(long).fixed_size().frame_width(60),
            Spacer(),
        ],
        400.0,
        300.0,
    );
    let t = s.rects_of("Text");
    assert!(t[0].height() > t[1].height() + 5.0, "{t:?}");
    assert!(t[1].width() > 100.0, "{t:?}");
}

#[test]
fn la_priorite_donne_la_place_d_abord() {
    let s = surface(
        HStack![
            Text("first label that is long"),
            Text("second label that is long").layout_priority(1.0),
        ]
        .frame_width(260),
        400.0,
        300.0,
    );
    let t = s.rects_of("Text");
    // The priority view keeps its ideal width (one line); the other gets what is left.
    let ideal = surface(Text("second label that is long").fixed_size(), 400.0, 300.0).rects_of("Text")[0];
    assert!((t[1].width() - ideal.width()).abs() < 1.0, "{t:?} / {ideal:?}");
    assert!(t[0].width() < t[1].width(), "{t:?}");
}

#[test]
fn position_place_le_centre() {
    let s = surface(
        Rectangle().frame(20, 20).position(50.0, 30.0).frame(200, 100),
        200.0,
        100.0,
    );
    let r = s.rects_of("Rectangle")[0];
    assert!(near(r, 40.0, 20.0, 20.0, 20.0), "{r:?}");
}

#[test]
fn frame_alignment_place_le_contenu() {
    let s = surface(
        Rectangle()
            .frame(10, 10)
            .frame(100, 100)
            .frame_alignment(Alignment2D::BOTTOM_TRAILING),
        100.0,
        100.0,
    );
    let r = s.rects_of("Rectangle")[0];
    assert!(near(r, 90.0, 90.0, 10.0, 10.0), "{r:?}");
}

#[test]
fn z_index_dessine_dessus_et_prend_le_clic() {
    let hits = Rc::new(Cell::new((0, 0)));
    let (a, b) = (hits.clone(), hits.clone());
    let mut s = surface(
        ZStack![
            Rectangle()
                .fill(Color::Red)
                .frame(50, 50)
                .on_tap(move || a.set((a.get().0 + 1, a.get().1)))
                .z_index(1.0),
            Rectangle()
                .fill(Color::Blue)
                .frame(50, 50)
                .on_tap(move || b.set((b.get().0, b.get().1 + 1))),
        ],
        50.0,
        50.0,
    );
    // Red (z 1) is drawn last.
    let list = s.frame();
    let fills: Vec<Paint> = list
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::FillShape { paint, .. } => Some(paint.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(fills.last(), Some(&Paint::from(Color::Red)), "{fills:?}");
    let p = Point::new(25.0, 25.0);
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
    assert_eq!(hits.get(), (1, 0));
}
