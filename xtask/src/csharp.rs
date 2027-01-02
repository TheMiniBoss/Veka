//! The generated half of the C# bindings (`bindings/csharp`), written by `cargo xtask header`:
//!
//! - `Native.cs`: the types and the functions of `veka.h`, read from the sources of `veka-ffi`;
//! - `Views.cs`, `Modifiers.cs`, `Enums.cs`: a method per view and per modifier of the schema (the catalogue
//!   `.vk` and the C use), with its parameters typed, and the enums they take.
//!
//! A view added to the schema is thus in C# at the next `cargo xtask header`; CI refuses files out of date.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use quote::ToTokens;
use veka_ui::schema::{Children, Entry, EntryKind, ParamSpec, ValueType};

use crate::api::{Func, docs};

/// Written by hand in `bindings/csharp/Veka`, or only useful to Veka Editor.
const SKIPPED: [&str; 4] = ["Text", "animation", "codeHighlighting", "editorDocument"];

/// The names of the enums that their first parameter would name badly, by one of their parameters.
const ENUM_NAMES: [(&str, &str, &str); 24] = [
    ("accessibilityAddTraits", "traits", "AccessibilityTrait"),
    ("accessibilityElement", "children", "AccessibilityChildren"),
    ("accessibilityHeading", "level", "HeadingLevel"),
    ("alignmentGuide", "alignment", "StackAlignment"),
    ("aspectRatio", "contentMode", "ContentMode"),
    ("backdropBlur", "shape", "ClipShape"),
    ("background", "alignment", "Alignment"),
    ("background", "shape", "BackgroundShape"),
    ("confirmationDialog", "titleVisibility", "TitleVisibility"),
    ("contextMenu", "on", "ContextMenuTarget"),
    ("font", "style", "Font"),
    ("gridCellUnsizedAxes", "axes", "GridAxes"),
    ("imageScale", "scale", "ImageScale"),
    ("multilineTextAlignment", "alignment", "TextAlignment"),
    ("redacted", "reason", "RedactionReason"),
    ("strikethrough", "pattern", "LinePattern"),
    ("Button", "role", "ButtonRole"),
    ("ColorPicker", "channelRange", "ChannelRange"),
    ("CommandGroup", "replacing", "CommandPlacement"),
    ("DatePicker", "displayedComponents", "DateComponents"),
    ("TextField", "format", "NumberStyle"),
    ("ToolbarItem", "placement", "ToolbarPlacement"),
    ("TitleBar", "style", "WindowStyle"),
    ("WindowControls", "zoom", "ZoomButton"),
];

/// What `ValueType` does not say: the C# type of a parameter of `Any`, of a binding, or of a number that
/// takes the name of a token.
fn special_type(entry: &str, param: &ParamSpec) -> Option<&'static str> {
    Some(match (entry, param.name) {
        ("material", "material") | ("materialGroup", "material") => "Material",
        ("Grid", "horizontalSpacing" | "verticalSpacing")
        | ("LazyVGrid", "spacing" | "columnSpacing")
        | ("padding", "all" | "horizontal" | "vertical")
        | ("VStack" | "HStack" | "LazyVStack" | "LazyHStack" | "OverflowStack", "spacing") => "Spacing",
        ("cornerRadius", "radius") | ("RoundedRectangle", "cornerRadius") => "CornerRadius",
        ("containerRelativeFrame" | "ScrollView", "axes") | ("ViewThatFits", "in") => "Axes",
        ("Gauge" | "Slider" | "Stepper" | "TextField", "in") => "ValueRange",
        ("keyboardShortcut" | "onKeyPress", "key") => "Key",
        ("keyboardShortcut", "modifiers") => "KeyModifiers",
        ("DatePicker", "from" | "through") => "Value",
        ("ColorPicker", "selection") => "Binding<Color>",
        (_, "text" | "shortcut") if param.ty == ValueType::Binding => "Binding<string>",
        (_, "isPresented" | "isOn" | "isExpanded" | "columnVisibility") => "Binding<bool>",
        _ => return None,
    })
}

/// C# keywords and names that read badly as a parameter.
fn param_name(name: &str) -> &str {
    match name {
        "in" => "range",
        "private" => "isPrivate",
        "default" => "defaultValue",
        "event" => "eventName",
        n => n,
    }
}

