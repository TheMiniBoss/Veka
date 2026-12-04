//! Rendu hors écran des images : chaque pixel doit venir des pixels de l'image.
//!
//! Sans GPU (ni logiciel), le test s'arrête sans échouer.

use veka_foundation::Rect;
use veka_graphics::{DrawList, Image};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: u32 = 64;

fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn proche(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tol)
}

fn rendre(gpu: &Gpu, list: &DrawList) -> Vec<u8> {
    render_to_rgba(
        gpu,
        list,
        FrameInfo {
            width: W,
            height: W,
            scale: 1.0,
        },
    )
}

#[test]
fn une_image_se_pose_et_se_recadre() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("pas de GPU, test ignoré");
        return;
    };
    // 2×1 : rouge à gauche, bleu à droite.
    let image = Image::from_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
    let toute = Rect::new(0.0, 0.0, 1.0, 1.0);
    let mut list = DrawList::new();
    list.image(&image, Rect::new(0.0, 0.0, 64.0, 64.0), toute, 1.0);
    let img = rendre(&gpu, &list);
    assert!(
        proche(px(&img, 8, 32), [255, 0, 0, 255], 3),
        "{:?}",
        px(&img, 8, 32)
    );
    assert!(
        proche(px(&img, 56, 32), [0, 0, 255, 255], 3),
        "{:?}",
        px(&img, 56, 32)
    );

    // Seule la moitié droite, dans un rectangle plus petit ; le reste est transparent.
    let mut list = DrawList::new();
    list.image(
        &image,
        Rect::new(16.0, 16.0, 32.0, 32.0),
        Rect::new(0.5, 0.0, 0.5, 1.0),
        1.0,
    );
    let img = rendre(&gpu, &list);
    assert!(proche(px(&img, 44, 44), [0, 0, 255, 255], 3));
    assert_eq!(px(&img, 4, 4)[3], 0);

    // Moitié opaque : l'alpha suit l'opacité.
    let mut list = DrawList::new();
    list.image(&image, Rect::new(0.0, 0.0, 64.0, 64.0), toute, 0.5);
    let img = rendre(&gpu, &list);
    let p = px(&img, 8, 32);
    assert!((i32::from(p[3]) - 128).abs() <= 3, "{p:?}");
}

#[test]
fn l_alpha_de_l_image_est_respecte() {
    let Ok(gpu) = Gpu::headless() else { return };
    // Un pixel vert à moitié transparent sur un fond blanc.
    let image = Image::from_rgba(1, 1, vec![0, 255, 0, 128]).unwrap();
    let mut list = DrawList::new();
    list.fill(
        veka_graphics::Shape::Rectangle,
        Rect::new(0.0, 0.0, 64.0, 64.0),
        veka_foundation::Color::rgb(1.0, 1.0, 1.0),
    );
    list.image(
        &image,
        Rect::new(0.0, 0.0, 64.0, 64.0),
        Rect::new(0.0, 0.0, 1.0, 1.0),
        1.0,
    );
    let img = rendre(&gpu, &list);
    let p = px(&img, 32, 32);
    // Mélangé en linéaire : le rouge et le bleu restent bien au-dessus de la moitié.
    assert!(
        p[1] > 250 && p[0] > 120 && p[0] < 200 && p[2] > 120 && p[2] < 200 && p[3] == 255,
        "{p:?}"
    );
}
