use std::process::Command;

fn resolve_version() -> String {
    if let Ok(v) = std::env::var("PEEK_VERSION") {
        let trimmed = v.trim().trim_start_matches('v');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(out) = Command::new("git")
        .args(["describe", "--tags", "--abbrev=0", "--match", "v*"])
        .output()
    {
        if out.status.success() {
            let tag = String::from_utf8_lossy(&out.stdout);
            let trimmed = tag.trim().trim_start_matches('v');
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }

    std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=PEEK_VERSION");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs/tags");

    let version = resolve_version();
    println!("cargo:rustc-env=PEEK_VERSION={version}");

    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/peek.ico").exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/peek.ico");
            res.set("FileVersion", &version);
            res.set("ProductVersion", &version);
            let _ = res.compile();
        }
    }
}
