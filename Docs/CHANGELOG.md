# Changelog

Newest first.

## 0.134.0: Windows open where they were left
### Added
- The ordinary windows of an app find their size, their place and their maximized state again at the next launch. Nothing to
  write, in Rust, `.vk` and C. They stay within reach when the screens change.
- `Window::restores_frame` (`restoresFrame:` in `.vk`) decides for one window, `App::restore_windows`
  (`veka_app_restore_windows` in C) for all of them, and `Window::maximized` opens one maximized.
- Veka Guidelines: VG-PLATFORM-08, open a window where it was left.
### Changed
- Veka Hub, Veka Editor and the apps it exports find their windows again. A file opened with `veka file.vk` keeps the size
  asked for.
### Known issues
- On macOS, it has not been tried on a real Mac yet.

## 0.133.1: The mouse cursor follows the views
### Added
- `.cursor(.crosshair)` in `.vk`, as `.cursor` in Rust: the cursor over a view.
- `cargo xtask drive windows` says the cursor of each window.
### Changed
- The windows of Veka show the cursor of what is under the pointer: the I-beam over a field, the hand over a link, the
  arrows over a divider or the edge of a column. On Windows and macOS, it always stayed an arrow.
- While the button is held, the view that was pressed keeps its cursor, even when the pointer leaves it.
- Veka Guidelines: VG-PLATFORM-07, let the cursor say what the pointer can do.
### Known issues
- macOS has no cursor with four arrows: `ResizeAll` shows the open hand. Before macOS 15, the diagonals show a crosshair.
- On macOS, it has not been tried on a real Mac yet.

## 0.133.0: Videos, flat and VR
### Added
- `VideoPlayer` plays a file or an address with its controls: play, time, volume, speed, subtitles, loop and full screen.
  They hide while it plays. `VideoView` is the picture alone, to make one's own player. In Rust, `.vk` and C
  (`veka_video_…`).
- VR videos: 180°, 360° and fisheye (180, 190, 200 and 220°), in 2D, side by side or top and bottom. The name of the file
  tells which (`dive_360_TB.mp4`), and the options of the player correct it. The left eye is shown.
- Dragging looks around a VR video, and moves a flat one that is zoomed in. The wheel, a pinch, + and − zoom, and a button
  recenters.
- The system plays: Media Foundation on Windows, AVFoundation on macOS. The frames stay on the graphics card.
- Subtitles: the `.srt` and `.vtt` files beside the video.
- Veka Guidelines: VG-VIDEO-01 to VG-VIDEO-03.
### Changed
- The living add-ons of the Library ask for Veka 0.133.
### Known issues
- On macOS, videos have not been tried on a real Mac yet, and 8K ones have not been measured anywhere.
- The formats are those of the system. On Windows, HEVC and AV1 may need an extension from the Microsoft Store. On macOS,
  MKV and WebM do not play, and AV1 needs an M3 or later.
- The subtitles and the audio tracks inside a file cannot be chosen yet.
- The MKX200 and VRCA220 lenses are read as ordinary fisheyes: straight lines bend a little near the edges.
- Protected videos and the pages of streaming sites do not play, nor do videos in Unreal and Unity.

## 0.132.3: Smoother merging views
### Changed
- In a `.materialGroup`, a view with a `.materialID` grows out of the near end of a wide neighbour, such as a bar, and not
  from its middle.
- A view that hands its shape over to another with the same `.materialID` changes its corners on the way, from a circle to a
  card for instance, instead of at once.
- A `.materialGroup` or a `.backdropEffectGroup` of more than eight shapes draws them all: past eight, they had no matter.

## 0.132.2: Long documents in a text editor
### Changed
- In a `TextEditor`, a key lays out the paragraph it changes, not the whole document: 1 ms instead of 26 in a document of 3000
  lines. Resizing the window only wraps the lines again: 4 ms instead of 25.
- Deleting the word before the cursor at the end of a text no longer takes two words when the last one has a single letter.
- A double click past the end of a line selects its last word, not the line break.

## 0.132.1: Menus leave a window too small for them
### Changed
- A menu, a context menu, a submenu or a popover that does not fit in its window opens out of it, on the screen: the
  menu of a dock is no longer cut. One that fits stays in its window, as before.
- A click anywhere else closes it, in another app too, even when its window never takes the keyboard.
- Veka Guidelines: VG-PLATFORM-06, a small window keeps its real size and its menus leave it.
### Known issues
- The hints of `.help`, and the menus of an interface shown by a game engine, stay in their window.
- On macOS, it has not been tried on a real Mac yet.

## 0.132.0: OpenGL and SFML become a plugin
### Added
- The `veka/opengl` plugin: Veka inside an OpenGL window (Windows, Linux), with the SFML 3 adapter. Each Release has it for
  Windows, as `VekaOpenGL-…-opengl.zip`.
### Changed
- A program that uses SFML links the plugin's library instead of `veka`, and finds `veka_sfml.hpp` in `plugins/opengl/include`.
  Its code stays the same.
- Veka in an OpenGL window works again: since 0.71.1, opening it stopped the program.
### Removed
- OpenGL in the library of Veka, which is 0.8 MB smaller: `veka_gpu_from_opengl` returns NULL there and names the plugin.

## 0.131.0: Glass becomes a plugin
### Added
- The `veka/glass` plugin, which ships with Veka: `glass.Glass`, `glass.GlassGroup` and `glass.FrostedGlass`, drawn as before.
- `.backdropEffect(source("lens.wgsl"), …)` and `.backdropEffectGroup`: a shader of the app draws a surface from what is behind
  a view, blurred or not. In Rust `.backdrop_effect(BackdropShader::new(…))`, in C `veka_backdrop_effect`. The plugin is made
  with it, and the site's Shaders guide explains it.
- The example `backdrop`: a blur and a magnifier.
### Changed
- VG-MODERN-09 also looks at the views of the `veka/glass` plugin.
### Removed
- `.glass`, `.glassGroup` and `.frostedGlass` in `.vk`, `Glass`, `.glass()`, `.glass_with()`, `.glass_group()`, `.frosted_glass()` and
  `BackdropBlur::frosted()` in Rust, `veka_glass`, `veka_glass_group` and `veka_frosted_glass` in C: activate `veka/glass`.
  `.backdropBlur` stays in Veka.
- The example `verre`, now the plugin's `example.vk`.

## 0.130.0: One look and fewer old features
### Added
- The tokens of a theme now color the controls in Abstract Waves: `ToggleBackground`, `ToggleAccent`, `SliderBackground`,
  `SliderAccent`, `SliderKnob`, `ButtonBackground` and `PickerBackground`, with their colors per state.
- `Chart` in `.vk` takes `min`, `max` and `grid`, and `chart_selection_marker(false)` in Rust hides the mark of the selected
  place.
### Changed
- A missing value in a `LineMark` or an `AreaMark` cuts the line there.
- In `.vk`, `xSelection` of a `Chart` now receives the value under the pointer when the axis has numbers.
- `veka_chart` and `veka_chart_ex` of the C API draw with the same charts as Rust and `.vk`.
### Removed
- The classic look: `.controlStyle(.classic)` in `.vk`, `ControlStyle`, `.control_style()`, `App::control_style` and
  `Surface::set_control_style` in Rust. The controls are always in Abstract Waves.
- The simple curve `Chart([…])` and `Chart(values: …)`: use `Chart { LineMark(x: …, y: …) }`.
- `.foregroundColor`: use `.foregroundStyle`, which takes the same colors.
- `.liquidDistortion`, and `veka_liquid_distortion` in C: use `.material(.abstractWaves())`.
- The Figma kit and its rule VG-FIGMA-01, Abstract Waves Studio, the examples `liste`, `milliers` and `atelier`, and the
  documents of the first step and of the old editors.

## 0.128.4: Every message in English
### Changed
- Errors of a `.vk`, of a project, of the C API, of `veka` on the command line, of the MCP server and of completion are in
  English, as the rest of Veka: about 800 of them were still in French. An error reads `12:3: unknown view ...`, without a space
  before the colon.
- `ShortcutRecorder` says "No shortcut" and "Type the shortcut…", and the menu that macOS gets when an app declares
  none is in English. Both are in French on a French system.
- The README is in English and up to date.
### Removed
- Internal functions that nothing called, and compiled Python files.

## 0.128.3: Large apps stay fast
### Added
- `component_with(props, render)` in Rust: a view evaluated again only when its `props` change. `EnvironmentKey::same` says
  when a value of the environment did not change. Example `large_bench`: what a large app costs, in milliseconds.
- Site: the Large apps guide. Veka Guidelines: VG-LAYOUT-03, keep long lists and large windows fast.
### Changed
- A change only lays out again what it may have moved, and only what shows is drawn. Before, any change did the whole window
  again. In a `.vk` window of 1000 rows that are not lazy, a click or a key takes 1 ms instead of 150, and a scroll 2 ms
  instead of 30.
- In `.vk`, a view that receives the same values is no longer evaluated again with the view around it, and actions and rows
  no longer copy their code each time.
- A text asks its layout once per change, and is no longer copied to be drawn.
### Known issues
- In a `TextEditor`, each key lays out the whole text again: about 30 ms for a document of 3000 lines.

## 0.128.1: Materials bend the web page under them
### Added
- Glass, Abstract Waves and the blurred materials over a web page bend it and take its colors, as over the views of Veka,
  and follow it while it scrolls or plays. Nobody is asked anything, and nothing is captured while no material is over the
  page. Veka does it by itself: no setting, in Rust, `.vk` and C.
### Known issues
- On macOS, it has not been tried on a real Mac yet, and the materials follow the page up to fifteen times a second.
- With several pages in a window, the materials bend the largest one, and are solid over the others.

## 0.128.0: Web pages and a browser
### Added
- `WebView(&page)` shows a web page, and `WebBrowser(&page)` adds Back, Forward, Reload, an address bar that also searches,
  and the browser extensions. The system draws the pages: WebView2 on Windows, WebKit on macOS. Menus, sheets and panels
  pass over them. In `.vk`: `WebView(url:)` and `WebBrowser(url:)`. In C: `veka_web_view`, `veka_web_browser`.
- `WebProfile`: cookies and sessions are kept from one launch to the next, in as many separate profiles as needed.
  `WebProfile::private()` keeps nothing, and `clear_data` forgets everything.
- Browser extensions, such as the ad blocker uBlock Origin Lite: added from a folder, a zip or a crx, turned on or off,
  removed. None is included.
- Site: the Web pages guide. Veka Guidelines: VG-WEB-01, show a web page only for what lives on the web.
### Changed
- On Windows, the side buttons of a mouse reach the app.
### Known issues
- On macOS, web pages have not been tried on a real Mac yet. Extensions need macOS 15.4, and downloads are not handled.
- On Windows, pages need Direct3D 12, and nothing can be dropped on them.
- Glass and Abstract Waves do not bend a page, and pages do not show in a game engine.

## 0.127.11: Every material in C
### Added
- In C and in plugins, `veka_material_new` gives every style of material: Abstract Waves, the panel, and the blurred
  material from ultra thin to ultra thick. `veka_material_set` and the `veka_material_set_…` functions change any of its
  settings, `elastic` and the edge included. `veka_material` and `veka_material_group` lay it.
- `veka_material_union`, `veka_material_id` and `veka_material_transition` (experimental), as in Rust and `.vk`.

## 0.127.10: Veka can capture what is behind a window
### Added
- `Window::capture_behind(true)`, off by default: Veka captures the screen behind a transparent window while it shows, and
  its glass, Abstract Waves and blurred materials bend it, without a picture from the app. A still desktop draws nothing.
  In `.vk`: `captureBehind: true`. While the app runs: `capture_behind_window(id, on)`, in C `veka_capture_behind_window`.
### Known issues
- macOS asks for the permission to record the screen, and needs version 12.3. Without it, the window keeps its backdrop.
- On Windows, the window is missing from the screenshots and from a shared screen, and a turned screen is not captured.
- Two windows that capture do not see each other.

## 0.127.9: Materials bend what is behind the window
### Added
- `.behind_window(&image, frame)` gives a transparent window the picture of what is behind it, such as the desktop: glass,
  Abstract Waves and the blurred materials bend it. It stays in place when the window moves, follows a live image, and
  shows only through a material. In `.vk`: `.behindWindow(image, frame)`. In C: `veka_behind_window`.
- Veka Guidelines: VG-MATERIAL-09, bend the real desktop or use the system's blur.
### Changed
- A `Canvas` lets the click go to the button or the gesture that holds it, or to the view behind it, as a shape or a text
  does. A canvas in a button blocked it.

## 0.127.8: Menus line up as on macOS
### Changed
- In every menu, shortcuts and submenu arrows line up at the trailing edge, whatever the length of the titles.
- A menu `Picker` opens with its current choice exactly over the text of its button, as the pop-up buttons of macOS. Near
  an edge of the window, the menu shifts to stay inside; a long one scrolls to keep the choice in place.
- Veka Guidelines: where the current choice, the shortcuts and the arrows of a menu go.

## 0.127.7: Full screen on Windows, drops that move or link
### Added
- On Windows, a window goes in full screen: over its whole screen, taskbar included, without a frame. It comes back where
  it was, maximized if it was.
- A drop can move or link, not only copy, in a window and with the other apps. A source says what it allows with
  `.drag_operations(&[DropOperation::Move])` and learns what the drop did with `.on_drag_ended`. A destination says what it
  does with `.drop_operations(&[…])`, or `.drop_operation(|proposal| …)` to choose for each drag, and reads
  `drop_operation()`. The keys held choose, as in the file manager of the system.
- In `.vk`: `.dragOperations`, `.onDragEnded`, `.dropOperations`, `.dropOperation`, and a third parameter `operation` in
  `.dropDestination`. In C: `veka_drag_operations`, `veka_on_drag_ended`, `veka_drop_operations`,
  `veka_drop_operation_with`, `veka_drop_operation`, and for a host `veka_host_external_drag_operation`,
  `veka_host_drag_operations` and `veka_host_drag_ended`.
- Veka Guidelines: VG-DRAG-03, move, copy or link as the system does.
### Changed
- A view learns that Shift, Ctrl, ⌥ or ⌘ is pressed or released even during a drag: the operation and its label follow.
- A destination that does not name its operations refuses a drag whose source does not allow a copy.
- For a platform written in Rust: `PlatformContext::set_drop_operation` replaces `set_drop_accepted`,
  `PlatformWindow::start_drag` takes the operations, and `DragOver` and `Dropped` carry a `DropOffer`.

## 0.127.6: Waves at rest really cost less
### Changed
- Abstract Waves at their default speed are drawn 30 to 48 times a second at rest, as announced in 0.127.5. Only slower
  waves were. Their pictures are evenly spaced.
- The waves of a window that comes back in front no longer jump by the time it was away.
- A slow ambient background in one window no longer slows down the waves of another, such as a dock.

## 0.127.5: Waves at rest cost less
### Changed
- Colored Abstract Waves that nobody touches are drawn 30 to 40 times a second, no longer at the rate of the display.
  A press, an animation or work in progress still takes every picture.
- They stop in a window that is not in front, and start again from where they were. A dock or a bar that never takes the
  keyboard keeps moving, and so does a view at work (`.working(true)`).

## 0.127.4: Screens and live previews
### Added
- `screens()` lists the screens: name, frame, area left free by the taskbar or the Dock, scale, main one. A view that reads
  them follows their changes, and `App::on_screens_change` calls a function, even when every window is hidden. In `.vk`:
  `screens()`; in C: `veka_screens` and `veka_app_on_screens_change`.
- `set_window_frame_on("dock", &screen, frame)` places a window on a given screen (`setWindowFrame(…, screen: s.id)` in
  `.vk`, `veka_set_window_frame_on` in C).
- `LiveImage` shows textures that other code fills (a preview of a window, a video, a camera) in the windows of an app,
  without copy: shared Direct3D 11 or 12 textures on Windows, Metal textures on macOS. `show` announces a new frame from any
  thread, and only the windows that show the picture draw again. In C: `veka_live_image_new`, `veka_image_live` and
  `veka_live_image_show`.
- `window_handle("dock")` gives the system's handle of an open window (`HWND`, `NSView`), and `window_gpu("dock")` the GPU
  that draws it. In C: `veka_window_native_handle` and `veka_window_gpu`.
- Another thread can change what the views read: `shared.remote()` gives a handle to a `Shared`, and `run_on_main_thread`
  runs a function on the main thread (`veka_run_on_main_thread` in C).
- Veka Guidelines: VG-PLATFORM-05, a dock keeps its edge when the screens change.
- Test driver: `screens` gives the screens, or plays other ones.
### Changed
- On Windows, with screens of different scales, a window opened or moved to another screen than the main one goes where it
  is asked to.

## 0.127.3: The Immersive screen fits a small window
### Changed
- Veka Guidelines: the Immersive screen of Modern apps fits a window of 800 × 600, the size of a new project. Its cards
  went under the sidebar and past the right edge. VG-MODERN-08 asks to look at a screen in that size too.

## 0.127.2: Docks and bars
### Added
- A window can be a dock or a bar: `Window::new("Dock").level(WindowLevel::Floating).activates(false).in_task_switcher(false)`.
  It stays in front of the other apps (`Floating`) or behind them all (`Desktop`), a click in it does not take the
  keyboard from the app in use, and it is not in the taskbar nor in Alt+Tab. On macOS, it is not in Mission Control nor
  in the Window menu.
- `set_window_frame("dock", frame)`, `hide_window("dock")` and `show_window("dock")` move, size, hide and show an open
  window. A hidden window keeps the states of its views, and the app keeps running. `.visible(false)` opens it hidden.
- `Window::new(…).id("dock")` names a window opened at launch, so that these functions and `open_window` find it.
- In `.vk`: `window Dock(level: .floating, activates: false, inTaskSwitcher: false, visible: false, x: 0, y: 0)`,
  `showWindow(id:)`, `hideWindow(id:)` and `setWindowFrame(id:, x:, y:, width:, height:)`.
- In C: `veka_app_add_shell_window`, `veka_show_window`, `veka_hide_window` and `veka_set_window_frame`.
- Test driver: `windows` also gives where each window is, and which are hidden.
### Changed
- A window that never takes the keyboard keeps its ambient background and its controls lit, as the window in front.
- Opening or closing a window from `.onAppear` or `.onChange` works right after the frame. It waited for the next click.
### Known issues
- With screens of different scales, a position on another screen than the main one may be off.

## 0.127.1: Modern apps by default, even when an AI writes them
### Added
- Veka Guidelines: **Modern apps**, a page that says what an app of today does instead of a form from 2010, with three
  complete screens to copy (Immersive, Bento, Quiet) and one in Rust (`cargo run --example modern_app`). Every surface is
  made of Abstract Waves, unless the person who asks for the app wants another look (VG-MODERN-09).
- A new project has an `AGENTS.md` with this page, which ChatGPT Codex, Claude Code and other assistants read before they
  write code. A Rust app gets it when Veka is added from the hub. `veka guide [folder]` writes or updates it in an existing
  project or Rust app, and keeps the lines that are already there. It never goes in an exported app.
- Design Check reports what looks dated: titled buttons repeated on every row (VG-MODERN-03), a wall of buttons
  (VG-MODERN-04), a screen cut by lines (VG-MODERN-05), flat gray boxes (VG-MODERN-06), and another look than Abstract Waves
  (VG-MODERN-09). The first three are also reported when an app written in Rust runs in a debug build.
- Editor: **New screen…** has an **Overview** template, one large figure with tiles under it.
### Changed
- The first screen of a new project has a large title on the ambient background, in place of a small centered one.
- The MCP server gives the modern screens first in `design_screen`, and asks to look at a screen before it is said done.
- Design Check accepts one very large text (40 points or more), the wide corners of a tile (more than 16 points) and a
  spacing of 0.

## 0.127.0: A blurred Abstract Waves material
### Added
- The look of the menus is now a material for any view, in five levels from the clearest to the most opaque:
  `.material(.ultraThin)`, `.thin`, `.regular`, `.thick` and `.ultraThick`, or as SwiftUI writes them,
  `.background(.regularMaterial, shape: .capsule)`. In Rust: `Material::regular()`. Its neutral waves only bend and blur
  what is behind, and text on it stays readable over any content.

### Changed
- `.material(.thin)`, `.material(.regular)` and `.material(.thick)` were colored waves, more or less transparent. They
  take this new look, as does `.material_thickness(…)`. For the colored waves, write `.material(.abstractWaves())`.
- In a theme, `material.thin`, `material.regular` and `material.thick` set how much the level covers what is behind,
  no longer the opacity of colored waves. Their defaults are now 0.14, 0.34 and 0.57.
- The ten living add-ons have a new version for Veka 0.127. A project that uses one asks to update it in the Library.

## CI: macOS tests are not repeated after a merge
### Changed
- A merge into `main` no longer repeats the macOS tests when its pull request already passed them with the exact same
  contents. The project's Mac goes straight to the disk image, so a Release is out about 8 minutes earlier. When the
  contents differ in any way, the tests run as before. Windows and Linux are always tested on `main`.

## 0.126.13: Calm fields while you type
### Changed
- A text field or a text editor has no color behind the text while it is edited. It takes the look of the menus: its
  waves only bend and blur what is behind. The colored ring around it still shows where you type.

## 0.126.12: Steadier momentum
### Changed
- A flick on the trackpad keeps its speed when the app is busy: moves handled together no longer throw a list or a menu
  to its end.
- The scroll bar of a long menu is beside its lines, no longer over the highlighted one.

## 0.126.11: Long menus scroll
### Changed
- A menu with more lines than the window has room for stays in the window and scrolls, with the wheel, the trackpad, its
  bar or the arrows. It was cut at the edge. This is for menu pickers, `Menu`, context menus, submenus and `MenuBar`.
- A long menu picker opens on its current choice.
- The wheel over an open menu no longer scrolls the page behind it.

## 0.126.10: Focused fields read on any picture
### Changed
- A text field stays readable while it is edited, on a white picture in dark mode and on a black one in light mode.
- On a gray sheet in light mode, a field keeps its own tone again and stands out.

## 0.126.9: Screen readers press what has a tap
### Changed
- A screen reader can press a view with `.onTapGesture` (VO+Space with VoiceOver), as a button. It was refused, so a
  control of one's own, as Day & Night or Paper Plane of the library, could be read but not used.

## 0.126.8: Hover through what takes no pointer
### Changed
- `.onHover` and drops reach a view behind another with `.allowsHitTesting(false)`, whatever modifiers are around that one,
  as clicks do.
- Screen readers: a view with the `.isToggle` trait is on when it also has `.isSelected`. It was always read as off.
- Library: Orbit Menu names the planets at the back too (1.0.2), and Day & Night says whether it is on (1.0.1).

## 0.126.7: Fields read on any picture
### Changed
- What is typed in a text field, and its placeholder, stay readable on a white picture in dark mode, and on a black one
  in light mode, as the label of a secondary button. On a window or a panel, fields look the same as before.

## 0.126.6: Softer behind menus
### Changed
- Menus, popovers, sheets and floating panels blur what is behind a little more. Their waves stay as strong.

## 0.126.5: Moved views take the pointer where they show
### Changed
- A view moved by `.offset`, `.scaleEffect` or `.rotationEffect` takes the pointer, drops and screen readers where it is
  drawn, as in SwiftUI, no longer at its place before the move. A drag that moves its own view reads steady
  coordinates until the release.
- The focus ring of a `.focusable()` view follows its shape: round around a `Capsule`, with the corners of a
  `RoundedRectangle` or of a `.contentShape`.
- Library: Orbit Menu answers the mouse (1.0.1). Fireflies and Ink draw without layers, much faster, and what is written
  on the paper of Ink stays dark in dark mode (1.0.1).
### Known issues
- A menu or a popover opened by a moved view still opens beside its place before the move.

## 0.126.4: Menus read well on every screen
### Changed
- On a screen that is not Retina, menus and popovers no longer let the letters behind them show whole among their own:
  their blur rounded down to none there. The waves stay as strong.
- The label of a secondary button or a menu button stays readable on a white picture in dark mode, and on a black one
  in light mode.

## 0.126.3: Draw your own buttons
### Added
- `.vk`: a button can show its own views instead of a title, as in SwiftUI: `Button { … } label: { … }`. The design
  check asks for a text in it or an `.accessibilityLabel`.
- `.vk`: `.opacity(…)` works on every color: one received in a parameter, a token (`.Accent.opacity(0.5)`) and a
  gradient. In Rust, `Token::Accent.opacity(0.5)`.
- `.vk`: a parameter or a state of type `Color` takes `.blue` and `.Accent`, not only `#0A84FF`.
### Changed
- A `.focusable()` view shows its focus ring when the keyboard is in use, no longer after a plain click.

## Ten living add-ons in the Library
### Added
- Library: ten add-ons in the spirit of Fireworks, written only in `.vk`. Bonsai (a progress that grows and blossoms),
  Guitar String (a slider that vibrates), Koi Pond, Day & Night (a light and dark switch), Paper Plane (a send button),
  Orbit Menu, Flip Board, Fireflies, Ink and Constellation. They work with Veka 0.126, hold still with reduced motion,
  and each has a picture and an example.
- `Docs/ADDONS.md`: how they are made, to write your own.

## 0.126.2: Stronger waves
### Changed
- The waves of menus, popovers, sheets and floating panels bend what is behind about twice as much, under half the
  blur. An alert keeps more blur, so that no letters show behind its message.
- In light mode, what is behind them keeps more of its color.
- Secondary buttons are clear: no gray tone over what is behind them, only their edge and their waves.

## 0.126.1: Buttons of alerts stay on one line
### Changed
- The two buttons of an alert no longer wrap their titles: a long one takes the room the other leaves, and when both
  don't fit they go one under the other, the main one first.
- Editor: the lines of the export sheet start where its title does. In French, the button that deletes a file says
  “Supprimer”.

## 0.126.0: Clear menus, popovers and sheets
### Changed
- Menus, popovers, sheets and floating panels let what is behind show through again, bent by the waves, in dark mode
  too. They had become almost solid.
- Whatever is behind, their text stays readable: what shows through never gets too light in dark mode, or too dark in
  light mode. It holds for every `.material(.panel)`.
- Buttons are clearer: the folds of their waves show less by themselves.
- With transparency reduced, menus, popovers, sheets and floating panels are solid in light mode too.

## 0.125.6: A long project name stays clear of Run
### Added
- A `Menu` with `.lineLimit(1)` cuts its title when it is short of room, instead of passing over what is beside it.
### Changed
- Editor: in Code too, a long project name is cut before Run in a small window, whatever its letters.

## 0.125.5: The editor fits its smallest window
### Added
- `.vk`: `prefix(n)` gives the first characters of a text (`name.prefix(12)`).
### Changed
- Editor: at 760 × 480 on a Mac, nothing passes the edges of the window any more, in Design or in Code. The toolbar gives
  up words when it is short of room: the warnings become their count and a long project name is cut before Run.
- Editor: each mark of a chart (`BarMark`, `LineMark`, `SectorMark`…) has its own symbol.

## 0.125.4: Whole edges on cards
### Changed
- A title right above a card, or text beside a menu, no longer shows as small colored dashes in its edge: the edge of
  every panel, card and menu reaches 8 points at most.
- In the hub, the light on the edge goes all around a project's card: its cover lies just inside.

## 0.125.3: Veka opens sooner on Windows
### Added
- `veka::app::warm_up(transparent)`: opens the GPU on another thread, for the first window to find it ready. `App::run`
  calls it; an app with work to do before calls it first.
### Changed
- Windows: a window has the color of the theme from the start. The editor's was invisible until its first frame.
- The first window no longer waits for the shaders of the effects it does not draw: the editor's loading screen comes
  sooner. The GPU opens while the app reads its views.
- Veka: the layer of the opening is ready from its first frame, not in the middle of the fade.
- Veka Setup starts in the language of Windows. It was always in English. Its window is opaque, with the corners and
  the shadow of the system: it can be seen from the start.

## 0.125.2: A symbol for each component
### Changed
- Editor: each component has a symbol of its own (a hand for a button, a switch for a toggle, a cursor for a text
  field), Lyoka's 3D views too. It is the same in the outline, the search, the Library and the suggestions of the code.
- Editor: the symbol of the chosen size, under the canvas, is in color, in light and dark mode.
- A segmented picker of symbols has wider segments, and its selection is dark in dark mode: a symbol in color stands out.

## 0.125.1: A closed sheet lets the keyboard go
### Changed
- A field of a sheet or popover that closed takes no more typing, even when no view had the focus before it.
- A button stays drawn while its alert or confirmation dialog is open.
- Editor: down to the smallest window (760 × 480), the navigator, the canvas and the Inspector are whole side by side.

## 0.125.0: A light on the edge of Abstract Waves
### Added
- Every Abstract Waves surface has a thin light on its edge: panels, buttons, menus, popovers. It is even and
  brighter at the top; in light mode a gray hairline goes with it, so a panel stands out on white too. A sheet has none.
- `.abstractWaves` takes `edgeLight` (Rust `WavesTuning`), also in the studio.
- `.material(.panel(…))` takes the settings of `.abstractWaves`, such as `.panel(cornerRadius: 24, elastic: true)`.
### Changed
- Menus, popovers, tooltips and sheets have the quiet waves of panels, as do the cards of the hub, the capsules of the
  editor's toolbar and the window of the installer. They still had the strong ones.

## 0.124.5: Quieter waves under text
### Changed
- Sidebars, panels and cards (`.material(.panel)`): their neutral waves are a few broad folds, barely seen, instead of
  many bright ones, so a panel is calm and small text reads on it. They had become too strong in 0.123.0, above all in dark
  mode. Buttons and the other controls keep theirs.
- Panels and sidebars have rounder corners, 24 points: a search field or a button in their corner follows the same
  curve, with the same gap all around.
- The edge of a docked panel no longer refracts what is past its margin, such as the line under a toolbar, which
  showed as a small colored dash.

## 0.124.3: Veka adds itself to a Rust app
### Changed
- In the settings of Veka, **Install…** beside Rust asks for the folder of an app and adds Veka to its `Cargo.toml`,
  on the latest Release. An app that has Veka already moves to that Release. The line can still be copied.
- An open sheet or alert keeps the keyboard: Tab goes round inside it, and what is behind takes neither the keys nor
  their shortcuts. Closed, the view that had the focus has it again.
- Editor: undoing a deletion selects the view again, with its Inspector.
- Editor: what the toolbar says under the project's name shows whole again when there is room.
- Editor: in a small canvas, an app whose `window` gives no size is previewed whole instead of cut on the right
  (`VkPreview(fit: [width, height])`).
- Symbols: the field of a value shows it whole ("198.4"), and the weight picked no longer changes the names in the grid.

## 0.124.0: A simpler hub, Icon Creator and Symbols
### Added
- Veka: at first launch, the editor is offered and never required: **Install Veka Editor**, or **Continue without the
  editor**. A project can be created without it.
- Veka: a project shows its icon, or a cover with its first letter, and says that it is opening while its editor
  starts.
- Veka: a new project has a name and a folder (`Documents/Veka`) ready. Another folder is remembered.
- Icon Creator: the angle of the background's gradient, and the rotation of a layer.
- Icon Creator and Symbols: every number has a field for its exact value beside its slider.
- Symbols: any color, size and rotation for a symbol. The code to copy has them, in `.vk`, Rust and C.
### Changed
- Editor: the actions of a view appear beside it at once, instead of coming down from the top of the canvas.
- Editor: with no room beside a view, its actions go to the bottom of the canvas and no longer hide the next view.
- Editor: the Inspector stays closed until a view is picked, with a plugin such as Lyoka too, and its tabs become a
  menu when their names don't fit.
- Editor: the names of the Library are translated, and its search finds both languages.
- `ColorPicker`: no more line in the middle of an opaque color.
- Editor: Undo and Redo also give the selection back, so the view you moved stays the selected one.
- Editor: **Stop** is exactly where **Run** was, whatever the toolbar shows.
- `TextEditor`: Undo selects again what was selected, and tells `.textSelection` with `.windowUndo()` too.
- Veka: three places at the top of the window, **Projects**, **Library** and **Learn**, take the place of the
  sidebar. The settings are behind the gear, and **Update** appears beside it when there is a newer Veka.
- Veka: projects are cards. A click opens one, and its menu has the rest.
- Veka: the Library is one list, with Icon Creator and Symbols first. A click on a row opens it.
- Veka: the veka command and the C and C++ SDK have a switch in the settings, which replace the **Installs** page. The
  installed versions are in a list that opens there.
- Sheets and popovers: the shortcuts of a closed one, such as Return for its default button, no longer answer.
- Icon Creator: the icon has the middle of the window and a single panel holds the layers and their settings, the
  usual ones first and the rest under **More options**. **Update icon files** is now **Use this icon**.
- Symbols: the categories are a menu beside the search, which leaves the window to the symbols. The panel starts with
  the symbol, **Copy code** and **Copy name**, then its color, size, weight and rotation. The rest is under **More
  options**.
- Symbols: the code to copy holds only what you changed: no effect until you choose one, and choosing one plays it.
- An off `Toggle` has an edge and a darker track: it is seen on a light window and on a card.
- A view removed before it was ever shown no longer stays in what is drawn.
### Removed
- Veka: the categories of the Library. The search looks for them.
### Known issues
- Symbols: the C code leaves out **Gradient**, which the C API does not have yet.

## 0.123.0: Abstract Waves, the same matter on every component
### Added
- Every Abstract Waves surface refracts at its edge, with the same strength: buttons, knobs, fields, menus, popovers,
  panels and cards. A sheet does not: over the dimmed window, its edge drew a second frame. The edge had almost disappeared: it was half a point wide, its strength changed from
  one component to the next, and panels had none.
- `.abstractWaves` takes `edgeRefraction`, `edgeWidth` and `foldLight` (Rust `WavesTuning`), also in the studio.
### Changed
- The waves are visible on every component, at its size: a button shows whole folds. They are neutral at rest and
  take the colors of the accent while a control is pressed, dragged or focused. `.vibrance(.vivid)` colors them at rest.
- One scale for the corners of every component, by size: 8 points (rows, tooltips, tall fields), 12 (menus, popovers,
  suggestions) and 16 (panels, sidebars, sheets, cards). One-line controls stay capsules. Veka Guidelines:
  VG-RADIUS-02.
- The line under the pointer (or the arrows) in a menu or in the menu of a picker is a drop of Abstract Waves in the
  colors of the app, instead of a flat fill. So is, more softly, the segment under the pointer in a segmented picker.
- Segmented picker (and the tabs of a `TabView`): the bar and the selection are neutral waves at rest. The selection takes
  the colors of the app while it is held or travels. Both were flat.
