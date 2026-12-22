//! `cargo xtask package [--universal]` : l'installateur de la plateforme courante, dans `target/package/`.
//!
//! - Windows : `VekaSetup-<version>-x64.exe` (Inno Setup 6, `installer/windows/Veka.iss`).
//! - macOS : `Veka-<version>-macOS.dmg`, avec `VekaEditor.app` (qui contient tout) et un lien vers
//!   `Applications`. `--universal` : Apple Silicon et Intel.
//!
//! Contenu : Veka Editor, la commande `veka` (compilée sous le nom `veka-run`), et le SDK (`veka.h`, `veka_plugin.h`, bibliothèques dynamique et
//! statique, `VekaConfig.cmake`, un exemple), and the plugins shipped with Veka (`veka/dock`), in `plugins/`
//! (Windows) or `Contents/Resources/plugins` (macOS: `Contents/PlugIns` may only hold code).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::bundle::{copy, file_version, info_plist, release_build, release_name, report, run, version};
use crate::{cargo, root};

/// Les binaires à construire.
const PACKAGES: [&str; 4] = ["veka-editor", "veka-run", "veka-ffi", "veka-plugin-dock"];

/// The plugins shipped with Veka: (folder in `plugins/`, its crate's folder, the library's file name on
/// Windows and macOS).
const BUNDLED_PLUGINS: [(&str, &str, &str, &str); 1] = [(
    "veka/dock",
    "plugins/dock",
    "veka_plugin_dock.dll",
    "libveka_plugin_dock.dylib",
)];

pub fn package(args: &[String]) -> ExitCode {
    let universal = args.iter().any(|a| a == "--universal");
    if cfg!(windows) {
        report(windows_setup())
    } else if cfg!(target_os = "macos") {
        report(mac_dmg(universal))
    } else {
        eprintln!("✗ `package` construit l'installateur de Windows ou de macOS : à lancer sur l'un des deux");
        ExitCode::FAILURE
    }
}

/// Construit en release ; rend le dossier des produits (`target/release`).
fn build(target: Option<&str>) -> Result<PathBuf, String> {
    let mut cmd = cargo();
    cmd.args(["build", "--release"]);
    for p in PACKAGES {
        cmd.args(["-p", p]);
    }
    if let Some(t) = target {
        cmd.args(["--target", t]);
    }
    run(&mut cmd)?;
    let dir = match target {
        Some(t) => root().join("target").join(t).join("release"),
        None => root().join("target/release"),
    };
    Ok(dir)
}

