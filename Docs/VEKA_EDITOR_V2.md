# Veka Editor 2.0: build apps without writing code

Status: **approved** by TheMiniBoss (2026-12-19).

## Intent

Veka Editor 2.0 lets people make an app with the mouse. It serves two kinds of people at once:

- **Beginners** who have never coded. They pick views, set them up and give them behavior without typing code.
- **People who code** and want to go faster. `.vk` is new, so nobody knows it well yet: they also start with the
  mouse and read the code it writes.

The `.vk` file stays the only source of truth. Every gesture in Design mode rewrites the `.vk`, cleanly, and anyone
can open the code at any time to see what their click produced. Design mode is also how people learn `.vk`.

## Goals

- Make a screen (views, layout, style, text) without typing code.
- Give it behavior (buttons that change a value, go to another screen, open a sheet) without typing code.
- Move freely between Design and Code: an edit in one is in the other at once, and each keeps the selection.
- Keep what people wrote: an edit in Design mode changes only the code it is about, never reformats the file, never
  drops a comment.
- Follow the Veka Guidelines by default: the Inspector offers tokens (spacing, semantic colors, text styles) and the
  templates are conforming screens.

## Non-goals (for 2.0)

- Free positioning with absolute coordinates. Views are placed in stacks, as in the code.
- Editing every possible `.vk` construct visually. Whatever Design mode cannot show stays editable in the code, and
  Design mode says so.
- Generating apps from a prompt. The AI can use the same edit operations later (through MCP), as a bonus.

## Anti-goals (failure even if it works)

- Two truths: a visual file that the code cannot round-trip, or code that Design mode silently rewrites.
- Code that a person would not write: the generated `.vk` must look like the examples in the docs.
- A Design mode that only works on files it created itself.

## Approaches considered

1. **One `.vk`, three modes (chosen by TheMiniBoss).** Design, Side by side and Code over the same text; Design
   gestures become small text edits of the `.vk`. One truth, and the code is a way to learn.
2. **A separate visual format converted to `.vk`.** Faster to start, but two truths: once someone edits the code,
   the visual file can no longer read it. It works against people who want to go faster.
3. **Everything through the AI** ("make me a login screen"). Fast to start, hard to adjust one detail, needs a
   connection. Kept as a later layer on top of 1.

## The design

### 1. Modes

A segmented control in the toolbar: **Design**, **Side by side**, **Code** (⌘1, ⌘2, ⌘3). The mode is a setting of
the editor, remembered per project. New projects open in Design; existing projects open in the mode they had.

- **Design**: the canvas in the middle, the Library and the Outline on the leading side, the Inspector on the
  trailing side. The code is hidden.
- **Side by side**: the code and the canvas, the Inspector on the trailing side.
- **Code**: today's editor.

If the file does not parse, Design mode shows the canvas as it was before the error, dimmed, with a banner "The
code has an error on line N" and a button that opens the code at that line. No Design edit is possible until it is
fixed (VG-STATE rules for error states).

### 2. Canvas

The canvas is today's live preview (`VkPreview`) with view picking always on in Design mode. It stays interactive:
holding ⌥ (Alt on Windows) while clicking uses the app instead of selecting.

- Click selects the deepest view under the pointer; Esc (or the parent row in the Outline) selects its parent.
- The selection is outlined on the canvas and is the same selection as in the code (shared selection, already in
  2026-12).
- Keyboard: Delete removes the view, ⌘D duplicates it, ⌘↑ / ⌘↓ move it among its siblings, ⌘Z / ⇧⌘Z undo and
  redo (the document undo already covers every edit).
- A toolbar picker previews the canvas in light or dark, and at a phone, tablet or window size.

### 3. Outline

The tree of the views of the current screen, from `vkDeclarations` (names and nesting are already there). Rows can be
selected, renamed where the view has a title, and reordered (move up, move down, and drag once Veka has drag and
drop). Containers can be collapsed.

### 4. Library

A list of the views people can add, grouped and searchable, each with a symbol and a one-line description taken from
the schema (`components()`):

- Text and images: Text, Label, Image, Symbol
- Controls: Button, Toggle, Slider, TextField, Picker, Stepper, ColorPicker, DatePicker…
- Layout: VStack, HStack, ZStack, Spacer, Divider, Grid
- Containers: List, Form, Section, ScrollView, NavigationStack, TabView, GroupBox
- States: ContentUnavailableView, ProgressView

Clicking an item (or pressing Return) inserts it after the selected view, or inside it when the selection is an
empty container. It is inserted with a short, conforming default (for example `Button("Button") { }`,
`Text("Text")`), selected, and its first field is focused in the Inspector. Dragging from the Library onto the canvas
or the Outline comes with drag and drop in Veka (see "What Veka needs").

### 5. Inspector

The `.inspector` panel on the trailing side (VG-NAV-01), for the selected view, in sections:

- **Content**: the view's own arguments (the title of a Button, the text of a Text, the symbol of an Image…).
- **Layout**: padding, frame (width, height, max width infinity), alignment, spacing of a stack.
- **Style**: font (text styles first), foreground and background (semantic colors and tokens first, then a custom
  color), corner radius, opacity.
- **Behavior**: the action of a Button or a tap (see 6).
- **Accessibility**: label and hint.
- **Modifiers**: the other modifiers already on the view, in order, each with its fields; "Add modifier…" opens a
  searchable list.

Fields follow the schema's types: bool → Toggle, number → number field with a stepper, string → text field, enum →
Picker, color → color well with the semantic colors first. Only literal values are edited here. When a value is an
expression (`count * 2`, a state variable), the field shows the expression read-only with "Edit in code", which
switches to Side by side with the expression selected.

### 6. Data and Actions (second step)

