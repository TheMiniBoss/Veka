use veka_tooling::*;

fn without_import(_: &str) -> Result<String, String> {
    Err("pas d'import".into())
}

#[test]
fn lists_the_components() {
    let all = components();
    let text = component("Text").expect("Text existe");
    assert_eq!(text.kind, ComponentKind::View);
    let padding = component("padding").expect("padding existe");
    assert_eq!(padding.kind, ComponentKind::Modifier);
    assert!(all.windows(2).all(|w| w[0].name <= w[1].name));
    assert!(component("Inconnu").is_none());
}

#[test]
fn a_correct_file() {
    let src = "view A {\n    Text(\"Bonjour\")\n        .padding(8)\n}\n";
    assert_eq!(check(src, without_import), vec![]);
}

#[test]
fn an_unknown_component() {
    let src = "view A {\n    Texte(\"Bonjour\")\n}\n";
    let p = check(src, without_import);
    assert!(!p.is_empty(), "un composant inconnu doit être signalé");
    assert_eq!(p[0].severity, Severity::Error);
    assert_eq!(p[0].line, 2);
}

#[test]
fn a_syntax_error() {
    let p = check("view A {\n    Text(\n}\n", without_import);
    assert!(p.iter().any(|x| x.severity == Severity::Error));
}

#[test]
fn a_missing_import() {
    let p = check("import \"x.vk\"\nview A { Text(\"a\") }\n", without_import);
    assert!(p.iter().any(|x| x.message.contains("x.vk")));
}

