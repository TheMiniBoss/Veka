//! Editor-only extension of designCheck. The standalone .vk runner still uses the
//! ordinary host implementation without completion data.
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use veka::lang::{System, Val};
use veka::text::{TextStyle, TextSystem};
use veka::ui::AppTextSystem;

#[derive(Default)]
pub(super) struct Assistance {
    last: RefCell<Option<Analysis>>,
    layout: RefCell<SourceLayout>,
    /// With the fonts of the app: the code is drawn in the system's monospaced one.
    text: RefCell<AppTextSystem>,
    /// How often each suggestion was accepted: the ones picked often come first.
    recent: RefCell<HashMap<String, u32>>,
    /// The files imported by the file being edited, read again only when they change on disk.
    imports: RefCell<HashMap<PathBuf, (Option<SystemTime>, String)>>,
    /// The packages of the project of the file being edited.
    project: RefCell<Option<ProjectPackages>>,
}

/// The plugins and the add-ons a file can use, read again when another file is edited or when the project's
/// manifest or `veka.lock` changes (an add-on or a plugin turned on, off or updated).
struct ProjectPackages {
    file: Val,
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
    loader: veka_project::AddonLoader,
    packages: veka_tooling::Packages,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl ProjectPackages {
    fn read(file: &Val, dir: PathBuf) -> Self {
        let project = veka_project::Project::find_for(&dir);
        let Some(project) = project else {
            return Self {
                file: file.clone(),
                stamps: Vec::new(),
                loader: veka_project::AddonLoader::plain(dir),
                packages: Default::default(),
            };
        };
        let stamps = [project.manifest_path().to_path_buf(), project.lock_path()];
        let stamps = stamps.map(|p| (p.clone(), modified(&p))).to_vec();
        let loader = project.reading_loader(dir);
        let mut packages = veka_tooling::Packages::of(&project, &loader);
        // The functions a plugin does not describe in its manifest: those it registered.
        for p in &mut packages.plugins {
            for name in veka::app::plugins::function_names(&p.prefix) {
                if !p.functions.iter().any(|f| f.name == name) {
                    p.functions.push(veka_project::Signature {
                        name,
                        ..Default::default()
                    });
                }
            }
        }
        Self {
            file: file.clone(),
            stamps,
            loader,
            packages,
        }
    }

    fn is_current(&self, file: &Val) -> bool {
        self.file == *file && self.stamps.iter().all(|(p, when)| modified(p) == *when)
    }
}

struct Analysis {
    file: Val,
    source: Val,
    design: Val,
    selection: Val,
    force: bool,
    suggestions: Val,
}

impl Assistance {
    pub(super) fn check(&self, args: &[Val]) -> Result<Val, String> {
        // A seventh argument, `true`, asks for the suggestions even before a word is typed (Ctrl+Space).
        let (file, source, selection, width, offset, height, force) = match args {
            [file, Val::Str(source), selection, width, offset, height] => {
                (file, source, selection, width, offset, height, false)
            }
            [file, Val::Str(source), selection, width, offset, height, force] => (
                file,
                source,
                selection,
                width,
                offset,
                height,
                force.as_bool() == Some(true),
            ),
            _ => return check_design(args),
        };
        let mut last = self.last.borrow_mut();
        let changed = last
            .as_ref()
            .is_none_or(|a| a.file != *file || a.source != args[1]);
        if changed {
            // The new text is one the list offered: that suggestion was accepted.
            if let Some(a) = last.as_ref()
                && a.file == *file
                && let Some(items) = a.suggestions.items()
                && let Some(label) = items
                    .iter()
                    .find(|i| i.get("text").as_ref() == Some(&args[1]))
                    .and_then(|i| i.get("label"))
            {
                *self.recent.borrow_mut().entry(label.to_string()).or_default() += 1;
            }
            *last = Some(Analysis {
                file: file.clone(),
                source: args[1].clone(),
                design: check_design(&args[..2])?,
                selection: Val::Unit,
                force: false,
                suggestions: Val::from(Vec::<Val>::new()),
            });
        }
        let analysis = last.as_mut().expect("initialized above");
        if changed || analysis.selection != *selection || analysis.force != force {
            analysis.selection = selection.clone();
            analysis.force = force;
            let dir = match file {
                Val::Str(f) => Path::new(f.as_ref()).parent().map(Path::to_path_buf),
                _ => None,
            };
            let mut project = self.project.borrow_mut();
            if !project.as_ref().is_some_and(|p| p.is_current(file)) {
                *project = Some(ProjectPackages::read(file, dir.unwrap_or_default()));
            }
            let project = project.as_ref().expect("read above");
            let load = |path: &str| self.import(&project.loader, path);
            analysis.suggestions = Val::from(suggestions(
                source,
                selection,
                force,
                &self.recent.borrow(),
                &load,
                &project.packages,
            ));
        }
        let Val::Record(fields) = &analysis.design else {
            return Err("Missing design results".into());
        };
        let mut layout = self.layout.borrow_mut();
        let width = width.as_f64().unwrap_or_default() as f32;
        let mut text = self.text.borrow_mut();
        let (text, new_fonts) = text.get();
        if new_fonts {
            layout.sizes.clear();
        }
        if changed || new_fonts || layout.wrap_width != width {
            layout.measure(text, source, width);
        }
        let y = offset.as_f64().unwrap_or_default() as f32;
        let h = height.as_f64().unwrap_or_default() as f32;
        let mut fields = fields.as_ref().clone();
        fields.extend([
            ("suggestions".into(), analysis.suggestions.clone()),
            // In bytes, as the selection: a snippet's next field is this length minus its distance from the end.
            ("length".into(), Val::Int(source.len() as i64)),
            ("width".into(), Val::Float(layout.width as f64)),
            ("height".into(), Val::Float(layout.height as f64)),
            ("rowHeight".into(), Val::Float(layout.row_height as f64)),
            (
                "gutter".into(),
                Val::Int(12 + 10 * layout.tops.len().to_string().len().max(2) as i64),
            ),
            ("rows".into(), layout.visible_rows(y, h)),
        ]);
        Ok(Val::Record(Rc::new(fields)))
    }
}

impl Assistance {
    /// The text of an imported file (`path` from the folder of the file being edited, or in an add-on), kept
    /// until it changes on disk: one look at its date per key.
    fn import(&self, loader: &veka_project::AddonLoader, path: &str) -> Result<String, String> {
        let full = loader.file(path)?;
        let modified = modified(&full);
        let mut imports = self.imports.borrow_mut();
        if let Some((when, text)) = imports.get(&full)
            && *when == modified
        {
            return Ok(text.clone());
        }
        let text = std::fs::read_to_string(&full).map_err(|e| e.to_string())?;
        imports.insert(full, (modified, text.clone()));
        Ok(text)
    }
}

// The outer scroll view owns both axes. Match TextEditor's 8pt horizontal
// and 6pt vertical insets, including a final empty line after a newline.
#[derive(Default)]
struct SourceLayout {
    wrap_width: f32,
    /// The width and height of each line, and how far down its first word is.
    sizes: HashMap<String, (f32, f32, f32)>,
    tops: Vec<f32>,
    /// Where the number of each line goes: beside its first word, which wraps under the indentation when it
    /// does not fit after it.
    numbers: Vec<f32>,
    width: f32,
    height: f32,
    row_height: f32,
}

impl SourceLayout {
    fn measure(&mut self, text: &mut TextSystem, source: &str, width: f32) {
        if self.wrap_width != width {
            self.sizes.clear();
            self.wrap_width = width;
        }
        let limit = (width > 0.).then_some((width - 16.).max(1.));
        let style = TextStyle {
            monospaced: true,
            ..Default::default()
        };
        self.row_height = text.layout_colored("0", &style, None, &[]).size.height;
        self.tops.clear();
        self.numbers.clear();
        let mut current = HashMap::new();
        let mut max = 0.0_f32;
        let mut top = 6.0_f64;
        for line in source.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            self.tops.push(top as f32);
            let (w, h, word) = if let Some(size) = current.get(line) {
                *size
            } else {
                let (key, size) = self.sizes.remove_entry(line).unwrap_or_else(|| {
                    // Parley's width excludes trailing spaces. A sentinel keeps
                    // the cursor reachable on an indented but otherwise blank line.
                    let padded;
                    let measured = if limit.is_none() && line.ends_with([' ', '\t']) {
                        padded = format!("{line}.");
                        padded.as_str()
                    } else {
                        line
                    };
                    let size = text.layout_colored(measured, &style, limit, &[]).size;
                    let height = size.height.max(self.row_height);
                    let wraps = height > self.row_height * 1.5;
                    let word = if wraps {
                        first_word(text, line, &style, limit)
                    } else {
                        0.
                    };
                    (line.to_owned(), (size.width, height, word))
                });
                current.insert(key, size);
                size
            };
            self.numbers.push(top as f32 + word);
            max = max.max(w);
            top += f64::from(h);
        }
        self.sizes = current;
        self.width = max.ceil() + 20.;
        self.height = (top + 6.).ceil() as f32;
    }

