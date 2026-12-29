---
title: Déposer un créneau dans une zone
summary: Transmettez une donnée d'une vue à une autre en la faisant glisser.
order: 70
---
Faites glisser « 14 h » sur « Déposer ici ». La zone accepte les données de type `creneau`, défini par cet exemple. Le texte en bas affiche la valeur reçue.

```rust tab
use veka::prelude::*;

fn depot() -> impl View {
    let recu = State::new(String::from("Aucun créneau"));
    let source = Text("14 h")
        .frame(72, 48)
        .background(Token::Fill)
        .draggable(Payload::new("creneau", "14 h"));
    let cible = Text("Déposer ici")
        .frame(128, 48)
        .background(Token::Fill)
        .drop_destination(&["creneau"], move |items, _| {
            if let Some(heure) = items.first().and_then(|item| item.as_text()) {
                recu.set(heure.to_owned());
            }
        });

    VStack![spacing: 12;
        HStack![spacing: 24; source, cible],
        Text(recu.get()),
    ]
    .padding(24)
}
```

```vk tab
view Depot {
    @State var recu = "Aucun créneau"

    VStack(spacing: 12) {
        HStack(spacing: 24) {
            Text("14 h").frame(72, 48).background(.Fill)
                .draggable("14 h", kind: "creneau")
            Text("Déposer ici").frame(128, 48).background(.Fill)
                .dropDestination(for: ["creneau"]) { items, location in
                    recu = items[0]
                }
        }
        Text(recu)
    }
    .padding(24)
}
```

```c tab
#include <string.h>
#include "veka.h"

static void setup(VekaContext *cx, void *user) {
    *(VekaState **)user = veka_state_new_string(cx, "Aucun créneau");
}

static void recevoir(VekaContext *cx, const VekaDragItem *items, size_t count,
                     float x, float y, void *user) {
    (void)x;
    (void)y;
    char heure[32];
    if (count == 0 || items[0].len >= sizeof heure) return;
    memcpy(heure, items[0].data, items[0].len);
    heure[items[0].len] = '\0';
    veka_state_set_string(cx, *(VekaState **)user, heure);
}

static VekaElement *depot(VekaContext *cx, void *user) {
    const char *types[] = {"creneau"};
    VekaElement *source = veka_background_paint(veka_frame(veka_text("14 h"), 72, 48),
        veka_token("Fill", VEKA_HIERARCHY_PRIMARY));
    VekaElement *cible = veka_background_paint(veka_frame(veka_text("Déposer ici"), 128, 48),
        veka_token("Fill", VEKA_HIERARCHY_PRIMARY));
    VekaElement *zones[] = {
        veka_draggable(source, "creneau", (const uint8_t *)"14 h", 4),
        veka_drop_destination(cible, types, 1, recevoir, NULL, user),
    };
    VekaElement *lignes[] = {
        veka_hstack(24, zones, 2),
        veka_text(veka_state_get_string(cx, *(VekaState **)user)),
    };
    return veka_padding(veka_vstack(12, lignes, 2), 24);
}
```

En C, passez l'adresse d'une variable `VekaState *recu = NULL` aux fonctions de la fenêtre.

## Choisissez la donnée que vous transportez

La source associe la valeur « 14 h » à un type. La cible reçoit uniquement les éléments dont le type figure dans sa liste. La position du dépôt est exprimée en points dans la cible. Ici, seule la valeur compte.

En C, les octets reçus sont valides pendant le rappel et le texte n'est pas terminé par un zéro. L'exemple le copie dans un tampon avant d'écrire l'état. En `.vk`, les éléments sont déjà présentés comme des valeurs.

Pour recevoir un fichier, déclarez le type `file`. La valeur reçue est le chemin du fichier. Gardez aussi une [action accessible au clavier](@/docs/guides/keyboard-and-focus.md) pour les tâches que vous proposez par glisser-déposer.

