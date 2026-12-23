---
title: Menu bar, notifications and spelling
summary: An icon in the menu bar or the notification area, system notifications and the spell checker of text fields.
order: 110
---
Three system services, as in SwiftUI: `menu_bar_extra` puts an icon of the app in the macOS menu bar (the notification area on Windows), `Notifications` shows notifications, and `.spell_checking(true)` underlines the mistakes in text fields.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .menu_bar_extra("Timer", "bolt", || {
            let running = State::new(false);
            vec![
                Toggle("Running", running),
                Button("Notify me", || {
                    Notifications::post(Notification::new("Break time", "Stand up for five minutes."));
                }),
                Divider(),
                Button("Quit", quit_app),
            ]
        })
        .window("Notes", || {
            let note = State::new(String::new());
            TextEditor(note).spell_checking(true).frame(400, 300)
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaState *running;

static void setup(VekaContext *cx, void *user) {
    (void)user;
    running = veka_state_new_bool(cx, false);
}

static void notify(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_notification_post("Break time", "Stand up for five minutes.");
}

static void quit(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_quit_app();
}

static VekaElement *menu(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *lines[] = {
        veka_toggle("Running", running),
        veka_button("Notify me", notify, NULL),
        veka_divider(),
        veka_button("Quit", quit, NULL),
    };
    return veka_vstack(0, lines, 4);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_menu_bar_extra(app, "Timer", "bolt", setup, menu, NULL);
    return veka_app_run(app);
}
```

## The menu bar icon

`App::menu_bar_extra(title, symbol, content)` adds the icon, like SwiftUI's `MenuBarExtra`. The content gives the lines of its menu: `Button`, `Toggle`, `Divider` and `Menu` (a submenu). It is rebuilt when a state it reads changes, like a view.

- The symbol (`"bolt"`, `"cloud"`…) is drawn at the right size. On macOS it takes the color of the menu bar; on Windows it is white or black according to the taskbar's theme.
- An app that only has this icon runs without a window. `quit_app()` quits it, like the "Quit" command.
- In C: `veka_app_menu_bar_extra`, whose `body` returns a `veka_vstack` of lines, and `veka_quit_app`.

## Notifications

- `Notifications::request_authorization(|ok| …)` asks the user once whether the app may show some.
- `Notifications::post(Notification::new(title, text))` shows one. `.subtitle(…)`, `.action("show", "Show")` (a button), `.id("export")` (a new notification of the same name replaces the old one) and `.silent()` complete it.
- `Notifications::on_response(|r| …)` is called when the user clicks it (`r.action` is `None`) or one of its buttons (`r.action` is its name).
- On macOS, a packaged app is needed (an `.app` with an identifier). On Windows, the app makes itself known to the system at the first send, under the name of its program. Started with `cargo run`, the app writes the notification to the log instead.
- In `.vk`: `postNotification(title: "…", body: "…")` and `requestNotificationAuthorization()` in an action. In C: `veka_notification_post`, `veka_notification_post_ex` (subtitle and buttons), `veka_notifications_request_authorization` and `veka_notifications_on_response`.

## The spell checker

`.spell_checking(true)` on a `TextField`, a `TextEditor` or a group of fields checks spelling in the app's language, with the system's checker (`NSSpellChecker` on macOS, `ISpellChecker` on Windows).

- Unknown words are underlined with a red wave, except the word being typed.
- A right click on an underlined word proposes its corrections, "Learn Spelling" (adds it to the user's dictionary) and "Ignore Spelling" (until the end of the session).
- Secure fields are never checked.
- In `.vk`: `.spellChecking()`. In C: `veka_spell_checking(element, true)`.
