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
