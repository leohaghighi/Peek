#[cfg(target_os = "windows")]
mod windows;

#[cfg(not(target_os = "windows"))]
mod windows {
    use std::cmp::Ordering;
    use std::path::Path;
    use winit::window::Window;

    pub fn apply_dark_titlebar(_window: &Window) {}

    pub fn natural_cmp(a: &str, b: &str) -> Ordering {
        natord::compare_ignore_case(a, b)
    }

    pub fn open_with_dialog(_path: &Path) {}
}

pub use windows::{apply_dark_titlebar, natural_cmp, open_with_dialog};
