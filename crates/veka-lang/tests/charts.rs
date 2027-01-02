//! Charts in `.vk`: marks as children of `Chart`.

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

/// A state of text receives the value under the pointer, whatever it is: a category or a number.
#[test]
fn the_value_under_the_pointer_goes_in_a_state() {
    for (x, expected) in [("m", "June"), ("m == \"May\" ? 1 : 2", "2")] {
        let p = Program::with_loader(
            &format!(
                r#"view Main {{
    @State var picked = ""
    VStack {{
        Chart(xSelection: $picked) {{
            ForEach(["May", "June"]) {{ m in LineMark(x: {x}, y: 4) }}
        }}
        Text("<\(picked)>")
    }}
}}"#
            ),
            veka_charts::schema::schema(),
            |_| Err("no files".into()),
        );
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let mut s = Surface::new(p.view("Main"));
        s.resize(Size::new(400.0, 300.0), 1.0);
        let before = s.frame().to_string().matches("glyphs").count();
        let r = s.rects_of("Chart")[0];
        s.handle(veka_ui::InputEvent::PointerMoved {
            position: veka_ui::Point::new(r.max_x() - 2.0, r.center().y),
        });
        s.frame();
        assert!(
            s.texts().contains(&format!("<{expected}>")),
            "{x}: {:?}",
            s.texts()
        );
        // The bubble shows at the selected place.
        assert!(
            s.draw_list().to_string().matches("glyphs").count() > before,
            "{x}"
        );
    }
}
