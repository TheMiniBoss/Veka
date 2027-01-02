//! `VekaApi`: the table of every function of `veka.h`, given to plugins so that they build views without
//! linking to Veka (`cargo xtask header` writes it with the headers).
//!
//! - `crates/veka-ffi/api_order.txt`: the order of the table, one `veka_…` name per line. It only grows:
//!   a new function of `veka.h` is added at the end, and a removed one stays as `- veka_…` (an empty
//!   slot), so a plugin built for an older table keeps working.
//! - `crates/veka-ffi/include/veka_api.h`: the table for C, its signatures taken from `veka.h`.
//! - `crates/veka-ffi/src/api_table.rs`: Veka's own table (the functions of `veka-ffi`, in that order).
//! - `crates/veka-plugin/src/veka.rs`: the table and the types of `veka.h` for a plugin in Rust, copied
//!   from the sources of `veka-ffi`.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use quote::{ToTokens, quote};
use syn::visit_mut::VisitMut;

/// A function of `veka-ffi`.
pub struct Func {
    pub name: String,
    module: String,
    pub item: syn::ItemFn,
}

/// The name of the field of the table: the function without `veka_` (a keyword of C, C++ or Rust gets a
/// `_`).
fn field(name: &str) -> String {
    let short = name.strip_prefix("veka_").unwrap_or(name);
    const KEYWORDS: &[&str] = &[
        "auto", "bool", "break", "case", "char", "const", "continue", "default", "do", "double", "else",
        "enum", "extern", "float", "for", "goto", "if", "int", "long", "register", "return", "short",
        "signed", "sizeof", "static", "struct", "switch", "typedef", "union", "unsigned", "void", "volatile",
        "while", "class", "delete", "new", "this", "template", "private", "public", "true", "false", "as",
        "box", "crate", "dyn", "fn", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
        "ref", "self", "super", "trait", "type", "unsafe", "use", "where", "async", "await", "gen", "try",
        "yield", "macro", "override", "final", "virtual", "abstract",
    ];
    if KEYWORDS.contains(&short) {
        format!("{short}_")
    } else {
        short.to_string()
    }
}

fn is_no_mangle(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.to_token_stream()
            .to_string()
            .replace(' ', "")
            .contains("no_mangle")
    })
}

pub fn docs(attrs: &[syn::Attribute]) -> Vec<syn::Attribute> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("doc"))
        .cloned()
        .collect()
}

/// Keeps `doc`, `repr` and `derive`.
fn type_attrs(attrs: &[syn::Attribute]) -> Vec<syn::Attribute> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("doc") || a.path().is_ident("repr") || a.path().is_ident("derive"))
        .cloned()
        .collect()
}

fn is_repr_c(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| a.path().is_ident("repr"))
}

/// `crate::value::VekaColor` → `VekaColor`, `std::ffi::c_char` → `c_char`.
struct Short;

impl VisitMut for Short {
    fn visit_type_path_mut(&mut self, p: &mut syn::TypePath) {
        syn::visit_mut::visit_type_path_mut(self, p);
        if p.qself.is_none() && p.path.segments.len() > 1 {
            let last = p.path.segments.last().cloned().expect("segment");
            let name = last.ident.to_string();
            if name.starts_with("Veka") || name == "c_char" || name == "c_void" {
                p.path = syn::Path::from(last);
            }
        }
    }
}

