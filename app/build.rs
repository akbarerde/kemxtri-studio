fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let icon = manifest_dir
        .join("assets")
        .join("brand")
        .join("favicon.ico");
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("out dir"));
    let rc_path = out_dir.join("app.rc");
    let icon_path = icon.display().to_string().replace('\\', "/");
    std::fs::write(&rc_path, format!("1 ICON \"{icon_path}\"\n")).expect("write app.rc");
    println!("cargo:rerun-if-changed={}", icon.display());
    let _ = embed_resource::compile(&rc_path, embed_resource::NONE);
}
