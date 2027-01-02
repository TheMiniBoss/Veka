---
title: Essayer le SDK C, le mode hôte et les plugins
summary: Choisissez un exemple selon que votre programme ouvre une fenêtre, dessine sa scène ou étend Veka.
order: 20
---
Construisez le compteur de `examples/c/`. CMake lance Cargo pour produire la bibliothèque Veka, puis lie le programme C à cette bibliothèque.

```sh
cmake -S examples/c -B build/c
cmake --build build/c --config Debug --target compteur
```

Sur macOS, ouvrez `build/c/compteur`. Sous Windows avec Visual Studio, ouvrez `build/c/Debug/compteur.exe`.

## Explorez les dossiers

| Dossier | Ce que vous pouvez essayer |
|---|---|
| [`examples/c/`](https://github.com/TheMiniBoss/Veka/tree/main/examples/c) | `formulaire.c` relie des champs à l'état. `boutique.c` charge `boutique.vk`. `dock_editor.c` charge le plugin de panneaux `veka/dock`. |
| [`plugins/opengl/example/`](https://github.com/TheMiniBoss/Veka/tree/main/plugins/opengl/example) | Une fenêtre SFML dessine sa scène et compose un panneau Veka. Le projet CMake récupère SFML 3 et requiert CMake 3.24 ou plus. |
| [`examples/plugin-c/`](https://github.com/TheMiniBoss/Veka/tree/main/examples/plugin-c) | Un plugin C exporte `hello_c.greet` et une vue. CMake génère le dossier prêt à copier dans un projet. |
| [`examples/plugin-rust/`](https://github.com/TheMiniBoss/Veka/tree/main/examples/plugin-rust) | Un plugin Rust exporte entre autres `hello.greet`. Construisez-le avec `cargo build -p veka-plugin-hello`, puis réunissez le manifeste et la bibliothèque dans le paquet. |

Pour essayer le mode hôte sans installer SFML, lancez `cargo run --example hote`. Il compose une scène et un panneau dans `hote.ppm` et demande un GPU, matériel ou logiciel. Pour activer l'un des plugins, suivez le [guide des plugins](@/docs/guides/plugins.md).

Si une commande ou une bibliothèque manque, [vérifiez l'installation](@/docs/troubleshooting/_index.md).
