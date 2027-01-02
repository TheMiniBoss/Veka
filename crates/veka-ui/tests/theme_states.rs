//! Step 14, PR 4: a theme gives controls a color per state (`ButtonAccent.Hovered`…).

use veka_colora::ControlState;
use veka_graphics::DrawCommand;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

const ROUGE: Color = Color::rgb(1.0, 0.0, 0.0);
const VERT: Color = Color::rgb(0.0, 1.0, 0.0);
const BLEU: Color = Color::rgb(0.0, 0.0, 1.0);

fn fills(s: &mut Surface) -> Vec<Color> {
    s.frame()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::FillShape {
                paint: Paint::Solid(c),
                ..
            } => Some(*c),
            _ => None,
        })
        .collect()
}

fn theme() -> Theme {
    Theme::new("États")
        .state_color(Token::ButtonAccent, ControlState::Hovered, ROUGE, ROUGE)
        // Through `ThemeAccent`, which `ButtonAccent` stands for.
        .state_color(Token::ThemeAccent, ControlState::Pressed, VERT, VERT)
        .state_color(Token::TextFieldBackground, ControlState::Focused, BLEU, BLEU)
}

#[test]
fn the_button_takes_the_color_of_its_state() {
    let mut s = Surface::new(
        VStack![Button("OK", || {}).button_style(ButtonStyle::Prominent)]
            .padding(20)
            .theme(theme()),
    );
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    assert!(!fills(&mut s).contains(&ROUGE));
    let b = s.rects_of("Button")[0].center();
    s.handle(InputEvent::PointerMoved { position: b });
    assert!(fills(&mut s).contains(&ROUGE));
    s.handle(InputEvent::PointerDown {
        position: b,
        button: PointerButton::Primary,
    });
    assert!(fills(&mut s).contains(&VERT));
    s.handle(InputEvent::PointerUp {
        position: b,
        button: PointerButton::Primary,
    });
    // Without a theme: Veka's own shade.
    let mut s = Surface::new(VStack![Button("OK", || {}).button_style(ButtonStyle::Prominent)].padding(20));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.handle(InputEvent::PointerMoved { position: b });
    assert!(!fills(&mut s).contains(&ROUGE));
}

#[test]
fn the_field_takes_its_color_with_the_focus() {
    let mut s = Surface::new(component(|| {
        let t = State::new(String::new());
        VStack![TextField("Nom", t)].padding(20).theme(theme())
    }));
    s.resize(Size::new(200.0, 100.0), 1.0);
    s.frame();
    assert!(!fills(&mut s).contains(&BLEU));
    let f = s.rects_of("TextField")[0].center();
    s.handle(InputEvent::PointerDown {
        position: f,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: f,
        button: PointerButton::Primary,
    });
    assert!(fills(&mut s).contains(&BLEU));
}
