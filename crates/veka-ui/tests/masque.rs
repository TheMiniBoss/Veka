//! `.redacted(reason:)`, `.unredacted()` and `.privacy_sensitive()`.

use veka_graphics::DrawCommand;
use veka_ui::prelude::*;

fn draw(view: Element) -> (usize, usize) {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    let list = s.frame();
    let fills = list
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::FillShape { .. }))
        .count();
    (list.glyphs.len(), fills - background())
}

/// The fills drawn without any view (the window's background).
fn background() -> usize {
    let mut s = Surface::new(Spacer().into_element());
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame()
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::FillShape { .. }))
        .count()
}

#[test]
fn placeholder_turns_texts_into_bars() {
    let (glyphs, fills) = draw(Text("Bonjour").redacted(RedactionReasons::PLACEHOLDER));
    assert_eq!(glyphs, 0);
    assert_eq!(fills, 1, "one bar for one line");
    let (glyphs, fills) = draw(Text("Bonjour").redacted(RedactionReasons::NONE));
    assert!(glyphs > 0);
    assert_eq!(fills, 0);
}

#[test]
fn a_bar_per_line_and_the_same_size() {
    let plain = {
        let mut s = Surface::new(Text("Une ligne\nDeux lignes").into_element());
        s.resize(Size::new(400.0, 300.0), 1.0);
        s.frame();
        s.rects_of("Text")[0]
    };
    let mut s = Surface::new(Text("Une ligne\nDeux lignes").redacted(RedactionReasons::PLACEHOLDER));
    s.resize(Size::new(400.0, 300.0), 1.0);
    let fills = s
        .frame()
        .commands
        .iter()
        .filter(|c| matches!(c, DrawCommand::FillShape { .. }))
        .count();
    assert_eq!(fills - background(), 2);
    assert_eq!(
        s.rects_of("Text")[0],
        plain,
        "a placeholder takes the place of the text"
    );
}

#[test]
fn unredacted_and_privacy() {
    let (glyphs, _) =
        draw(VStack![Text("Caché"), Text("Visible").unredacted()].redacted(RedactionReasons::PLACEHOLDER));
    assert_eq!(glyphs, "Visible".len());
    let (glyphs, fills) =
        draw(VStack![Text("Public"), Text("1234").privacy_sensitive()].redacted(RedactionReasons::PRIVACY));
    assert_eq!(glyphs, "Public".len());
    assert_eq!(fills, 1);
}
