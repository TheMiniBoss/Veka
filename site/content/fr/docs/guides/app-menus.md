---
title: Menus d'app
summary: Les menus de l'application avec .commands, CommandMenu et CommandGroup, sur macOS, sous Windows et dans un hôte.
order: 102
---
Veka reprend les menus d'app de SwiftUI. `.commands` se pose sur la vue racine de la fenêtre : `CommandMenu` ajoute un menu, et `CommandGroup` change un menu standard (Fichier, Édition, Présentation, Fenêtre, Aide). Sur macOS, les menus vont dans la vraie barre de menus, en haut de l'écran. Sous Windows, `TitleBar` les dessine dans la barre de titre de Veka, comme VS Code ou les apps de Windows 11.

Cet exemple donne à un bloc-notes un menu « Outils » avec un raccourci et une ligne cochée, une ligne de plus dans le menu Fichier, et sa propre aide.

```rust tab
use veka::prelude::*;

fn bloc_notes() -> impl View {
    component(|| {
        let mots = State::new(0);
        let retour = State::new(true);
        VStack![
            MenuBar(),
            Text(format!("Mots comptés : {}", mots.get())),
            Spacer(),
        ]
        .into_element()
        .commands(vec![
            CommandMenu(
                "Outils",
                vec![
                    Button("Compter les mots", move || mots.set(mots.get() + 1))
                        .keyboard_shortcut(KeyEquivalent::Character('k'), Modifiers::COMMAND),
                    Toggle("Retour à la ligne", retour),
                ],
            ),
            CommandGroup(
                CommandGroupPosition::After,
                CommandGroupPlacement::NewItem,
                vec![Button("Nouvelle note", || {})],
            ),
            CommandGroup(
                CommandGroupPosition::Replacing,
                CommandGroupPlacement::Help,
                vec![Button("Guide du bloc-notes", || {})],
            ),
        ])
    })
}
```

```vk tab
view BlocNotes {
    @State var mots = 0
    @State var retour = true

    VStack {
        MenuBar()
        Text("Mots comptés : \(mots)")
        Spacer()
    }
    .commands {
        CommandMenu("Outils") {
            Button("Compter les mots") { mots += 1 }
                .keyboardShortcut("k")
            Toggle("Retour à la ligne", isOn: $retour)
        }
        CommandGroup(after: .newItem) {
            Button("Nouvelle note") {}
        }
        CommandGroup(replacing: .help) {
            Button("Guide du bloc-notes") {}
        }
    }
}
```

```c tab
#include "veka.h"

static VekaState *mots;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    mots = veka_state_new_int(cx, 0);
}

static void compter(VekaContext *cx, void *user) {
    (void)user;
    veka_state_set_int(cx, mots, veka_state_get_int(cx, mots) + 1);
}

static VekaElement *bloc_notes(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *outils[] = {
        veka_keyboard_shortcut(veka_button("Compter les mots", compter, NULL), "k", VEKA_MODIFIER_COMMAND),
    };
    VekaElement *nouvelle[] = {veka_button("Nouvelle note", NULL, NULL)};
    VekaElement *aide[] = {veka_button("Guide du bloc-notes", NULL, NULL)};
    VekaElement *menus[] = {
        veka_command_menu("Outils", outils, 1),
        veka_command_group(VEKA_COMMAND_GROUP_POSITION_AFTER, VEKA_COMMAND_GROUP_PLACEMENT_NEW_ITEM, nouvelle, 1),
        veka_command_group(VEKA_COMMAND_GROUP_POSITION_REPLACING, VEKA_COMMAND_GROUP_PLACEMENT_HELP, aide, 1),
    };
    VekaElement *corps[] = {veka_menu_bar(), veka_text("Bloc-notes")};
    return veka_commands(veka_vstack(0, corps, 2), menus, 3);
}

VekaElement *vue_bloc_notes(void) {
    return veka_view(etats, bloc_notes, NULL);
}
```

## Les menus

- `CommandMenu("Titre", lignes)` ajoute un menu après le menu Présentation. Ses lignes se font comme celles de `Menu` : un `Button` (avec son `.keyboard_shortcut`), un `Toggle` (une ligne cochée), un `Menu` (un sous-menu), un `Picker` (un sous-menu de choix), une `Section`, un `Divider`, et `.disabled(true)` pour une ligne pâle.
- `CommandGroup(position, emplacement, lignes)` met des lignes dans un menu standard : `After` après un groupe, `Before` avant, ou `Replacing` à sa place. Les emplacements sont ceux de SwiftUI : `NewItem`, `SaveItem`, `ImportExport`, `Printing` (Fichier), `Undo`, `Pasteboard`, `TextEditing`, `TextFormatting` (Édition), `Toolbar`, `Sidebar` (Présentation), `WindowSize`, `WindowArrangement`, `WindowList` (Fenêtre), `Help`, et ceux du menu de l'app sur macOS (`AppInfo`, `AppSettings`, `SystemServices`, `AppVisibility`, `AppTermination`). En `.vk`, c'est `CommandGroup(after: .newItem) { … }`.
- Un menu vide n'est pas montré. Les menus standard ont leurs lignes du système : Annuler, Couper, Copier, Coller, Tout sélectionner, et sur macOS Masquer, Quitter, Réduire, Plein écran. Elles agissent sur la vue qui a le focus ou sur la fenêtre. Les titres des menus standard sont pour l'instant en anglais.
- Les raccourcis des lignes marchent même quand aucun menu n'est ouvert, et même sans barre de menus à l'écran. Les coches et les lignes pâles sont relues chaque fois que les menus changent.
- Le nom de l'app dans ses menus (« About Notes », « Quit Notes ») est celui que montre le système, ou celui du programme. `set_app_name("Notes")` le change.

## Sur macOS

- La barre de menus du système montre les menus de la fenêtre au premier plan. Le système ajoute la liste des fenêtres au menu Fenêtre et un champ de recherche au menu Aide.
- Masquer, Quitter, Réduire, Zoom et Plein écran sont faits par le système lui-même. Quitter demande à chaque fenêtre de se fermer, comme ⌘Q.

## Sous Windows

- `TitleBar` montre les menus dans la barre de titre dessinée par Veka, avant le titre. Avec la barre de titre du système, posez `MenuBar()` vous-même en haut de la fenêtre.
- Un clic ouvre un menu, et le pointeur passe d'un titre à l'autre tant qu'un menu est ouvert. Alt et la première lettre d'un titre l'ouvrent au clavier, F10 ouvre le premier. ← et → passent d'un menu à l'autre, Échap ferme.
- La ligne Quitter (Alt+F4) du menu Fichier demande à chaque fenêtre de se fermer.

## Dans un hôte

- `veka_host_menu_bar(hôte, mac)` donne la barre de menus en JSON, pour un hôte qui la montre lui-même (la barre de menus de sa fenêtre, ou celle de macOS) : `{"menus":[{"title":"File","role":"file","items":[…]}]}`. Chaque ligne a un `id`, un `title`, un `shortcut` (`"ctrl+o"`), `enabled`, `checked` et `standard` (`"copy"`, `"quit"`…).
- `veka_host_perform_menu_item(hôte, id)` exécute la ligne choisie. Il renvoie 1 quand la ligne demande de quitter l'app.
