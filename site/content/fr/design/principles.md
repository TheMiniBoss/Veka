---
title: Principes
summary: Les huit idées qui guident le design d'une application Veka.
order: 10
group: design-principles
guidelines: principles, platforms
---
Une bonne interface Veka se reconnaît à ce qu'on ne la remarque pas : elle est claire, elle respecte le système et elle bouge pour une raison. Ces huit principes servent de boussole quand une règle ne répond pas à votre question.

## 1. La clarté d'abord

Chaque écran a une chose principale à faire. Donnez-lui la place, la taille et le contraste, et réduisez le reste. Si deux éléments se disputent l'attention, c'est que l'un des deux ne devrait pas être là.

## 2. Le contenu avant le décor

Les matériaux de Veka, comme le verre ou [Abstract Waves](@/design/materials.md), sont faits pour ce qui doit être touché ou lu : une barre d'outils, un panneau, un contrôle. Ils ne servent pas à remplir un fond. Un seul matériau expressif par zone suffit.

## 3. À sa place sur chaque système

Une application Veka suit le système au lieu de le contredire : mode clair ou sombre, couleur d'accentuation, réglages « Réduire les animations » et « Réduire la transparence ». Veka le fait par défaut ; vous n'avez qu'à ne pas l'empêcher.

## 4. Des jetons, pas des valeurs

Écrivez `.Accent` ou `.Foreground`, pas `#007AFF`. Un jeton change avec le thème et le mode clair ou sombre, une valeur fixe non. Voir [Couleurs](@/design/color.md).

## 5. Le mouvement explique

Une animation montre d'où vient une chose et où elle va : un panneau qui s'ouvre, une sélection qui glisse. Si elle ne dit rien, retirez-la. Voir [Mouvement](@/design/motion.md).

## 6. Accessible par défaut

Contraste suffisant, cibles faciles à toucher, usage au clavier, mouvement réductible : ce sont des réglages de base, pas des options à ajouter à la fin. Voir [Accessibilité](@/design/accessibility.md).

## 7. Un réglage au bon moment

Montrez les propriétés d'un objet quand on le choisit, les plus utiles d'abord, et le reste sous « Plus d'options ». Rien ne disparaît : chaque commande garde sa place dans un menu, avec son raccourci.

## 8. Agir sur l'objet lui-même

Un clic sur une carte ou une ligne l'ouvre, sans bouton à côté. Les quelques actions sur l'objet choisi sont près de lui.

> [!TIP]
> Avant de livrer un écran, passez-le en mode sombre, puis activez « Réduire les animations » et « Réduire la transparence » du système. S'il reste lisible et utilisable, vous avez l'essentiel.
