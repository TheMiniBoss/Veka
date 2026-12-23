---
title: Adapt a theme to dark mode
summary: Give a token two values and preview a panel in dark mode.
order: 50
---
Apply an orange accent to a single panel. The `Brand` theme gives one value of `Tint` for light mode and another for dark mode. The panel is forced to dark mode so that you can see the second value.

```rust tab
use veka::prelude::*;

fn preview() -> impl View {
    let brand = Theme::new("Brand")
        .color(Token::Tint, Color::hex(0xFF6A00), Color::hex(0xFF8A33));

    VStack![spacing: 12;
        Text("Preview"),
        Circle().fill(Token::Tint).frame(32, 32),
    ]
    .padding(24)
    .background(Token::WindowBackground)
    .theme(brand)
    .color_scheme(ColorScheme::Dark)
}
```

```vk tab
theme Brand {
    Tint: #FF6A00 / #FF8A33
}

view Preview {
    VStack(spacing: 12) {
        Text("Preview")
        Circle().fill(.Tint).frame(32, 32)
    }
    .padding(24)
    .background(.WindowBackground)
    .theme(Brand)
    .colorScheme(.dark)
}
```

```c tab
#include "veka.h"

static VekaElement *preview(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaTheme *brand = veka_theme_new("Brand", NULL);
    veka_theme_set_color(brand, "Tint",
        veka_solid(veka_hex(0xFF6A00)), veka_solid(veka_hex(0xFF8A33)));
    VekaElement *rows[] = {
        veka_text("Preview"),
        veka_frame(veka_fill_paint(veka_circle(),
            veka_token("Tint", VEKA_HIERARCHY_PRIMARY)), 32, 32),
    };
    VekaElement *view = veka_padding(veka_vstack(12, rows, 2), 24);
    view = veka_background_paint(view, veka_token("WindowBackground", VEKA_HIERARCHY_PRIMARY));
    view = veka_theme(view, brand);
    veka_theme_free(brand);
    return veka_color_scheme(view, VEKA_COLOR_SCHEME_DARK);
}
```

## Choose where the theme applies

1. Apply the theme to the stack so that the text, the background and the dot get the same setting. Tokens that `Brand` does not redefine keep their inherited value.
2. Replace dark with light to compare. Remove the mode modifier to get back the mode inherited from the interface, which follows the system by default.
3. To apply a choice to the window and its title bar, use `.preferredColorScheme(.dark)` in `.vk`, or pass `Some(ColorScheme::Dark)` to `.preferred_color_scheme()` in Rust. In C, `veka_modifier` gives the same `preferredColorScheme` modifier with the `scheme` parameter.

The [color palette](@/design/color.md) details the tokens. You can then [draw your own title bar](@/docs/guides/custom-windows.md).
