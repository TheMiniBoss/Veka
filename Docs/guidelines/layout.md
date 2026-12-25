# Layout and spacing

### VG-SPACING-01 (should) Use spacing tokens for repeated distances.

Use the smallest gap within a group and a larger gap between groups. Start with `.small` for stack children and `.medium` for an inset. Stacks and grids default to `spacing.small`. A fixed 8 stays 8 when a theme changes that key.

| Colora key | Points |
| --- | ---: |
| spacing.xxs | 2 |
| spacing.xs | 4 |
| spacing.small | 8 |
| spacing.medium | 12 |
| spacing.large | 16 |
| spacing.xl | 24 |
| spacing.xxl | 32 |

### VG-RADIUS-01 (should) Relate nested corners to the enclosing surface.

Use `radius.small` (4 pt), `radius.medium` (8 pt) or `radius.large` (16 pt). The geometric roles depend on the final bounds. A capsule uses half the shorter side. Concentric corners subtract the smallest inset from the nearest enclosing corner clip, falling back to medium without one. A 16 pt panel with 4 pt padding gives its inner surface a 12 pt radius.

Use `.cornerRadius(.concentric)` in Veka source or `.corner_radius(CornerRadius::Concentric)` in Rust. Apply the outer clip after padding. The clip rounds all it holds, pictures and materials included.

### VG-LAYOUT-01 (should) Use alignment and distance to show relationships.

Start a form with a leading-aligned `VStack`. Place a symbol and its label in an `HStack` with `.xs` between them. Use `.small` between related rows, `.medium` or `.large` between groups, `.xl` around a window and `.xxl` between major sections. Reserve `.xxs` for details within a control. Keep the outer margin consistent across sibling screens.

Use `.padding(horizontal: .large, vertical: .medium)` when the two axes need different margins. If extra space still leaves two groups hard to distinguish, add a `Divider` using the separator color. Center short, self-contained messages such as a first-use invitation.

### VG-LAYOUT-02 (must) Keep essential actions reachable when a window narrows.

Give the content room to grow. Use `Spacer` to distribute spare space, `ViewThatFits` for a compact arrangement and `OverflowStack` for commands that can move into a menu. Switch a row of long field labels to a vertical layout before labels or values collide.

Use a `ZStack` for layers that share bounds. Check that a loading overlay leaves Cancel reachable. At the smallest supported window size, try the longest translated title and the largest supported text size together.
