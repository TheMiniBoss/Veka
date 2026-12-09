---
title: Afficher une image et tracer un repère
summary: Conservez les proportions d'un logo et dessinez une ligne à la largeur de la vue.
order: 80
---
Placez le logo de Veka au-dessus d'un repère. `Image` affiche le fichier et `Canvas` dessine une ligne qui suit la largeur disponible.

```rust tab
use veka::prelude::*;

fn apercu() -> impl View {
    let octets = include_bytes!("logo.png");
    let logo = ImageData::decode(octets).expect("logo.png valide");

    VStack![spacing: 12;
        Image(logo).scaled_to_fit().frame(120, 80),
        Canvas(|ctx, taille| {
            let y = taille.height / 2.0;
            ctx.stroke(Path::line(Point::new(0.0, y), Point::new(taille.width, y)),
                Token::Separator, 1.0);
        })
        .frame_height(16),
    ]
    .padding(24)
}
```

```vk tab
view Apercu {
    @State var logo = loadImage("crates/veka/examples/vk/logo.png")

    VStack(spacing: 12) {
        Image(logo).scaledToFit().frame(120, 80)
        Canvas { ctx, size in
            let y = size.height / 2
            ctx.stroke(Path.line(from: [0, y], to: [size.width, y]), .Separator, lineWidth: 1)
        }
        .frame(height: 16)
    }
    .padding(24)
}
```

```c tab
#include "veka.h"

static void repere(VekaCanvasCtx *ctx, float largeur, float hauteur, void *user) {
    (void)user;
    float y = hauteur / 2;
    VekaPath *ligne = veka_path_new();
    veka_path_move_to(ligne, 0, y);
    veka_path_line_to(ligne, largeur, y);
    veka_canvas_stroke_paint(ctx, ligne,
        veka_token("Separator", VEKA_HIERARCHY_PRIMARY), NULL);
    veka_path_free(ligne);
}

static VekaElement *apercu(const uint8_t *png, size_t longueur) {
    VekaElement *logo = veka_image_decode(png, longueur);
    if (!logo) return veka_text("Image illisible");
    VekaElement *lignes[] = {
        veka_frame(veka_modifier(logo, "scaledToFit", NULL, 0), 120, 80),
        veka_frame(veka_canvas(repere, NULL), -1, 16),
    };
    return veka_padding(veka_vstack(12, lignes, 2), 24);
}
```

En Rust, copiez `logo.png` de `crates/veka/examples/vk/` à côté du fichier `.rs`. Exécutez la version `.vk` depuis la racine du dépôt pour que le chemin du logo soit accessible. En C, appelez `apercu` dans la fonction de vue avec les octets et la taille du fichier chargé par votre application.

## Réglez la place de l'image

Le décodage accepte le PNG et le JPEG. Le réglage `scaledToFit` garde toute l'image dans le cadre. Pour remplir le cadre en conservant les proportions, utilisez `scaledToFill`. Les parties qui dépassent sont recadrées. Lancez `cargo run --example vk -- images` pour comparer les rendus.

## Dessinez dans la taille proposée

Le dessin du canevas reçoit sa largeur et sa hauteur. Avec une ligne à mi-hauteur et un cadre de 16 points, le repère reste au centre quand la largeur change. Pour un dessin dépendant de l'état, lisez la valeur quand vous construisez la vue et passez-la au dessin. Essayez `cargo run --example vk -- canvas` pour modifier la courbe, ses repères et ses étiquettes.

Pour ajouter une fonction à vos fichiers `.vk`, [activez un plugin](@/docs/guides/plugins.md).
