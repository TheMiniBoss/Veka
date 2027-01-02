//! Keyboard and focus (step 9), without a window: keys, Tab, `.focused`, shortcuts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn press(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: false,
        repeat: false,
    });
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

fn case(n: u32) -> Element {
    Rectangle()
        .fill(Color::Gray)
        .frame(60, 40)
        .focusable()
        .id(n as i64)
}

#[test]
fn tab_goes_from_one_view_to_the_next() {
    let mut s = surface(component(|| HStack![spacing: 10; case(1), case(2), case(3)]));
    let cases = s.rects_of("focusable");
    assert_eq!(cases.len(), 3);
    assert_eq!(s.focused_rect(), None);
    press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    assert_eq!(s.focused_rect(), Some(cases[0]));
    press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    assert_eq!(s.focused_rect(), Some(cases[1]));
    // Shift+Tab goes back, and the round loops.
    press(&mut s, KeyEquivalent::Tab, Modifiers::SHIFT);
    press(&mut s, KeyEquivalent::Tab, Modifiers::SHIFT);
    assert_eq!(s.focused_rect(), Some(cases[2]));
    // The focus ring is drawn.
    assert!(s.draw_list().to_string().contains("stroke"), "{}", s.draw_list());
}

#[test]
fn a_click_gives_and_takes_the_focus() {
    let mut s = surface(component(
        || VStack![spacing: 20; case(1), Rectangle().frame(60, 40)],
    ));
    let c = s.rects_of("focusable")[0];
    click(&mut s, c.center());
    assert_eq!(s.focused_rect(), Some(c));
    click(&mut s, Point::new(2.0, 2.0));
    assert_eq!(s.focused_rect(), None);
}

/// The ring has the shape of the view: round around a capsule, close to square around a plain view.
#[test]
fn the_focus_ring_follows_the_shape_of_the_view() {
    let ring = |view: Element| {
        let mut s = surface(view.focusable());
        press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
        let list = s.draw_list().to_string();
        list.lines()
            .find(|l| l.contains("stroke"))
            .expect("a ring")
            .to_owned()
    };
    let capsule = ring(Capsule().fill(Color::Gray).frame(120, 60).opacity(0.5));
    let rounded = ring(RoundedRectangle(20.0).fill(Color::Gray).frame(120, 60));
    let plain = ring(Rectangle().fill(Color::Gray).frame(120, 60));
    assert!(
        capsule != rounded && rounded != plain,
        "{capsule}\n{rounded}\n{plain}"
    );
}

/// The ring is for the keyboard: a click gives the focus without it, a key shows it again.
#[test]
fn the_focus_ring_waits_for_the_keyboard() {
    let mut s = surface(component(|| HStack![spacing: 20; case(1), case(2)]));
    let c = s.rects_of("focusable")[0];
    let ring = |s: &Surface| s.draw_list().to_string().contains("stroke");
    click(&mut s, c.center());
    assert_eq!(s.focused_rect(), Some(c));
    assert!(!ring(&s));
    // A shortcut is not a use of the view.
    press(&mut s, KeyEquivalent::Character('c'), Modifiers::COMMAND);
    assert!(!ring(&s));
    press(&mut s, KeyEquivalent::ArrowUp, Modifiers::NONE);
    assert!(ring(&s));
    click(&mut s, c.center());
    assert!(!ring(&s));
    press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    assert!(ring(&s));
}

