# Web pages

`WebView` and `WebBrowser` show pages with the browser engine of the system. The guide is
`site/content/en/docs/guides/web-pages.md`; this file says how it works inside.

## The parts

| Part | Where | What it does |
| --- | --- | --- |
| The model | `veka-ui/src/web.rs` | `WebPage`, `WebProfile`: commands waiting for the engine, and what the engine said |
| The views | `veka-ui/src/views/web.rs` | The hole, the bar, the list of extensions |
| The link | `veka-app/src/web/mod.rs` | After each frame, gives the engine the place of the pages; sends it the pointer and the keys |
| The engines | `veka-app/src/web/{windows,macos,none}.rs` | WebView2, WebKit, nothing |
| The extensions | `veka-app/src/web/extensions.rs` | Copies a folder, a zip or a crx, and keeps the list |

`veka-ui` knows no engine. Without one (a host, a test), the view says that pages do not show here.

## The page is under Veka

A page is a layer of the system under Veka's surface. `WebView` erases its rectangle from the surface, and the page
shows through, and the background of the window under it. What Veka draws later (a menu, a sheet) covers it: its
materials take the background of the window as what is behind (`DrawList::behind`), so they are solid.

- **Windows**: a DirectComposition tree holds the visuals of the pages, with Veka's visual in front. The
  renderer of the window moves to that visual when its first page shows. WebView2 is hosted by composition, so Veka
  sends it the pointer.
- **macOS**: the `WKWebView`s stand under `VekaView`, whose `hitTest:` lets the pointer through where a page is on top.

The engines call back at any time. Their answers wait in a box that the next event reads: the app never changes in the
middle of a call.

## On the disk

`<data>` is `%LOCALAPPDATA%\<app id>\Web` on Windows, `~/Library/Application Support/<app id>/Web` on macOS.

- `<data>/<profile>/Extensions/<id>/`: the copy of an extension, and `extensions.json` beside them.
- `<data>/Engine`: the cookies, the storage and the cache of WebView2. WebKit keeps its own, by profile.

## Limits

Glass and Abstract Waves do not bend a page, Tab does not enter it from Veka's views, and it does not show in a game
engine. On Windows it needs Direct3D 12, and nothing can be dropped on it. On macOS, extensions need 15.4, named profiles
are kept from 14, and there are no downloads, no `prompt()` and no settings page for an extension.
