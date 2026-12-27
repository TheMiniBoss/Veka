# Accessibility

### VG-ACCESS-01 (must) Make every essential task reachable with the keyboard.

Start without a pointer. Move forward with Tab and back with Shift+Tab. Check the focus ring on every surface, including the selected row. Open a panel, complete its task, then repeat and cancel. A person should always know where the next key press will go.

Use focusable controls for custom interactions. A `.focusable()` view shows its ring when the keyboard is in use, not after a click: do not draw a second one. Give it `.onTapGesture` too, on the view that carries its accessibility label: it is what a screen reader's press runs. Move focus into a newly opened task and return it to its trigger on dismissal. If that item was deleted, choose a nearby surviving item. Keep the focused item in view while scrolling.

### VG-ACCESS-02 (must) Keep information legible in both appearances.

Read the smallest important text over the lightest and darkest backgrounds it can encounter. Repeat over a detailed image. Use a label or shape as a second cue for selection, warnings and errors. Check the same screen in grayscale. See [color hierarchy](color.md).

### VG-ACCESS-03 (should) Make targets easy to reach and separate.

Give small symbols a larger interactive frame. Test the edges as well as the center. Leave enough distance between a routine command and an irreversible action to avoid accidental activation. Provide a keyboard alternative to dragging.

### VG-ACCESS-04 (must) Preserve the task when effects are reduced.

| Test | Expected result |
| --- | --- |
| Reduce motion | Opening and closing stay understandable without travel or scaling. Progress still has a visible status. |
| Reduce transparency | Solid surfaces retain boundaries, text and focus. |
| Both settings together | The selected item, active panel and exit remain clear. |
| Larger text and narrow window | Instructions wrap and actions remain reachable. |

## Current screen reader support

The native Veka views in this version do not publish a complete accessibility tree to Narrator or VoiceOver. A tooltip, a visible label and keyboard focus alone do not provide screen reader support. Document this limitation when evaluating a release. Record the intended role, name, value and state for each custom control so they can be verified when the platform integration is available.

Write the name and hint in the code now, so they are ready for the platform integration. Name an icon-only control by its action with `.accessibilityLabel("Delete")`, not by its symbol. Add `.accessibilityHint("Moves the file to the Trash")` only when the name does not say what happens. A view with visible text already has its name: do not repeat it in a label.
