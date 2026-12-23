---
title: Query the MCP server
summary: Connect an MCP client, look up the .vk schema and check or capture a view.
order: 50
---
To know the parameters of a component, call `describe_component` with its exact name. This test sends the same request from a terminal with a POSIX shell. The answer describes `TextField`, its children and the parameters your version knows.

```sh
veka mcp <<'EOF_MCP'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"terminal","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"describe_component","arguments":{"name":"TextField"}}}
EOF_MCP
```

## Connect your client

Configure the client to run `veka` with the `mcp` argument in **stdio** mode. The server reads one JSON-RPC message per line on standard input. For example, in the `.mcp.json` file of a Claude Code project:

```json
{
  "mcpServers": {
    "veka": {
      "command": "veka",
      "args": ["mcp", "--root", "/path/to/MyProject"]
    }
  }
}
```

For a terminal that does not find the command, give the client the full path of the executable. On macOS, it is in `Contents/Resources/bin` of `VekaEditor.app`. From the built repository, give the path of `target/debug/veka-run` (with the `.exe` suffix on Windows).

## Choose the tool by the result you expect

| To… | Call… |
|---|---|
| Find a view or a modifier | `list_components` with `kind` or `query`, then `describe_component` with `name` |
| Check a file or a project | `check_vk` with `path` or `source`, or `check_project` with the project path |
| Complete or explain a symbol | `complete_vk` or `hover_vk`, with `line` and `col` starting at 1 |
| See the files of a project | `list_project_files` with the project path |
| Prepare an edit | `edit_vk` to replace an exact text, `write_vk` to write a file, `create_project_file` to add a source |
| Design by the Veka Guidelines | the `design_screen` prompt, then `list_guidelines`, `get_guideline` with a page or a rule (`VG-BUTTON-03`) and `list_tokens` |
| Check the rendering | `render_vk` with the source or path, an optional view, its size and light or dark mode |

`check_vk` also returns the design warnings (`design`), each with its rule and a fix when there is one; `design: false` leaves them out. An AI without MCP finds the same Guidelines in [`llms.txt`](https://theminiboss.github.io/Veka/llms.txt).

The PNG rendering is computed without a window and needs a GPU or a software adapter. For a source given directly, pass `base_dir` if it holds relative imports.

Changes are limited to the `.vk` and `.veka` files under the `--root` folder. If you leave the option out, that folder is the one the server starts in. Relative paths of edit requests start from this folder. By default, `edit_vk` and `write_vk` refuse a change that raises the number of errors.

To try the catalog on an existing file, [pick an example of the repository](@/docs/examples/_index.md).
