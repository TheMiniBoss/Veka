//! The `anima` example rendered offscreen, frame by frame: start, middle and end of the animations.
//! `VEKA_DUMP_DIR=folder` writes the raw images (RGBA) there.

#[allow(dead_code)]
#[path = "../../veka/examples/anima.rs"]
mod exemple;

use veka::foundation::Instant;
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

fn clic(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
}

#[test]
fn anima_image_par_image() {
    let gpu = match Gpu::headless() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("pas de GPU, test ignoré : {e:?}");
            return;
        }
    };
    let (w, h, scale) = (860u32, 720u32, 1.0);
    let mut s = Surface::new(component(exemple::vue));
    s.resize(Size::new(w as f32, h as f32), scale);
    let t = |s: &mut Surface, secs: f64| s.frame_at(Instant::from_nanos((secs * 1e9) as u64)).clone();
    let rendu = |list: &veka::graphics::DrawList| {
        render_to_rgba(
            &gpu,
            list,
            FrameInfo {
                width: w,
                height: h,
                scale,
            },
        )
    };
    t(&mut s, 0.0);
    assert!(s.is_animating(), "la pulsation tourne en boucle");
    // Chaud, Lancer, Déplacer, Pause (the pulse), Ajouter, Retirer.
    let boutons = s.rects_of("Button");
    assert_eq!(boutons.len(), 6, "{boutons:?}");
    clic(&mut s, boutons[3].center());
    // The highlight and the drop of matter under the pointer settle, and the wave of the press ends.
    for i in 0..300 {
        t(&mut s, f64::from(i) / 60.0);
    }
    let depart = rendu(&t(&mut s, 5.0));
    assert!(!s.is_animating(), "rien ne bouge au repos");
    assert!(s.texts().contains(&"Lecture".to_string()));

    // The card, then "Chaud", "Lancer les courbes", "Déplacer" and "Ajouter".
    let carte = s.rects_of("onTapGesture")[0].center();
    clic(&mut s, carte);
    for b in [0usize, 1, 2, 4] {
        let b = s.rects_of("Button")[b].center();
        clic(&mut s, b);
    }
    t(&mut s, 5.0);
    assert!(s.is_animating());
    let milieu = rendu(&t(&mut s, 5.25));
    // The highlights under the pointer settle too.
    for i in 0..300 {
        t(&mut s, 7.0 + f64::from(i) / 60.0);
    }
    let fin_list = t(&mut s, 12.0);
    assert!(!s.is_animating(), "tout est fini");
    let fin = rendu(&fin_list);
    assert_ne!(depart, milieu);
    assert_ne!(milieu, fin);
    assert_eq!(s.texts().iter().filter(|t| t.starts_with("Élément")).count(), 4);
    if let Ok(dir) = std::env::var("VEKA_DUMP_DIR") {
        for (nom, img) in [("depart", &depart), ("milieu", &milieu), ("fin", &fin)] {
            std::fs::write(format!("{dir}/anima_{nom}.rgba"), img).unwrap();
        }
    }
}
