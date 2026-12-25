# `veka/lyoka`

Lyoka, the 3D engine of Veka: scenes with models, lights, terrain, physics and particles in a `.vk` view, two
panels in Veka Editor, and the `lyoka` command with its MCP server. Windows x64 and macOS.

The plugin ships with Veka, like `veka/dock`. Its code stays in
[TheMiniBoss/Lyoka](https://github.com/TheMiniBoss/Lyoka): `release.json` names the published release that
`cargo xtask package` downloads, checks (sha256, id, version) and puts in `plugins/veka/lyoka`, with only the
programs of the system it builds for. To ship a newer Lyoka, change `release.json` (a workflow proposes it,
see `Docs/VEKA_LIBRARY.md`).

## In a project

```
// MyApp.veka
plugins: [{ id: "veka/lyoka", version: "^0.2.1" }],
```

```
use lyoka

view Studio {
    Scene(autoplay: true) {
        Camera("Eye", position: [0, 1, 5])
        Cube("Box") {
            Material("Clay", color: "#EB7355", roughness: 0.7)
        }
    }
}
```

## Its former id

Lyoka was published as `theminiboss/lyoka`. Projects, `veka.lock` and packages that use this id keep working:
Veka reads it as `veka/lyoka`, and writes the new id the next time it saves the project
(`crates/veka-project/src/renamed.rs`).
