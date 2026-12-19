# veka-mcp (`veka mcp`)

Serveur MCP du langage `.vk`. Il permet à Claude (projets Unreal, AzOS, ou n'importe quel projet) de :

| Outil | Rôle |
|---|---|
| `list_components` | liste les composants et modificateurs de Veka (filtres `kind`, `query`) |
| `describe_component` | doc, enfants et paramètres (type, valeurs, obligatoire) d'un composant |
| `check_vk` | erreurs d'un `.vk` (syntaxe, composant ou paramètre inconnu, imports) avec ligne et colonne |
| `complete_vk` | propositions d'autocomplétion à une position (`line`, `col` à partir de 1), même dans un texte à moitié écrit |
| `hover_vk` | explication du mot à une position |
| `edit_vk` | remplace un texte exact dans un `.vk` ; vérifié, annulé si le résultat a plus d'erreurs (`allow_errors` pour forcer), `preview` pour joindre une capture |
| `write_vk` | crée un `.vk` ou remplace son contenu (mêmes garde-fous) |
| `list_declarations` | the declarations of a `.vk` (each view written in a body): name, id in the tree (`"0.2.1"`), line, column, modifiers |
| `design_edit` | edits one declaration the way Veka Editor's Design mode does: `set_argument`, `insert_child`, `remove`, `duplicate`, `move`, `set_modifier`, `remove_modifier`, `add_state`; only the bytes needed change, refused if the code would no longer read (same root folder rule) |
| `create_project_file` | crée un `.vk` dans `Sources/` d'un projet `.veka`, avec une vue de départ |
| `check_project` | vérifie un projet `.veka` : manifeste, fichiers cités, vue annoncée, chaque `.vk` de `Sources/` |
| `list_project_files` | les fichiers d'un projet (`Sources/` et `Ressources/`) |
| `render_vk` | capture PNG d'une vue (taille, échelle, clair/sombre, instant d'animation, `@Param`) |
| `list_guidelines` | the Veka Guidelines pages and their rules (id, must/should, statement, whether Design Check reports it) |
| `get_guideline` | the Markdown of a page (`presentations`) or of a rule (`VG-BUTTON-03`) |
| `list_tokens` | the design tokens (spacing, radius, duration, material, colors) and their default values |

`check_vk` also returns the Veka Design Check warnings (`design`, each with its rule and a `fix` when there is one;
`design: false` leaves them out). The `design_screen` prompt gives an AI the principles, the required rules and the
steps (write, `check_vk`, `render_vk`) before it designs a screen.

Le catalogue vient directement du schéma de Veka : il est toujours à jour. La capture se fait hors fenêtre
et demande un GPU (ou un adaptateur logiciel : lavapipe sous Linux, WARP sous Windows).

## Brancher à Claude Code

Le serveur est la sous-commande `veka mcp` de la commande `veka` (posée par l'installateur). Dans le `.mcp.json`
du projet :

```json
{
  "mcpServers": {
    "veka": { "command": "veka", "args": ["mcp"] }
  }
}
```

(macOS : `"command": "/Applications/VekaEditor.app/Contents/Resources/bin/veka"`.) Ou en une ligne :
`claude mcp add veka -- veka mcp`.

Depuis le dépôt, sans installateur : `cargo build --release -p veka-run` puis
`target/release/veka-run mcp` (c'est la même commande, sous son nom de compilation), ou
`"command": "cargo", "args": ["run", "-q", "--release", "-p", "veka-run", "--manifest-path", "/chemin/vers/Veka/Cargo.toml", "--", "mcp"]`.

Le serveur parle sur l'entrée et la sortie standard (un message JSON-RPC par ligne). Les logiciels qui
utilisent le même cœur (l'éditeur Veka) appellent directement le crate `veka-tooling`.

## Modifier des fichiers : le dossier racine

`edit_vk`, `write_vk`, `design_edit` et `create_project_file` n'écrivent que dans le **dossier racine** du serveur, et
seulement des fichiers `.vk` ou `.veka` (pas de `..`, pas d'échappement par lien symbolique). Par défaut,
c'est le dossier où le serveur est lancé ; pour le choisir :

```sh
claude mcp add veka -- veka mcp --root /chemin/vers/MonProjet
```
