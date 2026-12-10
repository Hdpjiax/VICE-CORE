//! Safe wrappers around verified `game_scarlett_master.exe` 1.0.2.1 functions and globals.
//!
//! All functions in this module MUST be called from the game's tick thread
//! (inside the `CHEAT_PROCESS_PAD_INPUT` detour) with the mapped image `base`.

use crate::game as g;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

#[repr(C, align(16))]
struct Float4([f32; 4]);

#[inline]
pub fn plausible(p: usize) -> bool {
    (0x1_0000..=0x7FFF_FFFF_FFFF).contains(&p)
}

#[inline]
unsafe fn rd<T: Copy>(addr: usize) -> T {
    unsafe { (addr as *const T).read_unaligned() }
}

#[inline]
unsafe fn wr<T: Copy>(addr: usize, val: T) {
    unsafe { (addr as *mut T).write_unaligned(val) }
}

/// Returns the local player's `CPed*`, or `None` while on menus / loading.
pub unsafe fn local_ped(base: usize) -> Option<usize> {
    if !plausible(base) {
        return None;
    }
    let ped = unsafe { rd::<usize>(base + g::LOCAL_PLAYER_PED) };
    plausible(ped).then_some(ped)
}

#[inline]
pub unsafe fn entity_id(ent: usize) -> u32 {
    unsafe { rd::<u32>(ent + g::entity::ID) }
}

/// World position of an entity (handles the 32 m cell-grid packing).
pub unsafe fn position(ent: usize) -> Vec3 {
    let b = ent + g::entity::POSITION;
    let x = unsafe { rd::<f32>(b) };
    let y = unsafe { rd::<f32>(b + 4) };
    let z = unsafe { rd::<f32>(b + 8) };
    let cx = unsafe { rd::<i16>(b + 12) };
    let cy = unsafe { rd::<i16>(b + 14) };
    Vec3::new(
        x + g::entity::POSITION_CELL * f32::from(cx),
        y + g::entity::POSITION_CELL * f32::from(cy),
        z,
    )
}

/// Entity basis vectors: `[right, forward, up]`.
pub unsafe fn basis(ent: usize) -> [Vec3; 3] {
    let row = |off: usize| unsafe {
        Vec3::new(
            rd::<f32>(ent + off),
            rd::<f32>(ent + off + 4),
            rd::<f32>(ent + off + 8),
        )
    };
    [
        row(g::entity::RIGHT),
        row(g::entity::FORWARD),
        row(g::entity::UP),
    ]
}

/// Moves a ped through its `SetPosition` vtable slot.
pub unsafe fn set_ped_position(ped: usize, p: Vec3, warp: bool) {
    let vt = unsafe { rd::<usize>(ped) };
    if !plausible(vt) {
        return;
    }
    let slot = unsafe { rd::<usize>(vt + g::VT_SET_POSITION) };
    if !plausible(slot) {
        return;
    }
    let f: extern "C" fn(usize, *const Float4, u8, u8, u8) =
        unsafe { core::mem::transmute(slot) };
    let v = Float4([p.x, p.y, p.z, 0.0]);
    f(ped, &v, 1, 1, u8::from(warp));
}

/// Current and max health of the ped.
pub unsafe fn health_and_max(base: usize, ped: usize) -> (f32, f32) {
    let f: extern "C" fn(usize, *mut f32, *mut f32) =
        unsafe { core::mem::transmute(base + g::ENTITY_HEALTH_AND_MAX) };
    let (mut h, mut m) = (0.0f32, 0.0f32);
    f(ped, &mut h, &mut m);
    (h, m)
}

/// Full heal; revives the ped if downed.
pub unsafe fn heal(base: usize, ped: usize) -> bool {
    let death_fn: extern "C" fn(u32) -> u8 =
        unsafe { core::mem::transmute(base + g::PED_DEATH_STATE) };
    let state = death_fn(unsafe { entity_id(ped) });
    if state >= g::death_state::DYING {
        return false;
    }
    if state == g::death_state::DOWNED {
        let revive: extern "C" fn(usize) =
            unsafe { core::mem::transmute(base + g::PED_REVIVE_DOWNED) };
        let set_downed: extern "C" fn(usize, u32) =
            unsafe { core::mem::transmute(base + g::PED_SET_DOWNED) };
        revive(ped);
        set_downed(ped, 0);
    }
    let get_max: extern "C" fn(usize) -> f32 =
        unsafe { core::mem::transmute(base + g::PED_GET_MAX_HEALTH) };
    let set_hp: extern "C" fn(usize, f32, u8) =
        unsafe { core::mem::transmute(base + g::PED_SET_HEALTH) };
    let max = get_max(ped);
    if max.is_finite() && max > 0.0 {
        set_hp(ped, max, 1);
    }
    true
}

/// Sets all 19 damage multipliers (0.0 = full God Mode, 1.0 = normal).
pub unsafe fn set_all_damage_multipliers(base: usize, ped: usize, mult: f32) {
    let f: extern "C" fn(usize, i32, f32) =
        unsafe { core::mem::transmute(base + g::PED_SET_DAMAGE_MULTIPLIER) };
    for t in 0..g::damage::TYPES {
        f(ped, t as i32, mult);
    }
}

/// Sets a single damage multiplier (e.g. `g::damage::FALL`).
pub unsafe fn set_damage_multiplier(base: usize, ped: usize, dmg_type: i32, mult: f32) {
    let f: extern "C" fn(usize, i32, f32) =
        unsafe { core::mem::transmute(base + g::PED_SET_DAMAGE_MULTIPLIER) };
    f(ped, dmg_type, mult);
}

/// Toggles infinite stamina via ped config flag 540.
pub unsafe fn set_infinite_stamina(base: usize, ped: usize, on: bool) {
    let f: extern "C" fn(usize, u32, u8) =
        unsafe { core::mem::transmute(base + g::PED_SET_CONFIG_FLAG) };
    f(ped, g::CONFIG_FLAG_INFINITE_STAMINA, u8::from(on));
}

/// Sets the player's sprint/run speed multiplier (`1.0..=2.0`).
pub unsafe fn set_run_multiplier(base: usize, ped: usize, mult: f32) -> bool {
    let get_comp: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::PED_COMPONENT_51) };
    let comp = get_comp(unsafe { entity_id(ped) });
    if !plausible(comp) {
        return false;
    }
    unsafe {
        wr::<f32>(
            comp + g::PLAYER_RUN_MULTIPLIER,
            mult.clamp(0.5, g::RUN_MULTIPLIER_MAX),
        );
    }
    true
}

/// Reads the entity's physics velocity (m/s, world axes).
pub unsafe fn velocity(base: usize, ent: usize) -> Option<Vec3> {
    let get_phys: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::PHYSICS_COMPONENT) };
    let phys = get_phys(unsafe { entity_id(ent) });
    if !plausible(phys) {
        return None;
    }
    let get_vel: extern "C" fn(usize, *mut Float4) =
        unsafe { core::mem::transmute(base + g::PHYSICS_GET_VELOCITY) };
    let mut v = Float4([0.0; 4]);
    get_vel(phys, &mut v);
    Some(Vec3::new(v.0[0], v.0[1], v.0[2]))
}

/// Sets the entity's physics velocity (m/s, world axes).
pub unsafe fn set_velocity(base: usize, ent: usize, v: Vec3) -> bool {
    let get_phys: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::PHYSICS_COMPONENT) };
    let phys = get_phys(unsafe { entity_id(ent) });
    if !plausible(phys) {
        return false;
    }
    let set_vel: extern "C" fn(usize, *const Float4) =
        unsafe { core::mem::transmute(base + g::PHYSICS_SET_VELOCITY) };
    let f = Float4([v.x, v.y, v.z, 0.0]);
    set_vel(phys, &f);
    true
}

/// Returns the ped's inventory pointer, or `None`.
pub unsafe fn inventory(base: usize, ped: usize) -> Option<usize> {
    let f: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::INVENTORY_GET) };
    let inv = f(unsafe { entity_id(ped) });
    plausible(inv).then_some(inv)
}

/// Sets reserve infinite ammo (ammo never runs out).
pub unsafe fn set_infinite_ammo(base: usize, ped: usize, on: bool) -> bool {
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return false;
    };
    let f: extern "C" fn(usize, u8) =
        unsafe { core::mem::transmute(base + g::INV_SET_INFINITE_AMMO) };
    f(inv + g::INV_QUERY, u8::from(on));
    true
}

