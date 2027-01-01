---
title: Drop a time slot into an area
summary: Send data from one view to another by dragging it.
order: 70
---
Drag "14:00" onto "Drop here". The area accepts data of type `slot`, defined by this example. The text at the bottom shows the value received.

```rust tab
use veka::prelude::*;

fn drop_demo() -> impl View {
    let received = State::new(String::from("No slot"));
    let source = Text("14:00")
        .frame(72, 48)
        .background(Token::Fill)
        .draggable(Payload::new("slot", "14:00"));
    let target = Text("Drop here")
        .frame(128, 48)
        .background(Token::Fill)
        .drop_destination(&["slot"], move |items, _| {
            if let Some(time) = items.first().and_then(|item| item.as_text()) {
                received.set(time.to_owned());
            }
        });

    VStack![spacing: 12;
        HStack![spacing: 24; source, target],
        Text(received.get()),
    ]
    .padding(24)
}
```

```vk tab
view Drop {
    @State var received = "No slot"

    VStack(spacing: 12) {
        HStack(spacing: 24) {
            Text("14:00").frame(72, 48).background(.Fill)
                .draggable("14:00", kind: "slot")
            Text("Drop here").frame(128, 48).background(.Fill)
                .dropDestination(for: ["slot"]) { items, location in
                    received = items[0]
                }
        }
        Text(received)
    }
    .padding(24)
}
```

```c tab
#include <string.h>
#include "veka.h"

static void setup(VekaContext *cx, void *user) {
    *(VekaState **)user = veka_state_new_string(cx, "No slot");
}

static void receive(VekaContext *cx, const VekaDragItem *items, size_t count,
                     float x, float y, void *user) {
    (void)x;
    (void)y;
    char time[32];
    if (count == 0 || items[0].len >= sizeof time) return;
    memcpy(time, items[0].data, items[0].len);
    time[items[0].len] = '\0';
    veka_state_set_string(cx, *(VekaState **)user, time);
}

static VekaElement *drop_demo(VekaContext *cx, void *user) {
    const char *types[] = {"slot"};
    VekaElement *source = veka_background_paint(veka_frame(veka_text("14:00"), 72, 48),
        veka_token("Fill", VEKA_HIERARCHY_PRIMARY));
    VekaElement *target = veka_background_paint(veka_frame(veka_text("Drop here"), 128, 48),
        veka_token("Fill", VEKA_HIERARCHY_PRIMARY));
    VekaElement *areas[] = {
        veka_draggable(source, "slot", (const uint8_t *)"14:00", 5),
        veka_drop_destination(target, types, 1, receive, NULL, user),
    };
    VekaElement *rows[] = {
        veka_hstack(24, areas, 2),
        veka_text(veka_state_get_string(cx, *(VekaState **)user)),
    };
    return veka_padding(veka_vstack(12, rows, 2), 24);
}
```

In C, pass the address of a variable `VekaState *received = NULL` to the window's functions.

## Choose the data you carry

The source ties the value "14:00" to a type. The target only receives items whose type is in its list. The position of the drop is given in points in the target. Here, only the value matters.

In C, the received bytes are valid during the callback and the text is not zero-terminated. The example copies it into a buffer before writing the state. In `.vk`, the items are already given as values.

To receive a file, declare the `file` type. The value received is the path of the file. Also keep an [action reachable from the keyboard](@/docs/guides/keyboard-and-focus.md) for the tasks you offer by drag and drop.

## Show what is carried

By default, the view itself follows the pointer, see-through. Give a preview when the source is large or when it does not clearly say what goes, for example a library row that drops a whole view:

```vk
Label("Button", systemImage: "rectangle.fill")
    .draggable("Button", kind: "component") {
        Text("Button").padding(8).background(.Fill)
    }
```

In Rust, `draggable_preview(payload, preview)` does the same. The preview keeps its ideal size and centers on the pointer during the drag.

## Copy, move or link

A drop copies: the item stays where it was. A source that lets it leave says so with `.dragOperations`, and learns what became of it with `.onDragEnded`. A destination lists what it does with `.dropOperations`: the keys held choose among them, and without a key the first one that the source allows is used.

```vk
Text(name)
    .draggable(name)
    .dragOperations(["move", "copy"])
    .onDragEnded { operation in
        if operation == "move" { remove(name) }
    }

Column()
    .dropDestination(for: ["text"]) { items, location, operation in
        add(items[0])
    }
    .dropOperations(["move", "copy"])
```

The keys are those of the system. On Windows, Ctrl copies, Shift moves, and Alt or Ctrl+Shift links. On macOS, ⌥ copies, ⌘ moves, and ⌃ or ⌥⌘ links. The pointer shows the operation over other apps, and `.dropHint` can name it in yours.

`.dropOperation { items, location, requested, allowed in … }` chooses for each drag, for example a move on the same disk and a copy to another one. It returns `"copy"`, `"move"`, `"link"`, or `"none"` to refuse the drag there.

This also works with the other apps, in both directions. When **files** are moved, the app that receives them moves them on the disk, and the source only updates what it shows. A destination that takes a `file` with a move must therefore move the file itself. For anything else, the source removes its item.

In Rust: `drag_operations(&[DropOperation::Move])`, `on_drag_ended(|operation| …)`, `drop_operations(&[…])` and `drop_operation(|proposal| …)`. The function of the destination reads `drop_operation()`. In C: `veka_drag_operations`, `veka_on_drag_ended`, `veka_drop_operations`, `veka_drop_operation_with` and `veka_drop_operation`.

## Drop onto a preview

An editor that shows a `.vk` file in a `VkPreview` can receive a drop on the views of that file with `.onSourceDrop`. During the drag, the targeted view is outlined and an insertion line shows where the drop will land. The previewed app never receives the drag:

```vk
VkPreview(source: code, view: "Home")
    .onSourceDrop(for: ["component"]) { items, place in
        // place : { line, column, chain, edge }
        insert(items[0], place)
    }
```

`place` gives the declaration under the pointer, like `.sourcePicker`: `line`, `column` and `chain`, the list that starts with that declaration and goes on with those that contain it. `edge` is `"before"` or `"after"` depending on the half of the targeted view, along its parent stack (top and bottom in a `VStack`, left and right in an `HStack`). It is `"inside"` on an empty container. In Rust, `on_source_drop(kinds, |items, place| …)` gives a `SourceDrop`.

If your interface needs to [show an image or draw a shape](@/docs/guides/images-and-canvas.md), use the views of the next guide.
