# Icon Creator

A tool of Veka (**Tools** page) that makes the icon of an app, as Apple's Icon Composer does: a background,
layers on top of it, a Liquid Glass look, and previews. It writes the icons that the macOS and Windows
exports use. Code: `crates/veka-icon` (the file, its pixels, the page), shown by `crates/veka-hub`.

## What it makes

| In the project | What it is |
| --- | --- |
| `Ressources/AppIcon.vkicon` | The icon's source (TOML), saved as you edit |
| `Ressources/AppIcon.assets/` | The SVG and image files the layers use, copied into the project |
| `Ressources/AppIcon.png` | 1024 × 1024, the rounded square of macOS with its margin |
| `Ressources/AppIcon.ico` | 16 to 256 pixels, the full rounded square, for Windows |

**Update icon files** writes the PNG and the ICO and sets the project's `icone` to the PNG. It asks first
when the project's icon is another file, or when `AppIcon.png` or `AppIcon.ico` were not made by Icon Creator
(its PNGs say so in a text chunk). Nothing is written when a layer cannot be drawn. Exporting for macOS turns
the PNG into the app's `.icns`; exporting for Windows puts the `.ico` next to the project's icon into the
exported program.

## The file

```toml
[background]
top = "#5AC8FA"
bottom = "#007AFF"

[[layers]]
kind = "symbol"        # "symbol", "svg" or "image"
source = "star.fill"   # a symbol's name, or a file in AppIcon.assets
x = 0.0                # offset from the center, as a fraction of the icon
y = 0.0
size = 0.6             # as a fraction of the icon
color = "#FFFFFF"      # symbols and SVG
weight = 400           # symbols
opacity = 1.0
glass = true           # symbols and SVG
shadow = 0.35
hidden = false
```

Layers are listed from the bottom to the top.

## How it is drawn

Veka's renderer draws each symbol or SVG layer alone, on a clear background; Icon Creator then composes
the icon on the processor: the background gradient, then for each layer its soft shadow and its pixels, and
for glass, a translucent fill that lets the blurred background through, with a highlight at the top and a
light on its edges. The previews are composed the same way as the files written.

## The page

Left: the project (the recent ones, or **Open…**) and the layers. Center: the icon on a light and a dark
background, and at 64, 32 and 16 pixels. Right: the settings of the background or of the selected layer.
