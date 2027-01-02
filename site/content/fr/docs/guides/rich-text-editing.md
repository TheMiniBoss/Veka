---
title: Éditer du texte riche
summary: Un TextEditor qui garde les styles : gras, italique, souligné, barré, raccourcis, menu Format et copier-coller.
order: 117
---
`TextEditor` accepte une `AttributedString` à la place d'une `String`, comme dans SwiftUI. La sélection garde alors ses styles : ⌘B met en gras, ⌘I en italique, ⌘U souligne et ⌘⇧X barre (Ctrl sous Windows). Sans sélection, le raccourci s'applique à ce qui est tapé ensuite. Annuler, Rétablir et la saisie par IME fonctionnent comme dans un `TextEditor` simple.

```rust tab
use veka::prelude::*;

fn note() -> impl View {
    let text = State::new(AttributedString::markdown("Une note en **gras** et en _italique_."));
    TextEditor(text)
        .commands(TextFormattingCommands())
        .frame(420, 220)
        .padding(16)
}
```

```vk tab
view Note {
    @State var text = "Une note en **gras** et en _italique_."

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
    VekaState *text = veka_state_new_string(cx, "Une note en **gras** et en _italique_.");
    VekaElement *menus[] = {veka_format_menu()};
    return veka_commands(veka_padding(veka_rich_text_editor(text), 16), menus, 1);
}
```

## Le menu Format

`.commands(TextFormattingCommands())` ajoute le menu Format (Bold, Italic, Underline, Strikethrough) à la barre des menus. Il agit sur l'éditeur qui a le focus.

## Montrer un endroit du texte

`.text_selection(trouve)` lit et change ce qui est sélectionné. Quand l'app la change, l'éditeur défile jusque-là, même si le clavier est dans un autre champ. La sélection s'affiche alors en gris : un champ de recherche peut passer d'un résultat à l'autre sans perdre le focus. Cela marche aussi avec un `TextEditor` simple.

## Limiter les styles

`.attributed_text_formatting_definition(…)` choisit les styles que les raccourcis, le menu et le collage peuvent poser.

```rust
TextEditor(text).attributed_text_formatting_definition(TextFormattingDefinition {
    color: false,
    font: false,
    ..Default::default()
})
```

## Enregistrer

- `text.to_markdown()` écrit le texte en Markdown, et `AttributedString::markdown(…)` le relit. Le gras, l'italique, le barré, le code et les liens sont gardés. Le souligné, les couleurs et les tailles ne le sont pas, Markdown ne sait pas les dire.
- `text.to_rtf()` et `AttributedString::from_rtf(…)` gardent aussi le souligné, les couleurs et les tailles.
- En `.vk` (`markdown: true`) et en C (`veka_rich_text_editor`), l'état est le Markdown lui-même : le souligné, les couleurs et les tailles n'y sont pas proposés.

## Copier et coller

Entre deux champs Veka, les styles sont gardés. Sur macOS et Windows, le texte est aussi copié au format RTF, que Pages, Word ou TextEdit lisent avec ses styles ; les autres apps reçoivent le texte simple.
