---
title: Ajuster la mise en page
summary: Posez une pastille sur un bouton, masquez une image, gardez un titre sur une ligne et choisissez qui passe devant.
order: 95
---
Les piles placent les vues les unes après les autres. Ces modifiers, les mêmes que dans SwiftUI, règlent le reste : une vue devant ou derrière une autre, un masque, la taille idéale, la priorité dans une pile, une position et l'ordre de dessin.

Cet exemple montre un bouton avec une pastille, un avatar rond et un titre qui ne se coupe pas.

```rust tab
use veka::prelude::*;
use veka::ui::views::Alignment2D;

fn entete() -> impl View {
    let pastille = Text("3")
        .font(Font::Caption)
        .foreground(Color::White)
        .padding_hv(6, 2)
        .background_shape(Color::hex(0xFF3B30), Shape::Capsule);
    HStack![spacing: 16;
        Button("Boîte", || {}).overlay_aligned(Alignment2D::TOP_TRAILING, pastille),
        Rectangle().fill(Token::Blue).frame(48, 48).mask(Circle()),
        Text("Un titre qui garde sa ligne").fixed_size(),
    ]
    .padding(16)
}
```

```vk tab
view Entete {
    HStack(spacing: 16) {
        Button("Boîte") { }
            .overlay(alignment: .topTrailing) {
                Text("3")
                    .font(.caption)
                    .foregroundStyle(.white)
                    .padding(horizontal: 6, vertical: 2)
                    .background(.red, shape: .capsule)
            }
        Rectangle().fill(.Blue).frame(width: 48, height: 48).mask { Circle() }
        Text("Un titre qui garde sa ligne").fixedSize()
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static void rien(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
}

static VekaElement *entete(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *pastille = veka_background(
        veka_padding(veka_foreground(veka_font(veka_text("3"), VEKA_FONT_CAPTION), veka_hex(0xFFFFFF)), 4),
        veka_hex(0xFF3B30));
    VekaElement *vues[] = {
        veka_overlay(veka_button("Boîte", rien, NULL), pastille, VEKA_ALIGNMENT2D_TOP_TRAILING),
        veka_mask(veka_frame(veka_fill(veka_rectangle(), veka_hex(0x007AFF)), 48, 48), veka_circle(),
                  VEKA_ALIGNMENT2D_CENTER),
        veka_fixed_size(veka_text("Un titre qui garde sa ligne"), true, true),
    };
    return veka_padding(veka_hstack(16, vues, 3), 16);
}
```

## Une vue devant ou derrière une autre

- `.overlay(alignment:) { … }` pose une vue devant, à la taille de la vue d'origine. L'alignement place une pastille dans un coin (`.topTrailing`).
- `.background(alignment:) { … }` pose une vue derrière. `.background(.blue)` reste la façon de peindre une couleur.
- `.mask { Circle() }` ne laisse voir la vue que là où le masque est opaque.

En Rust, ces modifiers s'écrivent `overlay`, `overlay_aligned`, `background_view`, `background_view_aligned`, `mask` et `mask_aligned`. En C, `veka_overlay`, `veka_background_view` et `veka_mask` prennent un `VekaAlignment2d`.

## La taille et la place dans une pile

- `.fixedSize()` donne à la vue sa taille idéale : un texte ne passe plus à la ligne. `.fixedSize(horizontal: true, vertical: false)` ne le fait que sur un axe.
- `.layoutPriority(1)` sert la vue en premier dans une pile. Les autres se partagent ce qui reste et rétrécissent d'abord.
- `.frame(width:height:alignment:)` aligne le contenu dans le cadre sur les deux axes (`.topLeading`, `.bottom`…). En Rust, ajoutez `.frame_alignment(Alignment2D::BOTTOM_TRAILING)` après le `frame`.

## Placer et superposer

- `.position(x:y:)` met le centre de la vue en un point de la place proposée, qu'elle prend toute.
- `.zIndex(1)` dessine la vue au-dessus de ses voisines, et c'est elle qui reçoit le clic, même si elle vient en premier dans un `ZStack`.
