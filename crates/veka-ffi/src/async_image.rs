//! `AsyncImage` in C: images fetched from a web address, kept in memory and shared by the views of the
//! same address. The system downloads them (`NSURLSession`, WinHTTP); a host (Unreal, Unity) can fetch them
//! itself with `veka_set_image_fetcher`.

use std::ffi::{CString, c_char, c_void};
use std::rc::Rc;

use veka_ui::ImageRequest;
use veka_ui::views::{AsyncImage, AsyncImagePhase, AsyncImageView};

use crate::anima::VekaAnimation;
use veka_ui::View;

use crate::{VekaElement, boxed, guard, string, take};

/// Where a `veka_async_image_phases` is.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VekaAsyncImagePhase {
    /// Not loaded yet (or no address).
    Empty = 0,
    /// Loaded: `image` holds it.
    Success = 1,
    /// It could not be loaded: `error` says why.
    Failure = 2,
}

/// Builds the view of a phase. `image` is the loaded image (consumed: use it in the view or give it to
/// `veka_element_free`), NULL in the other phases; `error` (UTF-8, valid during the call) is NULL unless it
/// failed. Return NULL to show nothing.
pub type VekaAsyncImageFn = Option<
    unsafe extern "C" fn(
        phase: VekaAsyncImagePhase,
        image: *mut VekaElement,
        error: *const c_char,
        user: *mut c_void,
    ) -> *mut VekaElement,
>;

/// One image for the host to fetch, given to its `VekaImageFetchFn`. Answer it once, from any thread, with
/// `veka_image_request_finish` or `veka_image_request_fail`.
#[repr(C)]
pub struct VekaImageRequest {
    _private: [u8; 0],
}

/// Fetches `url` (UTF-8, valid during the call) for `request`, now or later.
pub type VekaImageFetchFn =
    Option<unsafe extern "C" fn(url: *const c_char, request: *mut VekaImageRequest, user: *mut c_void)>;

fn view(url: *const c_char, scale: f32, what: &str) -> Result<AsyncImageView, String> {
    // SAFETY: contract of the API.
    let url = unsafe { string(url, what) }?;
    Ok(AsyncImage(url).scale(scale))
}

/// An image fetched from `url`: a spinning wheel until it is there, then the image at its size. `scale` is
/// its pixels to a point (2 for a Retina picture; 0 means 1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_async_image(url: *const c_char, scale: f32) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        Ok(boxed(view(url, scale, "veka_async_image")?.into_element()))
    })
}

/// Like `veka_async_image`, with `animation` for its arrival (the image fades in).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_async_image_animated(
    url: *const c_char,
    scale: f32,
    animation: VekaAnimation,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        Ok(boxed(
            view(url, scale, "veka_async_image_animated")?
                .animation(animation.into())
                .into_element(),
        ))
    })
}

/// An image fetched from `url` whose phases `content` builds, each time it changes. `animated` uses
/// `animation` for the arrival (give the image a `veka_transition`). `user` must stay valid while the view
/// exists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_async_image_phases(
    url: *const c_char,
    scale: f32,
    animated: bool,
    animation: VekaAnimation,
    content: VekaAsyncImageFn,
    user: *mut c_void,
) -> *mut VekaElement {
    guard(std::ptr::null_mut(), || {
        let content = content.ok_or("veka_async_image_phases: NULL function")?;
        let mut v = view(url, scale, "veka_async_image_phases")?;
        if animated {
            v = v.animation(animation.into());
        }
        let user = user as usize;
        let v = v.phases(move |phase| {
            let (kind, image, error) = match phase {
                AsyncImagePhase::Empty => (VekaAsyncImagePhase::Empty, std::ptr::null_mut(), None),
                AsyncImagePhase::Success(i) => (VekaAsyncImagePhase::Success, boxed(i.clone()), None),
                AsyncImagePhase::Failure(e) => (
                    VekaAsyncImagePhase::Failure,
                    std::ptr::null_mut(),
                    Some(CString::new(e.replace('\0', "")).unwrap_or_default()),
                ),
            };
            let error_ptr = error.as_ref().map_or(std::ptr::null(), |e| e.as_ptr());
            // SAFETY: function and `user` given by the C; `error` lives during the call.
            let e = unsafe { content(kind, image, error_ptr, user as *mut c_void) };
            // SAFETY: an element given by Veka (or NULL, which shows nothing).
            unsafe { take(e) }.unwrap_or_else(|_| veka_ui::views::Spacer().frame(0.0, 0.0))
        });
        Ok(boxed(v.into_element()))
    })
}

