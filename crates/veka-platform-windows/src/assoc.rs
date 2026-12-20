//! The document types of an app, written in the registry of the user (`HKCU\Software\Classes`), so that
//! a double-click in the Explorer opens their files with it.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::core::PCWSTR;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Writes `value` as the default value (or `name`) of `HKCU\Software\Classes\<key>`.
fn set(key: &str, name: Option<&str>, value: &str) -> bool {
    let key = wide(&format!("Software\\Classes\\{key}"));
    let name = name.map(wide);
    let data = wide(value);
    // SAFETY: valid, NUL-ended texts during the call.
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    };
    r.is_ok()
}

/// Makes the program `exe` open the files of `types` (their name, their extensions without dot), under
/// the id `prog_id` (`"com.example.notes"`). Returns `false` if the registry refused.
pub fn register_document_types(
    prog_id: &str,
    exe: &std::path::Path,
    types: &[(String, Vec<String>)],
) -> bool {
    let exe = exe.display().to_string();
    let mut ok = true;
    for (i, (name, extensions)) in types.iter().enumerate() {
        let id = format!("{prog_id}.{}", i + 1);
        ok &= set(&id, None, name);
        ok &= set(&format!("{id}\\DefaultIcon"), None, &format!("\"{exe}\",0"));
        ok &= set(
            &format!("{id}\\shell\\open\\command"),
            None,
            &format!("\"{exe}\" \"%1\""),
        );
        for ext in extensions {
            ok &= set(&format!(".{ext}\\OpenWithProgids"), Some(&id), "");
        }
    }
    // SAFETY: no item: tells the Explorer that the associations changed.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    ok
}
