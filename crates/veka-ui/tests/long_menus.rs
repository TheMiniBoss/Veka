//! Menus with more lines than the window has room for: they stay in the window and scroll.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_foundation::Instant;
use veka_ui::prelude::*;
use veka_ui::views::PickerStyle;
use veka_ui::{ControlStyle, InputEvent, PointerButton};

const WINDOW: Size = Size {
    width: 400.0,
    height: 240.0,
};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(WINDOW, 1.0);
    s.frame();
    s
}

thread_local! {
    static FRAME: Cell<u64> = const { Cell::new(0) };
}

/// A second of frames.
fn settle(s: &mut Surface) {
    for _ in 0..60 {
        let n = FRAME.get() + 1;
        FRAME.set(n);
        s.frame_at(Instant::from_nanos(n * 1_000_000_000 / 60));
    }
}

fn move_to(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.frame();
}

fn click_with(s: &mut Surface, p: Point, button: PointerButton) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    click_with(s, p, PointerButton::Primary);
}

fn key(s: &mut Surface, k: KeyEquivalent) {
    s.handle(InputEvent::Key {
        key: k,
        modifiers: Modifiers::NONE,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn wheel(s: &mut Surface, position: Point, dy: f32) {
    s.handle(InputEvent::Scroll {
        position,
        delta: Vector::new(0.0, dy),
        phase: ScrollPhase::Wheel,
    });
}

/// The rectangle of the open menu, which must be in the window.
fn menu(s: &Surface) -> Rect {
    let menu = s
        .rects_of("Menu")
        .into_iter()
        .find(|r| r.width() > 0.0)
        .expect("an open menu");
    assert_in_window(menu);
    menu
}

fn assert_in_window(r: Rect) {
    assert!(r.y() >= 0.0 && r.max_y() <= WINDOW.height, "in the window: {r:?}");
}

fn assert_shown(row: Rect, menu: Rect) {
    assert!(
        row.y() >= menu.y() && row.max_y() <= menu.max_y(),
        "{row:?} shows in {menu:?}"
    );
}

fn long_picker(chosen: Rc<Cell<usize>>, style: ControlStyle) -> Element {
    let get = chosen.clone();
    let index = Bind::new(
        move || Some(get.get()),
        move |i: Option<usize>| chosen.set(i.unwrap()),
    );
    veka_ui::views::picker_element(
        String::new(),
        (0..40).map(|i| format!("Choice {i}")).collect(),
        index,
    )
    .picker_style(PickerStyle::Menu)
    .padding(20)
    .control_style(style)
}

fn actions(n: usize, log: &Rc<RefCell<Vec<usize>>>) -> Vec<Element> {
    (0..n)
        .map(|i| {
            let log = log.clone();
            Button(format!("Line {i}"), move || log.borrow_mut().push(i))
        })
        .collect()
}

#[test]
fn a_long_picker_scrolls_to_its_last_choice() {
    for style in [ControlStyle::Classic, ControlStyle::AbstractWaves] {
        let chosen = Rc::new(Cell::new(0));
        let mut s = surface(long_picker(chosen.clone(), style));
        let button = s.rects_of("Picker")[0].center();
        click(&mut s, button);
        settle(&mut s);
        let m = menu(&s);
        assert!(s.rects_of("MenuItem")[39].y() > m.max_y(), "not shown yet");
        wheel(&mut s, m.center(), 5000.0);
        settle(&mut s);
        let last = s.rects_of("MenuItem")[39];
        assert_shown(last, menu(&s));
        click(&mut s, last.center());
        assert_eq!(chosen.get(), 39);
    }
}

#[test]
fn a_long_picker_opens_on_its_current_choice() {
    let chosen = Rc::new(Cell::new(30));
    let mut s = surface(long_picker(chosen, ControlStyle::Classic));
    let button = s.rects_of("Picker")[0].center();
    for _ in 0..2 {
        click(&mut s, button);
        assert_shown(s.rects_of("MenuItem")[30], menu(&s));
        // Scrolled away and closed, it opens on the choice again.
        let at = menu(&s).center();
        wheel(&mut s, at, -5000.0);
        settle(&mut s);
        assert_shown(s.rects_of("MenuItem")[0], menu(&s));
        key(&mut s, KeyEquivalent::Escape);
    }
}

#[test]
fn the_arrows_show_the_line_they_reach() {
    let log = Rc::new(RefCell::new(Vec::new()));
    // In a page that scrolls: the page stays where it is.
    let page = VStack![Menu("File", actions(40, &log)), Spacer().frame_height(900)];
    let mut s = surface(scroll_view(ScrollAxes::VERTICAL, page).control_style(ControlStyle::Classic));
    let button = s.rects_of("Picker")[0];
    click(&mut s, button.center());
    for _ in 0..36 {
        key(&mut s, KeyEquivalent::ArrowDown);
    }
    assert_shown(s.rects_of("MenuItem")[35], menu(&s));
    assert_eq!(s.rects_of("Picker")[0], button);
    key(&mut s, KeyEquivalent::Enter);
    assert_eq!(*log.borrow(), [35]);
}

#[test]
fn the_line_under_a_still_pointer_is_highlighted_after_a_scroll() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = surface(Menu("File", actions(40, &log)).control_style(ControlStyle::Classic));
    let button = s.rects_of("Picker")[0].center();
    click(&mut s, button);
    let p = menu(&s).center();
    move_to(&mut s, p);
    wheel(&mut s, p, 300.0);
    settle(&mut s);
    let under = s
        .rects_of("MenuItem")
        .iter()
        .position(|r| r.contains(p))
        .expect("a line under the pointer");
    assert!(under > 5, "{under}");
    key(&mut s, KeyEquivalent::Enter);
    assert_eq!(*log.borrow(), [under]);
}

#[test]
fn context_menus_and_submenus_scroll_too() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = surface(
        Text("Here")
            .frame(300, 200)
            .context_menu(vec![Menu("More", actions(40, &log))])
            .control_style(ControlStyle::Classic),
    );
    click_with(&mut s, Point::new(100.0, 100.0), PointerButton::Secondary);
    let line = s.rects_of("Submenu")[0].center();
    move_to(&mut s, line);
    s.frame();
    let sub = s.rects_of("Menu")[1];
    assert_in_window(sub);
    wheel(&mut s, sub.center(), 5000.0);
    settle(&mut s);
    let last = s.rects_of("MenuItem")[39];
    assert_shown(last, sub);
    click(&mut s, last.center());
    assert_eq!(*log.borrow(), [39]);

    let mut s = surface(
        Text("Here")
            .frame(300, 200)
            .context_menu(actions(40, &log))
            .control_style(ControlStyle::Classic),
    );
    click_with(&mut s, Point::new(100.0, 100.0), PointerButton::Secondary);
    menu(&s);
}

#[test]
fn a_menu_that_fits_takes_the_wheel_and_stays_still() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let page = VStack![Menu("File", actions(3, &log)), Spacer().frame_height(900)];
    let mut s = surface(scroll_view(ScrollAxes::VERTICAL, page).control_style(ControlStyle::Classic));
    let button = s.rects_of("Picker")[0];
    click(&mut s, button.center());
    let (m, rows) = (menu(&s), s.rects_of("MenuItem"));
    wheel(&mut s, m.center(), 100.0);
    settle(&mut s);
    assert_eq!((menu(&s), s.rects_of("MenuItem")), (m, rows));
    assert_eq!(s.rects_of("Picker")[0], button);
}

