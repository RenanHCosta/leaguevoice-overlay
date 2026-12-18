// Embute o ícone e as informações de versão no .exe do Windows.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "League Voice Overlay")
            .set("FileDescription", "League Voice Overlay")
            .set("LegalCopyright", "MIT License. Not endorsed by Riot Games.");
        res.compile()
            .expect("falha ao compilar o recurso do Windows");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
