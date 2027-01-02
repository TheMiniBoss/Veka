//! `List` (step 11): 100,000 contacts sorted by letter, a search, the selection (click, ↑↓, Shift, ⌘ or Ctrl)
//! and Delete to remove. Only the rows near the view are built. `cargo run --example contacts` (same drawing
//! as `vk/contacts.vk`, tested).

use std::collections::HashSet;

use veka::prelude::*;

/// 100 last names × 100 first names × 10 towns: the contact `i` has the last name `i / 1000`, the first name
/// `i / 10 % 100` and the town `i % 10`. Last names and first names are in alphabetical order.
pub const NOMS: [&str; 100] = [
    "Adam",
    "Aubert",
    "Bailly",
    "Barbier",
    "Baron",
    "Bernard",
    "Bertin",
    "Blanc",
    "Bonnet",
    "Boucher",
    "Bourgeois",
    "Boyer",
    "Brun",
    "Caron",
    "Carpentier",
    "Chevalier",
    "Clément",
    "Colin",
    "Collet",
    "Cordier",
    "Dubois",
    "Dufour",
    "Dumas",
    "Dupont",
    "Durand",
    "Fabre",
    "Faure",
    "Fleury",
    "Fontaine",
    "Fournier",
    "François",
    "Garnier",
    "Gauthier",
    "Gérard",
    "Girard",
    "Guérin",
    "Guillaume",
    "Hamon",
    "Henry",
    "Hoarau",
    "Hubert",
    "Huet",
    "Ibanez",
    "Jacob",
    "Joly",
    "Julien",
    "Klein",
    "Lacroix",
    "Lambert",
    "Laurent",
    "Leblanc",
    "Leclerc",
    "Lefèvre",
    "Legrand",
    "Lemaire",
    "Leroy",
    "Lucas",
    "Marchand",
    "Martin",
    "Masson",
    "Mathieu",
    "Mercier",
    "Meyer",
    "Michel",
    "Moreau",
    "Morel",
    "Muller",
    "Nicolas",
    "Noël",
    "Olivier",
    "Paris",
    "Perrin",
    "Petit",
    "Picard",
    "Pierre",
    "Quentin",
    "Renard",
    "Renaud",
    "Rey",
    "Richard",
    "Robert",
    "Robin",
    "Roche",
    "Roger",
    "Rolland",
    "Rousseau",
    "Roussel",
    "Roux",
    "Roy",
    "Schmitt",
    "Simon",
    "Thomas",
    "Uzan",
    "Vasseur",
    "Vidal",
    "Vincent",
    "Weber",
    "Xavier",
    "Yildiz",
    "Zimmermann",
];
pub const PRENOMS: [&str; 100] = [
    "Adèle",
    "Agathe",
    "Alice",
    "Ambre",
    "Amélie",
    "Anna",
    "Antoine",
    "Arthur",
    "Axel",
    "Baptiste",
    "Basile",
    "Bastien",
    "Benjamin",
    "Camille",
    "Capucine",
    "Céline",
    "Charles",
    "Chloé",
    "Clara",
    "Clément",
    "Damien",
    "Daniel",
    "David",
    "Diane",
    "Élise",
    "Élodie",
    "Elsa",
    "Emma",
    "Enzo",
    "Étienne",
    "Eva",
    "Fanny",
    "Félix",
    "Florence",
    "Gabriel",
    "Gaspard",
    "Hélène",
    "Hugo",
    "Inès",
    "Isaac",
    "Jade",
    "Jeanne",
    "Jules",
    "Julia",
    "Juliette",
    "Justine",
    "Léa",
    "Léna",
    "Léo",
    "Léon",
    "Lina",
    "Lise",
    "Lou",
    "Louis",
    "Louise",
    "Luc",
    "Lucas",
    "Lucie",
    "Manon",
    "Marc",
    "Margaux",
    "Margot",
    "Marie",
    "Martin",
    "Mathis",
    "Maxime",
    "Mia",
    "Mila",
    "Nathan",
    "Nina",
    "Noah",
    "Noé",
    "Noémie",
    "Nora",
    "Olivia",
    "Oscar",
    "Paul",
    "Pauline",
    "Pierre",
    "Quentin",
    "Raphaël",
    "Romain",
    "Romane",
    "Rose",
    "Sacha",
    "Salomé",
    "Samuel",
    "Sarah",
    "Simon",
    "Sofia",
    "Thomas",
    "Timéo",
    "Timothée",
    "Tom",
    "Valentin",
    "Victoire",
    "Victor",
    "Yanis",
    "Yasmine",
    "Zoé",
];
pub const VILLES: [&str; 10] = [
    "Bordeaux",
    "Brest",
    "Lille",
    "Lyon",
    "Marseille",
    "Nantes",
    "Nice",
    "Paris",
    "Rennes",
    "Toulouse",
];
const LETTRES: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn contact(i: i64) -> Element {
    let i = i as usize;
    VStack![alignment: Alignment::Leading, spacing: 2;
        Text(format!("{} {}", PRENOMS[i / 10 % 100], NOMS[i / 1000])),
        Text(VILLES[i % 10]).font(Font::Caption),
    ]
    .id(i as i64)
}

/// The contacts with the last name `n` that remain.
fn lignes(n: usize, effaces: &HashSet<i64>) -> Vec<i64> {
    let base = (n * 1000) as i64;
    (base..base + 1000).filter(|i| !effaces.contains(i)).collect()
}

pub fn vue() -> impl View {
    let recherche = State::new(String::new());
    let choix = State::new(HashSet::<Key>::new());
    let effaces = State::new(HashSet::<i64>::new());
    let q = recherche.get().to_lowercase();
    let shown: Vec<usize> = (0..NOMS.len())
        .filter(|&n| NOMS[n].to_lowercase().contains(&q))
        .collect();
    let partis = effaces.get();
    let total = shown.len() * 1000
        - partis
            .iter()
            .filter(|&&e| shown.contains(&((e / 1000) as usize)))
            .count();
    let sections: Vec<Section> = LETTRES
        .chars()
        .filter(|l| shown.iter().any(|&n| NOMS[n].starts_with(*l)))
        .map(|l| {
            let rows = shown
                .iter()
                .filter(|&&n| NOMS[n].starts_with(l))
                .map(|&n| ForEach(lignes(n, &partis), |&i| contact(i)))
                .collect();
            Section(l.to_string(), rows)
        })
        .collect();
    VStack![spacing: 12;
        Text("Contacts").font(Font::Title),
        TextField("Rechercher un nom", recherche),
        List![selection: choix; sections]
            .on_delete(move |ids| {
                effaces.update(|e| e.extend(ids.iter().filter_map(|k| match k {
                    Key::Int(i) => Some(*i),
                    Key::Str(_) => None,
                })))
            }),
        Text(format!("{total} contacts, {} choisis", choix.get().len())).font(Font::Caption),
    ]
    .padding(24)
}

#[allow(dead_code)]
fn main() {
    let fenetre = Window::new("Contacts").size(Size::new(420.0, 640.0));
    if let Err(e) = App::new().window_with(fenetre, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
