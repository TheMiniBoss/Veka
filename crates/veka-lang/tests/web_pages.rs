//! `WebView` and `WebBrowser` in `.vk`, as the site's guide "Web pages" writes them.

use veka_lang::Program;
use veka_ui::prelude::*;
use veka_ui::web::set_web_engine;

const VIEW: &str = r#"view Pages {
    @State var address = "https://veka.dev"

    VStack {
        WebView(url: "https://example.com", profile: "Work")
        WebBrowser(url: $address, private: true, search: "https://s.example/?q=%s", extensions: false)
    }
}
"#;

#[test]
fn web_pages_in_vk() {
    set_web_engine(true);
    let p = Program::new(VIEW);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Pages"));
    s.resize(Size::new(800.0, 600.0), 1.0);
    s.frame();
    let pages: Vec<_> = s.web_pages().iter().map(|w| w.page.clone()).collect();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].profile().name(), Some("Work"));
    assert!(pages[1].profile().is_private());
    let asked: Vec<_> = pages
        .iter()
        .map(|p| {
            p.take_commands()
                .iter()
                .map(|c| format!("{c:?}"))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        asked,
        [["Load(\"https://example.com\")"], ["Load(\"https://veka.dev\")"]]
    );
}
