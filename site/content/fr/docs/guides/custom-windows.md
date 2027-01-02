---
title: Dessiner votre barre de titre
summary: Ouvrez une fenêtre personnalisée avec une barre Veka, ou masquez la barre du système.
order: 60
---
Ouvrez une fenêtre « Réglages » entièrement dessinée par Veka. La barre `TitleBar` fournit une zone de déplacement et les boutons de fenêtre. Essayez de déplacer la fenêtre en tirant sa barre.

```rust tab
use veka::prelude::*;

fn reglages() -> impl View {
    VStack![spacing: 0;
        TitleBar("Réglages"),
        Text("Préférences de l’atelier").padding(24),
        Spacer(),
    ]
}

fn main() {
    let fenetre = Window::new("Réglages")
        .size(Size::new(420.0, 240.0))
        .chrome(Chrome::custom());
    App::new().window_with(fenetre, reglages).run().unwrap();
}
```

```vk tab
view Accueil {
    Button("Ouvrir les réglages") { openWindow(id: "Reglages") }
}

window Reglages(title: "Réglages", width: 420, height: 240, chrome: .custom) {
    VStack(spacing: 0) {
        TitleBar("Réglages")
        Text("Préférences de l’atelier").padding(24)
        Spacer()
    }
}
```

```c tab
#include "veka.h"

static VekaElement *reglages(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *lignes[] = {
        veka_title_bar("Réglages"),
        veka_padding(veka_text("Préférences de l’atelier"), 24),
        veka_spacer(),
    };
    return veka_vstack(0, lignes, 3);
}

int main(void) {
    VekaWindowDesc desc = veka_window_desc_default("Réglages");
    desc.width = 420;
    desc.height = 240;
    desc.chrome = VEKA_CHROME_CUSTOM;
    VekaApp *app = veka_app_new();
    veka_app_add_window_ex(app, &desc, NULL, reglages, NULL);
    return veka_app_run(app) != 0;
}
```

En `.vk`, lancez le fichier avec `veka`, puis ouvrez les réglages depuis le bouton de la vue `Accueil`. `openWindow` réutilise la fenêtre déclarée si elle est déjà ouverte.

Une fenêtre nommée `Settings` devient la fenêtre Réglages de l'app, comme `App::settings` en Rust. Veka ajoute la commande « Settings… » à chaque fenêtre, avec Commande ou Ctrl et la virgule. La commande ouvre la fenêtre ou la fait passer devant. Si vous n'indiquez pas de taille, la fenêtre mesure 560 × 420 et ne se redimensionne pas.

```vk
window Settings {
    Preferences()
}

view Preferences {
    @State var lineNumbers = true

    Form {
        Toggle("Show line numbers", isOn: $lineNumbers)
    }
}
```

## Choisissez ce que le système dessine

- **Barre masquée** (`Chrome::Hidden`, `.hidden`, `VEKA_CHROME_HIDDEN`). Le système masque le titre. macOS garde ses boutons de fenêtre et Windows garde sa bordure. Prévoyez la place nécessaire aux boutons sur macOS.
- **Barre personnalisée** (`Chrome::custom()`, `.custom`, `VEKA_CHROME_CUSTOM`). Veka dessine la barre et les boutons. Pour dessiner votre propre barre, ajoutez `WindowControls` (ou des `WindowButton` un par un) et désignez une zone de déplacement avec `.window_drag_area()` en Rust, `.windowDragArea()` en `.vk` ou `veka_window_drag_area` en C.

## Placez les boutons de fenêtre où vous voulez

`WindowControls` regroupe les boutons de la fenêtre, au style du système : les trois feux de macOS (fermer, réduire, plein écran) ou les boutons de Windows (réduire, agrandir, fermer). Posez-les en haut d'une barre latérale, comme dans le Finder, ou dans votre propre barre.

```rust tab
use veka::prelude::*;

fn atelier() -> impl View {
    HStack![spacing: 0;
        VStack![alignment: Alignment::Leading, spacing: 12;
            WindowControls(),
            Text("Projets"),
            Spacer(),
        ]
        .padding(14)
        .frame_width(200)
        .window_drag_area(),
        Text("Contenu").padding(24),
        Spacer(),
    ]
}
```

