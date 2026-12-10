//! Native in-game **F1 Mod Menu v2.0** for GTA VI (`game_scarlett_master.exe` 1.0.2.1).
//!
//! - Toggled with **F1** (`VK_F1`).
//! - Driven **exclusively by keyboard and mouse** (never reads or consumes gamepad input).
//! - Quick keyboard hotkeys (optional): `F2` NoClip, `F3` TP Waypoint, `F4` Heal, `F5` Repair Vehicle.
//! - 5 tabs: Jugador (incl. Character Swap Jason/Lucia/Mandy & No Ragdoll), Armas (incl. Weapon
//!   Catalog Spawner & Unlimited Carry), Teletransporte (Coords, NoClip, Renamable Favorites),
//!   Hora del Dia, and Vehiculos (Vehicle Spawner with live search + Vehicle Controls).
//! - Auto-saves toggles to `modmenu_config.ini` and favorites to `modmenu_favorites.txt`.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::engine;
use crate::engine::{OutfitItem, Vec3, VehicleCatalogEntry, VehicleParams, WeaponCatalogEntry};
use crate::game as g;
use crate::ipc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F1, VK_F2, VK_F3, VK_F4, VK_F5,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

const COLUMNS: u16 = 80;
const LABEL_COL: u16 = 2;
const VALUE_COL: u16 = 48;
const PICKER_VISIBLE: usize = 10;

// Vice City palette

static OPEN: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<ModMenuState>> = Mutex::new(None);

/// Whether the F1 Mod Menu is currently open (releases mouse capture in `mnk`/`mouse`).
pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Jugador = 0,
    Armas = 1,
    Teletransporte = 2,
    Hora = 3,
    Vehiculos = 4,
    Ropa = 5,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Jugador,
        Tab::Armas,
        Tab::Teletransporte,
        Tab::Hora,
        Tab::Vehiculos,
        Tab::Ropa,
    ];

    fn title(self) -> &'static str {
        match self {
            Tab::Jugador => "[1]Jugador",
            Tab::Armas => "[2]Armas",
            Tab::Teletransporte => "[3]TP",
            Tab::Hora => "[4]Hora",
            Tab::Vehiculos => "[5]Autos",
            Tab::Ropa => "[6]Ropa",
        }
    }

    fn from_index(i: usize) -> Tab {
        Self::ALL[i % Self::ALL.len()]
    }

    fn next(self) -> Tab {
        Self::from_index((self as usize) + 1)
    }

    fn prev(self) -> Tab {
        Self::from_index((self as usize + Self::ALL.len() - 1) % Self::ALL.len())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Normal,
    VehiclePicker,
    WeaponPicker,
    OutfitPicker,
    RenameFavorite(usize),
}

#[derive(Clone, Debug)]
struct Favorite {
    name: String,
    pos: Vec3,
}

#[derive(Clone, Copy, Debug, Default)]
struct Telemetry {
    in_world: bool,
    in_vehicle: bool,
    engine_on: bool,
    pos: Vec3,
    health: f32,
    max_health: f32,
    cash: u32,
    armor_items: u32,
    wanted: u32,
    clock_h: u32,
    clock_m: u32,
}

#[derive(Clone, Debug)]
enum Action {
    HealNow,
    GiveArmor(u32),
    GiveCash(u32),
    SetWanted(u32),
    ClearWanted,
    TeleportTo(Vec3, String),
    TeleportWaypoint,
    SetClock(u32, u32),
    SpawnVehicle(u64, String),
    RepairVehicle,
    FlipVehicle,
    BoostVehicle,
    ToggleEngine,
    GiveWeapon(u32, String),
    SwapCharacter(Option<(u64, String)>),
    BecomeNearestNpc,
    LoadVehicleCatalog,
    LoadWeaponCatalog,
    ScanOutfit,
    StripOutfitItem(u32),
    StripAllOutfit,
    RestoreBaseLook,
    ApplyOutfit(Vec<OutfitItem>, String),
    SaveCurrentOutfit,
    GiveAllWeapons,
    WearApparelItem(u32, u32, String),
    CloneNearestNpcOutfit,
    ExportWornOutfit,
    SaveNamedOutfit(String),
    ApplyNamedOutfit(String),
    RegisterPersonalVehicle(String),
    SummonPersonalVehicle(u64, String, u32, u32),
    ApplyTunePreset(u32, u32),
    VehSuperNitro(f32),
}

struct PendingOutfit {
    handle: u32,
    label: String,
    started: Instant,
}

enum PendingVehicle {
    Streaming {
        model_id: u32,
        req_word: u16,
        name: String,
        started: Instant,
    },
    Waking {
        veh: usize,
        veh_slot: u32,
        name: String,
        started: Instant,
    },
}

enum PendingPedSwap {
    LoadingModel {
        model_id: u32,
        hash: u64,
        req_word: u16,
        name: String,
        donor_outfit: Vec<OutfitItem>,
        save_skin: bool,
        started: Instant,
    },
    SettlingAppearance {
        new_ped: usize,
        new_slot: u32,
        model_id: u32,
        look: [u8; 16],
        hash: u64,
        req_word: u16,
        name: String,
        donor_outfit: Vec<OutfitItem>,
        save_skin: bool,
        frames_left: u8,
        started: Instant,
    },
    ApplyingFallbackOutfit {
        new_ped: usize,
        new_slot: u32,
        hash: u64,
        req_word: u16,
        name: String,
        outfit_handle: u32,
        save_skin: bool,
        started: Instant,
    },
}

struct PendingWeaponEquip {
    hash: u32,
    started: Instant,
}

struct KeptVehParams {
    params: Box<VehicleParams>,
    created: Instant,
}

// SAFETY: VehicleParams is exclusively created, kept, and cleaned up on the single game tick thread.
unsafe impl Send for KeptVehParams {}

const CASH_AMOUNTS: [u32; 4] = [10_000, 100_000, 1_000_000, 5_000_000];
const RUN_SPEEDS: [f32; 5] = [1.0, 1.35, 1.75, 2.25, 3.0];
const JUMP_FORCES: [f32; 4] = [0.0, 12.0, 18.0, 25.0];
const NOCLIP_SPEEDS: [f32; 4] = [12.0, 28.0, 60.0, 120.0];
const VEH_POWER_PCTS: [f32; 3] = [0.0, 50.0, 100.0];

struct ModMenuState {
    tab: Tab,
    view: ViewMode,
    selected: [usize; 6],
    hovered: Option<usize>,
    option_row_start: usize,
    option_count: usize,
    // Search / text input state
    query: String,
    picker_cursor: usize,
    picker_scroll: usize,
    // Catalogs populated on game tick
    vehicles: Vec<VehicleCatalogEntry>,
    weapons: Vec<WeaponCatalogEntry>,
    // Continuous toggles (persisted)
    god_mode: bool,
    infinite_armor: bool,
    infinite_stamina: bool,
    no_ragdoll: bool,
    never_wanted: bool,
    run_speed_idx: usize,
    super_jump_idx: usize,
    infinite_ammo: bool,
    no_reload: bool,
    unlimited_carry: bool,
    noclip: bool,
    noclip_speed_idx: usize,
    freeze_clock: bool,
    vehicle_invincible: bool,
    vehicle_auto_repair: bool,
    vehicle_power_idx: usize,
    hotkeys_enabled: bool,
    // Selectors
    cash_step_idx: usize,
    wanted_target: u32,
    clock_hour_target: u32,
    char_idx: usize, // 0=Jason, 1=Lucia, 2=Mandy, 3=Original
    // Previous applied state for clean restore
    prev_god_mode: bool,
    prev_infinite_stamina: bool,
    prev_no_ragdoll: bool,
    prev_never_wanted: bool,
    prev_run_speed: f32,
    prev_super_jump: bool,
    prev_infinite_ammo: bool,
    prev_no_reload: bool,
    prev_unlimited_carry: bool,
    prev_freeze_clock: bool,
    prev_vehicle_invincible: bool,
    prev_vehicle_power: f32,
    jump_boosted: bool,
    // Async tick tasks
    queue: Vec<Action>,
    pending_vehicle: Option<PendingVehicle>,
    pending_swap: Option<PendingPedSwap>,
    pending_equip: Option<PendingWeaponEquip>,
    pending_outfit: Option<PendingOutfit>,
    kept_veh_params: Vec<KeptVehParams>,
    swap_original: Option<(usize, u32)>,
    swap_current: Option<(usize, u32)>,
    saved_skin_hash: u64,
    saved_skin_name: String,
    last_auto_skin_at: Option<Instant>,
    // Wardrobe / Outfits state
    outfit_items: Vec<(OutfitItem, bool)>, // (item, currently_worn)
    outfit_original: Vec<OutfitItem>,
    outfit_saved: Vec<OutfitItem>,
    // Telemetry & timers
    telemetry: Telemetry,
    last_telemetry_at: Option<Instant>,
    last_noclip_tick: Option<Instant>,
    // Persistence
    favorites: Vec<Favorite>,
    loaded_disk: bool,
    toast: Option<(String, Instant)>,
    // Personal / legalized vehicles (cloned keys, no tracker / no theft police)
    owned_vehicles: Vec<(usize, u32)>,
    pending_summon_tune: Option<(u32, u32)>,
    was_in_owned_veh: bool,
}

impl Default for ModMenuState {
    fn default() -> Self {
        Self {
            tab: Tab::Jugador,
            view: ViewMode::Normal,
            selected: [0; 6],
            hovered: None,
            option_row_start: 0,
            option_count: 0,
            query: String::new(),
            picker_cursor: 0,
            picker_scroll: 0,
            vehicles: Vec::new(),
            weapons: Vec::new(),
            god_mode: false,
            infinite_armor: false,
            infinite_stamina: false,
            no_ragdoll: false,
            never_wanted: false,
            run_speed_idx: 0,
            super_jump_idx: 0,
            infinite_ammo: false,
            no_reload: false,
            unlimited_carry: false,
            noclip: false,
            noclip_speed_idx: 1,
            freeze_clock: false,
            vehicle_invincible: false,
            vehicle_auto_repair: false,
            vehicle_power_idx: 0,
            hotkeys_enabled: true,
            cash_step_idx: 1,
            wanted_target: 0,
            clock_hour_target: 12,
            char_idx: 2, // Mandy ready at 1 click!
            prev_god_mode: false,
            prev_infinite_stamina: false,
            prev_no_ragdoll: false,
            prev_never_wanted: false,
            prev_run_speed: 1.0,
            prev_super_jump: false,
            prev_infinite_ammo: false,
            prev_no_reload: false,
            prev_unlimited_carry: false,
            prev_freeze_clock: false,
            prev_vehicle_invincible: false,
            prev_vehicle_power: 0.0,
            jump_boosted: false,
            queue: Vec::new(),
            pending_vehicle: None,
            pending_swap: None,
            pending_equip: None,
            pending_outfit: None,
            kept_veh_params: Vec::new(),
            swap_original: None,
            swap_current: None,
            saved_skin_hash: 0,
            saved_skin_name: String::new(),
            last_auto_skin_at: None,
            outfit_items: Vec::new(),
            outfit_original: Vec::new(),
            outfit_saved: Vec::new(),
            telemetry: Telemetry::default(),
            last_telemetry_at: None,
            last_noclip_tick: None,
            favorites: Vec::new(),
            loaded_disk: false,
            toast: None,
            owned_vehicles: Vec::new(),
            pending_summon_tune: None,
            was_in_owned_veh: false,
        }
    }
}

fn with_state<R>(f: impl FnOnce(&mut ModMenuState) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = guard.get_or_insert_with(ModMenuState::default);
    if !s.loaded_disk {
        s.favorites = load_favorites();
        s.outfit_saved = load_saved_outfit();
        s.load_config();
        s.loaded_disk = true;
    }
    f(s)
}

pub fn portable_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("GTAVI_ModMenu");
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from("GTAVI_ModMenu_Data")
}

fn data_file(name: &str) -> PathBuf {
    let dir = portable_data_dir();
    let dst = dir.join(name);
    if !dst.exists() {
        for legacy in [
            r"C:\Users\Administrator\Downloads\larp-amd-4.6\data\7952987A",
            r"D:\Respaldo_C\Downloads\larp-amd-4.6\data\7952987A",
        ] {
            let src = PathBuf::from(legacy).join(name);
            if src.exists() {
                let _ = std::fs::copy(&src, &dst);
                break;
            }
        }
    }
    dst
}

