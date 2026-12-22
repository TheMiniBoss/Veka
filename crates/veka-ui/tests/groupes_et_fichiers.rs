//! `ControlGroup`, `.file_importer` and `.file_exporter`.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{ContentType, FileDialogRequest, InputEvent, PointerButton, take_file_dialog_requests};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

#[test]
fn a_control_group_puts_its_buttons_side_by_side_in_one_frame() {
    let taps = Rc::new(RefCell::new(Vec::new()));
    let (a, b) = (taps.clone(), taps.clone());
    let mut s = surface(ControlGroup(vec![
        Button("Back", move || a.borrow_mut().push("back")),
        Button("Forward", move || b.borrow_mut().push("forward")),
    ]));
    let group = s.rects_of("ControlGroup")[0];
    let buttons = s.rects_of("Button");
    assert_eq!(buttons.len(), 2);
    // Side by side, a line apart, as high as the group.
    assert!((buttons[1].x() - buttons[0].max_x() - 1.0).abs() < 0.01);
    assert_eq!(buttons[0].height(), group.height());
    click(&mut s, buttons[1].center());
    click(&mut s, buttons[0].center());
    assert_eq!(*taps.borrow(), ["forward", "back"]);
    // The palette keeps them apart, without a frame.
    let s = surface(
        ControlGroup(vec![Button("A", || {}), Button("B", || {})])
            .control_group_style(ControlGroupStyle::Palette),
    );
    let b = s.rects_of("Button");
    assert!(b[1].x() - b[0].max_x() > 3.0);
}

#[test]
fn in_a_menu_of_the_system_its_buttons_become_lines() {
    let specs = vec![veka_ui::views::MenuSpec {
        title: "View".into(),
        role: veka_foundation::menu::MenuRole::View,
        items: vec![
            ControlGroup(vec![Button("Zoom Out", || {}), Button("Zoom In", || {})]),
            Button("Actual Size", || {}),
        ],
    }];
    let (bar, _) = veka_ui::views::menu_bar_model(specs);
    let titles: Vec<String> = bar.menus[0]
        .items
        .iter()
        .filter_map(|i| match i {
            veka_foundation::menu::MenuItem::Action { title, .. } => Some(title.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(titles, ["Zoom Out", "Zoom In", "Actual Size"]);
}

/// A view with a button that shows the dialog, and its state.
fn importer(multiple: bool, got: Rc<RefCell<Vec<PathBuf>>>) -> (Surface, Rc<Cell<Option<State<bool>>>>) {
    let cell: Rc<Cell<Option<State<bool>>>> = Rc::new(Cell::new(None));
    let c = cell.clone();
    let s = surface(component(move || {
        let show = State::new(false);
        c.set(Some(show));
        let got = got.clone();
        Button("Import", move || show.set(true)).file_importer(
            show,
            vec![ContentType::new("PNG", &["png"])],
            multiple,
            move |r| got.borrow_mut().extend(r.unwrap()),
        )
    }));
    (s, cell)
}

#[test]
fn the_importer_asks_once_and_gives_the_chosen_files() {
    take_file_dialog_requests();
    let got = Rc::new(RefCell::new(Vec::new()));
    let (mut s, show) = importer(true, got.clone());
    assert!(take_file_dialog_requests().is_empty());
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    s.frame();
    let mut requests = take_file_dialog_requests();
    assert_eq!(requests.len(), 1, "asked once, not at each frame");
    let FileDialogRequest::Import(r) = requests.pop().unwrap() else {
        panic!()
    };
    assert!(r.multiple);
    assert_eq!(r.extensions(), ["png"]);
    r.complete(vec![PathBuf::from("/tmp/a.png"), PathBuf::from("/tmp/b.png")]);
    s.frame();
    assert_eq!(got.borrow().len(), 2);
    assert!(!show.get().unwrap().get(), "the state goes back to false");
    // Again, then cancelled: nothing is called.
    click(&mut s, b.center());
    let FileDialogRequest::Import(r) = take_file_dialog_requests().pop().unwrap() else {
        panic!()
    };
    r.complete(Vec::new());
    s.frame();
    assert_eq!(got.borrow().len(), 2);
    assert!(!show.get().unwrap().get());
}

#[test]
fn the_exporter_writes_the_bytes_where_the_user_chose() {
    take_file_dialog_requests();
    let written = Rc::new(RefCell::new(None));
    let w = written.clone();
    let mut s = surface(component(move || {
        let show = State::new(false);
        let w = w.clone();
        Button("Export", move || show.set(true)).file_exporter_bytes(
            show,
            || Ok(b"hello".to_vec()),
            ContentType::plain_text(),
            "notes.txt",
            move |r| *w.borrow_mut() = Some(r),
        )
    }));
    let b = s.rects_of("Button")[0];
    click(&mut s, b.center());
    let FileDialogRequest::Export(r) = take_file_dialog_requests().pop().unwrap() else {
        panic!()
    };
    assert_eq!(r.default_name, "notes.txt");
    let path = std::env::temp_dir().join(format!("veka-export-{}.txt", std::process::id()));
    r.complete(Some(path.clone()));
    assert_eq!(written.borrow().clone(), Some(Ok(path.clone())));
    assert_eq!(std::fs::read(&path).unwrap(), b"hello");
    let _ = std::fs::remove_file(path);
}
