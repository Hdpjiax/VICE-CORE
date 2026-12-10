//! Verified RVAs, byte signatures, and struct offsets for `game_scarlett_master.exe`
//! (Xbox Series master build `b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`).
//!
//! Used by the native F1 Mod Menu (`larp_hle::modmenu`) and its game-thread detour
//! installed in `apps/larp/src/hooks.rs`.

pub struct TickHook {
    pub rva: usize,
    pub entry: &'static [u8],
}

/// BLAKE3 hash of the supported Xbox Series master build (`game_scarlett_master.exe` 1.0.2.1).
pub const SUPPORTED_BUILD_BLAKE3: &str =
    "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `void Cheat_ProcessPadInput(void)` — runs on the game's input/cheat job tick.
pub const TICK_HOOK: TickHook = TickHook {
    rva: 0x01BA_E8B0,
    entry: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30],
};

// =============================================================================
// Local player & Entity layout
// =============================================================================

/// Global `CPed*` for the local player (0 while on main menu / loading).
pub const LOCAL_PLAYER_PED: usize = 0x0AB5_6E38;

pub mod entity {
    /// Matrix basis rows (`float4` each: right, forward, up).
    pub const RIGHT: usize = 0x40;
    pub const FORWARD: usize = 0x50;
    pub const UP: usize = 0x60;
    /// Packed position: `f32 x_rem, f32 y_rem, f32 z, i16 cell_x, i16 cell_y`.
    pub const POSITION: usize = 0x70;
    pub const POSITION_CELL: f32 = 32.0;
    /// ECS entity id (`u32`).
    pub const ID: usize = 0x9C;
}

/// Virtual table offset of `CEntity::SetPosition(ent, const float4* pos, bool, bool, bool warp)`.
pub const VT_SET_POSITION: usize = 0x178;

// =============================================================================
// Health, Damage (God Mode), Stamina, Run Speed, Physics (Super Jump & NoClip)
// =============================================================================

/// `void Entity_GetHealthAndMax(CEntity*, float* health, float* max)`
pub const ENTITY_HEALTH_AND_MAX: usize = 0x002B_A4E0;
/// `u8 GetPedDeathState(u32 entity_id)`
pub const PED_DEATH_STATE: usize = 0x04E2_3950;
pub mod death_state {
    pub const DOWNED: u8 = 4;
    pub const DYING: u8 = 5;
}
/// `void PedDowned_RestoreHealth(CPed*)`
pub const PED_REVIVE_DOWNED: usize = 0x02B8_2940;
/// `void Ped_SetDowned(CPed*, u32 downed)`
pub const PED_SET_DOWNED: usize = 0x01FC_7960;
/// `void Ped_SetHealth(CPed*, float health, u8)`
pub const PED_SET_HEALTH: usize = 0x0191_D9B0;
/// `float Ped_GetMaxHealth(CPed*)`
pub const PED_GET_MAX_HEALTH: usize = 0x0088_B860;

/// `void Ped_SetDamageMultiplier(CPed*, i32 damage_type, float mult)`
pub const PED_SET_DAMAGE_MULTIPLIER: usize = 0x04BE_3640;
pub mod damage {
    /// Number of damage types (0..19). Setting all to 0.0 grants full God Mode.
    pub const TYPES: usize = 19;
    /// Fall damage type index (kept at 0.0 while Super Jump is active).
    pub const FALL: i32 = 6;
}

/// `void Ped_SetConfigFlag(CPed*, u32 flag, u8 value)`
pub const PED_SET_CONFIG_FLAG: usize = 0x0126_7370;
/// Config flag: stamina never drains.
pub const CONFIG_FLAG_INFINITE_STAMINA: u32 = 540;

/// `PlayerComponent* PedComponent51(u32 entity_id)`
pub const PED_COMPONENT_51: usize = 0x04DA_6540;
/// `f32` sprint multiplier (`0.0..=2.0`) inside `PedComponent51`.
pub const PLAYER_RUN_MULTIPLIER: usize = 0x1C0;
pub const RUN_MULTIPLIER_MAX: f32 = 3.0;

