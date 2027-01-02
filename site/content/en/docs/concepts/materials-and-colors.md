---
title: Choose a color and a material
summary: Lay a blurred panel over a background whose color follows the theme.
order: 30
---
Lay a blurred panel over a blue background. The background uses a **token**, a name that Colora resolves to a color according to the theme and light or dark mode. `backdropBlur` samples and blurs what is already drawn behind the panel.

```rust tab
use veka::prelude::*;

fn panel() -> impl View {
    ZStack![
        Rectangle().fill(Token::Blue),
        Text("Settings").padding(20).backdrop_blur(30.0),
    ]
}
```

```vk tab
view Panel {
    ZStack {
        Rectangle().fill(.Blue)
        Text("Settings").padding(20).backdropBlur(30)
    }
}
```

```c tab
#include "veka.h"

static VekaElement *panel(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *layers[] = {
        veka_fill_paint(veka_rectangle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)),
        veka_backdrop_blur(veka_padding(veka_text("Settings"), 20), 30),
    };
    return veka_zstack(layers, 2);
}
```

Over a plain background nothing seems to happen. To see the blur, add contrasting shapes between the background and the panel. The [materials guide](@/design/materials.md) explains when to prefer a blur or Abstract Waves. The [color guide](@/design/color.md) details role tokens such as `Foreground` and `WindowBackground`.

Now see [who opens the window and who draws the interface](@/docs/concepts/host-mode.md).
