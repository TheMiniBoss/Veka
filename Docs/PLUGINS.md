# Plugins

A plugin is native code that extends Veka: a dynamic library per platform (`.dll`, `.dylib`, `.so`) with a
`plugin.vk` manifest. Version 1 of the interface lets a plugin add **`.vk` functions**; native views come next
(PR 4 of the plugin plan), then languages, renderers and editor extensions (v2).

An add-on never contains native code: an add-on that needs some depends on a plugin (`Docs/ADDONS.md`).

## The package

```
hello/
├─ plugin.vk       ← manifest
├─ bin/
│  ├─ veka_plugin_hello.dll
│  ├─ libveka_plugin_hello.dylib
│  └─ libveka_plugin_hello.so
└─ README.md
```

```
// plugin.vk
{
    id: "veka/hello",
    name: "Hello",
    version: "1.0.0",
    abi: "1.0",                // the plugin interface it was built for (VEKA_PLUGIN_ABI of veka_plugin.h)
    kind: "runtime",           // "runtime" (default), "editor" or "host"
    prefix: "hello",           // `.vk`: hello.greet("Ada") (default: the name of the id, `-` → `_`)
    category: "tools",         // where the Library lists it (`Docs/VEKA_LIBRARY.md`)
    veka: "^0.1",              // optional: the versions of Veka it works with
    binaries: {
        windows: "bin/veka_plugin_hello.dll",
        macos: "bin/libveka_plugin_hello.dylib",
        linux: "bin/libveka_plugin_hello.so",
    },
    provides: ["functions"],
    views: [],                 // optional: its views, for `use hello` (see below)
    signatures: {},            // optional: what its views and functions take (see "Suggestions in the editor")
    executables: [],           // optional: programs it ships (a CLI), made executable on macOS and Linux
    plugins: [],               // other plugins it needs
}
```

A plugin can ship programs next to its library (a command line tool, a helper it starts). On macOS and Linux,
an install from a `.vkplugin` keeps the permissions the zip recorded (`0755` for a CLI; never setuid, setgid or
sticky), and the paths of `executables` are always made executable (`0755`), for a zip made on Windows, which
records none. A path for another system (`bin/tool.exe`) may be absent.

- `runtime`: loaded by Veka when a project activates it (the editor and an exported app).
- `editor`: for the editor only (v2: panels, menus); not loaded by an app.
- `host`: an adapter a host program links itself, like `veka/opengl` (`plugins/opengl`) for OpenGL and SFML. Veka never loads it; the
  library only distributes and versions it.

## Where plugins are, and activation

Like add-ons, in `Plugins/` folders, the first one wins:

1. the project: `MyApp/Plugins/<author>/<name>/` (optionally `/<version>/`);
2. the user's library: `%LOCALAPPDATA%\Veka\Library\Plugins\…`, `~/Library/Application Support/Veka/Library/Plugins/…`,
   `$XDG_DATA_HOME/veka/library/Plugins/…`, or `$VEKA_LIBRARY/Plugins/…`;
3. the plugins shipped with Veka: `plugins/` next to the executable (`Contents/Resources/plugins` in a macOS
   bundle).

A project activates the plugins it uses in its manifest, with semver requests, one version per project:

```
// MyApp.veka
{
    ...
    plugins: [{ id: "veka/hello", version: "^1.0" }],
}
```

`veka.lock` keeps the exact version and the sha256 of each plugin, next to the add-ons.

## Loading

When the first `.vk` of a project opens (`veka run`, the editor, `App::window_vk…`), Veka loads the plugins it
activates, once per process; changing them needs a restart (no reloading of a library).

- `abi` of `plugin.vk` is checked **before** the library is loaded. A plugin of the same major interface and a
  minor up to Veka's is accepted. Otherwise it is refused with a sentence in the window's banner, and Veka goes on
  without it: « Hello 1.0.0 was built for an older Veka (plugin interface 1.0, this Veka has 2.0). Update the
  plugin. »
- A plugin with no library for the system, or whose entry fails, is refused the same way.
- **Safe mode**: while a plugin loads, `plugin-loading.txt` in the user's library names it. If Veka stopped during
  the load, the next launch finds the file and starts without that plugin, once, and says so.
  `VEKA_SAFE_MODE=1` starts without any plugin.

