use crate::{Problem, Severity, check_file};
use std::path::{Path, PathBuf};
use veka_project::Project;

/// A problem of a project, tied to a file (relative to the root of the project).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileProblem {
    pub file: String,
    /// Line and column (from 1) for an error in a `.vk`; 0 for a structure problem.
    pub line: u32,
    pub col: u32,
    pub severity: Severity,
    pub message: String,
}

/// The result of [`check_project`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectReport {
    pub name: String,
    pub root: PathBuf,
    pub entry: String,
    pub sources: Vec<String>,
    pub problems: Vec<FileProblem>,
}

impl ProjectReport {
    pub fn errors(&self) -> usize {
        self.problems
            .iter()
            .filter(|p| p.severity == Severity::Error)
            .count()
    }
}

fn from_vk(file: &str, p: Problem) -> FileProblem {
    FileProblem {
        file: file.to_string(),
        line: p.line,
        col: p.col,
        severity: p.severity,
        message: p.message,
    }
}

/// Checks a `.veka` project: manifest, structure (files named, `Sources/`), then each `.vk` of `Sources/`
/// (syntax, components, imports) and that the view announced in the manifest exists. `path`: the `.veka`
/// file, the folder of the project or the package. Error if the project does not open.
pub fn check_project(path: &Path) -> Result<ProjectReport, String> {
    let project = Project::open(path).map_err(|e| e.to_string())?;
    let mut problems: Vec<FileProblem> = project
        .check_structure()
        .into_iter()
        .map(|p| FileProblem {
            file: p.file,
            line: 0,
            col: 0,
            severity: Severity::Error,
            message: p.message,
        })
        .collect();
    let sources = project.sources();
    for file in &sources {
        match check_file(&project.resolve(file)) {
            Ok(list) => problems.extend(list.into_iter().map(|p| from_vk(file, p))),
            Err(e) => problems.push(FileProblem {
                file: file.clone(),
                line: 0,
                col: 0,
                severity: Severity::Error,
                message: e,
            }),
        }
    }
    // The view of the manifest must exist in the entry file (or its imports).
    let entry = project.resolve(&project.manifest.entree);
    if let Ok(src) = std::fs::read_to_string(&entry) {
        let dir = entry.parent().map(Path::to_path_buf).unwrap_or_default();
        let imports = project.loader(dir);
        let addon_errors = imports.resolved().err().unwrap_or_default().to_vec();
        let plugin_errors = project.resolve_plugins().err().unwrap_or_default();
        {
            let errors = addon_errors.into_iter().chain(plugin_errors).collect::<Vec<_>>();
            problems.extend(errors.iter().map(|e| FileProblem {
                file: project.manifest_path().to_string_lossy().into_owned(),
                line: 0,
                col: 0,
                severity: Severity::Error,
                message: e.clone(),
            }));
        }
        let program = veka_lang::Program::with_loader(&src, veka_charts::schema::schema(), move |rel| {
            imports.load(rel)
        });
        if !program.view_names().contains(&project.manifest.vue) {
            problems.push(FileProblem {
                file: project.manifest.entree.clone(),
                line: 0,
                col: 0,
                severity: Severity::Error,
                message: format!(
                    "the view \"{}\" of the manifest does not exist (views: {})",
                    project.manifest.vue,
                    program.view_names().join(", ")
                ),
            });
        }
    }
    Ok(ProjectReport {
        name: project.manifest.nom.clone(),
        root: project.root().to_path_buf(),
        entry: project.manifest.entree.clone(),
        sources,
        problems,
    })
}

/// All the files of a project (`Sources/` and `Ressources/`), sorted, relative to the root, with `/`.
pub fn project_files(path: &Path) -> Result<Vec<String>, String> {
    let project = Project::open(path).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for dir in ["Sources", "Ressources"] {
        walk(&project.root().join(dir), project.root(), &mut out);
    }
    out.sort();
    Ok(out)
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            walk(&p, root, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}