/// What the sources of `veka-ffi` give: the functions, in the order of the files, and the types.
fn read_ffi(ffi: &Path) -> Result<(Vec<Func>, Vec<syn::Item>), String> {
    let mut files: Vec<PathBuf> = fs::read_dir(ffi.join("src"))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .filter(|p| {
            !matches!(
                p.file_stem().and_then(|s| s.to_str()),
                Some("tests" | "api_table")
            )
        })
        .collect();
    files.sort();
    let mut funcs = Vec::new();
    let mut types = Vec::new();
    for path in files {
        let module = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file = syn::parse_file(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for item in file.items {
            let public = |v: &syn::Visibility| matches!(v, syn::Visibility::Public(_));
            match item {
                syn::Item::Fn(f) if is_no_mangle(&f.attrs) && f.sig.abi.is_some() => {
                    funcs.push(Func {
                        name: f.sig.ident.to_string(),
                        module: module.clone(),
                        item: f,
                    });
                }
                syn::Item::Struct(mut s) if public(&s.vis) && s.ident.to_string().starts_with("Veka") => {
                    if is_repr_c(&s.attrs) {
                        s.attrs = type_attrs(&s.attrs);
                    } else {
                        // Opaque for C: only pointers to it are given.
                        let (ident, attrs) = (s.ident.clone(), docs(&s.attrs));
                        s = syn::parse_quote! { #(#attrs)* pub struct #ident { _private: [u8; 0] } };
                    }
                    types.push(syn::Item::Struct(s));
                }
                syn::Item::Enum(mut e) if public(&e.vis) && e.ident.to_string().starts_with("Veka") => {
                    e.attrs = type_attrs(&e.attrs);
                    for v in &mut e.variants {
                        v.attrs = docs(&v.attrs);
                    }
                    types.push(syn::Item::Enum(e));
                }
                syn::Item::Union(mut u) if public(&u.vis) && u.ident.to_string().starts_with("Veka") => {
                    u.attrs = type_attrs(&u.attrs);
                    types.push(syn::Item::Union(u));
                }
                syn::Item::Type(mut t) if public(&t.vis) && t.ident.to_string().starts_with("Veka") => {
                    t.attrs = docs(&t.attrs);
                    types.push(syn::Item::Type(t));
                }
                syn::Item::Const(mut c) if public(&c.vis) && c.ident.to_string().starts_with("VEKA_") => {
                    c.attrs = docs(&c.attrs);
                    types.push(syn::Item::Const(c));
                }
                _ => {}
            }
        }
    }
    for t in &mut types {
        Short.visit_item_mut(t);
        // Fields of copied structs keep their docs only.
        match t {
            syn::Item::Struct(s) => s.fields.iter_mut().for_each(|f| f.attrs = docs(&f.attrs)),
            syn::Item::Union(u) => u.fields.named.iter_mut().for_each(|f| f.attrs = docs(&f.attrs)),
            _ => {}
        }
    }
    Ok((funcs, types))
}

/// A slot of the table: a function, or an empty slot left by a removed one.
enum Slot {
    Func(String),
    Removed(String),
}

/// The order of the table, with the new functions added at the end (`check`: they must be there).
fn order(path: &Path, funcs: &[Func], check: bool) -> Result<(Vec<Slot>, bool), String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut slots = Vec::new();
    let mut seen = HashSet::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some(name) = line.strip_prefix('-') {
            slots.push(Slot::Removed(name.trim().to_string()));
        } else {
            seen.insert(line.to_string());
            slots.push(Slot::Func(line.to_string()));
        }
    }
    let known: HashSet<&str> = funcs.iter().map(|f| f.name.as_str()).collect();
    for s in &slots {
        if let Slot::Func(n) = s
            && !known.contains(n.as_str())
        {
            return Err(format!(
                "`{n}` is in api_order.txt but no longer in veka-ffi: a slot of VekaApi is never removed \
                 (ABI). Write it `- {n}` in {}",
                path.display()
            ));
        }
    }
    let mut added = false;
    for f in funcs {
        if !seen.contains(&f.name) {
            if check {
                return Err(format!(
                    "`{}` is not in {}: run `cargo xtask header`",
                    f.name,
                    path.display()
                ));
            }
            slots.push(Slot::Func(f.name.clone()));
            added = true;
        }
    }
    Ok((slots, added))
}

/// The C signatures of `veka.h`: name → (return type, parameters).
fn c_signatures(header: &str) -> BTreeMap<String, (String, String)> {
    let mut out = BTreeMap::new();
    let mut decl = String::new();
    for line in header.lines() {
        let starts = !line.starts_with([' ', '#', '/', '}', '{'])
            && !line.starts_with("typedef")
            && !line.starts_with("extern")
            && line.contains("veka_")
            && line.contains('(');
        if decl.is_empty() && !starts {
            continue;
        }
        decl.push(' ');
        decl.push_str(line.trim());
        if !decl.trim_end().ends_with(");") {
            continue;
        }
        let d = std::mem::take(&mut decl);
        let d = d.split_whitespace().collect::<Vec<_>>().join(" ");
        let d = d.replace("( ", "(");
        let Some(open) = d.find('(') else { continue };
        let head = &d[..open];
        let Some(at) = head.rfind("veka_") else { continue };
        let name = head[at..].trim().to_string();
        let ret = head[..at].trim().to_string();
        let params = d[open + 1..d.len() - 2].trim().to_string();
        out.insert(name, (ret, params));
    }
    out
}

