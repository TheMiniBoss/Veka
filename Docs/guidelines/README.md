# Veka Guidelines

Use these guidelines to design, implement and review a Veka app on Windows and macOS. Start from a complete screen of [Modern apps](modern-apps.md), then read the [eight principles](principles.md). When a screen feels crowded, first decide what people came to do and what they need to see while they do it.

| Question | Read |
| --- | --- |
| How do I make an app that looks like one of today? | [Modern apps](modern-apps.md) |
| How do I arrange the content? | [Layout and spacing](layout.md) · [Typography](typography.md) · [Writing](writing.md) |
| What should draw attention? | [Color](color.md) · [Material and depth](material.md) · [Motion](motion.md) · [Symbols and identity](symbols.md) |
| Which control fits the task? | [Components](components.md) · [Abstract Waves controls](abstract-waves-controls.md) |
| Where does the task belong? | [Navigation and panels](navigation-and-panels.md) · [Presentations and destructive actions](presentations.md) |
| How do people edit and find things? | [Forms and feedback](forms-and-feedback.md) · [Settings](settings.md) · [Search](search.md) |
| What happens before and after the task? | [Empty, loading and error states](states.md) · [Downloads and updates](downloads-and-updates.md) |
| What should I test before shipping? | [Accessibility](accessibility.md) · [Windows and macOS](platforms.md) |
| How do I build a screen without code? | [Designing in Veka Editor](designing-in-veka-editor.md) |

## Reading a rule

Each rule has a permanent identifier, a level and a short statement. Cite the identifier in a design review so the author can find the same decision even if a page moves.

- **must** marks a requirement for a conforming design. A destructive alert without a way to cancel fails VG-ALERT-02.
- **should** marks the usual choice. A diagram drawn to a fixed scale can reasonably use exact distances instead of spacing tokens.

See [Veka Design Check](../DESIGN_CHECK.md) for the automated subset, editor fixes and project exceptions.

These levels describe the design. They do not determine whether code compiles. The guidelines describe intended interactions, including ones an app must currently implement itself.

## A first review

Try saving a change with the keyboard. Can you tell what will be saved, where the focus is and how to leave without saving? Repeat with an invalid value, a slow connection and a failed save. Check that the draft survives each attempt. Then repeat in dark mode with reduced motion and reduced transparency.

## Colora themes

Choose a value by its role. Colora looks for a metric in the local theme, follows its parents and uses the Veka default if the key is absent. A literal number stays fixed. The same theme can give a color different values for light and dark appearances.

## Applying a theme

```vk
theme Compact {
    spacing.medium: 6
    radius.large: 10
    Success: #187438 / #58DB85
}

view Receipt {
    VStack(spacing: .small) {
        Text("Payment received").foregroundStyle(.success)
        Text("€24.00").numeric()
    }
    .padding(.medium)
    .material(.regular)
    .cornerRadius(.large)
    .theme(Compact)
}
```

```rust
use veka_ui::prelude::*;
let compact = Theme::new("Compact")
    .metric(Spacing::Medium.key(), 6.0)
    .metric(Radius::Large.key(), 10.0);
let receipt = VStack![spacing: Spacing::Small;
    Text("Payment received").foreground(Token::Success),
    Text("€24.00").numeric(),
].padding(Spacing::Medium)
  .material_thickness(Thickness::Regular)
  .corner_radius(Radius::Large)
  .theme(compact);
```

## C and plugins

Use the existing schema ABI. Pass a short token name through `veka_enum` and use the qualified key for `veka_theme_set_metric`. The host resolves the token when it lays out or draws the view.

```c
struct VekaTheme *theme = veka_theme_new("Compact", NULL);
veka_theme_set_metric(theme, "spacing.medium", 6.0f);
struct VekaParam pad = { "all", veka_enum("medium") };
struct VekaElement *row = veka_modifier(veka_text("Total"), "padding", &pad, 1);
row = veka_theme(row, theme);
veka_theme_free(theme);
// Give row to a parent or release it with veka_element_free.
```

| Schema entry | Parameter | Example enum |
| --- | --- | --- |
| VStack, HStack, LazyVStack, LazyHStack, OverflowStack | spacing | small |
| Grid | horizontalSpacing, verticalSpacing | medium |
| LazyVGrid | spacing, columnSpacing | xs |
| padding | all, horizontal, vertical | large |
| RoundedRectangle | cornerRadius | medium |
| cornerRadius | radius | concentric |
| material | material | thin |
| animation | spec (also pass the watched value) | quick |

Use `veka_token("Success", ...)` for colors. Rust plugins can call `element.design_token("padding", "all", "medium")?`. For several arguments, use the host table's element and modifier functions with the same parameters as C.
