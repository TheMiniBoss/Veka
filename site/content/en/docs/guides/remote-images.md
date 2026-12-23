---
title: Remote images
summary: AsyncImage downloads an image through the system, shows a spinner while waiting, keeps it in memory and shares it between the views of the same address.
order: 113
---
`AsyncImage`, as in SwiftUI: an image downloaded from a web address, with a spinner until it is there. The download goes through the system (`NSURLSession` on macOS, WinHTTP on Windows): the user's proxies, certificates and VPN apply as in their other apps.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Avatars", || {
            VStack![
                // The image at its size, a spinner while waiting.
                AsyncImage("https://example.com/logo@2x.png").scale(2.0),
                // Fitted in 120 points, a gray square while waiting, fading in on arrival.
                AsyncImage("https://example.com/photo.jpg")
                    .content(|image| image.resizable().scaled_to_fit())
                    .placeholder(RoundedRectangle(8.0).fill(Color::rgb(0.85, 0.85, 0.85)))
                    .animation(Animation::default())
                    .into_element()
                    .frame(120, 120),
                // Each phase by hand.
                AsyncImage("https://example.com/avatar.png").phases(|phase| match phase {
                    AsyncImagePhase::Empty => ProgressView(),
                    AsyncImagePhase::Success(image) => image.clone().resizable().frame(48, 48),
                    AsyncImagePhase::Failure(error) => Text(format!("Unavailable: {error}")),
                }),
            ]
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaElement *avatar(VekaAsyncImagePhase phase, VekaElement *image, const char *error, void *user) {
    (void)error;
    (void)user;
    switch (phase) {
    case VEKA_ASYNC_IMAGE_PHASE_SUCCESS:
        return veka_frame(veka_modifier(image, "resizable", NULL, 0), 48, 48);
    case VEKA_ASYNC_IMAGE_PHASE_FAILURE:
        return veka_text("Unavailable");
    default:
        return veka_progress_view(NULL, -1, 1);
    }
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *items[] = {
        veka_async_image("https://example.com/logo@2x.png", 2),
        veka_async_image_phases("https://example.com/avatar.png", 1, true, veka_animation_ease_in_out(0.3f),
                                avatar, NULL),
    };
    return veka_vstack(12, items, 2);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Avatars", 400, 300, NULL, body, NULL);
    return veka_app_run(app);
}
```

## The three forms

- `AsyncImage(url)` shows a spinner, then the image at its size. `.scale(2.0)` says that a point is two pixels: an image made for a Retina screen keeps the size of its 1x version.
- `.content(|image| …)` makes a view from the loaded image (`image.resizable().scaled_to_fit()`), and `.placeholder(…)` replaces the spinner. The placeholder stays on screen if the image could not be loaded.
- `.phases(|phase| …)` draws each phase: `AsyncImagePhase::Empty` while it loads, `Success(image)` when it is there, `Failure(error)` with the reason ("HTTP 404", no network, a file that is not an image).

`.animation(Animation::default())` animates the arrival: the image fades in. With `.phases`, give the image its own `.transition(…)`.

## Memory and sharing

Loaded images stay in memory, 64 MB at most to start with (`set_image_cache_limit` changes this size). Beyond that, those shown the longest ago are forgotten. Two views of the same address make a single download, and a view that comes back shows the image at once.

`reload_image(url)` forgets an image (or a failure): the views that show it download it again. `clear_image_cache()` forgets them all. `prefetch_image(url)` starts a download before the view appears.

PNG and JPEG are read. `https://`, `http://` and `file://` addresses work.

## In a game engine

A host (Unreal, Unity) can download by itself, with its own network: `veka_set_image_fetcher(fetch, user)` receives each request, and `veka_image_request_finish(request, data, len)` or `veka_image_request_fail(request, error)` answers it, from any thread. In Rust, these are `set_image_fetcher` and `ImageRequest::finish`.

In `.vk`:

```vk
VStack {
    AsyncImage(url: "https://example.com/logo@2x.png", scale: 2)
    AsyncImage(url: "https://example.com/photo.jpg", animated: true) { phase in
        if phase.isSuccess {
            Image(phase.image, scale: phase.scale).resizable().scaledToFit()
        } else if phase.isFailure {
            Text("Unavailable: \(phase.error)")
        } else {
            ProgressView()
        }
    }
    .frame(width: 120, height: 120)
}
```
