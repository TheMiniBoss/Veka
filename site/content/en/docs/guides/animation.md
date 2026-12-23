---
title: Animate the opening of a panel
summary: Use a spring and a transition, then try a sequence on a timeline.
order: 40
---
Add a button that reveals the details of a time slot. The panel fades in and out. The layout change uses a spring.

```rust tab
use veka::prelude::*;

fn details() -> impl View {
    let open = State::new(false);
    let mut rows = vec![Button("Show or hide", move || {
        with_animation(Animation::spring(0.5, 0.7), || open.toggle());
    })
    .id(1)];
    if open.get() {
        rows.push(
            Text("14:00 · 3 seats").padding(12).id(2).transition(Transition::opacity()),
        );
    }
    stack(Axis::Vertical, Some(12.0), rows).padding(24)
}
```

```vk tab
view Details {
    @State var open = false

    VStack(spacing: 12) {
        Button("Show or hide") {
            withAnimation(.spring(0.5, 0.7)) { open.toggle() }
        }
        .id(1)
        if open {
            Text("14:00 · 3 seats").padding(12).id(2).transition(.opacity)
        }
    }
    .padding(24)
}
```

```c tab
#include "veka.h"

static void setup(VekaContext *cx, void *user) {
    *(VekaState **)user = veka_state_new_bool(cx, false);
}

static void toggle(VekaContext *cx, void *user) {
    VekaState *open = *(VekaState **)user;
    veka_state_set_bool(cx, open, !veka_state_get_bool(cx, open));
}

static void animate(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_spring(0.5f, 0.7f), toggle, user);
}

static VekaElement *details(VekaContext *cx, void *user) {
    VekaElement *rows[2] = {veka_id(veka_button("Show or hide", animate, user), 1)};
    size_t n = 1;
    if (veka_state_get_bool(cx, *(VekaState **)user)) {
        VekaElement *panel = veka_padding(veka_text("14:00 · 3 seats"), 12);
        rows[n++] = veka_transition(veka_id(panel, 2), veka_transition_opacity());
    }
    return veka_padding(veka_vstack(12, rows, n), 24);
}
```

In C, pass the address of a variable `VekaState *open = NULL` as the data shared by `setup` and `details`.

## Animate the change of state

1. Put the change in `withAnimation`, `with_animation` or `veka_with_animation`. The first setting is the period of the undamped spring (0.5 second). The second is the damping fraction (0.7). Bring the damping closer to 1 to soften the bounce.
2. Put the transition on the conditional panel. It sets how it enters and leaves. Keep the same identifier for the button before and after the change.

## Play a sequence at precise moments

A **timeline** holds named tracks. Each track gives a value at chosen moments, called keyframes. For example, the scale track of `Pulsation` in `anima.vk` starts at 1, reaches 1.35 at 0.15 second and comes back to 1 at 0.5 second. Veka computes the values in between.

When "Reduce Motion" is on, a timeline that ends jumps straight to its end and its events still fire. A looping timeline stays still. It also stops while its window is not in front, then resumes where it was.

Run `cargo run --example vk -- anima` and try the "Pause" button next to the pink dot. The same example exists in Rust (`cargo run --example anima`) and as the CMake target `anima`. Also see the [advice on motion](@/design/motion.md).

Next, [customize the colors of the panel](@/docs/guides/themes-and-dark-mode.md).
