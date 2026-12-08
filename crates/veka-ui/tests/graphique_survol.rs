//! Step 14, PR 3: the sample of a `Chart` under the pointer, marked with its values in a tooltip.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::InputEvent;
use veka_ui::prelude::*;

fn moved(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
}

fn glyph_runs(s: &mut Surface) -> usize {
    s.frame()
        .commands
        .iter()
        .filter(|c| matches!(c, veka_graphics::DrawCommand::Glyphs(_)))
        .count()
}

#[test]
fn le_point_survole_montre_ses_valeurs() {
    let cell: Rc<Cell<Option<State<Option<usize>>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let mut s = Surface::new(component(move || {
        let sel = State::new(None::<usize>);
        c.set(Some(sel));
        Chart([10.0, 20.0, 30.0, 40.0, 50.0])
            .series([5.0, 5.0, 5.0, 5.0, 5.0], Token::Red)
            .labels(false)
            .grid(0)
            .x_selection(sel)
            .sample_label(|i| format!("Image {i}"))
            .into_element()
            .frame(400, 100)
    }));
    s.resize(Size::new(400.0, 100.0), 1.0);
    s.frame();
    let sel = cell.get().unwrap();
    let before = glyph_runs(&mut s);
    assert_eq!(before, 0);
    // The plot takes the whole width: x = 300 is the sample 3.
    moved(&mut s, Point::new(300.0, 50.0));
    assert_eq!(sel.get(), Some(3));
    // Title and two values.
    assert_eq!(glyph_runs(&mut s), 3);
    moved(&mut s, Point::new(2.0, 50.0));
    assert_eq!(sel.get(), Some(0));
    moved(&mut s, Point::new(500.0, 50.0));
    assert_eq!(sel.get(), None);
    assert_eq!(glyph_runs(&mut s), 0);
    // The app sets it.
    sel.set(Some(1));
    assert_eq!(glyph_runs(&mut s), 3);
}

#[test]
fn sans_infobulle_rien_ne_change() {
    let mut s = Surface::new(
        Chart([1.0, 2.0])
            .labels(false)
            .grid(0)
            .hover_tooltip(false)
            .into_element()
            .frame(200, 80),
    );
    s.resize(Size::new(200.0, 80.0), 1.0);
    s.frame();
    moved(&mut s, Point::new(100.0, 40.0));
    assert_eq!(glyph_runs(&mut s), 0);
}
