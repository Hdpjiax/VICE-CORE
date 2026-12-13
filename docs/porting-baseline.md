# Porting baseline protocol

How VICE-CORE measures before/after when porting optimizations from
upstream (`larpcity/larp`). No porting PR claims a gain without numbers
taken this way; a change that does not move the numbers is merged only
if it clearly removes allocations, locks, or work, and says so.

## Profiles

Measure every change on the profiles it can affect:

- `6g` — 6 GB VRAM class (force with `--card-budget` on a bigger card).
- `8g` — 8 GB VRAM class (force with `--card-budget` on a bigger card).
- `10g` — 10 GB budget class (force with `--card-budget` on a bigger card).
- `high` — 12 GB+ class, native budget.

ViceCore's 2K-output targets use internal render sizes 1280×720 (`6g`),
1664×936 (`8g`) and 1920×1080 (`10g`). Dynamic resolution, when enabled,
may lower the selected upscaler scale to half its configured value; record
the lowest multiplier reached. Frame Generation remains off for native-FPS
baseline runs and is measured separately.

## Fixed scenes

Always the same scenes, in the same order, from the same save/position:

1. **Menu → world, cold:** shader/pipeline cache cleared; time from
   launch to input released in-world.
2. **Menu → world, warm:** same, with the existing cache untouched.
   Always record which cache state a run used.
3. **Dense exterior:** on foot in a dense outdoor area, 60 s standing
   still, then 60 s of repeated 360° turns.
4. **RT interior:** indoor scene with local ray-traced shadows/lighting.
5. **Driving / streaming:** a fixed fast driving route; watch for
   pop-in, missing detail, and streaming stalls, not just FPS.
6. **Soak:** 30 min mixing the above. Required to close a phase, not
   for every PR.

## Metrics per run

- FPS (mean) and frame-time p50 / p95 / p99, worst frame.
- Peak VRAM and peak RAM/commit.
- Startup time (menu → world) for cold and warm cache.
- Pipeline recompilations, crashes, device-removed events.

Use `tools/frame-report/` for present FPS and frame-time percentiles,
`tools/frame-report/memory_ab.py` and `tools/measure/` for memory, and
`tools/frame-compare/` for visual A/B of the same scene.

## Method

- 1 warmup run, discarded, then 3 measured runs per configuration.
- When comparing A (before) against B (after), alternate A/B/A/B and
  report the **median** of each side, never the best run.
- Do **not** measure FPS with `LARP_CARD_TIMES` set: its per-zone
  timestamps measurably inflate frame time. Use it only for queue/zone
  analysis (`tools/queue-report/`), in separate runs.
- Record with every table: GPU and driver version, CPU, RAM, output
  resolution, upscaler and mode, frame generation on/off and
  multiplier, profile (`6g`/`8g`/`high`), cache state (cold/warm, and
  from which build), and any `LARP_*` variables set.

## Merge gate

- No visual regression in same-scene captures.
- p99 no worse than run-to-run noise; a claimed gain must exceed it.
- No new crashes in the soak when closing a phase.
- Tests for the touched area green.
- Cache impact stated: `Cache: NONE`, `PARTIAL`, or `FULL`.

## Results template

Copy this table into the PR description and fill it in.

Environment: GPU / driver / CPU / RAM / resolution / upscaler / FG /
profile / cache state / `LARP_*` set:

| Config | Scene | FPS | p50 (ms) | p95 (ms) | p99 (ms) | Worst (ms) | VRAM peak | RAM peak | Startup | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| before | menu→world cold | | | | | | | | | |
| after | menu→world cold | | | | | | | | | |
| before | menu→world warm | | | | | | | | | |
| after | menu→world warm | | | | | | | | | |
| before | dense exterior | | | | | | | | | |
| after | dense exterior | | | | | | | | | |
| before | RT interior | | | | | | | | | |
| after | RT interior | | | | | | | | | |
| before | driving / streaming | | | | | | | | | |
| after | driving / streaming | | | | | | | | | |

## Upstream sync routine

How `larpcity/larp` is brought in, phase by phase, so a sync is a
repeatable procedure and not a merge of everything at once:

1. **Fetch and scope.** Update the upstream checkout, note its HEAD
   commit, and diff it against the last commit this fork synced from
   (recorded below). Group the delta by topic; each topic is one PR,
   never a mega-merge.
2. **Check the divergences first.** Read
   `docs/porting-divergences.md` before porting a topic: the extras
   listed there (VRS, zero-copy `GPU_UPLOAD`, `LARP_RT=0`, FSR FG
   proxy, configurable texheap, caps 120/240, launcher/mod menu and
   its `[TELEMETRY]` stream) survive the sync unless a decision to
   drop one is recorded in that file. When a sync absorbs a
   divergence (as phase 2 absorbed the duplicated pressure system),
   rewrite its entry in the same PR instead of leaving it stale.
3. **Classify cache impact.** State `Cache: NONE`, `PARTIAL`, or
   `FULL`; batch the changes that invalidate the shader/pipeline
   cache together so users pay one rebuild, not several.
4. **Port behind a kill-switch when risky.** New behaviour that can
   regress a small card ships with an `LARP_*` escape that restores
   the previous path, named in the PR.
5. **Measure before merging.** A/B frame-time p99 on the profiles and
   scenes above (median of 3 alternating runs); a change that does not
   move the numbers merges only if it clearly removes work, and says
   so. No p99 gain is claimed from a single run.
6. **Record the sync.** Update the line below with the upstream commit
   synced to and the date, and fill the results table for the phase.

Last upstream commit synced from: _pending — record the commit and
date here when the current phase closes; do not guess it._
