# Veka Editor's window

The editor's window shows the app first, and the rest when it is useful (VG-PRINCIPLE-07). The layout lives in
`apps/editor/editor.vk`. This note says what goes where, so that new features and plugins find their place without
moving the rest.

## Regions

| Region | Holds | When | A plugin's panel there |
| --- | --- | --- | --- |
| Toolbar | project menu, Run or Stop, warnings, Design and Code, Library | always | none |
| Navigator (leading) | search, files with the open one's views, Data, Resources | not while running | a left panel: a choice beside Project |
| Tabs | the open files | several files, or a page of the project | none |
| Center | canvas and its device; in Code, the code with the app beside it | always | a center panel: a choice beside Preview (such as Lyoka's Scene) |
| Selection bar | the actions of the selected view | beside it, in Design | none |
| Inspector (trailing) | the selected view: the usual first, More options | a view is picked | a right panel: a choice beside Properties |
| Debug area (bottom) | Console, Assets | while running, or ⇧⌘Y | a bottom panel: one more tab (such as a timeline), always there |

Something new goes in the menus first. It gets a place on screen when most people need it in most sessions.

Lyoka, the 3D engine plugin, fits these regions as it is: a plugin declares where a panel goes, and the window gives
it the tab or the choice. No change to the window is needed.

## Platforms

The window draws its own title area on macOS and Windows (`Chrome::Hidden`). macOS keeps its window buttons, placed
over the toolbar with `WindowDesc::window_buttons`, and its system menu bar. Windows and Linux get a top row with
the menus, and on Windows the window buttons.

## Not in this first step

- The canvas's Variants and zoom controls, and a second editor side by side.
