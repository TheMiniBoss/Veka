# Choosing components

Start with what the person expects to happen. Selecting “Week” changes the range of a chart. Opening “Reports” changes the destination. “Export report” runs a command. These choices may sit next to each other, but each needs a different control.

### VG-BUTTON-01 (must) Use at most one prominent button per screen or sheet.

Use `Button` for an immediate action. Choose `.prominent` for the step that advances the task, `.automatic` for supporting commands and `.plain` for a quiet action in an already clear context. A reading screen can have no prominent action. If a sheet opens, the sheet owns the active decision.

Use `Link` for a destination and `NavigationLink` for a step in the current navigation path. When opening a web address is one step of an action, write `openURL("https://…")` in the action instead: `Link` is the visible link, `openURL` the step. It opens only `http`, `https` and `mailto` addresses. A button can open a chooser when its label makes the pending decision clear.

### VG-BUTTON-02 (must) Give every icon-only action a meaningful name.

Keep a text label in the design even when a compact layout shows only its symbol. Provide a short hint for pointer users. If the symbol is unfamiliar or the action is destructive, show the label. A button with its own drawing, `Button { … } label: { … }`, needs a text in it or an `.accessibilityLabel(…)`. See [current accessibility limits](accessibility.md).

Draw the label yourself only when the drawing is the point, such as a tile, a card or an illustration. Use `.buttonStyle(.plain)` so that no capsule sits behind it, and keep a title or a symbol for ordinary commands.

### VG-BUTTON-04 (should) Show an icon-only action as a circle.

A button whose label is a lone symbol, or a `Label` with `.labelStyle(.iconOnly)`, takes a round shape by itself, as wide as it is high. Do not pad the symbol or set a frame to get there. Give each circle its own action. Put commands that belong together, such as Back and Forward, in a `ControlGroup`, which draws them in one capsule.

### VG-CONTROL-03 (should) Give every control of a row the same size.

Buttons, menus, pickers, steppers, text fields and date fields share one height, and Veka sets their padding. Change the size of the whole group with `.controlSize`, never the height or the padding of one button.

| Size | Height | Use it for |
| --- | ---: | --- |
| `.mini` | 20 | The densest tools |
| `.small` | 24 | Inspectors and side panels |
| `.regular` | 32 | Everything else, the default |
| `.large` | 40 | The main action of a page |
| `.extraLarge` | 48 | A welcome screen |

Use one size per group. A label that needs more room, such as two lines, makes its control grow.

### VG-CONTROL-01 (should) Match the control to the type of input.

| Component | Use it for | Choose another control when |
| --- | --- | --- |
| `TextField` | One line, a name or a formatted number | Paragraphs need a `TextEditor` |
| `SecureField` | A secret the person enters | Ordinary text needs to stay readable |
| `TextEditor` | Notes or multiline content | A short value fits in one field |
| `Toggle` | An independent on/off setting | Several choices exclude one another |
| `Slider` | Exploring a continuous range with live feedback | A precise amount needs a field or stepper |
| `Stepper` | Small, exact increments within limits | A wide range would require repeated clicks |
| `Picker` | One value from a known set | Each choice leads to a different panel |
| `DatePicker` | A calendar date or time | The value represents elapsed time |
| `ColorPicker` | Choosing a color with a live sample | The available choices are named themes |
| `ShortcutRecorder` | Assigning a keyboard shortcut | People only need to see the current shortcut |

Use segments for two to four short choices that fit side by side. Switch to a menu picker as labels grow or choices multiply. Keep the current value visible when the menu closes. The menu opens with the current choice exactly over the text of its button, so nothing moves under the eye; near an edge it shifts to stay in the window. In every menu, shortcuts and submenu arrows line up at the trailing edge: give a line its shortcut with `.keyboardShortcut`, never with spaces in its title. A menu taller than its window scrolls by itself and opens on the current value: do not put a `ScrollView` in it. Past about twenty choices, offer a [search](search.md) instead.

### VG-DATA-01 (should) Choose a structure that supports the comparison people need.

