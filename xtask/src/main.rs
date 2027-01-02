//! Maintenance tasks of the repository: `cargo xtask <task>`.
//!
//! - `check-core`: checks that the core of Veka depends on no system API and that it compiles for WebAssembly
//!   (rule no. 1 of `Docs/VEKA_ETAPE1.md` §3).
//! - `header`: generates `crates/veka-ffi/include/veka.h` and `crates/veka-plugin/include/veka_plugin.h` with
//!   cbindgen, then the `VekaApi` table of plugins (`api.rs`).
//! - `header --check`: fails if a header is out of date (CI).
//! - `bundle [--universal]` (macOS): `target/package/VekaEditor.app`, the editor as an app.
//! - `drive start hub|editor|… | click <view> | shot <file> | …` : tests a Veka app by commands, without
//!   controlling the screen (`Docs/TEST_DRIVER.md`).
//! - `site [--out DIR] [--web-controls] [--serve [PORT]]` : builds the website (`site/`) into `target/site`.
//! - `figma-kit` : rewrites `figma/kit.json` and the material's pictures from what Veka draws.
//! - `symbols <dir>` : rebuilds the built-in symbols from the `@tabler/icons` npm package.
//! - `registry` : checks every package of `registry/` (the Library), downloading the published ones, and the
//!   releases Veka ships (`plugins/*/release.json`).
//! - `package [--universal]`: the installer of the platform (`VekaSetup-….exe` or `Veka-….dmg`).

use std::path::PathBuf;
use std::process::{Command, ExitCode};

mod api;
mod bump;
mod bundle;
mod drive;
mod package;
mod published;
mod registry;
mod site;
mod symbols;

/// The crates of the core: they must never see the OS.
const CORE: &[&str] = &[
    "veka-foundation",
    "veka-colora",
    "veka-anima",
    "veka-graphics",
    "veka-text",
    "veka-ui",
    "veka-lang",
    "veka-symbols",
    "veka-charts",
];

/// Dependencies forbidden in the core (windows, OS, GPU).
const FORBIDDEN: &[&str] = &[
    "windows",
    "windows-sys",
    "winapi",
    "objc2",
    "objc",
    "cocoa",
    "core-foundation",
    "core-text",
    "dwrote",
    "fontconfig",
    "yeslogic-fontconfig-sys",
    "winit",
    "wgpu",
    "libc",
    "web-sys",
    "js-sys",
];

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("check-core") => check_core(),
        Some("header") => header(std::env::args().nth(2).as_deref() == Some("--check")),
        Some("bundle") => bundle::bundle(&std::env::args().skip(2).collect::<Vec<_>>()),
        Some("package") => package::package(&std::env::args().skip(2).collect::<Vec<_>>()),
        Some("registry") => registry::registry(),
        Some("figma-kit") => figma_kit(),
        Some("site") => site::site(&std::env::args().skip(2).collect::<Vec<_>>()),
        Some("symbols") => symbols::symbols(&std::env::args().skip(2).collect::<Vec<_>>()),
        Some("drive") => drive::drive(&std::env::args().skip(2).collect::<Vec<_>>()),
        Some("bump") => bump::bump(&std::env::args().skip(2).collect::<Vec<_>>()),
        Some("version") => {
            println!("{}", bundle::version());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "usage : cargo xtask check-core | header [--check] | bundle | package [--universal] \
                 | bump minor|patch|major | version | site [--web-controls] [--serve] | symbols <dir> | registry \
                 | figma-kit | drive help"
            );
            ExitCode::FAILURE
        }
    }
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

/// The root of the repository.
fn root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("root of the repository")
        .to_path_buf()
}

/// The exporter is a test of the renderer (it needs a GPU, or a software one): run it in write mode.
fn figma_kit() -> ExitCode {
    let status = cargo()
        .args(["test", "-p", "veka-render-wgpu", "--test", "figma_kit"])
        .env("VEKA_FIGMA_KIT", "write")
        .current_dir(root())
        .status()
        .expect("cargo test");
    if status.success() {
        println!("✓ figma/kit.json and figma/waves/ rewritten");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn check_core() -> ExitCode {
    let mut ok = true;
    for krate in CORE {
        // All the targets: a dependency of Windows or macOS alone counts too.
        let out = cargo()
            .args([
                "tree", "-q", "-p", krate, "-e", "normal", "--target", "all", "--prefix", "none",
            ])
            .args(["--format", "{p}"])
            .output()
            .expect("cargo tree");
        if !out.status.success() {
            eprintln!("{}", String::from_utf8_lossy(&out.stderr));
            return ExitCode::FAILURE;
        }
        let tree = String::from_utf8_lossy(&out.stdout);
        for line in tree.lines() {
            let name = line.split_whitespace().next().unwrap_or("");
            if FORBIDDEN.contains(&name) {
                eprintln!("✗ {krate} depends on `{name}`: the core must not see the system");
                ok = false;
            }
        }
    }
    let mut wasm = cargo();
    wasm.args(["check", "-q", "--target", "wasm32-unknown-unknown"]);
    for krate in CORE {
        wasm.args(["-p", krate]);
    }
    if !wasm.status().expect("cargo check").success() {
        eprintln!("✗ the core does not compile to WebAssembly");
        ok = false;
    }
    if ok {
        println!("✓ core without system dependencies, compiles to WebAssembly");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn header(check: bool) -> ExitCode {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("root of the repository");
    let mut ok = true;
    let mut veka_h = None;
    for (krate, file) in [("veka-ffi", "veka.h"), ("veka-plugin", "veka_plugin.h")] {
        let generated = header_of(&root.join("crates").join(krate), file, check);
        ok &= generated.is_some();
        if file == "veka.h" {
            veka_h = generated;
        }
    }
    // VekaApi (veka_api.h and its Rust copies) follows veka.h.
    if let Some(h) = veka_h {
        ok &= api::generate(root, &String::from_utf8_lossy(&h), check);
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Generates `include/<file>` of the crate `krate` with its `cbindgen.toml`; returns its text (`None`:
/// failure).
fn header_of(krate: &std::path::Path, file: &str, check: bool) -> Option<Vec<u8>> {
    let path = krate.join("include").join(file);
    let config = match cbindgen::Config::from_file(krate.join("cbindgen.toml")) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("cbindgen.toml: {e}");
            return None;
        }
    };
    // veka-plugin: only its C interface (`abi.rs`), not the copy of veka.h's types (`veka.rs`).
    let builder = if file == "veka_plugin.h" {
        cbindgen::Builder::new().with_src(krate.join("src").join("abi.rs"))
    } else {
        cbindgen::Builder::new().with_crate(krate)
    };
    let bindings = match builder.with_config(config).generate() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cbindgen: {e}");
            return None;
        }
    };
    let mut generated = Vec::new();
    bindings.write(&mut generated);
    if check {
        let current = std::fs::read(&path).unwrap_or_default();
        if current != generated {
            eprintln!("✗ {} is out of date: run `cargo xtask header`", path.display());
            return None;
        }
        println!("✓ {file} is up to date");
    } else {
        std::fs::create_dir_all(path.parent().unwrap()).expect("include folder");
        std::fs::write(&path, &generated).expect("writing the header");
        println!("✓ {} written again", path.display());
    }
    Some(generated)
}
