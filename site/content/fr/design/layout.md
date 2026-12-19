---
title: Mise en page
summary: Piles, espacements et marges : comment organiser un écran.
order: 60
group: design-principles
guidelines: layout
---
Veka organise les vues avec des **piles** : `VStack` (verticale), `HStack` (horizontale) et `ZStack` (en couches). On compose un écran en imbriquant des piles, comme avec SwiftUI.

## Espacement

L'espacement par défaut entre les enfants d'une pile est de **8 points**. On le règle avec `spacing`.

```vk
VStack(spacing: 16) {
    Text("Titre").font(.title)
    Text("Texte courant")
}
.padding(24)
```

Choisissez peu de valeurs et réutilisez-les. Une échelle simple tient en cinq pas :

| Pas | Valeur | Usage |
|---|---|---|
| petit | 4 pt | entre une icône et son libellé |
| normal | 8 pt | entre deux éléments liés (le défaut) |
| moyen | 12 à 16 pt | entre deux groupes d'un même bloc |
| grand | 24 pt | la marge intérieure d'une fenêtre ou d'une carte |
| très grand | 32 pt et plus | entre deux sections |

## Marges

`.padding(24)` ajoute la même marge de tous côtés, `.padding(horizontal: 15, vertical: 12)` règle les deux axes. Gardez la même marge de fenêtre partout dans l'application.

## Alignement

Les piles alignent leurs enfants (`.leading`, `.center`, `.trailing`). Alignez à gauche le texte long et les formulaires, centrez ce qui est seul et symétrique (un état vide, une boîte de dialogue courte).

```vk
VStack(alignment: .leading, spacing: 6) {
    Text("Nom").font(.headline)
    Text("Le nom du projet").font(.footnote)
}
```

## Regrouper

Rapprochez ce qui va ensemble et éloignez ce qui est distinct : l'espace est le meilleur séparateur. Si cela ne suffit pas, un `Divider()` trace un filet (jeton `Separator`).

## Coins arrondis

Les rayons de coins se choisissent en famille : un petit rayon (8 à 12 pt) pour les contrôles, un rayon moyen (16 à 24 pt) pour les cartes et les panneaux. Un élément à l'intérieur d'un autre prend un rayon un peu plus petit que son conteneur, pour que les courbes restent parallèles. Le rayon par défaut d'Abstract Waves est de 16 pt.

## Fenêtres redimensionnables

Une fenêtre se redimensionne : évitez les tailles fixes pour le contenu qui doit s'adapter, et utilisez des espaceurs (`Spacer`) et des tailles minimales. Pour une liste très longue, prenez une vue paresseuse (`LazyStack`) afin de ne dessiner que ce qui est visible.
