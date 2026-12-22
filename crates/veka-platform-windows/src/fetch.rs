//! Downloads with WinHTTP: the system's proxy settings and certificates apply, as in the other apps.
//! Each download runs on a thread of its own: the callback runs there.

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_INTERNET_SCHEME_HTTPS,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
    WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR, w};

/// What a download gives back: the bytes, or why it failed.
pub type FetchDone = Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>;

/// Downloads `url` in the background (`http`, `https`, or `file` read from the disk), then calls `done`
/// once, on another thread.
pub fn fetch_url(url: &str, done: FetchDone) {
    let url = url.to_owned();
    let spawned = std::thread::Builder::new()
        .name("veka-fetch".into())
        .spawn(move || {
            let result = if let Some(path) = file_path(&url) {
                std::fs::read(&path).map_err(|e| e.to_string())
            } else {
                download(&url)
            };
            done(result);
        });
    if let Err(e) = spawned {
        eprintln!("veka: cannot start a download: {e}");
    }
}

/// The path of a `file:///C:/…` address.
fn file_path(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("file:///")
        .or_else(|| url.strip_prefix("file://"))?;
    Some(percent_decode(rest).replace('/', "\\"))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A WinHTTP handle, closed when dropped.
struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void, what: &str) -> Result<Handle, String> {
        if h.is_null() {
            Err(format!("{what}: {}", windows::core::Error::from_thread()))
        } else {
            Ok(Handle(h))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle WinHTTP gave, closed once.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let wide: Vec<u16> = url.encode_utf16().collect();
    let mut parts = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        // -1: WinHTTP points into `wide` for these parts.
        dwSchemeLength: u32::MAX,
        dwHostNameLength: u32::MAX,
        dwUrlPathLength: u32::MAX,
        dwExtraInfoLength: u32::MAX,
        ..Default::default()
    };
    // SAFETY: `wide` outlives `parts`, whose pointers point into it; the handles are closed by `Handle`.
    unsafe {
        WinHttpCrackUrl(&wide, 0, &mut parts).map_err(|e| format!("not a valid address: {e}"))?;
        let host = String::from_utf16_lossy(std::slice::from_raw_parts(
            parts.lpszHostName.0,
            parts.dwHostNameLength as usize,
        ));
        // The path with its query (`/a/b.png?x=1`).
        let path_len = (parts.dwUrlPathLength + parts.dwExtraInfoLength) as usize;
        let path = if path_len == 0 || parts.lpszUrlPath.is_null() {
            "/".to_owned()
        } else {
            String::from_utf16_lossy(std::slice::from_raw_parts(parts.lpszUrlPath.0, path_len))
        };
        let session = Handle::new(
            WinHttpOpen(
                w!("Veka"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ),
            "WinHttpOpen",
        )?;
        // Name resolution, connection, sending: 30 s each; receiving: 60 s.
        let _ = WinHttpSetTimeouts(session.0, 30_000, 30_000, 30_000, 60_000);
        let connection = Handle::new(
            WinHttpConnect(session.0, &HSTRING::from(host), parts.nPort, 0),
            "WinHttpConnect",
        )?;
        let flags = if parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = Handle::new(
            WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            ),
            "WinHttpOpenRequest",
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|e| e.message())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| e.message())?;
        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.message())?;
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        let mut out = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut available).map_err(|e| e.message())?;
            if available == 0 {
                break;
            }
            let start = out.len();
            out.resize(start + available as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(request.0, out[start..].as_mut_ptr().cast(), available, &mut read)
                .map_err(|e| e.message())?;
            out.truncate(start + read as usize);
            if read == 0 {
                break;
            }
        }
        Ok(out)
    }
}
