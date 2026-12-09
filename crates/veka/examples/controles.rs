//! Les contrôles : `Toggle`, `Slider`, `Stepper`, `Picker` (segmenté et en menu) et `Divider`, qui règlent
//! une forme en direct, et les trois styles de bouton. `cargo run --example controles` (même dessin que `vk/controles.vk`, testé).

use veka::prelude::*;

pub fn vue() -> impl View {
    let visible = State::new(true);
    let taille = State::new(60.0f64);
    let nombre = State::new(3i64);
    let forme = State::new(0i64);
    let couleur = State::new("Bleu".to_string());
    let teinte = match couleur.get().as_str() {
        "Vert" => Token::Green,
        "Orange" => Token::Orange,
        _ => Token::Blue,
    };
    let t = taille.get() as f32;
    let une = move || match forme.get() {
        1 => RoundedRectangle(8).fill(teinte.clone()).frame(t, t),
        2 => Capsule().fill(teinte.clone()).frame(t * 1.4, t),
        _ => Circle().fill(teinte.clone()).frame(t, t),
    };
    let formes: Vec<Element> = if visible.get() {
        (0..nombre.get()).map(|_| une()).collect()
    } else {
        Vec::new()
    };
    VStack![spacing: 12;
        Text("Contrôles").font(Font::Title),
        Toggle("Afficher les formes", visible),
        HStack![spacing: 12; Text("Taille"), Slider(taille, 20.0..=80.0).step(5.0)],
        Stepper(format!("Nombre : {}", nombre.get()), nombre, 1..=4),
        Picker("Forme", forme, [(0, "Cercle"), (1, "Carré"), (2, "Capsule")]),
        Picker("Couleur", couleur, ["Bleu", "Vert", "Orange"].map(|c| (c.to_string(), c))).picker_style(PickerStyle::Menu),
        HStack![spacing: 12;
            Button("Réinitialiser", move || {
                taille.set(60.0);
                nombre.set(3);
            }),
            Button("Enregistrer", || {}).button_style(ButtonStyle::Prominent),
            Button("Aide", || {}).button_style(ButtonStyle::Plain),
        ],
        Divider(),
        stack(Axis::Horizontal, Some(8.0), formes).frame_height(110),
        Spacer(),
    ]
    .padding(24)
}

#[allow(dead_code)]
fn main() {
    let fenetre = Window::new("Contrôles").size(Size::new(520.0, 520.0));
    if let Err(e) = App::new().window_with(fenetre, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
