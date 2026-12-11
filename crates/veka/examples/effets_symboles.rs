//! The effects of symbols, as `.symbolEffect(…)` of SwiftUI: each one once on "Play", or again and
//! again while "Active" is on, at the chosen speed; and the replace transitions.
//! `cargo run --example effets_symboles`

use veka::prelude::*;

/// A symbol and the name of its effect, as SwiftUI writes it.
const EFFECTS: &[(&str, &str)] = &[
    ("bell", "bounce"),
    ("bell", "bounce.down.wholeSymbol"),
    ("heart.fill", "pulse"),
    ("wifi", "variableColor.iterative"),
    ("wifi", "variableColor.cumulative.reversing"),
    ("speaker.wave.3", "variableColor.iterative.hideInactiveLayers"),
    ("magnifyingglass", "scale.up"),
    ("star.fill", "appear"),
    ("star.fill", "disappear"),
    ("bell", "wiggle"),
    ("phone", "wiggle.clockwise"),
    ("arrow.clockwise", "rotate"),
    ("propeller", "rotate.byLayer"),
    ("windmill", "rotate.byLayer"),
    ("heart", "breathe"),
    ("person.2", "breathe.pulse"),
    ("signature", "drawOn"),
    ("pencil", "drawOff"),
    ("square.and.pencil", "drawOn.individually"),
    ("gearshape", "rotate.counterClockwise"),
];

const REPLACES: &[(&str, ReplaceEffect)] = &[
    ("replace.downUp", ReplaceEffect::DownUp),
    ("replace.upUp", ReplaceEffect::UpUp),
    ("replace.offUp", ReplaceEffect::OffUp),
    ("replace.magic", ReplaceEffect::Magic),
];

fn tile(symbol: Element, title: &str) -> Element {
    VStack![spacing: 8;
        symbol.font(Font::LargeTitle).frame(56, 56),
        Text(title.to_string())
            .font(Font::Caption2)
            .foreground(Token::Foreground.secondary()),
    ]
    .frame(150, 96)
}

pub fn vue() -> impl View {
    let plays = State::new(0u32);
    let active = State::new(false);
    let speed = State::new(1.0f64);
    let slashed = State::new(false);
    let options = SymbolEffectOptions::default().speed(speed.get() as f32);
    let trigger = if active.get() {
        EffectTrigger::Active(true)
    } else {
        // Hidden or bigger only while active: the state effects play on, then off, on "Play".
        EffectTrigger::Value(plays.get() as u64)
    };
    let effects: Vec<Element> = EFFECTS
        .iter()
        .map(|(name, effect)| {
            let e = SymbolEffect::from_name(effect).expect("an effect");
            tile(
                SystemImage(*name).symbol_effect_spec(EffectSpec {
                    effect: e,
                    options,
                    trigger,
                }),
                effect,
            )
        })
        .collect();
    let replaces: Vec<Element> = REPLACES
        .iter()
        .map(|(title, style)| {
            let name = if slashed.get() { "bell.slash" } else { "bell" };
            tile(SystemImage(name).content_transition_symbol(*style), title)
        })
        .collect();
    VStack![spacing: 14;
        HStack![spacing: 14;
            Button("Play", move || plays.set(plays.get() + 1)).disabled(active.get()),
            Toggle("Active", active),
            Text(format!("Speed {:.1}×", speed.get())),
            Slider(speed, 0.25..=3.0).frame_width(180),
            Spacer(),
        ],
        // Five per row, in plain stacks: each tile follows the buttons at once.
        stack(
            Axis::Vertical,
            Some(4.0),
            effects
                .chunks(5)
                .map(|row| stack(Axis::Horizontal, Some(0.0), row.to_vec()))
                .collect(),
        )
        .symbol_rendering_mode(SymbolRenderingMode::Hierarchical)
            .foreground(Color::Blue),
        Divider(),
        HStack![spacing: 14;
            Text("Replace").font(Font::Headline),
            Button("Swap", move || slashed.set(!slashed.get())),
            Spacer(),
        ],
        stack(Axis::Horizontal, Some(0.0), replaces).foreground(Color::Orange),
        Spacer(),
    ]
    .padding(20)
}

fn main() {
    let window = Window::new("Symbol effects").size(Size::new(900.0, 720.0));
    if let Err(e) = App::new().window_with(window, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
