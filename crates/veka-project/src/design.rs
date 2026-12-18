//! Project-level exceptions shared by the editor and CLI.
use std::path::Path;

pub fn allowed(file: &Path) -> Result<Vec<String>, String> {
    let path = if file.is_absolute() {
        file.to_owned()
    } else {
        std::env::current_dir().map_err(|e| e.to_string())?.join(file)
    };
    let dir = if path.is_dir() {
        path.as_path()
    } else {
        path.parent().unwrap_or(&path)
    };
    let project = crate::Project::find_for(dir);
    let root = project.as_ref().map_or(dir, |p| p.root());
    let file = root.join("veka.toml");
    let source = match std::fs::read_to_string(&file) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    parse(&source).map_err(|e| format!("{}: {e}", file.display()))
}

fn parse(source: &str) -> Result<Vec<String>, String> {
    let table = source.parse::<toml::Table>().map_err(|e| e.to_string())?;
    let Some(design) = table.get("design") else {
        return Ok(vec![]);
    };
    let design = design.as_table().ok_or("Expected a [design] table")?;
    let Some(ids) = design.get("allow") else {
        return Ok(vec![]);
    };
    let invalid = "design.allow must be an array of VG rule identifiers";
    ids.as_array()
        .ok_or(invalid)?
        .iter()
        .map(|id| {
            id.as_str()
                .filter(|s| s.starts_with("VG-"))
                .map(str::to_owned)
                .ok_or_else(|| invalid.into())
        })
        .collect()
}
