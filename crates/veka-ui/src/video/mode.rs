//! How a video is laid out in its frames (flat, 180°, 360°, fisheye, one picture for each eye), and where
//! one looks in it.

use veka_foundation::{Point, Rect, Size, Vector};

/// How the picture of a video is projected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoProjection {
    /// An ordinary video.
    #[default]
    Flat,
    /// Half a sphere in front, equirectangular: the usual VR180.
    Vr180,
    /// The whole sphere, equirectangular.
    Vr360,
    /// A round lens that sees this many degrees.
    Fisheye180,
    Fisheye190,
    Fisheye200,
    Fisheye220,
}

impl VideoProjection {
    pub const ALL: [VideoProjection; 7] = [
        Self::Flat,
        Self::Vr180,
        Self::Vr360,
        Self::Fisheye180,
        Self::Fisheye190,
        Self::Fisheye200,
        Self::Fisheye220,
    ];

    /// Its name in `.vk` and in C.
    pub fn name(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Vr180 => "vr180",
            Self::Vr360 => "vr360",
            Self::Fisheye180 => "fisheye180",
            Self::Fisheye190 => "fisheye190",
            Self::Fisheye200 => "fisheye200",
            Self::Fisheye220 => "fisheye220",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// One looks around in it.
    pub fn is_immersive(self) -> bool {
        self != Self::Flat
    }

    /// The degrees a fisheye lens sees.
    pub fn fisheye_degrees(self) -> Option<f32> {
        match self {
            Self::Fisheye180 => Some(180.0),
            Self::Fisheye190 => Some(190.0),
            Self::Fisheye200 => Some(200.0),
            Self::Fisheye220 => Some(220.0),
            _ => None,
        }
    }

    /// How far one can turn to each side, in degrees (`None`: all around).
    fn max_yaw(self) -> Option<f32> {
        match self {
            Self::Vr360 => None,
            _ => Some(90.0),
        }
    }
}

/// Where the pictures of the two eyes are in a frame. On a screen, the left one is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VideoStereo {
    /// One picture.
    #[default]
    Mono,
    /// The left eye on the left.
    SideBySide,
    /// The left eye on top.
    TopBottom,
}

impl VideoStereo {
    pub const ALL: [VideoStereo; 3] = [Self::Mono, Self::SideBySide, Self::TopBottom];

    pub fn name(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::SideBySide => "sideBySide",
            Self::TopBottom => "topBottom",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// How to read the frames of a video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct VideoMode {
    pub projection: VideoProjection,
    pub stereo: VideoStereo,
}

impl VideoMode {
    pub fn new(projection: VideoProjection, stereo: VideoStereo) -> Self {
        Self { projection, stereo }
    }

    /// The mode the name of a file tells, with the tags VR players share (`holiday_180_SBS.mp4`,
    /// `dive_360_TB.mp4`, `talk_MKX200.mp4`, `film.3DH.mkv`). `size` is that of the frames, in pixels: it tells
    /// whether a VR video that does not say so has two pictures.
    ///
    /// `180`, `360`, `LR`, `TB` and `OU` are ordinary words too: each one counts after a `_`, or along with
    /// another tag.
    pub fn guess(url: &str, size: Size) -> Self {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
        let mut projection: Option<(VideoProjection, bool)> = None;
        let mut stereo: Option<(VideoStereo, bool)> = None;
        let mut before = ' ';
        let mut rest = stem;
        while !rest.is_empty() {
            let end = rest.find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len());
            let word = rest[..end].to_ascii_lowercase();
            let (p, s) = tag(&word);
            let sure = before == '_';
            if let Some((p, clear)) = p {
                // A lens says more than the angle that goes with it (`fisheye_180`).
                let lens = projection.is_some_and(|(q, _)| q.fisheye_degrees().is_some());
                if !lens || p.fisheye_degrees().is_some() {
                    projection = Some((p, clear || sure));
                }
            }
            if let Some((s, clear)) = s {
                stereo = Some((s, clear || sure));
            }
            before = rest[end..].chars().next().unwrap_or(' ');
            rest = &rest[end + before.len_utf8().min(rest.len() - end)..];
        }
        let together = projection.is_some() && stereo.is_some();
        let projection = projection.filter(|p| p.1 || together).map(|p| p.0);
        let stereo = stereo.filter(|s| s.1 || together).map(|s| s.0);
        let projection = projection.unwrap_or_default();
        Self {
            projection,
            stereo: stereo.unwrap_or_else(|| Self::stereo_of(projection, size)),
        }
    }

