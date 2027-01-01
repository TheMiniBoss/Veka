//! Images filled by other code while the app shows them, and work given to the main thread.

use std::ffi::c_void;

use veka_app::LiveImage;

use crate::grid::VekaRect;
use crate::host::VekaTextureFormat;
use crate::{VekaElement, boxed, guard, take};

/// An image whose pixels are in textures that other code fills, as often as it likes (a capture of a window, a
/// video), shown by the windows of an app without copy. Opaque; free it with `veka_live_image_free`.
pub struct VekaLiveImage {
    live: LiveImage,
}

/// Makes a live image of `width` x `height` pixels from `count` native textures of that size (one mip level,
/// one sample, alpha premultiplied). Give two or three, filled in turn, so that none is written while a window
/// reads it.
///
/// Windows: NT handles of shared textures. Direct3D 11: made with `D3D11_RESOURCE_MISC_SHARED |
/// D3D11_RESOURCE_MISC_SHARED_NTHANDLE` (no keyed mutex), then `IDXGIResource1::CreateSharedHandle`. Direct3D
/// 12: made with `D3D12_HEAP_FLAG_SHARED` and `D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS`, then
/// `ID3D12Device::CreateSharedHandle`. Veka keeps its own copies: close your handles when you like. They must
/// come from the GPU of the window (`veka_window_gpu`). macOS: `id<MTLTexture>` of the system's default
/// device, retained by Veka.
///
/// Nothing is drawn until the first `veka_live_image_show`. NULL on error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_live_image_new(
    textures: *const u64,
    count: usize,
    width: u32,
    height: u32,
    format: VekaTextureFormat,
) -> *mut VekaLiveImage {
    guard(std::ptr::null_mut(), || {
        if textures.is_null() {
            return Err("NULL textures".into());
        }
        // SAFETY: contract of the API.
        let live = unsafe {
            let textures = std::slice::from_raw_parts(textures, count);
            LiveImage::from_native(textures, width, height, format.host())
        }
        .map_err(|e| e.to_string())?;
        Ok(Box::into_raw(Box::new(VekaLiveImage { live })))
    })
}

/// An image view that shows the live image. Same modifiers as other images (`"resizable"`, `"aspectRatio"`…).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_live(live: *const VekaLiveImage) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API.
        let l = unsafe { live.as_ref() }.ok_or("NULL live image")?;
        Ok(boxed(veka_ui::views::Image(l.live.image())))
    })
}

/// Gives the picture of what is behind the window of `element` (its root view), so that the glass, the Abstract
/// Waves and the blurred materials of a transparent window bend it. `picture` is any image (`veka_image_live`,
/// `veka_image_rgba`, `veka_image_decode`…; taken) and `frame` is where it lies, in points on the screen (the
/// `x`, `y`, `width` and `height` of a `VekaScreen` for a picture of that whole screen), or in points of the view
/// in a host. It shows only through a material: elsewhere the window stays transparent. Takes `element` and gives
/// it back.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_behind_window(
    element: *mut VekaElement,
    picture: *mut VekaElement,
    frame: VekaRect,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        // SAFETY: contract of the API: both are taken, even on error.
        let (e, picture) = unsafe { (take(element), take(picture)) };
        let e = e?;
        let image = picture?
            .image()
            .ok_or("veka_behind_window: `picture` is not an image")?;
        let frame = veka_ui::Rect::new(frame.x, frame.y, frame.width, frame.height);
        Ok(boxed(e.behind_window(&image, frame)))
    })
}

/// Texture number `texture` (from 0) holds a new frame: only the windows that show the image draw again. From
/// any thread. The GPU must be done writing the texture (wait for your fence, or for a `D3D11_QUERY_EVENT`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_live_image_show(live: *const VekaLiveImage, texture: usize) {
    // SAFETY: contract of the API.
    if let Some(l) = unsafe { live.as_ref() } {
        l.live.show(texture);
    }
}

/// Lets the textures go; the views that still show the image draw nothing. Call it once no thread calls
/// `veka_live_image_show` for it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_live_image_free(live: *mut VekaLiveImage) {
    if !live.is_null() {
        // SAFETY: contract of the API: made by `veka_live_image_new`, freed once.
        drop(unsafe { Box::from_raw(live) });
    }
}

/// What `veka_run_on_main_thread` calls.
pub type VekaMainThreadFn = Option<unsafe extern "C" fn(user: *mut c_void)>;

/// Calls `f(user)` on the main thread, soon, from any thread: it may change what the views read, open a
/// window… `user` must live until then. What is given before the app runs waits for it.
#[unsafe(no_mangle)]
pub extern "C" fn veka_run_on_main_thread(f: VekaMainThreadFn, user: *mut c_void) {
    struct User(*mut c_void);
    // SAFETY: only handed back to the caller's function (contract of the API).
    unsafe impl Send for User {}
    impl User {
        fn get(&self) -> *mut c_void {
            self.0
        }
    }
    let Some(f) = f else { return };
    let user = User(user);
    // SAFETY: the caller's function, with its own pointer.
    veka_ui::run_on_main_thread(move || unsafe { f(user.get()) });
}
