---
title: Réglages enregistrés
summary: AppStorage et SceneStorage, des valeurs gardées d'un lancement à l'autre, pour l'app ou pour chaque fenêtre.
order: 106
---
Un réglage de l'app (la taille du texte, un mode compact) doit être là au prochain lancement. Comme `@AppStorage` dans SwiftUI, `AppStorage` donne un état ordinaire, lu dans les réglages de l'app et réécrit à chaque changement. Toutes les vues qui utilisent la même clé voient la même valeur, et la mettent à jour ensemble.

Cet exemple garde la taille du texte et un mode compact.

```rust tab
use veka::prelude::*;

fn reglages() -> impl View {
    component(|| {
        let taille = AppStorage::new("fontSize", 14.0);
        let compact = AppStorage::new("compact", false);
        VStack![spacing: if compact.get() { 4.0 } else { 12.0 };
            Text(format!("Taille du texte : {:.0}", taille.get())),
            Slider(taille, 10.0..=24.0),
            Toggle("Mode compact", compact),
        ]
        .padding(16)
    })
}
```

```vk tab
view Reglages {
    @AppStorage("fontSize") var taille = 14.0
    @AppStorage("compact") var compact = false

    VStack(spacing: compact ? 4 : 12) {
        Text("Taille du texte : \(Int(taille))")
        Slider(value: $taille, in: 10...24)
        Toggle("Mode compact", isOn: $compact)
    }
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaState *taille;
static VekaState *compact;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    taille = veka_app_storage_new_number(cx, "fontSize", 14.0);
    compact = veka_app_storage_new_bool(cx, "compact", false);
}

static VekaElement *reglages(VekaContext *cx, void *user) {
    (void)user;
    char texte[48];
    snprintf(texte, sizeof texte, "Taille du texte : %.0f", veka_state_get_number(cx, taille));
    VekaElement *vues[] = {
        veka_text(texte),
        veka_slider(taille, 10.0, 24.0, 0.0),
        veka_toggle("Mode compact", compact),
    };
    float espace = veka_state_get_bool(cx, compact) ? 4.0f : 12.0f;
    return veka_padding(veka_vstack(espace, vues, 3), 16);
}

VekaElement *vue_reglages(void) {
    return veka_view(etats, reglages, NULL);
}
```

## Où sont gardés les réglages

- Dans un fichier `settings.json`, dans le dossier des données de l'app : `%APPDATA%\<id>\` sur Windows, `~/Library/Application Support/<id>/` sur macOS. Le fichier est écrit sur un fil à part, sans bloquer l'interface, et passe par un fichier temporaire : un arrêt brutal ne le laisse jamais à moitié écrit.
- `<id>` est l'identifiant de l'app : `App::new().app_id("com.exemple.notes")` en Rust, `veka_app_set_id("com.exemple.notes")` en C. Sans identifiant, Veka prend le nom du programme.
- Effacer ce fichier remet l'app dans son état de départ.

## Les types gardés

Les booléens, les nombres, les textes, les dates (`Date`, `Time`, `DateTime`), les couleurs, et leurs `Option` et `Vec`. En `.vk`, aussi les `.symboles` (`@AppStorage("theme") var theme = .light`), les tableaux et les enregistrements. Une énumération Rust se garde par sa valeur brute, en implémentant `Storable` (deux fonctions, voir la documentation de `Storable`). Une valeur enregistrée d'un autre type que la valeur par défaut est ignorée.

## Une valeur par fenêtre

`SceneStorage::new("onglet", 0)` (`@SceneStorage("onglet") var onglet = 0`, `veka_scene_storage_new_int`) garde une valeur propre à chaque fenêtre : l'onglet affiché, la largeur d'un panneau. Une fenêtre rouverte, même au lancement suivant, retrouve la sienne. Les fenêtres sont reconnues par leur identifiant (`window_group("Inspecteur", …)`), ou par leur ordre de déclaration.

## Lire et écrire hors des vues

`UserDefaults::standard()` est le magasin de l'app : `get`, `set`, `remove`, `remove_all` et `flush` (attendre que tout soit écrit). `.default_app_storage(UserDefaults::in_memory())` donne aux vues qu'il entoure un autre magasin, par exemple pour des tests ou un groupe de réglages à part.

## Dans une application hôte

Un jeu garde souvent ses réglages dans son propre système de sauvegarde. `veka_app_storage_set_backend(load, save, user)` remplace le fichier par deux fonctions de l'hôte : `load` rend le texte JSON gardé la dernière fois, `save` reçoit le nouveau texte après chaque changement. `veka_host_set_scene_id` nomme la fenêtre d'une vue posée par l'hôte.
