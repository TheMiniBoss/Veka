---
title: Your first window
summary: A counter, in Rust, in .vk and in C.
order: 20
---
Here is the same counter in the three languages. Pick the one that suits you with the tabs.

```rust tab
use veka::prelude::*;

fn counter() -> impl View {
    let mut clicks = State::new(0);

    VStack![spacing: 16;
        Text("Hello Veka").font(Font::Title),
        Button(format!("Clicks: {clicks}"), move || clicks += 1),
    ]
    .padding(24)
}

fn main() {
    App::new().window("Counter", counter).run().unwrap();
}
```

```vk tab
view Counter {
    @State var clicks = 0

    VStack(spacing: 16) {
        Text("Hello Veka").font(.title)
        Button("Clicks: \(clicks)") {
            clicks += 1
        }
    }
    .padding(24)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static void count(VekaContext *cx, void *user) {
    VekaState *clicks = *(VekaState **)user;
    veka_state_set_int(cx, clicks, veka_state_get_int(cx, clicks) + 1);
}

static void setup(VekaContext *cx, void *user) {
    *(VekaState **)user = veka_state_new_int(cx, 0);
}

static VekaElement *counter(VekaContext *cx, void *user) {
    char text[64];
    VekaState *clicks = *(VekaState **)user;
    snprintf(text, sizeof text, "Clicks: %lld", (long long)veka_state_get_int(cx, clicks));
    VekaElement *rows[] = {
        veka_font(veka_text("Hello Veka"), VEKA_FONT_TITLE),
        veka_button(text, count, user),
    };
    return veka_padding(veka_vstack(16, rows, 2), 24);
}

int main(void) {
    VekaState *clicks = NULL;
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Counter", 480, 320, setup, counter, &clicks);
    return veka_app_run(app) != 0;
}
```

From the root of the repository, run the command that matches your example. For the `.vk` command, first save the code in `counter.vk`.

```sh
cargo run --example compteur
cargo run -p veka-run -- counter.vk --view Counter --size 480x320
```

To try the repository's C version, build the `compteur` target with CMake from the root of the repository.

```sh
cmake -S examples/c -B build/c
cmake --build build/c --config Debug --target compteur
```

Open `build/c/compteur` on macOS, or `build/c/Debug/compteur.exe` on Windows with the Visual Studio generator.

## What happens

1. `VStack` stacks its children vertically (`HStack`: horizontally), `spacing` sets the gap.
2. `State` keeps the value; the button changes it, and the view is computed again.
3. `.padding(24)` adds an inner margin.

> [!TIP]
> With `.vk`, save the file while the window is open: it reloads without losing the state.

To check the state model without opening a window: `cargo run --example compteur_sans_fenetre`.

## Go further than a counter

This counter shows how state works, not what an app should look like. For a real screen, start from the complete ones of [Modern apps](https://github.com/TheMiniBoss/Veka/blob/main/Docs/guidelines/modern-apps.md), or run `cargo run --example modern_app`. If an AI writes your app, run `veka guide` in its folder first: it gets these screens and the rules that go with them in `AGENTS.md`.

To understand how these views fit together, go on with [the Concepts path](@/docs/concepts/_index.md).
