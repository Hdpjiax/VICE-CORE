//! GTAVI_ModCore — Universal, port-agnostic GTA VI Mod Menu Core DLL.
//!
//! Works with ANY Xbox Series PC port (`larp-amd`, `larpcity/larp`, `jaxe`, `MiniXS`, etc.)
//! either placed in `<port>\mods\GTAVI_ModCore.dll` or auto-injected by `GTAVI_ModMenu.exe`.
//! Locates `game_scarlett_master.exe` (1.0.2.1) in memory, places a trampoline detour on
//! `Cheat_ProcessPadInput` (`+0x01BAE8B0`), and serves the shared-memory IPC (`Local\GTAVI_ModMenu_IPC`).

mod engine;
mod game;
mod ipc;
mod modmenu;

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualAlloc, VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

static INITIALIZED: AtomicBool = AtomicBool::new(false);
static TICK_ORIG: AtomicUsize = AtomicUsize::new(0);
static GAME_BASE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn log_line(msg: &str) {
    let dir = modmenu::portable_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("modcore.log");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[GTAVI_ModCore] {msg}");
    }
}

extern "system" fn tick_detour() {
    let orig = TICK_ORIG.load(Ordering::Acquire);
    let base = GAME_BASE.load(Ordering::Acquire);
    if orig != 0 {
        let f: extern "system" fn() = unsafe { core::mem::transmute(orig) };
        f();
    }
    if base != 0 {
        unsafe { modmenu::on_game_tick(base) };
    }
}

fn is_readable(prot: u32) -> bool {
    if (prot & (PAGE_NOACCESS | PAGE_GUARD)) != 0 {
        return false;
    }
    let base_prot = prot & 0xFF;
    matches!(
        base_prot,
        PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY
    )
}

