---
title: Format text
summary: Bold, italic, links and symbols in the same sentence, and texts that fit in their lines.
order: 96
---
A `Text` can mix several styles, as in SwiftUI: you join texts with `+`, write Markdown or set attributes on ranges. Paragraph modifiers then set the number of lines, the truncation with "…" and the alignment of the lines.

This example shows a sentence in several styles, a link, a symbol in the text and a title truncated on one line.

```rust tab
use veka::prelude::*;

fn article() -> impl View {
    VStack![alignment: Alignment::Leading, spacing: 10;
        Text("Veka draws ") + Text("bold").bold() + Text(", ") + Text("italic").italic()
            + Text(" and ") + Text("strikethrough").strikethrough() + Text("."),
        Text(AttributedString::markdown("Read **the guide** on [the site](https://veka.dev)."))
            .on_open_url(|url| println!("open {url}")),
        Text("Rated ") + Text(SystemImage("star.fill")) + Text(" by readers"),
        Text("A title far too long to fit on a single line")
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
        Text("Veka draws **bold**, *italic* and ~~strikethrough~~.")
        Text("Read **the guide** on [the site](https://veka.dev).")
        Text("A title far too long to fit on a single line")
            .lineLimit(1)
            .truncationMode(.middle)
        Text("Dashed underline").underline(pattern: .dash, color: .red)
    }
    .frame(width: 280)
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static void open_link(VekaContext *cx, const char *url, void *user) {
    (void)cx;
    (void)user;
    printf("open %s\n", url);
}

static VekaElement *article(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *sentence = veka_text_concat(veka_text("Veka draws "), veka_bold(veka_text("bold")));
    sentence = veka_text_concat(sentence, veka_text(" and "));
    sentence = veka_text_concat(sentence, veka_italic(veka_text("italic")));
    VekaElement *views[] = {
        sentence,
        veka_on_open_url(veka_text_markdown("Read **the guide** on [the site](https://veka.dev)."), open_link, NULL),
        veka_truncation_mode(veka_line_limit(veka_text("A title far too long to fit on one line"), 1, 0),
                             VEKA_TRUNCATION_MIDDLE),
    };
    return veka_padding(veka_frame(veka_vstack(10, views, 3), 280, -1), 16);
}
```

## Several styles in one text

- `Text("a") + Text("b").bold()` gives a single text: each piece keeps its font, weight, color, italic or underline, and lines wrap over the whole. A view that is not a text is simply placed next to it.
- `AttributedString` sets attributes (`TextAttributes`) on ranges, for code that builds text. `AttributedString::markdown(…)` reads `**bold**`, `*italic*`, `~~strikethrough~~`, `` `code` `` and `[link](url)`.
- In `.vk`, a string written as is in `Text("…")` is read as Markdown, as in SwiftUI. A variable or a string with `\(…)` is shown as it is, and `Text(verbatim: "…")` forces this behavior. In C, `veka_text` shows the text as it is and `veka_text_markdown` reads it as Markdown.
- `Text(SystemImage("star.fill"))` (in C, `veka_text_view`) puts a view in the text, in place of a character. It follows the baseline and wraps with the words.

## Text modifiers

- `.bold()`, `.italic()` and `.monospaced()`. Italic uses the font's true italic (LT Flode Neue has one), or slants the letters when the font has none.
- `.underline()` and `.strikethrough()`, with a pattern (`.dot`, `.dash`, `.dashDot`, `.dashDotDot`) and an optional color.
- `.tracking(2)` or `.kerning(2)` spread the letters, `.baselineOffset(4)` raises the text.

These modifiers apply to all the texts of the subtree: `VStack { … }.italic()` puts the whole stack in italic.

## Fit in its lines

- `.lineLimit(2)` limits the text to two lines, and what goes beyond is replaced with "…". `.lineLimit(2...4)` keeps at least the height of two lines, and `.lineLimit(3, reservesSpace: true)` always reserves the height of three.
- `.truncationMode(.head)`, `.middle` or `.tail` (the default) chooses where the "…" goes.
- `.minimumScaleFactor(0.5)` lets the text shrink down to half its size before being truncated.
- `.multilineTextAlignment(.center)` aligns the lines with each other, and `.lineSpacing(6)` spreads them.

## Links

A link takes the accent color and the cursor turns into a hand on hover. On click, Veka calls the action given by `.on_open_url` (in C, `veka_on_open_url`), like SwiftUI's `OpenURLAction`. Opening by default in the browser will come with the `Link` view.