    fn visible_rows(&self, offset: f32, height: f32) -> Val {
        let start = self
            .numbers
            .partition_point(|top| *top + self.row_height <= offset);
        let rows = self
            .numbers
            .iter()
            .enumerate()
            .skip(start)
            .take_while(|(_, top)| **top < offset + height)
            .map(|(i, top)| {
                Val::record([
                    ("number", Val::Int(i as i64 + 1)),
                    ("y", Val::Float((top - offset) as f64)),
                ])
            })
            .collect::<Vec<_>>();
        Val::from(rows)
    }
}

/// How far under the top of an indented line its first word is: 0 on its first row.
fn first_word(text: &mut TextSystem, line: &str, style: &TextStyle, limit: Option<f32>) -> f32 {
    let indent = line.len() - line.trim_start().len();
    if indent == 0 || indent == line.len() {
        return 0.;
    }
    // Only the word and what follows are in this color, so that they start a run of their own.
    let mark = veka::foundation::Color::White;
    let layout = text.layout_colored(line, style, limit, &[(indent..line.len(), mark)]);
    let run = layout.runs.iter().find(|r| r.color == mark);
    run.map_or(0., |r| (r.baseline - layout.first_baseline).max(0.))
}

fn check_design(args: &[Val]) -> Result<Val, String> {
    veka_system::FsSystem::new()
        .call("designCheck", args)
        .expect("FsSystem provides designCheck")
}

/// The most suggestions the list shows.
const SHOWN: usize = 12;

