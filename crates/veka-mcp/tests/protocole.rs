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
        ["list_components", "describe_component", "check_vk", "render_vk"]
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
