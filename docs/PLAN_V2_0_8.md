# Plan Maestro de Diagnóstico y Corrección Definitiva (VICE-CORE v2.0.8)

## Resumen de Hallazgos Reales (Basado en tus 3 Capturas + `launcher.log` + Código Fuente)

Tras cruzar tus capturas de F10, el archivo `settings.ini` real, `launcher.log` y el código de `draw.rs`, encontramos **3 causas raíz exactas** (ninguna era suposición):

1. **Por qué la noche seguía en 13–18 FPS (`52–76 ms`) a pesar de los ajustes:**
   - **Hallazgo A (`settings.ini` desubicado):** Como se ve en tu captura 3 del menú F10 (`[Untested]`), `Sun shadow quality`, `Local shadow quality`, `Mirror quality`, `Tessellation` y `Texture quality` estaban en **`title (high)`** (y `volumetrics_lighting_quality = high`, `shadow_alpha_shadow_quality = ultra`, `shadow_grass_shadows = ultra`, `pom_quality = ultra`, `shadow_long_shadows = on`, `volumetrics_raymarch_resolution_unclamped = on`). ¿Por qué? Porque las ~40 claves que pusimos arriba de `[picture]` estaban fuera de la sección `[untested]` y Kovak las ignoró / revirtió a `default` (High/Ultra).
   - **Hallazgo B (`ExecuteIndirect` saltándose el pacer nocturno):** En [draw.rs](file:///C:/Users/Administrator/vice/VICE-CORE-v2/engine/renderer/src/draw.rs#L7996-L8028), el acelerador nocturno `VICE_NIGHT_HEAVY_DIV=4` solo estaba puesto en `State::dispatch()` (`draw.rs:5065`). Sin embargo, en GTA VI (RAGE) los compute shaders pesados de iluminación/sombras por tiles nocturnos (`a53a7977fe762268` y `2fe078146e7045ff`) se lanzan por **`State::execute_indirect(kind == DISPATCH)`**, por lo que **nunca estaban siendo interceptados**!

2. **Por qué los árboles y cables siguen con píxeles punteados/cuadrícula en tus capturas 1 y 3 (mientras el agua del pantano ya se arregló en capturas 2 y 3):**
   - El agua negra del pantano **ya quedó corregida** (en capturas 2 y 3 el agua refleja cielo y árboles normalmente).
   - El patrón de **puntos/rejilla alrededor de ramas y cables** (arriba a la izquierda en captura 3 y en los árboles de captura 1) persistió por **3 factores combinados**:
     1. **`taa = 0` forzado en `settings.ini`** + **`sharpen_intensity = 0.5`** + **`texture_detail = 1 level down`**: sin TAA activo, el dither temporal del follaje (IGN alpha-dither de RAGE) queda expuesto como puntos negros/grises flotando sobre el cielo.
     2. **Caché sucia de shaders/pipelines en disco (`cache\shaders\` y `cache\pipelines\`):** aunque restauramos los 86 `.dxil` limpios de `v1.5.0`, las carpetas `cache\shaders\` y `cache\pipelines\` todavía conservan blobs compilados con los shaders rotos de Kovak y el traductor anterior.
     3. **Posible diferencia en el traductor / `quad_class` de `Project-Kovak` vs `v1.5.0` en AMD RDNA 2:** si tras limpiar `taa` + caché de shaders el punteado en ramas siguiera apareciendo, haremos una prueba A/B quirúrgica contra el binario `v1.5.0` (`backups\20261214_194822\bin\larp.exe`) y auditaremos el diff exacto entre `v1.5.0` y `v2.0` en `pipeline.rs` / `draw.rs` / `engine/shader`.

---

## Plan de Ejecución en 4 Fases

### Fase 1: Limpieza Total de `settings.ini` (Secciones Reales `[picture]` y `[untested]`)
- **Archivo:** [settings.ini](file:///C:/Users/Administrator/Downloads/LowVRAM_GTAVI/data/7952987A/settings.ini)
- **Acciones:**
  1. Eliminar todas las claves sueltas en la raíz del archivo y colocar **cada ajuste en su sección real** (`[picture]` o `[untested]`) para que `kovak` los aplique 100% al iniciar y se reflejen en F10:
     - `[picture]`: `frame_rate = 30`, `frame_generation = 2x`, `upscaler = xess` (comprobado en tu último log que `XeSS 2.0.2` corre estable y limpia mucho mejor cables y follaje que FSR), `frame_generator = xess`, `upscaler_mode = quality`, `upscaler_sharpening = 0.1`, `texture_detail = full`, `draw_scale = 40%`, `crowd_density = 25%`, `traffic_density = 25%`, `motion_blur = off`, `depth_of_field = off`, `vignette = off`, `aim_vignette = off`, `dark_edges = off`.
     - `[untested]`:
       - **Visuales limpios (sin punteado ni agua negra):** quitar `taa = 0` (dejar TAA nativo activo), `global_illumination_quality = medium`, `lighting_quality = medium`, `alpha_transmission = medium`, `water_quality = high`, `water_lighting_quality = high`, `water_simulation_quality = high`, `deepsurface_quality = medium`, `world_height_shadow_quality = 1`, `sharpen_intensity = 0`, `vrs_enabled = off`.
       - **Recorte masivo de carga nocturna (de `high`/`ultra` → `low`/`off`):** `local_shadow_quality = low`, `rt_local_shadows = low`, `rt_lod_light_shadows = off`, `rt_dynamic_shadows = off`, `directional_shadow_quality = medium`, `rt_directional_shadows = low`, `mirror_quality = low`, `tessellation = low`, `volumetrics_quality = low`, `volumetrics_lighting_quality = low`, `volumetrics_raymarch_resolution_unclamped = off`, `shadow_alpha_shadow_quality = low`, `shadow_grass_shadows = low`, `shadow_long_shadows = off`, `shadow_particle_shadows = off`, `pom_quality = low`, `timecycle_quality = low`, `max_tex_upgrades_per_frame = 2`.

### Fase 2: Purga Limpia de Cachés Contaminadas (`cache\shaders\` + `cache\pipelines\`)
- **Ubicación:** `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\cache\`
- **Acciones:**
  - Respaldar y vaciar `cache\shaders\` y `cache\pipelines\` (manteniendo intacto `cache\dstorage\` y `cache\images\` para que el arranque siga siendo rápido) para garantizar que el juego compile **100% desde los 86 shaders limpios de `v1.5.0`** sin arrastrar ni un solo blob viejo de los shaders de Kovak.

### Fase 3: Interceptar `ExecuteIndirect` en `draw.rs` + Telemetría Confirmada (VICE-CORE v2.0.8)
- **Archivo:** [draw.rs](file:///C:/Users/Administrator/vice/VICE-CORE-v2/engine/renderer/src/draw.rs)
- **Acciones:**
  1. Extraer la lógica del pacer nocturno anti-fase a una función helper `should_throttle_night_compute(hash: &str) -> bool`.
  2. Llamarla tanto en `State::dispatch()` (`draw.rs:5065`) **como en `State::execute_indirect()` cuando `kind == DISPATCH`** (`draw.rs:8028`), con un contador atómico de diagnóstico para confirmar en `launcher.log` cuántos dispatches nocturnos de `a53a7977fe762268` y `2fe078146e7045ff` se están acelerando realmente cada 5 segundos.
  3. Compilar `--release` (`kovak.exe`) y desplegar en `C:\Users\Administrator\Downloads\LowVRAM_GTAVI\bin\larp.exe`, documentando todo en [CHANGELOG_VICE_CORE.md](file:///C:/Users/Administrator/Downloads/LowVRAM_GTAVI/CHANGELOG_VICE_CORE.md).

### Fase 4: Verificación A/B en Juego (Día + Noche + Diagnóstico de Follaje)
- **Pruebas concretas:**
  1. Abrir F10 → `[Untested]` y confirmar que `Local shadow quality`, `Mirror quality`, `Tessellation`, etc. ahora muestran **`low`** en vez de `title (high)`.
  2. Comprobar **árboles/cables de día** (confirmar si el punteado en ramas desapareció al quitar `taa = 0`, poner `XeSS` y limpiar `cache\shaders` + `cache\pipelines`).
     - *Plan B automático si el punteado en ramas aún persistiera:* hacer 1 prueba de 30 segundos con `backups\20261214_194822\bin\larp.exe` (`v1.5.0`) para aislar si el traductor `kovak-shader` (o `quad_class` en `draw.rs`) introdujo un bug específico de alpha-dither en RDNA 2, y parchearlo directamente en Rust.
  3. Comprobar **gasolinera de noche**: verificar en `launcher.log` que `a53a7977fe762268` / `2fe078146e7045ff` ahora sí entran por `execute_indirect` y que los FPS nocturnos suban de `13–18 FPS` hacia **`26–30 FPS base` (`52–60 FPS` con XeSS-FG)**.

---

### Confirmación
¿Apruebas este plan para ejecutar las Fases 1, 2 y 3 de inmediato?
