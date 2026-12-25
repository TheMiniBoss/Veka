//! The ambient background of a window costs nothing while an opaque content hides it.

use veka_foundation::{Instant, Size};
use veka_ui::prelude::*;

/// Whether the ambient background of a window that shows `view` asks for new pictures.
fn drifts(view: impl Fn() -> Element + 'static) -> bool {
    let mut s = Surface::new(component(move || view().window_ambient_background()));
    s.resize(Size::new(600.0, 400.0), 1.0);
    let now = Instant::from_nanos(1_000_000_000);
    s.frame_at(now);
    s.next_frame_delay(now).is_some()
}

fn page(color: impl Into<veka_colora::Paint>) -> Element {
    Spacer().frame_width(300).frame_height(400).background(color)
}

#[test]
fn an_opaque_content_stops_the_drift() {
    assert!(drifts(|| Text("Hello").into_element()));
    assert!(!drifts(
        || HStack![spacing: 0; page(Color::White), page(Color::Black)]
    ));
}

#[test]
fn a_gap_or_a_clear_color_keeps_it() {
    assert!(drifts(
        || HStack![spacing: 4; page(Color::White), page(Color::White)]
    ));
    assert!(drifts(|| {
        HStack![spacing: 0; page(Color::White), page(Color::White.with_alpha(0.9))]
    }));
    // A layer that fades lets it through.
    assert!(drifts(|| {
        HStack![spacing: 0; page(Color::White), page(Color::White)].opacity(0.5)
    }));
}

#[test]
fn a_button_over_an_opaque_page_does_not_count() {
    assert!(!drifts(|| {
        HStack![Button("Save", || {})]
            .frame_width(600)
            .frame_height(400)
            .background(Color::White)
    }));
}
