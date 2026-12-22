//! `.colorEffect`, `.distortionEffect` and `.layerEffect` in `.vk`: the source read from a file, the
//! arguments given to the shader.

use std::sync::Arc;

use veka_lang::Program;
use veka_ui::{Color, DrawList, ShaderArg, ShaderEffect, ShaderKind, Size, Surface};

fn effects(list: &DrawList) -> Vec<Arc<ShaderEffect>> {
    list.commands
        .iter()
        .filter_map(|c| match c {
            veka_graphics::DrawCommand::PushShader { effect, .. } => Some(effect.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_shader_takes_the_file_and_the_arguments() {
    let p = Program::with_loader(
        r#"view Main {
    Text("Hello").colorEffect(source("tint.wgsl"), args: [0.5, [1, 2], #FF0000])
    Rectangle().distortionEffect("wave", function: "ripple", maxSampleOffset: 8)
}"#,
        veka_ui::schema::Schema::builtin(),
        |path| Ok(format!("// {path}")),
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Main"));
    s.resize(Size::new(200.0, 100.0), 1.0);
    let found = effects(s.frame());
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].kind, ShaderKind::Color);
    assert_eq!(&*found[0].shader.source, "// tint.wgsl");
    assert_eq!(&*found[0].shader.function, "effect");
    assert_eq!(
        found[0].shader.args,
        vec![
            ShaderArg::Float(0.5),
            ShaderArg::Float2(1.0, 2.0),
            ShaderArg::Color(Color::rgb(1.0, 0.0, 0.0)),
        ]
    );
    assert_eq!(found[1].kind, ShaderKind::Distortion);
    assert_eq!(&*found[1].shader.function, "ripple");
    assert_eq!(found[1].max_sample_offset, Size::new(8.0, 8.0));
}
