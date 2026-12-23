---
title: Charts
summary: As in Swift Charts, a chart is made of marks (bars, lines, points, sectors) with its axes, legend and selection.
order: 116
---
A `Chart` receives marks. Each mark says where it goes: a category, a number or a date on each axis. Scales, ticks and the legend are computed on their own.

| Mark | Draws |
| --- | --- |
| `BarMark` | a bar; lying down if `y` is a category |
| `LineMark` | a point of a line |
| `AreaMark` | a point of a filled area |
| `PointMark` | a point |
| `RectangleMark` | a cell (heat map) |
| `RuleMarkY`, `RuleMarkX` | a line across the chart (a target, an average) |
| `SectorMark` | a slice of a pie; `.inner_radius(0.6)` makes it a donut |

`.foreground_style_by` colors by series and fills the legend. Bars and areas of the same place stack; `.position_by` puts the bars side by side. `.annotation` writes a text on the mark.

```rust tab
use veka::prelude::*;

fn main() {
    App::new()
        .window("Sales", || {
            let sales = [("May", "Paris", 12.0), ("May", "Lyon", 8.0), ("June", "Paris", 15.0)];
            Chart(
                sales
                    .map(|(month, city, total)| BarMark(month, total).foreground_style_by(city))
                    .into_iter()
                    .chain([RuleMarkY(18.0).annotation("target")]),
            )
            .chart_y_scale(0.0, 30.0)
            .into_element()
            .padding(16)
        })
        .run()
        .unwrap();
}
```

```c tab
#include <veka.h>

VekaElement *sales_chart(void) {
    VekaMark marks[3] = {0};
    marks[0].kind = VEKA_MARK_KIND_BAR;
    marks[0].x_name = "May";
    marks[0].y = 12.0;
    marks[0].series = "Paris";
    marks[1].kind = VEKA_MARK_KIND_BAR;
    marks[1].x_name = "June";
    marks[1].y = 15.0;
    marks[1].series = "Paris";
    marks[2].kind = VEKA_MARK_KIND_RULE_Y;
    marks[2].y = 18.0;
    marks[2].annotation = "target";
    return veka_marks_chart(marks, 3, NULL);
}
```

```vk
view Main {
    @State var month = ""
    Chart(xSelection: $month, min: 0, max: 30) {
        ForEach(["May", "June"]) { m in
            BarMark(x: m, y: 12, series: "Paris")
            BarMark(x: m, y: 8, series: "Lyon")
        }
        RuleMark(y: 25, annotation: "target")
    }
}
```

## Axes and scales

`.chart_x_scale(low, high)` and `.chart_y_scale(low, high)` fix the ends of an axis; `.chart_x_axis(false)`, `.chart_y_axis(false)`, `.chart_grid(false)` and `.chart_legend(false)` hide the rest. Dates (`Date`, `DateTime`, or `"2026-05-01"` in `.vk`) are ticked in hours, days, months or years according to the range.

## Selection

`.chart_x_selection(&state)` (`xSelection: $month` in `.vk`) gives the value under the pointer, highlights its bar and shows the values in a bubble.

## The simple curve

`Chart([16.1, 16.9, 33.0]).area(true)` and `Chart(values: times)` work as before, for a quick curve.
