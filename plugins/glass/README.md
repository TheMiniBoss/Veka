# `veka/glass`

Liquid glass, drops of glass that merge, and frosted glass. The plugin ships with Veka (`plugins/` next to the
editor, `Contents/Resources/plugins` on macOS): a project only has to activate it.

Veka itself keeps `.backdropBlur`, and draws everything in Abstract Waves. This plugin is for an app that asks for the
other look.

## In `.vk`

```
view Toolbar {
    glass.GlassGroup(smoothness: 14, interactive: true) {
        HStack(spacing: 8) {
            glass.Glass { Text("Home").padding(horizontal: 18, vertical: 10) }
            glass.Glass { Text("Search").padding(horizontal: 18, vertical: 10) }
        }
    }
}
```

- `glass.Glass(…) { … }`: its content over liquid glass, which bends what is behind it.
- `glass.GlassGroup(smoothness:, …) { … }`: one glass for the `glass.Glass` of its content, whose shapes merge like
  drops when they are closer than `smoothness` points. Each keeps its shape; the other settings are the group's.
- `glass.FrostedGlass(…) { … }`: a strong blur, a tint and a little grain.

| `Glass` and `GlassGroup` | |
| --- | --- |
| `style` | `"regular"` (default) or `"clear"` |
| `clarity` | 0 (tinted) to 1 (clear); 0.4, and 0.9 when `"clear"` |
| `tint` | a token (`"Pink"`) or `"#FF2D55"`; the background of the window by default |
| `interactive` | `true`: lit by the pointer |
| `shape`, `cornerRadius` | `"capsule"` (default), `"circle"`, `"ellipse"`, `"rectangle"`, `"roundedRectangle"`; a `cornerRadius` alone gives a rounded rectangle (not in `GlassGroup`) |
| `refraction`, `bezel` | how far the edge bends what is behind, and its width, in points: 22 and 18 |
| `aberration`, `highlight`, `shadow` | the colors split at the edge, its bright line, the shadow below: 0.3, 0.8, 0.2 |

| `FrostedGlass` | |
| --- | --- |
| `radius` | the blur, in points: 30 |
| `tint`, `tintAmount` | as above, and its share: 0.35 |
| `saturation`, `noise` | 1.6 and 0.035 |
| `shape`, `cornerRadius` | a rounded rectangle of 16 points by default |

Numbers animate with `withAnimation`. With "Reduce transparency" the glass becomes its tint, opaque.

From `.frostedGlass`, `.glass` and `.glassGroup` of Veka 0.130 and earlier: `Text("A").glass(style: .clear)` becomes
`glass.Glass(style: "clear") { Text("A") }`, and so on. The drawing is the same.

[`example.vk`](example.vk) shows them all.

## How it is made

`src/glass.wgsl` is an ordinary shader of `.backdropEffect`, which any app can use for a material of its own.
`src/look.rs` turns the settings above into its arguments, and `src/lib.rs` registers the three views.

## Build and try

```
cargo build -p veka-plugin-glass --release
cargo test -p veka-ffi --test glass
```