#[test]
fn an_unknown_parameter() {
    let p = check(
        "view A {\n    Text(\"a\", couleurMagique: 3)\n}\n",
        without_import,
    );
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
fn renders_a_png() {
    if !gpu_dispo() {
        return;
    }
    let opts = RenderOptions {
        width: 200,
        height: 100,
        params: vec![("titre".into(), ParamValue::Text("Veka".into()))],
        ..Default::default()
    };
    let png = render_png(VUE, without_import, "Carte", &opts).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let clair = render_rgba(VUE, without_import, "Carte", &opts).unwrap();
    let sombre = render_rgba(
        VUE,
        without_import,
        "Carte",
        &RenderOptions { dark: true, ..opts },
    )
    .unwrap();
    assert_eq!((clair.0, clair.1), (200, 100));
    assert_ne!(clair.2, sombre.2, "clair et sombre doivent différer");
}

#[test]
fn rendering_errors() {
    let opts = RenderOptions::default();
    assert!(matches!(
        render_png(VUE, without_import, "Autre", &opts),
        Err(RenderError::UnknownView { .. })
    ));
    assert!(matches!(
        render_png("view A { Texte(\"a\") }", without_import, "A", &opts),
        Err(RenderError::Invalid(_))
    ));
    let zero = RenderOptions { width: 0, ..opts };
    assert!(matches!(
        render_png(VUE, without_import, "Carte", &zero),
        Err(RenderError::BadSize(_))
    ));
}

fn messages(src: &str) -> Vec<String> {
    check(src, without_import)
        .into_iter()
        .map(|p| p.message)
        .collect()
}

#[test]
fn types_of_the_literals() {
    let m = messages("view A { Text(\"a\").padding(\"x\") }");
    assert!(m.iter().any(|x| x.contains("number is expected")), "{m:?}");
    let m = messages("view A { Slider(value: 3) }");
    assert!(m.iter().any(|x| x.contains("`$name`")), "{m:?}");
    let m = messages("view A { Text(\"a\").foregroundStyle(3) }");
    assert!(!m.is_empty(), "{m:?}");
    // Position exacte : ligne 2.
    let p = check("view A {\n    Text(\"a\").padding(true)\n}\n", without_import);
    assert_eq!(p.first().map(|p| p.line), Some(2), "{p:?}");
}

#[test]
fn an_unknown_enum_with_a_suggestion() {
    let m = messages("view A { Text(\"a\").font(.titel) }");
    assert!(
        m.iter()
            .any(|x| x.contains("unknown `.titel`") && x.contains("`title`")),
        "{m:?}"
    );
}

#[test]
fn too_many_arguments() {
    let m = messages("view A { Text(\"a\").padding(1, 2, 3, 4, 5) }");
    assert!(m.iter().any(|x| x.contains("too many arguments")), "{m:?}");
}

#[test]
fn an_unknown_variable() {
    let m = messages("view A {\n    @State var nombre = 0\n    Text(\"\\(nombrre)\")\n    Text(machin)\n}\n");
    assert!(m.iter().any(|x| x.contains("unknown `machin`")), "{m:?}");
    assert!(
        m.iter()
            .any(|x| x.contains("unknown `nombrre`") && x.contains("`nombre`")),
        "{m:?}"
    );
}

#[test]
fn no_false_positives() {
    // States, parameters, closures, lets, names of events, valid symbols, colors.
    let src = "view A {\n    @Param var titre = \"Salut\"\n    @State var items = [1, 2, 3]\n    let total = 3\n    VStack(spacing: 8) {\n        Text(titre).font(.title).padding(total)\n        ForEach(items) { item in\n            Text(\"\\(item)\")\n        }\n        Button(\"Ok\") { items = [] }\n    }\n    .padding(8, 4)\n}\n";
    assert_eq!(messages(src), Vec::<String>::new());
}

/// The text where `|` marks the cursor: (text without `|`, line, column).
fn cursor(src: &str) -> (String, u32, u32) {
    let i = src.find('|').expect("un curseur `|`");
    let before = &src[..i];
    let line = before.matches('\n').count() as u32 + 1;
    let col = before.rsplit('\n').next().unwrap().chars().count() as u32 + 1;
    (src.replacen('|', "", 1), line, col)
}

fn propositions(src: &str) -> (u32, Vec<String>) {
    let (t, l, c) = cursor(src);
    let r = complete(&t, l, c, without_import);
    (r.start_col, r.items.into_iter().map(|i| i.label).collect())
}

#[test]
fn completes_views_at_the_start_of_a_line() {
    let (start, v) = propositions("view A {\n    Tex|\n}\n");
    assert_eq!(start, 5);
    assert_eq!(v.first().map(String::as_str), Some("Text"), "{v:?}");
    assert!(v.iter().all(|n| n.to_lowercase().contains("tex")));
}

#[test]
fn completes_modifiers() {
    let (_, v) = propositions("view A {\n    Text(\"a\")\n        .pad|\n}\n");
    assert_eq!(v.first().map(String::as_str), Some("padding"), "{v:?}");
    let (_, v) = propositions("view A {\n    Text(\"a\").|\n}\n");
    assert!(
        v.contains(&"font".to_string()) && v.contains(&"padding".to_string()),
        "{v:?}"
    );
}

#[test]
fn completes_parameters_and_values() {
    let (_, v) = propositions("view A {\n    VStack(|) { }\n}\n");
    assert!(v.contains(&"spacing".to_string()), "{v:?}");
    // A label given already is not suggested again.
    let (_, v) = propositions("view A {\n    VStack(spacing: 8, |) { }\n}\n");
    assert!(!v.contains(&"spacing".to_string()), "{v:?}");
    let (_, v) = propositions("view A {\n    Text(\"a\").font(.ti|)\n}\n");
    assert!(v.contains(&"title".to_string()), "{v:?}");
}

#[test]
fn completes_variables_and_top_level_words() {
    let (_, v) = propositions(
        "view A {\n    @State var compteur = 0\n    Text(\"\\(c\")\n    Button(\"x\", comp|)\n}\n",
    );
    assert!(v.contains(&"compteur".to_string()), "{v:?}");
    // The keyword, and the snippet that writes a whole view.
    let (_, v) = propositions("vi|");
    assert_eq!(v, ["view", "view"]);
    // `State` starts with the letters; `Slot` only holds them in order, after it.
    let (_, v) = propositions("view A {\n    @St|\n}\n");
    assert_eq!(v, ["State", "Slot"]);
}

#[test]
fn nothing_in_a_text_or_a_comment() {
    assert!(propositions("view A {\n    Text(\"Tex|\")\n}\n").1.is_empty());
    assert!(propositions("view A {\n    // Tex|\n}\n").1.is_empty());
}

#[test]
fn hover_text() {
    let src = "view A {\n    Text(\"a\").padding(8)\n}\n";
    let h = hover(src, 2, 6, without_import).expect("Text");
    assert!(h.text.contains("**Text**"), "{}", h.text);
    assert_eq!((h.start_col, h.end_col), (5, 9));
    let h = hover(src, 2, 17, without_import).expect("padding");
    assert!(h.text.contains(".padding"), "{}", h.text);
    assert!(hover(src, 2, 1, without_import).is_none());
}
