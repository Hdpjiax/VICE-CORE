# VICE CORE — Low-VRAM GTA VI PC Port (`Xbox Series X|S` Compatibility Layer)

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/core-Rust%20%2B%20D3D12-orange.svg)](Cargo.toml)
[![Target](https://img.shields.io/badge/target-GTA%20VI%20(1.0.2.1)-purple.svg)](#compatibility-status)

**VICE CORE** is an open-source (GPL-3.0) **GTA VI / GTA 6 PC port and D3D12.X compatibility layer** forked from [LarpCity](https://github.com/larpcity/larp) and [larp-amd](https://github.com/iceboerg00/larp-amd), engineered specifically for **mid-range and low-VRAM GPUs (6 GB – 12 GB VRAM)** on Windows 11, paired with a native launcher (**ViceCore**) and a universal external/injected trainer (**ViceTrainer**).

> **Legal Notice:** This repository contains **zero game files, assets, keys, or copyrighted binaries**. You must supply your own legal copy of the Xbox Series title (`1.0.2.1`).

---

## Compatibility & Milestone Status

| Milestone | Status | Notes |
| --- | --- | --- |
| Title Boot & Shader Preload | Passing | `compile_threads = 6`, `pipeline_hold = all` prevents Windows UI freezes |
| Main Menu & Settings (`F10`) | Passing | Live graphics/RT/input settings persisted to `settings.ini` & `menu.ini` |
| In-World Gameplay (On-foot / Driving) | Passing | Verified on AMD RDNA 2 (RX 6700 XT) & 6–8 GB VRAM profiles |
| Cutscenes & Missions | Passing | Tested with `--card-budget 8192` and `texture_detail = 1 level down` |
| FSR 3.1 Upscaling + Frame Generation | Passing | `LARP_FSR_FG_PROXY=1` swap chain wrapper + `dlssfg` D3D12 barriers |
| Input (Keyboard/Mouse + DualSense/Xbox) | Passing | Auto-switching button prompts (`LARP_PROMPTS=auto`) |

---

## Core Architecture & Low-VRAM Engineering Changes

### 1. Memory, Heaps & Descriptor Stability (`crates/larp-gpu`)
- **Adaptive `16 MiB` Texture Heaps (`texheap.rs`):** Configurable via `LARP_TEXHEAP_MB` (`32` / `48` / `64` MB) to avoid coarse allocation waste and PCIe thrashing on 6–8 GB GPUs.
- **VRAM Budget & Streaming Pacing (`cardmem.rs`, `pager.rs`):** Atomic `reserve_placement` and explicit `6g` / `8g` / `10g` / `high` budgets (the ViceCore launcher targets 5120 / 8192 / 10240 MiB for its three 2K-output profiles) with `LARP_HOST_RAM_FLOOR_MB=1024`.
- **Streaming budget on 6–8 GB:** leave `stream_budget` unset — it is lowered automatically to about a third of the smaller of VRAM and the current card budget, never below 2400 MiB. Do not set a low manual value; save VRAM with the Series S profile and Texture Detail (-1 on 8 GB, -2 on 6 GB) instead. This reverses earlier VICE-CORE guidance that recommended manual values as low as `1500` on 6 GB.
- **Retired Staged Descriptor Nulling (`descriptor/host.rs`, `descriptor/stage.rs`):** Clears retired `Ended` and `Kept` descriptor slots and resets shifts before returning slots to `heap.free`, eliminating stale-descriptor texture flicker.
- **Sparse Tile Sync (`sparse.rs`, `host.rs`):** Synchronizes `tiles_behind_copies()` after GPU copies to prevent missing/black surface tiles.
- **Zero-Copy `GPU_UPLOAD` Opt-In (`shadow.rs`):** Moves experimental in-place `GPU_UPLOAD` overwrites behind opt-in flags (`LARP_BUFOBJ_ZERO_COPY`, `LARP_FED_ZERO_COPY`) to prevent CPU↔GPU in-flight races.

### 2. Frame Generation & Shadow Stability (`dlssfg.rs`, `fsrfg.rs`, `ffx.rs`)
- **D3D12 Barrier Bracketing (`dlssfg.rs`):** Wraps `depth` and `motion_vectors` copies with `ACCESS_COPY_SOURCE` transitions after upscaling so Frame Generation never samples un-transitioned write buffers.
- **AMD FSR Frame Generation Proxy (`fsrfg.rs`, `planes.rs`):** Supports `LARP_FSR_FG_PROXY=1` (`ffxCreateContextDescFrameGenerationSwapChainWrapDX12`) for even frame pacing without mesh/shadow duplication.
- **Interior Shadow Cleanup:** Disables quarter-res local RT denoiser (`rt_local_shadows=off`) in favor of `local_shadow_quality=high` to eliminate 4×4 blocky interior shadows.

### 3. Live Telemetry & Win32 Integration (`host.rs`, `apps/larp/build.rs`)
- **Real-Time `[TELEMETRY]` Stream:** Emits `fps`, `frametime_ms`, `cpu_prep_ms`, `draws`, `gpu_busy`, `rt`, `mode`, and `bottleneck` lines to stdout/`play.log` with immediate flush.
- **Embedded Win32 PE Window Icon:** `apps/larp/build.rs` compiles `launcher/LowVRAM_Launcher.ico` into `larp.exe` (`ID 1`) and `make_window` loads it via `LoadIconW`.

---

## Native Tooling Included

### `ViceCore` Launcher (`launcher/`)
- Custom-drawn dark UI (`PremiumSelect`, `PremiumButton`, `NeonToggle`, `NeonBar`) built in C# WinForms without external dependencies.
- One-click VRAM profiles (`6g`, `8g`, `10g`, `custom`) target 2560×1440 output from 1280×720, 1664×936 and 1920×1080 internal render sizes. Frame Generation is optional, dynamic resolution can reduce the selected scale when GPU-bound, and live telemetry separates rendered from generated FPS. These are targets pending hardware validation, not guaranteed performance claims.

### `ViceTrainer` Universal Mod Menu (`modmenu/`)
- Standalone WPF overlay (`GTAVI_ModMenu_WPF.cs`) + Rust core (`modmenu/core/` → `GTAVI_ModCore.dll`) communicating over shared memory IPC without interfering with controller input.
- Native character appearance swap (`LOOK_DEFAULT` / `LOOK_LOAD` / `LOOK_DRESS_PED`) for **Mandy**, **Jason**, and **Lucia** with persistent skin state.
- Categorized vehicle spawner (320+ models), categorized weapon catalog, 6,900+ wardrobe/hair/preset items, mobile vehicle tuning, personal garage, and configurable global hotkeys (`hotkeys.ini`).

---

## Observed Performance Benchmarks

Tested on **AMD Ryzen 5 8500G (6C/12T) · Radeon RX 6700 XT 12 GB (RDNA 2) · 32 GB RAM · NVMe SSD · Windows 11**:

| Profile | Resolution & Upscaler | Frame Gen | Observed FPS | Notes |
| --- | --- | --- | --- | --- |
| `8g` (Balanced) | `1664×936`, FSR 3.1 (`0.6667`, sharp `0.2`) | FSR FG Proxy (`2x`) | **50–52 FPS** (outdoors) / **61–66.5 FPS** (interiors) | `--card-budget 8192`, `rt_local_shadows=off`, `local_shadow_quality=high` |

---

## Safe Mode & Recommended Settings

- **Crash recovery:** `larp run <game exe> --execute --safe` (or
  `LARP_SAFE_MODE=1`) starts once with mods, frame generation (FSR FG
  proxy and VRS included), and zero-copy `GPU_UPLOAD` off, windowed,
  with a separate pipeline cache and conservative budgets (stream
  2400 MB, card 4096 MB, Series S unless the command line says
  otherwise). `--safe-strict` also turns the upscaler, replacement
  shaders, and ray tracing off. A start that dies during start-up
  leaves a crash marker and the next start of the same executable runs
  Safe Mode once. Nothing Safe Mode sets is persisted.
- **Recommended settings:** `larp recommend [game exe]` prints the
  settings recommended for this PC beside the current ones, each with
  its reason, and changes nothing; `larp recommend --apply` writes
  exactly those lines. A new install is offered the same lines once
  and applies nothing unasked.

## Porting Baseline

Before/after numbers for ported optimizations follow
[`docs/porting-baseline.md`](docs/porting-baseline.md) (profiles
`6g`/`8g`/`high`, fixed scenes, median of 3 alternating runs, p99
merge gate); divergences preserved while porting are listed in
[`docs/porting-divergences.md`](docs/porting-divergences.md). The
current baseline table is filled only with measured runs — cells
without a measurement stay pending, never estimated:

| Profile | Scene | FPS | p50 (ms) | p95 (ms) | p99 (ms) | VRAM peak | RAM peak | Startup | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `6g` | dense exterior | — | — | — | — | — | — | — | pending measurement |
| `8g` | dense exterior | — | — | — | — | — | — | — | pending measurement |
| `10g` | dense exterior | — | — | — | — | — | — | — | pending measurement |
| `high` | dense exterior | — | — | — | — | — | — | — | pending measurement |

Environment for each filled row (GPU/driver, CPU, RAM, resolution,
upscaler, frame generation, cache state, `LARP_*` set) is recorded
with the table when the measurement is taken.

---

## Building from Source

### 1. Build the Low-VRAM Engine (`larp.exe`)
Requires Rust toolchain (`rust-toolchain.toml`) and Windows 10/11 SDK (`rc.exe`, `dxc.exe`):
```powershell
cargo test --workspace
cargo build --release -p larp
```

### 2. Build `ViceCore.exe` Launcher
```cmd
cd launcher
build_vicecore.cmd
```

### 3. Build `ViceTrainer.exe` & `GTAVI_ModCore.dll`
```cmd
cd modmenu
build_vicetrainer.cmd
```

---

## Credits & License
- Built on top of **[LarpCity (`larp`)](https://github.com/larpcity/larp)**, **[larp-amd](https://github.com/iceboerg00/larp-amd)**, and **[VIctory](https://github.com/Marvisak/VIctory)**.
- Character appearance RVAs research referenced from **[Sweet-Victory/protagonist-swap-mod](https://github.com/Sweet-Victory/protagonist-swap-mod)** (GPL-3.0).
- Licensed under **GPL-3.0-or-later** — see [LICENSE](LICENSE).
