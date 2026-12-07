//! Chemins (`Canvas`) : remplissage, trait, pointillés, trous et dégradés, rendus hors écran.
//!
//! Sans GPU (ni logiciel), le test s'arrête sans échouer.

use std::sync::Arc;

use veka_foundation::{Color, Point, Rect};
use veka_graphics::{DrawList, FillRule, Paint, Path, StrokeStyle};
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

const W: u32 = 64;

fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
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
fn les_chemins_se_remplissent_et_se_tracent() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("pas de GPU, test ignoré");
        return;
    };
    // Un triangle plein : dedans rouge, dehors vide, le bord en partie couvert.
    let tri = Path::polygon(&[Point::new(8.0, 8.0), Point::new(56.0, 8.0), Point::new(8.0, 56.0)]);
    let mut list = DrawList::new();
    list.fill_path(Arc::new(tri), Color::Red, FillRule::NonZero);
    let img = rendre(&gpu, &list);
    assert_eq!(px(&img, 16, 16), [255, 59, 48, 255], "rouge système");
    assert_eq!(px(&img, 50, 50)[3], 0, "hors du triangle");
    // Un bord vertical à x = 40.25 : le pixel 40 (centre 40.5) est couvert au quart.
    let mut list = DrawList::new();
    list.fill_path(
        Arc::new(Path::rect(Rect::new(8.0, 8.0, 32.25, 48.0))),
        Color::Red,
        FillRule::NonZero,
    );
    let img = rendre(&gpu, &list);
    assert_eq!(px(&img, 39, 32)[3], 255);
    let bord = px(&img, 40, 32)[3];
    assert!((40..=90).contains(&bord), "{bord}");
    assert_eq!(px(&img, 41, 32)[3], 0);

    // Un trait de 4 points sur y = 32 : plein au milieu, rien à 3 points.
    let mut list = DrawList::new();
    list.stroke_path(
        Arc::new(Path::line(Point::new(4.0, 32.0), Point::new(60.0, 32.0))),
        Color::Blue,
        StrokeStyle::new(4.0),
    );
    let img = rendre(&gpu, &list);
    assert_eq!(px(&img, 30, 31)[3], 255);
    assert_eq!(px(&img, 30, 32)[3], 255);
    assert_eq!(px(&img, 30, 35)[3], 0);
    assert_eq!(px(&img, 30, 28)[3], 0);

    // Pointillés de 8 et 8 : le premier tiret couvre x 4..12, le trou 12..20.
    let mut list = DrawList::new();
    list.stroke_path(
        Arc::new(Path::line(Point::new(4.0, 32.0), Point::new(60.0, 32.0))),
        Color::Blue,
        StrokeStyle::new(4.0).dash(vec![8.0, 8.0], 0.0),
    );
    let img = rendre(&gpu, &list);
    assert_eq!(px(&img, 8, 32)[3], 255);
    assert_eq!(px(&img, 16, 32)[3], 0);
    assert_eq!(px(&img, 24, 32)[3], 255);

    // Pair-impair : le carré intérieur est un trou.
    let mut deux = Path::rect(Rect::new(8.0, 8.0, 48.0, 48.0));
    deux.elements
        .extend(Path::rect(Rect::new(24.0, 24.0, 16.0, 16.0)).elements);
    let mut list = DrawList::new();
    list.fill_path(Arc::new(deux.clone()), Color::Green, FillRule::EvenOdd);
    let img = rendre(&gpu, &list);
    assert_eq!(px(&img, 12, 12)[3], 255);
    assert_eq!(px(&img, 32, 32)[3], 0, "trou");
    // Non nul, même sens : pas de trou.
    let mut list = DrawList::new();
    list.fill_path(Arc::new(deux), Color::Green, FillRule::NonZero);
    assert_eq!(px(&rendre(&gpu, &list), 32, 32)[3], 255);

    // Un dégradé de gauche à droite sur le cercle.
    let mut list = DrawList::new();
    list.fill_path(
        Arc::new(Path::circle(Point::new(32.0, 32.0), 28.0)),
        Paint::from(veka_colora::LinearGradient::new([Color::Red, Color::Blue])),
        FillRule::NonZero,
    );
    let img = rendre(&gpu, &list);
    let (g, d) = (px(&img, 8, 32), px(&img, 56, 32));
    assert!(g[0] > 200 && g[2] < 120, "{g:?}");
    assert!(d[2] > 200 && d[0] < 120, "{d:?}");
    assert_eq!(px(&img, 2, 2)[3], 0, "hors du cercle");
}