- Segmented picker: a press on another segment takes the selection there, one drop that follows the pointer, and the
  choice applies on release. The selection used to stay in place, with a second drop under the pointer.
- The row under the pointer in the menu of a picker follows the corners of the menu. It was a capsule. The focus ring
  of a one-line control is a capsule, as the control.
- The shadow of menus, popovers, sheets and tooltips fades out. It was a larger flat rectangle, which read as a second
  frame.
- No more broken pixels around buttons and knobs, nor a stain in the knob of a slider.
- Panels, cards, `.abstractWaves` without a palette, menu highlights and the text caret follow the app's `.tint`.
  They stayed blue.
- A yellow or orange tint no longer turns green in gradients, and a filled button of a light tint has a black title.
- The Figma shader of the waves has the same edge: give the new `figma/shader/waves-refraction.ts` to Figma's agent.
### Known issues
- The C API does not have the three new settings: its surfaces use the defaults.

## 0.122.1: Veka opens on its animation, the editor on a loading screen
### Added
- Veka: the opening plays in Veka's own window, over the projects, and fades after a second. A click or Escape skips
  it. It does not play for a link, a project that didn't open, or with reduced motion.
- Editor: the window opens at once on a loading screen, with the name of the project and the step in progress.
- `App::while_launching(step)`: does the work of a launch between two frames, once the window is on screen.
- `Window::first_color(color)`: the color of a window until its first frame, for an app that opens on an animation.
  Veka's window is dark from the start, not white and then dark.
- Veka Guidelines: VG-LAUNCH-01, how a window opens.
### Changed
- macOS: a project double-clicked in the Finder opens in its editor when Veka was closed. Veka showed its window and
  did nothing with it.
- The waves of the opening no longer show their cut ends beside the mark in a large window.
### Removed
- The splash window of the editor and of Veka Setup. It stayed above the other apps, showed after the plugins had
  loaded on macOS, with the editor already visible behind it, and added about two seconds to each launch.

## 0.122.0: Any value in the Inspector, and the app beside the code
### Added
- Inspector: every number has a slider, a field for the exact value and its tokens as shortcuts: size, weight, letter
  and line spacing, padding, width, height, corner radius, place, rotation and opacity.
- Inspector: **Any color…** and **Gradient…** (two colors and an angle) for the color and the background of a view.
- Editor: **Any size**, under the canvas, for a preview of the width and height you type.
- `.vk`: `.font(size: 40)`, and a point by its place in `LinearGradient(from: [0, 0.5], to: [1, 0.5])`.
- `.vk`, for editors: `vkPart`, `vkWithPart`, `vkNumberOf`, `vkNumberCode`, `vkPaint` and `vkGradientCode`.
### Changed
- Editor: **Code** shows the app beside the code, and it follows each letter typed. A button of the toolbar hides it
  or brings it back, and the choice is kept (Command 2 and 3).
- Editor: a distance, a size or a color chosen freely is no longer a warning. A value that a token writes exactly
  still offers it, and `veka check --design` still lists them all.

## 0.120.0: A simpler editor
### Added
- Editor: the actions of the selected view (select parent, move, duplicate, delete) are beside it on the canvas, and
  follow it.
- Editor: **Fix all** applies every fix of the Design Check at once.
- Editor: **All projects**, in the menu of the project, goes back to Veka.
- `.sourcePicker(…, frame: $rect)`: where the selected declaration is in the window (`[x, y, width, height]`), and
  `Element::source_picker_framed` in `veka-ui`.
- Veka Guidelines: VG-PRINCIPLE-07 (show a setting when it becomes useful) and VG-PRINCIPLE-08 (let people act on the
  object itself).
### Changed
- Editor: one toolbar, with one main button: **Run**, which becomes **Stop**. What the Design Check found shows there
  only when there is something to fix, and the device and appearance of the preview are under the canvas.
- Editor: a project opens in **Design**, unless it was left in another mode. **Side by side** stays in the View menu
  (Command 2).
- Editor: the navigator is one list, with the views of the open file under it, and one search for the names, the text
  of the files and the views.
- Editor: the Inspector comes with the first view picked. The text of a view is edited in place, the usual settings
  come first, and the rest is under **More options**.
- Editor: while the app runs, the navigator and the Inspector step aside and the console shows. Stop puts them back.
- Editor: the Library starts with the usual views. **See all views and symbols** shows the others.
- The arrow of a `DisclosureGroup` and of an `OutlineGroup` points down once open. It was drawn at a wrong place,
  without turning.
### Removed
- Editor: the **Selectable** and **Live** choice (Run, or Option-click, uses the app), the File and Quick Help tabs
  of the Inspector (deleting a file is in its context menu, the documentation under More options) and the path of the
  selection.

## 0.119.8: A new step with several values keeps the Inspector whole
### Changed
- Editor: the value and the screen of a new step are chosen in a menu, under their name. With several values, the row
  of choices was wider than the Inspector and cut it off on both sides.
- Editor, in French: the field of a new step says “Nouvelle valeur” and “Quantité”.
- Editor: a very long name in the Inspector goes past its end only. The start of each row stays in place.

## 0.119.7: Typing stays smooth with Lyoka 0.2.3
### Added
- Editor: the arguments of Lyoka's views are suggested, with the name each view takes first.
### Changed
- Veka ships Lyoka 0.2.3. Its scenes load and draw on their own thread, so typing and the rest of the editor no
  longer wait for them. The preview keeps its last picture while the code is incomplete.
- A view of a plugin that makes fewer or more states than the last time no longer stops a build with debug
  assertions (typing `Camera` in a `Scene` of Lyoka 0.2.2). The states it skips are kept, and a state is never given
  back as one of another type, which replaced the view by an error (`Docs/PLUGINS.md`).

## 0.119.6: The Inspector keeps its margins in French
### Changed
- Editor: the Inspector of a button is no longer cut off on both sides in French, even at its smallest width.
  **Add step** goes under **Behavior**, and the button that ends a new step is **Add**, as in the other forms.
- Editor: a step moves up and down with arrows, whose names show under the pointer.

## 0.119.5: A window closes at once when a change of state dismisses it
### Changed
- `dismissWindow()` called from `.onChange` closes its window right after the frame. It waited for the next event,
  such as a move of the pointer, and could then have closed another window of the app.
- Editor: **Save and restart** no longer leaves the former window beside the new one.

## 0.119.4: The editor offers to restart for the plugins of an opened project
### Changed
- Editor: a project opened with **Open…** whose file uses a plugin that is not loaded shows **Restart to see the
  preview** in place of "no plugin turned on in this project has the prefix `lyoka`". The button saves the file and
  restarts the editor on the project.
- The banner that offers to restart shows as soon as the project is opened, not only in **Add-ons and plugins**. It
  stays away when a plugin is missing, as a restart would not load it: the page says which one.

## 0.119.3: Suggestions by click and on long lines
### Added
- `plugin.vk`: `unlabeled` in `signatures` says what a view or a function takes first, without a label. The
  suggestions show it (`Camera("name", position, …)`) and write it (`Docs/PLUGINS.md`).
### Changed
- Editor: a click on a suggestion accepts it. It closed the list and wrote nothing.
- Editor: the list also opens on a line long enough to scroll the code, and lines up with the caret there.
- Editor: the line number follows at once when a suggestion adds an import.

## 0.119.2: The findings of the Design Check in French, and off the app while it runs
### Changed
- Editor: the orange outlines of the findings leave the canvas while the app runs, and come back with
  **Selectable** or **Stop**.
- Editor: the findings are in French when the editor is, in **Issues** and in the Inspector.

## 0.119.1: Panels after their first trial on a Mac
### Changed
- Editor: the Inspector is resized from anywhere on its edge, also beside a preview wider than its column. The part of
  the preview that is cut off took the click. The same goes for the scroll bars around the canvas.
- Editor: when the navigator closes, Run and Stop no longer pass over the arrows of the toolbar.
- Editor: the outline of the view picked on the canvas is in the accent color, no longer magenta.
- Editor, in French: the titles of “Save changes to…” and “Delete…” are translated.
- Icon Creator: the page fits the smallest window (760 × 480). The previews get smaller with their column, and scroll
  when it is too low.
- Icon Creator: a menu too wide for its row goes under its name, so the right panel keeps its margins in French.
- `.transition(.identity)`: the view appears at once in its place, even when its container still moves there.
- `veka/dock` 1.1.1: the space inside a tab is on the spacing scale.

## 0.119.0: One panel for every app
### Added
- `Panel("Inspector", isPresented: $open) { … }`: the panel every app shares, with its title, its Close button, its
  margins and its corners on still matter. `PanelHeader { … }` holds its own controls, `floating: true` lays it over
  other content (Escape closes it), `fullBleed: true` brings the content to its edges. In Rust, `Panel::new(…)`; in C
  and plugins, `veka_element("Panel", …)`.
- Veka Guidelines: VG-PANEL-01, build every panel with `Panel`.
### Changed
- Editor: the navigator, the Inspector, the debug area and the Library are the same panel. The Inspector has a title
  and a Close button.
- Symbols and Icon Creator: their side panels too.
- `.inspector(isPresented:)` shows a floating panel, no longer a flat column behind a line.
- `veka/dock` 1.1.0: zones and floating groups are panels. With an older Veka, they keep their look.
- A split view and a `NavigationSplitView` draw no line beside a panel. Its handle still shows under the pointer.

## 0.118.6: A hidden 3D scene no longer makes the windows draw
### Changed
- A scene that plays, or any GPU view of a plugin, no longer makes every window draw again and again while no
  window shows it, such as in the **Code** mode of the editor. It goes on when it is back.

## 0.118.5: Plugins and add-ons in the suggestions
### Added
- Editor: the suggestions include what the plugins of the project bring: their views (`Scene` with `use lyoka`,
  else `lyoka.Scene`), the arguments of these views, and their functions. In a block of a plugin, its views come first.
- Editor: they include the views of the project's add-ons, with their arguments. Accepting one the file does not
  import yet adds the import. `Fw.` lists the views imported `as Fw`.
- Editor: `import "` suggests the project's add-ons, and `use` its plugins.
- `plugin.vk` can say what its views and functions take, in `signatures` (`Docs/PLUGINS.md`). Dock does.
- MCP: `complete_vk` gives the same suggestions.
### Changed
- Editor: the list of suggestions shows over the whole window. The preview cut it.
- Editor: the arguments of the views written in the project's files are suggested too.
### Known issues
- The arguments of Lyoka's views are suggested once a version of Lyoka that describes them ships with Veka.

## 0.118.4: A dialog far from its button fades
### Changed
- A sheet or an alert that opens more than 320 points from the button that was clicked fades in its place, and fades
  when it closes. So does one that no button opened (closing the window, a shortcut). It crossed the window, which
  was distracting: for example the question about unsaved changes, from the window's close button. Near its button,
  it still comes out of it.
- `cargo xtask drive start` works right after a `stop` that had to end the app.

## 0.118.3: Run and Stop in one capsule, and one place for the issues of a file
### Changed
- Editor: **Run** and **Stop** share one capsule and stay in place. Stop is dimmed until the app runs; it came out
  of Run in a capsule of its own, which moved Run aside.
- Editor: **Issues** in the navigator (the warning symbol) shows the fix of each finding, one click away, and says
  when the Design Check is off.

### Removed
- Editor: the **Issues** tab beside **Console**, which listed the same findings.

## 0.118.2: Uninstalling a plugin no longer blocks the editor
### Changed
- Editor: **Uninstall…** on a plugin left the whole window empty, with « champ `sha256` absent ». It asks, then
  uninstalls.
- A project that used the uninstalled version goes on with another installed version it accepts, such as the one
  that comes with Veka: removing Lyoka 0.2.0 moves the project to 0.2.2. The editor offers to restart. Before, the
  package was turned off.
- Windows: a plugin can be uninstalled or replaced while it is loaded. Its library is deleted once no program uses it.

## 0.118.1: Line numbers and the cursor's place stay readable in a narrow window
### Changed
- Editor: with **Wrap lines**, a line whose first word does not fit after its indentation has its number beside
  that word. The number was alone, beside a row that looked empty.
- Editor: the place of the cursor under the code stays on one line. In a narrow window it is shorter (`8:13`)
  instead of breaking into four lines.

## 0.118.0: Plugins install in the editor, add-ons go into projects
### Added
- Veka's **Library** sorts packages by category: 3D and graphics, Layout, Effects and animation, Charts and data,
  Media, Developer tools, Other. So does the website. A package names its own with `category` in `addon.vk`,
  `plugin.vk` or the registry.
- **Install** puts a plugin in every installed Veka Editor it works with, each with its version. The page of the
  plugin says which ones.
- **Add to project…** copies an add-on into the project you choose and activates it, once you accept its
  permissions.
- Editor: **Add-ons and plugins** has the same categories, a search, and **In this project** for what the project
  uses. **Open the Library** goes to Veka.
- Veka Guidelines: VG-LIBRARY-04, install tools in the app and add content to a project, and VG-LIBRARY-05, sort
  packages by category.
### Changed
- Editor: a switch turns an add-on or a plugin on or off in the project, in place of **Activate** and
  **Deactivate**.
- Library: the filter by add-on or plugin became the categories. Each package still says which it is.

## 0.117.0: Panels come out of their buttons
### Added
- `.transition(.zoom(sourceID: "library"))` with `.matchedTransitionSource(id: "library")` on a button, as SwiftUI's
  zoom transition: a drop of matter leaves the button, holds on to it for a moment, and becomes the panel. It goes
  back the same way, and turns back when clicked again. In Rust, `Transition::zoom("library")` and
  `.matched_transition_source("library")`; in C, `veka_transition_zoom` and `veka_matched_transition_source`. With
  « Reduce motion », the panel fades.
- Editor: the Library comes out of **+**; the navigator, the inspector and the debug area come out of their buttons,
  while the panes beside them slide.
- The sidebar of a `NavigationSplitView` comes out of its button (the hub, the documentation), and the panel of
  `.inspector(isPresented:)` out of the button marked `.matchedTransitionSource(id: "inspector")`.
- A sheet or an alert put on a whole window comes out of the button that was clicked to open it.
- The menus of a `MenuBar` grow out of their titles, as the other menus.
- A `DisclosureGroup` opens and closes with an animation.

### Changed
- A menu, a picker, a date or color picker, a popover or a sheet that closes takes its content back with it. The
  content vanished at once, and an empty surface went back. The surface also passes over the views around the button;
  those drawn after it covered it.
- Pickers, text fields, forms, calendars and the code editor stay in one piece while an animation moves them. Their
  bar or their text stayed behind, or went ahead.
- The panel of a `ColorPicker` comes out of its swatch, not of the whole row.
- The line between two panes of a split view follows the panes while they move.

## 0.116.3: Line numbers stay beside their lines in the code editor
### Added
- `AppTextSystem`: measures a text outside a surface with the fonts of the app, as a surface lays it out.

### Changed
- Editor: a long line no longer shifts the line numbers under it. The numbers were placed with Veka's own font,
  not the system's monospaced one that the code is drawn in, so the code could wrap where they did not expect it.

## 0.116.2: The Library shows the plugins that come with Veka
### Added
- Veka and the website: Dock and Lyoka are in the **Library**, marked **Comes with Veka**. There is nothing to
  install: the page says where to activate them. Lyoka had left the Library in 0.114.0.
- Veka Guidelines: VG-LIBRARY-03, keep showing what comes with the app.
### Changed
- Editor: screen readers say the names of the plugins' panels in the language of the editor, as their tooltips do.

## 0.116.1: The Lyoka panels follow the Veka Guidelines
### Changed
- Veka ships Lyoka 0.2.2. In the editor, **Lyoka Scene** shows a symbol, an indentation and the kind of each node.
  **Lyoka Properties** has sections, a switch for autoplay, a segmented picker for the speed and aligned − / +
  buttons. The buttons were centered, with uneven widths.
- Both panels are in French when the editor is.

## 0.116.0: Veka's apps with the native controls, sidebars without lines, and a morph on Run
### Added
- `Picker`: a choice can be a `Label` or a symbol, its icon alone with `.labelStyle(.iconOnly)`, and have its own
  `.help` tooltip. In Rust, `picker_of(title, choices, index)`.
- `Menu("More", systemImage: "ellipsis")`: a symbol on the button of a menu, alone in a circle with
  `.labelStyle(.iconOnly)`. In Rust, `MenuWithIcon`.
- `.listStyle(.sidebar)` (`ListStyle::Sidebar`, `Sidebar` in C): rows without lines, the chosen one a capsule.
- Editor: **Stop** grows out of **Run** while the app runs, and goes back into it.
- Hub and editor: tools, the Library, tabs, projects and installed versions come and go with a short animation.
  A package's symbol moves from its card to its page. With « Reduce motion », they only fade.

### Changed
- The list in the sidebar of a `NavigationSplitView` has the sidebar style by itself. `.listStyle(.plain)` on the
  list gives it its lines back.
- Editor: the modes, the navigator, the inspector, the debug area and **Selectable** / **Live** are native segmented
  pickers, named to screen readers. Each was a row of buttons painted by hand.
- Editor: the Symbols are one of the navigator's choices, and another choice leaves them. A tab picked in the closed
  debug area opens it.
- Editor and hub: the toolbars, sidebars and cards lie on the ground of the window, so they stand out in light mode.
  They were white on white.
- Hub: the « More » menus are a round « … » button.
- Symbols and Icon Creator: the categories and the layers are native lists, with the arrow keys.
- A `Label` that shows its icon alone gives its hidden title no room.
- `ViewThatFits`: the variants that are not shown no longer take clicks. They lay over the one shown: a click on the
  left of the search field of the Symbols took its focus away.
- Hub: a project removed from the list leaves the page at once. It stayed until another page was opened.
- Hub: the list of the Library and the page of a package no longer show over each other for a moment.
- Editor: Run and Stop slide with the row they are in, never over its other buttons. With reduced motion, a leaving
  shape of a `materialGroup` goes at once when another view takes its place, instead of fading over it.
- Icon Creator: the buttons under the layers have the same size, and « + » is a circle.
- Compiler messages: "expected an expression", "expected an end of line".
- Screen readers: a label given after a shortcut, a size or a tint is the one of the control itself. They found a
  group and a button with the same name.
- The sidebar button of a `NavigationSplitView` and the back button have a name and a tooltip.
- Edit menu: « Annuler la saisie » in French, instead of « Annuler Typing ».

## 0.115.0: Even, round and livelier controls
### Added
- `.control_size(ControlSize::Small)` in Rust, `.controlSize(.small)` in `.vk`, `veka_control_size` in C: the
  size of the controls of a subtree, from `Mini` (20 points) to `ExtraLarge` (48).
- Veka Guidelines: VG-BUTTON-04, icon-only actions are circles, and VG-CONTROL-03, one size per row.
- Animations: the light of a button rises and fades under the pointer, the highlight of a menu and the disk of a
  calendar slide, the focus ring closes in on its field, a determinate progress bar glides to its value. They
  are immediate with reduced motion.

### Changed
- Buttons, menus, pickers, steppers, text fields and date fields have the same height, 32 points, and even
  margins. Each kind of control had its own height.
- A button that shows only a symbol is a circle. So is a menu that shows only "…".
- Abstract Waves: the toggle has a wide thumb, one-line fields are capsules, and a pressed button of a control
  group takes color. Secondary buttons and menu buttons have the same thin edge and light tone: they could not be
  seen on white.
- `DatePicker` in graphical style: the calendar stays open while days are picked, as Apple's. A click beside it,
  Escape or Return closes it. The arrows move the day, Page Up and Page Down the month.
- Abstract Waves: a popover or a sheet that closes no longer shows the text of its button twice.
- Abstract Waves: tooltips are opaque and popovers nearly so. The text under them showed through and hid small
  text, such as the days of the week of a calendar, which are also darker.
- Abstract Waves: in dark mode, sheets, popovers and menus are equally opaque. Light text behind them showed
  through.
- The ambient background is not drawn, and asks for no new picture, while an opaque content hides it.
- Abstract Waves: a prominent button no longer shows pink glints at its ends.
- `ColorPicker`: its fields show the whole value, “255” was cut. The inline channels go under the title when the
  row is too narrow, as in the Inspector of the editor.
- Text is centered on the height of its capitals. It was 2 points too high in controls.

### Known issues
- An app that sized or padded its icon buttons by hand keeps those values: remove them to get the circle.

## Round corners, and the right view on the canvas
### Added
- Editor: a file with several views has a menu above the canvas to pick the one shown.
- `HSplitView` and `VSplitView`: a panel that takes no room (`maxWidth: 0`) hides with its handle, keeps the
  states of its views, and comes back with the size it had.

### Changed
- `.cornerRadius(…)` and the clips of a `Canvas` cut round corners. They cut a rectangle: pictures, cards,
  the editor's tabs and the thumbnails of its **Assets** had square corners. At most two rounded clips apply, one
  inside the other; a rotated one still cuts its bounding box.
- Editor: the canvas shows the view named after the file. In a file other than the entry one it showed the last
  view written, and a click on the file's thumbnail changed nothing.
- Editor: with an error in the code, the error banner over the preview is easy to read. The window buttons and the
  title of the previewed window showed through it.
- Editor: going through **Code** (⌘3 / Ctrl+3) keeps what the previewed app holds.
- Editor: the code is on a plain background. With the focus, pieces of a field's ring showed in its four corners.
- Editor: the canvas has one color around the previewed window, the **Assets** start at the top of their area, and
  the bar above the code keeps its height in **Code**.
- Editor: the titles of the file and folder dialogs are in the language of the editor.
- macOS: the editor that **Restart** opens comes to the front. It opened behind the other apps.
- `.allowsHitTesting(…)`: the views inside keep their state when its value changes.

## Test an app by commands, without controlling the screen
### Added
- `cargo xtask drive`: opens a development build of Veka Hub, the editor, an example or a `.vk` file, then
  clicks, types, drags, resizes, runs menu lines and takes pictures of its windows. It needs no permission of
  macOS and reaches no other app. Released builds do not contain it. See `Docs/TEST_DRIVER.md`.
- `App::drivable(false)`: keeps a second app of the same process, such as a splash screen, out of these tests.

### Known issues
- It does not test what the system draws or sends: the menu bar of macOS as it looks, the title bar, the
  trackpad, the Open and Save panels.

## 0.114.0: Lyoka ships with Veka
### Added
- **Lyoka**, the 3D plugin, is now an official plugin, `veka/lyoka`, and comes with Veka Editor and the `veka`
  command on Windows and macOS, like Dock: nothing to install, a project activates it under **Add-ons and
  plugins**. Its `lyoka` command and MCP server come with it.
### Changed
- Projects, `veka.lock` files and installed copies that use the former id, `theminiboss/lyoka`, keep working as
  they are. Veka writes the new id the next time it saves the project; an older Veka does not know it.
- The list of add-ons and plugins shows the copy that the project uses. With an older copy in the library, it
  showed that copy's version instead of the one that comes with Veka.
- Editor: the titles and texts of the Lyoka panels are translated into French.
- The downloads of Veka Editor and of the `veka` command are larger: about 11 MB on Windows, 24 MB on macOS.
### Removed
- Lyoka is no longer listed in the **Library**: there is nothing to install.

## 0.113.14: Sharper symbols, legible at heavy weights
### Added
- Veka Guidelines: VG-SYMBOL-03, the weight of a symbol.

### Changed
- The round ends and corners of lines, and the dots, are smooth. They were cut or speckled, in symbols and in
  every path stroked with round caps or joins (`Canvas`, charts).
- Filled paths have smooth edges, holes included, such as the check of `checkmark.circle.fill`. They were
  jagged and a little too heavy.
- Symbols that follow the text sit on the pixels: the same symbol looks the same wherever it is, and its lines
  are sharper on a screen at 100%.
- Symbols heavier than regular keep their details apart: the main shape takes the weight, and the lines of
  `trash`, the hole of `gearshape` or the head of `person.crop.circle` stay lighter instead of closing up. The
  check of `checkmark.circle.fill` thickens with the weight. It became thinner.
- A symbol that Veka draws in a circle, square or rectangle (`bell.circle`) is a little larger, with finer lines.
- Hierarchical symbols: layers of the same role that overlap no longer show darker or lighter spots where they
  meet, and the fingers of `hand.raised` have the color of the hand.
- The gear of badges such as `bell.cog` is drawn with finer lines, at every weight.
- The gap along the slash of `bell.slash` is a little narrower.
- `bell.badge` and `envelope.badge` carry a dot, red in multicolor, and `app.badge` is an app icon with a dot. The
  first two showed an exclamation mark, the last one a window.
- `square.and.arrow.up` is a box with an arrow going up, as on Apple's systems. The three linked dots it showed
  are still there as `share`.

## 0.113.13: A view keeps its state when the views before it come and go
### Changed
- `.vk`: an `if` without `else`, or a `ForEach` that grows, no longer resets the views written after it. A
  counter, a field being typed in or a scroll position below a banner that appears now stays as it was, in
  stacks, lists, forms, sections, lazy stacks and at the root of a view.
- `.vk`: a body that has a condition or a loop beside other views is always stacked, also when it shows a
  single view. The two branches of an `if` / `else` share their place, as before.

## Tests no longer depend on the user library
### Changed
- CI runs the tests with an empty user library (`VEKA_LIBRARY`), not the one of the machine.
- The test of installing packages looks at the project's own packages only. It failed on a machine whose user
  library holds one, such as the Mac that runs the tests.

## 0.113.12: The preview keeps its state while the editor changes around it
### Added
- `VkPreview(document: path)`: the document the text comes from. Another one starts the preview fresh, even
  with the same views.

### Changed
- Editor: what the previewed app holds, such as a counter or the text typed in a field, now stays when the
  window is resized, when the navigator, the inspector or the debug area shows or hides, when switching between
  **Design** and **Side by side**, and while the code has an error. It went back to its first values.
- Editor: **Run** (⌘R / Ctrl+R) starts the previewed app again from its first values, like the toolbar button.
- A `VkPreview` inside a closure, such as `GeometryReader`, keeps its state when the views around it change.

## 0.113.11: A project without a Ressources folder opens
### Changed
- The editor opens a project that has no `Ressources/` folder. It showed the file tree and stopped there: the
  entry file stayed closed, the problems were not listed and the status line stayed on **Ready**.

## 0.113.10: 3D views of plugins show from the first frame on macOS
### Changed
- macOS: a GPU view of a plugin, such as a **Lyoka** scene, stayed empty until it was animated: Veka erased the
  first frames the plugin drew. It now shows as soon as it opens, and after a resize.

## 0.113.9: Texts follow a change of language, exported apps declare theirs
### Changed
- Texts that a `.vk` view works out with `String(localized:)` follow a change of language right away, such as
  **Hide navigator** in the editor's **View** menu or **Saved** under the canvas. They kept the previous
  language until their view changed for another reason.
- Choosing a language for the first time no longer starts the views under `.locale(…)` over. In the editor,
  leaving **View > Language > System** reset the window, and changes not saved yet were lost.
- The same holds for the other `.vk` modifiers that a value turns off: `.colorScheme(.system)`,
  `.underline(isActive: false)`, `.strikethrough(isActive: false)`, `.scrollClipDisabled(false)` and
  `.keyboardShortcut("")`. Changing their value no longer starts the views inside over.
- The editor's status line says which project is open in the language shown.
- A macOS app exported from a project with translation catalogs declares their languages, so that the lines
  macOS adds to its menus are in that language too.
- A highlighted destructive menu line, such as **Remove…**, is written like the other highlighted lines. It
  stayed red on the highlight, which was hard to read.

## 0.113.8: Icon Creator fixes, and Lyoka in the Library
### Added
- The **Library** of Veka Hub and of the website lists **Lyoka** (`theminiboss/lyoka` 0.2.0), the 3D plugin for
  Windows and macOS: **Install** it, then activate it in your project.
### Changed
- The buttons of the layer toolbar overlapped: a click on **Bring forward** sent the layer back, and one on the
  right edge of **Send backward** deleted it. A plain button's margin now gives way to a smaller frame.
- The background's Abstract Waves no longer seem to run over the symbols: a layer made of waves has them
  mirrored, and Liquid Glass shows their color through without their lines.
- **+ > Symbol** adds a layer even with a symbol layer selected, instead of replacing its symbol (**Change
  symbol…** still does that).
- The editor's export window names the system as it is written (macOS, Windows, Linux).
- A slider step redraws the preview faster, about 1.5 times for the waves and the size on a Mac mini
  (17 ms to 12 ms): the graphics pipelines are kept from one picture to the next.
- **Highlights** now shows on a white layer of Abstract Waves: it also sets how strongly its bands stand out.

## 0.113.6: French menus, documentation tables, glass edges and destructive menu lines
### Changed
- The standard menus (**File**, **Edit**, **View**, **Window**, **Help**) and their lines (**Undo**,
  **Copy**, **Close**, **Quit**…) are translated into French in an app that speaks French, as the custom menus
  already were: in the editor under **View > Language > Français**, and in the hub on a French system.
- Choosing **Remove…** in a menu now closes it. A line marked destructive was not treated as a menu line:
  it ran its action, left the menu open and could not be reached with the arrow keys. It now closes the
  menu like any other line, and its text is red. This applies to every menu and context menu.
- In the hub, an open **More** menu belongs to its version or its project. When a row above it goes away,
  the menu no longer moves to the next one, where it could remove the wrong version.
- Screen readers can choose the rows of a list with a selection, such as the hub's sidebar.
- The parameters of a view or modifier page are one short paragraph each (name, type, required or optional,
  then the description) instead of a four-column table, which did not fit a narrow window.
- In Markdown pages (documentation and wiki), a word longer than its line now goes on to the next one instead
  of running over its neighbours or past the edge of the window.
- Glass buttons and capsules no longer show fragments under their bottom edge (dots and dashes, light in dark
  mode): the very steep edge of Abstract Waves bent light from far around, such as the text of another row. An
  edge now reads no farther than 32 points and shows what is right outside it past that, and its two colors are
  split by 6 points at most. The look is otherwise unchanged.
- The Figma shader of the waves has the same fix: give the new `figma/shader/waves-refraction.ts` to Figma's
  agent to update a file that has it.

## 0.113.3: Bar buttons stay in place, preview windows keep their content
### Changed
- macOS: dragging a button of the editor's top bar (**Navigator**, **Run**…) no longer carries the window along
  and then presses the button. The empty places of the bar still move the window. This holds for every app
  with a hidden or custom title bar and a `.windowDragArea()`.
