//! The `.vk` examples of the website's guides run: a reader pastes them as they are.

use veka_lang::Program;
use veka_ui::prelude::*;

/// The error of the program, at parsing or while one of its views shows.
fn error_of(source: &str) -> Option<String> {
    let program = Program::new(source);
    if let Some(e) = program.errors().first() {
        return Some(e.message.clone());
    }
    let _ = Program::take_runtime_error();
    let views = program.view_names().into_iter().map(|n| program.view(&n));
    let windows = program
        .window_names()
        .into_iter()
        .map(|n| program.window_view(&n));
    for view in views.chain(windows) {
        let mut s = Surface::new(view);
        s.resize(Size::new(600.0, 400.0), 1.0);
        s.frame();
        if let Some(e) = Program::take_runtime_error() {
            return Some(e.message);
        }
    }
    None
}

#[test]
fn the_examples_of_the_guides_run() {
    let (mut run, mut errors) = (0, Vec::new());
    for language in ["en", "fr"] {
        let dir = format!(
            "{}/../../site/content/{language}/docs/guides",
            env!("CARGO_MANIFEST_DIR")
        );
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            // Its example calls a plugin, which the test has not.
            if path.extension().is_none_or(|e| e != "md") || path.ends_with("plugins.md") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            for block in text.split("\n```vk").skip(1) {
                let (_, rest) = block.split_once('\n').unwrap();
                let source = rest.split("\n```").next().unwrap();
                // An extract, such as a modifier alone, is not a program.
                let whole = [
                    "view ",
                    "window ",
                    "theme ",
                    "func ",
                    "timeline ",
                    "@Observable",
                    "import ",
                    "use ",
                ];
                if !whole.iter().any(|w| source.starts_with(w)) {
                    continue;
                }
                run += 1;
                if let Some(e) = error_of(source) {
                    errors.push(format!("{}: {e}\n{source}", path.display()));
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n\n"));
    assert!(run > 20, "only {run} examples found");
}
