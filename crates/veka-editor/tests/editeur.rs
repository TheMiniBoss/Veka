use std::ffi::OsString;
use std::path::PathBuf;

use veka::lang::Program;
use veka_editor::{EDITOR_VIEW, EDITOR_VK, SIZE, launch_args};

#[test]
fn l_editeur_embarque_se_charge_sans_erreur() {
    let p = Program::new(EDITOR_VK);
    let errors: Vec<_> = p.errors().into_iter().filter(|d| d.is_error()).collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(EDITOR_VK.contains(&format!("view {EDITOR_VIEW}")));
}

#[test]
fn les_arguments_sont_les_fichiers_a_ouvrir() {
    let args = ["-psn_0_12345", "C:\\Projets\\MonApp\\MonApp.veka", "--verbose"].map(OsString::from);
    assert_eq!(
        launch_args(args),
        vec![PathBuf::from("C:\\Projets\\MonApp\\MonApp.veka")]
    );
    assert!(launch_args(Vec::<OsString>::new()).is_empty());
}

/// The editor in each update state: no error when evaluating or drawing.
#[test]
fn the_update_banner_shows_without_errors() {
    use std::rc::Rc;
    use veka::lang::{System, Val};
    use veka::ui::prelude::*;
    use veka_editor::update::{Release, Status, Updater, Version};

    struct Host(Updater);
    impl System for Host {
        fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
            if name == "launchFiles" {
                return Some(Ok(Val::from(Vec::<Val>::new())));
            }
            self.0.call(name, args)
        }
    }

    let release = Release {
        version: Version::parse("0.1.0", Some("261207.3")).unwrap(),
        stable: false,
        asset_name: "VekaSetup-0.1.0-261207.3-x64.exe".into(),
        asset_url: "https://example/VekaSetup.exe".into(),
        sums_url: None,
    };
    let updater = Updater::new(|| {});
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(Host(updater.clone())));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(1280.0, 780.0), 1.0);
    let mut texts_per_state = Vec::new();
    for status in [
        Status::Idle,
        Status::Dev,
        Status::Checking,
        Status::UpToDate,
        Status::Available(release.clone()),
        Status::Downloading(release.clone()),
        Status::Error("no network".into()),
    ] {
        updater.set(status.clone());
        p.set_model(p.model());
        let texts = s
            .frame()
            .commands
            .iter()
            .filter(|c| matches!(c, veka::graphics::DrawCommand::Glyphs(_)))
            .count();
        assert_eq!(Program::take_runtime_error(), None, "{status:?}");
        texts_per_state.push(texts);
    }
    // The banner (text, and a button when a version is available) only shows for an available or
    // downloading version, or an error.
    let [none, dev, checking, up_to_date, available, downloading, error] = texts_per_state[..] else {
        unreachable!()
    };
    assert_eq!((dev, checking, up_to_date), (none, none, none));
    assert!(available >= none + 2, "{texts_per_state:?}");
    assert!(downloading > none && error > none, "{texts_per_state:?}");
}

/// At the smallest window, nothing is cut: the top bar folds what does not fit into its « … » menu,
/// and the three panes keep their tabs and titles on screen, each text on one line.
#[test]
fn the_smallest_window_cuts_nothing() {
    use std::rc::Rc;
    use veka::lang::{System, Val};
    use veka::ui::prelude::*;
    use veka_editor::MIN_SIZE;

    struct Host;
    impl System for Host {
        fn call(&self, name: &str, _args: &[Val]) -> Option<Result<Val, String>> {
            match name {
                "launchFiles" => Some(Ok(Val::from(Vec::<Val>::new()))),
                "appVersion" => Some(Ok(Val::from("0.33.0 (261211.1)"))),
                "updateStatus" => Some(Ok(Val::record([("state", Val::from("upToDate"))]))),
                _ => None,
            }
        }
    }

    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(Host));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    for width in [SIZE.0, 1000.0, MIN_SIZE.0] {
        s.resize(Size::new(width, MIN_SIZE.1), 1.0);
        s.frame();
        s.frame();
        assert_eq!(Program::take_runtime_error(), None);
        let texts = s.texts();
        let rects = s.rects_of("Text");
        assert_eq!(texts.len(), rects.len());
        // The texts shown at the top: the top bar, then the pane titles and the tabs. Folded items and
        // closed sheets are drawn out of the window (above or left of it): a text cut on the left is
        // missing from this list.
        let top: Vec<_> = texts
            .iter()
            .zip(&rects)
            .filter(|(t, r)| !t.is_empty() && r.x() >= 0.0 && r.y() >= 0.0 && r.y() < 100.0)
            .collect();
        for t in [
            "Veka", "Save", "SOURCES", "No file", "Preview", "Project", "Library", "…",
        ] {
            // The « … » menu only shows when something is folded.
            if t == "…" && width != MIN_SIZE.0 {
                continue;
            }
            assert!(
                top.iter().any(|(x, _)| x.as_str() == t),
                "{t} at {width}: {top:?}"
            );
        }
        // Each of those, and the top bar items still in the row, whole and on one line.
        let watched = [
            "Veka",
            "New Project…",
            "Open…",
            "Save",
            "Dark Preview",
            "0.33.0 (261211.1) · up to date",
            "Check for Updates",
            "SOURCES",
            "No file",
            "Preview",
            "Project",
            "Library",
            "…",
        ];
        for (t, r) in top.iter().filter(|(t, _)| watched.contains(&t.as_str())) {
            assert!(
                r.max_x() <= width && r.height() < 24.0,
                "{t} cut or wrapped at {width}: {r:?}"
            );
        }
    }
}
