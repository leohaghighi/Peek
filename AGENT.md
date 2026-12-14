# AGENT.md — Project State & Architecture Guide

> **Maintainer Rule:** Update this file with each release so future AI agents and contributors have an accurate map of the codebase.

## Current Release: v1.2.0
- **Repository:** `github.com/leohaghighi/Peek`
- **Target Platform:** Windows 11 (`x86_64-pc-windows-msvc`), DirectX 12 via `wgpu 24`.

## Architecture Overview
- **`src/main.rs`**: Entry point (`windows_subsystem = "windows"` in release), parses `argv[1]`, creates `winit` `EventLoop<AppEvent>`.
- **`src/config.rs`**: Loads/saves user settings in `%LOCALAPPDATA%\Peek\config.ini` (`carousel_open`, `ui_scale`, `hud_hide_delay_secs`, `images_only`, `crop_thumbnails`, `custom_ffmpeg_path`, `auto_check_updates`).
- **`src/app.rs`**: Central `App` state machine (`ApplicationHandler<AppEvent>`), input routing, 3-slot cache coordination, serialized rotation save queue (`mpsc`), `ControlFlow::WaitUntil` HUD auto-hide timer, and video session lifecycle.
- **`src/cache.rs`**: 3-slot sliding window (`prev`, `current`, `next`) holding `Arc<Vec<u8>>` + `GpuImage`.
- **`src/directory.rs`**: Background directory scanner with `natord` natural sorting and `images_only` filtering.
- **`src/decoder/`**:
  - `mod.rs`: `DecoderPool` (Rayon main pool + dedicated 2-thread thumbnail pool) with generation-based cancellation.
  - `raster.rs`: `image` crate decoding + EXIF orientation + ACES HDR/EXR tonemapping + `imageops::rotate90`/`rotate270` + atomic temp-file save.
  - `wic.rs`: Windows Imaging Component (`IWICImagingFactory`) fallback for `.jxr`, `.heic`, `.avif`, `.dng`, `.wdp`, etc.
  - `svg.rs` / `psd_decode.rs`: `resvg` vector rasterization and `psd` composite RGBA extraction.
  - `video.rs`: On-demand `ffmpeg.exe` / `ffprobe.exe` subprocess streamer (raw RGBA pipe, seeking via `-ss`, pause/resume, thumbnail extraction).
- **`src/renderer/`**:
  - `mod.rs`: `wgpu` DX12 setup, two-pass render (custom WGSL quad + `egui-wgpu` overlay).
  - `shader.wgsl` / `image_pass.rs`: Top-left UV-aligned quad shader, linear/nearest sampler switching.
  - `hud.rs`: Custom vector icons, 2-row bottom HUD, video seek bar, compact crop-capable scrollbar-free thumbnail strip, right-click context menu, and Settings modal.
- **`src/platform/windows.rs`**: Windows 11 DWM styling (`DWMWA_USE_IMMERSIVE_DARK_MODE`, rounded corners, `#202020` caption, `#3D3D3D` border), native `SHOpenWithDialog`, `explorer.exe /select,` (stripping `\\?\` UNC prefix).
- **`src/updater.rs`**: Pure-Rust `ureq` + `zip` helpers for downloading/updating FFmpeg and checking/installing GitHub releases from `leohaghighi/Peek`.
- **`installer/peek.iss`** & **`assets/peek.ico`**: Inno Setup installer registering Peek in `HKCU\Software\Classes\Applications\peek.exe` and `HKCU\Software\RegisteredApplications`.
