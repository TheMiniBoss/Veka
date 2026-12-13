---
title: Alertes et confirmations
summary: .alert, .confirmationDialog et le rôle des boutons (Cancel, Destructive).
order: 100
---
Veka reprend les alertes de SwiftUI : `.alert` pose une question ou annonce un résultat au-dessus de la fenêtre, et `.confirmationDialog` demande de confirmer une action, ses boutons les uns sous les autres. Les deux s'ouvrent quand un état booléen passe à vrai, et le remettent à faux en se fermant. Veka les dessine lui-même, dans le style des contrôles (Abstract Waves ou classique), sur macOS comme sur Windows.

Cet exemple vide une corbeille après confirmation, puis le dit.

```rust tab
use veka::prelude::*;

fn corbeille() -> impl View {
    component(|| {
        let demande = State::new(false);
        let videe = State::new(false);
        let fichiers = State::new(12i64);
        VStack![spacing: 12;
            Text(format!("{} fichiers", fichiers.get())),
            Button("Vider la corbeille…", move || demande.set(true)).role(ButtonRole::Destructive),
        ]
        .padding(16)
        .confirmation_dialog(
            "Vider la corbeille ?",
            true,
            demande,
            vec![
                AlertAction::destructive("Vider", move || {
                    fichiers.set(0);
                    videe.set(true);
                }),
                AlertAction::cancel("Annuler"),
            ],
            Some("Cette action est définitive."),
        )
        .alert("Corbeille vidée", videe, vec![], None)
    })
}
```

```vk tab
view Corbeille {
    @State var demande = false
    @State var videe = false
    @State var fichiers = 12

    VStack(spacing: 12) {
        Text("\(fichiers) fichiers")
        Button("Vider la corbeille…", role: .destructive) { demande = true }
    }
    .padding(16)
    .confirmationDialog("Vider la corbeille ?", isPresented: $demande, titleVisibility: .visible, message: "Cette action est définitive.") {
        Button("Vider", role: .destructive) {
            fichiers = 0
            videe = true
        }
        Button("Annuler", role: .cancel) {}
    }
    .alert("Corbeille vidée", isPresented: $videe) {
        Button("OK") {}
    }
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaState *demande, *videe, *fichiers;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    demande = veka_state_new_bool(cx, false);
    videe = veka_state_new_bool(cx, false);
    fichiers = veka_state_new_int(cx, 12);
}

static void ouvrir(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_bool(cx, demande, true);
}

static void vider(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_int(cx, fichiers, 0);
    veka_state_set_bool(cx, videe, true);
}

static VekaElement *corbeille(VekaContext *cx, void *user) {
    (void)user;
    char titre[32];
    snprintf(titre, sizeof titre, "%lld fichiers", (long long)veka_state_get_int(cx, fichiers));
    VekaElement *vues[] = {
        veka_text(titre),
        veka_button_role(veka_button("Vider la corbeille…", ouvrir, NULL), VEKA_BUTTON_ROLE_DESTRUCTIVE),
    };
    VekaElement *choix[] = {
        veka_button_role(veka_button("Vider", vider, NULL), VEKA_BUTTON_ROLE_DESTRUCTIVE),
        veka_button_role(veka_button("Annuler", NULL, NULL), VEKA_BUTTON_ROLE_CANCEL),
    };
    VekaElement *vue = veka_padding(veka_vstack(12, vues, 2), 16);
    vue = veka_confirmation_dialog(vue, "Vider la corbeille ?", true, demande, choix, 2,
                                   "Cette action est définitive.");
    return veka_alert(vue, "Corbeille vidée", videe, NULL, 0, NULL);
}

VekaElement *vue_corbeille(void) {
    return veka_view(etats, corbeille, NULL);
}
```

## Les boutons

- Un clic sur un bouton ferme l'alerte (l'état repasse à faux), puis lance son action. Une alerte sans bouton en montre un, « OK ».
- Le rôle d'un bouton dit ce qu'il fait : `ButtonRole::Cancel` (`role: .cancel` en `.vk`, `VEKA_BUTTON_ROLE_CANCEL` en C) ferme sans rien faire, `ButtonRole::Destructive` (`role: .destructive`) supprime ou perd quelque chose et se dessine en rouge. `.role(…)` marche aussi sur un bouton hors d'une alerte.
- Entrée lance le bouton par défaut : le premier sans rôle, dessiné plein. Un bouton destructif n'est jamais celui par défaut, pour qu'on ne supprime pas en tapant Entrée. Échap lance le bouton `Cancel`.
- Dans une alerte, deux boutons vont côte à côte, et trois ou plus les uns sous les autres. Dans un dialogue de confirmation, ils sont toujours les uns sous les autres, et le bouton `Cancel` va en dernier.

## Titre et message

- `message` (`Some("…")` en Rust, `message: "…"` en `.vk`, une chaîne ou `NULL` en C) s'affiche sous le titre, plus petit.
- Le titre d'un dialogue de confirmation peut être caché : `false` en deuxième argument de `confirmation_dialog`, `titleVisibility: .hidden` en `.vk`.

## En Rust

- `AlertAction::new("Titre", action)`, `AlertAction::destructive("Titre", action)` et `AlertAction::cancel("Titre")` créent les boutons. `AlertAction::from_element(&bouton)` en lit un depuis un `Button` avec son `.role(…)`.
- Le contenu d'une alerte fermée reste dans l'arbre, à taille nulle, comme celui d'une `.sheet` : ses états sont gardés d'une ouverture à l'autre.
