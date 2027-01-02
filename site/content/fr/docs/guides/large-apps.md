---
title: Grosses apps
summary: Ce que Veka réévalue, remet en page et redessine, et comment garder rapides les longues listes et les grandes fenêtres.
order: 150
---
Quand quelque chose change, Veka refait le moins de travail possible : il réévalue les vues dont l'état a changé, remet en page ce qui a pu bouger et dessine ce qui se voit. La plupart des apps n'ont besoin de rien de plus. Cette page dit comment l'aider pour un écran de milliers de vues.

## Longues listes

Une `VStack` construit toutes ses lignes d'un coup, même dans une `ScrollView`. À partir de quelques centaines de lignes, utilisez `LazyVStack` ou `List` : elles ne construisent que les lignes proches de ce qui se voit.

## Les lignes qui ne changent pas

Une vue réévaluée refait ses enfants. En `.vk`, une vue qui reçoit les mêmes valeurs qu'avant est gardée telle quelle : mettez chaque ligne dans sa propre `view`. En Rust, `component_with(props, render)` fait la même chose : la fonction n'est rappelée que si `props` change.

```rust tab
use veka::prelude::*;

fn row(number: &usize) -> Element {
    Text(format!("Ligne {number}")).padding(8)
}

fn rows() -> impl View {
    component(|| {
        let count = State::new(0);
        VStack![
            Button(format!("Compteur : {}", count.get()), move || count.update(|c| *c += 1)),
            List![ForEach(0..1000, |&i| component_with(i, row))],
        ]
    })
}
```

```vk tab
view Row {
    @Param var number = 0
    Text("Ligne \(number)").padding(8)
}

view Rows {
    @State var count = 0

    VStack {
        Button("Compteur : \(count)") { count += 1 }
        List { ForEach(0..<1000) { i in Row(number: i) } }
    }
}
```

- La fonction donnée à `component_with` ne capture rien : tout ce qu'elle montre vient de `props`, de ses propres états, de l'environnement et des modèles `Shared` qu'elle lit.
- En `.vk`, une vue qui reçoit un `$binding` ou un `@Slot`, ou qui appelle une fonction du système comme `readFile`, est toujours réévaluée avec la vue qui la contient.

## Garder un état près de ce qui le montre

Un état réévalue la vue qui le possède. Un champ de recherche dont le texte est un état de toute la fenêtre réévalue toute la fenêtre à chaque touche : mettez l'état dans la plus petite vue qui en a besoin.

## Valeurs de l'environnement

Les vues sous `.environment::<K>(valeur)` sont réévaluées chaque fois que l'est la vue qui l'écrit. Écrivez `same` dans l'`EnvironmentKey` pour les garder quand la valeur n'a pas changé :

```rust
impl EnvironmentKey for Compact {
    type Value = bool;
    fn default_value() -> bool { false }
    fn same(a: &bool, b: &bool) -> bool { a == b }
}
```

## Mesurer

`cargo run --release -p veka --example large_bench` chronomètre un clic, une touche, un défilement et un redimensionnement dans des fenêtres allant jusqu'à 17 000 vues.
