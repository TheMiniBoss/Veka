# Forms and feedback

### VG-FORM-01 (must) Keep field labels and essential constraints visible during entry.

Use `Form` to group fields in the order people can answer them. Its row insets follow the theme's spacing tokens (`spacing.medium` on the sides, `spacing.small` above and below each row), so a theme changes every form at once. Use `Section` for a meaningful break and `LabeledContent` for a label and its value. Put an example in the placeholder and keep any required format in nearby text.

| Part of a row | Example |
| --- | --- |
| Label | Project name |
| Placeholder | Autumn collection |
| Persistent constraint | Use up to 60 characters. |
| Correction | Shorten the name by 4 characters. |

### VG-FORM-02 (should) Validate when the person can act on the result.

Let people finish entering a value before reporting an incomplete format. On submission, place each correction beside its field and move focus to the first invalid field. Keep all other values. While the person edits, update the message without repeatedly moving focus.

### VG-FORM-03 (must) Preserve entered data until the operation succeeds or the person discards it.

A request can fail after every field passes validation. Keep the draft and show the recovery action where the person tried to submit. If the destination became read-only, let the person choose another folder without reentering the name.

### VG-FEEDBACK-01 (should) Confirm the result at the point of action.

After “Save address”, show “Address saved” beside the form or return to the updated address. During a slow save, show “Saving…” and prevent duplicate submissions. Distinguish a local check from an actual save. “Name available” says nothing about whether the account was created.

### VG-DRAG-01 (should) Show what a drag carries and where it can land.

When the dragged view does not say what will be dropped, give it a preview (`.draggable(value) { preview }`): a Library row that inserts a Button drags a small "Button" chip, not the whole row. Highlight a destination only while it would accept the drop (`isTargeted:`), and use `.dropHint` to name the result ("Insert in VStack") or the reason for a refusal. On a canvas that places views (a `VkPreview` with `.onSourceDrop`), outline the view the drop goes next to and draw an insertion line at the edge where it lands, or outline an empty container it goes into; the previewed app never receives the drag. Keep every drag task available from the keyboard or a menu as well (see [Accessibility](accessibility.md)).

### VG-DRAG-02 (must) Let people cancel a drag without a change.

Esc, or a release outside every destination, ends the drag with nothing moved. Apply the change on the drop, not during the move. A reordered row moves when it is released.

### VG-DRAG-03 (should) Move, copy or link as the system does.

Keep the copy as the operation of a drop, unless the thing dragged clearly has one place (a card in a column, a file in a folder of the same disk): then it moves. Let the keys of the system choose (`.dropOperations`, first the one used without a key), and name the operation with `.dropHint` when it is not the usual one. Take a moved item away from its source only when the drag is over (`.onDragEnded`), never when it starts, so that a refused drop loses nothing.

See [working and failure states](states.md) and [discarding a draft](presentations.md).
