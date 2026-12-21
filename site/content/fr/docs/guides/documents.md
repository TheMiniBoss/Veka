---
title: Apps à documents
summary: DocumentGroup et FileDocument, le menu Fichier, l'état « modifié », l'alerte à la fermeture et la copie de secours.
order: 107
---
Une app qui ouvre et enregistre des fichiers (un éditeur de notes, de dessins, de niveaux) se décrit comme le `DocumentGroup` de SwiftUI : un type de document, la façon de le lire et de l'écrire, et la vue qui le montre. Veka s'occupe du reste :

- une fenêtre par document ;
- le menu Fichier : Nouveau (⌘N, Ctrl+N), Ouvrir… (⌘O), Ouvrir récent, Fermer (⌘W), Enregistrer (⌘S), Enregistrer sous… (⇧⌘S) et Revenir à la version enregistrée ;
- le nom du fichier dans le titre, avec l'état « modifié » : le point dans le bouton rouge sur macOS, une `*` devant le nom sous Windows ;
- l'alerte « Enregistrer / Ne pas enregistrer / Annuler » quand un document modifié se ferme ;
- les fichiers récents ;
- une copie de secours de chaque document modifié toutes les 30 secondes. Si l'app plante, les copies sont rouvertes au lancement suivant.

Cet exemple est un éditeur de notes en texte brut.

```rust tab
use veka::prelude::*;
use veka::ui::{ContentType, FileDocument};

#[derive(Clone, Default)]
struct Note {
    texte: String,
}

impl FileDocument for Note {
    fn readable_types() -> Vec<ContentType> {
        vec![ContentType::new("Note", &["note", "txt"])]
    }
    fn read(octets: &[u8]) -> Result<Self, String> {
        Ok(Note { texte: String::from_utf8_lossy(octets).into_owned() })
    }
    fn write(&self) -> Result<Vec<u8>, String> {
        Ok(self.texte.clone().into_bytes())
    }
}

fn main() {
    App::new()
        .app_id("com.exemple.notes")
        .document_group(Note::default, |doc: Document<Note>| {
            TextEditor(doc.bind(|n| n.texte.clone(), |n, t| n.texte = t)).padding(12)
        })
        .run()
        .unwrap();
}
```

```vk tab
@Observable class Note {
    var texte = ""
}

view EditeurDeNote {
    @Environment(Note.self) var note

    TextEditor(text: $note.texte)
        .padding(12)
}

documentGroup Note(types: ["note", "txt"], name: "Note") {
    EditeurDeNote()
}
```

```c tab
#include "veka.h"

static VekaElement *editeur(VekaContext *cx, VekaDocument *doc, void *user) {
    (void)user;
    VekaState *texte = veka_document_text_state(cx, doc);
    return veka_padding(veka_text_editor(texte), 12);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_set_id("com.exemple.notes");
    const char *extensions[] = {"note", "txt"};
    veka_app_document_group(app, "Note", extensions, 2, editeur, NULL);
    return veka_app_run(app) != 0;
}
```

## Le document

- En Rust, un type qui implémente `FileDocument` : `readable_types` (les types de fichiers lus, avec leurs extensions), `read` (le document depuis les octets du fichier) et `write` (les octets à enregistrer). `writable_types` change les types proposés par « Enregistrer sous », si besoin.
- La vue reçoit un `Document<Note>` : `with` et `get` le lisent, `update` le change, `bind` relie une partie du document à un contrôle, `path` donne son fichier, `is_edited` dit s'il est modifié.
- En `.vk`, le document est un objet `@Observable class`, donné aux vues par `@Environment(Note.self)`. `$note.texte` relie un de ses champs à un contrôle. Une classe qui n'a qu'un champ de texte s'enregistre en texte brut, les autres en JSON.
- En C, le document est une suite d'octets : `veka_document_text`, `veka_document_set_text`, `veka_document_bytes`, `veka_document_set_bytes`, et `veka_document_text_state` pour un champ de texte.

## Modifié, annuler et enregistrer

Chaque document a son propre historique d'annulation (`doc.undo_manager()`), utilisé par ⌘Z dans sa fenêtre. `doc.update_undoable("Renommer", |n| …)` fait une modification qu'on peut annuler. Comme sur macOS, revenir par Annuler jusqu'à l'état enregistré enlève la marque « modifié ». L'enregistrement passe par un fichier temporaire, renommé ensuite : un fichier n'est jamais laissé à moitié écrit.

## Ouvrir depuis le Finder ou l'Explorateur

- Un double-clic sur un fichier ouvre l'app et le document. Sur macOS, le manifeste du projet déclare les types : `documents: [{ nom: "Note", extensions: ["note"] }]`, écrits dans l'`Info.plist` à l'export.
- Sous Windows, une version installée (compilée en release) inscrit ses types dans le registre de l'utilisateur au lancement, sous l'identifiant de l'app.
- Les fichiers passés à `App::launch_files` (ou en arguments sous Windows) s'ouvrent au lancement. Sans fichier ni copie de secours, l'app ouvre un nouveau document.
