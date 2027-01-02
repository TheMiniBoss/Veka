---
title: Turn, zoom and hold a picture
summary: React to clicks, drags, pinches, turns and long presses.
order: 75
---
Put two fingers on the trackpad over the square: turn them, or move them apart. Then hold the button down for half a second: the square goes back to its place.

```rust tab
use veka::prelude::*;

fn photo() -> impl View {
    let angle = State::new(0.0_f32);
    let zoom = State::new(1.0_f32);
    let note = State::new(String::from("Turn me, pinch me, hold me"));

    VStack![spacing: 12;
        Rectangle()
            .fill(Token::Accent)
            .frame(160, 120)
            .scale_effect(zoom.get())
            .rotation_effect(angle.get())
            .gesture(RotateGesture::new().on_changed(move |v| angle.set(v.rotation)))
            .gesture(MagnifyGesture::new().on_changed(move |v| zoom.set(v.magnification)))
            .on_long_press(move || {
                angle.set(0.0);
                zoom.set(1.0);
                note.set("Straight again".into());
            }),
        Text(note.get()),
    ]
    .padding(40)
}
```

```vk tab
view Photo {
    @State var angle = 0.0
    @State var zoom = 1.0
    @State var note = "Turn me, pinch me, hold me"

    VStack(spacing: 12) {
        Rectangle()
            .fill(.accent)
            .frame(width: 160, height: 120)
            .scaleEffect(zoom)
            .rotationEffect(angle)
            .gesture(RotateGesture().onChanged { v in angle = v.rotation })
            .gesture(MagnifyGesture().onChanged { v in zoom = v.magnification })
            .onLongPressGesture {
                angle = 0
                zoom = 1
                note = "Straight again"
            }
        Text(note)
    }
    .padding(40)
}
```

```c tab
#include "veka.h"

typedef struct { VekaState *angle, *note; } Photo;

static void setup(VekaContext *cx, void *user) {
    Photo *p = user;
    p->angle = veka_state_new_number(cx, 0);
    p->note = veka_state_new_string(cx, "Turn me, pinch me, hold me");
}

static void turned(VekaContext *cx, float degrees, float x, float y, void *user) {
    (void)x; (void)y;
    Photo *p = user;
    veka_state_set_number(cx, p->angle, degrees);
}

static void held(VekaContext *cx, float x, float y, void *user) {
    (void)x; (void)y;
    Photo *p = user;
    veka_state_set_number(cx, p->angle, 0);
    veka_state_set_string(cx, p->note, "Straight again");
}

static VekaElement *photo(VekaContext *cx, void *user) {
    Photo *p = user;
    VekaElement *square = veka_frame(veka_rectangle(), 160, 120);
    square = veka_rotation_effect(square, (float)veka_state_get_number(cx, p->angle));
    square = veka_rotate_gesture(square, turned, NULL, p);
    square = veka_long_press_gesture(square, 0.5, 10, held, NULL, VEKA_GESTURE_PRIORITY_NORMAL, p);
    VekaElement *rows[] = { square, veka_text(veka_state_get_string(cx, p->note)) };
    return veka_padding(veka_vstack(12, rows, 2), 40);
}
```

## Choose the gesture

| Gesture | What it gives |
| --- | --- |
| `SpatialTapGesture` | A click, a double click (`count`), where it happened and with which button. |
| `DragGesture` | The place, the distance and the speed of the pointer while it is held. |
| `LongPressGesture` | A press that lasts `minimum_duration` seconds without moving more than `maximum_distance` points. `on_changed` says whether the view is being held, to show it. |
| `MagnifyGesture` | The scale of a pinch, 1 at the start. On Windows, Ctrl and the wheel do the same. |
| `RotateGesture` | The turn of two fingers in degrees, clockwise, as `rotation_effect` takes it. |

When a click is enough, `on_tap` (`.onTapGesture`) is shorter, and a screen reader can run it. `on_long_press` (`.onLongPressGesture`) is the short form of the long press.

## Put several on one view

The same fingers can turn and zoom: both gestures of the example work at once. For the others, the first one recognized wins. A view with `on_tap` and a long press runs one or the other: once the long press is recognized, letting go is no longer a click.

`simultaneous_gesture` lets a gesture go on along with the others. `high_priority_gesture` asks it before those of the views inside.

## Offer another way

Not everyone has a trackpad, and nothing on the screen announces a long press. Give the same action a button, a menu line or a key, as [the accessibility advice](@/design/accessibility.md) asks.

Go on with [the keyboard and the focus](@/docs/guides/keyboard-and-focus.md).