/// Les bibliothèques système à lier avec la version statique de Veka (`--print native-static-libs`).
fn native_static_libs(target: Option<&str>) -> Result<String, String> {
    let mut cmd = cargo();
    cmd.args([
        "rustc",
        "--release",
        "-p",
        "veka-ffi",
        "--lib",
        "--crate-type",
        "staticlib",
    ]);
    if let Some(t) = target {
        cmd.args(["--target", t]);
    }
    cmd.args(["--", "--print", "native-static-libs"]);
    let out = cmd.output().map_err(|e| format!("{cmd:?} : {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{cmd:?} a échoué :\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(parse_native_libs(&String::from_utf8_lossy(&out.stderr)))
}

fn parse_native_libs(stderr: &str) -> String {
    stderr
        .lines()
        .filter_map(|l| l.split_once("native-static-libs:").map(|(_, libs)| libs.trim()))
        .next_back()
        .unwrap_or("")
        .to_string()
}

/// Le SDK : en-tête, bibliothèques, CMake, exemple. `libs` : (fichier produit, nom dans `sdk/lib`).
fn sdk(dest: &Path, products: &Path, libs: &[&str], static_libs: &str) -> Result<(), String> {
    let root = root();
    let lib = dest.join("lib");
    for d in [dest.join("include"), lib.clone()] {
        std::fs::create_dir_all(&d).map_err(|e| format!("{} : {e}", d.display()))?;
    }
    copy(
        &root.join("crates/veka-ffi/include/veka.h"),
        &dest.join("include/veka.h"),
    )?;
    // The interface of a plugin: a plugin includes it, and links to nothing of Veka.
    copy(
        &root.join("crates/veka-plugin/include/veka_plugin.h"),
        &dest.join("include/veka_plugin.h"),
    )?;
    for l in libs {
        copy(&products.join(l), &lib.join(l))?;
    }
    std::fs::write(lib.join("veka-static-libs.txt"), static_libs).map_err(|e| e.to_string())?;
    copy_dir(&root.join("installer/sdk"), dest)
}

/// The plugins shipped with Veka, as packages (`plugin.vk` and `bin/`) in `dest`.
fn bundled_plugins(dest: &Path, products: &Path) -> Result<(), String> {
    for (id, src, windows, macos) in BUNDLED_PLUGINS {
        let lib = if cfg!(windows) { windows } else { macos };
        let package = dest.join(id);
        std::fs::create_dir_all(package.join("bin")).map_err(|e| format!("{} : {e}", package.display()))?;
        copy(&root().join(src).join("plugin.vk"), &package.join("plugin.vk"))?;
        copy(&products.join(lib), &package.join("bin").join(lib))?;
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{} : {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("{} : {e}", from.display()))?;
    for e in entries {
        let e = e.map_err(|e| e.to_string())?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            copy(&src, &dst)?;
        }
    }
    Ok(())
}

fn fresh_dir(d: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(d);
    std::fs::create_dir_all(d).map_err(|e| format!("{} : {e}", d.display()))
}

// ---------------------------------------------------------------------------------------------
// Windows

fn windows_setup() -> Result<PathBuf, String> {
    let root = root();
    let products = build(None)?;
    let static_libs = native_static_libs(None)?;
    let out = root.join("target/package");
    let stage = out.join("stage");
    fresh_dir(&stage)?;
    std::fs::create_dir_all(stage.join("bin")).map_err(|e| e.to_string())?;
    copy(&products.join("VekaEditor.exe"), &stage.join("VekaEditor.exe"))?;
    // The player of exported apps (`veka_project::export`), next to the editor.
    copy(&products.join("VekaPlayer.exe"), &stage.join("VekaPlayer.exe"))?;
    // The library of symbols as its own app, in the Start menu (the editor shows the same page in its window).
    copy(&products.join("VekaSymbols.exe"), &stage.join("VekaSymbols.exe"))?;
    // `veka-run` s'installe sous le nom `veka` (voir `crates/veka-run/src/main.rs`).
    copy(&products.join("veka-run.exe"), &stage.join("bin/veka.exe"))?;
    let assets = root.join("crates/veka-editor/assets");
    for icon in ["VekaEditor.ico", "VekaProject.ico"] {
        copy(&assets.join(icon), &stage.join(icon))?;
    }
    sdk(
        &stage.join("sdk"),
        &products,
        &["veka.dll", "veka.dll.lib", "veka.lib"],
        &static_libs,
    )?;
    bundled_plugins(&stage.join("plugins"), &products)?;
    let version = version();
    let file_version = file_version();
    let ver_name = release_name();
    let iscc = find_iscc().ok_or(
        "ISCC.exe (Inno Setup 6) introuvable : installez-le (https://jrsoftware.org/isdl.php ou \
         `winget install JRSoftware.InnoSetup`)",
    )?;
    // Keep the original Inno engine for unattended updates and uninstallation.
    // Only the self-contained Veka front end belongs in the release directory.
    let engine = out.join("engine");
    std::fs::create_dir_all(&engine).map_err(|e| e.to_string())?;
    let filename = format!("VekaSetup-{file_version}-x64.exe");
    run(Command::new(iscc)
        .arg(format!("/DVersion={version}"))
        .arg(format!("/DFileVersion={file_version}"))
        .arg(format!("/DVerName=Veka {ver_name}"))
        .arg(format!("/DStage={}", stage.display()))
        .arg(format!("/DOutDir={}", engine.display()))
        .arg(root.join("installer/windows/Veka.iss")))?;
    run(cargo()
        .args(["build", "--release", "-p", "veka-editor", "--bin", "VekaSetup"])
        .env("VEKA_SETUP_ENGINE", engine.join(&filename)))?;
    let setup = out.join(filename);
    copy(&products.join("VekaSetup.exe"), &setup)?;
    Ok(setup)
}

/// `ISCC.exe` : dans le `PATH`, sinon aux emplacements habituels d'Inno Setup 6.
fn find_iscc() -> Option<PathBuf> {
    if Command::new("ISCC.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("ISCC.exe"));
    }
    let mut candidates = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(d) = std::env::var_os(var) {
            candidates.push(PathBuf::from(d).join("Inno Setup 6/ISCC.exe"));
        }
    }
    if let Some(d) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(d).join("Programs/Inno Setup 6/ISCC.exe"));
    }
    candidates.into_iter().find(|p| p.exists())
}

// ---------------------------------------------------------------------------------------------
// macOS