fn load_favorites() -> Vec<Favorite> {
    let Ok(text) = std::fs::read_to_string(data_file("modmenu_favorites.txt")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(4, '|');
        if let (Some(x), Some(y), Some(z), Some(name)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
            && let (Ok(x), Ok(y), Ok(z)) = (
                x.trim().parse::<f32>(),
                y.trim().parse::<f32>(),
                z.trim().parse::<f32>(),
            )
        {
            out.push(Favorite {
                name: name.trim().to_owned(),
                pos: Vec3::new(x, y, z),
            });
        }
    }
    out
}

fn save_favorites(favs: &[Favorite]) {
    let path = data_file("modmenu_favorites.txt");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut out = String::from("# GTA VI F1 Mod Menu - Lugares Favoritos (X|Y|Z|Nombre)\n");
    for f in favs {
        out.push_str(&format!(
            "{:.2}|{:.2}|{:.2}|{}\n",
            f.pos.x, f.pos.y, f.pos.z, f.name
        ));
    }
    let _ = std::fs::write(&path, out);
}

fn load_saved_outfit() -> Vec<OutfitItem> {
    let Ok(text) = std::fs::read_to_string(data_file("modmenu_outfit.txt")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((h, v)) = line.split_once(':')
            && let (Ok(hash), Ok(variant)) = (
                u32::from_str_radix(h.trim(), 16),
                u32::from_str_radix(v.trim(), 16),
            )
        {
            out.push(OutfitItem { hash, variant });
        }
    }
    out
}

fn save_outfit_disk(items: &[OutfitItem]) {
    let path = data_file("modmenu_outfit.txt");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut out = String::from("# GTA VI F1 Mod Menu - Vestuario Guardado (hash:variant hex)\n");
    for it in items {
        out.push_str(&format!("{:08X}:{:08X}\n", it.hash, it.variant));
    }
    let _ = std::fs::write(&path, out);
}

impl ModMenuState {
    fn load_config(&mut self) {
        let Ok(text) = std::fs::read_to_string(data_file("modmenu_config.ini")) else {
            return;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let b = v == "1" || v.eq_ignore_ascii_case("true");
            match k {
                "god_mode" => self.god_mode = b,
                "infinite_armor" => self.infinite_armor = b,
                "infinite_stamina" => self.infinite_stamina = b,
                "no_ragdoll" => self.no_ragdoll = b,
                "never_wanted" => self.never_wanted = b,
                "run_speed_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        self.run_speed_idx = n.min(RUN_SPEEDS.len() - 1);
                    }
                }
                "super_jump_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        self.super_jump_idx = n.min(JUMP_FORCES.len() - 1);
                    }
                }
                "infinite_ammo" => self.infinite_ammo = b,
                "no_reload" => self.no_reload = b,
                "unlimited_carry" => self.unlimited_carry = b,
                "noclip_speed_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        self.noclip_speed_idx = n.min(NOCLIP_SPEEDS.len() - 1);
                    }
                }
                "freeze_clock" => self.freeze_clock = b,
                "vehicle_invincible" => self.vehicle_invincible = b,
                "vehicle_auto_repair" => self.vehicle_auto_repair = b,
                "vehicle_power_idx" => {
                    if let Ok(n) = v.parse::<usize>() {
                        self.vehicle_power_idx = n.min(VEH_POWER_PCTS.len() - 1);
                    }
                }
                "hotkeys_enabled" => self.hotkeys_enabled = b,
                "saved_skin_hash" => {
                    if let Ok(h) = u64::from_str_radix(v.trim_start_matches("0x"), 16) {
                        self.saved_skin_hash = h;
                    }
                }
                "saved_skin_name" => {
                    self.saved_skin_name = v.to_owned();
                }
                _ => {}
            }
        }
    }

    fn save_config(&self) {
        let path = data_file("modmenu_config.ini");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let b = |x: bool| if x { 1 } else { 0 };
        let content = format!(
            "# GTA VI F1 Mod Menu - Configuracion guardada automaticamente\n\
             god_mode={}\n\
             infinite_armor={}\n\
             infinite_stamina={}\n\
             no_ragdoll={}\n\
             never_wanted={}\n\
             run_speed_idx={}\n\
             super_jump_idx={}\n\
             infinite_ammo={}\n\
             no_reload={}\n\
             unlimited_carry={}\n\
             noclip_speed_idx={}\n\
             freeze_clock={}\n\
             vehicle_invincible={}\n\
             vehicle_auto_repair={}\n\
             vehicle_power_idx={}\n\
             hotkeys_enabled={}\n\
             saved_skin_hash={:#018x}\n\
             saved_skin_name={}\n",
            b(self.god_mode),
            b(self.infinite_armor),
            b(self.infinite_stamina),
            b(self.no_ragdoll),
            b(self.never_wanted),
            self.run_speed_idx,
            self.super_jump_idx,
            b(self.infinite_ammo),
            b(self.no_reload),
            b(self.unlimited_carry),
            self.noclip_speed_idx,
            b(self.freeze_clock),
            b(self.vehicle_invincible),
            b(self.vehicle_auto_repair),
            self.vehicle_power_idx,
            b(self.hotkeys_enabled),
            self.saved_skin_hash,
            self.saved_skin_name,
        );
        let _ = std::fs::write(&path, content);
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn filtered_vehicles(&self) -> Vec<usize> {
        let q = self.query.trim().to_ascii_lowercase();
        self.vehicles
            .iter()
            .enumerate()
            .filter(|(_, v)| {
                q.is_empty()
                    || v.name.to_ascii_lowercase().contains(&q)
                    || v.make.to_ascii_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    fn filtered_weapons(&self) -> Vec<usize> {
        let q = self.query.trim().to_ascii_lowercase();
        self.weapons
            .iter()
            .enumerate()
            .filter(|(_, w)| q.is_empty() || w.name.to_ascii_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    fn option_count_for(&self, tab: Tab) -> usize {
        match tab {
            Tab::Jugador => 13,
            Tab::Armas => 5,
            Tab::Teletransporte => 6 + self.favorites.len().min(6),
            Tab::Hora => 8,
            Tab::Vehiculos => 7,
            Tab::Ropa => 6,
        }
    }

    fn cursor(&self) -> usize {
        let count = self.option_count_for(self.tab);
        if count == 0 {
            0
        } else {
            self.selected[self.tab as usize].min(count - 1)
        }
    }

    fn set_cursor(&mut self, idx: usize) {
        let count = self.option_count_for(self.tab);
        if count > 0 {
            self.selected[self.tab as usize] = idx.min(count - 1);
        }
    }

    fn trigger(&mut self, idx: usize, delta: i32) {
        let mut config_changed = false;
        match self.tab {
            Tab::Jugador => match idx {
                0 => {
                    self.god_mode = !self.god_mode;
                    config_changed = true;
                    self.set_toast(if self.god_mode {
                        "God Mode: ACTIVADO (Vida Infinita)"
                    } else {
                        "God Mode: DESACTIVADO"
                    });
                }
                1 => {
                    self.queue.push(Action::HealNow);
                    self.set_toast("Curando vida al maximo...");
                }
                2 => {
                    self.infinite_armor = !self.infinite_armor;
                    config_changed = true;
                    self.set_toast(if self.infinite_armor {
                        "Armadura Infinita: ACTIVADA"
                    } else {
                        "Armadura Infinita: DESACTIVADA"
                    });
                }
                3 => {
                    self.queue.push(Action::GiveArmor(5));
                    self.set_toast("+5 Chalecos de Armadura agregados");
                }
                4 => {
                    self.infinite_stamina = !self.infinite_stamina;
                    config_changed = true;
                    self.set_toast(if self.infinite_stamina {
                        "Estamina Infinita: ACTIVADA"
                    } else {
                        "Estamina Infinita: DESACTIVADA"
                    });
                }
                5 => {
                    self.no_ragdoll = !self.no_ragdoll;
                    config_changed = true;
                    self.set_toast(if self.no_ragdoll {
                        "Sin Ragdoll: ACTIVADO (No te caes)"
                    } else {
                        "Sin Ragdoll: DESACTIVADO"
                    });
                }
                6 => {
                    if delta != 0 {
                        let len = CASH_AMOUNTS.len() as i32;
                        self.cash_step_idx =
                            ((self.cash_step_idx as i32 + delta).rem_euclid(len)) as usize;
                    } else {
                        let amt = CASH_AMOUNTS[self.cash_step_idx];
                        self.queue.push(Action::GiveCash(amt));
                        self.set_toast(format!("+${} agregados al inventario", fmt_num(amt)));
                    }
                }
                7 => {
                    let next = if delta != 0 {
                        (self.wanted_target as i32 + delta).clamp(0, g::WANTED_MAX_LEVEL as i32)
                            as u32
                    } else {
                        (self.wanted_target + 1) % (g::WANTED_MAX_LEVEL + 1)
                    };
                    self.wanted_target = next;
                    if next > 0 && self.never_wanted {
                        self.never_wanted = false;
                        config_changed = true;
                    }
                    self.queue.push(Action::SetWanted(next));
                    self.set_toast(format!("Nivel de busqueda: {} estrellas", next));
                }
                8 => {
                    self.never_wanted = !self.never_wanted;
                    config_changed = true;
                    if self.never_wanted {
                        self.wanted_target = 0;
                        self.queue.push(Action::ClearWanted);
                        self.set_toast("Nunca Buscado: ACTIVADO (Sin policia)");
                    } else {
                        self.set_toast("Nunca Buscado: DESACTIVADO");
                    }
                }
                9 => {
                    let len = RUN_SPEEDS.len() as i32;
                    let step = if delta == 0 { 1 } else { delta };
                    self.run_speed_idx =
                        ((self.run_speed_idx as i32 + step).rem_euclid(len)) as usize;
                    config_changed = true;
                    let spd = RUN_SPEEDS[self.run_speed_idx];
                    self.set_toast(if self.run_speed_idx == 0 {
                        "Super Velocidad: Normal (1.0x)".to_owned()
                    } else {
                        format!("Super Velocidad: {:.2}x", spd)
                    });
                }
                10 => {
                    let len = JUMP_FORCES.len() as i32;
                    let step = if delta == 0 { 1 } else { delta };
                    self.super_jump_idx =
                        ((self.super_jump_idx as i32 + step).rem_euclid(len)) as usize;
                    config_changed = true;
                    self.set_toast(format!("Super Salto: {}", jump_label(self.super_jump_idx)));
                }
                11 => {
                    let total = (g::CHARACTER_MODELS.len() + 1) as i32;
                    if delta != 0 {
                        self.char_idx = ((self.char_idx as i32 + delta).rem_euclid(total)) as usize;
                    } else if let Some(&(name, hash)) = g::CHARACTER_MODELS.get(self.char_idx) {
                        self.queue
                            .push(Action::SwapCharacter(Some((hash, name.to_owned()))));
                        self.set_toast(format!("Cambiando personaje a {name}..."));
                    } else {
                        self.queue.push(Action::SwapCharacter(None));
                        self.set_toast("Volviendo a tu personaje original...");
                    }
                }
                12 => {
                    self.hotkeys_enabled = !self.hotkeys_enabled;
                    config_changed = true;
                    self.set_toast(if self.hotkeys_enabled {
                        "Atajos rapidos F2-F5: ACTIVADOS"
                    } else {
                        "Atajos rapidos F2-F5: DESACTIVADOS"
                    });
                }
                _ => {}
            },
            Tab::Armas => match idx {
                0 => {
                    self.view = ViewMode::WeaponPicker;
                    self.query.clear();
                    self.picker_cursor = 0;
                    self.picker_scroll = 0;
                    if self.weapons.is_empty() {
                        self.queue.push(Action::LoadWeaponCatalog);
                    }
                }
                1 => {
                    self.infinite_ammo = !self.infinite_ammo;
                    config_changed = true;
                    self.set_toast(if self.infinite_ammo {
                        "Municion Infinita: ACTIVADA"
                    } else {
                        "Municion Infinita: DESACTIVADA"
                    });
                }
                2 => {
                    self.no_reload = !self.no_reload;
                    config_changed = true;
                    self.set_toast(if self.no_reload {
                        "Sin Recarga: ACTIVADO"
                    } else {
                        "Sin Recarga: DESACTIVADO"
                    });
                }
                3 => {
                    self.unlimited_carry = !self.unlimited_carry;
                    config_changed = true;
                    self.set_toast(if self.unlimited_carry {
                        "Sin Limite de Carga: ACTIVADO (hasta 32 armas)"
                    } else {
                        "Sin Limite de Carga: DESACTIVADO"
                    });
                }
                4 => {
                    let enable = !(self.infinite_ammo && self.no_reload && self.unlimited_carry);
                    self.infinite_ammo = enable;
                    self.no_reload = enable;
                    self.unlimited_carry = enable;
                    config_changed = true;
                    self.set_toast(if enable {
                        "Armas: Municion + Sin Recarga + Sin Limite ACTIVADOS"
                    } else {
                        "Armas: Todo DESACTIVADO"
                    });
                }
                _ => {}
            },
            Tab::Teletransporte => match idx {
                0 => {
                    self.queue.push(Action::TeleportWaypoint);
                    self.set_toast("Teletransportando al marcador del mapa...");
                }
                1 => {
                    self.noclip = !self.noclip;
                    self.last_noclip_tick = None;
                    self.set_toast(if self.noclip {
                        "NoClip ACTIVADO (WASD + Espacio/Ctrl + Shift)"
                    } else {
                        "NoClip DESACTIVADO"
                    });
                }
                2 => {
                    let len = NOCLIP_SPEEDS.len() as i32;
                    let step = if delta == 0 { 1 } else { delta };
                    self.noclip_speed_idx =
                        ((self.noclip_speed_idx as i32 + step).rem_euclid(len)) as usize;
                    config_changed = true;
                    self.set_toast(format!(
                        "Velocidad NoClip: {}",
                        noclip_speed_label(self.noclip_speed_idx)
                    ));
                }
                3 => {
                    if self.telemetry.in_world {
                        let n = self.favorites.len() + 1;
                        let pos = self.telemetry.pos;
                        let name = format!("Lugar #{n}");
                        self.favorites.push(Favorite {
                            name: name.clone(),
                            pos,
                        });
                        save_favorites(&self.favorites);
                        let new_idx = self.favorites.len() - 1;
                        self.query = name;
                        self.view = ViewMode::RenameFavorite(new_idx);
                        self.set_toast("Escribe un nombre y pulsa Enter (o Esc para dejarlo)");
                    } else {
                        self.set_toast("Entra al mundo del juego para guardar coordenadas");
                    }
                }
                4 => {
                    if !self.favorites.is_empty() {
                        let last = self.favorites.len() - 1;
                        self.query = self.favorites[last].name.clone();
                        self.view = ViewMode::RenameFavorite(last);
                        self.set_toast("Renombrando ultimo favorito: escribe y pulsa Enter");
                    } else {
                        self.set_toast("Guarda un lugar primero para renombrarlo");
                    }
                }
                5 => {
                    if let Some(removed) = self.favorites.pop() {
                        save_favorites(&self.favorites);
                        self.set_toast(format!("Eliminado favorito: {}", removed.name));
                        let max = self.option_count_for(Tab::Teletransporte).saturating_sub(1);
                        self.set_cursor(self.cursor().min(max));
                    } else {
                        self.set_toast("No hay lugares favoritos guardados");
                    }
                }
                fav_row => {
                    let fi = fav_row - 6;
                    if let Some(fav) = self.favorites.get(fi).cloned() {
                        self.queue
                            .push(Action::TeleportTo(fav.pos, fav.name.clone()));
                        self.set_toast(format!("Teletransportando a {}...", fav.name));
                    }
                }
            },
            Tab::Hora => match idx {
                0 => {
                    self.freeze_clock = !self.freeze_clock;
                    config_changed = true;
                    self.set_toast(if self.freeze_clock {
                        "Hora del dia: CONGELADA"
                    } else {
                        "Hora del dia: FLUJO NORMAL"
                    });
                }
                1 => {
                    let step = if delta == 0 { 1 } else { delta };
                    self.clock_hour_target =
                        ((self.clock_hour_target as i32 + step).rem_euclid(24)) as u32;
                    let h = self.clock_hour_target;
                    self.queue.push(Action::SetClock(h, 0));
                    self.set_toast(format!("Hora fijada a {:02}:00", h));
                }
                2 => {
                    self.clock_hour_target = 6;
                    self.queue.push(Action::SetClock(6, 0));
                    self.set_toast("Hora: Amanecer (06:00)");
                }
                3 => {
                    self.clock_hour_target = 9;
                    self.queue.push(Action::SetClock(9, 0));
                    self.set_toast("Hora: Manana (09:00)");
                }
                4 => {
                    self.clock_hour_target = 12;
                    self.queue.push(Action::SetClock(12, 0));
                    self.set_toast("Hora: Mediodia (12:00)");
                }
                5 => {
                    self.clock_hour_target = 18;
                    self.queue.push(Action::SetClock(18, 30));
                    self.set_toast("Hora: Atardecer (18:30)");
                }
                6 => {
                    self.clock_hour_target = 22;
                    self.queue.push(Action::SetClock(22, 30));
                    self.set_toast("Hora: Noche (22:30)");
                }
                7 => {
                    self.clock_hour_target = 0;
                    self.queue.push(Action::SetClock(0, 0));
                    self.set_toast("Hora: Medianoche (00:00)");
                }
                _ => {}
            },
            Tab::Vehiculos => match idx {
                0 => {
                    self.view = ViewMode::VehiclePicker;
                    self.query.clear();
                    self.picker_cursor = 0;
                    self.picker_scroll = 0;
                    if self.vehicles.is_empty() {
                        self.queue.push(Action::LoadVehicleCatalog);
                    }
                }
                1 => {
                    self.queue.push(Action::RepairVehicle);
                    self.set_toast("Reparando y limpiando vehiculo...");
                }
                2 => {
                    self.queue.push(Action::FlipVehicle);
                    self.set_toast("Enderezando vehiculo...");
                }
                3 => {
                    self.queue.push(Action::BoostVehicle);
                    self.set_toast("TURBO BOOST!");
                }
                4 => {
                    self.vehicle_invincible = !self.vehicle_invincible;
                    config_changed = true;
                    self.set_toast(if self.vehicle_invincible {
                        "Vehiculo Invencible: ACTIVADO"
                    } else {
                        "Vehiculo Invencible: DESACTIVADO"
                    });
                }
                5 => {
                    let len = VEH_POWER_PCTS.len() as i32;
                    let step = if delta == 0 { 1 } else { delta };
                    self.vehicle_power_idx =
                        ((self.vehicle_power_idx as i32 + step).rem_euclid(len)) as usize;
                    config_changed = true;
                    self.set_toast(format!(
                        "Potencia de vehiculo: {}",
                        veh_power_label(self.vehicle_power_idx)
                    ));
                }
                6 => {
                    self.queue.push(Action::ToggleEngine);
                    self.set_toast("Cambiando estado del motor...");
                }
                _ => {}
            },
            Tab::Ropa => match idx {
                0 => {
                    self.view = ViewMode::OutfitPicker;
                    self.picker_cursor = 0;
                    self.picker_scroll = 0;
                    self.queue.push(Action::ScanOutfit);
                    self.set_toast("Escaneando prendas del personaje...");
                }
                1 => {
                    self.queue.push(Action::StripAllOutfit);
                    self.set_toast("Quitando toda la ropa...");
                }
                2 => {
                    if !self.outfit_original.is_empty() {
                        let orig = self.outfit_original.clone();
                        for (_, worn) in &mut self.outfit_items {
                            *worn = true;
                        }
                        self.queue
                            .push(Action::ApplyOutfit(orig, "Ropa original restaurada!".to_owned()));
                        self.set_toast("Restaurando vestuario original...");
                    } else {
                        self.set_toast("Abre 'Editar Prendas' primero para guardar respaldo");
                    }
                }
                3 => {
                    self.queue.push(Action::SaveCurrentOutfit);
                    self.set_toast("Guardando vestuario actual...");
                }
                4 => {
                    if !self.outfit_saved.is_empty() {
                        let saved = self.outfit_saved.clone();
                        self.queue.push(Action::ApplyOutfit(
                            saved,
                            "Vestuario guardado aplicado!".to_owned(),
                        ));
                        self.set_toast("Aplicando vestuario guardado...");
                    } else {
                        self.set_toast("No hay vestuario guardado todavia");
                    }
                }
                5 => {
                    self.queue.push(Action::ScanOutfit);
                    self.set_toast("Actualizando lista de prendas...");
                }
                _ => {}
            },
        }
        if config_changed {
            self.save_config();
        }
    }

    fn render(&mut self) {
        // In-game overlay disabled; external WPF GTAVI_ModMenu.exe renders the UI.
        self.option_count = match self.view {
            ViewMode::VehiclePicker => self.filtered_vehicles().len(),
            ViewMode::WeaponPicker => self.filtered_weapons().len(),
            _ => match self.tab {
                Tab::Jugador => 13,
                Tab::Armas => 5,
                Tab::Teletransporte => 6 + self.favorites.len(),
                Tab::Hora => 8,
                Tab::Vehiculos => 8,
                Tab::Ropa => 7,
            },
        };
    }
}

fn jump_label(idx: usize) -> &'static str {
    match idx {
        0 => "OFF",
        1 => "Alto (12)",
        2 => "Muy Alto (18)",
        _ => "Extremo (25)",
    }
}

fn noclip_speed_label(idx: usize) -> &'static str {
    match idx {
        0 => "Lento (12)",
        1 => "Normal (28)",
        2 => "Rapido (60)",
        _ => "Turbo (120)",
    }
}

fn veh_power_label(idx: usize) -> &'static str {
    match idx {
        0 => "Normal",
        1 => "+50%",
        _ => "+100%",
    }
}

fn fmt_num(n: u32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn hit_test(_hwnd: HWND, _mx: i32, _my: i32, _bands: &[()]) -> Option<(usize, u16)> {
    None
}

fn mouse_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam & 0xFFFF) as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

fn is_stepper(tab: Tab, idx: usize) -> bool {
    matches!(
        (tab, idx),
        (Tab::Jugador, 6 | 7 | 9 | 10 | 11)
            | (Tab::Teletransporte, 2)
            | (Tab::Hora, 1)
            | (Tab::Vehiculos, 5)
    )
}

/// In-game F1 overlay is disabled — the external WPF `GTAVI_ModMenu.exe` owns F1 and all UI.
pub fn handle_window_message(
    _hwnd: HWND,
    _message: u32,
    _wparam: WPARAM,
    _lparam: LPARAM,
) -> Option<LRESULT> {
    None
}

#[allow(dead_code)]
fn _unused_legacy_window_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    // F1 toggles the Mod Menu open/closed (yielded to external GTAVI_ModMenu.exe when connected).
    if message == wm::WM_KEYDOWN && wparam as u16 == VK_F1 && (lparam & (1 << 30)) == 0 {
        if ipc::external_app_connected() {
            if OPEN.swap(false, Ordering::AcqRel) {
                // In-game overlay disabled; external WPF Mod Menu owns F1.
            }
            return None;
        }
        let now_open = !OPEN.load(Ordering::Acquire);
        if now_open {
            OPEN.store(true, Ordering::Release);
            with_state(|s| {
                s.hovered = None;
                s.render();
            });
            unsafe {
                wm::ClipCursor(std::ptr::null());
                while wm::ShowCursor(1) < 0 {}
                wm::SetCursor(wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW));
            }
        } else {
            OPEN.store(false, Ordering::Release);
            with_state(|s| {
                s.view = ViewMode::Normal;
            });
            // In-game overlay disabled; external WPF Mod Menu owns F1.
        }
        return Some(0);
    }

    // Optional quick keyboard hotkeys (F2-F5) when F1 menu is closed (never touches gamepad).
    if !is_open() {
        if message == wm::WM_KEYDOWN && (lparam & (1 << 30)) == 0 {
            let vk = wparam as u16;
            if vk == VK_F2 || vk == VK_F3 || vk == VK_F4 || vk == VK_F5 {
                let handled = with_state(|s| {
                    if !s.hotkeys_enabled {
                        return false;
                    }
                    match vk {
                        x if x == VK_F2 => {
                            s.noclip = !s.noclip;
                            s.last_noclip_tick = None;
                            s.set_toast(if s.noclip {
                                "NoClip ACTIVADO [F2]"
                            } else {
                                "NoClip DESACTIVADO [F2]"
                            });
                            true
                        }
                        x if x == VK_F3 => {
                            s.queue.push(Action::TeleportWaypoint);
                            s.set_toast("TP al Marcador [F3]");
                            true
                        }
                        x if x == VK_F4 => {
                            s.queue.push(Action::HealNow);
                            s.set_toast("Vida Curada [F4]");
                            true
                        }
                        x if x == VK_F5 => {
                            s.queue.push(Action::RepairVehicle);
                            s.set_toast("Vehiculo Reparado [F5]");
                            true
                        }
                        _ => false,
                    }
                });
                if handled {
                    return Some(0);
                }
            }
        }
        return None;
    }

    match message {
        wm::WM_SETCURSOR if (lparam & 0xFFFF) == wm::HTCLIENT as isize => {
            unsafe {
                wm::SetCursor(wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW));
            }
            return Some(1);
        }
        wm::WM_MOUSEMOVE => {
            let (mx, my) = mouse_xy(lparam);
            with_state(|s| {
                let hit = hit_test(hwnd, mx, my, &[]);
                let new_hov = hit.and_then(|(row, _)| {
                    if row >= s.option_row_start && row < s.option_row_start + s.option_count {
                        Some(row - s.option_row_start)
                    } else {
                        None
                    }
                });
                if new_hov != s.hovered {
                    s.hovered = new_hov;
                    if let Some(h) = new_hov {
                        match s.view {
                            ViewMode::Normal => s.set_cursor(h),
                            ViewMode::VehiclePicker
                            | ViewMode::WeaponPicker
                            | ViewMode::OutfitPicker => {
                                s.picker_cursor = s.picker_scroll + h;
                            }
                            ViewMode::RenameFavorite(_) => {}
                        }
                    }
                    s.render();
                }
            });
            return Some(0);
        }
        wm::WM_LBUTTONDOWN | wm::WM_RBUTTONDOWN => {
            let is_right = message == wm::WM_RBUTTONDOWN;
            let (mx, my) = mouse_xy(lparam);
            let mut close_now = false;
            with_state(|s| {
                if let Some((row, col)) = hit_test(hwnd, mx, my, &[]) {
                    if row == 0 && col >= COLUMNS - 6 {
                        close_now = true;
                        return;
                    }
                    if row == 1 {
                        let new_tab = if col < 14 {
                            Tab::Jugador
                        } else if col < 25 {
                            Tab::Armas
                        } else if col < 33 {
                            Tab::Teletransporte
                        } else if col < 43 {
                            Tab::Hora
                        } else if col < 54 {
                            Tab::Vehiculos
                        } else {
                            Tab::Ropa
                        };
                        s.view = ViewMode::Normal;
                        s.tab = new_tab;
                        s.hovered = None;
                        s.render();
                        return;
                    }
                    if row >= s.option_row_start && row < s.option_row_start + s.option_count {
                        let vis_idx = row - s.option_row_start;
                        match s.view {
                            ViewMode::Normal => {
                                s.set_cursor(vis_idx);
                                let delta = if is_right {
                                    -1
                                } else if col >= VALUE_COL && col <= VALUE_COL + 4 {
                                    if is_stepper(s.tab, vis_idx) { -1 } else { 0 }
                                } else if col >= VALUE_COL + 12 {
                                    if is_stepper(s.tab, vis_idx) { 1 } else { 0 }
                                } else {
                                    0
                                };
                                s.trigger(vis_idx, delta);
                                s.render();
                            }
                            ViewMode::VehiclePicker => {
                                let filtered = s.filtered_vehicles();
                                let abs_idx = s.picker_scroll + vis_idx;
                                if let Some(&cat_idx) = filtered.get(abs_idx) {
                                    let v = s.vehicles[cat_idx].clone();
                                    s.queue.push(Action::SpawnVehicle(v.hash, v.name.clone()));
                                    s.set_toast(format!("Spawneando {}...", v.name));
                                    s.view = ViewMode::Normal;
                                    s.render();
                                }
                            }
                            ViewMode::WeaponPicker => {
                                let filtered = s.filtered_weapons();
                                let abs_idx = s.picker_scroll + vis_idx;
                                if let Some(&cat_idx) = filtered.get(abs_idx) {
                                    let w = s.weapons[cat_idx].clone();
                                    s.queue.push(Action::GiveWeapon(w.hash, w.name.clone()));
                                    s.set_toast(format!("Entregando {}...", w.name));
                                    s.render();
                                }
                            }
                            ViewMode::OutfitPicker => {
                                let abs_idx = s.picker_scroll + vis_idx;
                                toggle_outfit_item(s, abs_idx);
                                s.render();
                            }
                            ViewMode::RenameFavorite(_) => {}
                        }
                    }
                }
            });
            if close_now {
                OPEN.store(false, Ordering::Release);
                with_state(|s| s.view = ViewMode::Normal);
                // In-game overlay disabled; external WPF Mod Menu owns F1.
            }
            return Some(0);
        }
        wm::WM_LBUTTONUP | wm::WM_RBUTTONUP | wm::WM_MBUTTONDOWN | wm::WM_MBUTTONUP => {
            return Some(0);
        }
        wm::WM_MOUSEWHEEL => {
            let wheel_delta = ((wparam >> 16) as u16) as i16;
            let step = if wheel_delta > 0 { 1 } else { -1 };
            with_state(|s| {
                match s.view {
                    ViewMode::Normal => {
                        let idx = s.cursor();
                        if is_stepper(s.tab, idx) {
                            s.trigger(idx, step);
                        } else if s.option_count > 0 {
                            let next =
                                ((idx as i32 - step).rem_euclid(s.option_count as i32)) as usize;
                            s.set_cursor(next);
                        }
                    }
                    ViewMode::VehiclePicker => {
                        let len = s.filtered_vehicles().len();
                        if len > 0 {
                            s.picker_cursor =
                                ((s.picker_cursor as i32 - step).clamp(0, len as i32 - 1)) as usize;
                        }
                    }
                    ViewMode::WeaponPicker => {
                        let len = s.filtered_weapons().len();
                        if len > 0 {
                            s.picker_cursor =
                                ((s.picker_cursor as i32 - step).clamp(0, len as i32 - 1)) as usize;
                        }
                    }
                    ViewMode::OutfitPicker => {
                        let len = s.outfit_items.len();
                        if len > 0 {
                            s.picker_cursor =
                                ((s.picker_cursor as i32 - step).clamp(0, len as i32 - 1)) as usize;
                        }
                    }
                    ViewMode::RenameFavorite(_) => {}
                }
                s.render();
            });
            return Some(0);
        }
        wm::WM_CHAR => {
            let ch = wparam as u32;
            with_state(|s| {
                if !matches!(
                    s.view,
                    ViewMode::VehiclePicker | ViewMode::WeaponPicker | ViewMode::RenameFavorite(_)
                ) {
                    return;
                }
                if let Some(c) = char::from_u32(ch)
                    && (c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
                    && s.query.len() < 28
                {
                    s.query.push(c);
                    s.picker_cursor = 0;
                    s.picker_scroll = 0;
                    s.render();
                }
            });
            return Some(0);
        }
        wm::WM_KEYDOWN => {
            let vk = wparam as u16;
            let mut close_now = false;
            with_state(|s| match s.view {
                ViewMode::VehiclePicker | ViewMode::WeaponPicker => match vk {
                    x if x == VK_ESCAPE => {
                        s.view = ViewMode::Normal;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == VK_BACK => {
                        s.query.pop();
                        s.picker_cursor = 0;
                        s.picker_scroll = 0;
                        s.render();
                    }
                    x if x == VK_UP => {
                        let len = if s.view == ViewMode::VehiclePicker {
                            s.filtered_vehicles().len()
                        } else {
                            s.filtered_weapons().len()
                        };
                        if len > 0 {
                            s.picker_cursor = (s.picker_cursor + len - 1) % len;
                            s.render();
                        }
                    }
                    x if x == VK_DOWN => {
                        let len = if s.view == ViewMode::VehiclePicker {
                            s.filtered_vehicles().len()
                        } else {
                            s.filtered_weapons().len()
                        };
                        if len > 0 {
                            s.picker_cursor = (s.picker_cursor + 1) % len;
                            s.render();
                        }
                    }
                    x if x == VK_RETURN => {
                        if s.view == ViewMode::VehiclePicker {
                            let filtered = s.filtered_vehicles();
                            if let Some(&cat_idx) = filtered.get(s.picker_cursor) {
                                let v = s.vehicles[cat_idx].clone();
                                s.queue.push(Action::SpawnVehicle(v.hash, v.name.clone()));
                                s.set_toast(format!("Spawneando {}...", v.name));
                                s.view = ViewMode::Normal;
                                s.render();
                            }
                        } else {
                            let filtered = s.filtered_weapons();
                            if let Some(&cat_idx) = filtered.get(s.picker_cursor) {
                                let w = s.weapons[cat_idx].clone();
                                s.queue.push(Action::GiveWeapon(w.hash, w.name.clone()));
                                s.set_toast(format!("Entregando {}...", w.name));
                                s.render();
                            }
                        }
                    }
                    _ => {}
                },
                ViewMode::OutfitPicker => match vk {
                    x if x == VK_ESCAPE => {
                        s.view = ViewMode::Normal;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == VK_UP || x == b'W' as u16 => {
                        let len = s.outfit_items.len();
                        if len > 0 {
                            s.picker_cursor = (s.picker_cursor + len - 1) % len;
                            s.render();
                        }
                    }
                    x if x == VK_DOWN || x == b'S' as u16 => {
                        let len = s.outfit_items.len();
                        if len > 0 {
                            s.picker_cursor = (s.picker_cursor + 1) % len;
                            s.render();
                        }
                    }
                    x if x == VK_RETURN || x == VK_SPACE => {
                        let idx = s.picker_cursor;
                        toggle_outfit_item(s, idx);
                        s.render();
                    }
                    _ => {}
                },
                ViewMode::RenameFavorite(fi) => match vk {
                    x if x == VK_ESCAPE => {
                        s.view = ViewMode::Normal;
                        s.render();
                    }
                    x if x == VK_BACK => {
                        s.query.pop();
                        s.render();
                    }
                    x if x == VK_RETURN => {
                        let name = s.query.trim().to_owned();
                        if !name.is_empty()
                            && let Some(fav) = s.favorites.get_mut(fi)
                        {
                            fav.name = name.clone();
                            save_favorites(&s.favorites);
                            s.set_toast(format!("Favorito renombrado a: {name}"));
                        }
                        s.view = ViewMode::Normal;
                        s.render();
                    }
                    _ => {}
                },
                ViewMode::Normal => match vk {
                    x if x == VK_ESCAPE => {
                        close_now = true;
                    }
                    x if x == VK_UP || x == b'W' as u16 => {
                        let count = s.option_count_for(s.tab);
                        if count > 0 {
                            let cur = s.cursor();
                            s.set_cursor((cur + count - 1) % count);
                            s.hovered = None;
                            s.render();
                        }
                    }
                    x if x == VK_DOWN || x == b'S' as u16 => {
                        let count = s.option_count_for(s.tab);
                        if count > 0 {
                            let cur = s.cursor();
                            s.set_cursor((cur + 1) % count);
                            s.hovered = None;
                            s.render();
                        }
                    }
                    x if x == VK_LEFT || x == b'A' as u16 => {
                        let idx = s.cursor();
                        if is_stepper(s.tab, idx) {
                            s.trigger(idx, -1);
                        } else {
                            s.tab = s.tab.prev();
                            s.hovered = None;
                        }
                        s.render();
                    }
                    x if x == VK_RIGHT || x == b'D' as u16 => {
                        let idx = s.cursor();
                        if is_stepper(s.tab, idx) {
                            s.trigger(idx, 1);
                        } else {
                            s.tab = s.tab.next();
                            s.hovered = None;
                        }
                        s.render();
                    }
                    x if x == VK_RETURN || x == VK_SPACE => {
                        let idx = s.cursor();
                        s.trigger(idx, 0);
                        s.render();
                    }
                    x if x == VK_TAB => {
                        s.tab = s.tab.next();
                        s.hovered = None;
                        s.render();
                    }
                    x if x == b'1' as u16 => {
                        s.tab = Tab::Jugador;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == b'2' as u16 => {
                        s.tab = Tab::Armas;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == b'3' as u16 => {
                        s.tab = Tab::Teletransporte;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == b'4' as u16 => {
                        s.tab = Tab::Hora;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == b'5' as u16 => {
                        s.tab = Tab::Vehiculos;
                        s.hovered = None;
                        s.render();
                    }
                    x if x == b'6' as u16 => {
                        s.tab = Tab::Ropa;
                        s.hovered = None;
                        s.render();
                    }
                    _ => {}
                },
            });
            if close_now {
                OPEN.store(false, Ordering::Release);
                // In-game overlay disabled; external WPF Mod Menu owns F1.
            }
            return Some(0);
        }
        wm::WM_KEYUP | wm::WM_INPUT => {
            return Some(0);
        }
        _ => {}
    }

    None
}

#[inline]
fn key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn toggle_outfit_item(s: &mut ModMenuState, idx: usize) {
    let Some((item, worn)) = s.outfit_items.get_mut(idx) else {
        return;
    };
    let hash = item.hash;
    if *worn {
        *worn = false;
        s.queue.push(Action::StripOutfitItem(hash));
        s.set_toast(format!("Prenda #{} ({hash:08X}) quitada", idx + 1));
    } else {
        *worn = true;
        let active: Vec<OutfitItem> = s
            .outfit_items
            .iter()
            .filter_map(|&(it, w)| w.then_some(it))
            .collect();
        s.queue.push(Action::ApplyOutfit(
            active,
            format!("Prenda #{} ({hash:08X}) puesta!", idx + 1),
        ));
        s.set_toast(format!("Poniendo prenda #{}...", idx + 1));
    }
}

/// Runs on the title's own tick thread inside the `CHEAT_PROCESS_PAD_INPUT` detour.
///
/// # Safety
/// `base` must be the mapped `game_scarlett_master.exe` 1.0.2.1 image base.
pub unsafe fn on_game_tick(base: usize) {
    if !engine::plausible(base) {
        return;
    }

    let (
        actions,
        god_mode,
        prev_god_mode,
        infinite_armor,
        infinite_stamina,
        prev_stamina,
        no_ragdoll,
        prev_no_ragdoll,
        never_wanted,
        prev_never_wanted,
        run_speed,
        prev_run_speed,
        jump_force,
        prev_super_jump,
        infinite_ammo,
        prev_ammo,
        no_reload,
        prev_no_reload,
        unlimited_carry,
        prev_unlimited_carry,
        noclip,
        noclip_speed,
        freeze_clock,
        prev_freeze_clock,
        veh_invincible,
        prev_veh_invincible,
        veh_auto_repair,
        veh_power,
        prev_veh_power,
        want_telemetry,
    ) = {
        let Ok(mut guard) = STATE.try_lock() else {
            return;
        };
        let s = guard.get_or_insert_with(ModMenuState::default);
        if !s.loaded_disk {
            s.favorites = load_favorites();
            s.load_config();
            s.loaded_disk = true;
        }
        poll_ipc(s, base);
        // Clean up expired VehicleParams blocks after 3 seconds.
        let mut i = 0;
        while i < s.kept_veh_params.len() {
            if s.kept_veh_params[i].created.elapsed() >= Duration::from_secs(3) {
                let item = s.kept_veh_params.swap_remove(i);
                unsafe { item.params.cleanup(base) };
            } else {
                i += 1;
            }
        }
        let actions = std::mem::take(&mut s.queue);
        let want_tel = (OPEN.load(Ordering::Acquire) || ipc::external_app_connected())
            && s.last_telemetry_at
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(150));
        (
            actions,
            s.god_mode,
            s.prev_god_mode,
            s.infinite_armor,
            s.infinite_stamina,
            s.prev_infinite_stamina,
            s.no_ragdoll,
            s.prev_no_ragdoll,
            s.never_wanted,
            s.prev_never_wanted,
            RUN_SPEEDS[s.run_speed_idx],
            s.prev_run_speed,
            JUMP_FORCES[s.super_jump_idx],
            s.prev_super_jump,
            s.infinite_ammo,
            s.prev_infinite_ammo,
            s.no_reload,
            s.prev_no_reload,
            s.unlimited_carry,
            s.prev_unlimited_carry,
            s.noclip,
            NOCLIP_SPEEDS[s.noclip_speed_idx],
            s.freeze_clock,
            s.prev_freeze_clock,
            s.vehicle_invincible,
            s.prev_vehicle_invincible,
            s.vehicle_auto_repair,
            VEH_POWER_PCTS[s.vehicle_power_idx],
            s.prev_vehicle_power,
            want_tel,
        )
    };

    // Clock actions & freeze
    for act in &actions {
        if let Action::SetClock(h, m) = *act {
            unsafe { engine::set_clock(base, h, m) };
        }
    }
    if freeze_clock {
        unsafe { engine::set_clock_frozen(base, true) };
    } else if prev_freeze_clock {
        unsafe { engine::set_clock_frozen(base, false) };
    }

    // Catalog loads
    for act in &actions {
        match act {
            Action::LoadVehicleCatalog => {
                let list = unsafe { engine::vehicle_catalog(base) };
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    s.vehicles = list;
                    if OPEN.load(Ordering::Acquire) {
                        s.render();
                    }
                }
            }
            Action::LoadWeaponCatalog => {
                let list = unsafe { engine::weapon_catalog(base) };
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    s.weapons = list;
                    if OPEN.load(Ordering::Acquire) {
                        s.render();
                    }
                }
            }
            _ => {}
        }
    }

    let ped = unsafe { engine::local_ped(base) };

    if let Some(ped) = ped {
        let mut toast_update: Option<String> = None;

        // 1. One-shot queued actions
        for act in actions {
            match act {
                Action::HealNow => {
                    let _ = unsafe { engine::heal(base, ped) };
                    toast_update = Some("Salud restaurada al 100%".to_owned());
                }
                Action::GiveArmor(n) => {
                    let ok = unsafe { engine::give_items(base, ped, g::ITEM_BODY_ARMOR, n) };
                    toast_update = Some(if ok {
                        format!("+{n} chalecos de armadura")
                    } else {
                        "Inventario de armadura lleno".to_owned()
                    });
                }
                Action::GiveCash(amt) => {
                    let mut ok = unsafe { engine::give_items(base, ped, g::ITEM_CURRENCY_CASH, amt) };
                    if !ok && amt > 10_000 {
                        // Retry in 10k chunks in case of per-transaction cap
                        let chunks = (amt / 10_000).min(100);
                        for _ in 0..chunks {
                            if unsafe { engine::give_items(base, ped, g::ITEM_CURRENCY_CASH, 10_000) } {
                                ok = true;
                            } else {
                                break;
                            }
                        }
                    }
                    toast_update = Some(if ok {
                        format!("+${} agregados", fmt_num(amt))
                    } else {
                        "No se pudo agregar dinero ahora".to_owned()
                    });
                }
                Action::SetWanted(lvl) => {
                    if lvl > 0 {
                        unsafe {
                            engine::set_max_wanted_level(base, g::WANTED_MAX_LEVEL);
                            engine::set_ignored_by_police(base, ped, false);
                            engine::set_wanted_level(base, ped, lvl);
                        }
                        toast_update = Some(format!("Nivel de busqueda: {lvl} estrellas"));
                    } else {
                        unsafe { engine::clear_wanted_level(base, ped) };
                        toast_update = Some("Nivel de busqueda limpiado".to_owned());
                    }
                }
                Action::ClearWanted => {
                    unsafe { engine::clear_wanted_level(base, ped) };
                    toast_update = Some("Nivel de busqueda limpiado".to_owned());
                }
                Action::TeleportTo(pos, name) => {
                    unsafe {
                        engine::set_velocity(base, ped, Vec3::new(0.0, 0.0, 0.0));
                        engine::set_ped_position(ped, pos, true);
                    }
                    toast_update = Some(format!("Teletransportado a {name}"));
                }
                Action::TeleportWaypoint => {
                    if let Some((wx, wy)) = unsafe { engine::waypoint(base) } {
                        let cur = unsafe { engine::position(ped) };
                        let wz = unsafe { engine::safe_ground_z(base, wx, wy, cur.z) };
                        unsafe {
                            engine::set_velocity(base, ped, Vec3::new(0.0, 0.0, 0.0));
                            engine::set_ped_position(ped, Vec3::new(wx, wy, wz), true);
                        }
                        toast_update = Some(format!("TP al marcador ({wx:.0}, {wy:.0}, {wz:.0})"));
                    } else {
                        toast_update = Some("Pon un marcador en el mapa primero!".to_owned());
                    }
                }
                Action::SpawnVehicle(hash, name) => {
                    if unsafe { engine::ped_vehicle(base, ped) }.is_some() {
                        toast_update = Some("Bajate de tu vehiculo actual primero!".to_owned());
                    } else if let Some((model_id, _)) = unsafe { engine::lookup_model(base, hash) } {
                        let req_word = if unsafe { engine::model_loaded(base, model_id) } {
                            0
                        } else {
                            unsafe { engine::request_model(base, model_id) }
                        };
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_vehicle = Some(PendingVehicle::Streaming {
                                model_id,
                                req_word,
                                name,
                                started: Instant::now(),
                            });
                        }
                    } else {
                        toast_update = Some("Modelo de vehiculo no disponible".to_owned());
                    }
                }
                Action::RepairVehicle => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        unsafe { engine::repair_vehicle(base, veh) };
                        toast_update = Some("Vehiculo reparado y limpio!".to_owned());
                    } else {
                        toast_update = Some("Subete a un vehiculo primero".to_owned());
                    }
                }
                Action::FlipVehicle => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        let _ = unsafe { engine::flip_upright(base, veh) };
                        toast_update = Some("Vehiculo enderezado!".to_owned());
                    } else {
                        toast_update = Some("Subete a un vehiculo primero".to_owned());
                    }
                }
                Action::BoostVehicle => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        let _ = unsafe { engine::boost_vehicle(base, veh, 50.0) };
                        toast_update = Some("TURBO BOOST!".to_owned());
                    } else {
                        toast_update = Some("Subete a un vehiculo primero".to_owned());
                    }
                }
                Action::ToggleEngine => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        let on = !unsafe { engine::is_vehicle_engine_on(base, veh) };
                        unsafe { engine::set_vehicle_engine(base, veh, on) };
                        toast_update = Some(if on {
                            "Motor: ENCENDIDO".to_owned()
                        } else {
                            "Motor: APAGADO".to_owned()
                        });
                    } else {
                        toast_update = Some("Subete a un vehiculo primero".to_owned());
                    }
                }
                Action::GiveWeapon(hash, name) => {
                    if unsafe { engine::give_weapon(base, ped, hash, 250) } {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_equip = Some(PendingWeaponEquip {
                                hash,
                                started: Instant::now(),
                            });
                        }
                        toast_update = Some(format!("{name} (+250 balas)"));
                    } else {
                        toast_update = Some(
                            "No se pudo agregar (activa Sin Limite de Carga)".to_owned(),
                        );
                    }
                }
                Action::BecomeNearestNpc => {
                    if unsafe { engine::ped_vehicle(base, ped) }.is_some() {
                        toast_update = Some("Bajate del vehiculo primero!".to_owned());
                    } else if let Some(npc) = unsafe { engine::nearest_other_ped(base, ped, 35.0) }
                        && let Some(npc_hash) = unsafe { engine::entity_model_hash(npc) }
                        && let Some((model_id, _)) = unsafe { engine::lookup_model(base, npc_hash) }
                    {
                        let npc_outfit = unsafe { engine::outfit_capture_items(base, npc) };
                        let req_word = if unsafe { engine::model_loaded(base, model_id) } {
                            0
                        } else {
                            unsafe { engine::request_model(base, model_id) }
                        };
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_swap = Some(PendingPedSwap::LoadingModel {
                                model_id,
                                hash: npc_hash,
                                req_word,
                                name: format!("NPC {npc_hash:#010x}"),
                                donor_outfit: npc_outfit,
                                save_skin: false,
                                started: Instant::now(),
                            });
                        }
                    } else {
                        toast_update = Some("No hay NPC cercano compatible".to_owned());
                    }
                }
                Action::SwapCharacter(target) => {
                    if unsafe { engine::ped_vehicle(base, ped) }.is_some() {
                        toast_update = Some("Bajate del vehiculo para cambiar personaje!".to_owned());
                    } else if let Some((hash, name)) = target {
                        let mut donor_outfit = unsafe { engine::outfit_capture_items(base, ped) };
                        if donor_outfit.is_empty() {
                            if let Ok(g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_ref()
                                && !s.outfit_original.is_empty()
                            {
                                donor_outfit = s.outfit_original.clone();
                            }
                        }
                        if donor_outfit.is_empty() {
                            if let Ok(txt) = std::fs::read_to_string(data_file("modmenu_outfit.txt")) {
                                for line in txt.lines() {
                                    let l = line.trim();
                                    if l.is_empty() || l.starts_with('#') { continue; }
                                    if let Some((a, b)) = l.split_once(':')
                                        && let (Ok(h), Ok(v)) = (u32::from_str_radix(a.trim(), 16), u32::from_str_radix(b.trim(), 16))
                                    {
                                        donor_outfit.push(OutfitItem { hash: h, variant: v });
                                    }
                                }
                            }
                        }
                        crate::log_line(&format!(
                            "[Swap] Requesting {name} ({hash:#x}), donor_outfit={}",
                            donor_outfit.len()
                        ));
                        if let Some((model_id, _)) = unsafe { engine::lookup_model(base, hash) } {
                            let req_word = if unsafe { engine::model_loaded(base, model_id) } {
                                0
                            } else {
                                unsafe { engine::request_model(base, model_id) }
                            };
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                s.pending_swap = Some(PendingPedSwap::LoadingModel {
                                    model_id,
                                    hash,
                                    req_word,
                                    name,
                                    donor_outfit,
                                    save_skin: true,
                                    started: Instant::now(),
                                });
                            }
                        } else {
                            toast_update = Some("Modelo de personaje no encontrado".to_owned());
                        }
                    } else {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.saved_skin_hash = 0;
                            s.saved_skin_name.clear();
                            s.save_config();
                        }
                        let (orig, cur) = {
                            if let Ok(g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_ref()
                            {
                                (s.swap_original, s.swap_current)
                            } else {
                                (None, None)
                            }
                        };
                        if let Some((orig_ptr, orig_slot)) = orig
                            && unsafe { engine::pool_slot_of(base, g::PED_POOL, orig_ptr) }
                                == Some(orig_slot)
                        {
                            let pos = unsafe { engine::position(ped) };
                            let h = unsafe { engine::heading(ped) };
                            if unsafe { engine::change_player_ped(base, orig_ptr) } {
                                unsafe {
                                    engine::set_ped_position(orig_ptr, pos, true);
                                    engine::set_ped_heading(orig_ptr, h);
                                }
                                if let Some((cur_ptr, cur_slot)) = cur
                                    && unsafe { engine::pool_slot_of(base, g::PED_POOL, cur_ptr) }
                                        == Some(cur_slot)
                                {
                                    unsafe { engine::delete_ped(base, cur_ptr) };
                                }
                                if let Ok(mut g_st) = STATE.try_lock()
                                    && let Some(s) = g_st.as_mut()
                                {
                                    s.swap_original = None;
                                    s.swap_current = None;
                                }
                                toast_update = Some("Skin restaurado al personaje original!".to_owned());
                            }
                        } else {
                        let (_, lucia_hash) = g::CHARACTER_MODELS[1];
                        let mut donor_outfit = unsafe { engine::outfit_capture_items(base, ped) };
                        if donor_outfit.is_empty() {
                            if let Ok(g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_ref()
                                && !s.outfit_original.is_empty()
                            {
                                donor_outfit = s.outfit_original.clone();
                            }
                        }
                            if let Some((model_id, _)) = unsafe { engine::lookup_model(base, lucia_hash) } {
                                let req_word = if unsafe { engine::model_loaded(base, model_id) } {
                                    0
                                } else {
                                    unsafe { engine::request_model(base, model_id) }
                                };
                                if let Ok(mut g_st) = STATE.try_lock()
                                    && let Some(s) = g_st.as_mut()
                                {
                                    s.pending_swap = Some(PendingPedSwap::LoadingModel {
                                        model_id,
                                        hash: lucia_hash,
                                        req_word,
                                        name: "Lucia".to_owned(),
                                        donor_outfit,
                                        save_skin: false,
                                        started: Instant::now(),
                                    });
                                }
                            } else {
                                toast_update = Some("Skin guardado eliminado".to_owned());
                            }
                        }
                    }
                }
                Action::ScanOutfit => {
                    let items = unsafe { engine::outfit_capture_items(base, ped) };
                    let count = items.len();
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        if s.outfit_original.is_empty() && !items.is_empty() {
                            s.outfit_original = items.clone();
                        }
                        s.outfit_items = items.into_iter().map(|it| (it, true)).collect();
                    }
                    toast_update = Some(format!("Detectadas {count} prendas puestas"));
                }
                Action::StripOutfitItem(hash) => {
                    unsafe { engine::ped_strip_item(base, ped, hash) };
                    let worn = unsafe { export_worn_outfit_disk(base, ped) };
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        s.outfit_items = worn.into_iter().map(|it| (it, true)).collect();
                    }
                    toast_update = Some("Prenda quitada".to_owned());
                }
                Action::StripAllOutfit => {
                    const PROTECTED_BODY: &[u32] = &[0xadb2_06b7, 0x9a20_772d, 0x72c8_3830];
                    let items = unsafe { engine::outfit_capture_items(base, ped) };
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        if s.outfit_original.is_empty() && !items.is_empty() {
                            s.outfit_original = items.clone();
                        }
                    }
                    let mut stripped = 0usize;
                    for it in &items {
                        if PROTECTED_BODY.contains(&it.hash) {
                            continue;
                        }
                        let ty = unsafe { engine::item_rec_type(base, it.hash) };
                        let is_removable_cloth = matches!(ty, Some(0xc228_6f01) | Some(0x8bc1_57a3))
                            || it.hash == 0xb88e_9961;
                        if is_removable_cloth {
                            unsafe { engine::ped_strip_item(base, ped, it.hash) };
                            stripped += 1;
                        }
                    }
                    let worn = unsafe { export_worn_outfit_disk(base, ped) };
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        s.outfit_items = worn.into_iter().map(|it| (it, true)).collect();
                    }
                    toast_update = Some(if stripped > 0 {
                        format!("Quitadas {stripped} prendas (cuerpo protegido)!")
                    } else {
                        "Ya estas en look base (cuerpo protegido)".to_owned()
                    });
                }
                Action::RestoreBaseLook => {
                    if let Some(mhash) = unsafe { engine::entity_model_hash(ped) }
                        && let Some((model_id, _)) = unsafe { engine::lookup_model(base, mhash) }
                    {
                        let look = unsafe { engine::ped_default_look(base, model_id, 0) };
                        unsafe { engine::ped_load_look(base, model_id, &look) };
                        let ok = unsafe { engine::ped_dress_look(base, ped, &look) };
                        let worn = unsafe { export_worn_outfit_disk(base, ped) };
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.outfit_items = worn.into_iter().map(|it| (it, true)).collect();
                        }
                        toast_update = Some(if ok {
                            "Look base restaurado (top + short original)!".to_owned()
                        } else {
                            "Cargando look base, intenta de nuevo en 1s".to_owned()
                        });
                    }
                }
                Action::ApplyOutfit(items, label) => {
                    if let Some(handle) = unsafe { engine::outfit_start_apply(base, &items) } {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            if let Some(old) = s.pending_outfit.replace(PendingOutfit {
                                handle,
                                label,
                                started: Instant::now(),
                            }) {
                                unsafe { engine::outfit_release(base, old.handle) };
                            }
                        }
                    } else {
                        toast_update = Some("No se pudo aplicar ese vestuario".to_owned());
                    }
                }
                Action::SaveCurrentOutfit => {
                    let items = unsafe { engine::outfit_capture_items(base, ped) };
                    if !items.is_empty() {
                        save_outfit_disk(&items);
                        let n = items.len();
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.outfit_saved = items;
                        }
                        toast_update = Some(format!("Vestuario guardado ({n} prendas)!"));
                    } else {
                        toast_update = Some("No se pudieron leer las prendas actuales".to_owned());
                    }
                }
                Action::GiveAllWeapons => {
                    let catalog = {
                        let cached = STATE
                            .try_lock()
                            .ok()
                            .and_then(|g_st| g_st.as_ref().map(|s| s.weapons.clone()))
                            .unwrap_or_default();
                        if cached.is_empty() {
                            let loaded = unsafe { engine::weapon_catalog(base) };
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                s.weapons = loaded.clone();
                            }
                            loaded
                        } else {
                            cached
                        }
                    };
                    unsafe { engine::set_unlimited_carry(base, ped, true) };
                    let mut given = 0usize;
                    for w in &catalog {
                        if unsafe { engine::give_weapon(base, ped, w.hash, 999) } {
                            given += 1;
                        }
                    }
                    toast_update = Some(format!("Arsenal completo entregado ({given} armas)!"));
                }
                Action::WearApparelItem(hash, variant, label) => {
                    let mut items = unsafe { engine::outfit_capture_items(base, ped) };
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        if s.outfit_original.is_empty() && !items.is_empty() {
                            s.outfit_original = items.clone();
                        }
                    }
                    // Real GTA VI default style hash (0x44E21F90 / 1155669136); 0..15 is rejected by OUTFIT_ADD_ITEM.
                    let resolved_var = if variant > 0xFFFF {
                        variant
                    } else {
                        items
                            .iter()
                            .map(|it| it.variant)
                            .find(|&v| v == 0x44E2_1F90)
                            .or_else(|| items.first().map(|it| it.variant))
                            .unwrap_or(0x44E2_1F90)
                    };
                    items.retain(|it| it.hash != hash);
                    items.push(OutfitItem {
                        hash,
                        variant: resolved_var,
                    });
                    if let Some(handle) = unsafe { engine::outfit_start_apply(base, &items) } {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            let msg = if label.is_empty() {
                                format!("Puesto: prenda {hash:#010x}")
                            } else {
                                format!("Puesto: {label}")
                            };
                            if let Some(old) = s.pending_outfit.replace(PendingOutfit {
                                handle,
                                label: msg,
                                started: Instant::now(),
                            }) {
                                unsafe { engine::outfit_release(base, old.handle) };
                            }
                        }
                    } else {
                        toast_update = Some("Esa prenda no es compatible con este personaje".to_owned());
                    }
                }
                Action::CloneNearestNpcOutfit => {
                    if let Some(npc) = unsafe { engine::nearest_other_ped(base, ped, 35.0) } {
                        let npc_items = unsafe { engine::outfit_capture_items(base, npc) };
                        if npc_items.is_empty() {
                            toast_update = Some("El NPC cercano no tiene prendas compatibles".to_owned());
                        } else {
                            let cur = unsafe { engine::outfit_capture_items(base, ped) };
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                if s.outfit_original.is_empty() && !cur.is_empty() {
                                    s.outfit_original = cur;
                                }
                            }
                            if let Some(handle) = unsafe { engine::outfit_start_apply(base, &npc_items) } {
                                if let Ok(mut g_st) = STATE.try_lock()
                                    && let Some(s) = g_st.as_mut()
                                {
                                    if let Some(old) = s.pending_outfit.replace(PendingOutfit {
                                        handle,
                                        label: format!("Outfit de NPC clonado ({} prendas)!", npc_items.len()),
                                        started: Instant::now(),
                                    }) {
                                        unsafe { engine::outfit_release(base, old.handle) };
                                    }
                                }
                            } else {
                                toast_update = Some("No se pudo clonar ese outfit".to_owned());
                            }
                        }
                    } else {
                        toast_update = Some("No hay ningun NPC cerca (35 m)".to_owned());
                    }
                }
                Action::ExportWornOutfit => {
                    let worn = unsafe { export_worn_outfit_disk(base, ped) };
                    let apparel = unsafe { engine::apparel_catalog(base, ped) };
                    if !apparel.is_empty() {
                        let mut abuf = String::new();
                        for a in &apparel {
                            abuf.push_str(&format!("{:08x}|{:08x}|{}\n", a.hash, a.type_hash, a.name.replace('|', " ")));
                        }
                        let _ = std::fs::write(data_file("modmenu_apparel.txt"), abuf);
                    }
                    let count = worn.len();
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        if s.outfit_original.is_empty() && !worn.is_empty() {
                            s.outfit_original = worn.clone();
                        }
                        s.outfit_items = worn.into_iter().map(|it| (it, true)).collect();
                    }
                    toast_update = Some(format!("Vestuario escaneado ({count} puestas, {} en catalogo)", apparel.len()));
                }
                Action::SaveNamedOutfit(name) => {
                    let items = unsafe { engine::outfit_capture_items(base, ped) };
                    if !items.is_empty() {
                        let clean = if name.trim().is_empty() {
                            "Outfit Personalizado".to_owned()
                        } else {
                            name.trim().replace('|', " ")
                        };
                        save_named_outfit_disk(&clean, &items);
                        toast_update = Some(format!("Outfit '{clean}' guardado ({} prendas)!", items.len()));
                    } else {
                        toast_update = Some("No se pudieron leer las prendas actuales".to_owned());
                    }
                }
                Action::ApplyNamedOutfit(name) => {
                    if let Some(items) = load_named_outfit_disk(&name) {
                        let cur = unsafe { engine::outfit_capture_items(base, ped) };
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            if s.outfit_original.is_empty() && !cur.is_empty() {
                                s.outfit_original = cur;
                            }
                        }
                        if let Some(handle) = unsafe { engine::outfit_start_apply(base, &items) } {
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                if let Some(old) = s.pending_outfit.replace(PendingOutfit {
                                    handle,
                                    label: format!("Outfit '{name}' aplicado!"),
                                    started: Instant::now(),
                                }) {
                                    unsafe { engine::outfit_release(base, old.handle) };
                                }
                            }
                        } else {
                            toast_update = Some(format!("No se pudo aplicar '{name}'"));
                        }
                    } else {
                        toast_update = Some(format!("Outfit '{name}' no encontrado"));
                    }
                }
                Action::RegisterPersonalVehicle(alias) => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        let slot = unsafe { engine::pool_slot_of(base, g::VEHICLE_POOL, veh) }.unwrap_or(0);
                        unsafe {
                            engine::clear_wanted_level(base, ped);
                            engine::set_ignored_by_police(base, ped, true);
                            engine::set_vehicle_engine(base, veh, true);
                        }
                        let (mhash, detected_name) = unsafe { engine::vehicle_model_hash_and_name(base, veh) }
                            .unwrap_or((0, "Vehiculo Personal".to_owned()));
                        let clean_alias = if alias.trim().is_empty() {
                            detected_name.clone()
                        } else {
                            alias.trim().replace('|', " ")
                        };
                        let (pwr_pct, inv, auto_rep) = {
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                s.owned_vehicles.retain(|&(v, _)| v != veh);
                                s.owned_vehicles.push((veh, slot));
                                if s.owned_vehicles.len() > 24 {
                                    s.owned_vehicles.remove(0);
                                }
                                s.was_in_owned_veh = true;
                                (VEH_POWER_PCTS[s.vehicle_power_idx] as u32, s.vehicle_invincible, s.vehicle_auto_repair)
                            } else {
                                (0, false, false)
                            }
                        };
                        if mhash != 0 {
                            save_garage_vehicle_disk(mhash, &clean_alias, pwr_pct, inv, auto_rep);
                        }
                        toast_update = Some(format!("🔑 '{clean_alias}' a tu nombre (llaves clonadas y rastreador quitado)!"));
                    } else {
                        toast_update = Some("Subete a un auto primero para registrarlo a tu nombre".to_owned());
                    }
                }
                Action::SummonPersonalVehicle(hash, alias, power_pct, flags) => {
                    if unsafe { engine::ped_vehicle(base, ped) }.is_some() {
                        toast_update = Some("Bajate de tu vehiculo actual para llamar al mecanico!".to_owned());
                    } else if hash == 0 {
                        toast_update = Some("Este auto no tiene hash de modelo guardado".to_owned());
                    } else if let Some((model_id, _)) = unsafe { engine::lookup_model(base, hash) } {
                        let req_word = if unsafe { engine::model_loaded(base, model_id) } {
                            0
                        } else {
                            unsafe { engine::request_model(base, model_id) }
                        };
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_summon_tune = Some((power_pct.min(260), flags));
                            s.pending_vehicle = Some(PendingVehicle::Streaming {
                                model_id,
                                req_word,
                                name: alias,
                                started: Instant::now(),
                            });
                        }
                    } else {
                        toast_update = Some("Modelo de garaje no disponible".to_owned());
                    }
                }
                Action::ApplyTunePreset(power_pct, flags) => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        let inv = (flags & 1) != 0;
                        let auto_rep = (flags & 2) != 0;
                        let eng_on = (flags & 4) != 0;
                        let repair_now = (flags & 8) != 0;
                        let remove_tracker = (flags & 16) != 0;
                        unsafe {
                            if repair_now {
                                engine::repair_vehicle(base, veh);
                            }
                            let _ = engine::set_vehicle_invincible(base, veh, inv);
                            engine::set_vehicle_power(base, veh, (power_pct.min(260)) as f32);
                            if eng_on {
                                engine::set_vehicle_engine(base, veh, true);
                            }
                            if remove_tracker {
                                engine::clear_wanted_level(base, ped);
                                engine::set_ignored_by_police(base, ped, true);
                            }
                        }
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.vehicle_invincible = inv;
                            s.vehicle_auto_repair = auto_rep;
                            if remove_tracker {
                                let slot = unsafe { engine::pool_slot_of(base, g::VEHICLE_POOL, veh) }.unwrap_or(0);
                                s.owned_vehicles.retain(|&(v, _)| v != veh);
                                s.owned_vehicles.push((veh, slot));
                                s.was_in_owned_veh = true;
                            }
                        }
                        toast_update = Some(format!(
                            "🔧 Tuning aplicado: Motor +{}%{}",
                            power_pct.min(100),
                            if inv { " · Blindaje MAX" } else { "" }
                        ));
                    } else {
                        toast_update = Some("Subete a un vehiculo primero para tunearlo!".to_owned());
                    }
                }
                Action::VehSuperNitro(speed) => {
                    if let Some(veh) = unsafe { engine::ped_vehicle(base, ped) } {
                        let _ = unsafe { engine::boost_vehicle(base, veh, speed.clamp(15.0, 120.0)) };
                        toast_update = Some(format!("🚀 NITRO ({:.0} m/s)!", speed.clamp(15.0, 120.0)));
                    } else {
                        toast_update = Some("Subete a un vehiculo primero".to_owned());
                    }
                }
                Action::SetClock(_, _) | Action::LoadVehicleCatalog | Action::LoadWeaponCatalog => {}
            }
        }

        // 2. Progress pending async vehicle spawn
        if let Some(pv) = {
            STATE
                .try_lock()
                .ok()
                .and_then(|mut g_st| g_st.as_mut().and_then(|s| s.pending_vehicle.take()))
        } {
            match pv {
                PendingVehicle::Streaming {
                    model_id,
                    req_word,
                    name,
                    started,
                } => {
                    let loaded = unsafe { engine::model_loaded(base, model_id) }
                        || (req_word != 0
                            && unsafe { engine::model_request_loaded(base, req_word) });
                    if loaded {
                        let pos = unsafe { engine::position(ped) };
                        let h = unsafe { engine::heading(ped) };
                        let [_, fwd, _] = engine::basis_from_heading(h);
                        let at = Vec3::new(pos.x + fwd.x * 5.0, pos.y + fwd.y * 5.0, pos.z + 0.5);
                        if let Some((veh, kept)) =
                            unsafe { engine::create_vehicle(base, model_id, at, h) }
                        {
                            let veh_slot =
                                unsafe { engine::pool_slot_of(base, g::VEHICLE_POOL, veh) }
                                    .unwrap_or(0);
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                if let Some(params) = kept {
                                    s.kept_veh_params.push(KeptVehParams {
                                        params,
                                        created: Instant::now(),
                                    });
                                }
                                s.pending_vehicle = Some(PendingVehicle::Waking {
                                    veh,
                                    veh_slot,
                                    name,
                                    started: Instant::now(),
                                });
                            }
                        } else {
                            toast_update = Some("El juego rechazo crear el vehiculo".to_owned());
                        }
                        if req_word != 0 {
                            unsafe { engine::release_model_request(base, req_word) };
                        }
                    } else if started.elapsed() < Duration::from_secs(6) {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_vehicle = Some(PendingVehicle::Streaming {
                                model_id,
                                req_word,
                                name,
                                started,
                            });
                        }
                    } else {
                        if req_word != 0 {
                            unsafe { engine::release_model_request(base, req_word) };
                        }
                        toast_update = Some(format!("Tiempo agotado cargando {name}"));
                    }
                }
                PendingVehicle::Waking {
                    veh,
                    veh_slot,
                    name,
                    started,
                } => {
                    let alive = unsafe { engine::pool_slot_of(base, g::VEHICLE_POOL, veh) }
                        == Some(veh_slot);
                    if alive && unsafe { engine::add_entity_to_world_and_wake(base, veh) } {
                        let _ = unsafe { engine::seat_ped(base, ped, veh, 0) };
                        let summon_tune = STATE
                            .try_lock()
                            .ok()
                            .and_then(|mut g_st| g_st.as_mut().and_then(|s| s.pending_summon_tune.take()));
                        if let Some((pwr_pct, flags)) = summon_tune {
                            let inv = (flags & 1) != 0;
                            unsafe {
                                engine::repair_vehicle(base, veh);
                                let _ = engine::set_vehicle_invincible(base, veh, inv);
                                engine::set_vehicle_power(base, veh, pwr_pct as f32);
                                engine::set_vehicle_engine(base, veh, true);
                                engine::clear_wanted_level(base, ped);
                            }
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                s.owned_vehicles.retain(|&(v, _)| v != veh);
                                s.owned_vehicles.push((veh, veh_slot));
                                s.was_in_owned_veh = true;
                            }
                            toast_update = Some(format!("📞 Mecanico entrego '{name}' (+{pwr_pct}%)!"));
                        } else {
                            toast_update = Some(format!("{name} spawneado!"));
                        }
                    } else if alive && started.elapsed() < Duration::from_secs(3) {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_vehicle = Some(PendingVehicle::Waking {
                                veh,
                                veh_slot,
                                name,
                                started,
                            });
                        }
                    }
                }
            }
        }

        // 3. Progress pending async character skinchange (3-stage: model -> settle appearance -> fallback outfit if empty)
        let mut finalize_swap: Option<(usize, u32, u64, u16, String, bool)> = None;
        if let Some(ps) = {
            STATE
                .try_lock()
                .ok()
                .and_then(|mut g_st| g_st.as_mut().and_then(|s| s.pending_swap.take()))
        } {
            match ps {
                PendingPedSwap::LoadingModel {
                    model_id,
                    hash,
                    req_word,
                    name,
                    donor_outfit,
                    save_skin,
                    started,
                } => {
                    let loaded = unsafe { engine::model_loaded(base, model_id) }
                        || (req_word != 0
                            && unsafe { engine::model_request_loaded(base, req_word) });
                    if loaded {
                        let pos = unsafe { engine::position(ped) };
                        let h = unsafe { engine::heading(ped) };
                        let [right, _, _] = engine::basis_from_heading(h);
                        let side = Vec3::new(pos.x + right.x * 1.2, pos.y + right.y * 1.2, pos.z);
                        let new_ped = unsafe { engine::create_ped(base, model_id, side, h) };
                        crate::log_line(&format!(
                            "[Swap] create_ped({name}, model_id={model_id:#x}) -> {new_ped:#x}"
                        ));
                        if engine::plausible(new_ped) {
                            let look = unsafe { engine::ped_default_look(base, model_id, 0) };
                            unsafe { engine::ped_load_look(base, model_id, &look) };
                            let new_slot =
                                unsafe { engine::pool_slot_of(base, g::PED_POOL, new_ped) }
                                    .unwrap_or(0);
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                s.pending_swap = Some(PendingPedSwap::SettlingAppearance {
                                    new_ped,
                                    new_slot,
                                    model_id,
                                    look,
                                    hash,
                                    req_word,
                                    name,
                                    donor_outfit,
                                    save_skin,
                                    frames_left: 10,
                                    started: Instant::now(),
                                });
                            }
                        } else {
                            if req_word != 0 {
                                unsafe { engine::release_model_request(base, req_word) };
                            }
                            toast_update = Some("Error creando modelo del personaje".to_owned());
                        }
                    } else if started.elapsed() < Duration::from_secs(6) {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_swap = Some(PendingPedSwap::LoadingModel {
                                model_id,
                                hash,
                                req_word,
                                name,
                                donor_outfit,
                                save_skin,
                                started,
                            });
                        }
                    } else {
                        if req_word != 0 {
                            unsafe { engine::release_model_request(base, req_word) };
                        }
                        toast_update = Some(format!("Tiempo agotado cargando {name}"));
                    }
                }
                PendingPedSwap::SettlingAppearance {
                    new_ped,
                    new_slot,
                    model_id,
                    look,
                    hash,
                    req_word,
                    name,
                    donor_outfit,
                    save_skin,
                    frames_left,
                    started,
                } => {
                    if unsafe { engine::pool_slot_of(base, g::PED_POOL, new_ped) }
                        != Some(new_slot)
                    {
                        if req_word != 0 {
                            unsafe { engine::release_model_request(base, req_word) };
                        }
                        toast_update = Some("El modelo se descargo antes de aplicar".to_owned());
                    } else if frames_left > 0 {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_swap = Some(PendingPedSwap::SettlingAppearance {
                                new_ped,
                                new_slot,
                                model_id,
                                look,
                                hash,
                                req_word,
                                name,
                                donor_outfit,
                                save_skin,
                                frames_left: frames_left - 1,
                                started,
                            });
                        }
                    } else {
                        let dressed_native = unsafe { engine::ped_dress_look(base, new_ped, &look) };
                        let existing_items = unsafe { engine::outfit_capture_items(base, new_ped) };
                        crate::log_line(&format!(
                            "[Swap] SettlingAppearance({name}, model={model_id:#x}) dressed_native={dressed_native}, existing_items={}, donor_outfit={}",
                            existing_items.len(),
                            donor_outfit.len()
                        ));
                        if dressed_native || !existing_items.is_empty() {
                            finalize_swap =
                                Some((new_ped, new_slot, hash, req_word, name, save_skin));
                        } else if started.elapsed() < Duration::from_secs(3) {
                            if let Ok(mut g_st) = STATE.try_lock()
                                && let Some(s) = g_st.as_mut()
                            {
                                s.pending_swap = Some(PendingPedSwap::SettlingAppearance {
                                    new_ped,
                                    new_slot,
                                    model_id,
                                    look,
                                    hash,
                                    req_word,
                                    name,
                                    donor_outfit,
                                    save_skin,
                                    frames_left: 2,
                                    started,
                                });
                            }
                        } else if !donor_outfit.is_empty() {
                            if let Some(outfit_handle) =
                                unsafe { engine::outfit_start_apply(base, &donor_outfit) }
                            {
                                if let Ok(mut g_st) = STATE.try_lock()
                                    && let Some(s) = g_st.as_mut()
                                {
                                    s.pending_swap = Some(PendingPedSwap::ApplyingFallbackOutfit {
                                        new_ped,
                                        new_slot,
                                        hash,
                                        req_word,
                                        name,
                                        outfit_handle,
                                        save_skin,
                                        started: Instant::now(),
                                    });
                                }
                            } else {
                                finalize_swap =
                                    Some((new_ped, new_slot, hash, req_word, name, save_skin));
                            }
                        } else {
                            finalize_swap =
                                Some((new_ped, new_slot, hash, req_word, name, save_skin));
                        }
                    }
                }
                PendingPedSwap::ApplyingFallbackOutfit {
                    new_ped,
                    new_slot,
                    hash,
                    req_word,
                    name,
                    outfit_handle,
                    save_skin,
                    started,
                } => {
                    if unsafe { engine::pool_slot_of(base, g::PED_POOL, new_ped) }
                        != Some(new_slot)
                    {
                        unsafe { engine::outfit_release(base, outfit_handle) };
                        if req_word != 0 {
                            unsafe { engine::release_model_request(base, req_word) };
                        }
                    } else if unsafe { engine::outfit_request_is_loaded(base, outfit_handle) } {
                        let applied = unsafe { engine::outfit_apply_loaded(base, new_ped, outfit_handle) };
                        crate::log_line(&format!(
                            "[Swap] outfit_apply_loaded({name}) -> {applied}"
                        ));
                        unsafe { engine::outfit_release(base, outfit_handle) };
                        finalize_swap = Some((new_ped, new_slot, hash, req_word, name, save_skin));
                    } else if started.elapsed() < Duration::from_secs(4) {
                        if let Ok(mut g_st) = STATE.try_lock()
                            && let Some(s) = g_st.as_mut()
                        {
                            s.pending_swap = Some(PendingPedSwap::ApplyingFallbackOutfit {
                                new_ped,
                                new_slot,
                                hash,
                                req_word,
                                name,
                                outfit_handle,
                                save_skin,
                                started,
                            });
                        }
                    } else {
                        unsafe { engine::outfit_release(base, outfit_handle) };
                        finalize_swap = Some((new_ped, new_slot, hash, req_word, name, save_skin));
                    }
                }
            }
        }
        if let Some((new_ped, new_slot, hash, req_word, name, save_skin)) = finalize_swap {
            let pos = unsafe { engine::position(ped) };
            let h = unsafe { engine::heading(ped) };
            let swapped = unsafe { engine::change_player_ped(base, new_ped) };
            crate::log_line(&format!(
                "[Swap] change_player_ped({name}, {new_ped:#x}) -> {swapped}"
            ));
            if swapped {
                unsafe {
                    engine::set_ped_position(new_ped, pos, true);
                    engine::set_ped_heading(new_ped, h);
                    engine::set_can_ragdoll(base, new_ped, !no_ragdoll);
                    engine::delete_ped(base, ped);
                }
                if req_word != 0 {
                    unsafe { engine::release_model_request(base, req_word) };
                }
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    s.swap_original = None;
                    s.swap_current = Some((new_ped, new_slot));
                    if save_skin {
                        s.saved_skin_hash = hash;
                        s.saved_skin_name = name.clone();
                        s.save_config();
                    }
                }
                toast_update = Some(if save_skin {
                    format!("Skinchange guardado: {name}!")
                } else {
                    format!("Ahora juegas como {name}!")
                });
            } else {
                if req_word != 0 {
                    unsafe { engine::release_model_request(base, req_word) };
                }
                unsafe { engine::delete_ped(base, new_ped) };
                toast_update = Some("No se pudo cambiar de personaje aqui".to_owned());
            }
        }

        // 3b. Auto-reapply saved skinchange when loading/respawning into the world on foot
        if let Some((saved_hash, saved_name)) = {
            STATE.try_lock().ok().and_then(|mut g_st| {
                let s = g_st.as_mut()?;
                if s.saved_skin_hash == 0 || s.pending_swap.is_some() {
                    return None;
                }
                if s.last_auto_skin_at
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
                {
                    return None;
                }
                Some((s.saved_skin_hash, s.saved_skin_name.clone()))
            })
        } {
            if unsafe { engine::ped_vehicle(base, ped) }.is_none()
                && unsafe { engine::entity_model_hash(ped) } != Some(saved_hash)
            {
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    s.last_auto_skin_at = Some(Instant::now());
                    s.queue.push(Action::SwapCharacter(Some((saved_hash, saved_name))));
                }
            }
        }

        // 4. Progress pending weapon auto-equip
        if let Some(pe) = {
            STATE
                .try_lock()
                .ok()
                .and_then(|mut g_st| g_st.as_mut().and_then(|s| s.pending_equip.take()))
        } {
            if !unsafe { engine::try_equip_weapon(base, ped, pe.hash) }
                && pe.started.elapsed() < Duration::from_secs(2)
                && let Ok(mut g_st) = STATE.try_lock()
                && let Some(s) = g_st.as_mut()
            {
                s.pending_equip = Some(pe);
            }
        }

        // 4b. Progress pending async outfit apply
        if let Some(po) = {
            STATE
                .try_lock()
                .ok()
                .and_then(|mut g_st| g_st.as_mut().and_then(|s| s.pending_outfit.take()))
        } {
            if unsafe { engine::outfit_request_is_loaded(base, po.handle) } {
                let ok = unsafe { engine::outfit_apply_loaded(base, ped, po.handle) };
                unsafe { engine::outfit_release(base, po.handle) };
                if ok {
                    let worn = unsafe { export_worn_outfit_disk(base, ped) };
                    if let Ok(mut g_st) = STATE.try_lock()
                        && let Some(s) = g_st.as_mut()
                    {
                        s.outfit_items = worn.into_iter().map(|it| (it, true)).collect();
                    }
                }
                toast_update = Some(if ok {
                    po.label
                } else {
                    "Error al aplicar el vestuario".to_owned()
                });
            } else if po.started.elapsed() < Duration::from_secs(8) {
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    s.pending_outfit = Some(po);
                }
            } else {
                unsafe { engine::outfit_release(base, po.handle) };
                toast_update = Some("Tiempo agotado cargando vestuario".to_owned());
            }
        }

        // 5. Continuous player toggles
        if god_mode {
            unsafe {
                engine::set_all_damage_multipliers(base, ped, 0.0);
                let (hp, max) = engine::health_and_max(base, ped);
                if max > 0.0 && hp < max {
                    let _ = engine::heal(base, ped);
                }
            }
        } else if prev_god_mode {
            unsafe { engine::set_all_damage_multipliers(base, ped, 1.0) };
        }

        if infinite_armor {
            let count = unsafe { engine::item_count(base, ped, g::ITEM_BODY_ARMOR) };
            if count < 5 {
                let _ = unsafe { engine::give_items(base, ped, g::ITEM_BODY_ARMOR, 5 - count) };
            }
        }

        if infinite_stamina {
            unsafe { engine::set_infinite_stamina(base, ped, true) };
        } else if prev_stamina {
            unsafe { engine::set_infinite_stamina(base, ped, false) };
        }

        if no_ragdoll {
            unsafe { engine::set_can_ragdoll(base, ped, false) };
        } else if prev_no_ragdoll {
            unsafe { engine::set_can_ragdoll(base, ped, true) };
        }

        if never_wanted {
            unsafe {
                engine::set_max_wanted_level(base, 0);
                engine::set_ignored_by_police(base, ped, true);
                if engine::wanted_level(base, ped) > 0 {
                    engine::clear_wanted_level(base, ped);
                }
            }
        } else if prev_never_wanted {
            unsafe {
                engine::set_max_wanted_level(base, g::WANTED_MAX_LEVEL);
                engine::set_ignored_by_police(base, ped, false);
            }
        }

        if (run_speed - 1.0).abs() > 0.01 {
            let _ = unsafe { engine::set_run_multiplier(base, ped, run_speed) };
        } else if (prev_run_speed - 1.0).abs() > 0.01 {
            let _ = unsafe { engine::set_run_multiplier(base, ped, 1.0) };
        }

        let super_jump_on = jump_force > 0.1;
        if super_jump_on {
            if !god_mode {
                unsafe { engine::set_damage_multiplier(base, ped, g::damage::FALL, 0.0) };
            }
            if !noclip
                && let Some(vel) = unsafe { engine::velocity(base, ped) }
                && let Ok(mut g_st) = STATE.try_lock()
                && let Some(s) = g_st.as_mut()
            {
                if vel.z > 1.05 && vel.z < jump_force * 0.85 && !s.jump_boosted {
                    let _ = unsafe {
                        engine::set_velocity(base, ped, Vec3::new(vel.x, vel.y, jump_force))
                    };
                    s.jump_boosted = true;
                } else if vel.z <= 0.5 {
                    s.jump_boosted = false;
                }
            }
        } else if prev_super_jump && !god_mode {
            unsafe { engine::set_damage_multiplier(base, ped, g::damage::FALL, 1.0) };
        }

        // 6. Weapons toggles
        if infinite_ammo {
            let _ = unsafe { engine::set_infinite_ammo(base, ped, true) };
        } else if prev_ammo {
            let _ = unsafe { engine::set_infinite_ammo(base, ped, false) };
        }
        if no_reload {
            let _ = unsafe { engine::set_infinite_clip(base, ped, true) };
        } else if prev_no_reload {
            let _ = unsafe { engine::set_infinite_clip(base, ped, false) };
        }
        if unlimited_carry {
            unsafe { engine::set_unlimited_carry(base, ped, true) };
        } else if prev_unlimited_carry {
            unsafe { engine::set_unlimited_carry(base, ped, false) };
        }

        // 7. Continuous vehicle toggles
        let cur_veh = unsafe { engine::ped_vehicle(base, ped) };
        if let Some(veh) = cur_veh {
            if veh_invincible {
                let _ = unsafe { engine::set_vehicle_invincible(base, veh, true) };
            } else if prev_veh_invincible {
                let _ = unsafe { engine::set_vehicle_invincible(base, veh, false) };
            }
            if veh_auto_repair {
                static LAST_AUTO_REPAIR: Mutex<Option<Instant>> = Mutex::new(None);
                let due = LAST_AUTO_REPAIR
                    .try_lock()
                    .map(|mut g_t| {
                        let ready = g_t.is_none_or(|t| t.elapsed() >= Duration::from_millis(750));
                        if ready {
                            *g_t = Some(Instant::now());
                        }
                        ready
                    })
                    .unwrap_or(false);
                if due {
                    unsafe { engine::repair_vehicle(base, veh) };
                }
            }
            if veh_power > 0.1 || (veh_power - prev_veh_power).abs() > 0.1 {
                unsafe { engine::set_vehicle_power(base, veh, veh_power) };
            }
            // Owned/legalized vehicle protection: suppresses stolen/tracker police alerts while driving it.
            let in_owned = STATE
                .try_lock()
                .ok()
                .and_then(|g_st| {
                    g_st.as_ref().map(|s| {
                        s.owned_vehicles.iter().any(|&(v, sl)| {
                            v == veh && unsafe { engine::pool_slot_of(base, g::VEHICLE_POOL, v) } == Some(sl)
                        })
                    })
                })
                .unwrap_or(false);
            if in_owned {
                unsafe { engine::set_ignored_by_police(base, ped, true) };
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    s.was_in_owned_veh = true;
                }
            }
        } else {
            let restore_police = STATE
                .try_lock()
                .ok()
                .and_then(|mut g_st| {
                    g_st.as_mut().map(|s| {
                        let was = s.was_in_owned_veh;
                        s.was_in_owned_veh = false;
                        was
                    })
                })
                .unwrap_or(false);
            if restore_police && !never_wanted {
                unsafe { engine::set_ignored_by_police(base, ped, false) };
            }
        }

        // 8. NoClip (keyboard only)
        if noclip {
            let dt = {
                let mut dt = 1.0 / 60.0f32;
                if let Ok(mut g_st) = STATE.try_lock()
                    && let Some(s) = g_st.as_mut()
                {
                    let now = Instant::now();
                    if let Some(prev) = s.last_noclip_tick {
                        dt = prev.elapsed().as_secs_f32().clamp(0.001, 0.1);
                    }
                    s.last_noclip_tick = Some(now);
                }
                dt
            };
            let _ = unsafe { engine::set_velocity(base, ped, Vec3::new(0.0, 0.0, 0.0)) };
            if !OPEN.load(Ordering::Acquire) {
                let [right, forward, _up] = unsafe { engine::basis(ped) };
                let mut mv = Vec3::default();
                if key_down(b'W' as i32) {
                    mv.x += forward.x;
                    mv.y += forward.y;
                }
                if key_down(b'S' as i32) {
                    mv.x -= forward.x;
                    mv.y -= forward.y;
                }
                if key_down(b'D' as i32) {
                    mv.x += right.x;
                    mv.y += right.y;
                }
                if key_down(b'A' as i32) {
                    mv.x -= right.x;
                    mv.y -= right.y;
                }
                if key_down(i32::from(VK_SPACE)) {
                    mv.z += 1.0;
                }
                if key_down(i32::from(VK_CONTROL)) || key_down(b'C' as i32) {
                    mv.z -= 1.0;
                }
                let mult = if key_down(i32::from(VK_SHIFT)) { 2.5 } else { 1.0 };
                let len = (mv.x * mv.x + mv.y * mv.y + mv.z * mv.z).sqrt();
                if len > 0.001 {
                    let dist = noclip_speed * mult * dt;
                    let cur = unsafe { engine::position(ped) };
                    let next = Vec3::new(
                        cur.x + (mv.x / len) * dist,
                        cur.y + (mv.y / len) * dist,
                        cur.z + (mv.z / len) * dist,
                    );
                    unsafe { engine::set_ped_position(ped, next, true) };
                }
            }
        }

        // 9. Live telemetry refresh
        if want_telemetry {
            let pos = unsafe { engine::position(ped) };
            let (health, max_health) = unsafe { engine::health_and_max(base, ped) };
            let cash = unsafe { engine::item_count(base, ped, g::ITEM_CURRENCY_CASH) };
            let armor_items = unsafe { engine::item_count(base, ped, g::ITEM_BODY_ARMOR) };
            let wanted = unsafe { engine::wanted_level(base, ped) };
            let (clock_h, clock_m) = unsafe { engine::clock(base) };
            let engine_on = cur_veh.is_some_and(|v| unsafe { engine::is_vehicle_engine_on(base, v) });

            if let Ok(mut g_st) = STATE.try_lock()
                && let Some(s) = g_st.as_mut()
            {
                s.telemetry = Telemetry {
                    in_world: true,
                    in_vehicle: cur_veh.is_some(),
                    engine_on,
                    pos,
                    health,
                    max_health,
                    cash,
                    armor_items,
                    wanted,
                    clock_h,
                    clock_m,
                };
                s.last_telemetry_at = Some(Instant::now());
                if let Some(msg) = toast_update {
                    s.set_toast(msg);
                }
                if OPEN.load(Ordering::Acquire) {
                    s.render();
                }
                publish_ipc_telemetry(s, base);
            }
        } else if let Some(msg) = toast_update
            && let Ok(mut g_st) = STATE.try_lock()
            && let Some(s) = g_st.as_mut()
        {
            s.set_toast(msg);
            if OPEN.load(Ordering::Acquire) {
                s.render();
            }
            publish_ipc_telemetry(s, base);
        }
    } else if want_telemetry {
        let (clock_h, clock_m) = unsafe { engine::clock(base) };
        if let Ok(mut g_st) = STATE.try_lock()
            && let Some(s) = g_st.as_mut()
        {
            s.telemetry.in_world = false;
            s.telemetry.in_vehicle = false;
            s.telemetry.clock_h = clock_h;
            s.telemetry.clock_m = clock_m;
            s.last_telemetry_at = Some(Instant::now());
            if OPEN.load(Ordering::Acquire) {
                s.render();
            }
            publish_ipc_telemetry(s, base);
        }
    }

    if let Ok(mut g_st) = STATE.try_lock()
        && let Some(s) = g_st.as_mut()
    {
        s.prev_god_mode = god_mode;
        s.prev_infinite_stamina = infinite_stamina;
        s.prev_no_ragdoll = no_ragdoll;
        s.prev_never_wanted = never_wanted;
        s.prev_run_speed = run_speed;
        s.prev_super_jump = jump_force > 0.1;
        s.prev_infinite_ammo = infinite_ammo;
        s.prev_no_reload = no_reload;
        s.prev_unlimited_carry = unlimited_carry;
        s.prev_freeze_clock = freeze_clock;
        s.prev_vehicle_invincible = veh_invincible;
        s.prev_vehicle_power = veh_power;
    }
}

