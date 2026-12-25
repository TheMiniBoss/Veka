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
    // Off, they are in one group.
    let (_, part) = frame(SystemImage("wifi").variable_value(0.3));
    assert_eq!(groups(&part).len(), 1);
    assert_eq!(strokes(&part).len(), strokes(&full).len());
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
fn variable_draw_draws_the_outline_of_a_symbol_without_variable_layers() {
    let (_, plain) = frame(SystemImage("star").variable_value(0.5));
    assert_eq!(strokes(&plain).len(), 1);
    let (_, drawn) = frame(
        SystemImage("star")
            .variable_value(0.5)
            .symbol_variable_value_mode(SymbolVariableValueMode::Draw),
    );
    // The dimmed outline under its drawn half.
    assert_eq!(strokes(&drawn).len(), 2);
    assert_eq!(groups(&drawn).len(), 1);
    let (_, full) = frame(
        SystemImage("star")
            .variable_value(1.0)
            .symbol_variable_value_mode(SymbolVariableValueMode::Draw),
    );
    assert_eq!(strokes(&full).len(), 1);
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

// --- Effects ---------------------------------------------------------------------------------------

fn at(s: &mut Surface, seconds: f64) -> Vec<DrawCommand> {
    s.frame_at(veka_foundation::Instant::from_nanos((seconds * 1e9) as u64))
        .commands
        .clone()
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 200.0), 1.0);
    at(&mut s, 10.0);
    s
}

/// The transforms pushed besides the one that places the symbol.
fn moves(c: &[DrawCommand]) -> usize {
    c.iter()
        .filter(|c| matches!(c, DrawCommand::PushTransform(_)))
        .count()
        .saturating_sub(1)
}

fn bell(value: i32) -> Element {
    SystemImage("bell").symbol_effect_value(SymbolEffect::bounce(), value)
}

#[test]
fn a_value_effect_plays_once_when_the_value_changes() {
    let mut s = surface(bell(0));
    assert_eq!(moves(&at(&mut s, 10.1)), 0, "nothing plays at first");
    assert!(!s.is_animating());
    s.set_root(bell(1));
    at(&mut s, 10.2);
    assert!(s.is_animating());
    assert!(moves(&at(&mut s, 10.4)) > 0, "it bounces");
    // Once: still again after the play.
    at(&mut s, 11.5);
    assert_eq!(moves(&at(&mut s, 11.6)), 0);
    assert!(!s.is_animating());
    // The same value again: nothing.
    s.set_root(bell(1));
    at(&mut s, 12.0);
    assert!(!s.is_animating());
}

#[test]
fn an_active_effect_repeats_until_it_stops() {
    let pulse = |on: bool| {
        SystemImage("wifi")
            .symbol_effect_active(SymbolEffect::variable_color().iterative(), on)
            .symbol_rendering_mode(SymbolRenderingMode::Hierarchical)
    };
    let mut s = surface(pulse(true));
    at(&mut s, 10.3);
    let c = at(&mut s, 15.3);
    assert!(s.is_animating(), "still playing after 5 s");
    assert!(
        groups(&c).iter().any(|(_, o)| *o < 1.0),
        "layers dimmed: {:?}",
        groups(&c)
    );
    s.set_root(pulse(false));
    at(&mut s, 15.4);
    // Ends with its play.
    at(&mut s, 17.0);
    at(&mut s, 17.1);
    assert!(!s.is_animating());
}

#[test]
fn a_state_effect_stays_applied() {
    let hidden = |on: bool| SystemImage("star").symbol_effect_active(SymbolEffect::disappear(), on);
    let mut s = surface(hidden(true));
    assert!(
        strokes(&at(&mut s, 10.1)).is_empty(),
        "hidden from the start, not animated"
    );
    assert!(!s.is_animating());
    s.set_root(hidden(false));
    at(&mut s, 10.2);
    assert!(s.is_animating(), "it appears");
    at(&mut s, 11.0);
    let c = at(&mut s, 11.1);
    assert_eq!(strokes(&c).len(), 1);
    assert_eq!(moves(&c), 0);
    assert!(!s.is_animating());
}

#[test]
fn replace_shows_both_symbols_then_the_new_one() {
    let view = |name: &str| SystemImage(name).content_transition_symbol(ReplaceEffect::DownUp);
    let mut s = surface(view("bell"));
    let before = strokes(&at(&mut s, 10.1)).len();
    s.set_root(view("star"));
    at(&mut s, 10.2);
    let mid = at(&mut s, 10.4);
    assert!(strokes(&mid).len() > 1, "both, mid-way");
    at(&mut s, 11.0);
    let after = at(&mut s, 11.1);
    assert_eq!(strokes(&after).len(), 1);
    assert!(before >= 1);
    assert!(!s.is_animating());
    // Without the modifier, the new name shows at once.
    let mut s = surface(SystemImage("bell"));
    s.set_root(SystemImage("star"));
    at(&mut s, 10.1);
    assert!(!s.is_animating());
}

