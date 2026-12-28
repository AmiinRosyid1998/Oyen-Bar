//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/oyen-bar.ico")
        .set_manifest_file("res/oyen-bar.manifest")
        .set("ProductName", "Oyen Bar")
        .set("FileDescription", "Oyen Bar")
        .set("CompanyName", "Oyen Bar contributors")
        .set("OriginalFilename", "oyen-bar.exe")
        .set("InternalName", "oyen-bar")
        .set("LegalCopyright", "Oyen Bar contributors, based on Smooth by the Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
