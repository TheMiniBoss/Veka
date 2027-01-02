//! Lazy stacks (step 11), without a window: only the rows near the view are built, scrolling far, variable
//! heights, `scroll_to` to a row never seen, data that changes.

use std::cell::Cell;
use std::rc::Rc;

use veka_foundation::Instant;
use veka_ui::InputEvent;
use veka_ui::prelude::*;

struct T {
    s: Surface,
    t: f64,
}

impl T {
    fn new(view: impl View + 'static) -> T {
        let mut s = Surface::new(view);
        s.resize(Size::new(300.0, 200.0), 1.0);
        let mut t = T { s, t: 1.0 };
        t.frame();
        t
    }

    fn frame(&mut self) {
        self.s.frame_at(Instant::from_nanos((self.t * 1e9) as u64));
    }

    fn run(&mut self, secs: f64) {
        let end = self.t + secs;
        while self.t < end {
            self.t += 1.0 / 60.0;
            self.frame();
        }
    }

    fn wheel(&mut self, dy: f32) {
        self.s.set_now(Instant::from_nanos((self.t * 1e9) as u64));
        self.s.handle(InputEvent::Scroll {
            position: Point::new(150.0, 100.0),
            delta: Vector::new(0.0, dy),
            phase: ScrollPhase::Wheel,
        });
        self.run(0.5);
    }

    fn key(&mut self, key: KeyEquivalent) {
        self.s.handle(InputEvent::Key {
            key,
            modifiers: Modifiers::NONE,
            pressed: true,
            repeat: false,
        });
        self.run(1.0);
    }

    /// The rows built (rectangles 280 wide).
    fn rows(&self) -> Vec<Rect> {
        self.s
            .rects_of("frame")
            .into_iter()
            .filter(|r| r.width() == 280.0)
            .collect()
    }

    /// The text of the first visible row (at the top of the view).
    fn first_visible(&self) -> String {
        self.first_below(0.0)
    }

    /// The text of the first visible row under `top`.
    fn first_below(&self, top: f32) -> String {
        let rows = self.rows();
        let k = rows
            .iter()
            .position(|r| r.max_y() > top + 0.5)
            .expect("une ligne visible");
        self.s
            .texts()
            .into_iter()
            .filter(|t| t.starts_with("Ligne "))
            .nth(k)
            .expect("texte")
    }
}

fn ligne(i: usize) -> Element {
    Text(format!("Ligne {i}")).frame(280, 40)
}

fn longue() -> impl View {
    ScrollView![LazyVStack![spacing: 0; ForEach(0..100_000, |&i| ligne(i))]]
}

#[test]
fn seules_les_lignes_proches_sont_construites() {
    let t = T::new(component(longue));
    let rows = t.rows();
    // 200 of view, one view of margin on each side: about fifteen rows, not 100,000.
    assert!(!rows.is_empty() && rows.len() <= 20, "{} lignes", rows.len());
    assert!(t.s.nodes_created() < 200, "{} nœuds", t.s.nodes_created());
    assert_eq!(t.first_visible(), "Ligne 0");
}

#[test]
fn defiler_loin_construit_les_nouvelles_et_detruit_les_anciennes() {
    let mut t = T::new(component(longue));
    for _ in 0..10 {
        t.wheel(400.0);
    }
    assert_eq!(t.first_visible(), "Ligne 100");
    let rows = t.rows();
    assert!(rows.len() <= 20, "{} lignes", rows.len());
    // The rows follow one another without a gap.
    for w in rows.windows(2) {
        assert!((w[1].y() - w[0].max_y()).abs() < 0.01, "{w:?}");
    }
}

#[test]
fn fin_va_au_bout_de_la_liste() {
    let mut t = T::new(component(longue));
    t.key(KeyEquivalent::End);
    let last = *t.rows().last().unwrap();
    assert!((last.max_y() - 200.0).abs() < 0.5, "{last:?}");
    assert!(t.s.texts().contains(&"Ligne 99999".to_string()));
}

#[test]
fn scroll_to_une_ligne_jamais_construite() {
    let vue = || {
        ScrollViewReader(|proxy| {
            VStack![spacing: 0;
                Button("Aller", move || proxy.scroll_to(50_000, Some(UnitPoint::TOP))).frame(300, 20),
                ScrollView![LazyVStack![spacing: 0; ForEach(0..100_000, |&i| ligne(i))]],
            ]
        })
    };
    let mut t = T::new(component(vue));
    let b = t.s.rects_of("Button")[0].center();
    for e in [
        InputEvent::PointerDown {
            position: b,
            button: veka_ui::PointerButton::Primary,
        },
        InputEvent::PointerUp {
            position: b,
            button: veka_ui::PointerButton::Primary,
        },
    ] {
        t.s.handle(e);
    }
    t.run(0.5);
    assert_eq!(t.first_below(20.0), "Ligne 50000");
    let k = t.rows().iter().position(|r| r.max_y() > 20.5).unwrap();
    assert!((t.rows()[k].y() - 20.0).abs() < 0.5, "{:?}", t.rows()[k]);
}

