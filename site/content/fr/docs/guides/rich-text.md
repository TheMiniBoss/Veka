---
title: Mettre en forme du texte
summary: Du gras, de l'italique, des liens et des symboles dans une même phrase, et des textes qui tiennent dans leurs lignes.
order: 96
---
Un `Text` peut mélanger plusieurs styles, comme dans SwiftUI : on joint des textes avec `+`, on écrit du Markdown ou on pose des attributs sur des plages. Les modifiers de paragraphe règlent ensuite le nombre de lignes, la coupure avec « … » et l'alignement des lignes.

Cet exemple montre une phrase en plusieurs styles, un lien, un symbole dans le texte et un titre coupé sur une ligne.

```rust tab
use veka::prelude::*;

fn article() -> impl View {
    VStack![alignment: Alignment::Leading, spacing: 10;
        Text("Veka dessine du ") + Text("gras").bold() + Text(", de l'") + Text("italique").italic()
            + Text(" et du ") + Text("barré").strikethrough() + Text("."),
        Text(AttributedString::markdown("Lisez **le guide** sur [le site](https://veka.dev)."))
            .on_open_url(|url| println!("ouvrir {url}")),
        Text("Noté ") + Text(SystemImage("star.fill")) + Text(" par les lecteurs"),
        Text("Un titre bien trop long pour tenir sur une seule ligne")
            .line_limit(1)
            .truncation_mode(Truncation::Middle),
    ]
    .frame_width(280)
    .padding(16)
}
```

```vk tab
view Article {
    VStack(alignment: .leading, spacing: 10) {
        Text("Veka dessine du **gras**, de l'*italique* et du ~~barré~~.")
        Text("Lisez **le guide** sur [le site](https://veka.dev).")
        Text("Un titre bien trop long pour tenir sur une seule ligne")
            .lineLimit(1)
            .truncationMode(.middle)
        Text("Souligné en pointillés").underline(pattern: .dash, color: .red)
    }
    .frame(width: 280)
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static void ouvrir(VekaContext *cx, const char *url, void *user) {
    (void)cx;
    (void)user;
    printf("ouvrir %s\n", url);
}

static VekaElement *article(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *phrase = veka_text_concat(veka_text("Veka dessine du "), veka_bold(veka_text("gras")));
    phrase = veka_text_concat(phrase, veka_text(" et de l'"));
    phrase = veka_text_concat(phrase, veka_italic(veka_text("italique")));
    VekaElement *vues[] = {
        phrase,
        veka_on_open_url(veka_text_markdown("Lisez **le guide** sur [le site](https://veka.dev)."), ouvrir, NULL),
        veka_truncation_mode(veka_line_limit(veka_text("Un titre bien trop long pour tenir sur une ligne"), 1, 0),
                             VEKA_TRUNCATION_MIDDLE),
    };
    return veka_padding(veka_frame(veka_vstack(10, vues, 3), 280, -1), 16);
}
```

## Plusieurs styles dans un texte

- `Text("a") + Text("b").bold()` donne un seul texte : chaque morceau garde sa police, sa graisse, sa couleur, son italique ou son soulignement, et les lignes se coupent sur l'ensemble. Une vue qui n'est pas un texte se place simplement à côté.
- `AttributedString` pose des attributs (`TextAttributes`) sur des plages, pour le code qui construit du texte. `AttributedString::markdown(…)` lit `**gras**`, `*italique*`, `~~barré~~`, `` `code` `` et `[lien](url)`.
- En `.vk`, une chaîne écrite telle quelle dans `Text("…")` est lue en Markdown, comme dans SwiftUI. Une variable ou une chaîne avec `\(…)` est affichée telle quelle, et `Text(verbatim: "…")` force ce comportement. En C, `veka_text` affiche le texte tel quel et `veka_text_markdown` le lit en Markdown.
- `Text(SystemImage("star.fill"))` (en C, `veka_text_view`) met une vue dans le texte, à la place d'un caractère. Elle suit la ligne de base et passe à la ligne avec les mots.

## Les modifiers de texte

- `.bold()`, `.italic()` et `.monospaced()`. L'italique utilise la vraie italique de la police (LT Flode Neue en a une), ou penche les lettres quand la police n'en a pas.
- `.underline()` et `.strikethrough()`, avec un motif (`.dot`, `.dash`, `.dashDot`, `.dashDotDot`) et une couleur en option.
- `.tracking(2)` ou `.kerning(2)` écartent les lettres, `.baselineOffset(4)` monte le texte.

Ces modifiers s'appliquent à tous les textes du sous-arbre : `VStack { … }.italic()` met toute la pile en italique.

## Tenir dans ses lignes

- `.lineLimit(2)` limite le texte à deux lignes, et ce qui dépasse est remplacé par « … ». `.lineLimit(2...4)` garde au moins la hauteur de deux lignes, et `.lineLimit(3, reservesSpace: true)` réserve toujours la hauteur de trois.
- `.truncationMode(.head)`, `.middle` ou `.tail` (par défaut) choisit où se placent les « … ».
- `.minimumScaleFactor(0.5)` laisse le texte rétrécir jusqu'à la moitié de sa taille avant d'être coupé.
- `.multilineTextAlignment(.center)` aligne les lignes entre elles, et `.lineSpacing(6)` les écarte.

## Les liens

Un lien prend la couleur d'accent et le curseur devient une main au survol. Au clic, Veka appelle l'action donnée par `.on_open_url` (en C, `veka_on_open_url`), comme l'`OpenURLAction` de SwiftUI. L'ouverture par défaut dans le navigateur arrivera avec la vue `Link`.
