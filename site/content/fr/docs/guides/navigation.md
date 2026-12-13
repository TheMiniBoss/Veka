---
title: Navigation
summary: La barre d'outils et ses emplacements, NavigationStack, NavigationSplitView et la recherche.
order: 101
---
Veka reprend la navigation de SwiftUI. `NavigationStack` empile des pages : un `NavigationLink` montre la page d'une valeur, et le bouton retour de la barre d'outils revient en arrière. `NavigationSplitView` range une barre latérale et un détail côte à côte. `.searchable` ajoute un champ de recherche. La barre d'outils est dessinée une seule fois, par la vue la plus haute qui en a une : les boutons, les titres et le champ de recherche des vues qu'elle contient y montent, comme dans la barre d'une fenêtre macOS.

Cet exemple montre un classeur : des dossiers à gauche, leurs fichiers à droite, la page d'un fichier quand on clique dessus, et une recherche.

```rust tab
use veka::prelude::*;

fn classeur() -> impl View {
    component(|| {
        let recherche = State::new(String::new());
        let fichiers: Vec<Element> = ["Vagues.vk", "Notes.md", "Plan.md"]
            .into_iter()
            .filter(|f| f.to_lowercase().contains(&recherche.get().to_lowercase()))
            .map(|f| NavigationLink(f, f.to_string()))
            .collect();
        let page = stack(Axis::Vertical, Some(8.0), fichiers)
            .navigation_title("Projets")
            .navigation_destination(|nom: String| {
                Text(format!("Le fichier {nom}")).navigation_title(nom)
            });
        NavigationSplitView(
            List![Text("Projets"), Text("Archives")]
                .navigation_split_view_column_width(140.0, 180.0, 260.0),
            NavigationStack(page),
        )
        .into_element()
        .searchable(recherche, SearchFieldPlacement::Toolbar, "Chercher")
        .toolbar(vec![ToolbarItem(
            ToolbarItemPlacement::PrimaryAction,
            Button("Nouveau", || {}),
        )])
    })
}
```

```vk tab
view Classeur {
    @State var recherche = ""

    NavigationSplitView {
        List {
            Text("Projets")
            Text("Archives")
        }
        .navigationSplitViewColumnWidth(min: 140, ideal: 180, max: 260)
        NavigationStack {
            VStack {
                ForEach(["Vagues.vk", "Notes.md", "Plan.md"].filter { f in f.lowercased().contains(recherche.lowercased()) }) { f in
                    NavigationLink(f, value: f)
                }
            }
            .navigationTitle("Projets")
            .navigationDestination(for: String.self) { nom in
                Text("Le fichier \(nom)")
                    .navigationTitle(nom)
            }
        }
    }
    .searchable(text: $recherche, placement: .toolbar, prompt: "Chercher")
    .toolbar {
        ToolbarItem(placement: .primaryAction) {
            Button("Nouveau") {}
        }
    }
}
```

```c tab
#include <string.h>
#include "veka.h"

static VekaState *recherche;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    recherche = veka_state_new_string(cx, "");
}

static VekaElement *page_fichier(VekaContext *cx, const char *nom, void *user) {
    (void)cx;
    (void)user;
    return veka_navigation_title(veka_text(nom), nom);
}

static VekaElement *classeur(VekaContext *cx, void *user) {
    (void)user;
    const char *noms[] = {"Vagues.vk", "Notes.md", "Plan.md"};
    const char *cherche = veka_state_get_string(cx, recherche);
    VekaElement *liens[3];
    size_t n = 0;
    for (size_t i = 0; i < 3; i++) {
        if (strstr(noms[i], cherche) != NULL) {
            liens[n++] = veka_navigation_link(noms[i], noms[i]);
        }
    }
    VekaElement *page = veka_navigation_title(veka_vstack(8, liens, n), "Projets");
    page = veka_navigation_destination(page, page_fichier, NULL);
    VekaElement *dossiers[] = {veka_text("Projets"), veka_text("Archives")};
    VekaElement *barre = veka_navigation_split_view_column_width(veka_vstack(8, dossiers, 2), 140, 180, 260);
    VekaElement *vue = veka_navigation_split_view(barre, NULL, veka_navigation_stack(page, NULL), NULL);
    vue = veka_searchable(vue, recherche, VEKA_SEARCH_FIELD_PLACEMENT_TOOLBAR, "Chercher");
    VekaElement *outils[] = {
        veka_toolbar_item(veka_button("Nouveau", NULL, NULL), VEKA_TOOLBAR_ITEM_PLACEMENT_PRIMARY_ACTION),
    };
    return veka_toolbar(vue, outils, 1);
}

VekaElement *vue_classeur(void) {
    return veka_view(etats, classeur, NULL);
}
```

