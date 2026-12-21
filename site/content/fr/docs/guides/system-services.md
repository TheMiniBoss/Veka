---
title: Barre des menus, notifications et orthographe
summary: Une icône dans la barre des menus ou la zone de notification, les notifications du système et le correcteur d'orthographe des champs.
order: 110
---
Trois services du système, comme dans SwiftUI : `menu_bar_extra` met une icône de l'app dans la barre des menus de macOS (la zone de notification sous Windows), `Notifications` montre des notifications, et `.spell_checking(true)` souligne les fautes dans les champs de texte.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .menu_bar_extra("Timer", "bolt", || {
            let running = State::new(false);
            vec![
                Toggle("Running", running),
                Button("Notify me", || {
                    Notifications::post(Notification::new("Break time", "Stand up for five minutes."));
                }),
                Divider(),
                Button("Quit", quit_app),
            ]
        })
        .window("Notes", || {
            let note = State::new(String::new());
            TextEditor(note).spell_checking(true).frame(400, 300)
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaState *running;

static void setup(VekaContext *cx, void *user) {
    (void)user;
    running = veka_state_new_bool(cx, false);
}

static void notify(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_notification_post("Break time", "Stand up for five minutes.");
}

static void quit(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    veka_quit_app();
}

static VekaElement *menu(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *lines[] = {
        veka_toggle("Running", running),
        veka_button("Notify me", notify, NULL),
        veka_divider(),
        veka_button("Quit", quit, NULL),
    };
    return veka_vstack(0, lines, 4);
}

int main(void) {
    VekaApp *app = veka_app_new();
    veka_app_menu_bar_extra(app, "Timer", "bolt", setup, menu, NULL);
    return veka_app_run(app);
}
```

## L'icône de la barre des menus

`App::menu_bar_extra(titre, symbole, contenu)` ajoute l'icône, comme `MenuBarExtra` de SwiftUI. Le contenu donne les lignes de son menu : `Button`, `Toggle`, `Divider` et `Menu` (un sous-menu). Il est reconstruit quand un état qu'il lit change, comme une vue.

- Le symbole (`"bolt"`, `"cloud"`…) est dessiné à la bonne taille. Sur macOS il prend la couleur de la barre des menus ; sous Windows il est blanc ou noir selon le thème de la barre des tâches.
- Une app qui n'a que cette icône tourne sans fenêtre. `quit_app()` la quitte, comme la commande « Quitter ».
- En C : `veka_app_menu_bar_extra`, dont le `body` rend une `veka_vstack` de lignes, et `veka_quit_app`.

## Les notifications

- `Notifications::request_authorization(|ok| …)` demande une fois à l'utilisateur si l'app peut en montrer.
- `Notifications::post(Notification::new(titre, texte))` en montre une. `.subtitle(…)`, `.action("show", "Afficher")` (un bouton), `.id("export")` (une nouvelle notification du même nom remplace l'ancienne) et `.silent()` la complètent.
- `Notifications::on_response(|r| …)` est appelé quand l'utilisateur clique dessus (`r.action` vaut `None`) ou sur un de ses boutons (`r.action` vaut son nom).
- Sur macOS, il faut une app empaquetée (un `.app` avec un identifiant). Sous Windows, l'app se fait connaître du système au premier envoi, avec le nom de son programme. Lancée avec `cargo run`, l'app écrit la notification dans le journal à la place.
- En `.vk` : `postNotification(title: "…", body: "…")` et `requestNotificationAuthorization()` dans une action. En C : `veka_notification_post`, `veka_notification_post_ex` (sous-titre et boutons), `veka_notifications_request_authorization` et `veka_notifications_on_response`.

## Le correcteur d'orthographe

`.spell_checking(true)` sur un `TextField`, un `TextEditor` ou un groupe de champs vérifie l'orthographe dans la langue de l'app, avec le correcteur du système (`NSSpellChecker` sur macOS, `ISpellChecker` sous Windows).

- Les mots inconnus sont soulignés d'une vague rouge, sauf le mot en cours de frappe.
- Un clic droit sur un mot souligné propose ses corrections, « Learn Spelling » (l'ajoute au dictionnaire de l'utilisateur) et « Ignore Spelling » (jusqu'à la fin de la session).
- Les champs secrets ne sont jamais vérifiés.
- En `.vk` : `.spellChecking()`. En C : `veka_spell_checking(element, true)`.
