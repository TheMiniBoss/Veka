---
title: Votre première fenêtre
summary: Un compteur, en Rust, en .vk et en C.
order: 20
---
Voici le même compteur dans les trois langages. Choisissez celui qui vous convient avec les onglets.

```rust tab
use veka::prelude::*;

fn compteur() -> impl View {
    let mut clics = State::new(0);

    VStack![spacing: 16;
        Text("Bonjour Veka").font(Font::Title),
        Button(format!("Clics : {clics}"), move || clics += 1),
    ]
    .padding(24)
}

fn main() {
    App::new().window("Compteur", compteur).run().unwrap();
}
```

```vk tab
view Compteur {
    @State var clics = 0

    VStack(spacing: 16) {
        Text("Bonjour Veka").font(.title)
        Button("Clics : \(clics)") {
            clics += 1
        }
    }
    .padding(24)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static void compter(VekaContext *cx, void *user) {
    VekaState *clics = *(VekaState **)user;
    veka_state_set_int(cx, clics, veka_state_get_int(cx, clics) + 1);
}

static void setup(VekaContext *cx, void *user) {
    *(VekaState **)user = veka_state_new_int(cx, 0);
}

static VekaElement *compteur(VekaContext *cx, void *user) {
    char texte[64];
    VekaState *clics = *(VekaState **)user;
    snprintf(texte, sizeof texte, "Clics : %lld", (long long)veka_state_get_int(cx, clics));
    VekaElement *lignes[] = {
        veka_font(veka_text("Bonjour Veka"), VEKA_FONT_TITLE),
        veka_button(texte, compter, user),
    };
    return veka_padding(veka_vstack(16, lignes, 2), 24);
}

int main(void) {
    VekaState *clics = NULL;
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Compteur", 480, 320, setup, compteur, &clics);
    return veka_app_run(app) != 0;
}
```

Depuis la racine du dépôt, lancez la commande correspondant à votre exemple. Pour la commande `.vk`, enregistrez d'abord le code dans `compteur.vk`.

```sh
cargo run --example compteur
cargo run -p veka-run -- compteur.vk --view Compteur --size 480x320
```

Pour essayer la version C du dépôt, construisez la cible `compteur` avec CMake depuis la racine du dépôt.

```sh
cmake -S examples/c -B build/c
cmake --build build/c --config Debug --target compteur
```

Ouvrez `build/c/compteur` sur macOS ou `build/c/Debug/compteur.exe` sous Windows avec le générateur Visual Studio.

## Ce qui se passe

1. `VStack` empile ses enfants verticalement (`HStack` : horizontalement), `spacing` règle l'écart.
2. `State` garde la valeur ; le bouton la change, et la vue est recalculée.
3. `.padding(24)` ajoute une marge intérieure.

> [!TIP]
> Avec le `.vk`, enregistrez le fichier pendant que la fenêtre est ouverte : elle se recharge sans perdre l'état.

Pour vérifier le modèle d'état sans ouvrir de fenêtre : `cargo run --example compteur_sans_fenetre`.

Pour comprendre comment ces vues s'assemblent, poursuivez avec [le parcours Concepts](@/docs/concepts/_index.md).
