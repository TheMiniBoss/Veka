---
title: Undo and redo
summary: The window's history (UndoManager), withUndo, the Edit menu and ⌘Z / Ctrl+Z.
order: 104
---
Each Veka window has an undo history, like SwiftUI's `UndoManager`. A change registers in it the action that undoes it. ⌘Z and ⌘⇧Z on Mac, Ctrl+Z and Ctrl+Y on Windows, as well as the lines of the Edit menu, undo and redo with no extra code. The menu shows the name of the step: "Undo Add".

This example adds points to a score, and each addition can be undone.

```rust tab
use veka::prelude::*;

fn score() -> impl View {
    component(|| {
        let points = State::new(0);
        let undo = Environment::undo_manager();
        VStack![spacing: 12;
            Text(format!("{} points", points.get())),
            Button("Add 10", move || points.set_undoable("Add", points.get() + 10)),
            Button(undo.undo_menu_title(), {
                let undo = undo.clone();
                move || {
                    undo.undo();
                }
            })
            .disabled(!undo.can_undo()),
        ]
        .padding(16)
    })
}
```

```vk tab
view Score {
    @State var points = 0
    @Environment(\.undoManager) var undo

    VStack(spacing: 12) {
        Text("\(points) points")
        Button("Add 10") {
            withUndo("Add") { points += 10 }
        }
        Button(undo.undoMenuItemTitle) { undo.undo() }
            .disabled(!undo.canUndo)
    }
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include <stdint.h>
#include "veka.h"

static VekaState *points;

static void states(VekaContext *cx, void *user) {
    (void)user;
    points = veka_state_new_int(cx, 0);
}

/* Puts the old value back, and registers what redoes it (Redo). */
static void restore(VekaContext *cx, void *user) {
    int64_t old = (int64_t)(intptr_t)user;
    int64_t current = veka_state_get_int(cx, points);
    veka_state_set_int(cx, points, old);
    veka_undo_register("Add", restore, (void *)(intptr_t)current, NULL);
}

static void add(VekaContext *cx, void *user) {
    (void)user;
    int64_t old = veka_state_get_int(cx, points);
    veka_state_set_int(cx, points, old + 10);
    veka_undo_register("Add", restore, (void *)(intptr_t)old, NULL);
}

static void undo_last(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_undo_undo();
}

static VekaElement *score(VekaContext *cx, void *user) {
    (void)user;
    char text[32];
    snprintf(text, sizeof text, "%lld points", (long long)veka_state_get_int(cx, points));
    VekaElement *views[] = {
        veka_text(text),
        veka_button("Add 10", add, NULL),
        veka_disabled(veka_button("Undo", undo_last, NULL), !veka_undo_can_undo(false)),
    };
    return veka_padding(veka_vstack(12, views, 3), 16);
}

VekaElement *score_view(void) {
    return veka_view(states, score, NULL);
}
```

## Register a change

- `register("Rename", action)` (Rust), `undo.register("Rename") { … }` (`.vk`) and `veka_undo_register` (C) register the action that undoes a change. When Undo runs it, what it registers in turn becomes the Redo step, and vice versa.
- The shortcuts make these two registrations for you: `state.set_undoable("Add", value)` for a `State`, `shared.update_undoable("Rename", |d| …)` for a `Shared` model (the type must be `Clone`), and `withUndo("Add") { … }` in `.vk`, which remembers the old value of each `@State` and of each field of an `@Observable` object changed in the closure.
- A new change forgets what could be redone.

## Steps

- What a single click or a single key registers forms a single step. `group("Move", || …)` (Rust), `undo.group("Move") { … }` (`.vk`) or `veka_undo_begin_group` / `veka_undo_end_group` (C) group more, or give the step a name.
- `can_undo`, `can_redo`, `undo_action_name` and `undo_menu_title` (in `.vk`: `canUndo`, `canRedo`, `undoActionName`, `undoMenuItemTitle`) describe the history. The views that read them update on their own.
- `set_levels_of_undo(n)` keeps at most `n` steps (no limit by default), and `remove_all()` forgets them all, for instance after opening another document.

## Text fields

As on macOS, a text field keeps its own history while it has focus: ⌘Z undoes the typing bit by bit there. When it loses focus, all its typing becomes a single step of the window, "Undo Typing". A `TextEditor` under `.window_undo` (a document's code) keeps its own.

## One history per document

`.undo_manager(UndoManager::new())` gives the views it surrounds their own history, for instance one per document. The actions of these views, ⌘Z when the focus is there and the text fields they contain use it instead of the window's.
