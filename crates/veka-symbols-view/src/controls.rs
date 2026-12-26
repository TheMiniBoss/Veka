//! The rows of a tool's panel, shared by Symbols and Icon Creator: a number with its slider and its exact
//! value, a menu with its name, and the button that shows the settings used less often. Their words are
//! translated by the page that shows them.

use std::ops::RangeInclusive;

use veka::prelude::*;

/// The width of the field of a value: "198.4" shows whole.
pub const FIELD: f32 = 76.0;

/// A number: a slider to try it, and a field for its exact value, `scale` times as large (100 for a percentage)
/// and followed by `unit`. The field takes more than the slider shows, within `range` times `scale`.
pub fn number_row(
    label: &str,
    unit: &'static str,
    scale: f64,
    bind: Bind<f64>,
    range: RangeInclusive<f64>,
) -> Element {
    let label = label.to_string();
    let name = label.clone();
    component(move || {
        // What is being typed, with the value it gave: anything else that changes the value replaces it.
        let typed: State<Option<(String, f64)>> = State::new(None);
        let written = move |v: f64| {
            let t = format!("{:.1}", v * scale);
            t.strip_suffix(".0").map_or(t.clone(), ToString::to_string)
        };
        let (value, to, range) = (bind.clone(), bind.clone(), range.clone());
        let text = Bind::new(
            move || {
                let now = (value.get)();
                typed
                    .get()
                    .filter(|(_, at)| *at == now)
                    .map_or_else(|| written(now), |(t, _)| t)
            },
            {
                let range = range.clone();
                move |t: String| {
                    if let Ok(v) = t.trim().replace(',', ".").parse::<f64>()
                        && v.is_finite()
                    {
                        (to.set)((v / scale).clamp(*range.start(), *range.end()));
                    }
                    typed.set(Some((t, (to.get)())));
                }
            },
        );
        VStack![alignment: Alignment::Leading, spacing: Spacing::Xxs;
            HStack![spacing: Spacing::Xs;
                Text(label.clone()),
                Spacer(),
                TextField("", text).accessibility_label(label.clone()).frame_width(FIELD),
                Text(unit).foreground(Token::Foreground.secondary()).frame_width(16),
            ],
            Slider(bind.clone(), range).accessibility_label(label.clone()),
        ]
        .into_element()
    })
    .id(name)
}

/// The button that shows the settings used less often.
pub fn more_button(more: State<bool>) -> Element {
    let open = more.get();
    ButtonWith(
        Label(
            "More options",
            if open { "chevron.down" } else { "chevron.right" },
        ),
        move || with_animation(Animation::snappy(), || more.set(!more.get())),
    )
    .button_style(ButtonStyle::Plain)
}

/// A label and the menu that chooses its value.
pub fn menu_row<T: Clone + PartialEq + std::hash::Hash + 'static>(
    label: &str,
    bind: Bind<T>,
    options: Vec<(T, &'static str)>,
) -> Element {
    let picker = move || {
        Picker("", bind.clone(), options.clone())
            .picker_style(PickerStyle::Menu)
            .fixed_size()
            .accessibility_label(label.to_string())
    };
    // The name goes above a menu too wide for its row (in French), which would push past the panel's margins.
    ViewThatFits(
        Axis::Horizontal,
        vec![
            HStack![Text(label.to_string()), Spacer(), picker()].into_element(),
            VStack![alignment: Alignment::Leading, spacing: Spacing::Xxs; Text(label.to_string()), picker()]
                .into_element(),
        ],
    )
    .into_element()
}
