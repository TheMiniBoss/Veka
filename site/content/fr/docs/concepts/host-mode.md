---
title: Afficher Veka dans votre application
summary: Ouvrez une fenêtre Veka ou dessinez l'interface dans une fenêtre que votre application possède déjà.
order: 40
---
Essayez le mode hôte avec l'exemple Rust du dépôt. Un programme dessine une scène, puis compose un panneau Veka par-dessus. L'exemple tourne sans fenêtre avec un GPU matériel ou logiciel.

```sh
cargo run --example hote
```

La commande affiche le chemin de l'image `hote.ppm`. Elle simule un clic sur le panneau et un sur la scène. La ligne de résultat doit indiquer `panel clicks: 1` et `game clicks: 1`.

## Choisissez qui possède la fenêtre

Pour votre première application sur Windows ou macOS, ouvrez la fenêtre avec `App` en Rust, `veka_app_add_window` et `veka_app_run` en C, ou lancez directement votre fichier `.vk` avec `veka`.

Si votre moteur dessine déjà dans sa propre fenêtre, installez Veka en **mode hôte**. Votre programme conserve la fenêtre et la boucle d'événements. Veka calcule et dessine la zone d'interface que vous lui confiez.

## Reliez Veka à votre boucle

1. Créez un `veka::app::host::Host` en Rust, ou un `VekaHost` avec `veka_host_new` en C. Pour charger une vue `.vk` depuis C, utilisez `veka_host_new_vk`.
2. Donnez à Veka la taille en points et le facteur d'échelle avec `resize` ou `veka_host_resize`. Transmettez les événements avec `event` ou `veka_host_event`. L'indicateur renvoyé vous dit si Veka a pris l'événement. Envoyez les événements qu'il laisse passer à votre application.
3. Donnez le temps de l'image, en secondes, à `render_rgba` ou `veka_host_render_rgba`. Composez le résultat sur votre scène avec un mélange adapté à l'alpha prémultiplié. Si l'interface ne change pas, réutilisez sa dernière image.

Pour travailler directement avec les textures du moteur, consultez le [contrat du mode hôte](https://github.com/TheMiniBoss/Veka/blob/main/Docs/HOST_MODE.md). OpenGL et SFML 3 viennent avec le [plugin `veka/opengl`](https://github.com/TheMiniBoss/Veka/tree/main/plugins/opengl). Les liaisons dédiées à [C#](@/platforms/csharp.md), [Unreal](@/platforms/unreal.md) et [Unity](@/platforms/unity.md) sont prévues.

Passez au [parcours Guides](@/docs/guides/_index.md) pour construire un formulaire.
