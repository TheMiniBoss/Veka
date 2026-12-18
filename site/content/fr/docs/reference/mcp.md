---
title: Interroger le serveur MCP
summary: Branchez un client MCP, consultez le schéma .vk et validez ou capturez une vue.
order: 50
---
Pour connaître les paramètres d'un composant, appelez `describe_component` avec son nom exact. Ce test envoie la même demande depuis un terminal avec un shell POSIX. La réponse décrit `TextField`, ses enfants et les paramètres connus de votre version.

```sh
veka mcp <<'EOF_MCP'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"terminal","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"describe_component","arguments":{"name":"TextField"}}}
EOF_MCP
```

## Branchez votre client

Configurez le client pour lancer `veka` avec l'argument `mcp` en mode **stdio**. Le serveur lit un message JSON-RPC par ligne sur l'entrée standard. Par exemple, dans le fichier `.mcp.json` d'un projet Claude Code :

```json
{
  "mcpServers": {
    "veka": {
      "command": "veka",
      "args": ["mcp", "--root", "/chemin/vers/MonProjet"]
    }
  }
}
```

Pour un terminal qui ne trouve pas la commande, donnez au client le chemin complet de l'exécutable. Sur macOS, il est dans `Contents/Resources/bin` de `VekaEditor.app`. Depuis le dépôt compilé, donnez le chemin de `target/debug/veka-run` (suffixe `.exe` sous Windows).

## Choisissez l'outil selon le résultat attendu

| Pour… | Appelez… |
|---|---|
| Trouver une vue ou un modificateur | `list_components` avec `kind` ou `query`, puis `describe_component` avec `name` |
| Vérifier un fichier ou un projet | `check_vk` avec `path` ou `source`, ou `check_project` avec le chemin du projet |
| Compléter ou expliquer un symbole | `complete_vk` ou `hover_vk`, avec `line` et `col` à partir de 1 |
| Voir les fichiers d'un projet | `list_project_files` avec le chemin du projet |
| Préparer une retouche | `edit_vk` pour remplacer un texte exact, `write_vk` pour écrire un fichier, `create_project_file` pour ajouter une source |
| Concevoir selon les Veka Guidelines | le prompt `design_screen`, puis `list_guidelines`, `get_guideline` avec une page ou une règle (`VG-BUTTON-03`) et `list_tokens` |
| Vérifier le rendu | `render_vk` avec la source ou le chemin, une vue facultative, sa taille et le mode clair ou sombre |

`check_vk` renvoie aussi les avertissements de design (`design`), chacun avec sa règle et une correction quand elle existe ; `design: false` les retire. Une IA sans MCP trouve les mêmes Guidelines dans [`llms.txt`](https://theminiboss.github.io/Veka/llms.txt).

Le rendu PNG est calculé sans fenêtre et demande un GPU ou un adaptateur logiciel. Pour une source fournie directement, passez `base_dir` si elle contient des imports relatifs.

Les modifications sont limitées aux fichiers `.vk` et `.veka` sous le dossier `--root`. Si vous omettez l'option, ce dossier est celui où le serveur démarre. Les chemins relatifs des demandes de modification partent de ce dossier. `edit_vk` et `write_vk` refusent par défaut un changement qui augmente le nombre d'erreurs.

Pour essayer le catalogue sur un fichier existant, [choisissez un exemple du dépôt](@/docs/examples/_index.md).
