---
title: Accessibility
summary: VoiceOver and Narrator, the accessibility… modifiers, actions and increased contrast.
order: 105
---
Veka describes each window to screen readers: VoiceOver on Mac, Narrator and NVDA on Windows. Buttons, switches, sliders, text fields, lists, tabs, menus and sheets say by themselves what they are, their name and value, and can be activated, adjusted or filled without a mouse. The `accessibility…` modifiers, the same as SwiftUI's, add what Veka cannot guess.

This example gives a title, a name to a button that only has a symbol, and a rating adjusted by swiping up or down.

```rust tab
use veka::prelude::*;

fn review() -> impl View {
    component(|| {
        let stars = State::new(3);
        VStack![spacing: 12;
            Text("Your review").accessibility_add_traits(AccessibilityTraits::IS_HEADER),
            Text(format!("{} stars", stars.get()))
                .accessibility_label("Rating")
                .accessibility_value(format!("{} of 5", stars.get()))
                .accessibility_adjustable_action(move |direction| match direction {
                    AccessibilityAdjustmentDirection::Increment => stars.set((stars.get() + 1).min(5)),
                    AccessibilityAdjustmentDirection::Decrement => stars.set((stars.get() - 1).max(0)),
                }),
            Button("×", move || stars.set(0)).accessibility_label("Clear the rating"),
        ]
        .padding(16)
    })
}
```

```vk tab
view Review {
    @State var stars = 3

    VStack(spacing: 12) {
        Text("Your review").accessibilityAddTraits(.isHeader)
        Text("\(stars) stars")
            .accessibilityLabel("Rating")
            .accessibilityValue("\(stars) of 5")
            .accessibilityAdjustableAction { direction in
                if direction == .increment {
                    stars = min(stars + 1, 5)
                } else {
                    stars = max(stars - 1, 0)
                }
            }
        Button("×") { stars = 0 }
            .accessibilityLabel("Clear the rating")
    }
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include <stdbool.h>
#include <stdint.h>
#include "veka.h"

static VekaState *stars;

static void states(VekaContext *cx, void *user) {
    (void)user;
    stars = veka_state_new_int(cx, 3);
}

static void adjust(VekaContext *cx, bool up, void *user) {
    (void)user;
    int64_t n = veka_state_get_int(cx, stars) + (up ? 1 : -1);
    veka_state_set_int(cx, stars, n < 0 ? 0 : n > 5 ? 5 : n);
}

static void clear(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_int(cx, stars, 0);
}

static VekaElement *review(VekaContext *cx, void *user) {
    (void)user;
    int64_t n = veka_state_get_int(cx, stars);
    char text[32], value[32];
    snprintf(text, sizeof text, "%lld stars", (long long)n);
    snprintf(value, sizeof value, "%lld of 5", (long long)n);
    VekaElement *rating = veka_accessibility_label(veka_text(text), "Rating");
    rating = veka_accessibility_value(rating, value);
    VekaElement *views[] = {
        veka_accessibility_add_traits(veka_text("Your review"), VEKA_TRAIT_HEADER),
        veka_accessibility_adjustable_action(rating, adjust, NULL),
        veka_accessibility_label(veka_button("×", clear, NULL), "Clear the rating"),
    };
    return veka_padding(veka_vstack(12, views, 3), 16);
}

VekaElement *review_view(void) {
    return veka_view(states, review, NULL);
}
```

## Name and describe

- `accessibility_label` (`.accessibilityLabel`, `veka_accessibility_label`) replaces what the screen reader says. Give one to every button that only has a symbol or an image.
- `accessibility_value` says the state of the view ("3 of 5"), and `accessibility_hint` what the action does when it is not obvious.
- An image without a name is ignored, as decoration. `accessibility_hidden(true)` also hides a view that adds nothing when heard.
- `accessibility_identifier` gives a stable name for automated tests, which the screen reader does not say.

## What a view is

- `accessibility_add_traits` and `accessibility_remove_traits` (`.isHeader`, `.isButton`, `.isSelected`, `.isLink`, `.isImage`, `.isToggle`, `.isModal`, `.isSearchField`, `.isStaticText`, `.updatesFrequently`) change what the view says it is. A switch of your own takes `.isToggle`, with `.isSelected` when it is on.
- `accessibility_heading(.h1 … .h6)` makes it a heading of a given level: VoiceOver moves from heading to heading with the rotor.

## Group

`accessibility_element(children:)` turns a stack into a single reading step: `.combine` reads the texts of its views one after the other ("Ada 10:30"), `.ignore` only says its own name, `.contain` keeps its views as separate elements. `accessibility_sort_priority` changes the reading order within one container: the highest first.

## Act

- `on_tap` (`.onTapGesture`) on an element is what the screen reader's press runs (VO+Space): a control of your own needs nothing more. What only takes a key or a drag needs an action below.
- `accessibility_action(named:)` adds an action to the screen reader's action menu ("Delete"), useful for what needs a gesture or a hover.
- `accessibility_adjustable_action` makes the view adjustable like a slider: the closure receives `.increment` or `.decrement`.
- `accessibility_focused($binding)` follows the screen reader's focus, and moves it when the value changes.

## Say what changes

`announce("3 results")` (the same in `.vk`, `veka_announce` in C) makes the screen reader say what changed elsewhere than where the person is: a search that ended, a file saved. Nothing shows on the screen. `announce_with("Not saved", AnnouncementPriority::High)`, or `announce("Not saved", priority: .high)` in `.vk`, cuts what it is saying: keep it for errors.

## Display settings

`Environment` gives `increase_contrast` ("Increase contrast" on Mac, high contrast on Windows) and `differentiate_without_color`. Veka updates them when the user changes them.

## In a host application

A Veka view set in a window of another application (Unreal, a game engine) is described too. `veka_host_set_native_window` gives Veka the native window and the place of the view. On Windows, the application passes `WM_GETOBJECT` to `veka_host_handle_wm_getobject`. `veka_host_accessibility_nodes` gives the tree to an application that has its own accessibility system.