fn pascal(name: &str) -> String {
    let mut out = String::new();
    let mut up = true;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            up = true;
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Documentation

/// `text` of a Rust or schema doc as the XML of C#: `` `code` `` becomes `<c>code</c>`.
fn xml(text: &str) -> String {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut out = String::new();
    for (i, part) in text.split('`').enumerate() {
        match i % 2 {
            0 => out.push_str(part),
            _ => write!(out, "<c>{part}</c>").expect("string"),
        }
    }
    out.trim().to_string()
}

fn doc(out: &mut String, indent: &str, text: &str) {
    if !text.is_empty() {
        writeln!(out, "{indent}/// <summary>{}</summary>", xml(text)).expect("string");
    }
}

fn capitalized(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn header(what: &str) -> String {
    format!(
        "// <auto-generated>\n// {what}\n// Generated by `cargo xtask header` (xtask/src/csharp.rs): do not edit by hand.\n\
         // </auto-generated>\n#nullable enable\n\n"
    )
}

// ---------------------------------------------------------------------------------------------
// Views and modifiers

/// The enums, by their list of values: the lists of the schema are shared by several parameters.
struct Enums {
    names: BTreeMap<&'static [&'static str], String>,
}

impl Enums {
    fn of(entries: &[&Entry]) -> Result<Self, String> {
        let mut names: BTreeMap<&'static [&'static str], String> = BTreeMap::new();
        let lists = || {
            entries.iter().flat_map(|e| {
                e.params.iter().filter_map(move |p| match p.ty {
                    ValueType::Enum(list) => Some((*e, p, list)),
                    _ => None,
                })
            })
        };
        for (e, p, list) in lists() {
            if let Some((_, _, name)) = ENUM_NAMES.iter().find(|(n, q, _)| *n == e.name && *q == p.name) {
                names.insert(list, (*name).to_string());
            }
        }
        for (e, p, list) in lists() {
            names.entry(list).or_insert_with(|| {
                if e.kind == EntryKind::Modifier {
                    pascal(e.name)
                } else {
                    pascal(e.name) + &pascal(p.name)
                }
            });
        }
        let mut seen = HashMap::new();
        for (list, name) in &names {
            if let Some(other) = seen.insert(name.clone(), list) {
                return Err(format!(
                    "two enums of C# are named {name} ({list:?} and {other:?}): name one in ENUM_NAMES"
                ));
            }
        }
        Ok(Self { names })
    }

    fn write(&self) -> String {
        let mut by_name: Vec<_> = self.names.iter().map(|(l, n)| (n, *l)).collect();
        by_name.sort();
        let mut out = header("The enums of Veka's views and modifiers.");
        out.push_str("namespace Veka;\n");
        for (name, list) in &by_name {
            writeln!(out, "\npublic enum {name}\n{{").expect("string");
            for v in tokens(list) {
                writeln!(out, "    {},", pascal(v)).expect("string");
            }
            out.push_str("}\n");
        }
        out.push_str("\ninternal static unsafe class EnumNames\n{\n");
        for (name, list) in &by_name {
            writeln!(
                out,
                "    internal static Value Value({name}? value) => value switch\n    {{\n        null => default,"
            )
            .expect("string");
            for v in tokens(list) {
                writeln!(
                    out,
                    "        {name}.{} => Veka.Value.Name(Utf8.Literal(\"{v}\"u8)),",
                    pascal(v)
                )
                .expect("string");
            }
            out.push_str("        _ => throw new ArgumentOutOfRangeException(nameof(value)),\n    };\n\n");
        }
        out.truncate(out.trim_end().len());
        out.push_str("\n}\n");
        out
    }
}

