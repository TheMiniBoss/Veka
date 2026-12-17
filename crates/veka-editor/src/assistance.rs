//! Editor-only extension of designCheck. The standalone .vk runner still uses the
//! ordinary host implementation without completion data.
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use veka::lang::{System, Val};
use veka::text::{TextStyle, TextSystem};

#[derive(Default)]
pub(super) struct Assistance {
    last: RefCell<Option<Analysis>>,
    layout: RefCell<SourceLayout>,
    text: RefCell<TextSystem>,
}

struct Analysis {
    file: Val,
    source: Val,
    design: Val,
    selection: Val,
    suggestions: Val,
}

impl Assistance {
    pub(super) fn check(&self, args: &[Val]) -> Result<Val, String> {
        let [file, Val::Str(source), selection, width, offset, height] = args else {
            return check_design(args);
        };
        let mut last = self.last.borrow_mut();
        let changed = last
            .as_ref()
            .is_none_or(|a| a.file != *file || a.source != args[1]);
        if changed {
            *last = Some(Analysis {
                file: file.clone(),
                source: args[1].clone(),
                design: check_design(&args[..2])?,
                selection: Val::Unit,
                suggestions: Val::from(Vec::<Val>::new()),
            });
        }
        let analysis = last.as_mut().expect("initialized above");
        if analysis.selection != *selection {
            analysis.selection = selection.clone();
            analysis.suggestions = Val::from(suggestions(source, selection));
        }
        let Val::Record(fields) = &analysis.design else {
            return Err("Missing design results".into());
        };
        let mut layout = self.layout.borrow_mut();
        let width = width.as_f64().unwrap_or_default() as f32;
        if changed || layout.wrap_width != width {
            layout.measure(&mut self.text.borrow_mut(), source, width);
        }
        let y = offset.as_f64().unwrap_or_default() as f32;
        let h = height.as_f64().unwrap_or_default() as f32;
        let mut fields = fields.as_ref().clone();
        fields.extend([
            ("suggestions".into(), analysis.suggestions.clone()),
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

// The outer scroll view owns both axes. Match TextEditor's 8pt horizontal
// and 6pt vertical insets, including a final empty line after a newline.
#[derive(Default)]
struct SourceLayout {
    wrap_width: f32,
    sizes: HashMap<String, (f32, f32)>,
    tops: Vec<f32>,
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
        let mut current = HashMap::new();
        let mut max = 0.0_f32;
        let mut top = 6.0_f64;
        for line in source.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            self.tops.push(top as f32);
            let (w, h) = if let Some(size) = current.get(line) {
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
                    (line.to_owned(), (size.width, size.height.max(self.row_height)))
                });
                current.insert(key, size);
                size
            };
            max = max.max(w);
            top += f64::from(h);
        }
        self.sizes = current;
        self.width = max.ceil() + 20.;
        self.height = (top + 6.).ceil() as f32;
    }

    fn visible_rows(&self, offset: f32, height: f32) -> Val {
        let start = self.tops.partition_point(|top| *top + self.row_height <= offset);
        let rows = self
            .tops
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
    if list.items.iter().any(|item| item.insert == current) {
        return vec![];
    }
    list.items
        .into_iter()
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
            !active.get(),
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
        // A partially clipped row can still have a draw command above the viewport.
        let top = baselines(&s).into_iter().find(|y| *y >= viewport.y()).unwrap();
        assert!((top - rows[0]).abs() < 1., "{top} vs {}", rows[0]);
        std::fs::remove_dir_all(project.root()).unwrap();
    }
}
