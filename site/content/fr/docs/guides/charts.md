---
title: Graphiques
summary: Comme Swift Charts, un graphique est fait de marques (barres, lignes, points, parts) avec ses axes, sa légende et la sélection.
order: 116
---
Un `Chart` reçoit des marques. Chaque marque dit où elle se place : une catégorie, un nombre ou une date sur chaque axe. Les échelles, les graduations et la légende se calculent seules.

| Marque | Dessine |
| --- | --- |
| `BarMark` | une barre ; couchée si `y` est une catégorie |
| `LineMark` | un point d'une ligne |
| `AreaMark` | un point d'une surface remplie |
| `PointMark` | un point |
| `RectangleMark` | une case (carte de chaleur) |
| `RuleMarkY`, `RuleMarkX` | un trait à travers le graphique (un objectif, une moyenne) |
| `SectorMark` | une part de camembert ; `.inner_radius(0.6)` en fait un anneau |

`.foreground_style_by` colore par série et remplit la légende. Les barres et les surfaces d'une même place s'empilent ; `.position_by` met les barres côte à côte. `.annotation` écrit un texte sur la marque.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Ventes", || {
            let sales = [("Mai", "Paris", 12.0), ("Mai", "Lyon", 8.0), ("Juin", "Paris", 15.0)];
            Chart(
                sales
                    .map(|(month, city, total)| BarMark(month, total).foreground_style_by(city))
                    .into_iter()
                    .chain([RuleMarkY(18.0).annotation("objectif")]),
            )
            .chart_y_scale(0.0, 30.0)
            .into_element()
            .padding(16)
        })
        .run()
        .unwrap();
}
```

```c tab
#include <veka.h>

VekaElement *sales_chart(void) {
    VekaMark marks[3] = {0};
    marks[0].kind = VEKA_MARK_KIND_BAR;
    marks[0].x_name = "Mai";
    marks[0].y = 12.0;
    marks[0].series = "Paris";
    marks[1].kind = VEKA_MARK_KIND_BAR;
    marks[1].x_name = "Juin";
    marks[1].y = 15.0;
    marks[1].series = "Paris";
    marks[2].kind = VEKA_MARK_KIND_RULE_Y;
    marks[2].y = 18.0;
    marks[2].annotation = "objectif";
    return veka_marks_chart(marks, 3, NULL);
}
```

```vk
view Main {
    @State var mois = ""
    Chart(xSelection: $mois, min: 0, max: 30) {
        ForEach(["Mai", "Juin"]) { m in
            BarMark(x: m, y: 12, series: "Paris")
            BarMark(x: m, y: 8, series: "Lyon")
        }
        RuleMark(y: 25, annotation: "objectif")
    }
}
```

## Axes et échelles

`.chart_x_scale(bas, haut)` et `.chart_y_scale(bas, haut)` fixent les bouts d'un axe ; `.chart_x_axis(false)`, `.chart_y_axis(false)`, `.chart_grid(false)` et `.chart_legend(false)` cachent le reste. Les dates (`Date`, `DateTime`, ou `"2026-05-01"` en `.vk`) sont graduées en heures, jours, mois ou années selon l'étendue.

## Sélection

`.chart_x_selection(&state)` (`xSelection: $mois` en `.vk`) donne la valeur sous le pointeur, met sa barre en avant et affiche les valeurs dans une bulle.

## La courbe simple

`Chart([16.1, 16.9, 33.0]).area(true)` et `Chart(values: temps)` marchent comme avant, pour une courbe rapide.
