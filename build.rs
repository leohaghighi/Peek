fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/peek.ico").exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/peek.ico");
            let _ = res.compile();
        }
    }
}
