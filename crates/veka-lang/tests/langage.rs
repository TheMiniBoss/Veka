//! Le langage : erreurs avec positions, rechargement qui garde les états, actions.

use veka_lang::{Program, parse, parse_expr, print, print_expr};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn surface(view: Element) -> Surface {
    let mut s = Surface::new(view);
    s.resize(Size::new(400.0, 300.0), 1.0);
    s.frame();
    s
}

fn click_first_button(s: &mut Surface) {
    let p = s.rects_of("Button")[0].center();
    s.handle(InputEvent::PointerDown {
        position: p,
        button: PointerButton::Primary,
    });
    s.handle(InputEvent::PointerUp {
        position: p,
        button: PointerButton::Primary,
    });
    s.frame();
}

fn messages(p: &Program) -> Vec<String> {
    p.errors().iter().map(ToString::to_string).collect()
}

#[test]
fn expressions_aller_retour() {
    for src in [
        "1 + 2 * 3",
        "(1 + 2) * 3",
        "a && b || !c",
        "x ? 1 : -2.5",
        "\"Clics : \\(n + 1)\"",
        "0..<10",
        "#FF6A0080",
        ".easeInOut(0.25).delay(1.0)",
        "LinearGradient([.Blue, .Purple], from: .topLeading)",
    ] {
        let e = parse_expr(src).unwrap_or_else(|d| panic!("{src} : {d}"));
        let text = print_expr(&e);
        assert_eq!(parse_expr(&text).unwrap(), e, "{src} → {text}");
    }
}

#[test]
fn erreur_de_syntaxe_avec_position() {
    let (_, errors) = parse("view A {\n    Text(\"x\"\n}\n");
    assert!(!errors.is_empty());
    assert_eq!(errors[0].span.line, 3, "{errors:?}");
}

#[test]
fn vue_et_modifier_inconnus_avec_suggestion() {
    let p = Program::new("view A {\n    Txt(\"x\")\n        .paddin(4)\n}\n");
    let m = messages(&p);
    assert!(
        m.iter().any(|x| x.starts_with("2:5") && x.contains("`Text`")),
        "{m:?}"
    );
    let p = Program::new("view A {\n    Text(\"x\")\n        .paddin(4)\n}\n");
    let m = messages(&p);
    assert!(m.iter().any(|x| x.contains("`padding`")), "{m:?}");
    let p = Program::new("view A {\n    VStack(spcing: 4) {\n    }\n}\n");
    let m = messages(&p);
    assert!(m.iter().any(|x| x.contains("`spacing`")), "{m:?}");
}

#[test]
fn erreur_a_l_execution_dans_la_vue() {
    let p = Program::new("view A {\n    Text(inconnu)\n}\n");
    let s = surface(p.view("A"));
    let t = s.texts();
    assert!(t[0].starts_with("2:10") && t[0].contains("inconnu"), "{t:?}");
}

#[test]
fn type_d_etat_verifie() {
    let p = Program::new("view A {\n    @State var n: Int = \"x\"\n    Text(\"\\(n)\")\n}\n");
    let s = surface(p.view("A"));
    assert!(s.texts()[0].contains("`Int` attendu"), "{:?}", s.texts());
}

#[test]
fn rechargement_garde_les_etats() {
    let v1 = "view A {\n    @State var n = 0\n    Button(\"n = \\(n)\") {\n        n += 1\n    }\n}\n";
    let p = Program::new(v1);
    let mut s = surface(p.view("A"));
    click_first_button(&mut s);
    click_first_button(&mut s);
    assert_eq!(s.texts(), ["n = 2"]);
    // Nouveau texte, nouvel état : `n` garde sa valeur, `m` prend la sienne.
    let v2 = "view A {\n    @State var n = 0\n    @State var m = 10\n    Button(\"n + m = \\(n + m)\") {\n        n += 1\n    }\n}\n";
    p.reload(v2).unwrap();
    s.frame();
    assert_eq!(s.texts(), ["n + m = 12"]);
    // Un fichier faux : l'ancien reste.
    let e = p.reload("view A {\n    Text(\n}\n").unwrap_err();
    assert!(!e.is_empty());
    s.frame();
    assert_eq!(s.texts(), ["n + m = 12"]);
}

