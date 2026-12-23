//! `TextEditor` (étape 10), sans fenêtre : plusieurs lignes, Entrée, ↑ ↓, lignes coupées à la largeur, et
//! la vue qui défile pour suivre le curseur.

use std::cell::Cell;
use std::rc::Rc;

use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

type Etat = Rc<Cell<Option<State<String>>>>;

fn editeur(depart: &'static str) -> (Surface, Etat) {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let notes = State::new(depart.to_string());
        e.set(Some(notes));
        VStack![TextEditor(notes).frame(200, 100), Spacer()]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    (s, etat)
}

fn key(s: &mut Surface, key: KeyEquivalent, modifiers: Modifiers) {
    s.handle(InputEvent::Key {
        key,
        modifiers,
        pressed: true,
        repeat: false,
    });
    s.frame();
}

fn type_text(s: &mut Surface, t: &str) {
    for c in t.chars() {
        if c == '\n' {
            key(s, KeyEquivalent::Enter, Modifiers::NONE);
        } else {
            s.handle(InputEvent::Char(c));
        }
    }
    s.frame();
}

fn click(s: &mut Surface, p: Point) {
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

fn cadre(s: &Surface) -> Rect {
    s.rects_of("TextEditorFrame")[0]
}

fn texte(s: &Surface) -> Rect {
    s.rects_of("TextEditor")[0]
}

#[test]
fn entree_va_a_la_ligne_et_les_fleches_changent_de_ligne() {
    let (mut s, etat) = editeur("");
    let c = cadre(&s);
    click(&mut s, c.center());
    type_text(&mut s, "ab\ncd");
    assert_eq!(etat.get().unwrap().get(), "ab\ncd");
    // ↑ revient à la même place sur la ligne du dessus.
    key(&mut s, KeyEquivalent::ArrowUp, Modifiers::NONE);
    type_text(&mut s, "X");
    assert_eq!(etat.get().unwrap().get(), "abX\ncd");
    key(&mut s, KeyEquivalent::ArrowDown, Modifiers::NONE);
    // Origine et Fin vont au début et à la fin de la ligne, pas du texte.
    key(&mut s, KeyEquivalent::Home, Modifiers::NONE);
    type_text(&mut s, "> ");
    assert_eq!(etat.get().unwrap().get(), "abX\n> cd");
    key(&mut s, KeyEquivalent::ArrowUp, Modifiers::NONE);
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    type_text(&mut s, "!");
    assert_eq!(etat.get().unwrap().get(), "abX!\n> cd");
}

#[test]
fn les_lignes_se_coupent_a_la_largeur() {
    let (s, _) = editeur("un texte assez long pour ne pas tenir sur une seule ligne de deux cents points");
    let (s2, _) = editeur("court");
    assert_eq!(texte(&s).width(), 200.0);
    // Le texte court remplit quand même la vue (on peut cliquer sous la dernière ligne)…
    assert_eq!(texte(&s2).height(), 100.0);
    // … et le long est plus haut que deux lignes.
    assert!(texte(&s).height() >= 60.0, "{:?}", texte(&s));
}

#[test]
fn un_clic_sous_le_texte_donne_le_focus() {
    let (mut s, etat) = editeur("court");
    let c = cadre(&s);
    click(&mut s, Point::new(c.center().x, c.max_y() - 8.0));
    type_text(&mut s, "!");
    assert_eq!(etat.get().unwrap().get(), "court!");
}

#[test]
fn la_vue_suit_le_curseur() {
    let (mut s, etat) = editeur("");
    let c = cadre(&s);
    click(&mut s, c.center());
    for i in 0..12 {
        type_text(&mut s, &format!("ligne {i}\n"));
    }
    type_text(&mut s, "fin");
    assert!(etat.get().unwrap().get().ends_with("ligne 11\nfin"));
    // Le texte est plus haut que le cadre et a défilé : le curseur, en bas, reste visible.
    let t = texte(&s);
    assert!(t.height() > c.height() + 100.0, "{t:?}");
    assert!(t.y() < c.y() - 100.0, "le texte a défilé : {t:?}");
    let ime = s.text_input_area().expect("zone du curseur");
    assert!(
        ime.y() >= c.y() && ime.max_y() <= c.max_y(),
        "curseur {ime:?} dans {c:?}"
    );
    // Retour au début du texte (Ctrl+Origine, ⌘↑ sur Mac) : la vue remonte.
    if cfg!(target_os = "macos") {
        key(&mut s, KeyEquivalent::ArrowUp, Modifiers::META);
    } else {
        key(&mut s, KeyEquivalent::Home, Modifiers::CONTROL);
    }
    let t = texte(&s);
    assert!((t.y() - c.y()).abs() < 0.5, "revenu en haut : {t:?}");
    type_text(&mut s, "#");
    assert!(etat.get().unwrap().get().starts_with("#ligne 0"));
}

#[test]
fn coller_garde_les_retours_a_la_ligne() {
    let (mut s, etat) = editeur("");
    let c = cadre(&s);
    click(&mut s, c.center());
    veka_ui::set_clipboard_text("un\r\ndeux");
    key(&mut s, KeyEquivalent::Character('v'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "un\ndeux");
}

#[test]
fn tab_indente_dans_l_editeur() {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let notes = State::new(String::new());
        let nom = State::new(String::new());
        e.set(Some(notes));
        VStack![TextEditor(notes).frame(200, 100), TextField("Nom", nom)]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let c = cadre(&s);
    click(&mut s, c.center());
    type_text(&mut s, "a");
    // Tab écrit un niveau de retrait et garde le focus (le '\t' qui suit, sous Windows, est ignoré).
    key(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    s.handle(InputEvent::Char('\t'));
    type_text(&mut s, "k");
    assert_eq!(etat.get().unwrap().get(), "a    k");
    // Tout sélectionner puis Maj+Tab : la ligne recule (rien à retirer ici), puis Tab l'avance.
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Tab, Modifiers::SHIFT);
    assert_eq!(etat.get().unwrap().get(), "a    k");
    // Fin du texte : ⌘↓ sur le Mac, Ctrl+Fin ailleurs.
    if cfg!(target_os = "macos") {
        key(&mut s, KeyEquivalent::ArrowDown, Modifiers::META);
    } else {
        key(&mut s, KeyEquivalent::End, Modifiers::CONTROL);
    }
    type_text(&mut s, "\nb");
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    assert_eq!(etat.get().unwrap().get(), "    a    k\n    b");
    key(&mut s, KeyEquivalent::Tab, Modifiers::SHIFT);
    assert_eq!(etat.get().unwrap().get(), "a    k\nb");
    // ⌘Z annule l'indentation d'un coup.
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "    a    k\n    b");
}

#[test]
fn tab_sort_d_un_editeur_en_lecture_seule() {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let notes = State::new("a".to_string());
        let nom = State::new(String::new());
        e.set(Some(nom));
        VStack![
            TextEditor(notes).read_only(true).frame(200, 100),
            TextField("Nom", nom)
        ]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let c = cadre(&s);
    click(&mut s, c.center());
    key(&mut s, KeyEquivalent::Tab, Modifiers::NONE);
    type_text(&mut s, "k");
    assert_eq!(etat.get().unwrap().get(), "k");
}

#[test]
fn le_code_s_indente_tout_seul() {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let code = State::new(String::new());
        e.set(Some(code));
        VStack![
            TextEditor(code).code_highlighting(CodeSyntax::Vk).frame(300, 200),
            Spacer()
        ]
    }));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    let c = cadre(&s);
    click(&mut s, c.center());
    type_text(&mut s, "view App {\nVStack {\nText(\"a\")\n}\n}");
    assert_eq!(
        etat.get().unwrap().get(),
        "view App {\n    VStack {\n        Text(\"a\")\n    }\n}"
    );
}

