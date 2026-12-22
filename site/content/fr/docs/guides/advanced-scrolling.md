---
title: Défilement avancé
summary: S'arrêter sur une page ou sur une vue, suivre la vue visible avec un état, des effets qui suivent le défilement, des tailles prises sur la ScrollView, des marges.
order: 112
---
Les outils de défilement de SwiftUI, avec les mêmes noms : `.scroll_target_behavior` choisit où une `ScrollView` s'arrête, `.scroll_position` lie la vue visible à un état, `.scroll_transition` et `.visual_effect` changent le dessin d'une vue selon sa place, et `.container_relative_frame` donne une taille prise sur la `ScrollView`.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Photos", || {
            let current = State::new(Some(0i64));
            let cards = (0..12i64)
                .map(|i| {
                    RoundedRectangle(12.0)
                        .container_relative_frame(ScrollAxes::HORIZONTAL, 3, 1, 8.0)
                        .scroll_transition(|effect, phase| {
                            effect
                                .opacity(1.0 - phase.value.abs() * 0.6)
                                .scale_effect(1.0 - phase.value.abs() * 0.2)
                        })
                        .id(i)
                })
                .collect();
            VStack![
                Text(format!("Photo {}", current.get().unwrap_or(0) + 1)),
                ScrollView![.horizontal; stack(Axis::Horizontal, Some(8.0), cards).scroll_target_layout()]
                    .scroll_target_behavior(ScrollTargetBehavior::ViewAligned)
                    .scroll_position(current)
                    .content_margins(Insets {
                        top: 0.0,
                        leading: 16.0,
                        bottom: 0.0,
                        trailing: 16.0,
                    })
                    .frame_height(160),
            ]
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaState *current;

static void setup(VekaContext *cx, void *user) {
    (void)user;
    current = veka_state_new_int(cx, 0);
}

static void fade(float phase, VekaVisualEffect *effect, void *user) {
    (void)user;
    float away = phase < 0 ? -phase : phase;
    effect->opacity = 1.0f - away * 0.6f;
    effect->scale_x = effect->scale_y = 1.0f - away * 0.2f;
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *cards[12];
    for (int i = 0; i < 12; i++) {
        VekaElement *card = veka_container_relative_frame(veka_rounded_rect(12), VEKA_SCROLL_HORIZONTAL, 3, 1, 8);
        card = veka_scroll_transition(card, 0, fade, NULL);
        cards[i] = veka_id(card, i);
    }
    VekaElement *row = veka_scroll_target_layout(veka_hstack(8, cards, 12));
    VekaElement *scroll = veka_scroll_view(VEKA_SCROLL_HORIZONTAL, row);
    scroll = veka_scroll_target_behavior(scroll, VEKA_SCROLL_TARGET_BEHAVIOR_VIEW_ALIGNED);
    scroll = veka_scroll_position(scroll, current);
    return veka_content_margins(scroll, 0, 16, 0, 16);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Photos", 600, 240, setup, body, NULL);
    return veka_app_run(app);
}
```

## Où la ScrollView s'arrête

Sans réglage, une `ScrollView` s'arrête n'importe où. `.scroll_target_behavior(ScrollTargetBehavior::Paging)` la fait avancer d'une page (sa taille) à chaque geste, avec la molette ou Page suivante. `ScrollTargetBehavior::ViewAligned` l'arrête sur le bord d'une vue : celles du conteneur marqué `.scroll_target_layout()` (une pile, une `LazyHStack`).

L'élan du pavé tactile ne s'arrête plus n'importe où : il finit sur la page ou la vue la plus proche de là où il allait.

## La vue visible, liée à un état

`.scroll_position(state)` relie l'`.id(…)` de la vue au début de la `ScrollView` à un état (`State<Option<i64>>`, ou une autre sorte d'id) dans les deux sens. Défiler change l'état ; changer l'état fait défiler jusqu'à cette vue. Les ids sont ceux des vues de `.scroll_target_layout()`.

## Des effets qui suivent le défilement

`.scroll_transition(|effect, phase| …)` change le dessin d'une vue selon sa place : `phase.value` vaut 0 quand la vue est entière à l'écran, et va vers -1 ou 1 à mesure que le bord la coupe, en haut (ou au début) et en bas (ou à la fin). L'effet peut changer `opacity`, `scale_effect`, `rotation_effect` et `offset`.

`.visual_effect(|effect, proxy| …)` calcule un effet à partir de la place de la vue : `proxy.frame(CoordinateSpace::ScrollView)` donne son cadre dans sa `ScrollView`, pour un effet de parallaxe par exemple. Ces effets ne changent que le dessin : rien ne bouge autour.

## Des tailles prises sur la ScrollView

`.container_relative_frame(ScrollAxes::HORIZONTAL, 3, 1, 8.0)` donne à la vue un tiers de la largeur de la `ScrollView`, avec 8 points entre les parts : trois cartes par écran, quelle que soit la taille de la fenêtre. Sans `ScrollView` autour, c'est la fenêtre qui compte.

## Marges, découpe et visibilité

- `.content_margins(Insets { … })` laisse de l'espace autour du contenu, à l'intérieur de la `ScrollView` : le contenu défile dessous jusqu'aux bords.
- `.scroll_clip_disabled()` laisse dépasser le contenu de la `ScrollView` : une ombre, une carte qui grandit.
- `.on_scroll_visibility_change(0.5, |visible| …)` prévient quand au moins la moitié de la vue entre dans sa `ScrollView`, puis quand elle en sort.

En `.vk` :

```vk
ScrollView(.horizontal) {
    LazyHStack(spacing: 8) {
        ForEach(0..<12) { i in
            RoundedRectangle(cornerRadius: 12)
                .containerRelativeFrame(.horizontal, count: 3, spacing: 8)
                .scrollTransition { content, phase in
                    content
                        .opacity(phase.isIdentity ? 1 : 0.4)
                        .scaleEffect(phase.isIdentity ? 1 : 0.8)
                }
                .id(i)
        }
    }
    .scrollTargetLayout()
}
.scrollTargetBehavior(.viewAligned)
.scrollPosition(id: $current)
.contentMargins(horizontal: 16)
```

`.visualEffect { content, proxy in content.offset(y: proxy.scrollView.minY * -0.5) }` lit le cadre de la vue dans sa `ScrollView` (`proxy.scrollView`), dans la fenêtre (`proxy.frame`) ou dans un espace nommé (`proxy.named.zone`).
