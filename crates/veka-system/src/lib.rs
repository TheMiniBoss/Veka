//! Les fonctions système d'un `.vk` : lire, écrire, lister, créer, renommer, supprimer.
//!
//! ```text
//! let texte = readFile("notes.txt")
//! writeFile("copie.txt", texte)
//! ForEach(listDir("Sources")) { f in Text(f.name) }   // f.name, f.path, f.isDir
//! ```
//!
//! Un `.vk` natif a les droits de l'app, comme n'importe quel programme. Les chemins s'écrivent avec `/`
//! (les `\` de Windows sont acceptés).
//!
//! Les dialogues viennent de l'hôte ([`Dialogs`]) ; ils rendent le chemin choisi, ou `""` si l'on annule :
//!
//! ```text
//! let fichier = openFileDialog(["vk", "veka"])
//! let cible = saveFileDialog("Sans titre.vk", ["vk"])
//! let dossier = chooseFolderDialog("Où créer le projet ?")   // un titre facultatif, pour les trois
//! ```
//!
//! Les fichiers que le système a demandé à l'app d'ouvrir (double-clic sur un `.veka`), du plus ancien au
//! plus récent ; la liste grandit si macOS en envoie d'autres pendant que l'app tourne :
//!
//! ```text
//! let fichiers = launchFiles()   // ["C:/Projets/MonApp/MonApp.veka"]
//! ```

use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use veka_lang::{System, Val};

/// Les dialogues du système (code par plateforme, fourni par l'app). `None` : annulé.
pub trait Dialogs {
    /// `title` : la question posée en haut du dialogue (vide : celle du système).
    fn open_file(&self, extensions: &[String], title: &str) -> Option<String>;
    fn save_file(&self, default_name: &str, extensions: &[String], title: &str) -> Option<String>;
    fn choose_folder(&self, title: &str) -> Option<String>;
}

/// Les fichiers du disque (et les dialogues, si l'hôte les donne), pour
/// [`Program::set_system`](veka_lang::Program::set_system).
#[derive(Clone, Default)]
pub struct FsSystem {
    dialogs: Option<Rc<dyn Dialogs>>,
    launch_files: LaunchFiles,
}

/// La liste partagée des fichiers à ouvrir (`launchFiles()`), remplie par l'hôte.
pub type LaunchFiles = Rc<std::cell::RefCell<Vec<String>>>;

impl std::fmt::Debug for FsSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FsSystem")
            .field("dialogs", &self.dialogs.is_some())
            .finish()
    }
}

impl FsSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_dialogs(dialogs: Rc<dyn Dialogs>) -> Self {
        Self {
            dialogs: Some(dialogs),
            ..Self::default()
        }
    }

    /// Les fichiers rendus par `launchFiles()` : l'hôte garde la liste et peut la compléter.
    pub fn with_launch_files(mut self, files: LaunchFiles) -> Self {
        self.launch_files = files;
        self
    }
}

