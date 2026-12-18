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

These are design targets for reviewing screens. They describe the intended visual result and do not require a `vibrance` API.

| Target | Typical use | At rest |
| --- | --- | --- |
| Calm | Dense editor or table | Quiet surfaces, no ambient background, color on interaction |
| Balanced | Starting point for most apps | Persistent primary action and selection, gentle accent behind the main window and sidebar |
| Vivid | Welcome or onboarding | Stronger background and persistent color on interactive surfaces |

Keep ambient motion outside the reading area. Pause it in an inactive window and soften its accent while preserving legible status messages. Respect reduced motion and transparency in every treatment.
