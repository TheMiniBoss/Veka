---
title: Control groups and files
summary: ControlGroup, the system's Open and Save dialogs with file_importer and file_exporter, and an app without a Dock icon.
order: 111
---
Three SwiftUI tools: `ControlGroup` puts related buttons together in one frame, `.file_importer` and `.file_exporter` show the system's Open and Save dialogs when a state becomes true, and `activation_policy` removes the Dock icon of a menu bar app.

```rust tab
use veka::prelude::*;
use veka::ui::ContentType;

fn main() {
    App::new()
        .window("Images", || {
            let importing = State::new(false);
            let exporting = State::new(false);
            let names = State::new(Vec::<String>::new());
            VStack![
                ControlGroup(vec![
                    Button("Open…", move || importing.set(true)),
                    Button("Export…", move || exporting.set(true)),
                ]),
                Text(format!("{} images", names.get().len())),
            ]
            .file_importer(
                importing,
                vec![ContentType::new("PNG", &["png"])],
                true,
                move |r| {
                    if let Ok(paths) = r {
                        names.set(paths.iter().map(|p| p.display().to_string()).collect());
                    }
                },
            )
            .file_exporter_bytes(
                exporting,
                move || Ok(names.get().join("\n").into_bytes()),
                ContentType::new("Text", &["txt"]),
                "images.txt",
                |_| {},
            )
            .padding(20)
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaState *importing;
static int chosen;

static void setup(VekaContext *cx, void *user) {
    (void)user;
    importing = veka_state_new_bool(cx, false);
}

static void open_files(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_bool(cx, importing, true);
}

static void opened(VekaContext *cx, const char *const *paths, size_t count, void *user) {
    (void)cx;
    (void)paths;
    (void)user;
    chosen = (int)count;
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *buttons[] = {
        veka_button("Open…", open_files, NULL),
        veka_button("Export…", NULL, NULL),
    };
    VekaElement *group = veka_control_group(buttons, 2, VEKA_CONTROL_GROUP_STYLE_AUTOMATIC);
    const char *types[] = {"png"};
    return veka_file_importer(group, importing, types, 1, true, opened, NULL);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Images", 400, 300, setup, body, NULL);
    return veka_app_run(app);
}
```

## ControlGroup

`ControlGroup(vec![...])` places its buttons side by side, separated by a thin line, in a rounded frame. `.control_group_style(ControlGroupStyle::Palette)` spreads them apart, each in its own frame; `Navigation` keeps them joined, like the Back and Forward buttons of a toolbar. In a system menu (`.context_menu`, menu bar), a group becomes a series of rows, one per button.

In `.vk`:

```vk
ControlGroup {
    Button("Cut") { cut() }
    Button("Copy") { copy() }
}
.controlGroupStyle(.palette)
```

## Open and save files

`.file_importer(is_presented, types, multiple, on_completion)` shows the Open dialog when `is_presented` becomes true, then sets it back to false. `on_completion` receives the chosen paths; it is not called when the user cancels. An empty list of types accepts every file.

`.file_exporter(is_presented, document, type, name, on_completion)` shows the Save dialog and writes a `FileDocument` there; `.file_exporter_bytes` takes a function that gives the bytes at the time of saving.

In `.vk`:

```vk
.fileImporter(isPresented: $importing, allowedContentTypes: ["png", "jpg"], allowsMultipleSelection: true) { paths in
    count = paths.count
}
.fileExporter(isPresented: $exporting, text: notes, defaultFilename: "notes.txt") { path in }
```

The dialogs are those of macOS (`NSOpenPanel`, `NSSavePanel`) and Windows (`IFileOpenDialog`, `IFileSaveDialog`).

## An app without a Dock icon

An app that lives in the menu bar (`menu_bar_extra`) often does not need an icon in the Dock. `App::new().activation_policy(ActivationPolicy::Accessory)` removes it, like `NSApplication.ActivationPolicy.accessory`; its windows still open. In C: `veka_app_activation_policy(app, VEKA_ACTIVATION_POLICY_ACCESSORY)`. On Windows, nothing changes.

## Right to left

In a language written right to left (`.layout_direction(LayoutDirection::RightToLeft)`, or Arabic and Hebrew), sliders, switches, steppers, progress bars and gauges fill from the right, and a horizontal `ScrollView` starts on its right, where its first views are.
