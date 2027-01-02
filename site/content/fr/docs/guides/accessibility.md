---
title: Accessibilité
summary: VoiceOver et Narrateur, les modificateurs accessibility…, les actions et le contraste renforcé.
order: 105
---
Veka décrit chaque fenêtre aux lecteurs d'écran : VoiceOver sur Mac, Narrateur et NVDA sur Windows. Les boutons, interrupteurs, curseurs, champs de texte, listes, onglets, menus et feuilles disent d'eux-mêmes ce qu'ils sont, leur nom et leur valeur, et se laissent activer, régler ou remplir sans souris. Les modificateurs `accessibility…`, les mêmes que ceux de SwiftUI, complètent ce que Veka ne peut pas deviner.

Cet exemple donne un titre, un nom à un bouton qui n'a qu'un symbole, et une note qui se règle d'un balayage vers le haut ou vers le bas.

```rust tab
use veka::prelude::*;

fn avis() -> impl View {
    component(|| {
        let etoiles = State::new(3);
        VStack![spacing: 12;
            Text("Votre avis").accessibility_add_traits(AccessibilityTraits::IS_HEADER),
            Text(format!("{} étoiles", etoiles.get()))
                .accessibility_label("Note")
                .accessibility_value(format!("{} sur 5", etoiles.get()))
                .accessibility_adjustable_action(move |sens| match sens {
                    AccessibilityAdjustmentDirection::Increment => etoiles.set((etoiles.get() + 1).min(5)),
                    AccessibilityAdjustmentDirection::Decrement => etoiles.set((etoiles.get() - 1).max(0)),
                }),
            Button("×", move || etoiles.set(0)).accessibility_label("Effacer la note"),
        ]
        .padding(16)
    })
}
```

```vk tab
view Avis {
    @State var etoiles = 3

    VStack(spacing: 12) {
        Text("Votre avis").accessibilityAddTraits(.isHeader)
        Text("\(etoiles) étoiles")
            .accessibilityLabel("Note")
            .accessibilityValue("\(etoiles) sur 5")
            .accessibilityAdjustableAction { direction in
                if direction == .increment {
                    etoiles = min(etoiles + 1, 5)
                } else {
                    etoiles = max(etoiles - 1, 0)
                }
            }
        Button("×") { etoiles = 0 }
            .accessibilityLabel("Effacer la note")
    }
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include <stdbool.h>
#include <stdint.h>
#include "veka.h"

static VekaState *etoiles;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    etoiles = veka_state_new_int(cx, 3);
}

static void regler(VekaContext *cx, bool plus, void *user) {
    (void)user;
    int64_t n = veka_state_get_int(cx, etoiles) + (plus ? 1 : -1);
    veka_state_set_int(cx, etoiles, n < 0 ? 0 : n > 5 ? 5 : n);
}

static void effacer(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_int(cx, etoiles, 0);
}

static VekaElement *avis(VekaContext *cx, void *user) {
    (void)user;
    int64_t n = veka_state_get_int(cx, etoiles);
    char texte[32], valeur[32];
    snprintf(texte, sizeof texte, "%lld étoiles", (long long)n);
    snprintf(valeur, sizeof valeur, "%lld sur 5", (long long)n);
    VekaElement *note = veka_accessibility_label(veka_text(texte), "Note");
    note = veka_accessibility_value(note, valeur);
    VekaElement *vues[] = {
        veka_accessibility_add_traits(veka_text("Votre avis"), VEKA_TRAIT_HEADER),
        veka_accessibility_adjustable_action(note, regler, NULL),
        veka_accessibility_label(veka_button("×", effacer, NULL), "Effacer la note"),
    };
    return veka_padding(veka_vstack(12, vues, 3), 16);
}

VekaElement *vue_avis(void) {
    return veka_view(etats, avis, NULL);
}
```

## Nommer et décrire

- `accessibility_label` (`.accessibilityLabel`, `veka_accessibility_label`) remplace ce que dit le lecteur d'écran. Donnez-en un à chaque bouton qui n'a qu'un symbole ou une image.
- `accessibility_value` dit l'état de la vue (« 3 sur 5 »), et `accessibility_hint` ce que fait l'action quand ce n'est pas évident.
- Une image sans nom est ignorée, comme une décoration. `accessibility_hidden(true)` cache aussi une vue qui n'apporte rien à l'écoute.
- `accessibility_identifier` donne un nom stable pour les tests automatisés, que le lecteur d'écran ne dit pas.

## Ce qu'est une vue

- `accessibility_add_traits` et `accessibility_remove_traits` (`.isHeader`, `.isButton`, `.isSelected`, `.isLink`, `.isImage`, `.isToggle`, `.isModal`, `.isSearchField`, `.isStaticText`, `.updatesFrequently`) changent ce que la vue dit être. Un interrupteur à soi prend `.isToggle`, avec `.isSelected` quand il est allumé.
- `accessibility_heading(.h1 … .h6)` en fait un titre d'un niveau donné : VoiceOver passe d'un titre à l'autre avec le rotor.

## Regrouper

`accessibility_element(children:)` fait d'une pile une seule étape de lecture : `.combine` lit les textes de ses vues à la suite (« Ada 10:30 »), `.ignore` ne dit que son propre nom, `.contain` garde ses vues comme des éléments à part. `accessibility_sort_priority` change l'ordre de lecture dans un même conteneur : la plus haute d'abord.

## Agir

- `on_tap` (`.onTapGesture`) sur un élément est ce que lance l'appui du lecteur d'écran (VO+Espace) : un contrôle à soi ne demande rien de plus. Ce qui ne prend qu'une touche ou un glissement demande une action ci-dessous.
- `accessibility_action(named:)` ajoute une action au menu des actions du lecteur d'écran (« Supprimer »), utile pour ce qui demande un geste ou un survol.
- `accessibility_adjustable_action` rend la vue réglable comme un curseur : la fermeture reçoit `.increment` ou `.decrement`.
- `accessibility_focused($binding)` suit le focus du lecteur d'écran, et le déplace quand on change la valeur.

## Dire ce qui change

`announce("3 résultats")` (pareil en `.vk`, `veka_announce` en C) fait dire au lecteur d'écran ce qui a changé ailleurs que là où se trouve la personne : une recherche finie, un fichier enregistré. Rien ne s'affiche. `announce_with("Non enregistré", AnnouncementPriority::High)`, ou `announce("Non enregistré", priority: .high)` en `.vk`, coupe ce qu'il est en train de dire : gardez-le pour les erreurs.

## Les réglages d'affichage

`Environment` donne `increase_contrast` (« Augmenter le contraste » sur Mac, le contraste élevé de Windows) et `differentiate_without_color`. Veka les met à jour quand l'utilisateur les change.

## Dans une application hôte

Une vue Veka posée dans une fenêtre d'une autre application (Unreal, un moteur de jeu) se décrit aussi. `veka_host_set_native_window` donne à Veka la fenêtre native et la place de la vue. Sur Windows, l'application passe `WM_GETOBJECT` à `veka_host_handle_wm_getobject`. `veka_host_accessibility_nodes` donne l'arbre à une application qui a son propre système d'accessibilité.
