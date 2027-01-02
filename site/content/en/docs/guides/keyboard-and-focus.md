---
title: Navigate and act with the keyboard
summary: Move from one field to the next with Tab and open search with a shortcut.
order: 30
---
Give your form two fields. Move from the name to the filter with Tab, come back with Shift+Tab, then use Ctrl+F on Windows or Cmd+F on macOS to put the cursor in the filter.

```rust tab
use veka::prelude::*;

fn keyboard() -> impl View {
    let name = State::new(String::new());
    let filter = State::new(String::new());
    let focus = State::new(None::<i64>);

    VStack![spacing: 12;
        TextField("Name", name).focused_equals(focus, 1),
        TextField("Filter by time", filter).focused_equals(focus, 2),
        Button("Go to the filter", move || focus.set(Some(2)))
            .keyboard_shortcut(KeyEquivalent::Character('f'), Modifiers::COMMAND),
    ]
    .padding(24)
}
```

```vk tab
view Keyboard {
    @State var name = ""
    @State var filter = ""
    @State var focus = 0

    VStack(spacing: 12) {
        TextField("Name", text: $name).focused($focus, equals: 1)
        TextField("Filter by time", text: $filter).focused($focus, equals: 2)
        Button("Go to the filter") { focus = 2 }
            .keyboardShortcut("f", modifiers: .command)
    }
    .padding(24)
}
```

```c tab
#include "veka.h"

typedef struct { VekaState *name, *filter, *focus; } Keyboard;

static void setup(VekaContext *cx, void *user) {
    Keyboard *k = user;
    k->name = veka_state_new_string(cx, "");
    k->filter = veka_state_new_string(cx, "");
    k->focus = veka_state_new_int(cx, 0);
}

static void go_to_filter(VekaContext *cx, void *user) {
    Keyboard *k = user;
    veka_state_set_int(cx, k->focus, 2);
}

static VekaElement *keyboard(VekaContext *cx, void *user) {
    (void)cx;
    Keyboard *k = user;
    VekaElement *rows[] = {
        veka_focused(veka_text_field("Name", k->name), k->focus, 1),
        veka_focused(veka_text_field("Filter by time", k->filter), k->focus, 2),
        veka_keyboard_shortcut(veka_button("Go to the filter", go_to_filter, k),
            "f", VEKA_MODIFIER_COMMAND),
    };
    return veka_padding(veka_vstack(12, rows, 3), 24);
}
```

## Decide where the keys go

The **focus** says which view receives the keys. These fields can already take it. The `focused_equals` modifier, `focused` in `.vk` and `veka_focused` each tie a field to a value. Writing `2` into this state asks for the focus on the second field.

To make a custom view reachable with Tab, add `.focusable()` in Rust or `.vk`, or wrap it in `veka_focusable` in C. Its focus ring shows while the keyboard is in use, not after a click. To handle a key when that view has the focus, use `on_key_press`, `onKeyPress` or `veka_on_key_press`. The `cargo run --example vk -- keyboard` example shows tiles that react to Enter.

## Choose where it starts, and how it moves

`default_focus(focus, 1)` (`.defaultFocus($focus, 1)`, `veka_default_focus`) puts the focus on a field when the view appears, and each time its sheet opens. It never takes the focus from a view that already has it. Without a state, `prefers_default_focus(true)` on the view itself does the same.

`focus_section()` lets the arrow keys move the focus between the views inside, as in a grid of cards, then to the nearest other section. A text field or a slider keeps the arrows it uses. `focus_scope()` makes a group that Tab enters by its view with `prefers_default_focus`, rather than by the first one.

## Add a shortcut

A **shortcut** triggers a button from anywhere in the window. The Command modifier is Ctrl on Windows and Cmd on macOS. Keep the button visible so that the action stays findable with the mouse.

Keyboard navigation is available. Narrator and VoiceOver support is still to be done. Prepare for it now: `.accessibilityLabel("Delete")` names an icon-only button, and `.accessibilityHint("Moves the file to the Trash")` says what it does when its name is not enough. In Rust, these are `accessibility_label` and `accessibility_hint`. To check your interface, follow the [accessibility advice](@/design/accessibility.md).

Go on with [the animated opening of a panel](@/docs/guides/animation.md).
