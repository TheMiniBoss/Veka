//! The videos of `VideoPlayer` and `VideoView`, played by the system: Media Foundation on Windows, AVFoundation on
//! macOS.
//!
//! A thread takes each new frame from the system, decoded on the GPU, and asks for the view to draw again. The view
//! ([`Drawing`]) reads that frame without a copy and draws the part of it that one looks at.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use veka_foundation::Size;
use veka_render_wgpu::gpu_views::{DREW, GpuDrawing, GpuFrame, GpuView};
use veka_render_wgpu::video::{VideoLens, VideoPainter, VideoSphere};
use veka_ui::{ImageData, VideoBackend, VideoEngine, VideoEvent, VideoEvents, VideoPicture, VideoProjection};

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

/// How often the thread looks for a new frame, and tells where the video is.
const LOOK: std::time::Duration = std::time::Duration::from_millis(4);
const TELL: std::time::Duration = std::time::Duration::from_millis(100);
/// How long it goes on after a change while the video is paused: the frame of a seek comes a little after.
const LINGER: std::time::Duration = std::time::Duration::from_secs(1);

pub(crate) struct SystemEngine;

impl VideoEngine for SystemEngine {
    fn open(&self, url: &str, events: VideoEvents) -> Box<dyn VideoBackend> {
        let local = local_path(url);
        if local.as_ref().is_some_and(|p| !p.is_file()) {
            events.send(VideoEvent::Failed("The file does not exist.".into()));
        } else if let Some(path) = local.clone() {
            // The folder may be on a slow disk or on the network.
            let events = events.clone();
            let _ = std::thread::Builder::new()
                .name("veka-subtitles".into())
                .spawn(move || {
                    for (name, text) in subtitles_beside(&path) {
                        events.send(VideoEvent::Subtitles { name, text });
                    }
                });
        }
        let picture = Rc::new(Cell::new(VideoPicture::default()));
        let frames = system::Frames::default();
        let view = GpuView::new(Box::new(Drawing {
            frames: frames.clone(),
            picture: picture.clone(),
            painter: None,
            events: events.clone(),
            failed: false,
        }));
        let player = system::Player::open(url, local, frames, view.redraw_handle(), events);
        Box::new(Opened {
            player,
            picture,
            view,
        })
    }
}

struct Opened {
    player: system::Player,
    picture: Rc<Cell<VideoPicture>>,
    view: GpuView,
}

impl VideoBackend for Opened {
    fn image(&self) -> ImageData {
        self.view.image()
    }

    fn set_picture(&self, picture: VideoPicture) {
        if self.picture.replace(picture) != picture {
            self.view.redraw_handle().request();
        }
    }

    fn play(&self) {
        self.player.play();
    }

    fn pause(&self) {
        self.player.pause();
    }

    fn seek(&self, seconds: f64, id: u64) {
        self.player.seek(seconds, id);
    }

    fn set_rate(&self, rate: f64) {
        self.player.set_rate(rate);
    }

    fn set_volume(&self, volume: f64) {
        self.player.set_volume(volume);
    }
}

/// A frame ready to draw: its texture on the window's device, and the quarters of a turn it needs to stand upright.
type Ready = (wgpu::Texture, u32);

/// Draws the last frame in its view.
struct Drawing {
    frames: system::Frames,
    picture: Rc<Cell<VideoPicture>>,
    painter: Option<(wgpu::Device, VideoPainter)>,
    events: VideoEvents,
    failed: bool,
}

impl GpuDrawing for Drawing {
    fn render(&mut self, view: &GpuFrame) -> u32 {
        let (texture, quarters) = match self.frames.last(view) {
            Ok(Some(t)) => t,
            Ok(None) => return 0,
            Err(why) => {
                if !std::mem::replace(&mut self.failed, true) {
                    self.events.send(VideoEvent::Failed(why));
                }
                return 0;
            }
        };
        if self.painter.as_ref().is_none_or(|(d, _)| *d != view.gpu.device) {
            self.painter = Some((view.gpu.device.clone(), VideoPainter::new(view.gpu)));
        }
        let Some((_, painter)) = &self.painter else {
            return 0;
        };
        let size = Size::new(view.width as f32, view.height as f32);
        let picture = self.picture.get();
        let e = picture.mode.eye();
        let eye = [e.x(), e.y(), e.width(), e.height()];
        painter.draw(
            view.gpu,
            &texture,
            quarters,
            eye,
            lens(picture, size),
            view.texture,
        );
        DREW
    }