unsafe fn check_candidate_base(base: usize) -> Option<bool> {
    // Check MZ header
    let mz = unsafe { (base as *const u16).read_unaligned() };
    if mz != 0x5A4D {
        return None;
    }
    let e_lfanew = unsafe { ((base + 0x3C) as *const u32).read_unaligned() } as usize;
    if !(0x40..=0x400).contains(&e_lfanew) {
        return None;
    }
    let pe = unsafe { ((base + e_lfanew) as *const u32).read_unaligned() };
    if pe != 0x0000_4550 {
        return None;
    }
    // OptionalHeader.SizeOfImage is at e_lfanew + 0x50 for PE32+
    let size_of_image = unsafe { ((base + e_lfanew + 0x50) as *const u32).read_unaligned() } as usize;
    if size_of_image < 0x0B00_0000 {
        return None;
    }
    // Verify tick hook RVA is committed & readable
    let target = base + game::TICK_HOOK.rva;
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { core::mem::zeroed() };
    let ret = unsafe {
        VirtualQuery(
            target as *const c_void,
            &mut mbi,
            core::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if ret == 0 || mbi.State != MEM_COMMIT || !is_readable(mbi.Protect) {
        return None;
    }
    let mut bytes = [0u8; 7];
    unsafe { core::ptr::copy_nonoverlapping(target as *const u8, bytes.as_mut_ptr(), 7) };
    if bytes == game::TICK_HOOK.entry {
        return Some(true); // Exact clean prologue match!
    }
    if bytes[0] == 0xE9 {
        // Already hooked (e.g. legacy built-in larp hook) — check a second signature: LOCAL_PLAYER_PED is in range
        return Some(false);
    }
    None
}

fn find_game_base() -> Option<(usize, bool)> {
    let mut addr: usize = 0x0001_0000;
    let limit: usize = 0x7FFF_FFFF_0000;
    let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { core::mem::zeroed() };
    while addr < limit {
        let ret = unsafe {
            VirtualQuery(
                addr as *const c_void,
                &mut mbi,
                core::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if ret == 0 || mbi.RegionSize == 0 {
            break;
        }
        let region_base = mbi.BaseAddress as usize;
        if mbi.State == MEM_COMMIT
            && mbi.RegionSize >= 0x1000
            && (region_base & 0xFFFF) == 0
            && is_readable(mbi.Protect)
        {
            if let Some(clean) = unsafe { check_candidate_base(region_base) } {
                return Some((region_base, clean));
            }
        }
        let next = region_base.saturating_add(mbi.RegionSize);
        if next <= addr {
            break;
        }
        addr = next;
    }
    None
}

unsafe fn alloc_near(target: usize) -> Option<usize> {
    let aligned = target & !0xFFFFusize;
    let step: usize = 0x10000;
    // Search within ±1.5 GB so E9 rel32 always fits cleanly
    for k in 1usize..=24000 {
        let delta = k * step;
        for cand in [aligned.wrapping_add(delta), aligned.wrapping_sub(delta)] {
            if cand < 0x10000 || cand > 0x7FFF_0000_0000 {
                continue;
            }
            let diff = (cand as isize).wrapping_sub(target as isize).abs();
            if diff > 0x7000_0000 {
                continue;
            }
            let p = unsafe {
                VirtualAlloc(
                    cand as *const c_void,
                    4096,
                    MEM_COMMIT | MEM_RESERVE,
                    PAGE_EXECUTE_READWRITE,
                )
            };
            if !p.is_null() {
                return Some(p as usize);
            }
        }
    }
    None
}

unsafe fn install_tick_hook(base: usize) -> Result<(), &'static str> {
    let target = base + game::TICK_HOOK.rva;
    let tramp = unsafe { alloc_near(target) }.ok_or("VirtualAlloc near target failed")?;
    let entry = game::TICK_HOOK.entry;
    let tptr = tramp as *mut u8;

    // Trampoline +0: original 7 prologue bytes + FF 25 00 00 00 00 <target+7>
    unsafe {
        core::ptr::copy_nonoverlapping(entry.as_ptr(), tptr, entry.len());
        let j = tptr.add(entry.len());
        *j.add(0) = 0xFF;
        *j.add(1) = 0x25;
        *(j.add(2) as *mut u32) = 0;
        *(j.add(6) as *mut u64) = (target + entry.len()) as u64;

        // Relay +32: FF 25 00 00 00 00 <tick_detour>
        let r = tptr.add(32);
        *r.add(0) = 0xFF;
        *r.add(1) = 0x25;
        *(r.add(2) as *mut u32) = 0;
        *(r.add(6) as *mut u64) = (tick_detour as *const () as usize) as u64;
    }

    TICK_ORIG.store(tramp, Ordering::Release);
    GAME_BASE.store(base, Ordering::Release);

    let rel = ((tramp + 32) as isize - (target + 5) as isize) as i32;
    let mut patch = [0x90u8; 7];
    patch[0] = 0xE9;
    patch[1..5].copy_from_slice(&rel.to_le_bytes());

    let mut old_prot: u32 = 0;
    let ok = unsafe {
        VirtualProtect(
            target as *const c_void,
            entry.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_prot,
        )
    };
    if ok == 0 {
        return Err("VirtualProtect failed");
    }
    unsafe {
        core::ptr::copy_nonoverlapping(patch.as_ptr(), target as *mut u8, entry.len());
        let mut _dummy = 0u32;
        VirtualProtect(target as *const c_void, entry.len(), old_prot, &mut _dummy);
        FlushInstructionCache(GetCurrentProcess(), target as *const c_void, entry.len());
    }
    Ok(())
}

fn init_worker() {
    log_line("Loaded into host process. Scanning for game_scarlett_master.exe (1.0.2.1)...");
    for attempt in 0..300 {
        if let Some((base, clean)) = find_game_base() {
            if !clean {
                log_line(&format!(
                    "Found game_scarlett_master.exe at {base:#x}, but tick RVA is already hooked by host port. Standing down to avoid double-hook."
                ));
                return;
            }
            match unsafe { install_tick_hook(base) } {
                Ok(()) => {
                    log_line(&format!(
                        "SUCCESS: Hooked game_scarlett_master.exe at base={base:#x} (tick +{:#x}) on attempt {attempt}.",
                        game::TICK_HOOK.rva
                    ));
                }
                Err(e) => {
                    log_line(&format!("ERROR: Failed to hook at base={base:#x}: {e}"));
                }
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    log_line("Timed out waiting for game_scarlett_master.exe in process memory.");
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(hinst: HMODULE, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == 1 && !INITIALIZED.swap(true, Ordering::AcqRel) {
        unsafe { DisableThreadLibraryCalls(hinst) };
        let _ = std::thread::Builder::new()
            .name("gtavi-modcore-init".to_owned())
            .spawn(init_worker);
    }
    1
}
