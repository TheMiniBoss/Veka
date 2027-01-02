use veka_lang::{Severity, design::check};

fn rules(source: &str) -> Vec<&'static str> {
    check(source, &[])
        .into_iter()
        .map(|f| {
            assert_eq!(f.diagnostic.severity, Severity::Warning);
            f.rule
        })
        .collect()
}

#[test]
fn token_fixes_preserve_utf8_crlf_and_comments() {
    let src =
        "view App {\r\n Text(\"café ☕\").padding(horizontal: 1_2, vertical: 13).cornerRadius(8.0)\r\n}";
    let findings = check(src, &[]);
    assert_eq!(findings.len(), 3);
    assert_eq!(&src[findings[0].range.clone()], "1_2");
    assert_eq!(findings[0].diagnostic.span.line, 2);
    assert!(findings[1].replacement.is_none());
    let mut fixed = src.to_string();
    for f in findings.into_iter().rev() {
        if let Some(token) = f.replacement {
            fixed.replace_range(f.range, &token);
        }
    }
    assert_eq!(fixed, src.replace("1_2", ".medium").replace("8.0", ".medium"));
    assert_eq!(rules(&fixed), ["VG-SPACING-01"]);
}

#[test]
fn exceptions_only_apply_to_real_line_comments() {
    let src = r#"view App {
 Text("// veka: allow(VG-SPACING-01)").padding(12)
 // veka: allow(VG-SPACING-01)
 Text("A").padding(8).cornerRadius(4)
 Text("B").padding(8) // veka: allow(VG-SPACING-01)
 /* // veka: allow(VG-SPACING-01) */
 Text("C").padding(8)
}"#;
    assert_eq!(rules(src), ["VG-SPACING-01", "VG-RADIUS-01", "VG-SPACING-01"]);
    assert_eq!(check(src, &["VG-SPACING-01".into()]).len(), 1);
    assert!(rules("view App { Text(").is_empty());
}

#[test]
fn decisions_are_scoped() {
    let src = r#"view App {
 @State var open = true
 VStack {
 if open { Button("Save") {}.buttonStyle(.prominent) }
 else { Button("Edit") {}.buttonStyle(.prominent) }
 Button("OK") {}.buttonStyle(.prominent)
 }.sheet(isPresented: $open) {
 Button("Done") { open = false }.buttonStyle(.prominent)
 }.alert("Remove?", isPresented: $open) {
 Button("Delete", role: .destructive) {}
 }
}"#;
    assert_eq!(rules(src), ["VG-WRITING-01", "VG-BUTTON-01", "VG-ALERT-02"]);
    let safe = src
        .replace("open = false", "")
        .replace("role: .destructive", "role: .cancel");
    assert_eq!(rules(&safe), ["VG-WRITING-01", "VG-BUTTON-01", "VG-SHEET-01"]);
}

#[test]
fn measures_colors_motion_and_toolbars() {
    let src = r#"view App {
 VStack(spacing: 8){
 Text("A").font(.body).foregroundStyle(#123456)
 Text("B").font(.title)
 Text("C").font(.caption)
 Text("D").font(.headline)
 Text("E").font(custom: "Inter", size: 16)
 Circle().fill(.danger).tint(.Red).material(.abstractWaves(chroma: .always))
 Circle().tint(.Blue).material(.abstractWaves(chroma: .always))
 Image(systemName: "star").symbolEffect(.bounce, value: count)
 Image(systemName: "star").symbolEffect(.bounce, value: count)
 Text("F").animation(.linear(1).repeatForever(),value: count).ignoreReduceMotion()
 Button("") {}
 }.toolbar{
 Button("A") {}
 Button("B") {}
 Button("C") {}
 Button("D") {}
 Button("E") {}
 Button("F") {}
 }
}"#;
    assert_eq!(
        rules(src),
        [
            "VG-SPACING-01",
            "VG-COLOR-04",
            "VG-TYPE-02",
            "VG-TYPE-01",
            "VG-COLOR-03",
            "VG-COLOR-02",
            "VG-COLOR-01",
            "VG-MOTION-02",
            "VG-MOTION-01",
            "VG-MOTION-03",
            "VG-BUTTON-02",
            "VG-TOOLBAR-01"
        ]
    );
}

