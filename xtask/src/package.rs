//! `cargo xtask package [--universal]`: what a Release holds for the current platform, in `target/package/`.
//!
//! - Windows: `VekaSetup-<version>-x64.exe`, which installs Veka, the hub (Inno Setup 6,
//!   `installer/windows/Veka.iss`), and `VekaEditor-<version>-windows-x64.zip`, the editor that Veka
//!   installs.
//! - macOS: `Veka-<version>-macOS.dmg`, with `Veka.app` (the hub) and a link to `Applications`, and
//!   `VekaEditor-<version>-macOS.zip` (`VekaEditor.app`). `--universal`: Apple Silicon and Intel.
//! - Both: the parts installed without the editor (`Docs/VEKA_SDKS.md`), `VekaCLI-…-cli.zip` (the `veka`
//!   command) and `VekaSDK-…-cpp.zip` (`veka.h`, `veka_plugin.h`, the dynamic and static libraries,
//!   `VekaConfig.cmake`, an example).
//!
//! - Windows: `VekaOpenGL-…-opengl.zip`, the `veka/opengl` plugin.
//!
//! The editor and the command come with the plugins shipped with Veka (`veka/dock` and `veka/glass`, built here, and
//! `veka/lyoka`, from its published release: `published.rs`), in `plugins/` (Windows)
//! or `Contents/Resources/plugins` (in `VekaEditor.app`: `Contents/PlugIns` may only hold code). The editor
//! also holds the `veka` command (built as `veka-run`).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use veka_install::installs::Part;

use crate::bundle::{
    copy, file_version, hub_plist, info_plist, release_build, release_name, report, run, version,
};
use crate::signing::{self, SignTool, codesign as sign};
use crate::{cargo, published, root};

/// The binaries to build.
const PACKAGES: [&str; 6] = [
    "veka-editor",
    "veka-run",
    "veka-ffi",
    "veka-plugin-dock",
    "veka-plugin-glass",
    "veka-hub",
];

/// The plugins shipped with Veka and built here: (folder in `plugins/`, its crate's folder, the library's file name on
/// Windows and macOS).
pub const BUNDLED_PLUGINS: [(&str, &str, &str, &str); 2] = [
    (
        "veka/dock",
        "plugins/dock",
        "veka_plugin_dock.dll",
        "libveka_plugin_dock.dylib",
    ),
    (
        "veka/glass",
        "plugins/glass",
        "veka_plugin_glass.dll",
        "libveka_plugin_glass.dylib",
    ),
];

pub fn package(args: &[String]) -> ExitCode {
    let universal = args.iter().any(|a| a == "--universal");
    if cfg!(windows) {
        report(windows_setup())
    } else if cfg!(target_os = "macos") {
        report(mac_dmg(universal))
    } else {
        eprintln!("✗ `package` builds the installer of Windows or macOS: run it on one of them");
        ExitCode::FAILURE
    }
}

/// Builds in release; returns the folder of the products (`target/release`).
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

/// The system libraries to link with the static version of Veka (`--print native-static-libs`).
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
    let out = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{cmd:?} failed:\n{}",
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

