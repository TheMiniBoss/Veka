//! Les dialogues Ouvrir, Enregistrer et Choisir un dossier (`IFileOpenDialog`, `IFileSaveDialog`).
//!
//! Modaux : ils tournent dans leur propre boucle de messages. Pendant ce temps, les événements des fenêtres
//! Veka sont mis en file (`pump` ne ré-entre pas dans l'application) et traités au retour.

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

/// Choisit un fichier existant. `extensions` : `["vk", "veka"]`, vide pour tous les fichiers.
/// `title` : la question en haut du dialogue (vide : celle de Windows).
pub fn open_file_dialog(extensions: &[String], title: &str) -> Option<String> {
    show(Kind::Open, extensions, "", title).and_then(|p| p.into_iter().next())
}

/// Chooses one or more existing files (`multiple`); empty when cancelled.
pub fn open_files_dialog(extensions: &[String], title: &str, multiple: bool) -> Vec<String> {
    let kind = if multiple { Kind::OpenMany } else { Kind::Open };
    show(kind, extensions, "", title).unwrap_or_default()
}

/// Choisit où enregistrer, avec `default_name` proposé. Demande avant d'écraser un fichier.
pub fn save_file_dialog(default_name: &str, extensions: &[String], title: &str) -> Option<String> {
    show(Kind::Save, extensions, default_name, title).and_then(|p| p.into_iter().next())
}

/// Choisit un dossier.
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
    // SAFETY : appels COM sur le fil de l'interface ; les chaînes des filtres vivent jusqu'à la fin de
    // `Show`, et la chaîne rendue par `GetDisplayName` est libérée par `CoTaskMemFree`.
    unsafe {
        // Déjà initialisé sur ce fil (S_FALSE) ou dans un autre mode : on garde l'état existant.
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
        let all_name = HSTRING::from("Tous les fichiers");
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
        // Annulé : `Show` rend une erreur (`ERROR_CANCELLED`).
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
