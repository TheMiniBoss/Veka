//! Videos in C: a `VekaVideo` is played by the system and shown by `veka_video_player` (with its controls) or
//! `veka_video_view` (its picture alone), flat or VR.

use std::ffi::{c_char, c_void};

use veka_ui::views::{VideoPlayer, VideoView};
use veka_ui::{Action, Video, VideoLook, VideoProjection as P, VideoStatus, VideoStereo as S};

use crate::{VekaElement, boxed, guard, string};

/// A video being played. Free it with `veka_video_free`: it closes once no view shows it either.
pub struct VekaVideo(Video);

/// How the picture of a video is projected.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVideoProjection {
    /// What the name of the file says (`dive_360_TB.mp4`, `talk_180_SBS.mp4`).
    Automatic = 0,
    /// An ordinary video.
    Flat = 1,
    /// Half a sphere in front, equirectangular: the usual VR180.
    Vr180 = 2,
    /// The whole sphere, equirectangular.
    Vr360 = 3,
    /// A round lens that sees 180 degrees.
    Fisheye180 = 4,
    Fisheye190 = 5,
    Fisheye200 = 6,
    Fisheye220 = 7,
}

/// Where the pictures of the two eyes are. On a screen, the left one is shown.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVideoStereo {
    /// What the name of the file and the shape of its frames say.
    Automatic = 0,
    /// One picture.
    Mono = 1,
    SideBySide = 2,
    TopBottom = 3,
}

/// Where a video is.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaVideoStatus {
    /// Not shown nor played yet.
    Idle = 0,
    Loading = 1,
    Ready = 2,
    /// It cannot be played.
    Failed = 3,
}

/// The video at `url` (UTF-8): a path, `file://`, `http://` or `https://`. It opens when a view shows it, or when
/// it plays. Keep it as long as the view: made in a body, it would start again at each evaluation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_new(url: *const c_char) -> *mut VekaVideo {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let url = unsafe { string(url, "veka_video_new") }?;
        Ok(Box::into_raw(Box::new(VekaVideo(Video::new(url)))))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_free(video: *mut VekaVideo) {
    if !video.is_null() {
        // SAFETY: a handle given by `veka_video_new` (contract of the API).
        drop(unsafe { Box::from_raw(video) });
    }
}

/// Runs `f` on the video; `otherwise` for NULL.
unsafe fn with<R>(video: *const VekaVideo, otherwise: R, f: impl FnOnce(&Video) -> R) -> R {
    // SAFETY: NULL or a live handle (contract of the API).
    match unsafe { video.as_ref() } {
        Some(v) => guard(otherwise, || Ok(f(&v.0))),
        None => guard(otherwise, || Err("veka_video: NULL video".into())),
    }
}

/// The video with its controls. Dragging looks around a VR one, the wheel or a pinch zooms.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_player(video: *const VekaVideo) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(video, std::ptr::null_mut(), |v| boxed(VideoPlayer(v))) }
}

/// The picture of the video alone, to make one's own player.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_view(video: *const VekaVideo) -> *mut VekaElement {
    // SAFETY: contract of the API.
    unsafe { with(video, std::ptr::null_mut(), |v| boxed(VideoView(v))) }
}

/// Plays, from the start again once it reached its end.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_play(video: *mut VekaVideo) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), Video::play) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_pause(video: *mut VekaVideo) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), Video::pause) }
}

/// Opens it again after a failure.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_reload(video: *mut VekaVideo) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), Video::reload) }
}

/// Whether it plays. A body that reads it, or any other value of the video, is evaluated again when it changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_is_playing(video: *const VekaVideo) -> bool {
    // SAFETY: contract of the API.
    unsafe { with(video, false, Video::is_playing) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_status(video: *const VekaVideo) -> VekaVideoStatus {
    // SAFETY: contract of the API.
    unsafe {
        with(video, VekaVideoStatus::Failed, |v| match v.status() {
            VideoStatus::Idle => VekaVideoStatus::Idle,
            VideoStatus::Loading => VekaVideoStatus::Loading,
            VideoStatus::Ready => VekaVideoStatus::Ready,
            VideoStatus::Failed(_) => VekaVideoStatus::Failed,
        })
    }
}

/// Where it is, in seconds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_time(video: *const VekaVideo) -> f64 {
    // SAFETY: contract of the API.
    unsafe { with(video, 0.0, Video::time) }
}

