---
title: Images distantes
summary: AsyncImage télécharge une image par le système, montre une roue en attendant, la garde en mémoire et la partage entre les vues de la même adresse.
order: 113
---
`AsyncImage`, comme dans SwiftUI : une image téléchargée depuis une adresse web, avec une roue tant qu'elle n'est pas là. Le téléchargement passe par le système (`NSURLSession` sur macOS, WinHTTP sous Windows) : les proxys, les certificats et le VPN de l'utilisateur s'appliquent comme dans ses autres apps.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Avatars", || {
            VStack![
                // L'image à sa taille, une roue en attendant.
                AsyncImage("https://example.com/logo@2x.png").scale(2.0),
                // Ajustée dans 120 points, un carré gris en attendant, en fondu à l'arrivée.
                AsyncImage("https://example.com/photo.jpg")
                    .content(|image| image.resizable().scaled_to_fit())
                    .placeholder(RoundedRectangle(8.0).fill(Color::rgb(0.85, 0.85, 0.85)))
                    .animation(Animation::default())
                    .into_element()
                    .frame(120, 120),
                // Chaque phase à la main.
                AsyncImage("https://example.com/avatar.png").phases(|phase| match phase {
                    AsyncImagePhase::Empty => ProgressView(),
                    AsyncImagePhase::Success(image) => image.clone().resizable().frame(48, 48),
                    AsyncImagePhase::Failure(error) => Text(format!("Indisponible : {error}")),
                }),
            ]
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaElement *avatar(VekaAsyncImagePhase phase, VekaElement *image, const char *error, void *user) {
    (void)error;
    (void)user;
    switch (phase) {
    case VEKA_ASYNC_IMAGE_PHASE_SUCCESS:
        return veka_frame(veka_modifier(image, "resizable", NULL, 0), 48, 48);
    case VEKA_ASYNC_IMAGE_PHASE_FAILURE:
        return veka_text("Indisponible");
    default:
        return veka_progress_view(NULL, -1, 1);
    }
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *items[] = {
        veka_async_image("https://example.com/logo@2x.png", 2),
        veka_async_image_phases("https://example.com/avatar.png", 1, true, veka_animation_ease_in_out(0.3f),
                                avatar, NULL),
    };
    return veka_vstack(12, items, 2);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Avatars", 400, 300, NULL, body, NULL);
    return veka_app_run(app);
}
```

## Les trois formes

- `AsyncImage(url)` montre une roue, puis l'image à sa taille. `.scale(2.0)` dit qu'un point fait deux pixels : une image faite pour un écran Retina garde la taille de sa version 1x.
- `.content(|image| …)` fait une vue de l'image chargée (`image.resizable().scaled_to_fit()`), et `.placeholder(…)` remplace la roue. Le remplaçant reste affiché si l'image n'a pas pu être chargée.
- `.phases(|phase| …)` dessine chaque phase : `AsyncImagePhase::Empty` tant qu'elle charge, `Success(image)` quand elle est là, `Failure(error)` avec la raison (« HTTP 404 », pas de réseau, un fichier qui n'est pas une image).

`.animation(Animation::default())` anime l'arrivée : l'image apparaît en fondu. Avec `.phases`, donnez à l'image sa propre `.transition(…)`.

## Mémoire et partage

Les images chargées restent en mémoire, 64 Mo au plus au départ (`set_image_cache_limit` change cette taille). Au-delà, celles affichées il y a le plus longtemps sont oubliées. Deux vues de la même adresse font un seul téléchargement, et une vue qui revient montre l'image tout de suite.

`reload_image(url)` oublie une image (ou un échec) : les vues qui la montrent la téléchargent à nouveau. `clear_image_cache()` les oublie toutes. `prefetch_image(url)` lance un téléchargement avant que la vue n'apparaisse.

Les PNG et les JPEG sont lus. Les adresses `https://`, `http://` et `file://` marchent.

## Dans un moteur de jeu

Un hôte (Unreal, Unity) peut télécharger lui-même, avec son propre réseau : `veka_set_image_fetcher(fetch, user)` reçoit chaque demande, et `veka_image_request_finish(request, data, len)` ou `veka_image_request_fail(request, error)` y répond, depuis n'importe quel thread. En Rust, c'est `set_image_fetcher`, et `ImageRequest::finish`.

En `.vk` :

```vk
VStack {
    AsyncImage(url: "https://example.com/logo@2x.png", scale: 2)
    AsyncImage(url: "https://example.com/photo.jpg", animated: true) { phase in
        if phase.isSuccess {
            Image(phase.image, scale: phase.scale).resizable().scaledToFit()
        } else if phase.isFailure {
            Text("Indisponible : \(phase.error)")
        } else {
            ProgressView()
        }
    }
    .frame(width: 120, height: 120)
}
```
