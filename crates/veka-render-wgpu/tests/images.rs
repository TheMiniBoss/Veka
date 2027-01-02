//! Offscreen rendering of images: each pixel must come from the pixels of the image.
//!
//! Without a GPU (not even a software one), the test stops without failing.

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
    // 2×1: red on the left, blue on the right.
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

    // Only the right half, in a smaller rectangle; the rest is transparent.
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

    // Half opaque: the alpha follows the opacity.
    let mut list = DrawList::new();
    list.image(&image, Rect::new(0.0, 0.0, 64.0, 64.0), toute, 0.5);
    let img = rendre(&gpu, &list);
    let p = px(&img, 8, 32);
    assert!((i32::from(p[3]) - 128).abs() <= 3, "{p:?}");
}

#[test]
fn l_alpha_de_l_image_est_respecte() {
    let Ok(gpu) = Gpu::headless() else { return };
    // A half transparent green pixel over a white background.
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
    // Blended in linear: red and blue stay well above half.
    assert!(
        p[1] > 250 && p[0] > 120 && p[0] < 200 && p[2] > 120 && p[2] < 200 && p[3] == 255,
        "{p:?}"
    );
}

#[test]
fn le_filtrage_se_choisit_par_image() {
    use veka_graphics::ImageFilter;
    let Ok(gpu) = Gpu::headless() else { return };
    let toute = Rect::new(0.0, 0.0, 1.0, 1.0);
    let rouge = [255, 0, 0, 255];
    let draw = |image: &Image, rect: Rect, filter: ImageFilter| {
        let mut list = DrawList::new();
        list.image_filtered(image, rect, toute, 1.0, filter);
        rendre(&gpu, &list)
    };
    // Enlarged (2×1 → 64×64): smoothed between red and blue in the middle, except with sharp pixels.
    let image = Image::from_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap();
    let grande = Rect::new(0.0, 0.0, 64.0, 64.0);
    let lisse = px(&draw(&image, grande, ImageFilter::Linear), 28, 32);
    assert!(!proche(lisse, rouge, 10), "{lisse:?}");
    for filter in [ImageFilter::Nearest, ImageFilter::Auto] {
        let p = px(&draw(&image, grande, filter), 28, 32);
        assert!(proche(p, rouge, 3), "{filter:?}: {p:?}");
    }
    // Reduced by half (64 red / blue columns → 32 pixels): each pixel falls between two columns; smoothed
    // (Linear, Auto) it mixes both, sharp it takes one.
    let colonnes: Vec<u8> = (0..64)
        .flat_map(|x| {
            if x % 2 == 0 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        })
        .collect();
    let image = Image::from_rgba(64, 1, colonnes).unwrap();
    let petite = Rect::new(0.0, 0.0, 32.0, 32.0);
    let pur = |p: [u8; 4]| proche(p, rouge, 3) || proche(p, [0, 0, 255, 255], 3);
    let p = px(&draw(&image, petite, ImageFilter::Nearest), 10, 10);
    assert!(pur(p), "{p:?}");
    for filter in [ImageFilter::Linear, ImageFilter::Auto] {
        let p = px(&draw(&image, petite, filter), 10, 10);
        assert!(!pur(p), "{filter:?}: {p:?}");
    }
}

/// An image turns, leans and flips with its view: its pixels move, not only the box around it.
#[test]
fn an_image_turns_with_its_view() {
    use veka_foundation::Transform2D;
    use veka_graphics::DrawCommand;
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no GPU, test skipped");
        return;
    };
    // Red, green / blue, white.
    let image = Image::from_rgba(
        2,
        2,
        vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255],
    )
    .unwrap();
    let whole = Rect::new(0.0, 0.0, 1.0, 1.0);
    let draw = |around: Transform2D| {
        let center = |x: f32, y: f32| Transform2D::translation(x, y);
        let mut list = DrawList::new();
        list.push(DrawCommand::PushTransform(
            center(-32.0, -32.0).then(&around).then(&center(32.0, 32.0)),
        ));
        list.image(&image, Rect::new(16.0, 16.0, 32.0, 32.0), whole, 1.0);
        list.push(DrawCommand::PopTransform);
        rendre(&gpu, &list)
    };
    let (red, green) = ([255, 0, 0, 255], [0, 255, 0, 255]);
    let (blue, white, clear) = ([0, 0, 255, 255], [255; 4], [0; 4]);
    let corners = |img: &[u8]| [(20, 20), (44, 20), (20, 44), (44, 44)].map(|(x, y)| px(img, x, y));
    let same = |img: &[u8], wanted: [[u8; 4]; 4]| {
        let got = corners(img);
        assert!(
            got.iter().zip(wanted).all(|(&a, b)| proche(a, b, 3)),
            "{got:?} {wanted:?}"
        );
    };
    let turned = |degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Transform2D {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            tx: 0.0,
            ty: 0.0,
        }
    };
    same(&draw(turned(0.0)), [red, green, blue, white]);
    // A quarter turn, clockwise: the left side comes on top.
    same(&draw(turned(90.0)), [blue, red, white, green]);
    same(&draw(turned(180.0)), [white, blue, green, red]);
    let flipped = Transform2D {
        a: -1.0,
        ..turned(0.0)
    };
    same(&draw(flipped), [green, red, white, blue]);
    // An eighth: a diamond, whole, with its red corner on top.
    let img = draw(turned(45.0));
    assert!(proche(px(&img, 32, 14), red, 3), "{:?}", px(&img, 32, 14));
    assert!(proche(px(&img, 50, 32), green, 3), "{:?}", px(&img, 50, 32));
    for (x, y) in [(17, 17), (46, 17), (17, 46), (46, 46)] {
        assert!(proche(px(&img, x, y), clear, 3), "{:?}", px(&img, x, y));
    }
}
