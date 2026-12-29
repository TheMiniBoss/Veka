//! Custom environment values, shared models and preferences.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use veka_ui::prelude::*;

struct Compact;
impl EnvironmentKey for Compact {
    type Value = bool;
    fn default_value() -> bool {
        false
    }
}

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(300.0, 300.0), 1.0);
    s.frame();
    s
}

fn label() -> Element {
    component(|| {
        Text(if Environment::get::<Compact>() {
            "compact"
        } else {
            "regular"
        })
    })
}

#[test]
fn une_valeur_d_environnement_perso() {
    let s = surface(VStack![
        label(),
        VStack![label(), VStack![label()].environment::<Compact>(false)].environment::<Compact>(true),
    ]);
    assert_eq!(s.texts(), vec!["regular", "compact", "regular"]);
}

#[test]
fn la_valeur_suit_un_etat() {
    let flip: Rc<RefCell<Option<State<bool>>>> = Rc::default();
    let f = flip.clone();
    let mut s = surface(component(move || {
        let on = State::new(false);
        *f.borrow_mut() = Some(on);
        VStack![label()].environment::<Compact>(on.get())
    }));
    assert_eq!(s.texts(), vec!["regular"]);
    flip.borrow().unwrap().set(true);
    s.frame();
    assert_eq!(s.texts(), vec!["compact"]);
}

#[derive(Clone, Debug, PartialEq)]
struct Doc {
    title: String,
    pages: u32,
}

#[test]
fn seules_les_vues_qui_lisent_le_modele_sont_reevaluees() {
    let doc = Shared::new(Doc {
        title: "Notes".into(),
        pages: 1,
    });
    let reads = Rc::new(Cell::new(0));
    let others = Rc::new(Cell::new(0));
    let (d, r, o) = (doc.clone(), reads.clone(), others.clone());
    let mut s = surface(VStack![
        component(move || {
            r.set(r.get() + 1);
            Text(d.with(|doc| format!("{} ({})", doc.title, doc.pages)))
        }),
        component(move || {
            o.set(o.get() + 1);
            Text("other")
        }),
    ]);
    assert_eq!((reads.get(), others.get()), (1, 1));
    assert_eq!(doc.registrar().reader_count(), 1);
    doc.update(|d| d.pages += 1);
    assert!(s.needs_frame());
    s.frame();
    assert_eq!(s.texts()[0], "Notes (2)");
    assert_eq!((reads.get(), others.get()), (2, 1), "only the reader");
    // A read in an action does not note anything.
    assert_eq!(doc.get().pages, 2);
    assert_eq!(doc.registrar().reader_count(), 1);
}

#[test]
fn un_modele_dans_l_environnement() {
    let doc = Shared::new(Doc {
        title: "Notes".into(),
        pages: 1,
    });
    let row = || {
        component(|| match Environment::object::<Doc>() {
            Some(doc) => Text(doc.with(|d| d.title.clone())),
            None => Text("none"),
        })
    };
    let mut s = surface(VStack![row(), VStack![row()].environment_object(doc.clone())]);
    assert_eq!(s.texts(), vec!["none", "Notes"]);
    doc.update(|d| d.title = "Plan".into());
    s.frame();
    assert_eq!(s.texts(), vec!["none", "Plan"]);
}

struct Total;
impl PreferenceKey for Total {
    type Value = i32;
    fn default_value() -> i32 {
        0
    }
    fn reduce(value: &mut i32, next: i32) {
        *value += next;
    }
}

#[test]
fn les_preferences_remontent() {
    let seen: Rc<RefCell<Vec<i32>>> = Rc::default();
    let count: Rc<RefCell<Option<State<i32>>>> = Rc::default();
    let (seen2, c) = (seen.clone(), count.clone());
    let mut s = surface(component(move || {
        let n = State::new(2);
        *c.borrow_mut() = Some(n);
        let seen = seen2.clone();
        VStack![
            Text("a").preference::<Total>(1),
            VStack![Text("b").preference::<Total>(100)].preference::<Total>(n.get()),
            Text("c"),
        ]
        .on_preference_change::<Total>(move |v| seen.borrow_mut().push(v))
        .overlay_preference_value::<Total>(|v| Text(format!("total {v}")))
    }));
    assert_eq!(
        *seen.borrow(),
        vec![3],
        "the outer preference hides the inner one"
    );
    assert!(s.texts().contains(&"total 3".to_string()));
    count.borrow().unwrap().set(5);
    s.frame();
    assert_eq!(*seen.borrow(), vec![3, 6]);
    assert!(s.texts().contains(&"total 6".to_string()));
    // The same value: no call.
    count.borrow().unwrap().set(5);
    s.frame();
    assert_eq!(*seen.borrow(), vec![3, 6]);
}

/// The only test that runs what other threads gave: the queue is the one of the whole process.
#[test]
fn another_thread_changes_a_shared_value() {
    let count = Shared::new(1);
    let shown = count.clone();
    let mut s = surface(component(move || Text(format!("{}", shown.get()))));
    let remote = count.remote();
    let other = remote.clone();
    std::thread::spawn(move || {
        other.set(5);
        other.update(|n| *n *= 2);
    })
    .join()
    .unwrap();
    // Nothing moves until the main thread takes it.
    assert_eq!(count.get(), 1);
    veka_ui::run_main_thread();
    assert_eq!(count.get(), 10);
    s.frame();
    assert_eq!(s.texts(), vec!["10"]);

    // Woken once for all the work that waits, and again after it is done.
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let w = woken.clone();
    veka_ui::set_main_thread_waker(Some(std::sync::Arc::new(move || {
        w.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    })));
    let times = || woken.load(std::sync::atomic::Ordering::Relaxed);
    remote.set(1);
    remote.set(2);
    assert_eq!(times(), 1);
    veka_ui::run_main_thread();
    assert_eq!(count.get(), 2);
    // The last handle goes, from another thread: the value is let go here.
    std::thread::spawn(move || drop(remote)).join().unwrap();
    assert_eq!(times(), 2);
    veka_ui::run_main_thread();
    veka_ui::set_main_thread_waker(None);
}
