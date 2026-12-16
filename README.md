# VICE-CORE (v1.8.5)

Open-source Windows x64 D3D12 compatibility layer and desktop launcher for **Grand Theft Auto VI** (Xbox Series X|S), tuned for **AMD Radeon (RDNA 2/3)** and 6-core/12-thread CPUs with **Intel XeSS Frame Generation 1.3.1 (2×)**, Zero-GS tiled lighting, and hitch-free audio.

> **Disclaimer:** VICE-CORE does **not** include any game files, keys, or copyrighted assets. You must supply your own authorized local installation.

---

## Key Features (`v1.8.5`)

- **Intel XeSS Frame Generation 1.3.1 (2×)** (`xefg.rs`) + **FSR 4-ring HUD-less proxy** (`dlssfg.rs`) — smooth 30 → 60 FPS with zero bumper/shadow smear.
- **Zero-GS Tiled Lighting & DoF (`RectMode::ExpandTriangles`)** — expands console `TOPO(19)` rectangles directly in the vertex shader (`3 → 6` vertices) with a dedicated GPU compute indirect expander, removing Geometry Shader bottlenecks on local lights.
- **102 Verified Clean SM 6.6 Replacement Shaders** — includes deferred PBR, terrain, foliage G-buffer, and Zero-GS tiled-lighting shaders, verified artifact-free on AMD RDNA 2.
- **AMD RDNA 2 Bandwidth & Stability** — DCC/HTILE SRV layout preservation (`LARP_KEEP_SRV_LAYOUT=1`), deferred TLAS swap (`SwapShown` in `rt.rs`), off-lock `ID3D12Heap` release (`ownedslab.rs`), and scoped L2/UAV barriers (`host.rs`).
- **Anti-Stutter CPU & Streaming Stack** — parallel heap-pass buffer-view rebuilds (`heappass.rs`, 2–6 helper threads + `32,768` change log), task-graph `joinwake.rs`, adaptive wait polling (`LARP_WAIT_SPIN_US=50`), even frame pacing (`frame.rs`), and adaptive DirectStorage staging (`256 MiB`, `8`-worker cap, `60s` arena retention).
- **Population & LOD Hooks** — native `crowd_density` & `traffic_density` hooks (`population.rs`) to keep draw calls under control in dense downtown areas.
- **Clean Audio Engine** — asynchronous audio cushion (`audio_cushion.rs`) + MMCSS `"Pro Audio"` thread priority (`spatial_fallback.rs`).
- **Official Desktop Launcher (`ViceCore.exe`)** — Tauri UI (`launcher-ui/`) pre-configured with safe AMD RDNA 2 & 12-thread defaults (`LARP_KEPT_MIPS_MB=1024`, `LARP_KEEP_DRAWN_PIPELINES=1`, `SUBRENDER_WORKERS≤6`).

---

## Quick Start

1. Download **`VICE-CORE-v1.8.5-win64.zip`** (and optionally **`ViceTrainer-ModMenu-v1.8.5.zip`**) from [Releases](https://github.com/Hdpjiax/VICE-CORE/releases).
2. Extract the archive into a folder of your choice.
3. Run **`ViceCore.exe`**, select your authorized game folder (`game_scarlett_master.exe`), and click **Play**.

## Building from Source

Requirements: Rust (MSVC toolchain), Windows 10/11 SDK (`dxc.exe`), Node.js + pnpm (for `launcher-ui`).

```powershell
# Engine (x86-64-v3 AVX2/BMI2/FMA)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release -p larp

# Desktop Launcher
cd launcher-ui\src-tauri
$env:RUSTFLAGS = ""
cargo build --release
```

## License

GPL-3.0-or-later. See `LICENSE` for details.