/// How long it lasts, in seconds; 0 when it is not known (it loads, or it is a live stream).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_duration(video: *const VekaVideo) -> f64 {
    // SAFETY: contract of the API.
    unsafe { with(video, 0.0, |v| v.duration().unwrap_or(0.0)) }
}

/// Goes to `seconds`, within its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_seek(video: *mut VekaVideo, seconds: f64) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.seek(seconds)) }
}

/// From 0 to 1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_volume(video: *const VekaVideo) -> f64 {
    // SAFETY: contract of the API.
    unsafe { with(video, 0.0, Video::volume) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_set_volume(video: *mut VekaVideo, volume: f64) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.set_volume(volume)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_set_muted(video: *mut VekaVideo, muted: bool) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.set_muted(muted)) }
}

/// Its speed, from 0.25 to 4; 1 is normal.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_set_rate(video: *mut VekaVideo, rate: f64) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.set_rate(rate)) }
}

/// Starts again at its end.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_set_loops(video: *mut VekaVideo, loops: bool) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.set_loops(loops)) }
}

/// How its frames are read, when its name does not say it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_set_mode(
    video: *mut VekaVideo,
    projection: VekaVideoProjection,
    stereo: VekaVideoStereo,
) {
    let projection = match projection {
        VekaVideoProjection::Automatic => None,
        VekaVideoProjection::Flat => Some(P::Flat),
        VekaVideoProjection::Vr180 => Some(P::Vr180),
        VekaVideoProjection::Vr360 => Some(P::Vr360),
        VekaVideoProjection::Fisheye180 => Some(P::Fisheye180),
        VekaVideoProjection::Fisheye190 => Some(P::Fisheye190),
        VekaVideoProjection::Fisheye200 => Some(P::Fisheye200),
        VekaVideoProjection::Fisheye220 => Some(P::Fisheye220),
    };
    let stereo = match stereo {
        VekaVideoStereo::Automatic => None,
        VekaVideoStereo::Mono => Some(S::Mono),
        VekaVideoStereo::SideBySide => Some(S::SideBySide),
        VekaVideoStereo::TopBottom => Some(S::TopBottom),
    };
    // SAFETY: contract of the API.
    unsafe {
        with(video, (), |v| {
            v.set_projection(projection);
            v.set_stereo(stereo);
        })
    }
}

/// Looks elsewhere in a VR video: `yaw` to the right and `pitch` up, in degrees. `zoom`: 1 is the usual angle. In a
/// flat one, only `zoom` counts. 0, 0, 1 looks straight ahead again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_look(video: *mut VekaVideo, yaw: f32, pitch: f32, zoom: f32) {
    let look = VideoLook {
        yaw,
        pitch,
        zoom,
        ..VideoLook::default()
    };
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.set_look(look)) }
}

/// Adds subtitles to those found beside the file: their name in the menu, and the text of a `.srt` or `.vtt`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_add_subtitles(
    video: *mut VekaVideo,
    name: *const c_char,
    text: *const c_char,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let (name, text) = unsafe {
            (
                string(name, "veka_video_add_subtitles")?,
                string(text, "veka_video_add_subtitles")?,
            )
        };
        // SAFETY: as above.
        unsafe { with(video, (), |v| v.add_subtitles(name, text)) };
        Ok(())
    });
}

/// The subtitles shown, by their place among those of the video; -1: none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_show_subtitles(video: *mut VekaVideo, index: i32) {
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.set_subtitle(usize::try_from(index).ok())) }
}

/// Calls `f` each time the video reaches its end and stops there, instead of the one given before. NULL: nothing.
/// `user` must stay valid as long as the video.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_video_on_ended(
    video: *mut VekaVideo,
    f: Option<unsafe extern "C" fn(user: *mut c_void)>,
    user: *mut c_void,
) {
    let user = user as usize;
    let action = f.map(|f| {
        // SAFETY: function and `user` given by the C (contract of the API).
        Action::new(move || unsafe { f(user as *mut c_void) })
    });
    // SAFETY: contract of the API.
    unsafe { with(video, (), |v| v.on_ended(action)) }
}