#[test]
fn un_mot_trop_long_se_coupe() {
    let (mut s, _) = editeur("abcdefghijabcdefghijabcdefghijabcdefghijabcdefghijabcdefghijabcdefghij");
    let c = cadre(&s);
    click(&mut s, c.center());
    key(&mut s, KeyEquivalent::End, Modifiers::NONE);
    // Le curseur, au bout du mot, est descendu de ligne et reste dans le cadre.
    let fin = s.text_input_area().expect("curseur");
    assert!(fin.y() > c.y() + 20.0, "{fin:?} {c:?}");
    assert!(fin.max_x() <= c.max_x(), "{fin:?} {c:?}");
}

#[test]
fn en_lecture_seule_le_texte_se_selectionne_et_se_copie_sans_changer() {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let code = State::new("view A {}\nligne 2".to_string());
        e.set(Some(code));
        VStack![TextEditor(code).read_only(true).frame(200, 100), Spacer()]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let c = cadre(&s);
    click(&mut s, c.center());
    type_text(&mut s, "x\n");
    key(&mut s, KeyEquivalent::Backspace, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Delete, Modifiers::NONE);
    key(&mut s, KeyEquivalent::Character('v'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "view A {}\nligne 2");
    // Tout choisir et copier marche ; couper copie seulement.
    key(&mut s, KeyEquivalent::Character('a'), Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::Character('c'), Modifiers::COMMAND);
    assert_eq!(veka_ui::clipboard_text().as_deref(), Some("view A {}\nligne 2"));
    key(&mut s, KeyEquivalent::Home, Modifiers::COMMAND);
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::SHIFT);
    key(&mut s, KeyEquivalent::ArrowRight, Modifiers::SHIFT);
    key(&mut s, KeyEquivalent::Character('x'), Modifiers::COMMAND);
    assert_eq!(veka_ui::clipboard_text().as_deref(), Some("vi"));
    assert_eq!(etat.get().unwrap().get(), "view A {}\nligne 2");
}

