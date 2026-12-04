//! Le protocole MCP (JSON-RPC 2.0, un message par ligne) et les outils Veka.

mod base64;
mod tools;

use serde_json::{Value, json};

pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// Réglages du serveur.
#[derive(Clone, Debug)]
pub struct Config {
    /// Le dossier hors duquel aucun fichier n'est modifié (`--root`, sinon le dossier de lancement).
    pub root: std::path::PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root: std::env::current_dir().unwrap_or_else(|_| ".".into()),
        }
    }
}

/// Traite une ligne reçue ; `None` pour une notification (pas de réponse).
pub fn handle_line(line: &str) -> Option<String> {
    handle_line_with(&Config::default(), line)
}

/// Comme [`handle_line`], avec des réglages.
pub fn handle_line_with(config: &Config, line: &str) -> Option<String> {
    let reply = match serde_json::from_str::<Value>(line) {
        Ok(v) => handle_with(config, &v)?,
        Err(e) => error(Value::Null, -32700, &format!("JSON invalide : {e}")),
    };
    Some(reply.to_string())
}

/// Traite un message JSON-RPC ; `None` pour une notification.
pub fn handle(request: &Value) -> Option<Value> {
    handle_with(&Config::default(), request)
}

/// Comme [`handle`], avec des réglages.
pub fn handle_with(config: &Config, request: &Value) -> Option<Value> {
    let id = request.get("id").cloned()?;
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(PROTOCOL_VERSION);
            result(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "veka-mcp", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Outils pour le langage .vk de Veka : list_components et describe_component (catalogue des composants et de leurs paramètres), check_vk (erreurs d'un fichier), render_vk (capture PNG d'une vue), check_project et list_project_files (projets .veka), complete_vk et hover_vk (autocomplétion), edit_vk, write_vk et create_project_file (modifier des .vk, confinés au dossier racine)."
                }),
            )
        }
        "ping" => result(id, json!({})),
        "tools/list" => result(id, json!({ "tools": tools::definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match tools::call(config, name, &args) {
                Some(content) => result(id, content),
                None => error(id, -32602, &format!("outil inconnu : {name}")),
            }
        }
        other => error(id, -32601, &format!("méthode inconnue : {other}")),
    })
}

fn result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}