/// Sets infinite clip / no reload (shots consume no magazine ammo).
pub unsafe fn set_infinite_clip(base: usize, ped: usize, on: bool) -> bool {
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return false;
    };
    let f: extern "C" fn(usize, u8) =
        unsafe { core::mem::transmute(base + g::INV_SET_INFINITE_CLIP) };
    f(inv + g::INV_QUERY, u8::from(on));

    let get_c15: extern "C" fn(usize) -> usize =
        unsafe { core::mem::transmute(base + g::PED_COMPONENT_15) };
    let comp = get_c15(ped);
    if plausible(comp) {
        let addr = comp + g::PED_COMP15_FLAGS;
        let flags = unsafe { rd::<u32>(addr) };
        let next = if on {
            flags | g::PED_COMP15_INFINITE_CLIP
        } else {
            flags & !g::PED_COMP15_INFINITE_CLIP
        };
        unsafe { wr::<u32>(addr, next) };
    }
    true
}

/// Reads how many items of `hash` are in the ped's inventory.
pub unsafe fn item_count(base: usize, ped: usize, hash: u32) -> u32 {
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return 0;
    };
    let f: extern "C" fn(usize, u32) -> i32 =
        unsafe { core::mem::transmute(base + g::INV_ITEM_COUNT) };
    f(inv + g::INV_QUERY, hash).max(0) as u32
}

/// Adds `count` items of `hash` (cash, body armor, etc.) to the ped's inventory.
pub unsafe fn give_items(base: usize, ped: usize, hash: u32, count: u32) -> bool {
    if count == 0 {
        return false;
    }
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return false;
    };
    let query2 = unsafe { rd::<usize>(inv + g::INV_QUERY + 8) };
    if !plausible(query2) {
        return false;
    }
    let none = unsafe { rd::<u32>(base + g::INV_TXN_NONE) };
    let mut txn = none;
    let flag = 0u8;
    let f: extern "C" fn(usize, *mut u32, u32, i64, u32, *const u8) =
        unsafe { core::mem::transmute(base + g::INV_ADD_ITEMS_CHECKED) };
    f(
        query2,
        &mut txn,
        hash,
        i64::from(count),
        g::ITEM_ADD_REASON,
        &flag,
    );
    txn != none
}

/// Removes up to `count` items of `hash` from the ped's inventory.
pub unsafe fn take_items(base: usize, ped: usize, hash: u32, count: u32) -> bool {
    if count == 0 {
        return false;
    }
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return false;
    };
    let none = unsafe { rd::<u32>(base + g::INV_TXN_NONE) };
    let mut txn = none;
    let f: extern "C" fn(usize, *mut u32, u32, i64, u32, i32) =
        unsafe { core::mem::transmute(base + g::INV_REMOVE_ITEMS) };
    f(
        inv + g::INV_QUERY,
        &mut txn,
        hash,
        i64::from(count),
        g::ITEM_REMOVE_REASON,
        0,
    );
    txn != none
}

/// Reads the player's current wanted level (0..=6).
pub unsafe fn wanted_level(base: usize, ped: usize) -> u32 {
    let get_w: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::WANTED_COMPONENT) };
    let w = get_w(unsafe { entity_id(ped) });
    if !plausible(w) {
        return 0;
    }
    unsafe { rd::<i32>(w + g::WANTED_CURRENT_LEVEL) }.clamp(0, g::WANTED_MAX_LEVEL as i32) as u32
}

/// Clears the player's wanted level.
pub unsafe fn clear_wanted_level(base: usize, ped: usize) {
    let f: extern "C" fn(usize) =
        unsafe { core::mem::transmute(base + g::WANTED_CLEAR_FOR_PLAYER) };
    f(ped);
}

/// Sets the player's wanted level (0..=6).
pub unsafe fn set_wanted_level(base: usize, ped: usize, level: u32) {
    let f: extern "C" fn(usize, i32, u8, u8, u8) =
        unsafe { core::mem::transmute(base + g::WANTED_SET_LEVEL) };
    f(ped, level.min(g::WANTED_MAX_LEVEL) as i32, 1, 1, 1);
}

/// Sets the global max wanted level (0 = cannot become wanted).
pub unsafe fn set_max_wanted_level(base: usize, max: u32) {
    let f: extern "C" fn(i32) =
        unsafe { core::mem::transmute(base + g::WANTED_SET_MAX_LEVEL) };
    f(max.min(g::WANTED_MAX_LEVEL) as i32);
}

/// Sets whether police ignore the player's crimes.
pub unsafe fn set_ignored_by_police(base: usize, ped: usize, ignored: bool) {
    let get_w: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::WANTED_COMPONENT) };
    let w = get_w(unsafe { entity_id(ped) });
    if !plausible(w) {
        return;
    }
    let addr = w + g::WANTED_FLAGS;
    let flags = unsafe { rd::<u32>(addr) };
    let next = if ignored {
        flags | g::WANTED_IGNORE_CRIMES
    } else {
        flags & !g::WANTED_IGNORE_CRIMES
    };
    unsafe { wr::<u32>(addr, next) };
}

/// Reads the game clock `(hour, minute)`.
pub unsafe fn clock(base: usize) -> (u32, u32) {
    let c = base + g::GAME_CLOCK;
    let h = unsafe { rd::<u32>(c + g::CLOCK_HOUR) } % 24;
    let m = unsafe { rd::<u32>(c + g::CLOCK_MINUTE) } % 60;
    (h, m)
}

/// Sets the game clock (`hour` 0..24, `minute` 0..60).
pub unsafe fn set_clock(base: usize, hour: u32, minute: u32) {
    let f: extern "C" fn(i32, i32, i32) =
        unsafe { core::mem::transmute(base + g::CLOCK_SET_TIME) };
    f((hour % 24) as i32, (minute % 60) as i32, 0);
}

/// Pauses or unpauses the game clock.
pub unsafe fn set_clock_frozen(base: usize, frozen: bool) {
    unsafe { wr::<u8>(base + g::CLOCK_PAUSED_BY_SCRIPT, u8::from(frozen)) };
}

/// Reads the player's map waypoint `(x, y)` if one is set.
pub unsafe fn waypoint(base: usize) -> Option<(f32, f32)> {
    let m = unsafe { rd::<usize>(base + g::WAYPOINT_MGR) };
    if !plausible(m) {
        return None;
    }
    let blip = unsafe { rd::<usize>(m + g::waypoint::BLIP) };
    let set_flag = unsafe { rd::<u8>(m + g::waypoint::SET_FLAG) };
    if blip == 0 && set_flag == 0 {
        return None;
    }
    let x = unsafe { rd::<f32>(m + g::waypoint::X) };
    let y = unsafe { rd::<f32>(m + g::waypoint::Y) };
    (x.is_finite() && y.is_finite()).then_some((x, y))
}

/// Resolves a safe ground Z coordinate at `(x, y)` using collision probe + heightmap fallback.
pub unsafe fn safe_ground_z(base: usize, x: f32, y: f32, fallback_z: f32) -> f32 {
    let ground_fn: extern "C" fn(*const Float4, *mut f32, *mut Float4) -> bool =
        unsafe { core::mem::transmute(base + g::GROUND_Z) };
    let probe = Float4([x, y, 500.0, 0.0]);
    let mut z = 0.0f32;
    let mut normal = Float4([0.0; 4]);
    if ground_fn(&probe, &mut z, &mut normal) && z.is_finite() && z > -200.0 && z < 2000.0 {
        return z + 1.0;
    }
    let hm_fn: extern "C" fn(f32, f32) -> f32 =
        unsafe { core::mem::transmute(base + g::HEIGHTMAP_HEIGHT) };
    let h = hm_fn(x, y);
    if h.is_finite() && h != 0.0 && h > -200.0 && h < 2000.0 {
        return h + 2.0;
    }
    fallback_z.max(20.0)
}

// =============================================================================
// RAGE 9 Script Command Invoker & Handles
// =============================================================================

#[repr(C)]
struct CmdCtx {
    args: *mut u64,
    result: *mut u64,
    arg_count: u32,
    result_count: u32,
}

/// Invokes a verified RAGE 9 script command handler with up to 16 arg slots.
pub unsafe fn call_command(base: usize, handler_rva: usize, args: &[u64], result_slots: u32) -> [u64; 4] {
    let mut arg_buf = [0u64; 16];
    let n = args.len().min(16);
    arg_buf[..n].copy_from_slice(&args[..n]);
    let mut res_buf = [0u64; 4];
    let mut ctx = CmdCtx {
        args: arg_buf.as_mut_ptr(),
        result: res_buf.as_mut_ptr(),
        arg_count: n as u32,
        result_count: result_slots.min(4),
    };
    let f: extern "C" fn(*mut CmdCtx) = unsafe { core::mem::transmute(base + handler_rva) };
    f(&mut ctx);
    res_buf
}

