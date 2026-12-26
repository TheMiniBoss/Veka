# Veka, the hub

Veka is what people install. It installs Veka Editor, the veka command or the C and C++ SDK
([`VEKA_SDKS.md`](VEKA_SDKS.md)), keeps several versions side by side, lists recent
projects and opens each one in its editor version, installs add-ons and plugins from the Library
(`Docs/VEKA_LIBRARY.md`), shows Veka Documentation on its **Learn** page (and a project's wiki from that
project's menu), has Veka Symbols and Icon Creator (`Docs/VEKA_ICON_CREATOR.md`) in its Library, and
updates itself. Code: `apps/hub`
(`hub.vk`, `Localizable.vktrad`), `crates/veka-hub` (the program) and `crates/veka-install` (what Veka and
the editor share: Releases, what Veka installs, recent projects, self-update).

## At launch

The window opens on Veka's opening (`apps/hub/opening.vk`, on the scene of `aurora.vk`, which Veka Setup uses too).
It plays over the pages, already loaded behind it, and fades after a second. A click or Escape skips it. It does
not play for a link, for a project that didn't open, or with reduced motion. On Windows, a
double-click on a project opens the editor without showing Veka. On macOS, the Finder gives the project to Veka once it
runs: its window shows, and the opening stops as soon as the project arrives.

The editor has no opening: its window shows the project's name and a progress bar (`apps/editor/loading.vk`)
while its plugins load, then the editor (`crates/veka-editor/src/launch.rs`).

## The window

Three places in the middle of the top bar, and nothing else to learn:

- **Projects**: a card per recent project, with its icon, or a cover and its first letter. A click opens it; the
  card swells and says **Opening…** while the editor starts. The round button has the rest: another editor
  version, the wiki, the folder, removing it from the list. A search appears from the seventh project.
- **Library**: the tools of Veka first (Icon Creator, Symbols), then the add-ons and plugins, in one list. A click
  on a row opens the tool, or the page of the package.
- **Learn**: Veka Documentation.

The gear at the end opens the settings: the editor, the tools for developers and the installed versions. **Update**
appears beside it when there is a newer Veka.

**New project** asks for a name, already filled with a free one (`MyApp`, `MyApp2`…). The folder is `Documents/Veka`
until **Change…** picks another, which is remembered (`new-projects.txt`).

## What a Release holds

| File | What it is |
| --- | --- |
| `VekaSetup-<version>-x64.exe` | Installs Veka on Windows |
| `VekaEditor-<version>-windows-x64.zip` | The editor Veka installs: `VekaEditor.exe`, `VekaPlayer.exe`, `bin/veka.exe`, `plugins/` |
| `VekaCLI-<version>-windows-x64-cli.zip` | The veka command on its own: `bin/veka.exe`, `plugins/` |
| `VekaSDK-<version>-windows-x64-cpp.zip` | The C and C++ SDK: `include/`, `lib/`, `cmake/`, `examples/` |
| `Veka-<version>-macOS.dmg` | `Veka.app` and a link to Applications |
| `VekaEditor-<version>-macOS.zip` | `VekaEditor.app`, which holds the editor and the command |
| `VekaCLI-<version>-macOS-cli.zip` | The veka command on its own |
| `VekaSDK-<version>-macOS-cpp.zip` | The C and C++ SDK |
| `SHA256SUMS.txt` | The sums of the files above |

`cargo xtask package` builds them.

## On the computer

Veka's data is in `%LOCALAPPDATA%\Veka`, `~/Library/Application Support/Veka` or `$XDG_DATA_HOME/veka`
(`VEKA_DATA` replaces it, for tests):

| Path | What it is |
| --- | --- |
| `Editors/<version>/` | One folder per installed version (`0.96.0-261223.1`) |
| `CLI/<version>/`, `SDK/<version>/` | The veka command on its own, and the C and C++ SDK |
| `Editors/current`, `CLI/current`, `SDK/current` | A junction (Windows) or link to the newest one |
| `bin` | A junction or link to the `bin/` of the newest veka command (the editor's or `CLI`'s) |
| `projects.json` | Recent projects, with the editor version each one opens with |
| `new-projects.txt` | The folder new projects go to, once another one was chosen |
| `without-editor` | Written once Veka is used without its editor: no welcome anymore |
| `sdk-kept` | Written once the SDK of an older editor was looked for (see below) |
| `hub-path` | Where Veka last ran from, for the editor to open it |
| `Downloads/` | Files being downloaded |

A version is unpacked into a staging folder, then renamed: a failed installation is never listed. Removing
a version renames it first, so a program in use stops the removal before anything is half deleted. A project
whose version was removed opens with the newest one, and says so.

## Installs and updates

- Nothing is downloaded by itself: with nothing installed, Veka offers its editor. **Install Veka Editor**
  downloads it, then asks for the name of the first project. **Continue without the editor** is remembered
  (`without-editor`): projects can be created, and the settings still offer it.
- **Settings** says what is installed. The editor has one button, Install or Update. The veka command and the SDK
  have a switch: on installs the latest version, off removes every version after a question. Each shows its
  progress and Retry. A part that the Release doesn't hold isn't offered.
- **Installed versions**, closed at first, lists each version, with Remove.
- Editors before 0.108 held the SDK. Once, Veka copies the SDK of the newest of them to `SDK/`, so that
  whoever had it keeps it. An SDK removed afterwards stays removed.
- For Rust, **Install…** asks for the folder of an app and adds the line to its `Cargo.toml`, on the tag of the latest
  Release. A line already there moves to that tag and keeps its features; a path, a branch or a workspace's version is
  left alone, and Veka says so. The button beside it copies the line instead.
- A stable Veka only installs stable Releases.
- Veka offers a newer Veka with **Update**, in the top bar of every page. It downloads the setup (or disk
  image), checks its sum and installs it over Veka, which reopens.
- An editor that Veka installed (it runs from `Editors/`) looks for no update of its own: **Check for
  Updates** opens Veka. Opened without a project on Windows, it opens Veka.

## Windows setup

`installer/windows/Veka.iss` installs `Veka.exe` (and the same program as `VekaEditor.exe`, so that pinned
shortcuts and "Open with" entries made for older versions keep working), associates `.veka` files and
`veka://` links with Veka, optionally adds `%LOCALAPPDATA%\Veka\bin` to the user's `PATH`, and sets `VEKA_SDK`
to `%LOCALAPPDATA%\Veka\SDK\current`. Veka Symbols is a tool of Veka (**Library** page) and a page of Veka Editor, no
longer an app of its own: updating removes its old Start menu shortcut. Updating from an older version
removes the editor files it had installed next to itself. Uninstalling removes Veka and everything it
installed, and keeps the list of projects.

## macOS

`Veka.app` opens `.veka` projects (`LSHandlerRank` Owner; the editor's apps only offer to) and `veka://`
links. Updating replaces
`Veka.app` once it has quit.
