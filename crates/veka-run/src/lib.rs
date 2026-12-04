//! La commande `veka` (crate `veka-run`) : lue depuis la ligne de commande, testée sans fenêtre.
//!
//! ```text
//! veka app.vk [--view Nom] [--size 800x600] [--title "Titre"]   ouvre un .vk dans une fenêtre
//! veka run app.vk …                                              pareil
//! veka editor [MonApp.veka]                                      Veka Editor
//! veka mcp [--root DOSSIER]                                      le serveur MCP (entrée/sortie standard)
//! veka --version | help
//! ```

use std::path::PathBuf;

use veka::lang::ast::Item;

/// Ce que demande la ligne de commande.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub path: PathBuf,
    /// `--view Nom` ; sinon `App`, sinon la dernière vue du fichier.
    pub view: Option<String>,
    /// `--size 800x600`.
    pub size: (f32, f32),
    /// `--title "…"` ; sinon le nom de la vue.
    pub title: Option<String>,
}

pub const USAGE: &str = "usage : veka run fichier.vk [--view Nom] [--size 800x600] [--title \"Titre\"]";

/// L'aide de `veka`.
pub const HELP: &str = "veka : Veka en ligne de commande

  veka fichier.vk [options]     ouvre un .vk dans une fenêtre (comme `veka run`)
  veka run fichier.vk [options] options : --view Nom, --size 800x600, --title \"Titre\"
  veka editor [MonApp.veka]     ouvre Veka Editor (et le projet donné)
  veka mcp [--root DOSSIER]     serveur MCP pour Claude et les autres agents
  veka --version                version
  veka help                     cette aide";

/// Ce que demande `veka`.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Run(Options),
    Editor(Vec<PathBuf>),
    /// Les arguments après `mcp`, lus par `veka_mcp::parse_args`.
    Mcp(Vec<String>),
    Help,
    Version,
}

/// Lit la ligne de commande de `veka` (sans le nom du programme).
pub fn parse_command(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args: Vec<String> = args.into_iter().collect();
    if args.is_empty() {
        return Err(HELP.to_string());
    }
    let first = args.remove(0);
    match first.as_str() {
        "run" => parse_args(args).map(Command::Run),
        "editor" | "edit" => Ok(Command::Editor(
            args.into_iter()
                .filter(|a| !a.starts_with('-'))
                .map(PathBuf::from)
                .collect(),
        )),
        "mcp" => Ok(Command::Mcp(args)),
        "help" | "-h" | "--help" => Ok(Command::Help),
        "--version" | "-V" | "version" => Ok(Command::Version),
        // `veka app.vk …` : comme `veka run app.vk …`.
        _ if !first.starts_with('-')
            && (first.contains('.') || first.contains('/') || first.contains('\\')) =>
        {
            args.insert(0, first);
            parse_args(args).map(Command::Run)
        }
        _ => Err(format!("commande `{first}` inconnue\n\n{HELP}")),
    }
}

/// Lit les arguments (sans le nom du programme).
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut path = None;
    let mut view = None;
    let mut size = (800.0, 600.0);
    let mut title = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("`{name}` : une valeur attendue"));
        match a.as_str() {
            "--view" => view = Some(value("--view")?),
            "--title" => title = Some(value("--title")?),
            "--size" => {
                let v = value("--size")?;
                size = v
                    .split_once(['x', 'X', '×'])
                    .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
                    .filter(|&(w, h): &(f32, f32)| w > 0.0 && h > 0.0)
                    .ok_or_else(|| format!("`--size {v}` : une taille comme 800x600 attendue"))?;
            }
            "-h" | "--help" => return Err(USAGE.to_string()),
            s if s.starts_with("--") => return Err(format!("option `{s}` inconnue\n{USAGE}")),
            _ if path.is_some() => return Err(format!("un seul fichier à la fois\n{USAGE}")),
            _ => path = Some(PathBuf::from(a)),
        }
    }
    let path = path.ok_or_else(|| USAGE.to_string())?;
    Ok(Options {
        path,
        view,
        size,
        title,
    })
}

/// La vue à ouvrir : celle demandée, sinon `App`, sinon la dernière vue écrite dans le fichier.
pub fn main_view(source: &str, asked: Option<&str>) -> Option<String> {
    if let Some(v) = asked {
        return Some(v.to_string());
    }
    let (module, _) = veka::lang::parse(source);
    let views: Vec<&str> = module
        .items
        .iter()
        .filter_map(|i| match i {
            Item::View(v) => Some(v.name.as_str()),
            _ => None,
        })
        .collect();
    if views.contains(&"App") {
        return Some("App".to_string());
    }
    views.last().map(|v| v.to_string())
}
