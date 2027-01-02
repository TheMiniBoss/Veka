---
title: Build a form
summary: Collect a name, preferences and a time slot, then show a confirmation.
order: 10
---
Create a booking form. Type a name, choose the options, then click "Book" or press Enter from the field. The view shows a confirmation if the name was filled in.

In Rust, replace the view function of your [first window](@/docs/start/first-window.md) with `booking`. In `.vk`, save `booking.vk` then run `veka booking.vk`. In C, reuse the `main` of [the C form example](https://github.com/TheMiniBoss/Veka/blob/main/examples/c/sign_up_form.c), with `Booking b = {0}`, then pass `setup`, `booking` and `&b` to `veka_app_add_window`.

```rust tab
use veka::prelude::*;

fn booking() -> impl View {
    let name = State::new(String::new());
    let reminder = State::new(false);
    let seats = State::new(1.0f64);
    let slot = State::new(0i64);
    let message = State::new(String::new());
    let book = move || {
        message.set(if name.get().is_empty() {
            "Enter a name.".into()
        } else {
            format!("Booked for {}.", name.get())
        });
    };

    VStack![alignment: Alignment::Leading, spacing: 12;
        Text("Name"),
        TextField("Ana Martin", name).frame_width(280),
        Toggle("Get a reminder", reminder),
        Text(format!("Seats: {:.0}", seats.get())),
        Slider(seats, 1.0..=4.0).step(1.0),
        Picker("Time slot", slot, [(0, "Morning"), (1, "Afternoon")]),
        Button("Book", book),
        Text(message.get()),
    ]
    .on_submit(book)
    .padding(24)
}
```

```vk tab
view Booking {
    @State var name = ""
    @State var reminder = false
    @State var seats = 1.0
    @State var slot = 0
    @State var message = ""

    VStack(alignment: .leading, spacing: 12) {
        Text("Name")
        TextField("Ana Martin", text: $name).frame(width: 280)
        Toggle("Get a reminder", isOn: $reminder)
        Text("Seats: \(seats)")
        Slider(value: $seats, in: 1.0...4.0, step: 1)
        Picker("Time slot", selection: $slot) {
            Text("Morning").tag(0)
            Text("Afternoon").tag(1)
        }
        Button("Book") {
            message = name == "" ? "Enter a name." : "Booked for \(name)."
        }
        Text(message)
    }
    .onSubmit {
        message = name == "" ? "Enter a name." : "Booked for \(name)."
    }
    .padding(24)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

typedef struct {
    VekaState *name, *reminder, *seats, *slot, *message;
} Booking;

static void setup(VekaContext *cx, void *user) {
    Booking *b = user;
    b->name = veka_state_new_string(cx, "");
    b->reminder = veka_state_new_bool(cx, false);
    b->seats = veka_state_new_number(cx, 1);
    b->slot = veka_state_new_int(cx, 0);
    b->message = veka_state_new_string(cx, "");
}

static void book(VekaContext *cx, void *user) {
    Booking *b = user;
    const char *name = veka_state_get_string(cx, b->name);
    char message[256];
    if (*name) {
        snprintf(message, sizeof message, "Booked for %s.", name);
        veka_state_set_string(cx, b->message, message);
    } else {
        veka_state_set_string(cx, b->message, "Enter a name.");
    }
}

static VekaElement *booking(VekaContext *cx, void *user) {
    Booking *b = user;
    const char *options[] = {"Morning", "Afternoon"};
    char seats[32];
    snprintf(seats, sizeof seats, "Seats: %.0f", veka_state_get_number(cx, b->seats));
    VekaElement *rows[] = {
        veka_text("Name"),
        veka_frame(veka_text_field("Ana Martin", b->name), 280, -1),
        veka_toggle("Get a reminder", b->reminder),
        veka_text(seats),
        veka_slider(b->seats, 1, 4, 1),
        veka_picker("Time slot", b->slot, options, 2, VEKA_PICKER_STYLE_SEGMENTED),
        veka_button("Book", book, b),
        veka_text(veka_state_get_string(cx, b->message)),
    };
    VekaElement *view = veka_vstack_aligned(12, VEKA_ALIGNMENT_LEADING, rows, 8);
    return veka_padding(veka_on_submit(view, book, b), 24);
}
```

## Bind each control to its value

1. Put a visible label above the `TextField`. "Ana Martin" is a placeholder shown while the field is empty. The field writes into `name`.
2. Bind `Toggle` to a boolean and `Slider` to a number. The slider here moves one seat at a time, from 1 to 4.
3. Bind `Picker` to the identifier of the choice. In `.vk`, `.tag(1)` ties "Afternoon" to the value `1`. In C, the state holds the index in the array of options.
4. Handle the click and the submission from the field. The example only checks that there is a name and shows a local message.

If the time slots multiply, [show them in a list or a table](@/docs/guides/lists-and-tables.md).