#[test]
fn a_key_goes_up_to_whoever_takes_it() {
    let log = Rc::new(RefCell::new(Vec::<&str>::new()));
    let l = log.clone();
    let mut s = surface(component(move || {
        let (a, b, c) = (l.clone(), l.clone(), l.clone());
        VStack![case(1).on_key_press(KeyEquivalent::Character('x'), move |_| {
            a.borrow_mut().push("case x");
            KeyPressResult::Handled
        }),]
        .on_key_press(KeyEquivalent::Character('x'), move |_| {
            b.borrow_mut().push("pile x");
            KeyPressResult::Handled
        })
        .on_any_key_press(move |k| {
            c.borrow_mut().push(if k.key == KeyEquivalent::Enter {
                "pile entrée"
            } else {
                "pile autre"
            });
            KeyPressResult::Ignored
        })
    }));
    // Without the focus, the deepest view takes it.
    press(&mut s, KeyEquivalent::Character('x'), Modifiers::NONE);
    assert_eq!(*log.borrow(), ["case x"]);
    log.borrow_mut().clear();
    // With the focus on the cell: its key, then those of the parents.
    press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    log.borrow_mut().clear();
    press(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!(*log.borrow(), ["pile entrée"]);
}

#[test]
fn focused_binds_the_focus_to_a_state() {
    let etat: Rc<Cell<Option<State<Option<u32>>>>> = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = surface(component(move || {
        let focus = State::new(None::<u32>);
        e.set(Some(focus));
        let label = format!("focus {:?}", focus.get());
        VStack![spacing: 10;
            Text(label),
            case(1).focused_equals(focus, 1),
            case(2).focused_equals(focus, 2),
        ]
    }));
    let focus = etat.get().unwrap();
    let cases = s.rects_of("focusable");
    // The user gives the focus: the state follows.
    click(&mut s, cases[1].center());
    assert_eq!(focus.get(), Some(2));
    assert!(
        s.texts().contains(&"focus Some(2)".to_string()),
        "{:?}",
        s.texts()
    );
    // The code gives the focus: the view follows.
    focus.set(Some(1));
    s.frame();
    assert_eq!(s.focused_rect(), Some(cases[0]));
    // The code removes it.
    focus.set(None);
    s.frame();
    assert_eq!(s.focused_rect(), None);
}

#[test]
fn focused_with_a_boolean_from_the_start() {
    let s = surface(component(|| {
        let actif = State::new(true);
        VStack![spacing: 10; case(1), case(2).focused(actif)]
    }));
    let cases = s.rects_of("focusable");
    assert_eq!(s.focused_rect(), Some(cases[1]));
}

/// A `.focused` state set as a sheet opens: the field of the sheet takes the typing once it is shown.
#[test]
fn a_focused_field_of_a_sheet_takes_the_typing_as_it_opens() {
    let typed = Rc::new(RefCell::new(String::new()));
    let t = typed.clone();
    let mut s = surface(component(move || {
        let open = State::new(false);
        let focused = State::new(false);
        let name = State::new(String::new());
        *t.borrow_mut() = name.get();
        let (o, f) = (open, focused);
        Button("New", move || {
            o.set(true);
            f.set(true);
        })
        .sheet(open, TextField("Name", name).focused(focused))
    }));
    let button = s.rects_of("Button")[0];
    click(&mut s, button.center());
    s.frame();
    s.frame();
    for c in "ab".chars() {
        s.handle(InputEvent::Char(c));
        s.frame();
    }
    assert_eq!(*typed.borrow(), "ab");
}

#[test]
fn a_shortcut_triggers_the_button() {
    let n = Rc::new(Cell::new(0));
    let annule = Rc::new(Cell::new(false));
    let (n2, a2) = (n.clone(), annule.clone());
    let mut s = surface(component(move || {
        let (n3, a3) = (n2.clone(), a2.clone());
        VStack![
            Button("Enregistrer", move || n3.set(n3.get() + 1))
                .keyboard_shortcut(KeyEquivalent::Character('s'), Modifiers::COMMAND),
            Button("Annuler", move || a3.set(true)).keyboard_shortcut(KeyEquivalent::Escape, Modifiers::NONE),
        ]
    }));
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::COMMAND);
    assert_eq!(n.get(), 1);
    // Without the right modifier: nothing.
    press(&mut s, KeyEquivalent::Character('s'), Modifiers::NONE);
    assert_eq!(n.get(), 1);
    // A repeated key does not trigger the shortcut again.
    s.handle(InputEvent::Key {
        key: KeyEquivalent::Character('s'),
        modifiers: Modifiers::COMMAND,
        pressed: true,
        repeat: true,
    });
    assert_eq!(n.get(), 1);
    press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert!(annule.get());
}

