//! Secrets encrypted for the user with the data protection of Windows (DPAPI), one value each under
//! `HKCU\Software\Veka\Secrets\<app id>`. The Credential Manager stops at 2560 bytes: too short for some tokens.

use veka_platform::SystemError;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::Win32::System::Registry::REG_BINARY;
use windows::core::PCWSTR;

use crate::registry;

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        // Only read by the functions it is given to.
        pbData: bytes.as_ptr().cast_mut(),
    }
}

/// Encrypts or decrypts `data`. `place` is part of the key: a value copied under another name is refused.
fn convert(data: &[u8], place: &str, encrypt: bool) -> Result<Vec<u8>, SystemError> {
    let (input, entropy) = (blob(data), blob(place.as_bytes()));
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the blobs describe slices that live during the call; Windows allocates `out`, copied then freed.
    unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
        .map_err(|e| SystemError::Other(e.message()))?;
        let bytes = if out.cbData == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec()
        };
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(bytes)
    }
}

fn place(app_id: &str, key: &str) -> Result<(String, String), SystemError> {
    if key.is_empty() || key.contains('\0') {
        return Err(SystemError::Other("a secret needs a name".into()));
    }
    Ok((
        format!("Software\\Veka\\Secrets\\{app_id}"),
        format!("{app_id}\0{key}"),
    ))
}

pub fn secret(app_id: &str, key: &str) -> Result<Option<String>, SystemError> {
    let (folder, place) = place(app_id, key)?;
    let Some(data) = registry::read(&folder, key) else {
        return Ok(None);
    };
    String::from_utf8(convert(&data, &place, false)?)
        .map(Some)
        .map_err(|_| SystemError::Other("this secret is not a text".into()))
}

/// `None` removes it.
pub fn set_secret(app_id: &str, key: &str, value: Option<&str>) -> Result<(), SystemError> {
    let (folder, place) = place(app_id, key)?;
    match value {
        Some(v) => registry::write(&folder, key, REG_BINARY, &convert(v.as_bytes(), &place, true)?),
        None => registry::remove(&folder, key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_kept_encrypted() {
        let app = format!("veka-test-secrets-{}", std::process::id());
        // Longer than the Credential Manager allows.
        let long = "é".repeat(5000);
        for value in ["s3cret", "", &long] {
            set_secret(&app, "token", Some(value)).unwrap();
            assert_eq!(secret(&app, "token").unwrap().as_deref(), Some(value));
        }
        let folder = format!("Software\\Veka\\Secrets\\{app}");
        let raw = registry::read(&folder, "token").unwrap();
        assert!(!raw.windows(6).any(|w| w == "ééé".as_bytes()));
        // Copied under another name, it does not open.
        registry::write(&folder, "other", REG_BINARY, &raw).unwrap();
        assert!(secret(&app, "other").is_err());
        for key in ["token", "other", "other"] {
            set_secret(&app, key, None).unwrap();
        }
        assert_eq!(secret(&app, "token"), Ok(None));
        // SAFETY: the names live during the call; the key is this test's own.
        unsafe {
            let _ = windows::Win32::System::Registry::RegDeleteKeyW(
                windows::Win32::System::Registry::HKEY_CURRENT_USER,
                &windows::core::HSTRING::from(folder),
            );
        }
    }
}
