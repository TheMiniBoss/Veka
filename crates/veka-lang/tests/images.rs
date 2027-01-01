//! `Image` en `.vk`.

use std::rc::Rc;

use veka_graphics::DrawCommand;
use veka_lang::{Program, System, Val};
use veka_ui::prelude::*;

/// Un hôte qui sait « charger » une image de 40 × 20.
struct Fichiers;

impl System for Fichiers {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        (name == "loadImage").then(|| match args.first() {
            Some(Val::Str(p)) if &**p == "logo.png" => Ok(Val::Image(
                ImageData::from_rgba(40, 20, vec![255; 40 * 20 * 4]).unwrap(),
            )),
            _ => Err("introuvable".into()),
        })
    }
}

fn images(src: &str) -> Vec<(Rect, Rect)> {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.set_system(Rc::new(Fichiers));
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Image { rect, source, .. } => Some((*rect, *source)),
            _ => None,
        })
        .collect()
}

#[test]
fn image_par_chemin() {
    let v = images("view Vue {\n    Image(\"logo.png\")\n}\n");
    assert_eq!((v[0].0.width(), v[0].0.height()), (40.0, 20.0));
}

#[test]
fn image_redimensionnee_en_vk() {
    let v = images(
        "view Vue {\n    Image(\"logo.png\")\n        .scaledToFit()\n        .frame(width: 100, height: 100)\n}\n",
    );
    assert_eq!((v[0].0.width(), v[0].0.height()), (100.0, 50.0), "{v:?}");
    let v = images(
        "view Vue {\n    Image(\"logo.png\")\n        .resizable()\n        .aspectRatio(contentMode: .fill)\n        .frame(width: 100, height: 100)\n}\n",
    );
    assert_eq!((v[0].0.width(), v[0].0.height()), (100.0, 100.0));
    assert!(v[0].1.width() < 1.0, "{v:?}");
}

#[test]
fn image_depuis_une_valeur() {
    let v = images("view Vue {\n    @State var logo = loadImage(\"logo.png\")\n    Image(logo)\n}\n");
    assert_eq!(v.len(), 1);
}

#[test]
fn image_introuvable_est_une_erreur() {
    let p = Program::new("view Vue {\n    Image(\"absent.png\")\n}\n");
    p.set_system(Rc::new(Fichiers));
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    assert!(
        s.draw_list()
            .commands
            .iter()
            .all(|c| !matches!(c, DrawCommand::Image { .. }))
    );
}

#[test]
fn interpolation_en_vk() {
    let filtres = |m: &str| {
        let p = Program::new(&format!(
            "view Vue {{\n    Image(\"logo.png\")\n        .resizable()\n        .interpolation(.{m})\n}}\n"
        ));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        p.set_system(Rc::new(Fichiers));
        let mut s = Surface::new(p.view("Vue"));
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame()
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::Image { filter, .. } => Some(*filter),
                _ => None,
            })
            .unwrap()
    };
    use veka_graphics::ImageFilter;
    assert_eq!(filtres("none"), ImageFilter::Nearest);
    assert_eq!(filtres("high"), ImageFilter::Linear);
    assert_eq!(filtres("auto"), ImageFilter::Auto);
}

#[test]
fn image_teintee_dans_un_canvas_en_vk() {
    let p = Program::new(
        "view Vue {\n    @State var logo = loadImage(\"logo.png\")\n    Canvas { ctx, size in\n        ctx.drawImage(logo, x: 0, y: 0, width: 40, height: 20, tint: .red)\n    }\n}\n",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.set_system(Rc::new(Fichiers));
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(300.0, 300.0), 1.0);
    let tints: Vec<_> = s
        .frame()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Image { tint, .. } => Some(*tint),
            _ => None,
        })
        .collect();
    assert_eq!(tints.len(), 1);
    assert_ne!(tints[0], Color::White);
}

#[test]
fn a_picture_behind_the_window_in_vk() {
    let show = |args: &str| {
        let p = Program::new(&format!(
            "view Vue {{\n    Text(\"Dock\").behindWindow({args})\n}}\n"
        ));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        p.set_system(Rc::new(Fichiers));
        let mut s = Surface::new(p.view("Vue"));
        s.resize(Size::new(300.0, 300.0), 1.0);
        s.frame().behind.as_ref().map(|b| b.rect)
    };
    let frame = "{ x: 10, y: 20, width: 400, height: 300 }";
    assert_eq!(
        show(&format!("loadImage(\"logo.png\"), {frame}")),
        Some(Rect::new(10.0, 20.0, 400.0, 300.0))
    );
    assert_eq!(show(&format!("\"logo.png\", {frame}")), None);
    assert_eq!(show("loadImage(\"logo.png\")"), None);
}
