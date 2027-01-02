---
title: Pages web
summary: WebView montre une page web et WebBrowser lui ajoute une barre. Les cookies sont gardés d'un lancement à l'autre, et l'on peut ajouter des extensions de navigateur, comme un bloqueur de publicité.
order: 118
---
`WebView` montre une page web dans votre interface. `WebBrowser` est la même page sous une barre avec Retour, Suivant, Recharger, l'adresse et les extensions de navigateur. Le moteur web du système dessine les pages : WebView2 (Edge) sous Windows, WebKit (Safari) sur macOS. Votre app n'embarque aucun navigateur.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .app_id("com.example.pages")
        .window("Pages", || {
            // One page for the life of the window, in a profile of its own.
            let page = State::new_with(|| WebPage::with_profile(WebProfile::named("Work"))).get();
            let first = page.clone();
            WebBrowser(&page)
                .into_element()
                .on_appear(move || first.load("https://veka.dev"))
        })
        .run()
        .unwrap();
}
```

```c tab
#include "veka.h"

static VekaElement *body(VekaContext *cx, void *user) {
    (void)cx;
    return veka_web_browser(user, NULL, true);
}

int main(void) {
    VekaWebPage *page = veka_web_page_new("Work");
    veka_web_page_load(page, "https://veka.dev");
    VekaApp *app = veka_app_new();
    veka_app_add_window(app, "Pages", 1000, 700, NULL, body, page);
    int code = veka_app_run(app);
    veka_web_page_free(page);
    return code;
}
```

En `.vk`, `url` est un texte, ou un état qui suit les liens cliqués :

```vk
view Pages {
    @State var address = "https://veka.dev"

    VStack {
        WebView(url: "https://example.com", profile: "Work")
        WebBrowser(url: $address, private: true, search: "https://s.example/?q=%s", extensions: false)
    }
}
```

## Piloter une page

`WebPage` est la page elle-même : gardez-la dans un `State`, et donnez-la à une seule vue à la fois.

- `load`, `load_html`, `reload`, `stop`, `go_back` et `go_forward` la déplacent. `load("veka.dev")` ajoute `https://`.
- `url`, `title`, `is_loading`, `can_go_back` et `can_go_forward` disent où elle en est. Une vue qui les lit est redessinée quand ils changent.
- `call_javascript("document.title", |result| …)` donne la valeur d'un script, en JSON.
- `on_navigate(|url| …)` est interrogé avant chaque changement de page : répondez `false` pour l'arrêter. `on_new_window` reçoit les liens qui demandent leur propre fenêtre ; sans lui, ils s'ouvrent dans la même page.

`WebBrowser(&page).search_engine("https://…?q=%s")` choisit où chercher les mots tapés dans la barre, et `.extensions(false)` cache le bouton des extensions.

## Cookies et profils

Les cookies, le stockage et le cache sont gardés dans le dossier de données de l'app : on reste connecté d'un lancement à l'autre. Donnez un identifiant à votre app, c'est le nom de ce dossier.

- `WebProfile::default()` est le profil de l'app.
- `WebProfile::named("Work")` en est un autre : deux profils ne partagent ni leurs cookies ni leurs extensions.
- `WebProfile::private()` oublie tout une fois ses pages fermées, et n'a pas d'extensions.
- `profile.clear_data()` oublie les cookies, le stockage et le cache. Les extensions restent.

## Extensions et bloqueurs de publicité

Dans la barre, le bouton en pièce de puzzle ajoute une extension, l'active ou la coupe, et la supprime. Une extension est un dossier avec son `manifest.json`, un `.zip` ou un `.crx` téléchargé chez son auteur. Veka en garde une copie dans le profil. Depuis le code : `profile.add_extension(path)`, `set_extension_enabled`, `remove_extension` et `extensions`.

Contre les publicités, [uBlock Origin Lite](https://github.com/uBlockOrigin/uBOL-home/releases) fonctionne sous Windows. Prenez sa version Chromium. Veka n'inclut aucune extension : chacune vient de son auteur, sous sa propre licence. Le bouton **Ajouter à Chrome** du Chrome Web Store ne fonctionne pas dans une app.

## Limites

- La page se trouve sous le dessin de Veka. Les menus, les feuilles et les panneaux passent devant elle ; le verre et les Abstract Waves la déforment et prennent ses couleurs. Avec plusieurs pages dans une fenêtre, ils déforment la plus grande.
- Dans un moteur de jeu (Unreal, Unity), il n'y a pas de moteur web, et la vue le dit.
- Sous Windows, les pages demandent Direct3D 12 et le WebView2 Runtime, fourni avec Windows 11. On ne peut pas déposer de fichier sur une page.
- Sur macOS, les extensions demandent macOS 15.4, et un profil nommé est gardé d'un lancement à l'autre à partir de macOS 14. Les téléchargements ne sont pas gérés. Une page en `http://` demande une exception dans l'`Info.plist` de l'app (`NSAppTransportSecurity`).
- Tab se déplace dans une page qui a déjà le clavier, mais n'y entre pas depuis les autres vues : cliquez d'abord dans la page.
