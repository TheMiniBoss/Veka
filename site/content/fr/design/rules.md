---
title: Règles des Veka Guidelines
summary: Toutes les règles VG, avec leur identifiant et leur niveau, à citer dans une revue de design.
order: 95
group: design-principles
---
Chaque règle des Veka Guidelines a un identifiant permanent (`VG-BUTTON-03`) et un niveau. Citez l’identifiant dans une revue de design : l’auteur retrouve la même décision même si une page change.

- **Obligatoire** : une exigence pour un design conforme. Une alerte destructive sans moyen d’annuler ne respecte pas VG-ALERT-02.
- **Recommandée** : le choix habituel. Un schéma dessiné à une échelle fixe peut utiliser des distances exactes au lieu des jetons d’espacement.

Le vérificateur de design (`veka check --design`, l’éditeur et l’outil MCP `check_vk`) signale automatiquement une partie de ces règles. Une IA les lit avec le serveur MCP (`list_guidelines`, `get_guideline`) ou dans [`llms.txt`](https://theminiboss.github.io/Veka/llms.txt).

<!-- rules: all -->
