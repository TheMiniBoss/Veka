//! Windows: the icon and version of `Veka.exe` (file properties, Explorer).

fn main() {
    println!("cargo:rerun-if-changed=../veka-editor/assets/VekaEditor.ico");
    println!("cargo:rerun-if-env-changed=VEKA_BUILD");
    // The target, not the machine that compiles.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        // The Veka mark.
        res.set_icon("../veka-editor/assets/VekaEditor.ico")
            .set("ProductName", "Veka")
            .set("FileDescription", "Veka")
            .set("CompanyName", "TheMiniBoss");
        if let Some(build) = std::env::var("VEKA_BUILD").ok().filter(|b| !b.is_empty()) {
            let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
            res.set("ProductVersion", &format!("{version} ({build})"));
        }
        if let Err(e) = res.compile() {
            // Without the resource compiler (rc.exe), the program still works, without its icon.
            println!("cargo:warning=Veka.exe has no icon: {e}");
        }
    }
}
