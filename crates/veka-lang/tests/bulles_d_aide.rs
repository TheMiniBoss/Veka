//! Tips in `.vk`, as the site's guide "Bulles d'aide" writes them.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton, UserDefaults, set_standard_defaults};

const VUE: &str = r#"view Vue {
    VStack(spacing: 12) {
        TipView(id: "favorites", title: "Favorites", message: "Keep it at hand", image: "star",
                event: "opened", count: 2)
        Button("Open") { donateTipEvent("opened") }
        Button("Share") { }
            .popoverTip(id: "share", title: "Share it", event: "opened", count: 3)
        Button("Done") { invalidateTip("favorites") }
    }
}
"#;

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    for _ in 0..4 {
        s.frame();
    }
}

#[test]
fn bulles_d_aide_en_vk() {
    set_standard_defaults(UserDefaults::in_memory());
    Tips::reset_datastore();
    let p = Program::new(VUE);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    for _ in 0..3 {
        s.frame();
    }
    let has = |s: &Surface, t: &str| s.texts().iter().any(|x| x == t);
    assert!(!has(&s, "Favorites"));
    for _ in 0..2 {
        let open = s.rects_of("Button")[0];
        click(&mut s, open.center());
    }
    assert!(
        has(&s, "Favorites"),
        "{} {:?}",
        Tips::event_count("opened"),
        s.texts()
    );
    // "Done" is the last button of the page.
    assert!(
        has(&s, "Favorites"),
        "{} {:?}",
        Tips::event_count("opened"),
        s.texts()
    );
    let done = *s.rects_of("Button").last().unwrap();
    click(&mut s, done.center());
    assert!(!has(&s, "Favorites"), "{:?}", s.texts());
}

/// A call with constant arguments runs at each click, not only the first one.
#[test]
fn an_action_with_constant_arguments_runs_each_time() {
    let p = Program::new(
        r#"view Vue {
    VStack { Button("Open") { openURL("https://veka.dev") } }
}"#,
    );
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    for _ in 0..3 {
        let open = s.rects_of("Button")[0];
        click(&mut s, open.center());
    }
    assert_eq!(veka_ui::take_opened_urls().len(), 3);
}
