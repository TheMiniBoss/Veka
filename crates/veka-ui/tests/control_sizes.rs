//! One height for the controls of a row (`.control_size`), round icon-only buttons, and the small motions
//! of the controls: hover, focus ring, highlights that slide.

use std::cell::Cell;
use std::rc::Rc;

use veka_colora::Paint;
use veka_foundation::{Instant, Point, Rect, Size};
use veka_graphics::{DrawCommand, Shape};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: impl View) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(700.0, 500.0), 1.0);
    s.frame();
    s
}

fn move_to(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
}

fn click(s: &mut Surface, p: Point) {
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position: p, button });
    s.handle(InputEvent::PointerUp { position: p, button });
}

/// Frame `i` at 60 images a second.
fn frame(s: &mut Surface, i: i64) {
    s.frame_at(Instant::from_nanos((i * 16_666_667).try_into().unwrap()));
}

fn row() -> Element {
    HStack![spacing: 8;
        Button("Save", || {}),
        Button("Open", || {}).button_style(ButtonStyle::Prominent),
        Button("Help", || {}).button_style(ButtonStyle::Plain),
        Button("Edit", || {}).button_style(ButtonStyle::Borderless),
        ButtonWith(SystemImage("plus"), || {}),
        Picker("", State::new(0i64), [(0, "Fit"), (1, "Fill")]),
        Picker("", State::new(0i64), [(0, "Fit"), (1, "Fill")]).picker_style(PickerStyle::Menu),
        Stepper("", State::new(1i64), 0..=9),
        TextField("Name", State::new(String::new())).frame_width(80),
    ]
}

#[test]
fn the_controls_of_a_row_have_one_height() {
    for size in [
        ControlSize::Mini,
        ControlSize::Small,
        ControlSize::Regular,
        ControlSize::Large,
        ControlSize::ExtraLarge,
    ] {
        for style in [ControlStyle::AbstractWaves, ControlStyle::Classic] {
            let s = surface(component(move || row().control_size(size).control_style(style)));
            for name in ["Button", "Picker", "Stepper", "TextField"] {
                for r in s.rects_of(name) {
                    let h = size.height();
                    assert!((r.height() - h).abs() < 0.01, "{size:?} {style:?} {name}: {r:?}");
                }
            }
        }
    }
}

#[test]
fn a_button_with_only_an_icon_is_a_circle() {
    for style in [
        ButtonStyle::Automatic,
        ButtonStyle::Prominent,
        ButtonStyle::Plain,
        ButtonStyle::Borderless,
    ] {
        let s = surface(
            HStack![
                ButtonWith(SystemImage("plus"), || {}),
                ButtonWith(Label("Share", "square.and.arrow.up"), || {}).label_style(LabelStyle::IconOnly),
                ButtonWith(SystemImage("plus").foreground(Color::Red), || {}),
                ButtonWith(SystemImage("plus").font(Font::LargeTitle), || {}),
                ButtonWith(Label("Share", "square.and.arrow.up"), || {}),
            ]
            .button_style(style),
        );
        let b = s.rects_of("Button");
        for r in &b[..3] {
            assert_eq!((r.width(), r.height()), (32.0, 32.0), "{style:?}");
        }
        // A bigger icon makes a bigger circle.
        assert_eq!(b[3].width(), b[3].height());
        assert!(b[3].width() > 32.0);
        // With its title, it is a capsule.
        assert!(b[4].width() > 60.0 && b[4].height() == 32.0);
    }
}

#[test]
fn a_tall_label_makes_its_button_grow() {
    let s = surface(Button("One\nTwo\nThree", || {}));
    let (b, t) = (s.rects_of("Button")[0], s.rects_of("Text")[0]);
    assert!((b.height() - t.height() - 10.0).abs() < 0.01, "{b:?} {t:?}");
}

#[test]
fn capitals_are_centered_in_a_button() {
    let s = surface(Button("SAVE", || {}));
    let button = s.rects_of("Button")[0];
    let list = s.draw_list();
    let baseline = list
        .commands
        .iter()
        .find_map(|c| match c {
            DrawCommand::Glyphs(run) => Some(list.glyphs[run.glyphs.start as usize].y),
            _ => None,
        })
        .expect("the title");
    // Capitals are 0.7 of the size high.
    let middle = baseline - 0.35 * 17.0;
    assert!((middle - button.center().y).abs() < 0.6, "{middle} in {button:?}");
}