/// Les produits macOS dans un dossier : ceux de `target/release`, ou fusionnés par `lipo`.
fn mac_products(universal: bool) -> Result<(PathBuf, String), String> {
    if !universal {
        return Ok((build(None)?, native_static_libs(None)?));
    }
    let targets = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
    let dirs = targets
        .iter()
        .map(|t| build(Some(t)))
        .collect::<Result<Vec<_>, _>>()?;
    let static_libs = native_static_libs(Some(targets[0]))?;
    let out = root().join("target/package/universal");
    fresh_dir(&out)?;
    for f in [
        "VekaEditor",
        "VekaPlayer",
        "VekaSymbols",
        "veka-run",
        "libveka.dylib",
        "libveka.a",
    ]
    .into_iter()
    .chain(BUNDLED_PLUGINS.iter().map(|p| p.3))
    {
        run(Command::new("lipo")
            .arg("-create")
            .args(dirs.iter().map(|d| d.join(f)))
            .arg("-output")
            .arg(out.join(f)))?;
    }
    Ok((out, static_libs))
}

/// `target/package/VekaEditor.app` : l'éditeur, la commande `veka` et le SDK dans `Resources`.
pub fn mac_app(universal: bool) -> Result<PathBuf, String> {
    if !cfg!(target_os = "macos") {
        return Err("`bundle` crée une app macOS : à lancer sur un Mac".into());
    }
    let root = root();
    let (products, static_libs) = mac_products(universal)?;
    let app = root.join("target/package/VekaEditor.app");
    let _ = std::fs::remove_dir_all(&app);
    let contents = app.join("Contents");
    let (macos, resources) = (contents.join("MacOS"), contents.join("Resources"));
    let bin = resources.join("bin");
    for d in [&macos, &bin] {
        std::fs::create_dir_all(d).map_err(|e| format!("{} : {e}", d.display()))?;
    }
    copy(&products.join("VekaEditor"), &macos.join("VekaEditor"))?;
    // The player of exported apps (`veka_project::export`), next to the editor.
    copy(&products.join("VekaPlayer"), &macos.join("VekaPlayer"))?;
    // The library of symbols as its own app (the editor shows the same page in its window).
    copy(&products.join("VekaSymbols"), &macos.join("VekaSymbols"))?;
    copy(&products.join("veka-run"), &bin.join("veka"))?;
    let assets = root.join("crates/veka-editor/assets");
    for icon in ["VekaEditor.icns", "VekaProject.icns"] {
        copy(&assets.join(icon), &resources.join(icon))?;
    }
    sdk(
        &resources.join("sdk"),
        &products,
        &["libveka.dylib", "libveka.a"],
        &static_libs,
    )?;
    bundled_plugins(&resources.join("plugins"), &products)?;
    // L'identifiant de la dylib : `@rpath/…`, pas le chemin de la machine de build.
    run(Command::new("install_name_tool")
        .args(["-id", "@rpath/libveka.dylib"])
        .arg(resources.join("sdk/lib/libveka.dylib")))?;
    std::fs::write(
        contents.join("Info.plist"),
        info_plist(&version(), &release_build().unwrap_or_else(version)),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(contents.join("PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
    // Signature ad hoc (obligatoire sur Apple Silicon) : le code imbriqué d'abord, puis l'app.
    let plugins = BUNDLED_PLUGINS
        .iter()
        .map(|(id, _, _, lib)| resources.join("plugins").join(id).join("bin").join(lib));
    for code in [
        bin.join("veka"),
        macos.join("VekaPlayer"),
        macos.join("VekaSymbols"),
        resources.join("sdk/lib/libveka.dylib"),
    ]
    .into_iter()
    .chain(plugins)
    {
        run(Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(code))?;
    }
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(&app))?;
    Ok(app)
}

fn mac_dmg(universal: bool) -> Result<PathBuf, String> {
    let app = mac_app(universal)?;
    let out = root().join("target/package");
    let stage = out.join("dmg");
    fresh_dir(&stage)?;
    run(Command::new("ditto").arg(&app).arg(stage.join("VekaEditor.app")))?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", stage.join("Applications"))
        .map_err(|e| format!("lien Applications : {e}"))?;
    let dmg = out.join(format!("Veka-{}-macOS.dmg", file_version()));
    let _ = std::fs::remove_file(&dmg);
    run(Command::new("hdiutil")
        .args([
            "create",
            "-volname",
            "Veka",
            "-format",
            "UDZO",
            "-ov",
            "-srcfolder",
        ])
        .arg(&stage)
        .arg(&dmg))?;
    Ok(dmg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_bibliotheques_natives_sont_lues() {
        let stderr = "   Compiling veka-ffi\nnote: Link against the following native artifacts when linking against this static library.\nnote: native-static-libs: -framework AppKit -lobjc -lSystem\n";
        assert_eq!(parse_native_libs(stderr), "-framework AppKit -lobjc -lSystem");
        assert_eq!(parse_native_libs("rien"), "");
    }
}
