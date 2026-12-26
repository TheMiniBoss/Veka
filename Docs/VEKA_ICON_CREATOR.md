# Icon Creator

A tool of Veka (**Library** page) that makes the icon of an app, as Apple's Icon Composer does: a background,
layers on top of it, a Liquid Glass or Abstract Waves look, and previews. It writes the icons that the macOS and Windows
exports use. Code: `crates/veka-icon` (the file, its pixels, the page), shown by `crates/veka-hub`.

## What it makes

| In the project | What it is |
| --- | --- |
| `Ressources/AppIcon.vkicon` | The icon's source (TOML), saved as you edit |
| `Ressources/AppIcon.assets/` | The SVG and image files the layers use, copied into the project |
| `Ressources/AppIcon.png` | 1024 × 1024, the rounded square of macOS with its margin |
| `Ressources/AppIcon.ico` | 16 to 256 pixels, the full rounded square, for Windows |

**Use this icon** writes the PNG and the ICO and sets the project's `icone` to the PNG. It asks first
when the project's icon is another file, or when `AppIcon.png` or `AppIcon.ico` were not made by Icon Creator
(its PNGs say so in a text chunk). Nothing is written when a layer cannot be drawn. Exporting for macOS turns
the PNG into the app's `.icns`; exporting for Windows puts the `.ico` next to the project's icon into the
exported program.

## The file

```toml
[background]
top = "#5AC8FA"
bottom = "#007AFF"
angle = 180            # where the gradient goes, clockwise from the top; left out for 180 (down)
waves = false          # Abstract Waves over the colors

[[layers]]
kind = "symbol"        # "symbol", "svg" or "image"
source = "star.fill"   # a symbol's name, or a file in AppIcon.assets
x = 0.0                # offset from the center, as a fraction of the icon
y = 0.0
size = 0.6             # as a fraction of the icon
color = "#FFFFFF"      # symbols and SVG
weight = 400           # symbols
rotation = 0.0         # clockwise, in degrees; left out for 0
opacity = 1.0
glass = true           # symbols and SVG
waves = false          # symbols and SVG: made of Abstract Waves
shadow = 0.35
hidden = false

[layers.waves_style]   # or [background.waves_style]; left out when nothing was changed
colors = "veka"        # "veka", "original", "amethyst", "ocean", "aurora", "sunset", "silver" or "custom"
color = "#B34BDD"      # the color of "custom"
size = 1.0             # the size of the waves, 0.4 to 2.5 (1 is Veka's)
relief = 1.0           # their height, 0 to 2
highlights = 1.0       # 0 to 2
variation = 0.0        # which moment of the moving matter is kept, 0 to 1
```

Layers are listed from the bottom to the top.

## How it is drawn

Veka's renderer draws each symbol or SVG layer alone, on a clear background; Icon Creator then composes
the icon on the processor: the background gradient, then for each layer its soft shadow and its pixels, and
for glass, a translucent fill that lets the blurred background through, with a highlight at the top and a
light on its edges. The previews are composed the same way as the files written.

Abstract Waves are Veka's own material, drawn still at 200 points by the same renderer (one moment of the
moving matter, chosen by `variation`), over the colors of what they lie on: over the background's gradient, or in the shape of a symbol or SVG layer, in the
layer's color (white for an SVG that keeps its colors, which are then multiplied by the waves). A layer is
either plain, Liquid Glass or Abstract Waves. When a layer is made of waves and also says `glass`, the
waves win.

The waves of the background stay behind the layers: a layer made of waves has them mirrored, so that the
background's never seem to go on across it, and what Liquid Glass lets through over them is their color,
without their lines. A layer's waves lie on its own color, often white, where the highlights of the material
barely show: **Highlights** also sets how strongly the bands stand out on a layer (100 % as the material
draws them). The renderer is kept from a picture to the next, so that a slider dragged redraws at once.

## The page

At the top: the project (a menu: the recent ones, or **Open…**) and the one main button, **Use this icon**. Center:
the icon on a light and a dark background and at 64, 32 and 16 pixels, with the platform (macOS or Windows) under
it. Right, a single panel.

Its top is the list of layers, with the layer toolbar under it. The add button (+) is alone until a layer is
selected; Bring forward, Send backward and Delete layer then grow out of it (they are one group of Abstract Waves
matter). **+ > Symbol** opens a search of the symbols and adds the chosen one as a new layer; **Change symbol…**, in
the settings of a symbol layer, replaces its symbol.

Under it, the settings of what is selected. First what most icons need: the background's two colors and **Angle**;
a layer's color and **Size**. **More options** has the rest: **Abstract Waves** for the background; for a layer,
**Material** (None, Liquid Glass, Abstract Waves), weight, place, **Rotation**, opacity and shadow. With Abstract
Waves, their look follows: **Colors** (a palette of Veka, or Custom with its **Waves color**), **Wave size**,
**Relief**, **Highlights** and **Variation**. The background and each layer keep their own. Every number has a
slider and a field for its exact value; a value outside the range is brought to its nearest end.

The rows of the panel (`number_row`, `menu_row`, `more_button`) are shared with Symbols:
`crates/veka-symbols-view/src/controls.rs`.
