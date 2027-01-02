//! Scales, stacking, and what a chart draws.

use veka_charts::*;
use veka_ui::{Date, Size, Surface};

fn frame(chart: ChartView) -> String {
    let chart = std::cell::RefCell::new(Some(chart));
    let mut s = Surface::new(veka_ui::component(move || {
        use veka_ui::View;
        chart.borrow().clone().expect("chart").into_element()
    }));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame().to_string()
}

#[test]
fn numbers_are_widened_to_round_graduations() {
    let values = [Value::Number(3.0), Value::Number(47.0)];
    let scale = Scale::fit(values.iter(), true, None);
    assert_eq!(scale, Scale::Linear { low: 0.0, high: 50.0 });
    let labels: Vec<String> = scale
        .ticks(5, &veka_ui::Locale::new("en-US"))
        .into_iter()
        .map(|t| t.1)
        .collect();
    assert_eq!(labels, ["0", "10", "20", "30", "40", "50"]);
}

#[test]
fn dates_are_graduated_in_months() {
    let day = |m| Value::from(Date::new(2026, m, 1).unwrap());
    let values = [day(1), day(6)];
    let scale = Scale::fit(values.iter(), false, None);
    let labels: Vec<String> = scale
        .ticks(10, &veka_ui::Locale::new("en-US"))
        .into_iter()
        .map(|t| t.1)
        .collect();
    assert_eq!(labels, ["2026", "Feb", "Mar", "Apr", "May", "Jun"]);
}

#[test]
fn bars_of_one_place_are_stacked_unless_grouped() {
    let bars = |grouped: bool| {
        [("a", 2.0), ("b", 3.0)].map(|(series, v)| {
            let m = BarMark("May", v);
            if grouped {
                m.position_by(series)
            } else {
                m.foreground_style_by(series)
            }
        })
    };
    let stacked = Plot::new(&bars(false), None, None);
    assert_eq!(stacked.placed[1].base, stacked.placed[0].top);
    assert_eq!(stacked.placed[1].top, 1.0);
    let side = Plot::new(&bars(true), None, None);
    assert_eq!(side.placed[1].base, 0.0);
    assert_eq!((side.placed[1].slot, side.placed[0].slot), ((1, 2), (0, 2)));
}

#[test]
fn a_category_on_y_lays_the_bars_down() {
    let plot = Plot::new(&[BarMark(4.0, "Paris"), BarMark(-2.0, "Lyon")], None, None);
    assert!(plot.horizontal);
    let Scale::Linear { low, high } = plot.dependent else {
        panic!("numbers");
    };
    assert!(low <= -2.0 && high >= 4.0);
}

#[test]
fn the_chart_draws_its_axes_legend_and_marks() {
    let drawn = frame(Chart([
        LineMark("May", 2.0).foreground_style_by("Paris"),
        LineMark("June", 5.0).foreground_style_by("Paris"),
        PointMark("June", 5.0),
        RuleMarkY(4.0).annotation("goal"),
    ]));
    for command in ["path", "glyphs"] {
        assert!(drawn.contains(command), "{command}: {drawn}");
    }
    let pie = frame(Chart([
        SectorMark(3.0).foreground_style_by("a"),
        SectorMark(1.0).foreground_style_by("b").inner_radius(0.6),
    ]));
    assert!(pie.contains("path"), "{pie}");
}

#[test]
fn empty_and_broken_data_draw_without_panicking() {
    frame(Chart(Vec::<Mark>::new()));
    frame(Chart([BarMark(f64::NAN, f64::INFINITY), LineMark("a", f64::NAN)]));
    frame(Chart([SectorMark(0.0)]));
}

#[test]
fn the_description_names_the_series_and_their_values() {
    let chart = Chart([BarMark("May", 2.0).foreground_style_by("Paris")]);
    assert_eq!(chart.description(), "Chart. Paris: May 2");
}

#[test]
fn the_selection_shows_the_values_of_its_place() {
    let selection = veka_ui::views::Bind::new(|| Some(Value::from("May")), |_| {});
    let drawn = frame(Chart([BarMark("May", 2.5)]).chart_x_selection(selection));
    let plain = frame(Chart([BarMark("May", 2.5)]));
    assert!(drawn.len() > plain.len());
}

#[test]
fn a_missing_value_cuts_the_line() {
    let line = |middle: f64| {
        let values = [1.0, 2.0, middle, 3.0, 4.0];
        let marks = values.iter().enumerate().map(|(i, v)| LineMark(i as i64, *v));
        let drawn = frame(Chart(marks).chart_grid(false));
        drawn.matches("stroke path").count()
    };
    assert_eq!(line(f64::NAN), line(2.5) + 1);
}
