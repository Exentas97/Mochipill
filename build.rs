//! Adds the name, version and publisher shown in the file details of the app.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let mut details = winresource::WindowsResource::new();
    // Task Manager uses the description as the app's name.
    details
        .set("FileDescription", "Mochipill")
        .set("ProductName", "Mochipill")
        .set("CompanyName", "Redwan Rahat (Exentas)")
        .set("LegalCopyright", "MIT License")
        .set("OriginalFilename", "mochipill.exe");
    // Needs rc.exe or windres. The app works the same without the details, so a
    // missing tool should not stop anyone from building it.
    if let Err(error) = details.compile() {
        println!("cargo:warning=Building without file details: {error}");
    }
}
