---
title: App menus
summary: The menus of the application with .commands, CommandMenu and CommandGroup, on macOS, on Windows and in a host.
order: 102
---
Veka takes SwiftUI's app menus. `.commands` goes on the root view of the window: `CommandMenu` adds a menu, and `CommandGroup` changes a standard menu (File, Edit, View, Window, Help). On macOS, the menus go into the real menu bar, at the top of the screen. On Windows, `TitleBar` draws them in Veka's title bar, like VS Code or the apps of Windows 11.

This example gives a notepad a "Tools" menu with a shortcut and a checked row, one more row in the File menu, and its own help.

```rust tab
use veka::prelude::*;

fn notepad() -> impl View {
    component(|| {
        let words = State::new(0);
        let wrap = State::new(true);
        VStack![
            MenuBar(),
            Text(format!("Words counted: {}", words.get())),
            Spacer(),
        ]
        .into_element()
        .commands(vec![
            CommandMenu(
                "Tools",
                vec![
                    Button("Count Words", move || words.set(words.get() + 1))
                        .keyboard_shortcut(KeyEquivalent::Character('k'), Modifiers::COMMAND),
                    Toggle("Word Wrap", wrap),
                ],
            ),
            CommandGroup(
                CommandGroupPosition::After,
                CommandGroupPlacement::NewItem,
                vec![Button("New Note", || {})],
            ),
            CommandGroup(
                CommandGroupPosition::Replacing,
                CommandGroupPlacement::Help,
                vec![Button("Notepad Guide", || {})],
            ),
        ])
    })
}
```

```vk tab
view Notepad {
    @State var words = 0
    @State var wrap = true

    VStack {
        MenuBar()
        Text("Words counted: \(words)")
        Spacer()
    }
    .commands {
        CommandMenu("Tools") {
            Button("Count Words") { words += 1 }
                .keyboardShortcut("k")
            Toggle("Word Wrap", isOn: $wrap)
        }
        CommandGroup(after: .newItem) {
            Button("New Note") {}
        }
        CommandGroup(replacing: .help) {
            Button("Notepad Guide") {}
        }
    }
}
```

```c tab
#include "veka.h"

static VekaState *words;

static void states(VekaContext *cx, void *user) {
    (void)user;
    words = veka_state_new_int(cx, 0);
}

static void count(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_int(cx, words, veka_state_get_int(cx, words) + 1);
}

static VekaElement *notepad(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *tools[] = {
        veka_keyboard_shortcut(veka_button("Count Words", count, NULL), "k", VEKA_MODIFIER_COMMAND),
    };
    VekaElement *new_items[] = {veka_button("New Note", NULL, NULL)};
    VekaElement *help[] = {veka_button("Notepad Guide", NULL, NULL)};
    VekaElement *menus[] = {
        veka_command_menu("Tools", tools, 1),
        veka_command_group(VEKA_COMMAND_GROUP_POSITION_AFTER, VEKA_COMMAND_GROUP_PLACEMENT_NEW_ITEM, new_items, 1),
        veka_command_group(VEKA_COMMAND_GROUP_POSITION_REPLACING, VEKA_COMMAND_GROUP_PLACEMENT_HELP, help, 1),
    };
    VekaElement *content[] = {veka_menu_bar(), veka_text("Notepad")};
    return veka_commands(veka_vstack(0, content, 2), menus, 3);
}

VekaElement *notepad_view(void) {
    return veka_view(states, notepad, NULL);
}
```

## The menus

- `CommandMenu("Title", rows)` adds a menu after the View menu. Its rows are made like those of `Menu`: a `Button` (with its `.keyboard_shortcut`), a `Toggle` (a checked row), a `Menu` (a submenu), a `Picker` (a submenu of choices), a `Section`, a `Divider`, and `.disabled(true)` for a dimmed row.
- `CommandGroup(position, placement, rows)` puts rows into a standard menu: `After` a group, `Before` it, or `Replacing` it. The placements are SwiftUI's: `NewItem`, `SaveItem`, `ImportExport`, `Printing` (File), `Undo`, `Pasteboard`, `TextEditing`, `TextFormatting` (Edit), `Toolbar`, `Sidebar` (View), `WindowSize`, `WindowArrangement`, `WindowList` (Window), `Help`, and those of the app menu on macOS (`AppInfo`, `AppSettings`, `SystemServices`, `AppVisibility`, `AppTermination`). In `.vk`, it is `CommandGroup(after: .newItem) { … }`.
- An empty menu is not shown. The standard menus have their system rows: Undo, Cut, Copy, Paste, Select All, and on macOS Hide, Quit, Minimize, Full Screen. They act on the focused view or on the window. The titles of the standard menus are in English for now.
- The shortcuts of the rows work even when no menu is open, and even without a menu bar on screen. Check marks and dimmed rows are read again each time the menus change.
- The name of the app in its menus ("About Notes", "Quit Notes") is the one the system shows, or that of the program. `set_app_name("Notes")` changes it.

## On macOS

- The system menu bar shows the menus of the front window. The system adds the list of windows to the Window menu and a search field to the Help menu.
- Hide, Quit, Minimize, Zoom and Full Screen are done by the system itself. Quit asks every window to close, like ⌘Q.

## On Windows

- `TitleBar` shows the menus in the title bar drawn by Veka, before the title. With the system title bar, put `MenuBar()` yourself at the top of the window.
- A click opens a menu, and the pointer moves from title to title while a menu is open. Alt and the first letter of a title open it from the keyboard, F10 opens the first one. ← and → move from menu to menu, Escape closes.
- The Quit row (Alt+F4) of the File menu asks every window to close.

## In a host

- `veka_host_menu_bar(host, mac)` gives the menu bar as JSON, for a host that shows it itself (its window's menu bar, or macOS's): `{"menus":[{"title":"File","role":"file","items":[…]}]}`. Each row has an `id`, a `title`, a `shortcut` (`"ctrl+o"`), `enabled`, `checked` and `standard` (`"copy"`, `"quit"`…).
- `veka_host_perform_menu_item(host, id)` runs the chosen row. It returns 1 when the row asks to quit the app.