- **Data**: a section of the Outline lists the screen's `@State` values. "Add value…" asks a name, a kind (text,
  number, yes/no, list) and a first value, and writes `@State var name = value`.
- **Actions**: the Behavior section of a Button offers a list of steps, each one a line of `.vk`:
  - change a value: set to, add, toggle;
  - go to a screen (navigation) or go back;
  - open or close a sheet;
  - open a link.

  Steps are added, reordered and removed as rows. Code written by hand in the action that is not one of these
  steps is kept and shown as "Custom code".
- A control's value (a Toggle's `isOn`, a TextField's `text`) binds to a Data value with a Picker.

### 7. Screens and templates (third step)

- **New screen…** creates a `.vk` file in `Sources/` with one view, from a template: Blank, List, Detail, Form,
  Settings, Empty state, Sign in. Each template is a conforming screen (Guidelines) with placeholder content.
- Navigation between screens uses a Screen link (`NavigationLink`, from any screen) or the "go to a screen" step (on the
  entry screen), and a NavigationStack in the entry view that the editor writes (PR 8, 0.75.0).

### 8. The edit engine (shared core)

The operations live in `veka_lang`'s declarations module (`decls.rs`, next to `set_argument`, `insert_child` and
`remove`, which plugin panels already use), with a thin layer in `veka-tooling` (`DesignEdit`, `design_edit_file`).
They work on a source text and declaration ids (the `id` of `vkDeclarations`, `"0.2.1"`):

| Operation | Effect | Status |
| --- | --- | --- |
| `insert_child(parent, index, code)` | Inserts a view in a container, reindented to its place | PR 1 |
| `remove(id)` / `duplicate(id)` | Removes or copies a view and its modifiers | PR 1 |
| `move_to(id, parent, index)` | Moves a view, including to another container; `index` is its place once moved | PR 1 |
| `set_argument(id, label, value)` | Changes or adds an argument of the view | PR 1 |
| `modifiers(id)`, `set_modifier(id, name, arguments)` / `remove_modifier(id, name)` | Lists, adds, changes or removes a modifier | PR 1 |
| `add_state(view, name, value)` | Adds `@State var name = value` to a view, after its other properties | PR 1 |
| `set_action(id, steps)` | Writes the body of a Button or of `.onTapGesture` | PR 5 |
| `route_screen(view, screen, file, id)` | Prepares the entry view to show a screen: import, path, NavigationStack, destination | PR 8 |

Each operation is a **minimal text edit**: it replaces only the bytes it needs, new code goes on its own line at the
indentation of its place, and comments and the person's formatting elsewhere are untouched. Before returning, the
result is parsed again; an operation that would add a parse error is refused. Operations that write or move a
declaration also return its new id, so the selection follows it.

The operations are exposed:

- to `.vk`, as system functions (`vkArgument`, `vkSetArgument`, `vkInsertChild`, `vkRemove`, `vkDuplicate`, `vkMove`,
  `vkModifiers`, `vkSetModifier`, `vkRemoveModifier`, `vkAddState`), so the editor stays written in `.vk`. The editing
  ones return `{ ok, code, id }`: on a refusal, `ok` is false and `code` is the text unchanged;
- to MCP as `list_declarations` and `design_edit`, so an AI edits the same way the mouse does.

### 9. Veka Guidelines

- Design edits run the Design Check; its findings show on the canvas and in the Inspector field they are about.
- The Inspector proposes tokens before raw values, and the Library's defaults and the templates conform.
- The PR that adds each part updates the Guidelines: a new page "Designing in Veka Editor" (what Design mode writes and
  why, the conforming defaults), and the editor's own screens follow the existing rules (inspector, toolbar,
  segmented control, empty states, destructive actions).

## What Veka needs (to ask in the Veka thread)

- **Drag and drop** in `.vk` (`.draggable`, `.dropDestination`) for dragging from the Library and in the Outline. Until
  then, Library items are inserted by click and Outline rows are moved by command.
- Picking the **parent** of a view and views without a visible area (Spacer, empty stacks) in `VkPreview` picking.
  (Both landed in 0.62.0.)
- **Option-click** (Alt-click) through the picker to use the app, and **Escape** reaching a `.keyboardShortcut` while a
  hidden sheet exists (both landed in 0.63.1).

## Plan of PRs

1. **Edit engine** (done, 0.63.0): `veka_lang` declarations module and `veka_tooling::DesignEdit`, their tests,
   `.vk` functions and MCP tools.
2. **Modes and canvas** (0.64.0): Design / Side by side / Code, remembered per project in `.veka-editor`; picking on,
   Select parent, Move up and down, Duplicate, Delete with their shortcuts; error banner; light/dark and phone, tablet
   or window sizes; Option-click or "Try the app" passes clicks to the app. Guidelines page.
3. **Outline and Library** (insert by click) (0.67.0).
4. **Inspector** (0.69.0): Content and Layout, then Style, Modifiers and Accessibility, tokens first. Design Check
   findings in the Inspector's fields come later.
5. **Data and Actions** (0.71.0).
6. **Screens and templates**: New screen with 7 templates first; then navigation between screens and drag and drop
   from the Library and in the Outline (Veka supports it since 0.62.0), in following PRs.

Each PR is tried on screen on Windows and on macOS before merging (asking first how TheMiniBoss wants each tried).

## Left to the builder

- The exact symbols, wording and order of the Library and Inspector sections, within the Guidelines.
- The defaults inserted for each view.
- How the Outline shows views that have no title.

## Calls made in this draft (to check)

- New projects open in Design mode; existing projects keep their mode.
- ⌥-click (Alt-click) uses the app on the canvas instead of selecting.
- The canvas can preview phone, tablet and window sizes.
- Templates: Blank, List, Detail, Form, Settings, Empty state, Sign in.
