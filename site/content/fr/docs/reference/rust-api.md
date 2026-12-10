---
title: Trouver une API Rust
summary: Repérez les points d'entrée pour les vues, le rendu, l'état et les fenêtres.
order: 20
---
Depuis le dépôt, commencez par le compteur sans fenêtre. Il construit une `Surface`, lui transmet trois clics et affiche les textes calculés, dont `Clics : 3`.

```sh
cargo run --example compteur_sans_fenetre
```

Ce mode sert à tester l'interface et ses événements. Pour une fenêtre native, utilisez `App` comme dans [Votre première fenêtre](@/docs/start/first-window.md).

## Choisissez le point d'entrée

| Pour… | Cherchez… |
|---|---|
| Construire des vues | `veka::prelude::*` pour `View`, `Element`, `VStack!`, les contrôles et les modificateurs |
| Conserver une valeur ou la relier à un contrôle | `State<T>` et `Bind<T>` dans le prélude |
| Décrire une taille ou un rectangle | `Size`, `Point` et `Rect` dans `veka::foundation` |
| Choisir des couleurs et des thèmes | `Token`, `Theme`, `Paint` et `ColorScheme` dans le prélude |
| Animer une modification | `with_animation`, `Animation`, `Transition` et `TimelineState` dans le prélude |
| Dessiner ou afficher des images | `Canvas` dans le prélude, types de tracés et d'images dans `veka::graphics` |
| Charger une vue .vk | `veka::lang::Program` ou `App::window_vk` pour ouvrir un fichier dans une fenêtre |
| Ouvrir une fenêtre ou s'intégrer à un moteur | `App`, `Window` et `veka::app::host::Host` |
| Exercer l'interface sans fenêtre | `Surface` et `veka::ui::InputEvent` |

La façade `veka` active la fonctionnalité Cargo `app` par défaut. Si votre projet utilise seulement le cœur, déclarez la dépendance avec `default-features = false`. Cette option retire les API de fenêtre de la façade.

Pour consulter les signatures et les types du dépôt, générez la documentation Rust avec `cargo doc -p veka --open`. Les composants et leurs modificateurs sont définis dans `veka-ui`.

## Ajustez les contrôles Abstract Waves

`ControlTuning` applique un `ControlLook` à une vue et à ses descendants. `.all()` donne un réglage commun et `.set()` donne un réglage complet à une famille de contrôles. Dans cet exemple, le champ garde la clarté et le rebond communs, avec un relief plus discret.

```rust
use veka::prelude::*;
use veka::ui::{ControlKind, ControlLook, ControlTuning};

fn recherche() -> Element {
    let query = State::new(String::new());
    let base = ControlLook::default().clarity(-0.2).bounce(0.7);
    let tuning = ControlTuning::new()
        .all(base)
        .set(ControlKind::TextField, base.relief(0.5));

    TextField("Rechercher", query)
        .frame_width(280)
        .control_tuning(tuning)
}

fn main() {
    App::new().window("Recherche", recherche).run().unwrap();
}
```

Utilisez `App::control_tuning()` si le même réglage s'applique à toutes les fenêtres. L'[Abstract Waves Studio](@/design/abstract-waves-controls.md#essayer-les-composants) permet de comparer ces paramètres sur des contrôles isolés puis dans un écran complet.

Si votre programme utilise le SDK natif, [passez à l'interface C](@/docs/reference/c-api.md).
