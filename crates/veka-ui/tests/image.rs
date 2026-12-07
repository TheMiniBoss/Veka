//! `Image` : taille, proportions et commande de dessin.

use veka_graphics::DrawCommand;
use veka_ui::prelude::*;

fn image(w: u32, h: u32) -> ImageData {
    ImageData::from_rgba(w, h, vec![255; (w * h * 4) as usize]).unwrap()
}

fn rendu(view: Element, w: f32, h: f32) -> (Surface, Vec<(Rect, Rect)>) {
    let mut s = Surface::new(view);
    s.resize(Size::new(w, h), 1.0);
    let images = s
        .frame()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Image { rect, source, .. } => Some((*rect, *source)),
            _ => None,
        })
        .collect();
    (s, images)
}

#[test]
fn sans_resizable_l_image_garde_sa_taille() {
    let (s, imgs) = rendu(VStack![Image(image(40, 20)), Spacer()], 200.0, 200.0);
    assert_eq!(imgs.len(), 1);
    assert_eq!((imgs[0].0.width(), imgs[0].0.height()), (40.0, 20.0));
    assert_eq!(imgs[0].1, Rect::new(0.0, 0.0, 1.0, 1.0));
    assert_eq!(s.rects_of("Image").len(), 1);
}

#[test]
fn resizable_etire_a_la_place_proposee() {
    let (_, imgs) = rendu(Image(image(40, 20)).resizable().frame(100, 100), 200.0, 200.0);
    assert_eq!((imgs[0].0.width(), imgs[0].0.height()), (100.0, 100.0));
}

#[test]
fn scaled_to_fit_garde_les_proportions() {
    let (_, imgs) = rendu(Image(image(40, 20)).scaled_to_fit().frame(100, 100), 200.0, 200.0);
    assert_eq!((imgs[0].0.width(), imgs[0].0.height()), (100.0, 50.0), "{imgs:?}");
    // Centrée dans ses 100 × 100.
    let (_, hors) = rendu(Image(image(40, 20)).scaled_to_fit().frame(100, 100), 200.0, 200.0);
    assert_eq!(hors[0].1, Rect::new(0.0, 0.0, 1.0, 1.0));
}

#[test]
fn scaled_to_fill_coupe_ce_qui_depasse() {
    let (_, imgs) = rendu(
        Image(image(40, 20)).scaled_to_fill().frame(100, 100),
        200.0,
        200.0,
    );
    let (dest, source) = imgs[0];
    assert_eq!((dest.width(), dest.height()), (100.0, 100.0));
    // Une image deux fois plus large que haute remplit un carré en montrant la moitié de sa largeur.
    assert!(
        (source.width() - 0.5).abs() < 1e-4 && (source.height() - 1.0).abs() < 1e-4,
        "{source:?}"
    );
    assert!((source.x() - 0.25).abs() < 1e-4);
}

#[test]
fn la_largeur_donne_la_hauteur() {
    let (_, imgs) = rendu(
        VStack![
            Image(image(40, 20))
                .resizable()
                .aspect_ratio(ContentMode::Fit)
                .frame_width(80),
            Spacer()
        ],
        200.0,
        200.0,
    );
    assert_eq!((imgs[0].0.width(), imgs[0].0.height()), (80.0, 40.0), "{imgs:?}");
}

#[test]
fn interpolation_choisit_le_filtrage() {
    use veka_graphics::ImageFilter;
    let filtre = |view: Element| {
        let mut s = Surface::new(view);
        s.resize(Size::new(200.0, 200.0), 1.0);
        s.frame()
            .commands
            .iter()
            .find_map(|c| match c {
                DrawCommand::Image { filter, .. } => Some(*filter),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(filtre(Image(image(4, 4)).resizable()), ImageFilter::Linear);
    let nette = Image(image(4, 4))
        .image_region(0.0, 1.0, 1.0, 0.0)
        .interpolation(ImageFilter::Nearest);
    assert_eq!(filtre(nette.resizable().frame(100, 100)), ImageFilter::Nearest);
    assert_eq!(
        filtre(Image(image(4, 4)).interpolation(ImageFilter::Auto)),
        ImageFilter::Auto
    );
}
