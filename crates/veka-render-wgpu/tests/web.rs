//! A web page is under the window: what is drawn leaves it a see-through hole, and covers it elsewhere.

use veka::prelude::*;
use veka::ui::web::set_web_engine;

#[test]
fn a_ready_page_shows_through_the_window() {
    shows_through(false);
}

#[test]
fn a_ready_page_shows_through_the_layer_of_the_content() {
    shows_through(true);
}

/// A material over a page takes its colors, once the engine gives its picture.
#[test]
fn a_material_bends_the_page() {
    let Ok(gpu) = veka_render_wgpu::Gpu::headless() else {
        return;
    };
    set_web_engine(true);
    let page = WebPage::new();
    page.update_info(|i| i.is_ready = true);
    let view = ZStack![
        WebView(&page),
        Text("").frame(200, 200).material(Material::regular())
    ];
    let mut s = Surface::new(view.window_ambient_background());
    s.resize(Size::new(600.0, 400.0), 1.0);
    let mut center = |rgba: Option<[u8; 4]>| {
        page.update_info(|i| {
            i.picture = rgba.map(|p| veka::graphics::Image::from_rgba(1, 1, p.to_vec()).unwrap());
        });
        for _ in 0..3 {
            s.frame();
        }
        assert!(s.web_pages()[0].covered);
        let list = s.frame().clone();
        let frame = veka_render_wgpu::FrameInfo {
            width: 600,
            height: 400,
            scale: 1.0,
        };
        let img = veka_render_wgpu::render_to_rgba(&gpu, &list, frame);
        assert_eq!(img[(20 * 600 + 20) * 4 + 3], 0, "the picture itself is not drawn");
        <[u8; 4]>::try_from(&img[(200 * 600 + 300) * 4..][..4]).unwrap()
    };
    let (plain, red, black) = (
        center(None),
        center(Some([255, 0, 0, 255])),
        center(Some([0, 0, 0, 255])),
    );
    assert_eq!([plain[3], red[3], black[3]], [255; 3]);
    assert!(red[0] > red[1] + 20, "{plain:?} {red:?}");
    assert!(black[0] + 20 < plain[0], "{plain:?} {black:?}");
}

fn shows_through(blend: bool) {
    let Ok(gpu) = veka_render_wgpu::Gpu::headless() else {
        return;
    };
    set_web_engine(true);
    let page = WebPage::new();
    page.update_info(|i| i.is_ready = true);
    let other = WebPage::new();
    other.update_info(|i| i.is_ready = true);
    let scrolled = ScrollView![WebView(&other).frame(600, 400)].frame(600, 100);
    let view = ZStack![
        VStack![spacing: 0.0; WebBrowser(&page), scrolled],
        HStack![
            Rectangle().fill(Color::rgb(1.0, 0.0, 0.0)).frame(100, 100),
            Text("").frame(100, 100).material(Material::regular())
        ]
    ];
    // A view that blends with the window puts the content in a layer.
    let view = match blend {
        true => view.overlay(Rectangle().frame(4, 4).blend_mode(BlendMode::Multiply)),
        false => view.into_element(),
    };
    let mut s = Surface::new(view.window_ambient_background());
    s.resize(Size::new(600.0, 400.0), 1.0);
    for _ in 0..5 {
        s.frame();
    }
    let list = s.frame().clone();
    let (width, height) = (600, 400);
    let frame = veka_render_wgpu::FrameInfo {
        width,
        height,
        scale: 1.0,
    };
    let img = veka_render_wgpu::render_to_rgba(&gpu, &list, frame);
    let at = |x: u32, y: u32| &img[((y * width + x) * 4) as usize..][..4];
    assert_eq!(at(100, 200), [0, 0, 0, 0], "the page");
    assert_eq!(at(100, 380), [0, 0, 0, 0], "a page cut by a scroll view");
    assert_eq!(at(240, 200), [255, 0, 0, 255], "over the page");
    if !blend {
        assert_eq!(at(355, 200)[3], 255, "a material over the page is solid");
    }
    assert_eq!(at(300, 3)[3], 255, "the bar");
}
