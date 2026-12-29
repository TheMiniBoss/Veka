# Color

### VG-COLOR-03 (must) Pair state colors with a label or symbol.

Use the accent for the main action. Reserve state colors for outcomes. For example, show “Upload failed” with a warning symbol and the danger color. A reader must still understand the outcome in grayscale.

| Rust and theme key | .vk | Light | Dark |
| --- | --- | --- | --- |
| Success | .success | #248A3D | #30D158 |
| Warning | .warning | #AD5700 | #FF9F0A |
| Danger | .danger | #D70015 | #FF453A |

Use Colora theme colors to replace either appearance. Check contrast against the actual surface in both modes.

### VG-COLOR-01 (should) Limit persistent chroma in a balanced screen.

Beyond the primary action and selection, keep at most one visible surface in `.always`. Try a monochrome toolbar over a document with one selected item and a prominent Save button. If a floating panel needs emphasis, give that panel the remaining color and leave its individual controls quiet.

This limits what stays colored among the controls. It doesn't ask for a gray app: the backdrop or the hero tile of a screen can be vivid ([VG-MODERN-02](modern-apps.md)), and a symbol can wear the color of its category.

### VG-COLOR-02 (must) Use one accent and one spectrum for the app.

Choose a single identity, such as a system accent and the ocean spectrum. Use it consistently for interactive emphasis and selection. Success, Warning and Danger retain their own meanings. A photograph, a color sample or a chart can contain its own colors. Keep those data colors separate from app commands.

### VG-COLOR-04 (should) Choose a Colora role before a literal color.

| Role | Use |
| --- | --- |
| `WindowBackground` and `Background` | Window and content surfaces |
| `Foreground` | Text and symbols |
| `Separator` | Boundaries between groups |
| `Selection` | The current row or range |
| `Placeholder` | An example that can disappear during entry |
| `Accent`, `Tint` and `SystemAccent` | App emphasis, control tint and the user's system accent |

Start with the system appearance. A video preview can stay dark while its surrounding controls follow the system. Supply light and dark values for brand colors. If a token appears magenta, check its spelling and the scope of its theme.

### VG-COLOR-05 (should) Use foreground hierarchy for supporting information.

Primary (100%) carries essential content. Secondary (60%) suits a subtitle if it remains legible. Reserve tertiary (30%) and quaternary (18%) for subtle decoration. A required instruction or error needs enough contrast to read independently.

For a gradient, start with neighboring colors such as indigo and blue. Colora uses Oklab by default. Choose a linear or radial gradient for a clear direction or center. Keep complex mesh gradients behind content with a stable reading surface.

## Choosing the amount of color

Set the amount once with `vibrance`: `App::vibrance(Vibrance::Calm)` for every window, or `.vibrance(.calm)` on a part of a view. Balanced is the default.

| Vibrance | Typical use | At rest |
| --- | --- | --- |
| `calm` | Dense editor or table | No ambient background, softer matter, color on interaction |
| `balanced` | Starting point for most apps | Primary action and selection in color, a gentle ambient background behind each window |
| `vivid` | Welcome, onboarding or a game | A stronger ambient background and interactive matter colored at rest |

Each app window gets the ambient background of its vibrance: a slow mesh of the app's spectrum that Abstract Waves surfaces bend. A floating panel, a transparent window and a window with a system material (Mica, Acrylic) get none. Add `.ambient_background()` to give one to another view.

```vk
view Welcome {
    VStack { … }
        .vibrance(.vivid)
        .ambientBackground()
}
```

The ambient background drifts only in the active window, ten pictures a second: the drift is too slow to need more, and a window at rest draws almost nothing. Behind an opaque content that fills the window, it is not drawn at all. In an inactive window it stays still, its color falls and every material shows a quarter of its color, so the window people are using stands out. With reduced motion it stays still. With reduced transparency, and in a calm subtree, there is none.

Keep ambient motion outside the reading area. Keep status messages legible over it, in both appearances.
