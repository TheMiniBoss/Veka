//! `AsyncImage`: images fetched from a web address, kept in memory and shared.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use veka_ui::prelude::*;
use veka_ui::{
    ImageRequest, clear_image_cache, image_cache_size, reload_image, set_image_cache_limit,
    set_image_fetcher, set_image_waker, take_image_requests,
};

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn picture(width: u32, height: u32) -> ImageData {
    ImageData::from_rgba(width, height, vec![200; (width * height * 4) as usize]).unwrap()
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    let mut w = enc.write_header().unwrap();
    w.write_image_data(&vec![120; (width * height * 4) as usize])
        .unwrap();
    w.finish().unwrap();
    out
}

#[test]
fn a_wheel_turns_until_the_image_is_there_then_it_shows_at_its_size() {
    let mut s = surface(AsyncImage("https://example.com/a.png"));
    assert_eq!(s.rects_of("ProgressView").len(), 1);
    assert!(s.rects_of("Image").is_empty());
    let mut asked = take_image_requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].url(), "https://example.com/a.png");
    // Answered from another thread, as the system does.
    let request = asked.remove(0);
    std::thread::spawn(move || request.finish(&png(40, 30)))
        .join()
        .unwrap();
    assert!(s.needs_frame());
    s.frame();
    let image = s.rects_of("Image");
    assert_eq!(image.len(), 1);
    assert_eq!((image[0].width(), image[0].height()), (40.0, 30.0));
    assert!(s.rects_of("ProgressView").is_empty());
}

#[test]
fn the_scale_halves_a_retina_picture_and_content_can_fit_it() {
    let mut s = surface(VStack![
        AsyncImage("https://example.com/b.png").scale(2.0),
        AsyncImage("https://example.com/b.png")
            .content(|i| i.resizable().scaled_to_fit())
            .placeholder(Rectangle())
            .into_element()
            .frame(50, 50),
    ]);
    assert_eq!(s.rects_of("Rectangle").len(), 1);
    // Both views share one request.
    let asked = take_image_requests();
    assert_eq!(asked.len(), 1);
    asked.into_iter().next().unwrap().finish_image(picture(80, 40));
    s.frame();
    let images = s.rects_of("Image");
    assert_eq!(images.len(), 2);
    assert_eq!((images[0].width(), images[0].height()), (40.0, 20.0));
    assert_eq!((images[1].width(), images[1].height()), (50.0, 25.0));
}

#[test]
fn the_phases_say_why_it_failed_and_a_reload_fetches_it_again() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let mut s = surface(
        AsyncImage("https://example.com/missing.png").phases(move |phase| {
            log.borrow_mut().push(format!("{phase:?}"));
            match phase {
                AsyncImagePhase::Empty => ProgressView(),
                AsyncImagePhase::Success(image) => image.clone(),
                AsyncImagePhase::Failure(e) => Text(e.clone()),
            }
        }),
    );
    take_image_requests().remove(0).fail("404 Not Found");
    s.frame();
    assert_eq!(*seen.borrow(), ["Empty", "Failure(\"404 Not Found\")"]);
    assert_eq!(s.rects_of("Text").len(), 1);
    // Bytes that are not an image fail too.
    reload_image("https://example.com/missing.png");
    s.frame();
    take_image_requests().remove(0).finish(b"<html>");
    s.frame();
    assert!(
        seen.borrow()
            .last()
            .unwrap()
            .starts_with("Failure(\"unknown image format")
    );
    // A request dropped unanswered fails instead of waiting forever.
    reload_image("https://example.com/missing.png");
    s.frame();
    drop(take_image_requests());
    s.frame();
    assert_eq!(
        seen.borrow().last().unwrap(),
        "Failure(\"the request was dropped\")"
    );
}

#[test]
fn a_second_view_of_the_same_address_shows_it_at_once() {
    let mut s = surface(AsyncImage("https://example.com/c.png"));
    take_image_requests().remove(0).finish_image(picture(10, 10));
    s.frame();
    let s2 = surface(AsyncImage("https://example.com/c.png"));
    assert_eq!(s2.rects_of("Image").len(), 1);
    assert!(take_image_requests().is_empty());
}

#[test]
fn the_cache_forgets_the_oldest_images_beyond_its_limit() {
    clear_image_cache();
    let fetched = Rc::new(RefCell::new(Vec::new()));
    let f = fetched.clone();
    set_image_fetcher(Some(Rc::new(move |r: ImageRequest| {
        f.borrow_mut().push(r.url().to_owned());
        r.finish_image(picture(100, 100)); // 40 000 bytes
    })));
    set_image_cache_limit(100_000);
    let _a = surface(AsyncImage("https://example.com/1.png"));
    let _b = surface(AsyncImage("https://example.com/2.png"));
    assert_eq!(image_cache_size(), 80_000);
    // A third one pushes out the first.
    let _c = surface(AsyncImage("https://example.com/3.png"));
    assert_eq!(image_cache_size(), 80_000);
    let _a2 = surface(AsyncImage("https://example.com/1.png"));
    let _b2 = surface(AsyncImage("https://example.com/3.png"));
    assert_eq!(
        *fetched.borrow(),
        [
            "https://example.com/1.png",
            "https://example.com/2.png",
            "https://example.com/3.png",
            "https://example.com/1.png"
        ]
    );
    // Answered at once, the image is there at the first frame.
    assert_eq!(_a2.rects_of("Image").len(), 1);
    set_image_fetcher(None);
    set_image_cache_limit(64 * 1024 * 1024);
}

#[test]
fn an_image_arriving_on_another_thread_wakes_the_app_and_fades_in() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = wakes.clone();
    set_image_waker(Some(Arc::new(move || {
        w.fetch_add(1, Ordering::SeqCst);
    })));
    let mut s = surface(AsyncImage("https://example.com/d.png").animation(Animation::ease_in_out(0.3)));
    let request = take_image_requests().remove(0);
    std::thread::spawn(move || request.finish_image(picture(20, 20)))
        .join()
        .unwrap();
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    s.frame_at(veka_foundation::Instant::from_nanos(1_000_000_000));
    assert_eq!(s.rects_of("Image").len(), 1);
    assert!(s.is_animating());
    set_image_waker(None);
    // Without an animation, it is there at once.
    let mut s = surface(AsyncImage("https://example.com/e.png"));
    take_image_requests().remove(0).finish_image(picture(20, 20));
    s.frame_at(veka_foundation::Instant::from_nanos(1_000_000_000));
    assert!(!s.is_animating());
}

#[test]
fn an_empty_address_fetches_nothing() {
    let s = surface(AsyncImage(""));
    assert_eq!(s.rects_of("ProgressView").len(), 1);
    assert!(take_image_requests().is_empty());
}
