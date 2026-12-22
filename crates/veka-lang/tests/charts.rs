//! Charts in `.vk`: marks as children of `Chart`, and the simple `Chart(values:)` still.

use veka_lang::Program;
use veka_ui::{Size, Surface};

fn frame(source: &str) -> (String, usize) {
    let p = Program::with_loader(source, veka_charts::schema::schema(), |_| Err("no files".into()));
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Main"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    let drawn = s.frame().to_string();
    let paths = drawn.lines().filter(|l| l.contains("path n=")).count();
    (drawn, paths)
}

#[test]
fn marks_made_by_a_loop_draw_in_their_chart() {
    let (drawn, paths) = frame(
        r#"view Main {
    @State var picked = "June"
    Chart(xSelection: $picked) {
        ForEach(["May", "June"]) { m in BarMark(x: m, y: 4, series: "Paris") }
        RuleMark(y: 3, annotation: "goal")
    }
}"#,
    );
    assert!(paths >= 3, "{drawn}");
    let (drawn, paths) = frame(
        r#"view Main {
    Chart {
        SectorMark(angle: 3, series: "a", innerRadius: 0.6)
        SectorMark(angle: 1, series: "b", innerRadius: 0.6)
    }
}"#,
    );
    assert!(paths >= 2, "{drawn}");
}

#[test]
fn the_simple_curve_is_unchanged() {
    let (drawn, paths) = frame(r#"view Main { Chart(values: [1, 5, 2], rule: 3) }"#);
    assert!(paths >= 1, "{drawn}");
}
