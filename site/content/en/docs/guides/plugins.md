---
title: Call a function of a plugin
summary: Enable the example plugin in a project and call its greeting function.
order: 90
---
Use the repository's `veka/hello-c` plugin to show "Hello from C, Ada!". The same call works in a `.vk` view and in a host program that loads the plugin.

```rust tab
use std::path::Path;
// In Cargo.toml, use the veka-ffi package, whose library is called veka.
fn main() -> Result<(), String> {
    veka::load_plugin(Path::new("build/plugin-c/hello-c"))?;
    let message = veka::plugin_call("hello_c.greet", vec!["Ada".into()])?;
    println!("{message}");
    Ok(())
}
```

```vk tab
view App {
    Text(hello_c.greet("Ada"))
}
```

```c tab
#include <stdio.h>
#include "veka.h"

int main(void) {
    if (veka_plugin_load("build/plugin-c/hello-c") != 0) {
        fprintf(stderr, "%s\n", veka_last_error());
        return 1;
    }
    VekaValue args[] = {veka_string("Ada")};
    const char *message = veka_plugin_call_text("hello_c.greet", args, 1);
    if (!message) {
        fprintf(stderr, "%s\n", veka_last_error());
        return 1;
    }
    puts(message);
    return 0;
}
```

## Prepare the plugin

From the root of the repository, build the example. CMake puts the `plugin.vk` manifest and the system's library in `build/plugin-c/hello-c/`.

```sh
cmake -S examples/plugin-c -B build/plugin-c
cmake --build build/plugin-c --config Release
```

## Enable it in your project

1. In Veka Editor, create a folder project. Copy the `hello-c` folder under `Plugins/veka/` at the root of the project. Check that the manifest is at `Plugins/veka/hello-c/plugin.vk`.
2. Turn on `Hello C` in **Add-ons and plugins** and restart the editor with **Restart**. Enabling adds `veka/hello-c` to the `plugins` list of the `.veka` file.
3. Put the example view in `Sources/App.vk`. In the preview, Veka resolves `hello_c` from the prefix declared in the manifest.

In Rust and C, the examples load the folder CMake built directly. Run them from the root of the repository, or adapt the path to the installed package. Load the plugin on the interface thread, before starting the window's loop.

> [!NOTE]
> A plugin runs native code with your application's rights. Install plugins whose origin you know.

To create your own functions and views, see the [plugin documentation of the repository](https://github.com/TheMiniBoss/Veka/blob/main/Docs/PLUGINS.md). To bring a plugin into an engine, go back to the [host mode guide](@/docs/concepts/host-mode.md).

To find signatures, commands and tools, see the [Reference](@/docs/reference/_index.md).
