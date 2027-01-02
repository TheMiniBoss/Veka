# veka-mcp (`veka mcp`)

The MCP server of the `.vk` language. It lets Claude (in any project) do the following:

| Tool | Role |
|---|---|
| `list_components` | lists Veka's components and modifiers (filters `kind`, `query`) |
| `describe_component` | doc, children and parameters (type, values, required) of a component |
| `check_vk` | errors of a `.vk` (syntax, unknown component or parameter, imports) with line and column |
| `complete_vk` | completions at a position (`line`, `col` from 1), even in a half-written text |
| `hover_vk` | explanation of the word at a position |
| `edit_vk` | replaces an exact text in a `.vk`; checked, undone if the result has more errors (`allow_errors` to force), `preview` to attach a picture |
| `write_vk` | creates a `.vk` or replaces its content (same safeguards) |
| `list_declarations` | the declarations of a `.vk` (each view written in a body): name, id in the tree (`"0.2.1"`), line, column, modifiers |
| `design_edit` | edits one declaration the way Veka Editor's Design mode does: `set_argument`, `insert_child`, `remove`, `duplicate`, `move`, `set_modifier`, `remove_modifier`, `add_state`; only the bytes needed change, refused if the code would no longer read (same root folder rule) |
| `create_project_file` | creates a `.vk` in `Sources/` of a `.veka` project, with a starting view |
| `check_project` | checks a `.veka` project: manifest, files it names, announced view, each `.vk` of `Sources/` |
| `list_project_files` | the files of a project (`Sources/` and `Ressources/`) |
| `render_vk` | PNG picture of a view (size, scale, light/dark, moment of the animation, `@Param`) |
| `list_guidelines` | the Veka Guidelines pages and their rules (id, must/should, statement, whether Design Check reports it) |
| `get_guideline` | the Markdown of a page (`presentations`) or of a rule (`VG-BUTTON-03`) |
| `list_tokens` | the design tokens (spacing, radius, duration, material, colors) and their default values |

`check_vk` also returns the Veka Design Check warnings (`design`, each with its rule and a `fix` when there is one;
`design: false` leaves them out). The `design_screen` prompt gives an AI the principles, the required rules and the
steps (write, `check_vk`, `render_vk`) before it designs a screen.

The catalog comes straight from Veka's schema: it is always up to date. Pictures are made without a window and
need a GPU (or a software adapter: lavapipe on Linux, WARP on Windows).

## Connect it to Claude Code

The server is the `veka mcp` subcommand of the `veka` command (put in place by the installer). In the project's
`.mcp.json`:

```json
{
  "mcpServers": {
    "veka": { "command": "veka", "args": ["mcp"] }
  }
}
```

(macOS: `"command": "/Applications/VekaEditor.app/Contents/Resources/bin/veka"`.) Or in one line:
`claude mcp add veka -- veka mcp`.

From the repository, without the installer: `cargo build --release -p veka-run` then
`target/release/veka-run mcp` (the same command, under its build name), or
`"command": "cargo", "args": ["run", "-q", "--release", "-p", "veka-run", "--manifest-path", "/path/to/Veka/Cargo.toml", "--", "mcp"]`.

The server talks on standard input and output (one JSON-RPC message per line). Programs that use the same core
(the Veka editor) call the `veka-tooling` crate directly.

## Editing files: the root folder

`edit_vk`, `write_vk`, `design_edit` and `create_project_file` only write in the server's **root folder**, and only
`.vk` or `.veka` files (no `..`, no escape through a symbolic link). By default, it is the folder where the server
is started; to choose it:

```sh
claude mcp add veka -- veka mcp --root /path/to/MyProject
```
