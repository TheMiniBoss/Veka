---
title: Share data between views
summary: A model read by several views, environment values of your own and preferences that go up to parents.
order: 98
---
A `State` belongs to the view that created it. When a piece of data lives outside views (created in `main`, or filled by a game), when it is read far down the tree, or when a child has to inform its parent, Veka takes SwiftUI's tools: a shared model (`Shared`, `@Observable` in `.vk`), environment values of your own (`EnvironmentKey`) and preferences (`PreferenceKey`).

This example shows a document shared by two views. Only the views that read the document are re-evaluated when it changes.

```rust tab
use veka::prelude::*;

#[derive(Clone)]
struct Document {
    title: String,
    pages: u32,
}

fn title() -> Element {
    component(|| {
        let doc = Environment::object::<Document>().expect("a Document above");
        Text(doc.with(|d| d.title.clone()))
    })
}

fn pages() -> Element {
    component(|| {
        let doc = Environment::object::<Document>().expect("a Document above");
        Text(format!("{} pages", doc.with(|d| d.pages)))
    })
}

fn editor(doc: Shared<Document>) -> impl View {
    let d = doc.clone();
    VStack![spacing: 8;
        title(),
        pages(),
        Button("Add a page", move || d.update(|d| d.pages += 1)),
    ]
    .environment_object(doc)
    .padding(16)
}
```

```vk tab
@Observable class Document {
    var title = "Notes"
    var pages = 1
}

view Title {
    @Environment(Document.self) var doc

    Text(doc.title)
}

view Pages {
    @Environment(Document.self) var doc

    Text("\(doc.pages) pages")
}

view Editor {
    @State var doc = Document()

    VStack(spacing: 8) {
        Title()
        Pages()
        Button("Add a page") {
            doc.pages += 1
        }
    }
    .environment(doc)
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

typedef struct {
    VekaShared *tracker;
    int pages;
} Document;

static VekaElement *pages(VekaContext *cx, void *user) {
    (void)cx;
    Document *doc = user;
    veka_shared_read(doc->tracker);
    char text[32];
    snprintf(text, sizeof text, "%d pages", doc->pages);
    return veka_text(text);
}

static void add(VekaContext *cx, void *user) {
    (void)cx;
    Document *doc = user;
    doc->pages += 1;
    veka_shared_changed(doc->tracker);
}

static VekaElement *editor(VekaContext *cx, void *user) {
    (void)cx;
    VekaElement *views[] = {
        veka_view(NULL, pages, user),
        veka_button("Add a page", add, user),
    };
    return veka_padding(veka_vstack(8, views, 2), 16);
}
```

## A shared model

- In Rust, `Shared::new(value)` creates a model anywhere. `doc.with(|d| …)` or `doc.get()` read it, `doc.update(|d| …)` or `doc.set(…)` change it. Cloning a `Shared` gives another handle to the same value.
- Veka notes the views that read the model while they are evaluated, and only re-evaluates those when it changes. In Rust, the whole model counts as a single value: you split a big model into several `Shared`.
- In `.vk`, an `@Observable class` describes the model. `Document(title: "Plan")` creates an object, `doc.pages += 1` changes it in an action, and tracking is done field by field: changing `pages` does not re-evaluate a view that only reads `title`.
- In C, the data stays in your structures. `veka_shared_new` creates the tracking, `veka_shared_read` (or `veka_shared_read_key` for a field) notes the view that reads, and `veka_shared_changed` (or `veka_shared_changed_key`) re-evaluates those that have read. `veka_view` creates a view evaluated on its own, like `component` in Rust.

## From another thread

`doc.remote()` gives a handle that other threads can keep. `remote.update(|d| d.pages += 1)` or `remote.set(…)` makes the change on the main thread, soon, and the views that read the model follow. For anything else, `run_on_main_thread(|| …)` runs a function there. In C, it is `veka_run_on_main_thread(f, user)`.

## The environment

- `.environment_object(doc)` (in `.vk`, `.environment(doc)`) puts a model in the environment of the subtree, and `Environment::object::<Document>()` (in `.vk`, `@Environment(Document.self) var doc`) finds it in a view, without passing it through every level.
- For a value of your own, you declare a key with the `EnvironmentKey` trait and its default value, then write `.environment::<Compact>(true)` and `Environment::get::<Compact>()`. In C, `veka_environment_number` and `veka_environment_pointer` set a value under a name, and `veka_environment_get_number` and `veka_environment_get_pointer` read it back.

## Preferences

A preference goes up from children to parents, like `PreferenceKey` in SwiftUI: the key gives a default value and the way to combine the values of the subtree (`reduce`).

- `.preference::<Key>(value)` gives the value of a view and of everything it contains.
- `.on_preference_change::<Key>(|v| …)` is called with the combined value when it is known, then on every change.
- `.overlay_preference_value::<Key>(|v| …)` and `.background_preference_value` draw a view from this value, in front or behind.

In `.vk`, a preference has a name and keeps the last value given: `.preference("title", "Settings")`, `.onPreferenceChange("title") { t in … }` and `.overlayPreferenceValue("title") { t in … }`. In C, `veka_preference` gives a number, and `veka_on_preference_change` combines them by sum, maximum, minimum, first or last.
