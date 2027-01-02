---
title: Forms, dates and progress
summary: Form and its label columns, DatePicker, ProgressView, Gauge, Link and the Label styles.
order: 99
---
Veka takes SwiftUI's settings controls: `Form` arranges controls with their titles, `DatePicker` picks a date or a time, `ProgressView` and `Gauge` show progress or a measure, and `Link` opens an address in the browser. Each control has its style, set on a subtree as in SwiftUI.

This example shows a form of print settings.

```rust tab
use veka::prelude::*;

fn settings() -> impl View {
    component(|| {
        let two_sided = State::new(true);
        let copies = State::new(2i64);
        let start = State::new(DateTime::parse("2026-12-12 09:30").expect("a date"));
        VStack![alignment: Alignment::Leading, spacing: 16;
            Form(vec![
                Toggle("Two-sided", two_sided),
                FormSection("Printing", vec![
                    Stepper("Copies", copies, 1..=9),
                    DatePicker("Start", start).into_element(),
                ]),
                LabeledContent("Version", Text("0.40")),
            ]),
            ProgressViewWith(Text("Sending"), Some(0.4), 1.0),
            Link("Online help", "https://github.com/TheMiniBoss/Veka"),
        ]
        .padding(16)
    })
}
```

```vk tab
view Settings {
    @State var twoSided = true
    @State var copies = 2
    @State var start = "2026-12-12 09:30"

    VStack(alignment: .leading, spacing: 16) {
        Form {
            Toggle("Two-sided", isOn: $twoSided)
            Section(header: "Printing") {
                Stepper("Copies", value: $copies, in: 1...9)
                DatePicker("Start", selection: $start)
            }
            LabeledContent("Version", value: "0.40")
        }
        ProgressView("Sending", value: 0.4)
        Link("Online help", destination: "https://github.com/TheMiniBoss/Veka")
    }
    .padding(16)
}
```

```c tab
#include "veka.h"

static VekaState *two_sided, *copies, *start;

static void states(VekaContext *cx, void *user) {
    (void)user;
    VekaDateTime d = {2026, 12, 12, 9, 30, 0};
    two_sided = veka_state_new_bool(cx, true);
    copies = veka_state_new_int(cx, 2);
    start = veka_state_new_date_time(cx, d);
}

static VekaElement *settings(VekaContext *cx, void *user) {
    (void)cx;
    (void)user;
    VekaElement *printing[] = {
        veka_stepper("Copies", copies, 1, 9, 1),
        veka_date_picker("Start", start, VEKA_DATE_PICKER_COMPONENTS_DATE_AND_TIME, NULL, NULL),
    };
    VekaElement *rows[] = {
        veka_toggle("Two-sided", two_sided),
        veka_form_section("Printing", printing, 2),
        veka_labeled_content("Version", veka_text("0.40")),
    };
    VekaElement *views[] = {
        veka_form(rows, 3),
        veka_progress_view("Sending", 0.4, 1.0),
        veka_link("Online help", "https://github.com/TheMiniBoss/Veka"),
    };
    return veka_padding(veka_vstack(16, views, 3), 16);
}

VekaElement *settings_view(void) {
    return veka_view(states, settings, NULL);
}
```

## The size of controls

- Buttons, menus, pickers, steppers, text fields and date fields have the same height, 32 points, so a row of them is even.
- `.control_size(ControlSize::Small)` (`.controlSize(.small)` in `.vk`, `veka_control_size` in C) changes the controls of a subtree: `Mini` (20 points), `Small` (24), `Regular` (32), `Large` (40) and `ExtraLarge` (48). Their padding and their text follow.
- A button that shows only a symbol is a circle, also with `.label_style(LabelStyle::IconOnly)`.

## Form

