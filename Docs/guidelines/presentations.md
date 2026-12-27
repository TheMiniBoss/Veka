# Presentations and destructive actions

### VG-PRESENT-01 (should) Choose the lightest presentation that can finish the task.

| Need | Presentation | Example |
| --- | --- | --- |
| Explain a familiar control briefly | A delayed hint with `.help` | “Show file details” |
| Run one of several commands | `Menu` or context menu | Copy, Rename, Duplicate |
| Inspect or adjust one nearby value | Popover | Choose a tint from a swatch |
| Edit several properties while watching the result | Persistent side panel | Adjust a selected image |
| Finish a short, focused task before resuming | Sheet | Export options and destination |
| Resolve an immediate blocking decision | Alert | Replace an existing file |
| Choose among consequential alternatives | Confirmation dialog | Save a copy, discard changes or cancel |

Keep ordinary editing in the window. A popover can close when someone clicks outside it, so avoid placing an uncommitted draft there without a recovery path. Put information needed to decide inside the panel.

In a menu, give a line that removes something `.role(.destructive)`: it is red. While highlighted it is written like the other lines, since red on the highlight reads badly.

### VG-SHEET-01 (must) Give every sheet a visible way to leave.

Use Done when changes already apply. Use Cancel and a named commit action when the sheet holds a draft. Support Escape for cancellation. If outside dismissal is disabled, leave a visible exit that explains any pending decision. Restore focus to the trigger or to the newly created item. Veka keeps Tab, typing and shortcuts inside the sheet while it is open, and gives the focus back to the view that had it.

### VG-BUTTON-03 (must) Put Cancel on the left and the main action on the right.

Use this horizontal order in sheets, alerts and dialog bars on **both Windows and macOS**. Keep the order when a progress label replaces the action. In a vertical confirmation list, put Cancel last and separate it from destructive choices.

| Decision | Left | Right |
| --- | --- | --- |
| Save a draft | Cancel | Save changes |
| Create a copy | Cancel | Duplicate |
| Permanently remove files | Cancel | Delete 3 files |

Position and keyboard default are separate decisions. Enter may confirm an ordinary safe action. A destructive action must require deliberate activation.

Give each button its role and let Veka place it: `.role(.cancel)`, `.role(.destructive)` and `.role(.primary)` for the main action, which is also prominent. A two-button alert sorts its buttons in this order whatever the order they are declared in, and Enter chooses the primary button (never a destructive one). In a sheet or a form, put the buttons in an `ActionRow`: it pushes them to the trailing edge, Cancel first and the primary action last.

```swift
ActionRow {
    Button("Save changes", role: .primary) { save() }
    Button("Cancel", role: .cancel) { close() }
}
```

### VG-ALERT-01 (should) Interrupt only when the consequence warrants a decision.

For reversible changes, offer Undo near the result. For a permanent change, identify the object, scope and consequence. “Delete 3 drafts?” followed by “These drafts will be removed from all devices. You cannot undo this.” tells people enough to decide.

### VG-ALERT-02 (must) Include Cancel in every destructive alert.

Mark the destructive choice and the cancellation choice with their alert roles. Escape and Cancel must leave the data intact. Check that opening the alert and pressing Enter immediately cannot delete anything. After cancellation, restore the original selection. After deletion, move focus to a surviving item.

Keep the titles of the buttons to one or two words: the title of the alert already names what they act on. Two titles too long to stand side by side go one under the other, the main one first.
