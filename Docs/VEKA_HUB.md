# Veka, the hub

Veka is what people install. It installs Veka Editor, keeps several versions side by side, lists recent
projects and opens each one in its editor version, installs add-ons and plugins from the Library
(`Docs/VEKA_LIBRARY.md`), shows Veka Documentation on its **Learn** page (and a project's wiki from that
project's menu), has Veka Symbols and Icon Creator (`Docs/VEKA_ICON_CREATOR.md`) on its **Tools** page, and
updates itself and the editor. Code: `apps/hub`
(`hub.vk`, `Localizable.vktrad`), `crates/veka-hub` (the program) and `crates/veka-install` (what Veka and
the editor share: Releases, installed editors, recent projects, self-update).

## What a Release holds

| File | What it is |
| --- | --- |
| `VekaSetup-<version>-x64.exe` | Installs Veka on Windows |
| `VekaEditor-<version>-windows-x64.zip` | The editor Veka installs: `VekaEditor.exe`, `VekaPlayer.exe`, `bin/veka.exe`, `sdk/`, `plugins/` |
| `Veka-<version>-macOS.dmg` | `Veka.app` and a link to Applications |
| `VekaEditor-<version>-macOS.zip` | `VekaEditor.app`, which holds the editor, the command and the SDK |
| `SHA256SUMS.txt` | The sums of the files above |

`cargo xtask package` builds them.

## On the computer

Veka's data is in `%LOCALAPPDATA%\Veka`, `~/Library/Application Support/Veka` or `$XDG_DATA_HOME/veka`
(`VEKA_DATA` replaces it, for tests):

| Path | What it is |
| --- | --- |
| `Editors/<version>/` | One folder per installed version (`0.96.0-261223.1`) |
| `Editors/current` | A junction (Windows) or link to the newest one |
| `projects.json` | Recent projects, with the editor version each one opens with |
| `editor-installed` | Written once an editor was installed (see below) |
| `hub-path` | Where Veka last ran from, for the editor to open it |
| `Downloads/` | Files being downloaded |

A version is unpacked into a staging folder, then renamed: a failed installation is never listed. Removing
a version renames it first, so a program in use stops the removal before anything is half deleted. A project
whose version was removed opens with the newest one, and says so.

## Editors and updates

- The first time (no editor installed, no `editor-installed`), Veka installs the latest editor by itself.
  Editors removed on purpose are not installed again.
- A stable Veka only installs stable editors.
- Veka offers a newer Veka at the bottom of its sidebar. **Update and restart** downloads the setup (or disk
  image), checks its sum and installs it over Veka, which reopens.
- An editor that Veka installed (it runs from `Editors/`) looks for no update of its own: **Check for
  Updates** opens Veka. Opened without a project on Windows, it opens Veka.

## Windows setup

`installer/windows/Veka.iss` installs `Veka.exe` (and the same program as `VekaEditor.exe`, so that pinned
shortcuts and "Open with" entries made for older versions keep working), associates `.veka` files and
`veka://` links with Veka, optionally adds `Editors\current\bin` to the user's `PATH`, and sets `VEKA_SDK`
to `Editors\current\sdk`. Veka Symbols is a tool of Veka (**Tools** page) and a page of Veka Editor, no
longer an app of its own: updating removes its old Start menu shortcut. Updating from an older version
removes the editor files it had installed next to itself; Veka then installs the editor. Uninstalling removes
Veka and the installed editors, and keeps the list of projects.

## macOS

`Veka.app` opens `.veka` projects (`LSHandlerRank` Owner; the editor's apps only offer to) and `veka://`
links. Updating replaces
`Veka.app` once it has quit.