## Calling a plugin from `.vk`

```
view App {
    VStack {
        Text(hello.greet("Ada"))                // "Hello, Ada!"
        Text("\(hello.sum([1, 2, 3.5]))")       // 6.5
        Text("\(hello.stats([1, 2, 3]).mean)")  // 2.0
    }
}
```

`prefix.name(…)` calls the function `name` of the plugin with that prefix (a local name of the same name still
wins). Its result is never cached: a plugin answers from outside the file. An error of the function appears where
it is called, like any `.vk` error. The checks of the editor and of `veka check` know the prefixes from the
manifests, without loading the libraries.

## Short names: `use`

A file can write the views of an activated plugin without their prefix:

```
use lyoka

view App {
    Scene {
        Camera(fov: 60)
        DirectionalLight(intensity: 2)
        Landscape(map: "Ressources/terrain.png")
    }
}
```

- `use lyoka` names a plugin's prefix; a file without it is unchanged. Only views (names starting with a
  capital letter) get a short name, not functions.
- The plugin lists its views in `views` of `plugin.vk`: the editor and `veka check` know them without loading
  the library. When it is loaded, the views it registers count too.
- The short name is rewritten into the full one when the file is read, so the editor, `veka check` and the app
  resolve it the same way, and the plugin receives `lyoka.Scene` (`view_name`, `child_call`).
- A view of the file (or of an import) wins over the plugin's. A name that two used plugins have, or a used
  plugin and Veka (`Text`, `Divider`…), is an error that asks for the full name; `lyoka.Scene` always works.
- `use` of a prefix no activated plugin has is an error.

## Suggestions in the editor: `signatures`

While a person types, Veka Editor (and `complete_vk` of the MCP server) suggests what the plugins of the project
bring: `use` prefixes, views, their arguments, and functions. It reads `plugin.vk`, without loading the library.
`signatures` says what each one takes:

```
signatures: {
    Camera: {
        doc: "The point of view of the scene.",
        unlabeled: { name: "text" },
        params: { position: "[x, y, z]", fieldOfView: "degrees" },
    },
    greet: { doc: "Says hello.", params: { name: "text" } },
}
```

- A name with a capital letter is a view (it needs no second mention in `views`), another one a function.
- Each argument has a few words on what it accepts, shown beside its name. `doc` is a short sentence, shown under
  the list.
- `unlabeled` holds the arguments written first, without a label: `Camera("main", position: …)`. The list shows
  them before the others.
- It is optional. Without it, the views of `views` are suggested by name, and the functions once the plugin is
  loaded. An older Veka ignores the field.
- With `use lyoka`, a view is suggested as `Scene`, else as `lyoka.Scene`. In a block of the plugin
  (`Scene { … }`), its views come first.

An add-on declares nothing: the editor reads the `@Param` and `@Slot` of its views. One the file does not import
yet is suggested too, and accepting it adds the `import`.

## Views of a plugin (interface 1.1)

A plugin can also give views. They start with a capital letter, after the prefix:

```
view App {
    @State var count = 2
    VStack {
        hello.Card(title: "Notes") {      // labels, and child views in the block
            Text("first")
        }
        hello.Counter(value: $count)       // a `$state` the plugin reads and changes
    }
}
```

- The plugin registers it with `register_view(host, "Card", build, user)` during its entry.
- `build` is called each time the view is evaluated, inside its own component: the states it makes
  (`state_new_…`) belong to that view. It reads its arguments like a function (`arg`, `get_…`), their labels
  with `arg_label`, takes its children with `take_child`, and gives its element with `set_view` (or fails with
  `set_error`: the error is shown in red where the view is written).
- Make the states of a view first, always in the same order, before anything that can fail. A build that makes
  fewer of them is accepted, and the others are kept for the next one: Veka gives back the states by type, in
  the order they are made. So two states **of the same type** must not swap places: a build that skips the first
  of them gets its value for the second.
- To build the element, the plugin calls **the functions of `veka.h`** through a second table, `VekaApi`
  (`veka_api.h`, next to `veka.h`), which `api->veka(host)` gives: `vk->vstack(…)` is `veka_vstack(…)`, with the
  same rules. The plugin still links to nothing. The table only grows (`VEKA_API_HAS(vk, f)`); its order is
  `crates/veka-ffi/api_order.txt`, written by `cargo xtask header`.
