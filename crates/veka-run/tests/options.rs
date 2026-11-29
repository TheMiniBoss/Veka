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
