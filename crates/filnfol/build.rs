//! Adds the icon and version information to the exe.

/// Compiles the Windows resources.
fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/filnfol.ico");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/filnfol.ico")
        .set("ProductName", "Filnfol")
        .set("FileDescription", "Filnfol")
        .set("CompanyName", "The Hello World Writer")
        .set("LegalCopyright", "Copyright (c) 1997-2026 The Hello World Writer");
    resource.compile()
}