/// The values of an enum, without those that take a value after them (`numericText.value:`).
fn tokens(list: &[&'static str]) -> impl Iterator<Item = &'static str> {
    list.iter().copied().filter(|v| !v.ends_with(':'))
}

fn cs_type(enums: &Enums, entry: &str, p: &ParamSpec) -> String {
    if let Some(t) = special_type(entry, p) {
        return t.into();
    }
    match p.ty {
        ValueType::Bool => "bool",
        ValueType::Number => "double",
        ValueType::String => "string",
        ValueType::Color => "Color",
        ValueType::Paint => "Paint",
        ValueType::Theme => "Theme",
        ValueType::Enum(list) => return enums.names[list].clone(),
        ValueType::Action => "Action",
        ValueType::Animation => "Animation",
        ValueType::Transition => "Transition",
        ValueType::Material => "Material",
        ValueType::Binding => "Binding",
        ValueType::Any => "Value",
        ValueType::Weight => "FontWeight",
    }
    .into()
}

/// A parameter of a method: always given, or left out (`null`).
struct Arg<'a> {
    spec: &'a ParamSpec,
    ty: String,
    optional: bool,
}

/// The overloads of an entry: lists of parameters.
///
/// A leading text (the title of a button) may always be written first. When the view has children, they come
/// last as `params`, and each option alone has its overload: C# refuses `VStack(alignment: x, child)` when
/// another option stands before it.
fn overloads<'a>(enums: &Enums, e: &'a Entry) -> Vec<Vec<Arg<'a>>> {
    let arg = |spec: &'a ParamSpec, optional| Arg {
        spec,
        ty: cs_type(enums, e.name, spec),
        optional,
    };
    let lead = e
        .params
        .first()
        .filter(|p| !p.required && p.ty == ValueType::String && e.kind == EntryKind::Primitive);
    let required: Vec<_> = e.params.iter().filter(|p| p.required).collect();
    let options: Vec<_> = e
        .params
        .iter()
        .filter(|p| !p.required && lead.is_none_or(|l| l.name != p.name))
        .collect();
    let children = e.children == Children::Many;
    let mut out = Vec::new();
    for with_lead in [true, false] {
        if with_lead && lead.is_none() {
            continue;
        }
        let fixed = || {
            lead.filter(|_| with_lead)
                .into_iter()
                .chain(required.iter().copied())
                .map(|p| arg(p, false))
                .collect::<Vec<_>>()
        };
        // Without the title, an option that is a text would be taken for it.
        let ambiguous =
            lead.is_some() && !with_lead && options.first().is_some_and(|p| p.ty == ValueType::String);
        if children && !options.is_empty() {
            out.push(fixed());
            if options.len() > 1 && !ambiguous {
                for o in &options {
                    let mut args = fixed();
                    args.push(arg(o, false));
                    out.push(args);
                }
            }
        }
        if ambiguous && required.is_empty() {
            continue;
        }
        let mut args = fixed();
        args.extend(options.iter().map(|p| arg(p, true)));
        out.push(args);
    }
    // Two overloads that differ by nothing C# sees (two options of the same type).
    let mut seen = BTreeSet::new();
    out.retain(|args| {
        seen.insert(
            args.iter()
                .map(|a| format!("{}{}", a.ty, if a.optional { "?" } else { "" }))
                .collect::<Vec<_>>(),
        )
    });
    out
}

fn method(out: &mut String, enums: &Enums, e: &Entry) {
    let modifier = e.kind == EntryKind::Modifier;
    let children = e.children == Children::Many;
    for args in overloads(enums, e) {
        out.push('\n');
        doc(out, "    ", &capitalized(e.doc));
        for a in &args {
            if !a.spec.doc.is_empty() {
                let name = param_name(a.spec.name);
                writeln!(out, "    /// <param name=\"{name}\">{}</param>", xml(a.spec.doc)).expect("string");
            }
        }
        let mut params = Vec::new();
        if modifier {
            params.push("this Element element".to_string());
        }
        params.extend(args.iter().map(|a| {
            let name = param_name(a.spec.name);
            match (a.optional, a.spec.required) {
                (true, _) => format!("{}? {name} = null", a.ty),
                // A title may be null: `Panel(null, floating: true)`.
                (false, false) if a.ty == "string" => format!("string? {name}"),
                _ => format!("{} {name}", a.ty),
            }
        }));
        if children {
            params.push("params Element?[] children".into());
        }
        let node = match (modifier, children) {
            (true, true) => "element, children",
            (true, false) => "element",
            (false, true) => "null, children",
            (false, false) => "null",
        };
        write!(
            out,
            "    public static Element {}({}) =>\n        new Node(Utf8.Literal(\"{}\"u8), {node})",
            pascal(e.name),
            params.join(", "),
            e.name
        )
        .expect("string");
        for a in &args {
            let name = param_name(a.spec.name);
            let value = match a.spec.ty {
                ValueType::Enum(_) => format!("EnumNames.Value({name})"),
                _ => name.to_string(),
            };
            write!(
                out,
                "\n            .With(Utf8.Literal(\"{}\"u8), {value})",
                a.spec.name
            )
            .expect("string");
        }
        out.push_str(";\n");
    }
}