    /// What the shape of the frames says of a VR video: the picture of one eye is square for half a sphere,
    /// twice as wide as high for a whole one.
    pub fn stereo_of(projection: VideoProjection, size: Size) -> VideoStereo {
        if !projection.is_immersive() || size.width <= 0.0 || size.height <= 0.0 {
            return VideoStereo::Mono;
        }
        let one = if projection == VideoProjection::Vr360 {
            2.0
        } else {
            1.0
        };
        let aspect = size.width / size.height / one;
        if aspect > 1.5 {
            VideoStereo::SideBySide
        } else if aspect < 0.67 {
            VideoStereo::TopBottom
        } else {
            VideoStereo::Mono
        }
    }

    /// The part of the frame that is shown, from 0 to 1: that of the left eye.
    pub fn eye(self) -> Rect {
        match self.stereo {
            VideoStereo::Mono => Rect::new(0.0, 0.0, 1.0, 1.0),
            VideoStereo::SideBySide => Rect::new(0.0, 0.0, 0.5, 1.0),
            VideoStereo::TopBottom => Rect::new(0.0, 0.0, 1.0, 0.5),
        }
    }

    /// The width over the height of what is shown of frames of `size`. A flat film for two eyes often has its
    /// two pictures squeezed into an ordinary frame: they are stretched back.
    pub fn aspect(self, size: Size) -> f32 {
        if size.width <= 0.0 || size.height <= 0.0 {
            return 16.0 / 9.0;
        }
        let frame = size.width / size.height;
        match self.stereo {
            VideoStereo::Mono => frame,
            VideoStereo::SideBySide if self.projection.is_immersive() || frame > 2.6 => frame * 0.5,
            VideoStereo::TopBottom if self.projection.is_immersive() || frame < 1.2 => frame * 2.0,
            _ => frame,
        }
    }
}

/// What a word of a file name says, and whether it can say nothing else.
type Tags = (Option<(VideoProjection, bool)>, Option<(VideoStereo, bool)>);

fn tag(word: &str) -> Tags {
    use VideoProjection as P;
    use VideoStereo as S;
    let p = match word {
        "180" => (P::Vr180, false),
        "360" => (P::Vr360, false),
        "vr180" | "180vr" | "180x180" => (P::Vr180, true),
        "vr360" | "360vr" => (P::Vr360, true),
        "fisheye" | "fisheye180" => (P::Fisheye180, true),
        "fisheye190" | "rf52" => (P::Fisheye190, true),
        "fisheye200" | "mkx200" => (P::Fisheye200, true),
        "fisheye220" | "mkx220" | "vrca220" => (P::Fisheye220, true),
        _ => {
            let s = match word {
                "sbs" | "hsbs" | "3dh" => (S::SideBySide, true),
                "3dv" | "overunder" | "htab" => (S::TopBottom, true),
                "lr" => (S::SideBySide, false),
                "tb" | "ou" => (S::TopBottom, false),
                _ => return (None, None),
            };
            return (None, Some(s));
        }
    };
    (Some(p), None)
}

/// Where one looks in a video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoLook {
    /// In a VR video, to the right, in degrees.
    pub yaw: f32,
    /// In a VR video, up, in degrees.
    pub pitch: f32,
    /// In a flat one, how far the middle of the view is from that of the picture, in parts of the picture.
    pub pan: Vector,
    /// 1: the whole picture, or the usual angle in VR.
    pub zoom: f32,
}

impl Default for VideoLook {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            pan: Vector::new(0.0, 0.0),
            zoom: 1.0,
        }
    }
}

/// The height of a VR view, in degrees, at a zoom of 1.
const VR_ANGLE: f32 = 75.0;
/// How far one zooms.
const VR_ZOOM: (f32, f32) = (0.5, 8.0);
const FLAT_ZOOM: (f32, f32) = (1.0, 8.0);

/// What an engine draws in a view: which part of the frames, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VideoPicture {
    pub mode: VideoMode,
    /// The width over the height of the picture ([`VideoMode::aspect`]).
    pub aspect: f32,
    pub look: VideoLook,
}

impl VideoPicture {
    /// Half the height of a VR view, one unit away.
    pub fn vr_half_height(&self) -> f32 {
        (VR_ANGLE * 0.5).to_radians().tan() / self.look.zoom.max(0.01)
    }