fn c_header(slots: &[Slot], sigs: &BTreeMap<String, (String, String)>) -> Result<String, String> {
    let mut h = String::from(
        "/*\n * veka_api.h : the table of every function of veka.h, for a plugin (VekaPluginApi.veka).\n *\n \
         * Generated by `cargo xtask header` from veka.h and crates/veka-ffi/api_order.txt: do not edit by hand.\n \
         *\n * A plugin links to nothing: it calls `veka->vstack(…)` where an app calls `veka_vstack(…)`, with the\n \
         * same rules (see veka.h). The table only grows: a function is there when `size` covers its field\n \
         * (VEKA_API_HAS).\n */\n\n#ifndef VEKA_API_H\n#define VEKA_API_H\n\n#include \"veka.h\"\n\n\
         #ifdef __cplusplus\nextern \"C\" {\n#endif\n\n\
         typedef struct VekaApi {\n    /* sizeof(VekaApi) for this Veka. */\n    size_t size;\n",
    );
    for (i, s) in slots.iter().enumerate() {
        match s {
            Slot::Func(n) => {
                let (ret, params) = sigs
                    .get(n)
                    .ok_or_else(|| format!("`{n}` is not declared in veka.h"))?;
                let star = if ret.ends_with('*') { "" } else { " " };
                h.push_str(&format!("    {ret}{star}(*{})({params});\n", field(n)));
            }
            Slot::Removed(n) => h.push_str(&format!("    void (*removed_{i})(void); /* {n} */\n")),
        }
    }
    h.push_str(
        "} VekaApi;\n\n/* Whether `api` (a const VekaApi *) has the function `f`: false with an older Veka. */\n\
         #define VEKA_API_HAS(api, f) (offsetof(VekaApi, f) < (api)->size)\n\n\
         #ifdef __cplusplus\n}\n#endif\n\n#endif /* VEKA_API_H */\n",
    );
    Ok(h)
}

