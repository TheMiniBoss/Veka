//! Les exemples `.vk` : `cargo run --example vk -- compteur` (ou `colora`, `anima`, `canvas`, `feux`, `verre`, `fusion`, `clavier`, `atelier`, `fenetres`, `editeur_courbes`…).
//!
//! Modifiez le fichier `examples/vk/<nom>.vk` pendant que la fenêtre est ouverte : elle se met
//! à jour à l'enregistrement, sans perdre ses états. Une erreur s'affiche en bandeau rouge.

use veka::prelude::*;

fn main() {
    let nom = std::env::args().nth(1).unwrap_or_else(|| "compteur".into());
    let (vue, taille) = match nom.as_str() {
        "compteur" => ("Compteur", Size::new(480.0, 320.0)),
        "colora" => ("Colora", Size::new(680.0, 520.0)),
        "anima" => ("Anima", Size::new(860.0, 720.0)),
        "feux" => ("Feux", Size::new(640.0, 200.0)),
        "verre" => ("Verre", Size::new(900.0, 560.0)),
        "fusion" => ("Fusion", Size::new(980.0, 600.0)),
        "clavier" => ("Clavier", Size::new(560.0, 360.0)),
        "formulaire" => ("Formulaire", Size::new(420.0, 520.0)),
        "liste" => ("Liste", Size::new(520.0, 640.0)),
        "milliers" => ("Milliers", Size::new(480.0, 640.0)),
        "contacts" => ("Contacts", Size::new(420.0, 640.0)),
        "controles" => ("Controles", Size::new(520.0, 520.0)),
        "atelier" => ("Atelier", Size::new(980.0, 640.0)),
        "fenetres" => ("Fenetres", Size::new(460.0, 260.0)),
        "panneaux" => ("Panneaux", Size::new(980.0, 600.0)),
        "feuilles" => ("Feuilles", Size::new(640.0, 420.0)),
        "images" => ("Images", Size::new(760.0, 360.0)),
        "menus" => ("Menus", Size::new(560.0, 360.0)),
        "overflow" => ("Overflow", Size::new(900.0, 420.0)),
        "fichiers" => ("Fichiers", Size::new(640.0, 560.0)),
        "abstract_waves" => ("AbstractWaves", Size::new(760.0, 565.0)),
        "abstract_waves_custom" => ("AbstractWavesCustom", Size::new(720.0, 600.0)),
        "canvas" => ("Courbe", Size::new(520.0, 520.0)),
        "editeur_courbes" => ("EditeurCourbes", Size::new(900.0, 600.0)),
        "inspecteur" => ("Inspecteur", Size::new(560.0, 640.0)),
        "symboles" => ("Symboles", Size::new(700.0, 660.0)),
        "effets_symboles" => ("EffetsSymboles", Size::new(560.0, 460.0)),
        _ => {
            eprintln!(
                "Veka : exemple inconnu `{nom}` (compteur, colora, anima, feux, verre, fusion, clavier, formulaire, liste, milliers, contacts, controles, atelier, fenetres, panneaux, menus, overflow, feuilles, images, abstract_waves, abstract_waves_custom, canvas, editeur_courbes, inspecteur, symboles, effets_symboles)"
            );
            std::process::exit(2);
        }
    };
    let chemin = format!("{}/examples/vk/{nom}.vk", env!("CARGO_MANIFEST_DIR"));
    let fenetre = Window::new(format!("{vue} (.vk)")).size(taille);
    if let Err(e) = App::new().window_vk_with(fenetre, chemin, vue).run() {
        eprintln!("Veka : {e}");
        std::process::exit(1);
    }
}
