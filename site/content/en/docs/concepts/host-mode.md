---
title: Show Veka inside your application
summary: Open a Veka window, or draw the interface in a window your application already has.
order: 40
---
Try host mode with the repository's Rust example. A program draws a scene, then composes a Veka panel on top. The example runs without a window, with a hardware or software GPU.

```sh
cargo run --example hote
```

The command prints the path of the image `hote.ppm`. It simulates a click on the panel and one on the scene. The result line should read `panel clicks: 1` and `game clicks: 1`.

## Choose who owns the window

For your first application on Windows or macOS, open the window with `App` in Rust, `veka_app_add_window` and `veka_app_run` in C, or run your `.vk` file directly with `veka`.

If your engine already draws in its own window, set up Veka in **host mode**. Your program keeps the window and the event loop. Veka lays out and draws the interface area you give it.

## Connect Veka to your loop

1. Create a `veka::app::host::Host` in Rust, or a `VekaHost` with `veka_host_new` in C. To load a `.vk` view from C, use `veka_host_new_vk`.
2. Give Veka the size in points and the scale factor with `resize` or `veka_host_resize`. Pass the events with `event` or `veka_host_event`. The returned flag tells you whether Veka took the event. Send the events it lets through to your application.
3. Give the frame time, in seconds, to `render_rgba` or `veka_host_render_rgba`. Compose the result over your scene with a blend suited to premultiplied alpha. If the interface does not change, reuse its last image.

To work directly with the engine's textures, see the [host mode contract](https://github.com/TheMiniBoss/Veka/blob/main/Docs/HOST_MODE.md). OpenGL and SFML 3 come with the [`veka/opengl` plugin](https://github.com/TheMiniBoss/Veka/tree/main/plugins/opengl). Dedicated bindings for [C#](@/platforms/csharp.md), [Unreal](@/platforms/unreal.md) and [Unity](@/platforms/unity.md) are planned.

Go on to the [Guides path](@/docs/guides/_index.md) to build a form.
