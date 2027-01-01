---
title: Embed Veka from C
summary: Load a view and find the functions, callbacks and ownership rules of veka.h.
order: 30
---
Include `veka.h` and link your program to the SDK library. This first test loads a view from memory and frees the two objects it gets. It needs neither a window nor a GPU.

```c
#include <stdio.h>
#include "veka.h"

int main(void) {
    VekaVk *file = veka_vk_load("view App { Text(\"Hello Veka\") }");
    if (!file) {
        fprintf(stderr, "%s\n", veka_last_error());
        return 1;
    }
    VekaElement *view = veka_vk_view(file, "App");
    if (!view) {
        fprintf(stderr, "%s\n", veka_last_error());
        veka_vk_free(file);
        return 1;
    }
    veka_vk_free(file);
    veka_element_free(view);
    puts("View loaded.");
    return 0;
}
```

To build with CMake, reuse the SDK's `compteur` target. Its `CMakeLists.txt` uses `find_package(Veka REQUIRED CONFIG)`, links `Veka::veka` and calls `veka_copy_dll`. On Windows, that last function copies the DLL next to the executable. On macOS, it adds the library's folder to the search path of the built program. Find [where the SDK is](@/docs/troubleshooting/installation.md).

## Find the families of functions

| To do | Entry point |
|---|---|
| Build elements | `veka_text`, `veka_button`, `veka_vstack` |
| Compose a view from the .vk schema | `veka_element`, `veka_modifier` |
| Bind a control to a state | `veka_state_new_*`, then the control and the read or write functions of the matching type |
| Lay a material behind a view | `veka_material_new`, `veka_material_set`, `veka_material`, `veka_material_group` |
| Open a window | `veka_app_new`, `veka_app_add_window` or `veka_app_add_window_ex`, then `veka_app_run` |
| Share your program's window and rendering | `veka_host_new`, `veka_host_event`, `veka_host_render_rgba` |
| Load or replace a .vk view | `veka_vk_load_file`, `veka_vk_view`, `veka_vk_reload` |

## Follow the lifetime of objects

- A stack consumes the elements it receives. Free with `veka_element_free` an element you gave to no one.
- In a window, `setup` declares the states in a stable order, `body` builds the view and action callbacks change the state. Keep the data pointed to by `user` valid as long as the view or its callbacks use it.
- `veka_app_run` returns when the last window closes and frees the application. `veka_host_free` frees a host. See the function's comment for other objects.
- After a failure, read `veka_last_error()` before a new error replaces the message. The text belongs to Veka.

The signatures and ownership rules are in [`veka.h`](https://github.com/TheMiniBoss/Veka/blob/main/crates/veka-ffi/include/veka.h). To run a file without writing a C program, [use the Veka command](@/docs/reference/cli.md).
