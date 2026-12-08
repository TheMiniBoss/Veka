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

```sh tab
cargo run --example compteur
cargo run -p veka-run -- compteur.vk --view Compteur --size 480x320
```

## Ce qui se passe

1. `VStack` empile ses enfants verticalement (`HStack` : horizontalement), `spacing` règle l'écart.
2. `State` garde la valeur ; le bouton la change, et la vue est recalculée.
3. `.padding(24)` ajoute une marge intérieure.

> [!TIP]
> Avec le `.vk`, enregistrez le fichier pendant que la fenêtre est ouverte : elle se recharge sans perdre l'état.

Pour vérifier le modèle d'état sans ouvrir de fenêtre : `cargo run --example compteur_sans_fenetre`.
