//! Ajustes recomendados para este PC: lo que los reportes de jugadores y
//! los perfiles low-VRAM de VICE-CORE dicen que funciona mejor en una
//! tarjeta de su clase y memoria, ofrecidos y nunca aplicados sin preguntar.
//!
//! [`propose`] es la tabla como función: este PC (`larp_gpu::hwinfo`) a
//! líneas `clave = valor`, cada una con su motivo, y a consejos sobre lo
//! que la capa no ajusta por sí misma (el heap de shaders del driver, el
//! bloque texheap, efectos sin clave propia). [`changes`] deja las líneas
//! que difieren de lo puesto ahora. El menú las muestra (actual, propuesto,
//! motivo) y las aplica solo con el sí del jugador; el cursor arranca en
//! «Ahora no». Una línea solo nombra una opción del menú F10 o una clave
//! de la capa (`preload_threads`); los perfiles `6g`/`8g`/`high` se
//! proponen tal cual están definidos, sin tocarlos.

use std::path::Path;
use std::sync::OnceLock;

use larp_game::settings::Page;
use larp_gpu::hwinfo::{Hardware, Os, Vendor};
use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, RIGHT, UP};
use super::{State, extra, file};

/// La clase de la tarjeta, por su nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Rtx20,
    Rtx30,
    Rtx40,
    Rtx50,
    /// Una NVIDIA sin ray tracing (GTX): las builds de release no arrancan en ella.
    NvidiaOld,
    /// Radeon RX 6000.
    Rdna2,
    /// Radeon RX 7000.
    Rdna3,
    /// Radeon RX 9000.
    Rdna4,
    /// Una Radeon anterior a la RX 6000 (sin ray tracing) o integrada.
    AmdOther,
    /// Arc serie B.
    ArcB,
    /// Arc serie A: le falta una función D3D12 que la capa necesita.
    ArcA,
    IntelOther,
    Unknown,
}

/// La memoria propia de la tarjeta, como la agrupa la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// Menos de 6 GB.
    Small,
    Gb6,
    Gb8,
    /// 10 a 12 GB.
    Gb12,
    /// 16 GB y más.
    Gb16,
}

pub fn family(hw: &Hardware) -> Family {
    let name = hw.gpu.to_ascii_uppercase();
    // Los dígitos tras `tag`, como número ("RX 6700 XT" -> 6700).
    let number_after = |tag: &str| -> Option<u32> {
        let rest = &name[name.find(tag)? + tag.len()..];
        let digits: String = rest
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    };
    match hw.vendor {
        Vendor::Nvidia => {
            let ada = name
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w == "ADA");
            match number_after("RTX") {
                _ if ada => Family::Rtx40,
                Some(n) if (5000..6000).contains(&n) && !name.contains("QUADRO") => Family::Rtx50,
                Some(n) if (4000..5000).contains(&n) && !name.contains("QUADRO") => Family::Rtx40,
                Some(n) if (3000..4000).contains(&n) => Family::Rtx30,
                Some(n) if (2000..3000).contains(&n) => Family::Rtx20,
                // RTX A2000 y similares, Quadro RTX, Titan RTX: como las toma
                // el frame generation propio (`larp_gpu::mfg`).
                _ if name.contains("RTX") => Family::Rtx30,
                _ => Family::NvidiaOld,
            }
        }
        Vendor::Amd => match number_after("RX") {
            Some(n) if n >= 9000 => Family::Rdna4,
            Some(n) if n >= 7000 => Family::Rdna3,
            Some(n) if n >= 6000 => Family::Rdna2,
            _ => Family::AmdOther,
        },
        Vendor::Intel => match name.find("ARC").map(|i| &name[i..]) {
            Some(arc)
                if arc.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
                    w.len() >= 4 && w.starts_with('B') && w[1..].chars().all(|c| c.is_ascii_digit())
                }) =>
            {
                Family::ArcB
            }
            Some(arc)
                if arc.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
                    w.len() >= 4
                        && w.starts_with('A')
                        && w[1..4].chars().all(|c| c.is_ascii_digit())
                }) =>
            {
                Family::ArcA
            }
            _ => Family::IntelOther,
        },
        Vendor::Other => Family::Unknown,
    }
}

/// El tier de la memoria de una tarjeta en MiB. Los drivers reportan un
/// poco menos del tamaño nominal (una de 8 GB como 8031), así que cada
/// límite va bien por debajo.
pub const fn tier(vram_mb: u64) -> Tier {
    match vram_mb {
        0..5500 => Tier::Small,
        5500..7000 => Tier::Gb6,
        7000..9000 => Tier::Gb8,
        9000..13500 => Tier::Gb12,
        _ => Tier::Gb16,
    }
}

/// El presupuesto de streaming que la capa toma si no hay ninguno puesto:
/// un tercio de la memoria de la tarjeta (`larp_gpu::pager`), en MiB.
pub const fn auto_stream_mb(vram_mb: u64) -> u64 {
    vram_mb / 3
}

/// Dónde se guarda la clave de una línea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `settings.ini`, una opción de `super::defs()`.
    Settings,
    /// El archivo propio del menú (`menu_style.ini`): la consola, los
    /// presupuestos y el perfil `low_vram`.
    Menu,
    /// Una clave de la capa en `settings.ini` (`super::LAYER_KEYS`, hoy
    /// solo `preload_threads`): se lee al arrancar, no es fila del menú.
    Layer,
}

/// Cuándo aplica una línea, según lo puesto ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// Siempre que el valor difiera.
    Always,
    /// Solo mientras haya puesto un número mayor que este (MiB o FPS).
    Above(u64),
    /// Como `Above`, y también sin nada puesto (`default`): para el cap,
    /// cuyo valor del título no se conoce desde el archivo.
    AboveOrDefault(u64),
    /// Solo mientras esté puesto este valor.
    Is(&'static str),
    /// Solo mientras no esté puesto este valor.
    Not(&'static str),
}

/// Un `clave = valor` recomendado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub place: Place,
    pub key: &'static str,
    pub value: &'static str,
    pub guard: Guard,
    /// Su motivo, tal como se muestra.
    pub why: &'static str,
    /// De dónde sale y cuántos reportes independientes lo respaldan.
    pub evidence: &'static str,
}

/// Lo que la capa no ajusta por sí misma: se dice, nunca se hace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Advice {
    /// El heap de shaders de NVIDIA está en el default del driver: `larp nv-profile --mb`.
    Heap(u32),
    /// El bloque texheap de VICE-CORE se conserva: su tamaño por defecto
    /// según el perfil, y `LARP_TEXHEAP_MB` solo con A/B.
    Texheap(u32),
    /// Vignette, grain y flares en off: opción a probar, sin clave propia
    /// en el título y sin imponerla por defecto sin A/B.
    PostEffectsOff,
    /// Las herramientas de multi frame generation las instala el jugador.
    ThirdPartyFrameGeneration,
    /// OptiScaler en Radeon: cuelgues conocidos.
    OptiScalerOnAmd,
    /// Radeon: menús que se cierran solos.
    AmdMenus,
    ArcA,
    ArcB,
    /// Sin ray tracing: las builds de release no arrancan.
    NoRayTracing,
    /// Se eligió la gráfica del procesador en vez de la tarjeta.
    Integrated,
    /// 16 GB de memoria o menos.
    LowMemory,
    /// Ocho procesadores lógicos o menos.
    FewThreads,
    /// Sin reportes de una Steam Deck.
    SteamDeck,
    /// El launcher fija la consola: arrancar el otro launcher.
    Launcher(&'static str),
}

