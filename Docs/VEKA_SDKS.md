# The SDKs, without the editor

Status: **approved** by TheMiniBoss (2026-12-23).

## Why

Someone who only writes a C++ app, or only runs `.vk` files, shouldn't have to install Veka Editor. Installing
the editor still brings everything the editor needs.

## The parts

| Part | What it holds | Where it is installed |
| --- | --- | --- |
| Veka Editor | `VekaEditor`, `VekaPlayer`, the `veka` command, the plugins shipped with Veka | `Editors/<version>/` |
| Veka command | the `veka` command (`.vk` apps, checks, translations, MCP server) and the plugins shipped with Veka | `CLI/<version>/` |
| C and C++ SDK | `include/`, `lib/`, `cmake/`, `examples/` (also what C#, Unreal and Unity use) | `SDK/<version>/` |
| Rust | nothing to download: **Install…** adds one line to the app's `Cargo.toml`, on the tag of a Release | Cargo's own folders |

Each part keeps its versions side by side, like the editor, and `current` points to the newest one.

- The **editor no longer holds the C and C++ SDK**: it never used it, and it was two thirds of its size.
- `VEKA_SDK` points to `SDK/current`.
- `bin` of Veka's data folder points to the `bin/` of the newest editor or command installed (the editor wins a
  tie). Windows adds that one folder to `PATH`, so `veka` works with either part.
- Someone who already had an editor keeps the SDK it held: Veka copies it to `SDK/<version>` once.
- `veka editor`, from the command installed on its own, opens the editor Veka installed: that one has the
  player that exporting an app needs.

## Veka

The settings (the gear) hold the editor with its Install or Update button, then a switch for the veka command and
one for the SDK, each with its size, progress and Retry, and the installed versions, each with Remove. Nothing is
downloaded by itself: at first launch Veka offers the editor, which can be left aside.

## Releases

Two archives per system are added, without Veka needed to use them:

- `VekaSDK-<version>-windows-x64-cpp.zip`, `VekaSDK-<version>-macOS-cpp.zip`
- `VekaCLI-<version>-windows-x64-cli.zip`, `VekaCLI-<version>-macOS-cli.zip`

Their names don't end like the editor's archive (`-windows-x64.zip`, `-macOS.zip`): an older Veka takes the
first file that ends so.

## Approaches

1. **Separate archives in each Release, installed by Veka** (chosen): the same files serve Veka and people who
   download them by hand.
2. Check boxes in the Windows setup: nothing for macOS, and no way to add a part later.
3. Separate archives only: no update, no removal, and Veka would still install the editor by itself.

For the editor's archive, TheMiniBoss chose to leave the C and C++ SDK out (rather than keep installing it with
the editor). Publishing on crates.io was left for later: Veka has no license yet, and a published version can't
be deleted.

## Not in this step

A C++ wrapper over `veka.h`, and C#, Unreal or Unity bindings.
