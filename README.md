# VICE-CORE (`v2.1.1`)

Open-source Windows x64 D3D12.X compatibility layer, DXIL shader translator, and Tauri desktop launcher (**`ViceCore.exe`**) for **Grand Theft Auto VI** (Xbox Series X|S). Engineered for **AMD Radeon (RDNA 2 / RDNA 3 / RDNA 4)**, **NVIDIA RTX**, and **Intel Arc** GPUs with locked **30 → 60 FPS** frame pacing, **Fat LTO + x86-64-v3** native codegen, **RDNA 2 selective UAV coherence**, **FP16 export clamping**, and **zero-overflow VRAM management** on 6–12 GB cards.

> **Disclaimer:** VICE-CORE does **not** include any game binaries, decryption keys, or copyrighted assets. You must provide your own authorized local installation (`game_scarlett_master.exe`).

---

## Architecture & Technical Highlights (`v2.1.1`)

### 1. Compiler & Native Engine Throughput (`Cargo.toml`, `scripts/build-pgo.ps1`, `lifecycle.rs`)
- **Full Fat LTO + Single Codegen Unit (`lto = "fat"`, `codegen-units = 1`, `-C target-cpu=x86-64-v3`):** Cross-crate inlining across `larp-gpu`, `larp-shader`, `larp-hle`, and `larp-game` eliminates call boundaries in the hot draw-call and command-list recording loops.
- **LLVM Profile-Guided Optimization (`PGO`) Pipeline:** Includes [`scripts/build-pgo.ps1`](scripts/build-pgo.ps1) and a clean `LARP_PGO_FLUSH=1` shutdown hook in `crates/larp-hle/src/modules/lifecycle.rs` so instrumented builds flush `.profraw` data cleanly instead of terminating via `TerminateProcess`.

### 2. DXIL Shader Translator (`larp-shader`) & 101 Recompiled SM 6.6 Shaders
- **RDNA 2 Selective UAV Coherence (`emit/bitcode/amd.rs`):** Analyzes per-shader UAV usage (`vector_slot()`, `shares_uavs()`, `coherent_uavs()`) so only shaders that genuinely share writable UAVs across waves emit `globallycoherent`. Frees AMD RDNA 2 L1 vector cache on **~95% of translated shaders** with zero Frame-1 TDR.
- **LDS CAS (`emit/bitcode/lds_cas.rs`) & Safe AMD Bindless Indexing (`LARP_HEAP_FIRST_LANE=0`):** Emits native LDS compare-and-swap sequences while keeping `LARP_HEAP_FIRST_LANE=0` in `ViceCore.exe` (A/B verified on AMD RDNA 2 to eliminate `0x887A0006` GPU page faults in clothing shops and barbershops while preserving `LARP_ALIAS_SHARE=1`, `LARP_KEEP_SRV_LAYOUT=1`, and `LARP_HEAP_DIRECT=1`).
- **Bit-Exact 2-Op `max(x, +0.0)` Fast Path & `by_hash` RAGE Passes:** Eliminates multi-instruction float-max sequences in `emit/lower.rs`, plus targeted `by_hash/shadow_atlas.rs` and `by_hash/bounded_scalar_reads.rs` optimizations.
- **FP16 Render-Target Export Clamp (`±65504.0`):** `pipeline/fp16_exports.rs` + `emit/lower.rs` (`LARP_FP16_EXPORTS=1`) clamps `R16G16B16A16_FLOAT` / `R11G11B10_FLOAT` exports to finite FP16 bounds, eliminating `+Inf` blue/purple night reflection edge halos on water and docks.
- **101 Verified SM 6.6 Replacement Shaders (`202` DXIL binaries for `1M` & `2M` heaps):** Adds hand-written **`a41f0b553a07e79d.compute.hlsl`** (`RTShadowTrace32TemporalHQ_OneOver2RPP_TiledFarOnly`) using hardware `RayQuery` + `NonUniformResourceIndex` alpha-test, compiled with `dxc.exe -HV 2021 -O3 -Qstrip_reflect`.

