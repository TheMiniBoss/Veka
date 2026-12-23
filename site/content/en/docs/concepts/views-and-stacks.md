---
title: Put views together with stacks
summary: Place the items of a card under one another, side by side or in layers.
order: 10
---
Create a card with a badge on a rounded background and a title beside it. In Rust, use this function as the view of your window. In `.vk`, save `Card` in a file and open it with `veka`. In C, pass `card` as the function that builds the window.

```rust tab
use veka::prelude::*;

fn card() -> impl View {
    VStack![alignment: Alignment::Leading, spacing: 8;
        HStack![spacing: 8;
            ZStack![
                RoundedRectangle(8).fill(Token::Blue).frame(32, 32),
                Circle().fill(Color::White).frame(12, 12),
            ],
            Text("Workshop").font(Font::Headline),
        ],
        Text("Two seats available"),
    ]
    .padding(16)
}
```

```vk tab
view Card {
    VStack(alignment: .leading, spacing: 8) {
        HStack(spacing: 8) {
            ZStack {
                RoundedRectangle(8).fill(.Blue).frame(32, 32)
                Circle().fill(.white).frame(12, 12)
            }
            Text("Workshop").font(.headline)
        }
        Text("Two seats available")
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static VekaElement *card(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *badge[] = {
        veka_frame(veka_fill_paint(veka_rounded_rect(8),
            veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 32, 32),
        veka_frame(veka_fill(veka_circle(), veka_hex(0xFFFFFF)), 12, 12),
    };
    VekaElement *heading[] = {
        veka_zstack(badge, 2),
        veka_font(veka_text("Workshop"), VEKA_FONT_HEADLINE),
    };
    VekaElement *rows[] = {
        veka_hstack(8, heading, 2),
        veka_text("Two seats available"),
    };
    return veka_padding(veka_vstack_aligned(8, VEKA_ALIGNMENT_LEADING, rows, 2), 16);
}
```

## Put each item on the right axis

- `VStack` puts the title above the text. The `leading` alignment lines them up on the leading edge, on the left here.
- `HStack` puts the badge and the title side by side. `spacing` sets the gap between the children of the stack.
- `ZStack` lays the children on top of one another in the order you write them. The circle comes after the rectangle and is drawn in front of it.

A view describes what should be shown. A **modifier** applies to a view or to a whole stack. Here, `frame` sets the size of the shapes, `font` changes the title and `padding` adds space around the outer stack. In C, the view to modify is the first argument of the function.

To vary what the card shows, [bind a view to a state](@/docs/concepts/state.md).