/// The SDK: header, libraries, CMake, example. `libs`: (file produced, name in `sdk/lib`).
fn sdk(dest: &Path, products: &Path, libs: &[&str], static_libs: &str) -> Result<(), String> {
    let root = root();
    let lib = dest.join("lib");
    for d in [dest.join("include"), lib.clone()] {
        std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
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

/// The plugins shipped with Veka and built here, as packages (`plugin.vk` and `bin/`) in `dest`.
fn bundled_plugins(dest: &Path, products: &Path) -> Result<(), String> {
    for (id, src, windows, macos) in BUNDLED_PLUGINS {
        let lib = if cfg!(windows) { windows } else { macos };
        let package = dest.join(id);
        std::fs::create_dir_all(package.join("bin")).map_err(|e| format!("{}: {e}", package.display()))?;
        copy(&root().join(src).join("plugin.vk"), &package.join("plugin.vk"))?;
        copy(&products.join(lib), &package.join("bin").join(lib))?;
    }
    Ok(())
}

/// The other plugins shipped with Veka, from their published releases, in `dest`.
fn published_plugins(dest: &Path) -> Result<(), String> {
    published::PLUGINS.iter().try_for_each(|p| p.unpack(dest))
}

/// The code of the plugins shipped with Veka in `dest`, which macOS wants signed.
fn plugin_code(dest: &Path) -> Vec<PathBuf> {
    let built = BUNDLED_PLUGINS
        .iter()
        .map(|(id, _, _, lib)| dest.join(id).join("bin").join(lib));
    built
        .chain(published::PLUGINS.iter().flat_map(|p| p.code(dest)))
        .collect()
}

/// The veka command on its own: `bin/veka` and the plugins built with it, in `dest`.
fn command_line(dest: &Path, products: &Path) -> Result<(), String> {
    let (built, installed) = if cfg!(windows) {
        ("veka-run.exe", "veka.exe")
    } else {
        ("veka-run", "veka")
    };
    let bin = dest.join("bin");
    std::fs::create_dir_all(&bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    // `veka-run` installs under the name `veka` (see `crates/veka-run/src/main.rs`).
    copy(&products.join(built), &bin.join(installed))?;
    bundled_plugins(&dest.join("plugins"), products)
}

/// The name of the archive of `part` in a Release: Veka finds it by its end ([`Part::asset_suffixes`]).
fn archive_name(part: Part, version: &str) -> String {
    let name = match part {
        Part::Editor => "VekaEditor",
        Part::Cli => "VekaCLI",
        Part::Sdk => "VekaSDK",
    };
    let [windows, macos] = part.asset_suffixes();
    let suffix = if cfg!(windows) { windows } else { macos };
    format!("{name}-{version}{suffix}")
}

/// The archives of the parts installed without the editor, in `out`: the veka command, and the C and C++
/// SDK.
fn separate_parts(
    out: &Path,
    products: &Path,
    libs: &[&str],
    static_libs: &str,
    signtool: Option<&SignTool>,
) -> Result<(), String> {
    let cli = out.join("cli");
    fresh_dir(&cli)?;
    command_line(&cli, products)?;
    published_plugins(&cli.join("plugins"))?;
    let c_sdk = out.join("sdk");
    fresh_dir(&c_sdk)?;
    sdk(&c_sdk, products, libs, static_libs)?;
    if cfg!(target_os = "macos") {
        let dylib = c_sdk.join("lib/libveka.dylib");
        // The dylib's name is `@rpath/…`, not a path of the build machine.
        run(Command::new("install_name_tool")
            .args(["-id", "@rpath/libveka.dylib"])
            .arg(&dylib))?;
        for code in [dylib, cli.join("bin/veka")]
            .into_iter()
            .chain(plugin_code(&cli.join("plugins")))
        {
            sign(&code)?;
        }
    }
    if let Some(tool) = signtool {
        tool.sign_dir(&cli)?;
        tool.sign_dir(&c_sdk)?;
    }
    for (part, stage) in [(Part::Cli, cli), (Part::Sdk, c_sdk)] {
        let zip = out.join(archive_name(part, &file_version()));
        zip_dir(&stage, &zip, "")?;
        if cfg!(target_os = "macos") {
            signing::notarize(&zip)?;
        }
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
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
    std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))
}

/// Zips what `dir` holds into `zip`, under the folder `prefix` of the archive ("" for its root). Unix
/// permissions are kept (macOS programs).
pub fn zip_dir(dir: &Path, zip: &Path, prefix: &str) -> Result<(), String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", zip.display());
    let file = std::fs::File::create(zip).map_err(|e| err(&e))?;
    let mut archive = zip::ZipWriter::new(file);
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(|e| err(&e))? {
            let path = entry.map_err(|e| err(&e))?.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let relative = path.strip_prefix(dir).map_err(|e| err(&e))?;
            let name = Path::new(prefix)
                .join(relative)
                .to_string_lossy()
                .replace('\\', "/");
            let options = zip::write::SimpleFileOptions::default().large_file(true);
            #[cfg(unix)]
            let options = {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path)
                    .map_err(|e| err(&e))?
                    .permissions()
                    .mode();
                options.unix_permissions(mode)
            };
            archive.start_file(name, options).map_err(|e| err(&e))?;
            let mut content = std::fs::File::open(&path).map_err(|e| err(&e))?;
            std::io::copy(&mut content, &mut archive).map_err(|e| err(&e))?;
        }
    }
    archive.finish().map_err(|e| err(&e))?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Windows