### 3. GPU Pipeline, Frame Generation & Zero-Overflow VRAM Guard (`larp-gpu`)
- **AMD SGPR Root-Constant Packing (`pipeline/amd_roots.rs`, `LARP_AMD_ROOTS=1`):** Packs hot root constants directly into RDNA SGPRs and sets `D3D12_ROOT_SIGNATURE_FLAG_DENY_*` on inactive shader stages to reduce root-table spill overhead.
- **`O(1)` Texture Mip Lookup (`host.rs::mips_send()`):** Replaces linear scan in `mips_send()` with `HashMap` lookup, keeping `cpu_prep` around **~1.1 ms/frame**.
- **Async VRAM Heap Release, 8 GB VRAM Fixes & Critical Pressure Guard (`heaps.rs`, `sparse.rs`):** Offloads `ID3D12Heap` teardown to a dedicated `larp-heap-release` background thread capped at **128 MB** pending release with immediate synchronous reclamation at `Critical` (`≥ 95%`) WDDM VRAM pressure, plus VODKA v0.7.7 (#3521) `0.5 s` over-budget sparse unmap and `32 MiB` small-card heaps.
- **AMD FPS Boost (`LARP_INDIRECT_GUARD=0`):** Optional toggle directly on the launcher home page (*Quick Settings*) to disable the indirect-draw guard on AMD Radeon GPUs for extra FPS while remaining 1-click reversible.
- **Automatic FSR 3.1.6 Selection on Pre-RDNA 4 AMD (`fsr.rs`, `host.rs`)** + **Intel XeSS Frame Generation 1.3.1 (2×)** (`xefg.rs`) + **DirectStorage Off-Thread Texture Pre-Creation (`mips.rs`)** + **Dynamic Resolution (`dynres.rs`, defaulted `off` to avoid mid-drive RAGE frame resets)**.

### 4. Desktop Launcher (`ViceCore.exe` v2.1.1) & `ViceTrainer v1.4.0`
- **PC Setup `4/4` Green Verification:** Registers all 6 shipped SM 6.6 DXIL hashes in `launcher-ui/src-tauri/build.rs`.
- **Live Shader Pre-Warm Progress (`prepare-shaders`):** Streams real-time `PROGRESS <done>/<total>` from `larp.exe` into the launcher UI, with `LARP_PRELOAD_THREADS=8` parallel pipeline loading.
- **Tuned Zero-Overflow Console Profiles (`ViceCore.exe`):**
  - **Series X (`2560×1440`):** `FSR 3.1.6 Balanced` (`1488×832 → 2560×1440`) + `XeSS-FG 2×` + `DRS Off` + `cardBudget = 8704 MB` (~8.5 GB) + `keptMipsMb = 256` + `Full Textures`.
  - **Series S (`1920×1080`):** `FSR 3.1.6 Balanced` + `XeSS-FG 2×` + `DRS Off` + `cardBudget = 6144 MB` (6 GB) + `keptMipsMb = 256` + `1 Level Down Textures`.
- **Automatic GitHub Updates (`updater.rs`):** Automatically checks `Hdpjiax/VICE-CORE` Releases, verifies `SHA256SUMS.txt`, and upgrades `v1.5.0+` / `v2.0.0` / `v2.1.0` installations seamlessly to `v2.1.1`.
- Companion native mod menu **`ViceTrainer v1.4.0`** (`ViceTrainer.asi` + `ViceHook.dll`): wanted/heat/police-ID full clear, clothing-store auto-focus camera, 3D studio wardrobe thumbnails, *Wardrobe → Nuevos* (64 curated outfits + `.ini` pack import/export + hidden NPC hair/makeup/items), and live weapon customization preview with compatibility filtering & 10 design styles.

---

## Quick Start

1. Download **`VICE-CORE-win64.zip`** (and optionally **`ViceTrainer-v1.4.0.zip`**) from [GitHub Releases](https://github.com/Hdpjiax/VICE-CORE/releases/latest).
2. Extract into any folder on your PC.
3. Launch **`ViceCore.exe`**, select your authorized game directory (`game_scarlett_master.exe`), choose **Series X** (12 GB+ VRAM) or **Series S** (6–8 GB VRAM), and click **Play**.

## Building from Source

**Requirements:** Rust (MSVC toolchain), Windows 10/11 SDK (`dxc.exe`), Node.js (for `launcher-ui`).

```powershell
# Engine binary (Fat LTO + x86-64-v3: AVX2 / BMI2 / FMA)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release --bin larp

# Workspace unit tests
$env:RUSTFLAGS = ""
cargo test --workspace

# Optional: LLVM PGO build
.\scripts\build-pgo.ps1

# Desktop Launcher (ViceCore.exe)
cd launcher-ui
npm install
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml
```

## License

GPL-3.0-or-later. See [LICENSE](LICENSE) for details.
