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

/// L'éditeur avec la mise à jour dans chaque état : aucune erreur à l'évaluation ni au dessin.
#[test]
fn la_banniere_de_mise_a_jour_s_affiche_sans_erreur() {
    use std::rc::Rc;
    use veka::lang::{System, Val};
    use veka::ui::prelude::*;
    use veka_editor::update::{Release, Status, Updater, Version};

    struct Hote(Updater);
    impl System for Hote {
        fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
            if name == "launchFiles" {
                return Some(Ok(Val::from(Vec::<Val>::new())));
            }
            self.0.call(name, args)
        }
    }

    let release = Release {
        version: Version::parse("0.1.0", Some("261207.3")).unwrap(),
        asset_name: "VekaSetup-0.1.0-261207.3-x64.exe".into(),
        asset_url: "https://exemple/VekaSetup.exe".into(),
        sums_url: None,
    };
    let updater = Updater::new(|| {});
    let p = Program::new(EDITOR_VK);
    p.set_system(Rc::new(Hote(updater.clone())));
    let mut s = Surface::new(p.view(EDITOR_VIEW));
    s.resize(Size::new(1280.0, 780.0), 1.0);
    let mut textes_par_etat = Vec::new();
    for status in [
        Status::Idle,
        Status::Dev,
        Status::Checking,
        Status::UpToDate,
        Status::Available(release.clone()),
        Status::Downloading(release.clone()),
        Status::Error("pas de réseau".into()),
    ] {
        updater.set(status.clone());
        p.set_model(p.model());
        let textes = s
            .frame()
            .commands
            .iter()
            .filter(|c| matches!(c, veka::graphics::DrawCommand::Glyphs(_)))
            .count();
        assert_eq!(Program::take_runtime_error(), None, "{status:?}");
        textes_par_etat.push(textes);
    }
    // La bannière (texte, et bouton quand une version est disponible) n'apparaît qu'avec une version
    // disponible, en téléchargement ou une erreur.
    let [aucun, dev, recherche, a_jour, disponible, telechargement, erreur] = textes_par_etat[..] else {
        unreachable!()
    };
    assert_eq!((aucun, dev, recherche, a_jour), (aucun, aucun, aucun, aucun));
    assert!(disponible >= aucun + 2, "{textes_par_etat:?}");
    assert!(telechargement > aucun && erreur > aucun, "{textes_par_etat:?}");
}
