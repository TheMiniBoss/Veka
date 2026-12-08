//! Un inspecteur d'objet (étape 14) : un menu avec sections, sous-menu et raccourcis ; un clic droit pour
//! copier ou coller le nom ; la couleur avec ses composantes dans la ligne ; un raccourci à enregistrer ;
//! la courbe des images avec l'infobulle du point survolé ; un objet à glisser sur une pièce, avec
//! l'étiquette du dépôt près du curseur. `cargo run --example inspecteur` (même dessin que
//! `vk/inspecteur.vk`, testé).

use veka::prelude::*;

const IMAGES: [f32; 8] = [16.4, 16.9, 17.1, 33.2, 16.6, 16.8, 18.0, 16.5];

pub fn vue() -> impl View {
    let nom = State::new("Lampe".to_string());
    let couleur = State::new(Color::rgb(1.0, 0.8, 0.3));
    let raccourci = State::new(Some((KeyEquivalent::Character('l'), Modifiers::CONTROL)));
    let survol = State::new(None::<usize>);
    let attache = State::new("Rien d'attaché".to_string());
    let dernier = State::new("Aucune action".to_string());
    let grille = State::new(true);

    let menu = Menu(
        "Objet",
        vec![
            Section![
                "Créer";
                Button("Lampe", move || nom.set("Lampe".into())),
                Button("Caméra", move || nom.set("Caméra".into())),
            ]
            .into_element(),
            Menu(
                "Couleur",
                vec![
                    Button("Rouge", move || couleur.set(Color::rgb(1.0, 0.25, 0.2))),
                    Button("Bleu", move || couleur.set(Color::rgb(0.2, 0.45, 1.0))),
                ],
            ),
            Toggle("Grille", grille),
            Divider(),
            Button("Dupliquer", move || {
                dernier.set(format!("Dupliquer {}", nom.get()))
            })
            .keyboard_shortcut(KeyEquivalent::Character('d'), Modifiers::COMMAND),
        ],
    );
    let champ = TextField("Nom", nom).context_menu(vec![
        Button("Copier le nom", move || veka::ui::set_clipboard_text(&nom.get())),
        Button("Coller le nom", move || {
            nom.set(veka::ui::clipboard_text().unwrap_or_default())
        }),
    ]);
    let courbe = Chart(IMAGES)
        .rule(16.7, Token::Green)
        .area(true)
        .grid(if grille.get() { 4 } else { 0 })
        .x_selection(survol)
        .into_element()
        .frame_height(90);
    let aide = match survol.get() {
        Some(i) => format!("Image {i}"),
        None => "Survolez la courbe".into(),
    };
    let objet = Text(nom.get())
        .padding(10)
        .background_shape(Token::Fill, Shape::Capsule)
        .draggable(Payload::new("objet", nom.get()));
    let piece = Text("Pièce")
        .frame(110, 44)
        .background(Token::Fill)
        .drop_destination(&["objet"], move |items, _| {
            let n = items[0].as_text().unwrap_or_default().to_string();
            attache.set(format!("{n} attaché à Pièce"));
        })
        .drop_hint(|items, _| {
            let n = items[0].as_text().unwrap_or_default();
            Some(DropHint::Label(format!("Attacher {n} à Pièce")))
        });
    let verrou = Text("Verrouillé")
        .frame(110, 44)
        .background(Token::Fill)
        .drop_destination(&["objet"], move |_, _| attache.set("?".into()))
        .drop_hint(|_, _| Some(DropHint::Refused("Ce groupe est verrouillé".into())));

    VStack![alignment: Alignment::Leading, spacing: 12;
        HStack![menu, Spacer(), Text(dernier.get()).font(Font::Footnote)],
        champ,
        ColorPicker("Couleur", couleur).inline_components(true),
        HStack![Text("Raccourci"), Spacer(), ShortcutRecorder(raccourci)],
        courbe,
        Text(aide).font(Font::Footnote),
        HStack![spacing: 16; objet, piece, verrou],
        Text(attache.get()),
    ]
    .padding(20)
}

#[allow(dead_code)]
fn main() {
    let fenetre = Window::new("Inspecteur").size(Size::new(560.0, 640.0));
    if let Err(e) = App::new().window_with(fenetre, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
