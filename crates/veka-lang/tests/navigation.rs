//! Navigation in `.vk`: `NavigationStack`, `NavigationLink`, `.navigationDestination`, the toolbar,
//! `NavigationSplitView` and `.searchable`.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

thread_local! {
    static CLOCK: std::cell::Cell<u64> = const { std::cell::Cell::new(1_000_000_000) };
}

fn settle(s: &mut Surface) {
    for _ in 0..60 {
        let t = CLOCK.with(|c| {
            c.set(c.get() + 16_666_667);
            c.get()
        });
        s.frame_at(veka_foundation::Instant::from_nanos(t));
    }
}

fn surface(src: &str, view: &str) -> Surface {
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view(view));
    s.resize(Size::new(700.0, 500.0), 1.0);
    settle(&mut s);
    s
}

fn shown(s: &Surface, t: &str) -> Option<Rect> {
    s.texts()
        .iter()
        .zip(s.rects_of("Text"))
        .find(|(x, r)| *x == t && r.width() > 0.0 && r.x() >= 0.0 && r.max_x() <= 700.0)
        .map(|(_, r)| r)
}

fn click(s: &mut Surface, t: &str) {
    let p = shown(s, t)
        .unwrap_or_else(|| panic!("{t} in {:?}", s.texts()))
        .center();
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    settle(s);
}

const STACK: &str = r#"view Vue {
    @State var path: [String] = []

    NavigationStack(path: $path) {
        VStack {
            NavigationLink("Waves", value: "Waves")
            NavigationLink("Notes", value: "Notes")
            Text("\(path.count) open")
        }
        .navigationTitle("Files")
        .navigationDestination(for: String.self) { name in
            VStack {
                Text("The file \(name)")
                NavigationLink("Versions", value: 3)
            }
            .navigationTitle(name)
        }
        .navigationDestination(for: Int.self) { n in
            Text("\(n) versions")
        }
    }
    .toolbar {
        ToolbarItem(placement: .primaryAction) {
            Button("New") { path = ["Plan"] }
        }
    }
}"#;

#[test]
fn une_pile_en_vk() {
    let mut s = surface(STACK, "Vue");
    assert!(
        shown(&s, "Files").is_some() && shown(&s, "New").is_some(),
        "{:?}",
        s.texts()
    );
    // The page under the bar, from the first frames on.
    let bar = s.rects_of("ToolbarBar")[0];
    assert!(shown(&s, "Waves").unwrap().y() >= bar.max_y(), "{bar:?}");
    click(&mut s, "Notes");
    assert!(shown(&s, "The file Notes").is_some(), "{:?}", s.texts());
    click(&mut s, "Versions");
    assert!(shown(&s, "3 versions").is_some(), "{:?}", s.texts());
    // The path is the app's: a button sets it.
    click(&mut s, "New");
    assert!(shown(&s, "The file Plan").is_some(), "{:?}", s.texts());
    let back = s.rects_of("Button")[0];
    for ev in [
        InputEvent::PointerDown {
            position: back.center(),
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: back.center(),
            button: PointerButton::Primary,
        },
    ] {
        s.handle(ev);
    }
    settle(&mut s);
    assert!(shown(&s, "0 open").is_some(), "{:?}", s.texts());
}

const SPLIT: &str = r#"view Vue {
    @State var query = ""
    @State var columns = "all"

    NavigationSplitView(columnVisibility: $columns) {
        List {
            Text("Inbox")
            Text("Sent")
        }
        .navigationSplitViewColumnWidth(min: 120, ideal: 160, max: 240)
        VStack {
            ForEach(["Waves", "Notes", "Plan"].filter { f in query.isEmpty || f.lowercased().contains(query.lowercased()) }) { f in
                Text(f)
            }
            Text("columns: \(columns)")
        }
        .searchSuggestions {
            Text("Plan.md").searchCompletion("Plan")
        }
        .searchable(text: $query, prompt: "Search")
    }
}"#;

#[test]
fn des_colonnes_et_une_recherche_en_vk() {
    let mut s = surface(SPLIT, "Vue");
    let inbox = shown(&s, "Inbox").unwrap();
    assert!(inbox.max_x() <= 250.0, "{inbox:?}");
    // ⌘F, then what one types filters.
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Character('f'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    settle(&mut s);
    s.handle(InputEvent::Char('p'));
    settle(&mut s);
    assert!(
        shown(&s, "Waves").is_none() && shown(&s, "Plan").is_some(),
        "{:?}",
        s.texts()
    );
    click(&mut s, "Plan.md");
    assert!(shown(&s, "Plan.md").is_none());
    // The sidebar button: the state follows.
    let toggle = s.rects_of("Button")[0];
    for ev in [
        InputEvent::PointerDown {
            position: toggle.center(),
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: toggle.center(),
            button: PointerButton::Primary,
        },
    ] {
        s.handle(ev);
    }
    settle(&mut s);
    assert!(shown(&s, "columns: detailOnly").is_some(), "{:?}", s.texts());
    assert!(shown(&s, "Inbox").is_none());
}

/// The `.vk` example of the site's guide, read from the page itself.
#[test]
fn l_exemple_du_guide() {
    let page = include_str!("../../../site/content/fr/docs/guides/navigation.md").replace("\r\n", "\n");
    let start = page.find("```vk tab\n").expect("a .vk example") + "```vk tab\n".len();
    let src = &page[start..start + page[start..].find("```").unwrap()];
    let mut s = surface(src, "Classeur");
    for w in ["Projets", "Archives", "Vagues.vk", "Plan.md", "Nouveau"] {
        assert!(shown(&s, w).is_some(), "{w} in {:?}", s.texts());
    }
    // ⌘F and a letter filter the files.
    for pressed in [true, false] {
        s.handle(InputEvent::Key {
            key: KeyEquivalent::Character('f'),
            modifiers: Modifiers::COMMAND,
            pressed,
            repeat: false,
        });
    }
    settle(&mut s);
    s.handle(InputEvent::Char('o'));
    settle(&mut s);
    assert!(
        shown(&s, "Plan.md").is_none() && shown(&s, "Notes.md").is_some(),
        "{:?}",
        s.texts()
    );
    click(&mut s, "Notes.md");
    assert!(shown(&s, "Le fichier Notes.md").is_some(), "{:?}", s.texts());
}
