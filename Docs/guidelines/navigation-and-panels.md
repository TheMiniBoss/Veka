# Navigation and panels

### VG-NAV-01 (should) Keep destinations stable and show the current location.

A project browser might show folders in a sidebar, files in a list and a preview in the detail pane. Selecting a file changes the preview. Opening a folder changes the path. Keep the selected file and the navigation title visible so people can tell which happened.

`NavigationSplitView` draws its sidebar as a floating panel of matter ([VG-MATERIAL-05](material.md)). A `List` inside it paints no background of its own.

| Situation | Use | Preserve |
| --- | --- | --- |
| Successive levels of detail | `NavigationStack` and `NavigationLink` | Path, Back action and scroll position |
| Sidebar, list and detail | `NavigationSplitView` | Parent selection as columns collapse |
| Peer areas with separate content | `TabView` | Each tab's selection and position |
| Resizable work areas | `HSplitView` or `VSplitView` | Usable minimum size for each pane |
| One view filtered by a choice | Segmented `Picker` | Current context and filter |
| Properties of the selected object | An inspector beside the content | The object being edited |

Use `.inspector(isPresented:)` for the properties of the selection. The panel takes a fixed width on the trailing side and the content keeps the rest. Offer a toolbar button that shows and hides it, and keep the selection when it closes.

A split view shown inside another one, such as the documentation in Veka's **Learn** page, has no sidebar
button of its own (`sidebarToggle: false`): two identical buttons side by side don't say which column each
one hides.

### VG-NAV-02 (must) Provide a predictable way back.

After opening a result, Back should restore the query, selection and position. When a narrow window hides a column, provide a route back to that column. On returning to a wide layout, show the same item. Avoid opening a fresh window for every level.

A tool that needs the whole window takes the place of the sidebar and the page, under a bar with a button
named after where it came from. Veka does so with its **Tools** page: Symbols or Icon Creator fills the
window, and **Tools** brings the list back. Inside a tool, arrange its panes so that its controls stay whole at the
window's smallest size: `ViewThatFits` can put a button under its field when a line is too short.

### VG-TOOLBAR-01 (should) Keep frequent commands visible and move occasional commands into a menu.

Keep navigation controls at the leading edge and commands for the current page near its content. Group related actions with `ToolbarItemGroup`. When space runs out, preserve the task's main action and move lower-priority commands to an overflow menu. Keep the same names and shortcuts there.

Use a context menu for actions on the item under the pointer. Make frequent commands available from a visible toolbar or the app menu as well. See [platform conventions](platforms.md).