impl Advice {
    pub fn text(&self) -> String {
        match self {
            Advice::Heap(mb) => format!(
                "El heap de shaders de NVIDIA está en el default del driver (causa conocida de cierres 0x887A0005). Súbelo una vez, como Administrador: larp.exe nv-profile --mb {mb} (o la pestaña de memoria del menú F10)."
            ),
            Advice::Texheap(mb) => format!(
                "Texheap se conserva como está: el bloque de texturas por defecto para este perfil es {mb} MiB. LARP_TEXHEAP_MB (8 a 64) solo si mides fragmentación, con A/B de p99; el recomendador no lo toca."
            ),
            Advice::PostEffectsOff => "Opción a probar, no un default: vignette, grain y lens flares en off pueden dar aire en escenas cargadas, pero el título no expone esas claves aquí y sin A/B de p99 no se imponen. Si los apagas por tu cuenta, compara la misma escena.".to_owned(),
            Advice::ThirdPartyFrameGeneration => "Las RTX 20 y 30 no tienen frame generation DLSS propio. MFG Unlocker, OptiScaler y Lossless Scaling son herramientas que instalas tú; larp no las trae ni las configura.".to_owned(),
            Advice::OptiScalerOnAmd => "OptiScaler en Radeon tiene cuelgues conocidos; no se recomienda aquí.".to_owned(),
            Advice::AmdMenus => "Si el menú de pausa, el mapa o el teléfono se cierran solos, deja el límite de VRAM en default y el presupuesto de streaming en 3000.".to_owned(),
            Advice::ArcA => "Las Intel Arc serie A carecen de una función D3D12 que larp necesita y no pueden arrancar el juego.".to_owned(),
            Advice::ArcB => "Intel Arc serie B solo tiene soporte en la build de prueba de Arc; aún no hay reportes de jugadores, así que estos valores son los de una tarjeta de esta memoria.".to_owned(),
            Advice::NoRayTracing => "No se encontró una tarjeta con ray tracing: las builds de release no arrancan sin él.".to_owned(),
            Advice::Integrated => "No se encontró una tarjeta gráfica soportada. En un portátil, pon larp.exe en Alto rendimiento en Configuración de Windows > Sistema > Pantalla > Gráficos para que corra en la tarjeta dedicada.".to_owned(),
            Advice::LowMemory => "Con 16 GB de RAM o menos, el streaming compite con el sistema: cierra lo demás y espera tirones al cargar zonas nuevas; preload_threads en low ayuda al compilar.".to_owned(),
            Advice::FewThreads => "El juego está limitado por el procesador: con 8 hilos o menos espera de 15 a 25 FPS con cualquier ajuste gráfico; un cap de 15, 20 o 25 (en el menú) da un ritmo más estable que uno que nunca se alcanza.".to_owned(),
            Advice::SteamDeck => "Aún no hay reportes de jugadores en Steam Deck, así que no se recomiendan ajustes para ella.".to_owned(),
            Advice::Launcher(cmd) => format!("El launcher eligió la consola por línea de comandos. Para usar la recomendada, arranca el juego con {cmd}."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub family: Family,
    pub tier: Tier,
    pub lines: Vec<Line>,
    pub advice: Vec<Advice>,
}

const fn line(
    place: Place,
    key: &'static str,
    value: &'static str,
    guard: Guard,
    why: &'static str,
    evidence: &'static str,
) -> Line {
    Line {
        place,
        key,
        value,
        guard,
        why,
        evidence,
    }
}

/// La tabla: este PC a sus ajustes recomendados. `heap` es el heap de
/// shaders de NVIDIA tal como se leyó (`None`: no se leyó; `Some(None)`:
/// el default del driver).
///
/// Pura: el mismo PC da las mismas líneas, y nada se lee ni se cambia.
/// Propone, nunca impone: aplicar es cosa del menú, con el sí del jugador.
pub fn propose(hw: &Hardware, heap: Option<Option<u32>>) -> Proposal {
    use Guard::{Above, AboveOrDefault, Always, Is, Not};
    use Place::{Layer, Menu, Settings};
    let (family, tier) = (family(hw), tier(hw.vram_mb));
    let mut lines = Vec::new();
    let mut advice = Vec::new();
    // Las tarjetas en las que las builds de release no corren reciben
    // consejo, y ningún ajuste.
    let unsupported = match family {
        Family::NvidiaOld | Family::AmdOther if hw.os != Os::SteamDeck => {
            advice.push(if hw.vram_mb < 3000 {
                Advice::Integrated
            } else {
                Advice::NoRayTracing
            });
            true
        }
        Family::ArcA => {
            advice.push(Advice::ArcA);
            true
        }
        Family::IntelOther | Family::Unknown => {
            advice.push(Advice::Integrated);
            true
        }
        _ => false,
    };
    if hw.os == Os::SteamDeck {
        advice.push(Advice::SteamDeck);
    }
    if !unsupported && hw.os != Os::SteamDeck {
        if family == Family::ArcB {
            advice.push(Advice::ArcB);
        }
        // El perfil low-VRAM de VICE-CORE, intacto: se propone el que
        // corresponde a la memoria de la tarjeta. En 10-12 GB no se propone
        // ninguno: el default (sin perfil) ya deja el presupuesto en auto,
        // y `high` quitaría el tope de tarjeta sin necesidad.
        match tier {
            Tier::Small | Tier::Gb6 => lines.push(line(
                Menu,
                "low_vram",
                "6g",
                Always,
                "Perfil 6g: presupuesto de tarjeta y texheap pensados para 6 GB, con objetivo de 30 FPS.",
                "VICE-CORE: perfiles low_vram 6g/8g/10g/high; settings-by-spec: 3 reportes en tarjetas de 6 GB",
            )),
            Tier::Gb8 => lines.push(line(
                Menu,
                "low_vram",
                "8g",
                Always,
                "Perfil 8g: presupuesto de tarjeta y texheap pensados para 8 GB, con objetivo de 60 FPS.",
                "VICE-CORE: perfiles low_vram 6g/8g/10g/high; settings-by-spec: 10+ reportes en tarjetas de 8 GB",
            )),
            Tier::Gb16 => lines.push(line(
                Menu,
                "low_vram",
                "high",
                Always,
                "Perfil high: sin tope low-VRAM, para tarjetas de más de 8 GB con objetivo de 120 FPS.",
                "VICE-CORE: perfiles low_vram 6g/8g/10g/high",
            )),
            Tier::Gb12 => {}
        }
        // La consola: Series S renderiza a 1080p con pools más pequeños.
        if tier <= Tier::Gb12 {
            lines.push(line(
                Menu,
                "console",
                "series-s",
                Always,
                "Series S renderiza a 1080p con pools más pequeños: es lo que cabe en esta memoria.",
                match tier {
                    Tier::Gb12 => "settings-by-spec: 5 reportes en tarjetas de 10-12 GB (RTX 3080, 3080 Ti, 3060, RX 6700/6700 XT); 2 corren Series X a 1440p en una RTX 4070",
                    Tier::Gb8 => "settings-by-spec: 10+ reportes en tarjetas de 8 GB (Series X: 2 a 12 fps); docs/setup-and-quickstart.md",
                    _ => "docs/setup-and-quickstart.md; settings-by-spec: 3 reportes en tarjetas de 6 GB",
                },
            ));
        }
        // El tamaño de salida: 4K abajo en tarjetas pequeñas, 1440p donde
        // la tarjeta y la pantalla lo aguantan.
        let wide = hw
            .display
            .is_some_and(|d| d.height >= 1440 && d.width * 9 == d.height * 16);
        if tier <= Tier::Gb8 {
            lines.push(line(Settings, "resolution", "1920x1080", Is("3840x2160"), "4K en esta memoria deja el frame rate por el suelo; 1080p con reescalado se ve mejor de lo que rinde.", "settings-by-spec: Series X a 4K en tarjetas de 8-12 GB da 2 a 12 fps (4 reportes)"));
        } else if wide {
            let guard = if tier >= Tier::Gb16 && hw.display.is_some_and(|d| d.height >= 2160) {
                Not("3840x2160")
            } else {
                Always
            };
            lines.push(line(Settings, "resolution", "2560x1440", guard, "1440p es el punto dulce de esta tarjeta en esta pantalla; 4K cuesta más de lo que aporta.", "settings-by-spec: 7 reportes (RTX 3080, 4070, 4070 Super, 4070 Ti, 4070 Ti Super, RX 6700, RX 9060 XT 16 GB)"));
        }
        // El modo del reescalador: apenas mueve el frame rate (el límite es
        // el procesador), así que sigue a la memoria de la tarjeta.
        match tier {
            Tier::Gb8 => lines.push(line(Settings, "upscaler_mode", "balanced", Always, "Balanced rinde el presupuesto de 8 GB sin que la imagen se resienta.", "settings-by-spec: preset fijado de RTX 4060 con 6 confirmaciones, 4 reportes más en RTX 3060 Ti/3070")),
            Tier::Gb12 | Tier::Gb16 => lines.push(line(Settings, "upscaler_mode", "quality", Always, "Quality: hay memoria para renderizar más cerca de la salida.", "settings-by-spec: 8 reportes (RTX 3080, familia 4070, 4090, RX 6700/6700 XT); 4 reportes de que el modo no cambia el frame rate")),
            _ => {}
        }
        // Detalle de texturas: memoria en la tarjeta.
        match tier {
            Tier::Small | Tier::Gb6 => lines.push(line(
                Settings,
                "texture_detail",
                "2 levels down",
                Always,
                "Dos niveles menos de textura: lo que cabe en 6 GB sin desalojos constantes.",
                "docs/setup-and-quickstart.md; settings-by-spec: 2 reportes (confianza baja)",
            )),
            Tier::Gb8 => lines.push(line(
                Settings,
                "texture_detail",
                "1 level down",
                Always,
                "Un nivel menos de textura: el equilibrio de 8 GB entre nitidez y desalojos.",
                "settings-by-spec: preset fijado de RTX 4060 con 6 confirmaciones, 3 reportes más",
            )),
            _ => {}
        }
        // Mejoras de textura por frame: guía, no dogma. Más mejoras por
        // frame = menos pop-in al girar o conducir rápido, a cambio de
        // tirones cuando el streamer sube muchas de golpe; menos = frame
        // más estable y texturas que tardan en afinar. El governor ya baja
        // este valor bajo presión de memoria; esto es el punto de partida.
        let upgrades = match tier {
            Tier::Small | Tier::Gb6 => "2",
            Tier::Gb8 => "5",
            Tier::Gb12 | Tier::Gb16 => "10",
        };
        lines.push(line(
            Settings,
            "texture_upgrades_a_frame",
            upgrades,
            Always,
            "Mejoras de textura por frame: súbelo si ves pop-in al girar, bájalo si el p99 empeora al entrar en zonas nuevas. El governor lo reduce solo bajo presión.",
            "VICE-CORE: governor escribe 10/5/2/1 según presión; guía del recomendador, pendiente de A/B por tier",
        ));
        // El cap de FPS: solo se propone bajarlo donde el PC no sostiene
        // 30 (o, con 8 GB y poca RAM/hilos, 60). Los caps bajos 15/20/25
        // existen en el menú junto a 120/240; aquí se propone el escalón
        // que este PC sí puede mantener, y solo si el actual es mayor o
        // no hay ninguno puesto.
        let cap = match tier {
            Tier::Small => Some(("20", 20)),
            Tier::Gb6 => Some(("25", 25)),
            Tier::Gb8 if (1..=16).contains(&hw.ram_gb) || (1..=8).contains(&hw.threads) => {
                Some(("30", 30))
            }
            _ => None,
        };
        if let Some((value, fps)) = cap {
            lines.push(line(
                Settings,
                "frame_rate",
                value,
                AboveOrDefault(fps),
                "Un cap que el PC sí mantiene da un ritmo estable y deja aire al streaming; uno inalcanzable solo añade oscilación.",
                "VICE-CORE: caps 15/20/25 junto a 120/240; settings-by-spec: 15-25 fps con pocos hilos",
            ));
        }
        // Frame generation, el integrado, donde la tasa base lo aguanta.
        if tier >= Tier::Gb12
            && matches!(
                family,
                Family::Rtx40 | Family::Rtx50 | Family::Rdna2 | Family::Rdna3 | Family::Rdna4
            )
        {
            lines.push(line(Settings, "frame_generation", "2x", Is("default"), "Frame generation 2x: la tasa base de esta tarjeta lo aguanta.", "settings-by-spec: 6 reportes (RTX 4070, 4070 Super, 4070 Ti Super, 4090, RX 6700, RX 9070 XT); en 8 GB 2 reportes de tasa base menor, por eso ahí no"));
        }
        // Los presupuestos: nunca por encima de lo que la tarjeta tiene.
        if tier <= Tier::Gb8 {
            lines.push(line(Menu, "stream_budget", "default", Always, "El presupuesto de streaming de la capa (un tercio de la tarjeta): por encima acaba en desalojos y desplome del frame rate.", "hallazgos de larp (presupuesto sobre la parte de la tarjeta: desalojo y desplome; bajo el pool del título: streaming hambriento, #4320); valores settings-by-spec de 2000 a 4500 en desacuerdo"));
        } else {
            lines.push(line(Menu, "stream_budget", "default", Above(hw.vram_mb / 2), "Un presupuesto de streaming cerca de la memoria de la tarjeta acaba en desalojos; el de la capa no.", "hallazgos de larp: presupuesto cerca de la memoria de la tarjeta acaba en desalojo"));
        }
        if hw.vram_mb > 0 {
            lines.push(line(
                Menu,
                "card_budget",
                "default",
                Above(hw.vram_mb),
                "Un límite de VRAM por encima de la memoria de la tarjeta no limita nada.",
                "un límite sobre la memoria de la tarjeta no limita nada; notas de la v1.3.0 (AMD)",
            ));
        }
        if family == Family::Rdna4 {
            lines.push(line(Settings, "global_illumination_quality", "high", Is("ultra"), "En RX 9000, la iluminación global en ultra deja artefactos triangulares en los coches; high no.", "notas de la v1.3.0: artefactos triangulares en coches en ultra en la RX 9070 XT"));
        }
        // preload_threads de VICE-CORE se conserva como clave de la capa:
        // con poca RAM se propone `low` (compila más lento, con menos
        // memoria y commit); con RAM de sobra el default ya decide bien.
        if (1..=16).contains(&hw.ram_gb) {
            lines.push(line(
                Layer,
                "preload_threads",
                "low",
                Always,
                "Con 16 GB de RAM, compilar pipelines con menos hilos tarda más al principio pero no se come la memoria del streaming.",
                "VICE-CORE: preload_threads low/medium/high/max o número; LARP_PRELOAD_THREADS manda sobre él",
            ));
        }
        // Consejo: lo que la capa no ajusta.
        if hw.vendor == Vendor::Nvidia && heap.is_some_and(|h| h.is_none_or(|mb| mb < 1024)) {
            advice.push(Advice::Heap(if hw.vram_mb < 11000 { 1024 } else { 2048 }));
        }
        if tier <= Tier::Gb8 {
            advice.push(Advice::Texheap(if tier <= Tier::Gb6 { 16 } else { 24 }));
            advice.push(Advice::PostEffectsOff);
        }
        if matches!(family, Family::Rtx20 | Family::Rtx30) {
            advice.push(Advice::ThirdPartyFrameGeneration);
        }
        if hw.vendor == Vendor::Amd {
            advice.push(Advice::OptiScalerOnAmd);
            if tier >= Tier::Gb12 {
                advice.push(Advice::AmdMenus);
            }
        }
    }
    if (1..=16).contains(&hw.ram_gb) {
        advice.push(Advice::LowMemory);
    }
    if (1..=8).contains(&hw.threads) {
        advice.push(Advice::FewThreads);
    }
    Proposal {
        family,
        tier,
        lines,
        advice,
    }
}

/// Una línea que difiere de lo puesto ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub line: Line,
    /// Lo puesto ahora, tal como está en el archivo (`default` si nada).
    pub from: String,
    /// Qué fija la opción en otro sitio (una variable, la línea de
    /// comandos), si algo: se muestra, no se cambia.
    pub fixed: Option<String>,
}

/// Las líneas de `p` que cambiarían algo, dado el valor actual de cada
/// clave (`default` cuando no hay ninguno).
pub fn changes(p: &Proposal, current: &dyn Fn(Place, &str) -> String) -> Vec<Change> {
    p.lines
        .iter()
        .filter_map(|&line| {
            let from = current(line.place, line.key);
            let from = if from.trim().is_empty() {
                "default".to_owned()
            } else {
                from.trim().to_owned()
            };
            let applies = match line.guard {
                Guard::Always => true,
                Guard::Above(n) => from.parse::<u64>().is_ok_and(|now| now > n),
                Guard::AboveOrDefault(n) => {
                    from.eq_ignore_ascii_case("default")
                        || from.parse::<u64>().is_ok_and(|now| now > n)
                }
                Guard::Is(v) => from.eq_ignore_ascii_case(v),
                Guard::Not(v) => !from.eq_ignore_ascii_case(v),
            };
            (applies && !from.eq_ignore_ascii_case(line.value)).then_some(Change {
                line,
                from,
                fixed: None,
            })
        })
        .collect()
}

/// Este PC en una línea: "GeForce RTX 3070, 8 GB · 16 GB RAM · 12 hilos · Windows 11 · 1920x1080 60 Hz".
pub fn hardware_line(hw: &Hardware) -> String {
    let mut parts = Vec::new();
    let gpu = if hw.gpu.is_empty() {
        "?"
    } else {
        hw.gpu.as_str()
    };
    parts.push(if hw.vram_mb > 0 {
        format!("{gpu}, {} GB", (hw.vram_mb + 512) >> 10)
    } else {
        gpu.to_owned()
    });
    if hw.ram_gb > 0 {
        parts.push(format!("{} GB RAM", hw.ram_gb));
    }
    if hw.threads > 0 {
        parts.push(format!("{} hilos", hw.threads));
    }
    parts.push(hw.os.name().to_owned());
    if let Some(d) = hw.display {
        let mut s = format!("{}x{}", d.width, d.height);
        if d.refresh_hz > 0 {
            s.push_str(&format!(" {} Hz", d.refresh_hz));
        }
        if d.hdr {
            s.push_str(" HDR");
        }
        parts.push(s);
    }
    parts.join(" · ")
}

/// Este PC, leído una vez.
pub fn hardware() -> &'static Hardware {
    static HW: OnceLock<Hardware> = OnceLock::new();
    HW.get_or_init(larp_gpu::hwinfo::detect)
}

// ------------------------------------------------------------- los archivos

/// La clave del archivo del menú que recuerda la pregunta del primer
/// arranque: `ask` (se pregunta al arrancar hasta responder), `done` o `never`.
pub(super) const PROMPT_KEY: &str = "recommend_prompt";

/// Lo que `settings.ini` en `settings` y el archivo del menú a su lado
/// tienen ahora para una clave (sin el título corriendo).
pub fn current_in_files(settings: &Path) -> impl Fn(Place, &str) -> String {
    let text = super::read_text(settings).unwrap_or_default();
    let file = file::File::parse(&text);
    let kept: std::collections::BTreeMap<String, String> = file
        .entries()
        .map(|e| (e.key.to_owned(), e.value.to_owned()))
        .collect();
    let menu = super::menu_values(settings);
    move |place, key| match place {
        Place::Settings | Place::Layer => kept.get(key).cloned().unwrap_or_default(),
        // Sin elección en el menú, el arranque toma Series X.
        Place::Menu if key == "console" => menu
            .get(key)
            .cloned()
            .unwrap_or_else(|| "series-x".to_owned()),
        Place::Menu => menu.get(key).cloned().unwrap_or_default(),
    }
}

/// Escribe `changes` en `settings.ini` en `settings` y en el archivo del
/// menú a su lado, conservando las demás líneas (incluidas las claves de
/// la capa que no se proponen, como `pipeline_cache_dir`), y anota que el
/// primer arranque no necesita preguntar. El número escrito. Solo se llama
/// con el sí del jugador.
pub fn apply_to_files(settings: &Path, changes: &[Change]) -> std::io::Result<usize> {
    let text = match super::read_text(settings) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => file::default_text(),
        Err(e) => return Err(e),
    };
    let mut file = file::File::parse(&text);
    let mut menu = super::menu_values(settings);
    let mut n = 0;
    for c in changes.iter().filter(|c| c.fixed.is_none()) {
        match c.line.place {
            Place::Settings => {
                let Some(def) = super::defs().iter().find(|s| s.key == c.line.key) else {
                    continue;
                };
                file.set(def.key, c.line.value, def.page);
            }
            // La clave ya está en el archivo por defecto ([layer]); si
            // falta, `set` la añade y `layer_value` la lee en cualquier sección.
            Place::Layer => file.set(c.line.key, c.line.value, Page::Picture),
            Place::Menu if c.line.value == "default" => {
                menu.remove(c.line.key);
            }
            Place::Menu => {
                menu.insert(c.line.key.to_owned(), c.line.value.to_owned());
            }
        }
        n += 1;
    }
    menu.insert(PROMPT_KEY.to_owned(), "done".to_owned());
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir)?;
    }
    super::save(settings, &file.text())?;
    let text: String = menu.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
    super::save(&super::menu_path(settings), &text)?;
    Ok(n)
}

