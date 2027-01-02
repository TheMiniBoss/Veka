---
title: Draw your own title bar
summary: Open a custom window with a Veka bar, or hide the system's bar.
order: 60
---
Open a "Settings" window drawn entirely by Veka. The `TitleBar` bar gives a drag area and the window buttons. Try moving the window by dragging its bar.

```rust tab
use veka::prelude::*;

fn preferences() -> impl View {
    VStack![spacing: 0;
        TitleBar("Settings"),
        Text("Workshop preferences").padding(24),
        Spacer(),
    ]
}

fn main() {
    let window = Window::new("Settings")
        .size(Size::new(420.0, 240.0))
        .chrome(Chrome::custom());
    App::new().window_with(window, preferences).run().unwrap();
}
```

```vk tab
view Home {
    Button("Open the settings") { openWindow(id: "Preferences") }
}

window Preferences(title: "Settings", width: 420, height: 240, chrome: .custom) {
    VStack(spacing: 0) {
        TitleBar("Settings")
        Text("Workshop preferences").padding(24)
        Spacer()
    }
}
```

```c tab
#include "veka.h"

static VekaElement *preferences(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *rows[] = {
        veka_title_bar("Settings"),
        veka_padding(veka_text("Workshop preferences"), 24),
        veka_spacer(),
    };
    return veka_vstack(0, rows, 3);
}

int main(void) {
    VekaWindowDesc desc = veka_window_desc_default("Settings");
    desc.width = 420;
    desc.height = 240;
    desc.chrome = VEKA_CHROME_CUSTOM;
    VekaApp *app = veka_app_new();
    veka_app_add_window_ex(app, &desc, NULL, preferences, NULL);
    return veka_app_run(app) != 0;
}
```

In `.vk`, run the file with `veka`, then open the settings from the button of the `Home` view. `openWindow` reuses the declared window if it is already open.

A window named `Settings` becomes the app's Settings window, like `App::settings` in Rust. Veka adds the "Settings…" command to every window, with Command or Ctrl and the comma. The command opens the window or brings it to the front. If you give no size, the window is 560 × 420 and does not resize.

```vk
window Settings {
    Preferences()
}

view Preferences {
    @State var lineNumbers = true

    Form {
        Toggle("Show line numbers", isOn: $lineNumbers)
    }
}
```

## Choose what the system draws

- **Hidden bar** (`Chrome::Hidden`, `.hidden`, `VEKA_CHROME_HIDDEN`). The system hides the title. macOS keeps its window buttons and Windows keeps its border. Leave room for the buttons on macOS.
- **Custom bar** (`Chrome::custom()`, `.custom`, `VEKA_CHROME_CUSTOM`). Veka draws the bar and the buttons. To draw your own bar, add `WindowControls` (or `WindowButton`s one by one) and mark a drag area with `.window_drag_area()` in Rust, `.windowDragArea()` in `.vk` or `veka_window_drag_area` in C.

## Put the window buttons where you want

`WindowControls` groups the window's buttons, in the system's style: the three traffic lights of macOS (close, minimize, full screen) or the Windows buttons (minimize, maximize, close). Put them at the top of a sidebar, as in the Finder, or in your own bar.

```rust tab
use veka::prelude::*;

fn workshop() -> impl View {
    HStack![spacing: 0;
        VStack![alignment: Alignment::Leading, spacing: 12;
            WindowControls(),
            Text("Projects"),
            Spacer(),
        ]
        .padding(14)
        .frame_width(200)
        .window_drag_area(),
        Text("Content").padding(24),
        Spacer(),
    ]
}
```

```vk tab
window Workshop(title: "Workshop", width: 640, height: 400, chrome: .custom) {
    HStack(spacing: 0) {
        VStack(alignment: .leading, spacing: 12) {
            WindowControls()
            Text("Projects")
            Spacer()
        }
        .padding(14)
        .frame(width: 200)
        .windowDragArea()
        Text("Content").padding(24)
        Spacer()
    }
}
```

```c tab
VekaElement *buttons = veka_window_controls();
```

- On macOS, the pointer over a traffic light shows the symbols of all three. The green light goes full screen, and with ⌥ it shows "+" and zooms the window.
- A view with `.windowControl("fullscreen")` puts the window in full screen and back, on both systems. On Windows, the window covers its whole screen, taskbar included, without a frame, and comes back where it was, maximized if it was. The Windows buttons have none for this: keep a visible way out in the view.
- The lights turn gray when the window goes to the background. The green light stays gray if the window does not resize.
- In Abstract Waves, the lights catch some light under the pointer, and the pressed light turns into the material of its color.
- To show only some of the buttons: `WindowControlsOf(style, [WindowControl::Close])` in Rust, `WindowControls(minimize: false, zoom: .none)` in `.vk`.

