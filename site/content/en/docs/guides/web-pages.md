---
title: Web pages
summary: WebView shows a web page and WebBrowser adds a bar to it. Cookies are kept from one launch to the next, and people can add browser extensions such as an ad blocker.
order: 118
---
`WebView` shows a web page inside your interface. `WebBrowser` is the same page under a bar with Back, Forward, Reload, the address, and the browser extensions. The browser engine of the system draws the pages: WebView2 (Edge) on Windows, WebKit (Safari) on macOS. Your app ships no browser.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .app_id("com.example.pages")
        .window("Pages", || {
            // One page for the life of the window, in a profile of its own.
            let page = State::new_with(|| WebPage::with_profile(WebProfile::named("Work"))).get();
            let first = page.clone();
            WebBrowser(&page)
                .into_element()
                .on_appear(move || first.load("https://veka.dev"))
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    return veka_web_browser(user, NULL, true);
}

int main(void) {
    VekaWebPage *page = veka_web_page_new("Work");
    veka_web_page_load(page, "https://veka.dev");
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Pages", 1000, 700, NULL, body, page);
    int code = veka_app_run(app);
    veka_web_page_free(page);
    return code;
}
```

In `.vk`, `url` is a text, or a state that follows the links people click:

```vk
view Pages {
    @State var address = "https://veka.dev"

    VStack {
        WebView(url: "https://example.com", profile: "Work")
        WebBrowser(url: $address, private: true, search: "https://s.example/?q=%s", extensions: false)
    }
}
```

## Drive a page

`WebPage` is the page itself: keep it in a `State`, and give it to one view at a time.

- `load`, `load_html`, `reload`, `stop`, `go_back` and `go_forward` move it. `load("veka.dev")` adds `https://`.
- `url`, `title`, `is_loading`, `can_go_back` and `can_go_forward` tell where it is. A view that reads them is drawn again when they change.
- `call_javascript("document.title", |result| …)` gives the value of a script, in JSON.
- `on_navigate(|url| …)` is asked before each change of page: answer `false` to stop it. `on_new_window` gets the links that ask for a window of their own; without it, they open in the same page.

`WebBrowser(&page).search_engine("https://…?q=%s")` chooses where the words typed in the bar are searched, and `.extensions(false)` hides the button of the extensions.

## Cookies and profiles

Cookies, storage and the cache are kept in the data folder of the app, so people stay signed in from one launch to the next. Give your app an id: it names that folder.

- `WebProfile::default()` is the app's own profile.
- `WebProfile::named("Work")` is another one: two profiles share neither their cookies nor their extensions.
- `WebProfile::private()` forgets everything once its pages are closed, and has no extensions.
- `profile.clear_data()` forgets the cookies, the storage and the cache. The extensions stay.

## Extensions and ad blockers

In the bar, the puzzle button adds an extension, turns it on or off, and removes it. An extension is a folder with its `manifest.json`, a `.zip` or a `.crx` downloaded from its author. Veka keeps a copy in the profile. From code: `profile.add_extension(path)`, `set_extension_enabled`, `remove_extension` and `extensions`.

For ads, [uBlock Origin Lite](https://github.com/uBlockOrigin/uBOL-home/releases) works on Windows. Take its Chromium version. Veka includes no extension: each one comes from its author, under its own license. The **Add to Chrome** button of the Chrome Web Store does not work in an app.

## Limits

- The page stands under Veka's own drawing. Menus, sheets and panels pass over it, and glass and Abstract Waves bend it and take its colors. With several pages in a window, they bend the largest one.
- In a game engine (Unreal, Unity), there is no browser engine, and the view says so.
- On Windows, pages need Direct3D 12 and the WebView2 Runtime, which comes with Windows 11. Files cannot be dropped on a page.
- On macOS, extensions need macOS 15.4, and a named profile is kept between launches from macOS 14. Downloads are not handled. A page in `http://` needs an exception in the `Info.plist` of the app (`NSAppTransportSecurity`).
- Tab moves inside a page once it has the keyboard, but does not enter it from the other views: click the page first.
