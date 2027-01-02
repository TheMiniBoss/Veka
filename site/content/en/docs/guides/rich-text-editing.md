---
title: Edit rich text
summary: "A TextEditor that keeps styles: bold, italic, underline, strikethrough, shortcuts, the Format menu and copy and paste."
order: 117
---
`TextEditor` accepts an `AttributedString` instead of a `String`, as in SwiftUI. The selection then keeps its styles: ⌘B bolds, ⌘I italicizes, ⌘U underlines and ⌘⇧X strikes through (Ctrl on Windows). With nothing selected, the shortcut applies to what is typed next. Undo, Redo and IME input work as in a plain `TextEditor`.

```rust tab
use veka::prelude::*;

fn note() -> impl View {
    let text = State::new(AttributedString::markdown("A note in **bold** and _italic_."));
    TextEditor(text)
        .commands(TextFormattingCommands())
        .frame(420, 220)
        .padding(16)
}
```

```vk tab
view Note {
    @State var text = "A note in **bold** and _italic_."

    TextEditor(text: $text, markdown: true)
        .commands { TextFormattingCommands() }
        .frame(width: 420, height: 220)
        .padding(16)
}
```

```c tab
#include "veka.h"

static VekaElement *note(VekaContext *cx, void *user) {
    (void)user;
    VekaState *text = veka_state_new_string(cx, "A note in **bold** and _italic_.");
    VekaElement *menus[] = {veka_format_menu()};
    return veka_commands(veka_padding(veka_rich_text_editor(text), 16), menus, 1);
}
```

## The Format menu

`.commands(TextFormattingCommands())` adds the Format menu (Bold, Italic, Underline, Strikethrough) to the menu bar. It acts on the editor that has the focus.

## Show a place in the text

`.text_selection(found)` reads and changes what is selected. When the app changes it, the editor scrolls there, even while the keyboard is in another field. The selection then shows in gray, so a search field can go from one result to the next without losing the focus. It also works with a plain `TextEditor`.

## Limit the styles

`.attributed_text_formatting_definition(…)` chooses the styles that the shortcuts, the menu and pasting can set.

```rust
TextEditor(text).attributed_text_formatting_definition(TextFormattingDefinition {
    color: false,
    font: false,
    ..Default::default()
})
```

## Save

- `text.to_markdown()` writes the text as Markdown, and `AttributedString::markdown(…)` reads it back. Bold, italic, strikethrough, code and links are kept. Underline, colors and sizes are not: Markdown cannot say them.
- `text.to_rtf()` and `AttributedString::from_rtf(…)` also keep underline, colors and sizes.
- In `.vk` (`markdown: true`) and in C (`veka_rich_text_editor`), the state is the Markdown itself: underline, colors and sizes are not offered there.

## Copy and paste

Between two Veka fields, styles are kept. On macOS and Windows, the text is also copied as RTF, which Pages, Word or TextEdit read with its styles; other apps receive the plain text.
