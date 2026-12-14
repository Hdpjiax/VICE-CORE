# Plan 60 FPS Estables (Sin FG), Fix de FR y Reglas de Pruebas — VICE CORE

**Repositorio oficial:** `https://github.com/Hdpjiax/VICE-CORE`  
**Código fuente activo:** `C:\Users\Administrator\vice\VICE-CORE`  
**Carpeta de pruebas en PC:** `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\`

---

## 1. Reglas Permanentes de Compilación, Respaldos y Documentación
1. **Binarios de prueba obligatorios:**
   - Emulador: `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\bin\larp.exe`
   - Launcher: `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\ViceCore.exe`
2. **Respaldo obligatorio antes de sobrescribir:**
   - Antes de copiar un nuevo `larp.exe` o `ViceCore.exe` a la carpeta de pruebas, guardar siempre una copia previa en `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\backups\<YYYYMMDD_HHMMSS>\`.
3. **Registro continuo:**
   - Documentar siempre en este `.md` (y en los docs del repo) cada cambio realizado, su causa y la verificación ejecutada.

---

## 2. Causa y Fix del Bloqueo de FR (Frame Generation) en `ViceCore.exe`
- **Causa raíz encontrada en [LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs):**
  - Al lanzar el juego, `ViceCore.exe` exportaba `LARP_FRAME_GENERATION`, `LARP_FRAME_GENERATOR`, `LARP_UPSCALER_SCALE` y `LARP_FRAME_RATE` como variables de entorno.
  - En `larp.exe`, cualquier opción fijada por variable de entorno queda **bloqueada en el menú `F10`** (`fixed by the environment`), impidiendo activar Frame Generation (`FR`) en vivo cuando el perfil arrancaba en `off`.
- **Corrección aplicada:**
  - `ViceCore.exe` ahora escribe `frame_generation`, `frame_generator`, `upscaler_mode` (mapeado correctamente desde la escala seleccionada) y `frame_rate` únicamente en `settings.ini`, y remueve esas 4 variables de entorno antes de iniciar `larp.exe`.
  - Resultado: si el usuario elige `FR` en el launcher arranca activo, y si arranca en `off` puede activarlo/desactivarlo libremente en `F10` sin bloqueos.

---

## 3. Investigación de Proyectos Externos y Escaladores en AMD

### Comparativa de proyectos de referencia
- **`larpcity/larp`:** Base upstream D3D12.X → D3D12 (`Safe Mode`, `larp recommend`, `shader_cache`, `pipeline/blobs.rs`).
- **`Androtim/MiniXS`:** Enfoque minimalista de baja huella RAM/VRAM recortando buffers y streaming agresivo para equipos limitados.
- **`skuza-oss/vodka`:** Launcher y fork orientado a rendimiento con gestión integrada de escaladores (`DLSS`, `FSR`, `XeSS`) y generación de fotogramas (`MFG-Unlocker`) para GPUs de 8 GB.

### ¿Existe algo mejor que AMD FSR 3.1 en AMD?
- **En AMD RDNA 2 / RDNA 3 (sin FP8 hardware de FSR 4):**
  - **AMD FSR 3.1.6 (nativo FidelityFX SDK):** Es el más rápido y estable en frame-time (menor costo GPU en ms) y ya viene integrado en `bin\fsr\`.
  - **DittoSR (Intel XeSS DP4a / FSR 4 INT8 wrapper):** Ya soportado por `larp-gpu` (`upscaler = dittosr`, carpeta `bin\dittosr\`). Ofrece bordes más estables que FSR 3.1 en movimiento, a cambio de un ~8–12% más de tiempo GPU; recomendable como opción de calidad cuando sobra margen de FPS.

---

## 4. Plan de Perfiles para 60 FPS Estables (Sin FG, Escalado tipo Xbox Series S)

| Perfil | Objetivo FPS (Sin FG) | Salida / Escalado | Presupuestos (`card` / `stream`) | Calidad / Detalle |
|---|---|---|---|---|
| **6 GB VRAM (`6g`)** | **60 FPS estables** | `1664×936` · FSR `0.58` (`balanced`, ~960×544 interno) | `5120 MB` / `2400 MB` | `GI/Shadows/Lighting/Reflect = low`, `texture_detail = 2 levels down` |
| **8 GB VRAM (`8g`)** | **60 FPS estables** | `1920×1080` · FSR `0.6667` (`quality`, 1280×720 interno) | `7168 MB` / `2816 MB` | `GI/Lighting/Reflect = low`, `Shadows = medium`, `texture_detail = 1 level down` |
| **10 GB VRAM (`10g` / `high`)** | **60 FPS estables** | `1920×1080` · FSR `0.6667` (`quality`, 1280×720 interno) | `10240 MB` / `3600 MB` | `GI/Reflect = low`, `Shadows/Lighting = medium`, `texture_detail = full` |

### Próximos pasos de ingeniería inversa (`game_scarlett_master.exe`)
- Validar en [play.log](file:///C:/Users/Administrator/Downloads/LowVRAM_GTAVI/logs/play.log) tras probar `ViceCore.exe` + `larp.exe` actualizados cuántos `draws/frame` y `ms/frame` quedan en exteriores densos.
- Si persisten zonas por debajo de `60 FPS` nativos, inspeccionar pases costosos adicionales en `game_scarlett_master.exe` (p. ej. volumétricos / sombras de follaje / LOD de vehículos) para exponerlos al gobernador dinámico (`governor.rs` + `larp-hle/settings.rs`).

---

## 5. Registro de Cambios (13/12/2026)
- **[LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs):**
  - Eliminado el bloqueo de `FR` (Frame Generation) removiendo `LARP_FRAME_GENERATION`, `LARP_FRAME_GENERATOR`, `LARP_UPSCALER_SCALE` y `LARP_FRAME_RATE` del entorno al lanzar `larp.exe` (persistiendo todo vía `settings.ini`).
  - Mapeo real de `upscaler_mode` desde `scale` en `settings.ini`.
  - Actualizados presets `6g`, `8g` y `10g`/`high` a objetivo **60 FPS sin FG** con escalado tipo Series S.
- **Respaldo y despliegue:** Respaldo automático creado en `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\backups\` y compilación/despliegue de `ViceCore.exe` y `bin\larp.exe` en la carpeta de pruebas.
- **Porte de `Androtim/MiniXS` (`20fa26a`) — `LARP_MAX_TEX_DIM` en [mips.rs](file:///C:/Users/Administrator/vice/VICE-CORE/crates/larp-gpu/src/mips.rs) y [LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs):**
  - Limita la dimensión máxima de texturas streameadas (`1024` en `6g`, `2048` en `8g`, `0` sin tope en `10g`/`high`) saltando el detiling/upload de mips 4K innecesarios, mientras omite `cpu_read`, `shifted` cubemaps y texturas 3D para garantizar **0 corrupción visual**.
  - Añadidas pruebas unitarias `parse_max_tex_dim_handles_disabled_clamped_and_valid_values` y `clamped_first_mip_respects_bounds_and_opt_out_cases`.
- **Fix Icono, GI=medium, Safe Mode FR Lock y `LARP_DYNRES=1` ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - Restaurado icono de ventana y barra de tareas en `ViceCore.exe` (`Icon.ExtractAssociatedIcon(Application.ExecutablePath)`).
  - Fijado `Iluminación Global (GI) = medium` en todos los perfiles (`6g`, `8g`, `10g`/`high`) para evitar sombras deformadas.
  - Activado `LARP_DYNRES=1` para que el escalado dinámico apunte a `16.7 ms` (60 FPS) en vivo.
  - Limpiado el crash marker de Safe Mode (era lo que bloqueaba `Generación de fotogramas` en `entorno` tras cerrar una prueba de < 180 s).
- **Desactivado `SAFE MODE` por completo ([apps/larp/src/main.rs](file:///C:/Users/Administrator/vice/VICE-CORE/apps/larp/src/main.rs#L313-L315)):** `safe_requested = false` para que el juego siempre arranque en modo normal y nunca bloquee `FR` ni sobrescriba presupuestos tras un cierre rápido.
- **Fix Congelamiento de 6.2 s (`89.5M` rechazos del `pager`) + Reducción de Draws ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - En `play.log` se confirmó que `--stream-budget 3072` en modo `high` provocaba `89,583,957` rechazos en 60 s y congelamientos de `6,213 ms` (`1 fps`). Ahora los presets dejan `stream_budget = default` (automático de `larp.exe`).
  - Activado `--console series-s` en perfiles `6g` y `8g` para bajar los `9,164–10,889 draws/frame` de Series X de forma nativa.
- **Fix Congelamientos de `1.4 s` (`frame_reset` por `dynres`) y `76.8M` rechazos (`stream_budget`) ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - Desactivado `LARP_DYNRES=0`: en `play.log` se comprobó que cada escalón de `dynres` disparaba un `frame_reset` completo con congelamientos de `1,429 ms` al caminar.
  - Añadida la opción `default (Automático · Sin tirones)` al selector `cbStreamBudget` y omitido `--stream-budget` cuando es `default`, eliminando los `76.8M` rechazos/min del `pager`.
- **Desbloqueo de FPS nativos GPU (`GPU 99%` → menos costo de shaders/RT) ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - En `8g`: `1664×936` con escala `0.58` (FSR 3.1 Balanced) manteniendo `GI = medium` y `LARP_RT=1`.
  - Desactivados pases GPU secundarios pesados en `settings.ini`: `shadow_long_shadows=off`, `shadow_particle_shadows=off`, `water_reflection_ssr=off`, `volumetrics_raymarch_resolution_unclamped=off`, `mirror/particle/subsurface/decal/fur/pom/shadow_alpha = low`.
- **Fix de regresión en `settings.ini` detectada en `play.log` ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - `play.log` confirmó **0 rechazos del `pager`** y **FR desbloqueado**, pero reveló que `async_compute_enabled=off`, `local_shadow_quality=high`, `bvh_quality=medium` y `rt_directional_shadows=medium` estaban empeorando el rendimiento respecto a los valores nativos de Series S.
  - Forzado `async_compute_enabled=on` y `local_shadow_quality=low` en `settings.ini`.
- **Fix Crash en `amd_fidelityfx_framegeneration_dx12.dll` + `amdxc64.dll` ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - En `play.log` se confirmó crash en `amd_fidelityfx_framegeneration_dx12.dll` / `amdxc64.dll` al forzar `async_compute_enabled=on` junto con `LARP_FSR_FG_PROXY=1`. Restaurado `async_compute_enabled` al selector del launcher (por defecto `off` para estabilidad con FSR FG) manteniendo `local_shadow_quality=low`.
- **Fix GPU Hang `0x887A0006` (`DXGI_ERROR_DEVICE_HUNG`) ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - Restaurado `LARP_OWNED_SLAB=0` (kill-switch documentado en `docs/porting-divergences.md` para evitar GPU hangs en AMD RDNA 2 bajo RT + FG).
- **Fix Desborde VRAM `11.4 / 10.4 GB` (`8 fps`) en modo `high` con FR 2x ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - Bajado `cbCardBudget` de `10240` → `8192`, `cbTexDetail` de `full` → `1 level down`, y activado `LARP_MAX_TEX_DIM=2048` también en `high` para evitar desborde al activar `Generación de fotogramas 2x`.
- **Fix Audio Distorsionado + Imagen Doble en Frame Generation ([LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs)):**
  - Activado `LARP_XMA_PRIORITY=2` (`THREAD_PRIORITY_HIGHEST` en el decodificador XMA, sin `timeBeginPeriod` para no perder FPS) para evitar cortes/distorsión de voces.
  - Activado `LARP_FG_HUDLESS=1` para entregar el búfer limpio sin HUD a FSR 3.1 Frame Generation y evitar la imagen doble/desalineada.
- **Fix Audio Profundo (`LARP_FORCE_STEREO=1` + `timeBeginPeriod(1)` + `LARP_XMA_PRIORITY=2`):**
  - En [spatial_fallback.rs](file:///C:/Users/Administrator/vice/VICE-CORE/crates/larp-hle/src/spatial_fallback.rs#L292-L300): añadido `LARP_FORCE_STEREO=1` para forzar mezcla limpia **2.0 Stereo** en lugar de Spatial Audio 7.1.4 (evita saturación y chisporroteo en salidas estéreo).
  - En [audio.rs](file:///C:/Users/Administrator/vice/VICE-CORE/crates/larp-hle/src/modules/audio.rs#L1256-L1264): `timeBeginPeriod(1)` en el hilo `larp XMA decoder` para despertar cada `2 ms` en lugar de `15.6 ms` y evitar desincronización de bloques XMA de `2.7 ms`.
- **Fix Confirmado de GPU Page Fault `0x887A0006` en Tienda de Ropa (`LARP_HEAP_FIRST_LANE=0`):**
  - Añadido `LARP_HEAP_FIRST_LANE=0` en [LowVRAM_Launcher.cs](file:///C:/Users/Administrator/vice/VICE-CORE/launcher/LowVRAM_Launcher.cs#L1202) (verificado en juego: desapareció el crash `0x887A0006` al probar ropa en tienda).


---

## Actualización 2026-12-13 (Noche) — Diagnóstico DRED, Estabilidad 1080p 30 FPS y Audio Pro Audio

### 1. Causa raíz del crash AMD `0x887A0006` al cambiar de personaje
- Captura DRED en `play.log`: `stopped at command 31 of 114 (op 5): indirect [compute a41f0b553a07e79d]`, `page fault at 0x6cfbe2000`.
- `a41f0b553a07e79d.compute.dxil` en `bin\shader-replace\` era un shader antiguo incompatible con el ABI v1.4.0. Se movió únicamente ese par (`a41f0b553a07e79d.compute.*`) a `backups\shader-replace_quarantine\`.
- Se retiró `LARP_D3D12_DRED=1` del launcher (su sobrecarga de breadcrumbs reducía el rendimiento de 30 FPS a 5–10 FPS en AMD DX12).

### 2. Portes upstream (`larpcity/larp`) y Estabilidad 1080p 30 FPS
- Portados limpiamente:
  - `fad4e5d` (`#6555`): acelerar lecturas de *mips* desde memoria de subida.
  - `300595d` (`#6531`): sanitización de *sampler descriptors* y consulta `D3D12_OPTIONS19`.