#[test]
fn hauteurs_variables_sans_saut() {
    let vue = || {
        ScrollView![LazyVStack![spacing: 0; ForEach(0..10_000, |&i| {
            // Irregular heights (from 20 to 99): the estimate is always a little wrong.
            let h = 20 + ((i as u64).wrapping_mul(2_654_435_761) >> 9) % 80;
            Text(format!("Ligne {i}")).frame(280, h as i32)
        })]]
    };
    let mut t = T::new(component(vue));
    // To the end, then back up: the rows above, never measured, do not make the view jump.
    t.key(KeyEquivalent::End);
    let last = *t.rows().last().unwrap();
    assert!((last.max_y() - 200.0).abs() < 0.5, "{last:?}");
    assert!(t.s.texts().contains(&"Ligne 9999".to_string()));
    for _ in 0..6 {
        let avant = t.first_visible();
        let y = t.rows()[t.rows().iter().position(|r| r.max_y() > 0.5).unwrap()].y();
        t.wheel(-150.0);
        // 150 points higher: the same row goes down by 150, even if rows never measured came above.
        let rows = t.rows();
        let texts: Vec<String> =
            t.s.texts()
                .into_iter()
                .filter(|x| x.starts_with("Ligne "))
                .collect();
        let k = texts
            .iter()
            .position(|x| *x == avant)
            .expect("la ligne est encore là");
        assert!(
            (rows[k].y() - y - 150.0).abs() < 0.5,
            "{avant} : {y} → {}",
            rows[k].y()
        );
    }
    for w in t.rows().windows(2) {
        assert!((w[1].y() - w[0].max_y()).abs() < 0.01, "{w:?}");
    }
}

#[test]
fn les_donnees_changent() {
    let etat: Rc<Cell<Option<State<Vec<String>>>>> = Rc::default();
    let e = etat.clone();
    let vue = move || {
        let noms = State::new(vec!["b".to_string(), "c".to_string()]);
        e.set(Some(noms));
        ScrollView![LazyVStack![spacing: 0; ForEach(noms.get(), |n| {
            Text(format!("Ligne {n}")).frame(280, 40).id(n.as_str())
        })]]
    };
    let mut t = T::new(component(vue));
    assert_eq!(t.rows().len(), 2);
    etat.get().unwrap().update(|v| v.insert(0, "a".to_string()));
    t.run(0.1);
    let texts: Vec<String> =
        t.s.texts()
            .into_iter()
            .filter(|x| x.starts_with("Ligne "))
            .collect();
    assert_eq!(texts, ["Ligne a", "Ligne b", "Ligne c"]);
    assert_eq!(t.rows().len(), 3);
}

#[test]
fn hors_d_une_scroll_view_tout_tient() {
    let vue = || LazyVStack![spacing: 0; Text("Ligne x").frame(280, 40), ForEach(0..3, |&i| ligne(i))];
    let t = T::new(component(vue));
    assert_eq!(t.rows().len(), 4);
}

/// Mesure : `cargo test -p veka-ui --release --test paresseux mesure -- --ignored --nocapture`.
#[test]
#[ignore]
fn mesure_defilement_100_000_lignes() {
    let vue = || {
        ScrollView![LazyVStack![spacing: 0; ForEach(0..100_000u32, |&i| {
            HStack![spacing: 12;
                Circle().frame(20, 20),
                Text(format!("Ligne {i}")),
                Spacer(),
            ]
            .padding(8)
            .frame(280, if i.is_multiple_of(3) { 56 } else { 40 })
        })]]
    };
    let mut t = T::new(component(vue));
    t.s.resize(Size::new(480.0, 800.0), 2.0);
    t.frame();
    let mut times = Vec::new();
    for k in 0..600 {
        t.s.set_now(Instant::from_nanos((t.t * 1e9) as u64));
        t.s.handle(InputEvent::Scroll {
            position: Point::new(150.0, 100.0),
            delta: Vector::new(0.0, if k < 300 { 120.0 } else { 2000.0 }),
            phase: ScrollPhase::Wheel,
        });
        t.t += 1.0 / 60.0;
        let start = std::time::Instant::now();
        t.frame();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let moy = times.iter().sum::<f64>() / times.len() as f64;
    println!(
        "image en défilant : moyenne {moy:.3} ms, médiane {:.3} ms, 95 % {:.3} ms, pire {:.3} ms",
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times[times.len() - 1]
    );
}