fn poll_ipc(s: &mut ModMenuState, base: usize) {
    use std::sync::atomic::AtomicU32;
    static LAST_TOGGLES_SEQ: AtomicU32 = AtomicU32::new(0);
    static LAST_CMD_SEQ: AtomicU32 = AtomicU32::new(0);
    static TICK_FPS_LAST: Mutex<Option<(Instant, u32, f32)>> = Mutex::new(None);

    let Some(ptr) = ipc::ptr() else {
        return;
    };
    // SAFETY: `ptr` is a process-lifetime 4 KiB mapped view of `IpcBlock`.
    let blk = unsafe { &mut *ptr };
    blk.game_heartbeat = blk.game_heartbeat.wrapping_add(1);
    ipc::note_external_heartbeat(blk.ext_heartbeat);

    // Smooth FPS counter
    if let Ok(mut f) = TICK_FPS_LAST.try_lock() {
        let now = Instant::now();
        match f.as_mut() {
            Some((last, frames, fps)) => {
                *frames += 1;
                let dt = last.elapsed().as_secs_f32();
                if dt >= 0.4 {
                    *fps = (*frames as f32) / dt;
                    *frames = 0;
                    *last = now;
                    blk.fps = *fps;
                }
            }
            None => *f = Some((now, 0, 0.0)),
        }
    }

    // Sync toggles when external app updates them
    let tseq = blk.toggles_seq;
    if tseq != 0 && tseq != LAST_TOGGLES_SEQ.load(Ordering::Relaxed) {
        LAST_TOGGLES_SEQ.store(tseq, Ordering::Relaxed);
        s.god_mode = blk.god_mode != 0;
        s.infinite_armor = blk.infinite_armor != 0;
        s.infinite_stamina = blk.infinite_stamina != 0;
        s.no_ragdoll = blk.no_ragdoll != 0;
        s.never_wanted = blk.never_wanted != 0;
        s.infinite_ammo = blk.infinite_ammo != 0;
        s.no_reload = blk.no_reload != 0;
        s.unlimited_carry = blk.unlimited_carry != 0;
        s.noclip = blk.noclip != 0;
        s.freeze_clock = blk.freeze_clock != 0;
        s.vehicle_invincible = blk.vehicle_invincible != 0;
        s.vehicle_auto_repair = blk.vehicle_auto_repair != 0;
        s.run_speed_idx = (blk.run_speed_idx as usize).min(4);
        s.super_jump_idx = (blk.super_jump_idx as usize).min(3);
        s.noclip_speed_idx = (blk.noclip_speed_idx as usize).min(3);
        s.vehicle_power_idx = (blk.vehicle_power_idx as usize).min(2);
        s.save_config();
    }

    // Dispatch one-shot command from external app
    let cseq = blk.cmd_seq;
    if cseq != 0 && cseq != LAST_CMD_SEQ.load(Ordering::Relaxed) {
        LAST_CMD_SEQ.store(cseq, Ordering::Relaxed);
        let label = ipc::read_cstr(&blk.arg_str);
        match blk.cmd_id {
            ipc::CMD_HEAL_NOW => s.queue.push(Action::HealNow),
            ipc::CMD_GIVE_ARMOR => s.queue.push(Action::GiveArmor(blk.arg_u32.max(1))),
            ipc::CMD_GIVE_CASH => s.queue.push(Action::GiveCash(blk.arg_u32.max(1000))),
            ipc::CMD_SET_WANTED => {
                let lvl = blk.arg_u32.min(6);
                if lvl > 0 && s.never_wanted {
                    s.never_wanted = false;
                    blk.never_wanted = 0;
                    s.save_config();
                }
                s.queue.push(Action::SetWanted(lvl));
            }
            ipc::CMD_CLEAR_WANTED => s.queue.push(Action::ClearWanted),
            ipc::CMD_TELEPORT_TO => s.queue.push(Action::TeleportTo(
                Vec3::new(blk.arg_f32[0], blk.arg_f32[1], blk.arg_f32[2]),
                if label.is_empty() { "Destino".to_owned() } else { label },
            )),
            ipc::CMD_TELEPORT_WAYPOINT => s.queue.push(Action::TeleportWaypoint),
            ipc::CMD_SET_CLOCK => s.queue.push(Action::SetClock(blk.arg_u32 % 24, blk.arg_u32_b % 60)),
            ipc::CMD_SPAWN_VEHICLE_HASH => s.queue.push(Action::SpawnVehicle(blk.arg_u64, label)),
            ipc::CMD_REPAIR_VEHICLE => s.queue.push(Action::RepairVehicle),
            ipc::CMD_FLIP_VEHICLE => s.queue.push(Action::FlipVehicle),
            ipc::CMD_BOOST_VEHICLE => s.queue.push(Action::BoostVehicle),
            ipc::CMD_TOGGLE_ENGINE => s.queue.push(Action::ToggleEngine),
            ipc::CMD_GIVE_WEAPON_HASH => s.queue.push(Action::GiveWeapon(blk.arg_u32, label)),
            ipc::CMD_SWAP_CHARACTER => {
                let target = g::CHARACTER_MODELS
                    .get(blk.arg_u32 as usize)
                    .map(|&(name, hash)| (hash, name.to_owned()));
                s.queue.push(Action::SwapCharacter(target));
            }
            ipc::CMD_STRIP_ALL_OUTFIT => s.queue.push(Action::StripAllOutfit),
            ipc::CMD_RESTORE_OUTFIT => {
                if !s.outfit_original.is_empty() {
                    let orig = s.outfit_original.clone();
                    s.queue.push(Action::ApplyOutfit(orig, "Vestuario original restaurado".to_owned()));
                } else {
                    s.queue.push(Action::ScanOutfit);
                }
            }
            ipc::CMD_SAVE_OUTFIT => s.queue.push(Action::SaveCurrentOutfit),
            ipc::CMD_APPLY_SAVED_OUTFIT => {
                if !s.outfit_saved.is_empty() {
                    let saved = s.outfit_saved.clone();
                    s.queue.push(Action::ApplyOutfit(saved, "Vestuario guardado cargado".to_owned()));
                }
            }
            ipc::CMD_SPAWN_VEHICLE_QUERY => {
                if s.vehicles.is_empty() {
                    s.vehicles = unsafe { engine::vehicle_catalog(base) };
                }
                let q = label.to_ascii_lowercase();
                if let Some(v) = s.vehicles.iter().find(|v| {
                    v.name.to_ascii_lowercase().contains(&q)
                        || v.make.to_ascii_lowercase().contains(&q)
                }) {
                    s.queue.push(Action::SpawnVehicle(v.hash, v.name.clone()));
                } else {
                    s.set_toast(format!("Vehiculo '{label}' no encontrado"));
                }
            }
            ipc::CMD_GIVE_WEAPON_QUERY => {
                if s.weapons.is_empty() {
                    s.weapons = unsafe { engine::weapon_catalog(base) };
                }
                let q = label.to_ascii_lowercase();
                if let Some(w) = s.weapons.iter().find(|w| w.name.to_ascii_lowercase().contains(&q)) {
                    s.queue.push(Action::GiveWeapon(w.hash, w.name.clone()));
                } else {
                    s.set_toast(format!("Arma '{label}' no encontrada"));
                }
            }
            ipc::CMD_GIVE_ALL_WEAPONS => s.queue.push(Action::GiveAllWeapons),
            ipc::CMD_WEAR_APPAREL_ITEM => {
                s.queue.push(Action::WearApparelItem(blk.arg_u32, blk.arg_u32_b, label));
            }
            ipc::CMD_STRIP_OUTFIT_ITEM => s.queue.push(Action::StripOutfitItem(blk.arg_u32)),
            ipc::CMD_CLONE_NEAREST_NPC_OUTFIT => s.queue.push(Action::CloneNearestNpcOutfit),
            ipc::CMD_EXPORT_WORN_OUTFIT => s.queue.push(Action::ExportWornOutfit),
            ipc::CMD_SAVE_NAMED_OUTFIT => s.queue.push(Action::SaveNamedOutfit(label)),
            ipc::CMD_APPLY_NAMED_OUTFIT => s.queue.push(Action::ApplyNamedOutfit(label)),
            ipc::CMD_REGISTER_PERSONAL_VEH => s.queue.push(Action::RegisterPersonalVehicle(label)),
            ipc::CMD_SUMMON_PERSONAL_VEH => s.queue.push(Action::SummonPersonalVehicle(
                blk.arg_u64,
                label,
                blk.arg_u32,
                blk.arg_u32_b,
            )),
            ipc::CMD_APPLY_TUNE_PRESET => s.queue.push(Action::ApplyTunePreset(blk.arg_u32, blk.arg_u32_b)),
            ipc::CMD_VEH_SUPER_NITRO => s.queue.push(Action::VehSuperNitro(blk.arg_f32[0])),
            ipc::CMD_BECOME_NEAREST_NPC => s.queue.push(Action::BecomeNearestNpc),
            ipc::CMD_RESTORE_BASE_LOOK => s.queue.push(Action::RestoreBaseLook),
            _ => {}
        }
    }
}