#[test]
fn if_foreach_et_actions_sur_tableau() {
    let src = r#"
view A {
    @State var items = [1, 2]
    @State var vide = false

    VStack {
        Button("Ajouter") {
            items.append(items.count + 1)
            vide = items.isEmpty
        }
        if items.count > 2 {
            Text("beaucoup")
        } else {
            Text("peu")
        }
        ForEach(items) { x, i in
            Text("\(i) : \(x * 10)")
        }
        ForEach(0..<2) { k in
            Text("k\(k)")
        }
    }
}
"#;
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", messages(&p));
    let mut s = surface(p.view("A"));
    assert_eq!(s.texts(), ["Ajouter", "peu", "0 : 10", "1 : 20", "k0", "k1"]);
    click_first_button(&mut s);
    assert_eq!(
        s.texts(),
        ["Ajouter", "beaucoup", "0 : 10", "1 : 20", "2 : 30", "k0", "k1"]
    );
}

#[test]
fn erreur_dans_une_action() {
    let p = Program::new("view A {\n    Button(\"x\") {\n        n = 1\n    }\n}\n");
    let mut s = surface(p.view("A"));
    click_first_button(&mut s);
    let e = Program::take_runtime_error().expect("une erreur");
    assert_eq!(e.span.line, 3, "{e}");
}

#[test]
fn deux_vues_ont_chacune_leurs_etats() {
    let src = r#"
view A {
    HStack {
        B
        C
    }
}
view B {
    @State var n = 1
    Text("b\(n)")
}
view C {
    @State var n = "c"
    Text(n)
}
"#;
    let p = Program::new(src);
    let s = surface(p.view("A"));
    assert_eq!(s.texts(), ["b1", "c"]);
}

#[test]
fn impression_canonique() {
    let (m, e) = parse("view A{Text(\"x\").padding(4).font(.title)}");
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(
        print(&m),
        "view A {\n    Text(\"x\")\n        .padding(4)\n        .font(.title)\n}\n"
    );
}

#[test]
fn multiline_record_alone_and_in_array() {
    use veka_lang::ast::ExprKind;
    for src in [
        "{\n  a: 1,\n  b: \"x\",\n}",
        "{\n  a: 1\n  ,\n  b: 2 }",
        "[\n{\n a: 1 },\n{ a: 2 }\n]",
    ] {
        assert!(veka_lang::parse_expr(src).is_ok(), "{src}");
    }
    let e = veka_lang::parse_expr("{\n  a: 1,\n  b: 2,\n}").unwrap();
    assert!(matches!(e.kind, ExprKind::Record(f) if f.len() == 2));
}

/// Un appel système avec des arguments constants (`readFile("x")`, `launchFiles()`) n'est pas une
/// constante : il est relu à chaque évaluation.
#[test]
fn system_calls_are_never_constant() {
    use std::cell::Cell;
    use std::rc::Rc;
    struct Counter(Cell<i64>);
    impl veka_lang::System for Counter {
        fn call(&self, name: &str, _: &[veka_lang::Val]) -> Option<Result<veka_lang::Val, String>> {
            (name == "readFile").then(|| {
                self.0.set(self.0.get() + 1);
                Ok(veka_lang::Val::from(format!("lu {}", self.0.get()).as_str()))
            })
        }
    }
    let p = Program::new("view A {\n    @State var n = 0\n    Text(readFile(\"x\"))\n}\n");
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.set_system(Rc::new(Counter(Cell::new(0))));
    let mut s = surface(p.view("A"));
    let first = s.texts();
    p.set_model(p.model());
    s.frame();
    assert_ne!(s.texts(), first, "le texte aurait dû être relu");
}

