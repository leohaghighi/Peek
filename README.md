# Peek — Ultra-Fast Native Windows 11 Image Viewer

A lightweight, GPU-accelerated image viewer written in pure Rust (`winit` + `wgpu` DX12 + `egui`) designed for instant cold startup (`<50ms`), zero-lag folder browsing, and classic Windows Photo Viewer ergonomics.

## Supported Formats (Zero External DLLs)
- **Raster:** PNG, JPEG, WebP, BMP, GIF, TIFF, TGA, ICO
- **HDR / High Bit Depth:** EXR, Radiance HDR (with automatic ACES filmic tone mapping)
- **Vector:** SVG (via `resvg` + `tiny-skia`)
- **Design:** Adobe PSD (reads the flattened composite image via `psd`)
- **Metadata:** Automatic EXIF orientation correction

## Controls
| Input | Action |
|---|---|
| **Mouse Wheel** | Smooth zoom centered on cursor |
| **Left-Click Drag** | Pan when zoomed in |
| **Right-Click** | Context menu (**Open with…**, Copy, Rotate, Fit/100%, Delete) |
| **Double-Click / Middle-Click / `0` / `1`** | Toggle Fit-to-Window ↔ 100% (1:1 pixel) |
| **Left / Right Arrow** | Previous / Next image (natural Windows sort) |
| **`Tab` (or `▲ Strip` button)** | Expand / collapse folder thumbnail carousel |
| **`Ctrl+L` / `Ctrl+R` (or HUD buttons)** | Rotate 90° left/right & auto-save to disk |
| **`Ctrl+C`** | Copy image to clipboard |
| **`Delete`** | Move image to Windows Recycle Bin |
| **Drag & Drop** | Open any image dropped onto the window |
| **`Esc`** | Close menu / strip or exit application |

---

## How to Upload to GitHub & Get `peek.exe` (No Coding Needed)

1. **Create a GitHub repository**
   - Go to [github.com/new](https://github.com/new), name it `peek`, and click **Create repository**.
2. **Upload these files**
   - Unzip the downloaded archive on your PC.
   - On your new GitHub repository page, click **uploading an existing file** (or **Add file → Upload files**).
   - Drag the entire contents of the `peek` folder (including `.github`, `src`, `Cargo.toml`, `README.md`, etc.) into the upload box and click **Commit changes**.
3. **Download your compiled `peek.exe`**
   - Click the **Actions** tab at the top of your GitHub repository.
   - Click the latest **Build Windows Executable** workflow run.
   - Once it finishes (green checkmark, ~2–4 minutes), scroll to **Artifacts** at the bottom and download **`peek-windows-x64`** (which contains `peek.exe`).
4. **Set as Default Photo Viewer on Windows 11**
   - Place `peek.exe` in a permanent folder (e.g., `C:\Tools\peek.exe`).
   - Right-click any image → **Open with → Choose another app → Choose an app on your PC** → select `peek.exe` → check **Always**.
