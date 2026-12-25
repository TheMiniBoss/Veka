use crate::{Config, base64};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use veka_tooling::guidelines::{self, Rule, TokenValue};
use veka_tooling::{
    ChildrenInfo, ComponentInfo, ComponentKind, ParamValue, Problem, RenderError, RenderOptions, Severity,
};

pub fn definitions() -> Value {
    let source_or_path = json!({
        "path": { "type": "string", "description": "Chemin d'un fichier .vk (ses imports sont lus depuis son dossier)." },
        "source": { "type": "string", "description": "Texte .vk, à la place de `path`." },
        "base_dir": { "type": "string", "description": "Avec `source` : dossier où chercher les imports." }
    });
    json!([
        {
            "name": "list_components",
            "description": "Liste les composants (vues) et modificateurs de Veka avec leurs paramètres. Filtres facultatifs : `kind` (view ou modifier) et `query` (texte dans le nom).",
            "inputSchema": { "type": "object", "properties": {
                "kind": { "type": "string", "enum": ["view", "modifier"] },
                "query": { "type": "string" }
            } }
        },
        {
            "name": "describe_component",
            "description": "Describes a component or a modifier: doc, accepted children, parameters (type, possible values, required), and the Veka Guidelines rules that name it.",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] }
        },
        {
            "name": "check_vk",
            "description": "Checks a .vk file: syntax errors, unknown components or parameters, imports, with line and column; then Veka Design Check warnings, each with its rule (`VG-…`, see get_guideline) and a fix when there is one. A project's `veka.toml` `[design] allow` is respected for `path`.",
            "inputSchema": { "type": "object", "properties": {
                "path": source_or_path["path"], "source": source_or_path["source"], "base_dir": source_or_path["base_dir"],
                "design": { "type": "boolean", "description": "Include the design warnings (true by default)." }
            } }
        },
        {
            "name": "list_guidelines",
            "description": "Lists the Veka Guidelines: each page (slug, title) and its rules (id, level must/should, statement, whether Design Check reports it). Optional filters: `query` (text in a statement or id) and `level`.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string" },
                "level": { "type": "string", "enum": ["must", "should"] }
            } }
        },
        {
            "name": "get_guideline",
            "description": "The text of a guidelines page (`presentations`, `color`…; `README` is the overview) or of one rule (`VG-BUTTON-03`), in Markdown with its examples.",
            "inputSchema": { "type": "object", "properties": {
                "topic": { "type": "string", "description": "A page slug or a rule id." }
            }, "required": ["topic"] }
        },
        {
            "name": "list_tokens",
            "description": "Lists the design tokens and their values in Veka's default theme: spacing, radius (points), duration (seconds), material (opacity) and colors (light and dark). Use their names (`.medium`, `.accent`) instead of literal values.",
            "inputSchema": { "type": "object", "properties": {
                "family": { "type": "string", "enum": ["spacing", "radius", "duration", "material", "color"] }
            } }
        },
        {
            "name": "complete_vk",
            "description": "Propositions d'autocomplétion à une position d'un texte .vk (même à moitié écrit) : vues, modificateurs, paramètres, valeurs d'énumération, variables. `line` et `col` partent de 1.",
            "inputSchema": { "type": "object", "properties": {
                "path": source_or_path["path"], "source": source_or_path["source"], "base_dir": source_or_path["base_dir"],
                "line": { "type": "integer" }, "col": { "type": "integer" }
            }, "required": ["line", "col"] }
        },
        {
            "name": "hover_vk",
            "description": "Explication du mot à une position d'un texte .vk : composant, modificateur, paramètre ou variable.",
            "inputSchema": { "type": "object", "properties": {
                "path": source_or_path["path"], "source": source_or_path["source"], "base_dir": source_or_path["base_dir"],
                "line": { "type": "integer" }, "col": { "type": "integer" }
            }, "required": ["line", "col"] }
        },
        {
            "name": "check_project",
            "description": "Vérifie un projet .veka : manifeste, fichiers cités (entrée, icône, couleurs), dossier Sources, vue annoncée, puis chaque .vk de Sources avec ligne et colonne.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string", "description": "Le fichier .veka, le dossier du projet ou le paquet Nom.veka." }
            }, "required": ["path"] }
        },
        {
            "name": "list_project_files",
            "description": "Liste les fichiers d'un projet .veka (Sources et Ressources), chemins relatifs à la racine.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string", "description": "Le fichier .veka, le dossier du projet ou le paquet Nom.veka." }
            }, "required": ["path"] }
        },
        {
            "name": "edit_vk",
            "description": "Modifie un fichier .vk en remplaçant un texte exact par un autre (comme un remplacement dans un éditeur). Le résultat est vérifié : s'il a plus d'erreurs qu'avant, rien n'est écrit et les erreurs sont renvoyées (sauf allow_errors). Confiné au dossier racine du serveur, fichiers .vk et .veka seulement.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "old_text": { "type": "string", "description": "Texte exact à remplacer ; doit être unique, sinon replace_all." },
                "new_text": { "type": "string" },
                "replace_all": { "type": "boolean" },
                "allow_errors": { "type": "boolean", "description": "Écrire même si le résultat a plus d'erreurs." },
                "preview": { "type": "boolean", "description": "Joindre une capture de la vue modifiée (voir `view`)." },
                "view": { "type": "string" }
            }, "required": ["path", "old_text", "new_text"] }
        },
        {
            "name": "write_vk",
            "description": "Crée un fichier .vk ou remplace tout son contenu. Un nouveau fichier doit être sans erreur ; un fichier existant ne doit pas avoir plus d'erreurs qu'avant (sauf allow_errors). Confiné au dossier racine du serveur.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "content": { "type": "string" },
                "allow_errors": { "type": "boolean" },
                "preview": { "type": "boolean" },
                "view": { "type": "string" }
            }, "required": ["path", "content"] }
        },
        {
            "name": "list_declarations",
            "description": "Lists the declarations of a .vk file (each view written in a body), in the order of the text: name, id in the tree (\"0.2.1\"), line and column, and modifiers. design_edit names a declaration by this id; an id holds until the text changes above it.",
            "inputSchema": { "type": "object", "properties": {
                "path": source_or_path["path"], "source": source_or_path["source"], "base_dir": source_or_path["base_dir"]
            } }
        },
        {
            "name": "design_edit",
            "description": "Edits a .vk file the way Veka Editor's Design mode does, on one declaration (a view written in a body, named by its id in the tree, such as \"0.2.1\", as list_declarations gives it). Operations: set_argument (id, label, value), insert_child (parent, index, code), remove (id), duplicate (id), move (id, parent, index), set_modifier (id, name, arguments), remove_modifier (id, name), add_state (view, name, value), set_action (id, code: the statements of a Button's action, one per line), route_screen (view: the entry view, name: a screen, file: its file from the entry file; writes the import, the path, the NavigationStack and the destination it needs so that NavigationLink(\"…\", value: \"Name\") and path.append(\"Name\") show it), sheet_screen (view, name: a screen, file: its file, empty when it is in the same file; writes showName, the .sheet and its .on(close), so that showName = true opens it; the screen needs @Event close, and emit close closes it), listen_screen (name: a screen shown as a page by route_screen, in the entry file; arguments: the events to listen to, go and/or back, separated by commas; its branch gets .on(go) { page in path.append(page) } and .on(back) { path.removeLast() }, so that emit go(\"Detail\") and emit back in that screen, which declares @Event go(String) and @Event back, navigate). Only the bytes needed change; the edit is refused if the code would no longer read or would have more problems. Confined to the server's root folder.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "operation": { "type": "string", "enum": ["set_argument", "insert_child", "remove", "duplicate", "move", "set_modifier", "remove_modifier", "add_state", "set_action", "route_screen", "sheet_screen", "listen_screen"] },
                "id": { "type": "string", "description": "The declaration to change." },
                "parent": { "type": "string", "description": "insert_child, move: the container." },
                "index": { "type": "integer", "description": "insert_child, move: its place among the children of parent (the end when left out)." },
                "label": { "type": "string" },
                "value": { "type": "string", "description": ".vk code: the argument's or the state's value." },
                "code": { "type": "string", "description": "insert_child: the view to write, in .vk; set_action: the action's statements." },
                "name": { "type": "string", "description": "The modifier, the new state, or the screen of route_screen, sheet_screen and listen_screen." },
                "file": { "type": "string", "description": "route_screen, sheet_screen: the screen's file, from the edited file (Detail.vk)." },
                "arguments": { "type": "string", "description": "set_modifier: its arguments in .vk, without parentheses; listen_screen: the events (go, back)." },
                "view": { "type": "string", "description": "add_state, route_screen, sheet_screen: the view; also the view to capture with preview." },
                "preview": { "type": "boolean" }
            }, "required": ["path", "operation"] }
        },
        {
            "name": "create_project_file",
            "description": "Crée un fichier .vk dans le dossier Sources d'un projet .veka, avec une vue de départ (ou `content`). Crée les sous-dossiers nécessaires ; refuse un fichier qui existe déjà.",
            "inputSchema": { "type": "object", "properties": {
                "project": { "type": "string", "description": "Le fichier .veka, le dossier du projet ou le paquet." },
                "file": { "type": "string", "description": "Chemin relatif à Sources/, par exemple Ecrans/Accueil.vk." },
                "content": { "type": "string" }
            }, "required": ["project", "file"] }
        },
        {
            "name": "render_vk",
            "description": "Génère une capture PNG d'une vue d'un fichier .vk, sans fenêtre (demande un GPU, même logiciel).",
            "inputSchema": { "type": "object", "properties": {
                "path": source_or_path["path"], "source": source_or_path["source"], "base_dir": source_or_path["base_dir"],
                "view": { "type": "string", "description": "Nom de la vue ; par défaut la première du fichier." },
                "width": { "type": "integer", "description": "Largeur en points (800 par défaut)." },
                "height": { "type": "integer", "description": "Hauteur en points (600 par défaut)." },
                "scale": { "type": "number", "description": "Échelle d'affichage (1 par défaut, 2 pour Retina)." },
                "dark": { "type": "boolean", "description": "Mode sombre." },
                "time": { "type": "number", "description": "Instant de l'animation, en secondes." },
                "params": { "type": "object", "description": "Valeurs des @Param de la vue (booléens, nombres, textes)." }
            } }
        }
    ])
}

