//! Windows : l'icône et la version de `VekaEditor.exe` (propriétés du fichier, Explorateur).

fn main() {
    println!("cargo:rerun-if-changed=assets/VekaEditor.ico");
    println!("cargo:rerun-if-changed=../../apps/editeur/editeur.vk");
    // La cible, pas la machine qui compile.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/VekaEditor.ico")
            .set("ProductName", "Veka Editor")
            .set("FileDescription", "Veka Editor")
            .set("CompanyName", "TheMiniBoss");
        if let Err(e) = res.compile() {
            // Sans le compilateur de ressources (rc.exe), l'exécutable reste valable, sans icône.
            println!("cargo:warning=icône de VekaEditor.exe non ajoutée : {e}");
        }
    }
}