fn methods(what: &str, class: &str, entries: &[&Entry], kind: EntryKind, enums: &Enums) -> String {
    let mut out = header(what);
    write!(
        out,
        "namespace Veka;\n\npublic static unsafe partial class {class}\n{{"
    )
    .expect("string");
    for e in entries.iter().filter(|e| e.kind == kind) {
        method(&mut out, enums, e);
    }
    out.push_str("}\n");
    out
}

// ---------------------------------------------------------------------------------------------
// veka.h

/// The functions that C# finds by their name, and the C types.
fn native(funcs: &[Func], types: &[syn::Item]) -> Result<String, String> {
    let mut aliases = HashMap::new();
    for t in types {
        if let syn::Item::Type(t) = t {
            aliases.insert(t.ident.to_string(), (*t.ty).clone());
        }
    }
    let mut out = header("The C interface of Veka (veka.h).");
    out.push_str("using System.Runtime.InteropServices;\n\nnamespace Veka.Interop;\n");
    for t in types {
        match t {
            syn::Item::Enum(e) => {
                writeln!(out, "\ninternal enum {}\n{{", e.ident).expect("string");
                for v in &e.variants {
                    match &v.discriminant {
                        Some((_, d)) => {
                            let d = d.to_token_stream().to_string().replace(' ', "");
                            writeln!(out, "    {} = {d},", v.ident)
                        }
                        None => writeln!(out, "    {},", v.ident),
                    }
                    .expect("string");
                }
                out.push_str("}\n");
            }
            syn::Item::Struct(s) => {
                let opaque = !s.attrs.iter().any(|a| a.path().is_ident("repr"));
                writeln!(
                    out,
                    "\n[StructLayout(LayoutKind.Sequential)]\ninternal unsafe struct {}\n{{",
                    s.ident
                )
                .expect("string");
                for f in s.fields.iter().filter(|_| !opaque) {
                    field(&mut out, f, "", &aliases)?;
                }
                out.push_str("}\n");
            }
            syn::Item::Union(u) => {
                writeln!(
                    out,
                    "\n[StructLayout(LayoutKind.Explicit)]\ninternal unsafe struct {}\n{{",
                    u.ident
                )
                .expect("string");
                for f in &u.fields.named {
                    field(&mut out, f, "[FieldOffset(0)] ", &aliases)?;
                }
                out.push_str("}\n");
            }
            _ => {}
        }
    }
    out.push_str(
        "\ninternal static unsafe partial class Native\n{\n    private const string Library = \"veka\";\n",
    );
    for t in types {
        if let syn::Item::Const(c) = t {
            let ty = c.ty.to_token_stream().to_string();
            let value = c
                .expr
                .to_token_stream()
                .to_string()
                .replace("u32 :: MAX", "uint.MaxValue");
            // The points of the unit square are values of C#'s own type.
            if ty == "u32" {
                writeln!(out, "\n    internal const uint {} = {value};", c.ident).expect("string");
            }
        }
    }
    for f in funcs {
        let mut params = Vec::new();
        for (i, input) in f.item.sig.inputs.iter().enumerate() {
            let syn::FnArg::Typed(p) = input else { continue };
            let name = match &*p.pat {
                syn::Pat::Ident(n) => n.ident.to_string().trim_start_matches('_').to_string(),
                _ => format!("p{i}"),
            };
            params.push(format!("{} @{name}", rust_type(&p.ty, &aliases)?));
        }
        let ret = match &f.item.sig.output {
            syn::ReturnType::Default => "void".into(),
            syn::ReturnType::Type(_, t) => rust_type(t, &aliases)?,
        };
        out.push('\n');
        let text: Vec<String> = docs(&f.item.attrs)
            .iter()
            .filter_map(|a| match &a.meta {
                syn::Meta::NameValue(v) => match &v.value {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(s),
                        ..
                    }) => Some(s.value().trim().to_string()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        doc(&mut out, "    ", &text.join(" "));
        writeln!(
            out,
            "    [DllImport(Library, ExactSpelling = true)]\n    internal static extern {ret} {}({});",
            f.name,
            params.join(", ")
        )
        .expect("string");
    }
    out.push_str("}\n");
    Ok(out)
}

fn field(
    out: &mut String,
    f: &syn::Field,
    prefix: &str,
    aliases: &HashMap<String, syn::Type>,
) -> Result<(), String> {
    let name = f.ident.as_ref().ok_or("a field of veka-ffi has no name")?;
    let line = match &f.ty {
        syn::Type::Array(a) => {
            let len = a.len.to_token_stream().to_string();
            // An opaque type: only its address goes through C#.
            if len == "0" {
                return Ok(());
            }
            format!("fixed {} @{name}[{len}]", rust_type(&a.elem, aliases)?)
        }
        t => format!("{} @{name}", rust_type(t, aliases)?),
    };
    writeln!(out, "    {prefix}internal {line};").map_err(|e| e.to_string())
}

fn rust_type(t: &syn::Type, aliases: &HashMap<String, syn::Type>) -> Result<String, String> {
    let unknown = || format!("no C# type for `{}`", t.to_token_stream());
    Ok(match t {
        syn::Type::Ptr(p) => format!("{}*", rust_type(&p.elem, aliases)?),
        syn::Type::Tuple(t) if t.elems.is_empty() => "void".into(),
        syn::Type::Path(p) => {
            let last = p.path.segments.last().ok_or_else(unknown)?;
            let name = last.ident.to_string();
            match name.as_str() {
                "c_char" | "u8" => "byte".into(),
                "c_void" => "void".into(),
                "bool" => "bool".into(),
                "i8" => "sbyte".into(),
                "i16" => "short".into(),
                "u16" => "ushort".into(),
                "i32" => "int".into(),
                "u32" => "uint".into(),
                "i64" => "long".into(),
                "u64" => "ulong".into(),
                "isize" => "nint".into(),
                "usize" => "nuint".into(),
                "f32" => "float".into(),
                "f64" => "double".into(),
                "Option" => {
                    let syn::PathArguments::AngleBracketed(a) = &last.arguments else {
                        return Err(unknown());
                    };
                    match a.args.first() {
                        Some(syn::GenericArgument::Type(t)) => rust_type(t, aliases)?,
                        _ => return Err(unknown()),
                    }
                }
                n if aliases.contains_key(n) => rust_type(&aliases[n], aliases)?,
                n if n.starts_with("Veka") => n.into(),
                _ => return Err(unknown()),
            }
        }
        syn::Type::BareFn(f) => {
            let mut types = f
                .inputs
                .iter()
                .map(|i| rust_type(&i.ty, aliases))
                .collect::<Result<Vec<_>, _>>()?;
            types.push(match &f.output {
                syn::ReturnType::Default => "void".into(),
                syn::ReturnType::Type(_, t) => rust_type(t, aliases)?,
            });
            format!("delegate* unmanaged<{}>", types.join(", "))
        }
        _ => return Err(unknown()),
    })
}

// ---------------------------------------------------------------------------------------------

/// Writes the generated files, or checks them.
pub fn generate(root: &Path, funcs: &[Func], types: &[syn::Item], check: bool) -> Result<bool, String> {
    let schema = veka_charts::schema::schema();
    let mut entries: Vec<&Entry> = schema.entries().filter(|e| !SKIPPED.contains(&e.name)).collect();
    entries.sort_by_key(|e| e.name);
    let enums = Enums::of(&entries)?;
    let dir = root.join("bindings/csharp/Veka/Generated");
    let mut ok = true;
    for (name, text) in [
        ("Native.cs", native(funcs, types)?),
        ("Enums.cs", enums.write()),
        (
            "Views.cs",
            methods("The views of Veka.", "UI", &entries, EntryKind::Primitive, &enums),
        ),
        (
            "Modifiers.cs",
            methods(
                "The modifiers of Veka.",
                "Modifiers",
                &entries,
                EntryKind::Modifier,
                &enums,
            ),
        ),
    ] {
        let path = dir.join(name);
        if check {
            // A Windows checkout may hold CRLF.
            let current = std::fs::read_to_string(&path).unwrap_or_default();
            if current.replace("\r\n", "\n") != text {
                eprintln!("✗ {} is out of date: run `cargo xtask header`", path.display());
                ok = false;
            }
        } else {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    println!(
        "{} the C# bindings {}",
        if ok { "✓" } else { "✗" },
        if check { "are checked" } else { "are written again" }
    );
    Ok(ok)
}
