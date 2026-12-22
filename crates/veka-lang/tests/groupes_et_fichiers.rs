//! `ControlGroup`, `.fileImporter` and `.fileExporter` in `.vk`, as the site's guide "Groupes de
//! contrôles et fichiers" writes them.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{FileDialogRequest, take_file_dialog_requests};

const VUE: &str = r#"view Vue {
    @State var importing = true
    @State var exporting = false
    @State var count = 0
    @State var notes = "Hello"

    VStack {
        ControlGroup {
            Button("Cut") { }
            Button("Copy") { }
        }
        .controlGroupStyle(.palette)
        Text("\(count)")
    }
    .fileImporter(isPresented: $importing, allowedContentTypes: ["png", "jpg"], allowsMultipleSelection: true) { paths in
        count = paths.count
    }
    .fileExporter(isPresented: $exporting, text: notes, defaultFilename: "notes.txt") { path in }
}
"#;

#[test]
fn groupes_et_fichiers_en_vk() {
    let p = Program::new(VUE);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Vue"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    assert_eq!(s.rects_of("ControlGroup").len(), 1);
    let mut requests = take_file_dialog_requests();
    assert_eq!(requests.len(), 1);
    let FileDialogRequest::Import(r) = requests.remove(0) else {
        panic!()
    };
    assert_eq!(r.extensions(), ["png", "jpg"]);
    assert!(r.multiple);
    r.complete(vec!["/tmp/a.png".into(), "/tmp/b.jpg".into()]);
    for _ in 0..3 {
        s.frame();
    }
    assert!(s.texts().iter().any(|t| t == "2"), "{:?}", s.texts());
}

#[test]
fn the_guide_shows_this_example() {
    let guide = include_str!("../../../site/content/fr/docs/guides/control-groups-and-files.md")
        .replace("\r\n", "\n");
    for line in [
        "    Button(\"Cut\") { cut() }",
        ".controlGroupStyle(.palette)",
        ".fileImporter(isPresented: $importing, allowedContentTypes: [\"png\", \"jpg\"], allowsMultipleSelection: true) { paths in",
        "    count = paths.count",
        ".fileExporter(isPresented: $exporting, text: notes, defaultFilename: \"notes.txt\") { path in }",
    ] {
        assert!(guide.contains(line), "{line}");
    }
}