/// Converts a live `CEntity*` into its 16-byte script handle.
pub unsafe fn script_handle(base: usize, ent: usize) -> [u64; 2] {
    let f: extern "C" fn(usize, *mut [u64; 2], i32) =
        unsafe { core::mem::transmute(base + g::ENTITY_TO_SCRIPT_HANDLE) };
    let mut h = [0u64; 2];
    f(ent, &mut h, 2);
    h
}

/// Entity heading in radians (`atan2(-fx, fy)` matching GTA world axes).
pub unsafe fn heading(ent: usize) -> f32 {
    let f = ent + g::entity::FORWARD;
    let fx = unsafe { rd::<f32>(f) };
    let fy = unsafe { rd::<f32>(f + 4) };
    (-fx).atan2(fy)
}

/// Basis vectors `[right, forward, up]` from a heading in radians.
pub fn basis_from_heading(h: f32) -> [Vec3; 3] {
    let (s, c) = h.sin_cos();
    let forward = Vec3::new(-s, c, 0.0);
    let right = Vec3::new(c, s, 0.0);
    let up = Vec3::new(0.0, 0.0, 1.0);
    [right, forward, up]
}

/// Turns a ped through its `SetHeading` vtable slot.
pub unsafe fn set_ped_heading(ped: usize, h: f32) {
    let vt = unsafe { rd::<usize>(ped) };
    if !plausible(vt) {
        return;
    }
    let slot = unsafe { rd::<usize>(vt + g::VT_SET_HEADING) };
    if !plausible(slot) {
        return;
    }
    let f: extern "C" fn(usize, f32) = unsafe { core::mem::transmute(slot) };
    f(ped, h);
}

/// Sets whether a ped can ragdoll (`can = false` disables ragdoll).
pub unsafe fn set_can_ragdoll(base: usize, ped: usize, can: bool) {
    let h = unsafe { script_handle(base, ped) };
    if h[0] != 0 {
        let _ = unsafe { call_command(base, g::cmd::SET_PED_CAN_RAGDOLL, &[h[0], h[1], u64::from(can)], 0) };
    }
}

// =============================================================================
// Pools, Localized Text & Model Streaming
// =============================================================================

unsafe fn pool_parts(base: usize, global_rva: usize) -> Option<(usize, usize, usize, usize)> {
    let p = unsafe { rd::<usize>(base + global_rva) };
    if !plausible(p) {
        return None;
    }
    let storage = unsafe { rd::<usize>(p + g::pool::STORAGE) };
    let stride = unsafe { rd::<u32>(p + g::pool::STRIDE) } as usize;
    let cap = (unsafe { rd::<u32>(p + g::pool::CAPACITY) } as usize).min(1 << 17);
    (plausible(storage) && stride != 0).then_some((p, storage, stride, cap))
}

/// Returns the `(index | generation)` slot of a live entity in a pool, or `None` if stale.
pub unsafe fn pool_slot_of(base: usize, global_rva: usize, ptr: usize) -> Option<u32> {
    let (p, storage, stride, cap) = unsafe { pool_parts(base, global_rva) }?;
    if ptr < storage || !(ptr - storage).is_multiple_of(stride) {
        return None;
    }
    let idx = (ptr - storage) / stride;
    if idx >= cap {
        return None;
    }
    let flags = unsafe { rd::<usize>(p + g::pool::FLAGS) };
    if !plausible(flags) {
        return None;
    }
    let f = unsafe { rd::<u32>(flags + 4 * idx) };
    let mask = unsafe { rd::<u32>(p + g::pool::LIVE_MASK) };
    ((mask & !f) == 0).then_some(idx as u32 | (f & g::pool::GENERATION_MASK))
}

/// Localized display text for a game text label hash.
pub unsafe fn text(base: usize, label: u32) -> Option<String> {
    if label == 0 {
        return None;
    }
    let f: extern "C" fn(u32, u8) -> *const u8 =
        unsafe { core::mem::transmute(base + g::TEXT_GET_STRING) };
    let p = f(label, 1);
    if p.is_null() {
        return None;
    }
    let bytes = unsafe {
        let mut n = 0usize;
        while n < 128 && *p.add(n) != 0 {
            n += 1;
        }
        core::slice::from_raw_parts(p, n)
    };
    (!bytes.is_empty()).then(|| String::from_utf8_lossy(bytes).into_owned())
}

#[derive(Clone, Debug)]
pub struct VehicleCatalogEntry {
    pub hash: u64,
    pub name: String,
    pub make: String,
}