#[test]
fn reduce_motion_keeps_fades_but_nothing_moves() {
    let mut s = surface(bell(0));
    s.set_reduce_motion(true);
    s.set_root(bell(1));
    at(&mut s, 10.2);
    assert_eq!(moves(&at(&mut s, 10.4)), 0);
}

#[test]
fn rotate_by_layer_turns_only_the_blades() {
    let mut s = surface(SystemImage("propeller").symbol_effect(SymbolEffect::rotate().by_layer()));
    at(&mut s, 10.2);
    let c = at(&mut s, 10.5);
    let layers = veka_symbols::glyph("propeller", SymbolVariants::NONE).unwrap();
    let pivots = layers.layers.iter().filter(|l| l.pivot.is_some()).count();
    assert!(pivots > 0 && pivots < layers.layers.len());
    assert_eq!(moves(&c), pivots);
}

#[test]
fn effects_by_name() {
    let e = SymbolEffect::from_name("bounce.down.byLayer").unwrap();
    assert_eq!(e, SymbolEffect::bounce().down().by_layer());
    assert_eq!(
        SymbolEffect::from_name("variableColor.cumulative.reversing"),
        Some(SymbolEffect::variable_color().cumulative().reversing())
    );
    assert_eq!(
        SymbolEffect::from_name("wiggle.wholeSymbol"),
        Some(SymbolEffect::wiggle().whole_symbol())
    );
    assert_eq!(SymbolEffect::from_name("spin"), None);
    for name in SymbolEffect::NAMES {
        assert!(SymbolEffect::from_name(name).is_some(), "{name}");
    }
    assert_eq!(
        ReplaceEffect::from_name("replace.magic"),
        Some(ReplaceEffect::Magic)
    );
}

#[test]
fn a_state_toggled_later_is_animated() {
    let hidden = |on: bool| SystemImage("star").symbol_effect_active(SymbolEffect::scale().up(), on);
    let mut s = surface(hidden(false));
    at(&mut s, 20.0);
    s.set_root(hidden(true));
    at(&mut s, 30.0);
    // The first frame after a long rest does not jump to the end.
    assert!(s.is_animating());
    at(&mut s, 30.1);
    assert!(s.is_animating());
    at(&mut s, 31.0);
    let c = at(&mut s, 31.1);
    assert_eq!(moves(&c), 1, "bigger");
    assert!(!s.is_animating());
}

#[test]
fn magic_replace_keeps_the_bell_and_draws_the_slash() {
    let view = |name: &str| SystemImage(name).content_transition_symbol(ReplaceEffect::Magic);
    let mut s = surface(view("bell"));
    let bell = strokes(&at(&mut s, 10.1)).len();
    s.set_root(view("bell.slash"));
    at(&mut s, 10.2);
    let mid = at(&mut s, 10.4);
    // The bell's own strokes, whole, and the slash on its way.
    assert!(strokes(&mid).len() > bell, "{} {bell}", strokes(&mid).len());
    assert_eq!(
        groups(&mid).iter().filter(|(_, o)| *o < 1.0).count(),
        0,
        "nothing fades"
    );
}

#[test]
fn a_fading_symbol_is_one_group() {
    let view = |name: &str| SystemImage(name).content_transition_symbol(ReplaceEffect::DownUp);
    let mut s = surface(view("bell"));
    s.set_root(view("star"));
    at(&mut s, 10.2);
    let mid = at(&mut s, 10.4);
    // One translucent group per symbol, not one per layer: no darker seams where layers meet.
    let faded = groups(&mid).iter().filter(|(_, o)| *o < 1.0).count();
    assert!(faded <= 2, "{:?}", groups(&mid));
}

#[test]
fn a_symbol_sits_on_the_pixels() {
    // Its lines are about 1.7 pixels wide, then 2.1: its middle is in a pixel, then between two.
    for (weight, wanted) in [(Weight::Regular, 0.5), (Weight::SemiBold, 0.0)] {
        let mut s = Surface::new(VStack![SystemImage("star").font_weight(weight), Spacer()].padding(3.3));
        s.resize(Size::new(203.0, 100.0), 1.0);
        let place = s
            .frame()
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::PushTransform(t) => Some([t.tx, t.ty]),
                _ => None,
            })
            .expect("the symbol's place");
        // Drawn 20 pixels wide.
        for v in place {
            assert!(((v + 10.0).rem_euclid(1.0) - wanted).abs() < 1e-3, "{place:?}");
        }
    }
}

#[test]
fn hierarchical_layers_of_one_role_share_a_group() {
    // The lines of `trash` and its handle are secondary, before and after the bin in its layers.
    let (_, c) = frame(SystemImage("trash").symbol_rendering_mode(SymbolRenderingMode::Hierarchical));
    assert_eq!(groups(&c), vec![(BlendMode::Normal, 0.5)]);
    // The fingers and the palm are one shape.
    let (_, c) = frame(SystemImage("hand.raised").symbol_rendering_mode(SymbolRenderingMode::Hierarchical));
    assert!(groups(&c).is_empty(), "{:?}", groups(&c));
}
