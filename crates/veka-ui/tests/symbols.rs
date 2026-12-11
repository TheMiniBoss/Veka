//! Symbols: size, weight, rendering modes, variants and variable value.

use veka_graphics::{BlendMode, DrawCommand};
use veka_ui::prelude::*;

fn frame(view: Element) -> (Surface, Vec<DrawCommand>) {
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 200.0), 1.0);
    let commands = s.frame().commands.clone();
    (s, commands)
}

fn strokes(c: &[DrawCommand]) -> Vec<f32> {
    c.iter()
        .filter_map(|c| match c {
            DrawCommand::StrokePath { style, .. } => Some(style.width),
            _ => None,
        })
        .collect()
}

fn groups(c: &[DrawCommand]) -> Vec<(BlendMode, f32)> {
    c.iter()
        .filter_map(|c| match c {
            DrawCommand::PushGroup { blend, opacity } => Some((*blend, *opacity)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_symbol_follows_the_font() {
    let (s, c) = frame(VStack![SystemImage("star"), Spacer()]);
    let r = s.rects_of("SystemImage");
    assert_eq!(r.len(), 1);
    // `.body` (17) at the medium scale.
    assert!((r[0].width() - 17.0 * 1.2).abs() < 0.01, "{r:?}");
    assert_eq!(strokes(&c).len(), 1);
    let (s, _) = frame(VStack![
        SystemImage("star")
            .font(Font::LargeTitle)
            .image_scale(ImageScale::Large),
        Spacer()
    ]);
    assert!((s.rects_of("SystemImage")[0].width() - 34.0 * 1.6).abs() < 0.01);
}

#[test]
fn the_weight_sets_the_stroke() {
    let (_, light) = frame(SystemImage("gearshape").font_weight(Weight::Light));
    let (_, bold) = frame(SystemImage("gearshape").font_weight(Weight::Bold));
    assert!(strokes(&light)[0] < strokes(&bold)[0]);
}

#[test]
fn resizable_fills_its_frame() {
    let (s, _) = frame(SystemImage("heart").resizable().frame(80, 60));
    let r = s.rects_of("SystemImage");
    assert_eq!((r[0].width(), r[0].height()), (60.0, 60.0));
}

#[test]
fn an_unknown_name_draws_nothing() {
    let (s, c) = frame(SystemImage("not.a.symbol"));
    assert_eq!(s.rects_of("SystemImage").len(), 1);
    assert!(strokes(&c).is_empty());
}

#[test]
fn hierarchical_layers_are_lighter() {
    let (_, mono) = frame(SystemImage("checkmark.circle"));
    assert!(groups(&mono).is_empty());
    let (_, h) =
        frame(SystemImage("checkmark.circle").symbol_rendering_mode(SymbolRenderingMode::Hierarchical));
    assert_eq!(groups(&h), vec![(BlendMode::Normal, 0.5)]);
}

#[test]
fn palette_and_multicolor_take_their_colors() {
    let paints = |c: &[DrawCommand]| -> Vec<Paint> {
        c.iter()
            .filter_map(|c| match c {
                DrawCommand::StrokePath { paint, .. } | DrawCommand::FillPath { paint, .. } => {
                    Some(paint.clone())
                }
                _ => None,
            })
            .collect()
    };
    let (_, p) = frame(
        SystemImage("checkmark.circle")
            .symbol_rendering_mode(SymbolRenderingMode::Palette)
            .foreground_style2(Color::Red, Color::Blue),
    );
    // The circle is secondary, the check primary.
    assert_eq!(
        paints(&p),
        vec![Paint::Solid(Color::Blue), Paint::Solid(Color::Red)]
    );
    let (_, m) = frame(SystemImage("heart.fill").symbol_rendering_mode(SymbolRenderingMode::Multicolor));
    assert!(paints(&m).iter().all(|p| *p == Paint::Solid(Color::Red)));
}

#[test]
fn a_filled_enclosure_cuts_its_symbol_out() {
    let (_, c) = frame(SystemImage("airplane").symbol_variant(SymbolVariants::CIRCLE | SymbolVariants::FILL));
    let g = groups(&c);
    assert_eq!(g[0], (BlendMode::Normal, 1.0));
    assert!(g.contains(&(BlendMode::DestinationOut, 1.0)), "{g:?}");
}

#[test]
fn a_variable_value_dims_the_layers_it_leaves_off() {
    let (_, full) = frame(SystemImage("wifi").variable_value(1.0));
    assert!(groups(&full).is_empty());
    // Three bars, lit past 0, 1/3 and 2/3: at 0.3 the second and third are off, at 0.4 the third.
    let (_, part) = frame(SystemImage("wifi").variable_value(0.3));
    assert_eq!(groups(&part).len(), 2);
    let (_, part) = frame(SystemImage("wifi").variable_value(0.4));
    assert_eq!(groups(&part).len(), 1);
    let (_, drawn) = frame(
        SystemImage("wifi")
            .variable_value(0.5)
            .symbol_variable_value_mode(SymbolVariableValueMode::Draw),
    );
    // Two dimmed layers under their drawn part, a third dimmed only: one more stroke than layers.
    assert_eq!(strokes(&drawn).len(), 5);
}

#[test]
fn a_label_shows_its_symbol_and_its_title() {
    let (s, _) = frame(Label("Favorites", "star.fill"));
    assert_eq!(s.rects_of("SystemImage").len(), 1);
    assert_eq!(s.rects_of("Text").len(), 1);
}

#[test]
fn symbols_in_a_lazy_grid_follow_their_environment() {
    let grid = |mode: SymbolRenderingMode, weight: f32| {
        ScrollView![LazyVGrid(
            vec![GridItem::adaptive(40.0)],
            ForEach(vec!["checkmark.circle".to_string()], |n| SystemImage(n.clone())),
        )]
        .font(Font::Title)
        .font_weight(Weight(weight))
        .symbol_rendering_mode(mode)
        .foreground_style2(Color::Red, Color::Blue)
    };
    let mut s = Surface::new(grid(SymbolRenderingMode::Monochrome, 400.0));
    s.resize(Size::new(300.0, 200.0), 1.0);
    let look = |s: &mut Surface| -> Vec<(Paint, f32)> {
        s.frame()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::StrokePath { paint, style, .. } => Some((paint.clone(), style.width)),
                _ => None,
            })
            .collect()
    };
    let before = look(&mut s);
    assert!(
        before.iter().all(|(p, _)| *p == Paint::Solid(Color::Red)),
        "{before:?}"
    );
    s.set_root(grid(SymbolRenderingMode::Palette, 800.0));
    let after = look(&mut s);
    assert_eq!(after[0].0, Paint::Solid(Color::Blue), "{after:?}");
    assert!(after[0].1 > before[0].1);
}