#[test]
fn a_screen_reader_presses_a_line_scrolled_away() {
    use veka_ui::access::accesskit::{Action, ActionRequest, Role, TreeId};
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut s = surface(Menu("File", actions(40, &log)).control_style(ControlStyle::Classic));
    let button = s.rects_of("Picker")[0].center();
    click(&mut s, button);
    let nodes = s.accessibility_update().nodes;
    let menu = &nodes.iter().find(|(_, n)| n.role() == Role::Menu).unwrap().1;
    assert_eq!(menu.children().len(), 40, "the lines are right in the menu");
    s.perform_accessibility_action(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: menu.children()[38],
        data: None,
    });
    s.frame();
    assert_eq!(*log.borrow(), [38]);
}

#[test]
fn the_scroll_bar_is_beside_the_lines() {
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        // The width a line needs, in a menu that does not scroll.
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut widths = Vec::new();
        for n in [3, 40] {
            let mut s = surface(
                Text("Here")
                    .frame(300, 200)
                    .context_menu(
                        vec![Button("The widest line of all", || {})]
                            .into_iter()
                            .chain(actions(n, &log))
                            .collect(),
                    )
                    .layout_direction(direction)
                    .control_style(ControlStyle::Classic),
            );
            click_with(&mut s, Point::new(100.0, 100.0), PointerButton::Secondary);
            let (m, line) = (menu(&s), s.rects_of("MenuItem")[0]);
            widths.push(line.width());
            assert_eq!(line.x(), m.x() + 4.0);
            let free = m.max_x() - line.max_x();
            assert_eq!(free > 12.0, n == 40, "{free} points on the right of {n} lines");
        }
        assert!((widths[0] - widths[1]).abs() < 0.01, "no text is cut: {widths:?}");
    }
}