/// Reads every vehicle model defined by the game with its localized name and make.
pub unsafe fn vehicle_catalog(base: usize) -> Vec<VehicleCatalogEntry> {
    let Some((p, storage, stride, cap)) = (unsafe { pool_parts(base, g::VEHICLE_MODEL_POOL) }) else {
        return Vec::new();
    };
    let flags = unsafe { rd::<usize>(p + g::pool::FLAGS) };
    if !plausible(flags) {
        return Vec::new();
    }
    let mask = unsafe { rd::<u32>(p + g::pool::LIVE_MASK) };
    let mut out = Vec::new();
    for i in 0..cap {
        let f = unsafe { rd::<u32>(flags + 4 * i) };
        if (mask & !f) != 0 {
            continue;
        }
        let mi = storage + stride * i;
        let kind = unsafe { rd::<u8>(mi + g::archetype::MODEL_TYPE) } & g::archetype::MODEL_TYPE_MASK;
        if kind != g::archetype::TYPE_VEHICLE {
            continue;
        }
        let hash = unsafe { rd::<u64>(mi + g::archetype::MODEL_HASH) };
        let name_lbl = unsafe { rd::<u32>(mi + g::vehicle_model::NAME_LABEL) };
        let make_lbl = unsafe { rd::<u32>(mi + g::vehicle_model::MAKE_LABEL) };
        let raw_name = unsafe { text(base, name_lbl) }
            .map(|s| s.trim().replace('\0', ""))
            .filter(|s| !s.is_empty());
        let make = unsafe { text(base, make_lbl) }
            .map(|s| s.trim().replace('\0', ""))
            .unwrap_or_default();
        let name = raw_name.unwrap_or_else(|| {
            if !make.is_empty() {
                format!("{make} #{:04X}", (hash & 0xFFFF) as u16)
            } else {
                format!("Vehículo #{:08X}", hash as u32)
            }
        });
        out.push(VehicleCatalogEntry { hash, name, make });
    }
    // Disambiguate colliding display names so no two rows look identical.
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for v in &out {
        *counts.entry(v.name.to_ascii_lowercase()).or_insert(0) += 1;
    }
    for v in &mut out {
        if counts.get(&v.name.to_ascii_lowercase()).copied().unwrap_or(0) > 1 {
            if !v.make.is_empty() && !v.name.to_ascii_lowercase().contains(&v.make.to_ascii_lowercase()) {
                v.name = format!("{} ({} #{:04X})", v.name, v.make, (v.hash & 0xFFFF) as u16);
            } else {
                v.name = format!("{} (#{:04X})", v.name, (v.hash & 0xFFFF) as u16);
            }
        }
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    out
}

/// Looks up a 64-bit model hash -> `(model_id, kind)`.
pub unsafe fn lookup_model(base: usize, hash: u64) -> Option<(u32, u8)> {
    let f: extern "C" fn(u64, *mut u32, u8) -> usize =
        unsafe { core::mem::transmute(base + g::GET_ARCHETYPE_FROM_HASH) };
    let mut id = g::archetype::INVALID_MODEL_ID;
    let arch = f(hash, &mut id, 0);
    if !plausible(arch) || (id & g::archetype::INVALID_MODEL_ID) == g::archetype::INVALID_MODEL_ID {
        return None;
    }
    let kind = unsafe { rd::<u8>(arch + g::archetype::MODEL_TYPE) } & g::archetype::MODEL_TYPE_MASK;
    Some((id, kind))
}

pub unsafe fn model_loaded(base: usize, id: u32) -> bool {
    let f: extern "C" fn(u32) -> u8 = unsafe { core::mem::transmute(base + g::HAS_MODEL_LOADED) };
    f(id) != 0
}

pub unsafe fn request_model(base: usize, id: u32) -> u16 {
    #[repr(C, align(16))]
    struct Zero16([u8; 16]);
    let f: extern "C" fn(*mut u16, *const u32, usize, *const u32, u8, u8, u8, *const Zero16) =
        unsafe { core::mem::transmute(base + g::MODEL_REQUEST) };
    let mut word = 0u16;
    let zero = 0u32;
    let extra = Zero16([0; 16]);
    f(
        &mut word,
        &id,
        base + g::MODEL_REQUEST_DEFAULTS,
        &zero,
        g::model_request::FLAGS_SCRIPT,
        1,
        0,
        &extra,
    );
    word
}

pub unsafe fn model_request_loaded(base: usize, word: u16) -> bool {
    if (word & g::model_request::INDEX_MASK) == 0 {
        return false;
    }
    let f: extern "C" fn(*const u16) -> u8 =
        unsafe { core::mem::transmute(base + g::MODEL_REQUEST_LOADED) };
    f(&word) != 0
}

pub unsafe fn release_model_request(base: usize, mut word: u16) {
    if (word & g::model_request::INDEX_MASK) == 0 {
        return;
    }
    let f: extern "C" fn(*mut u16) =
        unsafe { core::mem::transmute(base + g::MODEL_REQUEST_RELEASE) };
    f(&mut word);
}

// =============================================================================
// Vehicle Spawning & Controls
// =============================================================================

#[repr(C, align(32))]
pub struct VehicleParams([u8; g::vehicle_params::SIZE]);

impl VehicleParams {
    pub unsafe fn cleanup(mut self: Box<Self>, base: usize) {
        use g::vehicle_params as vp;
        let p = self.0.as_mut_ptr() as usize;
        let sub_dtor: extern "C" fn(usize) =
            unsafe { core::mem::transmute(base + g::VEH_PARAMS_SUB_DTOR) };
        let release: extern "C" fn(usize) =
            unsafe { core::mem::transmute(base + g::VEH_PARAMS_RELEASE) };
        let free: extern "C" fn(usize) = unsafe { core::mem::transmute(base + g::GAME_FREE) };
        unsafe {
            let q = p + vp::SUB_OBJECT;
            wr::<u64>(q + vp::SUB_OBJECT_TAG, vp::SUB_OBJECT_TAG_VALUE);
            sub_dtor(q);
            wr::<u64>(p + vp::BUFFER_A_TAG, vp::BUFFER_A_TAG_VALUE);
            wr::<u32>(p + vp::BUFFER_A_LEN, 0);
            let a = rd::<usize>(p + vp::BUFFER_A);
            if plausible(a) {
                free(a);
            }
            wr::<u32>(p + vp::BUFFER_A_CAP, 0);
            wr::<u64>(p + vp::BUFFER_A, 0);
            release(rd::<usize>(p + vp::RESOURCE));
            wr::<u32>(p + vp::BUFFER_B_LEN, 0);
            let b = rd::<usize>(p + vp::BUFFER_B);
            if plausible(b) {
                free(b);
            }
        }
    }
}

/// Spawns a vehicle of a loaded `model_id` at `at` facing `h`.
pub unsafe fn create_vehicle(
    base: usize,
    model_id: u32,
    at: Vec3,
    h: f32,
) -> Option<(usize, Option<Box<VehicleParams>>)> {
    use g::vehicle_params as vp;
    let ctor: extern "C" fn(usize) = unsafe { core::mem::transmute(base + g::VEH_PARAMS_CTOR) };
    let create: extern "C" fn(usize) -> usize =
        unsafe { core::mem::transmute(base + g::CREATE_VEHICLE_FROM_PARAMS) };
    let register: extern "C" fn(usize, usize, usize, i32) -> u8 =
        unsafe { core::mem::transmute(base + g::WORLD_REGISTER_NEW_ENTITY) };

    let mut params = Box::new(VehicleParams([0; vp::SIZE]));
    let p = params.0.as_mut_ptr() as usize;
    ctor(p);
    let [r, f, u] = basis_from_heading(h);
    unsafe {
        for &(off, v) in vp::DEFAULTS {
            match v {
                vp::Value::U8(x) => wr(p + off, x),
                vp::Value::U16(x) => wr(p + off, x),
                vp::Value::U32(x) => wr(p + off, x),
                vp::Value::F32(x) => wr(p + off, x),
            }
        }
        wr::<u32>(p + vp::MODEL_ID, model_id);
        wr::<u64>(p + vp::KIND, vp::KIND_VALUE);
        wr::<u16>(p + vp::ENTITY_TYPE, vp::ENTITY_TYPE_VALUE);
        for (i, row) in [r, f, u, at].into_iter().enumerate() {
            wr::<[f32; 4]>(p + vp::MATRIX + 16 * i, [row.x, row.y, row.z, 0.0]);
        }
        let counter = base + g::VEHICLE_COUNTER;
        let c = rd::<u32>(counter).wrapping_add(1);
        wr::<u32>(counter, c);
        wr::<u32>(p + vp::COUNTER, c);
        wr::<u8>(p + vp::HAS_VARIATION, 0);
    }
    let veh = create(p);
    if !plausible(veh) {
        unsafe { params.cleanup(base) };
        return None;
    }
    let world = unsafe { rd::<usize>(base + g::WORLD_ENTITY_MANAGER) };
    if plausible(world) && register(world, veh, p, -1) != 0 {
        Some((veh, Some(params)))
    } else {
        unsafe { params.cleanup(base) };
        Some((veh, None))
    }
}

/// Inserts a newly registered entity into the world scene and wakes its physics body.
pub unsafe fn add_entity_to_world_and_wake(base: usize, ent: usize) -> bool {
    if unsafe { rd::<usize>(ent + g::ENTITY_PHYSICS_INST) } == 0 {
        return false;
    }
    let loc = unsafe { rd::<u32>(base + g::WORLD_DEFAULT_LOCATION) };
    let world_add: extern "C" fn(usize, u32, u8, u8) -> u64 =
        unsafe { core::mem::transmute(base + g::WORLD_ADD) };
    let wake: extern "C" fn(usize, usize) = unsafe { core::mem::transmute(base + g::PHYS_WAKE) };
    let _ = world_add(ent, loc, 0, 0);
    wake(ent, base + g::PHYSICS_WORLD);
    true
}

/// Returns the `CVehicle*` the ped is currently inside, if any.
pub unsafe fn ped_vehicle(base: usize, ped: usize) -> Option<usize> {
    let id = unsafe { entity_id(ped) };
    let info_comp: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::PED_COMPONENT_51) };
    let veh_of: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::VEHICLE_FROM_ID) };
    let c = info_comp(id);
    if plausible(c) {
        let info = unsafe { rd::<usize>(c + g::PED_VEHICLE_INFO) };
        if plausible(info)
            && (unsafe { rd::<u8>(info + g::VEHICLE_INFO_FLAGS) } & g::VEHICLE_INFO_IN_VEHICLE) != 0
        {
            let v = veh_of(unsafe { rd::<u32>(info + g::VEHICLE_INFO_VEHICLE_ID) });
            if plausible(v) {
                return Some(v);
            }
        }
    }
    let vc_fn: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::PED_COMPONENT_71) };
    let vc = vc_fn(id);
    if plausible(vc)
        && (unsafe { rd::<u32>(vc + g::PED_VEHCOMP_FLAGS) } & g::PED_VEHCOMP_IN_VEHICLE) != 0
    {
        let v = unsafe { rd::<usize>(vc + g::PED_VEHCOMP_VEHICLE) } & !0xF;
        if plausible(v) && unsafe { pool_slot_of(base, g::VEHICLE_POOL, v) }.is_some() {
            return Some(v);
        }
    }
    None
}

/// Seats a ped inside a vehicle (`seat = 0` for driver).
pub unsafe fn seat_ped(base: usize, ped: usize, veh: usize, seat: u32) -> bool {
    let f: extern "C" fn(usize, usize, u8, u32) =
        unsafe { core::mem::transmute(base + g::PED_INTO_VEHICLE) };
    f(ped, veh, 0, seat);
    (unsafe { ped_vehicle(base, ped) }) == Some(veh)
}

/// Repairs and cleans a vehicle.
pub unsafe fn repair_vehicle(base: usize, veh: usize) {
    let fix: extern "C" fn(usize) = unsafe { core::mem::transmute(base + g::VEHICLE_REQUEST_FIX) };
    fix(veh);
    let get_parts: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::VEHICLE_PART_HEALTH) };
    let parts = get_parts(unsafe { entity_id(veh) });
    if plausible(parts) {
        let count = unsafe { rd::<u32>(parts + g::VEH_PARTS_COUNT) } as usize;
        let list = unsafe { rd::<usize>(parts + g::VEH_PARTS) };
        if plausible(list) {
            let restore: extern "C" fn(usize) =
                unsafe { core::mem::transmute(base + g::VEHICLE_PART_RESTORE) };
            for i in 0..count.min(256) {
                restore(list + g::VEH_PART_SIZE * i);
            }
        }
    }
    let drawable = unsafe { rd::<usize>(veh + g::ENTITY_DRAWABLE) };
    if plausible(drawable) {
        let get_params: extern "C" fn(usize) -> usize =
            unsafe { core::mem::transmute(base + g::ENTITY_SHADER_PARAMS) };
        let params = get_params(drawable);
        if plausible(params) {
            let set_dirt: extern "C" fn(usize, f32, u8) =
                unsafe { core::mem::transmute(base + g::SHADER_SET_DIRT) };
            set_dirt(params, 0.0, 0);
        }
    }
}

