---
title: Present rows and columns
summary: Filter the time slots of a form, then compare their seats in a table.
order: 20
---
Take the input field of the form to filter the time slots. Open this view, type "14" and check that only the 14:00 row remains. Clear the field to get every slot back.

```rust tab
use veka::prelude::*;

fn slots() -> impl View {
    let filter = State::new(String::new());
    let choice = State::new(None::<Key>);
    let pattern = filter.get();
    let hours = [(1i64, "09:00"), (2, "11:00"), (3, "14:00")];
    let visible = hours.into_iter().filter(|(_, h)| h.contains(&pattern)).collect::<Vec<_>>();

    VStack![spacing: 12;
        TextField("Filter by time", filter),
        List![selection: choice;
            ForEach(visible, |(id, time)| Text(*time).id(*id)),
        ],
    ]
    .padding(24)
}
```

```vk tab
view Slots {
    @State var filter = ""
    @State var choice = 0
    let hours = [{ id: 1, time: "09:00" }, { id: 2, time: "11:00" }, { id: 3, time: "14:00" }]
    let visible = hours.filter { s in s.time.contains(filter) }

    VStack(spacing: 12) {
        TextField("Filter by time", text: $filter)
        List(selection: $choice) {
            ForEach(visible) { s in Text(s.time).id(s.id) }
        }
    }
    .padding(24)
}
```

```c tab
#include <string.h>
#include "veka.h"

typedef struct { VekaState *filter, *choice; } Slots;

static void setup(VekaContext *cx, void *user) {
    Slots *s = user;
    s->filter = veka_state_new_string(cx, "");
    s->choice = veka_state_new_int(cx, -1);
}

static VekaElement *slots(VekaContext *cx, void *user) {
    Slots *s = user;
    const char *hours[] = {"09:00", "11:00", "14:00"};
    const char *pattern = veka_state_get_string(cx, s->filter);
    VekaElement *visible[3];
    size_t n = 0;
    for (size_t i = 0; i < 3; i++) {
        if (strstr(hours[i], pattern)) {
            visible[n++] = veka_id(veka_text(hours[i]), (int64_t)i + 1);
        }
    }
    VekaElement *rows[] = {
        veka_text_field("Filter by time", s->filter),
        veka_list(s->choice, visible, n),
    };
    return veka_padding(veka_vstack(12, rows, 2), 24);
}
```

The list scrolls and keeps the selection by identifier. Give each slot a unique identifier that stays the same after a filter or a sort. To try a list with sections and deletions, run `cargo run --example vk -- contacts`.

## Open the chosen rows

One click chooses a row, a double click or Enter opens it. The action gets the identifiers of the chosen rows, in a list and in a table.

```vk
List(selection: $chosen) {
    ForEach(notes) { n in Text(n.title).id(n.id) }
}
.onPrimaryAction { ids in open(ids) }
.rowDraggable(kind: "note") { ids in ids }
```

With `.rowDraggable`, the rows can be dragged to another view or another app, see [Drag and drop](@/docs/guides/drag-and-drop.md). The closure returns one value, or a list of values. When the row under the pointer is one of the chosen ones, they all go together. A row takes its click even when what it shows has a gesture of its own or is `.draggable`. Only a button or another control keeps the click for itself.

In Rust: `.on_primary_action(|keys| …)` and `.row_draggable(|keys| Payload::text("…"))`. In C: `veka_on_primary_action`, and `veka_row_draggable`, whose function adds each item with `veka_row_drag_add`.

## Show the same data in columns

Use a table when you want to read the times and seats side by side. In this standalone view, click the "Seats" header to sort the slots.

```rust tab
use veka::prelude::*;

fn timetable() -> impl View {
    Table(
        vec![("09:00", 4), ("11:00", 1), ("14:00", 3)],
        |s| Key::from(s.0),
        vec![
            TableColumn("Time", |s: &(&str, i32)| Text(s.0)),
            TableColumn("Seats", |s: &(&str, i32)| Text(s.1.to_string()))
                .sort_by_key(|s| s.1),
        ],
    )
}
```

```vk tab
view Timetable {
    let hours = [{ time: "09:00", seats: 4 }, { time: "11:00", seats: 1 }, { time: "14:00", seats: 3 }]

    Table(hours, id: .time) {
        TableColumn("Time", value: .time)
        TableColumn("Seats", value: .seats)
    }
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static const char *times[] = {"09:00", "11:00", "14:00"};
static const int seats[] = {4, 1, 3};

static VekaElement *cell(VekaContext *cx, size_t row, size_t column, void *user) {
    (void)cx;
    (void)user;
    if (column == 0) return veka_text(times[row]);
    char text[16];
    snprintf(text, sizeof text, "%d", seats[row]);
    return veka_text(text);
}

static int32_t compare(size_t a, size_t b, size_t column, void *user) {
    (void)column;
    (void)user;
    return seats[a] - seats[b];
}

static VekaElement *timetable(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    const VekaTableColumn columns[] = {
        {.title = "Time"},
        {.title = "Seats", .sortable = true},
    };
    return veka_table(3, columns, 2, cell, compare, NULL, NULL);
}
```

In Rust, `sort_by_key` picks a sort key per column. In `.vk`, `value: .seats` gives the field used to show and to sort. In C, mark the column sortable and pass a function that compares two rows.

So that your form also works without a mouse, [try focus and shortcuts](@/docs/guides/keyboard-and-focus.md).
