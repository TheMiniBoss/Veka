//! `ViewThatFits`, `OverflowStack` and the « … » menu of `.toolbar`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::views::stack;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static, w: f32, h: f32) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

type Log = Rc<RefCell<Vec<&'static str>>>;

fn buttons(log: &Log, names: &[&'static str]) -> Vec<Element> {
    names
        .iter()
        .map(|&n| {
            let l = log.clone();
            Button(n, move || l.borrow_mut().push(n))
        })
        .collect()
}

/// The buttons shown in the row (the folded ones have no size).
fn shown_buttons(s: &Surface) -> usize {
    s.rects_of("Button").iter().filter(|r| r.width() > 0.0).count()
}

fn more_button(s: &Surface) -> Option<Rect> {
    s.rects_of("Picker").into_iter().find(|r| r.width() > 0.0)
}

const NAMES: [&str; 6] = ["Cut", "Copy", "Paste", "Delete", "Duplicate", "Rename"];

#[test]
fn everything_fits_without_a_menu() {
    let log = Log::default();
    let s = surface(OverflowStack(None, buttons(&log, &NAMES)), 900.0, 100.0);
    assert_eq!(shown_buttons(&s), 6);
    assert!(more_button(&s).is_none(), "no « … » button");
    assert!(!s.texts().contains(&"…".to_string()), "no menu in the tree");
}

#[test]
fn the_items_that_do_not_fit_go_into_the_menu_from_the_end() {
    let log = Log::default();
    let mut s = surface(OverflowStack(None, buttons(&log, &NAMES)), 260.0, 300.0);
    let shown = shown_buttons(&s);
    assert!((1..6).contains(&shown), "{shown} buttons shown");
    let rects = s.rects_of("Button");
    // The first ones stay, in order.
    for (i, r) in rects.iter().enumerate() {
        assert_eq!(r.width() > 0.0, i < shown, "button {i}: {r:?}");
    }
    let more = more_button(&s).expect("a « … » button");
    assert!(more.max_x() <= 260.5, "in the window: {more:?}");
    assert!(
        more.x() >= rects[shown - 1].max_x(),
        "after the last button shown"
    );
    // The menu holds the folded ones, and runs their actions.
    click(&mut s, more.center());
    let lines = s.rects_of("MenuItem");
    assert_eq!(lines.len(), 6 - shown);
    click(&mut s, lines.last().unwrap().center());
    assert_eq!(*log.borrow(), ["Rename"]);
}

#[test]
fn the_row_follows_the_width_of_the_window() {
    let log = Log::default();
    let mut s = surface(OverflowStack(None, buttons(&log, &NAMES)), 900.0, 100.0);
    assert_eq!(shown_buttons(&s), 6);
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    let narrow = shown_buttons(&s);
    assert!(narrow < 6 && more_button(&s).is_some());
    s.resize(Size::new(900.0, 100.0), 1.0);
    s.frame();
    assert_eq!(shown_buttons(&s), 6);
    assert!(more_button(&s).is_none());
}

#[test]
fn priorities_choose_what_goes_first() {
    let log = Log::default();
    let mut items = buttons(&log, &NAMES);
    // « Cut » goes first; « Rename » always stays.
    items[0] = items[0].clone().overflow_priority(-1);
    items[5] = items[5].clone().overflow_priority(OverflowPriority::Never);
    let s = surface(OverflowStack(None, items), 300.0, 100.0);
    let rects = s.rects_of("Button");
    assert_eq!(rects[0].width(), 0.0, "Cut is folded first");
    assert!(rects[5].width() > 0.0, "Rename stays");
}

#[test]
fn a_view_that_is_not_a_control_stays_in_the_row() {
    let log = Log::default();
    let mut items = vec![Text("Title")];
    items.extend(buttons(&log, &NAMES));
    let s = surface(OverflowStack(None, items), 120.0, 100.0);
    let title = s.rects_of("Text")[0];
    assert!(title.width() > 0.0, "{title:?}");
    assert_eq!(shown_buttons(&s), 0);
    assert!(more_button(&s).is_some());
}

#[test]
fn a_folded_toggle_is_a_checked_line() {
    let on = Rc::new(Cell::new(false));
    let (get, set) = (on.clone(), on.clone());
    let mut items = vec![Text("A long title that takes room")];
    items.push(Toggle("Grid", Bind::new(move || get.get(), move |v| set.set(v))));
    let mut s = surface(OverflowStack(None, items), 230.0, 300.0);
    let more = more_button(&s).expect("folded");
    click(&mut s, more.center());
    let line = s.rects_of("MenuItem")[0];
    click(&mut s, line.center());
    assert!(on.get());
}

#[test]
fn a_framed_control_still_folds() {
    let on = Rc::new(Cell::new(false));
    let (get, set) = (on.clone(), on.clone());
    let mut items = vec![Text("A long title that takes room")];
    items.push(Toggle("Grid", Bind::new(move || get.get(), move |v| set.set(v))).frame_width(120.0));
    let mut s = surface(OverflowStack(None, items), 230.0, 300.0);
    let more = more_button(&s).expect("folded");
    click(&mut s, more.center());
    let line = s.rects_of("MenuItem")[0];
    click(&mut s, line.center());
    assert!(on.get());
}

#[test]
fn dividers_do_not_stay_alone() {
    let log = Log::default();
    let mut items = buttons(&log, &NAMES[..2]);
    items.push(Divider());
    items.extend(buttons(&log, &NAMES[2..]));
    let s = surface(OverflowStack(None, items), 200.0, 100.0);
    let shown = shown_buttons(&s);
    let divider = s.rects_of("Divider")[0];
    if shown <= 2 {
        assert_eq!(
            divider.width(),
            0.0,
            "no divider at the end of the row: {divider:?}"
        );
    }
}

#[test]
fn the_toolbar_folds_its_buttons() {
    let n = Rc::new(Cell::new(0));
    let log = Log::default();
    let c = n.clone();
    let mut items = buttons(&log, &NAMES);
    items.push(Spacer());
    items.push(Button("Share", move || c.set(c.get() + 1)));
    let v = Text("content").toolbar(items);
    let s = surface(v, 300.0, 200.0);
    let rects = s.rects_of("Button");
    assert!(rects[6].width() > 0.0, "the trailing group folds last");
    assert!(rects[5].width() == 0.0, "the leading group folds first");
    let more = more_button(&s).expect("a « … » button");
    assert!(more.max_x() <= 300.0 && more.y() < 50.0, "{more:?}");
}

#[test]
fn view_that_fits_shows_the_first_variant_that_fits() {
    let wide = || {
        ViewThatFits(
            Axis::Horizontal,
            vec![
                Text("A very long label for the wide variant").id("long"),
                Text("Short").id("short"),
            ],
        )
    };
    let s = surface(wide(), 800.0, 100.0);
    let t = s.rects_of("Text");
    assert!(t[0].width() > 0.0 && t[1].width() == 0.0, "{t:?}");
    let s = surface(wide(), 120.0, 100.0);
    let t = s.rects_of("Text");
    assert!(t[0].width() == 0.0 && t[1].width() > 0.0, "{t:?}");
    // None fits: the last one.
    let s = surface(wide(), 10.0, 100.0);
    let t = s.rects_of("Text");
    assert!(t[1].width() > 0.0, "{t:?}");
}

#[test]
fn a_variant_not_shown_takes_no_click() {
    let log = Log::default();
    // The last variant is above the first one in the tree, and its buttons keep their size.
    let v = ViewThatFits(
        Axis::Horizontal,
        vec![
            stack(Axis::Horizontal, 8.0, buttons(&log, &["wide"])),
            stack(Axis::Vertical, 8.0, buttons(&log, &["narrow"])),
        ],
    );
    let mut s = surface(v, 400.0, 100.0);
    let shown = s.rects_of("Button")[0];
    for x in [shown.x() + 4.0, shown.center().x, shown.max_x() - 4.0] {
        click(&mut s, Point::new(x, shown.center().y));
    }
    assert_eq!(*log.borrow(), ["wide"; 3]);
}

#[test]
fn a_divider_before_a_spacer_goes_when_its_group_is_folded() {
    // As the toolbar of the example: New | Open, Save | Undo, Redo … Spacer, Help.
    let log = Log::default();
    let mut items = buttons(&log, &["New"]);
    items[0] = items[0].clone().overflow_priority(OverflowPriority::Never);
    items.push(Divider());
    items.extend(buttons(&log, &["Open", "Save"]));
    items.push(Divider());
    items.extend(buttons(&log, &["Undo", "Redo", "Duplicate"]));
    items.push(Spacer());
    items.extend(buttons(&log, &["Help"]));
    for width in [120.0, 180.0, 240.0, 300.0, 360.0, 420.0] {
        let s = surface(Text("content").toolbar(items.clone()), width, 200.0);
        let b: Vec<bool> = s.rects_of("Button").iter().map(|r| r.width() > 0.0).collect();
        let d: Vec<bool> = s.rects_of("Divider").iter().map(|r| r.width() > 0.0).collect();
        // d[0] separates New from Open/Save, d[1] Open/Save from Undo…; d[2] is under the toolbar.
        assert_eq!(d[0], b[0] && (b[1] || b[2]), "{width}: {b:?} {d:?}");
        assert_eq!(
            d[1],
            (b[1] || b[2]) && (b[3] || b[4] || b[5]),
            "{width}: {b:?} {d:?}"
        );
    }
}
