# Host mode

Veka inside the window of another program (a game engine, Unreal, Unity, a custom engine). The host keeps its
window, its loop and its GPU. Each frame it gives Veka the size, the events and the time; Veka says what it took
and draws.

Status: step 12 done (the pixel fallback, the host's GPU and textures, OpenGL and the SFML adapter).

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

## Floating windows

A view can declare windows of its own: a floating panel, a tool window. In host mode, the host opens them
in its own windows (an Unreal `SWindow`, a GLFW window…) and draws each one like the main area.

```c
// In body: a window of the view, with its id, title, frame (points) and content.
VekaElement *w = veka_floating_window(NULL, "tools", "Tools", 40, 40, 300, 200, content,
                                      on_move, on_close, user);  // on_move and on_close may be NULL

// Once, after veka_host_new: Veka tells the host what to open, move, rename or close.
veka_host_set_window_callback(host, on_window_change, user);

void on_window_change(const VekaWindowChange *c, void *user) {
    switch (c->kind) {
    case VEKA_WINDOW_CHANGE_KIND_OPEN:  /* open c->id at c->x, c->y, c->width, c->height, title c->title */ break;
    case VEKA_WINDOW_CHANGE_KIND_MOVE:  /* the view moved it: move the host window */ break;
    case VEKA_WINDOW_CHANGE_KIND_TITLE: /* new title */ break;
    case VEKA_WINDOW_CHANGE_KIND_CLOSE: /* the view no longer declares it: close it */ break;
    }
}
```

The changes come during `veka_host_render_rgba` or `veka_host_render` of the main area. Then, for each open
window, the host does what it does for the main area, with the window's id:

- `veka_host_window_resize(host, id, width, height, scale)`, `veka_host_window_event(host, id, &event)` (returns
  what Veka took), `veka_host_window_cursor(host, id)`.
- `veka_host_window_needs_frame(host, id)`, then `veka_host_window_render_rgba(host, id, now, pixels, capacity,
  &w, &h)` or `veka_host_window_render(host, id, now, &target)` on the host's GPU.
- The person moved or resized the window: `veka_host_window_moved(host, id, x, y, width, height)`. Veka calls
  `on_move` and sends no `MOVE` back.
- The person closed it: `veka_host_window_close(host, id)`. Veka calls `on_close`; the view decides whether it
  stops declaring the window (then `CLOSE` comes).

The windows share the states of the main area: a click in a window changes what the main area shows, and the
reverse. Rust: `Element::floating_window(id, title, frame, content)` with `.on_move` and `.on_close`, and on
`Host`: `take_window_changes`, `window_resize`, `window_event`, `window_moved`, `window_close`,
`window_render_rgba`, `window_render`. In Veka's own apps (`App`, `veka_app_run`, not host mode), Veka opens
them itself as windows of the system, owned by the app's window, and calls `on_move` and `on_close` the same way.

## Time and idle

The host gives the time (`now`, in seconds) to `veka_host_render_rgba`; Veka has no clock of its own. Nothing
changed and nothing animates: `veka_host_needs_frame` is 0 and `veka_host_render_rgba` returns 0 without drawing.

## The picture

The window background is transparent: the picture has alpha 0 where nothing is drawn, so the host puts it over
its own scene. The pixels are RGBA, 8 bits, sRGB, premultiplied by alpha (blend with `ONE`,
`ONE_MINUS_SRC_ALPHA`), rows from the top (`veka_host_pixel_size` gives the size: `width * scale`).

Data of the host that the view reads outside any Veka state (a texture made after the host, a list of the game)
changed: `veka_host_refresh(host)` calls `body` again.

## Shutdown

`veka_host_free` is synchronous. When it returns, no callback of yours runs again and this host's GPU resources
are released. A new host can be created at once on the same window (hot reload). Keep your own `veka.dll` loaded.

## On the host's GPU

Veka draws with the host's own GPU and into the host's texture, without copy:

| Host | GPU | Target and textures (`handle`) |
|---|---|---|
| Vulkan (Windows, Linux) | `veka_gpu_from_vulkan(&VekaVulkanDevice)`: Veka uses the host's instance, device and queue | `VkImage` |
| Metal (macOS) | `veka_gpu_from_metal(device, queue)`: the host's `MTLDevice` and `MTLCommandQueue` | `id<MTLTexture>` |
| D3D12 (Windows) | `veka_gpu_from_d3d12(device)`: wgpu cannot take over a D3D12 device, so Veka opens its own on the host's adapter (same GPU) | NT shared handle (`CreateSharedHandle`, `D3D12_HEAP_FLAG_SHARED`) |
| OpenGL (Windows, Linux) | `veka_gpu_from_opengl(get_proc_address, user)`: the host's current context | texture name (`GL_TEXTURE_2D`) |

```c
VekaGpu  *gpu  = veka_gpu_from_vulkan(&vk);            // or _metal, _d3d12
VekaHost *host = veka_host_new(gpu, setup, body, user);
VekaTexture *viewport = veka_texture_from_native(host, game_image, 1280, 720, VEKA_TEXTURE_FORMAT_RGBA8_UNORM_SRGB);
// in body: veka_image_texture(viewport) or veka_image_texture_region(viewport, 0, 1, 1, 0) (flipped)
while (running) {
    game_render();                                      // into game_image and the back buffer
    veka_texture_changed(viewport);
    VekaHostTarget target = { .handle = back_buffer, .width = w, .height = h,
                              .format = VEKA_TEXTURE_FORMAT_BGRA8_UNORM_SRGB, .keep = true };
    veka_host_render(host, now, &target);               // the interface over the game
}
veka_texture_free(viewport);
veka_host_free(host);
```

- `keep = true`: Veka draws over what the target holds, on every call (the host repaints it each frame); the
  views are only laid out again when something changed. `keep = false`: Veka clears the target and draws only
  when something changed.
- States of the host's textures: Vulkan, a target in `COLOR_ATTACHMENT_OPTIMAL` and a shown texture in
  `SHADER_READ_ONLY_OPTIMAL` when given, left so. D3D12: the host finishes its GPU work on a shared texture before
  `veka_host_render`; Veka waits for its own before returning. Metal: same queue, nothing to do.
- Vulkan: the host's device must have the extensions Veka needs (`Gpu::vulkan_required_device_extensions` in
  Rust; with no optional feature they are the ones of a plain wgpu device).