/// `PhysicsComponent* PhysicsComponent(u32 entity_id)`
pub const PHYSICS_COMPONENT: usize = 0x050B_B780;
/// `void PhysComp_GetVelocity(comp, float4* out)`
pub const PHYSICS_GET_VELOCITY: usize = 0x04E4_0A00;
/// `void PhysComp_SetVelocity(comp, const float4* vel)`
pub const PHYSICS_SET_VELOCITY: usize = 0x001E_3B80;

// =============================================================================
// Weapons, Ammo, Inventory (Cash & Body Armor)
// =============================================================================

/// `Inventory* Inventory_Get(u32 entity_id)`
pub const INVENTORY_GET: usize = 0x050A_B0D0;
/// Offset of the query sub-object inside `Inventory`.
pub const INV_QUERY: usize = 0x190;
/// `void Inv_SetInfiniteClip(inv + INV_QUERY, u8 on)`
pub const INV_SET_INFINITE_CLIP: usize = 0x02EE_5150;
/// `void Inv_SetInfiniteAmmo(inv + INV_QUERY, u8 on)`
pub const INV_SET_INFINITE_AMMO: usize = 0x01DB_4130;
/// `PedComponent15* GetOrCreate(CPed*)`
pub const PED_COMPONENT_15: usize = 0x052D_A260;
pub const PED_COMP15_FLAGS: usize = 0x15D4;
pub const PED_COMP15_INFINITE_CLIP: u32 = 0x800;

/// `i32 Inventory_GetItemCountByHash(inv + INV_QUERY, u32 hash)`
pub const INV_ITEM_COUNT: usize = 0x00D1_5860;
/// `void Inventory_AddItemsByHash_Checked(query2, u32* out_txn, u32 hash, i64 count, u32 reason, u8* flag)`
pub const INV_ADD_ITEMS_CHECKED: usize = 0x011F_C930;
/// `void Inventory_RemoveItemsByHash(inv + INV_QUERY, u32* out_txn, u32 hash, i64 count, u32 reason, i32)`
pub const INV_REMOVE_ITEMS: usize = 0x011F_C840;
/// Global `u32` sentinel for a refused inventory transaction.
pub const INV_TXN_NONE: usize = 0x0AB3_CD80;
/// Reason hashes for inventory add/remove transactions.
pub const ITEM_ADD_REASON: u32 = 0xBC94_03C8;
pub const ITEM_REMOVE_REASON: u32 = 0x3B8F_078A;

/// Item definition hashes (`joaat`).
pub const ITEM_BODY_ARMOR: u32 = 0xA4D3_299C;
pub const ITEM_CURRENCY_CASH: u32 = 0x7C40_7083;

// =============================================================================
// Wanted Level
// =============================================================================

/// `CWantedComp* GetWantedComponent(u32 entity_id)`
pub const WANTED_COMPONENT: usize = 0x00D0_1E10;
/// `void Script_ClearPlayerWantedLevel(CPed*)`
pub const WANTED_CLEAR_FOR_PLAYER: usize = 0x03EB_8530;
/// `void Wanted_SetLevelForPed(CPed*, i32 level, u8, u8, u8)`
pub const WANTED_SET_LEVEL: usize = 0x0236_7480;
/// `void Wanted_SetMaxLevel(i32 max)`
pub const WANTED_SET_MAX_LEVEL: usize = 0x0582_F080;
/// `i32` current wanted level inside `CWantedComp`.
pub const WANTED_CURRENT_LEVEL: usize = 0x5F2C;
/// `u32` flags inside `CWantedComp`.
pub const WANTED_FLAGS: usize = 0x14;
/// Bit in `WANTED_FLAGS`: police ignore player crimes.
pub const WANTED_IGNORE_CRIMES: u32 = 0x20;
pub const WANTED_MAX_LEVEL: u32 = 6;

// =============================================================================
// World: Clock & Waypoint / Ground Z
// =============================================================================

