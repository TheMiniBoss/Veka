//! The Open, Save and Choose a folder dialogs (`IFileOpenDialog`, `IFileSaveDialog`).
//!
//! Modal: they run in their own message loop. Meanwhile, the events of Veka's windows are queued (`pump` does
//! not enter the application again) and handled on return.

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, FileOpenDialog,
    FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, Interface, PCWSTR};

/// Chooses an existing file. `extensions`: `["vk", "veka"]`, empty for all files. `title`: the question at
/// the top of the dialog (empty: the one of Windows).
pub fn open_file_dialog(extensions: &[String], title: &str) -> Option<String> {
    show(Kind::Open, extensions, "", title).and_then(|p| p.into_iter().next())
}

/// Chooses one or more existing files (`multiple`); empty when cancelled.
pub fn open_files_dialog(extensions: &[String], title: &str, multiple: bool) -> Vec<String> {
    let kind = if multiple { Kind::OpenMany } else { Kind::Open };
    show(kind, extensions, "", title).unwrap_or_default()
}

/// Chooses where to save, with `default_name` proposed. Asks before replacing a file.
pub fn save_file_dialog(default_name: &str, extensions: &[String], title: &str) -> Option<String> {
    show(Kind::Save, extensions, default_name, title).and_then(|p| p.into_iter().next())
}

/// Chooses a folder.
pub fn choose_folder_dialog(title: &str) -> Option<String> {
    show(Kind::Folder, &[], "", title).and_then(|p| p.into_iter().next())
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Open,
    OpenMany,
    Save,
    Folder,
}

/// The path of a chosen item, with forward slashes.
///
/// # Safety
/// `item` is a live shell item.
unsafe fn path_of(item: &IShellItem) -> Option<String> {
    // SAFETY: the string given by `GetDisplayName` is freed once read.
    unsafe {
        let raw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(|p| p.replace('\\', "/"))
    }
}

fn show(kind: Kind, extensions: &[String], default_name: &str, title: &str) -> Option<Vec<String>> {
    // SAFETY: COM calls on the interface thread; the strings of the filters live until the end of `Show`, and
    // the string returned by `GetDisplayName` is freed by `CoTaskMemFree`.
    unsafe {
        // Already initialized on this thread (S_FALSE) or in another mode: the existing state is kept.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let dialog: IFileDialog = if kind == Kind::Save {
            CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)
                .ok()?
                .cast()
                .ok()?
        } else {
            CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                .ok()?
                .cast()
                .ok()?
        };
        let mut options = dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM;
        match kind {
            Kind::Folder => options |= FOS_PICKFOLDERS,
            Kind::Save => options |= FOS_OVERWRITEPROMPT,
            Kind::OpenMany => options |= FOS_ALLOWMULTISELECT,
            Kind::Open => {}
        }
        dialog.SetOptions(options).ok()?;

        let exts: Vec<&str> = extensions
            .iter()
            .map(|e| e.trim_start_matches(['*', '.']))
            .filter(|e| !e.is_empty())
            .collect();
        let name = HSTRING::from(
            exts.iter()
                .map(|e| format!(".{e}"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        let spec = HSTRING::from(
            exts.iter()
                .map(|e| format!("*.{e}"))
                .collect::<Vec<_>>()
                .join(";"),
        );
        let all_name = HSTRING::from("All files");
        let all_spec = HSTRING::from("*.*");
        if kind != Kind::Folder && !exts.is_empty() {
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(name.as_ptr()),
                    pszSpec: PCWSTR(spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(all_name.as_ptr()),
                    pszSpec: PCWSTR(all_spec.as_ptr()),
                },
            ];
            dialog.SetFileTypes(&filters).ok()?;
            if kind == Kind::Save {
                dialog.SetDefaultExtension(&HSTRING::from(exts[0])).ok()?;
            }
        }
        if !title.is_empty() {
            dialog.SetTitle(&HSTRING::from(title)).ok()?;
        }
        if kind == Kind::Save && !default_name.is_empty() {
            dialog.SetFileName(&HSTRING::from(default_name)).ok()?;
        }

        let owner = GetActiveWindow();
        // Cancelled: `Show` returns an error (`ERROR_CANCELLED`).
        dialog.Show((!owner.is_invalid()).then_some(owner)).ok()?;
        if kind == Kind::OpenMany {
            let open: IFileOpenDialog = dialog.cast().ok()?;
            let items = open.GetResults().ok()?;
            let count = items.GetCount().ok()?;
            return Some(
                (0..count)
                    .filter_map(|i| path_of(&items.GetItemAt(i).ok()?))
                    .collect(),
            );
        }
        let item: IShellItem = dialog.GetResult().ok()?;
        path_of(&item).map(|p| vec![p])
    }
}
