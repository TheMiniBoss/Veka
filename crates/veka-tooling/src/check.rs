use std::path::Path;
use veka_lang::Program;

/// Severity of a problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A problem at a position of the file (line and column from 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub severity: Severity,
    pub line: u32,
    pub col: u32,
    pub message: String,
}

fn convert(d: veka_lang::Diagnostic) -> Problem {
    Problem {
        severity: if d.is_error() {
            Severity::Error
        } else {
            Severity::Warning
        },
        line: d.span.line,
        col: d.span.col,
        message: d.message,
    }
}

/// Checks a `.vk` text: syntax, unknown components and parameters, import errors. `loader` reads the `import
/// "…"`s (path → text); the core reads no file itself. Empty list = correct file.
pub fn check(source: &str, loader: impl Fn(&str) -> Result<String, String> + 'static) -> Vec<Problem> {
    Program::with_loader(source, veka_charts::schema::schema(), loader)
        .errors()
        .into_iter()
        .map(convert)
        .collect()
}

/// Checks a `.vk` file; its imports are read from the folder of the file.
pub fn check_file(path: &Path) -> Result<Vec<Problem>, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    // `import "@author/name"`: the add-ons of the file's project.
    let imports = veka_project::loader_for_file(path);
    // `prefix.name(…)`: the functions of the plugins the project activates (read from their manifests,
    // without loading them).
    if let Some(project) = veka_project::Project::find_for(&dir) {
        for (prefix, views) in project.plugin_views() {
            veka_lang::add_plugin_views(&prefix, &views);
        }
    }
    Ok(check(&source, move |rel| {
        imports.load(rel).map_err(|e| {
            if rel.starts_with('@') {
                e
            } else {
                format!("{}: {e}", dir.join(rel).display())
            }
        })
    }))
}
