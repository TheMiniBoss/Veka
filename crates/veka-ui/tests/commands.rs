//! The menus of the app: `.commands`, `CommandMenu`, `CommandGroup`, the menu bar as data and `MenuBar`.

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::menu::{MenuItem, MenuRole, StandardCommand};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(700.0, 500.0), 1.0);
    settle(&mut s);
    s
}

fn settle(s: &mut Surface) {
    for _ in 0..5 {
        s.frame();
    }
}

fn shown(s: &Surface, t: &str) -> Option<Rect> {
    let texts = s.texts();
    let rects = s.rects_of("Text");
    texts
        .iter()
        .zip(rects)
        .find(|(x, r)| *x == t && r.width() > 0.0 && r.height() > 0.0)
        .map(|(_, r)| r)
}

/// A line of an open menu.
fn in_menu(s: &Surface, t: &str) -> bool {
    let menus = s.rects_of("Menu");
    s.texts().iter().zip(s.rects_of("Text")).any(|(x, r)| {
        x == t
            && menus
                .iter()
                .any(|m| m.width() > 0.0 && m.height() > 0.0 && m.contains(r.center()))
    })
}

fn click(s: &mut Surface, t: &str) {
    let r = shown(s, t).unwrap_or_else(|| panic!("{t} in {:?}", s.texts()));
    for down in [true, false] {
        let position = r.center();
        s.handle(if down {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            }
        } else {
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
            }
        });
    }
    settle(s);
}

fn hover(s: &mut Surface, t: &str) {
    let r = shown(s, t).unwrap_or_else(|| panic!("{t} in {:?}", s.texts()));
    s.handle(InputEvent::PointerMoved { position: r.center() });
    settle(s);
}

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key,
            modifiers,
            pressed,
            repeat: false,
        });
    }
    settle(s);
}

/// The commands of a notes app, and how many times « Count words » ran.
fn notes(body: Element) -> (Element, Rc<Cell<u32>>) {
    let count = Rc::new(Cell::new(0));
    let c = count.clone();
    let v = component(move || {
        let wrap = State::new(false);
        let c = c.clone();
        body.clone().commands(vec![
            CommandMenu(
                "Tools",
                vec![
                    Button("Count words", move || c.set(c.get() + 1))
                        .keyboard_shortcut(KeyEquivalent::Character('k'), Modifiers::COMMAND),
                    Toggle("Wrap lines", wrap),
                    Divider(),
                    Menu(
                        "Export",
                        vec![Button("PDF", || {}), Button("HTML", || {}).disabled(true)],
                    ),
                ],
            ),
            CommandGroup(
                CommandGroupPosition::After,
                CommandGroupPlacement::NewItem,
                vec![Button("New from clipboard", || {})],
            ),
            CommandGroup(
                CommandGroupPosition::Replacing,
                CommandGroupPlacement::Help,
                vec![Button("Guide", || {})],
            ),
        ])
    });
    (v, count)
}

fn titles(items: &[MenuItem]) -> Vec<String> {
    items
        .iter()
        .map(|i| match i {
            MenuItem::Action { title, .. } | MenuItem::Submenu { title, .. } | MenuItem::Header(title) => {
                title.clone()
            }
            MenuItem::Separator => "-".into(),
        })
        .collect()
}

