use veka_tooling::*;

fn sans_import(_: &str) -> Result<String, String> {
    Err("pas d'import".into())
}

#[test]
fn liste_les_composants() {
    let all = components();
    let text = component("Text").expect("Text existe");
    assert_eq!(text.kind, ComponentKind::View);
    let padding = component("padding").expect("padding existe");
    assert_eq!(padding.kind, ComponentKind::Modifier);
    assert!(all.windows(2).all(|w| w[0].name <= w[1].name));
    assert!(component("Inconnu").is_none());
}

#[test]
fn fichier_correct() {
    let src = "view A {\n    Text(\"Bonjour\")\n        .padding(8)\n}\n";
    assert_eq!(check(src, sans_import), vec![]);
}

#[test]
fn composant_inconnu() {
    let src = "view A {\n    Texte(\"Bonjour\")\n}\n";
    let p = check(src, sans_import);
    assert!(!p.is_empty(), "un composant inconnu doit être signalé");
    assert_eq!(p[0].severity, Severity::Error);
    assert_eq!(p[0].line, 2);
}

#[test]
fn erreur_de_syntaxe() {
    let p = check("view A {\n    Text(\n}\n", sans_import);
    assert!(p.iter().any(|x| x.severity == Severity::Error));
}

#[test]
fn import_manquant() {
    let p = check("import \"x.vk\"\nview A { Text(\"a\") }\n", sans_import);
    assert!(p.iter().any(|x| x.message.contains("x.vk")));
}

#[test]
fn parametre_inconnu() {
    let p = check("view A {\n    Text(\"a\", couleurMagique: 3)\n}\n", sans_import);
    assert!(!p.is_empty(), "un paramètre inconnu doit être signalé");
}

const VUE: &str =
    "view Carte {\n    @Param var titre = \"Salut\"\n    Text(titre)\n        .padding(24)\n}\n";

fn gpu_dispo() -> bool {
    match veka_render_wgpu::Gpu::headless() {
        Ok(_) => true,
        Err(e) => {
            eprintln!("pas de GPU, test ignoré : {e:?}");
            false
        }
    }
}

#[test]
fn rendu_png() {
    if !gpu_dispo() {
        return;
    }
    let opts = RenderOptions {
        width: 200,
        height: 100,
        params: vec![("titre".into(), ParamValue::Text("Veka".into()))],
        ..Default::default()
    };
    let png = render_png(VUE, sans_import, "Carte", &opts).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let clair = render_rgba(VUE, sans_import, "Carte", &opts).unwrap();
    let sombre = render_rgba(VUE, sans_import, "Carte", &RenderOptions { dark: true, ..opts }).unwrap();
    assert_eq!((clair.0, clair.1), (200, 100));
    assert_ne!(clair.2, sombre.2, "clair et sombre doivent différer");
}

#[test]
fn rendu_erreurs() {
    let opts = RenderOptions::default();
    assert!(matches!(
        render_png(VUE, sans_import, "Autre", &opts),
        Err(RenderError::UnknownView { .. })
    ));
    assert!(matches!(
        render_png("view A { Texte(\"a\") }", sans_import, "A", &opts),
        Err(RenderError::Invalid(_))
    ));
    let zero = RenderOptions { width: 0, ..opts };
    assert!(matches!(
        render_png(VUE, sans_import, "Carte", &zero),
        Err(RenderError::BadSize(_))
    ));
}
