//! Windows : l'icône et la version de `VekaEditor.exe` (propriétés du fichier, Explorateur).

fn main() {
    println!("cargo:rustc-check-cfg=cfg(veka_packaged)");
    println!("cargo:rerun-if-env-changed=VEKA_SETUP_ENGINE");
    if let Some(engine) = std::env::var_os("VEKA_SETUP_ENGINE") {
        println!(
            "cargo:rerun-if-changed={}",
            std::path::Path::new(&engine).display()
        );
        println!("cargo:rustc-cfg=veka_packaged");
    }
    println!("cargo:rerun-if-changed=assets/VekaEditor.ico");
    println!("cargo:rerun-if-changed=../../apps/editor/editor.vk");
    println!("cargo:rerun-if-changed=../../apps/editor/loading.vk");
    println!("cargo:rerun-if-changed=../../apps/hub/aurora.vk");
    println!("cargo:rerun-if-env-changed=VEKA_BUILD");
    // La cible, pas la machine qui compile.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/VekaEditor.ico")
            .set("ProductName", "Veka Editor")
            .set(
                "FileDescription",
                if std::env::var_os("VEKA_SETUP_ENGINE").is_some() {
                    "Veka Setup"
                } else {
                    "Veka Editor"
                },
            )
            .set("CompanyName", "TheMiniBoss");
        // "0.1.0 (261207.1)" in the file properties (the GitHub Releases build).
        if let Some(build) = std::env::var("VEKA_BUILD").ok().filter(|b| !b.is_empty()) {
            let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
            res.set("ProductVersion", &format!("{version} ({build})"));
        }
        if let Err(e) = res.compile() {
            // Sans le compilateur de ressources (rc.exe), l'exécutable reste valable, sans icône.
            println!("cargo:warning=icône de VekaEditor.exe non ajoutée : {e}");
        }
    }
}
