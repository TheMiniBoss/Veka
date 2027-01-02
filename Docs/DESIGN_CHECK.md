# Veka Design Check

Design Check reports possible issues in .vk source using the identifiers from the [Veka Guidelines](guidelines/README.md). Every finding is a warning, including rules marked **must**. A design warning never prevents a preview from opening.

## Editor

Open a project and select a .vk file. The editor checks the unsaved buffer. Yellow underlines mark the source ranges. The Design Check panel below the editor gives the line, column, rule and suggested change. Finish incomplete syntax before reviewing the results.

In Design, the canvas outlines each view with a finding in the warning color, with a dot at its top trailing corner. Select it: the Inspector lists its findings first, each with its rule and its fix when it has one.

For a matching literal, choose **Use .medium** or the corresponding token. The editor rechecks the affected text before replacing it. The change stays in the buffer until you save. A token matches the built-in default and can resolve differently under a custom Colora theme. Review the preview before saving.

For example, `.padding(12)` offers `.medium`. A value of 13 has no exact match, so the warning leaves the choice to you. The checker never rounds a value or guesses the purpose of a color.

## Command line

```sh
veka check Sources/App.vk
veka check --design Sources/App.vk
veka check MyApp.veka --design
veka check --deny-design
```

Omit the path to check the project in the current directory. For a project, Veka runs its existing structure, import and type checks and reviews each .vk file in Sources. A single-file check reviews design in the named file only. Imports still participate in the language check. The CLI writes diagnostics to standard error and leaves files untouched.

| Option | Effect |
| --- | --- |
| No flag | Run the standard checks |
| `--design` | Include design warnings |
| `--deny-design` | Include design warnings and fail on any unsuppressed design finding |

A successful check exits with 0. Language or project errors and strict design failures exit with 1. Invalid arguments, unreadable input or invalid configuration exit with 2. Use `veka check --deny-design` from the project directory in CI to enforce the design review.

## Exceptions

In the root of a Veka project, add a `veka.toml` next to the manifest. For a standalone file the checker looks next to the source file.

```toml
[design]
allow = ["VG-SPACING-01"]
```

For an isolated exception, put a directive at the end of the line with the finding or immediately above it. A comma-separated list can cover multiple rules. A directive inside a string or block comment has no effect.

```vk
view Swatch {
    // veka: allow(VG-RADIUS-01)
    RoundedRectangle(cornerRadius: 13)
        .padding(9) // veka: allow(VG-SPACING-01)
}
```

## What the checker sees

Rules inspect syntax in a view or window without running the app. Sheets, alerts, menus and popovers start separate scopes. The checker considers mutually exclusive branches separately. It cannot infer all runtime data, the contents of custom components, accessibility labels supplied by other views or the exact result of a theme.

| Rule | Signal to review |
| --- | --- |
| [VG-SPACING-01](guidelines/layout.md) | Numeric padding or supported stack and grid gaps |
| [VG-RADIUS-01](guidelines/layout.md) | Numeric corner clip or rounded rectangle radius up to 16 points |
| [VG-TYPE-01](guidelines/typography.md) | Literal font size under 40 points |
| [VG-TYPE-02](guidelines/typography.md) | Fourth distinct named font style |
| [VG-BUTTON-01](guidelines/components.md) | Another prominent action in the same scope |
| [VG-BUTTON-02](guidelines/components.md) | Missing or empty button title, or a drawn label without a text or an `.accessibilityLabel` |
| [VG-WRITING-01](guidelines/writing.md) | Generic button title such as OK, Yes, No, Oui or Non |
| [VG-ALERT-02](guidelines/presentations.md) | Destructive action without a Cancel role |
| [VG-SHEET-01](guidelines/presentations.md) | No visible button found that clears or toggles the presentation binding |
| [VG-TOOLBAR-01](guidelines/navigation-and-panels.md) | A sixth direct toolbar button, excluding menu contents |
| [VG-COLOR-01](guidelines/color.md) | Another explicit always-chroma surface in a balanced layout |
| [VG-COLOR-02](guidelines/color.md) | Conflicting named tints or spectra in a scope |
| [VG-COLOR-03](guidelines/color.md) | A simple status shape filled with a semantic color. Verify a second cue nearby. |
| [VG-COLOR-04](guidelines/color.md) | A literal color in a paint modifier |
| [VG-MODERN-03](guidelines/modern-apps.md) | Two titled buttons or more in each row of a `ForEach` |
| [VG-MODERN-04](guidelines/modern-apps.md) | A fourth titled button side by side in an `HStack` |
| [VG-MODERN-05](guidelines/modern-apps.md) | A `Divider` in the rows of a `ForEach`, or a third one in a `VStack` |
| [VG-MODERN-06](guidelines/modern-apps.md) | A stack on a plain gray background |
| [VG-MODERN-09](guidelines/modern-apps.md) | `.backdropBlur`, `.backdropEffect`, `.backdropEffectGroup` or a view of the `veka/glass` plugin. Allow the rule when the app asks for that look. |
| [VG-MOTION-01](guidelines/motion.md) | An indefinite animation or an unguarded repeating symbol effect |
| [VG-MOTION-02](guidelines/motion.md) | Multiple bounces triggered by the same value |
| [VG-MOTION-03](guidelines/motion.md) | An explicit override of reduced motion |

Review work indicators, delegated dismissal actions and selection styling in context. The same source can represent different states at runtime. Use a narrow exception when the result meets the guideline.

## Apps written in Rust

A Rust app has no `.vk` source to read, so Veka checks the views it shows. In a debug build, `App::run` checks each window after it draws, at most every two seconds, and prints each warning once in the console:

```text
warning[VG-SPACING-01]: VStack spacing of 13 is not on the spacing scale: use `Spacing::Medium` (12, `.medium`) (window “Notes”)
```

| Rule | Signal to review |
| --- | --- |
| [VG-SPACING-01](guidelines/layout.md) | A stack spacing or a padding of the app that is not a spacing token value |
| [VG-BUTTON-01](guidelines/components.md) | More than one prominent button in a window, or in one sheet or popover |
| [VG-BUTTON-02](guidelines/components.md) | A button that shows only a symbol, without `.help` |
| [VG-ALERT-02](guidelines/presentations.md) | A sheet or popover with a destructive button and no Cancel button |
| [VG-MODERN-03](guidelines/modern-apps.md) | Two button titles or more, each shown three times or more |
| [VG-MODERN-04](guidelines/modern-apps.md) | Four titled buttons or more side by side |
| [VG-MODERN-05](guidelines/modern-apps.md) | Three dividers or more in one column |

Only the numbers written in the app count: the views of Veka itself, and the views of a `.vk` file (checked on its own above), use exact distances on purpose. A release build never runs the check. Skip rules with `App::design_allow(["VG-SPACING-01"])` (`veka_app_design_allow` in C), or every rule with `VEKA_DESIGN_CHECK=0`; `VEKA_DESIGN_CHECK=1` turns it on in a release build of Veka. Tests can call `Surface::design_check(&allow)` directly.