/// `void Clock_SetTime(i32 hour, i32 minute, i32 second)`
pub const CLOCK_SET_TIME: usize = 0x01AB_9B20;
/// Game clock struct global.
pub const GAME_CLOCK: usize = 0x0AB5_CDC0;
pub const CLOCK_HOUR: usize = 0x10;
pub const CLOCK_MINUTE: usize = 0x14;
/// `u8` flag: 1 pauses the game clock.
pub const CLOCK_PAUSED_BY_SCRIPT: usize = 0x092E_0031;

/// Global `WaypointMgr*`.
pub const WAYPOINT_MGR: usize = 0x074F_C268;
pub mod waypoint {
    pub const BLIP: usize = 0x08;
    pub const SET_FLAG: usize = 0x2E;
    pub const X: usize = 0x14;
    pub const Y: usize = 0x18;
}
/// `bool GetGroundZAndNormal(const float4* pos, float* out_z, float4* out_normal)`
pub const GROUND_Z: usize = 0x019A_FE80;
/// `float HeightMap_GetHeight(float x, float y)`
pub const HEIGHTMAP_HEIGHT: usize = 0x04E7_8810;

// =============================================================================
// Pools, Archetypes, Text & Model Streaming (Vehicles, Weapons, Ped Swap)
// =============================================================================

pub const PED_POOL: usize = 0x0ABB_6918;
pub const VEHICLE_POOL: usize = 0x0ABB_E8C8;
pub const VEHICLE_MODEL_POOL: usize = 0x0A4B_9C40;

pub mod pool {
    pub const STORAGE: usize = 0x00;
    pub const STRIDE: usize = 0x08;
    pub const CAPACITY: usize = 0x0C;
    pub const FLAGS: usize = 0x28;
    pub const LIVE_MASK: usize = 0x30;
    pub const GENERATION_MASK: u32 = 0x07FE_0000;
}

pub mod archetype {
    pub const MODEL_HASH: usize = 0x60;
    pub const MODEL_TYPE: usize = 153;
    pub const MODEL_TYPE_MASK: u8 = 7;
    pub const TYPE_VEHICLE: u8 = 5;
    pub const TYPE_PED: u8 = 6;
    pub const INVALID_MODEL_ID: u32 = 0x3F_FFFF;
}

pub mod vehicle_model {
    pub const NAME_LABEL: usize = 0x118;
    pub const MAKE_LABEL: usize = 0x11C;
}

pub const ENTITY_DRAWABLE: usize = 0x28;
pub const ENTITY_PHYSICS_INST: usize = 0x38;
pub const VT_SET_HEADING: usize = 0x180;

/// `const char* Text_GetString(u32 label, u8 empty_if_missing)`
pub const TEXT_GET_STRING: usize = 0x010F_BF80;
/// `CBaseModelInfo* GetArchetypeFromHashKey(u64 hash, u32* out_model_id, u8)`
pub const GET_ARCHETYPE_FROM_HASH: usize = 0x000B_F810;
/// `u8 HasModelLoaded(u32 model_id)`
pub const HAS_MODEL_LOADED: usize = 0x04F1_6110;
/// `void ModelRequest(u16* out_word, const u32* id, usize defaults, const u32* zero, u8 flags, u8, u8, const u8* extra16)`
pub const MODEL_REQUEST: usize = 0x007A_0F90;
pub const MODEL_REQUEST_DEFAULTS: usize = 0x0AAE_B6EC;
/// `u8 ModelRequest_HasLoaded(const u16* word)`
pub const MODEL_REQUEST_LOADED: usize = 0x051E_7FF0;
/// `void ModelRequest_Release(u16* word)`
pub const MODEL_REQUEST_RELEASE: usize = 0x052D_56F0;
pub mod model_request {
    pub const INDEX_MASK: u16 = 0x3FFF;
    pub const FLAGS_SCRIPT: u8 = 6;
}

// =============================================================================
// Vehicles: Spawning, Seating & Controls
// =============================================================================