```vk tab
window Atelier(title: "Atelier", width: 640, height: 400, chrome: .custom) {
    HStack(spacing: 0) {
        VStack(alignment: .leading, spacing: 12) {
            WindowControls()
            Text("Projets")
            Spacer()
        }
        .padding(14)
        .frame(width: 200)
        .windowDragArea()
        Text("Contenu").padding(24)
        Spacer()
    }
}
```

```c tab
VekaElement *boutons = veka_window_controls();
```

- Sur macOS, le pointeur sur un feu affiche les symboles des trois. Le feu vert passe en plein écran, et avec ⌥ il affiche « + » et agrandit la fenêtre.
- Une vue avec `.windowControl("fullscreen")` met la fenêtre en plein écran et l'en sort, sur les deux systèmes. Sur Windows, la fenêtre couvre tout son écran, barre des tâches comprise, sans cadre, puis revient où elle était, agrandie si elle l'était. Les boutons de Windows n'en ont pas pour cela : gardez une sortie visible dans la vue.
- Les feux deviennent gris quand la fenêtre passe à l'arrière-plan. Le feu vert reste gris si la fenêtre ne se redimensionne pas.
- En Abstract Waves, les feux prennent un peu de lumière sous le pointeur, et le feu appuyé devient de la matière de sa couleur.
- Pour n'afficher qu'une partie des boutons : `WindowControlsOf(style, [WindowControl::Close])` en Rust, `WindowControls(minimize: false, zoom: .none)` en `.vk`.

## Faire un Dock ou une barre

Un Dock reste devant les autres apps et ne prend jamais le clavier à celle que l'on utilise. Donnez un nom à la fenêtre : n'importe quelle action peut alors la déplacer, la cacher et la remontrer.

```rust tab
use veka::prelude::*;

fn dock() -> impl View {
    HStack![spacing: 8;
        Button("Élargir", || set_window_frame("dock", Rect::new(200.0, 20.0, 600.0, 80.0))),
        Button("Cacher", || hide_window("dock")),
    ]
    .padding(16)
}

fn main() {
    let window = Window::new("Dock")
        .id("dock")
        .size(Size::new(400.0, 80.0))
        .position(Point::new(200.0, 20.0))
        .chrome(Chrome::transparent())
        .level(WindowLevel::Floating)
        .activates(false)
        .in_task_switcher(false);
    App::new().window_with(window, dock).run().unwrap();
}
```

```vk tab
view Accueil {
    HStack(spacing: 8) {
        Button("Montrer") { showWindow(id: "Dock") }
        Button("Cacher") { hideWindow(id: "Dock") }
        Button("Élargir") { setWindowFrame(id: "Dock", x: 200, y: 20, width: 600, height: 80) }
    }
}

window Dock(width: 400, height: 80, x: 200, y: 20, chrome: .transparent,
            level: .floating, activates: false, inTaskSwitcher: false) {
    Text("Dock").padding(16)
}
```

```c tab
VekaWindowDesc desc = veka_window_desc_default("Dock");
desc.width = 400;
desc.height = 80;
desc.chrome = VEKA_CHROME_CUSTOM;
desc.transparent = true;
VekaShellWindow shell = veka_shell_window_default();
shell.level = VEKA_WINDOW_LEVEL_FLOATING;
shell.activates = false;
shell.in_task_switcher = false;
veka_app_add_shell_window(app, "dock", &desc, &shell, NULL, dock, NULL);
/* Plus tard, dans une action : */
veka_set_window_frame("dock", 200, 20, 600, 80);
veka_hide_window("dock");
veka_show_window("dock");
```

- **Niveau** : `Floating` reste devant les fenêtres ordinaires, `Desktop` reste derrière toutes.
- **`activates(false)`** : les clics marchent, mais on ne peut rien taper dans la fenêtre. Mettez un champ de recherche dans une fenêtre à part, qui prend le clavier.
- **`in_task_switcher(false)`** : la fenêtre n'est ni dans la barre des tâches ni dans Alt+Tab. Sur macOS, elle n'est ni dans Mission Control ni dans le menu Fenêtre.
- **`visible(false)`** : la fenêtre s'ouvre cachée, prête à être montrée.
- Une fenêtre cachée garde les états de ses vues, et l'app continue de tourner. Prévoyez un autre moyen de la faire revenir.
- **Menus** : un menu ou un popover qui tient dans sa fenêtre y reste. Celui qui n'y tient pas s'ouvre par-dessus, sur l'écran, et un clic ailleurs le ferme. Il n'y a rien à régler.
- Les positions sont en points, depuis le coin en haut à gauche de l'écran principal. macOS garde une fenêtre sous sa barre des menus.

