---
title: PDF et impression
summary: ImageRenderer pour obtenir une vue en PDF vectoriel ou en image, et l'impression avec la boîte du système.
order: 109
---
`ImageRenderer` dessine une vue hors de l'écran, comme celui de SwiftUI : en PDF pour « Exporter en PDF », ou en pixels. `print` l'imprime avec la boîte d'impression du système.

```rust tab
use veka::prelude::*;

fn facture() -> Element {
    VStack![
        Text("Facture n° 42").font(Font::Title),
        Text("Total : 120 €"),
    ]
    .padding(24.0)
}

fn main() {
    App::new()
        .window("Factures", || {
            VStack![
                Button("Exporter en PDF", || {
                    let pdf = ImageRenderer::new(facture()).pdf();
                    let _ = std::fs::write("facture.pdf", pdf);
                }),
                Button("Imprimer…", || {
                    let _ = veka::print(facture(), PrintOptions::default());
                }),
            ]
        })
        .run()
        .unwrap();
}
```

```c tab
#include <stdio.h>
#include "veka.h"

static VekaElement *facture(void) {
    VekaElement *lignes[] = {
        veka_text("Facture n° 42"),
        veka_text("Total : 120 €"),
    };
    return veka_padding(veka_vstack(8, lignes, 2), 24);
}

int main(void) {
    size_t taille = 0;
    const uint8_t *pdf = veka_pdf(facture(), 0, 0, &taille);
    FILE *f = fopen("facture.pdf", "wb");
    if (f != NULL && pdf != NULL) {
        fwrite(pdf, 1, taille, f);
        fclose(f);
    }
    return veka_print(facture(), "Facture", 0, 0, 36) < 0;
}
```

## Le PDF

- `ImageRenderer::new(vue).pdf()` donne un PDF d'une page, à la taille idéale de la vue. `.proposed_size(Some(400.0), None)` lui propose une largeur.
- `.pdf_pages(PaperSize::A4, 36.0)` met la vue à la largeur d'une page (moins les marges) et la coupe en autant de pages que sa hauteur demande. `PaperSize::LETTER` donne le format américain.
- Le PDF est vectoriel : les formes, les tracés, les dégradés linéaires et radiaux restent nets à tous les zooms. Le texte est écrit avec le contour de ses lettres : il est net et identique partout, mais on ne peut pas le sélectionner. Les images sont gardées avec leur transparence.
- Les flous et le verre ne peuvent pas lire ce qui est derrière eux dans un PDF : ils deviennent leur teinte.
- `.rgba()` donne l'image en pixels (avec `.scale(2.0)` pour un écran Retina). Il faut un GPU, même logiciel.

## Imprimer

`veka::print(vue, PrintOptions { job_name, paper, margin })` ouvre la boîte d'impression du système et imprime la vue sur autant de pages qu'il faut. Il rend `Ok(false)` si l'utilisateur annule.

- Sur macOS, les pages partent à l'imprimante en PDF vectoriel. La boîte d'impression propose aussi « Enregistrer au format PDF ».
- Sous Windows, chaque page est dessinée à la résolution de l'imprimante (600 dpi au plus).
- En C : `veka_pdf`, `veka_pdf_pages` et `veka_print`.
