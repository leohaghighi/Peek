#[cfg(target_os = "windows")]
mod windows;

#[cfg(not(target_os = "windows"))]
mod windows {
    use std::cmp::Ordering;
    use std::path::{Path, PathBuf};
    use winit::window::Window;

    pub fn apply_win11_style(_window: &Window) {}

    pub fn natural_cmp(a: &str, b: &str) -> Ordering {
        natord::compare_ignore_case(a, b)
    }

    pub fn open_with_dialog(_path: &Path) {}

    pub fn locate_in_explorer(_path: &Path) {}

    pub fn strip_unc_prefix(path: &Path) -> PathBuf {
        path.to_path_buf()
    }
}

pub use windows::{
    apply_win11_style, locate_in_explorer, natural_cmp, open_with_dialog, strip_unc_prefix,
};
