# Project Roadmap

## v1.1 — Core Viewer, Video & Installer (Included)
- [x] DirectX 12 GPU-accelerated rendering via `wgpu`
- [x] Off-thread decoding with generation-based cancellation
- [x] 3-slot (`prev` / `current` / `next`) texture cache
- [x] Pure-Rust decoders: PNG, JPEG, WebP, BMP, GIF, TIFF, TGA, ICO, SVG, EXR/HDR, PSD
- [x] On-demand FFmpeg video playback (MP4, MKV, MOV, WebM, AVI, WMV) with 0 ms image startup overhead
- [x] EXIF orientation auto-rotation
- [x] Natural filename sorting (`img2` before `img10`)
- [x] Cursor-centered zoom, pan clamping, Fit ↔ 100% toggle
- [x] Auto-hiding dark HUD overlay with action buttons & Windows 11 dark title bar
- [x] Expandable folder thumbnail carousel (`Tab` / `▲ Strip`)
- [x] Rotate 90° Left/Right with automatic save (`Ctrl+L` / `Ctrl+R`)
- [x] Copy image to clipboard (`Ctrl+C`)
- [x] Right-click context menu with Windows **Open with…**
- [x] Delete to Windows Recycle Bin (`Del`)
- [x] Inno Setup Windows installer (`Peek-Setup-x64.exe`) with **Open with** & upgrade support

## v1.2 — Future Polish
- [ ] Video timeline scrubber & audio playback
- [ ] Animated GIF & animated WebP frame playback
- [ ] Fullscreen mode (`F11`)
