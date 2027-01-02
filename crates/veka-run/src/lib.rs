//! The `veka` command (crate `veka-run`): read from the command line, tested without a window.
//!
//! ```text
//! veka app.vk [--view Name] [--size 800x600] [--title "Title"]  opens a .vk in a window
//! veka run app.vk …                                              the same
//! veka editor [MyApp.veka]                                       Veka Editor
//! veka mcp [--root FOLDER]                                       the MCP server (standard input/output)
//! veka --version | help
//! ```

use std::path::PathBuf;

use veka::lang::ast::Item;

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub path: PathBuf,
    /// `--view Name`; otherwise `App`, otherwise the last view of the file.
    pub view: Option<String>,
    /// `--size 800x600`.
    pub size: (f32, f32),
    /// `--title "…"`; otherwise the name of the view.
    pub title: Option<String>,
}

pub const USAGE: &str = "usage: veka run file.vk [--view Name] [--size 800x600] [--title \"Title\"]";

/// The help of `veka`.
pub const HELP: &str = "veka: Veka on the command line

  veka file.vk [options]        opens a .vk in a window (as `veka run`)
  veka run file.vk [options]    options: --view Name, --size 800x600, --title \"Title\"
  veka editor [MyApp.veka]      opens Veka Editor (and the given project)
  veka mcp [--root FOLDER]      the MCP server, for Claude and other agents
  veka check [path] [--design] [--deny-design]   check a .vk file or project (default .)
  veka guide [folder]           write or update AGENTS.md, so that an AI builds a modern app (default .)
  veka strings [path] [--languages fr,de] [--import F.xcstrings] [--export F.xcstrings]
                                fill the project's .vktrad with the texts of its code
  veka --version                version
  veka help                     this help";

/// What `veka` was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Run(Options),
    Check {
        path: PathBuf,
        design: bool,
        deny: bool,
    },
    Editor(Vec<PathBuf>),
    /// `veka guide [folder]`.
    Guide(PathBuf),
    Strings(StringsOptions),
    /// The arguments after `mcp`, read by `veka_mcp::parse_args`.
    Mcp(Vec<String>),
    Help,
    Version,
}

/// What `veka strings` is asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StringsOptions {
    pub path: PathBuf,
    pub languages: Vec<String>,
    pub import: Option<PathBuf>,
    pub export: Option<PathBuf>,
}

/// Reads the command line of `veka` (without the name of the program).
pub fn parse_command(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args: Vec<String> = args.into_iter().collect();
    if args.is_empty() {
        return Err(HELP.to_string());
    }
    let first = args.remove(0);
    match first.as_str() {
        "check" => {
            let mut path = None;
            let mut design = false;
            let mut deny = false;
            for arg in args {
                match arg.as_str() {
                    "--design" => design = true,
                    "--deny-design" => deny = true,
                    "-h" | "--help" => return Ok(Command::Help),
                    _ if arg.starts_with('-') || path.is_some() => {
                        return Err(format!(
                            "Unexpected argument {arg}. Usage: veka check [path] [--design] [--deny-design]"
                        ));
                    }
                    _ => path = Some(PathBuf::from(arg)),
                }
            }
            Ok(Command::Check {
                path: path.unwrap_or_else(|| PathBuf::from(".")),
                design: design || deny,
                deny,
            })
        }
        "run" => parse_args(args).map(Command::Run),
        "guide" => match args.as_slice() {
            [] => Ok(Command::Guide(PathBuf::from("."))),
            [a] if a == "-h" || a == "--help" => Ok(Command::Help),
            [folder] if !folder.starts_with('-') => Ok(Command::Guide(PathBuf::from(folder))),
            _ => Err("Usage: veka guide [folder]".into()),
        },
        "strings" => {
            let usage = "Usage: veka strings [path] [--languages fr,de] [--import F.xcstrings] [--export F.xcstrings]";
            let mut o = StringsOptions::default();
            let mut path = None;
            let mut it = args.into_iter();
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--languages" | "--import" | "--export" => {
                        let v = it.next().ok_or_else(|| format!("{arg} needs a value. {usage}"))?;
                        match arg.as_str() {
                            "--languages" => {
                                o.languages = v.split(',').map(|l| l.trim().to_owned()).collect()
                            }
                            "--import" => o.import = Some(PathBuf::from(v)),
                            _ => o.export = Some(PathBuf::from(v)),
                        }
                    }
                    "-h" | "--help" => return Ok(Command::Help),
                    _ if arg.starts_with('-') || path.is_some() => {
                        return Err(format!("Unexpected argument {arg}. {usage}"));
                    }
                    _ => path = Some(PathBuf::from(arg)),
                }
            }
            o.path = path.unwrap_or_else(|| PathBuf::from("."));
            Ok(Command::Strings(o))
        }
        "editor" | "edit" => Ok(Command::Editor(
            args.into_iter()
                .filter(|a| !a.starts_with('-'))
                .map(PathBuf::from)
                .collect(),
        )),
        "mcp" => Ok(Command::Mcp(args)),
        "help" | "-h" | "--help" => Ok(Command::Help),
        "--version" | "-V" | "version" => Ok(Command::Version),
        // `veka app.vk …`: as `veka run app.vk …`.
        _ if !first.starts_with('-')
            && (first.contains('.') || first.contains('/') || first.contains('\\')) =>
        {
            args.insert(0, first);
            parse_args(args).map(Command::Run)
        }
        _ => Err(format!("unknown command `{first}`\n\n{HELP}")),
    }
}

