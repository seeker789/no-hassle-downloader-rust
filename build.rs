fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winres::WindowsResource::new();
        res.set_icon("icon.ico");
        res.set("ProductName", "No-Hassle Downloader");
        res.set("FileDescription", "No-Hassle Downloader (Rust Native Windows Desktop)");
        let _ = res.compile();
    }
}