fn publish_ipc_telemetry(s: &mut ModMenuState, base: usize) {
    let Some(ptr) = ipc::ptr() else {
        return;
    };
    let blk = unsafe { &mut *ptr };
    blk.in_world = u8::from(s.telemetry.in_world);
    blk.in_vehicle = u8::from(s.telemetry.in_vehicle);
    blk.engine_on = u8::from(s.telemetry.engine_on);
    blk.health = s.telemetry.health;
    blk.max_health = s.telemetry.max_health;
    blk.pos_x = s.telemetry.pos.x;
    blk.pos_y = s.telemetry.pos.y;
    blk.pos_z = s.telemetry.pos.z;
    if let Some((wx, wy)) = unsafe { engine::waypoint(base) } {
        blk.wp_set = 1;
        blk.wp_x = wx;
        blk.wp_y = wy;
    } else {
        blk.wp_set = 0;
    }
    blk.cash = s.telemetry.cash;
    blk.armor_items = s.telemetry.armor_items;
    blk.wanted = s.telemetry.wanted;
    blk.clock_hour = s.telemetry.clock_h;
    blk.clock_min = s.telemetry.clock_m;
    blk.veh_count = s.vehicles.len() as u32;
    blk.weap_count = s.weapons.len() as u32;
    blk.outfit_count = s.outfit_items.len() as u32;
    if blk.toggles_seq == 0 {
        blk.god_mode = u8::from(s.god_mode);
        blk.infinite_armor = u8::from(s.infinite_armor);
        blk.infinite_stamina = u8::from(s.infinite_stamina);
        blk.no_ragdoll = u8::from(s.no_ragdoll);
        blk.never_wanted = u8::from(s.never_wanted);
        blk.infinite_ammo = u8::from(s.infinite_ammo);
        blk.no_reload = u8::from(s.no_reload);
        blk.unlimited_carry = u8::from(s.unlimited_carry);
        blk.noclip = u8::from(s.noclip);
        blk.freeze_clock = u8::from(s.freeze_clock);
        blk.vehicle_invincible = u8::from(s.vehicle_invincible);
        blk.vehicle_auto_repair = u8::from(s.vehicle_auto_repair);
        blk.run_speed_idx = s.run_speed_idx as u32;
        blk.super_jump_idx = s.super_jump_idx as u32;
        blk.noclip_speed_idx = s.noclip_speed_idx as u32;
        blk.vehicle_power_idx = s.vehicle_power_idx as u32;
    }
    if let Some((msg, at)) = &s.toast {
        if at.elapsed() < Duration::from_secs(4) {
            ipc::write_cstr(&mut blk.status_msg, msg);
        } else {
            blk.status_msg[0] = 0;
        }
    } else {
        blk.status_msg[0] = 0;
    }

    // Export real live GTA VI vehicle, weapon & apparel catalogs once populated in world.
    // Retries every ~2s if ITEMDEF_REGISTRY wasn't ready on the first world frame.
    static EXPORTED_VEHICLES: AtomicBool = AtomicBool::new(false);
    static EXPORTED_WEAPONS: AtomicBool = AtomicBool::new(false);
    static EXPORTED_APPAREL: AtomicBool = AtomicBool::new(false);
    static LAST_EXPORT_TRY: Mutex<Option<Instant>> = Mutex::new(None);
    let need_export = s.telemetry.in_world
        && (!EXPORTED_VEHICLES.load(Ordering::Acquire)
            || !EXPORTED_WEAPONS.load(Ordering::Acquire)
            || !EXPORTED_APPAREL.load(Ordering::Acquire));
    if need_export {
        let due = LAST_EXPORT_TRY
            .try_lock()
            .map(|mut g_t| {
                let ready = g_t.is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
                if ready {
                    *g_t = Some(Instant::now());
                }
                ready
            })
            .unwrap_or(false);
        if due {
            if !EXPORTED_VEHICLES.load(Ordering::Acquire) {
                let v = unsafe { engine::vehicle_catalog(base) };
                if !v.is_empty() {
                    let mut vbuf = String::new();
                    for item in &v {
                        vbuf.push_str(&format!("{:016x}|{}|{}\n", item.hash, item.make.replace('|', " "), item.name.replace('|', " ")));
                    }
                    let _ = std::fs::write(data_file("modmenu_vehicles.txt"), vbuf);
                    s.vehicles = v;
                    EXPORTED_VEHICLES.store(true, Ordering::Release);
                }
            }
            if !EXPORTED_WEAPONS.load(Ordering::Acquire) {
                let w = unsafe { engine::weapon_catalog(base) };
                if !w.is_empty() {
                    let mut wbuf = String::new();
                    for item in &w {
                        wbuf.push_str(&format!("{:08x}|{}\n", item.hash, item.name.replace('|', " ")));
                    }
                    let _ = std::fs::write(data_file("modmenu_weapons.txt"), wbuf);
                    s.weapons = w;
                    EXPORTED_WEAPONS.store(true, Ordering::Release);
                }
            }
            if !EXPORTED_APPAREL.load(Ordering::Acquire)
                && let Some(ped) = unsafe { engine::local_ped(base) }
            {
                let apparel = unsafe { engine::apparel_catalog(base, ped) };
                if !apparel.is_empty() {
                    let mut abuf = String::new();
                    for a in &apparel {
                        abuf.push_str(&format!("{:08x}|{:08x}|{}\n", a.hash, a.type_hash, a.name.replace('|', " ")));
                    }
                    let _ = std::fs::write(data_file("modmenu_apparel.txt"), abuf);
                    unsafe { engine::dump_ped_and_item_diagnostics(base, &data_file("modmenu_ped_diag.txt")) };
                    EXPORTED_APPAREL.store(true, Ordering::Release);
                }
                let worn = unsafe { export_worn_outfit_disk(base, ped) };
                if !worn.is_empty() {
                    s.outfit_items = worn.into_iter().map(|it| (it, true)).collect();
                    blk.outfit_count = s.outfit_items.len() as u32;
                }
            }
            blk.veh_count = s.vehicles.len() as u32;
            blk.weap_count = s.weapons.len() as u32;
        }
    }
}

