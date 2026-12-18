# VICE-CORE divergences to preserve while porting

VICE-CORE is a low-VRAM (6–12 GB) fork of `larpcity/larp`. When
porting upstream optimizations, the extras below are **not** to be
removed, weakened, or silently replaced by upstream behaviour. Every
porting PR is reviewed against this list; dropping one of these needs
an explicit decision, recorded here, not a side effect of a merge.

## Rendering and frame generation

- **Hardware Variable Rate Shading** (`LARP_VRS`): upstream has no
  equivalent; keep the per-list cached rate and the 1×1 HUD/UI path.
- **Zero-copy `GPU_UPLOAD`** opt-in (`LARP_FED_ZERO_COPY`,
  `LARP_BUFOBJ_ZERO_COPY`): writes go straight into the mapped buffer
  the GPU reads. Upstream's fed-heap coalescing covers the non-zero-copy
  path; it does not replace this one.
- **`LARP_RT=0` with an empty TLAS**: ray tracing host work can be
  turned off entirely. The biggest single VRAM/FPS lever on small
  cards; upstream always builds the RT passes.
- **AMD FSR frame-generation swap-chain proxy** (`LARP_FSR_FG_PROXY`)
  with its own pacing, plus the **scene rectangle** that excludes
  letterbox bars from generation.
- **Cheap ultrawide interface plane**: viewport narrowed to the centred
  16:9 area instead of shading the full width to extend black bars.
- **Proxy / MVFG fallback route** in the frame-generation chooser when
  DLSS-G and FSR FG are both unavailable.

## Memory and streaming

- **Configurable texture heaps** (`LARP_TEXHEAP_MB`, 16/24/32 MiB
  classes): smaller blocks strand less memory on 6–8 GB cards. Do not
  adopt larger upstream block sizes by default without an A/B on a
  small card.
- **Atomic reservation** in `cardmem::may_place` (`fetch_update`):
  upstream's load-then-add is not atomic; keep ours.
- **Tiles-behind-copies ordering** for sparse geometry
  (`tiles_after_copies` / `tiles_behind_copies` sync after GPU copies).
- **Unified pressure, one owner** (`pressure.rs`): the phase-2 work
  absorbed upstream's adaptive pressure; `pressure::level()` is the
  single published level (system + streaming-by-band) and the governor
  (`governor.rs`) only consumes it to trim by frame time — it publishes
  nothing back, so there is no second, duplicated pressure system to
  fight. Keep it that way: new reclaim reads `pressure::level()`, it
  does not grow its own level. The aggressive reclaim it drives
  (staging, mips, VRAM target) stays.
- **Release budget per tick** when retiring idle copies, so retirement
  cost does not land in one submission.
- **`LARP_OWNED_SLAB=0` kill-switch** for A/B on problem hardware.

## Settings and defaults

- **Frame-rate caps 120/240** alongside upstream's 15/20/25 low caps
  (both in the settings defs now); neither end of the list is dropped
  in a sync.
- **`low_vram` / `rt_host`** settings and the low-VRAM profile
  defaults (`6g` / `8g` / `10g` / `high`).
- **Culling limits** tuned for small cards (`object_detail_distance`,
  `small_cull_threshold`).
- **Aggressive AMD/Windows shader defaults**: `LARP_LOOP_EXIT`,
  `LARP_JOIN_EDGES`, and `LARP_NO_LIVE_QUADS` are on by default on native
  Windows here, where upstream leaves them opt-in. Note: the ViceCore
  launcher explicitly sets `LARP_HEAP_FIRST_LANE=0` on AMD RDNA 2 because
  A/B testing confirmed `LARP_HEAP_FIRST_LANE=1` triggers `0x887A0006` GPU
  page faults when clothing shops and barbershops rebuild MetaPed meshes/hair
  (`LARP_ALIAS_SHARE=1`, `LARP_KEEP_SRV_LAYOUT=1`, and `LARP_HEAP_DIRECT=1`
  were verified crash-free and remain enabled). Upstream's switch system is
  ported (phase 8) and each of these defaults was decided explicitly there,
  not inherited; a future sync must not flip them by accident.

## Product surface

- **ViceCore launcher** (`launcher/`) and **ViceTrainer mod menu**
  (`modmenu/`, including its Rust core): not in upstream, never
  dropped or broken by a port. The `[TELEMETRY]` stream the launcher
  consumes is part of this surface: its cost may be reduced, but the
  data it carries must keep flowing.

## Recovery and recommendations

- **Safe Mode** (`larp run --safe` / `--safe-strict`, `LARP_SAFE_MODE=1`
  / `LARP_SAFE_STRICT=1`, `apps/larp/src/safe_mode.rs`): upstream's
  crash-recovery start, adapted. The stream budget keeps this fork's
  2400 MiB floor (upstream assumes 2000), the fork's own optional paths
  go off too (FSR FG proxy, VRS, zero-copy `GPU_UPLOAD`), and strict
  also sets `LARP_RT=0`. Command-line budgets/console are kept; the
  settings menu does not override a Safe Mode run. It is a recovery
  tool for one run, never a profile: nothing it sets is persisted.
- **Crash marker**: upstream clears it from an orderly-shutdown hook
  this tree does not have yet (a normal close ends the process via
  `TerminateProcess`), so here the marker only guards start-up: a run
  that survives 180 s clears it, and a relaunch (`LARP_RELAUNCHED_FROM`)
  never counts as a crash. When the shutdown hook is ported, switch to
  upstream's clearing and drop the survival timer.
- **Settings recommender proposes, never imposes**: `larp recommend`
  prints the recommended lines beside the current ones and writes only
  with `--apply`; the first-run offer in `run.rs` asks once and applies
  nothing unasked, and it stays quiet in Safe Mode. No start-up path,
  profile, or sync may apply its lines silently. The ViceCore launcher
  is not modified by this: it may pass `--safe` or show
  `larp recommend` output, but the decision stays the user's.
