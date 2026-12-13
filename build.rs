/// Files embedded by the `gpdf-setup` binary (keep in sync with the
/// `PAYLOAD` table in `src/bin/gpdf-setup.rs`).
const SETUP_PAYLOAD: &[&str] = &[
    "gpdf-studio.exe",
    "qpdf.exe",
    "qpdf30.dll",
    "pdfium.dll",
    "concrt140.dll",
    "msvcp140.dll",
    "msvcp140_1.dll",
    "msvcp140_2.dll",
    "msvcp140_atomic_wait.dll",
    "msvcp140_codecvt_ids.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "QPDF-LICENSE.txt",
];

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=installer/payload");

    // scripts/build-installer.ps1 stages the real payload before packaging;
    // placeholders keep plain `cargo build` working on a clean checkout.
    let payload_dir = std::path::Path::new("installer/payload");
    let _ = std::fs::create_dir_all(payload_dir);
    for name in SETUP_PAYLOAD {
        let path = payload_dir.join(name);
        if !path.exists() {
            let _ = std::fs::write(&path, b"");
        }
    }

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=logo.ico not embedded: {e}");
        }
    }
}
