---
title: Naviguer et agir au clavier
summary: Passez d'un champ à l'autre avec Tab et ouvrez la recherche avec un raccourci.
order: 30
---
Donnez deux champs à votre formulaire. Passez du nom au filtre avec Tab, revenez avec Maj+Tab, puis utilisez Ctrl+F sous Windows ou Cmd+F sous macOS pour placer le curseur dans le filtre.

```rust tab
use veka::prelude::*;

fn clavier() -> impl View {
    let nom = State::new(String::new());
    let filtre = State::new(String::new());
    let focus = State::new(None::<i64>);

    VStack![spacing: 12;
        TextField("Nom", nom).focused_equals(focus, 1),
        TextField("Filtrer par heure", filtre).focused_equals(focus, 2),
        Button("Aller au filtre", move || focus.set(Some(2)))
            .keyboard_shortcut(KeyEquivalent::Character('f'), Modifiers::COMMAND),
    ]
    .padding(24)
}
```

```vk tab
view Clavier {
    @State var nom = ""
    @State var filtre = ""
    @State var focus = 0

    VStack(spacing: 12) {
        TextField("Nom", text: $nom).focused($focus, equals: 1)
        TextField("Filtrer par heure", text: $filtre).focused($focus, equals: 2)
        Button("Aller au filtre") { focus = 2 }
            .keyboardShortcut("f", modifiers: .command)
    }
    .padding(24)
}
```

```c tab
#include "veka.h"

typedef struct { VekaState *nom, *filtre, *focus; } Clavier;

static void setup(VekaContext *cx, void *user) {
    Clavier *c = user;
    c->nom = veka_state_new_string(cx, "");
    c->filtre = veka_state_new_string(cx, "");
    c->focus = veka_state_new_int(cx, 0);
}

static void aller_au_filtre(VekaContext *cx, void *user) {
    Clavier *c = user;
    veka_state_set_int(cx, c->focus, 2);
}

static VekaElement *clavier(VekaContext *cx, void *user) {
    (void)cx;
    Clavier *c = user;
    VekaElement *lignes[] = {
        veka_focused(veka_text_field("Nom", c->nom), c->focus, 1),
        veka_focused(veka_text_field("Filtrer par heure", c->filtre), c->focus, 2),
        veka_keyboard_shortcut(veka_button("Aller au filtre", aller_au_filtre, c),
            "f", VEKA_MODIFIER_COMMAND),
    };
    return veka_padding(veka_vstack(12, lignes, 3), 24);
}
```

## Décidez où vont les touches

Le **focus** indique quelle vue reçoit les touches. Ces champs peuvent déjà le prendre. Les modificateurs `focused_equals`, `focused` en `.vk` et `veka_focused` associent chacun des champs à une valeur. Écrire `2` dans cet état demande le focus pour le second champ.

Pour rendre une vue personnalisée accessible avec Tab, ajoutez `.focusable()` en Rust ou en `.vk`, ou enveloppez-la dans `veka_focusable` en C. Son anneau de focus apparaît quand on utilise le clavier, pas après un clic. Pour traiter une touche quand cette vue a le focus, utilisez `on_key_press`, `onKeyPress` ou `veka_on_key_press`. L'exemple `cargo run --example vk -- keyboard` montre des tuiles qui réagissent à Entrée.

## Choisissez où il commence, et comment il se déplace

`default_focus(focus, 1)` (`.defaultFocus($focus, 1)`, `veka_default_focus`) met le focus sur un champ quand la vue apparaît, et chaque fois que sa feuille s'ouvre. Il ne le prend jamais à une vue qui l'a déjà. Sans état, `prefers_default_focus(true)` sur la vue elle-même fait pareil.

`focus_section()` laisse les flèches déplacer le focus entre les vues à l'intérieur, comme dans une grille de cartes, puis vers la section voisine la plus proche. Un champ de texte ou un curseur garde les flèches qu'il utilise. `focus_scope()` forme un groupe où Tab entre par sa vue avec `prefers_default_focus`, et non par la première.

## Ajoutez un raccourci

Un **raccourci** active un bouton depuis la fenêtre. Le modificateur Command correspond à Ctrl sous Windows et à Cmd sous macOS. Gardez le bouton visible pour que l'action reste trouvable à la souris.

La navigation au clavier est disponible. La prise en charge de Narrator et VoiceOver reste à faire. Préparez-la dès maintenant : `.accessibilityLabel("Supprimer")` nomme un bouton qui n'a qu'une icône, et `.accessibilityHint("Place le fichier dans la corbeille")` dit ce qu'il fait quand son nom ne suffit pas. En Rust, ce sont `accessibility_label` et `accessibility_hint`. Pour vérifier votre interface, suivez les [conseils d'accessibilité](@/design/accessibility.md).

Poursuivez avec [l'ouverture animée d'un panneau](@/docs/guides/animation.md).