/// `None` si l'outil n'existe pas ; sinon le résultat MCP (une erreur d'outil porte `isError`).
pub fn call(config: &Config, name: &str, args: &Value) -> Option<Value> {
    let outcome = match name {
        "list_components" => Ok(list_components(args)),
        "describe_component" => describe_component(args),
        "check_vk" => check_vk(args),
        "list_guidelines" => Ok(list_guidelines(args)),
        "get_guideline" => get_guideline(args),
        "list_tokens" => Ok(list_tokens(args)),
        "render_vk" => render_vk(args),
        "edit_vk" => edit_vk(config, args),
        "write_vk" => write_vk(config, args),
        "list_declarations" => list_declarations(args),
        "design_edit" => design_edit(config, args),
        "create_project_file" => create_project_file(config, args),
        "complete_vk" => complete_vk(args),
        "hover_vk" => hover_vk(args),
        "check_project" => check_project(args),
        "list_project_files" => list_project_files(args),
        _ => return None,
    };
    Some(match outcome {
        Ok(content) => json!({ "content": content, "isError": false }),
        Err(message) => json!({ "content": [text(&message)], "isError": true }),
    })
}

fn text(s: &str) -> Value {
    json!({ "type": "text", "text": s })
}

fn kind_name(k: ComponentKind) -> &'static str {
    match k {
        ComponentKind::View => "view",
        ComponentKind::Modifier => "modifier",
    }
}

