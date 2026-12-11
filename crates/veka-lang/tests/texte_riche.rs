//! Rich text in `.vk`: Markdown in written strings, `verbatim`, the text and paragraph modifiers.

use veka_lang::Program;
use veka_ui::prelude::*;

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(200.0, 600.0), 1.0);
    s.frame();
    s
}

#[test]
fn le_markdown_est_lu_dans_les_chaines_ecrites() {
    let s = surface(
        r#"view Vue {
            @State var nom = "**pas gras**"
            VStack {
                Text("Un **gras** et [un lien](https://veka.dev)")
                Text(nom)
                Text(verbatim: "*tel quel*")
                Text("Compte : \(nom)")
            }
        }"#,
    );
    assert_eq!(
        s.texts(),
        vec![
            "Un gras et un lien",
            "**pas gras**",
            "*tel quel*",
            "Compte : **pas gras**"
        ]
    );
}

#[test]
fn les_modifiers_de_texte_en_vk() {
    let s = surface(
        r#"view Vue {
            VStack(alignment: .leading) {
                Text("Chat")
                Text("Le petit chat dort au soleil sur le mur du jardin depuis ce matin")
                    .lineLimit(2)
                    .truncationMode(.middle)
                Text("Chat").lineLimit(3, reservesSpace: true)
                Text("Chat").lineLimit(2...4)
                Text("Souligné").underline(pattern: .dash, color: .red)
                    .strikethrough()
                    .italic()
                    .bold()
                    .monospaced()
                    .tracking(2)
                    .kerning(1)
                    .baselineOffset(3)
                Text("Deux\nlignes").multilineTextAlignment(.center).lineSpacing(6)
                Text("Bonjour tout le monde, comment ça va").lineLimit(1).minimumScaleFactor(0.5)
                Spacer()
            }
        }"#,
    );
    let h: Vec<f32> = s.rects_of("Text").iter().map(|r| r.height()).collect();
    let line = h[0];
    assert!((h[1] - 2.0 * line).abs() < 1.0, "{h:?}");
    assert!((h[2] - 3.0 * line).abs() < 1.0, "{h:?}");
    assert!((h[3] - 2.0 * line).abs() < 1.0, "{h:?}");
    assert!(h[5] > 2.0 * line + 5.0, "{h:?}");
    assert!(h[6] < line, "shrunk to one line: {h:?}");
}
