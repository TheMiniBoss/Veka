---
title: Mouvement
summary: Les ressorts, les durées et les transitions d'Anima, et quand animer.
order: 50
group: design-principles
guidelines: motion
---
Le mouvement de Veka vient d'**Anima**. Il sert à expliquer un changement : une chose qui apparaît, qui bouge, qui change d'état.

## Quand animer

- **Un changement d'état** que l'utilisateur vient de provoquer (un panneau qui s'ouvre, un interrupteur qui bascule).
- **Un déplacement** : un élément qui passe d'un endroit à un autre garde son identité grâce à `matchedGeometryEffect`.
- **Une apparition ou une disparition** (une transition), plutôt qu'un clignotement brusque.

N'animez pas ce qui se répète sans raison (une boucle permanente attire l'œil sans rien dire) ni ce que l'utilisateur doit lire pendant que cela bouge.

## Les ressorts

Un ressort donne un mouvement naturel : il part vite et se pose. Il se règle avec une **réponse** (la période, en secondes) et un **amortissement** (1 : aucun rebond).

| Animation | Réponse | Amortissement | Effet |
|---|---|---|---|
| `.smooth` | 0,5 s | 1,0 | sans rebond : le choix par défaut |
| `.snappy` | 0,5 s | 0,85 | un léger rebond |
| `.bouncy` | 0,5 s | 0,7 | un rebond visible |

```vk
Button("Ouvrir") {
    withAnimation(.smooth) {
        ouvert.toggle()
    }
}
```

> [!TIP]
> Commencez toujours par `.smooth`. Le rebond est un assaisonnement : il convient à une action ludique, pas à un panneau de réglages.

## Les courbes et les durées

Quand une durée fixe est préférable (un fondu, une couleur), utilisez une courbe : `.linear`, `.easeIn`, `.easeOut`, `.easeInOut` ou une courbe de Bézier. Pour un fondu ou un changement de couleur, 0,2 à 0,3 seconde est un bon point de départ.

```vk
Text("Légende")
    .opacity(ouvert ? 0.4 : 1)
    .animation(.easeInOut(0.25), ouvert)
```

## Les timelines

Pour un mouvement en plusieurs étapes (une pulsation, une séquence), Anima propose des **timelines** déclarées dans le fichier `.vk` ou en Rust.

## Réduire les animations

Quand l'utilisateur active « Réduire les animations » dans son système, Veka le sait : les déplacements et les changements de taille ne s'animent plus, et les transitions gardent leur fondu. Vous n'avez rien à faire. Si une animation fait partie du sens (un chargement, un enregistrement), `.ignore_reduce_motion()` la maintient pour un sous-arbre : à réserver à ce cas.