## Make a dock or a bar

A dock stays in front of the other apps and never takes the keyboard from the one in use. Give the window a name, and any action can move it, hide it and show it again.

```rust tab
use veka::prelude::*;

fn dock() -> impl View {
    HStack![spacing: 8;
        Button("Widen", || set_window_frame("dock", Rect::new(200.0, 20.0, 600.0, 80.0))),
        Button("Hide", || hide_window("dock")),
    ]
    .padding(16)
}

fn main() {
    let window = Window::new("Dock")
        .id("dock")
        .size(Size::new(400.0, 80.0))
        .position(Point::new(200.0, 20.0))
        .chrome(Chrome::transparent())
        .level(WindowLevel::Floating)
        .activates(false)
        .in_task_switcher(false);
    App::new().window_with(window, dock).run().unwrap();
}
```

```vk tab
view Home {
    HStack(spacing: 8) {
        Button("Show") { showWindow(id: "Dock") }
        Button("Hide") { hideWindow(id: "Dock") }
        Button("Widen") { setWindowFrame(id: "Dock", x: 200, y: 20, width: 600, height: 80) }
    }
}

window Dock(width: 400, height: 80, x: 200, y: 20, chrome: .transparent,
            level: .floating, activates: false, inTaskSwitcher: false) {
    Text("Dock").padding(16)
}
```

```c tab
VekaWindowDesc desc = veka_window_desc_default("Dock");
desc.width = 400;
desc.height = 80;
desc.chrome = VEKA_CHROME_CUSTOM;
desc.transparent = true;
VekaShellWindow shell = veka_shell_window_default();
shell.level = VEKA_WINDOW_LEVEL_FLOATING;
shell.activates = false;
shell.in_task_switcher = false;
veka_app_add_shell_window(app, "dock", &desc, &shell, NULL, dock, NULL);
/* Later, in an action: */
veka_set_window_frame("dock", 200, 20, 600, 80);
veka_hide_window("dock");
veka_show_window("dock");
```

- **Level**: `Floating` stays in front of ordinary windows, `Desktop` stays behind them all.
- **`activates(false)`**: clicks work, but nothing can be typed in the window. Put a search field in a window of its own that takes the keyboard.
- **`in_task_switcher(false)`**: the window is not in the taskbar nor in Alt+Tab. On macOS, it is not in Mission Control nor in the Window menu.
- **`visible(false)`**: the window opens hidden, ready to be shown.
- A hidden window keeps the states of its views, and the app keeps running. Give another way to bring it back.
- **Menus**: a menu or a popover that fits in its window stays in it. One that does not fit opens over it, on the screen, and a click anywhere else closes it. There is nothing to set.
- Positions are in points, from the top-left corner of the main screen. macOS keeps a window below its menu bar.

## Place a window on a screen

`screens()` lists the screens, the main one first. Each has its `frame`, its `work_area` (`workArea` in `.vk`), which is what the taskbar or the Dock leaves free, its `scale` and a `primary` mark. A view that reads them is evaluated again when they change.

```rust tab
use veka::prelude::*;

fn dock() -> impl View {
    Text("Dock").padding(16).on_appear(|| place(&screens()))
}

fn place(screens: &[Screen]) {
    if let Some(s) = screens.iter().find(|s| s.primary) {
        let f = s.work_area;
        set_window_frame_on("dock", s, Rect::new(f.x(), f.max_y() - 64.0, f.width(), 64.0));
    }
}

fn main() {
    App::new()
        .window_with(Window::new("Dock").id("dock"), dock)
        .on_screens_change(place)
        .run()
        .unwrap();
}
```

```vk tab
view Home {
    VStack(spacing: 8) {
        ForEach(screens()) { s in
            Button(s.name) {
                setWindowFrame(id: "Dock", x: s.workArea.x, y: s.workArea.y + s.workArea.height - 64,
                               width: s.workArea.width, height: 64, screen: s.id)
            }
        }
    }
}

window Dock(level: .floating, activates: false) {
    Text("Dock").padding(16)
}
```

```c tab
static void place(void *user) {
    (void)user;
    VekaScreen all[8];
    size_t count = veka_screens(all, 8);
    if (count > 0) { /* The main screen is the first one. */
        const VekaScreen *s = &all[0];
        veka_set_window_frame_on("dock", s->id, s->work_x, s->work_y + s->work_height - 64,
                                 s->work_width, 64);
    }
}

/* Before veka_app_run: */
veka_app_on_screens_change(app, place, NULL);
```