/// Flips a vehicle upright on its wheels.
pub unsafe fn flip_upright(base: usize, veh: usize) -> bool {
    let vt = unsafe { rd::<usize>(veh) };
    if !plausible(vt) {
        return false;
    }
    let slot = unsafe { rd::<usize>(vt + g::VT_SET_HEADING) };
    if slot != base + g::CVEHICLE_SET_HEADING {
        return false;
    }
    let h = unsafe { heading(veh) };
    let set_heading: extern "C" fn(usize, f32) = unsafe { core::mem::transmute(slot) };
    set_heading(veh, h);
    let place: extern "C" fn(usize) =
        unsafe { core::mem::transmute(base + g::VEHICLE_PLACE_ON_GROUND) };
    place(veh);
    true
}

/// Boosts a vehicle forward at `speed` m/s.
pub unsafe fn boost_vehicle(base: usize, veh: usize, speed: f32) -> bool {
    let f = unsafe { rd::<[f32; 4]>(veh + g::entity::FORWARD) };
    unsafe { set_velocity(base, veh, Vec3::new(f[0] * speed, f[1] * speed, f[2] * speed)) }
}

/// Makes a vehicle invincible (damage proof) or normal.
pub unsafe fn set_vehicle_invincible(base: usize, veh: usize, on: bool) -> bool {
    let world = unsafe { rd::<usize>(base + g::ECS_WORLD) };
    if !plausible(world) {
        return false;
    }
    let create_hc: extern "C" fn(usize, usize) -> usize =
        unsafe { core::mem::transmute(base + g::HEALTH_COMPONENT_CREATE) };
    let hc = create_hc(world, veh);
    if !plausible(hc) {
        return false;
    }
    let addr = hc + g::VEH_DAMAGE_PROOF;
    let cur = unsafe { rd::<u8>(addr) };
    let next = if on {
        cur | g::VEH_DAMAGE_PROOF_ALL
    } else {
        cur & !g::VEH_DAMAGE_PROOF_ALL
    };
    unsafe { wr::<u8>(addr, next) };
    true
}

/// Turns the vehicle's engine on or off.
pub unsafe fn set_vehicle_engine(base: usize, veh: usize, on: bool) {
    let h = unsafe { script_handle(base, veh) };
    if h[0] != 0 {
        let _ = unsafe {
            call_command(
                base,
                g::cmd::SET_VEHICLE_ENGINE_ON,
                &[h[0], h[1], u64::from(on), 1, u64::from(!on)],
                0,
            )
        };
    }
}

/// Checks whether the vehicle's engine is running.
pub unsafe fn is_vehicle_engine_on(base: usize, veh: usize) -> bool {
    let h = unsafe { script_handle(base, veh) };
    if h[0] == 0 {
        return false;
    }
    let res = unsafe { call_command(base, g::cmd::IS_VEHICLE_ENGINE_ON, &[h[0], h[1]], 1) };
    (res[0] as u32) != 0
}

/// Modifies the vehicle's top speed and power (`percent`: `-99.0..=260.0`).
pub unsafe fn set_vehicle_power(base: usize, veh: usize, percent: f32) {
    let h = unsafe { script_handle(base, veh) };
    if h[0] != 0 {
        let _ = unsafe {
            call_command(
                base,
                g::cmd::MODIFY_VEHICLE_TOP_SPEED,
                &[h[0], h[1], u64::from(percent.clamp(-99.0, 260.0).to_bits())],
                0,
            )
        };
    }
}

/// Reads any live entity's 64-bit model hash from `CEntity::m_pArchetype (+0x20)`.
pub unsafe fn entity_model_hash(ent: usize) -> Option<u64> {
    let arch = unsafe { rd::<usize>(ent + 0x20) };
    if !plausible(arch) {
        return None;
    }
    let hash = unsafe { rd::<u64>(arch + g::archetype::MODEL_HASH) };
    (hash != 0).then_some(hash)
}

/// Safely reads a live vehicle's `(model_hash, localized_name)` from `CEntity::m_pArchetype (+0x20)`.
pub unsafe fn vehicle_model_hash_and_name(base: usize, veh: usize) -> Option<(u64, String)> {
    let arch = unsafe { rd::<usize>(veh + 0x20) };
    if !plausible(arch) {
        return None;
    }
    let kind = unsafe { rd::<u8>(arch + g::archetype::MODEL_TYPE) } & g::archetype::MODEL_TYPE_MASK;
    if kind != g::archetype::TYPE_VEHICLE {
        return None;
    }
    let hash = unsafe { rd::<u64>(arch + g::archetype::MODEL_HASH) };
    if hash == 0 {
        return None;
    }
    let name_lbl = unsafe { rd::<u32>(arch + g::vehicle_model::NAME_LABEL) };
    let make_lbl = unsafe { rd::<u32>(arch + g::vehicle_model::MAKE_LABEL) };
    let name = unsafe { text(base, name_lbl) }.unwrap_or_else(|| format!("Auto {hash:#018x}"));
    let make = unsafe { text(base, make_lbl) }.unwrap_or_default();
    let full = if make.is_empty() {
        name
    } else {
        format!("{make} {name}")
    };
    Some((hash, full))
}

// =============================================================================
// Weapon Catalog, Giving, Equipping & Unlimited Carry
// =============================================================================

#[derive(Clone, Debug)]
pub struct WeaponCatalogEntry {
    pub hash: u32,
    pub name: String,
}

/// Lists all player-usable weapons defined by the game with localized names.
pub unsafe fn weapon_catalog(base: usize) -> Vec<WeaponCatalogEntry> {
    let registry = unsafe { rd::<usize>(base + g::ITEMDEF_REGISTRY) };
    if !plausible(registry) {
        return Vec::new();
    }
    let entries = unsafe { rd::<usize>(registry + g::ITEMDEF_ENTRIES) };
    let count = unsafe { rd::<u16>(registry + g::ITEMDEF_COUNT) } as usize;
    if !plausible(entries) {
        return Vec::new();
    }
    let find_info: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::WEAPON_INFO_FIND) };
    let get_label: extern "C" fn(u32, *mut u32, u8) -> bool =
        unsafe { core::mem::transmute(base + g::ITEMDEF_NAME_LABEL) };
    let mut out = Vec::new();
    for i in 0..count {
        let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
        if unsafe { rd::<u32>(rec + g::ITEMDEF_REC_TYPE) } != g::ITEM_TYPE_WEAPON {
            continue;
        }
        let hash = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_HASH) };
        if g::HIDDEN_WEAPONS.contains(&hash) || find_info(hash) == 0 {
            continue;
        }
        let mut lbl = hash;
        let _ = get_label(hash, &mut lbl, 0);
        let raw_name = unsafe { text(base, lbl) }
            .or_else(|| unsafe { text(base, hash) })
            .map(|s| s.trim().replace('\0', ""))
            .filter(|s| !s.is_empty());
        let name = raw_name.unwrap_or_else(|| format!("Prototipo Táctico #{hash:08X}"));
        out.push(WeaponCatalogEntry { hash, name });
    }
    let mut wcounts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for w in &out {
        *wcounts.entry(w.name.to_ascii_lowercase()).or_insert(0) += 1;
    }
    for w in &mut out {
        if wcounts.get(&w.name.to_ascii_lowercase()).copied().unwrap_or(0) > 1 {
            w.name = format!("{} (#{:04X})", w.name, (w.hash & 0xFFFF) as u16);
        }
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    out
}

