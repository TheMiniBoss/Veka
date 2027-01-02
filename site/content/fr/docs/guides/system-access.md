---
title: Raccourcis globaux, démarrage, icône et secrets
summary: Un raccourci qui marche dans toutes les apps, l'ouverture au démarrage, la pastille et la progression de l'icône, et des mots de passe bien gardés.
order: 111
---
Une app qui reste à portée de main fait quelques choses hors de ses fenêtres : elle répond à un raccourci depuis n'importe quelle app, s'ouvre quand l'utilisateur ouvre sa session, montre un nombre sur son icône, et retient un mot de passe sans l'écrire en clair.

```rust tab
use veka::prelude::*;

fn inbox() -> impl View {
    component(|| {
        let unread = State::new(0);
        VStack![
            Text(format!("{} unread", unread.get())),
            Button("Sign in", || SecureStorage::set("token", "s3cret").unwrap()),
        ]
        .on_global_shortcut(KeyEquivalent::SPACE, Modifiers::COMMAND | Modifiers::SHIFT, move || {
            unread.set(unread.get() + 1);
            AppIcon::set_badge(unread.get());
        })
    })
}
```

```vk tab
view Inbox {
    @State var unread = 0

    VStack {
        Text("\(unread) unread")
        Button("Sign in") { saveSecret("token", "s3cret") }
    }
    .onGlobalShortcut("space", modifiers: [.command, .shift]) {
        unread += 1
        setAppBadge(unread)
    }
}
```

```c tab
#include "veka.h"

static void sign_in(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_secret_set("token", "s3cret");
}

static void pressed(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_app_icon_set_badge("1");
}

static VekaElement *inbox(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    return veka_on_global_shortcut(veka_button("Sign in", sign_in, NULL), "space",
                                   VEKA_MODIFIER_COMMAND | VEKA_MODIFIER_SHIFT, pressed, NULL);
}
```

## Les raccourcis globaux

- `.on_global_shortcut(touche, modificateurs, f)` marche tant que la vue est dans une fenêtre ouverte. `GlobalShortcut::new(touche, modificateurs, f)` vit jusqu'à ce que la valeur rendue soit détruite, sans aucune vue.
- Une lettre a besoin d'un autre modificateur que Maj : seule, elle serait retirée à toutes les apps.
- `GlobalShortcut::new` échoue avec `SystemError::Taken` quand une autre app a déjà le raccourci, ou macOS lui-même. Le modificateur de vue l'écrit dans le journal. Laissez l'utilisateur en choisir un autre. Sur macOS, un raccourci pris par une autre app n'est pas toujours connu.
- Aucune autorisation n'est demandée, ni sous Windows ni sur macOS.
- En C : `veka_on_global_shortcut`, `veka_global_shortcut_register` et `veka_global_shortcut_unregister`.

## L'ouverture au démarrage

- `LaunchAtLogin::set_enabled(true)` ouvre l'app quand l'utilisateur ouvre sa session, et `LaunchAtLogin::is_enabled()` dit si c'est le cas. Ne le faites que si l'utilisateur le demande, avec un réglage.
- L'utilisateur peut la désactiver dans les réglages du système. `LaunchAtLogin::status()` vaut alors `NeedsApproval`, et l'app ne peut pas la réactiver seule.
- Sur macOS, l'app doit être empaquetée dans un `.app` (macOS 13 ou plus). Lancée avec `cargo run` ou `veka run`, la fonction rend une erreur.
- En `.vk` : `launchAtLogin()` et `setLaunchAtLogin(true)`. En C : `veka_launch_at_login` et `veka_set_launch_at_login`.

## L'icône de l'app

- `AppIcon::set_badge(3)` montre un nombre ou un texte court sur l'icône du Dock ou de la barre des tâches, et `AppIcon::set_badge(0)` l'enlève. Windows montre au plus `99+`, ou trois caractères.
- `AppIcon::set_progress(AppProgress::Value(0.4))` montre une barre de progression, `AppProgress::Paused(0.4)` et `AppProgress::Error(0.4)` changent sa couleur, `AppProgress::Indeterminate` sert pour un travail de durée inconnue, et `None` l'enlève.
- Sous Windows, elles appartiennent au bouton d'une fenêtre : une app sans fenêtre n'en montre pas.
- En `.vk` : `setAppBadge(3)`, `setAppProgress(0.4)`, `setAppProgress(0.4, state: .error)`, `setAppProgress(.indeterminate)` et `setAppProgress(.none)`. En C : `veka_app_icon_set_badge` et `veka_app_icon_set_progress`.

## Les mots de passe et les jetons

- `SecureStorage::set("token", valeur)`, `SecureStorage::get("token")` et `SecureStorage::remove("token")` gardent des secrets chiffrés pour l'utilisateur : dans le trousseau sur macOS, avec la protection des données de Windows (DPAPI) dans le registre. Ne les mettez jamais dans `AppStorage`, dont le fichier est lisible par tous.
- Ils sont rangés sous l'identifiant de l'app (`App::app_id`) : donnez-lui-en un, et n'en changez pas.
- Sous Windows, un autre programme lancé par le même utilisateur peut demander à Windows de les déchiffrer. Ils sont à l'abri des autres utilisateurs et d'un disque copié.
- En `.vk` : `saveSecret("token", valeur)`, `secret("token")` (un texte vide quand il n'y en a pas) et `removeSecret("token")`. En C : `veka_secret_set` et `veka_secret_get`.

> [!NOTE]
> Dans l'aperçu de Veka Editor, et sous Linux, tout cela reste en mémoire : rien n'atteint le système, et les secrets sont oubliés quand l'app quitte. Une vue dans un moteur de jeu ou un autre hôte a les secrets, mais ni les raccourcis, ni l'icône, ni l'ouverture au démarrage.
