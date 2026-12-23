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

## When a shader does not compile

The app goes on and the view is drawn without the effect. The message, with the faulty line, goes to the terminal, and to the error banner for a `.vk` app.

## Limits

- In a PDF or when printing to PDF, the view is drawn without the effect.
- Effects nest up to eight deep, with groups and blend modes.