/// Enables weapon holding on the ped, adds the weapon with ammo, and tries to equip it.
pub unsafe fn give_weapon(base: usize, ped: usize, hash: u32, ammo: u32) -> bool {
    let h = unsafe { script_handle(base, ped) };
    if h[0] != 0 {
        let enable: extern "C" fn(*const [u64; 2], u64) =
            unsafe { core::mem::transmute(base + g::PED_SET_WEAPONS_ENABLED) };
        enable(&h, 1);
    }
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return false;
    };
    #[repr(C, align(16))]
    struct Block<const N: usize>([u8; N]);
    let mut req = Block([0u8; g::inv::GIVE_REQ_SIZE]);
    let rp = req.0.as_mut_ptr() as usize;
    unsafe {
        wr::<u32>(rp + g::inv::GIVE_WEAPON_HASH, hash);
        wr::<u32>(rp + g::inv::GIVE_REASON, g::inv::REASON_PICKUP);
        wr::<i32>(rp + g::inv::GIVE_AMMO, ammo.min(i32::MAX as u32) as i32);
        wr::<u32>(rp + g::inv::GIVE_SLOT_HINT, g::inv::SLOT_NONE);
    }
    let cb = Block([0u8; g::inv::CALLBACK_SIZE]);
    let mut txn = 0u32;
    let add: extern "C" fn(usize, *mut u32, *const u8, *const u8) =
        unsafe { core::mem::transmute(base + g::INV_ADD_WEAPON) };
    add(inv + g::INV_QUERY, &mut txn, req.0.as_ptr(), cb.0.as_ptr());

    // If the weapon is already in inventory, equip it right away.
    if let Some(item) = unsafe { find_inventory_item(inv, hash) } {
        unsafe { draw_item(base, ped, item) };
        return true;
    }
    txn != 0
}

/// Checks if `hash` is now in the ped's inventory and draws it into their hand.
pub unsafe fn try_equip_weapon(base: usize, ped: usize, hash: u32) -> bool {
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return false;
    };
    let Some(item) = (unsafe { find_inventory_item(inv, hash) }) else {
        return false;
    };
    unsafe { draw_item(base, ped, item) };
    true
}

unsafe fn find_inventory_item(inv: usize, hash: u32) -> Option<usize> {
    let c = unsafe { rd::<usize>(inv + g::inv::CONTAINER) };
    if !plausible(c) {
        return None;
    }
    let n = unsafe { rd::<u32>(c + g::inv::MAP_GROUP_COUNT) } as usize;
    let groups = unsafe { rd::<usize>(c + g::inv::MAP_GROUPS) };
    if !(1..=4096).contains(&n) || !plausible(groups) {
        return None;
    }
    for gi in 0..n {
        let grp = groups + gi * g::inv::MAP_GROUP_SIZE;
        for j in 0..16 {
            if unsafe { rd::<u8>(grp + j) } >= 0x80 {
                continue;
            }
            let item = unsafe { rd::<usize>(grp + 16 + j * 24 + 16) };
            if !plausible(item) {
                continue;
            }
            let def = unsafe { rd::<usize>(item + g::inv::ITEM_DEF) };
            if plausible(def) && unsafe { rd::<u32>(def + g::inv::DEF_HASH) } == hash {
                return Some(item);
            }
        }
    }
    None
}

/// Equips an inventory weapon item into the ped's hand.
pub unsafe fn draw_item(base: usize, ped: usize, item: usize) {
    let id = unsafe { entity_id(ped) };
    let get_eq: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::EQUIP_COMPONENT) };
    let get_wm: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::PED_WEAPON_MGR_COMPONENT) };
    let equip = get_eq(id);
    let wm = get_wm(id);
    let key = (item + g::inv::ITEM_KEY) as *const u8;
    if plausible(equip) && plausible(wm) {
        #[repr(C, align(16))]
        struct Req([u8; g::inv::EQUIP_REQ_SIZE]);
        let mut req = Req([0u8; g::inv::EQUIP_REQ_SIZE]);
        let rp = req.0.as_mut_ptr() as usize;
        let mode = if (unsafe { rd::<u8>(wm + g::WEAPON_MGR_EQUIP_MODE) } & 0x10) != 0 {
            1u32
        } else {
            2u32
        };
        unsafe {
            wr::<u32>(rp, mode);
            wr::<u32>(rp + 4, 3);
            wr::<u8>(rp + 0x0D, 1);
            wr::<u8>(rp + 0x0E, 1);
        }
        let eq_req: extern "C" fn(usize, *const u8, u32, *mut u8) -> u8 =
            unsafe { core::mem::transmute(base + g::EQUIP_REQUEST) };
        if eq_req(equip + g::inv::EQUIP_TARGET, key, 0, req.0.as_mut_ptr()) != 0 {
            return;
        }
    }
    let k0 = unsafe { rd::<u64>(item + g::inv::ITEM_KEY) };
    let k1 = unsafe { rd::<u64>(item + g::inv::ITEM_KEY + 8) };
    let key4: [u32; 4] = [(k0 >> 32) as u32, k0 as u32, (k1 >> 32) as u32, k1 as u32];
    let eq_inv: extern "C" fn(usize, *const u32, i32, i32, u8, u8, i32) =
        unsafe { core::mem::transmute(base + g::EQUIP_INVENTORY_WEAPON) };
    eq_inv(ped, key4.as_ptr(), 0, 0, 0, 1, 0);
}

/// Raises or restores the ped's weapon carry limits (`Unlimited Carry`).
pub unsafe fn set_unlimited_carry(base: usize, ped: usize, on: bool) {
    let Some(inv) = (unsafe { inventory(base, ped) }) else {
        return;
    };
    let q = inv + g::INV_QUERY;
    let limits: [i32; 3] = if on { [32, 32, 32] } else { [1, 2, 2] };
    let maxima: [i32; 2] = if on { [32, 32] } else { [2, 2] };
    unsafe {
        for (i, &off) in g::inv::CARRY_LIMITS.iter().enumerate() {
            wr::<i32>(q + off, limits[i]);
        }
        for (i, &off) in g::inv::CARRY_MAXIMA.iter().enumerate() {
            wr::<i32>(q + off, maxima[i]);
        }
    }
}

// =============================================================================
// Ped Spawning & Character Swap (Jason / Lucia / Mandy / Restore)
// =============================================================================

/// Spawns a ped of a loaded `model_id` at `at` facing `h`.
pub unsafe fn create_ped(base: usize, model_id: u32, at: Vec3, h: f32) -> usize {
    use g::ped_params as pp;
    let init: extern "C" fn(*mut u8, *const u32, *const [f32; 16]) =
        unsafe { core::mem::transmute(base + g::PED_PARAMS_INIT) };
    let create: extern "C" fn(*mut u8) -> usize =
        unsafe { core::mem::transmute(base + g::CREATE_PED_FROM_PARAMS) };
    let post: extern "C" fn(usize, i32, u8) =
        unsafe { core::mem::transmute(base + g::PED_POST_CREATE) };
    let release_ref: extern "C" fn(usize, usize) =
        unsafe { core::mem::transmute(base + g::STREAMING_REF_RELEASE) };

    #[repr(C, align(32))]
    struct Mtx([f32; 16]);
    #[repr(C, align(16))]
    struct Params([u8; pp::SIZE]);

    let [r, f, u] = basis_from_heading(h);
    let m = Mtx([
        r.x, r.y, r.z, 0.0, f.x, f.y, f.z, 0.0, u.x, u.y, u.z, 0.0, at.x, at.y, at.z, 0.0,
    ]);
    let mut params = Params([0u8; pp::SIZE]);
    let id = model_id;
    init(params.0.as_mut_ptr(), &id, &m.0);
    let pb = params.0.as_mut_ptr() as usize;
    unsafe {
        wr::<u16>(pb + pp::KIND, pp::KIND_VALUE);
        wr::<u32>(pb + pp::SOURCE, pp::SOURCE_VALUE);
        wr::<u16>(pb + pp::ENTITY_TYPE, pp::ENTITY_TYPE_VALUE);
        wr::<u8>(pb + pp::FLAG_60, 0);
        wr::<u8>(pb + pp::FLAG_64, 1);
        wr::<u8>(pb + pp::FLAG_69, 1);
    }
    let ped = create(params.0.as_mut_ptr());
    if plausible(ped) {
        post(ped, 0, 0);
    }
    unsafe {
        let r_ptr = rd::<usize>(pb + pp::REF);
        if plausible(r_ptr) {
            release_ref(r_ptr, pb + pp::REF);
        }
        wr::<usize>(pb + pp::REF, 0);
        let obj = rd::<usize>(pb + pp::RELEASE_OBJ);
        if plausible(obj) {
            let vt = rd::<usize>(obj);
            if plausible(vt) {
                let rel: extern "C" fn(usize) =
                    core::mem::transmute(rd::<usize>(vt + pp::RELEASE_OBJ_VT_SLOT));
                rel(obj);
            }
        }
    }
    ped
}

/// Queues a non-player ped for deletion.
pub unsafe fn delete_ped(base: usize, ped: usize) {
    let f: extern "C" fn(usize, u8) = unsafe { core::mem::transmute(base + g::PED_DELETE) };
    f(ped, 0);
}