fn windows_setup() -> Result<PathBuf, String> {
    let root = root();
    let signtool = SignTool::from_env()?;
    let signtool = signtool.as_ref();
    let products = build(None)?;
    let static_libs = native_static_libs(None)?;
    let out = root.join("target/package");
    let editor = out.join("editor");
    fresh_dir(&editor)?;
    // The command and the plugins, as on their own, then the editor's programs.
    command_line(&editor, &products)?;
    published_plugins(&editor.join("plugins"))?;
    copy(&products.join("VekaEditor.exe"), &editor.join("VekaEditor.exe"))?;
    // The player of exported apps (`veka_project::export`), next to the editor.
    copy(&products.join("VekaPlayer.exe"), &editor.join("VekaPlayer.exe"))?;
    if let Some(tool) = signtool {
        tool.sign_dir(&editor)?;
    }
    zip_dir(
        &editor,
        &out.join(archive_name(Part::Editor, &file_version())),
        "",
    )?;
    separate_parts(
        &out,
        &products,
        &["veka.dll", "veka.dll.lib", "veka.lib"],
        &static_libs,
        signtool,
    )?;
    // What the setup installs: Veka, and the icons of the setup and of projects.
    let stage = out.join("stage");
    fresh_dir(&stage)?;
    copy(&products.join("VekaHub.exe"), &stage.join("Veka.exe"))?;
    let assets = root.join("crates/veka-editor/assets");
    for icon in ["VekaEditor.ico", "VekaProject.ico"] {
        copy(&assets.join(icon), &stage.join(icon))?;
    }
    if let Some(tool) = signtool {
        tool.sign_dir(&stage)?;
    }
    let version = version();
    let file_version = file_version();
    let ver_name = release_name();
    let iscc = find_iscc().ok_or(
        "ISCC.exe (Inno Setup 6) not found: install it (https://jrsoftware.org/isdl.php or \
         `winget install JRSoftware.InnoSetup`)",
    )?;
    // Keep the original Inno engine for unattended updates and uninstallation.
    // Only the self-contained Veka front end belongs in the release directory.
    let engine = out.join("engine");
    std::fs::create_dir_all(&engine).map_err(|e| e.to_string())?;
    let filename = format!("VekaSetup-{file_version}-x64.exe");
    run(Command::new(iscc)
        .args(signtool.map(SignTool::inno))
        .args(signtool.map(|_| "/DSign"))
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
    if let Some(tool) = signtool {
        tool.sign(&setup)?;
    }
    opengl_plugin(&out, &products, signtool)?;
    Ok(setup)
}

/// The `veka/opengl` plugin, that a host program links instead of the SDK's library. Built last: it writes
/// `veka.dll` again, with OpenGL.
fn opengl_plugin(out: &Path, products: &Path, signtool: Option<&SignTool>) -> Result<(), String> {
    run(cargo().args(["build", "--release", "-p", "veka-ffi", "--features", "opengl"]))?;
    let package = out.join("opengl");
    fresh_dir(&package)?;
    opengl_package(&package, products)?;
    if let Some(tool) = signtool {
        tool.sign_dir(&package)?;
    }
    let name = format!("VekaOpenGL-{}-windows-x64-opengl.zip", file_version());
    zip_dir(&package, &out.join(name), "")
}

fn opengl_package(package: &Path, products: &Path) -> Result<(), String> {
    let source = root().join("plugins/opengl");
    for folder in ["include", "cmake"] {
        copy_dir(&source.join(folder), &package.join(folder))?;
    }
    for file in ["plugin.vk", "README.md"] {
        copy(&source.join(file), &package.join(file))?;
    }
    copy(
        &root().join("crates/veka-ffi/include/veka.h"),
        &package.join("include/veka.h"),
    )?;
    std::fs::create_dir_all(package.join("lib")).map_err(|e| e.to_string())?;
    for lib in ["veka.dll", "veka.dll.lib"] {
        copy(&products.join(lib), &package.join("lib").join(lib))?;
    }
    Ok(())
}

/// `ISCC.exe`: in the `PATH`, otherwise at the usual places of Inno Setup 6.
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

/// The macOS products in a folder: those of `target/release`, or merged by `lipo`.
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
        "VekaHub",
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

/// `target/package/VekaEditor.app`: the editor, and the `veka` command in `Resources`.
pub fn mac_app(universal: bool) -> Result<PathBuf, String> {
    if !cfg!(target_os = "macos") {
        return Err("`bundle` builds a macOS app: run it on a Mac".into());
    }
    mac_editor(&mac_products(universal)?.0)
}

/// [`mac_app`] from the programs built in `products`.
fn mac_editor(products: &Path) -> Result<PathBuf, String> {
    let root = root();
    let app = root.join("target/package/VekaEditor.app");
    let _ = std::fs::remove_dir_all(&app);
    let contents = app.join("Contents");
    let (macos, resources) = (contents.join("MacOS"), contents.join("Resources"));
    let bin = resources.join("bin");
    for d in [&macos, &bin] {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    copy(&products.join("VekaEditor"), &macos.join("VekaEditor"))?;
    // The player of exported apps (`veka_project::export`), next to the editor.
    copy(&products.join("VekaPlayer"), &macos.join("VekaPlayer"))?;
    copy(&products.join("veka-run"), &bin.join("veka"))?;
    let assets = root.join("crates/veka-editor/assets");
    for icon in ["VekaEditor.icns", "VekaProject.icns"] {
        copy(&assets.join(icon), &resources.join(icon))?;
    }
    bundled_plugins(&resources.join("plugins"), products)?;
    published_plugins(&resources.join("plugins"))?;
    std::fs::write(
        contents.join("Info.plist"),
        info_plist(&version(), &release_build().unwrap_or_else(version)),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(contents.join("PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
    // First the nested code, then the app.
    for code in [bin.join("veka"), macos.join("VekaPlayer")]
        .into_iter()
        .chain(plugin_code(&resources.join("plugins")))
    {
        sign(&code)?;
    }
    sign(&app)?;
    Ok(app)
}

/// `target/package/Veka.app`, the hub, from the programs `mac_app` built.
fn mac_hub(universal: bool) -> Result<PathBuf, String> {
    let root = root();
    let products = if universal {
        root.join("target/package/universal")
    } else {
        root.join("target/release")
    };
    let app = root.join("target/package/Veka.app");
    let contents = app.join("Contents");
    fresh_dir(&app)?;
    for d in [contents.join("MacOS"), contents.join("Resources")] {
        std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    copy(&products.join("VekaHub"), &contents.join("MacOS/Veka"))?;
    let assets = root.join("crates/veka-editor/assets");
    for icon in ["VekaEditor.icns", "VekaProject.icns"] {
        copy(&assets.join(icon), &contents.join("Resources").join(icon))?;
    }
    std::fs::write(
        contents.join("Info.plist"),
        hub_plist(&version(), &release_build().unwrap_or_else(version)),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(contents.join("PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
    sign(&app)?;
    Ok(app)
}

fn mac_dmg(universal: bool) -> Result<PathBuf, String> {
    let (products, static_libs) = mac_products(universal)?;
    let editor = mac_editor(&products)?;
    let hub = mac_hub(universal)?;
    let out = root().join("target/package");
    let zip = out.join(archive_name(Part::Editor, &file_version()));
    zip_dir(&editor, &zip, "VekaEditor.app")?;
    if signing::notarize(&zip)? {
        // Apple's answer goes in the app, not in the archive: zipped again with it.
        signing::staple(&editor)?;
        zip_dir(&editor, &zip, "VekaEditor.app")?;
    }
    separate_parts(
        &out,
        &products,
        &["libveka.dylib", "libveka.a"],
        &static_libs,
        None,
    )?;
    let stage = out.join("dmg");
    fresh_dir(&stage)?;
    run(Command::new("ditto").arg(&hub).arg(stage.join("Veka.app")))?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", stage.join("Applications"))
        .map_err(|e| format!("Applications link: {e}"))?;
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
    signing::codesign_image(&dmg)?;
    if signing::notarize(&dmg)? {
        signing::staple(&dmg)?;
    }
    Ok(dmg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn veka_installs_the_editor_archive() {
        use veka_install::installs::{Store, editor_exe};
        use veka_install::releases::Version;

        let root = std::env::temp_dir().join(format!("veka-xtask-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // The layout of a staged editor: the program (inside an app on macOS) and a file beside it.
        let stage = root.join("stage");
        let exe = editor_exe(&stage);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "editor").unwrap();
        std::fs::create_dir_all(stage.join("plugins")).unwrap();
        std::fs::write(stage.join("plugins/plugin.vk"), "plugin").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let zip = root.join("editor.zip");
        zip_dir(&stage, &zip, "").unwrap();
        let version = Version::from_id("0.96.0-261223.1").unwrap();
        let editor = Store::new(&root.join("data"))
            .install(&zip, version, None)
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(editor.dir.join("plugins/plugin.vk")).unwrap(),
            "plugin"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(editor.exe()).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
        }
        // Under a folder of its own, as `VekaEditor.app` is zipped.
        zip_dir(&stage, &zip, "VekaEditor.app").unwrap();
        let archive = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        assert!(archive.file_names().all(|n| n.starts_with("VekaEditor.app/")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn veka_installs_the_command_and_the_sdk_without_the_editor() {
        use veka_install::installs::{Part, Store};
        use veka_install::releases::Version;

        let root = std::env::temp_dir().join(format!("veka-xtask-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // What `cargo build` produces, faked.
        let products = root.join("products");
        std::fs::create_dir_all(&products).unwrap();
        let command = if cfg!(windows) { "veka-run.exe" } else { "veka-run" };
        let plugins =
            BUNDLED_PLUGINS.map(|(_, _, windows, macos)| if cfg!(windows) { windows } else { macos });
        for file in plugins.into_iter().chain([command, "libveka.a"]) {
            std::fs::write(products.join(file), file).unwrap();
        }
        let version = Version::from_id("0.108.0-261223.1").unwrap();
        let data = root.join("data");
        let install = |part: Part, stage: &Path| {
            let zip = root.join(archive_name(part, &version.id()));
            zip_dir(stage, &zip, "").unwrap();
            Store::of(&data, part).install(&zip, version, None).unwrap().dir
        };

        let stage = root.join("cli");
        command_line(&stage, &products).unwrap();
        let cli = install(Part::Cli, &stage);
        let program = if cfg!(windows) { "bin/veka.exe" } else { "bin/veka" };
        assert!(cli.join(program).is_file());
        for id in ["dock", "glass"] {
            assert!(cli.join(format!("plugins/veka/{id}/plugin.vk")).is_file(), "{id}");
        }

        let stage = root.join("sdk");
        sdk(&stage, &products, &["libveka.a"], "-lSystem").unwrap();
        let installed = install(Part::Sdk, &stage);
        for file in [
            "include/veka.h",
            "include/veka_plugin.h",
            "lib/libveka.a",
            "cmake/VekaConfig.cmake",
            "examples/compteur/compteur.c",
        ] {
            assert!(installed.join(file).is_file(), "{file}");
        }

        for lib in ["veka.dll", "veka.dll.lib"] {
            std::fs::write(products.join(lib), lib).unwrap();
        }
        let opengl = root.join("opengl");
        opengl_package(&opengl, &products).unwrap();
        for file in [
            "plugin.vk",
            "include/veka.h",
            "include/veka_sfml.hpp",
            "lib/veka.dll",
        ] {
            assert!(opengl.join(file).is_file(), "{file}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn les_bibliotheques_natives_sont_lues() {
        let stderr = "   Compiling veka-ffi\nnote: Link against the following native artifacts when linking against this static library.\nnote: native-static-libs: -framework AppKit -lobjc -lSystem\n";
        assert_eq!(parse_native_libs(stderr), "-framework AppKit -lobjc -lSystem");
        assert_eq!(parse_native_libs("rien"), "");
    }
}
