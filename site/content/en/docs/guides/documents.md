---
title: Document apps
summary: DocumentGroup and FileDocument, the File menu, the "edited" state, the alert on close and the backup copy.
order: 107
---
An app that opens and saves files (an editor of notes, drawings, levels) is described like SwiftUI's `DocumentGroup`: a document type, how to read and write it, and the view that shows it. Veka takes care of the rest:

- one window per document;
- the File menu: New (⌘N, Ctrl+N), Open… (⌘O), Open Recent, Close (⌘W), Save (⌘S), Save As… (⇧⌘S) and Revert to Saved;
- the file name in the title, with the "edited" state: the dot in the red button on macOS, a `*` before the name on Windows;
- the "Save / Don't Save / Cancel" alert when an edited document closes;
- the recent files;
- a backup copy of each edited document every 30 seconds. If the app crashes, the copies are reopened at the next launch.

This example is a plain text notes editor.

```rust tab
use veka::prelude::*;
use veka::ui::{ContentType, FileDocument};

#[derive(Clone, Default)]
struct Note {
    text: String,
}

impl FileDocument for Note {
    fn readable_types() -> Vec<ContentType> {
        vec![ContentType::new("Note", &["note", "txt"])]
    }
    fn read(bytes: &[u8]) -> Result<Self, String> {
        Ok(Note { text: String::from_utf8_lossy(bytes).into_owned() })
    }
    fn write(&self) -> Result<Vec<u8>, String> {
        Ok(self.text.clone().into_bytes())
    }
}

fn main() {
    App::new()
        .app_id("com.example.notes")
        .document_group(Note::default, |doc: Document<Note>| {
            TextEditor(doc.bind(|n| n.text.clone(), |n, t| n.text = t)).padding(12)
        })
        .run()
        .unwrap();
}
```

```vk tab
@Observable class Note {
    var text = ""
}

view NoteEditor {
    @Environment(Note.self) var note

    TextEditor(text: $note.text)
        .padding(12)
}

documentGroup Note(types: ["note", "txt"], name: "Note") {
    NoteEditor()
}
```

```c tab
#include "veka.h"

static VekaElement *editor(VekaContext *cx, VekaDocument *doc, void *user) {
    (void)user;
    VekaState *text = veka_document_text_state(cx, doc);
    return veka_padding(veka_text_editor(text), 12);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_set_id("com.example.notes");
    const char *extensions[] = {"note", "txt"};
    veka_app_document_group(app, "Note", extensions, 2, editor, NULL);
    return veka_app_run(app) != 0;
}
```

## The document

- In Rust, a type that implements `FileDocument`: `readable_types` (the file types it reads, with their extensions), `read` (the document from the file's bytes) and `write` (the bytes to save). `writable_types` changes the types offered by "Save As", if needed.
- The view receives a `Document<Note>`: `with` and `get` read it, `update` changes it, `bind` ties a part of the document to a control, `path` gives its file, `is_edited` says whether it was changed.
- In `.vk`, the document is an `@Observable class` object, given to views by `@Environment(Note.self)`. `$note.text` binds one of its fields to a control. A class with a single text field is saved as plain text, others as JSON.
- In C, the document is a sequence of bytes: `veka_document_text`, `veka_document_set_text`, `veka_document_bytes`, `veka_document_set_bytes`, and `veka_document_text_state` for a text field.

## Edited, undo and save

Each document has its own undo history (`doc.undo_manager()`), used by ⌘Z in its window. `doc.update_undoable("Rename", |n| …)` makes a change that can be undone. As on macOS, undoing back to the saved state removes the "edited" mark. Saving goes through a temporary file, then renamed: a file is never left half written.

## Open from the Finder or Explorer

- A double-click on a file opens the app and the document. On macOS, the project's manifest declares the types: `documents: [{ nom: "Note", extensions: ["note"] }]`, written into the `Info.plist` on export.
- On Windows, an installed version (built in release) registers its types in the user's registry at launch, under the app's identifier.
- The files passed to `App::launch_files` (or as arguments on Windows) open at launch. Without a file or backup copy, the app opens a new document.
