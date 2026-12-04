use std::fs;
use std::path::{Path, PathBuf};
use veka_tooling::*;

fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("veka-edition-{nom}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

const BON: &str = "view A {\n    Text(\"a\")\n}\n";

#[test]
fn remplace_un_texte() {
    let d = dossier("remplace");
    fs::write(d.join("a.vk"), BON).unwrap();
    let r = edit_file(&d, Path::new("a.vk"), "\"a\"", "\"b\"", false, false).unwrap();
    assert!(r.written && r.replacements == 1 && r.errors_after == 0);
    assert_eq!(
        fs::read_to_string(d.join("a.vk")).unwrap(),
        "view A {\n    Text(\"b\")\n}\n"
    );
    // Introuvable, ambigu.
    assert!(edit_file(&d, Path::new("a.vk"), "zzz", "x", false, false).is_err());
    assert!(
        edit_file(&d, Path::new("a.vk"), "e", "x", false, false)
            .unwrap_err()
            .contains("fois")
    );
}

#[test]
fn annule_si_le_resultat_empire() {
    let d = dossier("annule");
    fs::write(d.join("a.vk"), BON).unwrap();
    let r = edit_file(&d, Path::new("a.vk"), "Text", "Texte", false, false).unwrap();
    assert!(!r.written);
    assert_eq!((r.errors_before, r.errors_after), (0, 1));
    assert_eq!(
        fs::read_to_string(d.join("a.vk")).unwrap(),
        BON,
        "le fichier n'a pas changé"
    );
    // Avec allow_errors, c'est écrit.
    let r = edit_file(&d, Path::new("a.vk"), "Text", "Texte", false, true).unwrap();
    assert!(r.written);
    // Corriger un fichier déjà faux est permis, même s'il reste des erreurs.
    let r = edit_file(&d, Path::new("a.vk"), "\"a\"", "\"c\"", false, false).unwrap();
    assert!(r.written, "{r:?}");
}

#[test]
fn ecrit_un_nouveau_fichier() {
    let d = dossier("ecrit");
    let r = write_file(&d, Path::new("n.vk"), "view B {\n  Texte(\"x\")\n}\n", false).unwrap();
    assert!(!r.written);
    assert!(!d.join("n.vk").exists());
    assert!(write_file(&d, Path::new("n.vk"), BON, false).unwrap().written);
    assert!(d.join("n.vk").exists());
}

#[test]
fn reste_dans_le_dossier() {
    let d = dossier("confine");
    let autre = dossier("autre");
    fs::write(autre.join("x.vk"), BON).unwrap();
    assert!(confine(&d, Path::new("../x.vk")).unwrap_err().contains(".."));
    assert!(
        confine(&d, &autre.join("x.vk"))
            .unwrap_err()
            .contains("en dehors")
    );
    assert!(confine(&d, Path::new("a.txt")).unwrap_err().contains(".vk"));
    assert!(confine(&d, Path::new("a.vk")).is_ok());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&autre, d.join("lien")).unwrap();
        assert!(
            confine(&d, Path::new("lien/x.vk"))
                .unwrap_err()
                .contains("en dehors")
        );
    }
}

#[test]
fn cree_un_fichier_de_projet() {
    let d = dossier("projet");
    let p = veka_project::Project::create(&d, "App", veka_project::Layout::Folder).unwrap();
    let racine = p.root().to_path_buf();
    let r = create_project_file(&d, &racine, "Ecrans/Accueil.vk", None).unwrap();
    assert!(r.written);
    let texte = fs::read_to_string(racine.join("Sources/Ecrans/Accueil.vk")).unwrap();
    assert!(texte.starts_with("view Accueil {"), "{texte}");
    assert!(
        create_project_file(&d, &racine, "Ecrans/Accueil.vk", None)
            .unwrap_err()
            .contains("existe déjà")
    );
    assert!(create_project_file(&d, &racine, "../Hors.vk", None).is_err());
    assert!(create_project_file(&d, &racine, "x.txt", None).is_err());
    assert_eq!(check_project(&racine).unwrap().errors(), 0);
}