/// `prefix.name(…)` calls the system function `"prefix.name"` once a plugin has the prefix; a local
/// name of that name still wins, and an unknown prefix is an error of the file.
#[test]
fn plugin_functions() {
    use std::rc::Rc;
    struct Plugin;
    impl veka_lang::System for Plugin {
        fn call(&self, name: &str, args: &[veka_lang::Val]) -> Option<Result<veka_lang::Val, String>> {
            match name {
                "testplug.greet" => Some(Ok(veka_lang::Val::from(format!("Hello {}", args[0]).as_str()))),
                "testplug.fail" => Some(Err("no".into())),
                _ => None,
            }
        }
    }
    let src = "func hi(n: String) -> String { testplug.greet(n) }\nview A {\n    VStack {\n        Text(hi(\"Ada\"))\n        Text(testplug.greet(\"Bob\"))\n    }\n}\nview B {\n    Text(testplug.fail())\n}\nview C {\n    Text(testplug.missing())\n}\n";
    let before = Program::new(src);
    assert!(
        messages(&before).iter().any(|m| m.contains("`testplug` inconnu")),
        "{:?}",
        messages(&before)
    );
    veka_lang::add_plugin_prefix("testplug");
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.set_system(Rc::new(Plugin));
    let s = surface(p.view("A"));
    assert_eq!(s.texts(), ["Hello Ada", "Hello Bob"]);
    let s = surface(p.view("B"));
    assert!(
        s.texts().iter().any(|t| t.contains("`testplug.fail` : no")),
        "{:?}",
        s.texts()
    );
    let s = surface(p.view("C"));
    assert!(
        s.texts()
            .iter()
            .any(|t| t.contains("n'a pas de fonction `missing`")),
        "{:?}",
        s.texts()
    );
}

/// `use prefix`: the views of a plugin written without their prefix give the same calls as the full names;
/// a view of the file wins; a name of two used plugins, or of a used plugin and Veka, is an error; a file
/// without `use` is unchanged.
#[test]
fn plugin_short_names() {
    use std::cell::RefCell;
    use std::rc::Rc;
    struct Views(RefCell<Vec<String>>);
    impl veka_lang::System for Views {
        fn call(&self, _: &str, _: &[veka_lang::Val]) -> Option<Result<veka_lang::Val, String>> {
            None
        }
        fn view(
            &self,
            name: &str,
            args: &[(Option<String>, veka_lang::Val)],
            children: Vec<veka_ui::Element>,
        ) -> Option<Result<veka_ui::Element, String>> {
            let args: Vec<String> = args
                .iter()
                .map(|(l, v)| format!("{}: {v}", l.as_deref().unwrap_or("_")))
                .collect();
            let line = format!("{name}({})", args.join(", "));
            self.0.borrow_mut().push(line.clone());
            let mut items = vec![veka_ui::views::Text(line)];
            items.extend(children);
            Some(Ok(veka_ui::views::stack(veka_ui::Axis::Vertical, None, items)))
        }
    }
    veka_lang::add_plugin_views("shorta", ["Scene", "Entity", "Divider", "Both", "Local"]);
    veka_lang::add_plugin_views("shortb", ["Both"]);
    let shown = |src: &str| {
        let p = Program::new(src);
        assert!(p.errors().is_empty(), "{:?}", p.errors());
        let views = Rc::new(Views(RefCell::new(Vec::new())));
        p.set_system(views.clone());
        let texts = surface(p.view("A")).texts();
        let calls = views.0.borrow().clone();
        (texts, calls)
    };
    let short = shown(
        "use shorta\nview A {\n    Scene(name: \"s\") {\n        ForEach([1, 2]) { i in\n            Entity(id: i)\n        }\n        Local()\n    }\n}\nview Local {\n    Text(\"mine\")\n}\n",
    );
    let full = shown(
        "view A {\n    shorta.Scene(name: \"s\") {\n        ForEach([1, 2]) { i in\n            shorta.Entity(id: i)\n        }\n        Local()\n    }\n}\nview Local {\n    Text(\"mine\")\n}\n",
    );
    assert_eq!(short, full);
    assert_eq!(
        short.0,
        [
            "shorta.Scene(name: s)",
            "shorta.Entity(id: 1)",
            "shorta.Entity(id: 2)",
            "mine"
        ]
    );

    let errors = |src: &str| messages(&Program::new(src));
    let both = errors("use shorta\nuse shortb\nview A {\n    Both()\n}\n");
    assert!(
        both.iter()
            .any(|m| m.contains("`Both` est une vue de plusieurs plugins (`shorta.Both`, `shortb.Both`)")),
        "{both:?}"
    );
    // The full name settles it.
    assert!(errors("use shorta\nuse shortb\nview A {\n    shortb.Both()\n}\n").is_empty());
    let veka = errors("use shorta\nview A {\n    Divider()\n}\n");
    assert!(
        veka.iter()
            .any(|m| m.contains("`Divider` est une vue de Veka et de `shorta`")),
        "{veka:?}"
    );
    let unknown = errors("use nope\nview A {\n    Text(\"x\")\n}\n");
    assert!(
        unknown
            .iter()
            .any(|m| m.contains("`use nope` : aucun plugin activé")),
        "{unknown:?}"
    );
    // Without `use`: a short name is still unknown, and `Divider` is Veka's.
    assert!(!errors("view A {\n    Scene()\n}\n").is_empty());
    assert!(errors("view A {\n    Divider()\n}\n").is_empty());
    // `use` is printed back.
    let (m, e) = veka_lang::parse("use shorta\nview A {\n    Scene()\n}\n");
    assert!(e.is_empty(), "{e:?}");
    assert!(
        veka_lang::print(&m).starts_with("use shorta\n"),
        "{}",
        veka_lang::print(&m)
    );
}