// ---------------------------------------------------------------- el menú

/// La pregunta en pantalla: qué cambiaría, y los botones.
pub(super) struct Review {
    /// La pregunta del primer arranque (tiene «No preguntar más», y cierra el menú).
    first: bool,
    changes: Vec<Change>,
    /// Las líneas entre el título y los botones.
    body: Vec<(u16, String, Tone)>,
    top: usize,
    button: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Button {
    Apply,
    NotNow,
    Never,
    Close,
}

impl Review {
    fn buttons(&self) -> &'static [Button] {
        match (self.changes.iter().any(|c| c.fixed.is_none()), self.first) {
            (true, true) => &[Button::Apply, Button::NotNow, Button::Never],
            (true, false) => &[Button::Apply, Button::NotNow],
            (false, _) => &[Button::Close],
        }
    }
}

const COLUMNS: u16 = 76;
/// Líneas del cuerpo mostradas a la vez.
const BODY: usize = 16;

fn label(c: &Change) -> String {
    match (c.line.place, c.line.key) {
        (Place::Menu, "console") => "Consola".to_owned(),
        (Place::Menu, "low_vram") => "Perfil low-VRAM".to_owned(),
        (Place::Menu, "stream_budget") => "Presupuesto de streaming".to_owned(),
        (Place::Menu, "card_budget") => "Límite de VRAM".to_owned(),
        (Place::Menu, key) => key.to_owned(),
        (Place::Layer, key) => key.to_owned(),
        (Place::Settings, key) => super::defs()
            .iter()
            .find(|s| s.key == key)
            .map_or(key, menu::setting_label)
            .to_owned(),
    }
}