/// The function that fetches the images of `veka_async_image`, for a host that downloads them itself.
/// NULL: the system downloads them again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_set_image_fetcher(fetch: VekaImageFetchFn, user: *mut c_void) {
    let user = user as usize;
    match fetch {
        Some(f) => veka_ui::set_image_fetcher(Some(Rc::new(move |request: ImageRequest| {
            let url = CString::new(request.url().replace('\0', "")).unwrap_or_default();
            let request = Box::into_raw(Box::new(request)).cast::<VekaImageRequest>();
            // SAFETY: function and `user` given by the C (contract of the API); `url` lives during the
            // call, `request` until the host answers it.
            unsafe { f(url.as_ptr(), request, user as *mut c_void) }
        }))),
        None => {
            veka_ui::set_image_fetcher(None);
            veka_app::install_image_fetcher();
        }
    }
}

/// # Safety
/// `request` comes from a `VekaImageFetchFn` and was not answered yet.
unsafe fn request(request: *mut VekaImageRequest) -> Option<ImageRequest> {
    if request.is_null() {
        return None;
    }
    // SAFETY: the box made by `veka_set_image_fetcher`, taken back once.
    Some(*unsafe { Box::from_raw(request.cast::<ImageRequest>()) })
}

/// Answers `request` (consumed) with the `len` bytes of a PNG or JPEG image at `data`, from any thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_request_finish(
    request: *mut VekaImageRequest,
    data: *const u8,
    len: usize,
) {
    guard((), || {
        // SAFETY: contract of the API.
        let r = unsafe { self::request(request) }.ok_or("veka_image_request_finish: NULL request")?;
        if data.is_null() && len > 0 {
            r.fail("no data");
            return Ok(());
        }
        let bytes = if len == 0 {
            &[][..]
        } else {
            // SAFETY: `len` bytes at `data`, valid during the call (contract of the API).
            unsafe { std::slice::from_raw_parts(data, len) }
        };
        r.finish(bytes);
        Ok(())
    })
}

/// Answers `request` (consumed) with an error (UTF-8; NULL: "failed"), from any thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_request_fail(request: *mut VekaImageRequest, error: *const c_char) {
    guard((), || {
        // SAFETY: contract of the API.
        let r = unsafe { self::request(request) }.ok_or("veka_image_request_fail: NULL request")?;
        // SAFETY: contract of the API.
        let error = if error.is_null() {
            "failed"
        } else {
            unsafe { string(error, "veka_image_request_fail") }?
        };
        r.fail(error);
        Ok(())
    })
}

/// The most memory the loaded images may take, in bytes (64 MB at first): beyond, the ones shown the
/// longest ago are forgotten.
#[unsafe(no_mangle)]
pub extern "C" fn veka_image_cache_limit(bytes: usize) {
    veka_ui::set_image_cache_limit(bytes);
}

/// Forgets every loaded image: the views fetch them again.
#[unsafe(no_mangle)]
pub extern "C" fn veka_image_cache_clear() {
    veka_ui::clear_image_cache();
}

/// Forgets the image of `url` (UTF-8): the views that show it fetch it again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn veka_image_reload(url: *const c_char) {
    guard((), || {
        // SAFETY: contract of the API.
        veka_ui::reload_image(unsafe { string(url, "veka_image_reload") }?);
        Ok(())
    })
}
