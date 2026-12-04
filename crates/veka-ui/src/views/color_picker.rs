//! `ColorPicker`, avec le nom de SwiftUI : un libellé et la pastille de la couleur ; un clic ouvre une bulle
//! avec des couleurs toutes faites et les curseurs rouge, vert, bleu (et opacité).
//!
//! ```
//! # use veka_ui::prelude::*;
//! # fn vue() -> impl View {
//! component(|| {
//!     let fond = State::new(Color::rgb(0.2, 0.5, 1.0));
//!     ColorPicker("Fond", fond)
//! })
//! # }
//! ```

use veka_colora::Token;
use veka_foundation::Color;

use crate::element::{Element, View, component};
use crate::env::Font;
use crate::layout::Axis;
use crate::state::State;
use crate::views::{Bind, Divider, RoundedRectangle, Slider, Spacer, Text, stack};

/// Les couleurs toutes faites, rangées sur deux lignes de six.
const PRESETS: [Color; 12] = [
    Color::rgb(1.0, 0.23, 0.19),
    Color::rgb(1.0, 0.58, 0.0),
    Color::rgb(1.0, 0.8, 0.0),
    Color::rgb(0.2, 0.78, 0.35),
    Color::rgb(0.0, 0.78, 0.75),
    Color::rgb(0.0, 0.48, 1.0),
    Color::rgb(0.35, 0.34, 0.84),
    Color::rgb(0.69, 0.32, 0.87),
    Color::rgb(1.0, 0.18, 0.33),
    Color::rgb(0.6, 0.4, 0.2),
    Color::rgb(0.56, 0.56, 0.58),
    Color::rgb(0.0, 0.0, 0.0),
];

/// Un sélecteur de couleur, comme `ColorPicker` de SwiftUI : `ColorPicker("Fond", fond)`.
/// `.supports_opacity(false)` enlève le curseur d'opacité.
#[allow(non_snake_case)]
pub fn ColorPicker(title: impl Into<String>, selection: impl Into<Bind<Color>>) -> ColorPickerView {
    ColorPickerView {
        title: title.into(),
        selection: selection.into(),
        opacity: true,
    }
}

/// Un `ColorPicker` en cours d'écriture.
#[derive(Clone)]
pub struct ColorPickerView {
    title: String,
    selection: Bind<Color>,
    opacity: bool,
}

impl ColorPickerView {
    /// Avec (par défaut) ou sans curseur d'opacité.
    pub fn supports_opacity(mut self, yes: bool) -> Self {
        self.opacity = yes;
        self
    }
}

fn channel(sel: &Bind<Color>, name: &str, get: fn(Color) -> f32, set: fn(&mut Color, f32)) -> Element {
    let (g, s, now) = (sel.get.clone(), sel.set.clone(), sel.get.clone());
    let value = Bind::new(
        move || f64::from(get(g())) * 255.0,
        move |v: f64| {
            // `s` écrit toute la couleur : on repart de la couleur d'à présent.
            let mut c = now();
            set(&mut c, (v / 255.0).clamp(0.0, 1.0) as f32);
            s(c);
        },
    );
    stack(
        Axis::Horizontal,
        Some(8.0),
        vec![
            Text(name.to_owned()).font(Font::Footnote).frame_width(14),
            Slider(value, 0.0..=255.0),
        ],
    )
}

/// `#RRGGBB`.
pub fn hex(c: Color) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
}

impl View for ColorPickerView {
    fn into_element(self) -> Element {
        let ColorPickerView {
            title,
            selection,
            opacity,
        } = self;
        component(move || {
            let open = State::new(false);
            let color = (selection.get)();
            let swatch = stack(
                Axis::Depth,
                None,
                vec![
                    RoundedRectangle(5).fill(color),
                    RoundedRectangle(5).stroke(Token::Separator, 1),
                ],
            )
            .frame(30, 18);
            let header = stack(
                Axis::Horizontal,
                Some(8.0),
                vec![Text(title.clone()), Spacer(), swatch],
            )
            .on_tap(move || open.set(!open.get()));
            let mut rows = Vec::new();
            for line in PRESETS.chunks(6) {
                let cells = line
                    .iter()
                    .map(|&p| {
                        let set = selection.set.clone();
                        let keep = (selection.get)().a;
                        RoundedRectangle(5)
                            .fill(p)
                            .frame(24, 24)
                            .on_tap(move || set(p.with_alpha(keep)))
                    })
                    .collect();
                rows.push(stack(Axis::Horizontal, Some(6.0), cells));
            }
            rows.push(Divider());
            rows.push(channel(&selection, "R", |c| c.r, |c, v| c.r = v));
            rows.push(channel(&selection, "V", |c| c.g, |c, v| c.g = v));
            rows.push(channel(&selection, "B", |c| c.b, |c, v| c.b = v));
            if opacity {
                rows.push(channel(&selection, "A", |c| c.a, |c, v| c.a = v));
            }
            rows.push(Text(hex(color)).font(Font::Footnote));
            let panel = stack(Axis::Vertical, Some(8.0), rows).frame_width(220);
            header.popover(open, panel)
        })
    }
}
