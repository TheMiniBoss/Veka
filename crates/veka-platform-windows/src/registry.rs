//! Values of `HKEY_CURRENT_USER`.

use veka_platform::SystemError;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_VALUE_TYPE, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::core::HSTRING;

/// `s` as a `REG_SZ` is kept: UTF-16 with its final zero.
pub(crate) fn text(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn check(e: WIN32_ERROR) -> Result<(), SystemError> {
    e.ok().map_err(|e| SystemError::Other(e.message()))
}

/// The bytes of a text or binary value, if it is there.
pub(crate) fn read(key: &str, name: &str) -> Option<Vec<u8>> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut data = vec![0u8; 512];
    loop {
        let mut size = data.len() as u32;
        // SAFETY: `data` holds `size` bytes; the names live during the call.
        let e = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                RRF_RT_REG_SZ | RRF_RT_REG_BINARY,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if e == ERROR_MORE_DATA {
            // At least twice as much: the value may grow between two calls.
            data.resize((size as usize).max(data.len() * 2), 0);
            continue;
        }
        data.truncate(size as usize);
        return e.is_ok().then_some(data);
    }
}

pub(crate) fn write(key: &str, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<(), SystemError> {
    // SAFETY: the names live during the call; the size is that of `data`.
    check(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            kind.0,
            Some(data.as_ptr().cast()),
            data.len() as u32,
        )
    })
}

/// Removes a value; one that is not there is not an error.
pub(crate) fn remove(key: &str, name: &str) -> Result<(), SystemError> {
    // SAFETY: the names live during the call.
    match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name)) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        e => check(e),
    }
}
