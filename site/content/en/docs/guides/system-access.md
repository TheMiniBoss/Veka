---
title: Global shortcuts, login, icon and secrets
summary: A shortcut that works in every app, opening at login, the badge and progress of the app's icon, and passwords kept safe.
order: 111
---
An app that stays at hand does a few things out of its windows: it answers a shortcut from any app, opens when the user logs in, shows a number on its icon, and remembers a password without writing it in clear.

```rust tab
use veka::prelude::*;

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
```

```vk tab
view Inbox {
    @State var unread = 0

    VStack {
        Text("\(unread) unread")
        Button("Sign in") { saveSecret("token", "s3cret") }
    }
    .onGlobalShortcut("space", modifiers: [.command, .shift]) {
        unread += 1
        setAppBadge(unread)
    }
}
```

```c tab
#include "veka.h"

static void sign_in(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_secret_set("token", "s3cret");
}

static void pressed(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_app_icon_set_badge("1");
}

static VekaElement *inbox(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    return veka_on_global_shortcut(veka_button("Sign in", sign_in, NULL), "space",
                                   VEKA_MODIFIER_COMMAND | VEKA_MODIFIER_SHIFT, pressed, NULL);
}
```

## Global shortcuts

- `.on_global_shortcut(key, modifiers, f)` works as long as the view is in an open window. `GlobalShortcut::new(key, modifiers, f)` lives until the value it returns is dropped, without any view.
- A letter needs a modifier other than Shift: alone, it would be taken away from every app.
- `GlobalShortcut::new` fails with `SystemError::Taken` when another app has the shortcut, or macOS itself. The view modifier writes it in the log. Let the user choose another one. On macOS, a shortcut that another app took is not always known.
- No permission is asked, on Windows or on macOS.
- In C: `veka_on_global_shortcut`, `veka_global_shortcut_register` and `veka_global_shortcut_unregister`.

## Opening at login

- `LaunchAtLogin::set_enabled(true)` opens the app when the user logs in, and `LaunchAtLogin::is_enabled()` tells whether it does. Only do it when the user asks, with a setting.
- The user can turn it off in the settings of the system. `LaunchAtLogin::status()` is then `NeedsApproval`, and the app cannot turn it on again by itself.
- On macOS, the app must be packaged in a `.app` (macOS 13 or later). Started with `cargo run` or `veka run`, the function returns an error.
- In `.vk`: `launchAtLogin()` and `setLaunchAtLogin(true)`. In C: `veka_launch_at_login` and `veka_set_launch_at_login`.

## The icon of the app

- `AppIcon::set_badge(3)` shows a number or a short text on the icon in the Dock or the taskbar, and `AppIcon::set_badge(0)` removes it. Windows shows at most `99+`, or three characters.
- `AppIcon::set_progress(AppProgress::Value(0.4))` shows a progress bar, `AppProgress::Paused(0.4)` and `AppProgress::Error(0.4)` change its color, `AppProgress::Indeterminate` is for work of an unknown length, and `None` removes it.
- On Windows they belong to the button of a window: an app without a window shows neither.
- In `.vk`: `setAppBadge(3)`, `setAppProgress(0.4)`, `setAppProgress(0.4, state: .error)`, `setAppProgress(.indeterminate)` and `setAppProgress(.none)`. In C: `veka_app_icon_set_badge` and `veka_app_icon_set_progress`.

## Passwords and tokens

- `SecureStorage::set("token", value)`, `SecureStorage::get("token")` and `SecureStorage::remove("token")` keep secrets encrypted for the user: in the Keychain on macOS, with the data protection of Windows (DPAPI) in the registry. Never put them in `AppStorage`, whose file anyone can read.
- They are kept under the id of the app (`App::app_id`): give it one, and do not change it.
- On Windows, another program run by the same user can ask Windows to decrypt them. They are safe from other users and from a copied disk.
- In `.vk`: `saveSecret("token", value)`, `secret("token")` (an empty text when there is none) and `removeSecret("token")`. In C: `veka_secret_set` and `veka_secret_get`.

> [!NOTE]
> In the preview of Veka Editor, and on Linux, all of this stays in memory: nothing reaches the system, and the secrets are forgotten when the app quits. A view in a game engine or another host has the secrets, but neither the shortcuts, nor the icon, nor opening at login.
