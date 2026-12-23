---
title: Adjust the layout
summary: Put a badge on a button, mask an image, keep a title on one line and choose what goes in front.
order: 95
---
Stacks place views one after the other. These modifiers, the same as in SwiftUI, set the rest: a view in front of or behind another, a mask, the ideal size, the priority in a stack, a position and the drawing order.

This example shows a button with a badge, a round avatar and a title that does not wrap.

```rust tab
use veka::prelude::*;
use veka::ui::views::Alignment2D;

fn header() -> impl View {
    let badge = Text("3")
        .font(Font::Caption)
        .foreground(Color::White)
        .padding_hv(6, 2)
        .background_shape(Color::hex(0xFF3B30), Shape::Capsule);
    HStack![spacing: 16;
        Button("Inbox", || {}).overlay_aligned(Alignment2D::TOP_TRAILING, badge),
        Rectangle().fill(Token::Blue).frame(48, 48).mask(Circle()),
        Text("A title that keeps its line").fixed_size(),
    ]
    .padding(16)
}
```

```vk tab
view Header {
    HStack(spacing: 16) {
        Button("Inbox") { }
            .overlay(alignment: .topTrailing) {
                Text("3")
                    .font(.caption)
                    .foregroundStyle(.white)
                    .padding(horizontal: 6, vertical: 2)
                    .background(.red, shape: .capsule)
            }
        Rectangle().fill(.Blue).frame(width: 48, height: 48).mask { Circle() }
        Text("A title that keeps its line").fixedSize()
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static void nothing(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
}

static VekaElement *header(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *badge = veka_background(
        veka_padding(veka_foreground(veka_font(veka_text("3"), VEKA_FONT_CAPTION), veka_hex(0xFFFFFF)), 4),
        veka_hex(0xFF3B30));
    VekaElement *views[] = {
        veka_overlay(veka_button("Inbox", nothing, NULL), badge, VEKA_ALIGNMENT2D_TOP_TRAILING),
        veka_mask(veka_frame(veka_fill(veka_rectangle(), veka_hex(0x007AFF)), 48, 48), veka_circle(),
                  VEKA_ALIGNMENT2D_CENTER),
        veka_fixed_size(veka_text("A title that keeps its line"), true, true),
    };
    return veka_padding(veka_hstack(16, views, 3), 16);
}
```

## A view in front of or behind another

- `.overlay(alignment:) { … }` puts a view in front, at the size of the original view. The alignment places a badge in a corner (`.topTrailing`).
- `.background(alignment:) { … }` puts a view behind. `.background(.blue)` remains the way to paint a color.
- `.mask { Circle() }` only shows the view where the mask is opaque.

In Rust, these modifiers are written `overlay`, `overlay_aligned`, `background_view`, `background_view_aligned`, `mask` and `mask_aligned`. In C, `veka_overlay`, `veka_background_view` and `veka_mask` take a `VekaAlignment2d`.

## Size and place in a stack

- `.fixedSize()` gives the view its ideal size: a text no longer wraps. `.fixedSize(horizontal: true, vertical: false)` does it on one axis only.
- `.layoutPriority(1)` serves the view first in a stack. The others share what is left and shrink first.
- `.frame(width:height:alignment:)` aligns the content in the frame on both axes (`.topLeading`, `.bottom`…). In Rust, add `.frame_alignment(Alignment2D::BOTTOM_TRAILING)` after the `frame`.

## Place and layer

- `.position(x:y:)` puts the center of the view at a point of the proposed room, which it takes entirely.
- `.zIndex(1)` draws the view above its neighbors, and it receives the click, even when it comes first in a `ZStack`.