pub const VEHICLE_FROM_ID: usize = 0x00BC_0170;
pub const PED_VEHICLE_INFO: usize = 0x1080;
pub const VEHICLE_INFO_FLAGS: usize = 180;
pub const VEHICLE_INFO_IN_VEHICLE: u8 = 2;
pub const VEHICLE_INFO_VEHICLE_ID: usize = 248;
pub const PED_COMPONENT_71: usize = 0x04DD_7540;
pub const PED_VEHCOMP_FLAGS: usize = 16;
pub const PED_VEHCOMP_IN_VEHICLE: u32 = 0x20;
pub const PED_VEHCOMP_VEHICLE: usize = 2200;

pub const PED_INTO_VEHICLE: usize = 0x04C0_3280;
pub const VEHICLE_REQUEST_FIX: usize = 0x01D1_B1C0;
pub const VEHICLE_PART_HEALTH: usize = 0x0505_72A0;
pub const VEH_PARTS_COUNT: usize = 196;
pub const VEH_PARTS: usize = 200;
pub const VEH_PART_SIZE: usize = 20;
pub const VEHICLE_PART_RESTORE: usize = 0x03D2_E580;
pub const ENTITY_SHADER_PARAMS: usize = 0x04F5_6F90;
pub const SHADER_SET_DIRT: usize = 0x0120_8100;
pub const CVEHICLE_SET_HEADING: usize = 0x05CA_E750;
pub const VEHICLE_PLACE_ON_GROUND: usize = 0x01CC_8570;

pub const ECS_WORLD: usize = 0x0AB5_6E30;
pub const HEALTH_COMPONENT: usize = 0x0504_9640;
pub const HEALTH_COMPONENT_CREATE: usize = 0x01A6_1C00;
pub const VEH_DAMAGE_PROOF: usize = 0x2B0;
pub const VEH_DAMAGE_PROOF_ALL: u8 = 0b111;

pub const VEH_PARAMS_CTOR: usize = 0x0528_5AB0;
pub const CREATE_VEHICLE_FROM_PARAMS: usize = 0x0236_3CB0;
pub const WORLD_REGISTER_NEW_ENTITY: usize = 0x00A7_E7E0;
pub const WORLD_ENTITY_MANAGER: usize = 0x099A_AD30;
pub const WORLD_ADD: usize = 0x0509_C0B0;
pub const WORLD_DEFAULT_LOCATION: usize = 0x0AB4_5DF0;
pub const PHYS_WAKE: usize = 0x015A_7A10;
pub const PHYSICS_WORLD: usize = 0x0AB4_40C8;
pub const VEHICLE_COUNTER: usize = 0x0A21_B750;
pub const VEH_PARAMS_SUB_DTOR: usize = 0x0528_58A0;
pub const VEH_PARAMS_RELEASE: usize = 0x0522_4170;
pub const GAME_FREE: usize = 0x04D9_C130;

pub mod vehicle_params {
    pub const SIZE: usize = 0x800;
    pub const MODEL_ID: usize = 0x630;
    pub const KIND: usize = 0x634;
    pub const KIND_VALUE: u64 = 0x0000_0007_0000_0005;
    pub const ENTITY_TYPE: usize = 0x644;
    pub const ENTITY_TYPE_VALUE: u16 = 6;
    pub const MATRIX: usize = 0x650;
    pub const COUNTER: usize = 0x2D0;
    pub const HAS_VARIATION: usize = 0x129;

    pub const SUB_OBJECT: usize = 0x280;
    pub const SUB_OBJECT_TAG: usize = 0xD0;
    pub const SUB_OBJECT_TAG_VALUE: u64 = 0x16;
    pub const BUFFER_A_TAG: usize = 0x158;
    pub const BUFFER_A_TAG_VALUE: u64 = 0x10;
    pub const BUFFER_A_LEN: usize = 0x144;
    pub const BUFFER_A_CAP: usize = 0x140;
    pub const BUFFER_A: usize = 0x148;
    pub const RESOURCE: usize = 0x130;
    pub const BUFFER_B_LEN: usize = 0xCC;
    pub const BUFFER_B: usize = 0xD0;

    #[derive(Clone, Copy)]
    pub enum Value {
        U8(u8),
        U16(u16),
        U32(u32),
        F32(f32),
    }