## La barre d'outils

- `.toolbar(éléments)` met une barre au-dessus de la vue. Un élément sans emplacement va au milieu de la barre, et ceux qui ne tiennent pas passent dans le menu « … ».
- `ToolbarItem(ToolbarItemPlacement::Navigation, vue)` met une vue au début de la barre, avant le titre. `Principal` la met au centre, et `PrimaryAction` à la fin, pour l'action principale. `ToolbarItemGroup(emplacement, vues)` en met plusieurs côte à côte. En `.vk`, c'est `ToolbarItem(placement: .primaryAction) { … }`.
- `.navigation_title("Titre")` donne le titre de la vue, affiché dans la barre.
- Une vue qui a déjà une barre au-dessus d'elle (un `NavigationStack`, un `NavigationSplitView` ou un autre `.toolbar`) n'en dessine pas une seconde : ses éléments et son titre montent dans celle du dessus. Une feuille (`.sheet`) ou un popover a sa propre barre.

## NavigationStack

- `NavigationLink("Titre", valeur)` est une ligne qui montre la page de `valeur`. La page est construite par le `.navigation_destination(|v: T| …)` du type de la valeur, posé n'importe où dans la pile. En `.vk`, c'est `.navigationDestination(for: String.self) { v in … }`, pour les types `String`, `Int`, `Double` et `Bool`.
- Le bouton retour apparaît dans la barre dès qu'une page est empilée. ⌘[, ⌘← et Alt+← reviennent aussi en arrière (⌘← sert sur un clavier AZERTY, où « [ » demande Option et Maj). La page arrive en glissant depuis la droite, sauf quand le système demande de réduire les animations.
- `NavigationStack(racine)` garde son chemin lui-même. `NavigationStackPath(état, racine)` le relie à un `State<Vec<T>>` de l'app, qui peut alors ouvrir une page en le changeant. `NavigationStackWith(état, racine)` prend un `NavigationPath`, qui mélange des valeurs de plusieurs types. En `.vk`, c'est `NavigationStack(path: $chemin)` avec un tableau. En C, c'est un état texte, avec une valeur par ligne.
- Dans un `component`, `Environment::get::<NavigatorKey>()` donne le `Navigator` de la pile : `push(valeur)`, `pop()` et `pop_to_root()`.

## NavigationSplitView

- `NavigationSplitView(barre_latérale, détail)` range les colonnes côte à côte, et `.content(vue)` ajoute une colonne au milieu. Le bouton de la barre d'outils replie la barre latérale.
- `.column_visibility(état)` garde les colonnes affichées : `All`, `DoubleColumn` (sans la barre latérale quand il y a trois colonnes) ou `DetailOnly`. En `.vk` et en C, c'est un état texte (`"all"`, `"doubleColumn"`, `"detailOnly"`).
- `.navigation_split_view_column_width(min, idéal, max)` règle la largeur d'une colonne. Les colonnes se redimensionnent à la souris, comme un `HSplitView`.

## La recherche

- `.searchable(texte, emplacement, "Chercher")` met un champ de recherche dans la barre d'outils, et la vue filtre ce qu'elle montre avec le texte. `SearchFieldPlacement::Sidebar` met le champ en haut de la vue, par exemple d'une barre latérale. ⌘F place le curseur dans le champ.
- `.search_suggestions(vues)`, posé dans la vue recherchée, montre des suggestions sous le champ pendant la frappe. Une suggestion avec `.search_completion("texte")` met ce texte dans le champ quand on clique dessus. Échap ferme les suggestions.
