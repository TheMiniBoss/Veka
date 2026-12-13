//! A `NavigationStack` on screen: the page pushed slides in from the right over the page under it.
//!
//! Without a GPU (not even a software one like lavapipe or WARP), the test stops without failing.

use veka::foundation::Instant;
use veka::prelude::*;
use veka_render_wgpu::{FrameInfo, Gpu, render_to_rgba};

fn pixel(img: &[u8], width: u32, p: Point) -> [u8; 4] {
    let i = ((p.y as u32 * width + p.x as u32) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn red(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] < 60
}

fn blue(p: [u8; 4]) -> bool {
    p[2] > 200 && p[0] < 60 && p[1] < 60
}

#[test]
fn une_page_glisse_depuis_la_droite() {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("no GPU, test skipped: {e:?}");
            return;
        }
    };
    let path: std::rc::Rc<std::cell::Cell<Option<State<Vec<i64>>>>> = Default::default();
    let p = path.clone();
    let view = component(move || {
        let state = State::new(Vec::<i64>::new());
        p.set(Some(state));
        NavigationStackPath(
            state,
            Rectangle()
                .fill(Color::hex(0xff0000))
                .navigation_destination(|_: i64| Rectangle().fill(Color::hex(0x0000ff)).into_element()),
        )
    });
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    let at = |t: f64| Instant::from_nanos((t * 1e9) as u64);
    s.frame_at(at(1.0));
    path.get().unwrap().set(vec![1]);
    let frame = FrameInfo {
        width: 400,
        height: 300,
        scale: 1.0,
    };
    // Half way: the new page covers the right of the window, the old one is still on the left.
    s.frame_at(at(1.0));
    s.frame_at(at(1.0 + 0.016));
    let list = s.frame_at(at(1.0 + 0.12)).clone();
    let img = render_to_rgba(&gpu, &list, frame);
    let (left, right) = (
        pixel(&img, 400, Point::new(20.0, 200.0)),
        pixel(&img, 400, Point::new(380.0, 200.0)),
    );
    assert!(red(left), "{left:?}");
    assert!(blue(right), "{right:?}");
    // At the end, the new page alone.
    for i in 0..60 {
        s.frame_at(at(1.2 + i as f64 * 0.016));
    }
    let list = s.frame_at(at(2.5)).clone();
    let img = render_to_rgba(&gpu, &list, frame);
    let left = pixel(&img, 400, Point::new(20.0, 200.0));
    assert!(blue(left), "{left:?}");
}