- A `$state` has the kind `VEKA_PLUGIN_KIND_BINDING`: `get_…` and `binding_get` read its current value.
  `binding_retain` keeps it after the call; `binding_update(b, f, user)` changes it from an action (`f` gets the
  current value and sets the new one with `set_result`); `binding_release` frees it. The state keeps its type.
- An action that owns its data: `veka_action_owned(callback, user, free)` calls `free(user)` when Veka no longer
  needs the action. A view built again and again gives each build its own `user` (for example a kept `$state`).
- **Children that are views of plugins** (interface 1.2): `child_call(call, i)` gives, for the child `i`, a call
  that holds its arguments when it is itself a view of a plugin (`dock.Panel(id: "scene") { … }` inside
  `dock.Space { … }`), read like the view's own (`arg_count`, `arg`, `arg_label`), and `view_name` gives its
  full name. A view reads them without building the child. Rust: `ViewCall::child_views()`.
- **Nested declarations** (interface 1.3): a call given by `child_call` has its own children too, at every
  depth: `child_count` and `child_call` work on it (`Scene { Entity { Model { Material } } }`), with the
  evaluated arguments, and nothing is built. `child_count` 0 there is a leaf (no block); `child_call` null is a
  child that is not a view of a plugin (`Text`, a view of the file), which the plugin can report as unsupported.
  A `ForEach` or an `if` of the block gives the children it makes. Rust: `ChildView::children`.
