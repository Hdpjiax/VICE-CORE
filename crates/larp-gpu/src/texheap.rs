//! Host textures for the textures the title places, cut from heaps that
//! stay.
//!
//! A committed texture is an allocation of the graphics kernel's on
//! Microsoft's runtime, and the title places textures by the thousand a
//! second while it streams: a capture of a drive had 171,774 of them in
//! 150 s at 0.31 ms each on the title's render thread, 72% of the time of
//! its long frames. A texture placed in a heap that
//! is there already asks the kernel for nothing.
//!
//! The heaps and their pieces are D3D12 Memory Allocator's (`d3d12ma/`,
//! built by `build.rs`), behind the functions here: heaps of [`BLOCK`]
//! bytes in two pools of the layer's, by what they may hold
//! (`d3d12ma/shim.cpp` has why the pools are the layer's and their heaps of
//! one size), and a piece taken back when the host destroys the texture
//! placed in it (the piece is the texture's private data).
//!
//! Whether a heap may be made for a texture is the budget's word
//! (`crate::cardmem::may_grow`): while the card's use with one more heap is
//! at or under the target, it may; from there a texture takes free space of
//! the heaps there are, which `crate::mips` holds free by dropping kept
//! textures. A texture that finds no room there has a heap made all the
//! same, counted: it is one the title shows. A texture larger than a heap
//! has a heap of its own, counted.
//!
//! A texture that takes 128 KiB or less at the default 64 KiB is placed
//! on 4 KiB instead where the host allows it and it then takes less
//! (`d3d12ma/shim.cpp` `on_4k`): the title streams tens of thousands of
//! textures smaller than 64 KiB, and at the default each takes that. They
//! have heaps of their own, so that their coming and going leaves the
//! larger textures' heaps whole spaces.
//! Counted with the budget's line (`crate::cardmem`).
//!
//! The layer lets a texture go only once the submissions that name
//! it have finished, so a piece is not taken again while the card may use
//! it. A piece holds what the texture before it held: the levels a
//! placement shows are uploaded before they are read
//! (`crate::texevents`).

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_DESC, D3D12_RESOURCE_STATES, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::{HRESULT, Interface};

unsafe extern "C" {
    fn larp_d3d12ma_create(device: *mut c_void, adapter: *mut c_void, block: u64, heaps: *mut *mut c_void) -> HRESULT;
    fn larp_d3d12ma_texture(
        heaps: *mut c_void,
        device: *mut c_void,
        desc: *const D3D12_RESOURCE_DESC,
        state: i32,
        grow: i32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
        how: *mut u32,
        saved: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_bytes(heaps: *mut c_void, all: *mut u64, taken: *mut u64);
    fn larp_d3d12ma_blocks(heaps: *mut c_void, count: *mut u64, bytes: *mut u64);
}

/// Default heap block size (16 MiB) for low-VRAM fragmentation control,
/// overridable via `LARP_TEXHEAP_MB` (clamped 8..=64 MiB).
pub(crate) fn block_bytes() -> u64 {
    static BLOCK_BYTES: OnceLock<u64> = OnceLock::new();
    *BLOCK_BYTES.get_or_init(|| {
        let default_mb = match std::env::var("LARP_LOW_VRAM").ok().as_deref().map(str::trim) {
            Some("6g" | "6gb" | "6") => 16,
            Some("8g" | "8gb" | "8") => 24,
            Some("10g" | "10gb" | "10") => 32,
            _ => 32,
        };
        let mb = std::env::var("LARP_TEXHEAP_MB")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(|v| v.clamp(8, 64))
            .unwrap_or(default_mb);
        mb << 20
    })
}

/// The allocator and its pools (the shim's `Heaps`), kept for the run.
struct Allocator(*mut c_void);
// SAFETY: D3D12 Memory Allocator's allocator is made for use from any
// thread (its own locks).
unsafe impl Send for Allocator {}
// SAFETY: as above.
unsafe impl Sync for Allocator {}

static ALLOCATOR: OnceLock<Option<Allocator>> = OnceLock::new();

fn allocator(host: &crate::host::Host) -> Option<&'static Allocator> {
    ALLOCATOR
        .get_or_init(|| {
            // SAFETY: plain queries and object creation; the allocator
            // holds the device and the adapter it is given.
            let made = unsafe {
                (|| -> windows::core::Result<Allocator> {
                    let adapter: IDXGIAdapter = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))?
                        .EnumAdapterByLuid(host.device.GetAdapterLuid())?;
                    let block = block_bytes();
                    let mut allocator = std::ptr::null_mut();
                    larp_d3d12ma_create(host.device.as_raw(), adapter.as_raw(), block, &mut allocator).ok()?;
                    Ok(Allocator(allocator))
                })()
            };
            match made {
                Ok(allocator) => {
                    tracing::info!(
                        "placed textures: host textures cut from D3D12 Memory Allocator's heaps of {} MB in the \
                         layer's pools, a heap made while the card's budget allows",
                        block_bytes() >> 20
                    );
                    Some(allocator)
                }
                Err(e) => {
                    tracing::error!(error = %e, "placed textures: no allocator for their host textures: none is made");
                    None
                }
            }
        })
        .as_ref()
}