## Placer une fenêtre sur un écran

`screens()` liste les écrans, le principal en premier. Chacun a son cadre (`frame`), sa zone libre (`work_area`, `workArea` en `.vk`), c'est-à-dire ce que la barre des tâches ou le Dock laisse, son échelle (`scale`) et une marque `primary`. Une vue qui les lit est ré-évaluée quand ils changent.

```rust tab
use veka::prelude::*;

fn dock() -> impl View {
    Text("Dock").padding(16).on_appear(|| place(&screens()))
}

fn place(screens: &[Screen]) {
    if let Some(s) = screens.iter().find(|s| s.primary) {
        let f = s.work_area;
        set_window_frame_on("dock", s, Rect::new(f.x(), f.max_y() - 64.0, f.width(), 64.0));
    }
}

fn main() {
    App::new()
        .window_with(Window::new("Dock").id("dock"), dock)
        .on_screens_change(place)
        .run()
        .unwrap();
}
```

```vk tab
view Home {
    VStack(spacing: 8) {
        ForEach(screens()) { s in
            Button(s.name) {
                setWindowFrame(id: "Dock", x: s.workArea.x, y: s.workArea.y + s.workArea.height - 64,
                               width: s.workArea.width, height: 64, screen: s.id)
            }
        }
    }
}

window Dock(level: .floating, activates: false) {
    Text("Dock").padding(16)
}
```

```c tab
static void place(void *user) {
    (void)user;
    VekaScreen all[8];
    size_t count = veka_screens(all, 8);
    if (count > 0) { /* L'écran principal est le premier. */
        const VekaScreen *s = &all[0];
        veka_set_window_frame_on("dock", s->id, s->work_x, s->work_y + s->work_height - 64,
                                 s->work_width, 64);
    }
}

/* Avant veka_app_run : */
veka_app_on_screens_change(app, place, NULL);
```

- `work_area` pose la fenêtre au-dessus de la barre des tâches ou du Dock. Pour une barre qui remplace celle des tâches, prenez `frame`.
- Donnez l'écran avec le cadre : `set_window_frame_on`. Sur Windows, chaque écran compte ses points avec sa propre échelle, et un point seul peut donc être sur deux écrans.
- `on_screens_change` est appelé quand un écran est branché ou débranché, change de définition ou d'échelle, ou quand la barre des tâches bouge. Il atteint aussi une fenêtre cachée.

## Retrouver les fenêtres où on les a laissées

Une fenêtre ordinaire s'ouvre avec la taille, la place et l'état agrandi qu'elle avait. Il n'y a rien à écrire. Tant que personne ne la bouge, elle suit la taille écrite dans l'app. Une fenêtre qui ne se redimensionne pas retrouve seulement sa place.

- Une fenêtre que l'app place (`.position`), un Dock (`.activates(false)`) et une fenêtre d'un autre niveau restent où l'app les met. `.restores_frame(true)` en restaure une aussi, et sa position n'est alors que la première.
- `.restores_frame(false)` (`restoresFrame: false` en `.vk`) ouvre toujours une fenêtre avec la taille donnée par l'app. `App::new().restore_windows(false)`, ou `veka_app_restore_windows(app, false)` en C, le fait pour toutes.
- Les fenêtres de documents retrouvent leur taille, et le système les place côte à côte.
- Quand l'écran est devenu plus petit, la fenêtre y tient. Quand son écran n'est plus là, le système la place.
- `.maximized(true)` ouvre une fenêtre agrandie la première fois.

Les places sont dans `windows.json`, à côté des [réglages](settings-storage.md), sous le nom de chaque fenêtre, ou selon son ordre de déclaration. Donnez un nom à une fenêtre que vous pourriez déplacer dans la liste.

## Déformer ce qui est derrière la fenêtre

