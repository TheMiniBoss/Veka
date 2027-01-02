---
title: Choisir un exemple d'interface
summary: Lancez le compteur, un formulaire, une démonstration de matériaux ou un canevas.
order: 10
---
Commencez par le même formulaire en Rust puis en `.vk`. Saisissez un nom, passez au champ suivant avec Tab et validez avec Entrée. Les exemples ouvrent des fenêtres natives sur Windows et macOS.

```sh
cargo run --example sign_up_form
cargo run --example vk -- sign_up_form
```

Sous Linux, essayez le [compteur sans fenêtre](@/docs/reference/rust-api.md) pour voir l'effet de trois clics.

## Choisissez une interaction à étudier

| Pour… | Exemple |
|---|---|
| Suivre un état et le modifier au clic | `counter`, en Rust et en .vk |
| Comparer les contrôles d'un formulaire | `controls`, en Rust et en .vk |
| Chercher et sélectionner dans une longue liste | `contacts`, en Rust et en .vk |
| Comparer ressorts, transitions et ligne de temps | `anima`, en Rust et en .vk |
| Flouter ou déformer ce qui est derrière une vue | `backdrop`, en Rust et en .vk |
| Observer les modes de fusion | `blend_modes`, en Rust et en .vk |
| Redimensionner une image ou tracer une courbe | `images` et `canvas`, en .vk |
| Manipuler des panneaux et des menus | `panels` et `menus`, en .vk |

Les sources Rust se trouvent dans [`crates/veka/examples/`](https://github.com/TheMiniBoss/Veka/tree/main/crates/veka/examples). Le programme `vk.rs` choisit la vue de départ et la taille de fenêtre pour chaque fichier du dossier [`vk/`](https://github.com/TheMiniBoss/Veka/tree/main/crates/veka/examples/vk). Avec un exemple `.vk` ouvert, enregistrez une modification pour voir la vue se mettre à jour.

Pour appeler Veka depuis un autre programme, [essayez les exemples d'intégration](@/docs/examples/integration-examples.md).
