---
title: Navigation et panneaux
summary: Choisissez entre un lien, un contrôle segmenté et un panneau, puis préservez les repères pendant le parcours.
order: 73
group: design-patterns
guidelines: navigation-and-panels
---
Une personne doit pouvoir prévoir où une action va la mener. Placez les destinations principales dans une navigation stable et indiquez la page ouverte. Gardez les actions propres à cette page près du contenu qu'elles modifient.

## Donnez un rôle à chaque contrôle

Utilisez un lien pour ouvrir une destination. Utilisez un bouton pour lancer une action, comme copier un exemple ou ouvrir la recherche. Un `Picker` segmenté convient à quelques choix exclusifs, comme le système d'un installateur. La sélection filtre la liste sur place.

Utilisez des onglets quand chaque choix montre son propre panneau, par exemple les versions Rust, C et .vk du même exemple. Gardez le libellé et l'état sélectionné perceptibles à la souris, au clavier et avec un lecteur d'écran.

## Gardez le point de départ à portée

Un popover prolonge une action près du contrôle qui l'a ouvert. Une feuille modale convient à une tâche qui demande toute l'attention, comme une recherche dans le site. À l'ouverture, placez le focus dans le panneau, sur le champ si la saisie est l'action attendue. À la fermeture, rendez-le au contrôle de départ ou à la destination que la personne a choisie.

Gardez l'action de fermeture visible et proposez Échap. Respectez le réglage de réduction des animations. Le panneau, son contenu et son état doivent être compréhensibles dès l'ouverture.

## Réservez le matériau aux interactions

Laissez une surface calme derrière le texte et les longues listes. Utilisez Abstract Waves sur les contrôles manipulés et les panneaux qui passent au premier plan. Une section se repère aussi par son titre, sa position et ses espaces.

Sur le site Veka, ouvrez la recherche au clavier, changez de filtre et fermez le panneau avec Échap. Dans la [page Téléchargements](@/downloads/_index.md), changez de système et vérifiez que le choix reste perceptible si le navigateur présente les contrôles dans des couleurs forcées. Pour établir les autres repères, voir [Accessibilité](@/design/accessibility.md).
