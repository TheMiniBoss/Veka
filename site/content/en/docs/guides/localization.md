---
title: Translate an app
summary: .vktrad catalogs, plurals, the country's formats (numbers, dates, currencies) and right-to-left languages.
order: 108
---
A Veka app is translated like a SwiftUI app: you write texts in the source language, `Text("Hello")`, and Veka shows their translation in the system's language when the catalog has one. Nothing changes in the view code.

- The translations are in a `.vktrad` file: the JSON of Apple's `.xcstrings`, under Veka's extension. A single file for every language, with plurals and the state of each translation.
- `veka strings` fills this file with the texts of the code, and imports or exports an `.xcstrings`.
- Numbers, dates, currencies and lists are written as in the user's country, with the system settings on macOS and Windows.
- In Arabic, Hebrew or Persian, the interface reads from right to left.

## The catalog

The catalog has one entry per text, and one translation per language:

```json
{
  "sourceLanguage": "en",
  "version": "1.0",
  "strings": {
    "Hello": {
      "localizations": {
        "fr": { "stringUnit": { "state": "translated", "value": "Bonjour" } }
      }
    },
    "%lld files": {
      "localizations": {
        "fr": { "variations": { "plural": {
          "one":   { "stringUnit": { "state": "translated", "value": "%lld fichier" } },
          "other": { "stringUnit": { "state": "translated", "value": "%lld fichiers" } }
        } } }
      }
    }
  }
}
```

In a `.veka` project, the `.vktrad` files of the `Ressources/` folder are read on their own. Otherwise, you give them to the app:

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .strings("Ressources/Localizable.vktrad")
        .window("Files", || {
            let n = 3;
            VStack![
                Text("Hello"),
                Text(LocalizedStringKey::new("%lld files").arg(n)),
                Text(Verbatim("Hello")),
            ]
        })
        .run()
        .unwrap();
}
```

```vk tab
view Files {
    @State var n = 3
    @State var name = "Ana"

    VStack {
        Text("Hello")
        Text("\(n) files")
        Text(name)
    }
}
```

```c tab
#include "veka.h"

static VekaElement *view(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *children[] = {
        veka_text("Hello"),
        veka_text_verbatim("Hello"),
    };
    return veka_vstack(8, children, 2);
}

int main(void) {
    veka_strings_load("Ressources/Localizable.vktrad");
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Files", 400, 300, NULL, view, NULL);
    return veka_app_run(app) != 0;
}
```

- `Text("Hello")`, `Button("Save", …)`, `Label`, `Toggle`, `.navigation_title`, menus, alerts and text fields look up their text in the catalog.
- `Text(Verbatim(name))` (`veka_text_verbatim` in C) shows the text as it is, like SwiftUI's `Text(verbatim:)`: a name, a value.
- In `.vk`, as in SwiftUI, only a text written between quotes is translated. `Text(name)` and `Button(name) { … }` show the value of `name`. `String(localized: title)` translates a computed text, when the catalog has it (`Text(String(localized: row.title))`).
- A language with a region (`fr-CA`) takes its region's translation, otherwise that of its language (`fr`). Without a translation, the source text shows.

## Values and plurals

A value in a text is written by its kind in the key: `%lld` for an integer, `%lf` for a number, `%@` for a text. `%1$@` and `%2$lld` change their order in a translation ("12 points for Ana").

- In Rust: `LocalizedStringKey::new("%@ has %lld points").arg(name).arg(points)`.
- In `.vk`, the interpolation `"\(n) files"` looks up the key `"%lld files"`, then `"%@ files"`.
- The plural form follows the first number, with the rules of each language: « 0 fichier » and « 1 fichier » in French, "1 file" but "0 files" in English, the `few` and `many` forms of Russian or Polish, the six forms of Arabic.

## Fill the catalog

```sh
veka strings MyApp --languages fr,de
```

- `veka strings` reads the project's `.vk` and `.rs` files, and adds their texts to the first `.vktrad` of `Ressources/` (or to `Ressources/Localizable.vktrad`).
- `--languages fr,de` adds an empty slot per language, to fill.
- A text already there keeps its translations. A text no longer in the code is marked `stale`, as in Xcode, and kept.
- `--export Localizable.xcstrings` writes the catalog for Xcode or a translation service, `--import Translated.xcstrings` takes back translations made elsewhere.

## The country's formats

`Formatted` writes a value in the language of the view:

| | United States | France |
|---|---|---|
| `Formatted::decimal(1234.5, 2)` | 1,234.50 | 1 234,50 |
| `Formatted::percent(0.25)` | 25% | 25 % |
| `Formatted::currency(1234.5, "EUR")` | €1,234.50 | 1 234,50 € |
| `Formatted::date(day, DateStyle::Long)` | December 20, 2026 | 20 décembre 2026 |
| `Formatted::time(time)` | 2:30 PM | 14:30 |
| `Formatted::list(&["a", "b", "c"])` | a, b, and c | a, b et c |

On macOS and Windows, the app reads the user's settings (Language & Region, Time & Language): their separators, their date and time formats, the month names and the first day of the week. The `DatePicker` calendar starts on that day. Elsewhere, Veka knows English, French and the separators of common languages.

`format_decimal(value, decimals, &locale)` and the other `format_*` functions take a given language.

## Change language

- `.locale(Locale::new("fr"))` puts the views below in another language (`veka_locale` in C). Texts are translated when they are created: only those of the components below change.
- `App::new().locale("ar")` starts the app in a language, whatever the system's. `VEKA_LOCALE=fr-FR` does the same without recompiling.
- In host mode, `veka_host_set_locale(host, "fr-FR")` gives the language of the host app.
- In `.vk`, `.locale("fr")` puts the views below in another language; an empty text keeps the parent's. As in Rust, only the views of the components below change: `Content().locale(language)`.
- An app that shows another one (an editor and the preview of the app it changes) keeps its translations apart: `add_string_catalog_to("editor", catalog)` in Rust, and `.stringTable("editor")` on its views. The views below only read that table; `.stringTable("")` goes back to the app's catalogs.

## Right to left

In Arabic, Hebrew, Persian or Urdu, the layout is mirrored: the start of an `HStack` is on the right, and so is the leading `.padding`, text aligns to the right and the Back button of a navigation is on the right. `.layout_direction(LayoutDirection::RightToLeft)` flips part of the interface.

The `chevron.forward`, `chevron.backward`, `arrow.forward` and `arrow.backward` symbols point in the reading direction. A horizontal `ScrollView` still starts on the left.
