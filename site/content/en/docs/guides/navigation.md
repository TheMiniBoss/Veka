---
title: Navigation
summary: The toolbar and its placements, NavigationStack, NavigationSplitView and search.
order: 101
---
Veka takes SwiftUI's navigation. `NavigationStack` stacks pages: a `NavigationLink` shows the page of a value, and the toolbar's back button goes back. `NavigationSplitView` arranges a sidebar and a detail side by side. `.searchable` adds a search field. The toolbar is drawn only once, by the highest view that has one: the buttons, titles and search field of the views it contains go up into it, as in the bar of a macOS window.

This example shows a binder: folders on the left, their files on the right, a file's page when you click it, and a search.

```rust tab
use veka::prelude::*;

fn binder() -> impl View {
    component(|| {
        let search = State::new(String::new());
        let files: Vec<Element> = ["Waves.vk", "Notes.md", "Plan.md"]
            .into_iter()
            .filter(|f| f.to_lowercase().contains(&search.get().to_lowercase()))
            .map(|f| NavigationLink(f, f.to_string()))
            .collect();
        let page = stack(Axis::Vertical, Some(8.0), files)
            .navigation_title("Projects")
            .navigation_destination(|name: String| {
                Text(format!("The file {name}")).navigation_title(name)
            });
        NavigationSplitView(
            List![Text("Projects"), Text("Archive")]
                .navigation_split_view_column_width(140.0, 180.0, 260.0),
            NavigationStack(page),
        )
        .into_element()
        .searchable(search, SearchFieldPlacement::Toolbar, "Search")
        .toolbar(vec![ToolbarItem(
            ToolbarItemPlacement::PrimaryAction,
            Button("New", || {}),
        )])
    })
}
```

```vk tab
view Binder {
    @State var search = ""

    NavigationSplitView {
        List {
            Text("Projects")
            Text("Archive")
        }
        .navigationSplitViewColumnWidth(min: 140, ideal: 180, max: 260)
        NavigationStack {
            VStack {
                ForEach(["Waves.vk", "Notes.md", "Plan.md"].filter { f in f.lowercased().contains(search.lowercased()) }) { f in
                    NavigationLink(f, value: f)
                }
            }
            .navigationTitle("Projects")
            .navigationDestination(for: String.self) { name in
                Text("The file \(name)")
                    .navigationTitle(name)
            }
        }
    }
    .searchable(text: $search, placement: .toolbar, prompt: "Search")
    .toolbar {
        ToolbarItem(placement: .primaryAction) {
            Button("New") {}
        }
    }
}
```

```c tab
#include <string.h>
#include "veka.h"

static VekaState *search;

static void states(VekaContext *cx, void *user) {
    (void)user;
    search = veka_state_new_string(cx, "");
}

static VekaElement *file_page(VekaContext *cx, const char *name, void *user) {
    (void)cx;
    (void)user;
    return veka_navigation_title(veka_text(name), name);
}

static VekaElement *binder(VekaContext *cx, void *user) {
    (void)user;
    const char *names[] = {"Waves.vk", "Notes.md", "Plan.md"};
    const char *wanted = veka_state_get_string(cx, search);
    VekaElement *links[3];
    size_t n = 0;
    for (size_t i = 0; i < 3; i++) {
        if (strstr(names[i], wanted) != NULL) {
            links[n++] = veka_navigation_link(names[i], names[i]);
        }
    }
    VekaElement *page = veka_navigation_title(veka_vstack(8, links, n), "Projects");
    page = veka_navigation_destination(page, file_page, NULL);
    VekaElement *folders[] = {veka_text("Projects"), veka_text("Archive")};
    VekaElement *sidebar = veka_navigation_split_view_column_width(veka_vstack(8, folders, 2), 140, 180, 260);
    VekaElement *view = veka_navigation_split_view(sidebar, NULL, veka_navigation_stack(page, NULL), NULL);
    view = veka_searchable(view, search, VEKA_SEARCH_FIELD_PLACEMENT_TOOLBAR, "Search");
    VekaElement *tools[] = {
        veka_toolbar_item(veka_button("New", NULL, NULL), VEKA_TOOLBAR_ITEM_PLACEMENT_PRIMARY_ACTION),
    };
    return veka_toolbar(view, tools, 1);
}

VekaElement *binder_view(void) {
    return veka_view(states, binder, NULL);
}
```

## The toolbar

- `.toolbar(items)` puts a bar above the view. An item without a placement goes in the middle of the bar, and those that do not fit go into the "…" menu.
- `ToolbarItem(ToolbarItemPlacement::Navigation, view)` puts a view at the start of the bar, before the title. `Principal` puts it in the center, and `PrimaryAction` at the end, for the main action. `ToolbarItemGroup(placement, views)` puts several side by side. In `.vk`, it is `ToolbarItem(placement: .primaryAction) { … }`.
- `.navigation_title("Title")` gives the view's title, shown in the bar.
- A view that already has a bar above it (a `NavigationStack`, a `NavigationSplitView` or another `.toolbar`) does not draw a second one: its items and title go up into the one above. A sheet (`.sheet`) or a popover has its own bar.

## NavigationStack

- `NavigationLink("Title", value)` is a row that shows the page of `value`. The page is built by the `.navigation_destination(|v: T| …)` of the value's type, set anywhere in the stack. In `.vk`, it is `.navigationDestination(for: String.self) { v in … }`, for the types `String`, `Int`, `Double` and `Bool`.
- The back button appears in the bar as soon as a page is stacked. ⌘[, ⌘← and Alt+← also go back (⌘← helps on an AZERTY keyboard, where "[" needs Option and Shift). The page slides in from the right, unless the system asks to reduce motion.
- `NavigationStack(root)` keeps its path by itself. `NavigationStackPath(state, root)` binds it to a `State<Vec<T>>` of the app, which can then open a page by changing it. `NavigationStackWith(state, root)` takes a `NavigationPath`, which mixes values of several types. In `.vk`, it is `NavigationStack(path: $path)` with an array. In C, it is a text state, with one value per line.
- In a `component`, `Environment::get::<NavigatorKey>()` gives the stack's `Navigator`: `push(value)`, `pop()` and `pop_to_root()`.

## NavigationSplitView

- `NavigationSplitView(sidebar, detail)` arranges the columns side by side, and `.content(view)` adds a middle column. The toolbar button collapses the sidebar.
- `.column_visibility(state)` keeps the shown columns: `All`, `DoubleColumn` (without the sidebar when there are three columns) or `DetailOnly`. In `.vk` and C, it is a text state (`"all"`, `"doubleColumn"`, `"detailOnly"`).
- `.navigation_split_view_column_width(min, ideal, max)` sets the width of a column. Columns resize with the mouse, like an `HSplitView`.

## Search

- `.searchable(text, placement, "Search")` puts a search field in the toolbar, and the view filters what it shows with the text. `SearchFieldPlacement::Sidebar` puts the field at the top of the view, for instance of a sidebar. ⌘F puts the cursor in the field.
- `.search_suggestions(views)`, set in the searched view, shows suggestions under the field while typing. A suggestion with `.search_completion("text")` puts that text in the field when clicked. Escape closes the suggestions.
