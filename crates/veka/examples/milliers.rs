//! Listes longues (étape 11) : 100 000 lignes de hauteurs différentes dans une `LazyVStack`. Seules les
//! lignes proches de la vue sont construites. `cargo run --example milliers` (même dessin que
//! `vk/milliers.vk`, testé).

use veka::prelude::*;

const LIGNES: usize = 100_000;

fn ligne(i: usize) -> Element {
    // Une ligne sur trois a une deuxième ligne de texte : les hauteurs varient.
    let titre = Text(format!("Ligne {i}"));
    let contenu = if i.is_multiple_of(3) {
        VStack![alignment: Alignment::Leading, spacing: 2;
            titre,
            Text("Une ligne plus haute").font(Font::Caption),
        ]
    } else {
        VStack![alignment: Alignment::Leading, spacing: 2; titre]
    };
    HStack![spacing: 12;
        Circle().fill(Token::Blue).frame(20, 20),
        contenu,
        Spacer(),
    ]
    .padding_hv(16, 8)
    .id(i as i64)
}

pub fn vue() -> impl View {
    ScrollViewReader(|proxy| {
        VStack![spacing: 12;
            Text("100 000 lignes").font(Font::Title),
            HStack![spacing: 12;
                Button("Haut", move || {
                    with_animation(Animation::smooth(), || proxy.scroll_to(0, Some(UnitPoint::TOP)))
                }),
                Button("Ligne 50 000", move || proxy.scroll_to(50_000, Some(UnitPoint::TOP))),
                Button("Bas", move || {
                    with_animation(Animation::smooth(), || proxy.scroll_to(LIGNES as i64 - 1, Some(UnitPoint::BOTTOM)))
                }),
            ],
            ScrollView![LazyVStack![spacing: 0; ForEach(0..LIGNES, |&i| ligne(i))]],
            Text("Seules les lignes proches de la vue existent").font(Font::Caption),
        ]
        .padding(24)
    })
}

#[allow(dead_code)]
fn main() {
    let fenetre = Window::new("Milliers").size(Size::new(480.0, 640.0));
    if let Err(e) = App::new().window_with(fenetre, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
