---
title: Advanced scrolling
summary: Stop on a page or on a view, follow the visible view with a state, effects that follow scrolling, sizes taken from the ScrollView, margins.
order: 112
---
SwiftUI's scrolling tools, with the same names: `.scroll_target_behavior` chooses where a `ScrollView` stops, `.scroll_position` binds the visible view to a state, `.scroll_transition` and `.visual_effect` change how a view is drawn according to its place, and `.container_relative_frame` gives a size taken from the `ScrollView`.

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

## Where the ScrollView stops

Without a setting, a `ScrollView` stops anywhere. `.scroll_target_behavior(ScrollTargetBehavior::Paging)` moves it forward one page (its size) per gesture, with the wheel or Page Down. `ScrollTargetBehavior::ViewAligned` stops it on the edge of a view: those of the container marked `.scroll_target_layout()` (a stack, a `LazyHStack`).

The momentum of the trackpad no longer stops anywhere: it ends on the page or view nearest to where it was going.

## The visible view, bound to a state

`.scroll_position(state)` binds the `.id(…)` of the view at the start of the `ScrollView` to a state (`State<Option<i64>>`, or another kind of id) both ways. Scrolling changes the state; changing the state scrolls to that view. The ids are those of the views of `.scroll_target_layout()`.

## Effects that follow scrolling

`.scroll_transition(|effect, phase| …)` changes how a view is drawn according to its place: `phase.value` is 0 when the view is fully on screen, and goes toward -1 or 1 as the edge cuts it, at the top (or the start) and the bottom (or the end). The effect can change `opacity`, `scale_effect`, `rotation_effect` and `offset`.

`.visual_effect(|effect, proxy| …)` computes an effect from the place of the view: `proxy.frame(CoordinateSpace::ScrollView)` gives its frame in its `ScrollView`, for a parallax effect for instance. These effects only change the drawing: nothing moves around.

## Sizes taken from the ScrollView

`.container_relative_frame(ScrollAxes::HORIZONTAL, 3, 1, 8.0)` gives the view a third of the width of the `ScrollView`, with 8 points between the parts: three cards per screen, whatever the size of the window. Without a `ScrollView` around it, the window counts.

## Margins, clipping and visibility

- `.content_margins(Insets { … })` leaves space around the content, inside the `ScrollView`: the content scrolls underneath up to the edges.
- `.scroll_clip_disabled()` lets the content stick out of the `ScrollView`: a shadow, a card that grows.
- `.on_scroll_visibility_change(0.5, |visible| …)` tells you when at least half of the view enters its `ScrollView`, then when it leaves it.

In `.vk`:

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

`.visualEffect { content, proxy in content.offset(y: proxy.scrollView.minY * -0.5) }` reads the frame of the view in its `ScrollView` (`proxy.scrollView`), in the window (`proxy.frame`) or in a named space (`proxy.named.zone`).
