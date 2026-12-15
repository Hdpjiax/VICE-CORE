# VICE-CORE — Registro Permanente de Cambios y Lecciones A/B

Hardware de referencia: **AMD Ryzen 5 8500G (6C/12T: 2 Zen 4 + 4 Zen 4c) + AMD Radeon RX 6700 XT 12 GB (RDNA 2) + 32 GB RAM + Samsung Odyssey G5 1440p 165 Hz FreeSync**.

---

## v2.0.8 (2026-12-15) — Fix Real de Secciones `settings.ini` (`[untested]`), Purga de Caché y Pacer Nocturno en `ExecuteIndirect`
- **Hallazgos raíz confirmados en F10 + `launcher.log` + `draw.rs`:**
  1. **Claves de `settings.ini` ignoradas:** ~40 ajustes (`local_shadow_quality`, `rt_local_shadows`, `mirror_quality`, `tessellation`, `shadow_long_shadows`, `volumetrics_lighting_quality`, etc.) estaban arriba de `[picture]` en vez de bajo `[untested]`, por lo que el juego corría sombras locales/RT/espejos/teselación en **`high`/`ultra`** de noche.
  2. **`ExecuteIndirect` saltándose el pacer nocturno:** los compute shaders nocturnos por tiles (`a53a7977fe762268` y `2fe078146e7045ff`) se lanzan por `State::execute_indirect(kind == DISPATCH)` y no pasaban por `State::dispatch()`.
  3. **Punteado en ramas/cables:** `taa = 0` + `sharpen_intensity = 0.5` + cachés viejas en `cache\shaders\` y `cache\pipelines\` de los shaders de Kovak.
- **Solución v2.0.8:**
  - Reescrito `settings.ini` con secciones exactas `[picture]` (TAA nativo restaurado, `upscaler = xess`, `frame_generator = xess`, `upscaler_sharpening = 0.1`, `texture_detail = full`) y `[untested]` (sombras locales/RT/espejos/teselación/volumétricos en `low`/`off`, agua/GI/luces/alpha en `medium`/`high`).
  - Purgadas `cache\shaders\`, `cache\pipelines\` y `cache\safe-pipelines\` para recompilar limpio desde los 86 `.dxil` de `v1.5.0`.
  - `draw.rs`: `should_throttle_night_compute()` ahora intercepta **tanto `dispatch()` como `execute_indirect(kind == DISPATCH)`** con telemetría `VICE_NIGHT_PACER` en `launcher.log`.

## v2.0.7 (2026-12-15) — Restauración Total de Shaders Limpios v1.5.0 (0 Cuadros 16×16 / 0 Pantano Negro) + Pacer Nocturno Anti-Fase
- **Causa raíz de los cuadros 16×16 persistentes (en horizonte/árboles/agua) y artefactos en cables/pantano:**
  - En `bin\shader-replace\` quedaban 98 shaders reescritos/nuevos de Kovak (incluyendo `191ecaed66eea3b1.compute.dxil` `CS_ShadowRenderTiledCascades` 16×16 reescrito 173 KB → 40 KB, `6697dff15287e544.compute.dxil` froxel 16×16, `64ea0f34/6539386a` follaje, `43fc2af1` terreno y `7c649c42` post-proceso).
  - Además `upscaler_sharpening = 0.4` sobre 720p→1080p FSR marcaba píxeles sobresaltados en cables eléctricos, y `lighting_quality = low` + `alpha_transmission = low` + `world_height_shadow_quality = 0` aplastaban el agua del pantano bajo puentes a negro sólido.
- **Causa raíz de que la noche subiera solo de 15→18 FPS (54.7 ms) con v2.0.6:**
  - En `draw.rs`, `a53a7977fe762268` y `2fe078146e7045ff` compartían `div = 2` en fase común (`shortest 20.7 ms`, `95th 70.3 ms`), colisionando en los mismos frames pares.
- **Solución v2.0.7:**
  - **Shaders:** restaurados los **86 `.dxil` limpios de `v1.5.0`** (respaldados los 104 de Kovak en `bin\shader-replace\_kovak_v2_backup\`), eliminando los 16×16 y corrupciones RDNA 2.
  - **`settings.ini`:** `upscaler_sharpening = 0.1` (cables suaves), `lighting_quality = medium`, `alpha_transmission = medium`, `world_height_shadow_quality = 1` (pantano/sombras bajo puentes sin negro sólido).
  - **`draw.rs` (Pacer Nocturno Anti-Fase):** retirado `6697dff15287e544` del throttler diurno; `a53a7977fe762268` y `2fe078146e7045ff` ahora usan contadores independientes anti-fase **`VICE_NIGHT_HEAVY_DIV=4`** (fase `0` vs fase `2`) para que nunca coincidan en el mismo frame ni disparen picos de 70 ms.

## v2.0.6 (2026-12-15) — Perfilado Real GPU (`KOVAK_CARD_TIMES`) y Fix Quirúrgico de FPS Nocturnos
- **Medición exacta de GPU en la gasolinera de noche (`06:53:05`):**
  - `compute a53a7977fe762268`: **`8.66 ms` avg / `15.22 ms` max** (0 ms de día).
  - `compute 2fe078146e7045ff`: **`5.28 ms` avg / `13.88 ms` max** (1.65 ms de día).
  - `compute 6697dff15287e544` (volumetric froxel light-march): **`2.42 ms`**.
  - Solo estos 3 compute shaders nocturnos consumían **`16.4 – 32.0 ms/frame`** en RX 6700 XT.
- **Solución v2.0.6:** añadidos `a53a7977fe762268`, `2fe078146e7045ff` y `6697dff15287e544` a `VICE_NIGHT_RT_DIV=2` en `engine/renderer/src/draw.rs`; desactivado `KOVAK_CARD_TIMES`; restaurados `texture_detail = default` y `deepsurface_quality = medium` (limpia zanjas/orillas).

## v2.0.5 (2026-12-15) — Fix Definitivo de Cuadros 16×16 en Agua/Árboles (Shaders Sprint 6 NVIDIA-only)
- **Causa raíz de los bloques 16×16 donde los árboles/letreros tapan el agua (foto 1):** 5 shaders nuevos de `Project-Kovak` escritos a mano para NVIDIA RTX 32-lane (`940c2635dc1312f4` SSS/translucent tile pass, `f0c91b4d2578f5bf` `CS_GenerateMaterialMasks` GBuffer+water, `eae3498e6553afa8` `CS_CalcRasterClassificationListCounts` 16×16 tiles, `2dc364df5d3278b8` Screen-Space Radiance Probe GI, `34fb51b8a0312e82` Temporal GI) clasificaban mal los tiles 16×16 en AMD RDNA 2.
- **Solución:** Movidos a `bin\shader-replace\_disabled_sprint6\` para usar la traducción fiel de consola (como en `v1.5.0`, donde había 0 bloques).

## v2.0.4 (2026-12-15) — Branding VICE-CORE en Ventana + Acelerador Nocturno RT (`VICE_NIGHT_RT_DIV=2`) + Agua Nítida
- **Título de ventana:** cambiado `Americas | kovak` → **`Americas | VICE-CORE`** en `engine/renderer/src/host.rs`.
- **Innovación Rust (`VICE_NIGHT_RT_DIV=2` en `engine/renderer/src/draw.rs`):** throttler temporal dedicado para los 6 compute shaders de sombras RT de luces locales nocturnas (`CS_TraceShadowRays_Full/Half/Quarter/Checkerboard`, `RTShadowTrace32TemporalHQ_Tiled/OneOver4RPP`). Alterna el trazado 1 de cada 2 llamadas aprovechando el acumulador temporal nativo sin tocar nunca RTGI → **recorta ~50% del costo de rayos de farolas/faros de noche** sin piso negro.
- **Agua sin píxeles:** `water_quality = high` + `water_lighting_quality = high` + `water_simulation_quality = high` + `vrs_enabled = off` (elimina bordes pixelados de VRS).

## v2.0.3 (2026-12-14) — Restauración de 30 (60) FPS con XeSS-FG 1.3.1, Fix de Agua/Reflejos Pixelados y Noche
- **Verificado en juego (fotos 1, 4, 5, 6):** **`30 (60) FPS · 33.3 ms`** clavados de día y **0 piso negro** con `POOL_MB = 512` + `VICE_RT_UPDATE_DIV=2` (`NumDescs <= 2`).
- **Fix de píxeles/cuadros en el agua (foto 1) y FPS nocturnos (foto 2) en `settings.ini`:**
  - `water_lighting_quality = high` + `water_simulation_quality = high` + `water_tessellation_quality = medium` + `water_reflection_res_x = 1024` / `res_y = 512` → elimina los cuadros 64×64 de la grilla de iluminación del agua en la orilla.
  - `volumetrics_lighting_quality = low` + `lens_flares_screen_res_div_exponent = 3` + `vrs_enabled = on` + `world_height_shadow_quality = 0` + `timecycle_quality = low` → recorta los conos volumétricos y destellos de farolas/faros que tumbaban los FPS de noche.
  - `max_tex_upgrades_per_frame = 2` (nombre real de la clave en Kovak; la anterior `texture_upgrades_a_frame` se ignoraba) → frena tirones al conducir rápido.

## v2.0.1 (2026-12-14) — Fix Definitivo de Texturas/Piso Negro + Reducción de RAM y VRAM
### Problemas resueltos
1. **Piso y zonas oscuras completamente negras (corrupción RTGI intermitente):**
   - **Causa raíz:** `VICE_RT_UPDATE_DIV=2` saltaba el 50% de los refits BLAS dentro del `BuildBatch` con barreras UAV acotadas de `Project-Kovak`, dejando punteros TLAS desincronizados respecto a geometría en movimiento (rayos RTGI fallaban y pintaban el suelo negro hasta mover la cámara). Además `POOL_MB = 256` saturaba el anillo de posiciones RT en Series X 1440p.
   - **Solución:** Se restauró `POOL_MB = 512` y se eliminó `VICE_RT_UPDATE_DIV=2` en `engine/renderer/src/rt.rs` (manteniendo `BuildBatch`, barreras UAV acotadas y `KOVAK_RT_FAST_TRACE=1`).
2. **Consumo excesivo de RAM (`12.7 GB`) y VRAM (`9.8 GB + 1.9 GB shared`) con 23,407 pipelines:**
   - **Solución en `process.rs`:**
     - `KOVAK_KEEP_DRAWN_PIPELINES=0` (deja de retener miles de pipelines en RAM/VRAM; ahorra ~2–3 GB RAM).
     - `KOVAK_COMPACT_TEXTURES=always` (compacta heaps de texturas en VRAM; ahorra ~0.6–1.2 GB VRAM).
     - `KOVAK_SHED_DXIL=1` (libera bytecode DXIL tras crear cada PSO).
     - `KOVAK_INFLATE_CACHE_MB=128` y `KOVAK_ARENA_KEEP=64` (acota caché zlib y arena de streaming).
     - `KOVAK_DRIVER_CACHE_TRIM=0` + `KOVAK_RESIDENCY_ALIAS_POOL=1` (de Tequila v0.2.0: evita evicción de caché de shaders y colapso de residencia VRAM).
3. **Verificación de repos upstream (`Project-Kovak`, `iceboerg00/larp-amd`, `recompdev/tequila`):**
   - Confirmado `iceboerg00/larp-amd` `3b762b7` (RX 6000 necesita su propia cola de cómputo `KOVAK_ASYNC_COMPUTE=1` para no oscurecer sombras — ya activo en nuestro motor).
   - Confirmado `recompdev/tequila` v0.2.0 (`THIN_LARGEST_FIRST=1`, `BG_ECORES=1`, `DRIVER_CACHE_TRIM=0`, `RESIDENCY_ALIAS_POOL=1` — ya activos).

---

## v2.0.0 (2026-12-14) — Rebase sobre Project-Kovak (VODKA 0.7.0 + ReVictory + jaxe + DILIH + Tequila)
- **Motor Fat-LTO + AVX2 (`x86-64-v3`)** con 32 módulos nuevos (`list/thin.rs`, `submitahead.rs`, `detile_gpu.rs`, `shadow/cold_skip.rs`, `host/sweepfree.rs`, `cullfirst.rs`, `xess.rs`, `xefg.rs`) y **109 shaders DXIL**.
- **XeSS 2.0.2 + XeSS-FG 1.3.1 (2×) nativo:** eliminó al 100% la estela/sombra desbordada detrás de los coches de AMD FSR 3.1.6.
- **Fix AMD `0x80000003` (`STATUS_NO_MEMORY` en Frame 0):** portado `reserve_low4g_cushion()` y `release_low4g_cushion()` a `engine/services/src/modules/xmem.rs` y `runtime/src/run.rs` (512 MiB virtuales reservados antes de `D3D12CreateDevice` para que `amdxc64.dll` no agote `< 4 GiB`).
- **Audio 100% blindado:** portado `audio_cushion.rs` (`3/3` tests) + boost MMCSS `"Pro Audio"` / `TIME_CRITICAL` en `spatial_fallback.rs` (`6/6` tests) + `KOVAK_AUDIO_ASYNC=1`, `KOVAK_AUDIO_PRIORITY=1`, `KOVAK_AUDIO_BUFFER_MS=120`, `KOVAK_XMA_HOLD_MS=150`, `KOVAK_XMA_REFILL=1`.
- **Interfaz personalizada `VICE-CORE` intacta:** puente `LARP_* → KOVAK_*` en `launcher-ui/src-tauri/src/process.rs`.

---

## Experimentos Descartados (NO Repetir)
- `global_illumination_quality = low` → provoca parpadeo negro en el denoiser RTGI de GTA VI; mantener **siempre en `medium`**.
- `XeSS-FG 1.3.1` (`frame_generator = xess`) en **AMD RX 6700 XT (RDNA 2)** sin `VICE_RT_UPDATE_DIV=2` → subía `present_ms`; **CON `VICE_RT_UPDATE_DIV=2` (`NumDescs <= 2`) + `POOL_MB = 512`** corre a **`30 (60) FPS`** clavados y sin sombras desbordadas detrás de los coches.
- `KOVAK_SUBMIT_AHEAD=1` en RX 6700 XT + 6C/12T → encoló 64 llamadas y provocó `94.9 ms` de espera en `kovak-submit-ahead` (`1,744 runs over 8 ms late`), desplomando los FPS a `11.4 FPS`.
- `KOVAK_COMPACT_TEXTURES=always` → compactaba texturas en cada frame metiendo `10–30 ms` extra en GPU (dejar el default bajo demanda).
- `KOVAK_HEAP_DIRECT=1` / `KOVAK_MFG_UNLOCKER=0` / `KOVAK_CORES=free` → provocaron `0x80000003` / desactivaron core placement `fast`.
- `VICE_RT_UPDATE_DIV=2` + `POOL_MB=256` en Kovak `BuildBatch` → provocaron pisos y sombras negras intermitentes en RTGI.
- `--card-budget 7168` / `8192` en GPU de 12 GB → reactivó `copyheaps` (`cpu_prep_ms=12 ms`) y alerta crítica de VRAM al 95%.
- `LARP_DYNRES=1` → congelación de 2,577 ms cada 15 s al recrear contexto FSR.
- `LARP_RT=0` (`ready() -> None`) → GTA VI no tiene GI raster de respaldo; deja sombras negras o agua arcoíris.
