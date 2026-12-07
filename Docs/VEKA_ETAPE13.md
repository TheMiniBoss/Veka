# Step 13: Canvas, gestures, drag and drop, tooltips

Status: **approved** (all recommended choices). Three PRs: (1) Canvas and Path, (2) gestures, (3) drag and drop
and tooltips, with the `editeur_courbes` example. PR 1 done.

Choices: lyon tessellation for paths, no Chart view (a Canvas draws charts), external drag and drop (files and
text, both ways), a C API with callbacks and a context.

## 1. Canvas and Path (PR 1)

A view that draws what it wants in its rectangle, like SwiftUI's `Canvas`. It takes the space it is offered;
its closure runs again each time it is laid out (its size or a state changed). Coordinates are local, in
points, from the top left corner; angles are in degrees in `.vk` and C, in radians in Rust.

```swift
// .vk
Canvas { ctx, size in
    ctx.stroke(Path.line(from: [0, size.height / 2], to: [size.width, size.height / 2]), .gray, lineWidth: 1)
    ForEach(points) { p in
        ctx.fill(Path.circle(x: p[0], y: p[1], radius: 4), .blue)
    }
    ctx.drawText("50 %", x: 6, y: 4, size: 12, color: .red)
    ctx.drawLayer(opacity: 0.5) {
        ctx.translate(x: 40, y: 40)
        ctx.rotate(degrees: 45)
        ctx.fill(Path.rect(x: -10, y: -10, width: 20, height: 20), .green)
    }
}
.frame(height: 200)
```

```rust
// Rust
Canvas(|ctx, size| {
    let mid = size.height * 0.5;
    ctx.stroke(Path::line(Point::new(0.0, mid), Point::new(size.width, mid)), Color::Gray, 1.0);
    ctx.fill(Path::circle(Point::new(20.0, mid), 6.0), Color::Blue);
    ctx.draw_text("0.5", Point::new(30.0, mid - 8.0));
})
```

Example: `cargo run --example vk -- canvas` (`crates/veka/examples/vk/canvas.vk`).

### Paths

| `.vk` | Rust | C |
| --- | --- | --- |
| `Path.line(from: [x, y], to: [x, y])` | `Path::line(a, b)` | `veka_path_new` + `move_to` / `line_to` |
| `Path.polyline(points)`, `Path.polygon(points)` | `Path::polyline`, `Path::polygon` | |
| `Path.rect(x:, y:, width:, height:)` | `Path::rect(rect)` | `veka_path_rect` |
| `Path.roundedRect(…, cornerRadius:)` | `Path::rounded_rect(rect, r)` | `veka_path_rounded_rect` |
| `Path.ellipse(x:, y:, width:, height:)` | `Path::ellipse(rect)` | `veka_path_ellipse` |
| `Path.circle(x:, y:, radius:)` | `Path::circle(center, r)` | `veka_path_circle` |
| `Path.arc(x:, y:, radius:, from:, to:)` | `path.arc(center, r, start, end)` | `veka_path_arc` |
| `Path.quadCurve(from:, control:, to:)` | `path.quad_to(c, p)` | `veka_path_quad_to` |
| `Path.curve(from:, control1:, control2:, to:)` | `path.cubic_to(c1, c2, p)` | `veka_path_cubic_to` |
| `Path.join([a, b])` | `path.elements.extend(…)` | `veka_path_append` |

Points are `[x, y]` or `{ x, y }`. A path is a value: `let p = Path.circle(…)`, then `ctx.fill(p, …)`.

### Drawing

| `.vk` | Rust | C |
| --- | --- | --- |
| `ctx.fill(path, paint, rule: .evenOdd)` | `fill`, `fill_with(path, paint, rule)` | `veka_canvas_fill` / `_fill_paint` |
| `ctx.stroke(path, paint, lineWidth:, lineCap:, lineJoin:, miterLimit:, dash:, dashPhase:)` | `stroke`, `stroke_with(path, paint, StrokeStyle)` | `veka_canvas_stroke` / `_stroke_paint` + `VekaStrokeStyle` |
| `ctx.drawText(text, x:, y:, size:, color:)` | `draw_text`, `draw_text_styled`, `measure_text` | `veka_canvas_text` / `_text_styled` / `_measure_text` |
| `ctx.drawImage(image, x:, y:, width:, height:, interpolation:)` | `draw_image`, `draw_image_region` | `veka_canvas_texture` |
| `ctx.clip(x:, y:, width:, height:)` | `clip(rect)` | `veka_canvas_clip` |
| `ctx.translate`, `ctx.scale`, `ctx.rotate(degrees:)`, `ctx.opacity` | `translate`, `scale`, `rotate`, `transform`, `opacity` | `veka_canvas_translate` / `_scale` / `_rotate` / `_opacity` |
| `ctx.drawLayer(opacity:) { … }` | `scope(f)`, `layer(blend, opacity, f)` | `veka_canvas_begin_layer` / `_end_layer` |

Paints are the usual ones: colors, the theme's tokens (`.Separator`, `.Fill`…) and gradients. Transforms, clips
and opacity apply to what is drawn after them, until the end of the layer they were set in (or of the
canvas).

### In C

```c
static void draw(VekaCanvasCtx *ctx, float width, float height, void *user) {
    VekaPath *line = veka_path_new();
    veka_path_move_to(line, 0, height / 2);
    veka_path_line_to(line, width, height / 2);
    VekaStrokeStyle style = veka_stroke_style(2);
    veka_canvas_stroke(ctx, line, veka_rgb(0.5, 0.5, 0.5), &style);
    veka_path_free(line);
}

VekaElement *canvas = veka_frame(veka_canvas(draw, NULL), 300, 200);
```

A `VekaPath*` belongs to the C: lend it to the drawing calls as often as needed, free it with
`veka_path_free`. A `VekaCanvasCtx*` is only valid during the `draw` call. Layers left open are closed at the
end of the canvas.

### How it is drawn

- Paths are tessellated with lyon (fill: non zero or even odd; stroke: width, ends, corners, miter limit,
  dashes) into triangles drawn by one GPU pipeline, with the paints of shapes (colors and gradients).
- Edges are anti-aliased by coverage: a half-pixel fringe around fills, and strokes widened by half a pixel
  on each side; a line thinner than one pixel is drawn one pixel wide, its alpha scaled by its width.
- The canvas records its drawing when it is laid out (where text can be laid out) and replays it when it is
  painted.
