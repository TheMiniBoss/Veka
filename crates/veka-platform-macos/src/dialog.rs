//! The Open, Save and Choose a folder dialogs (`NSOpenPanel`, `NSSavePanel`).
//!
//! Modal (`runModal`): meanwhile, the events of Veka's windows are queued (`pump` does not enter the
//! application again) and handled on return.

use objc2::rc::Retained;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{MainThreadMarker, NSArray, NSString};

/// Chooses an existing file. `extensions`: `["vk", "veka"]`, empty for all files. `title`: the question at
/// the top of the dialog (empty: none).
pub fn open_file_dialog(extensions: &[String], title: &str) -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(mtm);
    message(&panel, title);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    // A `.veka` package is chosen as a file.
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

/// Chooses where to save, with `default_name` proposed. macOS asks before replacing a file.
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

/// Chooses a folder.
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

/// The question at the top of the dialog (and the title of its window, when it has one).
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
        // `allowedContentTypes` asks for UTTypes; extensions are enough here.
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
