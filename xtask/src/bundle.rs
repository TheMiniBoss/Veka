//! `cargo xtask bundle [--universal]` (macOS) : `target/package/VekaEditor.app`.
//!
//! L'app embarque l'éditeur (`veka-editor`), son icône, et déclare le projet Veka : un dossier
//! `MonApp.veka` que le Finder montre comme un seul document et ouvre avec l'éditeur.
//! `--universal` : Apple Silicon et Intel dans le même exécutable (`lipo`).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::{cargo, root};

/// L'identifiant de l'app et celui du type « Projet Veka ».
pub const BUNDLE_ID: &str = "com.theminiboss.veka.editor";
pub const PROJECT_UTI: &str = "com.theminiboss.veka.project";

pub fn bundle(args: &[String]) -> ExitCode {
    if !cfg!(target_os = "macos") {
        eprintln!("✗ `bundle` crée une app macOS : à lancer sur un Mac");
        return ExitCode::FAILURE;
    }
    let universal = args.iter().any(|a| a == "--universal");
    match make_app(universal) {
        Ok(app) => {
            println!("✓ {}", app.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}

/// Construit l'éditeur en release et assemble `VekaEditor.app`. Rend son chemin.
pub fn make_app(universal: bool) -> Result<PathBuf, String> {
    let root = root();
    let binary = if universal {
        let targets = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
        let mut parts = Vec::new();
        for t in targets {
            run(cargo().args(["build", "--release", "-p", "veka-editor", "--target", t]))?;
            parts.push(root.join(format!("target/{t}/release/VekaEditor")));
        }
        let out = root.join("target/release/VekaEditor-universal");
        run(Command::new("lipo")
            .arg("-create")
            .args(&parts)
            .arg("-output")
            .arg(&out))?;
        out
    } else {
        run(cargo().args(["build", "--release", "-p", "veka-editor"]))?;
        root.join("target/release/VekaEditor")
    };

    let app = root.join("target/package/VekaEditor.app");
    let _ = std::fs::remove_dir_all(&app);
    let contents = app.join("Contents");
    let (macos, resources) = (contents.join("MacOS"), contents.join("Resources"));
    for d in [&macos, &resources] {
        std::fs::create_dir_all(d).map_err(|e| format!("{} : {e}", d.display()))?;
    }
    copy(&binary, &macos.join("VekaEditor"))?;
    let assets = root.join("crates/veka-editor/assets");
    for icon in ["VekaEditor.icns", "VekaProject.icns"] {
        copy(&assets.join(icon), &resources.join(icon))?;
    }
    let plist = info_plist(&version());
    std::fs::write(contents.join("Info.plist"), plist).map_err(|e| e.to_string())?;
    std::fs::write(contents.join("PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
    // Signature ad hoc : obligatoire sur Apple Silicon (pas de certificat pour l'instant).
    run(Command::new("codesign")
        .args(["--force", "--deep", "--sign", "-"])
        .arg(&app))?;
    Ok(app)
}

/// La version du dépôt (`[workspace.package]` du `Cargo.toml`).
pub fn version() -> String {
    let toml = std::fs::read_to_string(root().join("Cargo.toml")).unwrap_or_default();
    toml.lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| {
            let v = l.trim().strip_prefix("version")?.trim().strip_prefix('=')?;
            Some(v.trim().trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "0.0.0".into())
}

/// `Info.plist` : l'app, son icône, et le type de document « Projet Veka » (un paquet `.veka`).
pub fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>Veka Editor</string>
	<key>CFBundleDisplayName</key>
	<string>Veka Editor</string>
	<key>CFBundleIdentifier</key>
	<string>{BUNDLE_ID}</string>
	<key>CFBundleExecutable</key>
	<string>VekaEditor</string>
	<key>CFBundleIconFile</key>
	<string>VekaEditor</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>{version}</string>
	<key>CFBundleVersion</key>
	<string>{version}</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
	<key>CFBundleDocumentTypes</key>
	<array>
		<dict>
			<key>CFBundleTypeName</key>
			<string>Veka Project</string>
			<key>CFBundleTypeRole</key>
			<string>Editor</string>
			<key>CFBundleTypeIconFile</key>
			<string>VekaProject</string>
			<key>LSHandlerRank</key>
			<string>Owner</string>
			<key>LSTypeIsPackage</key>
			<true/>
			<key>LSItemContentTypes</key>
			<array>
				<string>{PROJECT_UTI}</string>
			</array>
		</dict>
	</array>
	<key>UTExportedTypeDeclarations</key>
	<array>
		<dict>
			<key>UTTypeIdentifier</key>
			<string>{PROJECT_UTI}</string>
			<key>UTTypeDescription</key>
			<string>Veka Project</string>
			<key>UTTypeIconFile</key>
			<string>VekaProject</string>
			<key>UTTypeConformsTo</key>
			<array>
				<string>com.apple.package</string>
				<string>public.composite-content</string>
			</array>
			<key>UTTypeTagSpecification</key>
			<dict>
				<key>public.filename-extension</key>
				<array>
					<string>veka</string>
				</array>
			</dict>
		</dict>
	</array>
</dict>
</plist>
"#
    )
}

pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("copie de {} : {e}", from.display()))
}

pub fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?} : {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} a échoué ({status})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_vient_du_workspace() {
        let v = version();
        assert!(v.split('.').count() == 3, "{v}");
    }

    #[test]
    fn le_plist_declare_le_paquet_veka() {
        let p = info_plist("1.2.3");
        assert!(p.contains("<string>1.2.3</string>"));
        assert!(p.contains("<string>veka</string>"));
        assert!(p.contains("com.apple.package"));
        assert!(p.contains("<key>LSTypeIsPackage</key>\n\t\t\t<true/>"));
    }
}
