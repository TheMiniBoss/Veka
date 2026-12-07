use std::ffi::OsString;
use std::path::PathBuf;

use veka::lang::Program;
use veka_editor::{EDITOR_VIEW, EDITOR_VK, launch_args};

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
