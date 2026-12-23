---
title: Keep a value and bind it to a control
summary: Make a label react to the value of a switch.
order: 20
---
Add a switch that says whether notifications are on. The label reads the value of the switch and updates when you click.

```rust tab
use veka::prelude::*;

fn notifications() -> impl View {
    let enabled = State::new(false);
    VStack![spacing: 12;
        Toggle("Notifications", enabled),
        Text(if enabled.get() { "On" } else { "Off" }),
    ]
    .padding(16)
}
```

```vk tab
view Notifications {
    @State var enabled = false

    VStack(spacing: 12) {
        Toggle("Notifications", isOn: $enabled)
        Text(enabled ? "On" : "Off")
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static void setup(VekaContext *cx, void *user) {
    VekaState **enabled = user;
    *enabled = veka_state_new_bool(cx, false);
}

static VekaElement *notifications(VekaContext *cx, void *user) {
    VekaState *enabled = *(VekaState **)user;
    VekaElement *rows[] = {
        veka_toggle("Notifications", enabled),
        veka_text(veka_state_get_bool(cx, enabled) ? "On" : "Off"),
    };
    return veka_padding(veka_vstack(12, rows, 2), 16);
}
```

## Tell the value from the binding

1. **Keep the value in the view.** `State::new(false)` in Rust and `@State var enabled = false` in `.vk` give an initial value. Veka keeps it when the view is computed again. In C, declare the states in `setup` in a stable order. Pass `setup`, `notifications` and the address of a variable `VekaState *enabled = NULL` to `veka_app_add_window` to link the two functions.
2. **Read the value when you show text.** Use `enabled.get()` in Rust, `enabled` in `.vk` or `veka_state_get_bool` in C.
3. **Give the control a binding.** A binding lets the control read *and* write the same value. In `.vk`, the `$` prefix makes the binding. In Rust, `Toggle` takes the `State<bool>` directly and turns it into a `Bind<bool>`. In C, pass the `VekaState *` to `veka_toggle`.

Declare Rust states in the same order every time the view is built. If a conditional branch has its own state, put it in a component created with `component`.

The structure and the state are in place. [Choose the color and the material of your views](@/docs/concepts/materials-and-colors.md).
