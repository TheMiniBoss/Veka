---
title: Traiter un avertissement de signature
summary: Identifiez l'avertissement du système avant d'autoriser l'ouverture de Veka.
order: 20
---
Comparez le nom du fichier téléchargé à celui de la version choisie dans [Téléchargements](@/downloads/_index.md). Les distributions de Veka sont actuellement publiées sans signature d'éditeur reconnue ou sans notarisation. Le système peut demander une confirmation.

## Windows affiche « Windows a protégé votre ordinateur »

Si vous avez téléchargé l'installateur depuis les Releases officielles, ouvrez **Informations complémentaires**, puis choisissez **Exécuter quand même** si Windows propose cette option. Sur un poste administré, la politique locale peut empêcher cette autorisation.

## macOS ne peut pas vérifier le développeur

Glissez `VekaEditor.app` dans Applications avant de l'ouvrir. Sur les versions qui le proposent, choisissez **Ouvrir** dans le menu contextuel du Finder. Si macOS renvoie vers **Confidentialité et sécurité**, cherchez **Ouvrir quand même** après la première tentative. L'autorisation porte sur cette application.

Un message qui dit que l'application est endommagée peut demander de télécharger de nouveau le fichier. Si le système signale un logiciel malveillant, interrompez l'installation.

Quand l'application s'ouvre mais que le fichier ou la vue échoue, [lisez le diagnostic de Veka](@/docs/troubleshooting/common-errors.md).
