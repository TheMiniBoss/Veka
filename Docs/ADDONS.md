# Add-ons

An add-on is a package of Veka elements written in `.vk` (views, timelines, themes, resources). It never contains
native code: what needs native code is a plugin (`Docs/PLUGINS.md`), and an add-on can depend on one.
Design: `Docs/PLUGINS.md`. This is PR 1 of that plan.

## The package

```
fireworks/
├─ addon.vk      ← manifest
├─ Sources/
│  ├─ Fireworks.vk
│  └─ Spark.vk
├─ Resources/
├─ Preview.png
└─ README.md
```

```
// addon.vk
{
    id: "theminiboss/fireworks",          // author/name: lowercase letters, digits, - and _
    name: "Fireworks Button",
    version: "1.2.0",                     // major.minor.patch
    veka: "^0.1",                         // the Veka versions it works with (optional)
    description: "A button that launches fireworks.",
    author: "TheMiniBoss",
    license: "MIT",
    category: "effects",                  // where the Library lists it (`Docs/VEKA_LIBRARY.md`)
    entry: "Sources/Fireworks.vk",        // what `import "@theminiboss/fireworks"` gives
    platforms: ["windows", "macos", "web"],
    permissions: ["files"],               // files, dialogs, network, projects
    plugins: [],                          // e.g. [{ id: "veka/sfml", version: "^1.0" }]
    addons: [{ id: "theminiboss/particles", version: "^1.0" }],
}
```

Rust: `veka_project::AddonManifest::parse`.

## Using an add-on

```swift
import "@theminiboss/fireworks" as Fw          // the entry file
import "@theminiboss/fireworks/Sources/Spark.vk"   // one file of the add-on

view App {
    Fw.FireworksButton(label: "Bravo!")
}
```

Inside an add-on, a relative import (`import "Sources/Spark.vk"`) is relative to the add-on's folder.

## Where add-ons are found

The first place wins:

1. **The project**: `MyApp/Addons/<author>/<name>/` (shared with the project, in git).
2. **The user's library**: `%LOCALAPPDATA%\Veka\Library\Addons\<author>\<name>\<version>\` (Windows),
   `~/Library/Application Support/Veka/Library/Addons/…` (macOS), `$XDG_DATA_HOME/veka/library/Addons/…`
   (Linux). `VEKA_LIBRARY` replaces the library's folder.
3. **Shipped with Veka**: `addons/` next to the executable, `Contents/Resources/Addons` in a macOS bundle.

In each place an add-on is `<author>/<name>/addon.vk`, or one folder per version:
`<author>/<name>/<version>/addon.vk`.

## Activation, versions and `veka.lock`

Installing is not enough: the project activates what it uses, in its manifest.

```
// MyApp.veka
{
    ...
    addons:  [{ id: "theminiboss/fireworks", version: "^1.2" }],
    plugins: [{ id: "veka/sfml", version: "^1.0" }],
}
```

- Requests: `^1.2` (this version or a later compatible one; below 1.0 the minor is the breaking part), `=1.2.0`
  (exact). `1.2` means `^1.2`.
- One version of each add-on in a project. The project's own copy wins, then the version in `veka.lock`, then the
  newest that fits. Two requests no version satisfies are an error that names both.
- An add-on that needs a plugin the project does not activate, or another Veka version (`veka`), is refused with
  the reason.
- `veka.lock`, next to the manifest, keeps the exact version and the sha256 of each add-on's files. It is written
  when it changes; keep it in git. A copy whose files differ from the lock is reported.
- An import of an add-on that is installed but not activated says so, and how to activate it.

Rust: `Project::resolve_addons`, `Project::loader`, `veka_project::loader_for_file`, `Library`.

## Permissions

The `.vk` does nothing dangerous by itself, except through the system functions. An add-on declares the ones it
needs in `permissions`; a file of an add-on that calls a system function it did not declare is refused, even if
the app may call it:

| Permission | Functions |
|---|---|
| `files` | `readFile`, `writeFile`, `listDir`, `createDir`, `removePath`, `renamePath`, `fileExists`, `isDirectory`, `fileSize`, `fileTree`, `loadImage`, `launchFiles` |
| `dialogs` | `openFileDialog`, `saveFileDialog`, `chooseFolderDialog` |
| `projects` | `openProject`, `createProject` |
| `network` | (none yet) |

The editor will show them and ask before activating an add-on (Library tab, PR 3).

## Where it works

`import "@…"` works wherever a `.vk` file of a project is read: `veka run`, `App::window_vk`, the project and file
checks (`veka-tooling`, the MCP server), and `veka_vk_load_file` in C.

## Next

PR 2: the plugin interface (`veka_plugin.h`, `VekaPluginApi`, `veka-plugin`). PR 3: the Library tab in the
editor (install, activate, restart).
