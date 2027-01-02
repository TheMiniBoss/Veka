---
title: Matériaux
summary: Quand et comment utiliser Abstract Waves et le flou, avec les réglages qui comptent.
order: 40
group: design-principles
guidelines: material
---
Un **matériau** est placé derrière une vue et transforme ce qui est dessiné derrière elle. Le matériau de Veka est **Abstract Waves**. À côté, `.backdropBlur` floute simplement ce qui est derrière une vue, et le plugin `veka/glass`, livré avec Veka, apporte le verre liquide et le verre dépoli.

<div class="material-example">
  <figure>
    <img src="../../assets/img/abstract-waves/material-study.webp" width="1160" height="672" alt="Une capsule translucide déforme les lignes diagonales sur un fond bleu-vert.">
    <figcaption><strong>Abstract Waves</strong>Les lignes du fond se déforment à l’intérieur de la capsule.</figcaption>
  </figure>
  <figure>
    <img src="../../assets/img/abstract-waves/material-study-flat.webp" width="1160" height="672" alt="Sur le même fond, la capsule a une teinte uniforme.">
    <figcaption><strong>Transparence réduite</strong>La capsule garde son contour et sa place avec une teinte unie.</figcaption>
  </figure>
</div>

Comparez ces deux états dans la [démonstration Design](@/design/_index.md). Quand une surface contient du texte, vérifiez sa lisibilité avec les deux rendus et sur les fonds réellement utilisés.

## Quand en utiliser un

Un matériau attire l'œil. Réservez-le à ce qui flotte au-dessus du contenu et qui doit se détacher :

- une barre d'outils, un panneau latéral, un panneau d'inspecteur ;
- un contrôle principal (le curseur d'un volume, un bouton d'action) ;
- un élément transitoire (une infobulle, un menu, une notification).

Évitez-le sur un fond de page entier, sur du texte long, ou sur plus de deux ou trois surfaces visibles en même temps.

## Abstract Waves

```vk
Text("Contrôles")
    .padding(15)
    .material(.abstractWaves(cornerRadius: 24))
```

Les réglages qui comptent vraiment, avec leurs valeurs par défaut :

| Réglage | Défaut | À retenir |
|---|---|---|
| `amplitude` | 0,65 | la hauteur des vagues, de 0 à 1 ; baissez-la pour un effet plus calme |
| `intensity` | 1 | le relief de cette surface ; 0,4 à 0,8 pour les petits contrôles |
| `chroma` | `.always` | `.focus` ne colore la surface que lorsqu'elle a le focus ; `.monochrome` ne la colore jamais |
| `palette` | l'accent | `.original`, `.amethyst`, `.ocean`, `.aurora`, `.sunset`, `.silver` |
| `cornerRadius` | 16 | harmonisez-le avec le reste de la fenêtre |
| `interactive` | oui | un appui creuse le champ et envoie une onde |

Tous les réglages sont listés dans la page [Matériaux et Abstract Waves](@/technologies/materials.md).

Consultez le [catalogue des composants Abstract Waves](@/design/abstract-waves-controls.md) pour comparer les états des contrôles en clair et en sombre.

## Le matériau flou

La matière des menus existe aussi pour vos vues, en cinq niveaux, du plus transparent au plus opaque. Ses vagues sont neutres et immobiles : on ne les voit que par la façon dont elles déforment et floutent ce qu'il y a derrière.

```vk
Text("Lecture en cours")
    .padding(15)
    .material(.regular(cornerRadius: 24))
```

| Niveau | Comme dans SwiftUI | Quand l'utiliser |
|---|---|---|
| `.ultraThin` | `.background(.ultraThinMaterial)` | quelques mots sur une image qui doit rester reconnaissable |
| `.thin` | `.background(.thinMaterial)` | un petit contrôle sur une image |
| `.regular` | `.background(.regularMaterial)` | le niveau par défaut |
| `.thick` | `.background(.thickMaterial)` | une image chargée |
| `.ultraThick` | `.background(.ultraThickMaterial)` | un texte plus long |

Le texte dans la couleur principale reste lisible à tous les niveaux, quel que soit le fond.

## Plusieurs surfaces : les groupes

Des surfaces proches peuvent **fusionner** comme des gouttes, avec une seule matière continue :

```vk
HStack(spacing: 10) {
    Panel().material(.abstractWaves(cornerRadius: 24))
    Text("+").frame(44, 44).material(.abstractWaves(shape: .circle))
}
.materialGroup(.abstractWaves(amplitude: 0.65, chroma: .focus), smoothness: 18)
```

Une surface posée sur une autre la réfracte : un curseur dans un panneau, par exemple, reste une surface à part, dessinée au-dessus.

## Lisibilité

> [!IMPORTANT]
> Le texte sur un matériau doit rester lisible quel que soit le fond. Testez-le sur un fond clair, un fond sombre et un fond très chargé, et préférez un `chroma` calme (`.focus` ou `.monochrome`) pour les surfaces qui portent du texte.

## Coût

Chaque surface coûte au plus une capture de l'arrière-plan et deux passes de dessin. Des surfaces éloignées de plus d'environ 115 points partagent la même capture. On peut baisser la qualité d'un sous-arbre avec `.backdropQuality(.low)`.

## Accessibilité

Avec « Réduire les animations », le champ de vagues est figé. Avec « Réduire la transparence », la surface devient un aplat. Votre interface doit rester complète dans ces deux cas : voir [Accessibilité](@/design/accessibility.md).
