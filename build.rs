fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "A1 Mini Handwriter");
        res.set("FileDescription", "Bambu Lab A1 mini Handwriting G-code Studio");
        res.set("LegalCopyright", "MIT License");
        let _ = res.compile();
    }
}
