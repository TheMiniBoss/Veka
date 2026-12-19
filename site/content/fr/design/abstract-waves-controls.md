---
title: Composants Abstract Waves
summary: Retrouvez les boutons, menus, champs et panneaux Abstract Waves dans leurs états courants.
order: 72
group: design-components
guidelines: abstract-waves-controls
---
## Actions et réglages

<div class="waves-gallery">
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/button-light.webp" width="768" height="456" loading="lazy" alt="Trois boutons. Continuer est neutre, Enregistrer est coloré, En savoir plus est en texte seul.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/button-dark.webp" width="768" height="456" loading="lazy" alt="Trois boutons. Continuer est neutre, Enregistrer est coloré, En savoir plus est en texte seul.">
    <figcaption><strong>Boutons</strong>Standard, principal et texte seul.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/toggle-light.webp" width="768" height="456" loading="lazy" alt="L’état mixte a un tiret et un bouton centré entre les deux positions.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/toggle-dark.webp" width="768" height="456" loading="lazy" alt="L’état mixte a un tiret et un bouton centré entre les deux positions.">
    <figcaption><strong>Interrupteurs</strong>Désactivé, activé et mixte.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/slider-stepper-light.webp" width="768" height="456" loading="lazy" alt="Un curseur partiellement rempli et un pas à pas avec les boutons moins et plus.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/slider-stepper-dark.webp" width="768" height="456" loading="lazy" alt="Un curseur partiellement rempli et un pas à pas avec les boutons moins et plus.">
    <figcaption><strong>Curseur et pas à pas</strong>Ajustement continu ou par valeurs entières.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/segmented-picker-light.webp" width="768" height="456" loading="lazy" alt="Quatre segments de Jour à Année. Semaine est sélectionné.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/segmented-picker-dark.webp" width="768" height="456" loading="lazy" alt="Quatre segments de Jour à Année. Semaine est sélectionné.">
    <figcaption><strong>Sélecteur segmenté</strong>Une option visible parmi quelques choix.</figcaption>
  </figure>
</div>

Ces aperçus sont rendus par Veka. Utilisez le bouton de thème du site pour comparer les états en clair et en sombre.

Un `Button` principal peut porter le spectre du thème. Les contrôles de réglage restent plats au repos. Pendant la manipulation, le curseur du `Slider`, la moitié active du `Stepper` ou le segment du `Picker` prend du relief. Le `Toggle` peut aussi indiquer un état mixte pour une sélection dont les valeurs diffèrent. Activez cet état avec `.toggle_mixed(true)` en Rust ou `veka_toggle_mixed` en C.

## Menus et aide contextuelle

Le `Picker` en mode menu, `Menu`, le menu contextuel et `.popover` font grandir la matière vers le panneau. L’infobulle (`.help`) apparaît près du pointeur après un délai. Les aperçus montrent les panneaux ouverts.

<div class="waves-gallery">
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/menu-picker-light.webp" width="768" height="516" loading="lazy" alt="Une liste de trois tailles avec la taille moyenne sélectionnée.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/menu-picker-dark.webp" width="768" height="516" loading="lazy" alt="Une liste de trois tailles avec la taille moyenne sélectionnée.">
    <figcaption><strong>Sélecteur en menu</strong>La valeur choisie est cochée dans la liste.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/menu-light.webp" width="768" height="516" loading="lazy" alt="Un menu ouvert avec un sous-menu de partage.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/menu-dark.webp" width="768" height="516" loading="lazy" alt="Un menu ouvert avec un sous-menu de partage.">
    <figcaption><strong>Menu d’actions</strong>Les filets séparent les groupes d’actions.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/context-menu-light.webp" width="768" height="516" loading="lazy" alt="Un menu Copier, Coller et Informations au-dessus d’une carte.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/context-menu-dark.webp" width="768" height="516" loading="lazy" alt="Un menu Copier, Coller et Informations au-dessus d’une carte.">
    <figcaption><strong>Menu contextuel</strong>La surface apparaît au point du clic droit.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/popover-light.webp" width="768" height="516" loading="lazy" alt="Une bulle d’aperçu avec le bouton Fermer.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/popover-dark.webp" width="768" height="516" loading="lazy" alt="Une bulle d’aperçu avec le bouton Fermer.">
    <figcaption><strong>Bulle de détails</strong>Un panneau lié au bouton qui l’ouvre.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/tooltip-light.webp" width="768" height="516" loading="lazy" alt="Un bouton Options avec l’infobulle Ouvrir les options.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/tooltip-dark.webp" width="768" height="516" loading="lazy" alt="Un bouton Options avec l’infobulle Ouvrir les options.">
    <figcaption><strong>Infobulle</strong>Une aide courte qui apparaît au survol.</figcaption>
  </figure>
