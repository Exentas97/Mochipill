fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let mut details = winresource::WindowsResource::new();
    details
        .set("FileDescription", "Mochipill")
        .set("ProductName", "Mochipill")
        .set("CompanyName", "Redwan Rahat (Exentas)")
        .set("LegalCopyright", "MIT License")
        .set("OriginalFilename", "mochipill.exe");
    // no rc.exe or windres? build anyway, just without the details
    if let Err(error) = details.compile() {
        println!("cargo:warning=Building without file details: {error}");
    }
}