- `veka_image_texture_region(texture, u0, v0, u1, v1)`: a part of the texture (a sprite of an atlas);
  `u0 > u1` or `v0 > v1` flips it. Rust: `Image(image).image_region(u0, v0, u1, v1)` (before `.frame`).
- `veka_image_texture_filter(element, filter)`: how an image samples its pixels, like `sf::Texture::setSmooth`.
  `VEKA_FILTER_LINEAR` (smoothed, the default), `VEKA_FILTER_NEAREST` (sharp pixels), `VEKA_FILTER_AUTO`
  (smoothed when the image is drawn smaller than its pixels, sharp at 100 % or more: a zoomable viewport).
  Works on any image. Rust: `.interpolation(ImageFilter::Nearest)`; `.vk`: `.interpolation(.none)` / `.auto`
  (SwiftUI's `.low` / `.medium` / `.high` are smoothed).
- Rust: `Gpu::from_vulkan`, `Gpu::from_metal`, `Gpu::from_d3d12`, `Gpu::from_opengl`, `Gpu::texture_from_native`, `Host::render`,
  `Host::add_texture`, `Host::texture_changed`, `Host::remove_texture`.

- Colors: a target in a format without sRGB (`RGBA8_UNORM`, most back buffers) gets sRGB bytes, like the pixel
  fallback; a host texture without sRGB is read as sRGB bytes. Formats with sRGB are converted by the GPU.

## OpenGL

`veka_gpu_from_opengl(get_proc_address, user)` (Rust: `Gpu::from_opengl`) runs Veka in the host's OpenGL context,
with wgpu's OpenGL backend: all our shaders (SDF shapes, materials, blur, blend modes, text, images) draw the same as
on the native backend (`crates/veka-render-wgpu/tests/opengl.rs`).

- OpenGL 3.3 (or OpenGL ES 3.0), Windows and Linux. macOS has no OpenGL backend in wgpu: use Metal, or the pixel
  fallback (`veka_gpu_from_opengl` returns NULL there).
- The context is current on the calling thread at each Veka call, and outlives the `VekaGpu`: free the textures,
  the host and the GPU (they delete OpenGL objects) while it is still current, before the window closes.
- `get_proc_address(name, user)` gives the OpenGL functions (`wglGetProcAddress` with `opengl32.dll`,
  `eglGetProcAddress`, `glXGetProcAddress`, SFML's `sf::Context::getFunction`).
- Targets and textures are texture names (`GL_TEXTURE_2D`, storage allocated). Veka writes rows from the top of
  its picture: shown with a sprite or a quad whose `v` goes down, it is upright. A render texture the host drew
  with OpenGL is upside down for Veka: show it with `veka_image_texture_region(t, 0, 1, 1, 0)`.
- Veka saves the OpenGL state it changes and puts it back after each call (vertex array object, framebuffers,
  program, array buffer, the first 8 texture units and their samplers, pixel alignment, viewport, blending,
  scissor, depth, stencil, culling, sRGB writes). Hosts that cache the state (SFML) reset their cache
  (`resetGLStates()`).
- Checked by `veka_draws_into_the_host_opengl_texture` (crates/veka-app/tests/host_gpu.rs): a desktop OpenGL
  3.3 context made by EGL, Veka drawing into the host's texture over its game, with the host's own vertex array
  object and framebuffer bound.

## SFML

`plugins/sfml/veka_sfml.hpp` (SFML 3, header only, the future `veka/sfml` plugin of kind `host`):

```cpp
sf::RenderWindow window(sf::VideoMode({1280, 720}), "Game");
VekaGpu *gpu = veka::sfml::gpu(window);                    // NULL on macOS: Veka's own GPU
VekaHost *host = veka_host_new(gpu, setup, body, user);
veka::sfml::Overlay overlay(window, host, gpu != nullptr);
VekaTexture *viewport = veka::sfml::texture(host, scene.getTexture());   // an sf::RenderTexture
veka_host_refresh(host);                                   // body shows veka::sfml::render_texture_image(viewport)
while (window.isOpen()) {
    while (const std::optional event = window.pollEvent()) {
        if (overlay.handle(*event)) continue;              // taken by Veka
        game_handle(*event);
    }
    game_draw(scene);
    veka_texture_changed(viewport);
    window.clear();
    window.draw(sf::Sprite(scene.getTexture()));
    overlay.draw(seconds);                                 // Veka over the game, drawn only when it changed
    window.display();
}
overlay.release();                                         // before the window closes: Veka frees
veka_texture_free(viewport);                               // its OpenGL objects in the window's context
veka_host_free(host);
window.close();
```

- `veka::sfml::event(e, origin, scale)`: an `sf::Event` as a `VekaHostEvent` (pointer, wheel, keys, text,
  modifiers, focus). `veka::sfml::Cursors`: Veka's cursor as an `sf::Cursor`. `veka::sfml::texture`,
  `image`, `render_texture_image`: SFML textures shown by Veka.
- `Overlay`: Veka over the whole window. Veka draws into an `sf::Texture` (only when something changed); the
  overlay draws it with premultiplied blending. Without a host GPU it copies the pixels
  (`veka_host_render_rgba`).
- Example: `examples/c/hote_sfml` (a game field where clicks drop balls, a Veka panel with buttons and a minimap
  of the game's texture). `cmake -S examples/c/hote_sfml -B build/hote_sfml && cmake --build build/hote_sfml`.
  `VEKA_SFML_SHOT=shot.png` saves the window after a second and quits.