fn component_json(c: &ComponentInfo) -> Value {
    json!({
        "name": c.name,
        "kind": kind_name(c.kind),
        "children": match c.children { ChildrenInfo::None => "none", ChildrenInfo::One => "one", ChildrenInfo::Many => "many" },
        "doc": c.doc,
        "params": c.params.iter().map(|p| {
            let mut v = json!({ "name": p.name, "type": p.ty, "required": p.required, "doc": p.doc });
            if !p.values.is_empty() { v["values"] = json!(p.values); }
            v
        }).collect::<Vec<_>>(),
    })
}

fn list_components(args: &Value) -> Vec<Value> {
    let kind = args.get("kind").and_then(Value::as_str);
    let query = args.get("query").and_then(Value::as_str).map(str::to_lowercase);
    let list: Vec<Value> = veka_tooling::components()
        .iter()
        .filter(|c| kind.is_none_or(|k| k == kind_name(c.kind)))
        .filter(|c| query.as_ref().is_none_or(|q| c.name.to_lowercase().contains(q)))
        .map(component_json)
        .collect();
    vec![text(&serde_json::to_string_pretty(&list).unwrap_or_default())]
}

fn describe_component(args: &Value) -> Result<Vec<Value>, String> {
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .ok_or("paramètre `name` manquant")?;
    match veka_tooling::component(name) {
        Some(c) => {
            let mut v = component_json(&c);
            v["guidelines"] = json!(
                guidelines::rules_about(&c.name)
                    .iter()
                    .map(rule_summary)
                    .collect::<Vec<_>>()
            );
            Ok(vec![text(&serde_json::to_string_pretty(&v).unwrap_or_default())])
        }
        None => Err(format!("composant inconnu : `{name}`")),
    }
}