/// `PluginView(name:)`: the view of a plugin named by a value, as Veka Editor shows the panels of plugins
/// (a tab of a `TabView` made by `ForEach`).
#[test]
fn plugin_views_named_by_a_value() {
    use std::rc::Rc;
    struct Panels;
    impl veka_lang::System for Panels {
        fn call(&self, name: &str, _: &[veka_lang::Val]) -> Option<Result<veka_lang::Val, String>> {
            (name == "pluginPanels").then(|| {
                Ok(veka_lang::Val::from(vec![veka_lang::Val::record([
                    ("id", veka_lang::Val::from("tmb/pp/inspector")),
                    ("title", veka_lang::Val::from("Inspector")),
                    ("view", veka_lang::Val::from("pp.Inspector")),
                ])]))
            })
        }
        fn view(
            &self,
            name: &str,
            _: &[(Option<String>, veka_lang::Val)],
            _: Vec<veka_ui::Element>,
        ) -> Option<Result<veka_ui::Element, String>> {
            (name == "pp.Inspector").then(|| Ok(veka_ui::views::Text("the inspector")))
        }
    }
    let src = "view A {\n    @State var tab = \"tmb/pp/inspector\"\n    let panels = pluginPanels(\"\")\n    TabView(selection: $tab) {\n        Text(\"preview\").tabItem(\"Preview\").tag(\"preview\")\n        ForEach(panels) { p in\n            PluginView(name: p.view).tabItem(p.title).tag(p.id)\n        }\n    }\n}\nview B {\n    PluginView(name: \"pp.Missing\")\n}\n";
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    p.set_system(Rc::new(Panels));
    let s = surface(p.view("A"));
    assert!(
        s.texts().contains(&"the inspector".to_string()),
        "{:?}",
        s.texts()
    );
    assert!(s.texts().contains(&"Inspector".to_string()), "{:?}", s.texts());
    let s = surface(p.view("B"));
    assert!(
        s.texts().iter().any(|t| t.contains("`pp.Missing`")),
        "{:?}",
        s.texts()
    );
}

