//! Zero-overhead Shared-Memory IPC bridge (`Local\GTAVI_LarpModMenu_IPC`)
//! between `larp-hle` (in-game tick) and the external WPF `GTAVI_ModMenu.exe`.
//!
//! Uses a single 4 KiB page of shared memory — zero heap allocations per tick
//! and zero DX12 overlay overhead when the external app is driving.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, PAGE_READWRITE,
};
use windows_sys::core::w;

pub const IPC_MAGIC: u32 = 0x4754_4136; // "GTA6"
pub const IPC_VERSION: u32 = 1;

// One-shot command IDs sent by external GTAVI_ModMenu.exe
pub const CMD_HEAL_NOW: u32 = 1;
pub const CMD_GIVE_ARMOR: u32 = 2;
pub const CMD_GIVE_CASH: u32 = 3;
pub const CMD_SET_WANTED: u32 = 4;
pub const CMD_CLEAR_WANTED: u32 = 5;
pub const CMD_TELEPORT_TO: u32 = 6;
pub const CMD_TELEPORT_WAYPOINT: u32 = 7;
pub const CMD_SET_CLOCK: u32 = 8;
pub const CMD_SPAWN_VEHICLE_HASH: u32 = 9;
pub const CMD_REPAIR_VEHICLE: u32 = 10;
pub const CMD_FLIP_VEHICLE: u32 = 11;
pub const CMD_BOOST_VEHICLE: u32 = 12;
pub const CMD_TOGGLE_ENGINE: u32 = 13;
pub const CMD_GIVE_WEAPON_HASH: u32 = 14;
pub const CMD_SWAP_CHARACTER: u32 = 15;
pub const CMD_STRIP_ALL_OUTFIT: u32 = 16;
pub const CMD_RESTORE_OUTFIT: u32 = 17;
pub const CMD_SAVE_OUTFIT: u32 = 18;
pub const CMD_APPLY_SAVED_OUTFIT: u32 = 19;
pub const CMD_SPAWN_VEHICLE_QUERY: u32 = 20;
pub const CMD_GIVE_WEAPON_QUERY: u32 = 21;
pub const CMD_GIVE_ALL_WEAPONS: u32 = 22;
pub const CMD_WEAR_APPAREL_ITEM: u32 = 23;
pub const CMD_STRIP_OUTFIT_ITEM: u32 = 24;
pub const CMD_CLONE_NEAREST_NPC_OUTFIT: u32 = 25;
pub const CMD_EXPORT_WORN_OUTFIT: u32 = 26;
pub const CMD_SAVE_NAMED_OUTFIT: u32 = 27;
pub const CMD_APPLY_NAMED_OUTFIT: u32 = 28;
pub const CMD_REGISTER_PERSONAL_VEH: u32 = 29;
pub const CMD_SUMMON_PERSONAL_VEH: u32 = 30;
pub const CMD_APPLY_TUNE_PRESET: u32 = 31;
pub const CMD_VEH_SUPER_NITRO: u32 = 32;
pub const CMD_BECOME_NEAREST_NPC: u32 = 33;
pub const CMD_RESTORE_BASE_LOOK: u32 = 34;

#[repr(C)]
pub struct IpcBlock {
    pub magic: u32,
    pub version: u32,
    pub game_heartbeat: u32,
    pub ext_heartbeat: u32,

    // Telemetry (game -> external)
    pub in_world: u8,
    pub in_vehicle: u8,
    pub engine_on: u8,
    pub wp_set: u8,
    pub health: f32,
    pub max_health: f32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub wp_x: f32,
    pub wp_y: f32,
    pub cash: u32,
    pub armor_items: u32,
    pub wanted: u32,
    pub clock_hour: u32,
    pub clock_min: u32,
    pub fps: f32,
    pub veh_count: u32,
    pub weap_count: u32,
    pub outfit_count: u32,
    pub status_msg: [u8; 128],

    // Toggles (external -> game)
    pub toggles_seq: u32,
    pub god_mode: u8,
    pub infinite_armor: u8,
    pub infinite_stamina: u8,
    pub no_ragdoll: u8,
    pub never_wanted: u8,
    pub infinite_ammo: u8,
    pub no_reload: u8,
    pub unlimited_carry: u8,
    pub noclip: u8,
    pub freeze_clock: u8,
    pub vehicle_invincible: u8,
    pub vehicle_auto_repair: u8,
    pub run_speed_idx: u32,
    pub super_jump_idx: u32,
    pub noclip_speed_idx: u32,
    pub vehicle_power_idx: u32,

    // One-shot command (external -> game)
    pub cmd_seq: u32,
    pub cmd_id: u32,
    pub _pad_cmd: u32,
    pub arg_u64: u64,
    pub arg_u32: u32,
    pub arg_u32_b: u32,
    pub arg_f32: [f32; 4],
    pub arg_str: [u8; 64],
}

struct Mapping {
    _handle: HANDLE,
    ptr: *mut IpcBlock,
}

// SAFETY: `ptr` points to a process-lifetime shared memory view; access is serialized
// on the game tick thread (with volatile/atomic reads & writes across process boundary).
unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}

static MAPPING: OnceLock<Option<Mapping>> = OnceLock::new();
static LAST_EXT_HB: AtomicU32 = AtomicU32::new(0);
static EXT_ACTIVE_TICKS: AtomicU32 = AtomicU32::new(0);

fn mapping() -> Option<*mut IpcBlock> {
    MAPPING
        .get_or_init(|| {
            // SAFETY: creates or opens a named 4 KiB pagefile-backed shared memory section.
            let handle = unsafe {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    std::ptr::null(),
                    PAGE_READWRITE,
                    0,
                    4096,
                    w!("Local\\GTAVI_LarpModMenu_IPC"),
                )
            };
            if handle.is_null() {
                return None;
            }
            let view = unsafe { MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, 4096) };
            let ptr = view.Value as *mut IpcBlock;
            if ptr.is_null() {
                return None;
            }
            // SAFETY: 4 KiB > size_of::<IpcBlock>(), freshly mapped writable page.
            unsafe {
                if (*ptr).magic != IPC_MAGIC {
                    std::ptr::write_bytes(ptr as *mut c_void, 0, std::mem::size_of::<IpcBlock>());
                    (*ptr).magic = IPC_MAGIC;
                    (*ptr).version = IPC_VERSION;
                }
            }
            Some(Mapping { _handle: handle, ptr })
        })
        .as_ref()
        .map(|m| m.ptr)
}

/// Returns `true` if the external `GTAVI_ModMenu.exe` has sent a heartbeat recently.
/// Used to yield the F1 key to the external app so the in-game DX12 overlay stays off.
pub fn external_app_connected() -> bool {
    EXT_ACTIVE_TICKS.load(Ordering::Relaxed) > 0
}

pub fn ptr() -> Option<*mut IpcBlock> {
    mapping()
}

pub fn note_external_heartbeat(ext_hb: u32) {
    let prev = LAST_EXT_HB.swap(ext_hb, Ordering::Relaxed);
    if ext_hb != 0 && ext_hb != prev {
        EXT_ACTIVE_TICKS.store(180, Ordering::Relaxed); // ~3 seconds grace at 60 Hz
    } else {
        let cur = EXT_ACTIVE_TICKS.load(Ordering::Relaxed);
        if cur > 0 {
            EXT_ACTIVE_TICKS.store(cur - 1, Ordering::Relaxed);
        }
    }
}

pub fn read_cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

pub fn write_cstr(dst: &mut [u8], text: &str) {
    dst.fill(0);
    let src = text.as_bytes();
    let n = src.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&src[..n]);
}