unsafe fn export_worn_outfit_disk(base: usize, ped: usize) -> Vec<OutfitItem> {
    let worn = unsafe { engine::outfit_capture_items(base, ped) };
    let mut buf = String::new();
    for it in &worn {
        let name = unsafe { engine::item_name(base, it.hash) };
        buf.push_str(&format!("{:08x}|{}|{}\n", it.hash, it.variant, name.replace('|', " ")));
    }
    let _ = std::fs::write(data_file("modmenu_worn.txt"), buf);
    worn
}

fn save_named_outfit_disk(name: &str, items: &[OutfitItem]) {
    let path = data_file("modmenu_outfits.txt");
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter(|l| {
            l.split('|')
                .next()
                .map(|n| !n.eq_ignore_ascii_case(name))
                .unwrap_or(true)
        })
        .map(|l| l.to_owned())
        .collect();
    let encoded: Vec<String> = items
        .iter()
        .map(|it| format!("{:08x}:{}", it.hash, it.variant))
        .collect();
    lines.push(format!("{name}|{}", encoded.join(",")));
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}

fn load_named_outfit_disk(name: &str) -> Option<Vec<OutfitItem>> {
    let text = std::fs::read_to_string(data_file("modmenu_outfits.txt")).ok()?;
    for line in text.lines() {
        let mut parts = line.splitn(2, '|');
        let n = parts.next()?.trim();
        let rest = parts.next()?.trim();
        if n.eq_ignore_ascii_case(name) {
            let mut out = Vec::new();
            for tok in rest.split(',') {
                let mut kv = tok.trim().splitn(2, ':');
                if let (Some(h), Some(v)) = (kv.next(), kv.next())
                    && let (Ok(hash), Ok(variant)) = (u32::from_str_radix(h, 16), v.parse::<u32>())
                {
                    out.push(OutfitItem { hash, variant });
                }
            }
            if !out.is_empty() {
                return Some(out);
            }
        }
    }
    None
}

