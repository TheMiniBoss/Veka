# Step 13: Canvas, gestures, drag and drop, tooltips

Status: **approved** (all recommended choices). Three PRs: (1) Canvas and Path, (2) gestures, (3) drag and drop
and tooltips, with the `editeur_courbes` example. All three done (version 0.3.0). The gaps found while using
them are filled in section 4 (version 0.3.2).

Choices: lyon tessellation for paths, a small `Chart` on top of a Canvas (section 4), external drag and drop
(files and text, both ways), a C API with callbacks and a context.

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

## 2. Gestures (PR 2)

Gestures with SwiftUI's names. Locations are in the view's own coordinates, in points, from its top left
corner. A gesture that started keeps the pointer until it is released, even outside the view or the window.

```swift
// .vk
Circle()
    .frame(width: 40, height: 40)
    .offset(x: dx, y: dy)
    .gesture(DragGesture(minimumDistance: 0)
        .onChanged { v in dx = v.translation.width; dy = v.translation.height }
        .onEnded { v in dx = 0; dy = 0 })
    .onHover { inside in survol = inside }
    .onTapGesture(count: 2) { reset() }
```

```rust
// Rust
Circle()
    .gesture(DragGesture::new().on_changed(move |v| offset.set(v.translation)))
    .on_hover(|inside| …)
```

| `.vk` | Rust | C |
| --- | --- | --- |
| `.gesture(DragGesture(minimumDistance:).onChanged { v in }.onEnded { v in })` | `DragGesture::new().minimum_distance(…).on_changed(…).on_ended(…)` | `veka_drag_gesture` (`VekaDragValue`) |
| `.gesture(SpatialTapGesture(count:).onEnded { v in })`, `.onTapGesture(count: 2) { }` | `SpatialTapGesture::new().count(2).on_ended(…)` | `veka_spatial_tap_gesture` |
| `.gesture(MagnifyGesture().onChanged { m in }.onEnded { m in })` | `MagnifyGesture::new()…` | `veka_magnify_gesture` |
| `.highPriorityGesture(…)`, `.simultaneousGesture(…)` | `high_priority_gesture`, `simultaneous_gesture` | `VekaGesturePriority` |
| `.onHover { inside in }`, `.onContinuousHover { phase in }` | `on_hover`, `on_continuous_hover` (`HoverPhase`) | `veka_on_hover`, `veka_on_continuous_hover` |
| `.onScrollWheel { w in }` | `on_scroll_wheel` (`ScrollWheelValue`) | `veka_on_scroll_wheel` |
| `.onGeometryChange { r in }` | `on_geometry_change` | `veka_on_geometry_change` |
| `.contentShape(.rectangle)`, `.allowsHitTesting(false)` | `content_shape`, `allows_hit_testing` | `veka_content_shape`, `veka_allows_hit_testing` |

Values in `.vk` are records: a drag `{ location, startLocation, translation, velocity, predictedEndLocation,
predictedEndTranslation, time }` (points `{ x, y }`, sizes `{ width, height }`), a tap `{ location, count }`, a
pinch `{ magnification, startLocation }`, a hover phase `{ active, location }`, the wheel `{ location, delta,
phase }`, a geometry `{ x, y, width, height }`.

### Who gets the pointer

- A control (button, slider, text field) keeps its press for itself.
- Otherwise the press goes to the gestures of the view under the pointer and of its parents. They all follow
  it; the innermost one that recognizes first (a drag past its minimum distance, a tap at the release) wins and
  the others are cancelled. `.highPriorityGesture` is asked before the gestures inside it;
  `.simultaneousGesture` is never cancelled and never cancels.
- `.onTapGesture` takes part: a click without moving is a tap, a drag cancels it.
- `.onScrollWheel` takes the wheel unless a `ScrollView` inside it took it first.
- The pinch comes from the trackpad on macOS (`magnifyWithEvent:`) and from ⌃ + wheel on Windows (a precision
  touchpad sends its pinch so); in host mode, `VEKA_HOST_EVENT_KIND_MAGNIFY`.

## 3. Drag and drop, tooltips (PR 3)

```swift
Text("● Point")
    .draggable("point", kind: "veka/point")
    .help("Drag onto the grid to add a point")
Canvas { ctx, size in … }
    .dropDestination(for: ["veka/point", "text", "file"], isTargeted: $cible) { items, location in … }
List { ForEach(points) { p in Text("#\(p.id)").id(p.id) } }
    .onMove { ids, target, after in … }
```