/// `openProject(chemin)` et `createProject(dossierParent, nom)` : un projet `.veka` décrit en enregistrement.
///
/// ```text
/// { name, root, manifest, entry, startView, sources: ["Sources/App.vk", …], problems: ["…"] }
/// ```
/// `entry` and `sources` are full paths; `problems` lists the referenced files that are missing.
fn project_fn(name: &str, args: &[Val]) -> Option<Result<Val, String>> {
    use veka_project::{Layout, Project};
    let p = |i| path(name, args, i);
    let r = match name {
        // Its custom symbols too: the editor previews them.
        "openProject" => p(0).and_then(|p| {
            let project = Project::open(&p).map_err(|e| e.to_string())?;
            let _ = project.load_symbols();
            Ok(project)
        }),
        "createProject" => p(0).and_then(|dir| match args.get(1) {
            Some(Val::Str(nom)) => Project::create(&dir, nom, Layout::native()).map_err(|e| e.to_string()),
            _ => Err("`createProject(dossier, nom)` : un nom (texte) attendu en argument 2".into()),
        }),
        _ => return None,
    };
    Some(r.map(|project| {
        let slash = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
        let root = slash(project.root());
        let full = |rel: &str| format!("{root}/{rel}");
        let m = &project.manifest;
        Val::record([
            ("name", Val::from(m.nom.as_str())),
            ("root", Val::from(root.as_str())),
            ("manifest", Val::from(slash(project.manifest_path()).as_str())),
            ("entry", Val::from(full(&m.entree).as_str())),
            ("startView", Val::from(m.vue.as_str())),
            (
                "sources",
                Val::from(
                    project
                        .sources()
                        .iter()
                        .map(|s| Val::from(full(s).as_str()))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "problems",
                Val::from(
                    project
                        .check_structure()
                        .into_iter()
                        .map(|p| Val::from(p.message.as_str()))
                        .collect::<Vec<_>>(),
                ),
            ),
        ])
    }))
}

/// `fileTree(dossier)` : le contenu du dossier en arbre, pour `OutlineGroup(arbre, children: .children)`.
/// Chaque nœud : `{ id, name, path, isDir, children }` (`id` = `path` ; dossiers d'abord ; fichiers cachés
/// omis).
fn tree(dir: &std::path::Path) -> Result<Vec<Val>, String> {
    let mut entries: Vec<(bool, String, PathBuf)> = fs::read_dir(dir)
        .map_err(|e| io(dir, e))?
        .filter_map(Result::ok)
        .map(|e| {
            (
                e.path().is_dir(),
                e.file_name().to_string_lossy().into_owned(),
                e.path(),
            )
        })
        .filter(|(_, n, _)| !n.starts_with('.'))
        .collect();
    entries.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    entries
        .into_iter()
        .map(|(is_dir, n, p)| {
            let full = p.to_string_lossy().replace('\\', "/");
            let children = if is_dir { tree(&p)? } else { Vec::new() };
            Ok(Val::record([
                ("id", Val::from(full.as_str())),
                ("name", Val::from(n.as_str())),
                ("path", Val::from(full.as_str())),
                ("isDir", Val::Bool(is_dir)),
                ("children", Val::from(children)),
            ]))
        })
        .collect()
}

/// `["vk", "veka"]` ou rien.
fn extensions(name: &str, v: Option<&Val>) -> Result<Vec<String>, String> {
    match v {
        None => Ok(Vec::new()),
        Some(v) => v
            .items()
            .ok_or_else(|| format!("`{name}` : les extensions sont un tableau de textes, comme [\"vk\"]"))?
            .into_iter()
            .map(|e| match e {
                Val::Str(s) => Ok(s.to_string()),
                e => Err(format!(
                    "`{name}` : extension texte attendue, trouvé {}",
                    e.type_name()
                )),
            })
            .collect(),
    }
}

fn path(name: &str, args: &[Val], i: usize) -> Result<PathBuf, String> {
    match args.get(i) {
        Some(Val::Str(s)) => Ok(PathBuf::from(s.to_string())),
        Some(v) => Err(format!(
            "un chemin (texte) attendu en argument {}, trouvé {}",
            i + 1,
            v.type_name()
        )),
        None => Err(format!("`{name}` : argument {} manquant", i + 1)),
    }
}

thread_local! {
    /// Les images déjà décodées, par chemin : retrouvées tant que le fichier ne change pas.
    static IMAGES: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, u64, veka_graphics::Image)>> =
        Default::default();
}

/// Lit et décode un PNG ou un JPEG (le même fichier n'est décodé qu'une fois tant qu'il ne change pas).
fn load_image(p: &std::path::Path) -> Result<veka_graphics::Image, String> {
    let meta = fs::metadata(p).map_err(|e| io(p, e))?;
    let stamp = (meta.modified().unwrap_or(std::time::UNIX_EPOCH), meta.len());
    if let Some(i) = IMAGES.with(|c| {
        c.borrow()
            .get(p)
            .filter(|(m, n, _)| (*m, *n) == stamp)
            .map(|(_, _, i)| i.clone())
    }) {
        return Ok(i);
    }
    let bytes = fs::read(p).map_err(|e| io(p, e))?;
    let image = veka_graphics::Image::decode(&bytes).map_err(|e| format!("{} : {e}", p.display()))?;
    IMAGES.with(|c| {
        c.borrow_mut()
            .insert(p.to_path_buf(), (stamp.0, stamp.1, image.clone()))
    });
    Ok(image)
}

fn io(p: &std::path::Path, e: std::io::Error) -> String {
    format!("{} : {e}", p.display())
}