#[test]
fn le_code_vk_se_colore() {
    use veka_ui::views::{CodeKind, CodeSyntax, highlight};
    let src = "// note\nview A {\n    @State var n = 1.5\n    Text(\"a \\\"b\\\"\").font(.title)\n    Color(#FF8800)\n}\n";
    let got: Vec<(&str, CodeKind)> = highlight(CodeSyntax::Vk, src)
        .into_iter()
        .map(|(r, k)| (&src[r], k))
        .collect();
    assert_eq!(
        got,
        [
            ("// note", CodeKind::Comment),
            ("view", CodeKind::Keyword),
            ("A", CodeKind::Declaration),
            ("@State", CodeKind::Attribute),
            ("var", CodeKind::Keyword),
            ("n", CodeKind::Declaration),
            ("=", CodeKind::Operator),
            ("1.5", CodeKind::Number),
            ("Text", CodeKind::Type),
            ("\"a \\\"b\\\"\"", CodeKind::String),
            (".font", CodeKind::Function),
            (".title", CodeKind::Member),
            ("Color", CodeKind::Type),
            ("#FF8800", CodeKind::Number),
        ]
    );
    // Une plage n'est pas un nombre décimal ; une lettre accentuée reste dans le mot.
    let got: Vec<&str> = highlight(CodeSyntax::Vk, "0..<10 échelle")
        .into_iter()
        .map(|(r, _)| &"0..<10 échelle"[r])
        .collect();
    assert_eq!(got, ["0", "..<", "10"]);
    // Le code d'une interpolation est coloré comme du code ; un appel sans point aussi.
    let src = "Text(\"Clics : \\(n + 1) !\") joinPath(a)";
    let got: Vec<(&str, CodeKind)> = highlight(CodeSyntax::Vk, src)
        .into_iter()
        .map(|(r, k)| (&src[r], k))
        .collect();
    assert_eq!(
        got,
        [
            ("Text", CodeKind::Type),
            ("\"Clics : \\(", CodeKind::String),
            ("+", CodeKind::Operator),
            ("1", CodeKind::Number),
            (") !\"", CodeKind::String),
            ("joinPath", CodeKind::Function),
        ]
    );
}

