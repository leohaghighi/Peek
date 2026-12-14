# Peek — Ultra-Fast Native Windows 11 Image & Video Viewer

> **Disclaimer:** Microsoft PowerToys already includes a file previewer called **Peek**—**this is not that tool.** This is an independent, lightweight, GPU-accelerated native Windows 11 image and video viewer.

Peek is built in Rust (`winit` + `wgpu` DX12 + `egui`) for `<50 ms` cold startup, zero-lag folder browsing, and classic Windows Photo Viewer ergonomics.

---

## Features

- **Universal Image Support:**
  - **Pure Rust:** PNG, JPEG, WebP, BMP, GIF, TIFF, TGA, ICO, QOI, PNM, DDS, Farbfeld, SVG (`resvg`), Adobe PSD (flattened composite via `psd`), EXR & Radiance HDR (ACES filmic tone mapping), plus automatic EXIF orientation.
  - **Windows Imaging Component (WIC) Fallback:** Natively decodes **JXR**, **WDP/HDP**, **HEIC/HEIF**, **AVIF**, **DNG/RAW**, and any codec installed in Windows 11—with zero external DLLs.
- **On-Demand Video Playback:** Plays **MP4, MKV, MOV, WebM, AVI, WMV, M4V** with a live **seek bar**, **Space** to pause/resume, and real-time cursor-centered zoom/pan. FFmpeg is only launched when you open a video (`0 ms` impact on image startup).
- **Windows 11 Design:** Dark `#202020` title bar, rounded corners, custom vector HUD icons, auto-hiding 2-row toolbar, and a compact, scrollbar-free thumbnail strip scrollable with the mouse wheel.
- **Built-in Settings & Self-Updater:** Configure UI scale, auto-hide delay, image-only mode, thumbnail cropping, custom FFmpeg path (with automatic cleanup of internal FFmpeg), one-click FFmpeg download, and automatic GitHub release updates (`github.com/leohaghighi/Peek`).

---

## Controls

| Input | Action |
|---|---|
| **Mouse Wheel** | Smooth zoom centered on cursor (or scroll thumbnail strip when hovering it) |
| **Left-Click Drag** | Pan when zoomed in |
| **Right-Click** | Context menu (**Open with…**, **Locate in Explorer**, Copy, Rotate, **Settings…**, Delete) |
| **Double-Click / Middle-Click / `0` / `1`** | Toggle Fit-to-Window ↔ 100% (1:1 pixel) |
| **Left / Right Arrow** | Previous / Next file (Windows natural filename sorting) |
| **`Space`** | Pause / Resume video |
| **`Tab` (or Strip button)** | Expand / collapse thumbnail strip (remembered across launches) |
| **`Ctrl+L` / `Ctrl+R`** | Rotate 90° left/right & auto-save to disk |
| **`Ctrl+C`** | Copy current image or video frame to clipboard |
| **`Delete`** | Move file to Windows Recycle Bin |
| **`Esc`** | Close menu / settings / strip, or exit app |

---

## Installation (No Coding Needed)

1. Download **`Peek-Setup-x64.exe`** from the [Releases](https://github.com/leohaghighi/Peek/releases) page (or from the **Actions** tab artifacts).
2. Run **`Peek-Setup-x64.exe`**. It installs `peek.exe` + `ffmpeg.exe` + `ffprobe.exe` and registers **Peek** in Windows 11's **Open with** menu and **Default Apps**.
3. To update later, either click **Check for Updates** inside Peek's **Settings** window or run a newer `Peek-Setup-x64.exe`.

### Building Locally
Requires [Rust](https://rust-lang.org/tools/install) (with MSVC C++ Build Tools):
```powershell
cargo build --release
```
