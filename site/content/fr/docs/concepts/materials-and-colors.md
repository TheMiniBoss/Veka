---
title: Choisir une couleur et un matériau
summary: Posez un panneau de verre dépoli sur un fond dont la couleur suit le thème.
order: 30
---
Superposez un panneau dépoli à un fond bleu. Le fond utilise un **jeton**, un nom que Colora résout en couleur selon le thème et le mode clair ou sombre. Le verre dépoli, lui, échantillonne et floute ce qui est déjà dessiné derrière le panneau.

```rust tab
use veka::prelude::*;

fn panneau() -> impl View {
    ZStack![
        Rectangle().fill(Token::Blue),
        Text("Réglages").padding(20).backdrop(BackdropBlur::frosted()),
    ]
}
```

```vk tab
view Panneau {
    ZStack {
        Rectangle().fill(.Blue)
        Text("Réglages").padding(20).frostedGlass(radius: 30)
    }
}
```

```c tab
#include "veka.h"

static VekaElement *panneau(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *couches[] = {
        veka_fill_paint(veka_rectangle(), veka_token("Blue", VEKA_HIERARCHY_PRIMARY)),
        veka_frosted_glass(veka_padding(veka_text("Réglages"), 20)),
    };
    return veka_zstack(couches, 2);
}
```

Avec un fond uni, vous voyez surtout la teinte du dépoli. Pour observer le flou, ajoutez des formes contrastées entre le fond et le panneau. Le [guide des matériaux](@/design/materials.md) explique quand préférer le verre ou Abstract Waves. Le [guide des couleurs](@/design/color.md) détaille les jetons de rôle comme `Foreground` et `WindowBackground`.

Voyez maintenant [qui ouvre la fenêtre et qui dessine l'interface](@/docs/concepts/host-mode.md).
