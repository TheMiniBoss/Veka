---
title: Partager des données entre vues
summary: Un modèle lu par plusieurs vues, des valeurs d'environnement à soi et des préférences qui remontent vers les parents.
order: 98
---
Un `State` appartient à la vue qui l'a créé. Quand une donnée vit en dehors des vues (créée dans `main`, ou remplie par un jeu), quand elle est lue loin dans l'arbre, ou quand un enfant doit renseigner son parent, Veka reprend les outils de SwiftUI : un modèle partagé (`Shared`, `@Observable` en `.vk`), des valeurs d'environnement à soi (`EnvironmentKey`) et des préférences (`PreferenceKey`).

Cet exemple montre un document partagé par deux vues. Seules les vues qui lisent le document sont réévaluées quand il change.

```rust tab
use veka::prelude::*;

#[derive(Clone)]
struct Document {
    titre: String,
    pages: u32,
}

fn titre() -> Element {
    component(|| {
        let doc = Environment::object::<Document>().expect("un Document au-dessus");
        Text(doc.with(|d| d.titre.clone()))
    })
}

fn pages() -> Element {
    component(|| {
        let doc = Environment::object::<Document>().expect("un Document au-dessus");
        Text(format!("{} pages", doc.with(|d| d.pages)))
    })
}

fn editeur(doc: Shared<Document>) -> impl View {
    let d = doc.clone();
    VStack![spacing: 8;
        titre(),
        pages(),
        Button("Ajouter une page", move || d.update(|d| d.pages += 1)),
    ]
    .environment_object(doc)
    .padding(16)
}
```

```vk tab
@Observable class Document {
    var titre = "Notes"
    var pages = 1
}

view Titre {
    @Environment(Document.self) var doc

    Text(doc.titre)
}

view Pages {
    @Environment(Document.self) var doc

    Text("\(doc.pages) pages")
}

view Editeur {
    @State var doc = Document()

    VStack(spacing: 8) {
        Titre()
        Pages()
        Button("Ajouter une page") {
            doc.pages += 1
        }
    }
    .environment(doc)
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

typedef struct {
    VekaShared *suivi;
    int pages;
} Document;

static VekaElement *pages(VekaContext *cx, void *user) {
    (void)cx;
    Document *doc = user;
    veka_shared_read(doc->suivi);
    char texte[32];
    snprintf(texte, sizeof texte, "%d pages", doc->pages);
    return veka_text(texte);
}

static void ajouter(VekaContext *cx, void *user) {
    (void)cx;
    Document *doc = user;
    doc->pages += 1;
    veka_shared_changed(doc->suivi);
}

static VekaElement *editeur(VekaContext *cx, void *user) {
    (void)cx;
    VekaElement *vues[] = {
        veka_view(NULL, pages, user),
        veka_button("Ajouter une page", ajouter, user),
    };
    return veka_padding(veka_vstack(8, vues, 2), 16);
}
```

## Un modèle partagé

- En Rust, `Shared::new(valeur)` crée un modèle n'importe où. `doc.with(|d| …)` ou `doc.get()` le lisent, `doc.update(|d| …)` ou `doc.set(…)` le modifient. Cloner un `Shared` donne une autre poignée vers la même valeur.
- Veka note les vues qui lisent le modèle pendant leur évaluation, et ne réévalue qu'elles quand il change. En Rust, tout le modèle compte comme une seule valeur : on découpe un gros modèle en plusieurs `Shared`.
- En `.vk`, une `@Observable class` décrit le modèle. `Document(titre: "Plan")` crée un objet, `doc.pages += 1` le modifie dans une action, et le suivi se fait champ par champ : changer `pages` ne réévalue pas une vue qui ne lit que `titre`.
- En C, les données restent dans vos structures. `veka_shared_new` crée le suivi, `veka_shared_read` (ou `veka_shared_read_key` pour un champ) note la vue qui lit, et `veka_shared_changed` (ou `veka_shared_changed_key`) réévalue celles qui ont lu. `veka_view` crée une vue évaluée seule, comme `component` en Rust.

## Depuis un autre fil

`doc.remote()` donne une poignée que d'autres fils peuvent garder. `remote.update(|d| d.pages += 1)` ou `remote.set(…)` fait le changement sur le fil principal, tout de suite après, et les vues qui lisent le modèle suivent. Pour le reste, `run_on_main_thread(|| …)` y exécute une fonction. En C, c'est `veka_run_on_main_thread(f, user)`.

## L'environnement

- `.environment_object(doc)` (en `.vk`, `.environment(doc)`) met un modèle dans l'environnement du sous-arbre, et `Environment::object::<Document>()` (en `.vk`, `@Environment(Document.self) var doc`) le retrouve dans une vue, sans le passer à chaque niveau.
- Pour une valeur à soi, on déclare une clé avec le trait `EnvironmentKey` et sa valeur par défaut, puis on écrit `.environment::<Compact>(true)` et `Environment::get::<Compact>()`. En C, `veka_environment_number` et `veka_environment_pointer` posent une valeur sous un nom, et `veka_environment_get_number` et `veka_environment_get_pointer` la relisent.

## Les préférences

Une préférence remonte des enfants vers les parents, comme `PreferenceKey` dans SwiftUI : la clé donne une valeur par défaut et la façon de combiner les valeurs du sous-arbre (`reduce`).

- `.preference::<Cle>(valeur)` donne la valeur d'une vue et de tout ce qu'elle contient.
- `.on_preference_change::<Cle>(|v| …)` est appelé avec la valeur combinée quand elle est connue, puis à chaque changement.
- `.overlay_preference_value::<Cle>(|v| …)` et `.background_preference_value` dessinent une vue à partir de cette valeur, par-dessus ou derrière.

En `.vk`, une préférence a un nom et garde la dernière valeur donnée : `.preference("titre", "Réglages")`, `.onPreferenceChange("titre") { t in … }` et `.overlayPreferenceValue("titre") { t in … }`. En C, `veka_preference` donne un nombre, et `veka_on_preference_change` les combine par somme, maximum, minimum, premier ou dernier.