/// Le texte, le dossier des imports et le chemin d'origine.
fn input(args: &Value) -> Result<(String, PathBuf), String> {
    if let Some(path) = args.get("path").and_then(Value::as_str) {
        let p = Path::new(path);
        let src = std::fs::read_to_string(p).map_err(|e| format!("{path} : {e}"))?;
        Ok((src, p.parent().map(Path::to_path_buf).unwrap_or_default()))
    } else if let Some(src) = args.get("source").and_then(Value::as_str) {
        let dir = args.get("base_dir").and_then(Value::as_str).unwrap_or("");
        Ok((src.to_string(), PathBuf::from(dir)))
    } else {
        Err("donne `path` ou `source`".into())
    }
}

/// Imports relative to `dir`, and `@author/name` from the add-ons of the project `dir` is in.
fn loader(dir: PathBuf) -> impl Fn(&str) -> Result<String, String> + 'static {
    let imports = match veka_project::Project::find_for(&dir) {
        Some(p) => p.loader(dir.clone()),
        None => veka_project::AddonLoader::plain(dir.clone()),
    };
    move |rel| {
        imports.load(rel).map_err(|e| {
            if rel.starts_with('@') {
                e
            } else {
                format!("{} : {e}", dir.join(rel).display())
            }
        })
    }
}

fn problems_json(problems: &[Problem]) -> Value {
    json!(
        problems
            .iter()
            .map(|p| json!({
                "severity": if p.severity == Severity::Error { "error" } else { "warning" },
                "line": p.line, "col": p.col, "message": p.message,
            }))
            .collect::<Vec<_>>()
    )
}

