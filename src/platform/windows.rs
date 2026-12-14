use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND as WinHWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::UI::Shell::{SHOpenWithDialog, OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OPENASINFO};

pub fn strip_unc_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

/// Applies Windows 11 dark mode, rounded corners, and #202020/#3D3D3D frame colors.
pub fn apply_win11_style(window: &Window) {
    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = WinHWND(win32.hwnd.get() as *mut _);
            let use_dark: i32 = 1;
            let corner_round: i32 = 2; // DWMWCP_ROUND
            let caption_color: u32 = 0x0020_2020; // #202020
            let border_color: u32 = 0x003D_3D3D; // #3D3D3D

            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    &use_dark as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(33), // DWMWA_WINDOW_CORNER_PREFERENCE
                    &corner_round as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(35), // DWMWA_CAPTION_COLOR
                    &caption_color as *const u32 as *const _,
                    std::mem::size_of::<u32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(34), // DWMWA_BORDER_COLOR
                    &border_color as *const u32 as *const _,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

/// Windows-style natural filename comparison ("img2" before "img10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    natord::compare_ignore_case(a, b)
}

/// Opens the native Windows 11 "Open with" dialog for the given file.
pub fn open_with_dialog(path: &Path) {
    let clean = strip_unc_prefix(path);
    let wide: Vec<u16> = clean
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    std::thread::spawn(move || {
        let info = OPENASINFO {
            pcszFile: PCWSTR(wide.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC,
        };
        unsafe {
            let _ = SHOpenWithDialog(WinHWND::default(), Some(&info));
        }
    });
}

/// Opens Windows Explorer with the file highlighted.
pub fn locate_in_explorer(path: &Path) {
    let clean = strip_unc_prefix(path);
    let _ = std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", clean.display()))
        .spawn();
}
