//! A real video played by the system and shown by `VideoView`: its corners have their colors, it plays, seeks and
//! ends. Without the harness of Rust, which runs the tests away from the main thread.

use std::time::{Duration, Instant};

use veka_render_wgpu::{FrameInfo, Gpu, Painter, gpu_views, read_back};
use veka_ui::prelude::*;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

/// Lets the system work on the main thread for a moment.
fn breathe() {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreFoundation", kind = "framework")]
        unsafe extern "C" {
            static kCFRunLoopDefaultMode: *const std::ffi::c_void;
            fn CFRunLoopRunInMode(mode: *const std::ffi::c_void, seconds: f64, once: u8) -> i32;
        }
        // SAFETY: the run loop of this thread, for 10 ms.
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.01, 0) };
    }
    std::thread::sleep(Duration::from_millis(5));
    veka_ui::run_main_thread();
}

struct Show {
    gpu: Gpu,
    painter: Painter,
    surface: Surface,
    target: wgpu::Texture,
    size: (u32, u32),
    video: Video,
}

impl Show {
    fn new(gpu: &Gpu, name: &str, size: (u32, u32)) -> Self {
        let video = Video::new(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR")));
        let mut surface = Surface::new(VideoView(&video));
        surface.resize(Size::new(size.0 as f32, size.1 as f32), 1.0);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            painter: Painter::new(&gpu.device, format),
            gpu: gpu.clone(),
            surface,
            target,
            size,
            video,
        }
    }

    /// The colors of the points asked, in parts of the view.
    fn colors(&mut self, at: &[[f32; 2]]) -> Vec<[u8; 3]> {
        self.surface.frame();
        let list = self.surface.draw_list();
        gpu_views::prepare(&self.gpu, &mut self.painter, 0, list, 1.0, 0.0);
        let (width, height) = self.size;
        let info = FrameInfo {
            width,
            height,
            scale: 1.0,
        };
        let view = self.target.create_view(&Default::default());
        self.painter
            .draw(&self.gpu.device, &self.gpu.queue, list, info, &view);
        let px = read_back(&self.gpu, &self.target, width, height);
        at.iter()
            .map(|p| {
                let (x, y) = ((p[0] * width as f32) as usize, (p[1] * height as f32) as usize);
                let i = (y * width as usize + x) * 4;
                [px[i], px[i + 1], px[i + 2]]
            })
            .collect()
    }

    fn wait(&mut self, what: &str, until: impl Fn(&mut Self) -> bool) {
        let start = Instant::now();
        while !until(self) {
            if let VideoStatus::Failed(why) = self.video.status() {
                panic!("{what}: {why}");
            }
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "{what}: nothing came ({:?}, {} s)",
                self.video,
                self.video.time()
            );
            breathe();
        }
        println!("{what}: {} ms", start.elapsed().as_millis());
    }

    fn wait_for(&mut self, what: &str, at: &[[f32; 2]], colors: &[[u8; 3]]) {
        let last = std::cell::RefCell::new(Vec::new());
        let start = Instant::now();
        self.wait(what, |s| {
            let seen = s.colors(at);
            // Near enough: video is compressed, and its colors are converted.
            let same = seen
                .iter()
                .zip(colors)
                .all(|(a, b)| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) < 40));
            *last.borrow_mut() = seen;
            assert!(
                same || start.elapsed() < Duration::from_secs(20),
                "{what}: {:?} instead of {colors:?}",
                last.borrow()
            );
            same
        });
    }
}

fn main() {
    // `cargo test some_other_test` runs every test program.
    if std::env::args()
        .skip(1)
        .any(|a| a == "--list" || !(a.starts_with('-') || "video".contains(&a[..])))
    {
        return;
    }
    if !cfg!(any(windows, target_os = "macos")) {
        println!("video: no engine on this system, not tested");
        return;
    }
    let gpu = Gpu::headless().expect("a GPU");
    println!("{:?}", gpu.adapter.get_info());
    veka_app::install_video_engine();
    let corners = [[0.2, 0.2], [0.8, 0.2], [0.2, 0.8], [0.8, 0.8]];

    let mut s = Show::new(&gpu, "corners.mp4", (320, 180));
    s.surface.frame();
    s.wait("it opens", |s| s.video.status() == VideoStatus::Ready);
    assert_eq!(s.video.size(), Size::new(320.0, 180.0));
    let long = s.video.duration().expect("a length");
    assert!((long - 2.0).abs() < 0.2, "{long} s");
    s.wait_for("its first frame", &corners, &[RED, GREEN, BLUE, WHITE]);

    // Up and to the right, from the middle of a sphere.
    s.video.set_projection(Some(VideoProjection::Vr360));
    s.video.set_look(VideoLook {
        yaw: 90.0,
        pitch: 45.0,
        ..Default::default()
    });
    s.wait_for("looking around, paused", &[[0.5, 0.5]], &[GREEN]);
    s.video.set_projection(None);

    s.video.set_muted(true);
    s.video.play();
    s.wait("it plays", |s| s.video.time() > 0.3);
    s.video.pause();
    assert!(s.video.time() < 1.9 && !s.video.has_ended());
    s.video.seek(1.5);
    s.video.play();
    s.wait("it ends", |s| s.video.has_ended());
    assert!(!s.video.is_playing());
    // Again, from its start.
    s.video.play();
    s.wait("it plays again", |s| s.video.time() > 0.2 && s.video.time() < 1.5);
    s.wait_for("still right", &corners, &[RED, GREEN, BLUE, WHITE]);
    drop(s);

    // As a phone films: the frames are turned.
    let mut s = Show::new(&gpu, "turned.mp4", (180, 320));
    s.surface.frame();
    s.wait("a turned one opens", |s| s.video.status() == VideoStatus::Ready);
    assert_eq!(s.video.size(), Size::new(180.0, 320.0));
    s.wait_for("upright", &corners, &[GREEN, WHITE, RED, BLUE]);
    drop(s);

    for name in ["missing.mp4", "../video.rs"] {
        let video = Video::new(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR")));
        video.open();
        let start = Instant::now();
        while !matches!(video.status(), VideoStatus::Failed(_)) {
            assert!(start.elapsed() < Duration::from_secs(30), "{name} does not fail");
            breathe();
        }
        println!("{name}: {:?}", video.status());
    }
}
