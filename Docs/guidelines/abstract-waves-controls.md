# Abstract Waves controls

A control should make three things clear in a still image. What can I do? What is selected? Where will the next key press go? Abstract Waves adds feedback during interaction while those answers remain visible.

### VG-WAVES-01 (should) Give relief to the part being manipulated.

| Control | At rest | During use |
| --- | --- | --- |
| Button | Main action carries emphasis, secondary actions stay quiet behind a thin edge | Light rises under the pointer, a press responds at the contact point |
| Control group | One capsule holds related commands | Only the pressed command takes color |
| Toggle | The position of the wide thumb indicates on or off | A centered thumb and dash indicate mixed values across a selection |
| Slider | Track indicates the current range | The thumb lifts during a drag |
| Stepper | Minus and plus remain easy to distinguish | Only the pressed half takes relief |
| Segmented picker | Neutral waves, the selected segment is a lighter drop; between symbols alone, a dark one in dark mode, so that a symbol in color stands out | Soft colored waves under the pointer. Pressed, the selection leaves its segment and follows the pointer; the choice applies on release |
| Menu, menu picker | The current choice has a check mark | The line under the pointer, or reached with the arrows, is a drop of colored waves |
| Scroll bar | Thumb indicates position | The thumb gains relief while dragged |

At rest, the waves of a control are neutral. They take the colors of the app's accent while the control is pressed or dragged, so color shows what is being manipulated and the main action stays the only colored button. Use `.vibrance(.vivid)` for an app that wants color everywhere. Try a light accent such as yellow: titles, caret and panels follow it.

A mixed toggle summarizes conflicting values. For example, two selected layers have different visibility settings. Make the next action predictable and apply it to the whole selection. Veka exposes the mixed state through `.toggle_mixed(true)` in Rust and `veka_toggle_mixed` in C.

### VG-WAVES-02 (should) Keep the origin of a panel recognizable.

A menu picker checks its current value. An action menu groups related commands with separators. A context menu opens at the chosen object. A popover stays attached to its trigger. A color picker opens from the swatch and keeps a sample visible. In each case, closing the panel should make it easy to resume the previous task.

### VG-WAVES-03 (must) Distinguish focus, selection and press.

A focused text field has a visible ring that closes in on it and stays neutral: its waves only bend and blur what is behind it, and no color comes under what is typed. A selected tab stays marked after the pointer leaves and a press ends on release. Keep a secure field masked during focus changes. A sheet dims the parent window while keeping the sheet's own controls fully legible.

`.focus` chroma responds to keyboard focus or a press within the surface. Window activation is a separate state. Test a selected control in an inactive window and a focused control that has never been pressed.

## Compare states

Run `cargo run --example abstract_waves_studio` from the repository root. Compare the same task with Abstract Waves and classic controls using `.controlStyle(.classic)` in .vk or `.control_style(ControlStyle::Classic)` in Rust. Review the [light and dark specimens](../../site/content/fr/design/abstract-waves-controls.md) and repeat the task with [reduced effects](accessibility.md).
