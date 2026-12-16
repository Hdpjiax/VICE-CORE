# VICE-CORE (`v2.0.0`)

Open-source Windows x64 D3D12.X compatibility layer, shader translator, and Tauri desktop launcher (**`ViceCore.exe`**) for **Grand Theft Auto VI** (Xbox Series X|S). Engineered for **AMD Radeon (RDNA 2 / RDNA 3 / RDNA 4)**, **NVIDIA RTX**, and **Intel Arc** GPUs with locked **30 → 60 FPS** frame pacing, **Console Dynamic Resolution Scaling (DRS)** across FSR/XeSS/DLSS, and zero-hitch streaming on 6–12 GB VRAM cards.

> **Disclaimer:** VICE-CORE does **not** include any game binaries, decryption keys, or copyrighted assets. You must provide your own authorized local installation (`game_scarlett_master.exe`).

---

## Architecture & Technical Highlights (`v2.0.0`)

### 1. Console-Grade Dynamic Resolution Scaling (`dynres.rs`)
- Live DRS controller wired to **FSR 3.1.6**, **Intel XeSS**, **NVIDIA DLSS**, and native upscaling (`dynamic_resolution = auto | aggressive | off` in **F10** and **`ViceCore.exe`**).
- Dynamically tracks the user's actual `frame_rate` cap (`33.33 ms` at 30 FPS / `16.67 ms` at 60 FPS) via `dynres::set_target_fps()`, scaling internal input smoothly in `3%` steps (`82–100%` in `auto`, `70–100%` in `aggressive`) only when `gpu_busy ≥ 85%`, and recovering cleanly under a 30 FPS cap once `gpu_busy ≤ 82%`.
- HUD and UI remain at full native output resolution (`2560×1440` on Series X, `1920×1080` on Series S) with zero VRS blur.

### 2. GPU Pipeline, Frame Generation & RDNA 2 Optimizations (`larp-gpu`)
- **Automatic FSR 3.1.6 Selection on Pre-RDNA 4 AMD (`fsr.rs`, `host.rs`):** Detects RX 6000 / RX 7000 GPUs (`Host::is_amd_pre_rdna4()`) and automatically selects native **FSR 3.1.6** (~0.8 ms) instead of emulated FSR 4.1.2 (~2.5 ms), with live `fsr_version` (`auto` / `3.1` / `4.1`) control in F10 and `ViceCore.exe`.
- **Intel XeSS Frame Generation 1.3.1 (2×)** (`xefg.rs`) + **FSR 4-ring HUD-less Proxy** (`dlssfg.rs`) — artifact-free 30 → 60 FPS frame generation.
- **DirectStorage Off-Thread Texture Pre-Creation (`mips.rs`):** Pre-creates D3D12 texture resources (`Maker::Thread`) on the background DirectStorage worker, slashing `Host::texture_send()` critical-path CPU cost by **~75%** (`7.5 ms → 1.3–1.8 ms`).
- **Low-Overhead Submission & Memory Stack:**
  - `cullfirst.rs` (`LARP_CULL_FIRST=1`), `detile_gpu.rs` (`LARP_GPU_DETILE=1`), `shadow/cold_skip.rs` (`LARP_COLD_SKIP=1`), `submitahead.rs`, `LARP_DSTORAGE_YIELD_MS=4`.
  - `rt_fast_trace` (`auto` / `all` / `tlas` / `off`) + `VICE_RT_UPDATE_DIV=2` temporal BLAS refit throttling + `vice_opt::amd_rdna2_skip_glass_prepass()` wired in `pipeline/make.rs`.
  - Optional `host_vrs` (`off` by default for maximum sharpness).

### 3. DXIL Shader Translator (`larp-shader`) & 100 Recompiled SM 6.6 Shaders
- **`emit/shader/nonuniform.rs`** + `set_host_rdna2()` detection: fixes AMD RDNA 2 descriptor-index scalarization on `0x3e28ebd6128bd351` (water, reflections, foliage).
- **`emit/interphigh.rs`**: fixes 16-bit `v_interp_p2_f16` pixel interpolation honoring `op_sel[3]`, `omod`, and `clamp`.
- **100 Verified SM 6.6 Replacement Shaders** (`200` DXIL binaries for `1M` and `2M` descriptor heaps) compiled with `dxc.exe -HV 2021 -O3 -Qstrip_reflect`, verified clean on AMD RDNA 2/3, NVIDIA, and Intel.

### 4. Ghidra 12.2 RAGE Engine Presets & Hooks (`larp-game` / `larp-hle`)
- Verified directly against `game_scarlett_master.exe`:
  - `FUN_1459d8fc0` (`0x14633deac` / `0x14633debc`): `hair_simulation_quality = low` + `hair_detail_quality = low` reduces strand simulation from `100–120 × 2` passes to `40 × 1` (**-75% GPU hair cost**).
  - `FUN_141ce8bb0` (`0x1463deff8`): sun shadow map table `[1536, 1280, 2048, 4096]` → `directional_shadow_quality = medium` (`1280 px`) cuts shadow texels by 61% vs `high`.
  - Native hooks for `prop_lod_scale`, `crowd_density`, `traffic_density`, `volumetrics_shadow_quality`, and `world_height_shadow_quality`.
- **Out-of-the-Box Console Profiles (`ViceCore.exe`):**
  - **Series X (`2560×1440`):** `FSR 3.1.6 Quality` + `DRS Auto (82–100%)` + `XeSS-FG 2×` + `Full Textures` + `keptMipsMb = 512` + `RT Pool = 256 MiB`.
  - **Series S (`1920×1080`):** `FSR 3.1.6 Quality` + `DRS Auto (82–100%)` + `XeSS-FG 2×` + `1 Level Down Textures` + `keptMipsMb = 256` + `RT Pool = 256 MiB`.

### 5. Desktop Launcher (`ViceCore.exe` v2.0.0) & `ViceTrainer v1.1.0`
- **Automatic GitHub Updates (`updater.rs`):** Automatically checks `Hdpjiax/VICE-CORE` Releases, verifies `SHA256SUMS.txt`, and upgrades installations seamlessly from `v1.5.0` / `v1.8.5` / `v1.9.0` → `v2.0.0+`.
- **Redesigned F9 Telemetry HUD (with RAM & VRAM breakdown)** and **F10 Left-Rail Settings Menu** with mouse support and smooth page scrolling.
- Companion mod menu **`ViceTrainer v1.1.0`** (`ViceTrainer.asi` + `ViceHook.dll`).

---

## Quick Start

1. Download **`VICE-CORE-win64.zip`** (and optionally **`ViceTrainer-v1.1.0.zip`**) from [GitHub Releases](https://github.com/Hdpjiax/VICE-CORE/releases/latest).
2. Extract into any folder on your PC.
3. Launch **`ViceCore.exe`**, select your authorized game directory (`game_scarlett_master.exe`), choose **Series X** (12 GB+ VRAM) or **Series S** (6–8 GB VRAM), and click **Play**.

## Building from Source

**Requirements:** Rust (MSVC toolchain), Windows 10/11 SDK (`dxc.exe`), Node.js (for `launcher-ui`).

```powershell
# Engine binary (x86-64-v3: AVX2 / BMI2 / FMA)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release -p larp

# Workspace unit tests
$env:RUSTFLAGS = ""
cargo test --workspace

# Desktop Launcher (ViceCore.exe)
cd launcher-ui
npm install
npm run tauri build -- --no-bundle
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE) for details.
