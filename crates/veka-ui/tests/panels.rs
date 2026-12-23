//! Panels of still Abstract Waves matter: the `GroupBox` card and the sidebar of a `NavigationSplitView`.

use veka_colora::Token;
use veka_graphics::{BackdropEffect, DrawCommand, MaterialKind};
use veka_ui::prelude::*;

const SIZE: Size = Size::new(800.0, 500.0);

fn open(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(SIZE, 1.0);
    s.frame();
    s.frame();
    s
}

/// The Abstract Waves surfaces drawn: their rectangle and their speed.
fn panels(s: &Surface) -> Vec<(Rect, f32)> {
    s.draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                rect,
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                MaterialKind::AbstractWaves(w) => Some((*rect, w.speed)),
                #[allow(unreachable_patterns)]
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn split() -> Element {
    NavigationSplitView(
        List![Text("Projects"), Text("Installs")].navigation_split_view_column_width(180.0, 210.0, 260.0),
        Text("Detail"),
    )
    .into_element()
}

#[test]
fn a_group_box_is_a_still_panel_of_matter() {
    let s = open(component(|| GroupBox(Text("Meteo"))));
    let drawn = panels(&s);
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    assert_eq!(drawn[0].1, 0.0, "a panel is still at rest");
    assert!(!s.is_animating(), "a panel at rest draws no new frame");
    assert!(s.texts().iter().any(|t| t == "Meteo"));
}

#[test]
fn a_group_box_shows_its_title_above_its_content() {
    let s = open(component(|| GroupBoxWith(Text("Account"), Text("Name"))));
    let texts = s.rects_of("Text");
    assert_eq!(texts.len(), 2);
    assert!(texts[0].y() < texts[1].y(), "{texts:?}");
    assert_eq!(panels(&s).len(), 1);
}

#[test]
fn a_classic_group_box_has_no_waves() {
    let s = open(component(|| {
        GroupBox(Text("Meteo")).control_style(ControlStyle::Classic)
    }));
    assert!(panels(&s).is_empty());
}

#[test]
fn the_sidebar_is_a_panel_inside_its_column() {
    let s = open(component(split));
    let drawn = panels(&s);
    assert_eq!(drawn.len(), 1, "the sidebar alone: {drawn:?}");
    let (panel, speed) = drawn[0];
    assert_eq!(speed, 0.0);
    // Away from the window's edge, inside the 210 points the app asked for: the column does not grow.
    assert!(panel.x() >= 8.0, "{panel:?}");
    assert!((panel.width() - 194.0).abs() < 1.0, "{panel:?}");
    assert!(!s.is_animating());
}

/// The fills in the list's color that do not cover the whole window (the window's own background).
fn list_backgrounds(s: &Surface) -> Vec<Rect> {
    let color = s.environment().color(&Token::Background.into());
    s.draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::FillShape { rect, paint, .. }
                if rect.width() < SIZE.width && format!("{paint:?}").contains(&format!("{color:?}")) =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_list_in_the_sidebar_leaves_the_panel_visible() {
    // Classic: the list paints its own opaque background, as before.
    let classic = open(component(|| split().control_style(ControlStyle::Classic)));
    assert!(!list_backgrounds(&classic).is_empty());
    let waves = open(component(split));
    assert_eq!(
        list_backgrounds(&waves),
        Vec::<Rect>::new(),
        "the list covers the sidebar's matter"
    );
}

#[test]
fn a_list_outside_a_panel_keeps_its_background() {
    let s = open(component(|| List![Text("Projects")]));
    let env = s.environment();
    let color = env.color(&Token::Background.into());
    assert!(
        s.draw_list()
            .commands
            .iter()
            .any(|c| format!("{c:?}").contains(&format!("{color:?}")))
    );
}

#[test]
fn a_list_on_a_panel_of_matter_leaves_it_visible() {
    let s = open(component(|| {
        List![Text("Projects")]
            .padding(Spacing::Small)
            .material(Material::panel())
    }));
    assert_eq!(list_backgrounds(&s), Vec::<Rect>::new());
}
