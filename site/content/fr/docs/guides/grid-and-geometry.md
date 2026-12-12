---
title: Grilles, géométrie et layouts
summary: Aligner des colonnes, poser des textes sur une même ligne de base, lire la taille donnée à une vue et écrire son propre layout.
order: 97
---
Veka reprend les outils de mise en page avancés de SwiftUI : `Grid` aligne des cellules en colonnes, les piles alignent les textes sur leur ligne de base, `.alignment_guide` déplace le point d'alignement d'une vue, `GeometryReader` construit son contenu selon la place reçue, et le trait `Layout` permet d'écrire son propre conteneur.

Cet exemple montre un formulaire en grille, deux textes de tailles différentes sur une même ligne de base et une barre qui prend la moitié de la largeur disponible.

```rust tab
use veka::prelude::*;

fn reglages() -> impl View {
    let ligne = |nom: &str, valeur: Element| {
        GridRow(vec![Text(nom.to_string()).grid_column_alignment(Alignment::Trailing), valeur])
    };
    VStack![alignment: Alignment::Leading, spacing: 12;
        GridWith(Alignment2D::LEADING, 12.0, 8.0, vec![
            ligne("Nom", Text("Veka")),
            ligne("Version", Text("0.38")),
            Divider(),
            ligne("Licence", Text("MIT")),
        ]),
        HStack![alignment: Alignment::FirstTextBaseline, spacing: 8;
            Text("Petit").font(Font::Caption),
            Text("Grand").font(Font::LargeTitle),
        ],
        GeometryReader(|proxy| {
            Capsule().fill(Color::Blue).frame(proxy.size().width / 2.0, 8)
        })
        .frame_height(8),
    ]
    .padding(16)
}
```

```vk tab
view Reglages {
    VStack(alignment: .leading, spacing: 12) {
        Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 8) {
            GridRow {
                Text("Nom").gridColumnAlignment(.trailing)
                Text("Veka")
            }
            GridRow {
                Text("Version")
                Text("0.38")
            }
            Divider()
            GridRow {
                Text("Licence")
                Text("MIT")
            }
        }
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text("Petit").font(.caption)
            Text("Grand").font(.largeTitle)
        }
        GeometryReader { proxy in
            Capsule()
                .fill(.blue)
                .frame(width: proxy.size.width / 2, height: 8)
        }
        .frame(height: 8)
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static VekaElement *barre(const VekaGeometryProxy *proxy, void *user) {
    (void)user;
    VekaSize taille = veka_geometry_size(proxy);
    return veka_frame(veka_fill(veka_capsule(), veka_rgb(0.0f, 0.48f, 1.0f)), taille.width / 2, 8);
}

static VekaElement *ligne(const char *nom, const char *valeur) {
    VekaElement *cellules[] = {
        veka_grid_column_alignment(veka_text(nom), VEKA_ALIGNMENT_TRAILING),
        veka_text(valeur),
    };
    return veka_grid_row(cellules, 2);
}

static VekaElement *reglages(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *lignes[] = {ligne("Nom", "Veka"), ligne("Version", "0.38"), ligne("Licence", "MIT")};
    VekaElement *textes[] = {
        veka_font(veka_text("Petit"), VEKA_FONT_CAPTION),
        veka_font(veka_text("Grand"), VEKA_FONT_LARGE_TITLE),
    };
    VekaElement *vues[] = {
        veka_grid(VEKA_ALIGNMENT2D_LEADING, 12, 8, lignes, 3),
        veka_hstack_vertical(8, VEKA_VERTICAL_ALIGNMENT_FIRST_TEXT_BASELINE, textes, 2),
        veka_frame(veka_geometry_reader(barre, NULL), -1, 8),
    };
    return veka_padding(veka_vstack_aligned(12, VEKA_ALIGNMENT_LEADING, vues, 3), 16);
}
```

## Les grilles

- `Grid` (`GridWith` pour choisir l'alignement et les espacements) prend des `GridRow`. Chaque colonne prend la largeur de sa cellule la plus large, et chaque ligne la hauteur de sa cellule la plus haute.
- Une vue placée directement dans la grille, hors d'une `GridRow`, occupe toute la largeur sans dimensionner les colonnes : c'est la place d'un `Divider`.
- `.grid_cell_columns(2)` étale une cellule sur deux colonnes, `.grid_column_alignment(.trailing)` aligne toute sa colonne, `.grid_cell_anchor(…)` place la cellule autrement que la grille, et `.grid_cell_unsized_axes(…)` l'empêche de dimensionner sa colonne ou sa ligne.
- `GridRow(alignment: .bottom)` aligne verticalement les cellules d'une ligne. Hors d'une grille, une `GridRow` se comporte comme une `HStack`.

## Lignes de base et guides d'alignement

- `HStack(alignment: .firstTextBaseline)` pose la première ligne de texte de chaque vue sur la même ligne, quelle que soit la taille de la police. `.lastTextBaseline` fait de même avec la dernière ligne. En C, `veka_hstack_vertical` choisit cet alignement.
- `.horizontal_alignment_guide(Alignment::Leading, |d| d.width / 4.0)` déplace le point par lequel une vue est alignée dans sa pile. La fonction reçoit les dimensions de la vue et ses lignes de base. En `.vk`, `.alignmentGuide(.leading, value: 20)` donne une valeur fixe. En C, `veka_horizontal_alignment_guide` et `veka_vertical_alignment_guide` prennent une fonction.

## Lire la géométrie

`GeometryReader` prend toute la place proposée et construit son contenu pendant le layout, avec un `GeometryProxy` : `proxy.size()` donne sa taille, et `proxy.frame(space)` son cadre dans la fenêtre (`Global`), dans son propre repère (`Local`) ou dans une vue marquée par `.coordinate_space("nom")`. En `.vk`, le proxy donne `proxy.size.width`, `proxy.frame.minX` ou `proxy.named.nom.minY`. En C, ce sont `veka_geometry_size` et `veka_geometry_frame`.

## Écrire son layout

Le trait `Layout` a deux méthodes, comme dans SwiftUI : `size_that_fits` mesure les sous-vues et donne la taille du conteneur, et `place_subviews` place chaque sous-vue. Un cache garde les mesures entre les appels, et `.layout_value::<K>(…)` laisse une vue donner une valeur à son layout. `AnyLayout` choisit le layout au moment de l'exécution : passer d'une `HStack` à une `VStack` garde les sous-vues et leur état, et les anime vers leur nouvelle place. En C, `veka_custom_layout` prend deux fonctions, et `veka_any_layout` choisit le type de pile.