- With the `Columns` style (the default, like macOS's classic settings), the titles of `Toggle`, `Picker`, `Stepper`, `DatePicker` and `LabeledContent` go in a column of right-aligned labels, and the controls all start at the same place just after. A row without a title (a text, a button) goes in the column of the controls.
- With `.form_style(FormStyle::Grouped)` (`.formStyle(.grouped)` in `.vk`), the rows are arranged in rounded groups, like System Settings: the title on the left, the control on the right, a line between two rows.
- `FormSection("Title", rows)` (in `.vk`, `Section(header: "Title") { … }`) makes a group with its header.
- `LabeledContent("Version", content)` shows a value with its label (`LabeledContent("Version", value: "0.40")` in `.vk`).

## DatePicker

- In Rust, `DatePicker("Start", state)` binds to a `State<DateTime>`, `State<Date>` or `State<Time>`. Veka's date types are in local time, without a time zone. Veka computes the calendar (leap years, day of the week, "one month after January 31").
- `.displayed_components(DatePickerComponents::DATE)` shows only the date, `HOUR_AND_MINUTE` only the time. `.range(start..=end)`, `.from(start)` and `.through(end)` bound the allowed dates.
- The `Field` style (the default) shows one segment per component: a click picks one, the ↑ ↓ arrows (or the small arrows on the right) change it, digits type it, ← → and Tab move to the next segment. The `Graphical` style shows a button with the date, which opens a calendar in a popover. It stays open while days are picked, with a click or the arrows; Page Up and Page Down change the month, and a click beside it, Escape or Return closes it. The first day of the week is the `FirstWeekday` environment value (Monday by default).
- In `.vk`, the state is a text: `"2026-12-12"`, `"14:30"` or `"2026-12-12 14:30"`. The picker shows what the text holds, or what `displayedComponents: .date` says. `from:` and `through:` bound the dates.
- In C, `veka_state_new_date_time` creates a state of type `VekaDateTime`, and `veka_date_picker` binds to it. `veka_date_time_now` gives the local time; a host (Unreal, Unity) can give its own with `veka_set_local_now`.
- With the `chrono` or `jiff` features of `veka-ui`, `From` converts Veka's dates to the types of those libraries and back. The `timezones` feature adds `DateTime::now_in("Europe/Paris")`.

## Progress and gauges

- `ProgressView()` shows a spinning wheel (still when the system asks to reduce motion). `ProgressViewValue(value, total)` and `ProgressViewWith(label, Some(value), total)` show a bar. `.progress_view_style(ProgressViewStyle::Circular)` makes it a ring.
- `Gauge(value, 0.0..=1.0)` shows a measure in a range, and `GaugeWith` gives it its label, its value as text and its bounds. `.gauge_style(GaugeStyle::AccessoryCircular)` makes it an open ring.
- The color comes from `.tint(…)`, otherwise from the theme tokens `ProgressAccent` and `GaugeAccent`.

## Links and labels

- `Link("Help", "https://…")` opens the address in the system's browser. `.on_open_url(|url| …)` around the link decides instead. In C, a host that opens addresses itself gives its function with `veka_set_open_url`.
- In a `.vk`, `openURL("https://…")` opens an address as a step of an action (the closure of a `Button`, `.onTapGesture`…): `Link` is the visible link, `openURL` the step. Only `http`, `https` and `mailto` addresses open.
- `.label_style(LabelStyle::IconOnly)` only shows the icon of the `Label`s of a subtree (`TitleOnly` only the title), as in a toolbar. `LabelWith(title, icon)` takes any two views.

## The cursor of the mouse

- Fields, links, the dividers of an `HSplitView` and the edges of table columns show their own cursor. Elsewhere it is the arrow.
- `.cursor(Cursor::Crosshair)` (`.cursor(.crosshair)` in `.vk`) gives a view another one, unless a view inside asks for its own. While the button is held, the view that was pressed keeps its cursor.
- `.cursor_at(|p| …)` chooses it for each point of a view, such as the handles drawn in a `Canvas`. In C, `veka_cursor_at`.