fn save_garage_vehicle_disk(hash: u64, alias: &str, power_pct: u32, inv: bool, auto_rep: bool) {
    let path = data_file("modmenu_garage.txt");
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter(|l| {
            let mut p = l.split('|');
            let _h = p.next();
            let n = p.next().unwrap_or("").trim();
            !n.eq_ignore_ascii_case(alias)
        })
        .map(|l| l.to_owned())
        .collect();
    lines.push(format!(
        "{hash:016x}|{alias}|{power_pct}|{}|{}",
        u8::from(inv),
        u8::from(auto_rep)
    ));
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_num_formats_thousands() {
        assert_eq!(fmt_num(0), "0");
        assert_eq!(fmt_num(100_000), "100,000");
        assert_eq!(fmt_num(5_000_000), "5,000,000");
    }

    #[test]
    fn v2_tabs_pickers_and_toggles_work() {
        let mut s = ModMenuState::default();
        s.loaded_disk = true;

        // Tab 1: Jugador (incl. No Ragdoll + Character Swap to Mandy)
        s.tab = Tab::Jugador;
        s.trigger(0, 0);
        assert!(s.god_mode);
        s.trigger(5, 0);
        assert!(s.no_ragdoll);
        s.char_idx = 2; // Mandy
        s.trigger(11, 0);
        assert!(matches!(s.queue.last(), Some(Action::SwapCharacter(Some((_, n)))) if n == "Mandy"));
        s.render();
        assert_eq!(s.option_count, 13);

        // Tab 2: Armas (Unlimited Carry + Weapon Picker)
        s.tab = Tab::Armas;
        s.trigger(3, 0);
        assert!(s.unlimited_carry);
        s.trigger(0, 0);
        assert_eq!(s.view, ViewMode::WeaponPicker);
        s.view = ViewMode::Normal;
        s.render();
        assert_eq!(s.option_count, 5);

        // Tab 5: Vehiculos (Vehicle Spawner + Controls)
        s.tab = Tab::Vehiculos;
        s.trigger(4, 0);
        assert!(s.vehicle_invincible);
        s.trigger(5, 1);
        assert_eq!(s.vehicle_power_idx, 1);
        s.trigger(0, 0);
        assert_eq!(s.view, ViewMode::VehiclePicker);
        s.vehicles.push(VehicleCatalogEntry {
            hash: 0x1234,
            name: "Banshee".to_owned(),
            make: "Bravado".to_owned(),
        });
        s.query = "ban".to_owned();
        assert_eq!(s.filtered_vehicles().len(), 1);
        s.render();
        assert_eq!(s.option_count, 1);
    }
}