- macOS: the window buttons placed in an app's own bar stay there when the appearance changes
  (`preferredColorScheme`, or the system's light and dark).
- A preview window (`VkPreview(window: true)`, the editor's canvas) cuts content larger than it, as a real
  window does: it no longer draws over its title bar, or takes clicks there.

## 0.113.1: Elastic views visibly reach toward the pointer
### Changed
- A held `elastic` view now reaches toward the pointer: the side near it moves out by up to 12 points while the
  far side holds, on both axes for a diagonal pull. Its stretch used to keep its area, which was hardly
  visible and all but cancelled on a diagonal. Buttons are unchanged.
- Pressing a button inside an `elastic` view now deforms the view too, and the button still clicks: the
  editor's toolbar capsules answer their buttons.
- An `elastic` view stops 1 point short of the matter and controls beside it, and of the window's edges.
- A morph clicked again on its way (`.material_id`) turns back from where it is, at its speed: a shape on its
  way out no longer jumps to its full size when its view comes back, and quick clicks leave no copies behind.
- A view removed while its transition is still bringing it in keeps its speed under a spring.
- A spring no longer makes a shape flash apart from its neighbour as it grows out of it.

## 0.113.0: Your own Abstract Waves in icons
### Added
- Icon Creator: the look of the Abstract Waves of the background and of each layer is yours. **Colors** (the
  palettes of Veka, or **Custom** with your own **Waves color**), **Wave size**, **Relief**, **Highlights** and
  **Variation** (which moment of the moving matter is kept). Icons made before look the same.

### Changed
- Icon Creator: a layer's **Material** menu is now under its color.

## 0.112.1: Figma kit: light waves after a first update
### Changed
- In a file that held an earlier draft of the Figma kit, **Create or update the kit** left the waves of a surface
  very pale in light until the kit was switched to dark and back: switching no longer paints an old picture over
  the live waves.

### Known issues
- With the live waves, an instance of a surface made larger than its component is cut about 4 points short on its
  right and bottom sides (see `figma/README.md`).

## Releases are no longer deleted
### Changed
- The Releases workflow keeps every test build; it used to delete all but the 10 most recent.
- With many test builds, Veka, the editor's updater and the Downloads page of the website still find the latest
  stable Release, and the page still lists every change since the previous one.

## 0.112.0: The editor and Symbols answer a press
### Changed
- The capsules of the editor's toolbar, navigator and canvas stretch under a press, then settle. With reduced
  motion they stay put.
- On the Symbols page, in the editor and the hub, the large preview is a card of matter: press it to play the
  symbol's effect.

## 0.111.0: Abstract Waves in icons, the layer toolbar and the tool cards
### Added
- Icon Creator: a symbol or SVG layer can be made of **Abstract Waves** (inspector, **Material**: None, Liquid
  Glass or Abstract Waves), and the background can have **Abstract Waves** over its colors. The icon files are
  written with them, drawn still.
- Icon Creator: a layer toolbar at the bottom of the sidebar. **Bring forward**, **Send backward** and
  **Delete layer** grow out of the add button when a layer is selected (experimental `.material_union` and
  `.material_id` of 0.110.0).

### Changed
- Icon Creator: the reorder and delete buttons moved from the inspector to the layer toolbar, and the Liquid
  Glass switch is now the **Material** menu.
- Veka, **Tools** page: a tool's card opens it wherever it is pressed, and swells under the press
  (experimental elastic matter).
- Veka Guidelines: VG-MATERIAL-06 and VG-IDENTITY-02 cover these uses.

## 0.110.0: Abstract Waves on custom views (experimental)
### Added
- Experimental, after SwiftUI's *Applying Liquid Glass to custom views*, in Rust and in `.vk`:
  - `.material_union(id)` (`.materialUnion`): views of a material group make one shape, even apart.
  - `.material_id(id)` (`.materialID`): the shape of a view that appears or disappears during an animation
    grows out of its neighbour and goes back into it. `.material_transition` (`.materialTransition`) picks
    `matchedGeometry`, `materialize` or `identity`.
  - `elastic` on Abstract Waves (`.abstractWaves(elastic: true)`): pressed, any view swells and stretches
    toward the pointer, as a button.
- Example `cargo run --example vk -- abstract_waves_custom`.
- Veka Guidelines: VG-MATERIAL-06, unite and morph only the shapes that act as one tool.

### Known issues
- These APIs are experimental and may change. The C API does not have them yet.

## 0.109.0: Figma kit
### Added
- A **Veka kit for Figma** (`figma/`): a plugin that creates and updates Veka's components in a Figma file (buttons,
  toggle, slider, stepper, segmented picker, text field, menu and surface), with their colors and sizes as variables,
  in light and dark, including on Figma's free plan.
- The kit is read from what Veka draws: `cargo xtask figma-kit` regenerates it, and the tests fail when a control
  changed without it.
- Abstract Waves as a Figma shader (`figma/shader/`): with it, the waves of the kit bend what is behind them.
- Veka Guidelines: VG-FIGMA-01, mock up Veka screens with the kit.

### Known issues
- With the live waves, an enlarged surface can stop a few points short of its right and bottom edges.

## 0.108.0: The SDKs without the editor, panels of Abstract Waves, and every script
### Added
- Veka's **Installs** page installs the veka command (`.vk` apps, without the editor) and the C and C++ SDK
  on their own, next to Veka Editor, each with its size, progress and Retry.
- For Rust, the page shows the `Cargo.toml` line of the latest Release, with **Copy**.
- Each Release also holds the command and the SDK as archives of their own (`VekaCLI-…-cli.zip`,
  `VekaSDK-…-cpp.zip`), to use without Veka.
- `GroupBox`, as in SwiftUI: related content on a card, with an optional title. In Abstract Waves the card is
  a still panel of matter; `.controlStyle(.classic)` keeps a flat card.
- `.material(.panel)`: the same still, neutral matter under any view. It draws no new frame at rest, and a
  `List` on it paints no background of its own.
- On Windows and macOS, the system's fonts draw what Veka's font lacks: Arabic, Hebrew, Chinese, Japanese,
  Korean, emoji and symbols such as ⌘, ⇧, ✓ or ├. These texts were invisible. Veka's font, or the app's, stays
  the main one; the system's fonts are read only once a text needs them, and are not picked by their name.
- Emoji are drawn in color, and PDF export embeds them as pictures.

### Changed
- The editor's archive no longer holds the C and C++ SDK, which the editor never used: about two thirds less
  disk space. Veka copies the SDK of an editor installed before, so whoever had it keeps it.
- Veka no longer installs the editor by itself at first launch: it opens on **Installs**.
- `VEKA_SDK` points to the installed SDK, and the Windows `PATH` entry to the newest veka command
  (`%LOCALAPPDATA%\Veka\bin`).
- The `veka` command finds the plugins shipped with Veka, as `veka/dock`.
- `veka editor`, from the command installed on its own, opens the editor Veka installed.
- `NavigationSplitView` draws its sidebar as a floating panel of Abstract Waves (flat in the classic look).
- In Veka, the cards of the Projects, Library, Installs and Tools pages are `GroupBox`es.
- In Veka Editor, the navigator and the capsules of the toolbar are matter. The code, the canvas and the
  debug area don't change.
- In French, the reference pages of the Documentation window say **Vue** and **Modificateur**, as the Quick
  Help card does.
- A style naming a font family that no registered font has shows Veka's font, instead of no text.
- Variable fonts are drawn at the weight the text asks for.

### Known issues
- Not tried by hand on Windows and macOS yet.
- The veka command still holds the editor's code (`veka editor`), so it isn't much smaller than the editor's
  program.
- Chinese characters take their Chinese shapes, unless the text also holds Japanese kana.
- On Linux, only the fonts the app registers are used.

## 0.107.0: Tools: Icon Creator
### Added
- **Icon Creator** in Veka's **Tools** page: an app's icon from a background and layers (symbols, SVG and
  images) with a Liquid Glass look and shadows, previewed on light and dark backgrounds and at 64, 32 and 16
  pixels. It writes the project's icon for macOS (PNG) and for Windows (ICO).
- Exporting a project for Windows gives the program the `.ico` next to the project's icon.
- `ImageRenderer::is_opaque(false)` draws a view without the window's background behind it, as `isOpaque` of
  SwiftUI.

### Changed
- Screen readers and the keyboard only reach the variant that `ViewThatFits` shows: in a window, Veka Symbols
  had a second, invisible search field and Import button.

## 0.106.1: Fixes from the Mac trials of Quick Help and the Learn page
### Added
- `NavigationSplitView(sidebarToggle: false)` (`sidebar_toggle` in Rust), for a split view inside another one.

### Changed
- **Open Documentation**, on the Quick Help card and in the inspector, opens the page. A system function written
  alone in a `.vk` action (`showDocumentation(id)`, `writeFile(…)`) now runs, instead of stopping the action.
- The Quick Help card stays inside the code, so its close button is whole, and its summary is formatted
  instead of showing Markdown's marks.
- In French, the layer editor of Veka Symbols, the **Copy** button of code blocks and the wiki's own pages are
  translated, and **Delete symbol…** stays on one line.
- Veka's **Learn** page has one sidebar button, and a wiki page being written fits the smallest window.

## 0.106.0: Tools: Veka Symbols in Veka
### Added
- **Tools** page in Veka, with **Symbols**: the same page as in Veka Editor, over the whole window, with
  **Tools** to come back.

### Changed
- Veka Symbols is no longer an app of its own: the editor's archive and `VekaEditor.app` don't ship
  `VekaSymbols`, and updating Veka removes its old Start menu shortcut.
- In a narrow window, **Import SVG…** goes under the search field of Veka Symbols.
- The French texts of the Windows installer say « tu », like the rest of Veka.

## 0.105.0: Learn: the documentation and project wikis in Veka
### Added
- **Learn** page in Veka: the guides, the Guidelines and the reference of views and modifiers, searchable, as
  in Veka Editor.
- **Project Wiki** in a project's **More** menu: reads and writes the project's wiki without opening the editor.

### Changed
- Veka's sidebar follows the order of its design: Projects, Installs, Library, Learn.
- The two French messages of the documentation that said « vous » now say « tu », like the rest of Veka.

## 0.104.0: Quick Help in the editor
### Added
- Option-click a name in the code (Alt-click on Windows) to see what it is: a card shows its summary and its
  parameters, and Open Documentation turns the Documentation window to its page. The cursor doesn't move, and
  Escape, Close or typing puts the card away.
- The inspector's Quick Help tab shows the same summary for the selected view, with Open Documentation.
- `.onOptionClick { click in }` on a `TextEditor` (`on_option_click` in Rust, `veka_on_option_click` in C), and
  `docsQuickHelp(code, offset)` and `showDocumentation(id)` in `.vk`.

## 0.103.2: Veka Documentation after its first trial on a Mac, and the Symbols page's layout
### Changed
- Code is set in the system's monospaced font (SF Mono or Menlo on macOS, Consolas on Windows, DejaVu Sans
  Mono on Linux) in the documentation, the code editor and every app Veka runs. `set_monospace_font` picks
  another, and `.monospaced()` now applies to text editors too.