fn check_vk(args: &Value) -> Result<Vec<Value>, String> {
    let (src, dir) = input(args)?;
    let problems = veka_tooling::check(&src, loader(dir));
    let errors = problems.iter().filter(|p| p.severity == Severity::Error).count();
    let mut report = json!({ "ok": errors == 0, "errors": errors, "problems": problems_json(&problems) });
    if args.get("design").and_then(Value::as_bool).unwrap_or(true) {
        let allow = match args.get("path").and_then(Value::as_str) {
            Some(p) => veka_project::design::allowed(Path::new(p)).unwrap_or_default(),
            None => Vec::new(),
        };
        report["design"] = json!(
            guidelines::design_check(&src, &allow)
                .into_iter()
                .map(|f| {
                    let mut v = json!({ "rule": f.rule, "line": f.line, "col": f.col, "message": f.message });
                    if let Some(r) = f.replacement {
                        v["fix"] = json!(r);
                    }
                    v
                })
                .collect::<Vec<_>>()
        );
    }
    Ok(vec![text(
        &serde_json::to_string_pretty(&report).unwrap_or_default(),
    )])
}

fn render_vk(args: &Value) -> Result<Vec<Value>, String> {
    let (src, dir) = input(args)?;
    let mut options = RenderOptions::default();
    if let Some(w) = args.get("width").and_then(Value::as_u64) {
        options.width = w.min(u32::MAX as u64) as u32;
    }
    if let Some(h) = args.get("height").and_then(Value::as_u64) {
        options.height = h.min(u32::MAX as u64) as u32;
    }
    if let Some(s) = args.get("scale").and_then(Value::as_f64) {
        options.scale = s as f32;
    }
    options.dark = args.get("dark").and_then(Value::as_bool).unwrap_or(false);
    options.time = args.get("time").and_then(Value::as_f64).unwrap_or(0.0);
    if let Some(Value::Object(map)) = args.get("params") {
        for (k, v) in map {
            let value = match v {
                Value::Bool(b) => ParamValue::Bool(*b),
                Value::Number(n) => ParamValue::Number(n.as_f64().unwrap_or(0.0)),
                Value::String(s) => ParamValue::Text(s.clone()),
                _ => return Err(format!("param `{k}` : booléen, nombre ou texte attendu")),
            };
            options.params.push((k.clone(), value));
        }
    }
    let view = match args.get("view").and_then(Value::as_str) {
        Some(v) => v.to_string(),
        None => first_view(&src).ok_or("le fichier n'a aucune vue (`view Nom { … }`)")?,
    };
    let png = veka_tooling::render_png(&src, loader(dir), &view, &options)
        .map_err(|e: RenderError| e.to_string())?;
    Ok(vec![
        json!({ "type": "image", "data": base64::encode(&png), "mimeType": "image/png" }),
        text(&format!(
            "Vue `{view}`, {}×{} points, échelle {}, {}.",
            options.width,
            options.height,
            options.scale,
            if options.dark { "sombre" } else { "clair" }
        )),
    ])
}

/// La première vue déclarée du texte.
fn first_view(src: &str) -> Option<String> {
    let rest = src.split("view ").nth(1)?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

fn project_path(args: &Value) -> Result<&str, String> {
    args.get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "paramètre `path` manquant".to_string())
}

fn check_project(args: &Value) -> Result<Vec<Value>, String> {
    let report = veka_tooling::check_project(Path::new(project_path(args)?))?;
    let out = json!({
        "ok": report.errors() == 0,
        "errors": report.errors(),
        "name": report.name,
        "root": report.root.to_string_lossy(),
        "entry": report.entry,
        "sources": report.sources,
        "problems": report.problems.iter().map(|p| json!({
            "file": p.file,
            "severity": if p.severity == Severity::Error { "error" } else { "warning" },
            "line": p.line, "col": p.col, "message": p.message,
        })).collect::<Vec<_>>(),
    });
    Ok(vec![text(
        &serde_json::to_string_pretty(&out).unwrap_or_default(),
    )])
}

fn list_project_files(args: &Value) -> Result<Vec<Value>, String> {
    let files = veka_tooling::project_files(Path::new(project_path(args)?))?;
    Ok(vec![text(
        &serde_json::to_string_pretty(&files).unwrap_or_default(),
    )])
}

