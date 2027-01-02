//! Advanced scrolling in `.vk`, as the site's guide "Défilement avancé" writes it.

use veka_foundation::Instant;
use veka_graphics::DrawCommand;
use veka_lang::Program;
use veka_ui::InputEvent;
use veka_ui::prelude::*;

const PHOTOS: &str = r#"view Photos {
    @State var current = 0
    @State var seen = false

    VStack {
        Text("Photo \(current)")
        ScrollView(.horizontal) {
            LazyHStack(spacing: 8) {
                ForEach(0..<10) { i in
                    RoundedRectangle(cornerRadius: 12)
                        .containerRelativeFrame(.horizontal, count: 3, spacing: 8)
                        .scrollTransition { content, phase in
                            content
                                .opacity(phase.isIdentity ? 1 : 0.4)
                                .scaleEffect(phase.isIdentity ? 1 : 0.8)
                        }
                        .onScrollVisibilityChange(threshold: 0.5) { visible in
                            if i == 9 { seen = visible }
                        }
                        .id(i)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.viewAligned)
        .scrollPosition(id: $current)
        .contentMargins(horizontal: 16)
        .scrollClipDisabled()
        .frame(height: 120)
        Text(seen ? "end" : "more")
    }
}
"#;

fn frame(s: &mut Surface, t: &mut f64, secs: f64) {
    let end = *t + secs;
    while *t < end {
        *t += 1.0 / 60.0;
        s.frame_at(Instant::from_nanos((*t * 1e9) as u64));
    }
}

#[test]
fn advanced_scrolling_in_vk() {
    let p = Program::new(PHOTOS);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Photos"));
    s.resize(Size::new(400.0, 300.0), 1.0);
    let mut t = 1.0;
    frame(&mut s, &mut t, 0.1);
    // Three cards in the width less the margins: (400 - 32 - 16) / 3.
    let card = s.rects_of("containerRelativeFrame")[0];
    assert!((card.width() - 352.0 / 3.0).abs() < 0.01, "{card:?}");
    assert!(s.texts().contains(&"Photo 0".to_owned()));
    assert!(s.texts().contains(&"more".to_owned()));
    // The cards out of view are faded.
    assert!(
        s.draw_list()
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushLayer { opacity } if (*opacity - 0.4).abs() < 0.01))
    );
    // A gesture to the left: stops on a card, and the state follows.
    s.set_now(Instant::from_nanos((t * 1e9) as u64));
    s.handle(InputEvent::Scroll {
        position: Point::new(200.0, 100.0),
        delta: Vector::new(0.0, 0.0),
        phase: ScrollPhase::Began,
    });
    for _ in 0..6 {
        t += 1.0 / 60.0;
        s.set_now(Instant::from_nanos((t * 1e9) as u64));
        s.handle(InputEvent::Scroll {
            position: Point::new(200.0, 100.0),
            delta: Vector::new(30.0, 0.0),
            phase: ScrollPhase::Changed,
        });
        s.frame_at(Instant::from_nanos((t * 1e9) as u64));
    }
    s.handle(InputEvent::Scroll {
        position: Point::new(200.0, 100.0),
        delta: Vector::new(0.0, 0.0),
        phase: ScrollPhase::Ended,
    });
    frame(&mut s, &mut t, 3.0);
    let texts = s.texts();
    let current = texts
        .iter()
        .find_map(|t| t.strip_prefix("Photo ").and_then(|n| n.parse::<i64>().ok()))
        .unwrap();
    assert!(current > 0, "{texts:?}");
    // On the edge of a card, after the margin, or at the end.
    let sv = s.rects_of("ScrollView")[0];
    let cards = s.rects_of("containerRelativeFrame");
    let aligned = cards.iter().any(|c| (c.x() - (sv.x() + 16.0)).abs() < 0.5);
    let at_end = cards
        .iter()
        .any(|c| (c.max_x() - (sv.max_x() - 16.0)).abs() < 0.5);
    assert!(aligned || at_end, "{cards:?} {sv:?}");
}

#[test]
fn a_visual_effect_in_vk() {
    let src = r#"view Parallax {
    ScrollView {
        VStack(spacing: 0) {
            Rectangle().frame(height: 100)
            Rectangle()
                .frame(height: 40)
                .visualEffect { content, proxy in
                    content.offset(y: proxy.scrollView.minY * -0.5)
                }
            Rectangle().frame(height: 600)
        }
    }
}
"#;
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("Parallax"));
    s.resize(Size::new(300.0, 200.0), 1.0);
    s.frame();
    assert!(
        s.draw_list()
            .commands
            .iter()
            .any(|c| matches!(c, DrawCommand::PushTransform(m) if (m.ty + 50.0).abs() < 0.01))
    );
}

#[test]
fn the_guide_shows_these_modifiers() {
    let guide =
        include_str!("../../../site/content/fr/docs/guides/advanced-scrolling.md").replace("\r\n", "\n");
    for line in [
        "                .containerRelativeFrame(.horizontal, count: 3, spacing: 8)",
        "                .scrollTransition { content, phase in",
        "                        .opacity(phase.isIdentity ? 1 : 0.4)",
        "    .scrollTargetLayout()",
        ".scrollTargetBehavior(.viewAligned)",
        ".scrollPosition(id: $current)",
        ".contentMargins(horizontal: 16)",
        ".visualEffect { content, proxy in content.offset(y: proxy.scrollView.minY * -0.5) }",
    ] {
        assert!(guide.contains(line), "{line}");
    }
}
