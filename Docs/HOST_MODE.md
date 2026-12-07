# Host mode

Veka inside the window of another program (a game engine, Unreal, Unity, a custom engine). The host keeps its
window, its loop and its GPU. Each frame it gives Veka the size, the events and the time; Veka says what it took
and draws.

Status: step 12, PR 1 (the host and the pixel fallback). The host's own GPU (D3D12, Vulkan, Metal, OpenGL), the
host's textures and the SFML adapter come in the next PRs.

## The loop (C)

```c
VekaHost *host = veka_host_new(NULL, setup, body, user);   // NULL: Veka opens its own GPU
veka_host_resize(host, width, height, scale);

while (running) {
    for (each event e of the host) {
        VekaHostEvent ve = /* fill kind and the fields it names */;
        uint32_t taken = veka_host_event(host, &ve);        // VEKA_TAKEN_POINTER | _KEYBOARD | _TEXT
        if (!taken) game_handle(e);
    }
    game_render();
    if (veka_host_needs_frame(host))                        // 0 at rest: no work at all
        veka_host_render_rgba(host, now_seconds, pixels, capacity, &w, &h);  // RGBA, then composite
}
veka_host_free(host);   // synchronous: no callback afterwards, resources released
```

Rust: `veka::app::host::Host` (`new(gpu, view)` or `headless(view)`, `resize`, `event`, `wants`, `cursor`,
`needs_frame`, `render_rgba`). Example: `cargo run --example hote`.

## What Veka takes

- **Pointer**: taken when it falls on a Veka view that reacts (button, field, list, split handle…) or on a
  background (`.background(…)`), or while a menu or sheet is open. Not taken in the void, nor over a **zone of
  the host**: `veka_host_passthrough(element, callback, user)` (Rust: `.host_passthrough(f)`). The view keeps its
  place in the layout; the pointer that falls on it goes to the host, and `callback` gets its rectangle (points,
  Veka area) on the first layout and each time it changes, to convert coordinates.
- **A drag stays with whoever took the press** until the button is released, wherever the pointer goes.
- **Keyboard**: taken when a Veka view has the focus, a menu is open, or a `keyboard_shortcut` matches. The release
  of a key follows its press. **Text** (`Char`): taken when a text field has the focus.
- A click in the void goes to Veka too, so a text field loses its focus; the host also gets it (not taken).
- `veka_host_wants(host)` gives the current state (like ImGui's `WantCaptureMouse`, `WantCaptureKeyboard`,
  `WantTextInput`) for hosts that decide before they dispatch.
- `veka_host_cursor(host)`: the cursor to show (arrow, text, resize arrows…). Apply it when the pointer is Veka's.

## Time and idle

The host gives the time (`now`, in seconds) to `veka_host_render_rgba`; Veka has no clock of its own. Nothing
changed and nothing animates: `veka_host_needs_frame` is 0 and `veka_host_render_rgba` returns 0 without drawing.

## The picture

The window background is transparent: the picture has alpha 0 where nothing is drawn, so the host puts it over
its own scene. The pixels are RGBA, 8 bits, sRGB, rows from the top (`veka_host_pixel_size` gives the size:
`width * scale`).

## Shutdown

`veka_host_free` is synchronous. When it returns, no callback of yours runs again and this host's GPU resources
are released. A new host can be created at once on the same window (hot reload). Keep your own `veka.dll` loaded.

## OpenGL (checked in this PR)

The wgpu OpenGL backend draws all our shaders (SDF shapes, glass, blur, blend modes, text, images):
`crates/veka-render-wgpu/tests/opengl.rs` renders the `verre` example on the OpenGL backend and on the native one
and compares them (mean difference 0 on a software driver, a few pixels at most 16 levels apart). So an OpenGL
host (SFML) is possible. What PR 3 still has to settle is sharing the host's own GL context; the fallback is a
shared D3D12 to OpenGL texture.
