//! The Rust example of the site's guide "PDF et impression" builds; its PDF is made.
#![cfg(feature = "app")]

use veka::prelude::*;

fn facture() -> Element {
    VStack![Text("Facture n° 42").font(Font::Title), Text("Total : 120 €"),].padding(24.0)
}

#[allow(dead_code)]
fn main_of_the_guide() {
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

#[test]
fn the_invoice_becomes_a_pdf() {
    let pdf = ImageRenderer::new(facture()).pdf();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    let pages = ImageRenderer::new(facture()).pdf_pages(PaperSize::LETTER, 36.0);
    assert!(String::from_utf8_lossy(&pages).contains("/MediaBox [0 0 612 792]"));
}