- **Where the view is written** (interface 1.3): `source_dir(call, &len)` gives the folder of the `.vk` file
  that wrote the view (the previewed file's folder in the editor), and `project_dir(call, &len)` the root of
  its project, to resolve relative resources; null when unknown (a `.vk` embedded in the executable, a call
  from C). Rust: `ViewCall::source_dir()` and `ViewCall::project_dir()`.
- **GPU views** (interface 1.4): see the next section.
- Views need a Veka that gives `VekaApi`: the editor, `veka` and exported apps do. A plugin checks it and can work
  without views on an older Veka (`examples/plugin-c` does).

## GPU views (interface 1.4)

A view can show what the plugin draws with the GPU (a 3D scene, a video), composed by Veka with no copy and no
CPU wait: `gpu_view(call, "main", &desc)` gives an element that takes the space the layout gives it.

```c
static uint32_t render(void *user, const VekaGpuFrame *f) {
    if (f->backend != VEKA_GPU_D3D12) return 0;          /* or VEKA_GPU_METAL */
    /* record into f->texture (ID3D12Resource*), f->width × f->height physical pixels,
       then ExecuteCommandLists on f->queue (ID3D12CommandQueue*) before returning */
    return VEKA_GPU_DREW | VEKA_GPU_AGAIN;               /* AGAIN: animate */
}
static void release(void *user) { /* free the drawing's GPU objects and user */ }

VekaGpuViewDesc desc = { sizeof desc, render, release, scene };
void *element = api->gpu_view(call, "main", &desc);   /* a VekaElement * */
```

- **Device**: the window's own device and queue (`frame->device`, `frame->queue`): `ID3D12Device*` and
  `ID3D12CommandQueue*` on Windows, `id<MTLDevice>` and `id<MTLCommandQueue>` on macOS. `frame->backend` is
  `VEKA_GPU_OTHER` elsewhere (Vulkan, OpenGL, Linux): no native objects, draw nothing. A plugin whose
  `plugin.vk` has `"gpu-views"` in `provides` makes the windows opened after it use D3D12 on Windows when the
  system has it.
- **Texture**: `VEKA_GPU_BGRA8_UNORM`, values sRGB-encoded, alpha premultiplied; `width` × `height` are the
  physical pixels of the view (its size × the display scale, rounded up). Veka owns two textures per drawing
  and alternates them; a resize or a scale change gives a new pair.
- **Synchronisation**: `render` is called on the UI thread during Veka's frame, before the composition, when
  the view is on screen and needs a frame (the first, a new size, `VEKA_GPU_AGAIN` returned last time, or
  `gpu_redraw(frame->view)` from any thread). The plugin submits its work on `frame->queue` before returning;
  Veka submits after, on the same queue, so the queue's order is the synchronisation. D3D12: the textures have
  `ALLOW_SIMULTANEOUS_ACCESS` (they decay to `COMMON` after each `ExecuteCommandLists`): barriers start from
  `COMMON`, any state may be left. Metal: commit the command buffer on `frame->queue`. Return `VEKA_GPU_DREW`
  when the texture holds a new frame (0 keeps the previous one).
- **Slow work**: `render` and the function of the view run on the UI thread, and Veka waits for them. Load
  files, compile shaders and draw heavy scenes on a thread of the plugin, with its own queue, then show the
  last complete picture in `render` and call `gpu_redraw` when another one is ready. `veka/lyoka` does.
- **Hidden views**: a view that no window shows is not called, and its requests wait until it is back.
- **Life**: the first `desc` given for a key is kept while the view gives that key at each evaluation (keep
  your data in `user`, or find it from the key); a `desc` given again for the same key is released at once
  (`release(user)`). When the view stops giving the key or leaves the screen for good (removed, window or
  project closed), Veka waits for the GPU once, calls `release`, then frees the textures.
- **wgpu**: a plugin that draws with wgpu wraps the native objects with its own wgpu version
  (`create_device_from_hal` on the device and queue, `texture_from_raw` then `create_texture_from_hal` with
  `TextureUses::UNINITIALIZED`). Rust SDK: `ViewCall::gpu_view(key, drawing)` with a `gpu::GpuDrawing`, and
  `gpu::Redraw(frame.view).request()`.
- Not yet: host mode (`veka.h` in a game engine) shows nothing for a GPU view, and other formats (float, HDR).

## Panels in Veka Editor (interface 1.5)

One package holds both the views of the app (`kind: "runtime"`) and panels for Veka Editor only. A panel is a
view the plugin registers only when `is_editor(host)` says it runs in the editor, named in `plugin.vk`:

```
{
    id: "tmb/lyoka", kind: "runtime", prefix: "lyoka", abi: "1.5",
    views: ["Scene", "Model"],
    editor: {
        panels: [
            { id: "inspector", title: "Inspector", place: "right", view: "Inspector" },
            { id: "timeline", title: "Timeline", place: "bottom", view: "Timeline" },
        ],
    },
}
```

- **Places**: `center` (with the preview, a 3D view), `left` (beside the code, a hierarchy), `right` (beside the
  preview, an inspector), `bottom` (under the code, a timeline). The editor shows a plugin's panels when the open
  file uses it (`use lyoka`, or one of its views).
- **The document**: the source `.vk` stays the truth; there is no second model. `document_count` and
  `document_declaration` list the views declared in the open file, in the order of the text, each with its id
  (`"0.2.1"`, its place in the tree), its name, its bytes and its parent. `document_argument(host, id, label)`
  gives an argument as written (`"[0, 1, 2]"`).
- **Selection**: the declaration where the cursor of the code is. `selection_get` reads it, `selection_set`
  moves the cursor there (and the preview outlines it). A panel is evaluated again when the selection changes.
- **Edits**: `edit_set_argument(host, id, "position", "[1, 2, 3]")`, `edit_insert_child(host, id, index, code)`,
  `edit_remove(host, id)`. The editor rewrites the code (the rest of the file stays as it is), the preview
  follows at once, and the change is one undo step (⌘Z / Ctrl+Z, from the code, the preview or a panel: a field of the panel undoes its own
  typing first, and its edit once committed). Between
  `edit_begin(host, "Move Model")` and `edit_end(host)`, every edit, even over many frames (a drag), is one
  step. An edit that would make the code unreadable is refused (`false`).
- **Resources**: `resolve_asset(call, "Ressources/Models/x.glb")` gives the absolute path, relative to the root
  of the project, else to the folder of the `.vk` file (in an app too).
- **Life**: `on_project_close(host, f, user)` calls `f(user)` once when the editor closes its project or opens
  another. The GPU views of panels are released like those of any view.
- **Export**: an exported app's `plugin.vk` has no `editor` part, and `is_editor` is `false` there: the panels'
  views are never registered.
- Rust SDK: `veka_plugin::editor` (`is_editor`, `declarations`, `argument`, `selection`, `select`,
  `edit(label, || …)`, `set_argument`, `insert_child`, `remove`, `on_project_close`) and
  `ViewCall::resolve_asset`.

## The plugins shipped with Veka

`veka/dock` (`plugins/dock`, see its README): panels in zones, splits and tabs, rearranged by dragging their
tabs.

`veka/glass` (`plugins/glass`, see its README): liquid glass, drops of glass that merge, and frosted glass.

`veka/opengl` (`plugins/opengl`, see its README) is for a host program: it downloads it from the Release.

`veka/lyoka` (`plugins/lyoka`, see its README): 3D scenes, on Windows and macOS. Its code is in the
[TheMiniBoss/Lyoka](https://github.com/TheMiniBoss/Lyoka) repository; Veka ships the published release that
`plugins/lyoka/release.json` names.

They come with Veka Editor and with the `veka` command (`plugins/` next to them, `Contents/Resources/plugins` in
`VekaEditor.app`), and are used like any plugin: nothing to install, a project activates them.

A plugin that becomes official changes its id (`theminiboss/lyoka` became `veka/lyoka`). Its former id keeps
working in projects, in `veka.lock` and in the packages already installed: Veka reads it as the current one
(`crates/veka-project/src/renamed.rs`), and writes the current one when it saves the project.

## Plugins in a C host

A program that uses Veka through `veka.h` loads its plugins itself, on the UI thread, before `veka_app_run` or
`veka_host_new`, with the same checks as the editor (interface, version of Veka, safe mode):

```c
if (veka_plugins_load("plugins") != 0)          /* every package of the folder */
    fprintf(stderr, "%s\n", veka_last_error()); /* one reason per line; the others are loaded */
veka_plugin_load("plugins/veka/dock");            /* or one package */
```

- Their functions and views then work in the `.vk` files the host loads (`veka_vk_load`, `veka_vk_load_file`,
  `veka_app_add_window_vk`).
- A view is also usable from C: `veka_plugin_view("dock.Space", params, n, children, m)`. A state of the host is
  given like `$name` in `.vk` with `veka_state_value(state, VEKA_STATE_KIND_STRING)` (or `_INT`, `_NUMBER`,
  `_BOOL`, `_COLOR`): the plugin reads it and changes it.
- A plugin may ship its own header with typed functions that call `veka_plugin_view`.
- From a Rust app (the `veka-ffi` crate, `veka`): `veka::load_plugin(dir)`, then
  `veka::plugin_view("dock.Space", vec![("layout", veka::plugin_state(&layout))], children)` and
  `veka::plugin_call("dock.show", vec![Val::from(layout), Val::from(id)])`; `plugin_state` gives a `State` of
  `String`, `i64`, `f64` or `bool` like `$name`.

## Writing a plugin in C or C++

Include `veka_plugin.h` (`crates/veka-plugin/include/`, and `include/` of the SDK). A plugin links to nothing of
Veka: Veka hands it a table of functions (`VekaPluginApi`), which only grows between two minor versions.

```c
#include "veka_plugin.h"

static const VekaPluginApi *veka;

static void greet(void *user, VekaPluginCall *call) {
    const char *name = veka->get_string(call, veka->arg(call, 0), NULL);
    if (!name) { veka->set_error(call, "greet(name): one text expected"); return; }
    char text[256];
    int n = snprintf(text, sizeof text, "Hello, %s!", name);
    veka->set_result(call, veka->new_string(call, text, (size_t)n));
}

VEKA_PLUGIN_ENTRY {
    if (api_abi >> 16 != VEKA_PLUGIN_ABI_MAJOR) return 1;
    veka = api;
    veka->register_function(out->host, "greet", greet, NULL);
    out->abi = VEKA_PLUGIN_ABI;
    return 0;
}
```

- Values (`VekaPluginValue*`) belong to the call: arguments (`arg`), and new ones (`new_string`, `new_list`,
  `list_push`, `new_record`, `record_set`…). They live until the function returns.
- Kinds: nothing, bool, int, number, string, list, record, other (colors, views…: they can be given back as they
  are).
- `log` writes a message (an error during the entry is shown with the reason of the refusal); `request_refresh`
  asks Veka to evaluate the views again, from any thread (work done in the background).
- Everything else happens on the UI thread. `shutdown` is called once when Veka closes.

Complete example with CMake: `examples/plugin-c/` (it builds a ready package in the build folder).

## Writing a plugin in Rust

Through the crate `veka-plugin` only (Veka has no stable Rust interface, and the editor contains it
statically):

```rust
use veka_plugin::{Plugin, Value};

fn init(plugin: &mut Plugin) -> Result<(), String> {
    plugin.function("greet", |args| match args {
        [Value::Text(name)] => Ok(format!("Hello, {name}!").into()),
        _ => Err("greet(name): one text expected".into()),
    })?;
    Ok(())
}

veka_plugin::veka_plugin!(init);
```

With `crate-type = ["cdylib"]`. A panic becomes an error of the call. Example: `examples/plugin-rust/`.

Views: `plugin.view("Card", |call| …)` (when `plugin.can_build_views()`). `call.arg("title")`,
`call.binding("value")` (a [`Binding`] with `get`, `set` and `update`), `call.take_children()`, and
`veka_plugin::veka()` for every function of `veka.h` (`veka_plugin::veka` holds its types, copied from
`veka-ffi`). `Element` frees itself unless it is given to Veka; `Element::text`, `vstack`, `hstack`, `button` and
`veka_plugin::action` cover the common cases.

## In the editor: Add-ons and plugins

The **Add-ons and plugins** page lists what the open project can see by category, with its preview
(`Preview.png`), version, origin (project, library, Veka), dependencies and permissions. **In this project** keeps
what the project uses. **Open the Library** goes to Veka, where plugins are installed and add-ons added to projects
(`Docs/VEKA_LIBRARY.md`).

- The **switch** of a package writes `addons` / `plugins` in the `.veka`. An add-on works at once in the preview;
  one that declares permissions asks for them first. Turning a package off also deactivates the active ones
  that need it (the status bar lists them).
- A plugin takes effect after a restart: a banner « Restart the editor to load the plugins of this project » appears,
  also for a project opened after the start (the preview then offers it in place of the error), and
  **Restart** saves the open file, starts a new editor on the same project and closes this one. The editor
  loads the plugins of the project it opens when it starts, and the preview can call them (`prefix.name(…)`,
  and only them: a previewed file does not reach the editor's files or dialogs).
- **Install…** takes a `.vkaddon` / `.vkplugin` (a zip, its manifest at the root or in its only folder) or a
  folder (**Install Folder…**), into the user's library or, with « Copy into the project », into the project's
  `Addons/` / `Plugins/` (`<author>/<name>/<version>/`). A plugin shows first that it runs code with all the
  user's rights, its author and the sha256 of its files. An archive that would write outside its folder is
  refused. **Uninstall** removes a package of the project or of the library.

## Exporting an app

**Export App…** (Project tab) makes an app of the project for the system the editor runs on. Nothing is
compiled: the app is Veka's player (`VekaPlayer`, installed with the editor) under the app's name, with the
project's files, its add-ons and its plugins.

```text
Windows / Linux                    macOS
MyApp/                             MyApp.app/Contents/
├─ MyApp.exe   (the player)        ├─ Info.plist
├─ app/        (the project)       ├─ MacOS/MyApp        (the player)
│  ├─ MyApp.veka, Sources/…        ├─ Resources/app/     (the project)
│  └─ Addons/<author>/<name>/      ├─ Resources/AppIcon.icns
└─ plugins/<author>/<name>/        └─ PlugIns/<author>/<name>/
```

- The add-ons the project activates (and those they need) always go, with the sources.
- Each `runtime` plugin it activates goes with only the library of the target; **Leave Out** keeps one out
  (the exported manifest then does not activate it). `editor` and `host` plugins never go.
- A plugin with no library for the target (`binaries`) blocks the export, with the reason, until it is left out.
- The exported app loads only the plugins of its own `plugins/` folder (`Contents/PlugIns`), not those of the
  user's library.
- The folder must be outside the project; an app of the same name there is replaced.
- Limits: no icon on the Windows `.exe` yet, the `.vk` sources are inside the app in clear, and the app is not
  signed. Code: `veka_project::export`, `veka_editor::player`.

## Security

A plugin runs native code with all the rights of the user: it is not sandboxed. The editor warns before one is
installed, with its author and the sha256 of its files; the registry will announce the expected sha256.

## Not yet

- « Discover » (the registry, PR 6).