/// Check the unsaved buffer. Recompute before editing so stale locations cannot replace arbitrary bytes.
fn design_call(name: &str, args: &[Val]) -> Result<Val, String> {
    let file = path(name, args, 0)?;
    let Some(Val::Str(src)) = args.get(1) else {
        return Err("Expected source text".into());
    };
    let config = veka_project::design::allowed(&file);
    let findings = veka_lang::design::check(src, config.as_deref().unwrap_or_default());
    // Every finding that has a fix, from the last one: a replacement doesn't move those before it.
    if name == "designFixAll" {
        let mut result = src.to_string();
        let mut fixes: Vec<_> = findings.into_iter().filter(|f| f.replacement.is_some()).collect();
        fixes.sort_by_key(|f| f.range.start);
        let mut end = result.len();
        for f in fixes.into_iter().rev().filter(|f| f.range.end <= src.len()) {
            if f.range.end <= end {
                end = f.range.start;
                result.replace_range(f.range, &f.replacement.unwrap_or_default());
            }
        }
        return Ok(Val::from(result));
    }
    if name == "designFix" {
        let mut result = src.to_string();
        if let [_, _, Val::Int(start), Val::Str(id), Val::Str(old)] = args
            && let Some(f) = findings.iter().find(|f| {
                f.range.start as i64 == *start
                    && f.rule == id.as_ref()
                    && &src[f.range.clone()] == old.as_ref()
            })
            && let Some(new) = &f.replacement
        {
            result.replace_range(f.range.clone(), new);
        }
        return Ok(Val::from(result));
    }
    let mut ranges = vec![];
    let mut issues = vec![];
    for f in findings {
        let start = Val::Int(f.range.start as i64);
        ranges.push(Val::from(vec![start.clone(), Val::Int(f.range.end as i64)]));
        let d = f.diagnostic;
        issues.push(Val::record([
            (
                "message",
                Val::from(format!("{}:{}  {}", d.span.line, d.span.col, d.message)),
            ),
            ("text", Val::from(d.message.as_str())),
            // The parts of the message, for an interface in another language than English.
            ("place", Val::from(format!("{}:{}", d.span.line, d.span.col))),
            (
                "advice",
                Val::from(d.message.strip_prefix(f.rule).unwrap_or(&d.message).trim_start()),
            ),
            ("start", start),
            ("rule", Val::from(f.rule)),
            ("old", Val::from(&src[f.range])),
            ("fix", Val::from(f.replacement.unwrap_or_default())),
        ]));
    }
    Ok(Val::record([
        ("ranges", Val::from(ranges)),
        ("issues", Val::from(issues)),
        ("error", Val::from(config.err().unwrap_or_default())),
    ]))
}

