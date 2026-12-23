//! The icon inside an exported Windows program: an `.ico` becomes its `RT_ICON` and `RT_GROUP_ICON`
//! resources, in place of those of the player.

/// The directory (`GRPICONDIR`) of the pictures of `ico`, numbered from 1, and the pictures.
#[cfg(any(windows, test))]
fn group(ico: &[u8]) -> Result<(Vec<u8>, Vec<&[u8]>), String> {
    let damaged = || "the .ico file is damaged".to_string();
    let header = ico
        .get(..6)
        .filter(|h| h[..4] == [0, 0, 1, 0])
        .ok_or_else(damaged)?;
    let count = u16::from_le_bytes([header[4], header[5]]);
    if count == 0 {
        return Err(damaged());
    }
    let mut directory = header.to_vec();
    let mut pictures = Vec::new();
    for i in 0..count {
        let start = 6 + 16 * usize::from(i);
        let entry = ico.get(start..start + 16).ok_or_else(damaged)?;
        let number = |at: usize| u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]]);
        let (length, place) = (number(8) as usize, number(12) as usize);
        let picture = place
            .checked_add(length)
            .and_then(|end| ico.get(place..end))
            .ok_or_else(damaged)?;
        // The same entry, with the picture's number in place of its offset.
        directory.extend(&entry[..12]);
        directory.extend((i + 1).to_le_bytes());
        pictures.push(picture);
    }
    Ok((directory, pictures))
}

#[cfg(windows)]
pub(crate) use program::set;

