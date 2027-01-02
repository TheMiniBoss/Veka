---
title: Présenter des lignes et des colonnes
summary: Filtrez les créneaux d'un formulaire, puis comparez leur nombre de places dans un tableau.
order: 20
---
Reprenez le champ de saisie du formulaire pour filtrer les créneaux. Ouvrez cette vue, tapez « 14 » et vérifiez que seule la ligne de 14 h reste. Effacez le champ pour retrouver tous les créneaux.

```rust tab
use veka::prelude::*;

fn creneaux() -> impl View {
    let filtre = State::new(String::new());
    let choix = State::new(None::<Key>);
    let motif = filtre.get();
    let horaires = [(1i64, "09 h"), (2, "11 h"), (3, "14 h")];
    let visibles = horaires.into_iter().filter(|(_, h)| h.contains(&motif)).collect::<Vec<_>>();

    VStack![spacing: 12;
        TextField("Filtrer par heure", filtre),
        List![selection: choix;
            ForEach(visibles, |(id, heure)| Text(*heure).id(*id)),
        ],
    ]
    .padding(24)
}
```

```vk tab
view Creneaux {
    @State var filtre = ""
    @State var choix = 0
    let horaires = [{ id: 1, heure: "09 h" }, { id: 2, heure: "11 h" }, { id: 3, heure: "14 h" }]
    let visibles = horaires.filter { c in c.heure.contains(filtre) }

    VStack(spacing: 12) {
        TextField("Filtrer par heure", text: $filtre)
        List(selection: $choix) {
            ForEach(visibles) { c in Text(c.heure).id(c.id) }
        }
    }
    .padding(24)
}
```

```c tab
#include <string.h>
#include "veka.h"

typedef struct { VekaState *filtre, *choix; } Creneaux;

static void setup(VekaContext *cx, void *user) {
    Creneaux *c = user;
    c->filtre = veka_state_new_string(cx, "");
    c->choix = veka_state_new_int(cx, -1);
}

static VekaElement *creneaux(VekaContext *cx, void *user) {
    Creneaux *c = user;
    const char *horaires[] = {"09 h", "11 h", "14 h"};
    const char *motif = veka_state_get_string(cx, c->filtre);
    VekaElement *visibles[3];
    size_t n = 0;
    for (size_t i = 0; i < 3; i++) {
        if (strstr(horaires[i], motif)) {
            visibles[n++] = veka_id(veka_text(horaires[i]), (int64_t)i + 1);
        }
    }
    VekaElement *lignes[] = {
        veka_text_field("Filtrer par heure", c->filtre),
        veka_list(c->choix, visibles, n),
    };
    return veka_padding(veka_vstack(12, lignes, 2), 24);
}
```

La liste défile et conserve la sélection par identifiant. Donnez à chaque créneau un identifiant unique qui reste le même après un filtre ou un tri. Pour essayer une liste avec des sections et des suppressions, lancez `cargo run --example vk -- contacts`.

## Ouvrez les lignes choisies

Un clic choisit une ligne, un double-clic ou Entrée l'ouvre. L'action reçoit les identifiants des lignes choisies, dans une liste comme dans un tableau.

```vk
List(selection: $choisies) {
    ForEach(notes) { n in Text(n.titre).id(n.id) }
}
.onPrimaryAction { ids in ouvrir(ids) }
.rowDraggable(kind: "note") { ids in ids }
```

Avec `.rowDraggable`, les lignes se glissent vers une autre vue ou une autre app, voir [Glisser et déposer](@/docs/guides/drag-and-drop.md). La fermeture renvoie une valeur, ou une liste de valeurs. Quand la ligne sous le pointeur est l'une des lignes choisies, elles partent toutes ensemble. Une ligne reçoit son clic même quand ce qu'elle montre a son propre geste ou est `.draggable`. Seul un bouton ou un autre contrôle garde le clic pour lui.

En Rust : `.on_primary_action(|keys| …)` et `.row_draggable(|keys| Payload::text("…"))`. En C : `veka_on_primary_action`, et `veka_row_draggable`, dont la fonction ajoute chaque élément avec `veka_row_drag_add`.

## Affichez les mêmes données en colonnes

Utilisez un tableau quand vous voulez lire les horaires et les places côte à côte. Dans cette vue indépendante, cliquez sur l'en-tête « Places » pour trier les créneaux.

```rust tab
use veka::prelude::*;

fn tableau() -> impl View {
    Table(
        vec![("09 h", 4), ("11 h", 1), ("14 h", 3)],
        |c| Key::from(c.0),
        vec![
            TableColumn("Heure", |c: &(&str, i32)| Text(c.0)),
            TableColumn("Places", |c: &(&str, i32)| Text(c.1.to_string()))
                .sort_by_key(|c| c.1),
        ],
    )
}
```

```vk tab
view Tableau {
    let horaires = [{ heure: "09 h", places: 4 }, { heure: "11 h", places: 1 }, { heure: "14 h", places: 3 }]

    Table(horaires, id: .heure) {
        TableColumn("Heure", value: .heure)
        TableColumn("Places", value: .places)
    }
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static const char *heures[] = {"09 h", "11 h", "14 h"};
static const int places[] = {4, 1, 3};

static VekaElement *cellule(VekaContext *cx, size_t ligne, size_t colonne, void *user) {
    (void)cx;
    (void)user;
    if (colonne == 0) return veka_text(heures[ligne]);
    char texte[16];
    snprintf(texte, sizeof texte, "%d", places[ligne]);
    return veka_text(texte);
}

static int32_t comparer(size_t a, size_t b, size_t colonne, void *user) {
    (void)colonne;
    (void)user;
    return places[a] - places[b];
}

static VekaElement *tableau(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    const VekaTableColumn colonnes[] = {
        {.title = "Heure"},
        {.title = "Places", .sortable = true},
    };
    return veka_table(3, colonnes, 2, cellule, comparer, NULL, NULL);
}
```

En Rust, `sort_by_key` choisit une clé de tri par colonne. En `.vk`, `value: .places` donne le champ utilisé pour l'affichage et le tri. En C, marquez la colonne triable et passez une fonction qui compare deux lignes.

Pour que votre formulaire serve aussi sans souris, [essayez le focus et les raccourcis](@/docs/guides/keyboard-and-focus.md).
