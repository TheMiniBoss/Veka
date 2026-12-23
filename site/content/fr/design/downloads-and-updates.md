---
title: Téléchargements et mises à jour
summary: Aidez la personne à choisir un fichier et à reprendre son parcours après un échec.
order: 77
group: design-patterns
guidelines: downloads-and-updates
---
Un téléchargement engage la personne à ouvrir un fichier sur sa machine. Elle doit pouvoir vérifier sa version, sa compatibilité et sa taille avant de le récupérer.

## Présentez les versions disponibles

Indiquez le canal de publication, la date et les changements importants. Présentez d'abord la version stable lorsqu'elle existe. Si la seule version disponible est une version de test, donnez-lui son nom et précisez à qui elle s'adresse.

Affichez les systèmes pour lesquels des fichiers sont publiés. Si plusieurs architectures sont disponibles pour un même système, nommez-les près de l'action. Laissez la personne changer de système pour préparer une installation sur une autre machine.

## Donnez un nom précis à chaque action

« Windows (installateur) » permet de reconnaître le fichier attendu. Placez la taille et le nom du fichier près du lien. Gardez les notes de version et la somme de contrôle à portée de main. Dans une fenêtre Veka, un `Picker` peut servir à choisir le système, tandis que le bouton principal lance le téléchargement du fichier choisi.

## Aidez à reprendre après un échec

Distinguez une version indisponible d'une liste que l'application n'a pas réussi à lire. Proposez « Réessayer » après une erreur de chargement et gardez le choix du système. Lorsqu'une page de versions est accessible directement, laissez son lien visible pendant le chargement.

Avant une mise à jour qui ferme l'application, indiquez quand elle va redémarrer et donnez à la personne le temps d'enregistrer son travail. Après le redémarrage, rendez la nouvelle version consultable depuis l'application.

## Gardez plusieurs versions côte à côte

Quand une application installe les versions d'un outil, comme Veka installe Veka Editor, montrez la version avec laquelle chaque projet s'ouvre et laissez la personne en choisir une autre. Si cette version a été supprimée, dites-le sur la ligne du projet et ouvrez-le avec la plus récente.

Préparez une nouvelle version à part et n'affichez-la qu'une fois complète. Après un téléchargement raté, les autres versions restent utilisables et « Réessayer » reprend. La suppression d'une version demande confirmation, avec « Annuler », et dit ce que deviennent les projets qui l'utilisent.

Quand une application ne peut rien faire sans un téléchargement, comme Veka sans éditeur, lancez-le dès la première ouverture, montrez sa progression et ce qu'il est, et proposez de réessayer. Ne retéléchargez pas ce que la personne a retiré volontairement.

## Installer depuis une bibliothèque

Un plugin exécute du code natif avec tous les droits de la personne. Nommez-le, dites qu'il exécute du code sur son ordinateur et laissez la possibilité d'annuler. Un contenu qui ne fait que décrire des vues, comme un module Veka, s'installe sans cette question : ses permissions sont demandées quand un projet commence à l'utiliser.

Un lien reçu depuis un site ouvre la page du paquet dans l'application, avec son nom, son auteur et son type. C'est la personne qui choisit « Installer ».

La page [Téléchargements](@/downloads/_index.md) applique ces principes à Veka. Pour les messages d'erreur et les confirmations dans une fenêtre, consultez [Formulaires et retours](@/design/forms-and-feedback.md).