fn id_of(items: &[MenuItem], t: &str) -> u32 {
    items
        .iter()
        .find_map(|i| match i {
            MenuItem::Action { id, title, .. } if title == t => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{t} in {:?}", titles(items)))
}

#[test]
fn la_barre_de_menus_de_windows_et_du_mac() {
    set_app_name("Notes");
    let (v, _) = notes(Text("Body"));
    let mut s = surface(v);
    let win = s.menu_bar_for(false);
    let names: Vec<&str> = win.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(names, ["File", "Edit", "Tools", "Help"]);
    assert_eq!(titles(&win.menus[0].items), ["New from clipboard", "-", "Exit"]);
    assert_eq!(
        titles(&win.menus[1].items),
        [
            "Undo",
            "Redo",
            "-",
            "Cut",
            "Copy",
            "Paste",
            "Delete",
            "Select All"
        ]
    );
    assert_eq!(
        titles(&win.menus[2].items),
        ["Count words", "Wrap lines", "-", "Export"]
    );
    assert_eq!(titles(&win.menus[3].items), ["Guide"]);
    assert_eq!(win.menus[2].role, MenuRole::Custom);
    match &win.menus[2].items[0] {
        MenuItem::Action {
            shortcut, standard, ..
        } => {
            assert_eq!(
                *shortcut,
                Some((KeyEquivalent::Character('k'), Modifiers::COMMAND))
            );
            assert_eq!(*standard, None);
        }
        other => panic!("{other:?}"),
    }
    match &win.menus[2].items[3] {
        MenuItem::Submenu { items, .. } => {
            assert!(
                matches!(&items[1], MenuItem::Action { enabled: false, .. }),
                "{items:?}"
            );
        }
        other => panic!("{other:?}"),
    }

    let mac = s.menu_bar_for(true);
    let names: Vec<&str> = mac.menus.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(
        names,
        ["Notes", "File", "Edit", "View", "Tools", "Window", "Help"]
    );
    assert_eq!(
        titles(&mac.menus[0].items),
        [
            "About Notes",
            "-",
            "Services",
            "-",
            "Hide Notes",
            "Hide Others",
            "Show All",
            "-",
            "Quit Notes"
        ]
    );
    assert!(matches!(
        &mac.menus[0].items[8],
        MenuItem::Action {
            standard: Some(StandardCommand::Quit),
            ..
        }
    ));
    assert!(mac.to_json().contains("\"title\":\"Count words\""));
}

#[test]
fn une_ligne_choisie_et_son_raccourci() {
    let (v, count) = notes(Text("Body"));
    let mut s = surface(v);
    let bar = s.menu_bar_for(false);
    let tools = &bar.menus[2].items;
    s.perform_menu_item(id_of(tools, "Count words"));
    assert_eq!(count.get(), 1);
    // The check is read again: the toggle is on.
    s.perform_menu_item(id_of(tools, "Wrap lines"));
    settle(&mut s);
    let bar = s.menu_bar_for(false);
    assert!(matches!(
        &bar.menus[2].items[1],
        MenuItem::Action {
            checked: Some(true),
            ..
        }
    ));
    // Its shortcut works without a menu bar on screen.
    key(&mut s, KeyEquivalent::Character('k'), Modifiers::COMMAND);
    assert_eq!(count.get(), 2);
    // « Exit » goes to the host.
    let exit = id_of(&bar.menus[0].items, "Exit");
    s.perform_menu_item(exit);
    assert_eq!(s.take_app_commands(), [StandardCommand::Quit]);
}

#[test]
fn les_commandes_du_systeme_vont_a_la_fenetre_et_au_champ() {
    let field: Rc<std::cell::RefCell<Option<State<String>>>> = Rc::default();
    let f = field.clone();
    let v = component(move || {
        let value = State::new("abc".to_string());
        *f.borrow_mut() = Some(value);
        TextField("Name", value).commands(vec![])
    });
    let mut s = surface(v);
    let mac = s.menu_bar_for(true);
    let window = mac.menus.iter().find(|m| m.role == MenuRole::Window).unwrap();
    s.perform_menu_item(id_of(&window.items, "Minimize"));
    assert_eq!(s.take_window_actions(), [WindowAction::Minimize]);
    // « Select All » then « Delete » go to the field with the focus.
    let at = s.rects_of("TextField")[0];
    for down in [true, false] {
        let position = at.center();
        s.handle(if down {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            }
        } else {
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
            }
        });
    }
    settle(&mut s);
    let bar = s.menu_bar_for(false);
    let edit = &bar.menus.iter().find(|m| m.role == MenuRole::Edit).unwrap().items;
    s.perform_menu_item(id_of(edit, "Select All"));
    s.perform_menu_item(id_of(edit, "Delete"));
    settle(&mut s);
    assert_eq!(field.borrow().unwrap().get(), "");
}

