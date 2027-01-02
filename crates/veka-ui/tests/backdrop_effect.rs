//! Shaders over the backdrop: groups that merge, the pointer, without transparency.

use veka_graphics::{BackdropEffect, DrawCommand};
use veka_ui::prelude::*;
use veka_ui::views::BackdropShader;
use veka_ui::{InputEvent, Surface};

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 200.0), 1.0);
    s.frame();
    s
}

/// A surface that gives its tint.
fn plain() -> BackdropShader {
    BackdropShader::new(Shader::new("fn effect(p: vec2f) -> vec4f { return tint(); }"))
}

fn surfaces(s: &Surface) -> Vec<veka_graphics::BackdropShaderEffect> {
    s.draw_list()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Backdrop {
                effect: BackdropEffect::Shader(e),
                ..
            } => Some((**e).clone()),
            _ => None,
        })
        .collect()
}

fn barre(spacing: f32) -> Element {
    HStack![spacing: spacing;
        Text("A").padding(10).backdrop_effect(plain()),
        Text("B").padding(10).backdrop_effect(plain()).offset(0.0, 4.0),
        Text("C").padding(10).backdrop_effect(plain()),
    ]
    .backdrop_effect_group(12.0, plain())
}

#[test]
fn un_groupe_donne_une_seule_surface() {
    let s = surface(barre(2.0));
    let v = surfaces(&s);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].shapes.len(), 3);
    assert_eq!(v[0].smoothness, 12.0);
    assert!(!s.draw_list().commands.iter().any(|c| matches!(
        c,
        DrawCommand::Backdrop {
            effect: BackdropEffect::Member,
            ..
        }
    )));
    // The surface is drawn before the content of the buttons (the text stays on top).
    let first_surface = s
        .draw_list()
        .commands
        .iter()
        .position(|c| matches!(c, DrawCommand::Backdrop { .. }))
        .unwrap();
    let first_text = s
        .draw_list()
        .commands
        .iter()
        .position(|c| matches!(c, DrawCommand::Glyphs(_)))
        .unwrap();
    assert!(first_surface < first_text);
    // The shapes follow the buttons, the `offset` of B included (space of the group).
    let (a, b) = (v[0].shapes[0].rect, v[0].shapes[1].rect);
    assert!(b.x() > a.max_x());
    assert!((b.y() - a.y() - 4.0).abs() < 0.01, "{a:?} {b:?}");
}

#[test]
fn alone_each_effect_has_its_shape_and_its_settings() {
    let s = surface(
        HStack![spacing: 8;
            Text("A").padding(10).backdrop_effect(plain()),
            Text("B").padding(10).backdrop_effect(
                plain().blur(8.0).margin(4.0).tint(Color::Red, 0.5).shape(Shape::Circle)
            ),
        ]
        .into_element(),
    );
    let v = surfaces(&s);
    assert_eq!(v.len(), 2);
    assert!(v.iter().all(|e| e.shapes.is_empty()));
    assert_eq!((v[1].blur, v[1].margin, v[1].tint_amount), (8.0, 4.0, 0.5));
    assert_eq!(v[1].tint, Color::Red);
}

#[test]
fn the_arguments_of_the_shader_animate() {
    let near = std::rc::Rc::new(std::cell::Cell::new(None::<State<bool>>));
    let n = near.clone();
    let mut s = Surface::new(component(move || {
        let on = State::new(false);
        n.set(Some(on));
        let amount = if on.get() { 1.0 } else { 0.0 };
        let shader = Shader::new("fn effect(p: vec2f, a: f32) -> vec4f { return tint() * a; }").float(amount);
        Text("A").backdrop_effect(BackdropShader::new(shader))
    }));
    s.resize(Size::new(200.0, 100.0), 1.0);
    let at = |s: &mut Surface, ms: u64| {
        s.frame_at(veka_foundation::Instant::from_nanos(ms * 1_000_000));
        match surfaces(s)[0].shader.args[0] {
            veka_ui::ShaderArg::Float(v) => v,
            _ => f32::NAN,
        }
    };
    assert_eq!(at(&mut s, 0), 0.0);
    with_animation(Animation::linear(1.0), || near.get().unwrap().set(true));
    at(&mut s, 16);
    let middle = at(&mut s, 516);
    assert!((0.3..0.7).contains(&middle), "{middle}");
    assert_eq!(at(&mut s, 1500), 1.0);
}

#[test]
fn le_pointeur_n_eveille_que_les_effets_interactifs() {
    let mut s = surface(Text("A").padding(10).backdrop_effect(plain()));
    assert!(!s.handle(InputEvent::PointerMoved {
        position: Point::new(5.0, 5.0)
    }));
    let mut s = surface(Text("A").padding(10).backdrop_effect(plain().interactive(true)));
    assert!(s.handle(InputEvent::PointerMoved {
        position: Point::new(5.0, 5.0)
    }));
    s.frame();
    assert_eq!(s.draw_list().pointer, Some(Point::new(5.0, 5.0)));
    assert!(s.handle(InputEvent::PointerLeft));
    s.frame();
    assert_eq!(s.draw_list().pointer, None);
}

#[test]
fn reduire_la_transparence_donne_des_teintes_unies() {
    let mut s = Surface::new(
        VStack![spacing: 8;
            barre(2.0),
            Text("D").backdrop_effect(plain()),
            Text("E").backdrop_blur(20.0),
        ]
        .into_element(),
    );
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.set_reduce_transparency(true);
    s.frame();
    let cmds = &s.draw_list().commands;
    assert!(!cmds.iter().any(|c| matches!(c, DrawCommand::Backdrop { .. })));
    // The three shapes of the group, the lone surface and the blurred one: five plain tints (plus the text).
    let fills = cmds
        .iter()
        .filter(|c| matches!(c, DrawCommand::FillShape { .. }))
        .count();
    assert!(fills >= 5, "{}", s.draw_list());
}
