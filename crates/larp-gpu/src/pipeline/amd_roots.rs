//! AMD root signature layout & visibility optimization (ported from Kelvaroq).
//!
//! Root constants use the first scalar registers (SGPRs). Keep their relative
//! order and remap every bound view index in each `Stage`. Also set
//! `DENY_*_SHADER_ROOT_ACCESS` for every inactive stage so AMD's driver avoids
//! broadcasting root arguments to unused hardware shader stages.
//!
//! Enabled by default on AMD GPUs (`LARP_AMD_ROOTS=0` turns it off).

use std::sync::OnceLock;
use windows::Win32::Graphics::Direct3D12::*;

use super::host::{GraphicsState, Stage};

const RECTANGLES: i32 = 19;

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("LARP_AMD_ROOTS").is_none_or(|v| v != "0");
        tracing::info!(
            on,
            "AMD root signatures: root constants prioritized into first SGPRs + unused stages denied \
             (LARP_AMD_ROOTS=0 to disable)"
        );
        on
    })
}

pub(super) fn reorder(params: &mut [D3D12_ROOT_PARAMETER1]) -> Vec<u32> {
    let mut next = 0;
    let mut positions: Vec<u32> = (0..params.len() as u32).collect();
    for at in 0..params.len() {
        if params[at].ParameterType == D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS {
            params[next..=at].rotate_right(1);
            positions[next..=at].rotate_right(1);
            next += 1;
        }
    }
    let mut indices = vec![0; positions.len()];
    for (new, old) in positions.into_iter().enumerate() {
        indices[old as usize] = new as u32;
    }
    indices
}

pub(super) fn prepare(
    params: &mut [D3D12_ROOT_PARAMETER1],
    stages: &mut [Stage],
    compute: bool,
    mesh: bool,
    graphics: Option<&GraphicsState>,
) -> D3D12_ROOT_SIGNATURE_FLAGS {
    prioritize(params, stages);
    let rectangles = graphics.is_some_and(|s| s.topology.0 == RECTANGLES);
    deny_absent(compute, mesh, stages.len() > 1, rectangles)
}

fn prioritize(params: &mut [D3D12_ROOT_PARAMETER1], stages: &mut [Stage]) {
    if stages.len() < 2 {
        return;
    }
    let indices = reorder(params);
    for stage in stages {
        if let Some((index, _)) = &mut stage.user_data {
            *index = indices[*index as usize];
        }
        for views in [
            &mut stage.root_cbvs,
            &mut stage.root_srvs,
            &mut stage.root_uavs,
        ] {
            for (_, index) in views {
                *index = indices[*index as usize];
            }
        }
    }
}

pub(super) fn deny_absent(
    compute: bool,
    mesh: bool,
    pixel: bool,
    rectangles: bool,
) -> D3D12_ROOT_SIGNATURE_FLAGS {
    let mut flags = D3D12_ROOT_SIGNATURE_FLAG_DENY_HULL_SHADER_ROOT_ACCESS
        | D3D12_ROOT_SIGNATURE_FLAG_DENY_DOMAIN_SHADER_ROOT_ACCESS
        | D3D12_ROOT_SIGNATURE_FLAG_DENY_AMPLIFICATION_SHADER_ROOT_ACCESS;
    if compute || mesh {
        flags |= D3D12_ROOT_SIGNATURE_FLAG_DENY_VERTEX_SHADER_ROOT_ACCESS;
    }
    if !mesh {
        flags |= D3D12_ROOT_SIGNATURE_FLAG_DENY_MESH_SHADER_ROOT_ACCESS;
    }
    if !pixel {
        flags |= D3D12_ROOT_SIGNATURE_FLAG_DENY_PIXEL_SHADER_ROOT_ACCESS;
    }
    if !rectangles || mesh || compute {
        flags |= D3D12_ROOT_SIGNATURE_FLAG_DENY_GEOMETRY_SHADER_ROOT_ACCESS;
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amdxc_root_visibility_preserves_active_stages() {
        let vs = D3D12_ROOT_SIGNATURE_FLAG_DENY_VERTEX_SHADER_ROOT_ACCESS;
        let ps = D3D12_ROOT_SIGNATURE_FLAG_DENY_PIXEL_SHADER_ROOT_ACCESS;
        let ms = D3D12_ROOT_SIGNATURE_FLAG_DENY_MESH_SHADER_ROOT_ACCESS;
        let gs = D3D12_ROOT_SIGNATURE_FLAG_DENY_GEOMETRY_SHADER_ROOT_ACCESS;
        let rectangles = deny_absent(false, false, true, true);
        assert_eq!(rectangles & (vs | ps | ms | gs), ms);
        let mesh = deny_absent(false, true, false, false);
        assert_eq!(mesh & (vs | ps | ms | gs), vs | ps | gs);
        let cs = deny_absent(true, false, false, false);
        assert_eq!(cs & (vs | ps | ms | gs), vs | ps | ms | gs);
    }
}
