---
title: Formulaires, dates et progression
summary: Form et ses colonnes de libellés, DatePicker, ProgressView, Gauge, Link et les styles de Label.
order: 99
---
Veka reprend les contrôles de réglages de SwiftUI : `Form` range des contrôles avec leurs titres, `DatePicker` choisit une date ou une heure, `ProgressView` et `Gauge` montrent une avancée ou une mesure, et `Link` ouvre une adresse dans le navigateur. Chaque contrôle a son style, posé sur un sous-arbre comme dans SwiftUI.

Cet exemple montre un formulaire de réglages d'impression.

```rust tab
use veka::prelude::*;

fn reglages() -> impl View {
    component(|| {
        let recto_verso = State::new(true);
        let copies = State::new(2i64);
        let debut = State::new(DateTime::parse("2026-12-12 09:30").expect("une date"));
        VStack![alignment: Alignment::Leading, spacing: 16;
            Form(vec![
                Toggle("Recto verso", recto_verso),
                FormSection("Impression", vec![
                    Stepper("Copies", copies, 1..=9),
                    DatePicker("Début", debut).into_element(),
                ]),
                LabeledContent("Version", Text("0.40")),
            ]),
            ProgressViewWith(Text("Envoi"), Some(0.4), 1.0),
            Link("Aide en ligne", "https://github.com/TheMiniBoss/Veka"),
        ]
        .padding(16)
    })
}
```

```vk tab
view Reglages {
    @State var rectoVerso = true
    @State var copies = 2
    @State var debut = "2026-12-12 09:30"

    VStack(alignment: .leading, spacing: 16) {
        Form {
            Toggle("Recto verso", isOn: $rectoVerso)
            Section(header: "Impression") {
                Stepper("Copies", value: $copies, in: 1...9)
                DatePicker("Début", selection: $debut)
            }
            LabeledContent("Version", value: "0.40")
        }
        ProgressView("Envoi", value: 0.4)
        Link("Aide en ligne", destination: "https://github.com/TheMiniBoss/Veka")
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static VekaState *recto_verso, *copies, *debut;

static void etats(VekaContext *cx, void *user) {
    (void)user;
    VekaDateTime d = {2026, 12, 12, 9, 30, 0};
    recto_verso = veka_state_new_bool(cx, true);
    copies = veka_state_new_int(cx, 2);
    debut = veka_state_new_date_time(cx, d);
}

static VekaElement *reglages(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *impression[] = {
        veka_stepper("Copies", copies, 1, 9, 1),
        veka_date_picker("Début", debut, VEKA_DATE_PICKER_COMPONENTS_DATE_AND_TIME, NULL, NULL),
    };
    VekaElement *lignes[] = {
        veka_toggle("Recto verso", recto_verso),
        veka_form_section("Impression", impression, 2),
        veka_labeled_content("Version", veka_text("0.40")),
    };
    VekaElement *vues[] = {
        veka_form(lignes, 3),
        veka_progress_view("Envoi", 0.4, 1.0),
        veka_link("Aide en ligne", "https://github.com/TheMiniBoss/Veka"),
    };
    return veka_padding(veka_vstack(16, vues, 3), 16);
}

VekaElement *vue_reglages(void) {
    return veka_view(etats, reglages, NULL);
}
```

## La taille des contrôles

- Les boutons, les menus, les sélecteurs, les steppers, les champs de texte et de date ont la même hauteur, 32 points : une ligne de contrôles est toujours régulière.
- `.control_size(ControlSize::Small)` (`.controlSize(.small)` en `.vk`, `veka_control_size` en C) change les contrôles d'un sous-arbre : `Mini` (20 points), `Small` (24), `Regular` (32), `Large` (40) et `ExtraLarge` (48). Leurs marges et leur texte suivent.
- Un bouton qui ne montre qu'un symbole est un cercle, aussi avec `.label_style(LabelStyle::IconOnly)`.

## Form

- Avec le style `Columns` (par défaut, comme les réglages classiques de macOS), les titres de `Toggle`, `Picker`, `Stepper`, `DatePicker` et `LabeledContent` vont dans une colonne de libellés alignés à droite, et les contrôles commencent tous à la même place juste après. Une ligne sans titre (un texte, un bouton) va dans la colonne des contrôles.
- Avec `.form_style(FormStyle::Grouped)` (`.formStyle(.grouped)` en `.vk`), les lignes sont rangées dans des groupes arrondis, comme les Réglages Système : le titre à gauche, le contrôle à droite, un trait entre deux lignes.
- `FormSection("Titre", lignes)` (en `.vk`, `Section(header: "Titre") { … }`) forme un groupe avec son en-tête.
- `LabeledContent("Version", contenu)` montre une valeur avec son libellé (`LabeledContent("Version", value: "0.40")` en `.vk`).

