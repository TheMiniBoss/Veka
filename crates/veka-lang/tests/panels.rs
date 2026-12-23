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
