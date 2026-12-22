//! `AsyncImage` in `.vk`, as the site's guide "Images distantes" writes it.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::take_image_requests;

const VUE: &str = r#"view Vue {
    VStack {
        AsyncImage(url: "https://example.com/logo.png", scale: 2)
        AsyncImage(url: "https://example.com/photo.jpg", animated: true) { phase in
            if phase.isSuccess {
                Image(phase.image, scale: phase.scale).resizable().scaledToFit()
            } else if phase.isFailure {
                Text("Failed: \(phase.error)")
            } else {
                ProgressView()
            }
        }
        .frame(width: 100, height: 100)
    }
}
"#;

fn picture(width: u32, height: u32) -> ImageData {
    ImageData::from_rgba(width, height, vec![90; (width * height * 4) as usize]).unwrap()
}

#[test]
fn images_distantes_en_vk() {
    let p = Program::new(VUE);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.rects_of("ProgressView").len(), 2);
    let mut asked = take_image_requests();
    assert_eq!(asked.len(), 2);
    let photo = asked.remove(1);
    assert_eq!(photo.url(), "https://example.com/photo.jpg");
    asked.remove(0).finish_image(picture(64, 32));
    s.frame();
    let images = s.rects_of("Image");
    assert_eq!(images.len(), 1);
    assert_eq!((images[0].width(), images[0].height()), (32.0, 16.0));
    photo.fail("HTTP 500");
    s.frame();
    assert!(
        s.texts().iter().any(|t| t == "Failed: HTTP 500"),
        "{:?}",
        s.texts()
    );
}

#[test]
fn the_phase_shows_the_image_fitted() {
    let p = Program::new(VUE);
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    for r in take_image_requests() {
        r.finish_image(picture(200, 100));
    }
    s.frame();
    let images = s.rects_of("Image");
    assert_eq!(images.len(), 2);
    assert_eq!((images[1].width(), images[1].height()), (100.0, 50.0));
}
