//! The wiki of a project: the Markdown files of its `Wiki` folder, so that it goes with the project (and its
//! version control).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The folder of the wiki, at the root of the project.
pub const WIKI_DIR: &str = "Wiki";

/// A page of a project's wiki.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WikiPage {
    /// `wiki/<file name without .md>`.
    pub id: String,
    /// Its first `#` heading, or the file name.
    pub title: String,
    pub markdown: String,
    pub path: PathBuf,
}

/// The pages of the wiki of the project at `root`: `Home` first, then by title. None without a `Wiki`
/// folder; a file that isn't text is left out.
pub fn wiki_pages(root: &Path) -> Vec<WikiPage> {
    let Ok(entries) = fs::read_dir(root.join(WIKI_DIR)) else {
        return Vec::new();
    };
    let mut pages: Vec<WikiPage> = entries.filter_map(|e| read(e.ok()?.path())).collect();
    pages.sort_by_cached_key(|p| (p.id != "wiki/Home", p.title.to_lowercase(), p.id.clone()));
    pages
}

fn read(path: PathBuf) -> Option<WikiPage> {
    if !is_wiki_file(&path) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?.to_string();
    let markdown = fs::read_to_string(&path).ok()?;
    let title = markdown
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(&stem)
        .to_string();
    Some(WikiPage {
        id: format!("wiki/{stem}"),
        title,
        markdown,
        path,
    })
}

/// `…/Wiki/<name>.md`: the only files the wiki writes or deletes.
fn is_wiki_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "md")
        && path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|d| d == WIKI_DIR)
}

/// The file name of a page titled `title`: its words joined by `-`, without what a file name or a link
/// can't hold.
fn file_stem(title: &str) -> Result<String, String> {
    let words: String = title
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !"/\\:*?\"<>|#%()[]".contains(*c))
        .collect();
    let stem = words.split_whitespace().collect::<Vec<_>>().join("-");
    let stem = stem.trim_matches(['.', '-']);
    if stem.is_empty() {
        return Err("Type a name for the page.".into());
    }
    // Names that Windows keeps for its devices.
    let upper = stem.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let device = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.ends_with(|c: char| c.is_ascii_digit()));
    Ok(if device {
        format!("Page-{stem}")
    } else {
        stem.to_string()
    })
}

/// Creates the page titled `title` in the wiki of the project at `root`. Never writes over a page.
pub fn new_wiki_page(root: &Path, title: &str) -> Result<WikiPage, String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let stem = file_stem(&title)?;
    let dir = root.join(WIKI_DIR);
    let failed = |e: std::io::Error| format!("Couldn't create the page: {e}");
    fs::create_dir_all(&dir).map_err(failed)?;
    let path = dir.join(format!("{stem}.md"));
    let markdown = format!("# {title}\n\n");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "A page with this name already exists.".into(),
            _ => failed(e),
        })?;
    file.write_all(markdown.as_bytes()).map_err(failed)?;
    Ok(WikiPage {
        id: format!("wiki/{stem}"),
        title,
        markdown,
        path,
    })
}

/// Writes the text of an existing page. A page deleted meanwhile is not made again.
pub fn save_wiki_page(path: &Path, markdown: &str) -> Result<(), String> {
    if !is_wiki_file(path) || !path.is_file() {
        return Err("This page is no longer in the wiki.".into());
    }
    fs::write(path, markdown).map_err(|e| format!("Couldn't save the page: {e}"))
}

/// Deletes the file of a page.
pub fn delete_wiki_page(path: &Path) -> Result<(), String> {
    if !is_wiki_file(path) {
        return Err("This page is no longer in the wiki.".into());
    }
    fs::remove_file(path).map_err(|e| format!("Couldn't delete the page: {e}"))
}