    /// The size of a flat picture in a view of `view`, zoom included.
    pub fn flat_size(&self, view: Size) -> Size {
        let aspect = self.aspect.max(0.01);
        let (w, h) = if view.width > view.height * aspect {
            (view.height * aspect, view.height)
        } else {
            (view.width, view.width / aspect)
        };
        Size::new(w * self.look.zoom, h * self.look.zoom)
    }

    /// The same, where one may look: no farther than the edges of the picture.
    pub fn clamped(mut self, view: Size) -> Self {
        let (lo, hi) = if self.mode.projection.is_immersive() {
            VR_ZOOM
        } else {
            FLAT_ZOOM
        };
        let l = &mut self.look;
        for v in [&mut l.yaw, &mut l.pitch, &mut l.pan.x, &mut l.pan.y] {
            if !v.is_finite() {
                *v = 0.0;
            }
        }
        l.zoom = if l.zoom.is_finite() {
            l.zoom.clamp(lo, hi)
        } else {
            1.0
        };
        if self.mode.projection.is_immersive() {
            l.pan = Vector::new(0.0, 0.0);
            l.pitch = l.pitch.clamp(-90.0, 90.0);
            l.yaw = match self.mode.projection.max_yaw() {
                Some(m) => l.yaw.clamp(-m, m),
                None => (l.yaw + 180.0).rem_euclid(360.0) - 180.0,
            };
        } else {
            l.yaw = 0.0;
            l.pitch = 0.0;
            let size = self.flat_size(view);
            let limit = |view: f32, size: f32| {
                if size > 0.0 {
                    (0.5 - view * 0.5 / size).max(0.0)
                } else {
                    0.0
                }
            };
            let (x, y) = (limit(view.width, size.width), limit(view.height, size.height));
            self.look.pan = Vector::new(self.look.pan.x.clamp(-x, x), self.look.pan.y.clamp(-y, y));
        }
        self
    }

    /// The look after the pointer dragged the picture by `by` points in a view of `view`: what is under it
    /// follows.
    pub fn dragged(self, by: Vector, view: Size) -> VideoLook {
        let mut p = self;
        if self.mode.projection.is_immersive() {
            let degrees = (2.0 * self.vr_half_height() / view.height.max(1.0)).to_degrees();
            // Near the top and the bottom, a step to the side turns more.
            let turn = degrees / self.look.pitch.to_radians().cos().max(0.25);
            p.look.yaw -= by.x * turn;
            p.look.pitch += by.y * degrees;
        } else {
            let size = self.flat_size(view);
            p.look.pan.x -= by.x / size.width.max(1.0);
            p.look.pan.y -= by.y / size.height.max(1.0);
        }
        p.clamped(view).look
    }

