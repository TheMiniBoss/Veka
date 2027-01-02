# `veka/opengl`

Veka inside an OpenGL window of your program (Windows and Linux), with an adapter for SFML 3. A plugin of kind `host`:
the program links it, Veka never loads it. [Host mode](../../Docs/HOST_MODE.md) explains the loop.

OpenGL can't be added to a Veka that is already running, so this plugin is a whole Veka library built with it. It
takes the place of the plain one:

- **Windows**: each Release has `VekaOpenGL-<version>-windows-x64-opengl.zip` (`lib/veka.dll`, `lib/veka.dll.lib`,
  `include/`, `cmake/`). With CMake, `find_package(VekaOpenGL)`, `Veka::opengl` instead of `Veka::veka`, and
  `veka_copy_opengl(target)` instead of `veka_copy_dll(target)`.
- **From the sources**: `cargo build -p veka-ffi --features opengl --release`.

A program that used SFML with Veka 0.131 or earlier changes only that: the library it links, and the folder of
`veka_sfml.hpp` (now `plugins/opengl/include`). Its code stays the same. On macOS nothing changes but the folder of
the header: the adapter copies pixels, with the plain library.

## OpenGL

`veka_gpu_from_opengl(get_proc_address, user)` (Rust: `Gpu::from_opengl`, with the feature `opengl` of `veka-app`) runs Veka in the host's OpenGL context,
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

`include/veka_sfml.hpp` (SFML 3, header only):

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
- Example: [`example`](example) (a game field where clicks drop balls, a Veka panel with buttons and a minimap
  of the game's texture). `cmake -S plugins/opengl/example -B build/sfml && cmake --build build/sfml`.
  `VEKA_SFML_SHOT=shot.png` saves the window after a second and quits.

## Test

```
cargo test -p veka-render-wgpu -p veka-app --features veka-render-wgpu/opengl,veka-app/opengl --test opengl --test host_gpu
```
