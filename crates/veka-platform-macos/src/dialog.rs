//! Les dialogues Ouvrir, Enregistrer et Choisir un dossier (`NSOpenPanel`, `NSSavePanel`).
//!
//! Modaux (`runModal`) : pendant ce temps, les événements des fenêtres Veka sont mis en file (`pump` ne
//! ré-entre pas dans l'application) et traités au retour.

use objc2::rc::Retained;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{MainThreadMarker, NSArray, NSString};

/// Choisit un fichier existant. `extensions` : `["vk", "veka"]`, vide pour tous les fichiers.
/// `title` : la question en haut du dialogue (vide : aucune).
pub fn open_file_dialog(extensions: &[String], title: &str) -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    message(&panel, title);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    // Un paquet `.veka` se choisit comme un fichier.
    panel.setTreatsFilePackagesAsDirectories(false);
    allow(&panel, extensions);
    run(&panel)
}

/// Chooses one or more existing files (`multiple`); empty when cancelled.
pub fn open_files_dialog(extensions: &[String], title: &str, multiple: bool) -> Vec<String> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let panel = NSOpenPanel::openPanel(mtm);
    message(&panel, title);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(multiple);
    panel.setTreatsFilePackagesAsDirectories(false);
    allow(&panel, extensions);
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    let urls = panel.URLs();
    (0..urls.count())
        .filter_map(|i| urls.objectAtIndex(i).path().map(|p| p.to_string()))
        .collect()
}

/// Choisit où enregistrer, avec `default_name` proposé. macOS demande avant d'écraser un fichier.
pub fn save_file_dialog(default_name: &str, extensions: &[String], title: &str) -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSSavePanel::savePanel(mtm);
    message(&panel, title);
    panel.setCanCreateDirectories(true);
    if !default_name.is_empty() {
        // The panel adds the first allowed extension itself: with it already there, an extension the
        // system does not know would show twice (« Untitled.note.note »).
        let name = extensions
            .first()
            .map(|e| e.trim_start_matches(['*', '.']))
            .and_then(|e| default_name.strip_suffix(e)?.strip_suffix('.'))
            .filter(|stem| !stem.is_empty())
            .unwrap_or(default_name);
        panel.setNameFieldStringValue(&NSString::from_str(name));
    }
    allow(&panel, extensions);
    run(&panel)
}

/// Choisit un dossier.
pub fn choose_folder_dialog(title: &str) -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    message(&panel, title);
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setCanCreateDirectories(true);
    panel.setAllowsMultipleSelection(false);
    run(&panel)
}

/// La question en haut du dialogue (et le titre de sa fenêtre, quand elle en a un).
fn message(panel: &NSSavePanel, title: &str) {
    if !title.is_empty() {
        let t = NSString::from_str(title);
        panel.setMessage(Some(&t));
        panel.setTitle(Some(&t));
    }
}

fn allow(panel: &NSSavePanel, extensions: &[String]) {
    let exts: Vec<Retained<NSString>> = extensions
        .iter()
        .map(|e| e.trim_start_matches(['*', '.']))
        .filter(|e| !e.is_empty())
        .map(NSString::from_str)
        .collect();
    if !exts.is_empty() {
        // `allowedContentTypes` demande les UTType ; les extensions suffisent ici.
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&exts)));
    }
}

fn run(panel: &NSSavePanel) -> Option<String> {
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    Some(panel.URL()?.path()?.to_string())
}