/// The opacity of the fill behind a borderless button.
fn highlight(s: &Surface, at: Rect) -> f32 {
    s.draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::FillShape {
                shape: Shape::Capsule,
                rect,
                paint: Paint::Solid(c),
            } if (rect.center().x - at.center().x).abs() < 1.0 => Some(c.a),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[test]
fn the_hover_of_a_button_eases_in_and_out() {
    let button = || Button("Edit", || {}).button_style(ButtonStyle::Borderless);
    let mut s = surface(button());
    let r = s.rects_of("Button")[0];
    move_to(&mut s, r.center());
    frame(&mut s, 1);
    let first = highlight(&s, r);
    for i in 2..60 {
        frame(&mut s, i);
    }
    let full = highlight(&s, r);
    assert!(first > 0.0 && first < full * 0.6, "{first} then {full}");
    assert!(!s.is_animating(), "still once it is there");
    move_to(&mut s, Point::new(1.0, 1.0));
    for i in 60..120 {
        frame(&mut s, i);
    }
    assert_eq!(highlight(&s, r), 0.0);
    // Reduced motion: at once.
    let mut s = surface(button());
    s.set_reduce_motion(true);
    s.frame();
    move_to(&mut s, r.center());
    s.frame();
    assert!((highlight(&s, r) - full).abs() < 0.001);
    assert!(!s.is_animating());
}

/// The widest stroke around the field: its focus ring.
fn ring(s: &Surface) -> Option<Rect> {
    s.draw_list().commands.iter().find_map(|c| match c {
        DrawCommand::StrokeShape { rect, width, .. } if *width == 2.5 => Some(*rect),
        _ => None,
    })
}

#[test]
fn the_focus_ring_closes_in_on_the_field() {
    let mut s = surface(component(|| {
        TextField("Name", State::new(String::new())).frame_width(120)
    }));
    let field = s.rects_of("TextField")[0];
    assert!(ring(&s).is_none());
    click(&mut s, field.center());
    frame(&mut s, 1);
    let first = ring(&s).expect("a ring at once").width();
    for i in 2..400 {
        frame(&mut s, i);
    }
    let last = ring(&s).expect("it stays").width();
    assert!(first > last + 3.0, "{first} then {last}");
    assert!((last - field.width() - 5.0).abs() < 0.1);
    assert!(!s.is_animating());
}

#[test]
fn a_progress_bar_goes_to_its_new_value() {
    let value = Rc::new(Cell::new(None));
    let kept = value.clone();
    let mut s = surface(component(move || {
        let value = State::new(0.2f64);
        kept.set(Some(value));
        ProgressViewValue(value.get(), 1.0).frame_width(200)
    }));
    let value: State<f64> = value.get().expect("the state");
    let filled = |s: &Surface| {
        s.draw_list()
            .commands
            .iter()
            .filter_map(|c| match c {
                DrawCommand::FillShape { rect, .. } if rect.height() == 6.0 => Some(rect.width()),
                _ => None,
            })
            .next_back()
            .unwrap()
    };
    assert!((filled(&s) - 40.0).abs() < 0.1);
    value.set(0.8);
    frame(&mut s, 1);
    frame(&mut s, 2);
    let on_the_way = filled(&s);
    assert!(on_the_way > 40.0 && on_the_way < 150.0, "{on_the_way}");
    for i in 3..80 {
        frame(&mut s, i);
    }
    assert!((filled(&s) - 160.0).abs() < 0.1);
    assert!(!s.is_animating());
}

/// The width of a text in `font`.
fn text_width(text: &'static str, font: Font) -> f32 {
    surface(component(move || Text(text).font(font))).rects_of("Text")[0].width()
}

#[test]
fn the_fields_of_a_color_picker_show_their_whole_value() {
    for (range, widest) in [(ChannelRange::Byte, "255"), (ChannelRange::Unit, "0.888")] {
        // In a row, then under the title when there is no room.
        for (room, font, margins) in [(460, Font::Subheadline, 18.0), (270, Font::Footnote, 14.0)] {
            let s = surface(component(move || {
                ColorPicker("Fill", State::new(Color::rgba(1.0, 0.888, 0.888, 0.888)))
                    .channel_range(range)
                    .inline_components(true)
                    .into_element()
                    .frame_width(room)
            }));
            let left = (700.0 - room as f32) / 2.0;
            // The title of the row, or the one over the lines.
            let titles: Vec<_> = s
                .texts()
                .iter()
                .zip(s.rects_of("Text"))
                .filter(|(t, _)| **t == "Fill")
                .map(|(_, r)| r)
                .collect();
            let title = titles[if room == 460 { 0 } else { 1 }];
            // The row with its panel and its hexadecimal value, then the same under the title: the panel is the
            // swatch's, so it comes before the lines. All are laid out, even hidden.
            let fields = s.rects_of("TextField");
            assert_eq!(fields.len(), 18, "{range:?} in {room}: {fields:?}");
            let shown = if room == 460 {
                &fields[..4]
            } else {
                &fields[14..18]
            };
            let need = text_width(widest, font) + margins;
            for r in shown {
                assert!(r.width() >= need, "{range:?} in {room}: {r:?}, needs {need}");
                assert!(
                    r.origin.x >= left && r.max_x() <= left + room as f32 + 0.1,
                    "{room}: {r:?}"
                );
                let beside = (r.center().y - title.center().y).abs() < 4.0;
                assert_eq!(beside, room == 460, "{room}: {r:?} {title:?}");
            }
            let need = text_width(widest, Font::Subheadline) + 18.0;
            for r in fields[4..8].iter().chain(&fields[9..13]) {
                assert!(r.width() >= need, "{range:?} in the panel: {r:?}, needs {need}");
            }
            let need = text_width("#DDDDDDDD", Font::Subheadline) + 18.0;
            for r in [fields[8], fields[13]] {
                assert!(r.width() >= need, "{r:?}, needs {need}");
            }
        }
    }
}

/// A menu on one line gives up room: its title is cut, and the button stays in the width it is given. Otherwise
/// it keeps its whole title.
#[test]
fn a_menu_on_one_line_cuts_its_title() {
    let width = |limit: bool| {
        let mut s = Surface::new(component(move || {
            let menu = Menu(
                "A very long name for the title of a menu",
                vec![Button("One", || {})],
            );
            let menu = if limit { menu.line_limit(1) } else { menu };
            menu.frame(120.0, 32.0)
        }));
        s.resize(Size::new(600.0, 200.0), 1.0);
        s.frame();
        s.rects_of("Picker")[0].width()
    };
    assert_eq!(width(true), 120.0);
    assert!(width(false) > 200.0);
}
