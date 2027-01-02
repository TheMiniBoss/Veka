//! Loops, `switch`, dictionaries, `nil`, `var` and the functions of views and classes.

use veka_lang::{Program, parse, print};
use veka_ui::prelude::*;
use veka_ui::{InputEvent, PointerButton};

fn errors(src: &str) -> Vec<String> {
    Program::new(src)
        .errors()
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn open(src: &str) -> Surface {
    let (module, _) = parse(src);
    let text = print(&module);
    let (again, e) = parse(&text);
    assert!(e.is_empty(), "{text}\n{e:?}");
    assert_eq!(again, module, "{text}");
    let p = Program::new(src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    s
}

fn click(s: &mut Surface) {
    let position = s.rects_of("Button")[0].center();
    let button = PointerButton::Primary;
    s.handle(InputEvent::PointerDown { position, button });
    s.handle(InputEvent::PointerUp { position, button });
    s.frame();
}

/// Runs `action` in a view with a state `out = ""` and the declarations `decls`; gives `out`.
fn run(decls: &str, action: &str) -> Result<String, String> {
    let src = format!(
        "view App {{\n    @State var out = \"\"\n    {decls}\n    VStack {{\n        Text(\"=\" + out)\n        \
         Button(\"Go\") {{\n{action}\n        }}\n    }}\n}}\n"
    );
    let mut s = open(&src);
    let _ = Program::take_runtime_error();
    click(&mut s);
    match Program::take_runtime_error() {
        Some(d) => Err(d.message),
        None => Ok(s.texts()[0][1..].to_string()),
    }
}

fn out(action: &str) -> String {
    run("", action).unwrap_or_else(|e| panic!("{action}\n{e}"))
}

fn fails(decls: &str, action: &str, with: &str) {
    let e = run(decls, action).expect_err(action);
    assert!(e.contains(with), "{e}");
}

#[test]
fn for_goes_through_every_collection() {
    assert_eq!(out("for i in 0..<4 { out += \"\\(i)\" }"), "0123");
    assert_eq!(out("for x in [\"a\", \"b\"] { out += x }"), "ab");
    assert_eq!(out("for c in \"héo\" { out = c + out }"), "oéh");
    assert_eq!(
        out("for (k, v) in [\"b\": 1, \"a\": 2] { out += \"\\(k)\\(v) \" }"),
        "b1 a2 "
    );
    assert_eq!(
        out("for p in [\"b\": 1] { out = \"\\(p.key)=\\(p.value)\" }"),
        "b=1"
    );
    assert_eq!(
        out("for (i, x) in [\"a\", \"b\"].enumerated() { out += \"\\(i)\\(x)\" }"),
        "0a1b"
    );
    fails("", "for x in 3 { out = \"?\" }", "`for` goes through");
}

#[test]
fn while_break_and_continue() {
    assert_eq!(
        out(
            "var n = 0\nwhile true {\nn += 1\nif n == 2 { continue }\nif n > 4 { break }\nout += \"\\(n)\"\n}"
        ),
        "134"
    );
    // `break` only leaves the loop it is in.
    assert_eq!(
        out("for a in 1...3 {\nfor b in 1...3 {\nif b == a { break }\nout += \"\\(a)\\(b) \"\n}\n}"),
        "21 31 32 "
    );
    // `return` ends the action.
    assert_eq!(
        out("for a in 1...3 {\nif a == 2 { return }\nout += \"\\(a)\"\n}\nout = \"no\""),
        "1"
    );
}

#[test]
fn an_endless_loop_is_stopped() {
    fails("", "while true { }", "this loop still runs");
    // The next one runs.
    assert_eq!(out("for i in 0..<300 { out = \"\\(i)\" }"), "299");
}

#[test]
fn switch_picks_the_first_case() {
    let pick = |v: &str| {
        out(&format!(
            "switch {v} {{\ncase 1, 2: out = \"few\"\ncase 3..<10:\nout = \"some\"\ncase \"x\": out = \"text\"\ncase .big: out = \"big\"\ncase nil: out = \"nil\"\ndefault: out = \"other\"\n}}"
        ))
    };
    assert_eq!(pick("2"), "few");
    assert_eq!(pick("3"), "some");
    assert_eq!(pick("10"), "other");
    assert_eq!(pick("nil"), "nil");
    assert_eq!(out("switch 0.5 { case 0.0...1.0: out = \"in\" }"), "in");
    // `break` leaves the `switch`, and the loop goes on.
    assert_eq!(
        out("for i in 0..<3 {\nswitch i {\ncase 1: break\ndefault: out += \"\\(i)\"\n}\n}"),
        "02"
    );
}

#[test]
fn switch_on_a_text_or_a_symbol() {
    assert_eq!(
        out("switch \"x\" { case \"y\": out = \"1\"\ncase \"x\": out = \"2\" }"),
        "2"
    );
    assert_eq!(
        out("let s = .big\nswitch s { case .small: out = \"1\"\ncase .big: out = \"2\" }"),
        "2"
    );
}

#[test]
fn switch_among_views() {
    let s = open(
        "view App {\n    @State var n = 2\n    VStack {\n        switch n {\n        case 1: Text(\"one\")\n        \
         case 2:\n            Text(\"two\")\n            Text(\"2\")\n        default: Text(\"many\")\n        }\n    }\n}\n",
    );
    assert_eq!(s.texts(), ["two", "2"]);
}

#[test]
fn dictionaries() {
    let d = "@State var ages: [String: Int] = [\"Ana\": 3]";
    assert_eq!(
        run(
            d,
            "ages[\"Bo\"] = 4\nages[\"Ana\"] += 1\nout = \"\\(ages) \\(ages.count)\""
        )
        .unwrap(),
        "[Ana: 4, Bo: 4] 2"
    );
    assert_eq!(run(d, "out = \"\\(ages[\"Zoé\"] ?? 9)\"").unwrap(), "9");
    assert_eq!(
        run(d, "ages[\"Ana\"] = nil\nout = \"\\(ages.isEmpty)\"").unwrap(),
        "true"
    );
    assert_eq!(
        run(d, "ages.removeValue(forKey: \"Ana\")\nout = \"\\(ages)\"").unwrap(),
        "[:]"
    );
    assert_eq!(
        out("let d = [2: \"b\", 1: \"a\"]\nout = \"\\(d.keys) \\(d.values)\""),
        "[2, 1] [b, a]"
    );
    assert_eq!(
        out("out = \"\\([\"a\": 1, \"b\": 2] == [\"b\": 2, \"a\": 1])\""),
        "true"
    );
    fails("", "let d = [1.5: 2]", "the key of a dictionary");
    let e = errors("view App {\n    let d = [\"a\": 1, 2]\n    Text(\"\")\n}\n");
    assert!(e[0].contains("the value of this key"), "{e:?}");
    // The type written is checked.
    let p = Program::new(
        "view App {\n    @State var d: [String: Int] = [\"a\": \"b\"]\n    Text(\"\\(d)\")\n}\n",
    );
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    assert!(s.texts()[0].contains("[String: Int]"), "{:?}", s.texts());
}

#[test]
fn parts_of_a_value_change() {
    let d = "@State var list = [{ name: \"a\", tags: [1] }, { name: \"b\", tags: [2] }]";
    assert_eq!(
        run(
            d,
            "list[1].name = \"c\"\nlist[0].tags.append(5)\nout = \"\\(list)\""
        )
        .unwrap(),
        "[{ name: a, tags: [1, 5] }, { name: c, tags: [2] }]"
    );
    fails(d, "list[2].name = \"c\"", "index 2 out of the array");
    fails(d, "list[0].nam = \"c\"", "no field `nam`");
    // A copy does not change with its source.
    assert_eq!(
        out("var a = [1]\nlet b = a\na.append(2)\nout = \"\\(a)\\(b)\""),
        "[1, 2][1]"
    );
}

#[test]
fn nil_and_optionals() {
    let d = "@State var who: String? = nil";
    assert_eq!(run(d, "who = \"Ana\"\nout = who ?? \"nobody\"").unwrap(), "Ana");
    assert_eq!(run(d, "if who == nil { out = \"nobody\" }").unwrap(), "nobody");
    fails(d, "who = 3", "`String?` is expected");
    fails("@State var n = 1", "n = nil", "cannot take a nil");
    assert_eq!(
        run("@State var n: Int? = 1", "n = nil\nout = \"\\(n ?? 0)\"").unwrap(),
        "0"
    );
    assert_eq!(
        out("out = \"\\(Int(\"12\") ?? 0) \\(Int(\"x\") ?? 0) \\([].first ?? 7)\""),
        "12 0 7"
    );
    assert_eq!(out("out = \"\\(nil ?? 1 + 2 == 3)\""), "true");
}

#[test]
fn only_a_var_changes() {
    assert_eq!(out("var n: Float = 1\nn += 1\nout = \"\\(n)\""), "2.0");
    assert_eq!(out("var n = 0\nwithAnimation { n = 5 }\nout = \"\\(n)\""), "5");
    fails("", "let n = 1\nn = 2", "declare it with `var`");
    fails("", "for i in 0..<2 { i = 3 }", "declare it with `var`");
    fails(
        "",
        "var n = 1\nn = \"a\"",
        "`n` is a Int, it cannot take a String",
    );
}

#[test]
fn functions_of_a_view_change_its_states() {
    let d = "@State var n = 1\n    func add(by: Int) {\n        n += by\n        if n > 5 { return }\n        \
             out = label()\n    }\n    func label() -> String { \"n=\\(n)\" }";
    assert_eq!(run(d, "add(by: 2)").unwrap(), "n=3");
    assert_eq!(run(d, "add(8)").unwrap(), "");
    // It does not see what its caller declares.
    fails(
        "func f() { out = secret }",
        "let secret = \"s\"\nf()",
        "unknown `secret`",
    );
    fails("func f() { f() }", "f()", "too many nested calls");
}

#[test]
fn a_view_does_not_change_while_it_is_described() {
    let p = Program::new(
        "view App {\n    @State var n = 1\n    func bad() -> Int {\n        n += 1\n        return n\n    }\n    Text(\"\\(bad())\")\n}\n",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let mut s = Surface::new(p.view("App"));
    s.resize(Size::new(400.0, 400.0), 1.0);
    s.frame();
    assert!(
        s.texts()[0].contains("does not change its states"),
        "{:?}",
        s.texts()
    );
}

#[test]
fn functions_of_a_class() {
    let mut s = open(
        "@Observable class Cart {\n    var items: [String: Int] = [:]\n    var last: String? = nil\n\n    \
         func add(name: String) {\n        items[name] = (items[name] ?? 0) + 1\n        self.last = name\n    }\n\n    \
         func total() -> Int {\n        var n = 0\n        for (_, count) in items { n += count }\n        return n\n    }\n}\n\n\
         view App {\n    @State var cart = Cart()\n    VStack {\n        Text(\"\\(cart.total()) \\(cart.last ?? \"-\")\")\n        \
         Button(\"Add\") {\n            cart.add(\"pen\")\n            cart.add(\"ink\")\n            cart.add(\"pen\")\n        }\n    }\n}\n",
    );
    assert_eq!(s.texts()[0], "0 -");
    click(&mut s);
    assert_eq!(s.texts()[0], "3 pen");
}

#[test]
fn functions_of_a_file_loop_too() {
    let s = open(
        "func sum(list: [Int]) -> Int {\n    var n = 0\n    for x in list { n += x }\n    return n\n}\n\n\
         func size(n: Int) -> String {\n    switch n {\n    case 0: \"none\"\n    case 1...3: \"few\"\n    default: \"many\"\n    }\n}\n\n\
         func even(list: [Int]) -> [Int] {\n    list.filter { x in\n        if x == 0 { return false }\n        return x % 2 == 0\n    }\n}\n\n\
         view App {\n    Text(\"\\(sum([1, 2, 3])) \\(size(2)) \\(size(8)) \\(even([0, 1, 2]))\")\n}\n",
    );
    assert_eq!(s.texts(), ["6 few many [2]"]);
}

#[test]
fn what_is_out_of_place_is_reported() {
    let in_view = |body: &str| {
        errors(&format!(
            "view App {{\n    @State var n = 0\n    {body}\n    Text(\"\")\n}}\n"
        ))
    };
    for (body, with) in [
        (
            "for x in 0..<3 { Text(\"\") }",
            "`ForEach(list) { x in … }` repeats views",
        ),
        ("while true { Text(\"\") }", "only go in an action"),
        ("var x = 1", "`var` only goes in an action"),
        ("Button(\"\") { break }", "`break` only goes in"),
        ("Button(\"\") { for x in 0..<3 { n = xx } }", "unknown `xx`"),
        ("Button(\"\") { continue }", "`continue` only goes in"),
        ("func n() { }", "declared twice"),
    ] {
        let e = in_view(body);
        assert!(e.iter().any(|e| e.contains(with)), "{body}: {e:?}");
    }
    let e = errors("func f() -> Int { let x = 1 }\nview App { Text(\"\") }\n");
    assert!(e[0].contains("must be a value"), "{e:?}");
}

#[test]
fn words_of_the_language_stay_usable_as_names() {
    let d = "@State var default = 1\n    @State var switch = false";
    assert_eq!(
        run(
            d,
            "default += 1\nswitch.toggle()\nswitch = !switch\nout = \"\\(default)\\(switch)\""
        )
        .unwrap(),
        "2false"
    );
}

#[test]
fn a_canvas_draws_in_a_loop() {
    let s = open(
        "view App {\n    Canvas { ctx, size in\n        var x = 0.0\n        for i in 0..<3 {\n            \
         if i == 1 { continue }\n            ctx.fill(Path.circle(x: x, y: 5, radius: 4), .blue)\n            x += 10.0\n        }\n    }\n    .frame(100, 100)\n}\n",
    );
    drop(s);
    assert_eq!(Program::take_runtime_error(), None);
}

#[test]
fn a_list_grows_in_place() {
    // 20 000 items: copied at each step, it would take minutes.
    assert_eq!(
        out(
            "var l = []\nvar d = [:]\nfor i in 0..<20000 {\nl.append(i)\nd[i] = i\n}\nout = \"\\(l.count) \\(d.count)\""
        ),
        "20000 20000"
    );
}
