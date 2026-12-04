//! Le hub (`apps/hub/hub.vk`, écrit uniquement en `.vk`) : il se charge sans erreur, chaque fiche se dessine
//! sans erreur avec son aperçu, la recherche filtre la barre latérale, et un clic ouvre une fiche.

use veka::lang::{Program, Val};
use veka::prelude::*;
use veka::ui::{InputEvent, PointerButton};

fn dossier() -> String {
    format!("{}/../../apps/hub", env!("CARGO_MANIFEST_DIR"))
}

fn hub() -> Program {
    let dir = dossier();
    let src = std::fs::read_to_string(format!("{dir}/hub.vk")).unwrap();
    let p = Program::with_loader(&src, veka::ui::schema::Schema::builtin(), move |f| {
        std::fs::read_to_string(format!("{dir}/{f}")).map_err(|e| e.to_string())
    });
    let errors: Vec<String> = p.errors().iter().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    p
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(1400.0, 900.0), 1.0);
    s.frame();
    s
}

/// Les messages d'erreur affichés (« 12:4 : … »), dans le hub ou dans un aperçu.
fn erreurs(s: &Surface) -> Vec<String> {
    s.texts()
        .into_iter()
        .filter(|t| {
            let Some((pos, _)) = t.split_once(" : ") else {
                return false;
            };
            let pos = pos.rsplit(' ').next().unwrap_or(pos);
            pos.split_once(':')
                .is_some_and(|(l, c)| l.parse::<u32>().is_ok() && c.parse::<u32>().is_ok())
        })
        .collect()
}