- `work_area` puts the window above the taskbar or the Dock. For a bar that replaces the taskbar, use `frame`.
- Give the screen with the frame: `set_window_frame_on`. On Windows, each screen counts its points with its own scale, so a point alone may be on two screens.
- `on_screens_change` is called when a screen is plugged in or unplugged, changes its resolution or scale, or when the taskbar moves. It also reaches a hidden window.

## Find the windows where they were left

An ordinary window opens with the size, the place and the maximized state it was left with. There is nothing to write. Until someone moves it, it follows the size written in the app. A window that does not resize only finds its place.

- A window that the app places (`.position`), a dock (`.activates(false)`) and a window of another level stay where the app puts them. `.restores_frame(true)` restores one of them too, and its position is then only the first one.
- `.restores_frame(false)` (`restoresFrame: false` in `.vk`) always opens a window with the size given by the app. `App::new().restore_windows(false)`, or `veka_app_restore_windows(app, false)` in C, does it for all of them.
- The windows of documents find their size, and the system places them side by side.
- When the screen got smaller, the window fits in it. When its screen is gone, the system places it.
- `.maximized(true)` opens a window maximized the first time.

The places are in `windows.json`, beside the [settings](settings-storage.md), by the name of each window, or by its order of declaration. Give a name to a window you may later move in the list.

## Bend what is behind the window

In a transparent window, a material bends the views under it, but it does not see the desktop: the system only offers its own blur. An app that has the picture of the desktop, because it draws it or captures it, gives it with `.behind_window`. Glass, Abstract Waves and the blurred materials then bend it like the rest.

```rust tab
use veka::prelude::*;

fn dock(desktop: ImageData) -> impl View {
    let screen = screens().first().map_or(Rect::default(), |s| s.frame);
    Text("Dock")
        .padding(16)
        .material(Material::abstract_waves().shape(Shape::Capsule))
        .behind_window(&desktop, screen)
}
```

```vk tab
view Dock {
    @State var desktop = loadImage("desktop.png")
    Text("Dock")
        .padding(16)
        .material(.abstractWaves(shape: .capsule))
        .behindWindow(desktop, screens()[0].frame)
}
```

```c tab
VekaScreen screen;
if (veka_screens(&screen, 1) > 0) {
    VekaRect frame = {screen.x, screen.y, screen.width, screen.height};
    /* `desktop` is a VekaLiveImage; any image view works. */
    view = veka_behind_window(view, veka_image_live(desktop), frame);
}
```

- The frame is where the picture lies, in points on the screen. The picture stays in place when the window moves.
- It shows only through a material. Elsewhere, the window stays transparent.
- Put the modifier once, on the root view of a transparent window.
- With a [live image](images-and-canvas.md), the materials follow what it shows, such as the windows behind a dock. Leave your own window out of that picture.

### Let Veka capture the screen

An app that does not have that picture can ask Veka for it, window by window, with `.capture_behind(true)`. It is off by default.

```rust tab
use veka::prelude::*;

fn main() {
    let dock = Window::new("Dock")
        .id("dock")
        .chrome(Chrome::transparent())
        .capture_behind(true);
    App::new()
        .window_with(dock, || {
            Text("Dock").padding(16).material(Material::abstract_waves().shape(Shape::Capsule))
        })
        .run()
        .unwrap();
}
```

```vk tab
window Dock(chrome: .transparent, captureBehind: true) {
    Text("Dock").padding(16).material(.abstractWaves(shape: .capsule))
}
```

```c tab
/* Once the window is open, or in an action. */
veka_capture_behind_window("dock", true);
```

- **macOS** asks the user for the permission to record the screen, and asks again from time to time. The answer counts from the next launch of the app. It needs macOS 12.3.
- **Windows** asks nothing, but the window is then missing from the screenshots and from a shared screen. A turned screen (portrait) is not captured.
- Without a capture, the window looks as it does without the option. Give a panel that fills its window a `backdrop`, the blur of the system. It fills the whole window, with or without the capture: a capsule alone goes without, or it stands in a blurred rectangle.
- Two windows that capture do not see each other.
- It uses the GPU each time something changes behind the window. `capture_behind_window("dock", false)` stops it, for a setting of the app.

## Give a window to the system

For what Veka does not do itself, such as reserving an edge of the screen, `window_handle("dock")` gives the system's own handle: the `HWND` on Windows, the `NSView` on macOS. In C, it is `veka_window_native_handle`. The window must be open, and it stays Veka's: do not destroy it.

The **chrome** is the decoration of the window, including its title and buttons. The repository's native examples run with `cargo run --example custom_window` or `cargo run --example vk -- windows` on Windows and macOS.

To move data inside a window, [add drag and drop](@/docs/guides/drag-and-drop.md).
