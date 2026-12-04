//! Modifier des fichiers `.vk` en sécurité : confinés à un dossier racine, vérifiés après chaque
//! changement, annulés s'ils empirent le fichier.

use crate::{FileProblem, Severity, check};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Le résultat d'une modification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditReport {
    /// Le fichier, tel qu'il est sur le disque.
    pub path: PathBuf,
    /// `false` : rien n'a été écrit (le fichier aurait eu plus d'erreurs et `allow_errors` est faux).
    pub written: bool,
    /// Nombre de remplacements faits (`edit_file`), 0 sinon.
    pub replacements: usize,
    pub errors_before: usize,
    pub errors_after: usize,
    /// Les problèmes du fichier tel qu'il serait (ou tel qu'il est) après la modification.
    pub problems: Vec<FileProblem>,
}

/// Confine un chemin à `root` : `.vk` ou `.veka` seulement, pas de `..`, pas d'échappement par lien.
/// Le fichier peut ne pas exister encore (son dossier doit exister).
pub fn confine(root: &Path, path: &Path) -> Result<PathBuf, String> {
    if path.components().any(|c| c == Component::ParentDir) {
        return Err(format!("{} : `..` n'est pas permis", path.display()));
    }
    let ext_ok = path.extension().is_some_and(|e| e == "vk" || e == "veka");
    if !ext_ok {
        return Err(format!(
            "{} : seuls les fichiers .vk et .veka peuvent être modifiés",
            path.display()
        ));
    }
    let root = root
        .canonicalize()
        .map_err(|e| format!("dossier racine {} : {e}", root.display()))?;
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let resolved = match full.canonicalize() {
        Ok(p) => p,
        Err(_) => {
            let parent = full.parent().ok_or("chemin sans dossier")?;
            let name = full.file_name().ok_or("chemin sans nom de fichier")?;
            parent
                .canonicalize()
                .map_err(|e| format!("dossier {} : {e}", parent.display()))?
                .join(name)
        }
    };
    if !resolved.starts_with(&root) {
        return Err(format!(
            "{} est en dehors du dossier autorisé ({})",
            path.display(),
            root.display()
        ));
    }
    Ok(resolved)
}

fn problems_of(path: &Path, content: &str) -> Vec<FileProblem> {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    check(content, move |rel| {
        let p = dir.join(rel);
        fs::read_to_string(&p).map_err(|e| format!("{} : {e}", p.display()))
    })
    .into_iter()
    .map(|p| FileProblem {
        file: name.clone(),
        line: p.line,
        col: p.col,
        severity: p.severity,
        message: p.message,
    })
    .collect()
}

fn count_errors(p: &[FileProblem]) -> usize {
    p.iter().filter(|p| p.severity == Severity::Error).count()
}

/// Écrit sans jamais laisser un fichier à moitié écrit.
fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension("vk.tmp");
    fs::write(&tmp, content).map_err(|e| format!("{} : {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{} : {e}", path.display())
    })
}

fn finish(
    path: PathBuf,
    before: &[FileProblem],
    content: &str,
    replacements: usize,
    allow_errors: bool,
) -> Result<EditReport, String> {
    let after = problems_of(&path, content);
    let (errors_before, errors_after) = (count_errors(before), count_errors(&after));
    let written = allow_errors || errors_after <= errors_before;
    if written {
        write_atomic(&path, content)?;
    }
    Ok(EditReport {
        path,
        written,
        replacements,
        errors_before,
        errors_after,
        problems: after,
    })
}

/// Remplace `old` par `new` dans un fichier existant. Erreur si `old` est absent, ou présent plusieurs
/// fois sans `replace_all`. Le résultat est vérifié : s'il a plus d'erreurs qu'avant, rien n'est écrit
/// (sauf `allow_errors`).
pub fn edit_file(
    root: &Path,
    path: &Path,
    old: &str,
    new: &str,
    replace_all: bool,
    allow_errors: bool,
) -> Result<EditReport, String> {
    let path = confine(root, path)?;
    let content = fs::read_to_string(&path).map_err(|e| format!("{} : {e}", path.display()))?;
    if old.is_empty() {
        return Err("`old_text` est vide".into());
    }
    let n = content.matches(old).count();
    if n == 0 {
        return Err("`old_text` est introuvable dans le fichier".into());
    }
    if n > 1 && !replace_all {
        return Err(format!(
            "`old_text` apparaît {n} fois : ajoute du contexte pour l'identifier, ou `replace_all`"
        ));
    }
    let updated = content.replace(old, new);
    let before = problems_of(&path, &content);
    finish(path, &before, &updated, n, allow_errors)
}

/// Crée un fichier, ou remplace son contenu entier. Un nouveau fichier doit être sans erreur (sauf
/// `allow_errors`) ; un fichier existant ne doit pas avoir plus d'erreurs qu'avant.
pub fn write_file(root: &Path, path: &Path, content: &str, allow_errors: bool) -> Result<EditReport, String> {
    let path = confine(root, path)?;
    let before = match fs::read_to_string(&path) {
        Ok(old) => problems_of(&path, &old),
        Err(_) => Vec::new(),
    };
    finish(path, &before, content, 0, allow_errors)
}

/// Crée `Sources/…` d'un projet `.veka` avec une vue de départ (ou `content`). Refuse un fichier qui
/// existe déjà. `file` est relatif au dossier `Sources/` du projet.
pub fn create_project_file(
    root: &Path,
    project: &Path,
    file: &str,
    content: Option<&str>,
) -> Result<EditReport, String> {
    let project_root = {
        let p = confine_dir(root, project)?;
        veka_project::Project::open(&p)
            .map_err(|e| e.to_string())?
            .root()
            .to_path_buf()
    };
    let rel = Path::new(file);
    if rel.is_absolute() || rel.components().any(|c| c == Component::ParentDir) {
        return Err("le chemin du fichier doit être relatif à Sources/ et sans `..`".into());
    }
    if rel.extension().is_none_or(|e| e != "vk") {
        return Err("le fichier doit se terminer par .vk".into());
    }
    let target = project_root.join("Sources").join(rel);
    if target.exists() {
        return Err(format!("{} existe déjà", target.display()));
    }
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    }
    let stem = rel
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let view: String = stem
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    let view = if view.is_empty() || view.starts_with(|c: char| c.is_ascii_digit()) {
        "Nouvelle".to_string()
    } else {
        view
    };
    let default = format!("view {view} {{\n    Text(\"{view}\")\n}}\n");
    write_file(root, &target, content.unwrap_or(&default), false)
}

/// Comme [`confine`], pour un dossier ou un projet (pas de restriction d'extension).
fn confine_dir(root: &Path, path: &Path) -> Result<PathBuf, String> {
    if path.components().any(|c| c == Component::ParentDir) {
        return Err(format!("{} : `..` n'est pas permis", path.display()));
    }
    let root = root
        .canonicalize()
        .map_err(|e| format!("dossier racine {} : {e}", root.display()))?;
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let resolved = full
        .canonicalize()
        .map_err(|e| format!("{} : {e}", full.display()))?;
    if !resolved.starts_with(&root) {
        return Err(format!(
            "{} est en dehors du dossier autorisé ({})",
            path.display(),
            root.display()
        ));
    }
    Ok(resolved)
}