## Montrez ce qui est transporté

Par défaut, la vue elle-même suit le pointeur, en transparence. Donnez un aperçu quand la source est grande ou quand elle ne dit pas clairement ce qui part, par exemple une ligne de bibliothèque qui dépose une vue entière :

```vk
Label("Bouton", systemImage: "rectangle.fill")
    .draggable("Button", kind: "composant") {
        Text("Bouton").padding(8).background(.Fill)
    }
```

En Rust, `draggable_preview(payload, apercu)` fait de même. L'aperçu garde sa taille idéale et se centre sur le pointeur pendant le glisser.

## Copier, déplacer ou créer un lien

Un dépôt copie : l'élément reste où il était. Une source qui le laisse partir l'indique avec `.dragOperations` et apprend ce qu'il est devenu avec `.onDragEnded`. Une destination donne ce qu'elle sait faire avec `.dropOperations` : les touches tenues choisissent dans la liste et, sans touche, c'est la première opération que la source autorise.

```vk
Text(name)
    .draggable(name)
    .dragOperations(["move", "copy"])
    .onDragEnded { operation in
        if operation == "move" { remove(name) }
    }

Column()
    .dropDestination(for: ["text"]) { items, location, operation in
        add(items[0])
    }
    .dropOperations(["move", "copy"])
```

Les touches sont celles du système. Sur Windows, Ctrl copie, Maj déplace, Alt ou Ctrl+Maj crée un lien. Sur macOS, ⌥ copie, ⌘ déplace, ⌃ ou ⌥⌘ crée un lien. Le pointeur montre l'opération au-dessus des autres apps, et `.dropHint` peut la nommer dans la vôtre.

`.dropOperation { items, location, requested, allowed in … }` choisit pour chaque glisser, par exemple un déplacement sur le même disque et une copie vers un autre. La fermeture rend `"copy"`, `"move"`, `"link"`, ou `"none"` pour refuser le glisser à cet endroit.

Cela marche aussi avec les autres apps, dans les deux sens. Quand des **fichiers** sont déplacés, c'est l'app qui les reçoit qui les déplace sur le disque, et la source met seulement à jour ce qu'elle affiche. Une destination qui prend un `file` avec un déplacement doit donc déplacer le fichier elle-même. Pour le reste, la source retire son élément.

En Rust : `drag_operations(&[DropOperation::Move])`, `on_drag_ended(|operation| …)`, `drop_operations(&[…])` et `drop_operation(|proposal| …)`. La fonction de la destination lit `drop_operation()`. En C : `veka_drag_operations`, `veka_on_drag_ended`, `veka_drop_operations`, `veka_drop_operation_with` et `veka_drop_operation`.

## Déposez sur un aperçu

Un éditeur qui montre un fichier `.vk` dans un `VkPreview` peut recevoir un dépôt sur les vues de ce fichier avec `.onSourceDrop`. Pendant le glisser, la vue visée est entourée et une ligne d'insertion montre où le dépôt arrivera. L'app prévisualisée ne reçoit jamais le glisser :

```vk
VkPreview(source: code, view: "Accueil")
    .onSourceDrop(for: ["composant"]) { items, place in
        // place : { line, column, chain, edge }
        inserer(items[0], place)
    }
```

`place` donne la déclaration sous le pointeur, comme `.sourcePicker` : `line`, `column` et `chain`, la liste qui commence par cette déclaration et continue avec celles qui la contiennent. `edge` vaut `"before"` ou `"after"` selon la moitié de la vue visée, dans le sens de sa pile parente (haut et bas dans un `VStack`, gauche et droite dans un `HStack`). Il vaut `"inside"` sur un conteneur vide. En Rust, `on_source_drop(kinds, |items, place| …)` donne un `SourceDrop`.

Si votre interface doit [afficher une image ou tracer une forme](@/docs/guides/images-and-canvas.md), utilisez les vues du guide suivant.