- En `LowVRAM_Launcher.cs`:
  - `LARP_KEEP_WORLD_LOAD=1` (mantiene los *pipelines* de carga del mundo residentes en RAM).
  - `LARP_PIPELINE_WAIT_MS=8` (suaviza picos de streaming).
  - `LARP_TEXHEAP_MB`: `32 MB` (`6g`), `48 MB` (`8g`), `64 MB` (`10g`/`high`).
  - `--console series-s` restringido exclusivamente al modo `6g`.
  - `sync_interval=2` automático cuando el límite de FPS es `30` (VSync exacto 1/2 en 60 Hz → frametime plano de `33.33 ms` en 1920×1080 Nativo / Ultra Quality).
  - `rt_dynamic_shadows=off` y `rt_directional_shadows=low` en perfiles `6g`/`8g` manteniendo `global_illumination_quality=medium`.

### 3. Audio con Frame Generation (`larp-hle/src/modules/audio.rs` + `LowVRAM_Launcher.cs`)
- `LARP_XMA_PRIORITY=15` (`THREAD_PRIORITY_TIME_CRITICAL`) + registro Windows MMCSS `"Pro Audio"` (`avrt.dll`) + `park_timeout=1 ms`.
- `LARP_AUDIO_LOCK=1` (bloquea los 401 MB del heap de audio en RAM).
- `LARP_FSR_FG_PROXY=0` (usa el *pacer* interno de `larp` en lugar del hilo spin-wait proxy de AMD).