impl System for FsSystem {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
        if matches!(name, "designCheck" | "designFix" | "designFixAll") {
            return Some(design_call(name, args));
        }
        if let Some(r) = project_fn(name, args) {
            return Some(r);
        }
        if name == "fileTree" {
            return Some(path(name, args, 0).and_then(|p| tree(&p)).map(Val::from));
        }
        // Updates are provided by the host app (Veka Editor). Elsewhere (`veka run editeur.vk`,
        // tests): nothing to update.
        match name {
            "appVersion" => return Some(Ok(Val::from(""))),
            "updateStatus" => {
                return Some(Ok(Val::record([
                    ("state", Val::from("none")),
                    ("version", Val::from("")),
                    ("message", Val::from("")),
                ])));
            }
            "checkForUpdates" | "installUpdate" => return Some(Ok(Val::Bool(false))),
            // The documentation window is the host app's (`veka-docs`, in Veka Editor).
            "documentationProject" | "showDocumentation" => return Some(Ok(Val::Unit)),
            "docsQuickHelp" => {
                return Some(Ok(Val::record(
                    ["id", "title", "kind", "summary", "params"].map(|k| (k, Val::from(""))),
                )));
            }
            // The panels of plugins are Veka Editor's (`veka-editor`).
            "pluginPanels" => return Some(Ok(Val::from(Vec::<Val>::new()))),
            "libraryPackages" => {
                let none = || Val::from(Vec::<Val>::new());
                return Some(Ok(Val::record([
                    ("categories", none()),
                    ("packages", none()),
                    ("restartNeeded", Val::Bool(false)),
                    ("waiting", none()),
                    ("errors", none()),
                ])));
            }
            _ => {}
        }
        if name == "launchFiles" {
            let files = self.launch_files.borrow();
            return Some(Ok(Val::from(
                files.iter().map(|f| Val::from(f.as_str())).collect::<Vec<_>>(),
            )));
        }
        if name == "loadImage" {
            return Some(path(name, args, 0).and_then(|p| load_image(&p)).map(Val::Image));
        }
        const KNOWN: [&str; 11] = [
            "readFile",
            "writeFile",
            "listDir",
            "createDir",
            "removePath",
            "renamePath",
            "fileExists",
            "isDirectory",
            "fileSize",
            "openFileDialog",
            "saveFileDialog",
        ];
        if !KNOWN.contains(&name) && name != "chooseFolderDialog" {
            return None;
        }
        let p = |i| path(name, args, i);
        Some((|| match name {
            "readFile" => {
                let p = p(0)?;
                fs::read_to_string(&p)
                    .map(|s| Val::from(s.as_str()))
                    .map_err(|e| io(&p, e))
            }
            "writeFile" => {
                let p = p(0)?;
                let Some(Val::Str(text)) = args.get(1) else {
                    return Err("`writeFile(chemin, texte)` : un texte attendu en argument 2".into());
                };
                if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                    fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
                }
                fs::write(&p, text.as_bytes())
                    .map(|_| Val::Bool(true))
                    .map_err(|e| io(&p, e))
            }
            "listDir" => {
                let p = p(0)?;
                let mut entries: Vec<(bool, String, String)> = fs::read_dir(&p)
                    .map_err(|e| io(&p, e))?
                    .filter_map(Result::ok)
                    .map(|e| {
                        let full = e.path();
                        (
                            full.is_dir(),
                            e.file_name().to_string_lossy().into_owned(),
                            full.to_string_lossy().replace('\\', "/"),
                        )
                    })
                    .collect();
                // Les dossiers d'abord, puis l'ordre alphabétique sans tenir compte de la casse.
                entries.sort_by(|a, b| {
                    b.0.cmp(&a.0)
                        .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
                });
                Ok(Val::from(
                    entries
                        .into_iter()
                        .map(|(is_dir, n, full)| {
                            Val::record([
                                ("name", Val::from(n.as_str())),
                                ("path", Val::from(full.as_str())),
                                ("isDir", Val::Bool(is_dir)),
                            ])
                        })
                        .collect::<Vec<_>>(),
                ))
            }
            "createDir" => {
                let p = p(0)?;
                fs::create_dir_all(&p)
                    .map(|_| Val::Bool(true))
                    .map_err(|e| io(&p, e))
            }
            "removePath" => {
                let p = p(0)?;
                let r = if p.is_dir() {
                    fs::remove_dir_all(&p)
                } else {
                    fs::remove_file(&p)
                };
                r.map(|_| Val::Bool(true)).map_err(|e| io(&p, e))
            }
            "renamePath" => {
                let (a, b) = (p(0)?, p(1)?);
                fs::rename(&a, &b).map(|_| Val::Bool(true)).map_err(|e| io(&a, e))
            }
            "fileExists" => Ok(Val::Bool(p(0)?.exists())),
            "isDirectory" => Ok(Val::Bool(p(0)?.is_dir())),
            "fileSize" => {
                let p = p(0)?;
                fs::metadata(&p)
                    .map(|m| Val::Int(m.len() as i64))
                    .map_err(|e| io(&p, e))
            }
            "openFileDialog" | "saveFileDialog" | "chooseFolderDialog" => {
                let d = self
                    .dialogs
                    .as_ref()
                    .ok_or("les dialogues ne sont pas disponibles dans cet hôte")?;
                // Le dernier argument facultatif : la question en haut du dialogue.
                let title_at = match name {
                    "openFileDialog" => 1,
                    "saveFileDialog" => 2,
                    _ => 0,
                };
                let title = match args.get(title_at) {
                    None => String::new(),
                    Some(Val::Str(s)) => s.to_string(),
                    Some(v) => {
                        return Err(format!(
                            "`{name}` : le titre du dialogue est un texte, trouvé {}",
                            v.type_name()
                        ));
                    }
                };
                let chosen = match name {
                    "openFileDialog" => d.open_file(&extensions(name, args.first())?, &title),
                    "saveFileDialog" => {
                        let default = match args.first() {
                            None => String::new(),
                            Some(Val::Str(s)) => s.to_string(),
                            Some(v) => {
                                return Err(format!(
                                    "un nom de fichier (texte) attendu, trouvé {}",
                                    v.type_name()
                                ));
                            }
                        };
                        d.save_file(&default, &extensions(name, args.get(1))?, &title)
                    }
                    _ => d.choose_folder(&title),
                };
                Ok(Val::from(chosen.unwrap_or_default().as_str()))
            }
            _ => unreachable!(),
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use veka_lang::Program;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("veka-system-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn s(v: &str) -> Val {
        Val::from(v)
    }

    #[test]
    fn files_roundtrip() {
        let d = tmp("files");
        let f = d.join("a/b.txt").to_string_lossy().replace('\\', "/");
        let sys = FsSystem::new();
        assert_eq!(
            sys.call("fileExists", &[s(&f)]).unwrap().unwrap().as_bool(),
            Some(false)
        );
        sys.call("writeFile", &[s(&f), s("salut")]).unwrap().unwrap();
        assert_eq!(
            sys.call("readFile", &[s(&f)]).unwrap().unwrap().to_string(),
            "salut"
        );
        assert_eq!(
            sys.call("fileSize", &[s(&f)]).unwrap().unwrap().as_f64(),
            Some(5.0)
        );
        let g = d.join("a/c.txt").to_string_lossy().into_owned();
        sys.call("renamePath", &[s(&f), s(&g)]).unwrap().unwrap();
        let list = sys
            .call("listDir", &[s(&d.join("a").to_string_lossy())])
            .unwrap()
            .unwrap();
        assert_eq!(list.items().unwrap().len(), 1);
        assert_eq!(list.index(0).unwrap().get("name").unwrap().to_string(), "c.txt");
        sys.call("removePath", &[s(&d.join("a").to_string_lossy())])
            .unwrap()
            .unwrap();
        assert!(!d.join("a").exists());
        assert!(sys.call("readFile", &[s(&g)]).unwrap().is_err());
        assert!(sys.call("inconnue", &[]).is_none());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn listdir_puts_folders_first() {
        let d = tmp("list");
        fs::create_dir(d.join("Zdossier")).unwrap();
        fs::write(d.join("a.vk"), "").unwrap();
        let list = FsSystem::new()
            .call("listDir", &[s(&d.to_string_lossy())])
            .unwrap()
            .unwrap();
        assert_eq!(list.index(0).unwrap().get("isDir").unwrap().as_bool(), Some(true));
        assert_eq!(list.index(1).unwrap().get("name").unwrap().to_string(), "a.vk");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn vk_can_use_system_functions_and_paths() {
        let d = tmp("vk");
        let dir = d.to_string_lossy().replace('\\', "/");
        let src = format!(
            "view V {{\n    let f = joinPath(\"{dir}\", \"x.txt\")\n    let ok = writeFile(f, \"ok\")\n    Text(readFile(f) + fileExtension(f) + fileStem(f) + String(ok))\n}}\n"
        );
        let p = Program::new(&src);
        p.set_system(Rc::new(FsSystem::new()));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let mut surface = veka_ui::Surface::new(p.view("V"));
        surface.resize(veka_ui::prelude::Size::new(300.0, 200.0), 1.0);
        surface.frame();
        assert!(Program::take_runtime_error().is_none());
        assert_eq!(fs::read_to_string(d.join("x.txt")).unwrap(), "ok");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn launch_files_follow_the_host_list() {
        let files: LaunchFiles = Rc::default();
        let sys = FsSystem::new().with_launch_files(files.clone());
        let count = |sys: &FsSystem| {
            sys.call("launchFiles", &[])
                .unwrap()
                .unwrap()
                .items()
                .unwrap()
                .len()
        };
        assert_eq!(count(&sys), 0);
        files.borrow_mut().push("/Projets/MonApp.veka".into());
        let list = sys.call("launchFiles", &[]).unwrap().unwrap();
        assert_eq!(list.index(0).unwrap().to_string(), "/Projets/MonApp.veka");
        assert_eq!(count(&sys), 1);
    }

    /// Des dialogues factices : ils notent ce qu'on leur demande et rendent une réponse fixe.
    #[derive(Default)]
    struct Fake(RefCell<Vec<String>>);

    impl Dialogs for Fake {
        fn open_file(&self, e: &[String], t: &str) -> Option<String> {
            self.0.borrow_mut().push(format!("open {e:?} {t}"));
            Some("/a/b.vk".into())
        }
        fn save_file(&self, n: &str, e: &[String], t: &str) -> Option<String> {
            self.0.borrow_mut().push(format!("save {n} {e:?} {t}"));
            None
        }
        fn choose_folder(&self, t: &str) -> Option<String> {
            self.0.borrow_mut().push(format!("folder {t}"));
            Some("/dossier".into())
        }
    }

    #[test]
    fn dialogs_go_to_the_host() {
        let fake = Rc::new(Fake::default());
        let sys = FsSystem::with_dialogs(fake.clone());
        let exts = Val::from(vec![s("vk"), s("veka")]);
        assert_eq!(
            sys.call("openFileDialog", std::slice::from_ref(&exts))
                .unwrap()
                .unwrap()
                .to_string(),
            "/a/b.vk"
        );
        // Annulé : un texte vide.
        assert_eq!(
            sys.call("saveFileDialog", &[s("x.vk"), exts])
                .unwrap()
                .unwrap()
                .to_string(),
            ""
        );
        assert_eq!(
            sys.call("chooseFolderDialog", &[s("Où créer le projet ?")])
                .unwrap()
                .unwrap()
                .to_string(),
            "/dossier"
        );
        assert_eq!(
            *fake.0.borrow(),
            [
                "open [\"vk\", \"veka\"] ",
                "save x.vk [\"vk\", \"veka\"] ",
                "folder Où créer le projet ?"
            ]
        );
        assert!(sys.call("chooseFolderDialog", &[Val::Int(1)]).unwrap().is_err());
        assert!(sys.call("openFileDialog", &[s("vk")]).unwrap().is_err());
        assert!(FsSystem::new().call("chooseFolderDialog", &[]).unwrap().is_err());
    }

    /// Des dialogues qui choisissent toujours le même fichier et le même dossier.
    struct Fixed(String, String);

    impl Dialogs for Fixed {
        fn open_file(&self, _: &[String], _: &str) -> Option<String> {
            Some(self.0.clone())
        }
        fn save_file(&self, _: &str, _: &[String], _: &str) -> Option<String> {
            None
        }
        fn choose_folder(&self, _: &str) -> Option<String> {
            Some(self.1.clone())
        }
    }

    #[test]
    fn example_fichiers_opens_a_file_and_lists_a_folder() {
        use veka_ui::{InputEvent, PointerButton};
        let d = tmp("exemple");
        fs::write(d.join("note.txt"), "bonjour").unwrap();
        fs::create_dir(d.join("Sources")).unwrap();
        let file = d.join("note.txt").to_string_lossy().replace('\\', "/");
        let dir = d.to_string_lossy().replace('\\', "/");
        let p = Program::new(include_str!("../../veka/examples/vk/fichiers.vk"));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        p.set_system(Rc::new(FsSystem::with_dialogs(Rc::new(Fixed(file, dir)))));
        let mut s = veka_ui::Surface::new(p.view("Fichiers"));
        s.resize(veka_ui::prelude::Size::new(640.0, 560.0), 1.0);
        s.frame();
        let click = |s: &mut veka_ui::Surface, i: usize| {
            let at = s.rects_of("Button")[i].center();
            s.handle(InputEvent::PointerDown {
                position: at,
                button: PointerButton::Primary,
            });
            s.handle(InputEvent::PointerUp {
                position: at,
                button: PointerButton::Primary,
            });
            s.frame();
        };
        click(&mut s, 0);
        assert!(Program::take_runtime_error().is_none());
        assert!(
            s.texts().iter().any(|t| t == "note.txt : 7 octets"),
            "{:?}",
            s.texts()
        );
        click(&mut s, 2);
        assert!(Program::take_runtime_error().is_none());
        let texts = s.texts();
        assert!(texts.iter().any(|t| t == "📁 Sources"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "📄 note.txt"), "{texts:?}");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn projects_from_vk() {
        let d = tmp("projets");
        let dir = d.to_string_lossy().replace('\\', "/");
        let sys = FsSystem::new();
        let p = sys
            .call("createProject", &[s(&dir), s("Essai")])
            .unwrap()
            .unwrap();
        assert_eq!(p.get("name").unwrap().to_string(), "Essai");
        assert_eq!(p.get("startView").unwrap().to_string(), "App");
        let entree = p.get("entry").unwrap().to_string();
        assert!(entree.ends_with("/Sources/App.vk"), "{entree}");
        assert_eq!(p.get("sources").unwrap().items().unwrap().len(), 1);
        assert!(p.get("problems").unwrap().items().unwrap().is_empty());
        let root = p.get("root").unwrap().to_string();
        let again = sys.call("openProject", &[s(&root)]).unwrap().unwrap();
        assert_eq!(again.get("entry").unwrap().to_string(), entree);
        assert!(
            sys.call("createProject", &[s(&dir), s("Essai")])
                .unwrap()
                .is_err()
        );
        assert!(sys.call("openProject", &[s(&dir)]).unwrap().is_err());
        let _ = fs::remove_dir_all(d);
    }

    /// Des dialogues pilotés par le test : le prochain dossier et le prochain fichier choisis.
    #[derive(Default)]
    struct Script {
        folder: RefCell<String>,
        file: RefCell<String>,
    }

    impl Dialogs for Script {
        fn open_file(&self, _: &[String], _: &str) -> Option<String> {
            Some(self.file.borrow().clone())
        }
        fn save_file(&self, _: &str, _: &[String], _: &str) -> Option<String> {
            None
        }
        fn choose_folder(&self, _: &str) -> Option<String> {
            Some(self.folder.borrow().clone())
        }
    }

    /// Le dossier `Sources` du projet `MyApp` créé dans `d` (dossier sous Windows et Linux, paquet sous macOS).
    fn app_sources(d: &std::path::Path) -> PathBuf {
        if d.join("MyApp/Sources").is_dir() {
            d.join("MyApp/Sources")
        } else {
            d.join("MyApp.veka/Sources")
        }
    }

    /// L'éditeur (`apps/editor/editor.vk`) sans fenêtre : créer un projet, modifier, enregistrer, rouvrir.
    #[test]
    fn editor_creates_edits_saves_and_reopens_a_project() {
        use veka_ui::{InputEvent, PointerButton};
        let d = tmp("editeur");
        let dir = d.to_string_lossy().replace('\\', "/");
        let script = Rc::new(Script::default());
        *script.folder.borrow_mut() = dir.clone();
        let p = Program::new(include_str!("../../../apps/editor/editor.vk"));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        p.set_system(Rc::new(FsSystem::with_dialogs(script.clone())));
        let mut s = veka_ui::Surface::new(p.view("App"));
        s.resize(veka_ui::prelude::Size::new(1280.0, 780.0), 1.0);
        s.frame();
        assert!(Program::take_runtime_error().is_none());
        let click = |s: &mut veka_ui::Surface, at: veka_ui::prelude::Point| {
            s.handle(InputEvent::PointerDown {
                position: at,
                button: PointerButton::Primary,
            });
            s.handle(InputEvent::PointerUp {
                position: at,
                button: PointerButton::Primary,
            });
            s.frame();
        };
        // Where the text `label` shows (the menus keep theirs too, with no size or outside the window).
        let shown = |s: &veka_ui::Surface, label: &str| {
            s.texts()
                .iter()
                .zip(s.rects_of("Text"))
                .find(|(t, r)| *t == label && r.width() > 0.0 && r.x() >= 0.0 && r.y() >= 0.0)
                .map(|(_, r)| r.center())
                .unwrap_or_else(|| panic!("{label} in {:?}", s.texts()))
        };
        let command = |s: &mut veka_ui::Surface, key: char| {
            for pressed in [true, false] {
                s.handle(InputEvent::Key {
                    key: veka_ui::prelude::KeyEquivalent::Character(key),
                    modifiers: veka_ui::prelude::Modifiers::COMMAND,
                    pressed,
                    repeat: false,
                });
            }
            s.frame();
            s.frame();
        };

        // "New project…" opens a sheet; "Choose location…" creates the project.
        let at = shown(&s, "New project…");
        click(&mut s, at);
        let at = shown(&s, "Choose location…");
        click(&mut s, at);
        assert!(Program::take_runtime_error().is_none());
        let texts = s.texts();
        assert!(
            texts.iter().any(|t| t.starts_with("Created project")),
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| t == "MyApp"), "{texts:?}");
        // L'aperçu montre l'app du modèle.
        assert!(texts.iter().any(|t| t == "Hello MyApp"), "{texts:?}");
        // A new project opens in Design mode: the Outline shows the views of the open file.
        assert!(texts.iter().any(|t| t == "VStack"), "{texts:?}");
        let app = d.join("MyApp");
        let manifest = if app.join("MyApp.veka").is_file() {
            app.join("MyApp.veka")
        } else {
            d.join("MyApp.veka/projet.veka")
        };
        assert!(manifest.is_file());

        // Open the project again (⌘O).
        *script.file.borrow_mut() = manifest.to_string_lossy().replace('\\', "/");
        command(&mut s, 'o');
        assert!(Program::take_runtime_error().is_none());
        assert!(
            s.texts().iter().any(|t| t == "Opened project: MyApp"),
            "{:?}",
            s.texts()
        );

        // Save writes the file as it is (⌘S).
        command(&mut s, 's');
        assert!(Program::take_runtime_error().is_none());
        assert!(s.texts().iter().any(|t| t == "Saved: App.vk"), "{:?}", s.texts());

        // Fermer sans changement : la fenêtre se ferme tout de suite.
        assert!(s.request_close());
        s.frame();
        assert!(s.take_force_close());
        // A new project opens in Design mode (no code shown: only the unseen editor that keeps the undo
        // history, with no size); Command-3 shows the code.
        assert!(s.rects_of("TextEditorFrame").iter().all(|r| r.size.width == 0.0));
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key: veka_ui::prelude::KeyEquivalent::Character('3'),
                modifiers: veka_ui::prelude::Modifiers::COMMAND,
                pressed,
                repeat: false,
            });
        }
        s.frame();
        s.frame();
        // Avec un changement : la feuille « Enregistrer les modifications » ; « Enregistrer » (le dernier
        // bouton) écrit le fichier puis ferme.
        let editeur = s.rects_of("TextEditorFrame")[0];
        click(&mut s, editeur.center());
        s.handle(InputEvent::Char('x'));
        s.frame();
        assert!(s.request_close());
        s.frame();
        assert!(!s.take_force_close());
        let at = *s.rects_of("Button").last().unwrap();
        click(&mut s, at.center());
        assert!(Program::take_runtime_error().is_none());
        assert!(s.take_force_close());
        assert!(
            fs::read_to_string(app_sources(&d).join("App.vk"))
                .unwrap()
                .contains('x')
        );
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn file_tree_nests_folders() {
        let d = tmp("arbre");
        fs::create_dir_all(d.join("Vues/Cartes")).unwrap();
        fs::write(d.join("Vues/Cartes/Carte.vk"), "").unwrap();
        fs::write(d.join("App.vk"), "").unwrap();
        fs::write(d.join(".cache"), "").unwrap();
        let t = FsSystem::new()
            .call("fileTree", &[s(&d.to_string_lossy())])
            .unwrap()
            .unwrap();
        let items = t.items().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].get("name").unwrap().to_string(), "Vues");
        let cartes = items[0].get("children").unwrap().index(0).unwrap();
        assert_eq!(
            cartes
                .get("children")
                .unwrap()
                .index(0)
                .unwrap()
                .get("name")
                .unwrap()
                .to_string(),
            "Carte.vk"
        );
        assert_eq!(items[1].get("children").unwrap().items().unwrap().len(), 0);
        let _ = fs::remove_dir_all(d);
    }

    /// L'éditeur ouvre tout seul le projet que le système lui donne, au lancement puis pendant qu'il tourne.
    #[test]
    fn editor_opens_launch_files() {
        let d = tmp("lancement");
        let sys = FsSystem::new();
        let dir = d.to_string_lossy().replace('\\', "/");
        let a = sys
            .call("createProject", &[s(&dir), s("Premier")])
            .unwrap()
            .unwrap();
        let b = sys
            .call("createProject", &[s(&dir), s("Second")])
            .unwrap()
            .unwrap();
        let files: LaunchFiles = Rc::new(RefCell::new(vec![a.get("manifest").unwrap().to_string()]));
        let p = Program::new(include_str!("../../../apps/editor/editor.vk"));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        p.set_system(Rc::new(FsSystem::new().with_launch_files(files.clone())));
        let mut surface = veka_ui::Surface::new(p.view("App"));
        surface.resize(veka_ui::prelude::Size::new(1280.0, 780.0), 1.0);
        surface.frame();
        surface.frame();
        assert!(Program::take_runtime_error().is_none());
        assert!(
            surface.texts().iter().any(|t| t == "Opened project: Premier"),
            "{:?}",
            surface.texts()
        );
        // Un second projet arrive (le Finder, l'app déjà ouverte) : l'éditeur passe dessus.
        files.borrow_mut().push(b.get("root").unwrap().to_string());
        p.set_model(p.model());
        surface.frame();
        surface.frame();
        assert!(Program::take_runtime_error().is_none());
        assert!(
            surface.texts().iter().any(|t| t == "Opened project: Second"),
            "{:?}",
            surface.texts()
        );
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn load_image_decode_un_png_et_garde_le_resultat() {
        let dir = std::env::temp_dir().join(format!("veka-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("p.png");
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 3, 2);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&[7; 18]).unwrap();
        }
        std::fs::write(&f, &out).unwrap();
        let sys = FsSystem::new();
        let a = sys.call("loadImage", &[s(f.to_str().unwrap())]).unwrap().unwrap();
        let b = sys.call("loadImage", &[s(f.to_str().unwrap())]).unwrap().unwrap();
        let (Val::Image(a), Val::Image(b)) = (a, b) else {
            panic!("une image attendue");
        };
        assert_eq!((a.width, a.height), (3, 2));
        assert_eq!(a.id, b.id, "le même fichier n'est décodé qu'une fois");
        std::fs::write(dir.join("faux.png"), b"pas une image").unwrap();
        assert!(
            sys.call("loadImage", &[s(dir.join("faux.png").to_str().unwrap())])
                .unwrap()
                .is_err()
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
