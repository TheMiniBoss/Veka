---
title: Tourner, agrandir et maintenir une image
summary: Réagissez aux clics, aux glissements, aux pincements, aux rotations et aux appuis longs.
order: 75
---
Posez deux doigts sur le trackpad, au-dessus du carré : tournez-les, ou écartez-les. Maintenez ensuite le bouton une demi-seconde : le carré revient à sa place.

```rust tab
use veka::prelude::*;

fn photo() -> impl View {
    let angle = State::new(0.0_f32);
    let zoom = State::new(1.0_f32);
    let note = State::new(String::from("Tournez-moi, pincez-moi, maintenez-moi"));

    VStack![spacing: 12;
        Rectangle()
            .fill(Token::Accent)
            .frame(160, 120)
            .scale_effect(zoom.get())
            .rotation_effect(angle.get())
            .gesture(RotateGesture::new().on_changed(move |v| angle.set(v.rotation)))
            .gesture(MagnifyGesture::new().on_changed(move |v| zoom.set(v.magnification)))
            .on_long_press(move || {
                angle.set(0.0);
                zoom.set(1.0);
                note.set("Remis droit".into());
            }),
        Text(note.get()),
    ]
    .padding(40)
}
```

```vk tab
view Photo {
    @State var angle = 0.0
    @State var zoom = 1.0
    @State var note = "Tournez-moi, pincez-moi, maintenez-moi"

    VStack(spacing: 12) {
        Rectangle()
            .fill(.accent)
            .frame(width: 160, height: 120)
            .scaleEffect(zoom)
            .rotationEffect(angle)
            .gesture(RotateGesture().onChanged { v in angle = v.rotation })
            .gesture(MagnifyGesture().onChanged { v in zoom = v.magnification })
            .onLongPressGesture {
                angle = 0
                zoom = 1
                note = "Remis droit"
            }
        Text(note)
    }
    .padding(40)
}
```

```c tab
#include "veka.h"

typedef struct { VekaState *angle, *note; } Photo;

static void setup(VekaContext *cx, void *user) {
    Photo *p = user;
    p->angle = veka_state_new_number(cx, 0);
    p->note = veka_state_new_string(cx, "Tournez-moi, pincez-moi, maintenez-moi");
}

static void turned(VekaContext *cx, float degrees, float x, float y, void *user) {
    (void)x; (void)y;
    Photo *p = user;
    veka_state_set_number(cx, p->angle, degrees);
}

static void held(VekaContext *cx, float x, float y, void *user) {
    (void)x; (void)y;
    Photo *p = user;
    veka_state_set_number(cx, p->angle, 0);
    veka_state_set_string(cx, p->note, "Remis droit");
}

static VekaElement *photo(VekaContext *cx, void *user) {
    Photo *p = user;
    VekaElement *square = veka_frame(veka_rectangle(), 160, 120);
    square = veka_rotation_effect(square, (float)veka_state_get_number(cx, p->angle));
    square = veka_rotate_gesture(square, turned, NULL, p);
    square = veka_long_press_gesture(square, 0.5, 10, held, NULL, VEKA_GESTURE_PRIORITY_NORMAL, p);
    VekaElement *rows[] = { square, veka_text(veka_state_get_string(cx, p->note)) };
    return veka_padding(veka_vstack(12, rows, 2), 40);
}
```

## Choisissez le geste

| Geste | Ce qu'il donne |
| --- | --- |
| `SpatialTapGesture` | Un clic, un double clic (`count`), son endroit et son bouton. |
| `DragGesture` | L'endroit, la distance et la vitesse du pointeur tant qu'il est maintenu. |
| `LongPressGesture` | Un appui qui dure `minimum_duration` secondes sans bouger de plus de `maximum_distance` points. `on_changed` dit si la vue est maintenue, pour le montrer. |
| `MagnifyGesture` | L'échelle d'un pincement, 1 au début. Sous Windows, Ctrl et la molette font pareil. |
| `RotateGesture` | La rotation de deux doigts en degrés, dans le sens des aiguilles d'une montre, comme l'attend `rotation_effect`. |

Quand un clic suffit, `on_tap` (`.onTapGesture`) est plus court, et un lecteur d'écran peut le lancer. `on_long_press` (`.onLongPressGesture`) est la forme courte de l'appui long.

## Mettez-en plusieurs sur une vue

Les mêmes doigts peuvent tourner et agrandir : les deux gestes de l'exemple marchent ensemble. Pour les autres, le premier reconnu l'emporte. Une vue avec `on_tap` et un appui long lance l'un ou l'autre : une fois l'appui long reconnu, relâcher n'est plus un clic.

`simultaneous_gesture` laisse un geste continuer avec les autres. `high_priority_gesture` le fait passer avant ceux des vues à l'intérieur.

## Proposez une autre façon de faire

Tout le monde n'a pas de trackpad, et rien à l'écran n'annonce un appui long. Donnez la même action à un bouton, une ligne de menu ou une touche, comme le demandent les [conseils d'accessibilité](@/design/accessibility.md).

Poursuivez avec [le clavier et le focus](@/docs/guides/keyboard-and-focus.md).
