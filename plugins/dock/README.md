# `veka/dock`

Panels laid out in zones, splits and tabs, that the person rearranges by dragging their tabs, like the docking
of an editor. The plugin ships with Veka (`plugins/` next to the editor, `Contents/Resources/plugins` on macOS).

## In `.vk`

```
view Editor {
    @State var layout = ""
    dock.Space(layout: $layout) {
        dock.Panel(id: "scene", title: "Scene") { SceneTree() }
        dock.Panel(id: "inspector", title: "Inspector") { Inspector() }
        dock.Panel(id: "viewport", title: "Viewport", closable: false) { Viewport() }
        dock.Panel(id: "console", title: "Console") { Console() }
    }
}
```

- Each child of `dock.Space` is a `dock.Panel(id:, title:, closable:)`. The `id` (no spaces) names the panel in
  the layout; `closable: false` hides its ×.
- Zones and floating groups have the surface of Veka's `Panel` (Veka 0.119 and later).
- A click on a tab shows its panel. Dragging a tab onto a zone shows where it goes: near a side, the zone is cut
  in two (left, right, top, bottom); on its middle, the panel joins its tabs; anywhere else, the panel floats
  there, inside the space, over the zones. Escape cancels the drag. The handles between zones are dragged like
  those of an `HSplitView`.
- Dropped on a tab bar, a tab goes between the tabs where the pointer is (a blue mark shows the place): along
  its own bar it changes its place, from another zone it joins this one there. The order is kept in the layout.
- A panel floating inside the space has a bar: dragged, it moves the panel, and dropped on a side or the middle
  of a zone it docks it there (the zone shows where); a double click docks it back in the first zone; its window button puts it
  in its own window; × closes it. Its corner resizes it. This works in a host's window too (an SFML or
  game editor), where there are no other windows.
- Floating panels form groups, like ImGui's floating dock nodes: a tab or a floating group dropped on a floating
  group joins its tabs (on its bar: where the pointer is; on its body: last). The group moves, resizes and docks
  as one by its bar (the free part when it has several tabs); each tab is shown by a click and dragged out on its
  own (to float alone, join a zone or another group); a double click on the bar docks the whole group back.
- A double click on a tab puts its panel in its own window, next to the app's; a double click on that window's
  bar docks it back in the first zone. Closing that window closes the panel (a panel with `closable: false` goes
  back to the first zone instead). Where the person moves it is kept in the layout.
- Only the panel shown in each zone is built.
- `focused: $focus` (a text state, optional): the space writes there the id of the panel the person last
  clicked in (its content or its tab), so that the app routes its shortcuts to it.
- `allowNativeWindows: false` (a host with one window, like an SFML editor): no panel goes in its own window. A
  double click on a tab makes it float inside the space, floating groups have no window button, and the `float`
  lines of a saved layout are shown as panels floating inside the space (and saved so at the next change).

## Functions

- `dock.hidden(layout)`: the ids of the closed panels, for a menu or buttons that show them again.
- `dock.show(layout, id)`: the layout with the closed panel `id` back, in the first zone.
- `dock.close(layout, id)`: the layout with `id` closed.
- `dock.floating(layout)`: the ids of the panels in their own windows.
- `dock.overlays(layout)`: the ids of the panels floating inside the space (in all groups).
- `dock.overlay(layout, id, x, y, width, height)`: the layout with `id` floating alone inside the space at that
  frame (out of its group, if it was in one).
- `dock.float(layout, id, x, y, width, height)`: the layout with `id` in its own window, at that frame (points
  from the top left corner of the app's window).
- `dock.dock(layout, id)`: the layout with the floating panel `id` (in its window or inside the space) back in
  the first zone.
- `dock.activate(layout, id)`: the layout with `id` in front: shown again when closed, its tab chosen in its zone
  or its group, its group over the others (for commands like "Show Console"). Give it the keyboard focus with
  `.focused(…)` on a field of its content, and set `focused:` to its id.

When the layout changes (a drag, a close, a window moved), the state changes: watch it to save it.
In `.vk`, `.onChange(of: layout) { l in let ok = writeFile("layout.txt", l) }`; in Rust or C, compare it with the
last saved text when the view is built.

## The layout

The layout lives in a text `@State` of the app (`$layout`): the app saves it where it wants, and gives the
starting layout by putting its text in the state (and puts it back to reset the layout). Each change made by the
person writes the new text.

```
veka-dock 1
split horizontal
  0.25 tabs scene* inspector
  0.75 split vertical
    0.7 tabs viewport*
    0.3 tabs console*
hidden profiler
float console 620 80 400 260
overlay assets* scene 40 60 320 240
```

- `split horizontal` cuts its zone in columns, `split vertical` in rows; each child line starts with its share.
- `tabs` lists the panels of a zone; `*` marks the one shown.
- `hidden` lists the panels the person closed: they stay out until the app removes them from this line
  (`dock.show`).
- Each `float` line is a panel in its own window, with its frame: `x y width height` (from the top left corner
  of the app's window).
- Each `overlay` line is a group floating inside the space: its panels in tab order (`*` marks the one shown
  when there are several), then its frame from the space's top left corner; the last one is on top.
- An empty text puts every panel in the tabs of one zone. An unknown id is ignored, and a panel missing from the
  text goes to the first zone.

## In C

```c
VekaState *layout = veka_state_new_string(cx, saved_layout);
VekaParam panel_params[] = {{"id", veka_string("scene")}, {"title", veka_string("Scene")}};
VekaElement *scene = veka_plugin_view("dock.Panel", panel_params, 2, &scene_content, 1);
/* … one per panel … */
VekaParam params[] = {{"layout", veka_state_value(layout, VEKA_STATE_KIND_STRING)}};
VekaElement *panels[] = {scene, inspector, viewport};
VekaElement *space = veka_plugin_view("dock.Space", params, 1, panels, 3);
```

Load the plugin first: `veka_plugin_load("<Veka>/plugins/veka/dock")` or `veka_plugins_load(…)`.

The other parameters: `{"focused", veka_state_value(focus, VEKA_STATE_KIND_STRING)}` and
`{"allowNativeWindows", veka_bool(false)}`. The functions are called with `veka_plugin_call_text`, which gives
their result as text (valid until the next call):

```c
VekaValue args[] = {veka_string(veka_state_get_string(cx, layout)), veka_string("console")};
const char *front = veka_plugin_call_text("dock.activate", args, 2);
if (front) veka_state_set_string(cx, layout, front);
veka_state_set_string(cx, focus, "console");
```

## Build

`cargo build -p veka-plugin-dock --release`, then put `plugin.vk` and the library in `bin/` of a
`Plugins/veka/dock/` folder. Tests: `cargo test -p veka-plugin-dock` (the layout) and
`cargo test -p veka-ffi --test dock --test dock_c_host` (the views, from `.vk` and from C).

## The editor example

The same small editor in three languages: `crates/veka-ffi/examples/dock_editor.vk`, `dock_editor.rs` and
`examples/c/dock_editor.c`. It saves its layout in `dock_editor_layout.txt`, has a button for each closed panel and
one that resets the layout.

- Rust: `cargo build -p veka-plugin-dock`, then `cargo run -p veka-ffi --example dock_editor` (`-- vk` for the
  `.vk` one).
- C: `cmake -S examples/c -B build/c && cmake --build build/c --target dock_editor`, then `build/c/dock_editor`.

From Rust, `veka::load_plugin`, `veka::plugin_view("dock.Space", vec![("layout", veka::plugin_state(&layout))],
panels)` and `veka::plugin_call("dock.show", …)` do what `.vk` does.