/// The default button of a sheet answers Return only while the sheet is open, as those of a popover.
#[test]
fn a_closed_sheet_keeps_no_shortcut() {
    for popover in [false, true] {
        let handle: Rc<Cell<Option<State<bool>>>> = Rc::default();
        let keep = handle.clone();
        let n = Rc::new(Cell::new(0));
        let n2 = n.clone();
        let mut s = surface(component(move || {
            let open = State::new(false);
            keep.set(Some(open));
            let n3 = n2.clone();
            let content = Button("Create", move || n3.set(n3.get() + 1))
                .keyboard_shortcut(KeyEquivalent::Enter, Modifiers::NONE);
            if popover {
                Text("Projects").popover(open, content)
            } else {
                Text("Projects").sheet(open, content)
            }
        }));
        s.frame();
        let open = handle.get().unwrap();
        let matches = |s: &Surface| s.shortcut_matches(KeyEquivalent::Enter, Modifiers::NONE);
        for (now, expected) in [(false, 0), (true, 1), (false, 1)] {
            open.set(now);
            s.frame();
            s.frame();
            assert_eq!(matches(&s), now, "popover: {popover}");
            press(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
            assert_eq!(n.get(), expected, "popover: {popover}, open: {now}");
        }
    }
}

/// A field behind a sheet that holds another, their texts, and what opens the sheet.
struct BehindASheet {
    surface: Surface,
    open: State<bool>,
    behind: State<String>,
    inside: State<String>,
    /// How many times the button behind ran from its shortcut.
    ran: Rc<Cell<u32>>,
}

fn behind_a_sheet() -> BehindASheet {
    type Kept = (State<bool>, State<String>, State<String>);
    let handle: Rc<Cell<Option<Kept>>> = Rc::default();
    let keep = handle.clone();
    let ran = Rc::new(Cell::new(0));
    let ran2 = ran.clone();
    let mut surface = surface(component(move || {
        let open = State::new(false);
        let behind = State::new(String::new());
        let inside = State::new(String::new());
        keep.set(Some((open, behind, inside)));
        let ran3 = ran2.clone();
        VStack![
            TextField("Behind", behind),
            Button("Save", move || ran3.set(ran3.get() + 1))
                .keyboard_shortcut(KeyEquivalent::Enter, Modifiers::NONE)
        ]
        .sheet(
            open,
            VStack![
                TextField("Inside", inside),
                Button("Done", move || open.set(false))
            ]
            .frame(200, 120),
        )
    }));
    surface.frame();
    let (open, behind, inside) = handle.get().unwrap();
    BehindASheet {
        surface,
        open,
        behind,
        inside,
        ran,
    }
}

fn typed(s: &mut Surface, text: &str) {
    for c in text.chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
}

#[test]
fn an_open_sheet_keeps_the_keyboard() {
    let BehindASheet {
        surface: mut s,
        open,
        behind,
        inside,
        ran,
    } = behind_a_sheet();
    press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    typed(&mut s, "a");
    let field = s.focused_rect();
    assert_eq!(behind.get(), "a");

    open.set(true);
    s.frame();
    // The field behind no longer takes what is typed, nor its button its shortcut.
    typed(&mut s, "b");
    press(&mut s, KeyEquivalent::Enter, Modifiers::NONE);
    assert_eq!((behind.get().as_str(), ran.get()), ("a", 0));
    // Tab goes round in the sheet, both ways.
    let sheet = s.rects_of("Sheet")[0];
    for back in [false, true] {
        let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
        for _ in 0..5 {
            press(&mut s, KeyEquivalent::Tab, modifiers);
            let focused = s.focused_rect().unwrap();
            assert_ne!(Some(focused), field);
            assert!(sheet.contains(focused.center()));
            typed(&mut s, "c");
        }
    }
    assert_eq!(behind.get(), "a");
    assert!(inside.get().contains('c'), "{:?}", inside.get());

    // Closed, the field that had the keyboard has it again.
    open.set(false);
    s.frame();
    s.frame();
    assert_eq!(s.focused_rect(), field);
    typed(&mut s, "d");
    assert!(behind.get().contains('d'), "{:?}", behind.get());
}

#[test]
fn a_sheet_over_a_sheet_gives_the_keyboard_back_in_turn() {
    type Kept = (State<bool>, State<bool>);
    let handle: Rc<Cell<Option<Kept>>> = Rc::default();
    let keep = handle.clone();
    let mut s = surface(component(move || {
        let first = State::new(false);
        let second = State::new(false);
        keep.set(Some((first, second)));
        VStack![case(1), Text("Window")].sheet(
            first,
            VStack![case(2), Text("First"), Text("sheet")].sheet(second, HStack![case(3), Text("Second")]),
        )
    }));
    s.frame();
    let (first, second) = handle.get().unwrap();
    let tab = |s: &mut Surface| {
        press(s, KeyEquivalent::Tab, Modifiers::NONE);
        s.focused_rect().unwrap()
    };
    let one = tab(&mut s);
    first.set(true);
    s.frame();
    let two = tab(&mut s);
    second.set(true);
    s.frame();
    let three = tab(&mut s);
    assert!(one != two && two != three && one != three);
    second.set(false);
    s.frame();
    assert_eq!(s.focused_rect(), Some(two));
    // Both at once: back to the view of the window.
    second.set(true);
    s.frame();
    first.set(false);
    second.set(false);
    s.frame();
    assert_eq!(s.focused_rect(), Some(one));
}

/// A field of a sheet or popover that closed has nobody to give the keyboard back to: it lets it go.
#[test]
fn a_closed_sheet_takes_no_more_typing() {
    for popover in [false, true] {
        type Kept = (State<bool>, State<String>);
        let handle: Rc<Cell<Option<Kept>>> = Rc::default();
        let keep = handle.clone();
        let mut s = surface(component(move || {
            let open = State::new(false);
            let inside = State::new(String::new());
            keep.set(Some((open, inside)));
            let content = TextField("Inside", inside).frame(200, 60);
            if popover {
                Text("Window").popover(open, content)
            } else {
                Text("Window").sheet(open, content)
            }
        }));
        let (open, inside) = handle.get().unwrap();
        open.set(true);
        s.frame();
        press(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
        typed(&mut s, "a");
        assert_eq!(inside.get(), "a", "popover: {popover}");
        press(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
        assert!(!open.get());
        assert_eq!(s.focused_rect(), None, "popover: {popover}");
        typed(&mut s, "b");
        assert_eq!(inside.get(), "a", "popover: {popover}");
    }
}
