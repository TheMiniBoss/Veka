//! Host mode with floating windows (`floating_window`): a fake host opens, draws, moves and closes the
//! windows the views declare, and gives them their events.
//!
//! Without a GPU (not even a software one) the test stops without failing.

use veka_app::host::{Host, WindowChange};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, Point, PointerButton, Rect, Size};

/// A button opens a floating inspector; its content changes a state of the main view; a button moves it.
fn scene() -> impl View {
    let open = State::new(false);
    let count = State::new(0i64);
    let frame = State::new(Rect::new(100.0, 50.0, 300.0, 200.0));
    let main = VStack![spacing: 8;
        Button("Float", move || open.set(true)),
        Button("Right", move || frame.update(|f| f.origin.x += 100.0)),
        Text(format!("main {}", count.get())),
    ];
    if open.get() {
        main.floating_window(
            "inspector",
            "Inspector",
            frame.get(),
            VStack![
                Text(format!("count {}", count.get())),
                Button("Add", move || count.set(count.get() + 1)),
            ],
        )
        .on_move(move |f| frame.set(f))
        .on_close(move || open.set(false))
        .into_element()
    } else {
        main
    }
}

fn click(p: Point) -> [InputEvent; 3] {
    [
        InputEvent::PointerMoved { position: p },
        InputEvent::PointerDown {
            position: p,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: p,
            button: PointerButton::Primary,
        },
    ]
}

fn button(s: &mut Surface, title: &str) -> Point {
    s.rects_of("Text")
        .into_iter()
        .zip(s.texts())
        .find(|(_, t)| t == title)
        .map(|(r, _)| r.center())
        .unwrap_or_else(|| panic!("`{title}` not shown: {:?}", s.texts()))
}

#[test]
fn floating_windows_open_draw_move_and_close() {
    let mut h = match Host::headless(component(scene)) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e}");
            return;
        }
    };
    h.resize(Size::new(800.0, 600.0), 1.0);
    h.render_rgba(0.0).expect("first picture");
    assert!(h.take_window_changes().is_empty());

    // The view declares the window: the host is asked to open it, at its frame.
    let p = button(h.surface(), "Float");
    for e in click(p) {
        h.event(e);
    }
    h.render_rgba(0.1).expect("a picture");
    assert_eq!(
        h.take_window_changes(),
        [WindowChange::Open {
            id: "inspector".into(),
            frame: Rect::new(100.0, 50.0, 300.0, 200.0),
            title: "Inspector".into(),
        }]
    );
    assert_eq!(h.window_ids(), ["inspector"]);

    // The host draws it, its size is the frame's.
    let frame = h
        .window_render_rgba("inspector", 0.1)
        .expect("the window's picture");
    assert_eq!((frame.width, frame.height), (300, 200));
    assert!(
        h.window_render_rgba("inspector", 0.2).is_none(),
        "no work at rest"
    );
    assert_eq!(h.window_surface("inspector").unwrap().texts(), ["count 0", "Add"]);

    // An event of the window changes a state of the main view: both follow.
    let p = button(h.window_surface("inspector").unwrap(), "Add");
    for e in click(p) {
        assert!(h.window_event("inspector", e).pointer() || matches!(e, InputEvent::PointerMoved { .. }));
    }
    assert!(h.needs_frame());
    h.render_rgba(0.3).expect("a picture");
    assert!(h.take_window_changes().is_empty());
    assert!(h.window_needs_frame("inspector"));
    h.window_render_rgba("inspector", 0.3).expect("the window again");
    assert_eq!(h.window_surface("inspector").unwrap().texts(), ["count 1", "Add"]);
    assert!(h.surface().texts().contains(&"main 1".to_string()));

    // The person moves it: the view is told, and no `Move` comes back to the host.
    let moved = Rect::new(300.0, 80.0, 260.0, 200.0);
    h.window_moved("inspector", moved);
    h.render_rgba(0.4);
    assert!(h.take_window_changes().is_empty());
    let frame = h.window_render_rgba("inspector", 0.4).expect("resized");
    assert_eq!((frame.width, frame.height), (260, 200));

    // The views move it: the host is asked to.
    let p = button(h.surface(), "Right");
    for e in click(p) {
        h.event(e);
    }
    h.render_rgba(0.5).expect("a picture");
    assert_eq!(
        h.take_window_changes(),
        [WindowChange::Move {
            id: "inspector".into(),
            frame: Rect::new(400.0, 80.0, 260.0, 200.0),
        }]
    );

    // The person closes it: the view removes it, the host is asked to close it.
    h.window_close("inspector");
    h.render_rgba(0.6).expect("a picture");
    assert_eq!(
        h.take_window_changes(),
        [WindowChange::Close {
            id: "inspector".into()
        }]
    );
    assert!(h.window_ids().is_empty());
}
