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

## Montrer une image qui change tout le temps

L'aperçu d'une autre fenêtre, une vidéo ou une caméra a déjà ses pixels dans une texture du GPU. `LiveImage` montre cette texture sans copie, dans n'importe quelle fenêtre de l'app.

```rust tab
use veka::prelude::*;
use veka::{HostFormat, LiveImage};

fn preview(live: &LiveImage) -> impl View {
    Image(live.image()).resizable().scaled_to_fit().frame(240, 135)
}

/// `shared` : les poignées de deux textures partagées de 1920 × 1080 pixels.
fn open(shared: &[u64]) -> LiveImage {
    // SAFETY : elles sont ce que demande `LiveImage::from_native`.
    unsafe { LiveImage::from_native(shared, 1920, 1080, HostFormat::Bgra8Unorm) }.unwrap()
}
```

```c tab
/* shared : les poignées de deux textures partagées de 1920 x 1080 pixels. */
VekaLiveImage *live = veka_live_image_new(shared, 2, 1920, 1080, VEKA_TEXTURE_FORMAT_BGRA8_UNORM);

/* Dans une vue : */
VekaElement *preview = veka_modifier(veka_image_live(live), "scaledToFit", NULL, 0);

/* Dans le fil de la capture, une fois la texture 0 remplie par le GPU : */
veka_live_image_show(live, 0);
```

- Après chaque image, appelez `live.show(0)` (ou `show(1)` pour la deuxième texture), depuis n'importe quel fil. Seules les fenêtres qui la montrent se redessinent, et aucune vue n'est ré-évaluée.
- Remplissez deux ou trois textures à tour de rôle. Attendez que le GPU ait fini d'en écrire une avant d'appeler `show`.
- Sur Windows, donnez les poignées NT de textures partagées de Direct3D 11 ou 12, sans keyed mutex. Sur macOS, donnez des `MTLTexture`. Sur un ordinateur à deux GPU, créez-les sur celui que donne `window_gpu`.
- Quand la taille change, faites une autre `LiveImage`.

Pour ajouter une fonction à vos fichiers `.vk`, [activez un plugin](@/docs/guides/plugins.md).