#[cfg(windows)]
mod program {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, EnumResourceLanguagesW, EnumResourceNamesW,
        LOAD_LIBRARY_AS_DATAFILE, LoadLibraryExW, UpdateResourceW,
    };
    use windows::core::{BOOL, PCWSTR};

    const ICON: u16 = 3;
    const GROUP_ICON: u16 = 14;

    /// The name of a resource: a number, or a text.
    #[derive(Clone)]
    enum Name {
        Number(u16),
        Text(Vec<u16>),
    }

    impl Name {
        fn pointer(&self) -> PCWSTR {
            match self {
                Name::Number(n) => number(*n),
                Name::Text(t) => PCWSTR(t.as_ptr()),
            }
        }
    }

    /// A numbered resource, or type (`MAKEINTRESOURCE`).
    pub(super) fn number(n: u16) -> PCWSTR {
        PCWSTR(std::ptr::without_provenance(usize::from(n)))
    }

    /// `path` as Windows takes it: UTF-16, ended by 0.
    pub(super) fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    /// Collects the names of the resources of a type.
    unsafe extern "system" fn name_of(_: HMODULE, _: PCWSTR, name: PCWSTR, names: isize) -> BOOL {
        // SAFETY: `names` is the vector given to `EnumResourceNamesW`, which calls this while it waits.
        let names = unsafe { &mut *(names as *mut Vec<Name>) };
        names.push(if (name.0 as usize) >> 16 == 0 {
            Name::Number(name.0 as usize as u16)
        } else {
            // SAFETY: a name that is not a number is a text ended by 0.
            let mut text = unsafe { name.as_wide() }.to_vec();
            text.push(0);
            Name::Text(text)
        });
        BOOL(1)
    }

    /// Collects the languages of a resource.
    unsafe extern "system" fn language_of(
        _: HMODULE,
        _: PCWSTR,
        _: PCWSTR,
        language: u16,
        languages: isize,
    ) -> BOOL {
        // SAFETY: `languages` is the vector given to `EnumResourceLanguagesW`, which calls this while it
        // waits.
        unsafe { &mut *(languages as *mut Vec<u16>) }.push(language);
        BOOL(1)
    }

    /// The icons of `exe`: the type, name and language of each.
    fn icons(exe: &Path) -> Result<Vec<(u16, Name, u16)>, String> {
        let mut found = Vec::new();
        let file = wide(exe);
        // SAFETY: the callbacks get pointers to vectors that live through the calls; the module is freed
        // before the program is written to.
        unsafe {
            let module = LoadLibraryExW(PCWSTR(file.as_ptr()), None, LOAD_LIBRARY_AS_DATAFILE)
                .map_err(|e| format!("{}: {e}", exe.display()))?;
            for kind in [GROUP_ICON, ICON] {
                let mut names: Vec<Name> = Vec::new();
                // No resource of that type is not a failure: the list stays empty.
                let _ =
                    EnumResourceNamesW(Some(module), number(kind), Some(name_of), &raw mut names as isize);
                for name in names {
                    let mut languages: Vec<u16> = Vec::new();
                    let _ = EnumResourceLanguagesW(
                        Some(module),
                        number(kind),
                        name.pointer(),
                        Some(language_of),
                        &raw mut languages as isize,
                    );
                    found.extend(languages.into_iter().map(|l| (kind, name.clone(), l)));
                }
            }
            FreeLibrary(module).map_err(|e| e.to_string())?;
        }
        Ok(found)
    }

    /// Makes the pictures of `ico` the icon of the program `exe`.
    pub(crate) fn set(exe: &Path, ico: &[u8]) -> Result<(), String> {
        let (directory, pictures) = super::group(ico)?;
        let old = icons(exe)?;
        // Explorer shows the first group: the new one takes its name.
        let (name, language) = old
            .iter()
            .find(|(kind, ..)| *kind == GROUP_ICON)
            .map_or((Name::Number(1), 0), |(_, name, language)| {
                (name.clone(), *language)
            });
        let failed = |e: windows::core::Error| format!("{}: {e}", exe.display());
        let file = wide(exe);
        // SAFETY: every pointer given to `UpdateResourceW` lives through the call, which copies the data.
        unsafe {
            let update = BeginUpdateResourceW(PCWSTR(file.as_ptr()), false).map_err(failed)?;
            let put = |kind: u16, name: PCWSTR, language: u16, data: Option<&[u8]>| {
                UpdateResourceW(
                    update,
                    number(kind),
                    name,
                    language,
                    data.map(|d| d.as_ptr().cast()),
                    data.map_or(0, |d| d.len() as u32),
                )
            };
            let written = old
                .iter()
                .try_for_each(|(kind, name, language)| put(*kind, name.pointer(), *language, None))
                .and_then(|()| {
                    pictures
                        .iter()
                        .zip(1..)
                        .try_for_each(|(p, i)| put(ICON, number(i), language, Some(p)))
                })
                .and_then(|()| put(GROUP_ICON, name.pointer(), language, Some(&directory)));
            // Discarded when something could not be written.
            EndUpdateResourceW(update, written.is_err()).map_err(failed)?;
            written.map_err(failed)
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use super::program::{number, wide};
    use super::*;
    #[cfg(windows)]
    use std::path::Path;

    /// An ICO of two pictures, 16 and 256 pixels, whose bytes are not read here.
    fn ico() -> Vec<u8> {
        let mut file = vec![0, 0, 1, 0, 2, 0];
        for (side, length, at) in [(16u8, 3u32, 38u32), (0, 2, 41)] {
            file.extend([side, side, 0, 0, 1, 0, 32, 0]);
            file.extend(length.to_le_bytes());
            file.extend(at.to_le_bytes());
        }
        file.extend(*b"abcde");
        file
    }

    #[test]
    fn an_ico_becomes_its_pictures_and_their_directory() {
        let ico = ico();
        let (directory, pictures) = group(&ico).unwrap();
        assert_eq!(pictures, [&b"abc"[..], &b"de"[..]]);
        // As the ICO's, but each entry ends with the number of its picture instead of its place.
        let mut expected = vec![0, 0, 1, 0, 2, 0];
        expected.extend([16, 16, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 1, 0]);
        expected.extend([0, 0, 0, 0, 1, 0, 32, 0, 2, 0, 0, 0, 2, 0]);
        assert_eq!(directory, expected);
    }

    #[test]
    fn a_damaged_ico_is_refused() {
        let ico = ico();
        for broken in [
            &ico[..4],
            &ico[..20],
            &ico[..ico.len() - 1],
            b"\x89PNG",
            &[0, 0, 1, 0, 0, 0],
        ] {
            assert!(group(broken).is_err(), "{broken:?}");
        }
    }

    /// The bytes of the resource `name` of type `kind` in the program `exe`.
    #[cfg(windows)]
    fn resource(exe: &Path, kind: u16, name: u16) -> Option<Vec<u8>> {
        use windows::Win32::Foundation::FreeLibrary;
        use windows::Win32::System::LibraryLoader::{
            FindResourceW, LOAD_LIBRARY_AS_DATAFILE, LoadLibraryExW, LoadResource, LockResource,
            SizeofResource,
        };
        use windows::core::PCWSTR;
        // SAFETY: the module stays loaded while its resource is read, and its bytes are copied.
        unsafe {
            let file = wide(exe);
            let module = LoadLibraryExW(PCWSTR(file.as_ptr()), None, LOAD_LIBRARY_AS_DATAFILE).ok()?;
            let found = FindResourceW(Some(module), number(name), number(kind));
            let bytes = (!found.is_invalid()).then(|| {
                let data = LoadResource(Some(module), found).unwrap();
                let size = SizeofResource(Some(module), found) as usize;
                std::slice::from_raw_parts(LockResource(data).cast::<u8>(), size).to_vec()
            });
            FreeLibrary(module).unwrap();
            bytes
        }
    }

    #[cfg(windows)]
    #[test]
    fn an_export_takes_the_ico_next_to_the_project_s_icon() {
        use crate::export::{Target, export};
        let dir = std::env::temp_dir().join(format!("veka-exe-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("projects")).unwrap();
        let mut p = crate::Project::create(&dir.join("projects"), "App", crate::Layout::Folder).unwrap();
        std::fs::write(p.resolve("Ressources/AppIcon.png"), "png").unwrap();
        std::fs::write(p.resolve("Ressources/AppIcon.ico"), ico()).unwrap();
        p.manifest.icone = Some("Ressources/AppIcon.png".into());
        p.save().unwrap();
        let player = std::env::current_exe().unwrap();
        let app = export(&p, &dir.join("out"), Target::Windows, &player, &[]).unwrap();
        assert_eq!(
            resource(&app.join("App.exe"), 14, 1),
            Some(group(&ico()).unwrap().0)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_program_takes_the_icon() {
        // A real program: this test's own.
        let exe = std::env::temp_dir().join(format!("veka-exe-icon-{}.exe", std::process::id()));
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        set(&exe, &ico()).unwrap();
        // Set again: the first one is replaced, not added to.
        set(&exe, &ico()).unwrap();
        const ICON: u16 = 3;
        const GROUP_ICON: u16 = 14;
        assert_eq!(resource(&exe, GROUP_ICON, 1), Some(group(&ico()).unwrap().0));
        assert_eq!(resource(&exe, ICON, 1).as_deref(), Some(&b"abc"[..]));
        assert_eq!(resource(&exe, ICON, 2).as_deref(), Some(&b"de"[..]));
        assert_eq!(resource(&exe, ICON, 3), None);
        std::fs::remove_file(exe).unwrap();
    }
}
