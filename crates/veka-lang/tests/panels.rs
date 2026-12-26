//! `GroupBox` and `.material(.panel)` in `.vk`.

use veka_graphics::{BackdropEffect, DrawCommand, MaterialKind};
use veka_lang::Program;
use veka_ui::prelude::*;

const SOURCE: &str = r#"
view App {
    VStack(spacing: .medium) {
        GroupBox("Account") {
            Text("Name")
            Text("Mail")
        }
        GroupBox {
            Text("Untitled")
        }
        Text("Pill")
            .padding(.small)
            .material(.panel)
    }
}
"#;

#[test]
fn a_panel_closes_from_its_header() {
    let program = Program::new(
        r#"
view App {
    @State var open = true
    VStack {
        if open {
            Panel("Inspector", isPresented: $open, margin: 4) {
                PanelHeader { Text("Tabs") }
                Text("Spacing")
            }
        }
        Text(open ? "open" : "closed")
    }
}
"#,
    );
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut s = Surface::new(program.view("App"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.texts()[..3], ["Inspector", "Tabs", "Spacing"]);
    assert_eq!(s.rects_of("Panel")[0].x(), 4.0);
    let position = s.rects_of("Button")[0].center();
    let button = veka_ui::PointerButton::Primary;
    s.handle(veka_ui::InputEvent::PointerMoved { position });
    s.handle(veka_ui::InputEvent::PointerDown { position, button });
    s.handle(veka_ui::InputEvent::PointerUp { position, button });
    s.frame();
    assert_eq!(s.texts(), ["closed"]);
    assert_eq!(Program::take_runtime_error(), None);
}

#[test]
fn cards_and_panels_are_still_matter() {
    let program = Program::new(SOURCE);
    let errors: Vec<String> = program.errors().iter().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let mut s = Surface::new(program.view("App"));
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    let speeds: Vec<f32> = s
        .draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                MaterialKind::AbstractWaves(w) => Some(w.speed),
                #[allow(unreachable_patterns)]
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(speeds, [0.0, 0.0, 0.0]);
    assert!(!s.is_animating());
    for text in ["Account", "Name", "Mail", "Untitled", "Pill"] {
        assert!(s.texts().iter().any(|t| t == text), "{text}");
    }
}

#[test]
fn a_panel_keeps_its_quiet_waves_with_settings_of_its_own() {
    let program = Program::new(
        r#"
view App {
    VStack {
        Text("A").material(.panel)
        Text("B").material(.panel(cornerRadius: 24, elastic: true))
    }
}
"#,
    );
    assert!(program.errors().is_empty(), "{:?}", program.errors());
    let mut s = Surface::new(program.view("App"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert_eq!(Program::take_runtime_error(), None);
    let found: Vec<_> = s
        .draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                shape,
                effect: BackdropEffect::Material(m),
                ..
            } => match &m.kind {
                MaterialKind::AbstractWaves(w) => Some((*shape, *w)),
                #[allow(unreachable_patterns)]
                _ => None,
            },
            _ => None,
        })
        .collect();
    let [(plain, a), (round, b)] = &found[..] else {
        panic!("{found:?}")
    };
    assert_eq!(a.amplitude, b.amplitude);
    assert_eq!(a.wave_size, b.wave_size);
    assert_eq!(a.tuning, b.tuning);
    assert_ne!(plain, round);
    let wrong = Program::new("view App { Text(\"A\").material(.panel(corner: 24)) }");
    let mut s = Surface::new(wrong.view("App"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    let said = s.texts().join(" ");
    assert!(said.contains("unknown setting `corner`"), "{said}");
}