#[test]
fn la_barre_dessinee_par_veka() {
    let (v, count) = notes(VStack![MenuBarWith(false), Text("Body"), Spacer()].into_element());
    let mut s = surface(v);
    for t in ["File", "Edit", "Tools", "Help"] {
        assert!(shown(&s, t).is_some(), "{t} in {:?}", s.texts());
    }
    assert!(!in_menu(&s, "Count words"), "closed");
    click(&mut s, "Tools");
    assert!(in_menu(&s, "Count words"), "open");
    let line = shown(&s, "Count words").unwrap();
    assert!(line.y() > shown(&s, "Tools").unwrap().max_y() - 1.0);
    // The pointer over another title opens that menu.
    hover(&mut s, "Help");
    assert!(in_menu(&s, "Guide"), "{:?}", s.texts());
    assert!(!in_menu(&s, "Count words"));
    hover(&mut s, "Tools");
    click(&mut s, "Count words");
    assert_eq!(count.get(), 1);
    assert!(!in_menu(&s, "Count words"), "closed after the choice");
    // Alt + T opens Tools; → goes to Help; Escape closes.
    key(&mut s, KeyEquivalent::Character('t'), Modifiers::ALT);
    assert!(in_menu(&s, "Count words"));
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::NONE);
    assert!(in_menu(&s, "Guide"));
    key(&mut s, KeyEquivalent::Escape, Modifiers::NONE);
    assert!(!in_menu(&s, "Guide"));
    // The shortcut of a line works with the bar closed, once.
    key(&mut s, KeyEquivalent::Character('k'), Modifiers::COMMAND);
    assert_eq!(count.get(), 2);
}

#[test]
fn a_long_menu_of_the_bar_stays_in_the_window_and_scrolls() {
    let chosen = Rc::new(Cell::new(0));
    let c = chosen.clone();
    let lines = (0..40)
        .map(|i| {
            let c = c.clone();
            Button(format!("Line {i}"), move || c.set(i))
        })
        .collect();
    let body = VStack![MenuBarWith(false), Text("Body"), Spacer()].into_element();
    let mut s = surface(body.commands(vec![CommandMenu("Lines", lines)]));
    click(&mut s, "Lines");
    let menu = *s.rects_of("Menu").iter().find(|r| r.width() > 0.0).unwrap();
    assert!(menu.y() >= shown(&s, "Lines").unwrap().max_y(), "under its title");
    assert!(menu.max_y() <= 500.0, "{menu:?}");
    assert!(!in_menu(&s, "Line 39"));
    s.handle(InputEvent::Scroll {
        position: menu.center(),
        delta: Vector::new(0.0, 5000.0),
        phase: ScrollPhase::Wheel,
    });
    for i in 1..=60 {
        s.frame_at(veka_foundation::Instant::from_nanos(i * 1_000_000_000 / 60));
    }
    assert!(in_menu(&s, "Line 39"));
    click(&mut s, "Line 39");
    assert_eq!(chosen.get(), 39);
}

#[test]
fn la_barre_de_titre_de_windows_montre_les_menus() {
    let (v, _) = notes(
        VStack![
            TitleBarWith("Notes", TitleBarStyle::Windows),
            Text("Body"),
            Spacer()
        ]
        .into_element(),
    );
    let s = surface(v);
    let file = shown(&s, "File").expect("menus in the title bar");
    let title = shown(&s, "Notes").unwrap();
    assert!(file.max_x() < title.x(), "{file:?} {title:?}");
    assert!(file.max_y() <= 32.0);
}
