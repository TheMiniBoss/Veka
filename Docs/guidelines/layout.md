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

### VG-RADIUS-02 (should) Take the corners from the size of the surface.

Every component of Veka follows one scale, so that two surfaces of the same size have the same corners:

| Surface | Corners |
|---|---|
| Button, picker, one-line field, focus ring around them | Capsule |
| Row of a list, tooltip, text field of several lines | 8 points |
| Menu, popover, search suggestions | 12 points |
| Sheet | 16 points |
| Panel, sidebar | 24 points |
| Tile of a mosaic, hero | 24 to 32 points |
| Card in the page: `GroupBox`, group of a form or of an inset list, tip | `radius.large` (16 points) |

What is highlighted inside a surface follows its corners: a menu has 12 points and its rows are 4 points inside, so
the row under the pointer has 8. A capsule there would leave a wider gap in the corners than on the sides. A
panel has 24 points for the same reason: a search field, a picker or a button in its corner is a capsule about 32
points tall, 8 points inside, so both curves have the same center (16 + 8). Keep that margin the same on both sides
of the corner. The
shadow of a surface opens its corners as it spreads, and fades out: a single larger rectangle reads as a second frame.

### VG-LAYOUT-01 (should) Use alignment and distance to show relationships.

Start a form with a leading-aligned `VStack`. Place a symbol and its label in an `HStack` with `.xs` between them. Use `.small` between related rows, `.medium` or `.large` between groups, `.xl` around a window and `.xxl` between major sections. Reserve `.xxs` for details within a control. Keep the outer margin consistent across sibling screens.

Use `.padding(horizontal: .large, vertical: .medium)` when the two axes need different margins. If extra space still leaves two groups hard to distinguish, add a `Divider` using the separator color. Center short, self-contained messages such as a first-use invitation.

### VG-LAYOUT-02 (must) Keep essential actions reachable when a window narrows.

Give the content room to grow. Use `Spacer` to distribute spare space, `ViewThatFits` for a compact arrangement and `OverflowStack` for commands that can move into a menu. Switch a row of long field labels to a vertical layout before labels or values collide.

Use a `ZStack` for layers that share bounds. Check that a loading overlay leaves Cancel reachable. At the smallest supported window size, try the longest translated title and the largest supported text size together.

### VG-LAYOUT-03 (should) Keep long lists and large windows fast.

Show more than a few hundred rows in a `List` or a `LazyVStack`, never in a `VStack`. Put each row in a view of its own (a `view` in `.vk`, `component_with` in Rust), so that a change elsewhere leaves it as it is. Keep a state in the smallest view that shows it: a search field should not evaluate the whole window at each key. The Large apps guide of the website explains why.
