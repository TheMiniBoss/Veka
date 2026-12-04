use serde_json::{Value, json};
use veka_mcp::{handle, handle_line};

fn call(name: &str, args: Value) -> Value {
    let r = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
    r["result"].clone()
}

fn texte(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap_or("").to_string()
}

#[test]
fn initialize_et_liste() {
    let r = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })).unwrap();
    assert_eq!(r["result"]["serverInfo"]["name"], "veka-mcp");
    let r = handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
    let noms: Vec<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        noms,
        [
            "list_components",
            "describe_component",
            "check_vk",
            "complete_vk",
            "hover_vk",
            "check_project",
            "list_project_files",
            "edit_vk",
            "write_vk",
            "create_project_file",
            "render_vk"
        ]
    );
}

#[test]
fn notification_sans_reponse() {
    assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    let r: Value = serde_json::from_str(&handle_line("pas du json").unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32700);
}

#[test]
fn composants() {
    let r = call("list_components", json!({ "kind": "modifier", "query": "pad" }));
    let liste: Value = serde_json::from_str(&texte(&r)).unwrap();
    assert_eq!(liste[0]["name"], "padding");
    let r = call("describe_component", json!({ "name": "Text" }));
    assert_eq!(r["isError"], false);
    assert!(
        call("describe_component", json!({ "name": "Zzz" }))["isError"]
            .as_bool()
            .unwrap()
    );
}

#[test]
fn verification() {
    let ok = call("check_vk", json!({ "source": "view A { Text(\"a\") }" }));
    assert!(texte(&ok).contains("\"ok\": true"));
    let ko = call("check_vk", json!({ "source": "view A {\n  Texte(\"a\")\n}" }));
    let rapport: Value = serde_json::from_str(&texte(&ko)).unwrap();
    assert_eq!(rapport["ok"], false);
    assert_eq!(rapport["problems"][0]["line"], 2);
    assert_eq!(call("nimporte", json!({})), Value::Null);
}

#[test]
fn capture() {
    if veka_tooling::render_png(
        "view A { Text(\"a\") }",
        |_| Err(String::new()),
        "A",
        &Default::default(),
    )
    .is_err()
    {
        eprintln!("pas de GPU, test ignoré");
        return;
    }
    let r = call(
        "render_vk",
        json!({ "source": "view A { Text(\"a\") }", "width": 120, "height": 60, "dark": true }),
    );
    assert_eq!(r["isError"], false);
    assert_eq!(r["content"][0]["type"], "image");
    assert!(
        r["content"][0]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBORw0KGgo")
    );
    assert!(
        call(
            "render_vk",
            json!({ "source": "view A { Text(\"a\") }", "view": "B" })
        )["isError"]
            .as_bool()
            .unwrap()
    );
}

#[test]
fn projet() {
    let dir = std::env::temp_dir().join(format!("veka-mcp-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let p = veka_project::Project::create(&dir, "Bonjour", veka_project::Layout::Folder).unwrap();
    let racine = p.root().to_string_lossy().to_string();

    let r = call("check_project", json!({ "path": racine }));
    let rapport: Value = serde_json::from_str(&texte(&r)).unwrap();
    assert_eq!(rapport["ok"], true, "{rapport}");
    let fichiers: Value =
        serde_json::from_str(&texte(&call("list_project_files", json!({ "path": racine })))).unwrap();
    assert!(
        fichiers
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f.as_str().unwrap().ends_with(".vk"))
    );

    // Un .vk cassé dans Sources : l'erreur est rattachée à son fichier.
    std::fs::write(p.resolve("Sources/Casse.vk"), "view B {\n  Texte(1)\n}\n").unwrap();
    let r = call("check_project", json!({ "path": racine }));
    let rapport: Value = serde_json::from_str(&texte(&r)).unwrap();
    assert_eq!(rapport["ok"], false);
    assert_eq!(rapport["problems"][0]["file"], "Sources/Casse.vk");
    assert_eq!(rapport["problems"][0]["line"], 2);

    // Pas un projet.
    assert!(
        call("check_project", json!({ "path": dir.to_string_lossy() }))["isError"]
            .as_bool()
            .unwrap()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn completion_et_survol() {
    let src = "view A {\n    Tex\n}\n";
    let r = call("complete_vk", json!({ "source": src, "line": 2, "col": 8 }));
    let liste: Value = serde_json::from_str(&texte(&r)).unwrap();
    assert_eq!(liste["start_col"], 5);
    assert_eq!(liste["items"][0]["label"], "Text");
    let r = call(
        "hover_vk",
        json!({ "source": "view A { Text(\"a\") }", "line": 1, "col": 11 }),
    );
    assert!(texte(&r).contains("Text"));
    assert!(
        call("complete_vk", json!({ "source": src }))["isError"]
            .as_bool()
            .unwrap()
    );
}

#[test]
fn modifications_confinees() {
    let dir = std::env::temp_dir().join(format!("veka-mcp-edit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = veka_mcp::Config { root: dir.clone() };
    let appel = |nom: &str, args: Value| {
        veka_mcp::handle_with(&cfg, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nom, "arguments": args } })).unwrap()["result"].clone()
    };
    let r = appel(
        "write_vk",
        json!({ "path": "a.vk", "content": "view A { Text(\"a\") }" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    assert!(texte(&r).contains("\"written\": true"));
    let r = appel(
        "edit_vk",
        json!({ "path": "a.vk", "old_text": "Text", "new_text": "Texte" }),
    );
    assert!(texte(&r).contains("\"written\": false"), "{}", texte(&r));
    let r = appel(
        "edit_vk",
        json!({ "path": "a.vk", "old_text": "\"a\"", "new_text": "\"b\"" }),
    );
    assert!(texte(&r).contains("\"written\": true"));
    assert!(
        std::fs::read_to_string(dir.join("a.vk"))
            .unwrap()
            .contains("\"b\"")
    );
    // Hors du dossier racine.
    let r = appel(
        "write_vk",
        json!({ "path": "../dehors.vk", "content": "view A { Text(\"a\") }" }),
    );
    assert_eq!(r["isError"], true);
    let r = appel(
        "write_vk",
        json!({ "path": "/tmp/dehors.vk", "content": "view A { Text(\"a\") }" }),
    );
    assert_eq!(r["isError"], true);
    let _ = std::fs::remove_dir_all(&dir);
}
