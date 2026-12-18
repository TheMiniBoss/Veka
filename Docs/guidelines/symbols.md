# Symbols

### VG-SYMBOL-01 (should) Use a consistent symbol for each action.

Keep toolbar symbols simple enough to read at their actual size. Pair an unfamiliar symbol with visible text. Give icon-only actions an accessible name that describes the action, such as “Attach file”.

### VG-SYMBOL-02 (should) Match the rendering mode to the symbol's purpose.

Use a monochrome symbol for a toolbar command. A palette can distinguish the layers of a file or weather symbol. Use multicolor when the colors carry familiar meaning. In a sidebar or settings list, a colored category badge should stay recognizable by shape and label.

`SymbolTile("wifi", Token::Blue)` (`SymbolTile("wifi", color: .blue)` in `.vk`) draws that badge: a white symbol on a rounded tile of the category's color. Use it as the icon of a label, one color per category, and keep toolbar icons monochrome.

Pair an icon with its title using `Label`. Use `SystemImage` alone for familiar actions when space is limited. Reserve a change of symbol for a change of state, such as a bookmark filling in. Keep the selected state visible after any effect ends.

### VG-IDENTITY-01 (must) Preserve the proportions and clear space of the Veka mark.

The V consists of two folded leaves. Leave at least one leaf's width clear on every side. Use the full logo when introducing Veka and the mark when the name is already nearby. Choose the artwork for the surface it actually sits on.

| Background | Full logo | Mark |
| --- | --- | --- |
| Light | [Color logo](../../site/assets/img/logo-color.png) | [Color mark](../../site/assets/img/mark-color.png) |
| Dark | [White logo](../../site/assets/img/logo-white.png) | [White mark](../../site/assets/img/mark-white.png) |