/// The suggestions at the caret, best first: each `{ label, kind, detail, doc, text, selection, column }`,
/// `text` being the whole source once it is accepted. Empty while nothing is typed, unless `force`.
fn suggestions(
    source: &str,
    selection: &Val,
    force: bool,
    recent: &HashMap<String, u32>,
    load: &dyn Fn(&str) -> Result<String, String>,
    packages: &veka_tooling::Packages,
) -> Vec<Val> {
    let Some(range) = selection.items() else {
        return vec![];
    };
    let [Val::Int(start), Val::Int(end)] = range.as_slice() else {
        return vec![];
    };
    if start != end {
        return vec![];
    }
    let cursor = *end as usize;
    let Some(before) = source.get(..cursor) else {
        return vec![];
    };
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let prefix = before.rsplit(|c| !word(c)).next().unwrap_or_default();
    // The name of a package holds other characters: `import "@veka/fireworks"`, `use lyoka`.
    let written = before.rsplit('\n').next().unwrap_or_default().trim_start();
    let package = written.starts_with("import \"") || written == "use ";
    if prefix.is_empty() && !before.ends_with(['.', '@']) && !force && !package {
        return vec![];
    }
    let line = before.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let col = before.rsplit('\n').next().unwrap_or_default().chars().count() as u32 + 1;
    let mut list = veka_tooling::complete_in(source, line, col, load, packages);
    // What is typed so far, from where the suggestions start.
    let typed_chars = col.saturating_sub(list.start_col) as usize;
    let from = before.char_indices().rev().take(typed_chars).last();
    let from = from.map_or(cursor, |(i, _)| i);
    // Among equally good matches, the suggestions accepted most often first (a snippet named as typed stays
    // first).
    let typed = before[from..].to_lowercase();
    list.items.sort_by_key(|item| {
        let exact = item.kind == veka_tooling::CompletionKind::Snippet && item.label.to_lowercase() == typed;
        (
            std::cmp::Reverse(exact),
            std::cmp::Reverse(veka_tooling::fuzzy_score(&item.label, &typed)),
            std::cmp::Reverse(recent.get(&item.label).copied().unwrap_or(0)),
        )
    });
    let tail = source[cursor..].trim_start_matches(word);
    let current = &source[from..source.len() - tail.len()];
    // A complete word closes the list (Return then starts a new line), unless a snippet has that name.
    let snippet = |item: &veka_tooling::Completion| item.kind == veka_tooling::CompletionKind::Snippet;
    if !force
        && list.items.iter().any(|item| item.insert == current)
        && !list
            .items
            .iter()
            .any(|item| (snippet(item) || item.import.is_some()) && item.label == current)
    {
        return vec![];
    }
    // Where the import of an add-on goes: with the others, else on top with an empty line after it.
    let above = |path: &str| {
        let imports = source
            .lines()
            .any(|l| l.starts_with("import ") || l.starts_with("use "));
        format!("import \"{path}\"\n{}", if imports { "" } else { "\n" })
    };
    // The next lines of a snippet start at the indentation of its first line.
    let indent: String = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    list.items
        .into_iter()
        .take(SHOWN)
        .map(|item| {
            let (insert, fields) = if snippet(&item) {
                let (text, fields) =
                    veka_tooling::expand_snippet(&item.insert.replace('\n', &format!("\n{indent}")));
                (text, fields)
            } else {
                let end = item.insert.len();
                (item.insert.clone(), std::iter::once(end..end).collect())
            };
            let above = item.import.as_deref().map(above).unwrap_or_default();
            let text = format!("{above}{}{insert}{tail}", &before[..from]);
            let from = above.len() + from;
            // The first field is selected; the others are kept as distances from the end of the text, which
            // typing in a field does not change.
            let first = fields[0].clone();
            let stops: Vec<Val> = fields[1..]
                .iter()
                .map(|r| {
                    Val::from(vec![
                        Val::Int((text.len() - from - r.start) as i64),
                        Val::Int((text.len() - from - r.end) as i64),
                    ])
                })
                .collect();
            let column = list.start_col as i64 + insert[..first.end].chars().count() as i64;
            let (a, b) = (
                Val::Int((from + first.start) as i64),
                Val::Int((from + first.end) as i64),
            );
            let line = 1 + text[..from + first.end].matches('\n').count() as i64;
            Val::record([
                ("line", Val::Int(line)),
                ("column", Val::Int(column)),
                ("label", Val::from(item.label)),
                ("kind", Val::from(format!("{:?}", item.kind).to_lowercase())),
                ("detail", Val::from(item.detail)),
                ("doc", Val::from(item.doc)),
                ("text", Val::from(text.as_str())),
                ("selection", Val::from(vec![a, b])),
                ("stops", Val::from(stops)),
            ])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use veka::lang::Program;
    use veka::ui::{InputEvent, PointerButton, prelude::*};
    use veka_project::{Layout, Project};

    #[test]
    fn completion_respects_unicode_and_comments() {
        let at = |s: &str| Val::from(vec![Val::Int(s.len() as i64); 2]);
        let src = "view App {\n    Text(\"café\").padd";
        let items = suggestions(
            src,
            &at(src),
            false,
            &HashMap::new(),
            &|_| Err(String::new()),
            &Default::default(),
        );
        let completed = format!("{src}ing");
        assert_eq!(items[0].get("text"), Some(Val::from(completed.clone())));
        assert_eq!(items[0].get("selection"), Some(at(&completed)));
        assert!(
            suggestions(
                "// Text",
                &at("// Text"),
                false,
                &HashMap::new(),
                &|_| Err(String::new()),
                &Default::default()
            )
            .is_empty()
        );
        assert!(
            suggestions(
                "é",
                &at("x"),
                false,
                &HashMap::new(),
                &|_| Err(String::new()),
                &Default::default()
            )
            .is_empty()
        );
    }

    #[test]
    fn snippets_fill_in_field_by_field_with_tab() {
        let name = format!("CompletionSnippet{}", std::process::id());
        let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        std::fs::write(&file, "").unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        let p = Program::new(crate::EDITOR_VK);
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("windows"));
        let active = crate::input::completion_state(&p);
        let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
        s.resize(Size::new(1280., 780.), 1.);
        let settle = |s: &mut Surface| {
            s.frame();
            s.frame();
            assert_eq!(Program::take_runtime_error(), None);
        };
        settle(&mut s);
        let position = s.rects_of("TextEditorFrame")[0].center();
        s.handle(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        });
        let typing = |s: &mut Surface, text: &str| {
            for c in text.chars() {
                s.handle(InputEvent::Char(c));
            }
            settle(s);
        };
        let key = |s: &mut Surface, k: KeyEquivalent| {
            let (mut key, mut modifiers) = (k, Modifiers::NONE);
            crate::input::route_tab(&mut key, &mut modifiers, active.get());
            for pressed in [true, false] {
                s.handle(InputEvent::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat: false,
                });
            }
            settle(s);
        };
        // The whole name keeps the list open on the snippet; Tab writes it with its title selected.
        typing(&mut s, "view App { button");
        assert!(active.get().list, "{:?}", s.texts());
        key(&mut s, KeyEquivalent::Tab);
        assert!(active.get().snippet && !active.get().list);
        // Typing replaces the title; Tab goes into the action, the last field, and the snippet ends.
        typing(&mut s, "Go");
        key(&mut s, KeyEquivalent::Tab);
        assert!(!active.get().snippet);
        typing(&mut s, "n = 1");
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key: KeyEquivalent::Character('s'),
                modifiers: Modifiers::COMMAND,
                pressed,
                repeat: false,
            });
        }
        settle(&mut s);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "view App { Button(\"Go\") {\n    n = 1\n}"
        );
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    #[test]
    fn accepted_suggestions_come_first_and_imports_are_read() {
        let dir = std::env::temp_dir().join(format!("veka-completion-context-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Banner.vk"), "view Banner {\n    Text(\"b\")\n}\n").unwrap();
        let file = Val::from(dir.join("App.vk").to_string_lossy().as_ref());
        let a = Assistance::default();
        let check = |src: &str| {
            let caret = Val::from(vec![Val::Int(src.len() as i64); 2]);
            let r = a
                .check(&[
                    file.clone(),
                    Val::from(src),
                    caret,
                    Val::Int(0),
                    Val::Int(0),
                    Val::Int(600),
                ])
                .unwrap();
            r.get("suggestions").unwrap().items().unwrap()
        };
        let label = |i: &Val| i.get("label").unwrap().to_string();
        // `fs`: fixedSize, foregroundStyle and formStyle match as well; once formStyle is accepted, it leads.
        let src = "view App {\n    Divider().fs";
        let first = check(src);
        assert_eq!(label(&first[0]), "fixedSize");
        let form = first.iter().find(|i| label(i) == "formStyle").unwrap();
        let accepted = form.get("text").unwrap().to_string();
        check(&accepted);
        let again = check(&format!("{accepted}()\n    Divider().fs"));
        assert_eq!(
            label(&again[0]),
            "formStyle",
            "{:?}",
            again.iter().map(label).collect::<Vec<_>>()
        );
        // The views of an imported file.
        let views = check("import \"Banner.vk\"\nview App {\n    Ban");
        assert!(
            views.iter().any(|i| label(i) == "Banner"),
            "{:?}",
            views.iter().map(label).collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_packages_of_the_project_are_suggested() {
        let name = format!("CompletionPackages{}", std::process::id());
        let mut project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let write = |path: &str, text: &str| {
            let path = project.root().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "Addons/tests/sparks/addon.vk",
            r#"{ id: "tests/sparks", name: "Sparks", version: "1.0.0", entry: "Sources/Sparks.vk" }"#,
        );
        write(
            "Addons/tests/sparks/Sources/Sparks.vk",
            "view SparkShow {\n    @Param var count: Int = 6\n    Divider()\n}\n",
        );
        write(
            "Plugins/tests/solid/plugin.vk",
            r#"{ id: "tests/solid", name: "Solid", version: "1.0.0", abi: "1.0", views: ["Mesh"],
                 signatures: { Lens: { doc: "The point of view", params: { angle: "degrees" } } } }"#,
        );
        let a = Assistance::default();
        let file = project.resolve(&project.manifest.entree);
        let file = Val::from(file.to_string_lossy().as_ref());
        let check = |src: &str| {
            let caret = Val::from(vec![Val::Int(src.len() as i64); 2]);
            let zero = Val::Int(0);
            let args = [
                file.clone(),
                Val::from(src),
                caret,
                zero.clone(),
                zero,
                Val::Int(600),
            ];
            let r = a.check(&args).unwrap();
            r.get("suggestions").unwrap().items().unwrap()
        };
        let labels =
            |v: &[Val]| -> Vec<String> { v.iter().map(|i| i.get("label").unwrap().to_string()).collect() };
        // Installed, but the project does not use them.
        assert!(!labels(&check("view App {\n    SparkSh")).contains(&"SparkShow".into()));
        let any = |id: &str| veka_project::Dependency {
            id: id.into(),
            version: veka_project::VersionReq::parse("^1.0").unwrap(),
        };
        project.manifest.addons = vec![any("tests/sparks")];
        project.manifest.plugins = vec![any("tests/solid")];
        project.save().unwrap();
        // Turned on: suggested at once, and the add-on's view brings its import.
        let v = check("view App {\n    SparkS");
        assert_eq!(labels(&v)[0], "SparkShow");
        let text = "import \"@tests/sparks\"\n\nview App {\n    SparkShow";
        assert_eq!(v[0].get("text"), Some(Val::from(text)));
        assert_eq!(
            v[0].get("selection"),
            Some(Val::from(vec![Val::Int(text.len() as i64); 2]))
        );
        let imported = "import \"@tests/sparks\"\nview App {\n    SparkShow(";
        assert!(labels(&check(&format!("{imported}co"))).contains(&"count".into()));
        assert_eq!(labels(&check("use solid\nview App {\n    Mes"))[0], "Mesh");
        assert_eq!(labels(&check("view App {\n    solid.")), ["Lens", "Mesh"]);
        assert_eq!(labels(&check("view App {\n    solid.Lens(an"))[0], "angle");
        assert_eq!(labels(&check("use ")), ["solid"]);
        // The whole path is replaced, and its quote closed.
        let v = check("import \"@tests/sp");
        assert_eq!(v[0].get("text"), Some(Val::from("import \"@tests/sparks\"")));
        assert!(
            !project.lock_path().exists(),
            "typing writes nothing in the project"
        );
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    #[test]
    fn suggestions_stay_fast_on_a_long_file() {
        // The editor's own source, about 2,000 lines, with a modifier being typed in its middle.
        let at = crate::EDITOR_VK.find("            .font(.headline)").unwrap()
            + "            .font(.headline)".len();
        let src = format!("{}.pa{}", &crate::EDITOR_VK[..at], &crate::EDITOR_VK[at..]);
        let caret = Val::from(vec![Val::Int(at as i64 + 3); 2]);
        assert!(
            !suggestions(
                &src,
                &caret,
                false,
                &HashMap::new(),
                &|_| Err(String::new()),
                &Default::default()
            )
            .is_empty()
        );
        // The fastest of ten: the other tests run at the same time, and an average counts the moments when
        // the machine was running them instead.
        let each = (0..10)
            .map(|_| {
                let start = std::time::Instant::now();
                suggestions(
                    &src,
                    &caret,
                    false,
                    &HashMap::new(),
                    &|_| Err(String::new()),
                    &Default::default(),
                );
                start.elapsed()
            })
            .min()
            .unwrap();
        eprintln!("suggestions: {each:?} each");
        // Unoptimized test builds are several times slower than the app: a keystroke stays well under a frame there.
        assert!(
            each < std::time::Duration::from_millis(if cfg!(debug_assertions) { 25 } else { 3 }),
            "{each:?}"
        );
    }

    struct Host(Assistance, veka_system::FsSystem);
    impl System for Host {
        fn call(&self, name: &str, args: &[Val]) -> Option<Result<Val, String>> {
            if name == "designCheck" {
                Some(self.0.check(args))
            } else {
                self.1.call(name, args)
            }
        }
    }

    #[test]
    fn native_editor_completes_at_caret_and_scrolls_long_lines() {
        let name = format!("NativeEditor{}", std::process::id());
        let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        std::fs::write(&file, "").unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        let p = Program::new(crate::EDITOR_VK);
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("windows"));
        #[cfg(any(windows, target_os = "macos"))]
        let active = crate::input::completion_state(&p);
        let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
        s.resize(Size::new(1280., 780.), 1.);
        let settle = |s: &mut Surface| {
            s.frame();
            s.frame();
            assert_eq!(Program::take_runtime_error(), None);
        };
        settle(&mut s);
        let bar = s.menu_bar_for(false);
        assert!(bar.menus.iter().any(|m| m.title == "Tools"));
        let initial = s.rects_of("TextEditorFrame")[0];
        let position = initial.center();
        s.handle(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        });
        for c in "view App { Tex".chars() {
            s.handle(InputEvent::Char(c));
        }
        settle(&mut s);
        assert!(s.texts().iter().any(|t| t == "Text"), "{:?}", s.texts());
        #[cfg(any(windows, target_os = "macos"))]
        let accept = {
            let mut key = KeyEquivalent::Tab;
            let mut modifiers = Modifiers::NONE;
            crate::input::route_tab(&mut key, &mut modifiers, active.get());
            assert_ne!(
                key,
                KeyEquivalent::Tab,
                "Tab should accept the visible suggestion"
            );
            (key, modifiers)
        };
        #[cfg(not(any(windows, target_os = "macos")))]
        let accept = (KeyEquivalent::Character('j'), Modifiers::COMMAND);
        for (key, modifiers) in [accept, (KeyEquivalent::Character('s'), Modifiers::COMMAND)] {
            for pressed in [true, false] {
                s.handle(InputEvent::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat: false,
                });
            }
            settle(&mut s);
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "view App { Text");
        #[cfg(any(windows, target_os = "macos"))]
        assert!(
            !active.get().list,
            "An exact completion should restore normal indentation"
        );
        for c in format!("(\"{}\") }}", "w".repeat(120)).chars() {
            s.handle(InputEvent::Char(c));
        }
        settle(&mut s);
        assert!(s.rects_of("TextEditorFrame")[0].width() > initial.width());
        assert!(s.texts().contains(&"w".repeat(120)), "{:?}", s.texts());
        assert!(s.texts().iter().any(|t| t == "Ln 1, Col 142"), "{:?}", s.texts());
        s.set_system_appearance(ColorScheme::Dark, None);
        settle(&mut s);
        let click = |s: &mut Surface, position: Point| {
            s.handle(InputEvent::PointerMoved { position });
            s.handle(InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            });
            s.handle(InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
            });
            settle(s);
        };
        let text = |s: &Surface, wanted: &dyn Fn(&str) -> bool| {
            s.texts()
                .iter()
                .zip(s.rects_of("Text"))
                .find(|(t, _)| wanted(t))
                .unwrap()
                .1
                .center()
        };
        for (label, expected) in [("Light", Color::hex(0xF2F2F7)), ("Dark", Color::hex(0x1C1C1E))] {
            // The appearance is a submenu of the toolbar's menu of the destination (platform, size, appearance).
            let at = text(&s, &|t| t.contains(" › ") && t.ends_with("· Window"));
            click(&mut s, at);
            let at = text(&s, &|t| t == "Appearance");
            s.handle(InputEvent::PointerMoved { position: at });
            settle(&mut s);
            let at = text(&s, &|t| t == label);
            click(&mut s, at);
            assert!(
                s.draw_list().commands.iter().any(|cmd| matches!(cmd,
                    veka::graphics::DrawCommand::FillShape { rect, paint: Paint::Solid(color), .. }
                    if rect.x() > 700. && rect.width() > 200. && rect.height() > 150. && *color == expected
                )),
                "Missing {label} preview background on a dark system"
            );
        }
        for title in ["Wrap lines", "Live preview"] {
            let menus = s.menu_bar_for(false);
            let id = menus
                .menus
                .iter()
                .flat_map(|m| &m.items)
                .find_map(|item| match item {
                    veka::foundation::menu::MenuItem::Action { title: label, id, .. } if label == title => {
                        Some(*id)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing menu item {title}"));
            s.perform_menu_item(id);
            settle(&mut s);
        }
        assert!((s.rects_of("TextEditorFrame")[0].width() - initial.width()).abs() < 0.01);
        assert!(!s.texts().contains(&"w".repeat(120)));
        assert!(s.texts().iter().any(|t| t == "Preview paused"));
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    #[test]
    fn the_suggestion_list_opens_at_the_caret_and_follows_the_keys() {
        let name = format!("CompletionList{}", std::process::id());
        let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        std::fs::write(&file, "").unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        let p = Program::new(crate::EDITOR_VK);
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("windows"));
        let active = crate::input::completion_state(&p);
        let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
        s.resize(Size::new(1280., 780.), 1.);
        let settle = |s: &mut Surface| {
            s.frame();
            s.frame();
            assert_eq!(Program::take_runtime_error(), None);
        };
        settle(&mut s);
        let editor = s.rects_of("TextEditorFrame")[0];
        let position = editor.center();
        s.handle(InputEvent::PointerDown {
            position,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerUp {
            position,
            button: PointerButton::Primary,
        });
        for c in "view App { Divider().pa".chars() {
            s.handle(InputEvent::Char(c));
        }
        settle(&mut s);
        assert!(active.get().list, "the list is open");
        // The rows, under the caret's line, inside the editor.
        let texts = s.texts();
        let rects = s.rects_of("Text");
        let first = texts
            .iter()
            .position(|t| t == "padding")
            .unwrap_or_else(|| panic!("{texts:?}"));
        let top = rects[first];
        let near: Vec<_> = texts
            .iter()
            .zip(&rects)
            .filter(|(_, r)| r.x() > 300. && r.x() < 760. && r.width() > 0.)
            .map(|(t, r)| (t.clone(), r.y()))
            .collect();
        assert!(
            top.y() > editor.y() + 20. && top.y() < editor.y() + 120.,
            "{top:?} {editor:?} {near:?}"
        );
        assert!(top.x() > editor.x() + 60., "{top:?} {editor:?}");
        // The labels of the rows: the texts in the same column, under the first one.
        let labels: Vec<String> = texts
            .iter()
            .zip(&rects)
            .filter(|(_, r)| (r.x() - top.x()).abs() < 1. && r.y() >= top.y() && r.width() > 0.)
            .map(|(t, _)| t.clone())
            .collect();
        assert!(labels.len() >= 2, "{labels:?}");
        // ↓ then Return: the second row, the way the window routes the keys.
        let key = |s: &mut Surface, k: KeyEquivalent| {
            let (mut key, mut modifiers) = (k, Modifiers::NONE);
            crate::input::route_tab(&mut key, &mut modifiers, active.get());
            for pressed in [true, false] {
                s.handle(InputEvent::Key {
                    key,
                    modifiers,
                    pressed,
                    repeat: false,
                });
            }
            settle(s);
        };
        key(&mut s, KeyEquivalent::ArrowDown);
        key(&mut s, KeyEquivalent::Enter);
        key(&mut s, KeyEquivalent::Character('s'));
        let saved = || std::fs::read_to_string(&file).unwrap();
        // Command+S (the key helper sends no modifier outside the list).
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key: KeyEquivalent::Character('s'),
                modifiers: Modifiers::COMMAND,
                pressed,
                repeat: false,
            });
        }
        settle(&mut s);
        assert!(
            saved().contains(&format!("Divider().{}", labels[1])),
            "{} {labels:?}",
            saved()
        );
        assert!(!active.get().list);
        // Escape closes it until the text changes; Ctrl+Space opens it before a word is typed.
        for c in "().pa".chars() {
            s.handle(InputEvent::Char(c));
        }
        settle(&mut s);
        assert!(active.get().list, "{}", s.texts().join("|"));
        key(&mut s, KeyEquivalent::Escape);
        assert!(!active.get().list, "Escape closes the list");
        s.handle(InputEvent::Char('d'));
        settle(&mut s);
        assert!(active.get().list, "typing opens it again");
        key(&mut s, KeyEquivalent::Escape);
        key(&mut s, KeyEquivalent::Enter);
        assert!(!active.get().list);
        for pressed in [true, false] {
            s.handle(InputEvent::Key {
                key: KeyEquivalent::SPACE,
                modifiers: Modifiers::CONTROL,
                pressed,
                repeat: false,
            });
        }
        settle(&mut s);
        assert!(active.get().list, "Ctrl+Space shows the suggestions");
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    /// Beside the code, the preview neither cuts the list nor covers it.
    #[test]
    fn the_suggestion_list_shows_over_the_preview() {
        use veka::graphics::DrawCommand;
        let name = format!("CompletionOver{}", std::process::id());
        let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        std::fs::write(&file, "").unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        let p = Program::new(crate::EDITOR_VK);
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("windows"));
        for (size, lines) in [
            (Size::new(1280., 780.), 0),
            (Size::new(960., 600.), 0),
            (Size::new(1280., 780.), 60),
        ] {
            let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
            s.resize(size, 1.);
            let settle = |s: &mut Surface| {
                for _ in 0..3 {
                    s.frame();
                }
                assert_eq!(Program::take_runtime_error(), None);
            };
            settle(&mut s);
            let editor = s.rects_of("TextEditorFrame")[0];
            for down in [true, false] {
                let (position, button) = (editor.center(), PointerButton::Primary);
                s.handle(if down {
                    InputEvent::PointerDown { position, button }
                } else {
                    InputEvent::PointerUp { position, button }
                });
            }
            for _ in 0..lines {
                for pressed in [true, false] {
                    s.handle(InputEvent::Key {
                        key: KeyEquivalent::Enter,
                        modifiers: Modifiers::NONE,
                        pressed,
                        repeat: false,
                    });
                }
                s.frame();
            }
            for c in "view App { Text(\"a long enough line\").pa".chars() {
                s.handle(InputEvent::Char(c));
            }
            settle(&mut s);
            // The card of the list, and what cuts it.
            let mut clips = vec![Rect::new(0., 0., size.width, size.height)];
            let mut card = None;
            for cmd in &s.draw_list().commands {
                match cmd {
                    DrawCommand::PushClip { rect, .. } => {
                        let last = *clips.last().unwrap();
                        clips.push(last.intersection(rect).unwrap_or(Rect::ZERO));
                    }
                    DrawCommand::PopClip => {
                        clips.pop();
                    }
                    DrawCommand::FillShape { rect, .. } if (rect.width() - 380.).abs() < 0.1 => {
                        card = Some((*rect, *clips.last().unwrap()));
                    }
                    _ => {}
                }
            }
            let (card, clip) = card.expect("the list is drawn");
            assert!(
                card.max_x() > editor.max_x() + 20.,
                "over the preview: {card:?} {editor:?}"
            );
            let seen = clip.intersection(&card).unwrap_or(Rect::ZERO);
            assert!((seen.width() - card.width()).abs() < 0.1, "{seen:?} of {card:?}");
            assert!(
                (seen.height() - card.height()).abs() < 0.1,
                "{seen:?} of {card:?}"
            );
        }
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    /// A click accepts a row, on a line long enough to scroll the code too, and the status line follows.
    #[test]
    fn a_click_accepts_a_suggestion_on_a_long_line() {
        let name = format!("CompletionClick{}", std::process::id());
        let mut project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let addon = project.root().join("Addons/tests/sparks");
        std::fs::create_dir_all(&addon).unwrap();
        std::fs::write(
            addon.join("addon.vk"),
            r#"{ id: "tests/sparks", name: "Sparks", version: "1.0.0", entry: "Sparks.vk" }"#,
        )
        .unwrap();
        std::fs::write(addon.join("Sparks.vk"), "view SparkShow {\n    Divider()\n}\n").unwrap();
        project.manifest.addons = vec![veka_project::Dependency {
            id: "tests/sparks".into(),
            version: veka_project::VersionReq::parse("^1.0").unwrap(),
        }];
        project.save().unwrap();
        let file = project.resolve(&project.manifest.entree);
        std::fs::write(&file, "").unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        let p = Program::new(crate::EDITOR_VK);
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("windows"));
        let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
        s.resize(Size::new(1280., 780.), 1.);
        let settle = |s: &mut Surface| {
            for _ in 0..3 {
                s.frame();
            }
            assert_eq!(Program::take_runtime_error(), None);
        };
        // The pointer stays down for a few frames, as a hand does.
        let click = |s: &mut Surface, position: Point| {
            let button = PointerButton::Primary;
            s.handle(InputEvent::PointerDown { position, button });
            settle(s);
            s.handle(InputEvent::PointerUp { position, button });
            settle(s);
        };
        let type_in = |s: &mut Surface, text: &str| {
            for c in text.chars() {
                s.handle(InputEvent::Char(c));
                s.frame();
            }
            settle(s);
        };
        let row = |s: &Surface, label: &str| {
            let found = s.texts().iter().position(|t| t == label);
            found.map(|i| s.rects_of("Text")[i].center())
        };
        let command = |s: &mut Surface, key: char| {
            for pressed in [true, false] {
                s.handle(InputEvent::Key {
                    key: KeyEquivalent::Character(key),
                    modifiers: Modifiers::COMMAND,
                    pressed,
                    repeat: false,
                });
            }
            settle(s);
        };
        let save = |s: &mut Surface| {
            command(s, 's');
            std::fs::read_to_string(&file).unwrap()
        };
        settle(&mut s);
        let editor = s.rects_of("TextEditorFrame")[0];
        click(&mut s, editor.center());
        let start = "view App { Text(\"a line much longer than the part of the code that shows\")";
        type_in(&mut s, &format!("{start}.frame(maxWidth: 200).padd"));
        let at = row(&s, "padding").expect("the list is open on a long line");
        click(&mut s, at);
        assert_eq!(save(&mut s), format!("{start}.frame(maxWidth: 200).padding"));
        assert_eq!(row(&s, "padding"), None, "the list closes");
        // The code still has the focus.
        type_in(&mut s, "(4) SparkS");
        assert!(row(&s, "SparkShow").is_some(), "the view of the add-on");
        // As Return does: the code keeps the focus, and its caret goes down with the import.
        command(&mut s, 'j');
        let texts = s.texts();
        assert!(texts.iter().any(|t| t.starts_with("Ln 3,")), "{texts:?}");
        assert!(save(&mut s).starts_with("import \"@tests/sparks\"\n\nview App {"));
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    #[test]
    fn wrapped_lines_keep_their_source_numbers_across_resizes() {
        let mut layout = SourceLayout::default();
        let mut text = TextSystem::new();
        let src = format!("{}\r\n\r\nend\n", "wide ".repeat(40));
        layout.measure(&mut text, &src, 220.);
        assert_eq!(layout.tops.len(), 4);
        let narrow = layout.tops[1];
        layout.measure(&mut text, &src, 500.);
        assert!(layout.tops[1] < narrow);
        assert!(layout.tops[1] > layout.tops[0] + layout.row_height);
        let visible = layout.visible_rows(layout.tops[1], 10.).items().unwrap();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].get("number"), Some(Val::Int(2)));
        layout.measure(&mut text, &src, 0.);
        assert!(layout.width > 500.);
        assert_eq!(layout.tops[1], layout.tops[0] + layout.row_height);
    }

    /// A word that does not fit after its indentation goes to the next row: the number follows it there, and
    /// does not stay alone beside an empty row.
    #[test]
    fn a_number_follows_a_word_wrapped_under_its_indentation() {
        let mut layout = SourceLayout::default();
        let mut text = TextSystem::new();
        let indent = " ".repeat(24);
        let src = format!(
            "a\n{indent}{}\n{indent}x {}\nb",
            "w".repeat(15),
            "word ".repeat(20)
        );
        layout.measure(&mut text, &src, 260.);
        let row = layout.row_height;
        let down = |i: usize| layout.numbers[i] - layout.tops[i];
        assert_eq!((down(0), down(3)), (0., 0.));
        assert!((down(1) - row).abs() < 1., "{} {row}", down(1));
        assert_eq!(down(2), 0., "a word beside the indentation");
        // Scrolled past the empty row, the number is still there.
        let visible = layout.visible_rows(layout.numbers[1], 5.).items().unwrap();
        assert_eq!(visible[0].get("number"), Some(Val::Int(2)));
        layout.measure(&mut text, &src, 0.);
        assert_eq!(layout.numbers, layout.tops);
    }

    /// The place of the cursor stays on one line, shorter in a narrow window with the inspector.
    #[test]
    fn the_cursor_place_stays_on_one_line() {
        let name = format!("EditorPlace{}", std::process::id());
        let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        // With the inspector, which leaves little room.
        let closed = "inspectorOpen = projectMode(p.root) == \"design\"";
        assert!(crate::EDITOR_VK.contains(closed));
        // And a panel of a plugin beside the console, which takes more.
        let console = "Text(\"Console\").tag(\"console\")";
        assert!(crate::EDITOR_VK.contains(console));
        let tabs = format!("Text(\"Timeline of the scene\").tag(\"timeline\")\n{console}");
        let source = crate::EDITOR_VK.replace(closed, "inspectorOpen = true");
        let p = Program::new(&source.replace(console, &tabs));
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("macos"));
        let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
        for (width, shown, hidden) in [(1600., "Ln 1, Col 1", "1:1"), (900., "1:1", "Ln 1, Col 1")] {
            s.resize(Size::new(width, 640.), 1.);
            for _ in 0..4 {
                s.frame();
            }
            assert_eq!(Program::take_runtime_error(), None);
            let size = |label: &str| {
                let texts = s.texts();
                let at = texts.iter().position(|t| t == label);
                at.map_or(Size::ZERO, |i| s.rects_of("Text")[i].size)
            };
            assert!(size(shown).width > 0. && size(shown).height < 20., "{width}");
            assert_eq!(size(hidden).width, 0., "{width}");
        }
        std::fs::remove_dir_all(project.root()).unwrap();
    }

    /// The gutter measures the code with the font it is drawn in, the system's monospaced one: with another,
    /// a line that wraps in only one of the two shifts every number under it.
    #[test]
    fn line_numbers_follow_the_code_in_the_monospaced_font() {
        let src = format!(
            "view App {{\n    Text(\"{}\")\n    // {}\n    Divider()\n}}\n",
            "il.".repeat(60),
            "wide words ".repeat(12)
        );
        let assistance = Assistance::default();
        let check = |wrap: f64| {
            let args = [
                Val::from("App.vk"),
                Val::from(src.as_str()),
                Val::from(Vec::<Val>::new()),
                Val::Float(wrap),
                Val::Float(0.),
                Val::Float(5000.),
            ];
            let design = assistance.check(&args).unwrap();
            let number = |name: &str| design.get(name).unwrap().as_f64().unwrap() as f32;
            (number("width"), number("height"), number("rowHeight"))
        };
        let code_height = |width: f32| {
            let src = src.clone();
            let mut s = Surface::new(component(move || {
                TextEditor(State::new(src.clone())).monospaced()
            }));
            s.resize(Size::new(width, 20.), 1.);
            s.frame();
            s.rects_of("TextEditor")[0].height()
        };
        // The fonts may come after a first measure.
        check(0.);
        veka::app::install_monospace_font();
        let (width, height, row) = check(0.);
        assert!((height - code_height(width)).abs() <= 1., "without wrapping");
        assert!((height - (6. * row + 12.)).abs() <= 1., "one row per line");
        for wrap in [240., 415., 700.] {
            let (_, height, _) = check(wrap);
            let code = code_height(wrap as f32);
            assert!((height - code).abs() <= 1., "{wrap}: {height} and {code}");
        }
    }

    #[test]
    fn gutter_tracks_vertical_scroll_but_stays_left_on_horizontal_scroll() {
        let name = format!("EditorGutter{}", std::process::id());
        let project = Project::create(&std::env::temp_dir(), &name, Layout::Folder).unwrap();
        let file = project.resolve(&project.manifest.entree);
        let src = format!(
            "view App {{\n    Text(\"{}\")\n{}\n}}",
            "w".repeat(150),
            "    // a line\n".repeat(90)
        );
        std::fs::write(&file, src).unwrap();
        let files = Rc::new(RefCell::new(vec![
            project.manifest_path().to_string_lossy().into_owned(),
        ]));
        let p = Program::new(crate::EDITOR_VK);
        p.set_system(Rc::new(Host(
            Default::default(),
            veka_system::FsSystem::new().with_launch_files(files),
        )));
        p.set_model(Val::from("windows"));
        let mut s = Surface::new(p.view(crate::EDITOR_VIEW));
        s.resize(Size::new(1280., 780.), 1.);
        s.set_reduce_motion(true);
        let mut tick = 0;
        let mut settle = |s: &mut Surface| {
            for _ in 0..8 {
                tick += 100_000_000;
                s.frame_at(veka::foundation::Instant::from_nanos(tick));
            }
            assert_eq!(Program::take_runtime_error(), None);
        };
        let number = |s: &Surface, label: &str| {
            s.texts()
                .iter()
                .zip(s.rects_of("Text"))
                .find(|(t, _)| *t == label)
                .map(|(_, r)| r)
        };
        settle(&mut s);
        let first = number(&s, "1").expect("first line number");
        let editor = s.rects_of("TextEditorFrame")[0];
        assert!(first.max_x() <= editor.x());
        // Offsets are draw transforms, not changes to the layout rectangles.
        let baselines = |s: &Surface| {
            use veka::graphics::DrawCommand;
            let mut offsets = vec![0.0];
            let mut rows = vec![];
            let draw = s.draw_list();
            for cmd in &draw.commands {
                match cmd {
                    DrawCommand::PushTransform(m) => offsets.push(offsets.last().unwrap() + m.ty),
                    DrawCommand::PopTransform => {
                        offsets.pop();
                    }
                    DrawCommand::Glyphs(run) if run.size == 13. && !run.glyphs.is_empty() => {
                        let glyph = &draw.glyphs[run.glyphs.start as usize];
                        if glyph.x > editor.x() - 38. && glyph.x < editor.x() && glyph.y > editor.y() {
                            rows.push(glyph.y + offsets.last().unwrap());
                        }
                    }
                    _ => {}
                }
            }
            rows
        };
        let rows = baselines(&s);
        assert!(
            rows.len() > 10 && (rows[1] - rows[0] - 20.4).abs() < 1.,
            "{rows:?}"
        );
        let viewport = s
            .rects_of("ScrollView")
            .into_iter()
            .find(|r| r.x() == editor.x() && r.width() < editor.width())
            .unwrap();
        let thumb = Point::new(viewport.x() + 20., viewport.max_y() - 6.);
        let drag = Point::new(thumb.x + 65., thumb.y);
        s.handle(InputEvent::PointerDown {
            position: thumb,
            button: PointerButton::Primary,
        });
        s.handle(InputEvent::PointerMoved { position: drag });
        s.handle(InputEvent::PointerUp {
            position: drag,
            button: PointerButton::Primary,
        });
        settle(&mut s);
        let dragged = s.rects_of("TextEditorFrame")[0];
        assert!(
            dragged.x() < editor.x() - 100.,
            "scrollbar drag did not move code"
        );
        let position = Point::new(editor.x() + 80., editor.y() + 80.);
        s.handle(InputEvent::Scroll {
            position,
            delta: Vector::new(150., 0.),
            phase: ScrollPhase::Wheel,
        });
        settle(&mut s);
        let moved = s.rects_of("TextEditorFrame")[0];
        assert!(moved.x() < dragged.x() - 100., "{moved:?}");
        assert_eq!(number(&s, "1"), Some(first));
        s.handle(InputEvent::Scroll {
            position,
            delta: Vector::new(0., 204.),
            phase: ScrollPhase::Wheel,
        });
        settle(&mut s);
        assert_eq!(
            number(&s, "1"),
            None,
            "{:?} {:?} {:?}",
            s.rects_of("TextEditorFrame"),
            s.rects_of("TextEditor"),
            baselines(&s)
        );
        assert!(number(&s, "11").is_some());
        // A clipped row can still have a draw command above the viewport, down to its baseline.
        let top = baselines(&s)
            .into_iter()
            .find(|y| *y >= viewport.y() + 5.)
            .unwrap();
        assert!((top - rows[0]).abs() < 1., "{top} vs {}", rows[0]);
        std::fs::remove_dir_all(project.root()).unwrap();
    }
}
