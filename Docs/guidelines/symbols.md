# Symbols

### VG-SYMBOL-01 (should) Use a consistent symbol for each action.

Keep toolbar symbols simple enough to read at their actual size. Pair an unfamiliar symbol with visible text. Give icon-only actions an accessible name that describes the action, such as “Attach file”.

A kind of thing keeps its symbol everywhere it is named. In Veka Editor, a component has the same one in the outline, the Library, the search and the suggestions of the code, so that a glance is enough to tell a button from a text field.

### VG-SYMBOL-02 (should) Match the rendering mode to the symbol's purpose.

Use a monochrome symbol for a toolbar command. A palette can distinguish the layers of a file or weather symbol. Use multicolor when the colors carry familiar meaning. In a sidebar or settings list, a colored category badge should stay recognizable by shape and label.

`SymbolTile("wifi", Token::Blue)` (`SymbolTile("wifi", color: .blue)` in `.vk`) draws that badge: a white symbol on a rounded tile of the category's color. Use it as the icon of a label, one color per category, and keep toolbar icons monochrome.

Pair an icon with its title using `Label`. Use `SystemImage` alone for familiar actions when space is limited. Reserve a change of symbol for a change of state, such as a bookmark filling in. Keep the selected state visible after any effect ends.

### VG-SYMBOL-03 (should) Give a symbol the weight of the text beside it.

A symbol takes its weight from the text around it: leave it that way next to a title or in a button, and set `.font_weight(…)` (`.fontWeight(…)` in `.vk`) only on a symbol that stands alone. Regular to semibold suits toolbars, lists and buttons. Keep bold and heavier for large symbols with a simple shape.

Veka keeps heavy symbols legible: the main shape takes the weight, and the details inside it, such as the lines of `trash`, stay lighter so that they do not touch it. Do the same in a custom symbol: leave at least one unit of the 24 × 24 grid between two lines, and give it a bold drawing when its details still close up. To emphasize a small symbol, prefer its `.fill` variant to a heavier weight.

### VG-IDENTITY-01 (must) Preserve the proportions and clear space of the Veka mark.

The V consists of two folded leaves. Leave at least one leaf's width clear on every side. Use the full logo when introducing Veka and the mark when the name is already nearby. Choose the artwork for the surface it actually sits on.

| Background | Full logo | Mark |
| --- | --- | --- |
| Light | [Color logo](../../site/assets/img/logo-color.png) | [Color mark](../../site/assets/img/mark-color.png) |
| Dark | [White logo](../../site/assets/img/logo-white.png) | [White mark](../../site/assets/img/mark-white.png) |

### VG-IDENTITY-02 (should) Draw an app's icon with a few large shapes, and check it small.

Start from one background and one or two layers that say what the app is for. Leave words and thin lines out: they disappear at 16 pixels. Keep the main shape clearly lighter or darker than the background, so that it reads in light and dark surroundings. Give the Liquid Glass look to the shapes in front, not to the background. Abstract Waves can lie over the background or make a front shape: use them on one of the two, so that the shape still stands out from what is behind it. Pick the colors of the waves with the colors under them, and keep them large enough to remain visible at 64 pixels.

**Icon Creator** (in Veka's **Library**) keeps the shape of the macOS and Windows icons for you: draw the content, then look at the 64, 32 and 16 pixel previews before you update the icon files.
