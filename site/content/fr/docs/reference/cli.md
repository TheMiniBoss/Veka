---
title: Utiliser la commande Veka
summary: Ouvrez un fichier, choisissez la vue de départ ou lancez l'éditeur et le serveur MCP.
order: 40
---
Depuis la racine du dépôt, ouvrez le compteur et fixez la taille et le titre de sa fenêtre.

```sh
veka run crates/veka/examples/vk/compteur.vk --view Compteur --size 480x320 --title "Compteur"
```

Après compilation depuis les sources, Cargo connaît ce programme sous le nom `veka-run`. Vous pouvez par exemple vérifier la version depuis le dépôt avec `cargo run -p veka-run -- --version`.

## Choisissez une commande

| Commande | Effet |
|---|---|
| `veka app.vk` ou `veka run app.vk` | Ouvre un fichier dans une fenêtre et le relit quand vous le modifiez. |
| `veka editor MonApp.veka` | Lance Veka Editor avec le projet indiqué. Le chemin du projet est facultatif. |
| `veka mcp` | Lance le serveur sur l'entrée et la sortie standard. |
| `veka guide MonApp` | Écrit `AGENTS.md` dans un projet Veka ou une app Rust, pour les IA qui écrivent son code. Vos propres lignes y restent. |
| `veka help` ou `veka --help` | Affiche l'aide générale. |
| `veka --version` | Affiche la version de la commande. |

### Régler la fenêtre

`--view Nom` choisit la vue à afficher. Sans cette option, Veka prend `App` si elle existe, ou la dernière vue déclarée dans le fichier. `--size` accepte une largeur et une hauteur positives en points. Sans option, la fenêtre fait 800 × 600 points. `--title` remplace le titre par défaut, qui est le nom de la vue.

Pour vérifier un fichier sans fenêtre ou lire les paramètres d'un composant, [interrogez le serveur MCP](@/docs/reference/mcp.md).
