---
title: Accessibilité
summary: Ce que Veka fait déjà pour vous, ce qu'il reste à vérifier, et ce qui n'est pas encore pris en charge.
order: 80
group: design-principles
guidelines: accessibility
---
Une interface accessible est plus facile pour tout le monde. Voici l'état des lieux, avec franchise.

## Ce que Veka fait pour vous

- **Mode clair et sombre** : l'application suit le système, en direct. Utilisez des [jetons](@/design/color.md), et les deux modes fonctionnent.
- **Réduire les animations** : lu depuis Windows et macOS. Les déplacements ne s'animent plus, les transitions gardent leur fondu, les ondes d'[Abstract Waves](@/design/materials.md) sont figées.
- **Réduire la transparence** : les effets d'arrière-plan deviennent des teintes unies.
- **Clavier** : les champs de texte prennent le focus, Tab et Maj+Tab passent d'un élément à l'autre, avec un anneau de focus à la couleur d'accent. `.focusable()` donne le focus à une autre vue, et `.on_submit` réagit à Entrée.

## Ce qu'il vous reste à vérifier

- **Le contraste.** Le texte principal doit rester nettement lisible sur son fond, dans les deux modes. Les niveaux `tertiary` (30 %) et `quaternary` (18 %) sont faits pour des éléments décoratifs, pas pour du texte qu'il faut lire.
- **La couleur seule ne suffit pas.** Un état (erreur, succès, sélection) doit aussi se lire par une forme, une icône ou un texte.
- **La taille des cibles.** Un bouton doit être assez grand pour être touché facilement ; donnez un cadre minimal (`.frame`) aux boutons réduits à une icône.
- **L'ordre du clavier.** Testez l'écran sans souris, de la première à la dernière action.
- **Le texte sur un matériau.** Voir [Matériaux](@/design/materials.md#lisibilite).

## Ce qui n'est pas encore pris en charge

> [!WARNING]
> Aucune prise en charge des **lecteurs d'écran** (Narrator, VoiceOver) n'existe encore dans Veka : les vues ne publient pas leur rôle ni leur libellé au système. D'ici là, une application Veka ne peut pas être annoncée par un lecteur d'écran.

Si l'accessibilité est une exigence de votre projet, dites-le sur la [feuille de route](https://github.com/TheMiniBoss/Veka/blob/main/README.md#feuille-de-route) du dépôt : cela aide à fixer les priorités.
