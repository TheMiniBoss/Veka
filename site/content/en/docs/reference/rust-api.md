---
title: Find a Rust API
summary: Find the entry points for views, rendering, state and windows.
order: 20
---
From the repository, start with the windowless counter. It builds a `Surface`, sends it three clicks and prints the computed texts, including `Clics : 3`.

```sh
cargo run --example compteur_sans_fenetre
```

This mode is for testing the interface and its events. For a native window, use `App` as in [Your first window](@/docs/start/first-window.md).

## Choose the entry point

| To… | Look for… |
|---|---|
| Build views | `veka::prelude::*` for `View`, `Element`, `VStack!`, the controls and the modifiers |
| Keep a value or bind it to a control | `State<T>` and `Bind<T>` in the prelude |
| Describe a size or a rectangle | `Size`, `Point` and `Rect` in `veka::foundation` |
| Choose colors and themes | `Token`, `Theme`, `Paint` and `ColorScheme` in the prelude |
| Animate a change | `with_animation`, `Animation`, `Transition` and `TimelineState` in the prelude |
| Draw or show images | `Canvas` in the prelude, path and image types in `veka::graphics` |
| Load a .vk view | `veka::lang::Program`, or `App::window_vk` to open a file in a window |
| Open a window or join an engine | `App`, `Window` and `veka::app::host::Host` |
| Exercise the interface without a window | `Surface` and `veka::ui::InputEvent` |

The `veka` facade turns on the `app` Cargo feature by default. If your project uses only the core, declare the dependency with `default-features = false`. This removes the window APIs from the facade.

To read the signatures and types of the repository, generate the Rust documentation with `cargo doc -p veka --open`. The components and their modifiers are defined in `veka-ui`.

## Adjust the Abstract Waves controls

`ControlTuning` applies a `ControlLook` to a view and its descendants. `.all()` gives a common setting and `.set()` gives a full setting to one family of controls. In this example, the field keeps the common clarity and bounce, with a more discreet relief.

```rust
use veka::prelude::*;
use veka::ui::{ControlKind, ControlLook, ControlTuning};

fn search() -> Element {
    let query = State::new(String::new());
    let base = ControlLook::default().clarity(-0.2).bounce(0.7);
    let tuning = ControlTuning::new()
        .all(base)
        .set(ControlKind::TextField, base.relief(0.5));

    TextField("Search", query)
        .frame_width(280)
        .control_tuning(tuning)
}

fn main() {
    App::new().window("Search", search).run().unwrap();
}
```

Use `App::control_tuning()` if the same setting applies to every window. The [Abstract Waves Studio](@/design/abstract-waves-controls.md#essayer-les-composants) lets you compare these parameters on single controls and then on a whole screen.

If your program uses the native SDK, [go to the C interface](@/docs/reference/c-api.md).
