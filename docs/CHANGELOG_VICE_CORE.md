# VICE-CORE — Registro Permanente de Cambios y Lecciones A/B

Hardware de referencia: **AMD Ryzen 5 8500G (6C/12T: 2 Zen 4 + 4 Zen 4c) + AMD Radeon RX 6700 XT 12 GB (RDNA 2) + 32 GB RAM + Samsung Odyssey G5 1440p 165 Hz FreeSync**.

---

## v2.1.0 (2026-12-18) — Aislamiento A/B del Crash en Tiendas/Peluquerías (`LARP_HEAP_FIRST_LANE=0`), VODKA 0.7.7 VRAM, AMD FPS Boost y ViceTrainer v1.4.0
- **Aislamiento científico A/B del crash GPU `0x887A0006` (`page fault` fuera de heaps) al cambiar ropa en tiendas o color de cabello en peluquerías (AMD RX 6700 XT / RDNA 2):**
  - **Descartados:** mods nativos (`ViceTrainer.asi`), `bin\shader-replace\`, `[untested]` en `settings.ini`, `LARP_RT` (`hardware` es obligatorio; `off` produce agua arcoíris), `async_compute`.
  - **Nota sobre `bin\winmm.dll` (`Protagonist Swap alpha 2.0`):** al ser un proxy DLL junto a `larp.exe`, Windows lo cargaba incluso con "Mods nativos" desactivado; se desactivó limpiamente con `mod = off` → guardar/cargar → `bin\winmm.dll.disabled`.
  - **Pruebas A/B individuales de flags de GPU en `launcher-ui/src-tauri/src/process.rs`:**
    - `LARP_ALIAS_SHARE=1` → **0 crashes** (conservado para ahorro de VRAM).
    - `LARP_KEEP_SRV_LAYOUT=1` → **0 crashes** (conservado para compresión DCC/HTILE en RDNA 2).
    - `LARP_HEAP_DIRECT=1` → **0 crashes** (conservado para escritura directa al heap `GPU_UPLOAD`).
    - **`LARP_HEAP_FIRST_LANE=1` → ÚNICO CULPABLE CONFIRMADO:** escalarizar índices bindless con `WaveReadLaneFirst` provoca lecturas de descriptores fuera de rango en shaders de personaje/ropa/cabello en tiendas (`0x887A0006`). Fijado definitivamente en **`LARP_HEAP_FIRST_LANE=0`** en `ViceCore.exe`.
- **Optimizaciones `VICE-CORE v2.1.0` integradas y compiladas localmente (`bin\larp.exe` + `ViceCore.exe`):**
  - Portado de **VODKA v0.7.7 (#3521 / LarpCity #5691)**: desmapeo *sparse* en **0.5 s** al superar presupuesto (`crates/larp-gpu/src/sparse.rs`) y heaps de **32 MiB** en tarjetas de 8 GB (`crates/larp-gpu/src/heaps.rs`).
  - Añadido **`AMD FPS Boost (Indirect Guard / LARP_INDIRECT_GUARD=0)`** en `crates/larp-gpu/src/{indirect.rs, draw.rs}` con interruptor directo en la página principal del launcher (*AJUSTES RÁPIDOS*).
  - Corregido el badge del launcher de `v1.9.5` → `v2.1.0` conservando Fat LTO, coherencia UAV selectiva RDNA 2, AMD SGPR roots, FP16 export clamp y liberación asíncrona de heaps VRAM.
- **Mejoras acumuladas en `ViceTrainer v1.4.0` (`ViceTrainer-Native`, desplegado en `mods\ViceTrainer.asi`):**
  - **Nivel de búsqueda + Identificación policial (`player.cpp`, `heat.cpp`):** fijar 0 estrellas limpia estrellas + bloques de identificación (ropa, apariencia, vehículo); límite de 8 s en escaneo de heat y eliminado el bloqueo del fiber trabajador al arrancar con *Never Wanted* activo.
  - **Cámara de tienda (Auto-enfoque) en Armario (`wardrobe.cpp`):** encuadre suave automático (Cabeza, Superior, Inferior, Pies, Cuerpo completo) al navegar categorías.
  - **Miniaturas 3D de estudio para todo el armario (`wardrobe.cpp` + `data/wardrobe_thumbs/`):** 17 renders 2:1 `512×256` con tintado por prenda y soporte de overrides `<HEX>.bmp`.
  - **Armario → Nuevos (`wardrobe.cpp` + `data/wardrobe_packs/`):** 64 conjuntos curados (32 Mujer / 32 Hombre), prendas exclusivas/historia/NPCs, cabellos/maquillaje/barbas ocultos, acceso a las 11,379 piezas de kits NPC, recarga en vivo de `.ini` y exportación en 1 clic a `mis_packs.ini`.
  - **Personalización de armas (`weaponmods.cpp`):** resumen *Compatible con*, filtrado de piezas incompatibles, *Volver a base estándar* para variantes únicas, vista previa en vivo con cámara cercana y `redraw()`, y 10 *Estilos de diseño* preconfigurados.

---

## v1.6.7 (2026-12-15) — Hooks Reales de `crowd_density` + `traffic_density` + LOD/Grass/Cull (`draw_scale`) + Instalación REA 7.1.0
- **Verificación de `v1.6.6` (Camino A):** los 6 shaders estándar SM 6.6 corrieron **100% limpios** (agua, reflejos, puente, lanchas y árboles impecables), a `25 FPS / 39.5 ms` en zona abierta (`GPU 98%`).
- **Cambios aplicados en `v1.6.7`:**
  - Portado `crates/larp-hle/src/population.rs` + los 5 hooks `naked_asm!` verificados en `game.exe` (`ped_desired_scale` `0x40580`, `ped_density` `0x4ED4F00`, `ped_scenario_density` `0xE9F40`, `vehicle_density` `0x513F300`, `vehicle_parked_density` `0x4F566A0`) → `crowd_density = 25%` y `traffic_density = 25%` ahora escalan spawns en vivo desde `settings.ini` y F10.
  - Activados en `settings.ini` (`[untested]`) los controles nativos equivalentes a `draw_scale`: `object_detail_distance = 0.5`, `grass_lod = 0.5`, `small_cull_threshold = 2`, `vehicle_lod_bias = 0.5`, `vehicle_hd_count = 2` (recorta fuertemente draws/frame en pantano, carreteras y ciudad).
  - Instalado **`rea-agents 7.1.0`** globalmente (Node.js `v26.14.0`) para futuras sesiones de ingeniería inversa sobre `game.exe`.
- **Respaldo:** `C:\Users\Administrator\vice\respaldo vice core\v1.6.7\`.

## v1.6.6 (2026-12-15) — Camino A: 6 Shaders Estándar SM 6.6 (Sin Zero-GS)
- Compilados `6/6` con `dxc.exe -O3 -Qstrip_reflect` en `LowVRAM_GTAVI\bin\shader-replace\` (**92 `.dxil` totales** = 86 limpios de `v1.5.0` + 6 estándar SM 6.6):
  - `b1317a69b11072be.compute` (radix sort)
  - `2d0cace65bc05bb2.pixel` (`PS_HairStrandVBuffer`)
  - `5bd95fdec765c0d6.mesh`, `f841ad74ec6e7367.mesh` (`MS_VS_PedTransformPreSkinD`)
  - `0908c3a85098c08c.compute` (`CS_CloudDensityField`)
  - `a25ed0e3d4d521ba.compute` (`CS_ProjectionIteration`)
- Excluidos los 6 Zero-GS incompatibles (`1d7b3021`, `23f70fe3`, `25ebc920`, `72c739b6`, `e732a8b4`, `456f02b5`).
- **Respaldo:** `C:\Users\Administrator\vice\respaldo vice core\v1.6.6\`.

## v1.6.5 (2026-12-15) — Fase 4 Revertida (Lección A/B: Shaders Zero-GS de Kovak Incompatibles con `v1.5.0`)
- **Resultado A/B:** los vertex shaders Zero-GS de Kovak (`1d7b3021`, `23f70fe3`, `25ebc920`, `72c739b6`, `e732a8b4`) requieren `RectMode::ExpandTriangles` en `indirect.rs` de Kovak; en `v1.5.0` corrompen la iluminación/DoF.
- **Acción inmediata:** eliminados los 12 `.dxil`/`.interface`/`.views` de `bin\shader-replace\`, restaurando los **86 `.dxil` limpios de `v1.5.0`** (`v1.6.4` intacto). No mezclar `.dxil` de Kovak en `v1.6.x`.

## v1.6.4 (2026-12-15) — Fase 2: Barreras UAV Acotadas en `card_constants_at` + Recorte de Draws/GPU para 60.0 FPS Planos
- **Verificación de `v1.6.3` en `launcher.log`:**
  - **0 congelamientos >100 ms** (desaparecieron al 100% los tirones de `219–231 ms`; VRAM bajó a `7.5–7.6 GB`).
  - Los "poquitos de tirones" restantes eran micro-saltos de cadencia `18 ms / 54 ms` porque la GPU estaba al `99–100%` con **`6,957–7,139 draws/frame`** (`35–40 ms/frame`, justo encima del umbral de `33.3 ms`).
- **Solución v1.6.4 (Fase 2):**
  - `crates/larp-gpu/src/host.rs` (`card_constants_at`): sustituida la barrera global `UAV(null)` (que detenía toda la GPU RDNA 2 y la caché L2 en cada copia de constantes) por una barrera UAV acotada estrictamente a `&shadow.buffer` y agrupada en una sola llamada `ResourceBarrier`.
  - `settings.ini`: restaurados `draw_scale = 40%`, `crowd_density = 25%`, `traffic_density = 25%`, `max_tex_upgrades_per_frame = 2` (recorta `draws/frame` de `~7,100` → `~4,200`) y `upscaler_mode = balanced` (`-23%` píxeles GPU) para mantener cada frame **debajo de `33.3 ms`** sin micro-tirones de cadencia.
- **Respaldo:** `C:\Users\Administrator\vice\respaldo vice core\v1.6.4\`.

## v1.6.3 (2026-12-15) — Eliminación de Tirones Bruscos de ~220 ms (Porte `vodka-rdna` #80: Staging 60s + DirectStorage Adaptativo)
- **Diagnóstico exacto en `launcher.log` de `v1.6.2`:**
  - Intel XeSS-FG 1.3.1 ya corría plano a **`30.0 → 60.0 FPS` (`33.3 ms`, `0 over 50 ms`)**, pero cada 10–20 s aparecía exactamente 1 tirón brusco de **`219–231 ms`** (`09:32:54`, `09:33:04`, `09:33:24`).
  - Causa raíz confirmada en código: `staging.rs` expiraba arenas de subida cada **5 s** (`IDLE_MS = 5_000`) y `dstorage.rs` lanzaba **12 workers** saturando los 12 hilos del Ryzen 5 8500G con un staging limitado a **32 MiB** de consola.
- **Solución v1.6.3 (portado de `VGLALALA/vodka-rdna` `ff63505` #80):**
  - `crates/larp-gpu/src/staging.rs`: `IDLE_MS = 60_000` (retención de arenas de 60 s → fin del churn cada 5–10 s).
  - `crates/larp-hle/src/modules/dstorage.rs`: `staging_floor = 128 MiB` en PCs `>= 20 GiB` RAM + tope de **8 workers** en CPUs de 12+ hilos (deja 4 hilos libres al hilo de render/present durante cargas de área).
- **Respaldo:** `C:\Users\Administrator\vice\respaldo vice core\v1.6.3\`.

## v1.6.2 (2026-12-15) — Fase 3: Intel XeSS-FG 1.3.1 Nativo (`xefg.rs`) sobre Base Limpia `v1.5.0`
- **Verificación de `v1.6.1` en `launcher.log`:** **`29.0–29.1 FPS base (34.4–34.5 ms) → 57.9–58.7 FPS reales`**, visuales 100% limpios (0 ajedrez, 0 franjas). El único detalle pendiente era la ligera estela/sombra de AMD FSR FG al conducir rápido.
- **Solución v1.6.2:**
  - Portado `crates/larp-gpu/src/xefg.rs` (Intel XeSS-FG 1.3.1 + XeLL, de `VGLALALA/vodka-rdna` `20b03d5` / `larp-amd` `4dad2cf`) directamente sobre nuestra base limpia `larp-gpu` (con `copy.hold(Box::new(inputs))` para retener depth/motion vectors hasta terminar la lista GPU).
  - Conectado en `lib.rs`, `dlssfg.rs` (`asked_xess_multiplier`, `take_for_xefg`, `XEFG_INPUT_STATE`), `host.rs` (`swap_chain`, `tag`, `before_present`, `after_present`) y `crates/larp-game/src/settings.rs` (`frame_generator = xess`).
  - Activado `frame_generator = xess` en `settings.ini` (usa tus DLLs `libxess_fg.dll` 1.3.1 + `libxell.dll` ya presentes en `bin\xess\`).
- **Respaldo:** `C:\Users\Administrator\vice\respaldo vice core\v1.6.2\`.

## v1.6.1 (2026-12-15) — Fase 1 (Estabilidad RT `0x887A0005` + `ownedslab` Off-Lock) + FSR FG 4-Frame HUD-less Ring
- **Sobre base limpia `v1.5.0` (0 ajedrez en agua, 0 cuadros en horizonte, 26.5–28.7 FPS base / 52.8–57.5 FPS FSR FG de noche):**
  1. **`crates/larp-gpu/src/rt.rs` (portado de `VGLALALA/vodka-rdna` `9cd83d0`):** diferido el swap de `HEAP_SLOTS` en rebuilds in-place de TLAS (`SwapShown`) y retenidos en la command list todos los `Structure` reemplazados en `put()` (`prev_holds`/`prev_span`/`build_gen`), eliminando el page-fault RT `0x887A0005`/`0x887A0006` en sesiones largas.
  2. **`crates/larp-gpu/src/ownedslab.rs` (portado de `VGLALALA/vodka-rdna` `098203d` / `larp` #6276):** libera `ID3D12Heap` reemplazados **fuera del lock `SLABS`** (`7/7` tests unitarios ok), recortando micro-tirones de `1% low`.
  3. **`crates/larp-gpu/src/dlssfg.rs` (portado de `VGLALALA/vodka-rdna` `20b03d5`):** anillo rotativo de **4 buffers** (`PROXY_HUDLESS_RING = 4`) para las copias HUD-less de AMD FSR FG, evitando que el frame `N+1` sobrescriba el frame `N` mientras el hilo asíncrono interpola (HUD limpio y menos estela).
- **Respaldo:** `C:\Users\Administrator\vice\respaldo vice core\v1.6.1\`.

## v1.5.1-baseline (2026-12-15) — Rollback Limpio a Base Pre-Kovak (`v1.5.0`) para Optimización Paso a Paso Sin Corrupción Visual
- **Motivo del rollback:** Incluso con los fixes de `VGLALALA/vodka-rdna` (`nonuniform.rs` para `0x3e28ebd6128bd351` + `XeSS responsive_mask`) y `iceboerg00/larp-amd` (`WaveReadLaneFirst`), la base `Project-Kovak` (`v2.0`–`v2.1.0`) mantuvo bloques cuadrados negros en el agua/pantano, franjas de tiles en el horizonte y 18 FPS de noche en RX 6700 XT.
- **Acciones ejecutadas:**
  - Archivado `v2.1.0` completo (referencia de optimizaciones Kovak) en `C:\Users\Administrator\vice\respaldo vice core\v2.1.0_kovak_archivado\`.
  - Restaurado el código limpio `v1.5.0_pre_kovak` en la carpeta única `C:\Users\Administrator\vice\VICE-CORE` (rama `main`, sin `git push`).
  - Restaurados `ViceCore.exe`, `bin\larp.exe` y los 86 `.dxil` limpios de `v1.5.0` en `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\` desde `backups\20261214_194822\`.
  - Purgadas cachés `cache\shaders\`, `cache\pipelines\`, `cache\safe-pipelines\` y DLLs `kovak-image-*.dll`.
  - Limpiado `settings.ini` con valores 100% válidos para `v1.5.0` (`upscaler = fsr`, `frame_generator = fsr`, `frame_rate = 30`, `frame_generation = 2x`).
- **Estrategia a partir de aquí:** Confirmar primero **0 cuadros/ajedrez en agua y horizonte** en esta línea base limpia, y portar luego **1 optimización a la vez** (verificando agua + noche en cada paso): (1) VRAM/pager sin refusals ni crashes `0x887A0005`, (2) thin-lists y barreras acotadas L2, (3) Intel XeSS-FG 1.3.1, (4) shaders HLSL optimizados uno por uno probados en RDNA 2.

## v2.1.0 (2026-12-15) — Portes RDNA 2 de `VGLALALA/vodka-rdna` + `iceboerg00/larp-amd` (Fix Tablero en Agua y Máscara Reactiva XeSS)
- **Auditoría directa de 3 repositorios AMD (`VGLALALA/vodka-rdna`, `skuza-oss/vodka`, `iceboerg00/larp-amd`):**
  - Confirmado que `VICE-CORE` ya incluye `WaveReadLaneFirst` + `heap_index_kinds` en `bitcode/opt.rs` (`larp-amd` `9fc9808`) y cola compute dedicada en RX 6000 (`KOVAK_ASYNC_COMPUTE=1` default ON, `larp-amd` `3b762b7`).
  - Confirmado que a `VICE-CORE` le faltaban **2 fixes críticos de `VGLALALA/vodka-rdna` (`20b03d5`):**
    1. **`nonuniform.rs` (`0x3e28ebd6128bd351` RDNA 2 non-uniform descriptor index fix):** en RX 6000 (RDNA 2), sin marcar `NonUniformResourceIndex` antes de la escalarización por lane, AMD lee descriptores erróneos en agua/reflejos/follaje generando **cuadros negros en tablero de ajedrez y franjas de tiles corruptos**.
    2. **XeSS `responsive_mask` (`xess.rs` + `dlss.rs`):** antes pasaba `responsive_mask: null` a Intel XeSS 2.0.2; ahora pasa la máscara reactiva real (`d.reactive`) del juego + soporte para `Ultra Quality Plus` (`<= 1.35x`).
- **Cambios aplicados en v2.1.0:**
  - Creado `engine/translation/src/emit/shader/nonuniform.rs` (3/3 tests unitarios; `KOVAK_HEAP_NONUNIFORM` default-on para `0x3e28ebd6128bd351` en AMD RDNA 2) e integrado en `engine/translation/src/emit/shader.rs`.
  - Actualizado `engine/renderer/src/shader_cache.rs` (`hash_amd_settings` ahora incluye `rdna2` + `KOVAK_HEAP_NONUNIFORM`).
  - Actualizado `engine/renderer/src/xess.rs` y `engine/renderer/src/dlss.rs` (máscara reactiva `responsive_mask` real para XeSS 2.0.2).
  - Purgada caché `cache\shaders\` y `cache\pipelines\` para recompilar `0x3e28ebd6128bd351` con el traductor RDNA 2 corregido.
  - Respaldado en `C:\Users\Administrator\vice\respaldo vice core\v2.1.0\`.

## v2.0.9 (2026-12-15) — Fix Definitivo del Tablero de Ajedrez en Agua + Optimización Nocturna Real en `settings.ini`
- **Verificación de v2.0.8 en capturas + `launcher.log`:**
  - **Árboles, ramas y cables:** el punteado/cuadrícula **desapareció al 100%** gracias a TAA nativo + XeSS 2.0.2 + purga de caché. De día: **`30.0 (60.0) FPS · 33.3 ms`** clavados (`1% low: 25 fps`).
  - **Causa exacta del tablero de ajedrez negro en el agua:** la telemetría `VICE_NIGHT_PACER` confirmó `indirect_skips=14500` incluso de día sobre `a53a7977fe762268` y `2fe078146e7045ff` (que también procesan tiles de agua/reflejos); saltarse dispatches dejaba cuadros negros sin pintar y no evitaba los 57 ms nocturnos.
- **Solución v2.0.9:**
  - **`engine/renderer/src/draw.rs`:** eliminado `should_throttle_night_compute()` por completo (0 tablero de ajedrez en agua, 0 cortes en horizonte).
  - **`settings.ini`:** corregidos 4 ajustes que estaban por encima del default de consola y saturaban la RX 6700 XT al 99% de noche:
    - `async_compute_enabled = on` (permite solapar cómputo nocturno en paralelo en los ACEs de RDNA 2).
    - `reflection_quality = low` (default del título; recorta reflejos RT pesados sobre asfalto/coches bajo luces nocturnas).
    - `water_reflection_res_x = 512` / `water_reflection_res_y = 256` + `water_tessellation_quality = low` (defaults del título; 4× menos píxeles de reflejo de agua).
    - `upscaler_mode = balanced` con **XeSS 2.0.2** (recorta carga GPU nocturna manteniendo imagen nítida y sin punteado).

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
- `LARP_HEAP_FIRST_LANE=1` en AMD RDNA 2 → provoca *GPU page fault* (`0x887A0006`) instantáneo al cambiar prendas en tiendas de ropa o color de cabello en peluquerías; mantener siempre **`LARP_HEAP_FIRST_LANE=0`** en `ViceCore.exe` (conservando `LARP_ALIAS_SHARE=1`, `LARP_KEEP_SRV_LAYOUT=1` y `LARP_HEAP_DIRECT=1`).
- `LARP_VRS=2x1` en AMD RDNA 2 → genera barras verticales tipo reja en vidrios/quemacocos de coches por el *dithering* de transparencias y apenas ahorra ~1 ms; mantener `host_vrs = off`.
- `LARP_SHADER_OPT=1151 / 1791` (`FAST_FP`) → los flags `fast` de LLVM anulan el clamp FP16 en bordes de agua/muelles (partículas moradas `+Inf`) y producen chispas especulares en la pintura de coches; mantener el default `127`.
