# Peek — Ultra-Fast Native Windows 11 Image & Video Viewer

A lightweight, GPU-accelerated viewer written in pure Rust (`winit` + `wgpu` DX12 + `egui`) designed for instant cold startup (`<50ms`), zero-lag folder browsing, and classic Windows Photo Viewer ergonomics.

## Supported Formats
- **Raster (Pure Rust):** PNG, JPEG, WebP, BMP, GIF, TIFF, TGA, ICO
- **HDR / High Bit Depth (Pure Rust):** EXR, Radiance HDR (with ACES filmic tone mapping)
- **Vector & Design (Pure Rust):** SVG (`resvg`), Adobe PSD (flattened composite via `psd`)
- **Video (On-Demand FFmpeg):** MP4, MKV, MOV, WebM, AVI, WMV, M4V *(FFmpeg is only launched when you open a video—0 ms impact on image startup)*

## Controls
| Input | Action |
|---|---|
| **Mouse Wheel** | Smooth zoom centered on cursor (works on videos too!) |
| **Left-Click Drag** | Pan when zoomed in |
| **Right-Click** | Context menu (**Open with…**, Copy, Rotate, Fit/100%, Delete) |
| **Double-Click / Middle-Click / `0` / `1`** | Toggle Fit-to-Window ↔ 100% (1:1 pixel) |
| **Left / Right Arrow** | Previous / Next file (natural Windows sort) |
| **`Space`** | Pause / Resume video playback |
| **`Tab` (or `▲ Strip` button)** | Expand / collapse folder thumbnail carousel |
| **`Ctrl+L` / `Ctrl+R` (or HUD buttons)** | Rotate 90° left/right & auto-save to disk |
| **`Ctrl+C`** | Copy current frame/image to clipboard |
| **`Delete`** | Move file to Windows Recycle Bin |
| **Drag & Drop** | Open any image or video dropped onto the window |
| **`Esc`** | Close menu / strip or exit application |

---

## How to Upload to GitHub & Install on Windows 11 (No Coding Needed)

1. **Create a GitHub repository**
   - Go to [github.com/new](https://github.com/new), name it `peek`, and click **Create repository**.
2. **Upload these files**
   - Unzip the downloaded archive on your PC.
   - On your new GitHub repository page, click **uploading an existing file**.
   - Drag the entire contents of the `peek` folder (including `.github`, `installer`, `src`, `Cargo.toml`, `README.md`, etc.) into the upload box and click **Commit changes**.
3. **Download the Installer (`Peek-Setup-x64.exe`)**
   - Click the **Actions** tab at the top of your GitHub repository.
   - Click the latest **Build Windows Installer & Executable** run (wait ~3–4 minutes for the green checkmark).
   - Scroll to **Artifacts** at the bottom and download **`Peek-Setup-x64`**.
4. **Install & Update**
   - Run `Peek-Setup-x64.exe`. It installs `peek.exe` + `ffmpeg.exe` + `ffprobe.exe` and automatically registers **Peek** in Windows 11's **Open with** menu and **Default Apps**.
   - Whenever you build a new version later, just run the new `Peek-Setup-x64.exe`—it updates your existing installation cleanly.
