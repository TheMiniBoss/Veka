---
title: Groupes de contrôles et fichiers
summary: ControlGroup, les boîtes Ouvrir et Enregistrer du système avec file_importer et file_exporter, et une app sans icône dans le Dock.
order: 111
---
Trois outils de SwiftUI : `ControlGroup` réunit des boutons liés dans un seul cadre, `.file_importer` et `.file_exporter` montrent les boîtes Ouvrir et Enregistrer du système quand un état passe à vrai, et `activation_policy` retire l'icône d'une app de la barre des menus du Dock.

```rust tab
use veka::prelude::*;
use veka::ui::ContentType;

fn main() {
    App::new()
        .window("Images", || {
            let importing = State::new(false);
            let exporting = State::new(false);
            let names = State::new(Vec::<String>::new());
            VStack![
                ControlGroup(vec![
                    Button("Open…", move || importing.set(true)),
                    Button("Export…", move || exporting.set(true)),
                ]),
                Text(format!("{} images", names.get().len())),
            ]
            .file_importer(
                importing,
                vec![ContentType::new("PNG", &["png"])],
                true,
                move |r| {
                    if let Ok(paths) = r {
                        names.set(paths.iter().map(|p| p.display().to_string()).collect());
                    }
                },
            )
            .file_exporter_bytes(
                exporting,
                move || Ok(names.get().join("\n").into_bytes()),
                ContentType::new("Text", &["txt"]),
                "images.txt",
                |_| {},
            )
            .padding(20)
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaState *importing;
static int chosen;

static void setup(VekaContext *cx, void *user) {
    (void)user;
    importing = veka_state_new_bool(cx, false);
}

static void open_files(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_bool(cx, importing, true);
}

static void opened(VekaContext *cx, const char *const *paths, size_t count, void *user) {
    (void)cx;
    (void)paths;
    (void)user;
    chosen = (int)count;
}

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *buttons[] = {
        veka_button("Open…", open_files, NULL),
        veka_button("Export…", NULL, NULL),
    };
    VekaElement *group = veka_control_group(buttons, 2, VEKA_CONTROL_GROUP_STYLE_AUTOMATIC);
    const char *types[] = {"png"};
    return veka_file_importer(group, importing, types, 1, true, opened, NULL);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Images", 400, 300, setup, body, NULL);
    return veka_app_run(app);
}
```

## ControlGroup

`ControlGroup(vec![...])` place ses boutons côte à côte, séparés par un trait fin, dans un cadre arrondi. `.control_group_style(ControlGroupStyle::Palette)` les écarte, chacun dans son propre cadre ; `Navigation` les garde collés, comme les boutons Précédent et Suivant d'une barre d'outils. Dans un menu du système (`.context_menu`, barre des menus), un groupe devient une suite de lignes, une par bouton.

En `.vk` :

```vk
ControlGroup {
    Button("Cut") { cut() }
    Button("Copy") { copy() }
}
.controlGroupStyle(.palette)
```

## Ouvrir et enregistrer des fichiers

`.file_importer(is_presented, types, multiple, on_completion)` montre la boîte Ouvrir quand `is_presented` passe à vrai, puis le remet à faux. `on_completion` reçoit les chemins choisis ; il n'est pas appelé quand l'utilisateur annule. Une liste de types vide accepte tous les fichiers.

`.file_exporter(is_presented, document, type, nom, on_completion)` montre la boîte Enregistrer et y écrit un `FileDocument` ; `.file_exporter_bytes` prend une fonction qui donne les octets au moment de l'enregistrement.

En `.vk` :

```vk
.fileImporter(isPresented: $importing, allowedContentTypes: ["png", "jpg"], allowsMultipleSelection: true) { paths in
    count = paths.count
}
.fileExporter(isPresented: $exporting, text: notes, defaultFilename: "notes.txt") { path in }
```

Les boîtes sont celles de macOS (`NSOpenPanel`, `NSSavePanel`) et de Windows (`IFileOpenDialog`, `IFileSaveDialog`).

## Une app sans icône dans le Dock

Une app qui vit dans la barre des menus (`menu_bar_extra`) n'a souvent pas besoin d'icône dans le Dock. `App::new().activation_policy(ActivationPolicy::Accessory)` la retire, comme `NSApplication.ActivationPolicy.accessory` ; ses fenêtres s'ouvrent toujours. En C : `veka_app_activation_policy(app, VEKA_ACTIVATION_POLICY_ACCESSORY)`. Sous Windows, rien ne change.

## De droite à gauche

Dans une langue écrite de droite à gauche (`.layout_direction(LayoutDirection::RightToLeft)`, ou l'arabe et l'hébreu), les curseurs, interrupteurs, steppers, barres de progression et jauges se remplissent depuis la droite, et une `ScrollView` horizontale commence sur sa droite, là où sont ses premières vues.