| Component | Best use | Watch for |
| --- | --- | --- |
| `List` and `Section` | Scan and select records grouped by meaning | Repeated labels across rows may call for columns |
| `GroupBox` | Keep a few related facts and actions together on a card | A long run of alike records fits a `List` |
| `Panel` | A navigator, an inspector, a console or a library ([VG-PANEL-01](navigation-and-panels.md)) | Content inside a page belongs on a `GroupBox` |
| `Table` | Compare or sort several properties | A single useful column usually fits a list |
| `OutlineGroup` | Explore parent and child records | A flat collection rarely needs disclosure arrows |
| `DisclosureGroup` | Reveal optional details in place | Required fields must remain discoverable |
| `Grid` and `GridRow` | Align related cells across rows | Independent rows can use stacks |
| `LazyVStack`, `LazyHStack` and `LazyVGrid` | Browse many items with `ForEach` | Preserve identity as items move or filter |
| `Chart` | Show a trend or relationship | Provide exact values when the decision requires them |
| `Gauge` | Show a value within a range, such as disk usage | Active work belongs in a `ProgressView` |
| `ProgressView` | Indicate work or completion fraction | A completed result needs stable text |
| `VideoPlayer` | Watch a video, flat or VR, with its controls | A picture that needs no controls is a `VideoView` |

### VG-DATA-02 (should) Choose a row with one click, and open it with a double click or Enter.

Use `.onPrimaryAction` on the list or the table, so that the mouse and the keyboard open the same rows. Name the action in
the context menu too, for people who do not guess the double click. A row that can be dragged takes the other chosen rows
with it (`.rowDraggable`). In a sidebar, one click is enough: it shows its page at once.

### VG-DATA-03 (should) Show a search result in its text without taking the keyboard.

Keep the focus in the search field, and let the text scroll to each result and mark it (`.textSelection`). Enter goes to the
next one.

### VG-CONTROL-02 (should) Explain unavailable actions where people look for them.

Keep “Export” visible while no rows are selected. Add “Select at least one row to export” beside the selection or action. Disable only the affected controls. Keep the explanation, Back and Cancel available.

### VG-HELP-01 (should) Put help in a window of its own, that people can search and keep beside their work.

Open it from the Help menu, without closing or covering what the person was doing. Name its pages after the words
people see in the app, offer a search field (Command F) and a way back to the previous page. `MarkdownView` shows a
written page: headings, lists, callouts, tables and code with a **Copy** button. Put it in a `ScrollView`, keep its
lines short enough to read (about 760 points), and let `.onOpenURL` open a link to another page in place.

A window that is where work starts, such as Veka, the hub, can give learning material a page of its own: there,
reading is what the person came to do. Veka shows the documentation on its **Learn** page, and opens a project's
wiki from that project's menu.

### VG-VIDEO-01 (must) Let people decide when a video makes a sound.

Show a video paused on its first picture, and let people press **Play**. A video that starts by itself is muted, short
and beside the point of the screen; stop it when Reduce Motion is on. Never raise the volume for people, and keep the one
they chose from a video to the next.

### VG-VIDEO-02 (should) Use the controls of `VideoPlayer` for anything people sit down to watch.

They give the time, the volume, the speed, the subtitles and the full screen, the same in every app, with the keyboard:
Space plays, the arrows go back and further or change the volume, F is the full screen. They hide while the video plays
and come back when the pointer moves. Make your own player over `VideoView` only when the video is part of a larger task,
such as an editor with its timeline, and keep at least a way to pause. Offer subtitles for speech: a `.srt` or `.vtt` file
beside the video, with the same name, is enough.

### VG-VIDEO-03 (should) In a VR video, only the person moves the view.

Dragging looks around and the wheel zooms: say nothing more over the picture. Never turn the view by yourself, which makes
people sick, and keep **Recenter** at hand once they looked away. Name the files for what they are (`dive_360_TB.mp4`) so
that the picture is right at once; `VideoPlayer` lets people correct it in its options.

### VG-WEB-01 (should) Show a web page only for what lives on the web.

Build the app's own screens with Veka. Use `WebView` for content that only exists as a page, such as a sign-in or an
online document, and `WebBrowser` when people choose where to go: its bar shows the address, which tells them whom
they trust. Sheets, menus and panels pass over a page, and their materials bend it and take its colors. You do not choose what
the page shows, so put text on the panel or a thick material there, never on clear glass.

Say where a session is kept. Offer a command that clears the cookies (`clear_data`) in an app where people sign in, and
open a page that must leave no trace with `WebProfile::private()`. Never add an extension without asking: people choose
theirs with the button of the bar.

For containers, see [navigation](navigation-and-panels.md), [presentations](presentations.md) and [forms](forms-and-feedback.md).
