---
title: Alerts and confirmations
summary: .alert, .confirmationDialog and the role of buttons (Cancel, Destructive).
order: 100
---
Veka takes SwiftUI's alerts: `.alert` asks a question or reports a result above the window, and `.confirmationDialog` asks to confirm an action, its buttons one under the other. Both open when a boolean state becomes true, and set it back to false when they close. Veka draws them itself, in the style of the controls (Abstract Waves or classic), on macOS as on Windows.

This example empties a trash after a confirmation, then says so.

```rust tab
use veka::prelude::*;

fn trash() -> impl View {
    component(|| {
        let asking = State::new(false);
        let emptied = State::new(false);
        let files = State::new(12i64);
        VStack![spacing: 12;
            Text(format!("{} files", files.get())),
            Button("Empty the Trash…", move || asking.set(true)).role(ButtonRole::Destructive),
        ]
        .padding(16)
        .confirmation_dialog(
            "Empty the Trash?",
            true,
            asking,
            vec![
                AlertAction::destructive("Empty", move || {
                    files.set(0);
                    emptied.set(true);
                }),
                AlertAction::cancel("Cancel"),
            ],
            Some("This action is final."),
        )
        .alert("Trash emptied", emptied, vec![], None)
    })
}
```

```vk tab
view Trash {
    @State var asking = false
    @State var emptied = false
    @State var files = 12

    VStack(spacing: 12) {
        Text("\(files) files")
        Button("Empty the Trash…", role: .destructive) { asking = true }
    }
    .padding(16)
    .confirmationDialog("Empty the Trash?", isPresented: $asking, titleVisibility: .visible, message: "This action is final.") {
        Button("Empty", role: .destructive) {
            files = 0
            emptied = true
        }
        Button("Cancel", role: .cancel) {}
    }
    .alert("Trash emptied", isPresented: $emptied) {
        Button("OK") {}
    }
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaState *asking, *emptied, *files;

static void states(VekaContext *cx, void *user) {
    (void)user;
    asking = veka_state_new_bool(cx, false);
    emptied = veka_state_new_bool(cx, false);
    files = veka_state_new_int(cx, 12);
}

static void ask(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_bool(cx, asking, true);
}

static void empty(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_int(cx, files, 0);
    veka_state_set_bool(cx, emptied, true);
}

static VekaElement *trash(VekaContext *cx, void *user) {
    (void)user;
    char title[32];
    snprintf(title, sizeof title, "%lld files", (long long)veka_state_get_int(cx, files));
    VekaElement *views[] = {
        veka_text(title),
        veka_button_role(veka_button("Empty the Trash…", ask, NULL), VEKA_BUTTON_ROLE_DESTRUCTIVE),
    };
    VekaElement *choices[] = {
        veka_button_role(veka_button("Empty", empty, NULL), VEKA_BUTTON_ROLE_DESTRUCTIVE),
        veka_button_role(veka_button("Cancel", NULL, NULL), VEKA_BUTTON_ROLE_CANCEL),
    };
    VekaElement *view = veka_padding(veka_vstack(12, views, 2), 16);
    view = veka_confirmation_dialog(view, "Empty the Trash?", true, asking, choices, 2,
                                   "This action is final.");
    return veka_alert(view, "Trash emptied", emptied, NULL, 0, NULL);
}

VekaElement *trash_view(void) {
    return veka_view(states, trash, NULL);
}
```

## The buttons

- A click on a button closes the alert (the state goes back to false), then runs its action. An alert without buttons shows one, "OK".
- The role of a button says what it does: `ButtonRole::Cancel` (`role: .cancel` in `.vk`, `VEKA_BUTTON_ROLE_CANCEL` in C) closes without doing anything, `ButtonRole::Destructive` (`role: .destructive`) deletes or loses something and is drawn in red. `.role(…)` also works on a button outside an alert.
- Enter runs the default button: the first without a role, drawn filled. A destructive button is never the default one, so that nothing is deleted by pressing Enter. Escape runs the `Cancel` button.
- In an alert, two buttons sit side by side, and three or more one under the other. In a confirmation dialog, they are always one under the other, and the `Cancel` button goes last.

## Title and message

- `message` (`Some("…")` in Rust, `message: "…"` in `.vk`, a string or `NULL` in C) shows under the title, smaller.
- The title of a confirmation dialog can be hidden: `false` as the second argument of `confirmation_dialog`, `titleVisibility: .hidden` in `.vk`.

## In Rust

- `AlertAction::new("Title", action)`, `AlertAction::destructive("Title", action)` and `AlertAction::cancel("Title")` create the buttons. `AlertAction::from_element(&button)` reads one from a `Button` with its `.role(…)`.
- The content of a closed alert stays in the tree, at zero size, like that of a `.sheet`: its states are kept from one opening to the next.
