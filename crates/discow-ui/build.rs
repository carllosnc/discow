fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");

    #[cfg(target_os = "windows")]
    {
        let icon = std::path::Path::new("../../assets/icon.ico");
        let mut res = winresource::WindowsResource::new();
        if icon.exists() {
            res.set_icon(&icon.to_string_lossy());
        } else {
            println!("cargo:warning=assets/icon.ico not found; building without an embedded icon");
        }
        res.set("FileDescription", "Discow Disk Analyzer");
        res.set("ProductName", "Discow");
        res.set("OriginalFilename", "discow.exe");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 Carlos Costa & Discow Contributors",
        );
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to compile Windows resources: {e}");
        }
    }
}
