---
title: Animer l'ouverture d'un panneau
summary: Utilisez un ressort et une transition, puis essayez une séquence sur une ligne de temps.
order: 40
---
Ajoutez un bouton qui révèle les détails d'un créneau. Le panneau apparaît et disparaît en fondu. Le changement de disposition utilise un ressort.

```rust tab
use veka::prelude::*;

fn details() -> impl View {
    let ouvert = State::new(false);
    let mut lignes = vec![Button("Afficher ou masquer", move || {
        with_animation(Animation::spring(0.5, 0.7), || ouvert.toggle());
    })
    .id(1)];
    if ouvert.get() {
        lignes.push(
            Text("14 h · 3 places").padding(12).id(2).transition(Transition::opacity()),
        );
    }
    stack(Axis::Vertical, Some(12.0), lignes).padding(24)
}
```

```vk tab
view Details {
    @State var ouvert = false

    VStack(spacing: 12) {
        Button("Afficher ou masquer") {
            withAnimation(.spring(0.5, 0.7)) { ouvert.toggle() }
        }
        .id(1)
        if ouvert {
            Text("14 h · 3 places").padding(12).id(2).transition(.opacity)
        }
    }
    .padding(24)
}
```

```c tab
#include "veka.h"

static void setup(VekaContext *cx, void *user) {
    *(VekaState **)user = veka_state_new_bool(cx, false);
}

static void basculer(VekaContext *cx, void *user) {
    VekaState *ouvert = *(VekaState **)user;
    veka_state_set_bool(cx, ouvert, !veka_state_get_bool(cx, ouvert));
}

static void animer(VekaContext *cx, void *user) {
    veka_with_animation(cx, veka_animation_spring(0.5f, 0.7f), basculer, user);
}

static VekaElement *details(VekaContext *cx, void *user) {
    VekaElement *lignes[2] = {veka_id(veka_button("Afficher ou masquer", animer, user), 1)};
    size_t n = 1;
    if (veka_state_get_bool(cx, *(VekaState **)user)) {
        VekaElement *panneau = veka_padding(veka_text("14 h · 3 places"), 12);
        lignes[n++] = veka_transition(veka_id(panneau, 2), veka_transition_opacity());
    }
    return veka_padding(veka_vstack(12, lignes, n), 24);
}
```

En C, passez l'adresse d'une variable `VekaState *ouvert = NULL` comme donnée partagée de `setup` et de `details`.

## Animez la modification de l'état

1. Placez la mutation dans `withAnimation`, `with_animation` ou `veka_with_animation`. Le premier réglage donne la période du ressort sans amortissement (0,5 seconde). Le second donne la fraction d'amortissement (0,7). Rapprochez l'amortissement de 1 pour atténuer le rebond.
2. Placez la transition sur le panneau conditionnel. Elle règle son entrée et sa sortie. Gardez le même identifiant pour le bouton avant et après le changement.

## Jouez une séquence à des instants précis

Une **ligne de temps** (timeline) contient des pistes nommées. Chaque piste donne une valeur à des instants choisis, appelés images clés. Par exemple, la piste d'échelle de `Pulsation` dans `anima.vk` démarre à 1, atteint 1,35 à 0,15 seconde et revient à 1 à 0,5 seconde. Veka calcule les valeurs intermédiaires.

Quand « Réduire les animations » est activé, une timeline qui se termine passe directement à sa fin et ses événements se déclenchent quand même. Une timeline en boucle reste immobile. Elle s'arrête aussi tant que sa fenêtre n'est pas au premier plan, puis reprend là où elle s'était arrêtée.

Lancez `cargo run --example vk -- anima` et essayez le bouton « Pause » à côté de la pastille rose. Le même exemple existe en Rust (`cargo run --example anima`) et dans la cible CMake `anima`. Consultez aussi les [conseils sur le mouvement](@/design/motion.md).

Ensuite, [personnalisez les couleurs du panneau](@/docs/guides/themes-and-dark-mode.md).
