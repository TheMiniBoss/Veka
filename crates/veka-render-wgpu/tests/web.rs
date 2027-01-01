//! A web page is under the window: what is drawn leaves it a see-through hole, and covers it elsewhere.

use veka::prelude::*;
use veka::ui::web::set_web_engine;

#[test]
fn a_ready_page_shows_through_the_window() {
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
        Rectangle().fill(Color::rgb(1.0, 0.0, 0.0)).frame(100, 100)
    ];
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
    assert_eq!(at(300, 200), [255, 0, 0, 255], "over the page");
    assert_eq!(at(300, 3)[3], 255, "the bar");
}
