# veka-mcp

Serveur MCP du langage `.vk`. Il permet à Claude (projets Unreal, AzOS, ou n'importe quel projet) de :

| Outil | Rôle |
|---|---|
| `list_components` | liste les composants et modificateurs de Veka (filtres `kind`, `query`) |
| `describe_component` | doc, enfants et paramètres (type, valeurs, obligatoire) d'un composant |
| `check_vk` | erreurs d'un `.vk` (syntaxe, composant ou paramètre inconnu, imports) avec ligne et colonne |
| `complete_vk` | propositions d'autocomplétion à une position (`line`, `col` à partir de 1), même dans un texte à moitié écrit |
| `hover_vk` | explication du mot à une position |
| `check_project` | vérifie un projet `.veka` : manifeste, fichiers cités, vue annoncée, chaque `.vk` de `Sources/` |
| `list_project_files` | les fichiers d'un projet (`Sources/` et `Ressources/`) |
| `render_vk` | capture PNG d'une vue (taille, échelle, clair/sombre, instant d'animation, `@Param`) |

Le catalogue vient directement du schéma de Veka : il est toujours à jour. La capture se fait hors fenêtre
et demande un GPU (ou un adaptateur logiciel : lavapipe sous Linux, WARP sous Windows).

## Brancher à Claude Code

Compiler une fois : `cargo build --release -p veka-mcp`, puis dans le `.mcp.json` du projet :

```json
{
  "mcpServers": {
    "veka": { "command": "C:/chemin/vers/Veka/target/release/veka-mcp.exe" }
  }
}
```

(macOS : `/chemin/vers/Veka/target/release/veka-mcp`.) Ou, sans compiler à l'avance :
`"command": "cargo", "args": ["run", "-q", "--release", "-p", "veka-mcp", "--manifest-path", "/chemin/vers/Veka/Cargo.toml"]`.

Ou en une ligne : `claude mcp add veka -- /chemin/vers/Veka/target/release/veka-mcp`.

Le serveur parle sur l'entrée et la sortie standard (un message JSON-RPC par ligne). Les logiciels qui
utilisent le même cœur (l'éditeur Veka) appellent directement le crate `veka-tooling`.