fn rust_table(slots: &[Slot], funcs: &[Func]) -> String {
    let by_name: BTreeMap<&str, &Func> = funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let n = slots.len();
    let entries = slots.iter().map(|s| match s {
        Slot::Func(name) => {
            let f = by_name[name.as_str()];
            let module = syn::Ident::new(&f.module, proc_macro2::Span::call_site());
            let ident = &f.item.sig.ident;
            if f.module == "lib" {
                quote! { crate::#ident as *const () }
            } else {
                quote! { crate::#module::#ident as *const () }
            }
        }
        Slot::Removed(_) => quote! { std::ptr::null() },
    });
    let file = quote! {
        //! Veka's `VekaApi` (`veka_api.h`): the functions of `veka.h` in the order of `api_order.txt`.
        //!
        //! Generated by `cargo xtask header`: do not edit by hand.

        /// The table: its size in bytes, then one pointer per function.
        #[repr(C)]
        pub struct VekaApiTable {
            pub size: usize,
            pub functions: [*const (); #n],
        }

        // SAFETY: function pointers, never written.
        unsafe impl Sync for VekaApiTable {}

        /// The table given to plugins.
        pub static VEKA_API: VekaApiTable = VekaApiTable {
            size: size_of::<VekaApiTable>(),
            functions: [#(#entries),*],
        };
    };
    file.to_string()
}

fn rust_plugin(slots: &[Slot], funcs: &[Func], types: &[syn::Item]) -> String {
    let by_name: BTreeMap<&str, &Func> = funcs.iter().map(|f| (f.name.as_str(), f)).collect();
    let fields = slots.iter().enumerate().map(|(i, s)| match s {
        Slot::Func(name) => {
            let f = by_name[name.as_str()];
            let mut sig = f.item.sig.clone();
            let docs = docs(&f.item.attrs);
            let field = syn::Ident::new(&field(name), proc_macro2::Span::call_site());
            let mut params: Vec<proc_macro2::TokenStream> = Vec::new();
            for input in &mut sig.inputs {
                if let syn::FnArg::Typed(pt) = input {
                    Short.visit_type_mut(&mut pt.ty);
                    let ty = &pt.ty;
                    let pname = match &*pt.pat {
                        syn::Pat::Ident(p) => {
                            let s = p.ident.to_string();
                            let s = s.trim_start_matches('_');
                            syn::Ident::new(
                                if s.is_empty() { "x" } else { s },
                                proc_macro2::Span::call_site(),
                            )
                        }
                        _ => syn::Ident::new("x", proc_macro2::Span::call_site()),
                    };
                    params.push(quote! { #pname: #ty });
                }
            }
            let mut output = sig.output.clone();
            if let syn::ReturnType::Type(_, ty) = &mut output {
                Short.visit_type_mut(ty);
            }
            quote! { #(#docs)* pub #field: unsafe extern "C" fn(#(#params),*) #output }
        }
        Slot::Removed(n) => {
            let field = syn::Ident::new(&format!("removed_{i}"), proc_macro2::Span::call_site());
            let doc = format!(" `{n}`, removed: an empty slot.");
            quote! { #[doc = #doc] pub #field: Option<unsafe extern "C" fn()> }
        }
    });
    let file = quote! {
        //! The types and the table of `veka.h` for a plugin in Rust (`veka_api.h` in C): copied from the
        //! sources of `veka-ffi` by `cargo xtask header`. Do not edit by hand.
        #![allow(missing_docs, non_camel_case_types, clippy::all, rustdoc::all)]

        use std::ffi::{c_char, c_void};

        #(#types)*

        /// Every function of `veka.h` (`veka_vstack` is `vstack`). The table only grows: a function is
        /// there when `size` covers its field ([`VekaApi::has`]).
        #[repr(C)]
        pub struct VekaApi {
            /// `size_of::<VekaApi>()` for this Veka.
            pub size: usize,
            #(#fields),*
        }
    };
    file.to_string()
}

fn rustfmt(root: &Path, code: &str) -> Result<String, String> {
    let rustfmt = std::env::var_os("RUSTFMT").unwrap_or_else(|| "rustfmt".into());
    let mut child = Command::new(rustfmt)
        .args(["--edition", "2024", "--emit", "stdout", "--config-path"])
        .arg(root.join("rustfmt.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("rustfmt: {e}"))?;
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(code.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("rustfmt failed on the generated code".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Writes (or checks) the four files. `veka_h`: the text of `veka.h` as cbindgen generated it.
pub fn generate(root: &Path, veka_h: &str, check: bool) -> bool {
    match run(root, veka_h, check) {
        Ok(ok) => ok,
        Err(e) => {
            eprintln!("✗ VekaApi: {e}");
            false
        }
    }
}

fn run(root: &Path, veka_h: &str, check: bool) -> Result<bool, String> {
    let ffi = root.join("crates/veka-ffi");
    let (funcs, types) = read_ffi(&ffi)?;
    let order_path = ffi.join("api_order.txt");
    let (slots, added) = order(&order_path, &funcs, check)?;
    let sigs = c_signatures(veka_h);
    let mut order_text = String::from(
        "# The order of VekaApi (veka_api.h): append only. A removed function stays as `- veka_…`.\n",
    );
    for s in &slots {
        match s {
            Slot::Func(n) => order_text.push_str(&format!("{n}\n")),
            Slot::Removed(n) => order_text.push_str(&format!("- {n}\n")),
        }
    }
    let files = [
        (order_path, order_text),
        (ffi.join("include/veka_api.h"), c_header(&slots, &sigs)?),
        (
            ffi.join("src/api_table.rs"),
            rustfmt(root, &rust_table(&slots, &funcs))?,
        ),
        (
            root.join("crates/veka-plugin/src/veka.rs"),
            rustfmt(root, &rust_plugin(&slots, &funcs, &types))?,
        ),
    ];
    let mut ok = true;
    for (path, text) in files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if check {
            if fs::read_to_string(&path).unwrap_or_default() != text {
                eprintln!("✗ {} is out of date: run `cargo xtask header`", path.display());
                ok = false;
            } else {
                println!("✓ {name} is up to date");
            }
        } else {
            fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("✓ {} written again", path.display());
        }
    }
    ok &= crate::csharp::generate(root, &funcs, &types, check)?;
    if added {
        println!("  (new functions added at the end of VekaApi)");
    }
    Ok(ok)
}