#[test]
fn l_editeur_dessine_le_code_en_couleurs() {
    let colors = |colore: bool| {
        let mut s = Surface::new(component(move || {
            let code = State::new("view A {\n    Text(\"x\")\n}".to_string());
            let e = TextEditor(code).frame(300, 100);
            if colore {
                e.code_highlighting(CodeSyntax::Vk)
            } else {
                e
            }
        }));
        s.resize(Size::new(320.0, 200.0), 1.0);
        s.frame();
        let mut out: Vec<String> = s
            .draw_list()
            .commands
            .iter()
            .filter_map(|c| match c {
                veka_graphics::DrawCommand::Glyphs(g) => Some(format!("{:?}", g.paint)),
                _ => None,
            })
            .collect();
        out.dedup();
        out
    };
    assert_eq!(colors(false).len(), 1, "{:?}", colors(false));
    // Le mot-clé, le type, la chaîne et le reste : plusieurs couleurs.
    assert!(colors(true).len() >= 4, "{:?}", colors(true));
}

#[test]
fn le_curseur_est_signale_avec_sa_ligne_sa_colonne_et_son_rectangle() {
    use std::cell::RefCell;
    let vus = Rc::new(RefCell::new(Vec::new()));
    let v = vus.clone();
    let mut s = Surface::new(component(move || {
        let v = v.clone();
        let notes = State::new(String::new());
        VStack![
            TextEditor(notes)
                .frame(200, 100)
                .on_cursor_change(move |c| v.borrow_mut().push(c)),
            Spacer()
        ]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let zone = s.rects_of("TextEditor")[0];
    click(&mut s, Point::new(zone.x() + 10.0, zone.y() + 10.0));
    type_text(&mut s, "ab\ncde");
    let dernier = *vus.borrow().last().expect("le curseur a été signalé");
    assert_eq!((dernier.line, dernier.column, dernier.offset), (2, 4, 6));
    assert!(
        zone.contains(dernier.rect.origin),
        "{:?} dans {zone:?}",
        dernier.rect
    );
    // ← recule d'une colonne, et chaque position n'est signalée qu'une fois.
    let avant = vus.borrow().len();
    key(&mut s, KeyEquivalent::ArrowLeft, Modifiers::NONE);
    let c = *vus.borrow().last().unwrap();
    assert_eq!((c.line, c.column), (2, 3));
    assert_eq!(vus.borrow().len(), avant + 1);
    // ↑ remonte sur la première ligne.
    key(&mut s, KeyEquivalent::ArrowUp, Modifiers::NONE);
    let c = *vus.borrow().last().unwrap();
    assert_eq!(c.line, 1);
    assert!(c.rect.y() < dernier.rect.y());
}

fn editeur_du_document(depart: &'static str, window_undo: bool) -> (Surface, Etat) {
    let etat: Etat = Rc::new(Cell::new(None));
    let e = etat.clone();
    let mut s = Surface::new(component(move || {
        let code = State::new(depart.to_string());
        e.set(Some(code));
        VStack![
            TextEditor(code).frame(200, 100).window_undo(window_undo),
            Spacer()
        ]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    (s, etat)
}

#[test]
fn a_change_made_elsewhere_is_one_undo_step() {
    let (mut s, etat) = editeur_du_document("a", false);
    let code = etat.get().unwrap();
    let c = cadre(&s);
    click(&mut s, c.center());
    if cfg!(target_os = "macos") {
        key(&mut s, KeyEquivalent::ArrowDown, Modifiers::META);
    } else {
        key(&mut s, KeyEquivalent::End, Modifiers::CONTROL);
    }
    type_text(&mut s, "x");
    assert_eq!(code.get(), "ax");
    // A plugin's edit rewrites the whole text: one step, undone and redone in the editor.
    code.set("ax!".to_string());
    s.frame();
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "ax");
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a");
    key(
        &mut s,
        KeyEquivalent::Character('z'),
        Modifiers::COMMAND | Modifiers::SHIFT,
    );
    assert_eq!(code.get(), "ax");
}

#[test]
fn window_undo_takes_undo_when_the_focus_is_elsewhere() {
    let (mut s, etat) = editeur_du_document("a", true);
    let code = etat.get().unwrap();
    code.set("a1".to_string());
    s.frame();
    code.set("a12".to_string());
    s.frame();
    // Nothing has the focus: Undo and Redo of the window go to the editor of the document.
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a1");
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a");
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a");
    key(
        &mut s,
        KeyEquivalent::Character('z'),
        Modifiers::COMMAND | Modifiers::SHIFT,
    );
    assert_eq!(code.get(), "a1");

    // Without `.window_undo`, an editor without the focus leaves them.
    let (mut s, etat) = editeur_du_document("a", false);
    let code = etat.get().unwrap();
    code.set("a1".to_string());
    s.frame();
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a1");
}

#[test]
fn the_changes_of_one_edit_group_are_one_undo_step() {
    let (mut s, etat) = editeur_du_document("a", true);
    let code = etat.get().unwrap();
    // A drag moves a model: the text changes on each step, and Undo takes the whole drag back.
    veka_ui::document::begin_edit_group();
    for t in ["a1", "a12", "a123"] {
        code.set(t.to_string());
        s.frame();
    }
    veka_ui::document::end_edit_group();
    code.set("a123!".to_string());
    s.frame();
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a123");
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a");
}

#[test]
fn undo_in_an_inspector_field_goes_on_to_the_document() {
    // A plugin's inspector: a field next to the editor of the document, whose edits change the code.
    let etat: Etat = Rc::new(Cell::new(None));
    let champ: Etat = Rc::new(Cell::new(None));
    let (e, ch) = (etat.clone(), champ.clone());
    let mut s = Surface::new(component(move || {
        let code = State::new("a".to_string());
        let name = State::new(String::new());
        e.set(Some(code));
        ch.set(Some(name));
        VStack![
            TextEditor(code).frame(200, 100).window_undo(true),
            TextField("Name", name).frame_width(200),
            Spacer()
        ]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let code = etat.get().unwrap();
    let name = champ.get().unwrap();
    let field = s.rects_of("TextField")[0];
    click(&mut s, field.center());
    code.set("a!".to_string());
    s.frame();
    // The field has nothing of its own to undo: Undo goes to the document.
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a");
    key(
        &mut s,
        KeyEquivalent::Character('z'),
        Modifiers::COMMAND | Modifiers::SHIFT,
    );
    assert_eq!(code.get(), "a!");
    // Its own typing is undone first, then the document.
    type_text(&mut s, "x");
    assert_eq!(name.get(), "x");
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(name.get(), "");
    assert_eq!(code.get(), "a!");
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(code.get(), "a");
}

#[test]
fn a_long_text_draws_only_the_lines_in_view() {
    let long: &'static str = Box::leak(
        (0..400)
            .map(|i| format!("line {i}\n"))
            .collect::<String>()
            .into_boxed_str(),
    );
    let (mut s, _) = editeur(long);
    let glyphs = |s: &mut Surface| s.frame().glyphs.len();
    let ids = |s: &mut Surface| s.frame().glyphs.iter().map(|g| g.id).collect::<Vec<_>>();
    let shown = glyphs(&mut s);
    let first = ids(&mut s);
    // 100 points tall: a few lines of 400 (about 2500 letters), not all of them.
    assert!(shown > 0 && shown < 600, "{shown} glyphs");
    // At the end of the text, the view follows the caret: the last lines have their glyphs.
    let c = cadre(&s);
    click(&mut s, c.center());
    let end = if cfg!(target_os = "macos") {
        (KeyEquivalent::ArrowDown, Modifiers::META)
    } else {
        (KeyEquivalent::End, Modifiers::CONTROL)
    };
    key(&mut s, end.0, end.1);
    s.frame();
    let after = glyphs(&mut s);
    assert!(after > 0 && after < 600, "{after} glyphs after scrolling");
    assert_ne!(ids(&mut s), first, "other lines are drawn");
}

#[test]
fn showing_and_hiding_the_inspector_keeps_the_editor_undo_history() {
    let etat: Etat = Rc::new(Cell::new(None));
    let shown: Rc<Cell<Option<State<bool>>>> = Rc::default();
    let (e, o) = (etat.clone(), shown.clone());
    let mut s = Surface::new(component(move || {
        let notes = State::new("one".to_string());
        let presented = State::new(false);
        e.set(Some(notes));
        o.set(Some(presented));
        VStack![TextEditor(notes).frame(200, 100), Spacer()].inspector(presented, Text("Details"))
    }));
    s.resize(Size::new(600.0, 300.0), 1.0);
    s.frame();
    let p = cadre(&s).center();
    click(&mut s, p);
    type_text(&mut s, "x");
    let typed = etat.get().unwrap().get();
    assert_ne!(typed, "one");
    for presented in [true, false] {
        shown.get().unwrap().set(presented);
        s.frame();
        assert_eq!(etat.get().unwrap().get(), typed);
    }
    let p = cadre(&s).center();
    click(&mut s, p);
    key(&mut s, KeyEquivalent::Character('z'), Modifiers::COMMAND);
    assert_eq!(etat.get().unwrap().get(), "one");
}

#[test]
fn an_option_click_tells_where_without_moving_the_cursor() {
    use std::cell::RefCell;
    let seen = Rc::new(RefCell::new(Vec::new()));
    let cursor = Rc::new(RefCell::new(Vec::new()));
    let (o, c) = (seen.clone(), cursor.clone());
    let mut s = Surface::new(component(move || {
        let (o, c) = (o.clone(), c.clone());
        let code = State::new("Text\npadding".to_string());
        VStack![
            TextEditor(code)
                .frame(200, 100)
                .on_cursor_change(move |at| c.borrow_mut().push(at))
                .on_option_click(move |at| o.borrow_mut().push(at)),
            Spacer()
        ]
    }));
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    let zone = s.rects_of("TextEditor")[0];
    let at = Point::new(zone.x() + 12.0, zone.y() + 10.0);
    // Even as the first thing done in the editor, it moves no cursor.
    s.handle(InputEvent::Modifiers(Modifiers::ALT));
    click(&mut s, at);
    s.handle(InputEvent::Modifiers(Modifiers::NONE));
    assert!(cursor.borrow().is_empty(), "{:?}", cursor.borrow());
    seen.borrow_mut().clear();
    // A plain click only moves the cursor.
    click(&mut s, at);
    assert!(seen.borrow().is_empty());
    let moves = cursor.borrow().len();
    s.handle(InputEvent::Modifiers(Modifiers::ALT));
    let second_line = Point::new(zone.x() + 12.0, zone.y() + 30.0);
    click(&mut s, second_line);
    s.handle(InputEvent::Modifiers(Modifiers::NONE));
    let told = *seen.borrow().last().expect("the Option click");
    assert_eq!(told.line, 2);
    assert!((5..=12).contains(&told.offset), "{told:?}");
    assert_eq!(told.rect.origin, second_line);
    assert_eq!(cursor.borrow().len(), moves, "the cursor did not move");
}
