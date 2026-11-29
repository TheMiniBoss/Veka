//! Les réglages du lanceur `veka-run` (lus depuis la ligne de commande, testés sans fenêtre).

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

pub const USAGE: &str = "usage : veka-run fichier.vk [--view Nom] [--size 800x600] [--title \"Titre\"]";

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