- A link clicked in the preview while editing a wiki page opens its page, instead of going to the system.
- The Title field of the New Page dialog takes the typing as the dialog opens.
- Back and Forward also answer Cmd+Left and Cmd+Right (Ctrl on Windows): Cmd+[ can't be typed on a French
  keyboard.
- The window speaks French, in the language of Veka Editor (View > Language). The pages stay in English.
- The rows of lists and lazy stacks read the language and the environment of their container.
- A `.focused` state set as a sheet opens reaches the field of the sheet.
- `.help` tooltips are translated, like the other texts.
- A `GeometryReader` whose content becomes another kind of view no longer crashes the app.
- The search field gives way to **Import SVG…**, which stays on one line in French; the count is under them.
- While a symbol's layers are edited, the categories give their room to the editor: its buttons and settings
  are no longer cut by the inspector.
- The editor's confirmations ("Saved …") show under its buttons, without closing it.

## 0.103.1: Fixes from the trials on a Mac: menus, dialogs, Symbols, the editor and VoiceOver
### Added
- A date field is one element for screen readers, named by its picker, with its date as value.
- « Learn Spelling », « Ignore Spelling » and « No Guesses Found » in French in an app with a French string catalog.

### Changed
- Sheets and alerts keep an almost opaque base under their matter, however clear it is tuned: the buttons behind
  them no longer show through their text.
- A click on a menu line leaves the focus in the text field: Undo works right after a spelling correction.
- A popover tip stays beside its view in Veka's look, instead of taking its place.
- The Library's **Symbols** tab: a long name is cut in its middle, so the list stays in its column and its icons
  stay in sight.
- **My Symbols** no longer shows a built-in symbol when its exact name is typed.
- One result reads "1 symbol" ("1 symbole"), and one variable layer reads in the singular.
- `ContentUnavailableView::search` speaks the app's language: the framework ships its French texts, used by any
  app with a French string catalog (Veka, Veka Editor and yours). An app's own entry for `No Results for “%@”`
  or the other keys wins.
- In French, the Symbols page's confirmations (saved, imported, deleted, exported) and the titles of its file
  dialogs (import and export) are translated.
- Veka Editor's status messages and Console lines (opened, saved, added, started, stopped…) are in French in the
  French interface.
- In `.vk`, a text written by an action (`String(localized:)`, an interpolated string) is translated in the
  language of its view (`.locale`), not only in the system's. In Rust: `with_language`.
- A previewed window larger than the canvas scrolls instead of being cut on the sides.
- macOS: an action of a screen reader (VoiceOver, AXPress) runs at the next turn of the run loop. A button
  that opens a native panel no longer crashes the app.

### Known issues
- The other standard menu lines of the framework stay in English unless the app translates them.

## 0.103.0: The Library: add-ons and plugins in Veka and on the website
### Added
- **Library** page in Veka: search the add-ons and plugins, install, update and remove them. Each download is
  checked against its sum, and Veka asks before installing a plugin. Installed packages stay listed offline.
- **Library** on the website, with a page per package and an **Install** button that opens it in Veka
  (`veka://library/<author>/<name>`). A link installs nothing by itself.
- The registry, `registry/`: anyone can list a package with a pull request (`Docs/VEKA_LIBRARY.md`), checked by
  `cargo xtask registry`.
- `veka/fireworks`, the first official add-on: a `Fireworks` view.

## 0.102.0: Rich text editing
### Added
- `TextEditor` on an `AttributedString`: the selection keeps its styles; ⌘B, ⌘I, ⌘U and ⌘⇧X (Ctrl on Windows)
  bold, italicize, underline and strike; with nothing selected, the style goes to what is typed next.
- `.commands(TextFormattingCommands())`, the « Format » menu, and `.attributed_text_formatting_definition(…)`
  to limit the styles.
- Copy and paste keep the styles between Veka fields; on macOS and Windows the text is also copied as RTF.
- `AttributedString::to_markdown()`, `to_rtf()` and `from_rtf()`.
- `.vk`: `TextEditor(text: $notes, markdown: true)` and `TextFormattingCommands()`. C: `veka_rich_text_editor`
  and `veka_format_menu`.
- Guide "Éditer du texte riche" ("Edit rich text").

### Known issues
- A rich editor does not check spelling yet.
- The clipboard formats have not been tried on a real Mac or Windows machine.

## 0.101.0: The guides inside Veka Documentation
### Added
- **Get Started**, **Concepts**, **Guides**, **Reference**, **Examples** and **Troubleshooting** in Veka
  Documentation: the guides of the website, in English, with their code in Rust, `.vk` and C. Links between
  guides open in the window; links to the rest of the website open in the browser, in French.
- The English text of these guides, in `site/content/en/docs`.

### Changed
- The website publishes a language once it has its home page: English is not published while only its guides
  are translated.
- Two samples of the content transitions guide now compile (`let mut`, and `#include <stdio.h>` in C).
- `cargo xtask site` reads a Windows checkout, whose lines end with `\r\n`.

## 0.100.0: Veka Editor's window, redesigned like Xcode with a few touches of Unity
### Added
- A navigator sidebar that runs to the top of the window, with the files, the Outline, Symbols, the search and the
  issues, a filter and a **+** button.
- A toolbar with the project and what it is doing, a destination menu (platform, size, appearance), the **Library**,
  the three modes and the **Inspector**; tabs for the open files and a bar that says which view is selected.
- A **debug area** with the project's screens and pictures (**Assets**), a **Console** and the Design Check's
  **Issues**. The bottom panels of plugins join it as tabs, their center panels sit on the canvas.
- **Run** (Cmd+R, Ctrl+R) tries the app on the canvas, **Stop** (Cmd+.) puts its values back.
- The Inspector's **File** and **Quick Help** tabs, next to the attributes.
- The **borderless** button style (`.buttonStyle(.borderless)`): a tight button for toolbars.
- `WindowDesc::window_buttons`: where macOS puts the window's buttons when the title bar is hidden.
- Veka Guidelines: the editor's window, in Designing in Veka Editor.

### Changed
- The editor's window has no system title bar on macOS and Windows. On Windows and Linux its menus have the top row.
- The **Library** floats over the canvas, and steps aside when a view is dragged out of it.
- The add-ons and plugins of the project open from the bottom of the navigator.
- A project with no remembered mode opens Side by side instead of Code.
- An empty state (`ContentUnavailableView`) wraps its text in a narrow panel instead of being cut.
- `.keyboardShortcut(".")` was ignored in `.vk`: a dot is now a key, so **Stop** answers Cmd+. (Ctrl+.).

## 0.99.1: Fixes from the first trials on a Mac
### Changed
- A document app opens no window for one of its `.vk` views beside its documents'.
- In a short window, a sheet or an alert keeps its padding and takes a smaller margin.
- Right to left, the field of a `DatePicker` still reads year, month, day, and the calendar is mirrored.
- `ShareLink`: the share sheet points at the button after the view was evaluated again.
- Documents: « Save » no longer offers the extension twice on macOS, and Undo comes back to what was saved.
  `break_typing_coalescing()` does the same for an app that saves by itself.
- The ambient background of a window reaches its edges when the root view is smaller than the window.
- Right to left, `Picker` draws and takes clicks where its texts are.
- Screen readers: the segments of a `Picker` are radio buttons, and pickers say their name.
- Spell checking uses the checker of macOS and Windows: `.spell_checking(true)` did nothing in an app.
- `MenuBarExtra`: its menu is built again after a choice (a checkmark, a title that changes).
- A `.vk` shader in error with an invalid `args:` value no longer rebuilds the view at every frame.
- `.popover_tip`: the bubble is as wide as its content, its close button at the trailing edge.

### Known issues
- Screen readers cannot write into a text field through its selected text (`AXSelectedText`).
- Arabic, Hebrew, Japanese, Chinese, Korean and emoji are invisible: only the embedded font is loaded.

## 0.99.0: Veka, the hub: it installs Veka Editor and keeps it up to date
### Added
- **Veka**, the hub, in English and French. Its **Projects** page lists recent projects, creates and opens them;
  its **Installs** page keeps several versions of Veka Editor side by side, each download checked, with release
  notes and removal. A project opens with the version it was last opened with.
- Veka installs the latest editor by itself the first time, and offers its own updates at the bottom of its
  sidebar.
- Releases hold the editor archive that Veka installs, next to the setup.
- Veka Editor lists the projects it opens in Veka; installed by Veka, it leaves updates to it (**Check for
  Updates** opens Veka).
- Veka Guidelines: VG-DOWNLOAD-03 to VG-DOWNLOAD-05, for installed versions and the first launch.

### Changed
- **The setup installs Veka instead of the editor.** Updating an existing installation removes the editor files
  from Veka's folder, and Veka then downloads the editor. Projects are not touched.
- A double-click on a `.veka` project goes through Veka, which opens it in its editor version.
- The `veka` command and `VEKA_SDK` point to the newest editor, in Veka's data folder.
- `.vk`: field placeholders written between quotes are translated (`TextField("Search", text: $q)`), as in
  Rust.

## 0.98.0: Veka Documentation inside the editor, with a wiki per project
### Added
- **Help > Veka Documentation** (Shift Command 0, Ctrl Shift 0 on Windows) in Veka Editor: a window with the
  Veka Guidelines and the reference of every view and modifier of `.vk`, with search, links between pages and
  Back and Forward. It is the new crate `veka-docs`, which any Veka app can add with `veka_docs::install(app)`.
- **Project Wiki** in that window: the Markdown files of the open project's `Wiki` folder, one per page. **New
  Page**, **Edit** (Command E, the text beside its preview, saved as you type) and **Delete Page**, which asks
  first. Pages link to each other and are searched with the rest.
- `MarkdownView`: a page of Markdown with headings, lists, callouts, tables and code blocks with tabs and a
  **Copy** button. In Rust, `.vk` and C (`veka_markdown_view`).
- `.onOpenURL { url in … }` in `.vk`, to decide what the links of a view do.
- `Button("Back", systemImage: "chevron.left")` in `.vk`.

### Changed
- The descriptions of views, modifiers and their parameters are in English (completion, the Inspector and the MCP
  server show them).
- `.codeHighlighting` also colors a `Text`.
- A text given the width of its longest line no longer wraps one word more.
- A grid wider than its room shrinks its widest columns first, so short columns no longer overlap.
- A search field placed in a sidebar (`placement: .sidebar`) no longer shows a second time in the toolbar.
- `.inspector(isPresented:)`: showing or hiding the panel no longer rebuilds the content beside it, which keeps its
  state, such as the undo history of a text editor. In Veka Editor, Cmd+Z (Ctrl+Z) works again after
  **Hide Inspector** or **Show Inspector**.

## 0.97.0: Shaders on a view, and charts of marks
### Added
- `.color_effect(shader)`, `.distortion_effect(shader, max_sample_offset)` and
  `.layer_effect(shader, max_sample_offset)`: a WGSL function changes the pixels of a view, on Windows and
  Mac. `Shader::new(source)` takes numbers, sizes and colors; `position` is in points, `view_size()` and
  `layer(position)` read the view.
- A shader that does not compile leaves the view drawn as it is and says why, with the line, on stderr and
  on the `.vk` error banner.
- `.vk`: `.colorEffect(source("tint.wgsl"), args: [0.5, #FF0000])`, `.distortionEffect(…, maxSampleOffset:)`,
  `.layerEffect(…)`; the shader file reloads when saved.
- C: `veka_color_effect`, `veka_distortion_effect`, `veka_layer_effect`.
- Guide "Shaders on a view".
- `veka-charts`: `Chart` with `BarMark` (stacked, grouped, lying down), `LineMark`, `AreaMark`, `PointMark`,
  `RectangleMark`, `RuleMarkX` / `RuleMarkY` and `SectorMark` (pie and donut).
- Scales and graduations for numbers, dates and categories; series colors with a legend; annotations;
  `.chart_x_selection` with the values in a bubble; values animate inside an animation; VoiceOver and
  Narrator hear the series.
- `.vk`: `Chart { BarMark(x:, y:, series:) … }`, with `ForEach` and `xSelection:`.
- C: `veka_marks_chart`.
- Guide "Graphiques".

### Changed
- In the `veka` crate, `Chart` takes marks or numbers: `Chart([16.1, 16.9])` is the simple curve as before.

### Known issues
- In a PDF, the view is drawn without its shader.

## 0.96.0: Veka Symbols opens inside Veka Editor, and the Library lists the symbols
### Added
- The **Symbols** page in the editor's window (**Symbols** in the toolbar, or **Tools > Symbols**, Cmd+4 or Ctrl+4):
  the whole of Veka Symbols, with the custom symbol and layer editors, in the editor's language. It opens without a
  project too, and keeps its search and selection until the editor quits.
- A **Symbols** tab in the Library: search Veka's symbols and yours, then click one or drag it onto the canvas.
- Saving a screen copies the custom symbols it names into the project's `Ressources/Symbols`.
- VG-DESIGNER-10 (choose symbols in the Library, and draw your own without leaving the editor).

### Changed
- A `PluginView` shown by the app that runs the screen (`PluginView(name: "editor.Symbols")`) now reaches that app's
  own views before the plugins'.

### Removed
- **Tools > Open Veka Symbols** and the `openSymbols` call of the editor: the page replaces the separate window.
  The Veka Symbols app itself stays installed.

## 0.95.0: Tips, as TipKit: show a feature once, by your rules
### Added
- `Tip`, `TipView(tip)` and `.popover_tip(tip)`: a title, a message, a symbol and buttons; rules on a donated
  event (`Tips::donate`) or a value; `tip.invalidate(…)`, `tip.status()`, `.max_display_count(n)`.
- `Tips::set_frequency` (at most one new tip per hour, day, week or month), `Tips::reset_datastore`,
  `show_all_tips_for_testing`, `hide_all_tips_for_testing`.
- What is known of a tip is kept in the app's settings, so a closed tip stays closed after a restart.
- C: `veka_tip_view`, `veka_popover_tip`, `veka_tip_donate`, `veka_tip_invalidate`, `veka_tips_frequency`,
  `veka_tips_reset`, `veka_tips_show_all_for_testing`.
- `.vk`: `TipView(id:, title:, …)`, `.popoverTip(…)`, `donateTipEvent`, `invalidateTip`, `resetTips`,
  `showAllTipsForTesting`, `setTipFrequency(.daily)`.
- Guide "Bulles d'aide".

### Changed
- `.vk`: an action whose only arguments are constants (`openURL("https://…")`, `postNotification(…)`,
  `setClipboardText("…")`) ran the first time only; it now runs each time. `clipboardText()` and
  `clipboardHas(…)` are read again too.

## 0.94.0: Veka Editor speaks French, and apps keep their translations apart
### Added
- Veka Editor's interface in French: **View > Language** picks System, English or Français, kept between
  launches. The translations are in `apps/editor/Localizable.vktrad`, in their own table, so the previewed
  app keeps its own texts.
- `.locale("fr")` and `.stringTable("editor")` in `.vk`; `add_string_catalog_to(table, catalog)` and
  `Element::string_table` in `veka-ui`; `String(localized: text)` translates a text worked out by the code.

### Changed
- As in SwiftUI, a title worked out by the code (`Button(item.name)`, `Menu(choice)`) is shown as it is; only a
  title written between quotes is translated.

## 0.93.0: Veka Editor goes to a screen and back from any screen
### Added
- On a screen shown as a page, Behavior's **Go to a screen** writes `emit go("More")` (with `@Event go(String)`)
  and **Go back** writes `emit back` (with `@Event back`); the first screen shows both pages and listens to this
  one: `.on(go) { page in path.append(page) }` and `.on(back) { path.removeLast() }`.
- `listen_screen` in `veka-lang`, `vkListenScreen`, the MCP design edit `listen_screen`; `add_event` takes the
  type of the event's value (`go(String)`); `emit go(…)` and `emit back` read as the steps Go to and Go back.

## 0.92.0: Veka Editor shows the Design Check's findings on the canvas and in the Inspector
### Added
- In Design, each view with a Design Check finding is outlined in the warning color on the canvas, with a dot
  at its top trailing corner; selected, its findings come first in the Inspector, with their fix.
- `.sourcePicker(…, flagged: [place])`, and `Element::source_picker_flagged` in `veka-ui`.
- `designCheck` findings carry `text`, the message without its place.

## 0.91.0: AsyncImage: images downloaded by the system, kept in memory and shared
### Added
- `AsyncImage(url)`, as SwiftUI's: a spinning wheel until the image is there, then the image at its size;
  `.scale(2.0)` for a Retina picture, `.animation(…)` fades it in, `.content(|image| …)` and
  `.placeholder(…)`, or `.phases(|phase| …)` with `AsyncImagePhase::Empty`, `Success(image)` and
  `Failure(error)`.
- The images are downloaded by the system, `NSURLSession` on macOS and WinHTTP on Windows (the user's
  proxies, certificates and VPN apply), decoded off the main thread, and kept in memory (64 MB at first,
  `set_image_cache_limit`): every view of the same address shares one download.
- `set_image_fetcher` and `ImageRequest` for a host (Unreal, Unity) that downloads itself, answered from any
  thread; `reload_image`, `clear_image_cache`, `prefetch_image`, `load_image`.
- `ImageScaled(image, scale)`, as `Image(_:scale:)`.
- C: `veka_async_image`, `veka_async_image_animated`, `veka_async_image_phases`, `veka_set_image_fetcher`,
  `veka_image_request_finish`, `veka_image_request_fail`, `veka_image_cache_limit`, `veka_image_cache_clear`,
  `veka_image_reload`.
- `.vk`: `AsyncImage(url:, scale:, animated:)`, and `AsyncImage(url: u) { phase in … }` with
  `phase.isEmpty`, `phase.isSuccess`, `phase.isFailure`, `phase.image`, `phase.error`;
  `Image(image, scale:)`.
- Guide "Images distantes".

### Known issues
- The downloads have not been tried on a Mac or a Windows PC yet (the tests answer the requests by hand).

## 0.90.2: Animated .vk apps draw faster
### Changed
- A view passes its environment to its children without copying it, unless it changes it. Before, every view copied
  the whole environment in every layout, and an animated `.vk` app rebuilds all its views in each frame.
  `Primitive::update_env` now receives an `EnvironmentEdit`, which copies the environment on the first change.
- Veka's own programs (`veka`, Veka Editor, Veka Player, Veka Symbols) use the mimalloc allocator: an interpreted app
  makes thousands of small values in each frame.
- feux.vk (about 1,100 views rebuilt per frame): 11% fewer instructions per frame, and the median frame went from
  about 4.6 ms to 3.2 ms (measured on a slow 4-core machine).

## 0.90.1: Typing stays fast in long files
### Changed
- Text editors lay their text out only when it changes: moving the caret, selecting or a new frame reuse the last
  layout. Before, every frame laid the whole text out again several times. In Veka Editor, with a 2,000-line file,
  moving the caret went from about 450 ms to 8 ms, and a keystroke from about 415 ms to 55 ms (measured on a slow
  4-core machine without a GPU).
- Code coloring paints the editor's own glyphs instead of shaping the whole text a second time.
- A long text in a scroll view prepares glyphs only for the lines in view (and a margin around them).
- In `.vk`, setting a `@State` to the value it already has changes nothing: the views that read it are not
  evaluated again. In Veka Editor, a keystroke evaluates the editor once instead of twice.
- `vkDeclarationAt` and the other code tools reuse the analysis of the same source (the editor asks it several
  times for each change).
### Known issues
- A keystroke still lays out the whole file once (the text editor has one layout for all its lines): very long files
  are slower to type in than short ones.

## 0.90.0: Veka Editor's Inspector picks a custom color and adds any modifier
### Added
- **Custom color…** on Color and Background opens a color picker; the color is written as it changes
  (`.foregroundStyle(rgb(1, 0, 0))`).
- **Add modifier…** finds any modifier Veka knows by a part of its name, then asks its arguments.
- `vkModifierNames(query, limit)`, `vkColorCode(color)` and `vkColorOf(code)`.

## 0.89.2: A drag starts from a button in a draggable view, such as a Library item's name
### Changed
- A press on a button inside a `.draggable` view starts the drag once the pointer moves (the button then
  doesn't click); a click without moving still clicks. In Veka Editor, a Library item and an Outline row are
  dragged from their name too.

## 0.89.1: Windows at rest stop drawing
### Changed
- The ambient background of the active window drifted by asking for a new picture at the display's rate, forever,
  even when nothing else moved (and the drift itself only moved when something else was painted). It now paints
  its drift ten times a second, from a timer: a window at rest draws a sixth of the pictures, and Veka Editor no
  longer redraws its seven backdrop effects sixty times a second while idle.
- `Surface::next_frame_delay(now)` tells a host how long it can wait before the next frame when only a slow drift
  runs (`DRIFT_STEP`, 100 ms); `needs_frame` stays false for it.
- Veka Guidelines: Color says how often the ambient background drifts.

## 0.89.0: Veka Editor opens a screen in a sheet and closes it, as Behavior steps
### Added
- Behavior's **Open a screen in a sheet** writes `@State var showAbout = false`, the `.sheet(isPresented:)`
  that shows the screen with `.on(close)`, and the step `showAbout = true`; the screen gets `@Event close`.
- **Close the sheet** writes `emit close` (and `@Event close` when the screen lacks it).
- `sheet_screen` and `add_event` in `veka-lang`, `vkSheetScreen` and `vkAddEvent`, and the MCP design edit
  `sheet_screen`.

## 0.88.0: Veka Editor shows a screen's values in a text without code
### Added
- The Inspector's text field writes `{count}` as `"\(count)"` when `count` is one of the screen's values, and
  **Insert value** adds one; other braces stay as written. A text that shows values reads back with them in braces.
- `vkTemplate(text, names)`, and `vkLiteral` reads a text that shows values as a string.

## 0.87.0: Advanced scrolling: pages, view-aligned stops, scroll position and scroll effects
### Added
- `.scroll_target_behavior(ScrollTargetBehavior::Paging | ViewAligned)`, as SwiftUI's: a scroll view stops a
  page at a time, or on the edge of a view of `.scroll_target_layout()`, after a trackpad gesture (its
  momentum ends there), the wheel, Page Up and Page Down, or its thumb let go.
- `.scroll_position(state)`, as `.scrollPosition(id:)`: the id of the view at the start of a scroll view (or
  a `List`), tied to a state both ways (`i64`, `i32`, `usize`, `String` or `Key` ids).
- `.scroll_transition(|effect, phase| …)`: a view changes (opacity, scale, rotation, offset) as it enters and
  leaves its scroll view, following the scroll (`phase.value` from -1 to 1).
- `.visual_effect(|effect, proxy| …)`: an effect computed from the view's frame, with
  `CoordinateSpace::ScrollView` (also in `GeometryReader`); `VisualEffect` holds what these effects change.
- `.container_relative_frame(axes, count, span, spacing)`: a size taken from the nearest scroll view, the
  window otherwise.
- `.on_scroll_visibility_change(threshold, action)`, `.scroll_clip_disabled()` and `.content_margins(insets)`.
- C: `veka_scroll_target_behavior`, `veka_scroll_target_layout`, `veka_scroll_position`,
  `veka_scroll_transition`, `veka_visual_effect`, `veka_container_relative_frame`,
  `veka_on_scroll_visibility_change`, `veka_scroll_clip_disabled`, `veka_content_margins`.
- `.vk`: `.scrollTargetBehavior(.paging | .viewAligned)`, `.scrollTargetLayout()`, `.scrollPosition(id: $id)`,
  `.scrollTransition { content, phase in … }`, `.visualEffect { content, proxy in … }` (with
  `proxy.scrollView`), `.containerRelativeFrame(.horizontal, count:, span:, spacing:)`,
  `.onScrollVisibilityChange(threshold:) { visible in … }`, `.scrollClipDisabled()`, `.contentMargins(…)`.
- Guide "Advanced scrolling".

### Changed
- `.on_scroll_offset_change`, `.on_scroll_geometry_change` and `.scroll_position` reach the `ScrollView`
  through the modifiers put on it before them.

### Known issues
- `VisualEffect` changes opacity, scale, rotation and offset; blur and color effects are not available in it
  yet.

## 0.86.0: Control groups, file dialogs, a menu bar app without a Dock icon, and right to left controls
### Added
- `ControlGroup(items)`, as SwiftUI's: related buttons side by side in one rounded frame, split by thin
  lines; `.control_group_style(ControlGroupStyle::Navigation | Palette)` (palette: each button in its own
  frame). In a menu of the system, its buttons become lines. Drawn in the classic look and Abstract Waves.
- `.file_importer(is_presented, types, multiple, on_completion)` and `.file_exporter(is_presented, document,
  type, default_name, on_completion)` (and `.file_exporter_bytes`), as SwiftUI's `.fileImporter` and
  `.fileExporter`: the Open and Save dialogs of the system (`NSOpenPanel`/`NSSavePanel`,
  `IFileOpenDialog`/`IFileSaveDialog`) when a state becomes true, with several files at once.
  `take_file_dialog_requests` gives them to another host.
- `App::activation_policy(ActivationPolicy::Accessory)`, as `NSApplication.ActivationPolicy`: an app of the
  menu bar without an icon in the Dock (no effect on Windows).
- C: `veka_control_group`, `veka_file_importer`, `veka_file_exporter`, `veka_app_activation_policy`.
- `.vk`: `ControlGroup { … }`, `.controlGroupStyle(.palette)`, `.fileImporter(isPresented:
  allowedContentTypes: allowsMultipleSelection:) { paths in … }` and `.fileExporter(isPresented: text:
  defaultFilename:) { path in … }`.
- Guide "Control groups and files".

### Changed
- Right to left, sliders, toggles, steppers, linear progress bars and gauges are mirrored (they fill from
  the right, and a click is read the same way), and a horizontal `ScrollView` starts at its right end.

### Known issues
- In a Veka view hosted by another app through the C host API, the file dialogs are not shown yet.

## 0.85.1: Windows apps no longer hang when they quit
### Changed
- On Windows, an app no longer hangs when it quits (since `AppStorage`, 0.79.0): the end of the process
  stopped the thread that writes `settings.json`, then the store waited for it forever. The store is now
  written out and dropped before the end, and never waits more than five seconds for its thread. The
  Windows examples and installer jobs of the CI, stuck until GitHub's six-hour limit, pass again, and stop
  after 40 and 60 minutes if a program ever hangs.

## 0.85.0: Suggestions that know the context, with fuzzy matching
### Added
- Veka Editor: fuzzy matching in the suggestions. The initials find a name (`fs` for `foregroundStyle`, `ns` for
  `NavigationStack`), and letters in order are enough; what starts with the typed text comes first.
- The suggestions accepted most often come first among equal matches.
- Context: the fields of a record value after its name and a dot (`user.` gives `name`, `age`), the fields of a
  `ForEach` item, the parameters of a closure (`{ item in`), the views of imported files (read again only when they
  change), and only colors where a color goes, the semantic ones first (`Foreground`, `Tint`, `Danger`…).
- `veka_tooling::fuzzy_score`.
- Veka Guidelines: VG-SEARCH-04 covers loose matching, ranking and context.

## 0.84.0: Snippets in Veka Editor
### Added
- Veka Editor: snippets in the suggestion list, as in Visual Studio. Where a view or a statement starts: `button`,
  `text`, `vstack`, `hstack`, `zstack`, `list`, `foreach`, `if`, `ifelse`, `nav`, `toggle`, `textfield`, `state`; at
  the top of a file: `view`, `func`, `import`, `window`. Typing a snippet's whole name puts it first; Tab or Return
  writes it at the line's indentation, its first field selected.
- Tab goes to the snippet's next field, the last one being where the caret ends; Escape leaves the fields. The
  command is Tools > Next field.
- `veka_tooling::expand_snippet` and `CompletionKind::Snippet`.
- Veka Guidelines: VG-SEARCH-04 covers snippets and their fields.

## 0.83.0: Suggestions at the caret in Veka Editor
### Added
- Veka Editor: the suggestions open in a list right under the caret, as in Visual Studio (above it when there's no
  room below), with a symbol for each kind (view, modifier, parameter, value, variable, function, keyword), its type
  or detail, and the explanation of the chosen row. Up to 12 rows, 8 shown at once.
- Keyboard: ↑ and ↓ choose, Tab or Return accepts, Escape closes the list until the text changes, Ctrl+Space shows
  the suggestions before a word is typed. Clicking a row accepts it too. The commands are in Tools.
- Veka Guidelines: VG-SEARCH-04 (show completions at the caret, and let the keyboard drive them).
### Changed
- Suggestions are faster: the file is read once per line being typed instead of once per key.
### Removed
- The row of suggestion buttons under the code, and "Accept first suggestion" (now "Accept suggestion", Ctrl/⌘+J,
  which accepts the chosen row).

## 0.82.0: System services: menu bar icon, notifications, printing and spell checking
### Added
- `App::menu_bar_extra(title, system_image, content)`, as SwiftUI's `MenuBarExtra`: an icon of the app in
  the menu bar of macOS (`NSStatusItem`) or the notification area of Windows (`Shell_NotifyIconW`), with a
  menu made of `Button`, `Toggle`, `Divider` and `Menu`, rebuilt when its states change. An app with only
  this icon runs without a window. `quit_app()` quits the app as the Quit command does.
- `Notifications`: `request_authorization`, `post(Notification::new(title, body))` with a subtitle, buttons,
  an id and `silent()`, and `on_response` for the clicks. macOS Notification Center (a packaged `.app`),
  Windows toasts (the app registers its id the first time); run by `cargo run`, written to the log.
- `.spell_checking(true)` on text fields and editors: the words the system's checker (`NSSpellChecker`,
  `ISpellChecker`) does not know in the language of the app are underlined with a red wave, and a right
  click on one offers its corrections, Learn Spelling and Ignore Spelling. `set_spell_checker` plugs in
  another checker (`WordListChecker` for tests).
- `ImageRenderer::new(view)`, as SwiftUI's: `pdf()` gives a one-page vector PDF of the view's ideal size,
  `pdf_pages(PaperSize::A4, margin)` lays it out at a page's width and cuts it into pages, `pages(…)` gives
  their draw lists, `rgba()` its pixels (`scale`, `proposed_size`, `color_scheme`).
- `veka::print(view, PrintOptions)` prints with the print dialog of the system: a vector PDF through PDFKit
  on macOS, pages drawn at the printer's resolution (600 dpi at most) on Windows.
- The `veka-pdf` crate writes a draw list as a PDF: shapes, paths, strokes and dashes, linear and radial
  gradients as shadings, text as glyph outlines, images with their alpha, clips, transforms, opacity and
  blend modes.
- `Surface::size_that_fits(proposal)`, the size the content takes.
- C: `veka_pdf`, `veka_pdf_pages`, `veka_print`, `veka_app_menu_bar_extra`, `veka_quit_app`,
  `veka_notification_post`, `veka_notification_post_ex`, `veka_notifications_request_authorization`,
  `veka_notifications_on_response`, `veka_spell_checking`.
- `.vk`: `postNotification(title:body:subtitle:id:)`, `requestNotificationAuthorization()` and
  `.spellChecking()`.
- Site guides: PDF and printing; menu bar, notifications and spelling.

### Known issues
- Text in a PDF is drawn as outlines: sharp, but it can't be selected or searched.
- Blur and glass become their tint in a PDF; angular, elliptical and mesh gradients their average color.
- A page break can cut a line of text in two.
- A Mac app with only a menu bar icon still shows in the Dock (it needs `LSUIElement` in its `Info.plist`).
- A click on a Windows toast reaches the app only while it runs.

## 0.81.0: Translations, local formats and right-to-left layout
### Added
- Translations in `.vktrad` catalogs, the JSON of Apple's `.xcstrings`: `Text("Hello")`, `Button`, `Label`,
  `Toggle`, titles, menus, alerts and placeholders show the translation in the language of the system.
  `Text(Verbatim(name))` is never translated. The `.vktrad` files of a project's `Ressources/` are read by
  themselves; `App::strings(path)` and `App::strings_source(json)` add others; `veka_strings_load` in C.
- Values and plurals: `LocalizedStringKey::new("%lld files").arg(n)`, `%@`, `%lld`, `%lf`, `%1$@`, with the
  CLDR plural rules of each language. In `.vk`, `"\(n) files"` is translated by `"%lld files"` or `"%@ files"`.
- `Locale` (`identifier`, `language_code`, `region_code`, `layout_direction`, `plural_category`),
  `.locale(…)` for the views below, `App::locale("fr-FR")` and `VEKA_LOCALE` to try a language.
- Local formats: `Formatted::decimal`, `percent`, `currency`, `date`, `time`, `date_time`, `list`, and the
  `format_*` functions for a given locale. On macOS and Windows, the app reads the user's separators, date
  and time patterns, month names and first day of the week (`LocaleInfo`, `SystemFormats`); elsewhere the core
  knows English, French and the separators of common languages.
- Right-to-left layout for Arabic, Hebrew, Persian and Urdu (`.layout_direction(…)`): children are placed as
  in a mirror, text aligns to the leading edge, `chevron.forward`/`backward` and `arrow.forward`/`backward`
  follow the reading direction.
- `veka strings [path] [--languages fr,de] [--import F.xcstrings] [--export F.xcstrings]` fills the
  project's catalog with the texts of its `.vk` and `.rs` files, keeps existing translations and marks
  removed texts `stale`.
- C: `veka_strings_load_source`, `veka_strings_clear`, `veka_localized`, `veka_text_verbatim`, `veka_locale`,
  `veka_host_set_locale`.
- Site guide: Translating an app.

### Changed
- The `DatePicker` shows the dates, month names and first day of the week of the locale (Sunday in the
  United States, Monday in France); it was always Monday and English before.
- `veka_text` and `.vk` `Text("…")` are looked up in the catalogs; an interpolated `Text` is not.

### Known issues
- `.locale(…)` translates the texts of components below it only: texts are translated when they are made.
- In right-to-left layout, the controls drawn by Veka (slider, toggle, progress bar) still fill from the left,
  and a horizontal `ScrollView` starts on the left.
- Catalogs are not reloaded when the file changes; restart the app.

## 0.80.0: Document apps
### Added
- `App::document_group(new, editor)`, as SwiftUI's `DocumentGroup`: one window per document, with a
  `FileDocument` type (`readable_types`, `read`, `write`) held by a `Document<D>` (`with`, `update`,
  `update_undoable`, `bind`, `path`, `is_edited`, `save_as`, `revert`). `documentGroup Note(types: […]) { … }`
  over an `@Observable class` in `.vk`; `veka_app_document_group` and `veka_document_*` in C.
- The File menu: New, Open…, Open Recent (kept in the app's settings), Close, Save, Save As… and Revert to
  Saved, with their shortcuts.
- The title shows the file's name and the edited mark (the dot in the close button on macOS, `*` on Windows).
  The edited state follows the document's own `UndoManager`: undoing back to the saved state clears it.
- Closing an edited document asks "Save / Don't Save / Cancel". Files are saved through a temporary file.
- Every 30 seconds, a copy of each edited document is written; after a crash, the copies open again at launch.
- Double-click: `documents: [{ nom, extensions }]` in the project's manifest writes `CFBundleDocumentTypes`
  in the exported `Info.plist`; a release build registers its types for the user on Windows.
- `.vk`: `$object.field` binds a field of an `@Observable` object to a control.
- Site guide: Document apps.

### Changed
- `TextField`, `SecureField` and `TextEditor` take any `Bind<String>` (a `State` still works).
- `UndoManager::change_mark()` names where the history stands.

## 0.79.0: Settings kept between launches
### Added
- `AppStorage::new("key", default)` gives a `State` read from the app's settings and written back on each
  change, as SwiftUI's `@AppStorage`: every view with the same key shares the value, kept at the next launch.
  `@AppStorage("key") var name = default` in `.vk`, `veka_app_storage_new_*` in C.
- `SceneStorage::new("key", default)`: a value of one window, found again when it opens again.
  `@SceneStorage("key")` in `.vk`, `veka_scene_storage_new_*` in C.
- `UserDefaults`, the store: `standard()`, `in_memory()`, `file(path)`, `with_backend(…)`, `get`, `set`,
  `remove`, `remove_all`, `flush`. `.default_app_storage(store)` gives views another one. Kept types: booleans,
  numbers, texts, dates, colors, their `Option` and `Vec`, and any type that implements `Storable`.
- The app's settings are a JSON file, `settings.json`, in the folder of its data, written on a thread of its
  own through a temporary file. `App::app_id("com.example.notes")` (`veka_app_set_id`) names that folder;
  by default, the name of the program.
- Host mode: `veka_app_storage_set_backend` keeps the settings in the host's own storage;
  `veka_host_set_scene_id` names the window of a view.
- Site guide: Settings storage.

## 0.78.0: Accessibility for screen readers
### Added
- Every window describes itself to screen readers through AccessKit: VoiceOver on macOS, Narrator and NVDA on
  Windows. Buttons, links, toggles, sliders, steppers, pickers, menus, text fields, lists, tabs, sheets, progress
  views, images and texts say what they are, their name and their value, and can be pressed, adjusted or filled
  without a mouse.
- The modifiers of SwiftUI, in Rust, `.vk` and C (`veka_accessibility_*`): `accessibilityValue`,
  `accessibilityAddTraits` / `RemoveTraits`, `accessibilityHidden`, `accessibilityElement(children:)`,
  `accessibilityAction(named:)`, `accessibilityAdjustableAction`, `accessibilitySortPriority`,
  `accessibilityHeading`, `accessibilityIdentifier` and `accessibilityFocused`, next to the label and hint.
- `Environment` gives `increase_contrast` and `differentiate_without_color`, read from the system settings.
- Host mode: `veka_host_set_native_window`, `veka_host_handle_wm_getobject` (Windows) and
  `veka_host_accessibility_nodes` describe a Veka view placed in another app's window.
- Site guide: Accessibility.

## 0.77.0: Undo and Redo for the whole app
### Added
- `UndoManager`: one history of Undo and Redo per window, as in SwiftUI. `Environment::undo_manager()` in Rust,
  `@Environment(\.undoManager) var undo` in `.vk`, `veka_undo_*` in C. `register(name, action)` registers the
  action that undoes a change; what it registers in turn is the Redo step.
- The changes of one click or key are one step; `group(name, …)` (`undo.group`, `veka_undo_begin_group`) makes or
  names a bigger one. Also `can_undo`, `can_redo`, the step's name, `set_levels_of_undo` and `remove_all`.
- Shortcuts: `State::set_undoable`, `Shared::update_undoable`, and `withUndo("Name") { … }` in `.vk`, which puts
  back every `@State` and `@Observable` field changed in the closure.
- The Edit menu shows "Undo Rename" and greys out its lines when there is nothing to undo; ⌘Z / ⌘⇧Z and Ctrl+Z /
  Ctrl+Y undo the window's history when no view with the focus takes them.
- As on macOS, a text field keeps its own history while it has the focus, then its typing becomes one step,
  "Typing", when it loses it.
- `.undo_manager(UndoManager::new())` gives a part of the window its own history (one per document).
- Site guide: Undo and Redo.

## 0.76.0: Numeric text transitions, redaction, phase animations and sharing
### Added
- `.contentTransition(.numericText())` on a text: changed digits roll up (or down with `countsDown: true`, or by
  comparing with `value:`) and the other glyphs slide into place, in 0.4 s. With Reduce Motion, a cross-fade.
  Also `.opacity`, `.identity` and `.interpolate`. Rust `ContentTransition::numeric_text()`, C
  `veka_content_transition` and `veka_content_transition_numeric_value`.
- `.redacted(reason: .placeholder)` draws texts as rounded bars and images and symbols as rounded blocks;
  `.unredacted()` keeps a part visible; `.privacySensitive()` hides a part only with `.redacted(reason: .privacy)`.
  C `veka_redacted`, `veka_unredacted`, `veka_privacy_sensitive`.
- `.phaseAnimator([phases], trigger:, animation:) { content, phase in … }`: steps through the phases, in a loop or
  once each time the trigger changes. Rust `Element::phase_animator`, C `veka_phase_animator`.
- `ShareLink(item:)` and `ShareLink(items:)`, with `subject:` and `message:`: opens the system share sheet
  (NSSharingServicePicker on macOS, the share sheet of Windows). Texts, links and files. Rust `veka_ui::share`,
  C `veka_share_link`.
- Site guide: Content transitions, redaction and sharing.
### Known issues
- On macOS, the share sheet has no subject: the message is shared as one more text.

## 0.75.0: Navigation between screens in Veka Editor's Design mode
### Added
- Veka Editor 2.0, PR 8: **Screen link** in the Library adds a link to another screen; **Opens**, in the Inspector,
  picks the screen among the app's other screens. Clicking the link shows the screen with a back button, from any
  screen of the app.
- Behavior: the step **Go to a screen** on a button of the app's first screen, after the other steps
  (`path.append("Detail")`).
- The first time, the editor prepares the app's first screen to show the screen: `import "Detail.vk"`,
  `@State var path: [String] = []`, a `NavigationStack(path: $path)` around its body and a branch in its
  `.navigationDestination(for: String.self)`. `vkRouteScreen(code, view, screen, file, id)` in `.vk`,
  `veka_lang::route_screen` in Rust, and `design_edit` `route_screen` in the MCP server do the same.
- Veka Guidelines: VG-DESIGNER-09 (link screens with a Screen link, and use a step only to act before going).
### Known issues
- The step **Go to a screen** works on the app's first screen only; on another screen, use a Screen link.

## 0.74.0: Drag and drop in Veka Editor's Design mode
### Added
- Veka Editor 2.0, PR 7: views from the **Library** are dragged onto the canvas, where they land before or after the
  view under the pointer, or inside an empty container, with an insertion line while dragging. A control still gets
  a `@State` of its own, as with a click.
- Rows of the **Outline** are dragged onto another row, to move that view inside a container or right after a view,
  or onto the canvas.
- Veka Guidelines: VG-DESIGNER-08 (place views by dragging them where they go).
### Known issues
- A Library item is dragged by its symbol or its description line: a drag that starts on its name is taken by the
  name's button.

## 0.73.0: Drop views on a preview's declarations
### Added
- `.vk`: `.onSourceDrop(for: ["veka.view"]) { items, place in … }` on a `VkPreview` takes drops on the views
  of the previewed file. `place` is `{ line, column, chain, edge }`: the declaration under the pointer and its
  chain, as `.sourcePicker` gives, and `edge`, `"before"` or `"after"` (which half of the view, along its parent
  stack) or `"inside"` (an empty container). In Rust, `Element::on_source_drop` gives a `SourceDrop`.
- While a drag is over the preview, the target view is outlined and an insertion line shows where the drop lands.
  The previewed app never sees the drag, nor do its own drop destinations.
- Veka Guidelines (VG-DRAG-01) and the drag and drop guide: dropping on a preview.

## 0.72.0: New screen from templates in Veka Editor
### Added
- Veka Editor 2.0, PR 6 (first step): **New screen…**, above the Outline in Design and Side by side, writes a `.vk`
  file in `Sources` with one view named after the screen and opens it. Seven templates follow the Veka Guidelines,
  with placeholder words to replace: Blank, List, Detail, Form, Settings, Empty state and Sign in.
- Veka Guidelines: VG-DESIGNER-07 (start a new screen from the template closest to its job).

## 0.71.3: Undo in Design mode and from a plugin panel's field
### Changed
- ⌘Z / Ctrl+Z in Veka Editor's Design mode undoes the canvas's edits (Duplicate, Move, Delete…), as « Undo brings
  it back » says: the hidden code keeps its undo history. The panels of plugins also read the file in Design mode.
- ⌘Z / Ctrl+Z with the focus in a text field of a plugin panel (an inspector) now undoes the panel's edit in the
  document: a field with nothing of its own to undo passes Undo and Redo on to the editor of the document
  (`.windowUndo`), and a value field forgets its typing once it commits its value.

## 0.71.2: Preview fixes for sheets and switched views
### Changed
- A `.sourcePicker` that picks no longer takes the clicks of a sheet, alert, popover or menu drawn above the
  preview: the buttons and fields of a sheet work while the preview below picks. A tap gesture on a view around the
  preview still lets the picker pick.
- A `VkPreview` whose file or view switches to another view no longer crashes when the two views have a different
  number of `@State`: a view on its way out of the tree is no longer evaluated again, and another program, view or
  window starts with fresh states. The same view, edited, keeps its states.

## 0.71.1: Apps open faster
### Added
- `VEKA_STARTUP_TRACE=1` prints how long each step of a launch takes (window, GPU adapter and device, shader
  compilation, first frames), to find what slows an app down.
### Changed
- On Windows, shaders are compiled by DXC, linked into Veka, instead of the old FXC compiler: opening a window no
  longer spends over a second compiling them. Building Veka on Windows needs MSVC 17.11 or later and the
  "C++ ATL" component of Visual Studio.
- The shader pipelines of a window compile in parallel, each on its own thread.
- On Windows, the graphics card is looked for once instead of twice: DX12 opens directly, Vulkan is still only
  tried when DX12 fails.
- The windows of an app share one GPU device and its compiled shaders: a second window (settings, sheet, panel,
  the editor's main window after its splash on macOS) opens without looking for the graphics card or compiling
  anything. A lost device (driver reset) is replaced by a new one for the next window.
## 0.71.0: Data and Actions in Veka Editor's Design mode
### Added
- Veka Editor 2.0, PR 5: **Data**, under the Outline, lists the values the screen remembers (its `@State`), with
  their kind and first value. **Add value…** asks a name, a kind (Text, Number, Yes or no, List) and a first value,
  and writes `@State var name = value`.
- The Inspector's **Value** picks which of the screen's values a control shows and changes (a Toggle's `isOn`, a
  TextField's `text`, a Slider's `value`).
- The Inspector's **Behavior** shows what a Button does as steps, each one line of `.vk`: set a value, add to a
  number, switch yes or no, go to a page or go back (a navigation `path`), open a link (`openURL`). **Add step**
  adds one, checking the value it writes; steps move up and down and are removed. Anything else written in the
  action stays as it is and shows as **Custom code**.
- `.vk`: `vkStates(code, view)`, `vkAction(code, id)`, `vkSetAction(code, id, lines)` and `vkStep(line)`; in Rust,
  `veka_lang::view_states`, `action_steps`, `set_action` and `action_step`. MCP: `design_edit` gains `set_action`.
- Veka Guidelines: VG-DESIGNER-06 (keep a screen's data in named values, and its actions in plain steps).

## 0.70.0: openURL in actions
### Added
- `.vk`: `openURL("https://veka.dev")` opens a web address as one step of an action (a `Button` closure,
  `.onTapGesture`…), as `openURL` of SwiftUI. It goes through the same function as `Link`: the system's browser in a
  Veka app, the host's own function when it plugs one in, and a recorded address in tests (`take_opened_urls`).
- Only `http`, `https` and `mailto` addresses open; any other scheme is an error of the action.
- Veka Guidelines and the controls guide: `Link` for a visible link, `openURL` for a step of an action.

### Known issues
- On Linux, a Veka app does not open web addresses yet (as for `Link`).

## 0.69.0: Inspector in Veka Editor's Design mode
### Added
- Veka Editor 2.0, PR 4: the **Inspector**, on the trailing side, edits the selected view without code. It opens by
  itself in Design; **Show Inspector** / **Hide Inspector** in the toolbar, or Command Option I (Ctrl Alt I on
  Windows), shows or hides it, also in Side by side.
- **Content** shows the view's own options from Veka's schema (the text of a `Text`, the title and role of a
  `Button`, the symbol of an `Image`…); **Layout** the spacing and alignment of a stack, padding and frame; **Style**
  font, color, background, corner radius and opacity; **Accessibility** the label and hint. Menus offer the design
  tokens first (`.medium`, `.headline`, `.Tint`…), and **Custom…** writes any other value. A text is written quoted,
  and a number is checked. A value that reads a state or computes something is shown as written, with **Edit in
  code**. The view's other modifiers are listed in order, each with **Remove**.
- `.vk`: `vkComponent(name)` describes a view or modifier from the schema (`{ name, kind, params }`, each parameter
  with its `title`, `type` and enum `values`), `vkLiteral(code)` tells what a written value is (`string`, `number`,
  `bool`, `symbol`, `none` or `expression`) and `vkQuote(text)` writes a string literal. `vkArgument` and
  `vkSetArgument` take `""` for the first unlabeled argument (`Text("Hi")`).
- Veka Guidelines: VG-DESIGNER-05 (set properties in the Inspector with tokens first).

### Known issues
- Design Check findings don't show in the Inspector's fields yet.

## 0.68.0: Accessibility labels and hints
### Added
- `.accessibilityLabel("Delete")` and `.accessibilityHint("Moves the file to the Trash")` in `.vk`, and
  `accessibility_label` / `accessibility_hint` in Rust, as in SwiftUI. They change nothing on screen.
- `Surface::accessibility_elements()` lists the views that have a label or hint, with their place.
- Veka Guidelines and the keyboard guide: name icon-only controls by their action, add a hint only when the name
  does not say what happens.

### Known issues
- The labels and hints are not yet given to VoiceOver or Narrator: Veka publishes no accessibility tree to the
  system so far.

## 0.67.0: Outline and Library in Veka Editor's Design mode
### Added
- Veka Editor 2.0, PR 3: in Design and Side by side, the leading panel shows the **Outline**, the **Library** and the
  files. The Outline lists the views of the file, nested as in the code; a click selects one on the canvas and in
  the code.
- The Library holds 20 views in 5 groups (Text and images, Controls, Layout, Containers, States), with a symbol and a
  line each, and a search. A click inserts the view after the selected one, or inside the selected container when it
  is empty, with a default that follows the Guidelines, and selects it. A Toggle, Slider, Stepper or Text field gets
  a `@State` of its own.
- `.vk`: the declarations of `vkDeclarations` give the `view` (or `window`) they are written in; in Rust,
  `Declaration::view`.
- Veka Guidelines: VG-DESIGNER-04 (add views from the Library, then name what they show).

## 0.66.1: Updates from Veka Editor use the Veka Setup design
### Changed
- Updating from Veka Editor on Windows now shows Veka Setup's own window, with its splash and progress, instead of
  the classic Inno Setup window. There is nothing to choose: Veka Editor reopens when the update is done. If the
  update fails or administrator approval is refused, the window says so and offers Retry or Close.
- Other unattended arguments (`/SILENT`, `/VERYSILENT` without `/relaunch=yes`) still go straight to Inno Setup.

## 0.66.0: Veka Editor previews the app in its window
### Added
- In every mode, the preview shows the app in its window, as it opens: the title bar and buttons of this computer,
  Windows or macOS (**Platform** picker) for `chrome: .system`, or the app's own chrome, at the window's size.
- **Size**: Window (its declared size), Phone or Tablet; dragging the window's bottom right corner tries any size
  within its minimum size, and that size shows in the picker.
- Veka Guidelines: Designing in Veka Editor describes the window preview and checking the layout at other sizes.

## 0.65.0: Window previews in `VkPreview`
- `VkPreview(source:, view:, window: true or "Main", platform: .windows / .macos / .current, size: [w, h] or $size)`
  shows the previewed app in its window, as the app opens it: the first `window` of the file (or the one named, or
  a default 480 × 320 window around the view when there is none), with its `title`, `width`/`height`,
  `minWidth`/`minHeight`, `resizable`, `chrome` and `backdrop`. `.system` draws the title bar and buttons of the
  platform; `.hidden` keeps the traffic lights of macOS over the content; `.custom` and `.transparent` show what
  the app draws itself. A material (`backdrop`) is drawn as the window background.
- A resizable window has a handle at its bottom right corner: it follows the pointer within the minimum size, and
  gives the new content size back to `size: $size` on release. It works while `.sourcePicker` picks; picking and
  ⌥-click work inside the window as before.
- The title bar, drag areas and window buttons of a preview act on nothing: they no longer move, close or minimize
  the window that shows the preview (`Environment::window_preview`).
- Rust: `veka_ui::window::WindowPreview(PreviewWindow, content, on_resize)`. `veka_lang::window_settings` reads
  the settings of a `.vk` window, for `veka-app` and for the previews.

## Website: a clearer changelog on the Downloads page
### Changed
- The "What's new" of a release is a framed panel: its summary names the version's title, or
  how many versions a stable release covers, with a chevron. Each segment shows how many points it holds.
- Within a kind, the points are grouped by version, each with its number and title, and a colored dot marks
  the kind (green for Added, blue for Changed, red for Removed, orange for Known issues).
- `changelog.json` gives each version's title. Older points with no category show under « Autres ».

## 0.64.0: Design mode in Veka Editor
### Added
- Veka Editor 2.0, PR 2: the modes **Design** (the canvas, no code), **Side by side** (code and canvas) and **Code**,
  in the toolbar and with Command or Ctrl 1, 2 and 3. A project remembers its mode in `.veka-editor` at its root; a new
  project opens in Design, an older one in Code.
- The canvas selects the view under a click and edits it: **Select parent**, **Move up** and **Move down** (Command
  ↑ ↓), **Duplicate** (Command D) and **Delete** (Delete), each one step of Undo. Option-click (Alt-click) or **Try
  the app** uses the app instead of selecting. The canvas previews at the window's size, a phone's or a tablet's,
  in light or dark.
- While the code has an error, Design mode dims the last preview, says which line to fix and **Show in code** opens it.
- `.vk`: `vkErrors(code)` lists the errors that keep a text from reading (`{ line, column, offset, message }`), and
  the declarations of `vkDeclarations` give their `parent` id and `index`.
- Veka Guidelines: a new page, Designing in Veka Editor (VG-DESIGNER-01 to 03).

## Website: the changelog of each release on the Downloads page
### Added
- Below the download actions, each release card has a collapsed "What's new". A segmented
  picker shows its Added, Changed, Removed or Known issues, with only the kinds it contains.
  A stable release lists every version since the previous stable one.
- `cargo xtask site` writes `changelog.json` from `Docs/CHANGELOG.md`. Entries now sort their points under
  `### Added`, `### Changed`, `### Removed` and `### Known issues` (`Docs/VERSIONING.md`), from 0.61.0 on.
- Veka Guidelines: VG-DOWNLOAD-01 puts the changelog below the download actions, collapsed, by kind of change.

## 0.63.1: ⌥-click uses the preview while picking, and Escape past closed sheets
### Added
- While `.sourcePicker(picking: true)` picks, a click with ⌥ (Alt on Windows) held goes to the previewed app (a
  button runs, a toggle switches) instead of picking its declaration. `source_picker` in Rust does the same.
### Changed
- Fix: a `.sheet`, `.popover` or `.alert` that is not shown no longer takes Escape when nothing has the focus,
  so a `.keyboardShortcut(.escape, modifiers: [])` of the window runs.

## 0.63.0: The edit engine of Veka Editor's Design mode
### Added
- Veka Editor 2.0, PR 1: the edits the Design mode makes on a `.vk`, each on one declaration and changing only
  the bytes it needs (comments and formatting elsewhere stay): insert a view in a container (reindented),
  remove, duplicate, move (also into another container), set an argument, list, set or remove a modifier, and
  add a `@State`. An edit that would no longer read is refused.
- In `.vk`: `vkSetArgument`, `vkInsertChild`, `vkRemove`, `vkDuplicate`, `vkMove`, `vkSetModifier`,
  `vkRemoveModifier` and `vkAddState` return `{ ok, code, id }` (the new id follows the view); `vkArgument`
  and `vkModifiers` read a declaration.
- In Rust: `veka_lang::{modifiers, set_modifier, remove_modifier, duplicate_declaration, move_declaration,
  add_state}`, and `veka_tooling::{DesignEdit, design_edit_file}`.
- MCP: `list_declarations` (ids, lines, modifiers) and `design_edit`, confined to the root folder like
  `edit_vk`.

## 0.62.1: The installer opens on older Intel graphics
### Changed
- On Windows, Veka draws with DirectX 12 and no longer loads Vulkan when DirectX 12 works. An old Intel
  Vulkan driver (`igvk64.dll` 27.20.100.9664) crashed the installer, and could crash any Veka app, before
  their first window was drawn: the window stayed blank in the taskbar, stopped responding, then closed.
  Vulkan stays the fallback without DirectX 12, and `WGPU_BACKEND` (for example `vulkan`) still chooses.
- Windows of Veka apps show the executable's icon in the taskbar and in Alt+Tab instead of a blank one.

## 0.62.0: Drag previews, and the chain of picked declarations for Veka Editor 2.0
### Added
- `.draggable(value, kind:) { preview }` in `.vk` and `draggable_preview(payload, preview)` in Rust: the preview
  follows the pointer during the drag, at its ideal size and centered on it, instead of the view itself.
- `.sourcePicker { place in … }` gives `place.chain`: the picked declaration, then each declaration that contains
  it (`place.chain[1]` is its parent), as `{ line, column }`. In Rust, `source_picker_chain(picking, selected, f)`.
- Veka Guidelines: VG-DRAG-01 (show what a drag carries and where it can land) and VG-DRAG-02 (a drag can be
  cancelled with nothing changed). The drag and drop guide shows the preview.
### Changed
- Picking reaches declared views with no area (an empty stack, a `Spacer` that got no width): within 4 points of
  where they are, the smallest one wins.

## Veka Editor 2.0 design
### Added
- `Docs/VEKA_EDITOR_V2.md`: the design of Veka Editor 2.0, to build apps without writing code (Design, Side by side
  and Code modes over one `.vk`, Library, Inspector, Data and Actions, templates, and a shared edit engine).

## A Settings window in .vk
### Added
- A `.vk` `window Settings { … }` is the app's Settings window, like `App::settings` in Rust
  (VG-SETTINGS-01). Every window gets the Settings… command (Command or Ctrl and comma), which opens it
  or brings it forward. Without a size it is 560 × 420 and not resizable.
### Changed
- A `window` declared in an embedded `.vk` source (`App::window_vk_source`) now opens with
  `openWindow(id:)`, like one in a `.vk` file.
- The Settings guideline and the custom windows guide show it.

## 0.61.2: Timelines respect Reduce motion
### Changed
- With Reduce motion on, a looping timeline (`@Timeline` in `.vk`, `TimelineState` in Rust) holds still
  and asks for no frame. A timeline that ends jumps to its end, and its events still fire (VG-MOTION-01,
  VG-MOTION-03).
- A looping timeline also holds while its window is inactive, and resumes where it stopped without
  jumping over the time it held.
- The installer, the editor's launch scene and every `.vk` app that loops a timeline follow it.

## 0.61.1: The Veka apps follow the Veka Guidelines
### Changed
- **Veka Editor**: the first screen is an empty state with **New project…** and **Open…** (VG-STATE-01).
  The Library and a search with no result also show an empty state, with **Clear search** (VG-SEARCH-03).
- A failed save never shows « Saved »: the status bar says the file couldn't be saved, and the Save changes
  sheet shows the error and stays open (VG-FORM-03).
- Deleting a file asks in an alert (**Delete file**, Cancel on the left, Enter deletes nothing) instead of
  a sheet (VG-ALERT-02). The sheets put their buttons in an `ActionRow` with their roles (VG-BUTTON-03).
- Problems, plugin warnings and errors carry a warning symbol next to their text (VG-COLOR-03). An update
  that fails says which version is still in use (VG-UPDATE-01). **Folder** becomes **Add folder**,
  **Update** becomes **Update and restart**, and Tools > **Symbols** becomes **Open Veka Symbols**.
- **Veka Symbols**: **Done** no longer drops unsaved changes: it asks to save, discard or cancel
  (VG-FORM-03). Deleting a custom symbol asks first (VG-ALERT-02). A search with no result, or an empty
  Custom category, shows an empty state. Spacing uses the spacing tokens and buttons use sentence case.
- **Installer**: Cancel, Install and Finish take their roles in an `ActionRow`, and a failure shows a
  warning symbol, keeps every choice and offers Retry.
- **Website**: the Downloads page names the action, « Download the Windows installer ».

## 0.61.0: Veka Design Check for apps written in Rust
### Added
- In a debug build, `App::run` checks the views each window shows and prints each warning once in the console,
  with its rule: spacing or padding off the spacing scale (VG-SPACING-01), more than one prominent button in a
  window or sheet (VG-BUTTON-01), an icon-only button without `.help` (VG-BUTTON-02), a destructive choice
  without Cancel (VG-ALERT-02).
- Only the app's own numbers count: Veka's views and `.vk` views use `Gap::Exact`, a new variant for distances
  chosen on purpose. `stack`, `stack_aligned`, `padding` and `padding_hv` note where they are called from.
- `App::design_allow([…])` and `veka_app_design_allow` skip rules; `VEKA_DESIGN_CHECK=0` turns the check off
  (`=1` on, in a release build). `Surface::design_check(&allow)` runs it in tests.

## Website: the rules of the Veka Guidelines on the Design pages
### Added
- Each Design page of the website ends with the rules of its guidelines (id, level, statement in French) and a
  link to the full English text; a new "Veka Guidelines rules" page lists every rule.
- `guidelines: presentations, settings` in a page's front matter lists those rules; `<!-- rules: all -->` gives
  the index. The statements come from `site/i18n/fr-rules.txt`, and the build fails when a rule of
  `Docs/guidelines/` is missing there or no longer exists.

## 0.60.0: The Veka Guidelines for AIs: MCP tools, design_screen prompt and llms.txt
- `veka mcp` serves the Veka Guidelines: `list_guidelines` (pages and rules, filters `query` and `level`),
  `get_guideline` (a page or a rule such as `VG-BUTTON-03`) and `list_tokens` (spacing, radius, duration,
  material and colors with their default values).
- `check_vk` also returns the Veka Design Check warnings, with their rule and fix, and respects a project's
  `[design] allow`; `design: false` leaves them out.
- `describe_component` lists the rules that name the component.
- The `design_screen` MCP prompt gives the principles, the required rules, the tokens and the steps (write,
  `check_vk`, `render_vk`) before an AI designs a screen; it is built from the guidelines themselves.
- `veka_tooling::guidelines` reads the pages, rules and tokens for other tools (the guidelines are built in).
- The website publishes `llms.txt`, `llms-full.txt` and `guidelines/*.md`, generated from `Docs/guidelines/`.

## 0.59.0: Semantic components: one button order, empty states, inspector and Settings
- `ButtonRole::Primary` (`role: .primary`, `VEKA_BUTTON_ROLE_PRIMARY`) marks the main action: it is
  prominent, Enter chooses it in an alert, and `AlertAction::primary` builds one.
- One button order on Windows and macOS: a two-button alert puts Cancel on the left and the main action on
  the right whatever the declaration order. `ActionRow` (`veka_action_row`) does the same for the buttons of
  a sheet or a form and pushes them to the trailing edge. Destructive buttons use the `danger` token.
- `ContentUnavailableView` shows an empty state: a large symbol, a title, a description and its buttons;
  `ContentUnavailableView::search(text)` gives the standard “No Results” (`veka_content_unavailable`,
  `veka_content_unavailable_search`).
- `.inspector(isPresented, content)` shows a panel on the trailing side of a view, for the properties of
  the selection (`veka_inspector`).
- `App::settings(view)` declares the Settings window; every window gets the Settings… command with
  Command or Ctrl and comma (`veka_app_settings`).
- `Form` row insets follow the theme's `spacing.medium` and `spacing.small` tokens (same values as before).
- The Presentations, States, Settings, Navigation and Forms pages of the Veka Guidelines use them.
## Example plugin: an Inspector panel for Veka Editor
- The Rust example plugin (`examples/plugin-rust`, interface 1.5) has an « Inspector » panel in Veka Editor: the
  view selected in the code, its `title`, and « Rename », which writes a new title into the code.
- A test runs the acceptance of the panels: the inspector reads the selection, its edit changes the code and the
  preview in one step, and one Undo takes both back.

## 0.58.0: The panels of plugins in Veka Editor
- When the open file uses a plugin (`use lyoka`, or one of its views), Veka Editor shows its panels: `center` and
  `right` ones as tabs beside Preview, Project and Library, `left` ones under the explorer, `bottom` ones under
  the code. Opening a file that does not use it brings the preview back.
- `PluginView(name: "lyoka.Inspector")` in `.vk`: the view of a plugin named by a value.
- `pluginPanels(code)` (Veka Editor): the panels of the loaded plugins a code uses,
  `{ plugin, id, title, place, view }`.

## 0.57.0: Plugin interface 1.5: panels in Veka Editor
- `editor: { panels: [{ id, title, place, view }] }` in `plugin.vk`: a plugin's panels in Veka Editor
  (`center`, `left`, `right`, `bottom`), views it registers only when `is_editor` is true. An exported app's
  `plugin.vk` leaves them out.
- The open document for panels: `document_text`, `document_path`, `document_count`, `document_declaration` (id,
  name, bytes, place, parent) and `document_argument`; `selection_get` and `selection_set`.
- Edits written into the code: `edit_set_argument`, `edit_insert_child`, `edit_remove`, one undo step each, or
  one for every edit between `edit_begin` and `edit_end` (a drag); an edit that would break the code is refused.
- `resolve_asset` (a resource of the view's project), `on_project_close`.
- `.editorDocument(text:selection:path:project:)` in `.vk` publishes the document (Veka Editor's code editor);
  `veka_ui::document` holds it, with the edit groups.
- Rust SDK: `veka_plugin::editor` and `ViewCall::resolve_asset`.

## 0.56.0: Shared selection between the code and the preview in Veka Editor
- The view declared where the cursor of the code is is outlined in the preview.
- « Select views » in the preview: a click selects the view under the pointer in the code (the innermost one
  written in the file) instead of using it.
- `.sourcePicker(picking: on, selected: place) { place in … }` around a `VkPreview`: the views built from the
  previewed file carry the place of their declaration (`{ line, column }`).
- `vkDeclarations(code)`: the views written in a `.vk` text, with their bytes from the name to the end of the
  modifiers; `vkDeclarationAt(code, offset)` and `vkDeclarationAt(code, line, column)` find one.

## 0.55.0: Undo for the whole document in Veka Editor
- A change of a `TextEditor`'s text made elsewhere (a completion, a plugin's edit, a reload) is now one undo
  step: Undo gives the text back as it was, and Redo makes the change again.
- `.windowUndo()`: the `TextEditor`s under it also take Undo and Redo (menu or shortcut) when the focus is
  elsewhere in the window and nothing else takes them.
- Veka Editor keeps one undo history per open file, also after saving, until the file is closed, and Undo
  works from the preview as well as from the code.

## 0.54.0: Moments of life: symbol tiles, working surfaces and celebrations
- `SymbolTile(name, color)` draws a white symbol on a rounded tile of a color, the icon of a settings list
  or a sidebar row (`SymbolTile("wifi", color: .blue)` in `.vk`, `veka_symbol_tile` in C and plugins).
- `.working(true)` marks the Abstract Waves surfaces of a subtree as busy: their waves flow faster and take
  their color until it is false, instead of a spinner beside them (`veka_working`).
- `.celebrate(value)` makes those surfaces bloom once each time the value changes: their color rises at
  once and fades out in under a second, never when the view first appears (`veka_celebrate`).
- The Motion, States and Symbols pages of the Veka Guidelines say when to use them.

## 0.53.0: Color and life: vibrance and the ambient background
- `vibrance` sets how much color and life an app shows: `calm`, `balanced` (the default) or `vivid`.
  `App::vibrance(…)` for every window, `.vibrance(…)` in Rust and `.vk`, `veka_vibrance` in C and plugins.
- Every app window now has an ambient background: a slow, soft mesh of the app's spectrum behind its content,
  which Abstract Waves surfaces bend. None when calm, for floating panels, transparent windows and windows
  with a system material (Mica, Acrylic), or with reduced transparency; still with reduced motion.
  `.ambient_background()` (`ambientBackground()`, `veka_ambient_background`) adds one to any view.
- An inactive window quiets down: its ambient background stops and fades, and materials show a quarter of
  their color, so the active window stands out.
- Calm softens the color of matter; vivid keeps buttons and toggles colored at rest.
- The Color page of the Veka Guidelines describes the three levels; a before / after scene renders the same
  app in each of them.

## 0.52.0: Short names for the views of plugins (`use lyoka`)
- `use lyoka` at the top of a `.vk` file lets it write the views of that plugin without their prefix:
  `Scene { Camera(fov: 60) }` for `lyoka.Scene { lyoka.Camera(fov: 60) }`. Files without `use` are unchanged.
- The short names are rewritten into the full ones when the file is read: the editor, `veka check` and the app
  resolve them the same way, and the plugin receives the full name and its arguments.
- A view of the file wins; a name of two used plugins, or of a used plugin and Veka, is an error that asks for
  the full name; `use` of a prefix no activated plugin has is an error.
- `views: ["Scene", …]` in `plugin.vk` lists a plugin's views, so `veka check` and the editor know them
  without loading the library; the views a loaded plugin registers count too.

## 0.51.0: GPU views for plugins (plugin interface 1.4)
- `gpu_view(call, key, desc)`: a view of a plugin shows what the plugin draws with the GPU, composed by
  Veka without copy or CPU wait. The plugin gets the window's own device, queue and texture (D3D12 on
  Windows, Metal on macOS), records its work and submits it on that queue before returning; Veka's
  composition, submitted after on the same queue, samples the same texture.
- Veka owns two textures per drawing (BGRA 8 bits, sRGB-encoded, premultiplied alpha, physical pixels),
  alternates them, gives a new pair on resize or scale change, and releases the drawing once the GPU is
  done when the view goes away. D3D12 textures have `ALLOW_SIMULTANEOUS_ACCESS`.
- `VEKA_GPU_AGAIN` animates without re-evaluating the views; `gpu_redraw(view)` asks for a frame from any
  thread. A plugin with `"gpu-views"` in `provides` makes Windows windows use D3D12 when the system has it.
- Rust SDK: `ViewCall::gpu_view` and `veka_plugin::gpu`; core: `veka_render_wgpu::gpu_views`. Not yet in host
  mode. Not tried on a real GPU yet (Windows and macOS were unavailable): only built for both systems.

## 0.50.1: Pointer moves no longer rebuild the interface in each event
- A pointer move hit-tests the interface of the last frame (what the user sees) instead of rebuilding the
  tree first when a state changed: during a drag that writes a state on each move (the bar of a `veka/dock`
  panel), the tree was rebuilt and laid out once per event, so a few hundred moves in a frame took half a
  second. The frame now rebuilds once what the moves changed. A press, a release, a key or a scroll still
  sees the tree as the last events left it.
- Host mode: `Surface::pointer_taken_shown(p)` answers against the last frame; `veka_app::Host` uses it for
  pointer moves (`pointer_taken` still rebuilds first, for presses).
- Hit testing walks the tree without allocating (children from the top one down, a list only when a child
  has a `.z_index`), and the open menus are found without listing every node.
- A benchmark of a large view (a dock with a table, a chart and a floating panel):
  `cargo run --release -p veka-ffi --example event_bench`. Median per frame, events of the frame, before →
  after: hover with 4 moves 0.31 → 0.13 ms, drag with 16 moves 27.85 → 0.06 ms, drag with 256 moves
  512.94 → 0.80 ms. The frame itself stays at about 1.6 ms (the dock space is rebuilt once per frame).

## 0.50.0: Custom symbols drawn at several weights, and the SF Symbols template
- A layer of a custom symbol can be drawn at other weights than regular: `path.ultralight "…"`,
  `path.black "…"` (and `thin`, `light`, `medium`, `semibold`, `bold`, `heavy`) next to its `path` in a
  `.vkglyph` file. The symbol is then drawn between its drawings at any weight from 1 to 1000 (the
  lightest or heaviest drawing outside them), instead of growing by its outline. A drawing without the
  same points in the same order as `path` is refused with its line.
- `import_svg` (and Import SVG… in Veka Symbols) reads the custom symbol template of SF Symbols: the
  Small-scale drawings (`Ultralight-S`, `Regular-S`, `Black-S`, and any other weight drawn) become the
  drawings of each layer; the paths with the same layer in their classes make a layer, with its role
  (`hierarchical-0:secondary`) and color (`multicolor-0:systemRedColor`). The cap line is 15 units tall on
  the grid of 24, each drawing centered between its margins. Refused with a clear message: a template
  without Regular-S, or whose drawings do not have the same paths and points.
- `to_template(symbol)` and Export Template… in the symbol editor of Veka Symbols write any symbol, built-in
  or custom, as a template (Ultralight, Regular and Black): strokes become their outline at each weight,
  to redraw in a drawing app and import again. The editor shows the weights each layer is drawn at; Split
  and Merge keep the drawings at other weights.
- `veka_symbols`: `Layer::masters`, `Layer::path_at`, `Glyph::at_weight`, `Glyph::has_masters`,
  `compatible`, `lerp_path`, `outline_stroke`, `WEIGHTS`, `weight_named`, `weight_name`, `is_template`,
  `import_template`, `to_template`.
## 0.49.0: Veka Editor redesign, splash and Veka Setup for Windows
- The editor and Windows setup share one Veka splash. It grows to the destination window and fades over its content. Windows setup can appear even if the splash stops receiving frames.
- Windows now prepares the editor and interactive installer behind a fresh splash on each launch. The fade waits for the destination window to render. Aligned the glass logo with its orbits, matched the panel corners and separated the installer drag areas from the controls.
- The editor now opens a separate centered, transparent, always-on-top splash with continuous motion. Click or press Escape to skip it, including when opening a project.
- Added a frameless bilingual Windows setup with animated transitions, a draggable logo area, per-user and machine-wide options and a `--preview` simulation. The final screen offers to open the editor only after Finish. Existing unattended installer arguments still go to Inno Setup.
- Added a fixed line-number gutter, highlighted the current line and kept both scrollbars at the edges of the code pane. Tab accepts the first active suggestion and otherwise indents as usual.
- Moved project commands, preview controls, Symbols and updates into application menus. Preview follows the system or explicitly uses light or dark mode. Turn off Live preview to stop rendering while editing.
- Added contextual .vk completions with documentation and a keyboard shortcut to accept the first result. Long source lines scroll horizontally by default. View > Wrap lines restores wrapping. The status bar shows the line and column.
- Added a welcome screen, source search, a collapsible Design Check panel and a persistent save indicator.
- Updated the project, preview and library panels to use Veka Guidelines. Export errors keep the current options available for retry.
- Save pending edits before switching projects or creating a file. Confirm package removal and require deliberate file deletion.

## 0.48.0: Design tokens, Veka Guidelines and Veka Design Check
- Colora themes now supply spacing, radii, material opacity and animation durations. Stacks and grids default to `spacing.small`. Explicit numeric values stay fixed.
- Added Success, Warning and Danger colors, numeric text, capsule and concentric corners, and named tokens for Rust, .vk, C and plugins through the existing schema.
- Added the [Veka Guidelines](guidelines/README.md) with six design principles, foundations, component choices, interaction patterns, accessibility checks and platform guidance.
- Added design warnings and exact token fixes to the editor, with project and line exceptions.
- Added `veka check --design` and `--deny-design` for files and projects. See [Design Check](DESIGN_CHECK.md).

## CI: macOS jobs off unless `MACOS_CI` is set
- The macOS jobs (CI tests and the macOS disk image) only run when the repository variable `MACOS_CI` is
  `true` (Settings > Secrets and variables > Actions > Variables), and on fork PRs. Off by default: the
  project's Mac is offline and its queued jobs kept every PR pending. Releases go out with the Windows
  installer only while it is off.

## 0.47.0: Plugin interface 1.3: nested declarations and the folder of a view
- A call given by `child_call` now has its own children: `child_count` and `child_call` work on it at every
  depth (`Scene { Entity { Model { Material } } }`), with the evaluated arguments and without building
  anything. A plugin can tell a leaf (no children) from a child that is not a view of a plugin (`child_call`
  null) and report it as unsupported. Rust SDK: `ChildView::children`.
- `source_dir(call)` gives the folder of the `.vk` file that wrote a view (the previewed file's folder in the
  editor) and `project_dir(call)` the root of its project, to resolve relative resources. Rust SDK:
  `ViewCall::source_dir()` and `ViewCall::project_dir()`. In `.vk` hosts: `Program::set_source_dir` and
  `System::view_in`.
- The example plugin in Rust shows both (`hello.Outline`, `hello.Folder`). Plugins built for 1.0 to 1.2 keep
  working.

## 0.46.1: Executable helpers in `.vkplugin` packages
- Installing a `.vkplugin` (or `.vkaddon`) on macOS and Linux keeps the Unix permissions the zip recorded:
  a CLI shipped with `0755` can be launched directly from the user's or the project's library. The setuid,
  setgid and sticky bits are dropped; the owner can always read and write.
- `executables: ["bin/tool"]` in `plugin.vk` lists the programs a plugin ships: they are made executable
  (`0755`) when it is installed, even from a zip made on Windows. A path for another system may be absent.

## 0.46.0: App menus: `.commands`, `CommandMenu`, `CommandGroup` and the menu bar
- `.commands(vec![…])` on the root view of a window gives the app its menus, as SwiftUI's `.commands`:
  `CommandMenu("Tools", lines)` adds a menu after View, `CommandGroup(position, placement, lines)` puts lines
  before, after or instead of a group of the standard menus (`NewItem`, `Pasteboard`, `Help`…). The lines
  are those of `Menu` (buttons with their shortcut, toggles as checked lines, submenus, pickers, sections,
  dividers, disabled lines). The standard menus have the lines of the system (Undo, Cut, Copy, Paste, Select
  All, and on macOS Hide, Quit, Minimize, Zoom, Enter Full Screen), sent to the view with the focus or the
  window. The shortcuts of the lines work with no menu open and no menu bar on screen.
- macOS: the menu bar of the system shows the menus of the window in front (`NSMenu`), given again when
  they change; Hide, Quit, Minimize, Zoom and Full Screen are run by the system.
- Windows (choice M1): `MenuBar()` draws the menus as a bar of titles, and `TitleBar` shows it before the
  title. A click opens a menu, the pointer goes from one title to the next while one is open, Alt + the
  first letter of a title or F10 opens one from the keyboard, ← and → go to the next. « Exit » (Alt+F4)
  asks each window to close.
- The menu bar as data: `Surface::menu_bar()` (`veka_foundation::menu::MenuBar`, with `to_json()`),
  `Surface::perform_menu_item(id)`, `Surface::take_app_commands()`; for the platforms,
  `PlatformContext::set_menu_bar` and `PlatformEvent::MenuCommand`.
- `.vk`: `.commands { CommandMenu("Tools") { … } CommandGroup(after: .newItem) { … } }` and `MenuBar()`.
- C: `veka_commands`, `veka_command_menu`, `veka_command_group`, `veka_menu_bar`, `veka_set_app_name`, and
  for hosts `veka_host_menu_bar` (JSON) and `veka_host_perform_menu_item`.
- A studio scene « Menus » and a guide « Menus d'app » on the site.

## 0.45.0: Navigation: stacks, split views, toolbar placements and search
- `NavigationStack` with `NavigationLink(title, value)` and `.navigation_destination(|v: T| page)`: the
  page of a value slides in from the right (still when motion is reduced), and the back button of the
  toolbar, ⌘[, ⌘← or Alt+← goes back. The path is kept by the stack, or by the app: `NavigationStackPath`
  (a `State<Vec<T>>`) or `NavigationStackWith` (a `NavigationPath` of several types). `Navigator`, read
  from the environment, pushes and pops from code.
- `.navigation_title`, shown in the toolbar (in a stack, the title of the page on top).
- Toolbar placements: `ToolbarItem(placement, view)` and `ToolbarItemGroup` put items at the start
  (`Navigation`), in the center (`Principal`) or at the end (`PrimaryAction`). The outermost view with a
  toolbar draws the only bar: the items, titles and search fields of the views inside it go up into it.
  A sheet or a popover keeps a bar of its own.
- `NavigationSplitView(sidebar, detail)` with `.content(view)`, `.column_visibility(state)` and a toolbar
  button that hides the sidebar; `.navigation_split_view_column_width(min, ideal, max)`.
- `.searchable(text, placement, prompt)`: a search field in the toolbar (or at the top of a sidebar), ⌘F
  goes to it; `.search_suggestions(views)` under it while one types, `.search_completion(text)` puts a
  suggestion's text in the field.
- `.vk`: `NavigationStack(path: $path)`, `NavigationLink("Title", value: v)`,
  `.navigationDestination(for: String.self) { v in … }`, `.navigationTitle`, `ToolbarItem(placement:)`,
  `ToolbarItemGroup`, `NavigationSplitView(columnVisibility:)`, `.navigationSplitViewColumnWidth`,
  `.searchable(text:placement:prompt:)`, `.searchSuggestions` and `.searchCompletion`.
- C API: `veka_navigation_stack` (a path of texts, one per line), `veka_navigation_link`,
  `veka_navigation_destination`, `veka_navigation_title`, `veka_toolbar_item`, `veka_navigation_split_view`,
  `veka_navigation_split_view_column_width`, `veka_searchable`, `veka_search_suggestions` and
  `veka_search_completion`.
- Abstract Waves Studio: a "Navigation" scene in "In context".
- Site: the guide « Navigation ».

## 0.44.0: The layer and animation editor of Veka Symbols
- **Veka Symbols edits symbols.** **Edit Layers** (a custom symbol) or **Edit Animation Settings** (a
  built-in one) opens the editor in place of the grid: the layers on the left, the symbol large in the
  middle with the selected layer outlined, and its settings under it. The preview and the effects bench of
  the inspector play the symbol as it is being edited, and every view shows the change at once.
  - Layers of a custom symbol: move up or down, rename, merge with the next one, split into its shapes, and
    choose their style (stroke, fill, fill and stroke).
  - For every symbol: each layer's role, its own color in the multicolor mode, its place in the variable
    value, its pivot (a click on the symbol places it), the group it moves with, and the knockout.
  - **Save** keeps a custom symbol in its `.vkglyph`, and the settings of a built-in symbol in
    `bell.settings.vkglyph`, in `Symbols/` of the user's Veka library. **Revert** goes back to the saved
    symbol, **Export SVG…** writes it as an SVG (a group for each layer), **Done** closes the editor.
- **`.vkglyph` settings of built-in symbols**: `settings "bell" { layer 1 { pivot 12, 4  group 1 } }`
  changes the role, color, variable place, pivot, group or knockout of a built-in symbol's layers (by their
  place, 0 first) while it keeps its drawing; `bell.fill` sets the filled drawing. Its variants follow.
  They load as custom symbols do (a file, a folder, a project's `Ressources/Symbols`).
- Rust: `veka::symbols::register_settings`, `unregister_settings`, `settings_of`, `builtin_glyph`,
  `parse_glyph_file`, `SymbolSettings`, `LayerSettings`, and `CustomSymbol::to_svg`;
  `veka::app::save_file_dialog`.

## 0.43.0: Alerts and confirmation dialogs
- `.alert(title, presented, actions, message)` shows an alert over the window while a boolean state is
  true, and `.confirmation_dialog(title, title_visible, presented, actions, message)` asks to confirm an
  action, its buttons one under the other with the `Cancel` one last. Veka draws both, in the look of the
  controls, on macOS and Windows. A click on a button closes the dialog, then runs it; an alert without
  buttons shows « OK ».
- Button roles: `AlertAction::new`, `::destructive` and `::cancel`, and `.role(ButtonRole::…)` on any
  `Button`. Enter runs the default button (the first one without a role, never a destructive one), Escape
  the `Cancel` one. A destructive button is drawn in red, in an alert or anywhere else.
- `.vk`: `Button("Delete", role: .destructive)`, `.alert(…, isPresented:, message:) { buttons }` and
  `.confirmationDialog(…, isPresented:, titleVisibility:, message:) { buttons }`.
- C API: `veka_alert`, `veka_confirmation_dialog` and `veka_button_role` (`VekaButtonRole`).
  `veka_button` now takes a NULL function: the button does nothing (a `Cancel` button, for example).
- A sheet (or an alert) put on a large view no longer hides that view while it is open: only a view the
  sheet grows out of, such as a button, fades into it.
- Abstract Waves Studio: an "Alerts" scene in "In context".
- Site: the guide « Alertes et confirmations ».

## 0.42.0: Custom symbols, the `.vkglyph` format and SVG import
- **`.vkglyph`**, the file of custom symbols: a small text file in the spirit of `.vk`, with the glyph's
  name, keywords and category, and its layers, each with a style (`.stroke`, `.fill`, `.fillAndStroke`), a
  role, a color for the multicolor mode, a place in the variable value, a pivot, a group, a knockout and its
  SVG path on the grid of 24. Custom symbols take every modifier and effect of the built-in ones, and their
  variants (`.circle`, `.slash`…). A name of a built-in symbol is refused.
- **`.vk`**: `Image(symbol: "my.logo")`. A project's `Ressources/Symbols/*.vkglyph` files are loaded on their
  own (when it runs, in an exported app, and in the editor's preview).
- **Rust**: `SymbolImage("my.logo")`; `veka::symbols::register_file`, `register_dir`, `register_symbol`,
  `unregister_symbol`, `custom_symbols`, `parse_vkglyph`, `CustomSymbol::to_vkglyph` and `import_svg`.
  `veka::app::open_file_dialog` opens the system's Open dialog from Rust.
- **C**: `veka_image_symbol`, `veka_symbols_register_file` and `veka_symbols_register_dir`.
- **SVG import**: each group of the drawing becomes a layer (groups around everything are opened), and each
  shape outside groups another. Shapes without fill become strokes, the others fills; a fill of its own
  color becomes the layer's multicolor color. Paths, circles, ellipses, rectangles, lines, polylines and
  polygons are read, with their transforms; `<defs>` and the like are left out. The drawing is brought to the
  grid of 24, centered, and its layers get roles as the built-in symbols do.
- **Veka Symbols**: an **Import SVG…** button, the **My Symbols** category, and **Remove** for a custom
  symbol. Imported symbols are kept as `.vkglyph` files in `Symbols/` of the user's Veka library, and the code
  to copy uses `Image(symbol:)`, `SymbolImage` or `veka_image_symbol` for them.

## 0.41.1: The studio fits its default window again
- Abstract Waves Studio: the eight scenes of "In context" are chosen in a menu. Side by side, they made the
  top bar wider than the window and pushed the inspector out of it.

## 0.41.0: Forms, date pickers, progress views, gauges and links
- `Form` with `.form_style`: `Columns` (the default, as the classic settings of macOS) puts the titles of
  `Toggle`, `Picker`, `Stepper`, `DatePicker` and `LabeledContent` in a column of labels aligned right, the
  controls after it; `Grouped` puts the rows in rounded groups, as System Settings. `FormSection` groups rows
  under a header. `LabeledContent(label, content)` shows a value with its label.
- `DatePicker` bound to a `State<DateTime>`, `State<Date>` or `State<Time>`, with `.displayed_components`,
  `.range`, `.from` and `.through`. The `Field` style has a segment per component (arrows, digits, ← → and
  Tab); the `Graphical` style opens a calendar in a popover. The first day of the week is the environment
  value `FirstWeekday` (Monday by default).
- Dates: `Date`, `Time` and `DateTime` in local time, with the calendar computed by Veka (leap years, day of
  the week, adding days and months). `DateTime::now()` reads the system's local time, or the host's with
  `set_local_now`. Features `chrono` and `jiff` add `From` conversions; `timezones` adds `DateTime::now_in`.
- `ProgressView` (a spinning wheel, still when motion is reduced), `ProgressViewValue` and `ProgressViewWith`
  (a bar), with `.progress_view_style` (`Linear`, `Circular`). `Gauge` and `GaugeWith` with their labels and
  `.gauge_style` (`LinearCapacity`, `AccessoryCircular`). Both follow `.tint`.
- `Link(title, url)` opens the address in the system's browser (`NSWorkspace` on macOS, `ShellExecuteW` on
  Windows), or with `.on_open_url` around it. The links of a `Text` now open in the browser too when nothing
  handles them.
- `Label` follows `.label_style` (`TitleAndIcon`, `TitleOnly`, `IconOnly`); `LabelWith(title, icon)` takes
  any views.
- `.vk`: `Form`, `Section(header:)` in a form, `LabeledContent`, `DatePicker` bound to a text state
  (`"2026-12-12"`, `"14:30"`), `ProgressView`, `Gauge`, `Link`, and the modifiers `.formStyle`,
  `.datePickerStyle`, `.progressViewStyle`, `.gaugeStyle` and `.labelStyle`.
- C: `VekaDateTime`, `veka_state_new_date_time`, `veka_state_get_date_time`, `veka_state_set_date_time`,
  `veka_date_time_now`, `veka_set_local_now`, `veka_set_open_url`, `veka_progress_view`, `veka_gauge`,
  `veka_link`, `veka_label_with`, `veka_form`, `veka_form_section`, `veka_labeled_content`,
  `veka_date_picker` and the style functions.
- Studio: a "Controls" scene. Site: the guide "Formulaires, dates et progression".

## 0.40.0: Liquid motion for the Abstract Waves controls
- Abstract Waves: a slider's knob and a segmented picker's selection now move as a drop of matter, modeled
  frame by frame on Liquid Glass. Dragged, the knob sticks to the pointer and stretches along the track as
  much as it goes fast (keeping its area); when it stops it overshoots into a squash, then wobbles to rest.
  The selection lifts into a lens bigger than the bar, travels on a spring stretched by its speed, lands
  with a slight overshoot, then sinks back flat. A press on the track sends the knob there on its spring.
- The stretch and the wobble turn around a pivot that slides toward the side of the motion: the drop
  trails behind and, once it stops, wobbles mostly on its trailing side; still, the pivot comes back to
  the center. The wobble is slower.
- Buttons: pressed, the capsule swells with a little bounce; held, it does not move and
  only stretches slightly toward the pointer, its far side about holding and the near side reaching
  out, its label following; the pivot flips sides without a jump when the pointer crosses the button's
  middle. Released, it wobbles back through its place.
- A button turns into the sheet or the popover it presents: the button fades away as the surface grows
  out of it, and comes back only as the surface shrinks into it. A popover takes the button's place (from
  its top, over it) instead of opening below it.
- The same motion everywhere: a toggle's knob travels as a drop (stretched by its speed around a pivot
  that leads it), a held scroll thumb stretches along its axis and wobbles when it stops, and the button
  of a menu (`Menu`, `Picker` in menu style) and the held half of a stepper stretch toward the pointer
  like a button.
- Morph of menus and popovers: the two axes no longer grow together. The capsule first widens, then pours
  down into the menu; closing, the menu first goes back up, then narrows into its button.
- New internal `jelly` module (position, stretch and lift springs), shared by both controls.
- Test `waves_motion` (renders films with `VEKA_DUMP_DIR`).

## 0.39.0: Shared models, custom environment values and preferences
- `Shared<T>`: a value shared by several views and created anywhere (in `main`, by a game), as SwiftUI's
  `@Observable` model. Veka notes the views that read it while they are evaluated and evaluates only them
  again when it changes (`get`, `with`, `update`, `set`). `ObservationRegistrar` does the same for data kept
  elsewhere, field by field.
- Custom environment values: the `EnvironmentKey` trait, `.environment::<K>(value)` and
  `Environment::get::<K>()` in a view. `.environment_object(shared)` and `Environment::object::<T>()` pass a
  model down the tree.
- Preferences: the `PreferenceKey` trait (default value and `reduce`), `.preference::<K>(value)`,
  `.on_preference_change::<K>(…)`, `.overlay_preference_value::<K>(…)` and `.background_preference_value`.
- `.vk`: `@Observable class Name { var field = value }` with tracking per field, `Name(field: value)`,
  `object.field = …` in actions, `.environment(object)` and `@Environment(Name.self) var object`.
  Preferences by name: `.preference("name", value)`, `.onPreferenceChange("name") { v in … }`,
  `.overlayPreferenceValue` and `.backgroundPreferenceValue`.
- C: `veka_view` (a view evaluated on its own, as `component`), `veka_shared_new`, `veka_shared_free`,
  `veka_shared_read`, `veka_shared_read_key`, `veka_shared_changed`, `veka_shared_changed_key`,
  `veka_environment_pointer`, `veka_environment_get_pointer`, `veka_environment_number`,
  `veka_environment_get_number`, `veka_preference` and `veka_on_preference_change`.
- Studio: a "Data" scene. Site: the guide "Share data between views".

## 0.38.0: Grids, baselines, alignment guides, GeometryReader and custom layouts
- `Grid` and `GridRow`, as in SwiftUI: columns take the width of their widest cell and rows the height of
  their tallest. A view put directly in the grid (a `Divider`) spans every column without sizing them.
  Cell modifiers: `.grid_cell_columns`, `.grid_column_alignment`, `.grid_cell_anchor` and
  `.grid_cell_unsized_axes`.
- `Alignment::FirstTextBaseline` and `LastTextBaseline`: a `HStack` puts the texts of its children on one
  baseline, whatever their font, inside composite views too.
- Alignment guides: `.horizontal_alignment_guide` and `.vertical_alignment_guide` move the point by which a
  view is aligned in a stack, from its `ViewDimensions` (size and baselines).
- `GeometryReader` builds its content during the layout from a `GeometryProxy` (`size()`,
  `frame(Local | Global | Named)`), with `.coordinate_space(name)`.
- The `Layout` trait (`size_that_fits`, `place_subviews`, a cache kept with the view), `LayoutSubviews`
  and `.layout_value::<K>(…)`. `AnyLayout` switches between stacks and custom layouts while the subviews
  keep their state and animate to their new place.
- `.vk`: `Grid`, `GridRow(alignment:)`, the cell modifiers, `.firstTextBaseline` and `.lastTextBaseline`,
  `.alignmentGuide(_, value:)`, `GeometryReader { proxy in … }` (`proxy.size`, `proxy.frame`,
  `proxy.named.<space>`) and `.coordinateSpace(name)`.
- C: `veka_grid`, `veka_grid_row`, `veka_grid_row_aligned`, `veka_grid_cell_columns`,
  `veka_grid_column_alignment`, `veka_grid_cell_anchor`, `veka_grid_cell_unsized_axes`,
  `veka_hstack_vertical`, `veka_horizontal_alignment_guide`, `veka_vertical_alignment_guide`,
  `veka_geometry_reader`, `veka_geometry_size`, `veka_geometry_frame`, `veka_coordinate_space`,
  `veka_custom_layout` with the `veka_subview_*` functions, `veka_layout_value` and `veka_any_layout`.
- Studio: a "Grid" scene. Site: the guide "Grids, geometry and layouts".

## 0.37.0: Rich text, line limits and real italics
- `Text("a") + Text("b").bold()` joins texts into one, each piece keeping its font, weight, color, italic or
  lines, as in SwiftUI. A view other than a text is put side by side instead.
- `AttributedString` (attributes per range, `TextAttributes`) and `AttributedString::markdown(…)`:
  `**bold**`, `*italic*`, `~~struck~~`, `` `code` `` and `[link](url)`. `Text(…)` takes a string, an
  `AttributedString` or a view (`Text(SystemImage("star.fill"))`, a symbol inside the text).
- `.vk`: a string written as it is in `Text("…")` reads as Markdown; a variable, an interpolation or
  `Text(verbatim:)` stays as it is.
- Text modifiers: `.bold()`, `.italic()`, `.monospaced()`, `.underline(pattern:color:)`,
  `.strikethrough(pattern:color:)` (solid, dot, dash, dashDot, dashDotDot), `.tracking`, `.kerning`,
  `.baselineOffset`. They apply to every text of the subtree.
- Paragraph modifiers: `.lineLimit(n)`, `.lineLimit(a...b)`, `.lineLimit(n, reservesSpace:)`,
  `.truncationMode(.head | .middle | .tail)` with "…", `.minimumScaleFactor(x)` (the text shrinks before it
  is cut), `.multilineTextAlignment` and `.lineSpacing`.
- Links take the accent color, show the pointing hand and call `.on_open_url` (Rust and C).
- The 12 italics of LT Flode Neue are embedded next to the upright weights: `.italic()` uses the real
  italic. A font of the app without an italic gets slanted glyphs.
- `veka-text`: `TextStyle` gains italic, monospaced, tracking, baseline offset, underline and
  strikethrough; `TextSystem::layout_rich` (attributes per range, inline boxes), `layout_fit` (line limit,
  truncation, minimum scale) and `set_monospace_family`; `TextLayout` gives decorations, links and
  inline boxes.
- C: `veka_text_markdown`, `veka_text_view`, `veka_text_concat`, `veka_bold`, `veka_italic`,
  `veka_monospaced`, `veka_underline`, `veka_strikethrough`, `veka_tracking`, `veka_baseline_offset`,
  `veka_line_limit`, `veka_truncation_mode`, `veka_multiline_text_alignment`, `veka_line_spacing`,
  `veka_minimum_scale_factor` and `veka_on_open_url`. `veka_text` still shows its text as it is.
- Studio: a "Text" scene. Site: the guide "Mettre en forme du texte".

## 0.36.0: Veka Symbols, the library of symbols
- **Veka Symbols** (`VekaSymbols`), an app written with Veka, as Apple's SF Symbols app: the categories on
  the left, a search by name or keyword and the grid of the 5 561 symbols in the middle, and the inspector on
  the right. It shows the selected symbol with any weight (a slider from thin to black that snaps to the
  named weights, shown as `Regular · 400`), scale, rendering mode, the primary, secondary and tertiary
  colors, gradient, variant (`.fill`, `.circle.fill`, `.slash`…) and variable value (Color or Draw), and a
  bench for the effects (play once, or while active, at any speed). A **Variable** category lists the
  symbols with variable layers. It copies the name, or the code that draws the symbol as shown, in `.vk`,
  Rust or C.
- Variable Draw (`.symbolVariableValueMode(.draw)`) on a symbol without variable layers draws its whole
  outline up to the value, as SF Symbols fills a shape's outline.
- C: `veka_font_weight_value` (any weight, 1 to 1000), `veka_image_scale` and
  `veka_symbol_variable_value_mode`.
- Veka Editor opens it with its new **Symbols** button (`openSymbols()`); the Windows installer adds it to the
  Start menu, and the macOS app carries it next to the editor. `cargo run -p veka-editor --bin VekaSymbols`
  opens it from the sources.
- Fix: an adaptive `LazyVGrid` measured without a width (in a flexible frame of a stack) asked for as many
  columns as infinity holds, and ran out of memory; it now has one column then.

## 0.35.3: The editor fits a narrow window
- Veka Editor: its window can no longer be made narrower than its three panes (760 × 480 at least), so
  nothing is cut on either side any more (the Sources column, the Library tab).
- Its top bar is an `OverflowStack`: when the window narrows, Check for Updates, then Dark Preview, Open…
  and New Project… go into a « … » menu at its end instead of being cut or wrapped. Save always stays.
- `OverflowStack` and `.toolbar`: a button, toggle or divider with a `.frame` still folds into the menu
  (it used to stay in the row).

## 0.35.2: Editor selection and preview fixes
- Editor: the selection, the cursor and the clicks now stay on the colored code, however long the file.
  The editor's own layout rounded its lines to whole pixels while the colored text did not, so the
  selection drifted a little further up on every line. Both now use the same coordinates and fonts.
- Editor: the preview stays inside its tab. `VkPreview` never takes more than the place it is given, and
  what it draws (or the clicks it takes) is cut to it, instead of going over the code and the rest of the
  editor. Menus opened from the preview still go over.
- `Element::clipped()`: keeps a view inside the place it is offered and cuts what it draws to it.

## 0.35.1: Round color well with hover and press feedback
- The well of a `ColorPicker` (and the panel's large swatch) is round again in Abstract Waves: the GPU
  renderer clips only to rectangles, so the checkerboard and the color are now drawn as the rounded shape
  cut to each part, instead of relying on a rounded clip.
- The well and the preset colors answer the pointer: a ring while it is over them, dimmed while pressed.
  Only the well opens the panel (as macOS's color well), not the whole row.

## 0.35.0: Small layout modifiers, as in SwiftUI
- `.overlay(alignment:) { … }` and `.background(alignment:) { … }`: a view in front of or behind another,
  at its size and aligned in it. `.background(.blue)` still paints a color. Rust: `overlay`,
  `overlay_aligned`, `background_view`, `background_view_aligned`.
- `.mask { … }`: the view shows only where the mask is opaque. It uses a new blend mode, `destinationIn`, in
  `veka-graphics` and the wgpu renderer.
- `.fixedSize()` and `.fixedSize(horizontal:vertical:)`: the view takes its ideal size (a text that does not
  wrap).
- `.layoutPriority(x)`: in a stack, the views of higher priority get their space first.
- `.position(x:y:)` and `.zIndex(x)`: a view of higher index is drawn above its siblings and takes the
  pointer first.
- `.frame(…, alignment:)` aligns on both axes (`.topLeading`, `.bottom`…), with the new `Alignment2D`.
  `.frame(alignment: .leading)` is now vertically centered, as in SwiftUI. Rust: `.frame_alignment(…)`.
- C: `veka_overlay`, `veka_background_view`, `veka_mask`, `veka_fixed_size`, `veka_layout_priority`,
  `veka_position`, `veka_z_index`, `veka_frame_alignment` and `VekaAlignment2d`. `VEKA_BLEND_MODE_DESTINATION_IN`
  comes after the other blend modes.
- Abstract Waves studio: a "Layout" scene. Site: the guide "Ajuster la mise en page".

## 0.33.0: A Veka title bar drives the host's window
- Host mode: the window buttons of the views (`veka_window_controls`, `veka_title_bar`) reach the host.
  `veka_host_set_window_command_callback(host, callback, user)` gets `VekaWindowCommand` values
  (`Minimize`, `ToggleMaximize`, `Close`, `ToggleFullscreen`, `Activate`) after each event and drawing,
  and the host runs them on its own window. Close goes through the app's usual close flow.
- `veka_host_set_window_maximized(host, maximized)`: the zoom button's icon and label follow the host's
  window.
- `veka_host_window_region_at(host, x, y)`: `Drag` over a title bar or a `veka_window_drag_area` (a press
  moves the window, a double click maximizes it), `Control` over a window button, `Client` over a view that
  keeps the pointer, `None` elsewhere.
- Rust: `Host::take_window_actions`, `Host::set_window_maximized` and `Host::region_at`.

## 0.32.0: Symbol effects and animations, as SF Symbols
- **Every effect of SF Symbols 7** on `SystemImage`: bounce (up, down), pulse, variable color (iterative,
  cumulative, reversing, hide or dim the inactive layers), scale (up, down), appear, disappear, wiggle (left,
  right, up, down, forward, backward, clockwise, counterclockwise, any angle), rotate (clockwise,
  counterclockwise), breathe (plain, pulse), and the new **draw on / draw off**: the strokes draw or erase
  themselves. Built as in SwiftUI: `SymbolEffect::bounce().down().by_layer()`, or by name
  (`SymbolEffect::from_name("variableColor.iterative.reversing")`).
- **How they play**: `.symbol_effect(e)` (always), `.symbol_effect_active(e, on)` (while true; a state
  effect such as disappear stays applied), `.symbol_effect_value(e, value)` (once each time the value
  changes), and `SymbolEffectOptions` for the speed and the repeats (`.repeat(3)`, `.repeating()`,
  `.non_repeating()`, `.periodic(count, delay)`). Layers move **by layer** (one a little after the other),
  as a **whole symbol**, or **individually** (draw: one layer after the end of the other).
- **Per-layer customization**: a layer can have a **pivot** (rotate and wiggle by layer turn it around that
  point, as the blades of `propeller` and `windmill`) and a **group** (layers of a group move together);
  `pivot=` and `groups=` in `data/annotations.txt`, `Layer::pivot` / `Layer::group` for an app's symbols.
- **Replace**: `.content_transition_symbol(ReplaceEffect::DownUp / UpUp / OffUp / Magic)` animates a symbol
  whose name changes; **Magic Replace** keeps the layers both symbols share and draws the new strokes
  (`bell` → `bell.slash`).
- **`.slash` is now drawn over the symbol itself** (its layers, a gap and the line), as in SF Symbols, instead
  of Tabler's own `-off` drawing, and over the enclosure (`bell.slash.circle`): every crossed-out symbol looks
  the same, and Magic Replace draws only the slash. A symbol that fades fades as one piece, without darker seams where
  its layers meet; draw on and off draw every stroke at once (`veka_symbols::trim_subpaths`).
- With "reduce motion", effects keep their fades and draws but nothing moves.
- `.vk`: `.symbolEffect(.bounce.down, value: count)`, `.symbolEffect(.pulse, isActive: on, speed: 2,
  repeatCount: 3, delay: 0.5)`, `.contentTransition(.symbolEffect(.replace.magic))`. C:
  `veka_symbol_effect`, `veka_symbol_effect_value`, `veka_symbol_effect_with`,
  `veka_content_transition_symbol`.
- Examples: `cargo run --example effets_symboles` and `cargo run --example vk -- effets_symboles`.
- `.vk`: **`.fontWeight` takes a number** too (`.fontWeight(550)`, any value from 1 to 1000), so a `Slider` sets
  the weight of symbols and text continuously; the `symboles.vk` example now has a weight slider.
## 0.31.0: Window buttons together, as on macOS
- **`WindowControls()`** in Rust and `.vk`, `veka_window_controls()` in C: the buttons of a window as one
  component, to put anywhere in a custom title bar (at the top of a sidebar, as in the Finder). In the
  style of the system: the macOS traffic lights (close, minimize, zoom) on the left, or the Windows buttons
  (minimize, maximize, close). `WindowControlsWith(style)`, and `WindowControlsOf(style, controls)` /
  `WindowControls(close:, minimize:, zoom: .fullscreen / .maximize / .none)` for some of them.
- **As on macOS**: the pointer over one light shows the glyphs of all three; the green light goes full
  screen, and with **⌥** held its glyph becomes « + » and it maximizes (it follows ⌥ while the pointer
  stays, through the new `Primitive::modifiers_changed`). In full screen its arrows point inward. The
  lights turn gray when the window is in the background and light up again under the pointer; the zoom
  button is disabled for a window that cannot be resized (`WindowInfo::resizable`, from the platforms);
  `.disabled(true)` grays them all.
- **Abstract Waves**: the lights are drops of matter of their color, at rest too, with a hairline rim;
  they catch a little more light under the pointer, and the held one deepens and swells with a spring. The
  Windows buttons get a soft capsule under the pointer (red for close) that turns into matter while
  pressed; while one is held, the others do not light up. Tuned as the new
  `windowButton` kind, with its specimen in the Abstract Waves Studio. The classic look keeps the flat
  lights and Windows buttons.
- `TitleBar` uses `WindowControls`. The gaps between the lights still move the window; each button stays a
  region for the system (Snap Layouts of Windows 11 over maximize).
- The `fenetres` example opens an « Atelier » window with the buttons in its sidebar (its content fills the
  width, so the sidebar stays on the left once maximized); the custom windows guide shows it.

## 0.30.0: Symbols, as SF Symbols
- **`veka-symbols`**, a new core crate: 5 561 vector symbols in layers, from
  [Tabler Icons](https://tabler.io/icons) (MIT, `crates/veka-symbols/data/TABLER_LICENSE`), drawn as paths
  on a 24 × 24 grid. They answer to the **names of SF Symbols** for 559 common ones (`star.fill`,
  `gearshape`, `magnifyingglass`, `speaker.wave.3`, `data/sf_names.txt`) and to their Tabler name with dots
  everywhere else (`brand.github`; `bell-off` is `bell.slash`). `catalog()`, `categories()` and `search()`
  (names, then keywords) list them; `register()` adds an app's own.
- **`SystemImage("star.fill")`** in Rust, **`Image(systemName: "star.fill", variableValue: 0.5)`** in
  `.vk`, `veka_image_system()` in C, and **`Label(title, systemImage)`**. A symbol follows the font
  (`.font`, `.image_scale(.small / .medium / .large)`, `.resizable()`), its **weight continuously** from
  ultralight to black (`.font_weight`, the width of its strokes) and the foreground style.
- **Variants** (`.symbol_variant`, or in the name): `.fill`, `.circle`, `.square`, `.rectangle`, `.slash`
  and their combinations (`.circle.fill`). Tabler's own drawing is used when it has one (`circle-check`,
  `bell-off`, the filled style); otherwise Veka draws the enclosure (filled: the symbol cut out of it) or
  the slash with its gap.
- **Rendering modes** (`.symbol_rendering_mode`): monochrome, hierarchical (secondary layers at 50 %,
  tertiary at 25 %), palette (`.foreground_style2 / 3`, `.foregroundStyle(a, b, c)` in `.vk`) and
  multicolor (the symbol's own colors: a red `heart`, green battery bars), plus the gradient of SF Symbols 7
  (`.symbol_color_rendering_mode(.gradient)`).
- **Variable value**: layers light up one after the other (`wifi`, `speaker.wave.3`, `cellularbars`,
  `battery.100`…), or draw themselves up to the value (`.symbol_variable_value_mode(.draw)`, SF Symbols 7's
  Variable Draw). The layers, roles, variable layers and colors of the built-in symbols are in
  `data/annotations.txt`.
- `.vk`: enumerations with dots (`.symbolVariant(.circle.fill)`). C: `veka_label`, `veka_variable_value`,
  `veka_symbol_rendering_mode`, `veka_symbol_variant`, `veka_foreground_style`.
- Layers without annotation get their roles from their shapes: an enclosing circle or square, or a part
  much smaller than the biggest (a clapper, waves), is secondary.
- `.font(…)` no longer drops a weight set around it (`.font_weight(…)`), as in SwiftUI: the weight of a
  window or a grid reaches text and symbols that set their own font.
- `cargo xtask symbols <dir>` rebuilds the built-in symbols from the `@tabler/icons` npm package.
- Examples: `cargo run --example symboles` (search the 5 500 symbols, rendering mode, weight, variable
  value) and `cargo run --example vk -- symboles`.
- Tests: every built-in path reads, every SF name and annotation points to a symbol, names and variants,
  sizes, weights, rendering modes, cut-outs and variable values, in Rust, `.vk` and C, and drawn on the GPU.

## 0.29.0: Fold what does not fit into a « … » menu, and `ViewThatFits`
- **`OverflowStack`** (Rust, `.vk` and C `veka_overflow_stack`): a row that moves the items that no longer
  fit into a « … » menu at its end, live as the window is resized, like the toolbar of a macOS window. A
  `Button` becomes a line of the menu (with its shortcut), a `Toggle` a checked line, a `Picker` or a
  `Menu` a submenu, a `Divider` a separator (a divider left alone in the row goes too). The other views (a
  text, a field, a slider) stay in the row.
- **`.overflow_priority(n)`** (`.overflowPriority(n)`, C `veka_overflow_priority`): the lowest priority
  goes first (0 by default); `OverflowPriority::Never` (`.never`, `VEKA_OVERFLOW_NEVER`) keeps an item in
  the row. At the same priority, the items before a `Spacer` go before those after it, from the end.
- **`.toolbar` folds its items** into that menu when the window is too narrow.
- The « … » button has the look of the controls: in Abstract Waves it grows into its menu with the usual
  morph (submenus included), in Classic it is the classic menu button. It has no chevron.
- **`ViewThatFits`** (Rust, `.vk` `ViewThatFits(in: .horizontal) { … }`, C `veka_view_that_fits`), as in
  SwiftUI: shows the first of its variants whose ideal size fits the room on the axes given, otherwise the
  last one. Every variant keeps its state.
- New `.vk` example: `cargo run --example vk -- overflow`.
- Fix: the check of a menu line (a `Toggle`, the choice of a `Picker`) was invisible, because Veka's
  fonts have no `✓`. It is now drawn.

## 0.28.0: Veka's tuned control look, and a studio inspector that explains itself
- **Veka's look of the Abstract Waves controls is the one tuned in the studio**: clear buttons with strong
  highlights, a flatter toggle, a slider knob without a lens, clear menus, popovers, sheets and tooltips
  with a lighter blur, a livelier menu spring… A `ControlTuning` is relative to that look: clarity 0 and
  every internal factor 1 are Veka's look of each kind, and `ControlTuning::default()` still changes
  nothing.
- New internals (studio only): wave height, size and speed, refraction, dispersion, matter opacity and the
  corner radius of panels (menus, popovers, sheets, tooltips, text fields).
- Studio inspector: a line under each setting says what it changes; only the settings a kind uses are
  shown (no spring on a toggle, no swell on a menu); **Same tuning** lists the controls drawn with it and
  **Linked** the kinds tied to it (a menu grows out of its menu button, popovers and sheets start from its
  look, buttons and prominent buttons), a click opening them.

## Website: Stable Abstract Waves frames and palette
- Fixed corruption in WebGPU controls by copying rendered pixels into browser-owned storage before presenting the frame.
- Applied the Abstract Waves blue-to-turquoise gradient to primary website actions and used a readable blue accent for text and focus.

## Website: Design landing and material examples
- Gave Design a live Abstract Waves demonstration and grouped the Human Guidelines into principles, components, and patterns.
- Added a chapter filter and a side-by-side comparison of refractive and reduced-transparency materials, and moved the catalogue previews ahead of their explanations.

## Website: Abstract Waves in navigation and search
- Applied Veka's live Abstract Waves controls to the search sheet and field, platform and search filters, code tabs and site actions.
- Reworked the site layout around its content, replaced the animated home-page background with an interactive .vk counter, and documented navigation and panels in the Human Guidelines.
- Added a Rust reference example for `ControlTuning`.

## 0.27.0: One Abstract Waves Studio for the material and the controls, and `ControlTuning`
- **`ControlTuning`** (public API), as Apple does with Liquid Glass: a few global settings of the controls
  drawn in Abstract Waves, for all of them or one `ControlKind`: `ControlLook { clarity, relief, roundness,
  bounce }` (`.control_tuning(…)` on a view, `App::control_tuning(…)`). The default is Veka's look,
  unchanged. The technical settings (relief, highlights, lens, blur, swell, base, spring of each kind) stay
  inside Veka (`ControlInternals`, hidden): the studio tunes them.
- Every Abstract Waves control reads its tuning: buttons, toggles, sliders, steppers, segmented pickers and
  tabs, menu buttons, menus and submenus, popovers, tooltips, text fields, scroll bars and sheets (the
  morph's spring included).
- **The Design Lab joins the Abstract Waves Studio** (`cargo run --example abstract_waves_studio`; the
  `design_lab` example is gone): **Material** in the list opens the material's settings as before; each
  control opens in **Normal**, **Large** (a magnified copy ×2 or ×3) or **In context** (a use case:
  **Simple** sign-in form, **Medium** settings window, **Complex** inspector with menus, a popover and a
  sheet), in either look or both. On the right, its tuning: the public look (every control or this kind
  only) and Veka's internals, with **Copy** / **Paste** as JSON, **Reset** and **Reset all**.
- A sheet takes its content's ideal width, within the window's margins: a flexible control inside (a menu
  picker) no longer stretches it into a band across the window. In the **Complex** use case, **Details**
  and **Export…** sit at the top of the inspector, so the popover opens over it.
- Tests: the tuning's JSON, a tuning changing the controls and the default changing nothing, every control
  large and every use case in every look, the Complex popover and sheet.

## 0.26.0: Cursor per part of a view
- `.cursor_at(|p| …)`: the cursor at each point of a view, in its own coordinates (0, 0 at its top left, as
  in a `Canvas`), or `None` for the one the views around ask for. A gizmo shows a hand over its rotation
  ring and arrows over its axes. It works under a gesture and over a view that takes no pointer.
  `.cursor(c)` shows one cursor over the whole view.
- New cursor shapes: `ResizeAll` (four arrows, free move or scale), `ResizeNwse` and `ResizeNesw`
  (diagonals) and `Crosshair`.
- C: `veka_cursor_at(element, callback, user)`, with a callback that returns a `VekaCursor` value or
  `VEKA_CURSOR_DEFAULT`. The new values `VEKA_CURSOR_RESIZE_ALL`, `VEKA_CURSOR_RESIZE_NWSE`,
  `VEKA_CURSOR_RESIZE_NESW` and `VEKA_CURSOR_CROSSHAIR` come after the others. The SFML plugin maps them to
  the system cursors.

## 0.25.0: Controls dragged with the mouse, and a morph that reads as one widget
- `Toggle`: the knob can be dragged, as a slider's; released, it goes to the nearer side (the switch turns
  on or off only then). A click still toggles it.
- Segmented `Picker` (and the tabs of `TabView` in Abstract Waves): the selection can be dragged along the
  bar and lands on the nearest segment when released; a press on another segment that slides chooses where
  it is released. In Abstract Waves the dragged selection is matter.
- Both work in the classic look too.
- Submenus grow out of their line in Abstract Waves, with the same spring as menus.
- The morph reads as one widget changing: the menu button is no longer drawn under the surface that grows
  out of it (the surface *is* the button), the surface goes from the button's look (a light base under calm
  matter) to the menu's (an opaque veil, blurring matter, a shadow), the button's text leaves quickly and
  the rows are revealed by the growing surface. A closing menu shrinks back into exactly the button.
- Tests: toggle and segmented drags in both looks, a submenu out of its line, one surface during the morph.

## Website PRs never raise the version
- The `Version` check refuses a PR that raises the version while it only changes the website or the docs
  (`site/`, `Docs/`, `README.md`), so merging such a PR never publishes a Release.

## Website: Abstract Waves controls, search, and reading
- The website now paints the home-page action buttons and the theme switch with live Veka controls on WebGPU.
- The downloads page filters installers by platform, shows published dates and checksums, and handles unavailable releases and API errors.
- Added interface guidelines for downloads and updates.
- Added search filters, links to matching headings, keyboard navigation, and a retry action.
- Added a compact table of contents for narrow screens and guidelines for validating forms and showing feedback.
- Added a catalogue of Abstract Waves controls with light and dark captures from the Veka renderer.

## Website: reference, examples, and troubleshooting
- Added French reference pages for the .vk language, Rust and C APIs, the command line, and MCP.
- Added example tours and troubleshooting pages for installation, unsigned releases, and common errors.

## Website: advanced guides
- Added French guides for animation, themes and dark mode, custom windows, drag and drop, images and
  canvas, and plugins. The Guides overview links to both parts of the path.

## Website: concepts and basic guides
- Added French documentation for view composition, state and bindings, materials and colors, host mode,
  forms, lists and tables, and keyboard focus. The first-window tutorial now includes a C tab and links to
  the concepts path.

## 0.24.0: Mixed toggle
- `Toggle(...).toggle_mixed(true)`: a toggle that is neither on nor off, as for a selection whose items
  differ. The knob sits in the middle of the track with a dash, in the classic look and in Abstract Waves.
  A click still sets the opposite of the bound value; the host clears the mixed state when the items agree.
- C: `veka_toggle_mixed(element, mixed)`.

## Design Lab: fields, tabs, color picker, scroll bar and sheets
- The Design Lab (`design_lab`) also tests the components of set 3 one by one: text field, secure field,
  text editor, tab view, color picker, scroll bar and sheet, each with what to check. The options now sit at
  the top of the sidebar and the list of the 19 controls scrolls under them.

## 0.23.0: Fields, tabs, scroll bars and sheets made of Abstract Waves (components, set 3)
- `TextField`, `SecureField` and `TextEditor`: a flat, rounded well at rest (a hairline, no hard border).
  With the focus, the field turns into a thin pane of calm matter over its color, with a ring of the
  spectrum around it.
- The focus ring of every control is a ring of the spectrum in Abstract Waves.
- `TabView`: the tabs are a segmented capsule centered over the content; the selection slides and turns
  into matter as it moves. The classic look keeps its underlined tabs.
- `ColorPicker`: a round swatch and round presets; its panel is a popover of matter that grows out of the picker.
- Scroll bars: a thin flat capsule; the dragged thumb turns into matter tinted by the spectrum.
- `.sheet`: a surface of matter over the window's color that grows out of the button that presented it (or
  zooms in when it was put on a whole window) while the window dims, and shrinks back when it closes.
- `ByControlStyle` (internal): a view made of other views with one look per `ControlStyle`.
- A popover keeps 8 points from the window's edges, so its border and shadow are never cut (both looks).
- Tests: fields, tabs, scroll thumb and sheet morph in Abstract Waves, both looks rendered.

## Design Lab: menus, popovers and tooltips
- The Design Lab (`design_lab`) also tests the controls of set 2 one by one: the menu picker's morph, a
  `Menu` with a divider and a submenu, a context menu on a card, a popover and a tooltip, each with what to
  check (the morph out of the control and back, closing with Escape or a click beside).

## 0.22.0: Drags with the right or the middle button
- `DragGesture::buttons([…])`: a drag with the right or the middle mouse button (a camera panned in a
  viewport); `DragValue::button` tells the button that started it. The view keeps the pointer until the
  release, with the moves, the velocity and the release as a left drag. A right click that does not move still
  opens the menu of `.context_menu_on_release`; a right drag does not.
- C: `veka_drag_gesture_buttons(element, minimum_distance, buttons, changed, ended, priority, user)` with
  `VEKA_BUTTON_*` bits, and `VekaDragValue.button`.

## 0.21.0: The morph of Abstract Waves: menus and popovers grow out of their control (components, set 2)
- A control and what it presents share **one surface of matter**: when a menu opens, the surface leaves the
  button with its exact capsule and grows with a spring (`.snappy`, a slight bounce) into the menu's rounded
  rectangle; the rows come once it is mostly there. When it closes, the menu is gone at once (it takes no more
  clicks) and its matter shrinks back into the button, which comes back.
- Morphing: `Picker` in menu style and `Menu` (the menu now opens over its button, as on macOS), context menus
  (a drop of matter at the point of the click), `.popover` (out of its view).
- Menus, popovers and tooltips are made of matter over a veil of the menu's color, so their text reads on any
  window. With « Reduce motion », they fade in and out in place.
- The classic look (`ControlStyle::Classic`) keeps its menus under their button, without morph.
- `LayoutCx::request_tick`: a primitive starts an animation from a change seen at layout.
- Tests: the menu button's morph (open at once, the surface between the button and the menu, back into the
  button), a popover growing out of its view, the classic menu under its button.

## Design Lab for the controls
- Example `design_lab`: the controls of Veka one at a time (button, prominent and plain buttons, toggle,
  slider, stepper, segmented and menu pickers), in Abstract Waves, classic or both side by side, on a dark,
  light or colored background, with Veka's spectrum or an app tint, enabled or disabled, with a list of what
  to check on each. Previous / Next go through them in order.

## 0.20.0: Controls made of Abstract Waves (components, set 1)
- Controls are drawn with **Abstract Waves** by default, Veka's own look. The look they had before stays
  available, unchanged, as a backup: `ControlStyle::Classic`, for a whole app (`App::control_style`,
  `Surface::set_control_style`) or a part of it (`.control_style(…)`, `.controlStyle(.classic)` in `.vk`).
- `Button`: a capsule of matter over a light neutral base; pressed, it swells with a spring and the press
  dents the matter and sends a pulse through it. `.button_style(ButtonStyle::Prominent)` (`.buttonStyle(.prominent)`)
  for the main action of a screen: the logo's gradient (or the app's tint) under the matter, a white label;
  `ButtonStyle::Plain`: the label alone, in the accent color (both looks).
- `Toggle`, `Slider`, `Stepper` and segmented `Picker`, following the design guidelines (few surfaces of matter
  at once, no permanent loop): flat at rest, with the spectrum's gradient where something is on or filled; the
  part being touched turns into matter while held (the toggle's knob stretches, the slider's knob becomes a
  swelling magnifying lens, the stepper's half lights up) or while it moves (the picker's selection, stretched
  toward the chosen segment like a drop), then turns back. The `Picker` in menu style is a button of matter.
- The matter of controls is calm (its field does not flow at rest) and follows « Reduce motion » and
  « Reduce transparency » (flat tones). Themes that color controls by state keep working in the classic look.
- Tests: `veka-render-wgpu/tests/waves_controls.rs` (both looks, light and dark, a held knob).

## 0.19.0: One-window docking and panels brought forward (docking)
- `veka/dock`: `dock.Space(allowNativeWindows: false)` keeps every panel inside the space, for a host with one
  window (an SFML editor): a double click on a tab floats it inside the space, floating groups have no window
  button, and the `float` lines of a saved layout show as panels floating inside the space.
- `dock.activate(layout, id)`: the panel in front (shown again when closed, its tab chosen, its group over the
  others), for commands like "Show Console".
- `dock.Space(focused: $focus)`: the space writes the id of the panel the person last clicked in.
- C: `veka_plugin_call_text(name, args, count)` calls a function of a loaded plugin (`"dock.activate"`) and
  gives its result as text.

## 0.18.0: Resized table columns can be kept
- `Table::on_column_resize(f)` and `.on_table_column_resize(f)`: when the person has resized a column (at the
  release), `f` gets the size of every column (`TableColumnSize`: its width, and its weight when it stretches).
  Given back as the columns' widths and weights, they restore the table at the next start.
- In C: `veka_table_on_column_resize(element, callback, user)` and `VekaTableColumnSize`; the sizes go back in
  `VekaTableColumn.width` and `weight` (KrampusEngine keeps them in its settings, as imgui.ini did).

## 0.17.0: Floating tab groups (docking, PR H)
- `veka/dock`: panels floating inside the space form groups, like ImGui's floating dock nodes. A tab or a whole
  floating group dropped on a floating group joins its tabs (on its bar where the pointer is, with a mark; on
  its body last). A group moves, resizes and docks as one by its bar (onto a side, the middle or a tab bar of a
  zone, or another group); a click shows one of its tabs, each tab is dragged out on its own; a double click on
  the bar docks the whole group back.
- The layout keeps them: `overlay a* b c x y w h` (the panels in order, `*` on the shown one), the old
  one-panel lines still read. `DockLayout::join`, `move_group`, `activate_in_group`, `group_of`.
- Floating groups are kept inside the space (a layout made for a larger space, a smaller window), also when
  the window opens smaller than when they were placed or is made smaller; their place in the layout is kept.
- A group being moved lets the one under it show through, with the mark where it would join.
- Fix: the rectangles of zones and tabs that are gone are forgotten, so a drop is not placed with stale ones.
- Fix: a floating group renamed at the same place (a tab joined before its first one) still finds its bar, so a
  tab dropped there goes where the pointer is, not last.

## 0.16.0: Tabs in another order by dragging (docking, PR G)
- `veka/dock`: a tab dropped on a tab bar goes between the tabs where the pointer is, with a blue mark during
  the drag: along its own bar it changes its place, from another zone (or floating) it joins that zone there
  instead of at the end. The order is kept in the `tabs` lines of the layout.
- `DockLayout::insert(id, zone, index)`.

## 0.15.0: Panels floating inside the dock space (docking, PR F)
- `veka/dock`: a tab dropped away from the sides and the middle of a zone floats there, inside the space, over
  the zones: in any window, a host's too (an SFML editor). Its bar moves it, and docks it when dropped on a side
  or the middle of a zone (the zone shows where); a double click docks it back; ⧉ puts it in its own window;
  × closes it; its corner resizes it.
- The layout keeps them: `overlay id x y w h` lines, from the space's top left corner, the last on top. New
  functions `dock.overlays` and `dock.overlay`; `dock.dock` docks them back too.
- The sides of a zone take at most 48 points and its middle at most 60 points on each side of the center, so
  that there is room to float a panel.

## 0.14.0: Floating panels in real windows (docking, PR E)
- Veka's own apps open the floating windows views declare (`Element::floating_window`, C `veka_floating_window`)
  as windows of the system, owned by the app's window, on Windows and macOS: moved and resized by the person
  (`on_move`), closed with their own button (`on_close`), closed with their parent window. On macOS they are
  never turned into tabs of their owner.
- Platform: `WindowDesc::position` and `::owner`, `PlatformWindow::position` and `set_frame`,
  `PlatformEvent::WindowMoved`.
- `veka/dock`: a double click on a tab puts its panel in its own window; a double click on its bar docks it back;
  closing it closes the panel (or docks back one that cannot close). The layout keeps each window's frame
  (`float id x y w h`). New functions `dock.hidden`, `dock.show`, `dock.close`, `dock.floating`, `dock.float`,
  `dock.dock`.
- Plugins from Rust: `veka::load_plugin`, `plugin_view`, `plugin_call`, `plugin_state`.
- The editor example of the docking, in `.vk`, Rust and C (`crates/veka-ffi/examples/dock_editor.*`,
  `examples/c/dock_editor.c`): a saved layout, buttons that show the closed panels again, a reset.

## 0.13.0: The `veka/dock` plugin (docking, PR D)
- New plugin `veka/dock` (`plugins/dock`), shipped in the installers (`plugins/` next to the editor;
  `Contents/Resources/plugins` in the macOS app, where Veka now looks for the plugins it ships): `dock.Space(layout: $layout) {
  dock.Panel(id:, title:, closable:) { … } }`. Panels in zones, splits and tabs; a click on a tab shows it;
  dragging a tab onto a side of a zone cuts it, onto its middle joins its tabs, with a preview; Escape cancels;
  the handles between zones keep their shares; a × closes a panel.
- The layout is a text state of the app, stable and readable (`veka-dock 1`, `split`, `tabs`, `hidden`): the app
  saves it and gives the starting layout. Unknown ids are ignored, missing panels go to the first zone.
- From C: `veka_plugin_view("dock.Space", …)` with `dock.Panel` children and a text state.
- Plugin interface 1.2: `child_call` and `view_name` read the arguments of a child that is a view of a plugin
  (Rust `ViewCall::child_views`). The example plugins now say `abi: "1.2"`.
- Split views whose shares the app keeps: `views::split_view_fractions` (C `veka_split_view_fractions`), told the
  new shares when a handle is released.
- `veka_ui::component_with_data` and `Element::component_data`: data on a view, read without building it.

## 0.12.0: Floating windows in host mode (docking, PR C)
- A view declares windows of its own: `Element::floating_window(id, title, frame, content)` with `.on_move` and
  `.on_close` (C `veka_floating_window`). Their content shares the states of the main area.
- In host mode, Veka tells the host which windows to open, move, rename and close
  (`veka_host_set_window_callback`, `VekaWindowChange`; Rust `Host::take_window_changes`). The host draws each
  window like the main area: `veka_host_window_resize`, `_event`, `_cursor`, `_needs_frame`, `_pixel_size`,
  `_render_rgba`, `_render`, and tells Veka when the person moves or closes one (`veka_host_window_moved`,
  `veka_host_window_close`).
- Not yet in Veka's own apps: that comes with the docking step.

## 0.11.0: Plugins in a C host (docking, PR B)
- `veka_plugins_load(dir)` loads every plugin package of a folder (the newest of each id) and
  `veka_plugin_load(dir)` one package, with the checks of Veka's own apps: plugin interface, version of
  Veka, safe mode. Errors come one per line in `veka_last_error`.
- The `.vk` files a C host loads (`veka_vk_load`, `veka_vk_load_file`) see the functions and views of the
  loaded plugins. `veka_app_new` lets plugins build views.
- `veka_plugin_view("prefix.Name", params, n, children, m)`: a view of a plugin from C.
- `veka_state_value(state, kind)`: a state of the host as a parameter, read and changed like `$name` in `.vk`
  (`VekaStateKind`: int, number, bool, color, string).

## 0.10.0: Native views in plugins (docking, PR A)
- Plugins can give views, written `prefix.Name(label: value, …) { children }` in `.vk`
  (`dock.Space(layout: $layout) { … }`). Plugin interface 1.1: `register_view`, `arg_label`, `child_count`,
  `take_child`, `set_view`, and `$state` arguments (kind `BINDING`, `binding_get`, `binding_retain`,
  `binding_update`, `binding_release`). Each view of a plugin is its own component, so its states stay its
  own. A plugin built for 1.0 still loads.
- `VekaApi`: every function of `veka.h` in one table (`veka_api.h`), given to plugins by `api->veka(host)`, so
  that they build views like a C app (`vk->vstack(…)`) without linking to Veka. `cargo xtask header` writes it
  from `veka.h`, keeps its order in `crates/veka-ffi/api_order.txt` (append only), and copies its types for
  Rust plugins into `veka_plugin::veka`.
- `veka-plugin`: `Plugin::view`, `ViewCall`, `Binding`, `Element` (freed unless given to Veka),
  `veka_plugin::veka()` and `veka_plugin::action`.
- C: `veka_action_owned(callback, user, free)`, an action that frees its data when Veka no longer needs it.
- The editor, `veka` and exported apps contain the C interface (`veka-ffi` is also an `rlib`) to give the table
  to plugins. The examples `plugin-rust` (`hello.Card`, `hello.Counter`) and `plugin-c` (`hello_c.Badge`) have
  views.

## 0.9.0: Details of the 9th KrampusEngine audit
- Tables can draw lines between cells: `Table(…).grid_lines(vertical, horizontal)` or
  `.table_grid_lines(…)` on any view, independent of alternating rows. In `.vk` it is
  `Table(…, gridLines: .both)`, in C `veka_table_grid_lines`.
- `Slider(…).exact_entry(true)`: clicking without moving opens a number field in place of the slider. Enter
  or a click elsewhere keeps the typed value, Escape restores the previous one, and dragging still moves the
  knob. In `.vk` it is `exactEntry: true`, in C `veka_slider_exact_entry`. New `.on_cancel` for text fields.
- A `.help` on a menu item that opens a submenu no longer turns the item into plain text: the item keeps
  its tooltip.
- Theme tokens: `SliderKnob.Hovered`, `.Pressed` and `.Disabled` replace the knob's built-in shade. The new
  `ScrollThumb` token, with `.Hovered` and `.Pressed`, colors the scroll thumb (by default, the faded text
  color).
- Context menus:
  - `.context_menu_on_release(true)` opens the menu when the right button is released, only if the pointer
    did not move, even when a gesture takes the button.
  - `.context_menu_accepts(|location| bool)` can refuse the menu.
  - `open_context_menu(at)` and `Surface::open_context_menu_at` open it from code.
  - In `.vk`: `.contextMenu(onRelease: true)`, `.contextMenuAccepts { location in … }` and
    `openContextMenu()`.
  - In C: `veka_context_menu_on_release`, `veka_context_menu_accepts`, `veka_context_menu_open` and
    `veka_context_menu_open_at_pointer`.

## Repository cleanup (no version change)
- Removed the design documents of finished steps (2 to 11, 13, 14) and the step 1 plan, and `Docs/TODO.md`; the open
  items now live in the README roadmap. README rewritten for 0.8.0. Fixed broken links to removed files.

## 0.8.0: Grid, theme by states, draggable number fields and the 8th KrampusEngine audit (step 14, PR 4)
- `LazyVGrid` with fixed, flexible and adaptive columns (`GridItem`), built lazily like a `LazyVStack`;
  `.vk` `LazyVGrid(adaptive: 80) { … }`, C `veka_lazy_vgrid`.
- A theme can color controls per state: `ButtonAccent.Hovered`, `.Pressed`, `.Focused`, `.Disabled`
  (`Theme::state_color`, `ControlState`), for buttons, toggles, sliders and text fields.
- `NumberFormat::draggable(step)`: dragging a number field changes its value, a click types in it; `.vk`
  `dragStep:`, C `drag_step`.
- Table columns with weights: `TableColumn::weight(w)` shares the width left by the fixed columns (dragging
  the edge changes the weight); `.vk` `.weight(2)`, C `VekaTableColumn.weight`.
- Escape cancels a drag in progress, and the app can too: `cancel_drag()`, `.vk` `cancelDrag()`, C
  `veka_drag_cancel`; `Surface::cancel_drag`, `Surface::is_dragging`.
- `.on_drop_move(|items, location| …)`: the drop destination reads the dragged items at each move (to draw a
  preview of the drop); `.vk` `.onDropMove { items, location in … }`, C `veka_on_drop_move`.
- `.on_right_click(|location| …)`: runs before the context menu around opens (a viewport selects the object
  under the pointer first); `.vk` `.onRightClick { location in … }`, C `veka_on_right_click`.

## 0.7.0: Veka's own Abstract Waves look
- New defaults for Abstract Waves, tuned in the Abstract Waves Studio: amplitude 2, speed 1.571,
  refraction 26.703, dispersion 8 and new finer constants (bezel 16 high and 0.5 wide, lens 4, reflection 2,
  pulse decay 10…). The Flow 6.0 prototype stays available: Rust `AbstractWavesMaterial::v6()` and
  `WavesTuning::V6`, the Studio's **V6.0** button.
- The default colors are the gradient of the Veka logo, as on the website (#0A78FF, #12B4FF, #00F0D0):
  palette `.veka` (C `VekaWavesPalette_Veka`). `.accent` (Rust `WavesPalette::Accent`) builds them from the
  app's accent, which was the default before.
- Studio: opens on Veka's defaults (smoothness 9.725, spring 364.973 / 28.393); **Reset** and **V6.0**
  buttons; the preview's slider covers the whole amplitude range (0 to 200 %).

## Menus, keyboard, clipboard and fonts (step 14, PR 3)
- Full menus: submenus, checked toggles, pickers as submenus, titled sections, shortcuts shown on the right
  and working while the menu is closed. A right click starts from the deepest view and chooses the list row
  first; `.context_menu_on(.background)` opens only on a list's background.
- Keys: `Key::catalog()`, stable ids and labels, `shortcut_label`, `ShortcutRecorder`; `.vk`
  `.onKeyPress { press in }` for any key; C `veka_on_any_key`, `veka_key_label`, `veka_shortcut_recorder`.
- Clipboard with typed data (`write_clipboard`, `clipboard_data`, `clipboard_has`), in `.vk` and C.
- Fonts from files or bytes (`register_font`, `Font::custom`), a font merged into all others
  (`merge_font`), and the size of text (`.dynamic_type_size`), in `.vk` and C.
- `.drop_hint`: a label next to the pointer over a drop destination, or the reason it refuses.
- `Chart` marks the hovered sample with its values (`.x_selection`, `.sample_label`).
- `ColorPicker.inline_components(true)` and a swatch showing the alpha in two halves.
- Example `inspecteur` in Rust, `.vk` and C.

## Website: the design guidelines
- `site/content/fr/design/`: the Veka design guidelines in French (principles, colors, typography, materials,
  motion, layout, components, accessibility), written from the real values of the library (Colora tokens,
  text styles, Abstract Waves settings, Anima springs). The accessibility page says what is not supported yet.
- The pages of a section other than the documentation can use the documentation layout (flat sidebar,
  previous and next, table of contents).

## CI: macOS jobs on a self-hosted runner
- The macOS jobs of CI and packaging run on the project's own Mac (`self-hosted, macOS, ARM64, veka-mac`);
  pull requests from forks stay on GitHub's runners.

## Structure views (step 14, PR 2)
- `Table(rows, id, columns)` like SwiftUI's: a fixed header, lazy rows with the selection and keyboard of a
  `List`, columns resized by dragging their edge (`.width_range`), a sort by a click on a header
  (`.sort_by`, `.sort_by_key`, `.sort_order(Bind)`), alternating rows. `.vk`
  `Table(data, selection:, id:) { TableColumn("Name", value: .name) … }`, C `veka_table`.
- `.alternating_row_backgrounds(bool)` for lists (`.vk` `.alternatingRowBackgrounds()`, C
  `veka_alternating_row_backgrounds`).
- `OutlineGroup`: `.selection(…)`, `.expanded_items(Bind)` (the open nodes kept by the app) and
  `.reveal(Bind)` (opens a node's parents and scrolls to it). `.vk` `selection:`, `expanded: $open`,
  `reveal: $target`; C `veka_outline_group_ex`.
- `.on_scroll_geometry_change(f)`: the offset and the sizes of a scroll view or a list (`ScrollGeometry`);
  `.vk` `.onScrollGeometryChange { g in … }`, C `veka_on_scroll_geometry`.
- `.default_scroll_anchor(UnitPoint::BOTTOM)`: a scroll view starts at the end and stays there as its content
  grows (`.vk` `.defaultScrollAnchor(.bottom)`, C `veka_default_scroll_anchor`).

## The Veka website (source and generator)
- `site/`: the website published at https://theminiboss.github.io/Veka/. Pages are Markdown in
  `site/content/<language>/`, templates in `site/templates/`, UI strings in `site/i18n/<language>.txt`, assets
  in `site/assets/`. French first; a language exists as soon as its content folder does (English later).
- `cargo xtask site [--out DIR] [--serve [PORT]]` builds it into `target/site` (Markdown with tabs of code,
  callouts, highlighted code, links between pages checked at build time, search index, sitemap).
- Home page and hero use the Abstract Waves shader of the Flow 6.0 prototype in WebGL, with a static fallback.
- Downloads page reads the latest stable and test Releases from GitHub.
- `.github/workflows/site.yml` builds the site on every PR and publishes it on GitHub Pages on a merge into
  `main` (Settings > Pages > Source: GitHub Actions). No version bump: this is not part of the library.

## 0.6.2: Abstract Waves Studio closer to the prototype
- The open panel holds only the matter slider, as in the prototype; the orb opens and closes it.
- The header's round button and the bottom bar are empty, like the reference.
- In the color preview, the orange disc sits under the panel so refraction of colored content shows.
- The window opens at 1240×840 so it fits above the Dock.

## 0.6.1: Abstract Waves Studio layout like the prototype
- The Studio preview follows the prototype: a header with the bell, the sidebar, the "Spectral Continuum"
  project card with its ribbon, rows with an icon and a subtitle, and a larger open panel with the
  Amplitude slider, the Motion toggle and Apply.
- The inspector shows the spectrum, activation and render settings first, labels sit above their pickers,
  the buttons fit on one line, and the window opens at 1240×900.

## Editing controls (step 14, PR 1)
- `.disabled(true)` on any view: no clicks, keys, focus, drops or shortcuts in the subtree, drawn lighter;
  its tooltips still show (`.vk` `.disabled()`, C `veka_disabled`).
- Number fields as in SwiftUI: `TextFieldValue("X", x, NumberFormat::number())`, `.vk`
  `TextField("X", value: $x, format: .number | .percent | .integer, precision:, in:)`, C `veka_number_field`
  and `veka_int_field`. The value is written at the end of editing; invalid text and Escape give it back.
- `.on_editing_changed { editing in … }` (C `veka_on_editing_changed`): one undo step per edit.
- `.text_selection(binding)`: the selection of a text field, read and set by the code (`.vk`
  `.textSelection($sel)`, C `veka_text_selection`).
- `ColorPicker`: number fields next to its sliders, RGB or HSB, a hexadecimal field (with alpha), a
  checkerboard under transparent colors, and `.channel_range(Unit)` for 0 to 1 (C `veka_color_picker_range`).
- `.interactive_dismiss_disabled()` on the content of a sheet or popover: Escape and a click beside it no
  longer close it (C `veka_interactive_dismiss_disabled`).
- `GraphicsContext::clip_shape`. Design of step 14 in `Docs/VEKA_ETAPE14.md`.

## 0.6.0: Abstract Waves tuning and the Abstract Waves Studio
- Every constant of the Abstract Waves shader can be tuned (`WavesTuning`): frequency, bend, folds, fibers,
  bezel, pressure, pulse (strength, speed, width, decay), reflection, shininess, specular, rim, shadow,
  tint, veil, clarity and lens. The defaults are the Flow 6.0 prototype's: rendering is unchanged.
  `.vk` takes them as settings of `.abstractWaves(...)` (`bezelHeight:`, `pulseDecay:`…), Rust with
  `.tuning(WavesTuning { … })`, C with `VekaWavesTuning` in `VekaAbstractWaves`.
- `.backdropQuality(.off | .low | .high)` (Rust `backdrop_quality`): quality of the backdrop effects of a
  subtree.
- Example `abstract_waves_studio`: a live preview laid out like the prototype, a slider for every value,
  the spectrum, activation, motion, multilayer refraction, quality and preview theme; copy and paste the
  settings as JSON in the Flow studio's format; back to the V6.0 values in one click.

## Abstract Waves in C, documentation and load test
- C: `veka_abstract_waves`, `veka_abstract_waves_group` and `veka_abstract_waves_default`, with
  `VekaAbstractWaves` (every setting), `VekaWavesPalette` and `VekaWavesChroma`; the spectrum can be a
  `VekaPaint`.
- The schema documents every setting of `.abstractWaves(...)` (MCP `describe_component`, editor).
- `Docs/VEKA_MATERIALS.md`: the Veka Material System and Abstract Waves (settings, groups, layers,
  accessibility, performance).
- Load test: 100 surfaces, captures and passes bounded; surfaces apart from each other share one capture.

## 0.5.0: Abstract Waves fusion, morphing and layers
- A `.material()` drawn inside a member of a `.materialGroup` (a slider's track and thumb over a panel)
  is a surface of its own, drawn over the group and refracting it, instead of fusing with it.
- Abstract Waves stretch while a surface is resized (a panel opening), with the speed of the resize, and
  relax once it is still, like the prototype.
- GPU tests: fused surfaces have no inner edge, the field stays continuous while a surface moves, a
  surface refracts the surface behind it.
- Example `abstract_waves`: a slider made of matter whose thumb swells while dragged, the orb detaches the
  open panel, the "···" of a row grows into its menu.

## 0.4.1: Step 13 gaps: right-click taps, tinted textures, drop checks, view tooltips, Chart
- Fix: in host mode, Ctrl+C / Ctrl+V in a Veka field use the system clipboard (not an internal one). On
  Windows a hidden window owns the clipboard when there is no Veka window.
- `SpatialTapGesture` on the right or middle button, without opening the context menu (`.vk`
  `button: .right`, C `veka_spatial_tap_gesture_buttons`); tap and drag values carry the modifiers.
- Tinted images in a Canvas: `draw_image_tinted`, `.vk` `drawImage(…, tint:)`, C `veka_canvas_texture_tinted`.
- `.dropAccepts { items, location in … }` (Rust `drop_accepts`, C `veka_drop_accepts`): a destination refuses
  a drag from its data while it hovers.
- Tooltips with a view: `.help_view(view)`, `.vk` `.help(HStack { … })`, C `veka_help_view`.
- `Chart`: a small line chart (series, reference line, area, grid with values), in Rust, `.vk` and C
  (`veka_chart`). `Docs/VEKA_ETAPE13.md` section 4.

## 0.4.0: Abstract Waves material (Veka Material System)
- Veka Material System: `.material(...)` and `.materialGroup(..., smoothness:)` place a graphic material
  behind a view (Rust `material`, `material_group`). The list of materials is closed; the first one is
  Abstract Waves, a translucent, refractive, undulating matter ported from the Flow 6.0 prototype. Its wave
  field is shared by the whole window, surfaces of a group fuse, and a surface drawn over another one
  refracts it.
- Settings: amplitude, wave size, speed, intensity, refraction, dispersion, highlight, magnification, blur,
  opacity, shape and corner radius.
- Spectrum: drawn from the app's accent by default (the original accent gives the prototype's palette
  back), or `spectrum:` (a color or a gradient), or a preset `palette:` (`.original`, `.amethyst`, `.ocean`,
  `.aurora`, `.sunset`, `.silver`).
- `chroma:` `.always`, `.focus` (colored when the surface holds the keyboard focus or the last press, with
  the prototype's easing) or `.monochrome`.
- A press dents the field and sends a pulse through it; `interactive: false` ignores presses. Reduced
  motion freezes the field and removes the dent and the ring.
- Example `abstract_waves` (`.vk`), laid out like the prototype; GPU tests against the prototype's frames.
  Glass is unchanged.

## 0.3.1: Slider knob visible in light mode
- The slider's knob has a stronger ring and a soft shadow: white on a white window it was almost invisible.

## Curve editor palette dot
- The palette's point in `editeur_courbes` is a drawn circle: the `●` glyph was missing from the font on
  macOS.

## 0.3.0: Drag and drop, tooltips and the curve editor (step 13)
- `.draggable(payload)` and `.dropDestination(for:isTargeted:)` (Rust `draggable`, `drop_destination`,
  `drop_destination_targeted`): items with a kind and bytes; the dragged view follows the pointer.
- Drag and drop with other apps, both ways, for text and files: OLE on Windows, AppKit on macOS; host mode
  with `veka_host_external_drag` and `veka_host_take_drag`.
- `.onMove { ids, target, after in … }`: rows of a `List` are dragged to another place.
- `.help("…")` tooltips after a short rest of the pointer.
- `.vk`: `.flatMap { … }` on arrays. C: `veka_draggable`, `veka_drop_destination`, `veka_help`, `veka_on_move`.
- Example `editeur_courbes` in Rust, `.vk` and C. Step 13 complete. `Docs/VEKA_ETAPE13.md`.

## Gestures (step 13, PR 2)
- `DragGesture` (location, translation, velocity, predicted end), `SpatialTapGesture` (location, double click),
  `MagnifyGesture` (trackpad pinch on macOS, ⌃ + wheel on Windows), with `.gesture`, `.highPriorityGesture` and
  `.simultaneousGesture`: the gestures under the pointer share the press and the first to recognize wins.
- `.onHover`, `.onContinuousHover`, `.onScrollWheel`, `.onGeometryChange`, `.contentShape`,
  `.allowsHitTesting`, `.onTapGesture(count:)`.
- In Rust, `.vk` and C (`veka_drag_gesture`, `veka_spatial_tap_gesture`, `veka_magnify_gesture`,
  `veka_on_hover`…); host mode: `VEKA_HOST_EVENT_KIND_MAGNIFY`. `Docs/VEKA_ETAPE13.md`.

## Canvas and paths (step 13, PR 1)
- `Canvas { ctx, size in … }` (`.vk`), `Canvas(|ctx, size| …)` (Rust), `veka_canvas(draw, user)` (C): a view
  that draws paths, text and images in its rectangle, with transforms, clips, opacity and layers.
- Paths: lines, polylines, polygons, rectangles, rounded rectangles, ellipses, circles, arcs, quadratic and cubic
  curves, joined paths; filled (non zero or even odd) or stroked (width, ends, corners, dashes), with colors,
  tokens or gradients. Tessellated with lyon, anti-aliased edges.
- C: `VekaPath` (`veka_path_*`), `veka_canvas_fill` / `_stroke` / `_text` / `_texture` / `_clip` / transforms /
  `_begin_layer` / `_end_layer`, `VekaStrokeStyle`.
- Example `cargo run --example vk -- canvas`. `Docs/VEKA_ETAPE13.md`.

## Package unpacking in its own folder
- Inspecting or installing a `.vkaddon` / `.vkplugin` unpacks into a folder of its own: two at once no longer
  remove each other's files (`install_activate_uninstall` failed now and then on macOS CI).

## 0.2.0: Versioning (stable and test releases)
- Rules in `Docs/VERSIONING.md`: minor for a big feature or step, fix for fixes, nothing otherwise (no Release then).
  `cargo xtask bump minor|patch|major` and `cargo xtask version`.
- A merge into `main` publishes a test Release only if it raises the version (at least a fix); other merges
  publish and build nothing.
- Stable Releases (tag `v0.2.0`): titled "Veka v0.2", the build number is hidden (title, file names, installer,
  editor). Test builds keep "Veka v0.2 (261208.1)".
- The editor's updater: a stable editor only offers stable Releases; a test build offers all of them.
- `Version` check in CI: a PR cannot lower the version, and a raised one needs its CHANGELOG title.
- `CLAUDE.md` at the root.

## Image filtering per image
- `.interpolation(…)` on an image (SwiftUI's names): `.none` sharp pixels, `.low` / `.medium` / `.high`
  smoothed (the default), and `.auto`, smoothed when the image is drawn smaller than its pixels and sharp at
  100 % or more. Rust `.interpolation(ImageFilter::…)`; C `veka_image_texture_filter(element,
  VEKA_FILTER_LINEAR | VEKA_FILTER_NEAREST | VEKA_FILTER_AUTO)`, for host textures, their regions and any
  image. `veka::sfml::render_texture_image(t, filter)`. `Docs/HOST_MODE.md`.

## Export an app with its add-ons and plugins (PR 5)
- Export App… (Project tab): the app for the current system, made from Veka's player `VekaPlayer` (new, in the
  installers) under the app's name, nothing compiled: `MyApp/` (`MyApp.exe`, `app/`, `plugins/`) or `MyApp.app`
  (Info.plist, icon from the project's PNG). `Docs/PLUGINS.md`.
- The active add-ons always go; each runtime plugin can be left out, and goes with only its library for the
  target; a plugin with no library for it blocks the export with the reason; editor plugins never go.
- The exported app loads only its own plugins.

## Library tab in the editor (plugins and add-ons, PR 3)
- Library tab: the add-ons and plugins of the open project (preview, version, origin, dependencies,
  permissions), Activate / Deactivate (written in the `.veka`; the packages that need a deactivated one follow),
  permissions asked before an add-on is activated. `Docs/PLUGINS.md`.
- Install… a `.vkaddon` / `.vkplugin` (zip) or a folder, into the user's library or the project; a plugin shows
  its warning, author and sha256 first; archives cannot write outside their folder. Uninstall.
- Plugins: a banner asks to restart the editor, and Restart reopens it on the project. The editor loads the
  plugins of the project it opens; the preview calls them (and nothing else of the editor's system).
- The editor's preview reads a project's imports, including `import "@author/name"` of its add-ons (it read
  none in the installed editor).

## Plugin interface v1 (plugins and add-ons, PR 2)
- Plugins: a dynamic library per platform with a `plugin.vk` manifest (`abi`, `kind`, `prefix`, `binaries`),
  found in `Plugins/` folders (project, user library, next to Veka) and activated by the project (`plugins`), in
  `veka.lock` with the add-ons. `Docs/PLUGINS.md`.
- `veka_plugin.h` (generated, in the SDK): a versioned table of C functions; a plugin exports only
  `veka_plugin_entry` and links to nothing of Veka. It registers `.vk` functions called as `prefix.name(…)`.
- Loading when the first `.vk` of a project opens: an incompatible `abi` is refused before the library is loaded,
  with a sentence in the window's banner; safe mode after a crash during a load (`VEKA_SAFE_MODE=1` skips all).
- Crate `veka-plugin` for Rust plugins (`veka_plugin!`, safe `Value`s). Examples `examples/plugin-c` (CMake) and
  `examples/plugin-rust`, both built by CI and loaded by a test.

## Add-ons (plugins and add-ons, PR 1)
- Add-on packages: `addon.vk` manifest (id `author/name`, version, `veka`, entry, platforms, permissions, plugins,
  add-ons), found in the project's `Addons/`, the user's library or next to Veka. `Docs/ADDONS.md`.
- `import "@author/name" as X` and `import "@author/name/path.vk"`; relative imports inside an add-on start from
  its folder.
- The project manifest activates add-ons and plugins (`addons`, `plugins`), with semver requests (`^1.2`,
  `=1.2.0`), one version per project; `veka.lock` keeps exact versions and sha256.
- Permissions: an add-on file that calls a system function it did not declare (`files`, `dialogs`, `projects`)
  is refused.

## SFML example: clean shutdown
- `hote_sfml` and the SFML adapter free Veka in the window's OpenGL context, before the window closes (closing
  with the window's cross printed `OpenGL error (1282)` on Windows).

## Host mode (step 12, PR 3): OpenGL and SFML
- `veka_gpu_from_opengl(get_proc_address, user)` (Rust: `Gpu::from_opengl`): Veka in the host's current OpenGL
  context (OpenGL 3.3 or OpenGL ES 3.0, Windows and Linux), drawing into the host's OpenGL textures (texture
  names as `VekaHostTarget.handle` and `veka_texture_from_native`). Veka saves and restores the OpenGL state it
  changes (vertex array object, framebuffers, program, texture units and samplers, blending, viewport…).
- SFML 3 adapter, header only: `plugins/sfml/veka_sfml.hpp` (events, cursor, textures, and an `Overlay` that does
  it all, with the pixel fallback on macOS). Example `examples/c/hote_sfml` (CMake fetches SFML; not in the CI).
- Targets without sRGB (most game back buffers, SFML textures) get sRGB bytes, and host textures without sRGB
  are read as sRGB bytes: the colors are the same as in Veka's own windows.
- `veka_host_refresh` (Rust: `Host::refresh`): builds the view again when host data it reads changed (a texture
  made after the host).
- Fix: the `hote` example composites Veka's premultiplied pixels correctly.

## Host mode (step 12, PR 2): the host's GPU
- Veka draws with the host's GPU into the host's texture, without copy: `veka_gpu_from_vulkan` (the host's
  device and queue), `veka_gpu_from_metal` (the host's device and queue), `veka_gpu_from_d3d12` (Veka's own device
  on the host's GPU, textures by NT shared handles: wgpu cannot take over a D3D12 device). `VekaHostTarget` and
  `veka_host_render`, over what the target holds (`keep`) or cleared.
- The host's textures in Veka: `veka_texture_from_native`, `veka_image_texture`, `veka_image_texture_region`
  (atlas, flip with `u0 > u1`), `veka_texture_changed`, `veka_texture_free`. Rust: `Host::add_texture`,
  `.image_region(…)`.
- Tests on the GPU: the target drawn like the pixel fallback, drawing over the game, a host texture whole and
  flipped, Veka on a Vulkan device it did not create (and Metal on the macOS CI, D3D12 on the Windows CI).

## Host mode (step 12, PR 1)
- Veka inside the window of another program: `veka::app::host::Host` (Rust) and `veka_host_*` (C). The host keeps
  its window and its loop, gives the size, the events and the time; Veka says what it took (`VEKA_TAKEN_POINTER`,
  `_KEYBOARD`, `_TEXT`, and `veka_host_wants`) and draws RGBA pixels (`veka_host_render_rgba`), nothing at rest.
  Details in `Docs/HOST_MODE.md`.
- `host_passthrough` / `veka_host_passthrough`: a zone of the host (a game viewport) inside the layout; the pointer
  goes to the host there, and the callback gets the rectangle.
- Mouse cursor: `Surface::cursor()` (`Cursor`): text over fields, resize arrows over split handles.
- Synchronous shutdown: `veka_host_free` (no callback afterwards, resources released).
- wgpu OpenGL backend enabled; a test checks that our shaders draw the same on OpenGL as on the native backend.
- Example `hote` (a host loop without a window, writes a picture).

## Veka Editor automatic updates
- Version `major.minor.fix` (`Cargo.toml`) and build `YYMMDD.N` (Paris date, Nth Release of the day):
  `veka::version::display()` returns `v0.1 (261207.1)` (`v0.1 (dev)` locally); `veka --version` prints it.
- Every merge into `main` publishes a GitHub pre-release "Veka v0.1 (261207.1)" (tag `v0.1.0-261207.1`) with
  `VekaSetup-….exe`, `Veka-….dmg` and `SHA256SUMS.txt`; the 10 most recent are kept.
- Veka Editor checks for a newer version at launch (and with "Check for Updates"); a banner offers "Update"
  (the open file is saved first). Windows: the installer runs silently and reopens the editor
  (`/relaunch=yes`). macOS: `VekaEditor.app` is replaced in place and reopened. The download is checked
  against its SHA-256 sum. `.vk` functions: `appVersion()`, `updateStatus()`, `checkForUpdates()`,
  `installUpdate()` (provided by the editor). See `Docs/VEKA_UPDATES.md`.
- `App::host_system(…)`: the host app's own system functions, tried before the file functions.
  `App::refresher()`: a `Refresher` that re-evaluates the `.vk` views from any thread.

## Editor in English
- The editor moves to `apps/editor/editor.vk`; its names, interface text and comments are in English.
- `openProject` / `createProject` return `{ name, root, manifest, entry, startView, sources, problems }`.
- New projects say `Hello <name>`; project structure problems are reported in English.
- From now on, code, interface text, commits and pull requests are written in English.

## Closing a window and `replacing`
- `.onCloseRequest { … }` (Rust: `.on_close_request(f)`): called when the user wants to close the window (cross, ⌘W, ⌘Q, Alt+F4). The window stays open; `dismissWindow()` closes it for good, without asking again. Example: a "Save / Don't Save / Cancel" sheet.
- Change: `dismissWindow()` closes the window at once (without going through `.onCloseRequest`). The close button of `TitleBar` goes through `.onCloseRequest`.
- `"text".replacing("a", with: "b")` as in Swift.

## Editor: fixes after the trial on the Mac
- `TextEditor`: Tab and Shift+Tab indent (one line, or all the selected lines) instead of changing field, except
  in read-only. Enter keeps the indentation; in code, after `{`, `(` or `[` the line goes one level in and the
  closing character that follows moves to its own line; a closing character typed at the start of a line goes one
  level out. A single ⌘Z undoes it. New operation `EditOp::Select { start, end }`.
- Colors of `.vk`: declared names (`view App`, `let x`), calls (`.font(…)`, `joinPath(…)`), values (`.title`),
  operators (`+`, `==`, `..<`) and the code of interpolations `\(…)`. New `CodeKind`s: `Declaration`, `Function`,
  `Operator`.
- Dialogs: an optional title (`chooseFolderDialog("Where to create the project?")`, `openFileDialog(exts, title)`,
  `saveFileDialog(name, exts, title)`); the `Dialogs` trait receives it. macOS: dialogs in the language of the
  system (`CFBundleLocalizations`), and the app comes to the front when the Finder sends it a file.
- `editeur.vk`: a "New project" sheet, a confirmation before deleting, a duplicated file opened, a tree aligned on
  the left with icons, a dark preview on a dark background.

## The `veka` command
- A single command: `veka app.vk` (or `veka run app.vk`), `veka editor [MyApp.veka]`, `veka mcp [--root]`,
  `veka --version`, `veka help`. The installers put `veka` (Windows: `Veka\bin\veka.exe`, in the `PATH`; macOS:
  `VekaEditor.app/Contents/Resources/bin/veka`) in place of `veka-run` and `veka-mcp`.
- MCP configuration: `"command": "veka", "args": ["mcp"]`.
- macOS SDK: `libveka.dylib` links with Xcode 27 (`veka-ffi` is no longer stripped in release) and carries the
  identifier `@rpath/libveka.dylib` instead of the path of the build machine.

## Installers
- `cargo xtask package`: `VekaSetup-<version>-x64.exe` (Inno Setup, without administrator rights, `.veka`
  association, `PATH`, `VEKA_SDK`, clean uninstall) and `Veka-<version>-macOS.dmg` (a universal `VekaEditor.app`
  that holds `veka-run`, `veka-mcp` and the SDK).
- SDK: `find_package(Veka)` → `Veka::veka` / `Veka::veka_static` (`VekaConfig.cmake`), example `compteur`.
- "Installers" workflow: checked on each PR; GitHub Release on a `v*` tag.

## Veka Editor as an executable
- `VekaEditor.exe` (Windows) and `VekaEditor.app` (macOS, `cargo xtask bundle`): the editor opens with a
  double-click, without a command. The editor's `.vk` is embedded in the executable.
- `App::window_vk_source(window, source, view)`: a window for an embedded `.vk` (`include_str!`).
- `launchFiles()` in `.vk` and `App::launch_files(…)`: the files the system asks to open (arguments on Windows,
  Finder on macOS, even while the app runs). New event `PlatformEvent::OpenFiles`.

## Views for the editor

### Images (PR D, part 2)

- `Image(…)`: a PNG or a JPEG (decoded in pure Rust, without a system dependency; compiles to WebAssembly). Without `.resizable()` the image keeps its size (one pixel, one point); `.resizable()` stretches it; `.scaledToFit()`, `.scaledToFill()` and `.aspectRatio(contentMode: .fit | .fill)` keep its proportions.
- `.vk`: `Image("logo.png")`, or `@State var logo = loadImage("logo.png")` then `Image(logo)` (the host's system reads the file; the same file is decoded only once as long as it does not change). Rust: `Image(ImageData::decode(bytes)?)`, `ImageData::from_rgba`. C: `veka_image_decode`, `veka_image_rgba`, then `veka_modifier(…, "scaledToFit")`.
- The engine: a new draw command `DrawCommand::Image` (rectangle, part shown, opacity) and a texture pipeline in the wgpu renderer (alpha, opacity and clips respected; textures are released when the image goes away). Example: `cargo run --example vk -- images`, from the root of the repository.

### Color picker (PR D)

- `ColorPicker("Background", selection: $color)`: a label and a swatch; a click opens a popover with twelve ready-made colors, the R, G, B sliders, the opacity (`supportsOpacity: false` removes it) and the `#RRGGBB` code. Rust: `ColorPicker(title, state)`. C: `veka_color_picker`, with `veka_state_new_color`, `veka_state_get_color` and `veka_state_set_color`.

### Sheets, popovers and the text cursor (PR C)

- `.sheet(isPresented:) { … }`: a modal sheet in the center of the window, behind a veil; Escape closes it by setting the state back to false.
- `.popover(isPresented:) { … }`: a bubble under the view (above it when there is no room); a click beside it or Escape closes it.
- `.onCursorChange { c in … }` (Rust: `.on_cursor_change(|c| …)`): the cursor of a `TextEditor` moves → `line` and `column` (from 1), `offset` (bytes), and the rectangle of the cursor in the window (`x`, `y`, `width`, `height`), to place a completion.
- `.onAppear { … }` and `.onChange(of: value) { new in … }` (Rust: `.on_appear(f)`, `.on_change(value, f)`): act when a view appears or when a value changes, without a click; `onChange` calls nothing on the first display.
- C: `veka_sheet`, `veka_popover`, `veka_on_cursor_change` (`.onAppear` goes through `veka_modifier`). Example: `cargo run --example vk -- feuilles`.

### Menus, toolbar and tabs (PR B)

- `Menu("File") { Button… Divider() … }`: a button that opens a menu under it (keyboard: ↑ ↓ skip the rules, Enter chooses, Escape closes). Drawn by Veka in the window.
- `.contextMenu { … }`: the same menu, opened with a right click, at the point of the click and without leaving the window. The right click now reaches the views (`ContextRequest`).
- `.toolbar { … }`: a toolbar above the view; a `Spacer()` pushes what follows to the right.
- `TabView(selection:)` with `.tabItem("Title")` and `.tag(value)`: only the chosen tab is built.
- In `.vk` (`Menu`, `TabView`, `.tabItem`, `.contextMenu`, `.toolbar`, with a `{ … }` block) and in C (`veka_menu`, `veka_context_menu`, `veka_toolbar`, `veka_tab_view`). Example: `cargo run --example vk -- menus`.
- Fix for the panels (found in a trial on a PC): a window shrunk below the sum of the minimums no longer leaves the panels crushed when it grows again; a handle released far from itself is no longer blue.

### Panels and trees (PR A)
- `HSplitView` and `VSplitView` (`HSplitView![a, b]` in Rust, `HSplitView { … }` in `.vk`, `veka_hsplit_view` and
  `veka_vsplit_view` in C): panels separated by a handle to drag. Each panel starts at its ideal size; the panels
  without a limit take the surplus. When the window changes size, they are the ones that absorb the difference
  (the sidebar keeps its width). A panel stays between its minimum and its maximum.
- `.frame(minWidth:idealWidth:maxWidth:minHeight:idealHeight:maxHeight:)` as in SwiftUI (`.frame_flex(Flex, Flex)`
  in Rust): with a maximum, the view takes all the proposed space up to it; `.infinity` is written `.infinity`
  in `.vk`. This is what sets the panels.
- `DisclosureGroup("Files", isExpanded: $open) { … }`: a title with a chevron that shows or hides its content;
  without `isExpanded`, it keeps its own state (folded at first). Rust: `DisclosureGroup(title, content)`,
  `.is_expanded(state)`; C: `veka_disclosure_group`.
- `OutlineGroup(data, children: .children) { node in … }`: a tree whose nodes unfold. Only the unfolded nodes are
  built; their state follows their `id` (the `id` field of the data, otherwise their place). Rust:
  `OutlineGroup(roots, children, row)`; C: `veka_outline_group(parents, n, row, user)`.
- New example: `cargo run --example vk -- panneaux` (file tree, editor and console, details).

## What the hub was missing

### Opening windows as in SwiftUI
- A window is declared once under a name, then opened by that name, as with SwiftUI's `Window(id:)` and
  `openWindow(id:)`. If it is already open, it comes to the front (and out of the Dock or the taskbar).
  - Rust: `App::window_group("Settings", Window::new("Settings").chrome(Chrome::Hidden), settings)`, then
    `open_window("Settings")` in an action.
  - `.vk`: `window Settings(title: "Settings", width: 420, height: 240, chrome: .hidden) { Settings() }` at the
    top of the file, then `openWindow(id: "Settings")`. Settings: `title`, `width`, `height`, `minWidth`,
    `minHeight`, `resizable`, `chrome` (`.system`, `.hidden`, `.custom`, `.transparent`) and `backdrop` (`.none`,
    `.mica`, `.micaAlt`, `.acrylic`). A name that is almost right is reported ("did you mean"). A `window` of an
    imported file keeps its name.
  - C: `veka_app_window_group(app, "Settings", &desc, setup, body, user)`, then `veka_open_window("Settings")`.
- `dismiss_window()` (`dismissWindow()`, `veka_dismiss_window`) closes the window of the view;
  `dismiss_window_id("Settings")` (`dismissWindow(id:)`, `veka_dismiss_window_id`) closes a window by its name.
- `WindowAction::Activate` brings a window to the front.
- New example: `cargo run --example vk -- fenetres` (settings with the title bar hidden, transparent bubble).

### Blend modes as in SwiftUI
- `.blend_mode(…)` (`.blendMode(…)` in `.vk`) blends each drawing of the subtree in turn, as SwiftUI does: two
  shapes that overlap in the stack also blend with each other (before, the stack was composed first, then blended
  as one block). `.compositing_group().blend_mode(…)` keeps the former rendering as one block.

### Before the hub (PR 3)
- The `.vk` examples have settings (`@Param`), whose default is the former value (same drawing, tested):
  `Compteur(titre:, pas:)`, `Colora(schema:, gris:)` (the buttons take over), `Anima(vitesse:, rebond:)`,
  `Verre(flou:, teinte:, fusion:, clarte:, fondAnime:)`, `Fusion(mode:, opacite:)` (`mode`: a single mode, large),
  `Formulaire(largeur:)`, `Liste(lignes:, cartes:)`, `Milliers(nombre:)`, `Contacts(nombre:)`.
- `.glass(tint: .clear)`: no tint, as without `tint`.
- Code highlighting: `.code_highlighting(CodeSyntax::Vk)` (Rust), `.codeHighlighting(.vk)` (`.vk`),
  `veka_code_highlighting` (C). The `TextEditor`s of the subtree color keywords, `@State` and the other attributes,
  types, `.members`, strings, numbers and `#colors`, and comments, with Xcode's colors in light and dark mode. The
  text is colored again only when it changes. The `atelier` example uses it.

### `.vk` for apps (PR 2)
- Named imports: `import "anima.vk" as Anima`, then `Anima.Liste()` (or `Anima.Liste` without parentheses). The
  views, functions and timelines of the imported file take the prefix, and its internal calls follow: two files
  can have a view of the same name. Themes stay shared.
- `source("verre.vk")`: the text of a file, read by the same loader as `import` (fixed or computed path), read
  again at each reload; `veka-app` watches these files too.
- `VkPreview(source: code, view: "Verre", params: { titre: "…" })`: compiles a `.vk` text and shows its view. Each
  time the text changes, the preview reloads and keeps its states; a wrong text shows its errors in a red banner
  over the last valid preview.
- Read-only: `.read_only(true)` (Rust), `.readOnly()` (`.vk`), `veka_read_only` (C), for `TextEditor` and
  `TextField`. The text can be selected and copied (click, drag, Shift + arrows, ⌘A, ⌘C), without a cursor;
  typing, pasting, cutting and undoing do not change it.
- A double-click in a text field selects the word (in read-only too).
- `veka-run`: `cargo run -p veka-run -- file.vk [--view Name] [--size 800x600] [--title "…"]` opens any `.vk`, with
  hot reload. Without `--view`: the `App` view, otherwise the last view of the file.
- Example `atelier`: the code of `compteur.vk`, editable, its preview that follows each keystroke, "Read only",
  "Restore", and the original counter through a named import.
- Gaps: strings and arrays (`lowercased`, `filter`, `sorted`…) came with `List` (PR Y). A selectable `Text`
  (`.textSelection(.enabled)`) is not there yet: code is read in a read-only `TextEditor`. The `@Param`s of the
  examples will come with the hub's cards, which say which ones to set.

### The controls (PR 1)
- `Toggle("Wi-Fi", wifi)`: a switch that slides, with its label on the left; it takes the proposed width.
- `Slider(volume, 0.0..=100.0).step(5.0)`: a track to click or drag.
- `Stepper("Quantity", n, 0..=10)`: − and +, bounded; holding a button repeats the step.
- `Picker("Size", t, [(0, "Small"), …])`: segmented, with the chosen segment that slides, or
  `.picker_style(PickerStyle::Menu)`: a button that opens a menu drawn by Veka (click, ↑ ↓, Enter, Escape, a click
  beside it closes it).
- `Divider()`: a rule, horizontal in a `VStack` and vertical in an `HStack`.
- Layers above the window (`Primitive::is_overlay`): drawn after the rest, they take the pointer and the keyboard
  first. Messages to the parents (`EventResult::message`, `Primitive::message`) and `EventResult::relayout`.
- `.vk`: `Toggle("Wi-Fi", isOn: $wifi)`, `Slider(value: $v, in: 0.0...1.0, step: 0.1)`,
  `Stepper("N", value: $n, in: 0...10)`, `Picker("Size", selection: $t) { Text("Small").tag(0) … }`,
  `.pickerStyle(.menu)`, `Divider()`. `.tag(…)` like `.id(…)`; `0.0...1.0` is a range of numbers.
- C: `veka_toggle`, `veka_slider`, `veka_stepper`, `veka_picker` (`VEKA_PICKER_STYLE_SEGMENTED` or `_MENU`) and
  `veka_divider`.
- Example `controles` (a shape set live) in Rust, in `.vk` (same drawing, tested) and in C.

## Step 11: long lists

### `List` (PR Y)
- `List![ForEach(…)]`, `List![selection: choice; Section!["Fruits"; ForEach(…)].footer("…"), …]`: a lazy list in
  a view that scrolls, with a rule between the rows, and section headers and footers.
- Selection of one row (`State<Option<Key>>`) or several (`State<HashSet<Key>>`): click, ↑ and ↓, Shift to extend,
  ⌘ (Mac) or Ctrl (Windows) to add or remove, Escape to clear. The chosen row stays visible.
- `.on_delete(|ids| …)`: Delete (or ⌫) passes the identities of the chosen rows. `.list_style(ListStyle::Inset)`:
  each section in a group with rounded corners.
- `ForEach`s inside a `ForEach` follow one another (the inner rows stay lazy), and a `ForEach` of sections gives
  sections.
- The view that takes the focus is also told of a click on one of its children; `EventCx::modifiers()`.
- `.vk`: `List(selection: $choice) { ForEach(letters) { l in Section(l, footer: "…") { … } } }` (an array gives a
  multiple selection, a number or a text a single row, `-1` or `""`: nothing), `.listStyle(.inset)`,
  `.onDelete { ids in … }`, `array.remove(ids:)`. A record with an `id` field gives its identity to its row. Also
  new: `filter`, `map`, `contains`, `allSatisfy` and `count` with a closure, `sorted()`, `reversed()`,
  `lowercased()`, `uppercased()`, `trimmed()`, `contains`, `hasPrefix`, `hasSuffix` on texts.
- C: `veka_list(selection, …)` (an integer state, `-1`: nothing), `veka_section(title, footer, …)`,
  `veka_list_style`, `veka_on_delete(…, callback(ids, count))`, and the aligned stacks `veka_vstack_aligned` and
  `veka_hstack_aligned`.
- Example `contacts` (100,000 contacts by letter, search, selection, Delete) in Rust, in `.vk` (same drawing,
  tested) and in C.

### Lazy scrolling (PR X)
- `LazyVStack![ForEach(0..100_000, |&i| row(i))]` and `LazyHStack`: in a `ScrollView`, only the rows near the
  visible area (one view of margin on each side) are built; the others have neither node nor state.
- Variable heights: a row never seen is estimated (the average of the measured rows), then corrected on arrival,
  without moving what is on screen (the `ScrollView` follows).
- `ForEach(data, |d| …)` in Rust; a row keeps its identity through `.id(…)`, otherwise through its place.
- `proxy.scroll_to(id)` also goes to a row not built yet; End follows the end of the list.
- `Primitive::manages_children` and `find_key` (a primitive that creates its children during the layout).
- `.vk`: `LazyVStack { ForEach(0..<100000) { i in … } }`, whose rows are evaluated on demand.
- C: `veka_lazy_vstack`, `veka_lazy_hstack` and `veka_for_each(count, row, user)`.
- Example `milliers` in Rust, in `.vk` (same drawing, tested) and in C. Measured: 0.43 ms per frame while scrolling.

## Step 10: scrolling and text on several lines

### Scrolling (PR V)
- Wheel and touchpad on Windows (`WM_MOUSEWHEEL`, `WM_MOUSEHWHEEL`, Shift + wheel) and macOS (`scrollWheel:`), with
  the phase of the gesture.
- `ScrollView![content]`, `ScrollView![.horizontal; …]`, `ScrollAxes::BOTH`: the content keeps its ideal size on
  the axis that scrolls, it is clipped, and takes no clicks outside the view.
- The same feel everywhere: the touchpad follows the finger, then the momentum is computed by Veka; each notch of
  the wheel glides, on Windows as on macOS; elastic edges (`.scroll_bounce(ScrollBounce::Never)` turns them off).
- Thin bars that appear while scrolling then fade, widen under the pointer and can be dragged; a click beside the
  thumb moves by a page. `.scroll_indicators(…)`, `.scroll_disabled(…)`.
- `ScrollViewReader(|proxy| …)` and `proxy.scroll_to(id, anchor)`, animated in `with_animation`. The focus (Tab)
  scrolls to the field. Page Up / Page Down, Home and End.
- `.on_scroll_offset_change(|offset| …)` (Rust).
- Stacks and `Primitive`: `scroll`, `tick` (a view that moves by itself), `clips_hits`, `hits_before_children`.
- `.vk`: `ScrollView(.horizontal) { … }`, `ScrollViewReader { proxy in … proxy.scrollTo(50, anchor: .center) }`,
  `.scrollIndicators(.hidden)`, `.scrollDisabled(true)`, `.scrollBounceBehavior(.never)`.
- C: `veka_scroll_view`, `veka_scroll_indicators`, `veka_scroll_disabled`, `veka_scroll_bounce`, `veka_scroll_to`
  and `veka_scroll_to_named`.
- Example `liste` in Rust, in `.vk` (same drawing, tested) and in C.

### Text on several lines (PR W)
- `TextEditor(notes)`, bound to a `State<String>`, like SwiftUI's `TextEditor(text: $notes)`: Enter starts a new
  line, lines wrap at the width, ↑ and ↓ change line, Home and End (⌘← and ⌘→ on Mac) go to the start and the end
  of the line, Ctrl+Home and Ctrl+End (⌘↑ and ⌘↓ on Mac) to the start and the end of the text. Pasting keeps the
  line breaks.
- It scrolls in its own `ScrollView` (wheel, touchpad, bars, elastic), which follows the cursor. It takes the
  proposed space: `.frame(…)` sets its size. A click below the last line puts the cursor there.
- `EditBuffer::set_width` and the movements `LineStart`, `LineEnd`, `Up`, `Down` in `veka-text`.
- `Primitive::reveal_rect` and `EventResult::reveal`: a view shows a part of itself (the cursor) in the
  `ScrollView`s that contain it. `PaintCx::contains_focus`.
- `.vk`: `TextEditor(text: $notes)`. C: `veka_text_editor`.
- A notes area in the `liste` example (Rust, `.vk` and C).

## Step 9: keyboard, focus and text input

### Text fields (PR U)
- `TextField("Name", name)` and `SecureField` (dots in place of the characters, without copying), bound to a
  `State<String>`, with parley's editor: cursor, selection with the mouse and the keyboard (Shift+arrows, Ctrl or ⌥
  word by word, Home, End), copy, cut, paste, select all, undo and redo.
- `.on_submit(…)` when Enter is pressed, `.text_field_style_plain(true)` for a field without a frame.
- IME: IMM32 on Windows, `NSTextInputClient` on macOS (for dead keys too). The composition is underlined in the
  field and the candidate window sits under it.
- The system's clipboard (`CF_UNICODETEXT`, `NSPasteboard`).
- Aligned stacks: `VStack![alignment: Alignment::Leading, spacing: 12; …]`.
- `.vk`: `TextField("Name", text: $name)`, `SecureField`, `.onSubmit { … }`, `.textFieldStyle(.plain)`.
- C: `veka_text_field`, `veka_secure_field`, `veka_state_new_string` (and `get` / `set`), `veka_on_submit`,
  `veka_text_field_plain`, `veka_focusable`, `veka_focused`, `veka_on_key_press`, `veka_keyboard_shortcut` and the
  `VEKA_MODIFIER_*` bits.
- Example `formulaire` in Rust, in `.vk` (same drawing, tested) and in C.

### Keyboard and focus (PR T)
- Keys and typed characters on Windows (`WM_KEYDOWN`, `WM_CHAR`) and macOS (`keyDown:`), with the modifiers;
  `Modifiers::COMMAND` is ⌘ on the Mac and Ctrl elsewhere.
- Focus: `.focusable()`, a click gives it, Tab and Shift+Tab move it, with a ring in the accent color.
  `.focused(state)` and `.focused_equals(state, value)` bind it to a state, both ways.
- `.on_key_press(key, …)`: the key goes up from the view that has the focus to the root.
  `.keyboard_shortcut(key, modifiers)` triggers a button from anywhere.
- `.vk`: `$name` passes a `@State` to a view that writes it; `.focusable()`, `.focused($focus, equals: …)`,
  `.onKeyPress(.return) { … }`, `.keyboardShortcut("r", modifiers: .command)`, `.keyboardShortcut(.cancelAction)`.
- Example `clavier` in Rust and in `.vk` (same drawing, tested after the same keys).

## Fix of the blend modes (PR S)
- As in SwiftUI, a `.blend_mode` blends with everything the interface drew behind the view, but no longer with the
  background of the window, which is not part of the content. Before, a circle in `multiply` became almost black
  on a dark window background. The content goes through a transparent layer only if it contains a blend mode.

## Small leftovers (PR R)
- Transparent window: clicks go through the margin where Veka draws nothing, to the window below
  (`DrawList::painted_bounds`, `PlatformWindow::set_hit_area`).
- `.preferred_color_scheme(Some(ColorScheme::Dark))` (`.preferredColorScheme(.dark)`): the app imposes its mode,
  the title bar follows. `colora` uses it for its light / dark button.
- Hierarchy: translucent tokens (`secondary`…) have the contrast of a blend in sRGB, as Apple's do.
- Liquid glass: the dark edge is shifted inward and shows; `liquid_distortion` moves forward continuously again
  (the linear curve is carried by the first key of the timeline).

## Step 8: blend modes

### C interface (PR Q)
- `VekaBlendMode` (21 modes, `VEKA_BLEND_MODE_MULTIPLY`…), `veka_blend_mode` and `veka_compositing_group`. C++ takes
  them as they are in `veka.h`.
- C example `fusion` (same grid as the Rust example), built and run by the CI on Windows.

### Layers and modes (PR P)
- `.blend_mode(BlendMode::Multiply)` (`.blendMode(.multiply)` in `.vk`): the view is drawn in a layer of its own,
  then blended as one block with what is behind. SwiftUI's 21 modes (W3C formulas), blended in sRGB like SwiftUI
  and Figma; normal and the cut-outs (`sourceAtop`, `destinationOver`, `destinationOut`) stay in linear light.
- `.compositing_group()` (`.compositingGroup()`): the same layer, without blending. An opacity applied afterwards
  makes the group transparent as one block, and the modes or the glasses inside read only the group.
- Draw list: `PushGroup { blend, opacity }` / `PopGroup`. Reference formulas on the processor side:
  `veka_graphics::composite`, compared with the GPU by the tests.
- Renderer: layers the size of the window (one per nesting level, 8 at most), composed area limited to what the
  group drew. A group that is normal, opaque and has nothing to isolate costs nothing.
- Example `fusion` in Rust and in `.vk` (same drawing, tested): the 21 modes and the opacity of a group.

## Trials on the Mac mini

- macOS: animations (Anima, timelines, `@Clock`, fireworks) stopped after the first frame, because AppKit forgets a
  `setNeedsDisplay` asked for during `drawRect:`. Frames are now paced by the view's `CADisplayLink` (macOS 14+,
  paused when nothing moves: still 0% of CPU at rest).
- macOS: application menu (Hide ⌘H, Hide Others ⌥⌘H, Quit ⌘Q; Window: Minimize ⌘M, Zoom, Full Screen ⌃⌘F, Close
  ⌘W). Quitting (menu, Dock) asks each window to close, as on Windows.
- macOS: "Reduce motion" and the accent color are read again as soon as they change in the Settings.
- Mac-style title bar: the green button goes full screen (macOS convention) and each button shows its symbol under
  the pointer (×, −, arrows). The menu carries the name of the `.app` bundle when there is one.
- Example `fenetre_transparente`: the card takes the theme's window background (the fixed white made the text
  unreadable in dark mode).

## Step 7: a fast `.vk`

### Interpreter with caches (PR O)
- Each node of the tree keeps what the interpreter learns at its first evaluation: the value of a constant
  expression (`2 * 3`, `.white`, `[.clear, .white]`), the place of a local variable, the function or built-in
  called, the schema entry of a view or a modifier. The tree is made again on a reload: the caches start empty.
- Pure functions remembered per call site (at most 4,096 results, basic arguments only); a function that reads
  `model`, itself or through those it calls, is not.
- Fewer allocations: arguments on the stack, a single list for a `ForEach`, schema names without a copy
  (`Params::with_static`, `Schema::build_entry`), children walked without a copy in the layout, Anima, the
  reconciliation and the environment. States and parameters use a fast hash.
- Fireworks: −31% of instructions per frame (release).

### Simple gains (PR N)
- The core of Veka (`veka-foundation`, `veka-graphics`, `veka-colora`, `veka-anima`, `veka-text`, `veka-ui`,
  `veka-lang`) is compiled with `opt-level = 1` even in debug: the fireworks go from 31 to 6.5 ms per frame
  (720 × 480, without the GPU). An application that depends on Veka can copy these lines of `Cargo.toml`.
- Interface: without an animation asked for or running, animatable values are no longer compared after the layout;
  the survey of the window's regions no longer allocates.
- Interpreter: a function call no longer creates a new context; the names of `let`s, parameters and closures are
  shared (`Rc<str>` in the AST). Fireworks in release: from 6.3 to 5.3 ms per frame.
- Measurements: `cargo test -p veka --release --test mesure -- --ignored --nocapture` (fireworks, anima, glass),
  shown by the CI without a threshold; `VEKA_STATS=1` shows every second the frames per second and the time of a
  frame (interface, then rendering and presentation).

## Step 6: Liquid Glass

### Liquid glass (PR M)
- `.glass()` and `.glass_with(Glass::regular() | Glass::clear())`, with `.clarity(0…1)`, `.tint(…)`,
  `.interactive(true)`, `.shape(…)`, refraction, edge, color separation, highlight and shadow: the look of Liquid
  Glass 27 (edge darkened on the inside, bright highlight turned toward the light, inner light brighter at the top,
  soft shadow). An interactive glass is lit by the pointer; the frame is redrawn only if the pointer moves over
  such a glass.
- `.glass_group(smoothness)`: a single glass for all the `glass`es of the subtree, whose shapes merge like drops
  (smooth minimum of the SDFs, up to 8 shapes) and follow their transforms (`offset`, animations).
- `.liquid_distortion(strength, size, speed, shape)`: the background ripples inside the shape (water, heat).
- System backdrops: `Window::backdrop(SystemBackdrop::Mica | MicaAlt | Acrylic)` (Mica, Mica Alt and Acrylic on
  Windows 11; window background, sidebar and HUD on macOS). Veka draws over it, on a transparent background; a
  glass placed on this backdrop keeps its light without going black.
- `.vk`: `.glass(clarity:, interactive:, shape:, cornerRadius:, …)`, `.glassGroup(smoothness:)`,
  `.liquidDistortion(…)`; C: `VekaGlass`, `veka_glass_regular`, `veka_glass_clear`, `veka_glass`,
  `veka_glass_group`, `veka_liquid_distortion`, and `VekaWindowDesc.backdrop`.
- Full example `verre` in Rust, in `.vk` (`verre.vk`, same drawing, tested) and in C (`examples/c/verre.c`);
  `cargo run --example verre -- mica` shows it on the system's material.
- "Reduce transparency" and the `Off` quality: each glass (and each shape of a group) becomes a plain tint.
- `BackdropEffect::Glass` is boxed (`Box<GlassEffect>`) so the other commands stay light.

### Backdrop blur (PR L)
- `.backdrop_blur(radius)`, `.frosted_glass()` and `.backdrop(BackdropBlur { … })`: what is drawn behind the view is
  blurred, saturated, tinted (a Colora token) and grained, cut to its shape (rectangle, rounded rectangle, capsule,
  circle, ellipse). Everything can be animated. In `.vk`: `.backdropBlur(16, shape: .capsule)`, `.frostedGlass()`;
  in C: `veka_backdrop_blur`, `veka_frosted_glass`, `veka_backdrop`.
- wgpu renderer: a capture copies only the useful area, then a pyramid (2×2 reduction and a Gaussian blur per level)
  gives any radius by mixing two levels. Effects share a capture as long as nothing has been drawn on their area
  since; a glass placed on another sees it. Without an effect, nothing changes (no extra copy or pass).
- Fallback: `App::backdrop_quality(BackdropQuality::Off | Low | High)` (`veka_app_set_backdrop_quality`), and
  macOS's "Reduce transparency" / transparency effects turned off on Windows: a plain opaque tint.
- Example `verre` (`cargo run --example verre`).

## Step 5: the `.vk` language

### Components, host data, logic, C interface (PR K)
- Components: `@Param var name: Type = default`, `@Slot name` and `Slot(name)`, `@Event name(Type)`,
  `emit name(value)` and `.on(name) { value in … }`; a view of the file is used as a component
  (`Article(nom: a.nom) { … }`).
- Host data: `model` in the file, `Program::set_model(Val)` (the views on screen follow), `Program::on_event`
  receives the `emit`s nobody listens to; `Val` (numbers, texts, arrays, records) is public.
- Expressions: records `{ x: 1, y: 2 }`, indices `a[i]`, pure `func`s at file level, maths (`sin`, `cos`, `atan2`,
  `sqrt`, `pow`, `clamp`, `lerp`, `floor`, `round`, `pi`…), deterministic `random(seed)` and
  `random(seed, min, max)`, `format("%.1f", x)`, `len`.
- Time: `@Clock var t`; `timeline Name(loop:, length:) { track … ; event … }`, `@Timeline var p = Name(autoplay:)`,
  `p.track`, `p.play()` / `pause` / `seek` / `reverse` / `toggle`, `.onTimelineEvent(p, event) { … }`.
- `import "file.vk"` (the core receives a reader from the host); veka-app also hot-reloads the imports.
- C interface: `veka_vk_load`, `veka_vk_load_file`, `veka_vk_reload`, `veka_vk_view`, `veka_vk_set_model`,
  `veka_vk_on_event`, `veka_app_add_window_vk`, and `VekaData` (`veka_data_*`) for the data. Example
  `examples/c/boutique.c` + `boutique.vk`.
- `anima.vk` gains its pulse (same drawing as `anima.rs`); `feux.vk`: fireworks written only in `.vk`
  (`cargo run --example vk -- feux`).
- Fix: `rgb(…)` and the built-in functions could panic (a gradient evaluated too early).

### Parser, interpreter, hot reload (PR J)
- New crate `veka-lang` (core, compiles to WebAssembly): lexer, parser with error recovery, AST, canonical printer
  (reading the printed text again gives the same tree), analysis on load (unknown views, modifiers and parameters,
  with "did you mean").
- Interpreter: `view`, `@State var name: Type = value` (found again by name: a reload keeps them), expressions
  (arithmetic, comparisons, ternary, ranges, strings `\(…)`, colors `#RRGGBB[AA]`), `if` / `else`, `let`,
  `ForEach(array or range) { x, i in … }`, actions (`=`, `+=`…, `toggle`, `append`, `insert(at:)`, `remove(at:)`,
  `removeLast`…), `withAnimation(.snappy) { … }`, the five gradients, animations and transitions, Colora tokens,
  `theme Name: Parent { Token: light / dark }` in the file.
- `Program::new(source)`, `.view("Name")`, `.reload(source)` (a wrong file leaves the former one in place),
  `.errors()`; a wrong view shows its error (`line:column: message`).
- veka-app: `App::window_vk(path, "View")`, hot reload (on in debug, `App::hot_reload(false)`), a red banner for the
  errors; platforms: `PlatformEvent::Wake` and `PlatformContext::waker()` (Windows: thread message, macOS:
  libdispatch's main queue).
- veka-ui: `component_tagged` (two `.vk` views do not have the same states), `colorScheme(.system)`.
- Examples `examples/vk/compteur.vk`, `colora.vk`, `anima.vk` (`cargo run --example vk -- colora`): the same draw list
  as the Rust examples, tested frame by frame.

## Step 4: Anima

### Timelines, matched geometry, C interface (PR I)
- Timelines: `Timeline` (`Keyframe` tracks, named events, length, loop, speed) and `TimelineState` in a view
  (`playing`, `play`, `pause`, `stop`, `seek`, `reverse`, `value`, `on_event`). The surface moves them forward at each
  frame; at rest, no more frames.
- `.matched_geometry_effect(id)`: a view that appears starts from the place and the size of the one, with the same
  `id`, that goes away in the same animation.
- `.on_animation_end(|| ..)`: called when the animations of a subtree are over.
- "Reduce motion" of Windows (animation effects) and macOS (Accessibility): the layout and the movements are no longer
  animated, transitions keep their fade; `.ignore_reduce_motion()` to do without it; `Surface::set_reduce_motion`.
- Schema: `opacity`, `offset`, `scaleEffect`, `rotationEffect`, `animation`, `transition`, `matchedGeometryEffect`,
  `ignoreReduceMotion`, `onAnimationEnd`; values `Animation` and `Transition`.
- C interface: `VekaAnimation` (by value) and its constructors, `veka_with_animation`, `veka_animation`,
  `VekaTransition` and `veka_transition`, `veka_opacity` / `offset` / `scale_effect` / `rotation_effect`,
  `veka_matched_geometry_effect`, `veka_on_animation_end`, `veka_ignore_reduce_motion`, `veka_id`, the timelines
  (`VekaTimeline`, `veka_state_new_timeline`, `veka_timeline_*`). Example `examples/c/anima.c`.
- The `anima` example gains a dot with matched geometry and a pulse in a timeline.
- Schema: `background` takes a shape (`shape`: rectangle, capsule, circle, ellipse).
- One frame ahead instead of two in the display chain: a click shows earlier.

### Implicit animations and transitions (PR H)
- New crate `veka-anima` (core): `Animation` (linear, *ease*, circular, cubic Bézier, analytic springs, presets
  `smooth` / `snappy` / `bouncy`, delay, speed, repeat, autoreverse), `Animator` (an interrupted spring keeps its
  speed), `Transition` (fade, scale, slide, push, offset, combined, asymmetric).
- `with_animation(spec, || ..)` and `.animation(spec, value)`: layout, colors (in Oklab), gradients, radii, color
  adjustments, opacity, offset, scale and rotation are animated; views enter and leave with `.transition()`.
- New modifiers `.opacity()`, `.offset()`, `.scale_effect()`, `.rotation_effect()`.
- `Surface::frame_at(time)`: the time comes from the host; veka-app redraws only during an animation.
- `.id()` passes to the modifiers around it (an identified row keeps its identity with `.transition()`).
- Example `anima`, tests frame by frame.

## Step 3: Colora

### C interface, schema and macOS (PR G)
- Schema: `fill`, `stroke`, `foregroundColor`, `tint` and `background` take a `paint` parameter (color, token or
  gradient); new modifiers `theme`, `colorScheme`, `brightness`, `contrast`, `saturation`, `hueRotation`, `grayscale`.
- C: `VekaPaint` (`veka_solid`, `veka_token`, the five gradients, `veka_paint_stops` for stops made of tokens,
  `veka_paint_space`), `veka_fill_paint` and the like, `VekaTheme` (`veka_theme_new`, `veka_theme_set_color`,
  `veka_theme_set_metric`), `veka_theme`, `veka_color_scheme` and the adjustments. Example `examples/c/colora.c`.
- macOS: light / dark mode (`effectiveAppearance`, followed live) and the system's accent color.
- Example `colora`: more readable captions.

### Colors, gradients, themes (PR F)
- New crate `veka-colora`: sRGB, linear, **Oklab** and OkLCH spaces; the 26 tokens of Alpha 13 and the control tokens
  (`ButtonAccent → ThemeAccent → Tint`); hierarchy (60%, 30%, 18%); `Theme` with a parent; adjustments (brightness,
  contrast, saturation, hue, grayscale).
- `Paint` wherever a color is given: a color, a token or a linear, radial, elliptical, angular or mesh gradient.
  Tokens are resolved before rendering.
- Renderer: gradients precomputed in an atlas of ramps (half floats), checked pixel by pixel off screen.
- Windows: light / dark mode and the system's accent color, followed live; the system's title bar is dark in dark
  mode.
- Stacks: each child first receives its ideal size when it fits (no more buttons that wrap).
- Example `colora`.

## Step 2: custom windows

### Transparency, macOS and C interface (PR E)
- `Chrome::transparent()`: on Windows, presentation through DirectComposition (`WS_EX_NOREDIRECTIONBITMAP`,
  premultiplied alpha); on macOS, a window that is not opaque. Example `fenetre_transparente`.
- macOS: `Hidden` (transparent bar, window buttons kept) and `Custom` (buttons hidden), moving through
  `performWindowDragWithEvent`, double-click according to the system's setting, zoomed / full screen / active state.
  Written and compiled, **not tried yet** on a Mac.
- C: `VekaWindowDesc`, `veka_app_add_window_ex`, `veka_window_drag_area`, `veka_window_control`,
  `veka_window_button`, `veka_title_bar`; `examples/c/fenetre_perso.c`.

### Windows and core (PR D)
- `.window_drag_area()`, `.window_control(…)`, `TitleBar`, `WindowButton`, the state of the window in the environment,
  `WindowAction::…perform()`.
- Windows: bar and border removed, resizing edges, Snap Layouts on the maximize button, DWM's shadow and corners.
  Example `fenetre_perso`.

## Step 1: 27 November 2026

### C interface (PR C)
- `veka-ffi`: `veka.dll` / `libveka.dylib`, header `veka.h` generated by cbindgen (`cargo xtask header`, checked by the
  CI).
- `veka_*` functions: application and windows, states (`int`, `number`, `bool`), text, shapes, stacks, button,
  modifiers; `veka_element` / `veka_modifier` give access to the whole schema through data.
- No panic crosses the boundary; `veka_last_error()`.
- `examples/c/compteur.c` with CMake: tried on Windows (MSVC, `/W4` without a warning).

### Native windows and GPU rendering (PR B)
- wgpu renderer: shapes as analytic SDFs, text rasterized by swash in an atlas, intermediate texture.
- Windows platform (Win32): DPI per screen, mouse, redrawing on demand, 0% CPU at rest.
- macOS platform (AppKit): written and compiled, **not tried yet** on a Mac.
- `App::new().window(title, view).run()`.

### Core (PR A)
- Geometry, colors, shapes, draw list, text (Parley + the LT Flode Neue font).
- SwiftUI-like views: stacks, text, shapes, button, modifiers, `State<T>`, layout by size proposal.
- Schema: each component and modifier can be built from data.
