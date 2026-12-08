---
title: Rust
summary: L'API principale : `use veka::prelude::*`.
order: 30
group: hosts
status: available
---
Rust est le langage natif de Veka. Une vue est une fonction qui renvoie `impl View`, et l'état est tenu par `State`.

```rust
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
