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
- A click on a tab shows its panel. Dragging a tab onto a zone shows where it goes: near a side, the zone is cut
  in two (left, right, top, bottom); in the middle, the panel joins its tabs. Escape cancels the drag. The handles
  between zones are dragged like those of an `HSplitView`.
- Only the panel shown in each zone is built.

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
```

- `split horizontal` cuts its zone in columns, `split vertical` in rows; each child line starts with its share.
- `tabs` lists the panels of a zone; `*` marks the one shown.
- `hidden` lists the panels the person closed: they stay out until the app removes them from this line.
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

## Build

`cargo build -p veka-plugin-dock --release`, then put `plugin.vk` and the library in `bin/` of a
`Plugins/veka/dock/` folder. Tests: `cargo test -p veka-plugin-dock` (the layout) and
`cargo test -p veka-ffi --test dock --test dock_c_host` (the views, from `.vk` and from C).

Not yet: floating panels in their own windows, and the callbacks when the layout changes or a panel closes.
