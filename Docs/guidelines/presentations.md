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

### VG-SHEET-01 (must) Give every sheet a visible way to leave.

Use Done when changes already apply. Use Cancel and a named commit action when the sheet holds a draft. Support Escape for cancellation. If outside dismissal is disabled, leave a visible exit that explains any pending decision. Restore focus to the trigger or to the newly created item.

### VG-BUTTON-03 (must) Put Cancel on the left and the main action on the right.

Use this horizontal order in sheets, alerts and dialog bars on **both Windows and macOS**. Keep the order when a progress label replaces the action. In a vertical confirmation list, put Cancel last and separate it from destructive choices.

| Decision | Left | Right |
| --- | --- | --- |
| Save a draft | Cancel | Save changes |
| Create a copy | Cancel | Duplicate |
| Permanently remove files | Cancel | Delete 3 files |

Position and keyboard default are separate decisions. Enter may confirm an ordinary safe action. A destructive action must require deliberate activation. In this version, supply the horizontal order explicitly where the container preserves declaration order.

### VG-ALERT-01 (should) Interrupt only when the consequence warrants a decision.

For reversible changes, offer Undo near the result. For a permanent change, identify the object, scope and consequence. “Delete 3 drafts?” followed by “These drafts will be removed from all devices. You cannot undo this.” tells people enough to decide.

### VG-ALERT-02 (must) Include Cancel in every destructive alert.

Mark the destructive choice and the cancellation choice with their alert roles. Escape and Cancel must leave the data intact. Check that opening the alert and pressing Enter immediately cannot delete anything. After cancellation, restore the original selection. After deletion, move focus to a surviving item.
