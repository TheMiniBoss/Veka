---
title: Install Veka
summary: With the installer, or by building from source.
order: 10
---
## With the installer

The simplest way, without Rust: download the installer from the [Downloads](@/downloads/_index.md) page.

- **Windows**: `VekaSetup-<version>-x64.exe`. Installs Veka.
- **macOS**: `Veka-<version>-macOS.dmg`. Drag `Veka.app` to Applications.

At the first launch, Veka installs Veka Editor, with the `veka` command and the C SDK. It keeps them up to date and can keep several versions: each project opens with its own.

The `veka` command is used like this:

```sh
veka app.vk                 # opens a .vk in a window
veka editor MyApp.veka      # opens Veka Editor
veka mcp                    # MCP server for agents
veka --version
```

> [!NOTE]
> See [the steps to open it](@/docs/troubleshooting/unsigned-files.md) if the system shows a signature warning.

## From source

You need:

- Rust, through `rustup`: the repository's `rust-toolchain.toml` file pins the version;
- Windows: the Visual Studio C++ tools with the Windows SDK; macOS: the Xcode Command Line Tools;
- for the C example: CMake 3.20 or later.

```sh
git clone https://github.com/TheMiniBoss/Veka.git
cd Veka
cargo run --example compteur
```

A window opens: go on with [Your first window](@/docs/start/first-window.md).
