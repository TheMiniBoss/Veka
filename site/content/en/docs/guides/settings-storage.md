---
title: Saved settings
summary: AppStorage and SceneStorage, values kept from one launch to the next, for the app or for each window.
order: 106
---
An app setting (the text size, a compact mode) must be there at the next launch. Like `@AppStorage` in SwiftUI, `AppStorage` gives an ordinary state, read from the app's settings and written back on every change. All the views that use the same key see the same value, and update it together.

This example keeps the text size and a compact mode.

```rust tab
use veka::prelude::*;

fn settings() -> impl View {
    component(|| {
        let text_size = AppStorage::new("fontSize", 14.0);
        let compact = AppStorage::new("compact", false);
        VStack![spacing: if compact.get() { 4.0 } else { 12.0 };
            Text(format!("Text size: {:.0}", text_size.get())),
            Slider(text_size, 10.0..=24.0),
            Toggle("Compact mode", compact),
        ]
        .padding(16)
    })
}
```

```vk tab
view Settings {
    @AppStorage("fontSize") var textSize = 14.0
    @AppStorage("compact") var compact = false

    VStack(spacing: compact ? 4 : 12) {
        Text("Text size: \(Int(textSize))")
        Slider(value: $textSize, in: 10...24)
        Toggle("Compact mode", isOn: $compact)
    }
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaState *text_size;
static VekaState *compact;

static void states(VekaContext *cx, void *user) {
    (void)user;
    text_size = veka_app_storage_new_number(cx, "fontSize", 14.0);
    compact = veka_app_storage_new_bool(cx, "compact", false);
}

static VekaElement *settings(VekaContext *cx, void *user) {
    (void)user;
    char text[48];
    snprintf(text, sizeof text, "Text size: %.0f", veka_state_get_number(cx, text_size));
    VekaElement *views[] = {
        veka_text(text),
        veka_slider(text_size, 10.0, 24.0, 0.0),
        veka_toggle("Compact mode", compact),
    };
    float spacing = veka_state_get_bool(cx, compact) ? 4.0f : 12.0f;
    return veka_padding(veka_vstack(spacing, views, 3), 16);
}

VekaElement *settings_view(void) {
    return veka_view(states, settings, NULL);
}
```

## Where settings are kept

- In a `settings.json` file, in the app's data folder: `%APPDATA%\<id>\` on Windows, `~/Library/Application Support/<id>/` on macOS. The file is written on a separate thread, without blocking the interface, and goes through a temporary file: an abrupt stop never leaves it half written.
- `<id>` is the app's identifier: `App::new().app_id("com.example.notes")` in Rust, `veka_app_set_id("com.example.notes")` in C. Without an identifier, Veka takes the program's name.
- Deleting this file puts the app back in its starting state.

## The kept types

Booleans, numbers, texts, dates (`Date`, `Time`, `DateTime`), colors, and their `Option` and `Vec`. In `.vk`, also `.symbols` (`@AppStorage("theme") var theme = .light`), arrays and records. A Rust enum is kept by its raw value, by implementing `Storable` (two functions, see the documentation of `Storable`). A saved value of another type than the default value is ignored.

## One value per window

`SceneStorage::new("tab", 0)` (`@SceneStorage("tab") var tab = 0`, `veka_scene_storage_new_int`) keeps a value of its own for each window: the shown tab, the width of a panel. A reopened window, even at the next launch, gets its own back. Windows are recognized by their identifier (`window_group("Inspector", …)`), or by their order of declaration.

## Read and write outside views

`UserDefaults::standard()` is the app's store: `get`, `set`, `remove`, `remove_all` and `flush` (wait until everything is written). `.default_app_storage(UserDefaults::in_memory())` gives the views it surrounds another store, for instance for tests or a separate group of settings.

## In a host application

A game often keeps its settings in its own save system. `veka_app_storage_set_backend(load, save, user)` replaces the file with two functions of the host: `load` returns the JSON text kept last time, `save` receives the new text after each change. `veka_host_set_scene_id` names the window of a view set up by the host.
