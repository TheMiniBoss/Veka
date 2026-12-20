---
title: Annuler et rétablir
summary: L'historique de la fenêtre (UndoManager), withUndo, le menu Édition et ⌘Z / Ctrl+Z.
order: 104
---
Chaque fenêtre de Veka a un historique d'annulation, comme l'`UndoManager` de SwiftUI. Une modification y enregistre l'action qui la défait. ⌘Z et ⌘⇧Z sur Mac, Ctrl+Z et Ctrl+Y sur Windows, ainsi que les lignes du menu Édition, annulent et rétablissent sans code de plus. Le menu affiche le nom de l'étape : « Undo Add ».

Cet exemple ajoute des points à un score, et chaque ajout s'annule.

```rust tab
use veka::prelude::*;

fn score() -> impl View {
    component(|| {
        let points = State::new(0);
        let undo = Environment::undo_manager();
        VStack![spacing: 12;
            Text(format!("{} points", points.get())),
            Button("Ajouter 10", move || points.set_undoable("Add", points.get() + 10)),
            Button(undo.undo_menu_title(), {
                let undo = undo.clone();
                move || {
                    undo.undo();
                }
            })
            .disabled(!undo.can_undo()),
        ]
        .padding(16)
    })
}
```

```vk tab
view Score {
    @State var points = 0
    @Environment(\.undoManager) var undo

    VStack(spacing: 12) {
        Text("\(points) points")
        Button("Ajouter 10") {
            withUndo("Add") { points += 10 }
        }
        Button(undo.undoMenuItemTitle) { undo.undo() }
            .disabled(!undo.canUndo)
    }
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include <stdint.h>
#include "veka.h"

static VekaState *points;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    points = veka_state_new_int(cx, 0);
}

/* Remet l'ancienne valeur, et enregistre de quoi la refaire (Rétablir). */
static void remettre(VekaContext *cx, void *user) {
    int64_t ancien = (int64_t)(intptr_t)user;
    int64_t actuel = veka_state_get_int(cx, points);
    veka_state_set_int(cx, points, ancien);
    veka_undo_register("Add", remettre, (void *)(intptr_t)actuel, NULL);
}

static void ajouter(VekaContext *cx, void *user) {
    (void)user;
    int64_t ancien = veka_state_get_int(cx, points);
    veka_state_set_int(cx, points, ancien + 10);
    veka_undo_register("Add", remettre, (void *)(intptr_t)ancien, NULL);
}

static void annuler(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_undo_undo();
}

static VekaElement *score(VekaContext *cx, void *user) {
    (void)user;
    char texte[32];
    snprintf(texte, sizeof texte, "%lld points", (long long)veka_state_get_int(cx, points));
    VekaElement *vues[] = {
        veka_text(texte),
        veka_button("Ajouter 10", ajouter, NULL),
        veka_disabled(veka_button("Annuler", annuler, NULL), !veka_undo_can_undo(false)),
    };
    return veka_padding(veka_vstack(12, vues, 3), 16);
}

VekaElement *vue_score(void) {
    return veka_view(etats, score, NULL);
}
```

## Enregistrer une modification

- `register("Rename", action)` (Rust), `undo.register("Rename") { … }` (`.vk`) et `veka_undo_register` (C) enregistrent l'action qui défait une modification. Quand Annuler la lance, ce qu'elle enregistre à son tour devient l'étape de Rétablir, et inversement.
- Les raccourcis font ces deux enregistrements pour vous : `state.set_undoable("Add", valeur)` pour un `State`, `shared.update_undoable("Rename", |d| …)` pour un modèle `Shared` (le type doit être `Clone`), et `withUndo("Add") { … }` en `.vk`, qui retient l'ancienne valeur de chaque `@State` et de chaque champ d'objet `@Observable` changé dans la fermeture.
- Une nouvelle modification oublie ce qui pouvait être rétabli.

## Les étapes

- Ce qu'enregistre un même clic ou une même touche forme une seule étape. `group("Move", || …)` (Rust), `undo.group("Move") { … }` (`.vk`) ou `veka_undo_begin_group` / `veka_undo_end_group` (C) regroupent davantage, ou donnent un nom à l'étape.
- `can_undo`, `can_redo`, `undo_action_name` et `undo_menu_title` (en `.vk` : `canUndo`, `canRedo`, `undoActionName`, `undoMenuItemTitle`) décrivent l'historique. Les vues qui les lisent se mettent à jour toutes seules.
- `set_levels_of_undo(n)` garde au plus `n` étapes (aucune limite par défaut), et `remove_all()` les oublie toutes, par exemple après avoir ouvert un autre document.

## Les champs de texte

Comme sur macOS, un champ de texte garde son propre historique tant qu'il a le focus : ⌘Z y annule la frappe petit à petit. Quand il perd le focus, toute sa frappe devient une seule étape de la fenêtre, « Undo Typing ». Un `TextEditor` sous `.window_undo` (le code d'un document) garde le sien.

## Un historique par document

`.undo_manager(UndoManager::new())` donne aux vues qu'il entoure leur propre historique, par exemple un par document. Les actions de ces vues, ⌘Z quand le focus y est et les champs de texte qu'elles contiennent l'utilisent à la place de celui de la fenêtre.
