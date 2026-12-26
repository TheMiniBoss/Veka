# Navigation and panels

### VG-NAV-01 (should) Keep destinations stable and show the current location.

A project browser might show folders in a sidebar, files in a list and a preview in the detail pane. Selecting a file changes the preview. Opening a folder changes the path. Keep the selected file and the navigation title visible so people can tell which happened.

`NavigationSplitView` draws its sidebar as a floating panel of matter ([VG-MATERIAL-05](material.md)). A `List` inside it paints no background of its own, has no lines between its rows, and marks the chosen one with a capsule: the `.listStyle(.sidebar)` look. Give that style to a list of places in another panel, such as the categories beside a grid.

| Situation | Use | Preserve |
| --- | --- | --- |
| Successive levels of detail | `NavigationStack` and `NavigationLink` | Path, Back action and scroll position |
| Sidebar, list and detail | `NavigationSplitView` | Parent selection as columns collapse |
| Peer areas with separate content | `TabView` | Each tab's selection and position |
| Resizable work areas | `HSplitView` or `VSplitView` | Usable minimum size for each pane |
| One view filtered by a choice | Segmented `Picker` | Current context and filter |
| Properties of the selected object | An inspector beside the content | The object being edited |

With two to four places of the same rank, prefer a segmented `Picker` in the middle of the top bar to a sidebar: the content keeps the whole width. Put the settings behind a gear at the end of the bar, not among the places. Veka does so with Projects, Library and Learn.

When a whole card or row opens something, make its name a real `Button`, which the keyboard and screen readers find, and give the card an `.onTapGesture` for the pointer. Keep the other actions in one round menu.

Switch the panels of a narrow column with a segmented `Picker` of `Label`s and `.labelStyle(.iconOnly)`, as Veka Editor's navigator and inspector do. Give each choice a `.help`, and the picker an `.accessibilityLabel`: an icon alone names nothing. In a picker of icons that stands over content, the chosen symbol can also take the accent, as the preview sizes of Veka Editor do: in dark mode the selection under a symbol is dark, so use a slightly lighter accent there. Beyond five or six choices, use a menu.

Use `.inspector(isPresented:)` for the properties of the selection. The [`Panel`](#vg-panel-01-must-build-every-panel-with-panel) takes a fixed width on the trailing side and the content keeps the rest. Offer a toolbar button that shows and hides it, marked `.matchedTransitionSource(id: "inspector")` so that the panel comes out of it (VG-MOTION-05), and keep the selection when it closes.

A split view shown inside another one, such as the documentation in Veka's **Learn** page, has no sidebar
button of its own (`sidebarToggle: false`): two identical buttons side by side don't say which column each
one hides.

### VG-PANEL-01 (must) Build every panel with `Panel`.

A navigator, an inspector, a console, a library and a tool palette then look and close the same way in every app.
`Panel` draws the surface, the margins (8 points), the corners (24 points), the title and the Close button. Don't
rebuild one from `.background`, `.cornerRadius` and a border.

```vk
if inspectorOpen {
    Panel("Inspector", isPresented: $inspectorOpen) {
        PanelHeader {
            Button("Reset", systemImage: "arrow.uturn.backward") { reset() }
        }
        LabeledContent("Spacing", value: "12")
    }
    .frame(width: 286)
    .transition(.zoom(sourceID: "inspector"))
}
```

| Where the panel is | Use |
| --- | --- |
| Beside or under the content | `Panel`: it fills the place it is given. Give it a frame |
| Over the content, for a moment | `Panel(floating: true)`: denser, with a shadow, as large as its content. Escape closes it |
| Around a scene, an image or a list with its own margins | `fullBleed: true`: the content is cut to the corners |
| Side by side with other panels | `margin: 4` on each, so that 8 points separate them |
| The places of an app | `NavigationSplitView`, whose sidebar has the same surface |
| Zones that people rearrange | The `veka/dock` plugin, whose zones are `Panel`s |

Put tabs and the panel's own buttons in `PanelHeader`. Tabs can take the place of the title. Lay docked panels on
`.WindowBackground`, and keep the document between them on a plain `.Background`. No line is needed beside a
panel: a split view draws none there, and its handle still shows under the pointer. A card that groups content
inside a page is a `GroupBox`, not a panel.

### VG-NAV-02 (must) Provide a predictable way back.

After opening a result, Back should restore the query, selection and position. When a narrow window hides a column, provide a route back to that column. On returning to a wide layout, show the same item. Avoid opening a fresh window for every level.

A tool that needs the whole window takes the place of the sidebar and the page, under a bar with a button
named after where it came from. Veka does so with the tools of its Library: Symbols or Icon Creator fills
the window, and **Library** brings the list back. Inside a tool, arrange its panes so that its controls stay whole at the
window's smallest size: `ViewThatFits` can put a button under its field when a line is too short.

### VG-TOOLBAR-01 (should) Keep frequent commands visible and move occasional commands into a menu.

Keep navigation controls at the leading edge and commands for the current page near its content. Group related actions with `ToolbarItemGroup`. When space runs out, preserve the task's main action and move lower-priority commands to an overflow menu. Keep the same names and shortcuts there. A button that starts something and then stops it stays in place: what goes away around it meanwhile keeps its room. The menu of a row's other actions is a round button: `Menu("More", systemImage: "ellipsis")` with `.labelStyle(.iconOnly)`.

Use a context menu for actions on the item under the pointer. Make frequent commands available from a visible toolbar or the app menu as well. See [platform conventions](platforms.md).