    pub const DEFAULTS: &[(usize, Value)] = &[
        (0x730, Value::U16(0x10)),
        (0x691, Value::U8(1)),
        (0x693, Value::U8(0)),
        (0x694, Value::U8(0)),
        (0x696, Value::U8(1)),
        (0x6E0, Value::U8(6)),
        (0x2D8, Value::U32(u32::MAX)),
        (0x2DC, Value::U32(0)),
        (0x098, Value::U32(0)),
        (0x09D, Value::U8(0)),
        (0x6C4, Value::U8(0)),
        (0x6C6, Value::U8(1)),
        (0x120, Value::U32(0)),
        (0x0D8, Value::U32(0)),
        (0x0DC, Value::U32(0)),
        (0x6D6, Value::U8(0)),
        (0x6D8, Value::F32(0.0)),
        (0x6D7, Value::U8(0)),
        (0x695, Value::U8(1)),
        (0x277, Value::U8(1)),
    ];
}

// =============================================================================
// Weapons Catalog, Giving, Equipping & Unlimited Carry
// =============================================================================

pub const ENTITY_TO_SCRIPT_HANDLE: usize = 0x002A_6520;
pub const ITEMDEF_REGISTRY: usize = 0x0ABB_75A0;
pub const ITEMDEF_ENTRIES: usize = 0x58;
pub const ITEMDEF_COUNT: usize = 0x60;
pub const ITEMDEF_ENTRY_SIZE: usize = 104;
pub const ITEMDEF_ENTRY_REC: usize = 8;
pub const ITEMDEF_REC_HASH: usize = 0x08;
pub const ITEMDEF_REC_TYPE: usize = 0x10;
pub const ITEM_TYPE_WEAPON: u32 = 0xE68A_4A98;
pub const HIDDEN_WEAPONS: [u32; 3] = [0x86C4_F67D, 0x0621_0773, 0x3858_6BE1];
pub const ITEMDEF_NAME_LABEL: usize = 0x0306_1EF0;
pub const WEAPON_INFO_FIND: usize = 0x0008_1790;
pub const INV_ADD_WEAPON: usize = 0x02EE_4C60;
pub const PED_SET_WEAPONS_ENABLED: usize = 0x04AA_44C0;
pub const EQUIP_COMPONENT: usize = 0x050E_1520;
pub const EQUIP_REQUEST: usize = 0x0053_2B80;
pub const PED_WEAPON_MGR_COMPONENT: usize = 0x04F3_A1D0;
pub const WEAPON_MGR_EQUIP_MODE: usize = 0x49;
pub const EQUIP_INVENTORY_WEAPON: usize = 0x04AA_3160;

pub mod inv {
    pub const CONTAINER: usize = 0x10;
    pub const MAP_GROUP_COUNT: usize = 0x60;
    pub const MAP_GROUPS: usize = 0x68;
    pub const MAP_GROUP_SIZE: usize = 400;
    pub const ITEM_KEY: usize = 0x20;
    pub const ITEM_DEF: usize = 0x38;
    pub const DEF_HASH: usize = 0x08;

    pub const GIVE_REQ_SIZE: usize = 0x88;
    pub const GIVE_WEAPON_HASH: usize = 0x64;
    pub const GIVE_REASON: usize = 0x70;
    pub const GIVE_AMMO: usize = 0x74;
    pub const GIVE_SLOT_HINT: usize = 0x78;
    pub const SLOT_NONE: u32 = 0xA121_2100;
    pub const REASON_PICKUP: u32 = 0xBC93_F7C8;
    pub const CALLBACK_SIZE: usize = 0x70;
    pub const EQUIP_REQ_SIZE: usize = 0x30;
    pub const EQUIP_TARGET: usize = 0x10;

    /// Weapon carry limits (`i32`, relative to `inv + INV_QUERY`).
    pub const CARRY_LIMITS: [usize; 3] = [0x244, 0x238, 0x234];
    pub const CARRY_MAXIMA: [usize; 2] = [0x250, 0x24C];
}

