//! FP16 render-target export clamping variants (ported from Kelvaroq).
//!
//! Clamps pixel-shader exports to 16-bit float render targets (`R16G16B16A16_FLOAT`,
//! `R16G16_FLOAT`, `R16_FLOAT`, `R11G11B10_FLOAT`, `R9G9B9E5_SHAREDEXP`) at `±65504.0`
//! so bright specular/water pixels never overflow into `+Inf` (which produces electric
//! blue/purple edge halos in night GI/bloom).
//!
//! Enabled by default (`LARP_FP16_EXPORTS=0` disables).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::D3D12_RT_FORMAT_ARRAY;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::Shader;
use super::host::GraphicsState;

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("LARP_FP16_EXPORTS").is_none_or(|v| v != "0");
        tracing::info!(
            on,
            "pixel programs: FP16 render-target exports clamped at 65504 (prevents +Inf blue/purple \
             night edge halos; LARP_FP16_EXPORTS=0 disables)"
        );
        on
    })
}

fn half_float(format: DXGI_FORMAT) -> bool {
    matches!(
        format,
        DXGI_FORMAT_R16G16B16A16_FLOAT
            | DXGI_FORMAT_R16G16_FLOAT
            | DXGI_FORMAT_R16_FLOAT
            | DXGI_FORMAT_R11G11B10_FLOAT
            | DXGI_FORMAT_R9G9B9E5_SHAREDEXP
    )
}

fn half_targets(targets: &D3D12_RT_FORMAT_ARRAY) -> u8 {
    let count = (targets.NumRenderTargets as usize).min(8);
    (0..count)
        .filter(|&n| half_float(targets.RTFormats[n]))
        .fold(0, |mask, n| mask | (1 << n))
}

pub(super) fn targets(g: &GraphicsState) -> u8 {
    if on() { half_targets(&g.targets) } else { 0 }
}

type Variants = HashMap<(String, u8), Option<Arc<Shader>>>;

static VARIANTS: Mutex<Option<Variants>> = Mutex::new(None);

pub(super) fn variant(ps: &Arc<Shader>, mask: u8) -> Option<Arc<Shader>> {
    if mask == 0 || ps.fp16 != 0 || ps.stage != "pixel" || ps.translated()?.replaced {
        return None;
    }
    let key = (ps.hash.clone(), mask);
    {
        let guard = VARIANTS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(made) = guard.as_ref().and_then(|v| v.get(&key)) {
            return made.clone();
        }
    }
    let v = Arc::new(Shader {
        stage: ps.stage,
        hash: format!("{}.fp16-{mask:02x}", ps.hash),
        cull: ps.cull,
        container: ps.container.clone(),
        fp16: mask,
        translated: OnceLock::new(),
        quad: OnceLock::new(),
        unreplaced: OnceLock::new(),
        unreplaced_quad: OnceLock::new(),
    });
    let made = v.translated().is_some().then_some(v);
    let mut guard = VARIANTS.lock().unwrap_or_else(|e| e.into_inner());
    guard.get_or_insert_with(HashMap::new).insert(key, made.clone());
    made
}