/// Un valor tal como lo muestran las filas del menú.
fn shown(place: Place, key: &str, value: &str) -> String {
    match place {
        Place::Menu => match value {
            "series-s" => "Xbox Series S".to_owned(),
            "series-x" => "Xbox Series X".to_owned(),
            "default" | "" => "default".to_owned(),
            "6g" => "6 GB (60 FPS objetivo)".to_owned(),
            "8g" => "8 GB (60 FPS objetivo)".to_owned(),
            "10g" => "10 GB (60 FPS objetivo)".to_owned(),
            "high" => "+10 GB (sin límite de perfil)".to_owned(),
            mb => format!("{mb} MB"),
        },
        Place::Layer => value.to_owned(),
        Place::Settings if value == "default" => "default".to_owned(),
        Place::Settings => super::defs().iter().find(|s| s.key == key).map_or_else(
            || value.to_owned(),
            |def| super::display_choice(def.target, value),
        ),
    }
}

/// Lo que el menú corriendo tiene ahora para una clave.
fn current_in(s: &State, place: Place, key: &str) -> String {
    match place {
        Place::Settings => s
            .opts
            .iter()
            .find(|o| o.def.key == key)
            .and_then(|o| o.wanted.map(|i| o.def.choices[i].text.to_owned()))
            .unwrap_or_default(),
        Place::Layer => s
            .file
            .entries()
            .find(|e| e.key == key)
            .map(|e| e.value.to_owned())
            .unwrap_or_default(),
        Place::Menu if key == "console" => if menu::series_s(s) {
            "series-s"
        } else {
            "series-x"
        }
        .to_owned(),
        Place::Menu => menu::value(s, key).unwrap_or_default(),
    }
}

