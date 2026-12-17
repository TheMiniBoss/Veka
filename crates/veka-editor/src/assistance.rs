//! Editor-only extension of designCheck. The standalone .vk runner still uses the
//! ordinary host implementation without completion data.
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use veka::lang::{System, Val};
use veka::text::{TextStyle, TextSystem};

#[derive(Default)]
pub(super) struct Assistance {
    last: RefCell<Option<Analysis>>,
    widths: RefCell<HashMap<String, f32>>,
    text: RefCell<TextSystem>,
}

struct Analysis {
    file: Val,
    source: Val,
    design: Val,
    selection: Val,
    result: Val,
}

impl Assistance {
    pub(super) fn check(&self, args: &[Val]) -> Result<Val, String> {
        let [file, Val::Str(source), selection] = args else {
            return check_design(args);
        };
        let mut last = self.last.borrow_mut();
        let design = if let Some(previous) = last.as_ref()
            && previous.file == *file
            && previous.source == args[1]
        {
            if previous.selection == *selection {
                return Ok(previous.result.clone());
            }
            previous.design.clone()
        } else {
            let mut design = check_design(&args[..2])?;
            if let Val::Record(fields) = &mut design {
                Rc::make_mut(fields).push(("width".into(), Val::Float(self.width(source) as f64)));
            }
            design
        };
        let Val::Record(fields) = &design else {
            return Err("Missing design results".into());
        };
        let mut fields = fields.as_ref().clone();
        fields.push(("suggestions".into(), Val::from(suggestions(source, selection))));
        let result = Val::Record(Rc::new(fields));
        *last = Some(Analysis {
            file: file.clone(),
            source: args[1].clone(),
            design,
            selection: selection.clone(),
            result: result.clone(),
        });
        Ok(result)
    }

    // TextEditor wraps at its proposed width. Give it enough space for the
    // widest unwrapped line inside a horizontal viewport. Reuse unchanged lines.
    fn width(&self, source: &str) -> f32 {
        let mut widths = self.widths.borrow_mut();
        let mut text = self.text.borrow_mut();
        let style = TextStyle {
            monospaced: true,
            ..Default::default()
        };
        let mut current = HashMap::new();
        let mut max = 0.0_f32;
        for line in source.lines() {
            if current.contains_key(line) {
                continue;
            }
            let (key, width) = widths
                .remove_entry(line)
                .unwrap_or_else(|| (line.to_owned(), text.layout(line, &style, None).size.width));
            max = max.max(width);
            current.insert(key, width);
        }
        *widths = current;
        // Two eight-point editor insets and room for the caret.
        max.ceil() + 20.0
    }
}

fn check_design(args: &[Val]) -> Result<Val, String> {
    veka_system::FsSystem::new()
        .call("designCheck", args)
        .expect("FsSystem provides designCheck")
}

fn suggestions(source: &str, selection: &Val) -> Vec<Val> {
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
    if prefix.is_empty() && !before.ends_with(['.', '@']) {
        return vec![];
    }
    let line = before.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let col = before.rsplit('\n').next().unwrap_or_default().chars().count() as u32 + 1;
    // Keep auto-completion in memory. Loading imports here would perform I/O per keystroke.
    let list = veka_tooling::complete(source, line, col, |_| Err(String::new()));
    let from = cursor - prefix.len();
    let tail = source[cursor..].trim_start_matches(word);
    let current = &source[from..source.len() - tail.len()];
    list.items
        .into_iter()
        .filter(|item| item.insert != current)
        .take(4)
        .map(|item| {
            let caret = Val::Int((from + item.insert.len()) as i64);
            let column = list.start_col as i64 + item.insert.chars().count() as i64;
            Val::record([
                ("column", Val::Int(column)),
                ("label", Val::from(item.label)),
                ("detail", Val::from(item.detail)),
                ("doc", Val::from(item.doc)),
                (
                    "text",
                    Val::from(format!("{}{}{tail}", &before[..from], item.insert)),
                ),
                ("selection", Val::from(vec![caret.clone(), caret])),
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
        let items = suggestions(src, &at(src));
        let completed = format!("{src}ing");
        assert_eq!(items[0].get("text"), Some(Val::from(completed.clone())));
        assert_eq!(items[0].get("selection"), Some(at(&completed)));
        assert!(suggestions("// Text", &at("// Text")).is_empty());
        assert!(suggestions("é", &at("x")).is_empty());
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
        for key in ['j', 's'] {
            for pressed in [true, false] {
                s.handle(InputEvent::Key {
                    key: KeyEquivalent::Character(key),
                    modifiers: Modifiers::COMMAND,
                    pressed,
                    repeat: false,
                });
            }
            settle(&mut s);
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "view App { Text");
        for c in format!("(\"{}\") }}", "w".repeat(120)).chars() {
            s.handle(InputEvent::Char(c));
        }
        settle(&mut s);
        assert!(s.rects_of("TextEditorFrame")[0].width() > initial.width());
        assert!(s.texts().contains(&"w".repeat(120)), "{:?}", s.texts());
        assert!(s.texts().iter().any(|t| t == "Ln 1, Col 142"), "{:?}", s.texts());
        s.set_system_appearance(ColorScheme::Dark, None);
        settle(&mut s);
        for (label, expected) in [("Light", Color::White), ("Dark", Color::Black)] {
            let position = s
                .texts()
                .iter()
                .zip(s.rects_of("Text"))
                .find(|(t, r)| *t == label && r.y() > 0. && r.x() > 0.)
                .unwrap()
                .1
                .center();
            s.handle(InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
            });
            s.handle(InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
            });
            settle(&mut s);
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
        assert_eq!(s.rects_of("TextEditorFrame")[0].width(), initial.width());
        assert!(!s.texts().contains(&"w".repeat(120)));
        assert!(s.texts().iter().any(|t| t == "Preview paused"));
        std::fs::remove_dir_all(project.root()).unwrap();
    }
}
