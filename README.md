# Veka

A user interface library for Windows and macOS, written in Rust. Write apps in Rust, in C, or in `.vk`, Veka's own
language, close to SwiftUI and reloaded as you type.

- Website and documentation: <https://theminiboss.github.io/Veka/>
- What changed in each version: [`Docs/CHANGELOG.md`](Docs/CHANGELOG.md)

## Install

No Rust needed: download the installer from the [Releases](https://github.com/TheMiniBoss/Veka/releases).

- **Windows**: `VekaSetup-<version>-x64.exe`. To uninstall: Settings > Apps.
- **macOS**: `Veka-<version>-macOS.dmg`. Drag `Veka.app` into Applications. To uninstall: the Trash.

Veka then installs what you ask for, and nothing else: Veka Editor, the `veka` command, or the C and C++ SDK
([`Docs/VEKA_SDKS.md`](Docs/VEKA_SDKS.md)). The files are not signed yet: at the first launch, choose More info > Run
anyway (Windows), or right-click > Open (macOS).

```text
veka app.vk                    opens a .vk in a window (also: veka run app.vk --size 800x600)
veka editor MyApp.veka         opens Veka Editor
veka guide                     writes Veka's design rules in the AGENTS.md of a project
veka mcp [--root FOLDER]       the MCP server, for Claude and other agents
veka --version | help
```

## In Rust

```toml
[dependencies]
veka = { git = "https://github.com/TheMiniBoss/Veka", tag = "…" }
```

```rust
use veka::prelude::*;

fn counter() -> impl View {
    let mut clicks = State::new(0);

    VStack![spacing: 16;
        Text("Hello Veka").font(Font::Title),
        Button(format!("Clicks: {clicks}"), move || clicks += 1),
    ]
    .padding(24)
}

fn main() {
    App::new().window("Counter", counter).run().unwrap();
}
```

```sh
cargo run --example compteur      # a window
cargo run --example modern_app    # a modern screen
```

## In `.vk`

```
view Counter {
    @State var clicks = 0

    VStack(spacing: 16) {
        Text("Hello Veka").font(.title)
        Button("Clicks: \(clicks)") { clicks += 1 }
    }
    .padding(24)
}
```

More in [`crates/veka/examples/vk/`](crates/veka/examples/vk/). Veka Editor and the hub are written in `.vk`:
[`apps/editor/editor.vk`](apps/editor/editor.vk), [`apps/hub/hub.vk`](apps/hub/hub.vk).

## In C

The header is [`crates/veka-ffi/include/veka.h`](crates/veka-ffi/include/veka.h). CMake builds the library, then the
examples of [`examples/c`](examples/c):

```sh
cmake -S examples/c -B build/c
cmake --build build/c
build/c/compteur                 # Windows: build\c\Debug\compteur.exe
```

## With an AI

**For AI assistants:** read [`Docs/guidelines/modern-apps.md`](Docs/guidelines/modern-apps.md) before writing any Veka
screen, start from one of its complete screens, and look at the result in light and dark before you say it is done.

`veka guide` writes this in the `AGENTS.md` of a project (new projects already have it), and the
[MCP server](crates/veka-mcp/README.md) gives an agent the rules, the checks and pictures of its screens.

## Documentation of the repository

| | |
|---|---|
| Design rules | [`Docs/guidelines`](Docs/guidelines/README.md), [`Docs/DESIGN_CHECK.md`](Docs/DESIGN_CHECK.md) |
| Materials (Abstract Waves, glass, blurred) | [`Docs/VEKA_MATERIALS.md`](Docs/VEKA_MATERIALS.md) |
| Plugins, add-ons and the Library | [`Docs/PLUGINS.md`](Docs/PLUGINS.md), [`Docs/ADDONS.md`](Docs/ADDONS.md), [`Docs/VEKA_LIBRARY.md`](Docs/VEKA_LIBRARY.md) |
| Veka inside a game or an engine | [`Docs/HOST_MODE.md`](Docs/HOST_MODE.md) |
| Web pages | [`Docs/VEKA_WEB.md`](Docs/VEKA_WEB.md) |
| The editor, the hub and the tools | [`Docs/VEKA_EDITOR_REDESIGN.md`](Docs/VEKA_EDITOR_REDESIGN.md), [`Docs/VEKA_HUB.md`](Docs/VEKA_HUB.md), [`Docs/VEKA_ICON_CREATOR.md`](Docs/VEKA_ICON_CREATOR.md) |
| Releases | [`Docs/VERSIONING.md`](Docs/VERSIONING.md), [`Docs/VEKA_UPDATES.md`](Docs/VEKA_UPDATES.md), [`Docs/VEKA_INSTALLER.md`](Docs/VEKA_INSTALLER.md) |
| Testing an app by commands | [`Docs/TEST_DRIVER.md`](Docs/TEST_DRIVER.md) |
| The first design of the architecture (French) | [`Docs/VEKA_ETAPE1.md`](Docs/VEKA_ETAPE1.md) |

## Crates

| Crate | Role |
|---|---|
| `veka` | the façade: `use veka::prelude::*` |
| `veka-foundation`, `veka-graphics`, `veka-text`, `veka-colora`, `veka-anima`, `veka-ui`, `veka-charts`, `veka-symbols`, `veka-lang` | the core, with no call to the system (it compiles to WebAssembly) |
| `veka-render`, `veka-render-wgpu`, `veka-pdf` | GPU drawing (DirectX 12, Metal), PDF |
| `veka-platform`, `veka-platform-windows`, `veka-platform-macos`, `veka-system` | native windows (Win32, AppKit) and the services of the system |
| `veka-app`, `veka-run` | the host: platform → views → drawing; the `veka` command |
| `veka-ffi`, `veka-plugin` | the C interface (`veka.h`) and the one of plugins (`veka_plugin.h`) |
| `veka-project`, `veka-tooling`, `veka-mcp` | `.veka` projects, the language tools, the MCP server |
| `veka-editor`, `veka-hub`, `veka-install`, `veka-docs`, `veka-icon`, `veka-symbols-view` | Veka's apps |

## Work on Veka

Rust's version is set by `rust-toolchain.toml`. Windows needs the C++ tools of Visual Studio (17.11 or later) with
« C++ ATL », macOS the Xcode Command Line Tools, and the C examples CMake 3.20 or later.

```sh
cargo test --workspace
cargo xtask check-core           # the core calls no system API
cargo xtask header               # writes veka.h again
cargo xtask package              # the installer of this platform
cargo run --release -p veka --example large_bench   # what a large app costs
```

Branches are named `type/subject` (`feature/…`, `fix/…`, `chore/…`). Each pull request follows
[`Docs/VERSIONING.md`](Docs/VERSIONING.md) and adds an entry to the changelog, newest first.