## DatePicker

- En Rust, `DatePicker("Début", etat)` se relie à un `State<DateTime>`, `State<Date>` ou `State<Time>`. Les types de dates de Veka sont en heure locale, sans fuseau. Le calendrier (années bissextiles, jour de la semaine, « un mois après le 31 janvier ») est calculé par Veka.
- `.displayed_components(DatePickerComponents::DATE)` ne montre que la date, `HOUR_AND_MINUTE` que l'heure. `.range(debut..=fin)`, `.from(debut)` et `.through(fin)` bornent les dates permises.
- Le style `Field` (par défaut) montre un segment par composant : un clic en choisit un, les flèches ↑ ↓ (ou les petites flèches à droite) le changent, les chiffres le tapent, ← → et Tab passent au segment voisin. Le style `Graphical` montre un bouton avec la date, qui ouvre un calendrier dans un popover. Il reste ouvert pendant qu'on choisit un jour, d'un clic ou avec les flèches ; Page précédente et Page suivante changent le mois, et un clic à côté, Échap ou Entrée le ferme. Le premier jour de la semaine est la valeur d'environnement `FirstWeekday` (lundi par défaut).
- En `.vk`, l'état est un texte : `"2026-12-12"`, `"14:30"` ou `"2026-12-12 14:30"`. Le picker montre ce que le texte contient, ou ce que dit `displayedComponents: .date`. `from:` et `through:` bornent les dates.
- En C, `veka_state_new_date_time` crée un état de type `VekaDateTime`, et `veka_date_picker` s'y relie. `veka_date_time_now` donne l'heure locale ; un hôte (Unreal, Unity) peut donner la sienne avec `veka_set_local_now`.
- Avec les features `chrono` ou `jiff` de `veka-ui`, `From` convertit les dates de Veka vers les types de ces bibliothèques et inversement. La feature `timezones` ajoute `DateTime::now_in("Europe/Paris")`.

## Progression et jauges

- `ProgressView()` montre une roue qui tourne (immobile quand le système demande de réduire les animations). `ProgressViewValue(valeur, total)` et `ProgressViewWith(libellé, Some(valeur), total)` montrent une barre. `.progress_view_style(ProgressViewStyle::Circular)` en fait un anneau.
- `Gauge(valeur, 0.0..=1.0)` montre une mesure dans une plage, et `GaugeWith` lui donne son libellé, sa valeur en texte et ses bornes. `.gauge_style(GaugeStyle::AccessoryCircular)` en fait un anneau ouvert.
- La couleur vient de `.tint(…)`, sinon des jetons du thème `ProgressAccent` et `GaugeAccent`.

## Liens et libellés

- `Link("Aide", "https://…")` ouvre l'adresse dans le navigateur du système. `.on_open_url(|url| …)` autour du lien décide à sa place. En C, un hôte qui ouvre les adresses lui-même donne sa fonction avec `veka_set_open_url`.
- Dans un `.vk`, `openURL("https://…")` ouvre une adresse comme une étape d'une action (la fermeture d'un `Button`, `.onTapGesture`…) : `Link` est le lien visible, `openURL` l'étape. Seules les adresses `http`, `https` et `mailto` s'ouvrent.
- `.label_style(LabelStyle::IconOnly)` ne montre que l'icône des `Label` d'un sous-arbre (`TitleOnly` que le titre), comme dans une barre d'outils. `LabelWith(titre, icone)` prend deux vues quelconques.

## Le curseur de la souris

- Les champs, les liens, les séparateurs d'un `HSplitView` et les bords des colonnes d'un tableau montrent leur propre curseur. Ailleurs, c'est la flèche.
- `.cursor(Cursor::Crosshair)` (`.cursor(.crosshair)` en `.vk`) en donne un autre à une vue, sauf si une vue à l'intérieur demande le sien. Tant que le bouton est tenu, la vue pressée garde son curseur.
- `.cursor_at(|p| …)` le choisit pour chaque point d'une vue, comme les poignées dessinées dans un `Canvas`. En C, `veka_cursor_at`.