/// Transfers player control (camera, inputs, wanted level) to `target_ped`.
pub unsafe fn change_player_ped(base: usize, target_ped: usize) -> bool {
    let h = unsafe { script_handle(base, target_ped) };
    if h[0] == 0 {
        return false;
    }
    let res = unsafe {
        call_command(
            base,
            g::cmd::CHANGE_PLAYER_PED,
            &[0, h[0], h[1], 0, 0, 0],
            1,
        )
    };
    (res[0] as u32) != 0 && unsafe { local_ped(base) } == Some(target_ped)
}

/// Fills a 16-byte default look descriptor for `model_id` (`index = 0` is default).
pub unsafe fn ped_default_look(base: usize, model_id: u32, index: u32) -> [u8; 16] {
    let f: extern "C" fn(*mut u8, u32, u32) =
        unsafe { core::mem::transmute(base + g::LOOK_DEFAULT) };
    let mut look = [0u8; 16];
    f(look.as_mut_ptr(), model_id, index);
    look
}

/// Requests streaming of a character look's assets (body, head, hair, outfit).
pub unsafe fn ped_load_look(base: usize, model_id: u32, look: &[u8; 16]) {
    let f: extern "C" fn(*mut u8, u32, *const u8, u8) =
        unsafe { core::mem::transmute(base + g::LOOK_LOAD) };
    // Game's async look loader holds this 0x40-byte state block across frames.
    let state: &'static mut [u8; 0x40] = Box::leak(Box::new([0u8; 0x40]));
    f(state.as_mut_ptr(), model_id, look.as_ptr(), 1);
}

/// Dresses `ped` in `look` once its outfit record is resident. Returns `false` if not ready yet.
pub unsafe fn ped_dress_look(base: usize, ped: usize, look: &[u8; 16]) -> bool {
    let record_of: extern "C" fn(*const u8) -> usize =
        unsafe { core::mem::transmute(base + g::LOOK_OUTFIT_RECORD) };
    let record = record_of(look.as_ptr());
    if !plausible(record) {
        return false;
    }
    let token = unsafe { rd::<u64>(record + g::LOOK_RECORD_TOKEN) };
    let dress: extern "C" fn(u64, *const u8, u8, u64, *const u8, *const u8) -> u8 =
        unsafe { core::mem::transmute(base + g::LOOK_DRESS_PED) };
    let b0 = [0u8; 32];
    let b1 = [0u8; 32];
    dress(ped as u64, look.as_ptr(), 2, token, b0.as_ptr(), b1.as_ptr()) != 0
}

// =============================================================================
// Outfits / Wardrobe (Capture, Strip, Build & Apply)
// =============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutfitItem {
    pub hash: u32,
    pub variant: u32,
}

impl OutfitItem {
    fn slot(self) -> u64 {
        u64::from(self.hash) | (u64::from(self.variant) << 32)
    }
}

pub unsafe fn outfit_release(base: usize, handle: u32) {
    let _ = unsafe { call_command(base, g::cmd::OUTFIT_RELEASE, &[u64::from(handle)], 0) };
}

/// Captures every clothing item the ped is currently wearing (automatically releases temp handle).
pub unsafe fn outfit_capture_items(base: usize, ped: usize) -> Vec<OutfitItem> {
    let h = unsafe { script_handle(base, ped) };
    if h[0] == 0 {
        return Vec::new();
    }
    let outfit = unsafe { call_command(base, g::cmd::OUTFIT_CREATE, &[], 1) }[0] as u32;
    if (outfit & 0xFFFF) == 0xFFFF {
        return Vec::new();
    }
    let ok = unsafe {
        call_command(
            base,
            g::cmd::OUTFIT_CAPTURE_PED,
            &[h[0], h[1], u64::from(outfit)],
            1,
        )
    }[0] as u32
        != 0;
    if !ok {
        unsafe { outfit_release(base, outfit) };
        return Vec::new();
    }
    let lock = base + g::OUTFIT_LOCK;
    let enter: extern "C" fn(usize) = unsafe { core::mem::transmute(base + g::LOCK_ENTER) };
    let leave: extern "C" fn(usize) = unsafe { core::mem::transmute(base + g::LOCK_LEAVE) };
    let lookup: extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(base + g::OUTFIT_LOOKUP) };
    enter(lock);
    let e = lookup(outfit);
    let items = if plausible(e) {
        let n = (unsafe { rd::<u32>(e + g::outfit::ITEM_COUNT) }).min(g::outfit::MAX_ITEMS) as usize;
        let ptr = unsafe { rd::<usize>(e + g::outfit::ITEMS) };
        if plausible(ptr) {
            (0..n)
                .map(|i| OutfitItem {
                    hash: unsafe { rd::<u32>(ptr + 8 * i) },
                    variant: unsafe { rd::<u32>(ptr + 8 * i + 4) },
                })
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    leave(lock);
    unsafe { outfit_release(base, outfit) };
    items
}

/// Strips a single clothing item (by hash) off the ped immediately.
pub unsafe fn ped_strip_item(base: usize, ped: usize, hash: u32) {
    let h = unsafe { script_handle(base, ped) };
    if h[0] != 0 {
        let _ = unsafe {
            call_command(base, g::cmd::PED_STRIP_ITEM, &[h[0], h[1], u64::from(hash)], 0)
        };
    }
}

/// Builds a temporary outfit from `items` and starts streaming it in. Returns the outfit handle.
pub unsafe fn outfit_start_apply(base: usize, items: &[OutfitItem]) -> Option<u32> {
    if items.is_empty() {
        return None;
    }
    let outfit = unsafe { call_command(base, g::cmd::OUTFIT_CREATE, &[], 1) }[0] as u32;
    if (outfit & 0xFFFF) == 0xFFFF {
        return None;
    }
    let mut added = 0usize;
    for &item in items {
        let ok = unsafe {
            call_command(
                base,
                g::cmd::OUTFIT_ADD_ITEM,
                &[u64::from(outfit), item.slot()],
                1,
            )
        }[0] as u32
            != 0;
        if ok {
            added += 1;
        }
    }
    if added == 0 {
        unsafe { outfit_release(base, outfit) };
        return None;
    }
    let done = [0u64; 4];
    let failed = [0u64; 4];
    let req: extern "C" fn(u32, i32, *const u64, *const u64) -> bool =
        unsafe { core::mem::transmute(base + g::OUTFIT_REQUEST) };
    if !req(outfit, g::outfit::OWNER_SCRIPT, done.as_ptr(), failed.as_ptr()) {
        unsafe { outfit_release(base, outfit) };
        return None;
    }
    Some(outfit)
}

unsafe fn outfit_request_id(base: usize, outfit: u32) -> [u64; 2] {
    let r = unsafe { call_command(base, g::cmd::OUTFIT_REQUEST_ID, &[u64::from(outfit)], 2) };
    [r[0], r[1] & 0xFFFF_FFFF]
}

/// Returns true once the streaming outfit request has finished loading.
pub unsafe fn outfit_request_is_loaded(base: usize, outfit: u32) -> bool {
    let id = unsafe { outfit_request_id(base, outfit) };
    let res = unsafe {
        call_command(
            base,
            g::cmd::OUTFIT_REQUEST_IS_LOADED,
            &[id[0], id[1]],
            1,
        )
    };
    (res[0] as u32) != 0
}

/// Applies a loaded outfit handle to `ped`.
pub unsafe fn outfit_apply_loaded(base: usize, ped: usize, outfit: u32) -> bool {
    let h = unsafe { script_handle(base, ped) };
    if h[0] == 0 {
        return false;
    }
    let id = unsafe { outfit_request_id(base, outfit) };
    let res = unsafe {
        call_command(
            base,
            g::cmd::PED_APPLY_OUTFIT_REQUEST,
            &[h[0], h[1], id[0], id[1], 0],
            1,
        )
    };
    (res[0] as u32) != 0
}

#[derive(Clone, Debug)]
pub struct ApparelCatalogEntry {
    pub hash: u32,
    pub type_hash: u32,
    pub name: String,
}

/// Returns the `ITEMDEF_REC_TYPE` for `hash` in `ITEMDEF_REGISTRY`, if present.
pub unsafe fn item_rec_type(base: usize, hash: u32) -> Option<u32> {
    let registry = unsafe { rd::<usize>(base + g::ITEMDEF_REGISTRY) };
    if !plausible(registry) {
        return None;
    }
    let entries = unsafe { rd::<usize>(registry + g::ITEMDEF_ENTRIES) };
    let count = unsafe { rd::<u16>(registry + g::ITEMDEF_COUNT) } as usize;
    if !plausible(entries) || count == 0 {
        return None;
    }
    for i in 0..count {
        let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
        if unsafe { rd::<u32>(rec + g::ITEMDEF_REC_HASH) } == hash {
            return Some(unsafe { rd::<u32>(rec + g::ITEMDEF_REC_TYPE) });
        }
    }
    None
}

/// Returns a localized display name for any `ITEMDEF_REGISTRY` item hash.
/// Checks both swatch label (`mode=0`) and full/parent garment label (`mode=1`).
pub unsafe fn item_name(base: usize, hash: u32) -> String {
    let get_label: extern "C" fn(u32, *mut u32, u8) -> bool =
        unsafe { core::mem::transmute(base + g::ITEMDEF_NAME_LABEL) };
    let mut lbl0 = hash;
    let _ = get_label(hash, &mut lbl0, 0);
    let n0 = unsafe { text(base, lbl0) };
    let mut lbl1 = hash;
    let _ = get_label(hash, &mut lbl1, 1);
    let n1 = if lbl1 != lbl0 { unsafe { text(base, lbl1) } } else { None };
    match (n1, n0) {
        (Some(parent), Some(swatch)) if !parent.eq_ignore_ascii_case(&swatch) => {
            format!("{parent} — {swatch}")
        }
        (Some(parent), _) => parent,
        (None, Some(swatch)) => swatch,
        (None, None) => format!("Prenda {hash:#010x}"),
    }
}

/// Auto-discovers the game's clothing/apparel `ITEMDEF_REC_TYPE` values from the
/// items currently worn by `ped`, then lists all matching apparel items in
/// `ITEMDEF_REGISTRY` with localized parent + swatch names and type hashes.
pub unsafe fn apparel_catalog(base: usize, ped: usize) -> Vec<ApparelCatalogEntry> {
    let registry = unsafe { rd::<usize>(base + g::ITEMDEF_REGISTRY) };
    if !plausible(registry) {
        return Vec::new();
    }
    let entries = unsafe { rd::<usize>(registry + g::ITEMDEF_ENTRIES) };
    let count = unsafe { rd::<u16>(registry + g::ITEMDEF_COUNT) } as usize;
    if !plausible(entries) || count == 0 {
        return Vec::new();
    }
    let worn = unsafe { outfit_capture_items(base, ped) };
    let mut clothing_types: Vec<u32> = vec![0xc228_6f01, 0xb9b4_0a57, 0xa6d4_3a68, 0x8bc1_57a3];
    for i in 0..count {
        let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
        let h = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_HASH) };
        if worn.iter().any(|w| w.hash == h) {
            let ty = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_TYPE) };
            if ty != 0 && ty != g::ITEM_TYPE_WEAPON && !clothing_types.contains(&ty) {
                clothing_types.push(ty);
            }
        }
    }
    if clothing_types.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..count {
        let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
        let ty = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_TYPE) };
        if !clothing_types.contains(&ty) {
            continue;
        }
        let hash = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_HASH) };
        if hash == 0 {
            continue;
        }
        let mut name = unsafe { item_name(base, hash) };
        // Also check if `rec + 0x14` or `rec + 0x18` holds a parent/category text label.
        if !name.contains(" — ") {
            for off in [0x14usize, 0x18, 0x1C, 0x20, 0x24] {
                let cand = unsafe { rd::<u32>(rec + off) };
                if cand != 0 && cand != hash && cand != ty
                    && let Some(cat_txt) = unsafe { text(base, cand) }
                    && cat_txt.len() >= 3
                    && !cat_txt.eq_ignore_ascii_case(&name)
                {
                    name = format!("{cat_txt} — {name}");
                    break;
                }
            }
        }
        out.push(ApparelCatalogEntry {
            hash,
            type_hash: ty,
            name,
        });
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    out.dedup_by_key(|e| e.hash);
    out
}

