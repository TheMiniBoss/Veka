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