/// Reads the arguments (without the name of the program).
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut path = None;
    let mut view = None;
    let mut size = (800.0, 600.0);
    let mut title = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("`{name}`: a value is expected"));
        match a.as_str() {
            "--view" => view = Some(value("--view")?),
            "--title" => title = Some(value("--title")?),
            "--size" => {
                let v = value("--size")?;
                size = v
                    .split_once(['x', 'X', '×'])
                    .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
                    .filter(|&(w, h): &(f32, f32)| w > 0.0 && h > 0.0)
                    .ok_or_else(|| format!("`--size {v}`: a size like 800x600 is expected"))?;
            }
            "-h" | "--help" => return Err(USAGE.to_string()),
            s if s.starts_with("--") => return Err(format!("unknown option `{s}`\n{USAGE}")),
            _ if path.is_some() => return Err(format!("only one file at a time\n{USAGE}")),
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

/// The view to open: the one asked for, otherwise `App`, otherwise the last view written in the file. A
/// document app (`documentGroup`) without an `App` view only opens its documents.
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
    if module
        .items
        .iter()
        .any(|i| matches!(i, Item::Window(w) if w.document))
    {
        // No view of that name: the app opens no window beside its documents'.
        return Some("App".to_string());
    }
    views.last().map(|v| v.to_string())
}

fn report(
    path: &std::path::Path,
    line: u32,
    col: u32,
    severity: veka_tooling::Severity,
    message: &str,
) -> bool {
    let error = severity == veka_tooling::Severity::Error;
    let level = if error { "error" } else { "warning" };
    eprintln!("{}:{line}:{col}: {level}: {message}", path.display());
    error
}

/// `veka guide`: the guide of coding assistants, in the `AGENTS.md` of a Veka project or of a Rust app.
pub fn guide(folder: &std::path::Path) -> Result<String, String> {
    use veka_project::agents::{AppLanguage, write_guide};
    let (root, language) = if let Ok(p) = veka_project::Project::open(folder) {
        (p.root().to_path_buf(), AppLanguage::Vk)
    } else if folder.join("Cargo.toml").is_file() {
        (folder.to_path_buf(), AppLanguage::Rust)
    } else {
        return Err(format!(
            "{}: there is no Veka project and no Cargo.toml here",
            folder.display()
        ));
    };
    write_guide(&root, language).map_err(|e| format!("{}: {e}", root.display()))?;
    Ok(format!("The guide is in {}", root.join("AGENTS.md").display()))
}

/// Check syntax, imports and types before running optional file-local design rules.
/// `veka strings`: the catalog of the project at `o.path` (its first `.vktrad` in `Ressources/`, or
/// `Ressources/Localizable.vktrad`; `Localizable.vktrad` in a folder that is not a project) gets the texts
/// of its code, then the import and the export asked. Returns what to print.
pub fn strings(o: &StringsOptions) -> Result<String, String> {
    use veka_tooling::strings as s;
    let absolute = std::path::absolute(&o.path).map_err(|e| e.to_string())?;
    let (root, catalog) = match veka_project::Project::find_for(&absolute) {
        Some(p) => {
            let catalog = p
                .string_catalogs()
                .into_iter()
                .find(|c| c.extension().is_some_and(|e| e == "vktrad"))
                .unwrap_or_else(|| {
                    p.root()
                        .join(veka_project::RESOURCES_DIR)
                        .join("Localizable.vktrad")
                });
            (p.root().to_path_buf(), catalog)
        }
        None => (absolute.clone(), absolute.join("Localizable.vktrad")),
    };
    let mut out = Vec::new();
    if let Some(from) = &o.import {
        let n = s::import_catalog(&catalog, from)?;
        out.push(format!("✓ {n} translations imported from {}", from.display()));
    }
    let keys = s::extract(&root);
    let r = s::update_catalog(&catalog, &keys, &o.languages)?;
    out.push(format!(
        "✓ {}: {} texts, {} new, {} no longer in the code",
        r.catalog.display(),
        r.found,
        r.added,
        r.stale
    ));
    if let Some(to) = &o.export {
        s::export_catalog(&catalog, to)?;
        out.push(format!("✓ exported to {}", to.display()));
    }
    Ok(out.join("\n"))
}

pub fn check(path: &std::path::Path, design: bool, deny: bool) -> Result<bool, String> {
    // Project discovery uses the folder name to locate its .veka manifest.
    let absolute = std::path::absolute(path).map_err(|e| e.to_string())?;
    let path = absolute.as_path();
    let mut failed = false;
    let mut files = vec![];
    if path.extension().is_some_and(|ext| ext == "vk") && !path.is_dir() {
        for p in veka_tooling::check_file(path)? {
            failed |= report(path, p.line, p.col, p.severity, &p.message);
        }
        files.push(path.to_owned());
    } else {
        let project = veka_tooling::check_project(path)?;
        for p in project.problems {
            failed |= report(&project.root.join(p.file), p.line, p.col, p.severity, &p.message);
        }
        files.extend(project.sources.iter().map(|f| project.root.join(f)));
    }
    if design {
        let allow = veka_project::design::allowed(path)?;
        for file in files {
            let src = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            for finding in veka::lang::design::check(&src, &allow) {
                let d = finding.diagnostic;
                report(
                    &file,
                    d.span.line,
                    d.span.col,
                    veka_tooling::Severity::Warning,
                    &d.message,
                );
                failed |= deny;
            }
        }
    }
    Ok(!failed)
}
