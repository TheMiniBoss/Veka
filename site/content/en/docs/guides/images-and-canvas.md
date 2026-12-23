---
title: Show an image and draw a marker
summary: Keep a logo's proportions and draw a line as wide as the view.
order: 80
---
Put the Veka logo above a marker. `Image` shows the file and `Canvas` draws a line that follows the available width.

```rust tab
use veka::prelude::*;

fn preview() -> impl View {
    let bytes = include_bytes!("logo.png");
    let logo = ImageData::decode(bytes).expect("valid logo.png");

    VStack![spacing: 12;
        Image(logo).scaled_to_fit().frame(120, 80),
        Canvas(|ctx, size| {
            let y = size.height / 2.0;
            ctx.stroke(Path::line(Point::new(0.0, y), Point::new(size.width, y)),
                Token::Separator, 1.0);
        })
        .frame_height(16),
    ]
    .padding(24)
}
```

```vk tab
view Preview {
    @State var logo = loadImage("crates/veka/examples/vk/logo.png")

    VStack(spacing: 12) {
        Image(logo).scaledToFit().frame(120, 80)
        Canvas { ctx, size in
            let y = size.height / 2
            ctx.stroke(Path.line(from: [0, y], to: [size.width, y]), .Separator, lineWidth: 1)
        }
        .frame(height: 16)
    }
    .padding(24)
}
```

```c tab
#include "veka.h"

static void marker(VekaCanvasCtx *ctx, float width, float height, void *user) {
    (void)user;
    float y = height / 2;
    VekaPath *line = veka_path_new();
    veka_path_move_to(line, 0, y);
    veka_path_line_to(line, width, y);
    veka_canvas_stroke_paint(ctx, line,
        veka_token("Separator", VEKA_HIERARCHY_PRIMARY), NULL);
    veka_path_free(line);
}

static VekaElement *preview(const uint8_t *png, size_t length) {
    VekaElement *logo = veka_image_decode(png, length);
    if (!logo) return veka_text("Unreadable image");
    VekaElement *rows[] = {
        veka_frame(veka_modifier(logo, "scaledToFit", NULL, 0), 120, 80),
        veka_frame(veka_canvas(marker, NULL), -1, 16),
    };
    return veka_padding(veka_vstack(12, rows, 2), 24);
}
```

In Rust, copy `logo.png` from `crates/veka/examples/vk/` next to the `.rs` file. Run the `.vk` version from the root of the repository so that the path of the logo resolves. In C, call `preview` in the view function with the bytes and size of the file your application loaded.

## Set the room of the image

Decoding accepts PNG and JPEG. `scaledToFit` keeps the whole image inside the frame. To fill the frame while keeping proportions, use `scaledToFill`. The parts that stick out are cropped. Run `cargo run --example vk -- images` to compare the results.

## Draw in the proposed size

The canvas drawing receives its width and height. With a line at mid-height and a 16-point frame, the marker stays centered when the width changes. For a drawing that depends on state, read the value when you build the view and pass it to the drawing. Try `cargo run --example vk -- canvas` to change the curve, its markers and labels.

To add a function to your `.vk` files, [enable a plugin](@/docs/guides/plugins.md).
