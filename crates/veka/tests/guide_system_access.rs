//! The examples of the site's guide "Global shortcuts, login, icon and secrets" build, and the guide shows the
//! Rust one as written here.
#![cfg(feature = "app")]

use veka::prelude::*;

#[rustfmt::skip]
fn inbox() -> impl View {
    component(|| {
        let unread = State::new(0);
        VStack![
            Text(format!("{} unread", unread.get())),
            Button("Sign in", || SecureStorage::set("token", "s3cret").unwrap()),
        ]
        .on_global_shortcut(KeyEquivalent::SPACE, Modifiers::COMMAND | Modifiers::SHIFT, move || {
            unread.set(unread.get() + 1);
            AppIcon::set_badge(unread.get());
        })
    })
}

#[test]
fn the_guide_shows_this_example() {
    let here = include_str!("guide_system_access.rs").replace("\r\n", "\n");
    let example = &here[here.find("fn inbox").unwrap()..here.find("\n#[test]").unwrap()];
    for guide in [
        include_str!("../../../site/content/en/docs/guides/system-access.md"),
        include_str!("../../../site/content/fr/docs/guides/system-access.md"),
    ] {
        let guide = guide.replace("\r\n", "\n");
        assert!(guide.contains(example.trim_end()));
        // The `.vk` one has no mistake.
        let vk = guide.split("```vk tab\n").nth(1).unwrap();
        let program = veka::lang::Program::new(&vk[..vk.find("```").unwrap()]);
        assert!(program.errors().is_empty(), "{:?}", program.errors());
    }
    let mut s = Surface::new(inbox());
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(veka::ui::press_global_shortcut(
        KeyEquivalent::SPACE,
        Modifiers::COMMAND | Modifiers::SHIFT
    ));
    assert_eq!(AppIcon::badge(), "1");
    s.frame();
    assert!(s.texts().iter().any(|t| t == "1 unread"));
}
