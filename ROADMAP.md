# Project Roadmap

## v1.0 — Core Viewer (Included)
- [x] DirectX 12 GPU-accelerated rendering via `wgpu`
- [x] Off-thread decoding with generation-based cancellation
- [x] 3-slot (`prev` / `current` / `next`) texture cache
- [x] Pure-Rust decoders: PNG, JPEG, WebP, BMP, GIF, TIFF, TGA, ICO, SVG, EXR/HDR, PSD
- [x] EXIF orientation auto-rotation
- [x] Natural filename sorting (`img2` before `img10`)
- [x] Cursor-centered zoom, pan clamping, Fit ↔ 100% toggle
- [x] Auto-hiding dark HUD overlay & Windows 11 dark title bar
- [x] CLI file association & drag-and-drop support

## v1.1 — Polish & Animation
- [ ] Animated GIF & animated WebP frame playback
- [ ] Copy image to Windows clipboard (`Ctrl+C`)
- [ ] Delete current image to Windows Recycle Bin (`Del`)

## v1.2 — Power Features
- [ ] Optional lossless rotation (`Ctrl+R` / `Ctrl+L`)
- [ ] Checkerboard toggle for transparent PNG/SVG/PSD
- [ ] Fullscreen mode (`F11`)