    fn release(&mut self) {
        self.painter = None;
    }
}

/// How `picture` is seen in a view of `view` pixels.
fn lens(picture: VideoPicture, view: Size) -> VideoLens {
    let picture = picture.clamped(view);
    let look = picture.look;
    let kind = match picture.mode.projection {
        VideoProjection::Flat => {
            let size = picture.flat_size(view);
            // A view that takes the shape of the picture is rounded to whole pixels: no black line.
            let part = |size: f32, view: f32| {
                if (size - view).abs() < 1.5 {
                    1.0
                } else {
                    size / view
                }
            };
            return VideoLens::Flat {
                size: [part(size.width, view.width), part(size.height, view.height)],
                center: [0.5 + look.pan.x, 0.5 + look.pan.y],
            };
        }
        VideoProjection::Vr180 => VideoSphere::Half,
        VideoProjection::Vr360 => VideoSphere::Whole,
        p => VideoSphere::Fisheye(p.fisheye_degrees().unwrap_or(180.0).to_radians()),
    };
    VideoLens::Sphere {
        kind,
        half_height: picture.vr_half_height(),
        yaw: look.yaw.to_radians(),
        pitch: look.pitch.to_radians(),
    }
}

/// The file `url` names, if it is on this computer: a path, or `file://`.
fn local_path(url: &str) -> Option<PathBuf> {
    let Some(rest) = url.strip_prefix("file://") else {
        return (!url.contains("://")).then(|| PathBuf::from(url));
    };
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    // `file:///C:/…`
    let rest = match rest.as_bytes() {
        [b'/', letter, b':', ..] if letter.is_ascii_alphabetic() => &rest[1..],
        _ => rest,
    };
    let mut bytes = Vec::new();
    let mut left = rest.as_bytes();
    while let Some((&b, after)) = left.split_first() {
        let code = (b == b'%')
            .then(|| after.get(..2).and_then(|h| std::str::from_utf8(h).ok()))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        bytes.push(code.unwrap_or(b));
        left = if code.is_some() { &after[2..] } else { after };
    }
    Some(PathBuf::from(String::from_utf8_lossy(&bytes).into_owned()))
}

/// The subtitles beside a video: `film.srt`, `film.en.vtt`… Their name is what follows that of the video.
fn subtitles_beside(video: &Path) -> Vec<(String, String)> {
    /// More is not subtitles.
    const MOST: u64 = 8 << 20;
    let (Some(folder), Some(stem)) = (video.parent(), video.file_stem().and_then(|s| s.to_str())) else {
        return Vec::new();
    };
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, String)> = files
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let (front, kind) = name.rsplit_once('.')?;
            if !["srt", "vtt"].iter().any(|k| kind.eq_ignore_ascii_case(k)) {
                return None;
            }
            let rest = front.strip_prefix(stem)?;
            if !(rest.is_empty() || rest.starts_with(['.', '_', '-', ' '])) {
                return None;
            }
            if f.metadata().ok()?.len() > MOST {
                return None;
            }
            let label = rest.trim_matches(['.', '_', '-', ' ']);
            let label = if label.is_empty() { "Subtitles" } else { label };
            Some((label.to_owned(), decoded(&std::fs::read(f.path()).ok()?)))
        })
        .collect();
    found.sort();
    found
}

/// The text of a file that does not say how it is written: UTF-8, UTF-16 with its mark, or the old Latin-1.
fn decoded(bytes: &[u8]) -> String {
    let wide = |read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| read([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => std::str::from_utf8(bytes)
            .map(str::to_owned)
            .unwrap_or_else(|_| bytes.iter().map(|&b| char::from(b)).collect()),
    }
}

#[cfg(test)]
mod tests;
