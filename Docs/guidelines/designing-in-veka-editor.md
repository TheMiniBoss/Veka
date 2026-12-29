# Designing in Veka Editor

Veka Editor's **Design** mode builds a screen without writing code, and every change it makes is ordinary `.vk` in the
file. **Code** shows that code with the app beside it, which follows each letter typed. Switch with the toolbar, or with
Command 1 and 2 (Ctrl on Windows). The button beside the switch hides the app when the code needs all the room
(Command 3), and the choice is kept. A project opens in Design, then in the mode it was left in. **View > Language** shows the editor in English or in French, or in the system's language. The code, the names of
views and modifiers, and the previewed app stay as they are written: the app shows its own translations.

**Help > Veka Documentation** (Shift Command 0, Ctrl Shift 0 on Windows) opens the guides, these guidelines and the
reference of every view and modifier in a window beside the project, with a search field (VG-HELP-01). The same window holds
the **Project Wiki**: notes about the open project, one Markdown file per page in its `Wiki` folder. **New Page**
adds one, **Edit** (Command E) writes it beside its preview, saved as you type, and **Delete Page** asks first.

## The window

Nothing is on screen before it is useful (VG-PRINCIPLE-07). The **toolbar** has the project and its menu (**All projects**
goes back to Veka), one **Run** button, what the Design Check found when there is something to fix, **Design** and **Code**,
and **+**, the Library. The **navigator** is one list: the project's files, with the views of the open one under it, each
with its first words, then **Data** and **Resources**. Its field searches the files, their text and the open file's views.
**New screen…** is at the bottom, and **…** has the rest: a file or a folder, the project's settings, its add-ons.

A click on a view brings two things: its **actions** beside it on the canvas, which follow it, and its properties in the
**Inspector**. Escape climbs to the view around it, then selects nothing, and both go away. Under the canvas, pick the
app's own window, a phone, a tablet or **Any size**, typed in points; **…** has the title bar (Windows or macOS) and light or dark. The open files get
tabs once there are several.

While the app runs, the navigator and the Inspector step aside and the **Console** says what happens; **Stop** brings
everything back. Outside of a run, Command Shift Y shows the same area, with the project's screens and pictures
(**Assets**). Command 0 hides the navigator and Command Option I the Inspector (Ctrl on Windows). Every movement says
where a thing comes from, and with reduced motion they only fade (VG-MOTION-03). A plugin adds its panels where they
fit: a canvas in the center, a list in the navigator, a panel in the Inspector, a timeline or a log in the debug area.

### VG-DESIGNER-01 (must) Keep the `.vk` file the only source of the design.

Design mode writes the same code a person would: a view it inserts, moves or duplicates is a line of `.vk` at the
indentation of its place, and comments and formatting elsewhere stay as they were. There is no hidden layout file to
keep in sync. Review a design change in the code, or in version control, like any other change. When the code has an
error, Design mode stops editing, dims the last preview and says which line to fix (**Show in code**), so it never
writes over code that doesn't read.

### VG-DESIGNER-02 (should) Give each view a place a click can reach.

The canvas selects the view under the pointer, the deepest one first; **Select parent** (Escape) climbs to the view
that contains it. Keep containers meaningful, so that each step up selects something a person recognizes: a card, a
row, a section. A view with no area, such as an empty stack, is picked within a few points of where it is.

### VG-DESIGNER-03 (should) Make every canvas edit reachable from the keyboard and undoable.

Each action on the selected view has a visible button, in the bar beside it on the canvas, and a shortcut: **Move up** and
**Move down** (Command ↑ and ↓), **Duplicate** (Command D) and **Delete** (Delete). Each edit is one step of Undo. Deleting a view says what was deleted
and that Undo brings it back, instead of asking first (VG-ALERT-01).

### VG-DESIGNER-04 (should) Add views from the Library, then name what they show.

The **Library** (**+** in the toolbar, or Command Shift L) shows the usual views first, and everything under **See all views
and symbols**. It inserts a view after the selected one, or inside the selected container when it is empty, with a
short default that already follows these guidelines (`Button("Button") { }`, `VStack(spacing: .medium) { }`). A
control that edits a value gets a `@State` of its own (`@State var isOn = false`). Replace each default title with
the words people will read (VG-WRITING-01), and rename its state after what it means. The
navigator lists every view of the open file, nested as in the code, to select one the canvas can't reach easily.

### VG-DESIGNER-05 (should) Set properties in the Inspector with tokens first.

The **Inspector**, on the trailing side, shows the picked view: its text first, written on the canvas as you type it, then
what the view already has and what is changed most (the size and color of a text, the spacing, alignment and padding
of a stack). **More options** has the rest: background, weight, letter and line spacing, corner radius, opacity, width
and height, place, rotation, the accessibility label and hint, the other modifiers, and the page of the documentation.
Any value works: drag the slider, type the exact number, or take a token from the arrow beside it. **Any color…** and
**Gradient…** write a color or a gradient of your own. In the code, Option-click (Alt-click) any view or modifier to
read its help under the word. The tokens (`.medium`, `.title`, `.Tint`, `.large`)
follow the size of the text, light and dark, and the theme, so prefer them for what repeats across screens; a value of
your own is written as it is, and the editor doesn't count it as a warning. **Default** takes the setting away. A text is written quoted, and can show the screen's values: type `{count}`, or
pick it under **Insert value**, and it is written `"\(count) clicks"`. Only literal values are edited there: a value that
reads a state or computes something is shown as written, with **Edit in code**. The other modifiers of the view are
listed in order, each with **Remove**; **Add modifier…** finds any other one by a part of its name
(`linel` finds `lineLimit`) and asks its arguments as code. The Inspector comes with the first view picked; Command Option I keeps it away
or brings it back (Ctrl Alt I on Windows). A view the Design Check has something to say about is outlined in the warning color on the
canvas until the app runs, and its findings come first in the Inspector, with their fix; the button of the
toolbar lists those of the whole file, and **Fix all** applies every fix at once (see [Veka Design Check](../DESIGN_CHECK.md)).

