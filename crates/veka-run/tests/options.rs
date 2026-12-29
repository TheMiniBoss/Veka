use std::path::PathBuf;

use veka_run::{main_view, parse_args};

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn les_options() {
    let o = parse_args(args(&[
        "hub.vk", "--size", "1000x700", "--view", "Hub", "--title", "Le hub",
    ]))
    .unwrap();
    assert_eq!(o.path, PathBuf::from("hub.vk"));
    assert_eq!(o.size, (1000.0, 700.0));
    assert_eq!(o.view.as_deref(), Some("Hub"));
    assert_eq!(o.title.as_deref(), Some("Le hub"));
    let o = parse_args(args(&["a.vk"])).unwrap();
    assert_eq!((o.size, o.view, o.title), ((800.0, 600.0), None, None));
    assert!(parse_args(args(&[])).unwrap_err().contains("usage"));
    assert!(
        parse_args(args(&["a.vk", "--size", "grand"]))
            .unwrap_err()
            .contains("800x600")
    );
    assert!(
        parse_args(args(&["a.vk", "--vue", "X"]))
            .unwrap_err()
            .contains("--vue")
    );
    assert!(parse_args(args(&["a.vk", "b.vk"])).is_err());
}

#[test]
fn la_vue_ouverte() {
    let src = "view Carte {\n    Text(\"c\")\n}\nview Hub {\n    Carte\n}\n";
    assert_eq!(main_view(src, None).as_deref(), Some("Hub"));
    assert_eq!(main_view(src, Some("Carte")).as_deref(), Some("Carte"));
    let src = "view App {\n    Text(\"a\")\n}\nview Autre {\n    Text(\"b\")\n}\n";
    assert_eq!(main_view(src, None).as_deref(), Some("App"));
    assert_eq!(main_view("theme T {}\n", None), None);
}

#[test]
fn les_sous_commandes() {
    use veka_run::{Command, parse_command};
    let run = |a: &[&str]| parse_command(args(a));
    assert!(
        matches!(run(&["app.vk"]), Ok(Command::Run(o)) if o.path.as_path() == std::path::Path::new("app.vk"))
    );
    assert!(
        matches!(run(&["run", "app.vk", "--size", "300x200"]), Ok(Command::Run(o)) if o.size == (300.0, 200.0))
    );
    assert_eq!(
        run(&["editor", "MonApp.veka"]).unwrap(),
        Command::Editor(vec![PathBuf::from("MonApp.veka")])
    );
    assert_eq!(run(&["editor"]).unwrap(), Command::Editor(vec![]));
    assert_eq!(
        run(&["mcp", "--root", "/p"]).unwrap(),
        Command::Mcp(vec!["--root".into(), "/p".into()])
    );
    assert_eq!(run(&["--version"]).unwrap(), Command::Version);
    assert_eq!(run(&["help"]).unwrap(), Command::Help);
    assert!(run(&[]).unwrap_err().contains("veka editor"));
    assert!(run(&["bonjour"]).unwrap_err().contains("inconnue"));
}

#[test]
fn les_options_du_mcp() {
    let c = veka_mcp::parse_args(args(&["--root", "/projet"]))
        .unwrap()
        .unwrap();
    assert_eq!(c.root, PathBuf::from("/projet"));
    assert!(veka_mcp::parse_args(args(&["--help"])).unwrap().is_none());
    assert!(veka_mcp::parse_args(args(&["--x"])).is_err());
}

/// A document app opens no window for one of its document's views.
#[test]
fn a_document_group_has_no_main_view_of_its_own() {
    let source = "@Observable class Note { var text = \"\" }\n\
                  view Editor { @Environment(Note.self) var note\n TextEditor(text: $note.text) }\n\
                  documentGroup Note(types: [\"note\"]) { Editor() }\n";
    assert_eq!(veka_run::main_view(source, None).as_deref(), Some("App"));
    assert_eq!(
        veka_run::main_view(source, Some("Editor")).as_deref(),
        Some("Editor")
    );
}

#[test]
fn the_guide_goes_in_a_project_or_a_rust_app_only() {
    use veka_run::Command;
    let run = |a: &[&str]| veka_run::parse_command(args(a));
    assert_eq!(run(&["guide"]).unwrap(), Command::Guide(".".into()));
    assert_eq!(run(&["guide", "App"]).unwrap(), Command::Guide("App".into()));
    assert!(run(&["guide", "--x"]).is_err());

    let dir = std::env::temp_dir().join(format!("veka-guide-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(veka_run::guide(&dir).is_err());
    assert!(!dir.join("AGENTS.md").exists());
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"a\"\n").unwrap();
    std::fs::write(dir.join("CLAUDE.md"), "Mine.\n").unwrap();
    veka_run::guide(&dir).unwrap();
    let guide = std::fs::read_to_string(dir.join("AGENTS.md")).unwrap();
    assert!(guide.contains("```rust") && !guide.contains("```vk"));
    assert_eq!(std::fs::read_to_string(dir.join("CLAUDE.md")).unwrap(), "Mine.\n");
    std::fs::remove_dir_all(&dir).unwrap();
}
