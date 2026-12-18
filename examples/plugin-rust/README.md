# Example plugin in Rust

`hello.greet(name)`, `hello.sum(numbers)` and `hello.stats(numbers)` for `.vk` files, views (`hello.Card`,
`hello.Counter`, `hello.Outline`, `hello.Folder`, `hello.Gpu`), and in Veka Editor an « Inspector » panel: the view
selected in the code, its `title`, and « Rename », which writes a new title into the code in one undo step
(plugin interface 1.5).

```sh
cargo build -p veka-plugin-hello --release
```

Then make the package in a project: `MyApp/Plugins/veka/hello/plugin.vk` (this folder's) and the library in
`MyApp/Plugins/veka/hello/bin/` (`target/release/veka_plugin_hello.dll`, `libveka_plugin_hello.dylib` or
`libveka_plugin_hello.so`), and activate it in `MyApp.veka`: `plugins: [{ id: "veka/hello", version: "^1.0" }]`.
See `Docs/PLUGINS.md`.
