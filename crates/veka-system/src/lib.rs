//! Les fonctions système d'un `.vk` : lire, écrire, lister, créer, renommer, supprimer.
//!
//! ```text
//! let texte = readFile("notes.txt")
//! writeFile("copie.txt", texte)
//! ForEach(listDir("Sources")) { f in Text(f.name) }   // f.name, f.path, f.isDir
//! ```
//!
//! Un `.vk` natif a les droits de l'app, comme n'importe quel programme. Les chemins s'écrivent avec `/`
//! (les `\` de Windows sont acceptés). Les dialogues (`openFileDialog`, `saveFileDialog`,
//! `chooseFolderDialog`) demandent du code par plateforme : ils répondent « pas encore disponible ».

use std::fs;
use std::path::PathBuf;

use veka_lang::{System, Val};

/// Les fichiers du disque, pour [`Program::set_system`](veka_lang::Program::set_system).
#[derive(Clone, Copy, Debug, Default)]
pub struct FsSystem;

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

fn io(p: &std::path::Path, e: std::io::Error) -> String {
    format!("{} : {e}", p.display())
}

impl System for FsSystem {
    fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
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
                Err("les dialogues système ne sont pas encore disponibles".into())
            }
            _ => unreachable!(),
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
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
        let sys = FsSystem;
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
        let list = FsSystem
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
        p.set_system(Rc::new(FsSystem));
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let mut surface = veka_ui::Surface::new(p.view("V"));
        surface.resize(veka_ui::prelude::Size::new(300.0, 200.0), 1.0);
        surface.frame();
        assert!(Program::take_runtime_error().is_none());
        assert_eq!(fs::read_to_string(d.join("x.txt")).unwrap(), "ok");
        let _ = fs::remove_dir_all(d);
    }
}
