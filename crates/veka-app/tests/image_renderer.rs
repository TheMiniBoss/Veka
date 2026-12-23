//! `ImageRenderer`: a view drawn off screen as a PDF.

use veka_app::{ImageRenderer, PaperSize};
use veka_ui::prelude::*;

fn card() -> Element {
    VStack![
        Text("Invoice").font(Font::Title),
        Text("Total: 42 €"),
        RoundedRectangle(8.0).fill(Color::Blue).frame(120.0, 40.0),
    ]
    .padding(20.0)
}

#[test]
fn a_view_becomes_a_pdf_of_its_size() {
    let r = ImageRenderer::new(card());
    let (size, list) = r.draw_list();
    assert!(size.width > 100.0 && size.width < 400.0, "{size:?}");
    assert!(!list.commands.is_empty());
    let pdf = r.pdf();
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.contains(&format!("/MediaBox [0 0 {} {}]", size.width, size.height)));
    if let Ok(dir) = std::env::var("VEKA_PDF_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("card.pdf"), &pdf).unwrap();
    }
}

#[test]
fn a_long_view_is_cut_into_pages() {
    let rows = component(|| {
        stack(
            Axis::Vertical,
            None,
            (0..120).map(|i| Text(format!("Row {i}"))).collect::<Vec<_>>(),
        )
    });
    let pdf = ImageRenderer::new(rows).pdf_pages(PaperSize::A4, 36.0);
    let text = String::from_utf8_lossy(&pdf);
    let pages: usize = text
        .split("/Count ")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.parse().ok())
        .unwrap();
    assert!(pages >= 2, "{pages} pages");
    assert!(text.contains("/MediaBox [0 0 595 842]"));
    if let Ok(dir) = std::env::var("VEKA_PDF_OUT") {
        std::fs::write(std::path::Path::new(&dir).join("rows.pdf"), &pdf).unwrap();
    }
}

#[test]
fn a_view_that_is_not_opaque_has_no_window_behind_it() {
    // Pixels need a graphics device, which the Linux CI runner doesn't have: there the test stops here, as
    // the renderer's own do. Windows (WARP) and macOS always have one.
    if cfg!(target_os = "linux") && veka_render_wgpu::Gpu::headless().is_err() {
        eprintln!("skipped: no graphics device");
        return;
    }
    let card = RoundedRectangle(8.0)
        .fill(Color::Blue)
        .frame(40.0, 40.0)
        .padding(10.0);
    let opaque = ImageRenderer::new(card.clone()).rgba().unwrap().2;
    assert_eq!(
        opaque[3], 255,
        "by default the view stands on a window's background"
    );
    let (width, _, pixels) = ImageRenderer::new(card).is_opaque(false).rgba().unwrap();
    assert_eq!(pixels[3], 0, "the padding is clear");
    let center = (30 * width as usize + 30) * 4;
    assert_eq!(pixels[center + 3], 255);
}
