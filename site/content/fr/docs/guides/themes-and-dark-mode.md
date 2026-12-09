---
title: Adapter un thème au mode sombre
summary: Donnez deux valeurs à un jeton et prévisualisez un panneau en mode sombre.
order: 50
---
Appliquez un accent orange à un seul panneau. Le thème `Marque` donne une valeur de `Tint` pour le mode clair et une autre pour le mode sombre. Le panneau est forcé en mode sombre pour que vous puissiez voir la seconde valeur.

```rust tab
use veka::prelude::*;

fn apercu() -> impl View {
    let marque = Theme::new("Marque")
        .color(Token::Tint, Color::hex(0xFF6A00), Color::hex(0xFF8A33));

    VStack![spacing: 12;
        Text("Aperçu"),
        Circle().fill(Token::Tint).frame(32, 32),
    ]
    .padding(24)
    .background(Token::WindowBackground)
    .theme(marque)
    .color_scheme(ColorScheme::Dark)
}
```

```vk tab
theme Marque {
    Tint: #FF6A00 / #FF8A33
}

view Apercu {
    VStack(spacing: 12) {
        Text("Aperçu")
        Circle().fill(.Tint).frame(32, 32)
    }
    .padding(24)
    .background(.WindowBackground)
    .theme(Marque)
    .colorScheme(.dark)
}
```

```c tab
#include "veka.h"

static VekaElement *apercu(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaTheme *marque = veka_theme_new("Marque", NULL);
    veka_theme_set_color(marque, "Tint",
        veka_solid(veka_hex(0xFF6A00)), veka_solid(veka_hex(0xFF8A33)));
    VekaElement *lignes[] = {
        veka_text("Aperçu"),
        veka_frame(veka_fill_paint(veka_circle(),
            veka_token("Tint", VEKA_HIERARCHY_PRIMARY)), 32, 32),
    };
    VekaElement *vue = veka_padding(veka_vstack(12, lignes, 2), 24);
    vue = veka_background_paint(vue, veka_token("WindowBackground", VEKA_HIERARCHY_PRIMARY));
    vue = veka_theme(vue, marque);
    veka_theme_free(marque);
    return veka_color_scheme(vue, VEKA_COLOR_SCHEME_DARK);
}
```

## Choisissez où le thème s'applique

1. Appliquez le thème à la pile pour que le texte, le fond et la pastille reçoivent le même réglage. Les jetons que `Marque` ne redéfinit pas gardent leur valeur héritée.
2. Remplacez sombre par clair pour comparer. Retirez le modificateur de mode pour retrouver le mode hérité de l'interface, qui suit le système par défaut.
3. Pour appliquer un choix à la fenêtre et à sa barre de titre, utilisez `.preferredColorScheme(.dark)` en `.vk`, ou passez `Some(ColorScheme::Dark)` à `.preferred_color_scheme()` en Rust. En C, `veka_modifier` expose le même modificateur `preferredColorScheme` avec le paramètre `scheme`.

La [palette de couleurs](@/design/color.md) détaille les jetons. Vous pouvez ensuite [dessiner votre barre de titre](@/docs/guides/custom-windows.md).