---

## Actualización 2026-12-13 (Unificación a 2 Perfiles: `Series S` y `Series X`)
- Se unificó `ViceCore.exe` (`LowVRAM_Launcher.cs`) a **solo 2 perfiles oficiales**:
  - **`series-s` (`--console series-s`):** `LARP_LOW_VRAM=8g`, `LARP_TEXHEAP_MB=24`, `LARP_MAX_TEX_DIM=1024`, `LARP_PRELOAD_THREADS=4`, `card_budget=7168`, `stream_budget=default`, `GI=medium`, `rt_dynamic_shadows=off`, `LARP_GOVERNOR=0` por defecto.
  - **`series-x` (`--console series-x`):** `LARP_LOW_VRAM=high`, `LARP_TEXHEAP_MB=32`, `LARP_MAX_TEX_DIM=2048`, `LARP_PRELOAD_THREADS=4`, `card_budget=8192`, `stream_budget=default`, `GI=medium`, `rt_dynamic_shadows=off`, `LARP_GOVERNOR=0` por defecto.
- Ambos perfiles mantienen `LARP_KEEP_WORLD_LOAD=1`, `LARP_PIPELINE_WAIT_MS=8`, `LARP_AUDIO_LOCK=1`, `LARP_XMA_PRIORITY=15` (MMCSS Pro Audio), `LARP_FSR_FG_PROXY=0`, `LARP_HEAP_FIRST_LANE=0`, `LARP_OWNED_SLAB=0` y `LARP_DYNRES=0`.