fn position(args: &Value) -> Result<(u32, u32), String> {
    let get = |k: &str| {
        args.get(k)
            .and_then(Value::as_u64)
            .filter(|n| *n >= 1)
            .map(|n| n.min(u64::from(u32::MAX)) as u32)
            .ok_or_else(|| format!("paramètre `{k}` manquant (entier à partir de 1)"))
    };
    Ok((get("line")?, get("col")?))
}

fn complete_vk(args: &Value) -> Result<Vec<Value>, String> {
    let (src, dir) = input(args)?;
    let (line, col) = position(args)?;
    let packages = veka_tooling::Packages::for_dir(&dir);
    let list = veka_tooling::complete_in(&src, line, col, loader(dir), &packages);
    let out = json!({
        "start_col": list.start_col,
        "items": list.items.iter().map(|i| json!({
            "label": i.label,
            "kind": format!("{:?}", i.kind),
            "insert": i.insert,
            "detail": i.detail,
            "doc": i.doc,
            "import": i.import,
        })).collect::<Vec<_>>(),
    });
    Ok(vec![text(
        &serde_json::to_string_pretty(&out).unwrap_or_default(),
    )])
}

fn hover_vk(args: &Value) -> Result<Vec<Value>, String> {
    let (src, dir) = input(args)?;
    let (line, col) = position(args)?;
    match veka_tooling::hover(&src, line, col, loader(dir)) {
        Some(h) => Ok(vec![text(&h.text)]),
        None => Ok(vec![text("rien à expliquer à cette position")]),
    }
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("paramètre `{key}` manquant"))
}

fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Le compte rendu d'une modification, et la capture demandée si elle a été écrite.
fn report(args: &Value, r: &veka_tooling::EditReport) -> Vec<Value> {
    let out = json!({
        "ok": r.written,
        "written": r.written,
        "path": r.path.to_string_lossy(),
        "replacements": r.replacements,
        "errors_before": r.errors_before,
        "errors_after": r.errors_after,
        "message": if r.written { "fichier écrit" } else { "rien n'a été écrit : le résultat aurait plus d'erreurs qu'avant (corrige-les, ou `allow_errors`)" },
        "problems": r.problems.iter().map(|p| json!({
            "severity": if p.severity == Severity::Error { "error" } else { "warning" },
            "line": p.line, "col": p.col, "message": p.message,
        })).collect::<Vec<_>>(),
    });
    let mut content = vec![text(&serde_json::to_string_pretty(&out).unwrap_or_default())];
    if r.written && flag(args, "preview") {
        let mut a = json!({ "path": r.path.to_string_lossy() });
        if let Some(v) = args.get("view") {
            a["view"] = v.clone();
        }
        // La capture est facultative : sans GPU, la modification reste valable.
        match render_vk(&a) {
            Ok(mut c) => content.append(&mut c),
            Err(e) => content.push(text(&format!("capture impossible : {e}"))),
        }
    }
    content
}

fn edit_vk(config: &Config, args: &Value) -> Result<Vec<Value>, String> {
    let r = veka_tooling::edit_file(
        &config.root,
        Path::new(str_arg(args, "path")?),
        str_arg(args, "old_text")?,
        str_arg(args, "new_text")?,
        flag(args, "replace_all"),
        flag(args, "allow_errors"),
    )?;
    Ok(report(args, &r))
}

fn write_vk(config: &Config, args: &Value) -> Result<Vec<Value>, String> {
    let r = veka_tooling::write_file(
        &config.root,
        Path::new(str_arg(args, "path")?),
        str_arg(args, "content")?,
        flag(args, "allow_errors"),
    )?;
    Ok(report(args, &r))
}

