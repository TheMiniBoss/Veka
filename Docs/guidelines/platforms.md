# Windows and macOS

### VG-PLATFORM-01 (should) Present commands where people expect to find them.

Define common commands once with `.commands`, `CommandMenu` and `CommandGroup`. Keep the title, enabled state and effect consistent wherever a command appears. Use the focused editor or active selection to decide what Copy, Rename or Delete acts on.

Pick shortcuts that can be typed on every keyboard layout: `[` and `]` need Option on a French keyboard, so give Back and Forward the Left and Right arrows as well.

| Interaction | Windows | macOS |
| --- | --- | --- |
| App commands | Window menu bar, including `MenuBar` in a Veka title bar | System menu bar for the active window |
| Common shortcuts | Ctrl+S, Ctrl+F | Command+S, Command+F |
| Menu access | Alt or F10, then arrow keys | System menu navigation and Command shortcuts |
| App settings | A clearly labeled Settings command in the window menu | Settings in the application menu |
| Leaving the app | Exit | Quit |
| Horizontal dialog actions | Cancel on the left, main action on the right | Cancel on the left, main action on the right |

### VG-PLATFORM-02 (must) Keep window commands distinct from document commands.

Closing a panel should leave the document open. Closing a document should account for its unsaved changes. Exiting the app should account for all affected windows. Use the system window controls or the matching Veka window controls with a clear draggable title area. Keep that area away from text fields and toolbar actions.

### VG-PLATFORM-03 (should) Test the same task on both platforms.

Open two windows with different selections. Switch between them and check the active menu, shortcut target, focus ring and selection. Open a sheet, press Escape and verify that the intended window regains focus. Repeat after changing the system appearance. Check [dialog order](presentations.md) separately from the keyboard default.

### VG-PLATFORM-04 (must) Keep a dock or a bar out of the way of the app in use.

Make a dock, a bar or a floating palette with `.level(WindowLevel::Floating)`, `.activates(false)` and `.in_task_switcher(false)`: a click in it leaves the keyboard where it was. Ask for no typing there. A search field or a form opens in a window of its own that takes the keyboard. Keep `Floating` for what people need over every app, and leave an ordinary window at its normal level.

Give a hidden window a way back that stays on screen, such as a status item, a shortcut or another window. Never hide the last one without it.

### VG-PLATFORM-05 (must) Keep a window of the edge at its edge when the screens change.

Place a dock or a bar from `screens()`, with `set_window_frame_on`, and place it again in `on_screens_change`. Never keep a size or a position in the code: people plug in a projector, change the scale or move the taskbar. Put it against the `frame` of the screen when it replaces the system's bar, and inside the `work_area` otherwise. When its screen is gone, bring it to the main one.

### VG-PLATFORM-06 (must) Give a small window its real size, and let its menus leave it.

A dock, a bar or a palette is as large as what it always shows. Never enlarge it, or keep an empty transparent margin around it, to make room for a menu: `Menu`, `Picker`, `.context_menu` and `.popover` open out of the window when they do not fit in it, and stay in it when they do. Keep the hints of `.help` short there, because they stay in the window. Inside a game engine or another host, everything stays in the view, so leave the room.

### VG-PLATFORM-07 (must) Ask before acting out of the app's windows.

- A global shortcut takes its keys away from every other app. Give it at least two modifiers, or a function key, let people change it or turn it off in Settings, and when it is taken, say so beside the field. Never take one that the system or most apps use, such as Command+Space or Ctrl+C.
- Opening at login is off until the person turns on a setting named “Open at login”. Show what `LaunchAtLogin::status()` says, and when it needs approval, point to the settings of the system.
- A badge counts what waits for the person, such as unread messages. Remove it as soon as they have seen it, and never use it to draw attention to the app.
- The progress on the icon repeats one that a window shows, for work long enough to switch to another app. Remove it when the work ends. Keep the error color until the person has come back to the app.

### VG-PLATFORM-08 (must) Keep passwords and tokens in the secure storage.

Put them in `SecureStorage`, never in `AppStorage`, a document or a log. Remove them when the person signs out. When the system refuses, say that the password was not saved, and let the person go on without it.
