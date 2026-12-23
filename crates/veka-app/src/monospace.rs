//! The system's monospaced font, for code: `.monospaced()`, `` `code` `` in Markdown and the editor's text.
//! Without one, code is drawn with Veka's own proportional font.

use std::path::PathBuf;

/// The files of the system's monospaced fonts, the first family found winning: its regular face first,
/// then its other faces.
fn candidates() -> Vec<Vec<PathBuf>> {
    let files = |folder: &str, names: &[&str]| -> Vec<PathBuf> {
        names.iter().map(|n| PathBuf::from(folder).join(n)).collect()
    };
    if cfg!(target_os = "macos") {
        let folder = "/System/Library/Fonts";
        vec![
            files(folder, &["SFNSMono.ttf", "SFNSMonoItalic.ttf"]),
            files(folder, &["Menlo.ttc"]),
        ]
    } else if cfg!(windows) {
        let folder = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts";
        vec![files(
            &folder,
            &["consola.ttf", "consolab.ttf", "consolai.ttf", "consolaz.ttf"],
        )]
    } else {
        [
            "/usr/share/fonts/truetype/dejavu",
            "/usr/share/fonts/dejavu",
            "/usr/share/fonts/dejavu-sans-mono-fonts",
            "/usr/share/fonts/TTF",
        ]
        .iter()
        .map(|folder| files(folder, &["DejaVuSansMono.ttf", "DejaVuSansMono-Bold.ttf"]))
        .collect()
    }
}

/// Gives code the system's monospaced font, once per thread. Apps started by Veka have it already.
pub fn install_monospace_font() {
    thread_local! {
        static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if DONE.replace(true) {
        return;
    }
    for faces in candidates() {
        let mut faces = faces.iter();
        let Some(family) = faces
            .next()
            .and_then(|regular| veka_ui::register_font_file(regular).ok())
            .and_then(|families| families.into_iter().next())
        else {
            continue;
        };
        for face in faces {
            // A missing bold or italic is drawn from the regular face.
            let _ = veka_ui::register_font_file(face);
        }
        veka_ui::set_monospace_font(&family);
        return;
    }
}

#[cfg(test)]
mod tests {
    use veka_foundation::Size;
    use veka_ui::Surface;
    use veka_ui::views::Text;

    /// On each system Veka runs on, `i` and `W` of code are as wide as each other.
    #[test]
    fn code_is_monospaced() {
        super::install_monospace_font();
        let width = |text: &str| {
            let mut surface = Surface::new(Text(text).monospaced());
            surface.resize(Size::new(600.0, 100.0), 1.0);
            surface.frame();
            surface.rects_of("Text")[0].size.width
        };
        assert_eq!(width("iiiiiiii"), width("WWWWWWWW"));
    }
}