---

## Actualización 2026-12-14 — Paquete Full Optimización (Cero Picos + FG Universal + AMD COPY Barrier + Pro Audio Nativo)
- **Protección universal anti-ghosting para TODOS los FG (`crates/larp-gpu/src/dlssfg.rs` + `fsrfg.rs`):** `frame_ms.clamp(4.0, 45.0)` y `reset` automático de historial ante picos `> 75 ms` cubriendo **AMD FSR FG, Intel XeSS FG, NVIDIA DLSS FG y MVFG**.
- **Porte `#2593` (`crates/larp-gpu/src/host.rs`):** omite el batching con barrera global mejorada en la cola `COPY` en AMD nativo de Windows (`LARP_COPY_ENHANCED_BARRIER` opcional), eliminando bloqueos del motor de copias en RDNA 2/3.
- **Audio nativo del juego en tiempo real (`crates/larp-hle/src/spatial_fallback.rs`):** `boost_title_audio_thread()` registra el hilo WASAPI/Spatial de `game_scarlett_master.exe` en Windows MMCSS `"Pro Audio"` + `THREAD_PRIORITY_TIME_CRITICAL` + `timeBeginPeriod(1)`.
- **Verificación:** `larp-gpu` (**641 passed; 0 failed**), `larp-hle` (**350 passed; 0 failed**), `bin\larp.exe` compilado y desplegado con respaldo en `backups\20261214_041907`.
