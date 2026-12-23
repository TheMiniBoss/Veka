---
title: Tips
summary: Like TipKit, a tip shows a feature to the user, once, according to your rules, and stays closed after a restart.
order: 114
---
TipKit's tips: a `Tip` carries a title, a message, a symbol and buttons. `TipView(tip)` shows it in the page, `.popover_tip(tip)` as a bubble on a view. Once closed or invalidated, it does not come back.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .app_id("com.example.photos")
        .window("Photos", || {
            let favorites = Tip::new("favorites", "Your favorites")
                .message("Mark a photo to find it again.")
                .image("star")
                .after_event("photo.opened", 3);
            let done = favorites.clone();
            VStack![
                TipView(favorites),
                Button("Open a photo", || Tips::donate("photo.opened")),
                Button("Add to favorites", move || {
                    done.invalidate(TipInvalidationReason::ActionPerformed)
                }),
                Button("Share", || {}).popover_tip(Tip::new("share", "Share your photos")),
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
        .title = "Your favorites",
        .message = "Mark a photo to find it again.",
        .image = "star",
        .event = "photo.opened",
        .event_count = 3,
    };
    VekaTip share = { .id = "share", .title = "Share your photos" };
    VekaElement *items[] = {
        veka_tip_view(&favorites),
        veka_button("Open a photo", open_photo, NULL),
        veka_button("Add to favorites", add_favorite, NULL),
        veka_popover_tip(veka_button("Share", NULL, NULL), &share),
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

## When a tip appears

- `.after_event("photo.opened", 3)` waits until `Tips::donate("photo.opened")` has been called three times.
- `.rule(connected)` waits until a value is true. Several rules must all pass.
- `Tips::set_frequency(TipFrequency::Daily)` allows only one new tip per day in the whole app. Those already seen stay, and `.ignores_display_frequency()` exempts one.
- `.max_display_count(3)` removes it after three launches of the app in which it was seen.

## Remove it

The close cross, or a click next to a `popover_tip` bubble, closes it for good. When the user has done what it showed, call `tip.invalidate(TipInvalidationReason::ActionPerformed)`. `tip.status()` says where it stands.

A tip's buttons are added with `.action("learn", "Learn more")`, and `.on_action(|id| …)` receives their name.

## What is kept, and testing

The state of tips is stored with the app's settings, like `AppStorage`: it stays after a restart when the app has an identifier (`App::app_id`). A host (Unreal, Unity) keeps it where it keeps its settings.

To try them: `Tips::reset_datastore()` forgets everything, `Tips::show_all_tips_for_testing()` shows every tip, `Tips::hide_all_tips_for_testing()` hides them.

In `.vk`:

```vk
VStack(spacing: 12) {
    TipView(id: "favorites", title: "Your favorites", message: "Mark a photo to find it again.",
            image: "star", event: "photo.opened", count: 3)
    Button("Open a photo") { donateTipEvent("photo.opened") }
    Button("Add to favorites") { invalidateTip("favorites") }
    Button("Share") { }
        .popoverTip(id: "share", title: "Share your photos")
}
```

A rule on a value is written with an `if` around the tip. `setTipFrequency(.daily)`, `resetTips()` and `showAllTipsForTesting()` also exist.
