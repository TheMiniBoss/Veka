---
title: Shaders sur une vue
summary: Comme colorEffect, distortionEffect et layerEffect de SwiftUI, une petite fonction WGSL change les pixels d'une vue.
order: 115
---
Un shader est une petite fonction qui tourne sur le GPU, une fois par pixel. Veka dessine la vue à part, puis la fonction la redessine. Elle s'écrit en WGSL, le langage de wgpu, et fonctionne à l'identique sur Windows et Mac.

| Modificateur | La fonction | Ce qu'elle rend |
| --- | --- | --- |
| `color_effect` | `fn effect(position: vec2f, color: vec4f, …) -> vec4f` | la nouvelle couleur du pixel |
| `distortion_effect` | `fn effect(position: vec2f, …) -> vec2f` | l'endroit où lire le pixel |
| `layer_effect` | comme `color_effect` | la nouvelle couleur, en lisant autour avec `layer(position)` |

`position` est en points depuis le coin haut gauche de la vue. Les couleurs sont prémultipliées, en lumière linéaire. `view_size()` donne la taille de la vue et `layer(position)` lit la vue à un autre endroit. Les paramètres après les paramètres fixes sont les vôtres : `f32`, `vec2f` ou `vec4f` (une couleur), huit au plus.

```wgsl
// wave.wgsl : la vue ondule comme un drapeau.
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
            Text("Bonjour")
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
    return veka_distortion_effect(veka_text("Bonjour"), &shader, 0.0f, 4.0f);
}
```

```vk
view Main {
    Text("Bonjour")
        .font(.largeTitle)
        .distortionEffect(source("wave.wgsl"), args: [1.5], maxSampleOffset: 4)
}
```

En `.vk`, `source("wave.wgsl")` lit le fichier à côté du vôtre et le surveille : enregistrez-le et la vue change sans relancer l'app. `args:` prend des nombres, des paires `[x, y]` et des couleurs `#RRGGBB`. `function:` appelle une autre fonction du fichier.

## Jusqu'où la vue peut déborder

`max_sample_offset` (`maxSampleOffset:`) dit jusqu'où, autour de la vue, l'effet peut dessiner. Sans cela, une vague est coupée au bord de la vue.

## Dessiner à partir de ce qui est derrière la vue

`backdrop_effect` (`backdropEffect`) dessine une surface derrière une vue, à partir de ce qui s'y trouve déjà : du verre, de l'eau, une loupe. Sa fonction est `fn effect(position: vec2f, …) -> vec4f`, et elle peut appeler :

| Fonction | Ce qu'elle donne |
| --- | --- |
| `behind(position, blur)` | ce qui est dessiné derrière, flouté de `blur` points |
| `shape_distance(position)` | la distance au bord de la forme, négative à l'intérieur |
| `pointer()` | le pointeur, et 1 dans `z` quand il est sur la fenêtre (avec `interactive`) |
| `tint()` | la teinte, et sa part dans `a` |
| `view_size()`, `pixel()` | la taille de la vue, le côté d'un pixel |

```wgsl
// lens.wgsl : une loupe.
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

`blur` et `reach` disent combien la fonction floute et jusqu'où elle lit autour du pixel : Veka ne capture rien de plus. `margin` laisse de la place autour de la forme pour une ombre. Dans un `backdropEffectGroup`, les formes des vues `backdropEffect` fusionnent comme des gouttes quand elles sont à moins de `smoothness` points, en une seule surface. Quand le système réduit la transparence, la forme est remplie de sa teinte.

Le plugin `veka/glass`, livré avec Veka, est fait ainsi.

## Quand un shader ne compile pas

L'app continue et la vue est dessinée sans l'effet. Le message, avec la ligne fautive, va dans le terminal, et dans le bandeau d'erreurs pour une app `.vk`.

## Limites

- Dans un PDF ou à l'impression en PDF, la vue est dessinée sans l'effet.
- Les effets s'imbriquent jusqu'à huit, avec les groupes et les modes de fusion.
