use veka_ui::{VideoLook, VideoMode, VideoStereo};

use super::*;

#[test]
fn a_url_is_a_file_or_not() {
    for (url, path) in [
        ("film.mp4", Some("film.mp4")),
        ("C:\\Videos\\100% VR.mp4", Some("C:\\Videos\\100% VR.mp4")),
        ("file:///home/a%20b/%C3%A9t%C3%A9.mp4", Some("/home/a b/été.mp4")),
        ("file:///C:/Videos/a.mp4", Some("C:/Videos/a.mp4")),
        ("file://localhost/a%zz.mp4%", Some("/a%zz.mp4%")),
        ("https://example.com/a.mp4", None),
    ] {
        assert_eq!(local_path(url), path.map(PathBuf::from), "{url}");
    }
}

#[test]
fn the_subtitles_beside_a_video_are_found() {
    let folder = std::env::temp_dir().join(format!("veka-subtitles-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (name, text) in [
        ("film.mp4", &b""[..]),
        ("film.srt", b"one"),
        ("film.en.VTT", b"\xff\xfet\0w\0o\0"),
        ("film_fr.srt", b"\xe9t\xe9"),
        ("film2.srt", b"another film"),
        ("film.txt", b"no"),
    ] {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let found = subtitles_beside(&folder.join("film.mp4"));
    std::fs::remove_dir_all(&folder).unwrap();
    let found: Vec<(&str, &str)> = found.iter().map(|(n, t)| (&n[..], &t[..])).collect();
    assert_eq!(found, [("Subtitles", "one"), ("en", "two"), ("fr", "été")]);
}

#[test]
fn a_picture_is_drawn_as_the_core_says() {
    let mut p = VideoPicture {
        mode: VideoMode::new(VideoProjection::Flat, VideoStereo::Mono),
        aspect: 2.0,
        look: VideoLook::default(),
    };
    let flat = |p, w, h| match lens(p, Size::new(w, h)) {
        VideoLens::Flat { size, center } => (size, center),
        l => panic!("{l:?}"),
    };
    assert_eq!(flat(p, 400.0, 100.0), ([0.5, 1.0], [0.5, 0.5]));
    assert_eq!(flat(p, 200.0, 101.0), ([1.0, 1.0], [0.5, 0.5]), "rounded");
    p.look.zoom = 2.0;
    p.look.pan.x = 9.0;
    assert_eq!(flat(p, 200.0, 100.0), ([2.0, 2.0], [0.75, 0.5]));
    p.mode.projection = VideoProjection::Fisheye200;
    p.look.yaw = 45.0;
    let VideoLens::Sphere { kind, yaw, .. } = lens(p, Size::new(200.0, 100.0)) else {
        panic!("seen from inside");
    };
    assert_eq!(kind, VideoSphere::Fisheye(200f32.to_radians()));
    assert!((yaw - 45f32.to_radians()).abs() < 1e-6);
}