/// The text `t` of the button, then the one of its line in the open menu.
fn both_texts(s: &Surface, t: &str) -> (Rect, Rect) {
    let shown: Vec<Rect> = (s.texts().iter().zip(s.rects_of("Text")))
        .filter(|(x, r)| *x == t && r.width() > 0.0)
        .map(|(_, r)| r)
        .collect();
    assert_eq!(shown.len(), 2, "{t}: {shown:?}");
    (shown[0], shown[1])
}

/// As the pop-up buttons of macOS: nothing moves under the eye when the menu opens.
#[test]
fn a_picker_opens_with_its_choice_over_the_text_of_the_button() {
    for style in [ControlStyle::Classic, ControlStyle::AbstractWaves] {
        for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
            for (n, i) in [(3, 0), (5, 2), (3, 2), (40, 20)] {
                let chosen = Rc::new(Cell::new(i));
                let index = Bind::new(move || Some(chosen.get()), |_: Option<usize>| {});
                let picker = veka_ui::views::picker_element(
                    String::new(),
                    (0..n).map(|i| format!("Choice {i}")).collect(),
                    index,
                )
                .picker_style(PickerStyle::Menu);
                let mut s = surface(
                    picker
                        .frame(400, 240)
                        .control_style(style)
                        .layout_direction(direction),
                );
                let button = s.rects_of("Picker")[0];
                click(&mut s, button.center());
                settle(&mut s);
                let (text, line) = both_texts(&s, &format!("Choice {i}"));
                let what = format!("{style:?} {direction:?} {i} of {n}: {text:?} {line:?}");
                assert!((text.center().y - line.center().y).abs() < 0.6, "{what}");
                let gap = match direction {
                    LayoutDirection::RightToLeft => text.max_x() - line.max_x(),
                    _ => text.x() - line.x(),
                };
                assert!(gap.abs() < 0.6, "{what}");
                let m = menu(&s);
                assert!(
                    m.x() <= button.x() && m.max_x() >= button.max_x(),
                    "{m:?} {button:?}"
                );
            }
        }
    }
}

#[test]
fn a_picker_at_the_top_of_the_window_keeps_its_whole_menu_inside() {
    let chosen = Rc::new(Cell::new(4));
    let index = Bind::new(move || Some(chosen.get()), |_: Option<usize>| {});
    let names = (0..5).map(|i| format!("Choice {i}")).collect();
    let picker = veka_ui::views::picker_element(String::new(), names, index).picker_style(PickerStyle::Menu);
    let mut s = surface(VStack![picker, Spacer()].control_style(ControlStyle::Classic));
    let button = s.rects_of("Picker")[0].center();
    click(&mut s, button);
    let m = menu(&s);
    for line in s.rects_of("MenuItem") {
        assert_shown(line, m);
    }
}