fn click(s: &mut Surface, p: Point) {
    s.handle(InputEvent::PointerMoved { position: p });
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

/// Le centre du premier texte `texte` affiché.
fn ou(s: &Surface, texte: &str) -> Point {
    let textes = s.texts();
    let rects = s.rects_of("Text");
    assert_eq!(textes.len(), rects.len());
    let i = textes
        .iter()
        .position(|t| t == texte)
        .unwrap_or_else(|| panic!("`{texte}` absent : {textes:?}"));
    rects[i].center()
}

/// Les fiches du catalogue : (id, titre, un texte que montre l'aperçu).
const FICHES: &[(&str, &str, &str)] = &[
    ("compteur", "Compteur", "Bonjour Veka"),
    ("formes", "Formes", "Rayon des coins : 16"),
    ("piles", "Piles", "Deux"),
    ("texte", "Texte", "Secondaire"),
    ("colora", "Couleurs et thèmes", "Jetons"),
    ("anima", "Animations", "Anima"),
    ("verre", "Liquid Glass", "Veka"),
    ("fusion", "Modes de fusion", "multiply"),
    ("clavier", "Clavier et focus", "Compteur : 0"),
    ("formulaire", "Champs de texte", "Inscription"),
    ("controles", "Contrôles", "Afficher les formes"),
    ("liste", "Défilement", "Ligne 0"),
    ("milliers", "Des milliers de lignes", "100 000 lignes"),
    ("contacts", "List", "Contacts"),
    ("fenetres", "Fenêtres", "Bulle (fenêtre transparente)"),
    ("feux", "Feux d'artifice", "Feux d'artifice"),
    ("essai", "Bac à sable", "Bonjour !"),
];

#[test]
fn chaque_fiche_se_dessine_sans_erreur() {
    let p = hub();
    for (id, titre, montre) in FICHES {
        let s = surface(p.view_with_params("Contenu", vec![("id", Val::from(*id))]));
        assert!(erreurs(&s).is_empty(), "{id} : {:?}", erreurs(&s));
        let t = s.texts();
        assert!(
            t.contains(&titre.to_string()),
            "{id} : pas de titre `{titre}` dans {t:?}"
        );
        assert!(
            t.contains(&montre.to_string()),
            "{id} : pas de `{montre}` dans {t:?}"
        );
        // L'aperçu et l'éditeur de code.
        assert!(!s.rects_of("TextEditor").is_empty(), "{id}");
        // L'aperçu a une taille : les listes paresseuses ne construisent que ce qui se voit.
        let lignes = t.iter().filter(|x| x.starts_with("Ligne ")).count();
        assert!(lignes < 120, "{id} : {lignes} lignes construites");
    }
}

#[test]
fn le_catalogue_et_les_vues_des_fiches_se_suivent() {
    // Chaque fiche du catalogue (sauf la bienvenue) a sa ligne ici, et son fichier existe.
    let catalogue = std::fs::read_to_string(format!("{}/catalogue.vk", dossier())).unwrap();
    let ids: Vec<&str> = catalogue
        .lines()
        .filter_map(|l| l.trim().strip_prefix("{ id: \""))
        .filter_map(|l| l.split('"').next())
        .filter(|id| *id != "bienvenue")
        .collect();
    let testes: Vec<&str> = FICHES.iter().map(|f| f.0).collect();
    assert_eq!(ids, testes);
    let hub = std::fs::read_to_string(format!("{}/hub.vk", dossier())).unwrap();
    for id in ids {
        assert!(
            hub.contains(&format!("id == \"{id}\"")),
            "`Contenu` ne montre pas `{id}`"
        );
    }
}

#[test]
fn bienvenue_recherche_et_clic() {
    let p = hub();
    // Les fenêtres de l'exemple `fenetres`, importé : la fiche peut les ouvrir.
    assert_eq!(p.window_names(), ["Reglages", "Bulle"]);
    let mut s = surface(p.view("Hub"));
    assert!(erreurs(&s).is_empty(), "{:?}", erreurs(&s));
    let t = s.texts();
    assert!(t.contains(&"Bienvenue dans Veka".to_string()), "{t:?}");
    // Un carreau par thème (hors « Démarrer »).
    assert!(
        t.contains(&"Effets".to_string()) && t.contains(&"2 fiches".to_string()),
        "{t:?}"
    );

    // Un clic dans la barre latérale ouvre la fiche.
    let verre = ou(&s, "Liquid Glass");
    click(&mut s, verre);
    let t = s.texts();
    assert!(
        t.contains(
            &"Verre dépoli, verre liquide et gouttes qui fusionnent, au-dessus d'un fond qui bouge."
                .to_string()
        ),
        "{t:?}"
    );
    assert!(erreurs(&s).is_empty(), "{:?}", erreurs(&s));

    // La recherche filtre (titre, résumé, thème et mots-clés, sans les majuscules).
    let champ = s.rects_of("TextField")[0];
    click(&mut s, champ.center());
    for ch in "BLEND".chars() {
        s.handle(InputEvent::Char(ch));
    }
    s.frame();
    let t = s.texts();
    assert!(t.contains(&"Modes de fusion".to_string()), "{t:?}");
    assert!(!t.contains(&"Compteur".to_string()), "{t:?}");
    assert!(erreurs(&s).is_empty(), "{:?}", erreurs(&s));
    for ch in "zzz".chars() {
        s.handle(InputEvent::Char(ch));
    }
    s.frame();
    assert!(
        s.texts().contains(&"Aucune fiche pour « BLENDzzz ».".to_string()),
        "{:?}",
        s.texts()
    );
}

#[test]
fn un_carreau_de_la_bienvenue_ouvre_son_theme() {
    let p = hub();
    let mut s = surface(p.view("Hub"));
    // Le dernier « Contrôles » affiché est le titre du carreau (avant : la barre latérale).
    let textes = s.texts();
    let i = textes.iter().rposition(|t| t == "Contrôles").unwrap();
    let carreau = s.rects_of("Text")[i].center();
    click(&mut s, carreau);
    assert!(
        s.texts()
            .contains(&"Toggle, Slider, Stepper, Picker segmenté ou en menu, et Divider.".to_string()),
        "{:?}",
        s.texts()
    );
}

/// Les réglages de droite passent dans l'aperçu : le pas du compteur.
#[test]
fn un_reglage_change_l_apercu() {
    let p = hub();
    let mut s = surface(p.view_with_params("Contenu", vec![("id", Val::from("compteur"))]));
    let stepper = s.rects_of("Stepper")[0];
    // Le « + » est au bout du stepper.
    click(&mut s, Point::new(stepper.max_x() - 8.0, stepper.center().y));
    assert!(s.texts().contains(&"Pas : 2".to_string()), "{:?}", s.texts());
    let bouton = ou(&s, "Clics : 0");
    click(&mut s, bouton);
    assert!(s.texts().contains(&"Clics : 2".to_string()), "{:?}", s.texts());
}