#[test]
fn what_was_expected_agrees_in_gender() {
    let first = |src: &str| Program::new(src).errors()[0].to_string();
    let e = first("view App {\n    let x = )\n}\n");
    assert!(e.contains("une expression attendue"), "{e}");
    let e = first("view 3 {\n}\n");
    assert!(e.contains("le nom de la vue attendu,"), "{e}");
}

const DRAWN: &str = "view Dial {
    @State var count = 0

    Button {
        count += 1
    } label: {
        Circle()
            .fill(.Accent)
            .frame(width: 60, height: 60)
        Text(\"Count \\(count)\")
    }
        .buttonStyle(.plain)
}
";

/// `Button { … } label: { … }`: the button shows its own views, side by side, and stays one button.
#[test]
fn a_button_shows_its_own_drawing() {
    let p = Program::new(DRAWN);
    assert!(p.errors().is_empty(), "{:?}", messages(&p));
    let mut s = surface(p.view("Dial"));
    let shown = |s: &Surface| s.rects_of("Button")[0];
    assert!(
        shown(&s).height() >= 60.0 && shown(&s).width() > 90.0,
        "{:?}",
        shown(&s)
    );
    click_first_button(&mut s);
    click_first_button(&mut s);
    let e = s.accessibility_elements();
    assert!(p.errors().is_empty(), "{:?}", messages(&p));
    let tree = format!("{e:?}");
    assert!(s.texts().iter().any(|t| t.contains("Count 2")), "{tree}");
    // The source comes back as it was written.
    assert_eq!(print(&parse(DRAWN).0), DRAWN);
}

#[test]
fn a_label_is_for_a_button_without_a_title() {
    let error = |body: &str| messages(&Program::new(&format!("view V {{\n{body}\n}}\n"))).join("\n");
    assert!(error("Button(\"A\") { } label: { Circle() }").contains("pas les deux"));
    assert!(error("VStack { } label: { Circle() }").contains("seul un `Button`"));
    assert!(error("Button { } label: { Circl() }").contains("vue `Circl` inconnue"));
    assert!(error("Button { } label: { Circle().fill(nope) }").contains("`nope` inconnu"));
    assert_eq!(error("Button(role: .cancel) { } label: { Text(\"A\") }"), "");
}

/// `.opacity(…)` on a color received by a view, on a token and on a gradient.
#[test]
fn every_color_takes_an_opacity() {
    let p = Program::new(
        "view Dot {
    @Param var ink: Color = #000000
    let soft = ink.opacity(0.5)
    HStack {
        Rectangle().fill(soft).frame(width: 10, height: 10)
        Rectangle().fill(soft.opacity(0.5)).frame(width: 10, height: 10)
        Rectangle().fill(.Accent.opacity(0.5)).frame(width: 10, height: 10)
        Rectangle().fill(.Blue.secondary.opacity(0.5)).frame(width: 10, height: 10)
        Rectangle().fill(LinearGradient([ink, .Blue]).opacity(0.5)).frame(width: 10, height: 10)
        Canvas { ctx, size in
            ctx.fill(Circle(), in: [0, 0, 10, 10], with: ink.opacity(0.25))
        }
    }
}
view App {
    VStack {
        Dot(ink: #FF0000)
        Dot(ink: .red)
        Dot(ink: .Accent)
    }
}
",
    );
    assert!(p.errors().is_empty(), "{:?}", messages(&p));
    let s = surface(p.view("App"));
    assert!(p.errors().is_empty(), "{:?}", messages(&p));
    let list = s.draw_list().to_string();
    assert!(
        list.contains("rgba(1 0 0 0.5)") && list.contains("rgba(1 0 0 0.25)"),
        "{list}"
    );
    let p = Program::new("view App {\n    Rectangle().fill(.Accent.opacity(\"a\"))\n}\n");
    let _ = surface(p.view("App"));
    assert!(
        messages(&p).join("\n").contains("un nombre attendu"),
        "{:?}",
        messages(&p)
    );
}