/// A host texture of `desc` (the host's layout) in `state`, placed in a
/// piece of a heap of the allocator's (module comment: whether one may be
/// made for it). `None`, said once, if the allocator or the host refuses
/// it.
#[track_caller]
pub(crate) fn texture(
    host: &crate::host::Host,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let allocator = allocator(host)?;
    let mut texture = std::ptr::null_mut();
    let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
    let grow = crate::cardmem::may_grow(block_bytes());
    // SAFETY: the allocator and the device are live; `desc` is a whole
    // description the caller holds; the out pointers are ours.
    let made = unsafe {
        larp_d3d12ma_texture(
            allocator.0,
            host.device.as_raw(),
            desc,
            state.0,
            grow.into(),
            &mut texture,
            &mut bytes,
            &mut how,
            &mut saved,
        )
    };
    if made.is_err() || texture.is_null() {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::error!(
                error = %windows::core::Error::from(made),
                bytes,
                "placed textures: a host texture could not be placed in a heap: none is made (said once)"
            );
        });
        return None;
    }
    match how & 3 {
        1 => crate::cardmem::add(crate::cardmem::PAST_TARGET, 1),
        2 => crate::cardmem::add(crate::cardmem::OWN_HEAP, 1),
        _ => {}
    }
    crate::cardmem::add(crate::cardmem::PLACED, 1);
    if how & 4 != 0 {
        crate::cardmem::add(crate::cardmem::PLACED_SMALL, 1);
        crate::cardmem::add(crate::cardmem::PLACED_SMALL_SAVED, saved);
    }
    crate::made::at("texture placed in a heap", bytes);
    // SAFETY: a reference the call gave us.
    Some(unsafe { ID3D12Resource::from_raw(texture) })
}

/// Whether the title's texture objects that would be committed are placed
/// in the pools' heaps instead: `LARP_TITLE_TEXTURES_IN_HEAPS` (opt-in,
/// [`larp_core::switch::on`]), and only under Wine, where vkd3d-proton
/// frees a committed texture's chunk with its last texture and a late read
/// of the title's then finds freed memory. A piece of a heap here goes back
/// to the allocator instead, and the heap stays while any other texture has
/// a piece of it. On native Windows the switch is ignored: committed, as
/// before.
///
/// The gate is ready; the placing itself is not in this block: it needs a
/// piece/attach entry in `d3d12ma/shim.cpp` (the allocator's allocation
/// handed to the caller, to place a `D3D12_RESOURCE_DESC1` texture with its
/// castable formats in it and give the piece to the texture) and the caller
/// in `crate::resource` `host_texture`, neither of which this block may
/// touch. Until then nothing calls this and title textures stay committed
/// either way.
#[allow(dead_code)] // gate ready: shim piece/attach + `crate::resource` caller pending
pub(crate) fn title_textures_in_heaps() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = larp_core::switch::on("LARP_TITLE_TEXTURES_IN_HEAPS");
        let on = title_heaps_on(asked, crate::host::on_wine());
        if asked {
            tracing::info!(
                on,
                wine = crate::host::on_wine(),
                "title textures: texture objects (not targets) placed in the layer's heaps that stay, not \
                 committed (LARP_TITLE_TEXTURES_IN_HEAPS; under Wine only)"
            );
        }
        on
    })
}

/// [`title_textures_in_heaps`]' rule by its parts, for its test.
fn title_heaps_on(asked: bool, wine: bool) -> bool {
    asked && wine
}

/// Whether a texture of `size` on `alignment` (as the device answered) can
/// be a piece of a heap of `block` bytes, the pools' heap size this run
/// ([`block_bytes`]); larger ones stay committed. For the placing above.
#[allow(dead_code)] // gate ready: shim piece/attach + `crate::resource` caller pending
fn fits_a_heap(size: u64, alignment: u64, block: u64) -> bool {
    size != u64::MAX && alignment != 0 && size <= block
}

#[cfg(test)]
mod title_heaps_tests {
    use super::{fits_a_heap, title_heaps_on};

    #[test]
    fn title_textures_in_heaps_is_opt_in_and_wine_only() {
        assert!(title_heaps_on(true, true));
        assert!(!title_heaps_on(true, false), "native Windows: committed");
        assert!(!title_heaps_on(false, true), "default off");
        assert!(!title_heaps_on(false, false));
    }

    #[test]
    fn a_piece_fits_a_heap_only_within_its_block() {
        assert!(fits_a_heap(16 << 20, 64 << 10, 16 << 20));
        assert!(!fits_a_heap((16 << 20) + 1, 64 << 10, 16 << 20));
        assert!(!fits_a_heap(u64::MAX, 64 << 10, 16 << 20), "no size answered");
        assert!(!fits_a_heap(4096, 0, 16 << 20), "no alignment answered");
    }
}

/// The bytes of the heaps on the card and, of them, those in pieces taken
/// (the allocator's own counts); `None` before the first texture. A piece
/// given back is free space of its heap, for the next texture: the heap
/// itself goes back to the system only when it is empty, so letting
/// textures go lowers the second figure and, as a rule, not the card's
/// memory in use.
pub(crate) fn bytes() -> Option<[u64; 2]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut heaps, mut taken) = (0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe { larp_d3d12ma_bytes(allocator.0, &mut heaps, &mut taken) };
    Some([heaps, taken])
}

/// The pools' heaps, their count and bytes, and the bytes of all the
/// allocator's heaps (the rest are heaps of one texture); `None` before
/// the first texture. A pass over the heaps: for a line, not a frame.
pub(crate) fn blocks() -> Option<[u64; 3]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut count, mut pooled, mut all, mut taken) = (0u64, 0u64, 0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe {
        larp_d3d12ma_blocks(allocator.0, &mut count, &mut pooled);
        larp_d3d12ma_bytes(allocator.0, &mut all, &mut taken);
    }
    Some([count, pooled, all])
}