fn list_declarations(args: &Value) -> Result<Vec<Value>, String> {
    let (src, _) = input(args)?;
    let list: Vec<Value> = veka_lang::declarations(&src)
        .into_iter()
        .map(|d| {
            let mods: Vec<Value> = veka_lang::modifiers(&src, &d.id)
                .unwrap_or_default()
                .into_iter()
                .map(|m| json!({ "name": m.name, "arguments": m.arguments }))
                .collect();
            json!({ "name": d.name, "id": d.id, "line": d.line, "column": d.column, "modifiers": mods })
        })
        .collect();
    Ok(vec![text(
        &serde_json::to_string_pretty(&list).unwrap_or_default(),
    )])
}

fn design_edit(config: &Config, args: &Value) -> Result<Vec<Value>, String> {
    let edit = veka_tooling::DesignEdit::parse(str_arg(args, "operation")?, |k| match args.get(k)? {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        v => Some(v.to_string()),
    })?;
    let (r, id) = veka_tooling::design_edit_file(&config.root, Path::new(str_arg(args, "path")?), &edit)?;
    let mut content = report(args, &r);
    content.insert(1.min(content.len()), text(&format!("declaration: {id}")));
    Ok(content)
}

fn create_project_file(config: &Config, args: &Value) -> Result<Vec<Value>, String> {
    let r = veka_tooling::create_project_file(
        &config.root,
        Path::new(str_arg(args, "project")?),
        str_arg(args, "file")?,
        args.get("content").and_then(Value::as_str),
    )?;
    Ok(report(args, &r))
}

fn rule_summary(r: &Rule) -> Value {
    json!({ "id": r.id, "level": r.level.name(), "statement": r.statement, "page": r.page, "checked": r.checked })
}

fn list_guidelines(args: &Value) -> Vec<Value> {
    let query = args.get("query").and_then(Value::as_str).map(str::to_lowercase);
    let level = args.get("level").and_then(Value::as_str);
    let rules = guidelines::rules();
    let pages: Vec<Value> = guidelines::pages()
        .iter()
        .filter_map(|p| {
            let rules: Vec<Value> = rules
                .iter()
                .filter(|r| r.page == p.slug)
                .filter(|r| level.is_none_or(|l| l == r.level.name()))
                .filter(|r| {
                    query.as_ref().is_none_or(|q| {
                        r.statement.to_lowercase().contains(q) || r.id.to_lowercase().contains(q)
                    })
                })
                .map(rule_summary)
                .collect();
            let filtered = query.is_some() || level.is_some();
            (!filtered || !rules.is_empty())
                .then(|| json!({ "slug": p.slug, "title": p.title, "rules": rules }))
        })
        .collect();
    vec![text(&serde_json::to_string_pretty(&pages).unwrap_or_default())]
}

fn get_guideline(args: &Value) -> Result<Vec<Value>, String> {
    let topic = args
        .get("topic")
        .and_then(Value::as_str)
        .ok_or("missing `topic`")?
        .trim();
    if let Some(r) = guidelines::rule(topic) {
        return Ok(vec![text(&format!(
            "### {} ({}) {}\n\n{}\n\n(Page: {})",
            r.id,
            r.level.name(),
            r.statement,
            r.body,
            r.page
        ))]);
    }
    match guidelines::page(topic) {
        Some(p) => Ok(vec![text(p.markdown)]),
        None => Err(format!(
            "unknown topic `{topic}`: give a page ({}) or a rule id (`VG-BUTTON-03`)",
            guidelines::pages()
                .iter()
                .map(|p| p.slug)
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn list_tokens(args: &Value) -> Vec<Value> {
    let family = args.get("family").and_then(Value::as_str);
    let list: Vec<Value> = guidelines::tokens()
        .into_iter()
        .filter(|t| family.is_none_or(|f| f == t.family))
        .map(|t| {
            let mut v = json!({ "family": t.family, "name": t.name, "key": t.key });
            match t.value {
                TokenValue::Number(n) => v["value"] = json!(n),
                TokenValue::Color { light, dark } => {
                    v["light"] = json!(light);
                    v["dark"] = json!(dark);
                }
            }
            v
        })
        .collect();
    vec![text(&serde_json::to_string_pretty(&list).unwrap_or_default())]
}
