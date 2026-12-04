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