// =============================================================================
// Ped Spawning & Script Commands (Character Swap, Ragdoll, Engine, Power)
// =============================================================================

pub const PED_PARAMS_INIT: usize = 0x009A_C2E0;
pub const CREATE_PED_FROM_PARAMS: usize = 0x03B6_A750;
pub const PED_POST_CREATE: usize = 0x0128_AC60;
pub const STREAMING_REF_RELEASE: usize = 0x050C_B0E0;
pub const PED_DELETE: usize = 0x0124_D700;

pub mod ped_params {
    pub const SIZE: usize = 0x400;
    pub const KIND: usize = 0x00;
    pub const KIND_VALUE: u16 = 1;
    pub const SOURCE: usize = 0x04;
    pub const SOURCE_VALUE: u32 = 7;
    pub const ENTITY_TYPE: usize = 0x08;
    pub const ENTITY_TYPE_VALUE: u16 = 6;
    pub const FLAG_60: usize = 0x60;
    pub const FLAG_64: usize = 0x64;
    pub const FLAG_69: usize = 0x69;
    pub const RELEASE_OBJ: usize = 0x110;
    pub const RELEASE_OBJ_VT_SLOT: usize = 0x10;
    pub const REF: usize = 0x130;
}

/// Verified RAGE 9 script command handlers (`void handler(Ctx*)`).
pub mod cmd {
    pub const CHANGE_PLAYER_PED: usize = 0x044F_CEA0;
    pub const SET_PED_CAN_RAGDOLL: usize = 0x04BD_7EF0;
    pub const SET_VEHICLE_ENGINE_ON: usize = 0x04A9_3160;
    pub const IS_VEHICLE_ENGINE_ON: usize = 0x04A8_39C0;
    pub const MODIFY_VEHICLE_TOP_SPEED: usize = 0x04A8_BE20;

    // Outfits / Wardrobe
    pub const OUTFIT_CREATE: usize = 0x03E8_F4A0;
    pub const OUTFIT_RELEASE: usize = 0x03E8_EE50;
    pub const OUTFIT_CAPTURE_PED: usize = 0x03E8_3710;
    pub const OUTFIT_ADD_ITEM: usize = 0x03E8_2810;
    pub const OUTFIT_REMOVE_ITEM: usize = 0x03E8_F0B0;
    pub const OUTFIT_REQUEST_ID: usize = 0x03E8_4BB0;
    pub const OUTFIT_REQUEST_IS_LOADED: usize = 0x03E8_9020;
    pub const PED_APPLY_OUTFIT_REQUEST: usize = 0x03E8_2A30;
    pub const PED_STRIP_ITEM: usize = 0x03E8_F1D0;
}

pub const LOCK_ENTER: usize = 0x0000_4B40;
pub const LOCK_LEAVE: usize = 0x04D9_DAB0;
pub const OUTFIT_LOCK: usize = 0x0789_5AB8;
pub const OUTFIT_LOOKUP: usize = 0x0277_2490;
pub const OUTFIT_REQUEST: usize = 0x0279_93D0;

pub mod outfit {
    pub const ITEM_COUNT: usize = 76;
    pub const ITEMS: usize = 80;
    pub const MAX_ITEMS: u32 = 255;
    pub const OWNER_SCRIPT: i32 = 6;
}

/// Playable character models (64-bit archetype hashes).
pub const CHARACTER_MODELS: &[(&str, u64)] = &[
    ("Jason", 0xFBF1_DAE4_1545_B75D),
    ("Lucia", 0x6B13_B6B4_3F95_9856),
    ("Mandy", 0x9546_0BFD_B390_7738),
];

/// Native character look/appearance routines (build 1.0.2.1).
pub const LOOK_DEFAULT: usize = 0x05B5_6080;
pub const LOOK_LOAD: usize = 0x05BA_FA20;
pub const LOOK_OUTFIT_RECORD: usize = 0x0277_8940;
pub const LOOK_DRESS_PED: usize = 0x019E_4E60;
pub const LOOK_RECORD_TOKEN: usize = 0x3D8;

