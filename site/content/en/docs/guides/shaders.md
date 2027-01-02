---
title: Shaders on a view
summary: Like SwiftUI's colorEffect, distortionEffect and layerEffect, a small WGSL function changes the pixels of a view.
order: 115
---
A shader is a small function that runs on the GPU, once per pixel. Veka draws the view apart, then the function redraws it. It is written in WGSL, wgpu's language, and works identically on Windows and Mac.

| Modifier | The function | What it returns |
| --- | --- | --- |
| `color_effect` | `fn effect(position: vec2f, color: vec4f, …) -> vec4f` | the new color of the pixel |
| `distortion_effect` | `fn effect(position: vec2f, …) -> vec2f` | where to read the pixel |
| `layer_effect` | like `color_effect` | the new color, reading around with `layer(position)` |

`position` is in points from the top left corner of the view. Colors are premultiplied, in linear light. `view_size()` gives the size of the view and `layer(position)` reads the view at another place. The parameters after the fixed ones are yours: `f32`, `vec2f` or `vec4f` (a color), eight at most.

```wgsl
// wave.wgsl: the view ripples like a flag.
fn effect(position: vec2f, time: f32) -> vec2f {
    return position + vec2f(0.0, sin(position.x / 16.0 + time * 4.0) * 4.0);
}
```

```rust tab
use veka::prelude::*;

const TINT: &str = "
fn effect(position: vec2f, color: vec4f, amount: f32, tint: vec4f) -> vec4f {
    return mix(color, tint * color.a, amount);
}";

fn main() {
    App::new()
        .window("Shaders", || {
            let tint = Shader::new(TINT).float(0.6).color(Color::rgb(1.0, 0.4, 0.2));
            Text("Hello")
                .font(Font::LargeTitle)
                .color_effect(tint)
        })
        .run()
        .unwrap();
}
```

```c tab
#include <veka.h>

static const char *WAVE =
    "fn effect(position: vec2f, time: f32) -> vec2f {"
    "    return position + vec2f(0.0, sin(position.x / 16.0 + time * 4.0) * 4.0);"
    "}";

VekaElement *waving_text(float time) {
    VekaShaderArg args[] = {{VEKA_SHADER_ARG_KIND_FLOAT, {time}}};
    VekaShader shader = {WAVE, NULL, args, 1};
    return veka_distortion_effect(veka_text("Hello"), &shader, 0.0f, 4.0f);
}
```

```vk
view Main {
    Text("Hello")
        .font(.largeTitle)
        .distortionEffect(source("wave.wgsl"), args: [1.5], maxSampleOffset: 4)
}
```

In `.vk`, `source("wave.wgsl")` reads the file next to yours and watches it: save it and the view changes without restarting the app. `args:` takes numbers, `[x, y]` pairs and `#RRGGBB` colors. `function:` calls another function of the file.

## How far the view can overflow

`max_sample_offset` (`maxSampleOffset:`) says how far around the view the effect can draw. Without it, a wave is cut at the edge of the view.

## Draw from what is behind the view

`backdrop_effect` (`backdropEffect`) draws a surface behind a view, from what is already drawn there: glass, water, a lens. Its function is `fn effect(position: vec2f, …) -> vec4f`, and it may call:

| Function | What it gives |
| --- | --- |
| `behind(position, blur)` | what is drawn behind, blurred by `blur` points |
| `shape_distance(position)` | the distance to the edge of the shape, negative inside |
| `pointer()` | the pointer, and 1 in `z` when it is over the window (with `interactive`) |
| `tint()` | the tint, and its share in `a` |
| `view_size()`, `pixel()` | the size of the view, the side of a pixel |

```wgsl
// lens.wgsl: a magnifier.
fn effect(position: vec2f, zoom: f32) -> vec4f {
    let middle = view_size() * 0.5;
    let inside = clamp(0.5 - shape_distance(position) / pixel(), 0.0, 1.0);
    return behind(middle + (position - middle) / zoom, 0.0) * inside;
}
```

```rust tab
use veka::prelude::*;

fn lens() -> impl View {
    let shader = Shader::new(include_str!("lens.wgsl")).float(1.6);
    Text("")
        .frame(150, 150)
        .backdrop_effect(BackdropShader::new(shader).reach(75.0).shape(Shape::Circle))
}
```

```vk tab
view Lens {
    Text("")
        .frame(150, 150)
        .backdropEffect(source("lens.wgsl"), args: [1.6], reach: 75, shape: .circle)
}
```

`blur` and `reach` say how much the function blurs and how far from the pixel it reads: Veka captures no more than that. `margin` leaves room around the shape for a shadow. In a `backdropEffectGroup`, the shapes of the `backdropEffect` views merge like drops, closer than `smoothness` points, in a single surface. When the system reduces transparency, the shape is filled with its tint.

The `veka/glass` plugin, which ships with Veka, is made this way.

## When a shader does not compile

The app goes on and the view is drawn without the effect. The message, with the faulty line, goes to the terminal, and to the error banner for a `.vk` app.

## Limits

- In a PDF or when printing to PDF, the view is drawn without the effect.
- Effects nest up to eight deep, with groups and blend modes.
