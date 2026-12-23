---
title: Grids, geometry and layouts
summary: Align columns, put texts on the same baseline, read the size given to a view and write your own layout.
order: 97
---
Veka takes SwiftUI's advanced layout tools: `Grid` aligns cells in columns, stacks align texts on their baseline, `.alignment_guide` moves a view's alignment point, `GeometryReader` builds its content according to the room it receives, and the `Layout` trait lets you write your own container.

This example shows a form in a grid, two texts of different sizes on the same baseline and a bar that takes half of the available width.

```rust tab
use veka::prelude::*;

fn settings() -> impl View {
    let row = |name: &str, value: Element| {
        GridRow(vec![Text(name.to_string()).grid_column_alignment(Alignment::Trailing), value])
    };
    VStack![alignment: Alignment::Leading, spacing: 12;
        GridWith(Alignment2D::LEADING, 12.0, 8.0, vec![
            row("Name", Text("Veka")),
            row("Version", Text("0.38")),
            Divider(),
            row("License", Text("MIT")),
        ]),
        HStack![alignment: Alignment::FirstTextBaseline, spacing: 8;
            Text("Small").font(Font::Caption),
            Text("Big").font(Font::LargeTitle),
        ],
        GeometryReader(|proxy| {
            Capsule().fill(Color::Blue).frame(proxy.size().width / 2.0, 8)
        })
        .frame_height(8),
    ]
    .padding(16)
}
```

```vk tab
view Settings {
    VStack(alignment: .leading, spacing: 12) {
        Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 8) {
            GridRow {
                Text("Name").gridColumnAlignment(.trailing)
                Text("Veka")
            }
            GridRow {
                Text("Version")
                Text("0.38")
            }
            Divider()
            GridRow {
                Text("License")
                Text("MIT")
            }
        }
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text("Small").font(.caption)
            Text("Big").font(.largeTitle)
        }
        GeometryReader { proxy in
            Capsule()
                .fill(.blue)
                .frame(width: proxy.size.width / 2, height: 8)
        }
        .frame(height: 8)
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static VekaElement *bar(const VekaGeometryProxy *proxy, void *user) {
    (void)user;
    VekaSize size = veka_geometry_size(proxy);
    return veka_frame(veka_fill(veka_capsule(), veka_rgb(0.0f, 0.48f, 1.0f)), size.width / 2, 8);
}

static VekaElement *row(const char *name, const char *value) {
    VekaElement *cells[] = {
        veka_grid_column_alignment(veka_text(name), VEKA_ALIGNMENT_TRAILING),
        veka_text(value),
    };
    return veka_grid_row(cells, 2);
}

static VekaElement *settings(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *rows[] = {row("Name", "Veka"), row("Version", "0.38"), row("License", "MIT")};
    VekaElement *texts[] = {
        veka_font(veka_text("Small"), VEKA_FONT_CAPTION),
        veka_font(veka_text("Big"), VEKA_FONT_LARGE_TITLE),
    };
    VekaElement *views[] = {
        veka_grid(VEKA_ALIGNMENT2D_LEADING, 12, 8, rows, 3),
        veka_hstack_vertical(8, VEKA_VERTICAL_ALIGNMENT_FIRST_TEXT_BASELINE, texts, 2),
        veka_frame(veka_geometry_reader(bar, NULL), -1, 8),
    };
    return veka_padding(veka_vstack_aligned(12, VEKA_ALIGNMENT_LEADING, views, 3), 16);
}
```

## Grids

- `Grid` (`GridWith` to choose the alignment and spacing) takes `GridRow`s. Each column takes the width of its widest cell, and each row the height of its tallest cell.
- A view placed directly in the grid, outside a `GridRow`, spans the whole width without sizing the columns: that is the place for a `Divider`.
- `.grid_cell_columns(2)` spreads a cell over two columns, `.grid_column_alignment(.trailing)` aligns its whole column, `.grid_cell_anchor(…)` places the cell differently from the grid, and `.grid_cell_unsized_axes(…)` keeps it from sizing its column or row.
- `GridRow(alignment: .bottom)` aligns the cells of a row vertically. Outside a grid, a `GridRow` behaves like an `HStack`.

## Baselines and alignment guides

- `HStack(alignment: .firstTextBaseline)` puts the first line of text of each view on the same line, whatever the font size. `.lastTextBaseline` does the same with the last line. In C, `veka_hstack_vertical` picks this alignment.
- `.horizontal_alignment_guide(Alignment::Leading, |d| d.width / 4.0)` moves the point by which a view is aligned in its stack. The function receives the view's dimensions and its baselines. In `.vk`, `.alignmentGuide(.leading, value: 20)` gives a fixed value. In C, `veka_horizontal_alignment_guide` and `veka_vertical_alignment_guide` take a function.

## Read the geometry

`GeometryReader` takes all the proposed room and builds its content during layout, with a `GeometryProxy`: `proxy.size()` gives its size, and `proxy.frame(space)` its frame in the window (`Global`), in its own space (`Local`) or in a view marked with `.coordinate_space("name")`. In `.vk`, the proxy gives `proxy.size.width`, `proxy.frame.minX` or `proxy.named.name.minY`. In C, these are `veka_geometry_size` and `veka_geometry_frame`.

## Write your own layout

The `Layout` trait has two methods, as in SwiftUI: `size_that_fits` measures the subviews and gives the size of the container, and `place_subviews` places each subview. A cache keeps the measurements between calls, and `.layout_value::<K>(…)` lets a view give a value to its layout. `AnyLayout` picks the layout at run time: switching from an `HStack` to a `VStack` keeps the subviews and their state, and animates them to their new place. In C, `veka_custom_layout` takes two functions, and `veka_any_layout` picks the kind of stack.
