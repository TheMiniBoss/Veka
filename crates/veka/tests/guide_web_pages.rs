//! The examples of the site's guide "Web pages" build, and the guides show them as written here.
#![cfg(feature = "app")]

use veka::prelude::*;

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .app_id("com.example.pages")
        .window("Pages", || {
            // One page for the life of the window, in a profile of its own.
            let page = State::new_with(|| WebPage::with_profile(WebProfile::named("Work"))).get();
            let first = page.clone();
            WebBrowser(&page)
                .into_element()
                .on_appear(move || first.load("https://veka.dev"))
        })
        .run()
        .unwrap();
}

#[test]
fn the_guides_show_this_example() {
    let rust = include_str!("guide_web_pages.rs").replace("\r\n", "\n");
    let start = rust.find("        .app_id(").unwrap();
    let end = rust.find("        .unwrap();").unwrap();
    for guide in [
        include_str!("../../../site/content/en/docs/guides/web-pages.md"),
        include_str!("../../../site/content/fr/docs/guides/web-pages.md"),
    ] {
        assert!(guide.replace("\r\n", "\n").contains(&rust[start..end]));
    }
}
