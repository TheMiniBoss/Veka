---
title: Résoudre une erreur de lancement ou de vue
summary: Isolez un problème de syntaxe, de chemin, de plateforme ou de rendu.
order: 30
---
Réduisez d'abord le fichier à une vue minimale. Enregistrez celle-ci dans `bonjour.vk` puis lancez `veka bonjour.vk --view App` sur Windows ou macOS.

```vk
view App {
    Text("Bonjour Veka")
}
```

Si le test s'affiche, réintroduisez le contenu par étapes pour repérer la première modification qui échoue.

## Le message indique une ligne et une colonne

Une faute dans `VStack(spcing: 8)`, par exemple, porte sur le nom du paramètre `spacing`. Corrigez la première erreur et vérifiez de nouveau le fichier. L'[outil `check_vk`](@/docs/reference/mcp.md) donne les positions et `describe_component` affiche les paramètres reconnus. En C, lisez `veka_last_error()` après un résultat d'échec.

## La vue, un import ou une image manque

- Pour la vue de départ, comparez la casse du nom dans le fichier et dans `--view`. Sans cette option, la [commande Veka](@/docs/reference/cli.md) choisit `App`, puis la dernière vue du fichier en l'absence de `App`.
- Pour un `import` local, vérifiez le chemin depuis le dossier du fichier qui contient l'import. Un `import` commençant par `@` dépend des modules complémentaires (add-ons) du projet.
- Pour une image, vérifiez que l'hôte peut lire le PNG ou JPEG. Les exemples qui donnent un chemin depuis la racine du dépôt, comme `images.vk`, se lancent depuis cette racine.

## Le message parle de plateforme ou de GPU

Le message « pas encore de plateforme Veka pour ce système » vient du lancement d'une fenêtre native hors de Windows et macOS. Pour vérifier le cœur sur Linux, lancez cette commande depuis le dépôt.

```sh
cargo run --example compteur_sans_fenetre
```

Une capture `render_vk` utilise le GPU même sans fenêtre. Si Veka indique qu'il ne trouve aucun adaptateur, vérifiez que l'environnement expose un pilote compatible ou un adaptateur logiciel. Vous pouvez encore vérifier le fichier avec `check_vk`.

Si l'erreur subsiste, joignez le fichier minimal, le message exact, la version de Veka et votre système à un [signalement dans le dépôt](https://github.com/TheMiniBoss/Veka/issues). Pour repartir d'un exemple complet, reprenez [Votre première fenêtre](@/docs/start/first-window.md).
