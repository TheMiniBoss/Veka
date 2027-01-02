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

#[test]
fn an_action_calls_a_system_function_and_goes_on() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use veka_lang::{System, Val};
    struct Host(RefCell<Vec<String>>);
    impl System for Host {
        fn call(&self, name: &str, _: &[Val]) -> Option<Result<Val, String>> {
            self.0.borrow_mut().push(name.to_string());
            Some(Ok(Val::Unit))
        }
    }
    let p = Program::new(
        "view Vue {
    @State var done = \"no\"
    VStack {
        Button(\"Show\") {
            showDocumentation(\"view/Text\")
            done = \"yes\"
        }
        Text(done)
    }
}",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let host = Rc::new(Host(RefCell::new(Vec::new())));
    p.set_system(host.clone());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    click_text(&mut s, "Show");
    assert_eq!(Program::take_runtime_error(), None);
    assert_eq!(*host.0.borrow(), ["showDocumentation"]);
    assert!(s.texts().iter().any(|t| t == "yes"), "{:?}", s.texts());
}

#[test]
fn the_services_of_the_system_answer() {
    use veka_ui::{AppIcon, AppProgress, LaunchAtLogin, SecureStorage};
    let mut s = surface(
        "view Vue {
    @State var shown = \"\"
    @State var keys = \"k\"
    VStack {
        Button(\"Save\") {
            saveSecret(\"token\", \"abc\")
            shown = secret(\"token\") + secret(\"other\")
        }
        Button(\"Forget\") { removeSecret(\"token\") }
        Button(\"Login\") { setLaunchAtLogin(!launchAtLogin()) }
        Button(\"Icon\") {
            setAppBadge(3)
            setAppProgress(0.4, state: .error)
        }
        Button(\"Clear\") {
            setAppBadge(0)
            setAppProgress(.none)
        }
        Button(\"Change\") { keys = \"j\" }
        Text(\"> \\(shown)\")
    }
    .onGlobalShortcut(keys, modifiers: [.command, .shift]) { shown = \"pressed\" }
}",
    );
    let text = |s: &Surface, t: &str| s.texts().iter().any(|x| x == t);
    click_text(&mut s, "Save");
    assert!(text(&s, "> abc"), "{:?}", s.texts());
    click_text(&mut s, "Forget");
    assert_eq!(SecureStorage::get("token"), Ok(None));
    click_text(&mut s, "Login");
    assert!(LaunchAtLogin::is_enabled());
    click_text(&mut s, "Icon");
    assert_eq!(
        (AppIcon::badge().as_str(), AppIcon::progress()),
        ("3", Some(AppProgress::Error(0.4)))
    );
    click_text(&mut s, "Clear");
    assert_eq!((AppIcon::badge().as_str(), AppIcon::progress()), ("", None));
    let m = Modifiers::COMMAND | Modifiers::SHIFT;
    click_text(&mut s, "Change");
    assert!(!veka_ui::press_global_shortcut(
        veka_foundation::Key::Character('k'),
        m
    ));
    assert!(veka_ui::press_global_shortcut(
        veka_foundation::Key::Character('j'),
        m
    ));
    s.frame();
    assert!(text(&s, "> pressed"), "{:?}", s.texts());
    assert_eq!(Program::take_runtime_error(), None);
}
