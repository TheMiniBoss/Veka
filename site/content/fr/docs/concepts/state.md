---
title: Garder une valeur et la relier à un contrôle
summary: Faites réagir un libellé à la valeur d'un interrupteur.
order: 20
---
Ajoutez un interrupteur qui choisit si les notifications sont actives. Le libellé lit la valeur de l'interrupteur et se met à jour quand vous cliquez.

```rust tab
use veka::prelude::*;

fn notifications() -> impl View {
    let actives = State::new(false);
    VStack![spacing: 12;
        Toggle("Notifications", actives),
        Text(if actives.get() { "Activées" } else { "Désactivées" }),
    ]
    .padding(16)
}
```

```vk tab
view Notifications {
    @State var actives = false

    VStack(spacing: 12) {
        Toggle("Notifications", isOn: $actives)
        Text(actives ? "Activées" : "Désactivées")
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static void setup(VekaContext *cx, void *user) {
    VekaState **actives = user;
    *actives = veka_state_new_bool(cx, false);
}

static VekaElement *notifications(VekaContext *cx, void *user) {
    VekaState *actives = *(VekaState **)user;
    VekaElement *lignes[] = {
        veka_toggle("Notifications", actives),
        veka_text(veka_state_get_bool(cx, actives) ? "Activées" : "Désactivées"),
    };
    return veka_padding(veka_vstack(12, lignes, 2), 16);
}
```

## Distinguez la valeur et la liaison

1. **Gardez la valeur dans la vue.** `State::new(false)` en Rust et `@State var actives = false` en `.vk` donnent une valeur initiale. Veka la conserve quand la vue est recalculée. En C, déclarez les états dans `setup` dans un ordre stable. Passez `setup`, `notifications` et l'adresse d'une variable `VekaState *actives = NULL` à `veka_app_add_window` pour faire le lien entre les deux fonctions.
2. **Lisez la valeur quand vous affichez du texte.** Utilisez `actives.get()` en Rust, `actives` en `.vk` ou `veka_state_get_bool` en C.
3. **Donnez une liaison au contrôle.** Une liaison permet au contrôle de lire *et* d'écrire la même valeur. En `.vk`, le préfixe `$` forme la liaison. En Rust, `Toggle` accepte directement le `State<bool>` et le convertit en `Bind<bool>`. En C, passez le `VekaState *` à `veka_toggle`.

Déclarez les états Rust dans le même ordre à chaque construction de la vue. Si une branche conditionnelle a son propre état, placez-le dans un composant créé avec `component`.

La structure et l'état sont en place. [Choisissez la couleur et le matériau de vos vues](@/docs/concepts/materials-and-colors.md).
