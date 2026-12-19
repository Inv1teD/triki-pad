fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../../assets/icon.ico")
        .set("CompanyName", "Triki Pad contributors")
        .set("FileDescription", "Triki Pad")
        .set("InternalName", "Triki Pad")
        .set("LegalCopyright", "MIT License")
        .set("OriginalFilename", "Triki Pad.exe")
        .set("ProductName", "Triki Pad")
        .set("FileVersion", &version)
        .set("ProductVersion", &version);
    if let Err(e) = resource.compile() {
        println!("cargo:warning=winresource: {e}");
    }
}