    /// The look after a zoom of `by` (2: twice as large) at the point `at` of a view of `view`. In a flat
    /// video, what is under that point stays there.
    pub fn zoomed(self, by: f32, at: Point, view: Size) -> VideoLook {
        let mut p = self;
        p.look.zoom *= by;
        p = p.clamped(view);
        if !self.mode.projection.is_immersive() {
            let (old, new) = (self.flat_size(view), p.flat_size(view));
            let from = Vector::new(at.x - view.width * 0.5, at.y - view.height * 0.5);
            p.look.pan.x = self.look.pan.x + from.x / old.width.max(1.0) - from.x / new.width.max(1.0);
            p.look.pan.y = self.look.pan.y + from.y / old.height.max(1.0) - from.y / new.height.max(1.0);
            p = p.clamped(view);
        }
        p.look
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use VideoProjection as P;
    use VideoStereo as S;

    const UHD: Size = Size {
        width: 3840.0,
        height: 2160.0,
    };

    fn guess(name: &str, w: f32, h: f32) -> (P, S) {
        let m = VideoMode::guess(name, Size::new(w, h));
        (m.projection, m.stereo)
    }

    #[test]
    fn the_name_of_a_file_tells_its_mode() {
        for (name, mode) in [
            (
                "C:\\Videos\\My_video_SBS_mkx200.mp4",
                (P::Fisheye200, S::SideBySide),
            ),
            (
                "https://a.b/c/Title_FB360_SBS_180.mkv?x=_360",
                (P::Vr180, S::SideBySide),
            ),
            ("dive_360_TB.mp4", (P::Vr360, S::TopBottom)),
            ("dive 360 tb.mp4", (P::Vr360, S::TopBottom)),
            ("walk_fisheye190.mp4", (P::Fisheye190, S::SideBySide)),
            ("walk_fisheye_180_LR.mp4", (P::Fisheye180, S::SideBySide)),
            ("film.3DH.mkv", (P::Flat, S::SideBySide)),
            ("VR180-été.mp4", (P::Vr180, S::SideBySide)),
            // Ordinary words.
            ("Top 180 goals.mp4", (P::Flat, S::Mono)),
            ("clip 360p.mp4", (P::Flat, S::Mono)),
            ("disk 2 TB.mp4", (P::Flat, S::Mono)),
            ("", (P::Flat, S::Mono)),
            ("_", (P::Flat, S::Mono)),
        ] {
            assert_eq!(guess(name, 4096.0, 2048.0), mode, "{name}");
        }
    }

    #[test]
    fn the_shape_of_the_frames_tells_the_eyes() {
        assert_eq!(guess("a_180.mp4", 2048.0, 2048.0), (P::Vr180, S::Mono));
        assert_eq!(guess("a_180.mp4", 2048.0, 4096.0), (P::Vr180, S::TopBottom));
        assert_eq!(guess("a_360.mp4", 4096.0, 2048.0), (P::Vr360, S::Mono));
        assert_eq!(guess("a_360.mp4", 4096.0, 4096.0), (P::Vr360, S::TopBottom));
        assert_eq!(guess("a_360.mp4", 8192.0, 2048.0), (P::Vr360, S::SideBySide));
    }

    #[test]
    fn a_squeezed_film_is_stretched_back() {
        let sbs = VideoMode::new(P::Flat, S::SideBySide);
        assert!((sbs.aspect(UHD) - 16.0 / 9.0).abs() < 0.01);
        assert!((sbs.aspect(Size::new(3840.0, 1080.0)) - 16.0 / 9.0).abs() < 0.01);
        let tb = VideoMode::new(P::Flat, S::TopBottom);
        assert!((tb.aspect(UHD) - 16.0 / 9.0).abs() < 0.01);
        assert!((tb.aspect(Size::new(1920.0, 2160.0)) - 16.0 / 9.0).abs() < 0.01);
    }

    fn picture(projection: P) -> VideoPicture {
        VideoPicture {
            mode: VideoMode::new(projection, S::Mono),
            aspect: 16.0 / 9.0,
            look: VideoLook::default(),
        }
    }

    #[test]
    fn a_flat_video_zooms_under_the_pointer_and_stops_at_its_edges() {
        let view = Size::new(1600.0, 900.0);
        let mut p = picture(P::Flat);
        // At its size, nothing to move.
        assert_eq!(p.dragged(Vector::new(50.0, 50.0), view), p.look);
        let at = Point::new(1200.0, 300.0);
        let under = |p: &VideoPicture| {
            let s = p.flat_size(view);
            (at.x - 800.0) / s.width + p.look.pan.x
        };
        let before = under(&p);
        p.look = p.zoomed(2.0, at, view);
        assert!((under(&p) - before).abs() < 1e-4);
        p.look = p.dragged(Vector::new(-1e6, 1e6), view);
        assert!((p.look.pan.x - 0.25).abs() < 1e-4 && (p.look.pan.y + 0.25).abs() < 1e-4);
        p.look = p.zoomed(0.001, at, view);
        assert_eq!(p.look, VideoLook::default());
    }

    #[test]
    fn one_looks_around_in_vr() {
        let view = Size::new(1000.0, 500.0);
        let mut p = picture(P::Vr360);
        p.look = p.dragged(Vector::new(-100.0, 50.0), view);
        assert!(p.look.yaw > 5.0 && p.look.pitch > 2.0, "{:?}", p.look);
        p.look.yaw = 179.0;
        p.look = p.dragged(Vector::new(-100.0, 0.0), view);
        assert!(p.look.yaw < -100.0, "it goes around: {:?}", p.look);
        let mut p = picture(P::Vr180);
        p.look = p.dragged(Vector::new(-1e6, 1e6), view);
        assert_eq!((p.look.yaw, p.look.pitch), (90.0, 90.0));
        assert_eq!(p.zoomed(100.0, Point::ZERO, view).zoom, 8.0);
        assert_eq!(p.zoomed(f32::NAN, Point::ZERO, view).zoom, 1.0);
    }
}
