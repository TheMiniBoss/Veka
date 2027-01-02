//! The window's history of Undo and Redo (`UndoManager`): steps, groups, Redo, the Edit menu, ⌘Z, and the
//! typing of a text field that becomes one step when it loses the focus.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn undo_key(s: &mut Surface, redo: bool) {
    let m = if redo {
        Modifiers::COMMAND | Modifiers::SHIFT
    } else {
        Modifiers::COMMAND
    };
    key(s, KeyEquivalent::Character('z'), m);
}

fn type_text(s: &mut Surface, t: &str) {
    for c in t.chars() {
        s.handle(InputEvent::Char(c));
    }
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

fn click_text(s: &mut Surface, text: &str) {
    let texts = s.texts();
    let i = texts
        .iter()
        .position(|x| x == text)
        .unwrap_or_else(|| panic!("{text} in {texts:?}"));
    let p = s.rects_of("Text")[i].center();
    click(s, p);
}

#[test]
fn register_undo_redo() {
    let m = UndoManager::new();
    let value = Rc::new(Cell::new(0));
    fn set(m: &UndoManager, value: &Rc<Cell<i32>>, new: i32) {
        let old = value.replace(new);
        let (m2, v2) = (m.clone(), value.clone());
        m.register("Change", move || set(&m2, &v2, old));
    }
    set(&m, &value, 1);
    set(&m, &value, 2);
    assert!(m.can_undo());
    assert!(!m.can_redo());
    assert_eq!(m.undo_menu_title(), "Undo Change");
    assert!(m.undo());
    assert_eq!(value.get(), 1);
    assert!(m.can_redo());
    assert_eq!(m.redo_menu_title(), "Redo Change");
    assert!(m.redo());
    assert_eq!(value.get(), 2);
    assert!(m.undo() && m.undo());
    assert_eq!(value.get(), 0);
    assert!(!m.undo());
    // A new change forgets what could be redone.
    set(&m, &value, 5);
    assert!(!m.can_redo());
    assert_eq!(m.undo_menu_title(), "Undo Change");
}

#[test]
fn groups_and_levels() {
    let m = UndoManager::new();
    let log = Rc::new(std::cell::RefCell::new(Vec::new()));
    let l = log.clone();
    m.group("Move", || {
        for i in 0..3 {
            let l = l.clone();
            m.register("", move || l.borrow_mut().push(i));
        }
    });
    assert_eq!(m.undo_action_name().as_deref(), Some("Move"));
    m.undo();
    // One step, undone backwards.
    assert_eq!(*log.borrow(), vec![2, 1, 0]);
    assert!(!m.can_undo());

    m.set_levels_of_undo(2);
    for _ in 0..5 {
        m.register("Step", || {});
    }
    assert!(m.undo() && m.undo());
    assert!(!m.undo());
    m.remove_all();
    assert!(!m.can_redo());
}

#[test]
fn shared_update_undoable() {
    #[derive(Clone)]
    struct Doc {
        title: String,
    }
    let m = UndoManager::new();
    let doc = Shared::new(Doc {
        title: "Draft".into(),
    });
    m.update_undoable("Rename", &doc, |d| d.title = "Final".into());
    assert_eq!(doc.get().title, "Final");
    m.undo();
    assert_eq!(doc.get().title, "Draft");
    assert_eq!(m.redo_action_name().as_deref(), Some("Rename"));
    m.redo();
    assert_eq!(doc.get().title, "Final");
}

/// A window with a state changed by a button, undone by ⌘Z and by the Edit menu.
fn window() -> Surface {
    let mut s = Surface::new(component(|| {
        let count = State::new(0);
        let undo = Environment::undo_manager();
        VStack![
            Text(format!("Count {}", count.get())),
            Button("Add", move || count.set_undoable("Add", count.get() + 1)),
            Text(undo.undo_menu_title()),
            Text(format!("can redo {}", undo.can_redo())),
        ]
    }));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

#[test]
fn command_z_undoes_the_window() {
    let mut s = window();
    click_text(&mut s, "Add");
    click_text(&mut s, "Add");
    let t = s.texts();
    assert!(t.contains(&"Count 2".to_owned()), "{t:?}");
    // The views that read the history follow it.
    assert!(t.contains(&"Undo Add".to_owned()), "{t:?}");
    undo_key(&mut s, false);
    assert!(s.texts().contains(&"Count 1".to_owned()), "{:?}", s.texts());
    assert!(s.texts().contains(&"can redo true".to_owned()), "{:?}", s.texts());
    undo_key(&mut s, true);
    assert!(s.texts().contains(&"Count 2".to_owned()), "{:?}", s.texts());
    if !cfg!(target_os = "macos") {
        undo_key(&mut s, false);
        key(&mut s, KeyEquivalent::Character('y'), Modifiers::COMMAND);
        assert!(s.texts().contains(&"Count 2".to_owned()), "{:?}", s.texts());
    }
    assert_eq!(s.undo_manager().undo_action_name().as_deref(), Some("Add"));
}

#[test]
fn edit_menu_names_the_step() {
    use veka_foundation::menu::MenuItem;
    let mut s = Surface::new(component(|| {
        let count = State::new(0);
        VStack![Button("Add", move || count.set_undoable("Add", count.get() + 1))].commands(vec![])
    }));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let lines = |s: &mut Surface| -> Vec<(String, bool)> {
        let bar = s.menu_bar_for(true);
        let edit = bar.menus.iter().find(|m| m.title == "Edit").unwrap();
        edit.items
            .iter()
            .filter_map(|i| match i {
                MenuItem::Action { title, enabled, .. } => Some((title.clone(), *enabled)),
                _ => None,
            })
            .take(2)
            .collect()
    };
    assert_eq!(
        lines(&mut s),
        vec![("Undo".to_owned(), false), ("Redo".to_owned(), false)]
    );
    click_text(&mut s, "Add");
    assert_eq!(
        lines(&mut s),
        vec![("Undo Add".to_owned(), true), ("Redo".to_owned(), false)]
    );
    // The menu's line undoes it.
    let bar = s.menu_bar_for(true);
    let edit = bar.menus.iter().find(|m| m.title == "Edit").unwrap();
    let MenuItem::Action { id, .. } = edit.items[0] else {
        panic!()
    };
    s.perform_menu_item(id);
    s.frame();
    assert_eq!(
        lines(&mut s),
        vec![("Undo".to_owned(), false), ("Redo Add".to_owned(), true)]
    );
}

#[test]
fn typing_becomes_one_step_when_the_field_loses_the_focus() {
    let name: Rc<Cell<Option<State<String>>>> = Rc::default();
    let n = name.clone();
    let mut s = Surface::new(component(move || {
        let text = State::new(String::from("Ada"));
        n.set(Some(text));
        VStack![
            TextField("Name", text).frame_width(200),
            TextField("Other", State::new(String::new())).frame_width(200),
        ]
    }));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    let fields = s.rects_of("TextField");
    click(&mut s, fields[0].center());
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    type_text(&mut s, " L");
    assert_eq!(name.get().unwrap().get(), "Ada L");
    // While it has the focus, the field undoes its own typing.
    assert!(!s.undo_manager().can_undo());
    // Another field takes the focus: the typing is one step of the window.
    click(&mut s, fields[1].center());
    s.frame();
    assert_eq!(s.undo_manager().undo_action_name().as_deref(), Some("Typing"));
    undo_key(&mut s, false);
    assert_eq!(name.get().unwrap().get(), "Ada");
    undo_key(&mut s, true);
    assert_eq!(name.get().unwrap().get(), "Ada L");
}

#[test]
fn a_part_of_the_window_has_its_own_history() {
    let doc = UndoManager::new();
    let d = doc.clone();
    let mut s = Surface::new(component(move || {
        let count = State::new(0);
        VStack![
            Text(format!("Count {}", count.get())),
            Button("Add", move || count.set_undoable("Add", count.get() + 1)),
        ]
        .undo_manager(d.clone())
    }));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    click_text(&mut s, "Add");
    assert!(doc.can_undo());
    assert!(!s.undo_manager().can_undo());
}

#[test]
fn the_changes_of_one_click_are_one_step() {
    let mut s = Surface::new(component(|| {
        let a = State::new(0);
        let b = State::new(0);
        VStack![
            Text(format!("{} {}", a.get(), b.get())),
            Button("Both", move || {
                a.set_undoable("Both", 1);
                b.set_undoable("", 2);
            }),
        ]
    }));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    click_text(&mut s, "Both");
    assert!(s.texts().contains(&"1 2".to_owned()), "{:?}", s.texts());
    assert_eq!(s.undo_manager().undo_action_name().as_deref(), Some("Both"));
    undo_key(&mut s, false);
    assert!(s.texts().contains(&"0 0".to_owned()), "{:?}", s.texts());
    assert!(!s.undo_manager().can_undo());
    undo_key(&mut s, true);
    assert!(s.texts().contains(&"1 2".to_owned()), "{:?}", s.texts());
}

/// Seen on a real Mac: type « ab », save, type « c », Undo emptied the field.
#[test]
fn saving_ends_the_run_of_typing() {
    let text = Rc::new(std::cell::RefCell::new(String::new()));
    let (get, set) = (text.clone(), text.clone());
    let bind = Bind::new(move || get.borrow().clone(), move |v| *set.borrow_mut() = v);
    let mut s = Surface::new(component(move || TextField("Name", bind.clone())));
    s.resize(Size::new(300.0, 100.0), 1.0);
    s.frame();
    let at = s.rects_of("TextField")[0].center();
    click(&mut s, at);
    type_text(&mut s, "ab");
    veka_ui::break_typing_coalescing();
    type_text(&mut s, "c");
    assert_eq!(*text.borrow(), "abc");
    undo_key(&mut s, false);
    assert_eq!(*text.borrow(), "ab");
    undo_key(&mut s, false);
    assert_eq!(*text.borrow(), "");
}
