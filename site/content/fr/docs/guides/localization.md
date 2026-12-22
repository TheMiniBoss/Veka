---
title: Traduire une app
summary: Les catalogues .vktrad, les pluriels, les formats du pays (nombres, dates, monnaies) et les langues de droite à gauche.
order: 108
---
Une app Veka se traduit comme une app SwiftUI : on écrit les textes dans la langue de départ, `Text("Hello")`, et Veka montre leur traduction dans la langue du système quand le catalogue en a une. Rien ne change dans le code des vues.

- Les traductions sont dans un fichier `.vktrad` : le JSON du `.xcstrings` d'Apple, sous l'extension de Veka. Un seul fichier pour toutes les langues, avec les pluriels et l'état de chaque traduction.
- `veka strings` remplit ce fichier avec les textes du code, et importe ou exporte un `.xcstrings`.
- Les nombres, les dates, les monnaies et les listes s'écrivent comme dans le pays de l'utilisateur, avec les réglages du système sur macOS et Windows.
- En arabe, en hébreu ou en persan, l'interface se lit de droite à gauche.

## Le catalogue

Le catalogue a une entrée par texte, et une traduction par langue :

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

Dans un projet `.veka`, les fichiers `.vktrad` du dossier `Ressources/` sont lus tout seuls. Sinon, on les donne à l'app :

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .strings("Ressources/Localizable.vktrad")
        .window("Fichiers", || {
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
view Fichiers {
    @State var n = 3
    @State var nom = "Ana"

    VStack {
        Text("Hello")
        Text("\(n) files")
        Text(nom)
    }
}
```

```c tab
#include "veka.h"

static VekaElement *vue(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *enfants[] = {
        veka_text("Hello"),
        veka_text_verbatim("Hello"),
    };
    return veka_vstack(8, enfants, 2);
}

int main(void) {
    veka_strings_load("Ressources/Localizable.vktrad");
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Fichiers", 400, 300, NULL, vue, NULL);
    return veka_app_run(app) != 0;
}
```

- `Text("Hello")`, `Button("Save", …)`, `Label`, `Toggle`, `.navigation_title`, les menus, les alertes et les champs de texte cherchent leur texte dans le catalogue.
- `Text(Verbatim(nom))` (`veka_text_verbatim` en C) montre le texte tel quel, comme `Text(verbatim:)` de SwiftUI : un nom, une valeur.
- En `.vk`, comme en SwiftUI, seul un texte écrit entre guillemets se traduit. `Text(nom)` et `Button(nom) { … }` montrent la valeur de `nom`. `String(localized: titre)` traduit un texte calculé, quand le catalogue l'a (`Text(String(localized: ligne.titre))`).
- Une langue avec une région (`fr-CA`) prend la traduction de sa région, sinon celle de sa langue (`fr`). Sans traduction, le texte de départ s'affiche.

## Les valeurs et les pluriels

Une valeur dans un texte s'écrit par sa sorte dans la clé : `%lld` pour un nombre entier, `%lf` pour un nombre, `%@` pour un texte. `%1$@` et `%2$lld` changent leur ordre dans une traduction (« 12 points pour Ana »).

- En Rust : `LocalizedStringKey::new("%@ has %lld points").arg(nom).arg(points)`.
- En `.vk`, l'interpolation `"\(n) files"` cherche la clé `"%lld files"`, puis `"%@ files"`.
- La forme du pluriel suit le premier nombre, avec les règles de chaque langue : « 0 fichier » et « 1 fichier » en français, « 1 file » mais « 0 files » en anglais, les formes `few` et `many` du russe ou du polonais, les six formes de l'arabe.

## Remplir le catalogue

```sh
veka strings MonApp --languages fr,de
```

- `veka strings` lit les `.vk` et les `.rs` du projet, et ajoute leurs textes au premier `.vktrad` de `Ressources/` (ou à `Ressources/Localizable.vktrad`).
- `--languages fr,de` ajoute une case vide par langue, à remplir.
- Un texte déjà là garde ses traductions. Un texte qui n'est plus dans le code est marqué `stale`, comme dans Xcode, et gardé.
- `--export Localizable.xcstrings` écrit le catalogue pour Xcode ou un service de traduction, `--import Traduit.xcstrings` reprend les traductions faites ailleurs.

## Les formats du pays

`Formatted` écrit une valeur dans la langue de la vue :

| | États-Unis | France |
|---|---|---|
| `Formatted::decimal(1234.5, 2)` | 1,234.50 | 1 234,50 |
| `Formatted::percent(0.25)` | 25% | 25 % |
| `Formatted::currency(1234.5, "EUR")` | €1,234.50 | 1 234,50 € |
| `Formatted::date(jour, DateStyle::Long)` | December 20, 2026 | 20 décembre 2026 |
| `Formatted::time(heure)` | 2:30 PM | 14:30 |
| `Formatted::list(&["a", "b", "c"])` | a, b, and c | a, b et c |

Sur macOS et Windows, l'app lit les réglages de l'utilisateur (Langue et région, Heure et langue) : ses séparateurs, ses formats de date et d'heure, les noms des mois et le premier jour de la semaine. Le calendrier du `DatePicker` commence ce jour-là. Ailleurs, Veka connaît l'anglais, le français et les séparateurs des langues courantes.

`format_decimal(valeur, décimales, &locale)` et les autres fonctions `format_*` prennent une langue donnée.

## Changer de langue

- `.locale(Locale::new("fr"))` met les vues en dessous dans une autre langue (`veka_locale` en C). Les textes se traduisent quand ils sont créés : seuls ceux des composants en dessous changent.
- `App::new().locale("ar")` lance l'app dans une langue, quelle que soit celle du système. `VEKA_LOCALE=fr-FR` fait la même chose sans recompiler.
- En mode hôte, `veka_host_set_locale(hote, "fr-FR")` donne la langue de l'app hôte.
- En `.vk`, `.locale("fr")` met les vues en dessous dans une autre langue ; un texte vide garde celle du parent. Comme en Rust, seules les vues des composants en dessous changent : `Contenu().locale(langue)`.
- Une app qui en montre une autre (un éditeur et l'aperçu de l'app qu'il modifie) range ses traductions à part : `add_string_catalog_to("editor", catalogue)` en Rust, et `.stringTable("editor")` sur ses vues. Les vues en dessous ne lisent que cette table ; `.stringTable("")` revient aux catalogues de l'app.

## De droite à gauche

En arabe, en hébreu, en persan ou en ourdou, la mise en page se retourne comme un miroir : le début d'une `HStack` est à droite, `.padding` du début aussi, le texte s'aligne à droite et le bouton Retour d'une navigation est à droite. `.layout_direction(LayoutDirection::RightToLeft)` retourne une partie de l'interface.

Les symboles `chevron.forward`, `chevron.backward`, `arrow.forward` et `arrow.backward` pointent dans le sens de la lecture. Une `ScrollView` horizontale commence toujours à gauche.
