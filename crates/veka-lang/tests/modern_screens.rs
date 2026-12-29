//! The complete screens of the Modern apps guideline, which AIs copy, fit the window of a new project.

use veka_lang::Program;
use veka_ui::prelude::*;

#[test]
fn the_screens_to_copy_fit_the_window_of_a_new_project() {
    let page = include_str!("../../../Docs/guidelines/modern-apps.md").replace("\r\n", "\n");
    let screens: Vec<&str> = page
        .split("```vk\n")
        .skip(1)
        .map(|t| t.split("```").next().unwrap())
        .collect();
    assert_eq!(screens.len(), 3);
    for screen in screens {
        let p = Program::new(screen);
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let mut s = Surface::new(p.view("App"));
        s.resize(Size::new(800.0, 600.0), 1.0);
        for _ in 0..5 {
            s.frame();
        }
        // Every surface and every text is whole in the window.
        let panels = s.rects_of("material");
        assert!(!panels.is_empty());
        for r in panels.into_iter().chain(s.rects_of("Text")) {
            assert!(
                r.origin.x >= 0.0
                    && r.origin.y >= 0.0
                    && r.origin.x + r.size.width <= 800.0
                    && r.origin.y + r.size.height <= 600.0,
                "{r:?} leaves the window: {}",
                screen.lines().next().unwrap()
            );
        }
    }
}
