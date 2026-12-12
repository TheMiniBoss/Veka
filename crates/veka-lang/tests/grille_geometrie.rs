//! Grid, baselines, alignment guides and GeometryReader in `.vk`.

use veka_lang::Program;
use veka_ui::prelude::*;

fn surface(src: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    s
}

#[test]
fn une_grille_en_vk() {
    let s = surface(
        r#"view Vue {
            VStack {
                Grid(alignment: .leading, horizontalSpacing: 10, verticalSpacing: 4) {
                    GridRow {
                        Rectangle().frame(width: 50, height: 10)
                        Rectangle().frame(width: 20, height: 10)
                    }
                    GridRow(alignment: .bottom) {
                        Rectangle().frame(width: 30, height: 10)
                            .gridColumnAlignment(.trailing)
                        Rectangle().frame(width: 20, height: 30)
                    }
                    GridRow {
                        Rectangle().frame(width: 10, height: 10)
                            .gridCellColumns(2)
                            .gridCellAnchor(.center)
                            .gridCellUnsizedAxes(.horizontal)
                    }
                }
                Spacer()
            }
        }"#,
    );
    let r = s.rects_of("Rectangle");
    assert_eq!(r.len(), 5);
    // The first column is trailing aligned (set by one of its cells), the second leading.
    assert_eq!(r[0].max_x(), r[2].max_x());
    assert_eq!(r[1].x(), r[3].x());
    assert_eq!(
        r[1].x() - r[0].x(),
        60.0,
        "first column is 50 wide plus 10 spacing"
    );
    // The bottom aligned row: both cells end on the same line.
    assert_eq!(r[2].max_y(), r[3].max_y());
    // The spanning cell is centered across both columns.
    assert_eq!(r[4].center().x, (r[0].x() + r[1].max_x()) / 2.0);
}

#[test]
fn lignes_de_base_et_guides_en_vk() {
    let s = surface(
        r#"view Vue {
            VStack(alignment: .leading) {
                HStack(alignment: .firstTextBaseline) {
                    Text("Petit").font(.caption)
                    Text("Grand").font(.largeTitle)
                }
                HStack(alignment: .lastTextBaseline) {
                    Text("Un\nDeux")
                    Text("Trois")
                }
                Rectangle().frame(width: 20, height: 10)
                    .alignmentGuide(.leading, value: -15)
                Spacer()
            }
        }"#,
    );
    let r = s.rects_of("Rectangle");
    assert_eq!(r.len(), 1);
    let texts = s.rects_of("Text");
    assert!(
        r[0].x() - texts[0].x() > 10.0,
        "the guide moves the rectangle right"
    );
}

#[test]
fn geometry_reader_en_vk() {
    let s = surface(
        r#"view Vue {
            VStack {
                GeometryReader { proxy in
                    VStack {
                        Text("\(proxy.size.width)")
                        Text("\(proxy.named.zone.minY)")
                    }
                }
                .frame(height: 100)
            }
            .padding(20)
            .coordinateSpace("zone")
        }"#,
    );
    let t = s.texts();
    assert_eq!(t[0], "360.0");
    assert_eq!(t[1], "20.0");
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn l_exemple_du_guide() {
    let page =
        include_str!("../../../site/content/fr/docs/guides/grid-and-geometry.md").replace("\r\n", "\n");
    let page = page.as_str();
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Reglages"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    assert_eq!(s.texts()[..2], ["Nom".to_string(), "Veka".to_string()]);
    let t = s.rects_of("Text");
    assert_eq!(t[0].max_x(), t[2].max_x(), "the labels are trailing aligned");
    assert_eq!(s.rects_of("Capsule")[0].width(), 368.0 / 2.0);
}
