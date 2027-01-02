//! A global shortcut, opening at login, the badge and progress of the icon, and a secret.
//!
//! `cargo run --example system_access`

use veka::prelude::*;

fn view() -> impl View {
    component(|| {
        let unread = State::new(0);
        let at_login = State::new(LaunchAtLogin::is_enabled());
        let token = State::new(String::new());
        let message = State::new(String::from(
            "Press Ctrl+Shift+Space (Command on the Mac) in any app.",
        ));
        VStack![spacing: 12.0;
            Text(message.get()),
            HStack![
                Button("One more unread", move || {
                    unread.set(unread.get() + 1);
                    AppIcon::set_badge(unread.get());
                }),
                Button("Mark as read", move || {
                    unread.set(0);
                    AppIcon::set_badge(0);
                }),
            ],
            HStack![
                Button("40%", || AppIcon::set_progress(AppProgress::Value(0.4))),
                Button("Paused", || AppIcon::set_progress(AppProgress::Paused(0.6))),
                Button("Error", || AppIcon::set_progress(AppProgress::Error(0.8))),
                Button("Working", || AppIcon::set_progress(AppProgress::Indeterminate)),
                Button("None", || AppIcon::set_progress(None)),
            ],
            Toggle("Open at login", at_login).on_change(at_login.get(), move || {
                if let Err(e) = LaunchAtLogin::set_enabled(at_login.get()) {
                    message.set(e.to_string());
                }
            }),
            SecureField("Token", token),
            HStack![
                Button("Save", move || {
                    message.set(match SecureStorage::set("token", &token.get()) {
                        Ok(()) => "Saved.".into(),
                        Err(e) => e.to_string(),
                    });
                }),
                Button("Read", move || {
                    message.set(match SecureStorage::get("token") {
                        Ok(Some(t)) => format!("A token of {} characters.", t.chars().count()),
                        Ok(None) => "No token.".into(),
                        Err(e) => e.to_string(),
                    });
                }),
                Button("Forget", move || {
                    if let Err(e) = SecureStorage::remove("token") {
                        message.set(e.to_string());
                    }
                }),
            ],
        ]
        .padding(24.0)
        .on_global_shortcut(
            KeyEquivalent::SPACE,
            Modifiers::COMMAND | Modifiers::SHIFT,
            move || {
                unread.set(unread.get() + 1);
                AppIcon::set_badge(unread.get());
                message.set(format!("Shortcut pressed, {} unread.", unread.get()));
            },
        )
    })
}

fn main() {
    App::new()
        .app_id("dev.veka.example.system-access")
        .window("System access", view)
        .run()
        .unwrap();
}