/// Qué fija la opción de un cambio en otro sitio, si algo.
fn fixed_by(s: &State, c: &Change) -> Option<String> {
    match (c.line.place, c.line.key) {
        (Place::Settings, key) => {
            let o = s.opts.iter().find(|o| o.def.key == key)?;
            o.env.as_ref().and(o.def.env).map(str::to_owned)
        }
        (Place::Layer, "preload_threads") => ["LARP_PRELOAD_THREADS", "LARP_PRELOAD_CPU"]
            .into_iter()
            .find(|var| std::env::var_os(var).is_some_and(|v| !v.is_empty()))
            .map(str::to_owned),
        (Place::Layer, _) => None,
        (Place::Menu, "console") => menu::console_fixed().then(|| "--console".to_owned()),
        (Place::Menu, key) => {
            let i = extra::start(key)?;
            extra::fixed(i).then(|| extra::STARTS[i].first.unwrap_or_default().to_owned())
        }
    }
}

/// La revisión de `p` contra lo que el menú tiene ahora.
fn review(s: &State, hw: &Hardware, p: &Proposal, first: bool) -> Review {
    let mut list = changes(p, &|place: Place, key: &str| current_in(s, place, key));
    let mut advice = p.advice.clone();
    for c in &mut list {
        c.fixed = fixed_by(s, c);
        // Los launchers nombran la consola por línea de comandos: el otro launcher es el camino.
        if c.fixed.is_some() && c.line.key == "console" {
            advice.push(Advice::Launcher(if c.line.value == "series-s" {
                "series-s.cmd"
            } else {
                "series-x.cmd"
            }));
        }
    }
    let width = (COLUMNS - 4) as usize;
    let mut body: Vec<(u16, String, Tone)> = Vec::new();
    for line in menu::wrap(&hardware_line(hw), width) {
        body.push((1, line, Tone::Dim));
    }
    body.push((1, String::new(), Tone::Dim));
    if list.is_empty() {
        body.push((
            1,
            "Nada que cambiar: lo puesto ya es lo recomendado para este PC.".to_owned(),
            Tone::Text,
        ));
    }
    for c in &list {
        let (from, to) = (
            shown(c.line.place, c.line.key, &c.from),
            shown(c.line.place, c.line.key, c.line.value),
        );
        body.push((
            1,
            format!("{}:  {from}  ->  {to}", label(c)),
            if c.fixed.is_some() {
                Tone::Fixed
            } else {
                Tone::Value
            },
        ));
        if let Some(by) = &c.fixed {
            body.push((
                3,
                format!("Fijado por {by}: se muestra, no se cambia."),
                Tone::Fixed,
            ));
        }
        for line in menu::wrap(c.line.why, width - 2) {
            body.push((3, line, Tone::Text));
        }
    }
    if !advice.is_empty() {
        body.push((1, String::new(), Tone::Dim));
        body.push((1, "Consejos (larp no cambia esto):".to_owned(), Tone::Later));
        for a in &advice {
            for (i, line) in menu::wrap(&a.text(), width - 2).into_iter().enumerate() {
                body.push((
                    if i == 0 { 1 } else { 3 },
                    if i == 0 { format!("- {line}") } else { line },
                    Tone::Text,
                ));
            }
        }
    }
    let mut r = Review {
        first,
        changes: list,
        body,
        top: 0,
        button: 0,
    };
    // El cursor arranca en el botón que no cambia nada.
    r.button = r
        .buttons()
        .iter()
        .position(|&b| b != Button::Apply)
        .unwrap_or(0);
    r
}

/// Abre la revisión sobre el menú. Para la pregunta del primer arranque
/// (`first`) no se abre nada, y la pregunta queda zanjada, cuando nada
/// cambiaría.
pub(super) fn open(s: &mut State, first: bool) -> bool {
    let hw = hardware();
    let p = propose(hw, extra::heap());
    let r = review(s, hw, &p, first);
    println!("settings       recomendado para {}:", hardware_line(hw));
    for c in &r.changes {
        println!(
            "settings         {} = {} (ahora {}){}",
            c.line.key,
            c.line.value,
            c.from,
            c.fixed
                .as_ref()
                .map_or_else(String::new, |by| format!(", fijado por {by}"))
        );
    }
    if first && !r.changes.iter().any(|c| c.fixed.is_none()) {
        menu::set_value(s, PROMPT_KEY, Some("done"));
        return false;
    }
    s.menu.review = Some(r);
    true
}

/// Aplica los cambios de la revisión, como lo harían las filas del menú.
/// El número aplicado. Solo con el sí del jugador.
fn apply(s: &mut State, list: &[Change]) -> usize {
    let mut n = 0;
    for c in list.iter().filter(|c| c.fixed.is_none()) {
        match (c.line.place, c.line.key) {
            (Place::Settings, key) => {
                let Some(o) = s.opts.iter().position(|o| o.def.key == key) else {
                    continue;
                };
                let Some(pick) = super::parse(s.opts[o].def, c.line.value) else {
                    continue;
                };
                menu::change(s, o, pick);
            }
            (Place::Layer, key) => {
                s.file.set(key, c.line.value, Page::Picture);
                if let Err(e) = super::save(&s.path, &s.file.text()) {
                    println!("settings       menu: {key} no escrito ({e})");
                    continue;
                }
                println!(
                    "settings       menu: {key} al próximo arranque -> {}",
                    c.line.value
                );
            }
            (Place::Menu, "console") => {
                if menu::series_s(s) != (c.line.value == "series-s") {
                    menu::switch_console(s);
                }
            }
            (Place::Menu, key) => {
                let Some(i) = extra::start(key) else { continue };
                let value = if c.line.value == "default" {
                    ""
                } else {
                    c.line.value
                };
                let Some(to) = extra::STARTS[i]
                    .values
                    .iter()
                    .position(|(v, _)| *v == value)
                else {
                    continue;
                };
                extra::set(s, i, to);
            }
        }
        n += 1;
    }
    n
}

/// La parte de una pulsación que toca a la revisión.
pub(super) fn act_on(s: &mut State, act: u32) {
    let Some(r) = s.menu.review.as_mut() else {
        return;
    };
    let buttons = r.buttons();
    let n = buttons.len();
    let chosen = if act & LEFT != 0 {
        r.button = (r.button + n - 1) % n;
        None
    } else if act & RIGHT != 0 {
        r.button = (r.button + 1) % n;
        None
    } else if act & UP != 0 {
        r.top = r.top.saturating_sub(1);
        None
    } else if act & DOWN != 0 {
        r.top = (r.top + 1).min(r.body.len().saturating_sub(BODY));
        None
    } else if act & CONFIRM != 0 {
        Some(buttons[r.button.min(n - 1)])
    } else if act & BACK != 0 {
        Some(Button::NotNow)
    } else {
        None
    };
    let Some(chosen) = chosen else { return };
    let Some(r) = s.menu.review.take() else {
        return;
    };
    match chosen {
        Button::Apply => {
            let n = apply(s, &r.changes);
            menu::set_value(s, PROMPT_KEY, Some("done"));
            println!("settings       ajustes recomendados: {n} aplicados con el sí del jugador");
            s.menu.note = Some(format!("Ajustes recomendados: {n} aplicados."));
            // El menú sigue abierto sobre lo cambiado.
        }
        Button::Never => {
            menu::set_value(s, PROMPT_KEY, Some("never"));
            println!("settings       ajustes recomendados: no preguntar más");
            menu::close(s);
        }
        // Se pregunta otra vez al próximo arranque, mientras la pregunta
        // del primero siga en pie.
        Button::NotNow | Button::Close => {
            if r.first {
                menu::close(s);
            }
        }
    }
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span {
        column,
        text: text.into(),
        tone,
    }
}