</div>

## Saisie et panneaux

Au repos, `TextField`, `SecureField` et `TextEditor` gardent une surface calme. Le focus ajoute un anneau coloré. `TabView` utilise une sélection segmentée. Le `ColorPicker` ouvre sa palette depuis la pastille, la barre de défilement prend du relief pendant le glissement, et `.sheet` atténue la fenêtre.

<div class="waves-gallery">
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/fields-light.webp" width="768" height="496" loading="lazy" alt="Un anneau coloré entoure le nom. Le mot de passe est masqué et l’éditeur affiche deux lignes.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/fields-dark.webp" width="768" height="496" loading="lazy" alt="Un anneau coloré entoure le nom. Le mot de passe est masqué et l’éditeur affiche deux lignes.">
    <figcaption><strong>Champs et éditeur de texte</strong>Le premier champ a le focus. Le mot de passe reste masqué.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/tabs-light.webp" width="768" height="496" loading="lazy" alt="Trois onglets avec Général sélectionné.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/tabs-dark.webp" width="768" height="496" loading="lazy" alt="Trois onglets avec Général sélectionné.">
    <figcaption><strong>Onglets</strong>Les onglets sont centrés au-dessus du contenu.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/scroll-bar-light.webp" width="768" height="496" loading="lazy" alt="Une liste défilée avec la poignée agrandie à droite.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/scroll-bar-dark.webp" width="768" height="496" loading="lazy" alt="Une liste défilée avec la poignée agrandie à droite.">
    <figcaption><strong>Barre de défilement</strong>La poignée est saisie et déplacée.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/sheet-light.webp" width="768" height="496" loading="lazy" alt="Une feuille Réglages ouverte avec le bouton Terminé.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/sheet-dark.webp" width="768" height="496" loading="lazy" alt="Une feuille Réglages ouverte avec le bouton Terminé.">
    <figcaption><strong>Feuille de réglages</strong>La feuille s’ouvre au-dessus de la fenêtre atténuée.</figcaption>
  </figure>
  <figure class="waves-specimen">
    <img class="waves-light" src="../../assets/img/abstract-waves/color-picker-light.webp" width="768" height="680" loading="lazy" alt="Un panneau de réglage de la teinte avec curseurs, champs et pastilles colorées.">
    <img class="waves-dark" src="../../assets/img/abstract-waves/color-picker-dark.webp" width="768" height="680" loading="lazy" alt="Un panneau de réglage de la teinte avec curseurs, champs et pastilles colorées.">
    <figcaption><strong>Sélecteur de couleur</strong>La pastille ouvre un panneau de réglages et de couleurs prédéfinies.</figcaption>
  </figure>
</div>

## Essayer les composants

Sur ce site, essayez le compteur de l’[accueil](@/_index.md), le filtre de la [page Téléchargements](@/downloads/_index.md) ou la recherche avec la touche `/`. Avec WebGPU, Veka dessine les contrôles de ces parcours. Le navigateur gère les libellés, la saisie et le clavier.

Pour manipuler chaque contrôle dans une fenêtre sur Windows ou macOS, lancez l'**Abstract Waves Studio** depuis la racine du dépôt : il réunit le Design Lab et les réglages de la matière.

```sh
cargo run --example abstract_waves_studio
```

L’apparence Abstract Waves est activée par défaut. Pour comparer une partie de l’interface avec les contrôles classiques, appliquez `.controlStyle(.classic)` en `.vk` ou passez `ControlStyle::Classic` à `.control_style()` en Rust. Vous pouvez aussi changer d’apparence dans le studio, voir chaque contrôle en grand ou dans un écran d’exemple, et l’adapter avec `ControlTuning` (clarté, relief, arrondi, rebond).

Pour choisir un fond qui garde les contrôles lisibles, reportez-vous aux [guidelines sur les matériaux](@/design/materials.md). Pour organiser la saisie et ses états, poursuivez avec [Formulaires et retours](@/design/forms-and-feedback.md).
