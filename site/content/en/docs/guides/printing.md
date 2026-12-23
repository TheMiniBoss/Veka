---
title: PDF and printing
summary: ImageRenderer to get a view as a vector PDF or as an image, and printing with the system dialog.
order: 109
---
`ImageRenderer` draws a view off screen, like SwiftUI's: as a PDF for "Export to PDF", or as pixels. `print` prints it with the system's print dialog.

```rust tab
use veka::prelude::*;

fn invoice() -> Element {
    VStack![
        Text("Invoice no. 42").font(Font::Title),
        Text("Total: €120"),
    ]
    .padding(24.0)
}

fn main() {
    App::new()
        .window("Invoices", || {
            VStack![
                Button("Export to PDF", || {
                    let pdf = ImageRenderer::new(invoice()).pdf();
                    let _ = std::fs::write("invoice.pdf", pdf);
                }),
                Button("Print…", || {
                    let _ = veka::print(invoice(), PrintOptions::default());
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

static VekaElement *invoice(void) {
    VekaElement *lines[] = {
        veka_text("Invoice no. 42"),
        veka_text("Total: €120"),
    };
    return veka_padding(veka_vstack(8, lines, 2), 24);
}

int main(void) {
    size_t size = 0;
    const uint8_t *pdf = veka_pdf(invoice(), 0, 0, &size);
    FILE *f = fopen("invoice.pdf", "wb");
    if (f != NULL && pdf != NULL) {
        fwrite(pdf, 1, size, f);
        fclose(f);
    }
    return veka_print(invoice(), "Invoice", 0, 0, 36) < 0;
}
```

## The PDF

- `ImageRenderer::new(view).pdf()` gives a one-page PDF, at the view's ideal size. `.proposed_size(Some(400.0), None)` proposes it a width.
- `.pdf_pages(PaperSize::A4, 36.0)` puts the view at the width of a page (minus the margins) and cuts it into as many pages as its height needs. `PaperSize::LETTER` gives the American format.
- The PDF is vector: shapes, paths, linear and radial gradients stay sharp at every zoom. Text is written with the outlines of its letters: it is sharp and identical everywhere, but it cannot be selected. Images are kept with their transparency.
- Blurs and glass cannot read what is behind them in a PDF: they become their tint.
- `.rgba()` gives the image as pixels (with `.scale(2.0)` for a Retina screen). It needs a GPU, even a software one.

## Printing

`veka::print(view, PrintOptions { job_name, paper, margin })` opens the system's print dialog and prints the view on as many pages as needed. It returns `Ok(false)` if the user cancels.

- On macOS, the pages go to the printer as vector PDF. The print dialog also offers "Save as PDF".
- On Windows, each page is drawn at the printer's resolution (600 dpi at most).
- In C: `veka_pdf`, `veka_pdf_pages` and `veka_print`.
