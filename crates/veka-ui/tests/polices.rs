//! Step 14, PR 3: fonts from a file or bytes, `Font::custom`, a merged font, and the size of text
//! (`dynamic_type_size`).

use veka_ui::prelude::*;
use veka_ui::{DynamicTypeSize, register_font, register_font_file};

const FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fonts/LTFlodeNeue/LTFlodeNeue-Bold.otf"
);

fn surface(view: impl View + 'static) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

fn height(s: &Surface, i: usize) -> f32 {
    s.rects_of("Text")[i].height()
}

#[test]
fn une_police_d_un_fichier_sert_a_font_custom() {
    let families = register_font_file(FONT).unwrap();
    assert_eq!(families.len(), 1, "{families:?}");
    assert!(register_font(b"not a font".to_vec()).is_empty());
    assert!(register_font_file("/nowhere.ttf").is_err());
    veka_ui::merge_font(&families[0]);
    let fam = families[0].clone();
    let s = surface(VStack![
        Text("Bonjour").font(Font::custom(&fam, 30.0)),
        Text("Bonjour").font(Font::System {
            size: 30.0,
            weight: veka_text::Weight::Regular,
        }),
    ]);
    assert!(
        (height(&s, 0) - height(&s, 1)).abs() < 8.0,
        "{} {}",
        height(&s, 0),
        height(&s, 1)
    );
}

#[test]
fn la_taille_du_texte_agrandit_les_styles_pas_les_tailles_fixes() {
    let view = |d: DynamicTypeSize| {
        VStack![
            Text("Titre").font(Font::Body),
            Text("Fixe").font(Font::System {
                size: 17.0,
                weight: veka_text::Weight::Regular,
            }),
        ]
        .dynamic_type_size(d)
    };
    let normal = surface(view(DynamicTypeSize::Large));
    let grand = surface(view(DynamicTypeSize::Accessibility3));
    assert!(
        height(&grand, 0) > height(&normal, 0) * 2.0,
        "{} {}",
        height(&grand, 0),
        height(&normal, 0)
    );
    assert_eq!(height(&grand, 1), height(&normal, 1));
    assert_eq!(
        DynamicTypeSize::from_name("xxxLarge"),
        Some(DynamicTypeSize::XxxLarge)
    );
    assert_eq!(DynamicTypeSize::Large.scale(), 1.0);
}
