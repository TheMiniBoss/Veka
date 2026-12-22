---
title: Bulles d'aide
summary: Comme TipKit, une bulle montre une fonction à l'utilisateur, une fois, selon vos règles, et reste fermée après un redémarrage.
order: 114
---
Les bulles d'aide de TipKit : un `Tip` porte un titre, un message, un symbole et des boutons. `TipView(tip)` le montre dans la page, `.popover_tip(tip)` en bulle sur une vue. Une fois fermé ou invalidé, il ne revient pas.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .app_id("com.example.photos")
        .window("Photos", || {
            let favorites = Tip::new("favorites", "Vos favoris")
                .message("Marquez une photo pour la retrouver.")
                .image("star")
                .after_event("photo.opened", 3);
            let done = favorites.clone();
            VStack![
                TipView(favorites),
                Button("Ouvrir une photo", || Tips::donate("photo.opened")),
                Button("Ajouter aux favoris", move || {
                    done.invalidate(TipInvalidationReason::ActionPerformed)
                }),
                Button("Partager", || {}).popover_tip(Tip::new("share", "Partagez vos photos")),
            ]
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static void open_photo(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_tip_donate("photo.opened");
}

static void add_favorite(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_tip_invalidate("favorites", VEKA_TIP_INVALIDATION_REASON_ACTION_PERFORMED);
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaTip favorites = {
        .id = "favorites",
        .title = "Vos favoris",
        .message = "Marquez une photo pour la retrouver.",
        .image = "star",
        .event = "photo.opened",
        .event_count = 3,
    };
    VekaTip share = { .id = "share", .title = "Partagez vos photos" };
    VekaElement *items[] = {
        veka_tip_view(&favorites),
        veka_button("Ouvrir une photo", open_photo, NULL),
        veka_button("Ajouter aux favoris", add_favorite, NULL),
        veka_popover_tip(veka_button("Partager", NULL, NULL), &share),
    };
    return veka_vstack(12, items, 4);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_set_id("com.example.photos");
    veka_app_add_window(app, "Photos", 400, 300, NULL, body, NULL);
    return veka_app_run(app);
}
```

## Quand une bulle apparaît

- `.after_event("photo.opened", 3)` attend que `Tips::donate("photo.opened")` ait été appelé trois fois.
- `.rule(connecte)` attend qu'une valeur soit vraie. Plusieurs règles doivent toutes passer.
- `Tips::set_frequency(TipFrequency::Daily)` n'autorise qu'une nouvelle bulle par jour dans toute l'app. Celles déjà vues restent, et `.ignores_display_frequency()` en exempte une.
- `.max_display_count(3)` la retire après trois lancements de l'app où elle a été vue.

## La retirer

La croix, ou un clic à côté d'une bulle en `popover_tip`, la ferme pour de bon. Quand l'utilisateur a fait ce qu'elle montrait, appelez `tip.invalidate(TipInvalidationReason::ActionPerformed)`. `tip.status()` dit où elle en est.

Les boutons d'une bulle s'ajoutent avec `.action("learn", "En savoir plus")`, et `.on_action(|id| …)` reçoit leur nom.

## Ce qui est gardé, et les essais

L'état des bulles est rangé avec les réglages de l'app, comme `AppStorage` : il reste après un redémarrage quand l'app a un identifiant (`App::app_id`). Un hôte (Unreal, Unity) le garde là où il garde ses réglages.

Pour essayer : `Tips::reset_datastore()` oublie tout, `Tips::show_all_tips_for_testing()` montre toutes les bulles, `Tips::hide_all_tips_for_testing()` les cache.

En `.vk` :

```vk
VStack(spacing: 12) {
    TipView(id: "favorites", title: "Vos favoris", message: "Marquez une photo pour la retrouver.",
            image: "star", event: "photo.opened", count: 3)
    Button("Ouvrir une photo") { donateTipEvent("photo.opened") }
    Button("Ajouter aux favoris") { invalidateTip("favorites") }
    Button("Partager") { }
        .popoverTip(id: "share", title: "Partagez vos photos")
}
```

Une règle sur une valeur s'écrit avec un `if` autour de la bulle. `setTipFrequency(.daily)`, `resetTips()` et `showAllTipsForTesting()` existent aussi.
