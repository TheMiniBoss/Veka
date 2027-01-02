//! `cargo xtask bundle [--universal]` (macOS) : `target/package/VekaEditor.app`. `Veka.app`, the hub, is
//! built by `package` with [`hub_plist`].
//!
//! The app embeds the editor (`veka-editor`), the `veka` command and the SDK, and declares the Veka project:
//! a `MyApp.veka` folder that the Finder shows as a single document and opens with the editor. `--universal`:
//! Apple Silicon and Intel in the same executable (`lipo`).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::root;

/// The identifier of the app and that of the "Veka project" type.
pub const BUNDLE_ID: &str = "com.theminiboss.veka.editor";
pub const HUB_BUNDLE_ID: &str = "com.theminiboss.veka";
pub const PROJECT_UTI: &str = "com.theminiboss.veka.project";

pub fn bundle(args: &[String]) -> ExitCode {
    report(crate::package::mac_app(args.iter().any(|a| a == "--universal")))
}

pub fn report(r: Result<PathBuf, String>) -> ExitCode {
    match r {
        Ok(p) => {
            println!("✓ {}", p.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}

/// The version of the repository (`[workspace.package]` of `Cargo.toml`).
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

/// The `YYMMDD.N` build given by the Releases workflow (`VEKA_BUILD`), absent locally.
pub fn release_build() -> Option<String> {
    std::env::var("VEKA_BUILD").ok().filter(|b| !b.is_empty())
}

/// A stable (public) Release: `VEKA_CHANNEL=stable`, given by the Releases workflow for a `v*` tag.
pub fn stable() -> bool {
    std::env::var("VEKA_CHANNEL").as_deref() == Ok("stable") && release_build().is_some()
}

/// The version in file names: `0.1.0-261207.1`, or `0.1.0` without a build or for a stable Release.
pub fn file_version() -> String {
    match release_build() {
        Some(b) if !stable() => format!("{}-{b}", version()),
        _ => version(),
    }
}

/// The name shown to the user: `v0.1 (261207.1)`, or `v0.2` for a stable Release.
pub fn release_name() -> String {
    let version = version();
    if stable() {
        let full = display_version(&version, None);
        full.split(' ').next().unwrap_or(&full).to_string()
    } else {
        display_version(&version, release_build().as_deref())
    }
}

/// `v0.1 (261207.1)`: like `veka::version::display_of` (a trailing `.0` is dropped).
pub fn display_version(version: &str, build: Option<&str>) -> String {
    let short = version
        .strip_suffix(".0")
        .filter(|v| v.contains('.'))
        .unwrap_or(version);
    format!("v{short} ({})", build.unwrap_or("dev"))
}

/// `Info.plist` of the editor: the app, its icon, and the "Veka Project" document type (a `.veka` package),
/// which it opens when asked (Veka, the hub, is the default).
pub fn info_plist(version: &str, build: &str) -> String {
    plist(
        "Veka Editor",
        BUNDLE_ID,
        "VekaEditor",
        "Alternate",
        version,
        build,
    )
}

/// `Info.plist` of Veka, the hub: a double-click on a project opens it in its editor version.
pub fn hub_plist(version: &str, build: &str) -> String {
    // `veka://` links, from the website's Install buttons.
    let links = format!(
        r#"<key>CFBundleURLTypes</key>
	<array>
		<dict>
			<key>CFBundleURLName</key>
			<string>{HUB_BUNDLE_ID}</string>
			<key>CFBundleTypeRole</key>
			<string>Viewer</string>
			<key>CFBundleURLSchemes</key>
			<array>
				<string>veka</string>
			</array>
		</dict>
	</array>
	"#
    );
    let documents = "<key>CFBundleDocumentTypes</key>";
    plist("Veka", HUB_BUNDLE_ID, "Veka", "Owner", version, build).replacen(
        documents,
        &format!("{links}{documents}"),
        1,
    )
}

/// `name`: the app's; `rank`: how strongly it claims `.veka` projects (`LSHandlerRank`).
fn plist(name: &str, id: &str, executable: &str, rank: &str, version: &str, build: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>{name}</string>
	<key>CFBundleDisplayName</key>
	<string>{name}</string>
	<key>CFBundleIdentifier</key>
	<string>{id}</string>
	<key>CFBundleDevelopmentRegion</key>
	<string>fr</string>
	<key>CFBundleLocalizations</key>
	<array>
		<string>fr</string>
		<string>en</string>
	</array>
	<key>CFBundleAllowMixedLocalizations</key>
	<true/>
	<key>CFBundleExecutable</key>
	<string>{executable}</string>
	<key>CFBundleIconFile</key>
	<string>VekaEditor</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>{version}</string>
	<key>CFBundleVersion</key>
	<string>{build}</string>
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
			<string>{rank}</string>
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
        .map_err(|e| format!("copy of {}: {e}", from.display()))
}

pub fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} failed ({status})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_comes_from_the_workspace() {
        let v = version();
        assert!(v.split('.').count() == 3, "{v}");
    }

    #[test]
    fn veka_opens_projects_and_the_editor_only_offers_to() {
        let (hub, editor) = (hub_plist("1.2.3", "261207.2"), info_plist("1.2.3", "261207.2"));
        for p in [&hub, &editor] {
            assert!(p.contains("<string>veka</string>"), "{p}");
        }
        assert!(hub.contains("<string>Owner</string>"), "{hub}");
        assert!(hub.contains("<string>com.theminiboss.veka</string>"), "{hub}");
        assert!(editor.contains("<string>Alternate</string>"), "{editor}");
        // Only Veka takes `veka://` links.
        assert!(hub.contains("<key>CFBundleURLSchemes</key>"), "{hub}");
        assert!(!editor.contains("<key>CFBundleURLSchemes</key>"), "{editor}");
    }

    #[test]
    fn the_plist_declares_the_veka_package() {
        let p = info_plist("1.2.3", "261207.2");
        assert!(p.contains("<string>1.2.3</string>"));
        assert!(p.contains("<string>261207.2</string>"));
        assert!(p.contains("<string>veka</string>"));
        assert!(p.contains("com.apple.package"));
        assert!(p.contains("<key>LSTypeIsPackage</key>\n\t\t\t<true/>"));
    }
}
