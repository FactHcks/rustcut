# RustCut — Native Rust Nonlinear Video Editor

**RustCut** is a native Rust nonlinear short-form and multi-track video editor modeled 1:1 on **CapCut Desktop's** dark studio UI and workflow (`#141416` background, `#1E1E22` panels, `#00C4CC` cyan accents), targeting Arch Linux (Wayland / X11) with Vulkan **`wgpu 31.0.1`** and **`egui` / `eframe 0.38.0`**.

---

## Workspace Architecture (5 Crates)

| Crate | Purpose |
|---|---|
| `crates/rustcut-core` | Non-destructive multi-track timeline engine (magnetic main track, overlays/PIP, audio, text/stickers, adjustment layers), transition junctions, GPU clip masks, In/Out/Combo clip animations, keyframe evaluator (Linear, Ease-In, Ease-Out, Ease-In-Out, custom Cubic-Bezier), speed (`0.1x–100x`), Reverse Playback, Freeze Frame insertion, CapCut velocity ramps (`Montage`, `Hero`, `Bullet`, `Jump Cut`, `Flash In`, `Flash Out`), Undo/Redo stack, magnetic snap, ripple delete, blade split, Q/W quick-trim, clip duplicate, timeline markers, `.rustcut` JSON/MessagePack save/load, and CapCut `draft_content.json` importer. |
| `crates/rustcut-render` | Headless-capable Vulkan **`wgpu 31.0.1`** multi-pass GPU compositing engine with ping-pong render targets, 2D/2.5D transform matrices, 8 blend modes, GPU clip masking (7 shapes with feather & invert), **60 WGSL GPU transitions** across 8 categories, 13-parameter color grading + `.cube` 3D LUT trilinear sampling, **12 GPU VFX shaders** (including Chroma Key with spill suppression, Halftone Comic, Thermal Vision, Mirror Kaleidoscope), and animated text/caption rasterization. |
| `crates/rustcut-media` | `ffmpeg` / `ffprobe` integration with hardware-accelerated decoding (automatic software fallback), frame-accurate seeking backed by a strictly bounded **`<= 512 MB` LRU decoded-frame cache**, audio waveform peak extraction, and MP4 Export Engine (`h264_nvenc` / `hevc_nvenc` with automatic `libx264` fallback) across `720p`, `1080p`, `1440p`, and `4K 2160p` at `24/30/60fps` (`9:16`, `16:9`, `1:1`, `4:5`). |
| `crates/rustcut-ui` | `eframe 0.38.0` / `egui 0.38.0` 4-zone dark studio interface: Top Bar, Top-Left Asset & Searchable 8-Category Transitions Browser with drag-and-drop, Center GPU Preview Viewport with interactive bounding-box transform gizmos, center snap guides & toggleable **Live RGB Histogram Scopes HUD**, Right Context-Sensitive Inspector (`Basic`, `Mask`, `Cutout`, `Speed`, `Animation`, `Color`, `Transition`, `Audio`, `Text`, `Adjustment`) with keyframe diamond toggles, Bottom Magnetic Timeline with waveforms, keyframe diamonds, clickable ruler markers & transition junction badges, and Export Modal with 1-click platform presets (TikTok/Reels, YouTube 4K/1080p, IG Feed). |
| `crates/rustcut-captions` | Offline local auto-captions powered by optional `whisper-rs` (gated behind `--features captions`), plus script/SRT word-timed subtitle generation with animated caption styles (`Pop-In Highlight`, `Bounce`, `Karaoke Fill`, `Outline / Glow`). |

---

## 60 GPU WGSL Transitions (8 Categories)

All 60 transitions accept `tex_a`, `tex_b`, normalized `progress (0.0..1.0)`, `direction`, and `intensity` uniforms in `crates/rustcut-render/src/shaders/transitions.wgsl`:

1. **Basic & Fade (8):** Cross Dissolve, Dip to Black, Dip to White, Luma Fade, Additive Glow Dissolve, Film Burn, Exposure Bloom Fade, Vintage Sepia Fade.
2. **Camera & Whip Motion (9):** Whip Pan (Left/Right/Up/Down), Fast Push In, Fast Pull Out, Camera Shake Cut, 3D Flip (Horizontal/Vertical), Spin Zoom, Pendulum Swing, Dutch Roll Cut, 3D Cube Rotate (Horizontal/Vertical).
3. **Zoom & Warp (8):** Hyper Zoom In, Hyper Zoom Out, Optical Barrel Warp, Pinch Bulge, Swirl Vortex, Ripple Wave, Kaleidoscope Warp, Fisheye Bounce.
4. **Slide & Split (9):** Slide (Left/Right/Up/Down), Push Cut, Split Horizontal (Open/Close), Split Vertical (Open/Close), Diagonal Slice, Blinds Venetians, Barn Doors, Page Curl, Mosaic Tiles Flip.
5. **Glitch & Digital (8):** RGB Split Glitch, VHS Tracking Tear, Block Pixelate Dissolve, Datamosh Displacement, CRT Scanline Wipe, Signal Static Cut, Hologram Interference, Matrix Digital Rain.
6. **Blur & Light (7):** Directional Motion Blur Wipe, Radial Zoom Blur, Gaussian Defocus Dissolve, Anamorphic Flare Wipe, Flash Exposure Burst, Prism Refraction, Bokeh Light Leak.
7. **Geometric & Iris (7):** Circle Iris, Diamond Wipe, Heart Wipe, Clock Radial Sweep, Starburst Wipe, Hexagon Grid Wipe, Crosshair Shutter.
8. **Liquid & Organic (4):** Liquid Melt, Ink Bleed Spread, Smoke Turbulence, Water Drop Splash.

---

## Building & Testing (Arch Linux)

Prerequisites:
- Rust toolchain (`rustc` / `cargo`)
- Vulkan GPU driver (`vulkan-icd-loader` + NVIDIA/Mesa Vulkan ICD)
- `ffmpeg` and `ffprobe` (`sudo pacman -S ffmpeg`)

`.cargo/config.toml` caps parallel build jobs to `4` (`codegen-units = 16`, `debug = "line-tables-only"`, `lto = "thin"` for release) to stay well within 16 GiB RAM.

```bash
# Run full workspace unit, headless Vulkan GPU, and headless ffmpeg MP4 export test suite
cargo test -j 4

# Build optimized release binary
cargo build --release -j 4

# Build release with optional offline Whisper auto-captions support
cargo build --release -j 4 --features captions

# Launch RustCut Studio (Wayland / X11)
./target/release/rustcut
```

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Space` | Play / Pause |
| `J` / `K` / `L` | Shuttle Reverse / Stop / Forward (`-4x` to `4x`) |
| `Left` / `Right` | Step Backward / Forward 1 Frame |
| `B` | Toggle Blade Tool |
| `Ctrl+B` | Instant Blade Split at Playhead |
| `Shift+F` | Insert 2s Freeze Frame at Playhead |
| `Ctrl+D` | Duplicate Selected Clip |
| `Q` / `W` | Quick-Trim Clip Start / End to Playhead |
| `M` | Toggle Timeline Marker at Playhead |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo |
| `Delete` / `Backspace` | Ripple Delete Selected Clip or Remove Transition |
