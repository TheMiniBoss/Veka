---
title: Assembler des vues avec des piles
summary: Placez les éléments d'une carte les uns sous les autres, côte à côte ou en couches.
order: 10
---
Créez une carte avec une pastille sur un fond arrondi et un titre à côté. En Rust, utilisez cette fonction comme vue de votre fenêtre. En `.vk`, enregistrez `Carte` dans un fichier et ouvrez-le avec `veka`. En C, passez `carte` comme fonction de construction de la fenêtre.

```rust tab
use veka::prelude::*;

fn carte() -> impl View {
    VStack![alignment: Alignment::Leading, spacing: 8;
        HStack![spacing: 8;
            ZStack![
                RoundedRectangle(8).fill(Token::Blue).frame(32, 32),
                Circle().fill(Color::White).frame(12, 12),
            ],
            Text("Atelier").font(Font::Headline),
        ],
        Text("Deux places disponibles"),
    ]
    .padding(16)
}
```

```vk tab
view Carte {
    VStack(alignment: .leading, spacing: 8) {
        HStack(spacing: 8) {
            ZStack {
                RoundedRectangle(8).fill(.Blue).frame(32, 32)
                Circle().fill(.white).frame(12, 12)
            }
            Text("Atelier").font(.headline)
        }
        Text("Deux places disponibles")
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static VekaElement *carte(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *pastille[] = {
        veka_frame(veka_fill_paint(veka_rounded_rect(8),
            veka_token("Blue", VEKA_HIERARCHY_PRIMARY)), 32, 32),
        veka_frame(veka_fill(veka_circle(), veka_hex(0xFFFFFF)), 12, 12),
    };
    VekaElement *titre[] = {
        veka_zstack(pastille, 2),
        veka_font(veka_text("Atelier"), VEKA_FONT_HEADLINE),
    };
    VekaElement *lignes[] = {
        veka_hstack(8, titre, 2),
        veka_text("Deux places disponibles"),
    };
    return veka_padding(veka_vstack_aligned(8, VEKA_ALIGNMENT_LEADING, lignes, 2), 16);
}
```

## Placez chaque élément sur le bon axe

- `VStack` place le titre au-dessus du texte. L'alignement `leading` les aligne au bord de début, à gauche ici.
- `HStack` place la pastille et le titre côte à côte. `spacing` fixe l'écart entre les enfants de la pile.
- `ZStack` superpose les enfants dans l'ordre où vous les écrivez. Le cercle vient après le rectangle et se dessine devant lui.

Une vue décrit ce qui doit s'afficher. Un **modificateur** s'applique à une vue ou à une pile entière. Ici, `frame` fixe la taille des formes, `font` change le titre et `padding` ajoute de l'espace autour de la pile extérieure. En C, la vue à modifier est le premier argument de la fonction.

Pour faire varier ce que la carte affiche, [reliez une vue à un état](@/docs/concepts/state.md).