Dans une fenêtre transparente, un matériau déforme les vues placées dessous, mais il ne voit pas le bureau : le système ne propose que son propre flou. Une app qui a l'image du bureau, parce qu'elle le dessine ou le capture, la donne avec `.behind_window`. Le verre, les Abstract Waves et les matériaux flous la déforment alors comme le reste.

```rust tab
use veka::prelude::*;

fn dock(desktop: ImageData) -> impl View {
    let screen = screens().first().map_or(Rect::default(), |s| s.frame);
    Text("Dock")
        .padding(16)
        .material(Material::abstract_waves().shape(Shape::Capsule))
        .behind_window(&desktop, screen)
}
```

```vk tab
view Dock {
    @State var desktop = loadImage("desktop.png")
    Text("Dock")
        .padding(16)
        .material(.abstractWaves(shape: .capsule))
        .behindWindow(desktop, screens()[0].frame)
}
```

```c tab
VekaScreen screen;
if (veka_screens(&screen, 1) > 0) {
    VekaRect frame = {screen.x, screen.y, screen.width, screen.height};
    /* `desktop` est une VekaLiveImage ; toute vue image convient. */
    view = veka_behind_window(view, veka_image_live(desktop), frame);
}
```

- Le cadre dit où se trouve l'image, en points sur l'écran. L'image reste en place quand la fenêtre bouge.
- Elle ne se voit qu'à travers un matériau. Ailleurs, la fenêtre reste transparente.
- Posez le modificateur une seule fois, sur la vue racine d'une fenêtre transparente.
- Avec une [image en direct](images-and-canvas.md), les matériaux suivent ce qu'elle montre, comme les fenêtres derrière un Dock. N'y mettez pas votre propre fenêtre.

### Laisser Veka capturer l'écran

Une app qui n'a pas cette image peut la demander à Veka, fenêtre par fenêtre, avec `.capture_behind(true)`. C'est désactivé par défaut.

```rust tab
use veka::prelude::*;

fn main() {
    let dock = Window::new("Dock")
        .id("dock")
        .chrome(Chrome::transparent())
        .capture_behind(true);
    App::new()
        .window_with(dock, || {
            Text("Dock").padding(16).material(Material::abstract_waves().shape(Shape::Capsule))
        })
        .run()
        .unwrap();
}
```

```vk tab
window Dock(chrome: .transparent, captureBehind: true) {
    Text("Dock").padding(16).material(.abstractWaves(shape: .capsule))
}
```

```c tab
/* Une fois la fenêtre ouverte, ou dans une action. */
veka_capture_behind_window("dock", true);
```

- **macOS** demande à l'utilisateur l'autorisation d'enregistrer l'écran, et la redemande de temps en temps. La réponse compte au lancement suivant de l'app. Il faut macOS 12.3.
- **Windows** ne demande rien, mais la fenêtre manque alors dans les captures d'écran et dans un écran partagé. Un écran tourné (portrait) n'est pas capturé.
- Sans capture, la fenêtre a le même aspect que sans l'option. Donnez un `backdrop`, le flou du système, à un panneau qui remplit sa fenêtre. Il couvre toute la fenêtre, avec ou sans la capture : une capsule seule s'en passe, sinon elle est posée sur un rectangle flou.
- Deux fenêtres qui capturent ne se voient pas l'une l'autre.
- Le GPU travaille chaque fois que quelque chose change derrière la fenêtre. `capture_behind_window("dock", false)` l'arrête, pour un réglage de l'app.

## Donner une fenêtre au système

Pour ce que Veka ne fait pas lui-même, comme réserver un bord de l'écran, `window_handle("dock")` donne la poignée du système : le `HWND` sur Windows, la `NSView` sur macOS. En C, c'est `veka_window_native_handle`. La fenêtre doit être ouverte, et elle reste à Veka : ne la détruisez pas.

Le **chrome** désigne la décoration de la fenêtre, y compris son titre et ses boutons. Les exemples natifs du dépôt se lancent avec `cargo run --example custom_window` ou `cargo run --example vk -- windows` sur Windows et macOS.

Pour déplacer une donnée à l'intérieur d'une fenêtre, [ajoutez un glisser-déposer](@/docs/guides/drag-and-drop.md).
