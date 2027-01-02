---
title: Try the C SDK, host mode and plugins
summary: Pick an example depending on whether your program opens a window, draws its own scene or extends Veka.
order: 20
---
Build the counter of `examples/c/`. CMake runs Cargo to produce the Veka library, then links the C program to that library.

```sh
cmake -S examples/c -B build/c
cmake --build build/c --config Debug --target compteur
```

On macOS, open `build/c/compteur`. On Windows with Visual Studio, open `build/c/Debug/compteur.exe`.

## Explore the folders

| Folder | What you can try |
|---|---|
| [`examples/c/`](https://github.com/TheMiniBoss/Veka/tree/main/examples/c) | `formulaire.c` binds fields to state. `boutique.c` loads `boutique.vk`. `dock_editor.c` loads the `veka/dock` panel plugin. |
| [`plugins/opengl/example/`](https://github.com/TheMiniBoss/Veka/tree/main/plugins/opengl/example) | An SFML window draws its scene and composes a Veka panel. The CMake project fetches SFML 3 and requires CMake 3.24 or later. |
| [`examples/plugin-c/`](https://github.com/TheMiniBoss/Veka/tree/main/examples/plugin-c) | A C plugin exports `hello_c.greet` and a view. CMake produces the folder ready to copy into a project. |
| [`examples/plugin-rust/`](https://github.com/TheMiniBoss/Veka/tree/main/examples/plugin-rust) | A Rust plugin exports, among others, `hello.greet`. Build it with `cargo build -p veka-plugin-hello`, then put the manifest and the library together in the package. |

To try host mode without installing SFML, run `cargo run --example hote`. It composes a scene and a panel into `hote.ppm` and needs a GPU, hardware or software. To enable one of the plugins, follow the [plugins guide](@/docs/guides/plugins.md).

If a command or a library is missing, [check the installation](@/docs/troubleshooting/_index.md).
