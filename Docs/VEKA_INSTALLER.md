# VekaEditor.exe and the Veka installer: design

Status: **approved** by TheMiniBoss (2026-12-04).
The names of files and programs are in English.

> Since Veka, the hub, the installer installs Veka, which installs the editor, the veka command or the SDK:
> see [`VEKA_HUB.md`](VEKA_HUB.md) and [`VEKA_SDKS.md`](VEKA_SDKS.md) for what is installed now.

## 1. The editor as a standalone executable

New crate `crates/veka-editor` (binary `VekaEditor`):

- It **embeds** `apps/editor/editor.vk` in the executable (`include_str!`). No `.vk` file beside it, no command.
  The fonts are already embedded by `veka-text`.
- It reuses the machinery of `veka-run` (same engine), with a window of 1280×780 and the title "Veka Editor".
- Windows: `windows_subsystem = "windows"` (no black console on a double-click), icon and version in the
  properties of the file (Windows resource, `.ico`).
- macOS: `VekaEditor.app` (an `.app` folder with `Info.plist` and a `.icns` icon), made by `cargo xtask bundle`.
- **Opening a `.veka` at launch**: Windows passes the path as an argument; macOS sends it through an Apple event
  (`application:openURLs:`), also when the editor is already open. This adds the host side (`veka-app` /
  `veka-platform-macos`) and a `.vk` function `launchFiles()` (the list of the paths received), which the editor
  uses to open the project.
- During development, `cargo run -p veka-run -- apps/editor/editor.vk` still works (hot reload).

Icon: provisional (a "V" on the accent color) until one is provided.

## 2. What the installer installs

| Element | Role |
|---|---|
| `VekaEditor` | The editor, opened by a double-click on a `.veka` |
| `veka` | The command: `veka app.vk`, `veka editor`, `veka mcp` (the MCP server) |
| SDK: `include/veka.h`, `lib/veka.dll` + `veka.dll.lib` (Windows), `lib/libveka.dylib` (macOS), static library, CMake example | To use Veka from C, C++, C#, Unreal, Unity |

The user does not need Rust.

## 3. Windows: an `.exe` installer (Inno Setup)

File produced: `VekaSetup-0.1.0-x64.exe`.

Why Inno Setup rather than an `.msi` (WiX): a single readable script, installation without administrator rights,
a built-in uninstaller, the file association and the addition to the `PATH` in a few lines. The `.msi` is mostly
for company deployments; it can be added later.

Location:

- By default, **for the user alone, without an administrator**: `%LOCALAPPDATA%\Programs\Veka\`.
- As a choice in the installer, **for all users** (administrator): `C:\Program Files\Veka\`.

```
Veka\
├─ VekaEditor.exe
├─ bin\        veka.exe
├─ sdk\        include\veka.h, lib\veka.dll, veka.dll.lib, veka.lib, examples\c\
└─ unins000.exe
```

What the installer does:

- A "Veka Editor" shortcut in the Start menu (desktop as an option).
- `.veka` associated with VekaEditor (project icon, "Open with Veka Editor").
- An option, checked: add `Veka\bin` to the `PATH` (for the `veka` command in a terminal).
- A `VEKA_SDK` variable that points to `Veka\sdk` (for CMake, Unreal, Unity).
- Uninstall: "Settings > Apps" or the Start menu. It removes the files, the association, the `PATH` entry and
  `VEKA_SDK`. Projects are never touched.

## 4. macOS: a `.dmg` disk image

File produced: `Veka-0.1.0-macOS.dmg` (universal binary: Apple Silicon and Intel).

The `.dmg` holds `VekaEditor.app` and a shortcut to `Applications`: drag it, and it is installed. This is the
normal way on a Mac, and uninstalling means putting the app in the trash.

Everything is **inside** the app:

```
VekaEditor.app/Contents/
├─ MacOS/VekaEditor
├─ Resources/bin/        veka
├─ Resources/sdk/        include/veka.h, lib/libveka.dylib, libveka.a, examples/c/
└─ Info.plist            declares the "Veka Project" type (.veka, package) and opens it with the editor
```

The Finder then shows a project `MyApp.veka` as a single element, and a double-click opens it in the editor.
For the command line, the editor will later offer "Install the commands in the terminal" (a link in
`/usr/local/bin`, like VS Code). A `.pkg` would bring nothing more, and macOS has no uninstaller for it.

## 5. Build

- `cargo xtask package` builds everything in release and produces the installer of the current platform
  (folder `target/package/`).
- New GitHub workflow `release.yml`: on Windows and macOS, at each `v*` tag (and on demand). It publishes
  `VekaSetup-….exe` and `Veka-….dmg` in a **GitHub Release** of the repository. For PRs, the CI only checks that
  packaging works.

## 6. Signature

No signature to begin with:

- Windows: SmartScreen will show "Windows protected your PC" at the first launch ("More info > Run anyway").
- macOS: ad hoc signature; at the first launch, right click > Open.

To remove these warnings, a code signing certificate (Windows) and an Apple Developer account at $99 a year for
notarization (macOS) will be needed later. The workflow keeps a place for these secrets.

## 7. Split into PRs

1. `veka-editor`: `VekaEditor.exe` / `VekaEditor.app`, icon, `launchFiles()` and opening a file at launch (Windows
   and macOS).
2. Windows installer (Inno Setup) + macOS `.dmg` + `cargo xtask package` + Release workflow.

Depends on PR #38 (the editor): PR 1 waits for its merge, or starts from its branch.

## State
- PR 1 (#43): `veka-editor` (`VekaEditor.exe`, `VekaEditor.app`), `launchFiles()`, `cargo xtask bundle`.
- PR 2: `cargo xtask package [--universal]` → `target/package/VekaSetup-<version>-x64.exe` (script
  `installer/windows/Veka.iss`) or `Veka-<version>-macOS.dmg`. SDK: `installer/sdk` (`VekaConfig.cmake`, example
  `counter`) + `veka.h` + libraries + `lib/veka-static-libs.txt`. Workflow `package.yml`: on each PR, a silent
  installation, checks (files, association, PATH, the SDK's CMake example) and an uninstall on Windows; a universal
  `.app`, an ad hoc signature and the SDK's example on macOS. `v*` tag: GitHub Release.
- PR 3: a single `veka` command (crate `veka-run`, installed under the name `veka`): `veka app.vk` /
  `veka run app.vk`, `veka editor [MyApp.veka]`, `veka mcp [--root]`, `veka --version`, `veka help`. `veka-run` and
  `veka-mcp` are no longer installed (the `veka-mcp` binary goes away; its server is `veka_mcp::serve`). macOS SDK:
  `libveka.dylib` not stripped (Xcode 27's linker refuses it otherwise) and identified as `@rpath/libveka.dylib`.