/// Writes a one-time diagnostic of `ITEMDEF_REGISTRY` types and `PED` archetypes to `modmenu_ped_diag.txt`.
pub unsafe fn dump_ped_and_item_diagnostics(base: usize, out_path: &std::path::Path) {
    use std::collections::BTreeMap;
    let mut out = String::new();

    if let Some((p, storage, stride, cap)) = unsafe { pool_parts(base, g::VEHICLE_MODEL_POOL) } {
        let flags = unsafe { rd::<usize>(p + g::pool::FLAGS) };
        let mask = unsafe { rd::<u32>(p + g::pool::LIVE_MASK) };
        if plausible(flags) {
            out.push_str("=== ARCHETYPES TYPE_PED (kind==6) ===\n");
            let mut ped_count = 0usize;
            for i in 0..cap {
                let f = unsafe { rd::<u32>(flags + 4 * i) };
                if (mask & !f) != 0 {
                    continue;
                }
                let mi = storage + stride * i;
                let kind = unsafe { rd::<u8>(mi + g::archetype::MODEL_TYPE) } & g::archetype::MODEL_TYPE_MASK;
                if kind == g::archetype::TYPE_PED {
                    let hash = unsafe { rd::<u64>(mi + g::archetype::MODEL_HASH) };
                    let name_lbl = unsafe { rd::<u32>(mi + g::vehicle_model::NAME_LABEL) };
                    let nm = unsafe { text(base, name_lbl) }.unwrap_or_default();
                    out.push_str(&format!("{hash:016x}|{nm}\n"));
                    ped_count += 1;
                }
            }
            out.push_str(&format!("TOTAL_TYPE_PED={ped_count}\n\n"));
        }
    }

    let registry = unsafe { rd::<usize>(base + g::ITEMDEF_REGISTRY) };
    if plausible(registry) {
        let entries = unsafe { rd::<usize>(registry + g::ITEMDEF_ENTRIES) };
        let count = unsafe { rd::<u16>(registry + g::ITEMDEF_COUNT) } as usize;
        if plausible(entries) && count > 0 {
            let mut by_type: BTreeMap<u32, (usize, Vec<String>)> = BTreeMap::new();
            let mut keyword_hits = Vec::new();
            for i in 0..count {
                let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
                let ty = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_TYPE) };
                let h = unsafe { rd::<u32>(rec + g::ITEMDEF_REC_HASH) };
                let nm = unsafe { item_name(base, h) };
                let e = by_type.entry(ty).or_insert((0, Vec::new()));
                e.0 += 1;
                if e.1.len() < 4 && !nm.starts_with("Prenda ") {
                    e.1.push(format!("{h:08x}:{nm}"));
                }
                let low = nm.to_ascii_lowercase();
                if ty == 0xa6d4_3a68
                    || ty == 0x8bc1_57a3
                    || (ty == 0xb9b4_0a57 && (low.contains("rubi") || low.contains("onda") || low.contains("ondul") || low.contains("largo") || low.contains("mandy") || low.contains("rostro")))
                    || low.contains("mandy")
                    || low.contains("lucia")
                    || low.contains("jason")
                {
                    keyword_hits.push(format!("{ty:08x}|{h:08x}|{nm}"));
                }
            }
            out.push_str("=== ITEMDEF_REC_TYPE SUMMARY ===\n");
            for (ty, (cnt, samples)) in &by_type {
                out.push_str(&format!("{ty:08x}|count={cnt}|{}\n", samples.join(" ; ")));
            }
            out.push_str("\n=== KEYWORD HITS (mandy/lucia/jason/cabeza/pelo) ===\n");
            for k in keyword_hits {
                out.push_str(&k);
                out.push('\n');
            }
        }
    }
    let _ = std::fs::write(out_path, out);
}

/// Finds the nearest live non-player `CPed*` in `PED_POOL` within `max_dist` meters.
pub unsafe fn nearest_other_ped(base: usize, local_ped: usize, max_dist: f32) -> Option<usize> {
    let (p, storage, stride, cap) = unsafe { pool_parts(base, g::PED_POOL) }?;
    let flags = unsafe { rd::<usize>(p + g::pool::FLAGS) };
    if !plausible(flags) {
        return None;
    }
    let mask = unsafe { rd::<u32>(p + g::pool::LIVE_MASK) };
    let me = unsafe { position(local_ped) };
    let mut best: Option<(f32, usize)> = None;
    let max_d2 = max_dist * max_dist;
    for idx in 0..cap {
        let f = unsafe { rd::<u32>(flags + 4 * idx) };
        if (mask & !f) != 0 {
            continue;
        }
        let ped = storage + idx * stride;
        if ped == local_ped || !plausible(ped) {
            continue;
        }
        let pos = unsafe { position(ped) };
        let dx = pos.x - me.x;
        let dy = pos.y - me.y;
        let dz = pos.z - me.z;
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 > 0.25 && d2 <= max_d2 && best.is_none_or(|(bd, _)| d2 < bd) {
            best = Some((d2, ped));
        }
    }
    best.map(|(_, ped)| ped)
}


