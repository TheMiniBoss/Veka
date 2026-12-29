---
title: Use the Veka command
summary: Open a file, choose the starting view, or run the editor and the MCP server.
order: 40
---
From the root of the repository, open the counter and set the size and title of its window.

```sh
veka run crates/veka/examples/vk/compteur.vk --view Compteur --size 480x320 --title "Counter"
```

After building from source, Cargo knows this program as `veka-run`. You can, for example, check the version from the repository with `cargo run -p veka-run -- --version`.

## Choose a command

| Command | Effect |
|---|---|
| `veka app.vk` or `veka run app.vk` | Opens a file in a window and reads it again when you change it. |
| `veka editor MyApp.veka` | Runs Veka Editor with the given project. The project path is optional. |
| `veka mcp` | Runs the server on standard input and output. |
| `veka guide MyApp` | Writes `AGENTS.md` in a Veka project or a Rust app, for the AIs that write its code. Your own lines in it stay. |
| `veka help` or `veka --help` | Shows the general help. |
| `veka --version` | Shows the version of the command. |

### Set up the window

`--view Name` picks the view to show. Without it, Veka takes `App` if it exists, or the last view declared in the file. `--size` accepts a positive width and height in points. Without it, the window is 800 × 600 points. `--title` replaces the default title, which is the name of the view.

To check a file without a window or read the parameters of a component, [query the MCP server](@/docs/reference/mcp.md).
