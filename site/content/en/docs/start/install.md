---
title: Install Veka
summary: With the installer, or by building from source.
order: 10
---
## With the installer

The simplest way, without Rust: download the installer from the [Downloads](@/downloads/_index.md) page.

- **Windows**: `VekaSetup-<version>-x64.exe`. Installs Veka.
- **macOS**: `Veka-<version>-macOS.dmg`. Drag `Veka.app` to Applications.

Open Veka and click **Install Veka Editor**: it then asks for the name of your first project. To code in Rust, C or C++, choose **Continue without the editor**. The settings of Veka (the gear) hold each part:

| Part | For |
| --- | --- |
| Veka Editor | designing and building apps. It comes with the `veka` command |
| Veka command | running and checking `.vk` apps, without the editor |
| C and C++ SDK | using Veka from C or C++ (and C#, Unreal, Unity through the C interface) |

Nothing is downloaded by itself. Veka can keep several versions of each: each project opens with its own editor.
Each part is also an archive of the [releases](https://github.com/TheMiniBoss/Veka/releases), to use without Veka: `VekaCLI-…-cli.zip` and `VekaSDK-…-cpp.zip`.

The `veka` command is used like this:

```sh
veka app.vk                 # opens a .vk in a window
veka editor MyApp.veka      # opens Veka Editor
veka mcp                    # MCP server for agents
veka --version
```

> [!NOTE]
> See [the steps to open it](@/docs/troubleshooting/unsigned-files.md) if the system shows a signature warning.

## With Rust

There is nothing to install but Rust (and, on Windows, the Visual Studio C++ tools with "C++ ATL"). In the settings of Veka, **Install…** beside Rust adds Veka to the app you choose. By hand, add this line to your `Cargo.toml`, on the tag of a release:

```toml
veka = { git = "https://github.com/TheMiniBoss/Veka", tag = "v0.108.0-YYMMDD.N" }
```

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
