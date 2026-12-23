# Veka Editor's window

The editor's window follows Xcode's, with a few touches of Unity. The layout lives in `apps/editor/editor.vk`.
This note says what goes where, so that new features and plugins find their place without moving the rest.

## Regions

| Region | Holds | A plugin's panel there |
| --- | --- | --- |
| Navigator (leading) | Files, Outline and data, Symbols, search, issues | a left panel: one more icon |
| Toolbar | project and activity, destination, Library, modes, Inspector | none |
| Tabs and jump bar | open files; the selected view and its actions | none |
| Center | code, canvas | a center panel: a choice next to Preview (such as Lyoka's Scene) |
| Debug area (bottom) | Assets, Console, Issues | a bottom panel: one more tab (such as a timeline) |
| Inspector (trailing) | File, Quick Help, Attributes | a right panel: one more tab |

Lyoka, the 3D engine plugin, fits these regions as it is: a plugin declares where a panel goes, and the window gives
it the tab or the choice. No change to the window is needed.

## Platforms

The window draws its own title area on macOS and Windows (`Chrome::Hidden`). macOS keeps its window buttons, placed
over the navigator with `WindowDesc::window_buttons`, and its system menu bar. Windows and Linux get a top row with
the menus, and on Windows the window buttons.

## Not in this first step

- The canvas's Variants and zoom controls, and a second editor side by side.
- The Inspector in two columns (label, control) with **Add modifier** as a button of its own.
- Quick Help linking to the documentation window.
