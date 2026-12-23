---
title: Fix a launch or view error
summary: Isolate a problem of syntax, path, platform or rendering.
order: 30
---
First reduce the file to a minimal view. Save it in `hello.vk`, then run `veka hello.vk --view App` on Windows or macOS.

```vk
view App {
    Text("Hello Veka")
}
```

If the test shows, bring the content back step by step to find the first change that fails.

## The message gives a line and a column

A mistake in `VStack(spcing: 8)`, for instance, is in the name of the `spacing` parameter. Fix the first error and check the file again. The [`check_vk` tool](@/docs/reference/mcp.md) gives the positions and `describe_component` shows the recognized parameters. In C, read `veka_last_error()` after a failed result.

## The view, an import or an image is missing

- For the starting view, compare the case of the name in the file and in `--view`. Without that option, the [Veka command](@/docs/reference/cli.md) picks `App`, then the last view of the file when there is no `App`.
- For a local `import`, check the path from the folder of the file that holds the import. An `import` starting with `@` depends on the add-ons of the project.
- For an image, check that the host can read the PNG or JPEG. The examples that give a path from the root of the repository, such as `images.vk`, run from that root.

## The message talks about the platform or the GPU

The message « pas encore de plateforme Veka pour ce système » (no Veka platform for this system yet) comes from opening a native window outside Windows and macOS. To check the core on Linux, run this command from the repository.

```sh
cargo run --example compteur_sans_fenetre
```

A `render_vk` capture uses the GPU even without a window. If Veka says it finds no adapter, check that the environment exposes a compatible driver or a software adapter. You can still check the file with `check_vk`.

If the error remains, attach the minimal file, the exact message, the Veka version and your system to a [report in the repository](https://github.com/TheMiniBoss/Veka/issues). To start over from a complete example, go back to [Your first window](@/docs/start/first-window.md).
