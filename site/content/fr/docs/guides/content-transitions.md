---
title: Chiffres qui défilent, phases, attente et partage
summary: contentTransition(.numericText()), phaseAnimator, redacted pendant un chargement et ShareLink.
order: 103
---
Quatre outils de SwiftUI pour donner vie à une interface : des chiffres qui défilent quand ils changent, une animation en plusieurs étapes, des emplacements gris le temps qu'un contenu arrive, et un bouton qui ouvre le partage du système.

Cet exemple montre une carte de commande : son total défile, l'icône rebondit à chaque envoi, la carte est grise tant qu'elle charge, et un bouton la partage.

```rust tab
use veka::prelude::*;

fn commande(chargement: bool) -> impl View {
    component(move || {
        let mut total = State::new(12);
        let mut envois = State::new(0u32);
        VStack![alignment: Alignment::Leading, spacing: 12;
            Text(format!("{} €", total.get()))
                .font(Font::Title)
                .content_transition(ContentTransition::numeric_text_value(total.get() as f64)),
            SystemImage("paperplane").phase_animator(
                vec![1.0f32, 1.4, 1.0],
                Some(envois.get()),
                |vue, &echelle| vue.scale_effect(echelle),
                |_| Animation::snappy(),
            ),
            Button("Ajouter", move || total += 3),
            Button("Envoyer", move || envois += 1),
            ShareLink("https://veka.dev/commande/12").subject("Ma commande"),
        ]
        .redacted(if chargement { RedactionReasons::PLACEHOLDER } else { RedactionReasons::NONE })
        .padding(16)
    })
}
```

```vk tab
view Commande {
    @Param var chargement = false
    @State var total = 12
    @State var envois = 0

    VStack(alignment: .leading, spacing: 12) {
        Text("\(total) €")
            .font(.title)
            .contentTransition(.numericText(value: total))
        Image(systemName: "paperplane")
            .phaseAnimator([1.0, 1.4, 1.0], trigger: envois, animation: .snappy) { content, echelle in
                content.scaleEffect(echelle)
            }
        Button("Ajouter") { total += 3 }
        Button("Envoyer") { envois += 1 }
        ShareLink(item: "https://veka.dev/commande/12", subject: "Ma commande")
    }
    .redacted(reason: chargement ? .placeholder : .none)
    .padding(16)
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaElement *phase(VekaElement *content, size_t phase, void *user) {
    (void)user;
    static const float echelles[] = {1.0f, 1.4f, 1.0f};
    return veka_scale_effect(content, echelles[phase]);
}

VekaElement *carte(int total, int envois, bool chargement) {
    char texte[32];
    snprintf(texte, sizeof texte, "%d €", total);
    const char *items[] = {"https://veka.dev/commande/12"};
    VekaElement *vues[] = {
        veka_content_transition_numeric_value(veka_text(texte), total),
        veka_phase_animator(veka_image_system("paperplane"), 3, true, envois, NULL, phase, NULL),
        veka_share_link(items, 1, NULL, "Ma commande", NULL),
    };
    VekaElement *v = veka_vstack(12, vues, 3);
    return veka_redacted(v, chargement ? VEKA_REDACTION_REASON_PLACEHOLDER : VEKA_REDACTION_REASON_NONE);
}
```

## Chiffres qui défilent

- `.content_transition(ContentTransition::numeric_text())` (`.contentTransition(.numericText())` en `.vk`) fait défiler les caractères d'un `Text` qui changent : l'ancien chiffre part vers le haut, le nouveau arrive d'en bas. Les caractères qui restent glissent à leur nouvelle place (de 99 à 100, par exemple).
- `numeric_text_counts_down(true)` (`.numericText(countsDown: true)`) les fait défiler dans l'autre sens, et `numeric_text_value(v)` (`.numericText(value: v)`) choisit le sens selon que la valeur monte ou descend.
- `ContentTransition::OPACITY` (`.opacity`) fond l'ancien texte dans le nouveau. `IDENTITY` change tout de suite.
- La transition se joue chaque fois que les caractères changent, comme le remplacement des symboles. Quand le système demande de réduire les animations, les chiffres se fondent au lieu de défiler.
- En C : `veka_content_transition(vue, "numericText")`, `"numericText.countsDown"`, `"opacity"`, et `veka_content_transition_numeric_value(vue, valeur)`.

## Animation en plusieurs étapes

- `.phase_animator(phases, déclencheur, contenu, animation)` dessine la vue pour chaque phase et l'anime d'une phase à la suivante, avec l'animation de la phase où elle arrive.
- Avec un déclencheur, chaque changement joue les phases une fois, de la première jusqu'au retour à la première. Sans déclencheur (`None::<u32>` en Rust, pas de `trigger:` en `.vk`), elles tournent en boucle tant que la vue est affichée.
- En `.vk`, la fermeture reçoit la vue (`content`) et la phase, et une seule animation (`animation: .snappy`) sert à toutes les phases. Par défaut, c'est `.smooth`.
- En C, `veka_phase_animator` donne l'indice de la phase à la fonction qui dessine.

## Pendant un chargement

- `.redacted(RedactionReasons::PLACEHOLDER)` (`.redacted(reason: .placeholder)`) remplace les textes par des barres arrondies, une par ligne, et les images et symboles par des formes grises, à la taille du vrai contenu. Les vues restent cliquables.
- `.unredacted()` montre une vue telle quelle à l'intérieur.
- Avec `RedactionReasons::PRIVACY` (`.privacy`), seules les vues marquées `.privacy_sensitive()` (`.privacySensitive()`) sont cachées : un code, un solde.
- La couleur des emplacements est celle du texte, très atténuée. Elle suit donc le mode clair ou sombre.

## Partager

- `ShareLink(élément)` montre un bouton « Share » avec le symbole `square.and.arrow.up`. Un clic ouvre le partage du système, à côté du bouton : `NSSharingServicePicker` sur macOS, le partage de Windows sous Windows.
- Une adresse (`https://…`) est partagée comme un lien, `file:///…` (ou un `PathBuf` en Rust) comme un fichier, le reste comme du texte. `ShareLinkItems(vec![…])` (`ShareLink(items: […])`) partage plusieurs éléments.
- `.subject("…")` donne un titre aux mails et messages, `.message("…")` un texte qui accompagne. `.title("Partager")` change le libellé, `.label(vue)` le remplace par une vue.
- Un hôte (Unreal, Unity) qui partage lui-même branche sa fonction avec `veka_ui::set_share`.