#[test]
fn separate_tabs_and_member_animation() {
    let src = r#"view App {
 TabView {
 Button("Save") {}.buttonStyle(.prominent).tabItem("One")
 Button("Send") {}.buttonStyle(.prominent).tabItem("Two")
 }.animation(.linear(1).repeatForever, value: true)
 }"#;
    assert_eq!(rules(src), ["VG-MOTION-01"]);
}

/// A button with its own drawing needs a name: a text in it, or `.accessibilityLabel`.
#[test]
fn a_drawn_button_needs_a_name() {
    let button = |label: &str, after: &str| {
        rules(&format!(
            "view App {{\n Button {{ }} label: {{\n {label}\n }}{after}\n}}"
        ))
    };
    assert_eq!(button("Circle()", ""), ["VG-BUTTON-02"]);
    assert_eq!(
        button("ZStack { Circle() }", ".buttonStyle(.plain)"),
        ["VG-BUTTON-02"]
    );
    assert!(button("HStack { Circle()\n Text(\"Play\") }", "").is_empty());
    assert!(button("Circle()", ".accessibilityLabel(\"Play\")").is_empty());
    assert!(button("Circle()", ".buttonStyle(.plain).accessibilityLabel(\"Play\")").is_empty());
}

#[test]
fn dated_screens_are_reported() {
    let src = r#"view App {
 @State var items = [1, 2]
 @State var open = true
 VStack {
  HStack {
   Button("Add") {}
   Button("Edit") {}.padding(.small)
   Button("Refresh") {}
   if open { Button("Export") {} } else { Button("Import") {} }
  }
  Divider()
  VStack { Text("Total") }.padding(.medium).background(.gray.opacity(0.2))
  Divider()
  ForEach(items) { i in
   HStack {
    Text("Row")
    Button("Edit") {}
    Button("Delete") {}
   }
   Divider()
  }
  Divider()
 }
}"#;
    assert_eq!(
        rules(src),
        [
            "VG-MODERN-04",
            "VG-MODERN-06",
            "VG-MODERN-03",
            "VG-MODERN-05",
            "VG-MODERN-05"
        ]
    );
}

#[test]
fn what_only_resembles_a_dated_screen_is_not() {
    // A calculator, a tool bar of symbols, a menu on each row, one action per row, a gray tag.
    let src = r#"view App {
 @State var items = [1, 2]
 @State var open = true
 VStack {
  HStack { Button("7") {}; Button("8") {}; Button("9") {}; Button("÷") {} }
  HStack {
   Button("Bold", systemImage: "bold") {}
   Button("Italic", systemImage: "italic") {}
   Button("Underline", systemImage: "underline") {}
   Button("Link", systemImage: "link") {}
  }
  Divider()
  ForEach(items) { i in
   HStack {
    if open { Button("Open") {} } else { Button("Close") {} }
    Menu("More") { Button("Rename") {}; Button("Delete") {} }
    Text("Tag").background(.gray)
   }
  }
 }
}"#;
    let src = src.replace("; ", "\n");
    assert!(
        veka_lang::design::check(&src, &[]).is_empty(),
        "{:?}",
        rules(&src)
    );
}

#[test]
fn another_look_than_abstract_waves_is_asked_for() {
    let src = r#"view App {
 VStack {
  Text("A").backdropBlur()
  Text("B").material(.panel)
  Text("C").material(.abstractWaves(chroma: .always))
 }
}"#;
    assert_eq!(rules(src), ["VG-MODERN-09"]);
    assert!(check(src, &["VG-MODERN-09".into()]).is_empty());
    let plugin = r#"view App { glass.Glass(shape: "circle") { Text("A") } }"#;
    assert_eq!(rules(plugin), ["VG-MODERN-09"]);
}
