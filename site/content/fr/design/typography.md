---
title: Typographie
summary: Les onze styles de texte de Veka, leurs tailles et quand les utiliser.
order: 30
group: design-principles
guidelines: typography, writing
---
Veka propose onze **styles de texte sémantiques**. On choisit un style pour ce qu'il signifie (un titre, une légende) et non pour sa taille : si les tailles évoluent, l'application suit.

## Les styles

| Style | Taille | Graisse | Usage |
|---|---|---|---|
| `largeTitle` | 34 pt | normale | le titre d'un écran entier |
| `title` | 28 pt | normale | le titre d'une page |
| `title2` | 22 pt | normale | un titre de section |
| `title3` | 20 pt | normale | un sous-titre |
| `headline` | 17 pt | semi-grasse | l'intitulé d'un élément |
| `body` | 17 pt | normale | le texte courant |
| `callout` | 16 pt | normale | une remarque mise en avant |
| `subheadline` | 15 pt | normale | un texte d'appui sous un titre |
| `footnote` | 13 pt | normale | une note |
| `caption` | 12 pt | normale | une légende |
| `caption2` | 11 pt | normale | la plus petite légende |

```vk
VStack(alignment: .leading, spacing: 6) {
    Text("Projets").font(.title)
    Text("Vos créations récentes").font(.subheadline)
}
```

Le texte sans style prend `body`. On peut aussi donner une taille et une graisse libres (`Font::System { size, weight }` en Rust), mais cela doit rester l'exception.

## Bonnes pratiques

- **Trois niveaux suffisent** dans un écran : un titre, un texte courant, une légende. Au-delà, la hiérarchie devient bruyante.
- **La graisse sert à distinguer**, pas à décorer. `headline` est le seul style gras par défaut.
- **Hiérarchisez avec l'opacité**, pas avec une couleur de plus : une légende en `.secondary` du jeton `Foreground` reste lisible dans les deux modes (voir [Couleurs](@/design/color.md)).
- **N'écrivez pas en majuscules** de longues phrases ; elles se lisent moins bien.
- **Alignez à gauche** (`.leading`) le texte long. Le centrage convient aux titres courts.

## La police

Veka embarque sa propre police pour garder le même rendu sur Windows et sur macOS. Les tailles ci-dessus sont en points, comme le reste de la mise en page.
