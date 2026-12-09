---
title: Dessiner votre barre de titre
summary: Ouvrez une fenêtre personnalisée avec une barre Veka, ou masquez la barre du système.
order: 60
---
Ouvrez une fenêtre « Réglages » entièrement dessinée par Veka. La barre `TitleBar` fournit une zone de déplacement et les boutons de fenêtre. Essayez de déplacer la fenêtre en tirant sa barre.

```rust tab
use veka::prelude::*;

fn reglages() -> impl View {
    VStack![spacing: 0;
        TitleBar("Réglages"),
        Text("Préférences de l’atelier").padding(24),
        Spacer(),
    ]
}

fn main() {
    let fenetre = Window::new("Réglages")
        .size(Size::new(420.0, 240.0))
        .chrome(Chrome::custom());
    App::new().window_with(fenetre, reglages).run().unwrap();
}
```

```vk tab
view Accueil {
    Button("Ouvrir les réglages") { openWindow(id: "Reglages") }
}

window Reglages(title: "Réglages", width: 420, height: 240, chrome: .custom) {
    VStack(spacing: 0) {
        TitleBar("Réglages")
        Text("Préférences de l’atelier").padding(24)
        Spacer()
    }
}
```

```c tab
#include "veka.h"

static VekaElement *reglages(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *lignes[] = {
        veka_title_bar("Réglages"),
        veka_padding(veka_text("Préférences de l’atelier"), 24),
        veka_spacer(),
    };
    return veka_vstack(0, lignes, 3);
}

int main(void) {
    VekaWindowDesc desc = veka_window_desc_default("Réglages");
    desc.width = 420;
    desc.height = 240;
    desc.chrome = VEKA_CHROME_CUSTOM;
    VekaApp *app = veka_app_new();
    veka_app_add_window_ex(app, &desc, NULL, reglages, NULL);
    return veka_app_run(app) != 0;
}
```

En `.vk`, lancez le fichier avec `veka`, puis ouvrez les réglages depuis le bouton de la vue `Accueil`. `openWindow` réutilise la fenêtre déclarée si elle est déjà ouverte.

## Choisissez ce que le système dessine

- **Barre masquée** (`Chrome::Hidden`, `.hidden`, `VEKA_CHROME_HIDDEN`). Le système masque le titre. macOS garde ses boutons de fenêtre et Windows garde sa bordure. Prévoyez la place nécessaire aux boutons sur macOS.
- **Barre personnalisée** (`Chrome::custom()`, `.custom`, `VEKA_CHROME_CUSTOM`). Veka dessine la barre et les boutons. Pour dessiner votre propre barre, ajoutez des `WindowButton` et désignez une zone de déplacement avec `.window_drag_area()` en Rust, `.windowDragArea()` en `.vk` ou `veka_window_drag_area` en C.

Le **chrome** désigne la décoration de la fenêtre, y compris son titre et ses boutons. Les exemples natifs du dépôt se lancent avec `cargo run --example fenetre_perso` ou `cargo run --example vk -- fenetres` sur Windows et macOS.

Pour déplacer une donnée à l'intérieur d'une fenêtre, [ajoutez un glisser-déposer](@/docs/guides/drag-and-drop.md).