- An item has a **kind** (free text, as `veka/point`) and bytes. `"text"` (UTF-8) and `"file"` (a path) are
  understood by the system and go to and come from other apps.
- `.draggable(payload)`: past 4 points the view follows the pointer at 60 % opacity. A destination takes only
  the items of its kinds; `isTargeted` / `targeted(bool)` highlights it; the location is in the view.
- Out of the window, the text and file items go on to other apps: OLE `DoDragDrop` on Windows,
  `beginDraggingSession` on macOS. In: an OLE `IDropTarget` on each window, `registerForDraggedTypes` on macOS
  (files and text). The platform API: `PlatformEvent::DragOver` / `DragLeft` / `Dropped`,
  `PlatformContext::set_drop_accepted`, `PlatformWindow::start_drag`. In Rust without a window:
  `Surface::external_drag` and `Surface::take_external_drag`.
- `.onMove { ids, target, after in … }` (Rust `on_move`, C `veka_on_move`): the rows of the lists inside can be
  dragged; a line shows where they go; the closure gets the identities moved, the row dropped on, and whether
  they go after it.
- `.help("…")`: a tooltip after the pointer rests 0.7 s on the view, under the pointer and inside the window;
  a press hides it until the pointer leaves the view.
- C: `veka_draggable`, `veka_drop_destination` (`VekaDragItem`), `veka_help`, `veka_on_move`; host mode:
  `veka_host_external_drag` and `veka_host_take_drag`.
- `.vk` gets `.flatMap { … }` on arrays (to reorder in `.onMove`).

The example `editeur_courbes` (Rust, `.vk`, C): a Catmull-Rom curve drawn as Bézier segments, its handles
dragged on the canvas, a palette point dragged onto the grid, zoom with the wheel or a pinch, the points
reordered in a list, tooltips, and text or files dropped from other apps.


## 4. Gaps filled (0.3.2)

```swift
Rectangle()
    .gesture(SpatialTapGesture(button: .right).onEnded { v in log = "\(v.button) \(v.modifiers.shift)" })
    .help(HStack { Image("save.png"); Text("Ctrl+S") })
Canvas { ctx, size in ctx.drawImage(sprite, x: 0, y: 0, width: 32, height: 32, tint: .red) }
    .dropDestination(for: ["veka/point"]) { items, location in … }
    .dropAccepts { items, location in items[0] != "locked" }
Chart(values: frameTimes, rule: 16.7, area: true)
```

- **Right-click action** (#16): `SpatialTapGesture::buttons([PointerButton::Secondary])`, `.vk`
  `SpatialTapGesture(button: .right)` or `buttons: [.left, .right]`, C `veka_spatial_tap_gesture_buttons`
  with `VEKA_BUTTON_*` bits. The tap gets the press and the context menu stays closed. Its value has `button`
  and `modifiers`; a drag value has `modifiers` too. Dragging with the right or middle button is left to host
  mode, which already passes the raw buttons.
- **Tinted textures** (#18): `GraphicsContext::draw_image_tinted`, `.vk` `drawImage(…, tint:)`, C
  `veka_canvas_texture_tinted`: the image's colors multiplied by the tint (a white sprite takes its color).
- **Refusing a drop from its data** (#8): `.drop_accepts(|items, at| …)`, `.vk` `.dropAccepts { items, location
  in … }`, C `veka_drop_accepts`: asked while the drag hovers the destination; `false` means no highlight and
  no drop there.
- **Tooltips with a view** (#7): `.help_view(view)`, `.vk` `.help(HStack { … })` (any view call), C
  `veka_help_view`. The view is laid out at its ideal size and drawn in the bubble.
- **System clipboard in host mode** (#17): `Host::new` installs it as `App::run` does. On Windows, a hidden
  message-only window owns the clipboard when the thread has no Veka window.
- **`Chart`** (#14): a line chart for curves such as the Profiler's frame times. `Chart(values)` with
  `.series(values, color)`, `.rule(y, color)` (a dashed reference line), `.area(true)`, `.y_range(lo, hi)`,
  `.grid(n)`, `.labels(bool)`, `.line_width(w)`. NaN leaves a gap. `.vk`: `Chart(values:, color:, area:, rule:,
  ruleColor:, min:, max:, grid:, labels:, lineWidth:)`. C: `veka_chart(series, count, style)` with
  `VekaChartSeries` and `veka_chart_style()`.