### VG-DESIGNER-06 (should) Keep a screen's data in named values, and its actions in plain steps.

**Data**, in the navigator, lists the values the screen remembers (`@State`). **Add value…** asks a name, a kind
(text, number, yes or no, list) and a first value, and writes `@State var count = 0`. Name a value after what it
means (`isSubscribed`, not `toggle1`). A control's **Value** in the Inspector picks which one it shows and changes
(`Toggle("Notifications", isOn: $notifications)`). A Button's **Behavior** is a list of steps, each one line of
`.vk`: set a value, add to a number, switch yes or no, go to a page or go back (`path.append("Detail")`,
`path.removeLast()` with a `NavigationStack(path: $path)`), or open a link (`openURL("https://…")`). **Open a screen
in a sheet** shows another screen over this one: it writes `@State var showAbout = false`, `.sheet(isPresented:
$showAbout) { About().on(close) { showAbout = false } }` and the step `showAbout = true`, and gives the screen
`@Event close`. In that screen, **Close the sheet** writes `emit close`: give every sheet a visible button that
closes it (VG-SHEET-01), not only Escape. Steps move up
and down and are removed as rows; anything else written in the action stays as it is and shows as **Custom code**.
Keep an action short: when it needs more than a few steps, it belongs in the code.

### VG-DESIGNER-07 (should) Start a new screen from the template closest to its job.

**New screen…**, at the bottom of the navigator, writes a `.vk` file in `Sources` with one view named after the screen, from a
template: **Blank**, **Overview**, **List**, **Detail**, **Form**, **Settings**, **Empty state** or **Sign in**. Each one already
follows these guidelines (a navigation title, sections with headers, an empty state that says what to do, a button
disabled until its fields are filled), with placeholder words to replace. Pick the one whose structure matches what
people will do on the screen, then change its content; don't rebuild a list or a form from a Blank screen.

### VG-DESIGNER-08 (should) Place views by dragging them where they go.

Drag a view from the **Library** onto the canvas (a click on its name inserts it, a drag from anywhere on its line moves it;
the Library steps aside as soon as the drag starts): it lands before or after the view under the pointer, or inside an empty container, and the canvas shows the
insertion line before you let go (VG-DRAG-01). Drag a view of the **navigator** onto another one to move that view
inside a container or right after a view, or onto the canvas. Escape, or letting go outside, changes nothing
(VG-DRAG-02), and each move is one step of Undo. The canvas and the navigator write the same code as the buttons.

### VG-DESIGNER-09 (should) Link screens with a Screen link, and use a step only to act before going.

To open another screen, add a **Screen link** from the Library and pick the screen under **Opens** in the Inspector:
clicking it shows that screen with a back button (VG-NAV-02), from any screen of the app. When a button must do
something first (set a value, then show the result), add the step **Go to a screen** after the other steps, from any
screen. On the app's first screen, which keeps the navigation path, it writes `path.append("Detail")`. On a screen shown
as a page, it writes `emit go("Detail")` with `@Event go(String)`, and **Go back** writes `emit back`: the first
screen listens to that page (`.on(go) { page in path.append(page) }`, `.on(back) { path.removeLast() }`). Either way, the editor prepares the first screen once:
it imports the screen's file, adds `@State var path: [String] = []`, puts the body in a `NavigationStack(path:
$path)` and shows each screen in its `.navigationDestination`. Name a link after the screen it opens, and give each
screen a navigation title, so people always know where they are and how to go back.

### VG-DESIGNER-10 (should) Choose symbols in the Library, and draw your own without leaving the editor.

The **Library**'s **Symbols** tab searches Veka's symbols and yours by name: click one or drag it onto the canvas. It
writes `Image(systemName: "…")` for a Veka symbol and `Image(symbol: "…")` for one of yours. **Tools > Symbols**
(Cmd+4 on macOS, Ctrl+4 on Windows) shows the whole page in the editor's window: browse the
categories, try rendering modes, variants and effects (press the large preview to play the effect), and draw your own
symbols; **Close Symbols** returns to the
screen as you left it. When you save a screen, each symbol of yours that its code names is copied into the project's
`Ressources/Symbols`, so the app and everyone working on it have it. Keep one symbol per action (VG-SYMBOL-01).

## Trying the app

The canvas runs the screen in its window, as the app opens it: the title bar and buttons of Windows or macOS for
`chrome: .system`, or what the app draws itself for `.custom`, at the window's size and never below its minimum size.
Hold Option (Alt on Windows) while clicking to use its buttons and fields instead of selecting views. **Run**
(Command R) starts it with its first values and gives it every click; the same button, then **Stop** (Command period),
puts the values back. Drag the window's bottom right corner to check how the layout responds, or
pick a phone's or a tablet's size, in light or dark, under the canvas.
