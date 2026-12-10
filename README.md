# VICE CORE — Low-VRAM Compatibility & Performance Fork

Open-source (GPL-3.0) PC compatibility layer and performance fork for **Grand Theft Auto VI** (based on LarpCity), engineered in **Rust** and **C#** to run smoothly on **6–8 GB VRAM** and **16 GB RAM** systems with minimal frame-time spikes and zero texture corruption.

---

## Key Engineering Changes (v1.1.0)

### 1. Unified Memory Pressure Controller (`crates/larp-gpu/src/pressure.rs`)
- Samples DXGI VRAM usage, physical RAM (`GlobalMemoryStatusEx`), and Windows virtual commit charge every `250 ms` into lock-free atomic levels (`Normal`, `Elevated`, `High`, `Critical`).
- Drives `mips::kept_limit`, `host::ram_idle_ms`, `staging::idle_ms`, `cardmem::Figures::target`, and `pipeline::make::keep_drawn_pipeline` from one shared pressure signal.

### 2. Heap Fragmentation & Transient Pool Segregation (`d3d12ma/shim.cpp`, `texheap.rs`, `heaps.rs`)
- Added a dedicated 4th `D3D12MA::Pool` (`pools[3]`) for transient/streamed non-target textures using smaller blocks (`block/2 >= 8 MiB`), preventing long-lived static textures from pinning `48 MiB` heaps resident.
- Reduced default `texheap` block sizes (`16 MiB` for `6g`, `24 MiB` for `8g`, `32 MiB` for `high`) and `heaps.rs` buffer heaps (`128 MiB` → `64 MiB`).

### 3. Pager Spin-Loop Relief & Bounded Shadow Sweeps (`pager.rs`, `shadow.rs`)
- Added a refusal-storm relief valve in `pager::refuse()`: when budget refusals spike under `High` pressure, `cardmem::ask_texture_drop(1)` steps down one mip band via the title's own streamer to break `g_mem_stream_lock` contention.
- Bounded `shadow::let_go_idle()` to `MAX_PER_TICK = 64` objects per sweep to eliminate submit-thread stalls.

### 4. Dynamic Performance Governor (`governor.rs`, `larp-hle/src/settings.rs`)
- Tracks live `frametime_ms` against the active profile target (`33.3 ms` for `6g`, `16.7 ms` for `8g`/`high`) with hysteresis.
- Adjusts `When::Now` parameters (`small_cull_threshold`, `grass_lod`, `ssro_sample_count`, `texture_upgrades_a_frame`) in `frame_settings_mgr` without triggering a `frame_reset`.

### 5. Launcher & Frame Generation Fixes (`launcher/LowVRAM_Launcher.cs`)
- Enabled `LARP_FG_HUDLESS=1` and disabled `LARP_KEEP_GAME_TAA=0` to fix FSR 3.1 Frame Generation vehicle shadow ghosting.
- Re-enabled `LARP_OWNED_SLAB=1`, added **Auto-Optimización Dinámica (Governor)** (`LARP_GOVERNOR`), and **Apply Optimal Preset** (`6g` / `8g` / `high`).

---

## Profile Targets

| Profile | Target FPS (Native / FG) | `--card-budget` / `--stream-budget` | Heap Block |
|---|---|---|---|
| **6 GB VRAM (`6g`)** | 30+ / 60 FG | `5120 MB` / `2048 MB` | `16 MiB` |
| **8 GB VRAM (`8g`)** | 50–60 / 100–120 FG | `7168 MB` / `2816 MB` | `24 MiB` |
| **High (`high`)** | 60+ / 120 FG | `8192 MB` / `3600 MB` | `32 MiB` |

---

## Build Instructions

```powershell
# Run workspace unit tests
cargo test -p larp-gpu -p larp-game -p larp-hle

# Build release binary
cargo build --release -p larp

# Build ViceCore Launcher (Windows .NET Framework 4.x)
C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /out:ViceCore.exe /win32icon:launcher\LowVRAM_Launcher.ico /r:System.Windows.Forms.dll /r:System.Drawing.dll launcher\LowVRAM_Launcher.cs
```

---

## License
Licensed under **GPL-3.0**. Credits to **LarpCity** for the base translation layer. No copyrighted game assets are included in this repository.
