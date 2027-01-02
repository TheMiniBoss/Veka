---
title: Construire un formulaire
summary: Recueillez un nom, des préférences et un créneau, puis affichez une confirmation.
order: 10
---
Créez un formulaire de réservation. Saisissez un nom, choisissez les options, puis cliquez sur « Réserver » ou appuyez sur Entrée depuis le champ. La vue affiche une confirmation si le nom a été renseigné.

En Rust, remplacez la fonction de vue de votre [première fenêtre](@/docs/start/first-window.md) par `reservation`. En `.vk`, enregistrez `reservation.vk` puis lancez `veka reservation.vk`. En C, reprenez le `main` de [l'exemple C du formulaire](https://github.com/TheMiniBoss/Veka/blob/main/examples/c/sign_up_form.c), avec `Reservation r = {0}` puis passez `setup`, `reservation` et `&r` à `veka_app_add_window`.

```rust tab
use veka::prelude::*;

fn reservation() -> impl View {
    let nom = State::new(String::new());
    let rappel = State::new(false);
    let places = State::new(1.0f64);
    let creneau = State::new(0i64);
    let message = State::new(String::new());
    let reserver = move || {
        message.set(if nom.get().is_empty() {
            "Saisissez un nom.".into()
        } else {
            format!("Réservation pour {}.", nom.get())
        });
    };

    VStack![alignment: Alignment::Leading, spacing: 12;
        Text("Nom"),
        TextField("Ana Martin", nom).frame_width(280),
        Toggle("Recevoir un rappel", rappel),
        Text(format!("Places : {:.0}", places.get())),
        Slider(places, 1.0..=4.0).step(1.0),
        Picker("Créneau", creneau, [(0, "Matin"), (1, "Après-midi")]),
        Button("Réserver", reserver),
        Text(message.get()),
    ]
    .on_submit(reserver)
    .padding(24)
}
```

```vk tab
view Reservation {
    @State var nom = ""
    @State var rappel = false
    @State var places = 1.0
    @State var creneau = 0
    @State var message = ""

    VStack(alignment: .leading, spacing: 12) {
        Text("Nom")
        TextField("Ana Martin", text: $nom).frame(width: 280)
        Toggle("Recevoir un rappel", isOn: $rappel)
        Text("Places : \(places)")
        Slider(value: $places, in: 1.0...4.0, step: 1)
        Picker("Créneau", selection: $creneau) {
            Text("Matin").tag(0)
            Text("Après-midi").tag(1)
        }
        Button("Réserver") {
            message = nom == "" ? "Saisissez un nom." : "Réservation pour \(nom)."
        }
        Text(message)
    }
    .onSubmit {
        message = nom == "" ? "Saisissez un nom." : "Réservation pour \(nom)."
    }
    .padding(24)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

typedef struct {
    VekaState *nom, *rappel, *places, *creneau, *message;
} Reservation;

static void setup(VekaContext *cx, void *user) {
    Reservation *r = user;
    r->nom = veka_state_new_string(cx, "");
    r->rappel = veka_state_new_bool(cx, false);
    r->places = veka_state_new_number(cx, 1);
    r->creneau = veka_state_new_int(cx, 0);
    r->message = veka_state_new_string(cx, "");
}

static void reserver(VekaContext *cx, void *user) {
    Reservation *r = user;
    const char *nom = veka_state_get_string(cx, r->nom);
    char message[256];
    if (*nom) {
        snprintf(message, sizeof message, "Réservation pour %s.", nom);
        veka_state_set_string(cx, r->message, message);
    } else {
        veka_state_set_string(cx, r->message, "Saisissez un nom.");
    }
}

static VekaElement *reservation(VekaContext *cx, void *user) {
    Reservation *r = user;
    const char *options[] = {"Matin", "Après-midi"};
    char places[32];
    snprintf(places, sizeof places, "Places : %.0f", veka_state_get_number(cx, r->places));
    VekaElement *lignes[] = {
        veka_text("Nom"),
        veka_frame(veka_text_field("Ana Martin", r->nom), 280, -1),
        veka_toggle("Recevoir un rappel", r->rappel),
        veka_text(places),
        veka_slider(r->places, 1, 4, 1),
        veka_picker("Créneau", r->creneau, options, 2, VEKA_PICKER_STYLE_SEGMENTED),
        veka_button("Réserver", reserver, r),
        veka_text(veka_state_get_string(cx, r->message)),
    };
    VekaElement *vue = veka_vstack_aligned(12, VEKA_ALIGNMENT_LEADING, lignes, 8);
    return veka_padding(veka_on_submit(vue, reserver, r), 24);
}
```

## Reliez chaque contrôle à sa valeur

1. Placez un libellé visible au-dessus du `TextField`. « Ana Martin » est une indication affichée tant que le champ est vide. Le champ écrit dans `nom`.
2. Reliez `Toggle` à un booléen et `Slider` à un nombre. La glissière avance ici par pas d'une place, de 1 à 4.
3. Reliez `Picker` à l'identifiant du choix. En `.vk`, `.tag(1)` associe « Après-midi » à la valeur `1`. En C, l'état contient l'index dans le tableau des options.
4. Traitez le clic et la validation depuis le champ. L'exemple ne vérifie que la présence du nom et affiche un message local.

Si les créneaux se multiplient, [affichez-les dans une liste ou un tableau](@/docs/guides/lists-and-tables.md).