/// La revisión como panel, en cualquiera de los dos looks del menú.
pub(super) fn show(s: &State) {
    let Some(r) = s.menu.review.as_ref() else {
        return;
    };
    let mut rows = vec![Row {
        band: Band::Title,
        spans: vec![span(1, "Ajustes recomendados para este PC", Tone::Heading)],
    }];
    if r.first {
        rows.push(Row {
            band: Band::Plain,
            spans: vec![span(
                1,
                "¿Aplicar lo recomendado para tu hardware? Nada cambia sin tu sí.",
                Tone::Text,
            )],
        });
    }
    rows.push(Row {
        band: Band::Rule,
        spans: Vec::new(),
    });
    for i in 0..BODY.min(r.body.len().max(1)) {
        let spans = r
            .body
            .get(r.top + i)
            .map_or_else(Vec::new, |(c, text, tone)| {
                vec![span(*c, text.clone(), *tone)]
            });
        rows.push(Row {
            band: Band::Plain,
            spans,
        });
    }
    rows.push(Row {
        band: Band::Rule,
        spans: Vec::new(),
    });
    let mut spans = Vec::new();
    let mut column = 2;
    for (i, b) in r.buttons().iter().enumerate() {
        let name = match b {
            Button::Apply => "Aplicar",
            Button::NotNow if r.first => "Ahora no",
            Button::NotNow => "Cancelar",
            Button::Never => "No preguntar más",
            Button::Close => "Cerrar",
        };
        let text = if i == r.button {
            format!("[ {name} ]")
        } else {
            format!("  {name}  ")
        };
        let width = larp_core::i18n::display_width(&text) as u16;
        spans.push(span(
            column,
            text,
            if i == r.button {
                Tone::Heading
            } else {
                Tone::Dim
            },
        ));
        column += width + 2;
    }
    rows.push(Row {
        band: Band::Selected,
        spans,
    });
    rows.push(Row {
        band: Band::Plain,
        spans: vec![span(
            1,
            "Izq/Der elige · Arriba/Abajo desplaza · Enter confirma · Esc no cambia nada",
            Tone::Dim,
        )],
    });
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

/// El primer arranque de una instalación nueva (aún sin `settings.ini`,
/// `super::load` lo escribió): la pregunta se hace cuando el título
/// consulta su entrada, y en cada arranque después hasta responderla con
/// Aplicar o No preguntar más. Llamar tras [`super::load`].
pub fn offer() {
    let fresh = super::FRESH.swap(false, std::sync::atomic::Ordering::Relaxed);
    let mut guard = super::state();
    let Some(s) = guard.as_mut() else { return };
    match menu::value(s, PROMPT_KEY).as_deref() {
        Some("ask") => {}
        None if fresh => menu::set_value(s, PROMPT_KEY, Some("ask")),
        _ => return,
    }
    s.menu.prompt_due = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_gpu::hwinfo::Display;

    fn pc(gpu: &str, vendor: Vendor, vram_mb: u64) -> Hardware {
        Hardware {
            gpu: gpu.to_owned(),
            vendor,
            vram_mb,
            ram_gb: 32,
            threads: 16,
            os: Os::Windows11,
            display: Some(Display {
                width: 2560,
                height: 1440,
                refresh_hz: 144,
                hdr: false,
            }),
        }
    }

    fn value<'a>(p: &'a Proposal, key: &str) -> Option<&'a str> {
        p.lines.iter().find(|l| l.key == key).map(|l| l.value)
    }

    fn nothing_set(_: Place, key: &str) -> String {
        if key == "console" {
            "series-x".to_owned()
        } else {
            String::new()
        }
    }

    #[test]
    fn cards_are_told_by_their_names() {
        let f = |name: &str, v| family(&pc(name, v, 8192));
        assert_eq!(
            f("NVIDIA GeForce RTX 2070 SUPER", Vendor::Nvidia),
            Family::Rtx20
        );
        assert_eq!(
            f("NVIDIA GeForce RTX 3060 Ti", Vendor::Nvidia),
            Family::Rtx30
        );
        assert_eq!(
            f("NVIDIA GeForce RTX 4060 Laptop GPU", Vendor::Nvidia),
            Family::Rtx40
        );
        assert_eq!(
            f("NVIDIA GeForce RTX 5070 Ti", Vendor::Nvidia),
            Family::Rtx50
        );
        assert_eq!(
            f("NVIDIA RTX 2000 Ada Generation", Vendor::Nvidia),
            Family::Rtx40
        );
        assert_eq!(f("NVIDIA RTX A2000", Vendor::Nvidia), Family::Rtx30);
        assert_eq!(
            f("NVIDIA GeForce GTX 1660 SUPER", Vendor::Nvidia),
            Family::NvidiaOld
        );
        assert_eq!(f("AMD Radeon RX 6700 XT", Vendor::Amd), Family::Rdna2);
        assert_eq!(f("AMD Radeon RX 7800 XT", Vendor::Amd), Family::Rdna3);
        assert_eq!(f("AMD Radeon RX 9070 XT", Vendor::Amd), Family::Rdna4);
        assert_eq!(f("AMD Radeon RX 5700 XT", Vendor::Amd), Family::AmdOther);
        assert_eq!(f("AMD Radeon(TM) Graphics", Vendor::Amd), Family::AmdOther);
        assert_eq!(
            f("Intel(R) Arc(TM) B580 Graphics", Vendor::Intel),
            Family::ArcB
        );
        assert_eq!(
            f("Intel(R) Arc(TM) A770 Graphics", Vendor::Intel),
            Family::ArcA
        );
        assert_eq!(
            f("Intel(R) UHD Graphics 770", Vendor::Intel),
            Family::IntelOther
        );
    }

    /// La memoria que un driver reporta para una tarjeta de cada tamaño nominal.
    #[test]
    fn memory_tiers_take_what_drivers_report() {
        assert_eq!(tier(4096), Tier::Small);
        assert_eq!(tier(5980), Tier::Gb6);
        assert_eq!(tier(8031), Tier::Gb8);
        assert_eq!(tier(8192), Tier::Gb8);
        assert_eq!(tier(10053), Tier::Gb12);
        assert_eq!(tier(12282), Tier::Gb12);
        assert_eq!(tier(16200), Tier::Gb16);
        assert_eq!(tier(24576), Tier::Gb16);
    }

    /// El ejemplo de la fase: 16 GB de RAM y 8 GB de VRAM. Perfil 8g
    /// intacto, Series S, balanced, texturas un nivel abajo, 5 mejoras por
    /// frame, cap 30, preload_threads low, y vignette/grain/flares solo
    /// como consejo (ninguna línea los apaga).
    #[test]
    fn the_16_gb_ram_8_gb_vram_example() {
        let mut hw = pc("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8192);
        hw.ram_gb = 16;
        hw.threads = 12;
        hw.display = Some(Display {
            width: 1920,
            height: 1080,
            refresh_hz: 60,
            hdr: false,
        });
        let p = propose(&hw, Some(None));
        assert_eq!(p.tier, Tier::Gb8);
        assert_eq!(value(&p, "low_vram"), Some("8g"));
        assert_eq!(value(&p, "console"), Some("series-s"));
        assert_eq!(value(&p, "upscaler_mode"), Some("balanced"));
        assert_eq!(value(&p, "texture_detail"), Some("1 level down"));
        assert_eq!(value(&p, "texture_upgrades_a_frame"), Some("5"));
        assert_eq!(value(&p, "frame_rate"), Some("30"));
        assert_eq!(value(&p, "preload_threads"), Some("low"));
        assert_eq!(value(&p, "stream_budget"), Some("default"));
        assert_eq!(value(&p, "frame_generation"), None);
        assert!(p.advice.contains(&Advice::LowMemory));
        assert!(p.advice.contains(&Advice::Texheap(24)));
        assert!(p.advice.contains(&Advice::PostEffectsOff));
        assert!(p.advice.contains(&Advice::Heap(1024)));
        // Ninguna línea toca texheap ni apaga efectos sin clave propia.
        assert!(p.lines.iter().all(|l| !matches!(
            l.key,
            "texheap" | "LARP_TEXHEAP_MB" | "vignette" | "grain" | "lens_flares"
        )));
        // El cap solo baja: con 25 ya puesto no se propone subirlo a 30.
        let capped = changes(&p, &|_: Place, key: &str| {
            if key == "frame_rate" {
                "25".to_owned()
            } else {
                nothing_set(Place::Settings, key)
            }
        });
        assert!(
            capped.iter().all(|c| c.line.key != "frame_rate"),
            "{capped:?}"
        );
    }

    #[test]
    fn a_6_gb_card_gets_the_6g_profile_and_a_25_cap() {
        let p = propose(&pc("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6144), None);
        assert_eq!(value(&p, "low_vram"), Some("6g"));
        assert_eq!(value(&p, "console"), Some("series-s"));
        assert_eq!(value(&p, "texture_detail"), Some("2 levels down"));
        assert_eq!(value(&p, "texture_upgrades_a_frame"), Some("2"));
        assert_eq!(value(&p, "frame_rate"), Some("25"));
        assert_eq!(value(&p, "upscaler_mode"), None);
        assert_eq!(value(&p, "frame_generation"), None);
        assert!(p.advice.contains(&Advice::Texheap(16)));
        assert!(p.advice.contains(&Advice::PostEffectsOff));
    }

    #[test]
    fn a_12_gb_card_keeps_no_low_vram_profile_and_gets_quality() {
        let p = propose(&pc("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12282), None);
        assert_eq!(value(&p, "low_vram"), None);
        assert_eq!(value(&p, "console"), Some("series-s"));
        assert_eq!(value(&p, "upscaler_mode"), Some("quality"));
        assert_eq!(value(&p, "resolution"), Some("2560x1440"));
        assert_eq!(value(&p, "frame_generation"), Some("2x"));
        assert_eq!(value(&p, "texture_upgrades_a_frame"), Some("10"));
        assert_eq!(value(&p, "frame_rate"), None);
        assert_eq!(value(&p, "texture_detail"), None);
    }

    #[test]
    fn rtx_30_gets_no_frame_generation_but_the_advice() {
        let p = propose(&pc("NVIDIA GeForce RTX 3080", Vendor::Nvidia, 10053), None);
        assert_eq!(value(&p, "frame_generation"), None);
        assert!(p.advice.contains(&Advice::ThirdPartyFrameGeneration));
    }

    #[test]
    fn a_16_gb_card_gets_the_high_profile_and_no_post_effects_advice() {
        for (name, vendor) in [
            ("NVIDIA GeForce RTX 4070 Ti SUPER", Vendor::Nvidia),
            ("AMD Radeon RX 7800 XT", Vendor::Amd),
            ("AMD Radeon RX 9070 XT", Vendor::Amd),
        ] {
            let p = propose(&pc(name, vendor, 16200), None);
            assert_eq!(value(&p, "low_vram"), Some("high"), "{name}");
            assert_eq!(value(&p, "console"), None, "{name}");
            assert_eq!(value(&p, "upscaler_mode"), Some("quality"), "{name}");
            assert_eq!(value(&p, "frame_generation"), Some("2x"), "{name}");
            assert!(!p.advice.contains(&Advice::PostEffectsOff), "{name}");
        }
    }

    /// Los perfiles 6g/8g/high quedan intactos: el recomendador solo
    /// propone valores que la fila `low_vram` ya ofrece, con sus etiquetas.
    #[test]
    fn the_low_vram_profiles_are_proposed_unchanged() {
        let i = extra::start("low_vram").expect("low_vram es una opción de arranque");
        let offered: Vec<&str> = extra::STARTS[i].values.iter().map(|(v, _)| *v).collect();
        assert_eq!(offered, ["", "6g", "8g", "10g", "high"]);
        for vram in [4096, 6144, 8192, 12282, 16200] {
            let p = propose(&pc("NVIDIA GeForce RTX 4060", Vendor::Nvidia, vram), None);
            if let Some(v) = value(&p, "low_vram") {
                assert!(offered.contains(&v), "{vram}: {v}");
            }
        }
    }

    /// Los caps 15/20/25 existen junto a 120/240 y se leen del archivo.
    #[test]
    fn the_low_caps_exist_beside_120_and_240() {
        let def = super::super::defs()
            .iter()
            .find(|d| d.key == "frame_rate")
            .expect("frame_rate");
        let texts: Vec<&str> = def.choices.iter().map(|c| c.text).collect();
        assert_eq!(texts, ["15", "20", "25", "30", "40", "60", "120", "240"]);
        for cap in ["15", "20", "25", "120", "240"] {
            assert!(super::super::parse(def, cap).is_some(), "{cap}");
        }
    }

    /// Nada dañino se propone para ninguna tarjeta: ningún presupuesto que
    /// no sea el de la capa, y OptiScaler en Radeon solo como aviso.
    #[test]
    fn nothing_harmful_is_proposed_for_any_card() {
        let cards = [
            ("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6144),
            ("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8192),
            ("NVIDIA GeForce RTX 3080", Vendor::Nvidia, 10053),
            ("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12282),
            ("NVIDIA GeForce RTX 5080", Vendor::Nvidia, 16200),
            ("AMD Radeon RX 6600", Vendor::Amd, 8176),
            ("AMD Radeon RX 6700 XT", Vendor::Amd, 12272),
            ("AMD Radeon RX 9070 XT", Vendor::Amd, 16300),
            ("Intel(R) Arc(TM) B580 Graphics", Vendor::Intel, 12216),
        ];
        for (name, vendor, vram) in cards {
            let p = propose(&pc(name, vendor, vram), Some(None));
            for l in &p.lines {
                if matches!(l.key, "stream_budget" | "card_budget") {
                    assert_eq!(l.value, "default", "{name}: {}", l.key);
                }
                assert_ne!(
                    (l.key, l.value),
                    ("global_illumination_quality", "ultra"),
                    "{name}"
                );
                assert!(
                    !l.why.is_empty() && !l.evidence.is_empty(),
                    "{name}: {}",
                    l.key
                );
            }
            assert_eq!(
                p.advice.contains(&Advice::OptiScalerOnAmd),
                vendor == Vendor::Amd,
                "{name}"
            );
        }
    }

    /// Cada línea nombra una opción del menú F10 (o una clave de la capa)
    /// y uno de sus valores.
    #[test]
    fn every_line_is_an_option_of_the_menu_with_one_of_its_values() {
        for (name, vendor, vram, ram) in [
            ("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6144, 16),
            ("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8192, 16),
            ("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12282, 32),
            ("NVIDIA GeForce RTX 4090", Vendor::Nvidia, 24576, 32),
            ("AMD Radeon RX 9070 XT", Vendor::Amd, 16300, 32),
        ] {
            let mut hw = pc(name, vendor, vram);
            hw.ram_gb = ram;
            for l in propose(&hw, None).lines {
                match l.place {
                    Place::Settings => {
                        let def = super::super::defs()
                            .iter()
                            .find(|s| s.key == l.key)
                            .unwrap_or_else(|| panic!("{}: no es una opción", l.key));
                        assert!(
                            super::super::parse(def, l.value).is_some(),
                            "{} = {}: no es un valor",
                            l.key,
                            l.value
                        );
                        assert!(matches!(def.page, Page::Picture | Page::Untested));
                    }
                    Place::Layer => assert!(
                        super::super::LAYER_KEYS.contains(&l.key),
                        "{}: no es clave de la capa",
                        l.key
                    ),
                    Place::Menu if l.key == "console" => {
                        assert!(matches!(l.value, "series-s" | "series-x"))
                    }
                    Place::Menu => {
                        let i = extra::start(l.key)
                            .unwrap_or_else(|| panic!("{}: no es opción de arranque", l.key));
                        let value = if l.value == "default" { "" } else { l.value };
                        assert!(
                            extra::STARTS[i].values.iter().any(|(v, _)| *v == value),
                            "{} = {}",
                            l.key,
                            l.value
                        );
                    }
                }
            }
        }
    }

    /// Las tarjetas en las que las builds de release no corren reciben
    /// consejo y ningún ajuste.
    #[test]
    fn unsupported_cards_get_advice_and_no_settings() {
        for (name, vendor, vram, advice) in [
            (
                "NVIDIA GeForce GTX 1660 SUPER",
                Vendor::Nvidia,
                6144,
                Advice::NoRayTracing,
            ),
            (
                "AMD Radeon RX 5700 XT",
                Vendor::Amd,
                8176,
                Advice::NoRayTracing,
            ),
            (
                "Intel(R) Arc(TM) A770 Graphics",
                Vendor::Intel,
                16256,
                Advice::ArcA,
            ),
            (
                "Intel(R) UHD Graphics 770",
                Vendor::Intel,
                128,
                Advice::Integrated,
            ),
            (
                "AMD Radeon(TM) Graphics",
                Vendor::Amd,
                512,
                Advice::Integrated,
            ),
            ("", Vendor::Other, 0, Advice::Integrated),
        ] {
            let p = propose(&pc(name, vendor, vram), None);
            assert!(p.lines.is_empty(), "{name}: {:?}", p.lines);
            assert!(p.advice.contains(&advice), "{name}: {:?}", p.advice);
        }
        let mut deck = pc("AMD Custom GPU 0405", Vendor::Amd, 1024);
        deck.os = Os::SteamDeck;
        let p = propose(&deck, None);
        assert!(p.lines.is_empty());
        assert_eq!(p.advice.first(), Some(&Advice::SteamDeck));
    }

    #[test]
    fn the_shader_heap_is_advice_by_the_cards_memory() {
        let eight = pc("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8192);
        let twelve = pc("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12282);
        assert!(
            propose(&eight, Some(None))
                .advice
                .contains(&Advice::Heap(1024))
        );
        assert!(
            propose(&twelve, Some(None))
                .advice
                .contains(&Advice::Heap(2048))
        );
        for read in [None, Some(Some(1024)), Some(Some(2048))] {
            assert!(
                !propose(&eight, read)
                    .advice
                    .iter()
                    .any(|a| matches!(a, Advice::Heap(_))),
                "{read:?}"
            );
        }
    }

    /// Solo lo que difiere es un cambio, y una línea con guarda solo donde
    /// la guarda se cumple.
    #[test]
    fn changes_are_what_differs_and_guards_hold() {
        let mut hw = pc("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8192);
        hw.ram_gb = 16;
        let p = propose(&hw, None);
        let keys = |list: &[Change]| list.iter().map(|c| c.line.key).collect::<Vec<_>>();
        assert_eq!(
            keys(&changes(&p, &nothing_set)),
            [
                "low_vram",
                "console",
                "upscaler_mode",
                "texture_detail",
                "texture_upgrades_a_frame",
                "frame_rate",
                "preload_threads"
            ]
        );
        let set = |place: Place, key: &str| match (place, key) {
            (Place::Menu, "console") => "series-s".to_owned(),
            (Place::Menu, "low_vram") => "8g".to_owned(),
            (_, "upscaler_mode") => "Balanced".to_owned(),
            (_, "texture_detail") => "1 level down".to_owned(),
            (_, "texture_upgrades_a_frame") => "5".to_owned(),
            (_, "frame_rate") => "30".to_owned(),
            (_, "preload_threads") => "low".to_owned(),
            (_, "stream_budget") => "4000".to_owned(),
            (_, "resolution") => "3840x2160".to_owned(),
            _ => String::new(),
        };
        let list = changes(&p, &set);
        assert_eq!(keys(&list), ["resolution", "stream_budget"]);
        // Frame generation apagado por el jugador se queda apagado.
        let p12 = propose(&pc("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12282), None);
        let off = |_: Place, key: &str| {
            if key == "frame_generation" {
                "off".to_owned()
            } else {
                String::new()
            }
        };
        assert!(!keys(&changes(&p12, &off)).contains(&"frame_generation"));
        assert!(keys(&changes(&p12, &nothing_set)).contains(&"frame_generation"));
    }

    /// Aplicar a los archivos escribe los cambios, conserva el resto
    /// (incluidas las claves de la capa no propuestas) y una segunda
    /// pasada no tiene nada que cambiar.
    #[test]
    fn applying_to_the_files_writes_the_changes_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("larp-recommend-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("una carpeta temporal");
        let settings = dir.join("settings.ini");
        std::fs::write(
            &settings,
            "[picture]\nmotion_blur = off\nupscaler_mode = performance ; mine\n\n[layer]\npipeline_cache_dir = D:\\cache\npreload_threads = default\n",
        )
        .expect("escrito");
        std::fs::write(
            dir.join("menu_style.ini"),
            "style = new\nstream_budget = 4000\n",
        )
        .expect("escrito");
        let mut hw = pc("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8192);
        hw.ram_gb = 16;
        let p = propose(&hw, None);
        let list = changes(&p, &current_in_files(&settings));
        let n = apply_to_files(&settings, &list).expect("aplicado");
        let text = std::fs::read_to_string(&settings).unwrap_or_default();
        let menu = std::fs::read_to_string(dir.join("menu_style.ini")).unwrap_or_default();
        let again = changes(&p, &current_in_files(&settings));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(n, list.len(), "{list:?}");
        assert!(text.contains("motion_blur = off"), "{text}");
        assert!(text.contains("upscaler_mode = balanced ; mine"), "{text}");
        assert!(text.contains("texture_detail = 1 level down"), "{text}");
        assert!(text.contains("texture_upgrades_a_frame = 5"), "{text}");
        assert!(text.contains("frame_rate = 30"), "{text}");
        // Las claves de la capa se conservan; preload_threads pasa a low.
        assert!(text.contains(r"pipeline_cache_dir = D:\cache"), "{text}");
        assert!(text.contains("preload_threads = low"), "{text}");
        assert!(
            menu.contains("console = series-s")
                && menu.contains("low_vram = 8g")
                && menu.contains("style = new"),
            "{menu}"
        );
        assert!(!menu.contains("stream_budget"), "{menu}");
        assert!(menu.contains("recommend_prompt = done"), "{menu}");
        assert!(again.is_empty(), "{again:?}");
    }

    fn state_in(dir: &Path) -> State {
        State {
            path: dir.join("settings.ini"),
            file: file::File::parse("[layer]\npreload_threads = default\n"),
            opts: super::super::defs()
                .iter()
                .map(|def| super::super::Opt {
                    def,
                    wanted: None,
                    running: None,
                    queued: None,
                    title: None,
                    env: None,
                })
                .collect(),
            menu: menu::Menu::default(),
            manager: None,
            live: false,
            applied: false,
        }
    }

    /// La pregunta no cambia nada por sí misma: el cursor arranca en
    /// «Ahora no», Enter ahí y Escape dejan cada ajuste como estaba, y
    /// solo Aplicar escribe. «No preguntar más» se recuerda.
    #[test]
    fn nothing_changes_without_the_players_yes() {
        let dir = std::env::temp_dir().join(format!("larp-recommend-ask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("una carpeta temporal");
        let mut hw = pc("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8192);
        hw.ram_gb = 16;
        let p = propose(&hw, None);
        let mode = |s: &State| {
            s.opts
                .iter()
                .find(|o| o.def.key == "upscaler_mode")
                .and_then(|o| o.wanted)
        };
        let mut s = state_in(&dir);
        let r = review(&s, &hw, &p, true);
        assert_eq!(r.buttons(), [Button::Apply, Button::NotNow, Button::Never]);
        assert_eq!(r.buttons()[r.button], Button::NotNow);
        for press in [CONFIRM, BACK] {
            s.menu.review = Some(review(&s, &hw, &p, true));
            act_on(&mut s, press);
            assert!(s.menu.review.is_none());
            assert_eq!(mode(&s), None);
            assert_eq!(menu::value(&s, PROMPT_KEY), None);
            assert!(!dir.join("settings.ini").exists());
        }
        // Derecha: No preguntar más.
        s.menu.review = Some(review(&s, &hw, &p, true));
        act_on(&mut s, RIGHT);
        act_on(&mut s, CONFIRM);
        assert_eq!(menu::value(&s, PROMPT_KEY).as_deref(), Some("never"));
        assert_eq!(mode(&s), None);
        // Izquierda hasta Aplicar, Enter: aplicado y escrito.
        s.menu.review = Some(review(&s, &hw, &p, false));
        act_on(&mut s, LEFT);
        act_on(&mut s, CONFIRM);
        let balanced = super::super::defs()
            .iter()
            .find(|d| d.key == "upscaler_mode")
            .and_then(|d| d.choices.iter().position(|c| c.text == "balanced"));
        assert_eq!(mode(&s), balanced);
        assert_eq!(menu::value(&s, PROMPT_KEY).as_deref(), Some("done"));
        let text = std::fs::read_to_string(dir.join("settings.ini")).unwrap_or_default();
        let menu_text = std::fs::read_to_string(dir.join("menu_style.ini")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("upscaler_mode = balanced"), "{text}");
        assert!(text.contains("preload_threads = low"), "{text}");
        assert!(menu_text.contains("low_vram = 8g"), "{menu_text}");
    }
}
