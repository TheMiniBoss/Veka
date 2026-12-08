//! Step 14, PR 3, in `.vk`: `registerFont`, `.font(custom:size:)` and `.dynamicTypeSize`.

use veka_lang::Program;
use veka_ui::prelude::*;

const FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fonts/LTFlodeNeue/LTFlodeNeue-Bold.otf"
);

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(600.0, 400.0), 1.0);
    s.frame();
    s
}

fn heights(s: &Surface) -> Vec<f32> {
    s.rects_of("Text").iter().map(|r| r.height()).collect()
}

#[test]
fn une_police_et_la_taille_du_texte_en_vk() {
    // A `.vk` string: Windows backslashes would be escapes.
    let font = FONT.replace('\\', "/");
    let src = format!(
        "view Vue {{
            @State var famille = registerFont(\"{font}\")
            VStack {{
                Text(famille)
                Text(\"Grand\").font(custom: famille, size: 30)
                Text(\"Corps\").font(.body).dynamicTypeSize(.accessibility3)
                Text(\"Corps\").font(.body)
            }}
        }}"
    );
    let s = surface(&src);
    let texts = s.texts();
    assert!(!texts[0].is_empty(), "no family: {texts:?}");
    let h = heights(&s);
    assert!(h[1] > h[3] * 1.4, "{h:?}");
    assert!(h[2] > h[3] * 1.8, "{h:?}");
}
