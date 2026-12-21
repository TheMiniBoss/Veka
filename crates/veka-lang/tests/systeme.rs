//! The services of the system in a `.vk`: `postNotification(…)` and `.spellChecking()`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, NotificationRequest, PointerButton};

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn click_text(s: &mut Surface, t: &str) {
    let i = s.texts().iter().position(|x| x == t).unwrap();
    let p = s.rects_of("Text")[i].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
    s.frame();
}

#[test]
fn an_action_posts_a_notification() {
    veka_ui::take_notification_requests();
    let mut s = surface(
        "view Vue {
    @State var name = \"photos.zip\"
    VStack {
        Button(\"Ask\") { requestNotificationAuthorization() }
        Button(\"Export\") { postNotification(title: \"Export done\", body: \"\\(name) is ready\", id: \"export\") }
        TextField(\"Note\", text: $name).spellChecking()
    }
}",
    );
    click_text(&mut s, "Ask");
    click_text(&mut s, "Export");
    let requests = veka_ui::take_notification_requests();
    assert_eq!(requests[0], NotificationRequest::Authorize);
    let NotificationRequest::Post(n) = &requests[1] else {
        panic!("{requests:?}")
    };
    assert_eq!(
        (n.id.as_str(), n.title.as_str(), n.body.as_str()),
        ("export", "Export done", "photos.zip is ready")
    );
}
