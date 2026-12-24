use std::collections::{BTreeMap, BTreeSet};

use crate::anim;
use crate::vehstate::{self, State};
use crate::syncreport::K_ENTITY_PLAYER;
use crate::wire::{Item, ENTITY_VEHICLE, ITEM_NODE, KIND_VEH_HIT};

pub const K_LOOK_COMP_RVA: u32 = 0x4E6_8150;
pub const K_PRESET_AT: u32 = 0x2E4;
pub const K_APPLY_PRESET: u64 = 0x6641_A3E9_5C5A_9BCF;
pub const K_STATE_STORE_RVA: u32 = 0x4E9_DBE0;
pub const K_STATE_BOOL_RVA: u32 = 0x6BD00;
pub const K_OBJECT_FROM_REF_RVA: u32 = 0xC51_680;
pub const K_LIGHTS_VAR: u32 = 0xC6A2_C4F2;
pub const K_HIGH_BEAM_VAR: u32 = 0xE3A0_BAC9;
pub const K_GET_PAINT_SLOT: u64 = 0x5F92_5840_40AF_FA8B;
pub const K_FIT_MOD_ITEM: u64 = 0xF8D9_720A_B963_3C40;
pub const K_REMOVE_MOD_ITEM: u64 = 0xBAF4_5734_DD93_7C4E;
pub const K_PAINT1: u32 = 0xFDB5_08CB;
pub const K_PAINT2: u32 = 0x9685_3611;
pub const K_SIREN_PARTS: [u32; 4] = [0x4FD2_48B1, 0xE98F_6CA0, 0xECEA_BCD5, 0x8B99_F1D5];
pub const K_PRESSING_HORN: u64 = 0x379E_C409_C764_E2E7;
pub const K_HORN_FOR: u64 = 0x7301_8455_AC00_2583;
pub const K_STOP_HORN: u64 = 0xF11E_7CCD_193A_47CC;
pub const K_ROOF_STATE: u64 = 0xB0FD_0B99_6326_BA85;
pub const K_LOWER_ROOF: u64 = 0x2B04_D92D_74EB_602D;
pub const K_RAISE_ROOF: u64 = 0x7B97_9FB6_14C5_499E;
pub const K_GET_DIRT: u64 = 0x08DE_C777_10F8_6AAA;
pub const K_SET_DIRT: u64 = 0x116E_A2F5_8A73_CB9F;
pub const K_ON_FIRE_NOW: u64 = 0x31DA_83C1_E428_3C8E;
pub const K_START_FIRE: u64 = 0x5BB2_97DD_3B23_8BE7;
pub const K_STOP_FIRE: u64 = 0x3BF3_E167_7C6F_8AE2;
pub const K_FIRE_INTENSITY: f32 = 1.0;
pub const K_SET_SIREN_MODE: u64 = 0x23E8_2748_BCEE_97B8;
pub const K_SET_INDICATOR: u64 = 0x1561_A233_A564_614A;
pub const K_DOOR_FULLY_OPEN: u64 = 0xC385_6EF8_851E_6EEB;
pub const K_DOOR_BROKEN: u64 = 0xFD52_CBFD_1686_44A9;
pub const K_TYRE_BURST: u64 = 0x0522_993D_5719_2214;
pub const K_WINDOW_INTACT: u64 = 0xC1FA_4ED3_F186_EF59;
pub const K_BODY_HEALTH: u64 = 0x81CC_3E91_BDEE_C47A;
pub const K_ENGINE_HEALTH: u64 = 0xBC4D_DF7E_6F24_0053;
pub const K_SET_FIXED: u64 = 0x562E_51A9_867E_ED7D;
pub const K_SET_BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B;
pub const K_SET_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
pub const K_SET_DOOR_BROKEN: u64 = 0x5E39_287F_6999_30DF;
pub const K_SET_DOOR_OPEN: u64 = 0x5B98_DBED_AAF3_1C6D;
pub const K_SET_DOOR_SHUT: u64 = 0xE02F_15F6_95C3_DB46;
pub const K_SET_TYRE_BURST: u64 = 0x7EBE_F0D1_E7E8_8C8D;
pub const K_SMASH_WINDOW: u64 = 0x6E20_D1C3_6CF3_23AE;
pub const K_REMOVE_WINDOW: u64 = 0xEA0D_220E_8BA0_EA5D;
pub const K_ASK_BURNOUT: u64 = 0x03F9_F3B7_C0AF_D657;
pub const K_PUT_BURNOUT: u64 = 0x7DC6_79BC_88D6_D0F1;
pub const K_EXPLODE_VEHICLE: u64 = 0x13A8_9628_8A23_1261;
pub const K_SET_LIGHTS: u64 = 0x6AD3_5182_9D60_F5F1;
pub const K_SET_FULLBEAM: u64 = 0x9408_EC23_8C9C_66B2;
pub const K_SIREN_ON: u64 = 0x2BD8_340A_7E06_12F6;
pub const K_SIREN_AUDIO_ON: u64 = 0xC320_47AE_EAF9_E21B;
pub const K_SET_MUTED_SIRENS: u64 = 0xA8F2_1F3C_1960_BF50;
pub const K_ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;
pub const K_SIREN_NO_DRIVER: u64 = 0x4691_430D_E010_F97C;
pub const K_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
pub const K_DOOR_LOCK_STATUS: u64 = 0xB0DB_962C_3798_02EB;
pub const K_RADIO_INDEX: u64 = 0x3F95_236C_1750_883B;
pub const K_GET_ENTERING: u64 = 0x27C8_5A03_06D9_6E51;
pub const K_GET_ENTER_SEAT: u64 = 0x29BE_432D_90B3_7A53;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub veh_state: bool,
    pub veh_look: bool,
    pub veh_parts: bool,
    pub veh_burnout: bool,
    pub veh_lights: bool,
    pub veh_wreck: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            veh_state: true,
            veh_look: true,
            veh_parts: true,
            veh_burnout: true,
            veh_lights: true,
            veh_wreck: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightsAsk {
    Read(bool, bool),
    NoVars,
    Fault,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MyVehicle {
    pub net: u16,
    pub veh: u64,
    pub handed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
    pub veh_net: u16,
    pub board: anim::BoardState,
    pub have_motion: bool,
    pub motion_at: u64,
    pub motion_bits: u8,
    pub enter_net: u16,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            kind: K_ENTITY_PLAYER,
            spawned: false,
            ped: 0,
            veh_net: 0,
            board: anim::BoardState::default(),
            have_motion: false,
            motion_at: 0,
            motion_bits: 0,
            enter_net: 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    pub st: State,
    pub version: u16,
    pub any: bool,
    pub sent_at: u64,
    pub said_at: u64,
    pub read: u64,
    pub hit_at: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HitIn {
    pub net: u16,
    pub windows: u8,
    pub tyres: u8,
}

#[derive(Debug, Clone)]
pub struct Copy {
    pub v: u64,
    pub since: u64,
    pub preset: u32,
    pub tries: i32,
    pub tried_at: u64,
    pub said: bool,
    pub paint_pri: u32,
    pub paint_sec: u32,
    pub paint_tries: i32,
    pub paint_at: u64,
    pub paint_said: bool,
    pub have: State,
    pub have_read: bool,
    pub burnout: bool,
    pub parts_settled: bool,
    pub parts_after: u64,
    pub lights_at: u64,
    pub lights_said_at: u64,
    pub lights_want: u8,
    pub lights_tries: i32,
    pub high_held: bool,
    pub high_again: i32,
    pub busy_until: u64,
    pub said_at: u64,
    pub seats: [u64; 4],
    pub seats_read: bool,
    pub we_in: bool,
    pub wrecked: bool,
    pub horn: bool,
    pub engine_on: bool,
    pub siren_audio: bool,
    pub locked: bool,
    pub siren_at: u64,
    pub roof_at: u64,
    pub fire_at: u64,
    pub fire_lit: bool,
    pub siren_parts: bool,
    pub indicators: u8,
    pub indicators_at: u64,
    pub radio: u32,
    pub told_windows: u8,
    pub told_tyres: u8,
    pub hit_scan_at: u64,
    pub smash_check: u8,
    pub smash_check_at: u64,
}

impl Default for Copy {
    fn default() -> Self {
        Copy {
            v: 0,
            since: 0,
            preset: 0,
            tries: 0,
            tried_at: 0,
            said: false,
            paint_pri: 0,
            paint_sec: 0,
            paint_tries: 0,
            paint_at: 0,
            paint_said: false,
            have: State::default(),
            have_read: false,
            burnout: false,
            parts_settled: false,
            parts_after: 0,
            lights_at: 0,
            lights_said_at: 0,
            lights_want: 0,
            lights_tries: 0,
            high_held: false,
            high_again: 0,
            busy_until: 0,
            said_at: 0,
            seats: [0; 4],
            seats_read: false,
            we_in: false,
            wrecked: false,
            horn: false,
            engine_on: false,
            siren_audio: false,
            locked: false,
            siren_at: 0,
            roof_at: 0,
            fire_at: 0,
            fire_lit: false,
            siren_parts: false,
            indicators: 0,
            indicators_at: 0,
            radio: 0,
            told_windows: 0,
            told_tyres: 0,
            hit_scan_at: 0,
            smash_check: 0,
            smash_check_at: 0,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn ped_valid(&mut self, ped: u64) -> bool;
    fn now_ms(&mut self) -> u64;
    fn game_base(&mut self) -> u64;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn head_text(&mut self, rva: u32) -> String;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_dead(&mut self, entity: u64) -> Option<bool>;
    fn vehicle_object(&mut self, v: u64) -> Option<(u64, u32)>;
    fn look_comp(&mut self, id: u32) -> u64;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn ask_lights(&mut self, id: u32) -> LightsAsk;
    fn put_lights(&mut self, v: u64, lights: bool, high: bool, set_lights: bool, set_high: bool) -> bool;
    fn apply_preset(&mut self, v: u64, preset: u32) -> bool;
    fn paint_slot(&mut self, v: u64, slot: u32) -> u32;
    fn fit_mod(&mut self, v: u64, item: u32) -> bool;
    fn remove_mod_item(&mut self, v: u64, item: u32) -> bool;
    fn ask_parts(&mut self, v: u64) -> Option<[u8; vehstate::K_PARTS]>;
    fn set_vehicle_fixed(&mut self, v: u64) -> bool;
    fn set_body_health(&mut self, v: u64, health: f32) -> bool;
    fn set_engine_health(&mut self, v: u64, health: f32) -> bool;
    fn set_door_broken(&mut self, v: u64, i: usize, destroy: bool) -> bool;
    fn set_door_open(&mut self, v: u64, i: usize) -> bool;
    fn set_door_shut(&mut self, v: u64, i: usize) -> bool;
    fn tyre_burst(&mut self, v: u64, i: usize) -> Option<bool>;
    fn set_tyre_burst(&mut self, v: u64, i: usize) -> bool;
    fn window_intact(&mut self, v: u64, i: usize) -> Option<bool>;
    fn smash_window(&mut self, v: u64, i: usize) -> bool;
    fn remove_window(&mut self, v: u64, i: usize) -> bool;
    fn ask_burnout(&mut self, v: u64) -> Option<bool>;
    fn put_burnout(&mut self, v: u64, on: bool) -> bool;
    fn explode_vehicle(&mut self, v: u64, quiet: bool) -> bool;
    fn ped_in_vehicle(&mut self, ped: u64, v: u64) -> bool;
    fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64;
    fn pressing_horn(&mut self, ped: u64) -> Option<bool>;
    fn dirt_level(&mut self, v: u64) -> Option<f32>;
    fn roof_state(&mut self, v: u64) -> Option<i32>;
    fn on_fire_now(&mut self, v: u64) -> Option<bool>;
    fn siren_on(&mut self, v: u64) -> Option<bool>;
    fn siren_audio_on(&mut self, v: u64) -> Option<bool>;
    fn engine_health(&mut self, v: u64) -> Option<f32>;
    fn door_lock_status(&mut self, v: u64) -> Option<i32>;
    fn radio_station_index(&mut self) -> Option<i32>;
    fn horn_for(&mut self, v: u64, ms: i64) -> bool;
    fn stop_horn(&mut self, v: u64) -> bool;
    fn set_dirt(&mut self, v: u64, dirt: f32) -> bool;
    fn start_fire(&mut self, v: u64, intensity: f32) -> bool;
    fn stop_fire(&mut self, v: u64) -> bool;
    fn roof_move(&mut self, v: u64, down: bool, at_once: bool) -> bool;
    fn set_indicator(&mut self, v: u64, left: bool, on: bool) -> bool;
    fn set_engine_on(&mut self, v: u64, on: bool) -> bool;
    fn set_siren_no_driver(&mut self, v: u64, on: bool) -> bool;
    fn set_muted_sirens(&mut self, v: u64, muted: bool) -> bool;
    fn set_siren_mode(&mut self, v: u64, on: bool) -> bool;
    fn set_doors_locked(&mut self, v: u64, mode: i32) -> bool;
    fn my_vehicles(&mut self) -> Vec<MyVehicle>;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn veh_owner(&mut self, net: u16) -> Option<u16>;
    fn guarded_entering(&mut self, me: u64) -> Option<(u64, i32)>;
    fn model_of(&mut self, v: u64) -> u64;
    fn srv_veh_hits(&mut self) -> bool;
    fn last_shot_sent(&mut self) -> u64;
    fn tuningsync_blocked(&mut self, net: u16, now: u64) -> bool;
    fn tuningsync_equipped(&mut self, net: u16) -> bool;
    fn tuningsync_invalidate(&mut self, net: u16, now: u64);
    fn deformationsync_restoring(&mut self, net: u16) -> bool;
    fn deformationsync_invalidate(&mut self, net: u16, now: u64);
    fn platesync_after_preset(&mut self, net: u16, now: u64);
    fn boom_theirs(&mut self, x: f32, y: f32, z: f32, now: u64);
    fn push_item(&mut self, item: Item);
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: String);
}

pub struct VehSync {
    pub cfg: Config,
    pub on_state: i32,
    pub look: i32,
    pub lights: i32,
    pub paint: i32,
    pub base: u64,
    pub known: BTreeMap<u16, Known>,
    pub hits_in: Vec<HitIn>,
    pub no_smash: BTreeSet<u64>,
    pub copies: BTreeMap<u16, Copy>,
    pub player_car: BTreeMap<u16, u16>,
    pub player_left: BTreeMap<u16, u16>,
    pub last_step: u64,
    pub parts_broken: bool,
    pub burnout_broken: bool,
    pub wreck_broken: bool,
    pub polish_broken: bool,
    pub polish_log_at: u64,
    pub polish_applied: u32,
    pub polish_errors: u32,
    pub roof_seen: i32,
    pub horn_said_at: u64,
    pub door_lock_here: u64,
    pub door_lock_was: i32,
    pub siren_lines: i32,
    pub roof_lines: i32,
    pub indicator_lines: i32,
}

impl Default for VehSync {
    fn default() -> Self {
        VehSync::new()
    }
}

impl VehSync {
    pub fn new() -> Self {
        VehSync {
            cfg: Config::default(),
            on_state: -1,
            look: -1,
            lights: -1,
            paint: -1,
            base: 0,
            known: BTreeMap::new(),
            hits_in: Vec::new(),
            no_smash: BTreeSet::new(),
            copies: BTreeMap::new(),
            player_car: BTreeMap::new(),
            player_left: BTreeMap::new(),
            last_step: 0,
            parts_broken: false,
            burnout_broken: false,
            wreck_broken: false,
            polish_broken: false,
            polish_log_at: 0,
            polish_applied: 0,
            polish_errors: 0,
            roof_seen: -1,
            horn_said_at: 0,
            door_lock_here: 0,
            door_lock_was: 1,
            siren_lines: 0,
            roof_lines: 0,
            indicator_lines: 0,
        }
    }
}

impl VehSync {
    pub fn on<H: Host>(&mut self, host: &mut H) -> bool {
        if self.on_state >= 0 {
            return self.on_state == 1;
        }
        self.on_state = 0;
        if !self.cfg.veh_state {
            host.log("veh state: off: veh_state=0".to_string());
            host.log("veh look: off: veh_state=0".to_string());
            host.log("veh lights: off: veh_state=0".to_string());
            self.look = 0;
            self.lights = 0;
            return false;
        }
        self.on_state = 1;
        host.log(format!(
            "veh state: on (node {}; parts {}, burnout {})",
            vehstate::NODE_VEHSTATE,
            self.cfg.veh_parts as i32,
            self.cfg.veh_burnout as i32
        ));
        self.look = 0;
        self.base = host.game_base();
        if !self.cfg.veh_look {
            host.log("veh look: off: veh_look=0".to_string());
        } else if self.base == 0 {
            host.log("veh look: off: no game image".to_string());
        } else if !host.head_matches(K_LOOK_COMP_RVA) || !host.head_matches(K_OBJECT_FROM_REF_RVA) {
            let (rva, what) = if !host.head_matches(K_LOOK_COMP_RVA) {
                (K_LOOK_COMP_RVA, "appearance lookup")
            } else {
                (K_OBJECT_FROM_REF_RVA, "object lookup")
            };
            let text = host.head_text(rva);
            host.log(format!(
                "veh look: off: the {} at +0x{:X} is not what the dump has ({})",
                what, rva, text
            ));
        } else {
            self.look = 1;
            host.log("veh look: on (appearance lookup matches the dump)".to_string());
        }
        self.paint = 0;
        if !host.native_exists(K_GET_PAINT_SLOT)
            || !host.native_exists(K_FIT_MOD_ITEM)
            || !host.native_exists(K_REMOVE_MOD_ITEM)
        {
            host.log("veh paint: off: mod-slot natives not in this game".to_string());
        } else if self.base == 0
            || !host.head_matches(K_LOOK_COMP_RVA)
            || !host.head_matches(K_OBJECT_FROM_REF_RVA)
        {
            host.log("veh paint: off: the mod component's lookup is not what the dump has".to_string());
        } else {
            self.paint = 1;
            host.log("veh paint: on (mod-slot natives found; Kerosene vehcustom path)".to_string());
        }
        self.lights = 0;
        if !self.cfg.veh_lights {
            host.log("veh lights: off: veh_lights=0".to_string());
        } else if self.base == 0 {
            host.log("veh lights: off: no game image".to_string());
        } else {
            let fns = [
                (K_STATE_STORE_RVA, "vehicle variables lookup"),
                (K_STATE_BOOL_RVA, "vehicle variable read"),
                (K_OBJECT_FROM_REF_RVA, "object lookup"),
            ];
            let mut wrong = None;
            for (rva, what) in fns {
                if wrong.is_none() && !host.head_matches(rva) {
                    wrong = Some((rva, what));
                }
            }
            if let Some((rva, what)) = wrong {
                let text = host.head_text(rva);
                host.log(format!(
                    "veh lights: off: the {} at +0x{:X} is not what the dump has ({})",
                    what, rva, text
                ));
            } else {
                self.lights = 1;
                host.log("veh lights: on (the lights' reader matches the dump)".to_string());
            }
        }
        true
    }

    pub fn read_preset<H: Host>(&self, host: &mut H, v: u64, preset: &mut u32) -> bool {
        if self.look != 1 {
            return false;
        }
        let Some((_object, id)) = host.vehicle_object(v) else {
            return false;
        };
        let comp = host.look_comp(id);
        if comp < 0x10000 {
            return false;
        }
        match host.read_u32(comp + u64::from(K_PRESET_AT)) {
            Some(p) => {
                *preset = p;
                true
            }
            None => false,
        }
    }

    pub fn read_lights<H: Host>(&mut self, host: &mut H, v: u64) -> Option<(bool, bool)> {
        if self.lights != 1 {
            return None;
        }
        let (_object, id) = host.vehicle_object(v)?;
        let got = match host.ask_lights(id) {
            LightsAsk::Read(lights, high) => Some((lights, high)),
            LightsAsk::NoVars => None,
            LightsAsk::Fault => {
                self.lights = 0;
                host.log("veh lights: off: reading them failed (guarded)".to_string());
                None
            }
        };
        got
    }

    pub fn paint_slot<H: Host>(host: &mut H, v: u64, slot: u32) -> u32 {
        vehstate::paint_item(host.paint_slot(v, slot), slot)
    }

    pub fn read_paint<H: Host>(
        &self,
        host: &mut H,
        v: u64,
        pri: &mut u32,
        sec: &mut u32,
    ) -> bool {
        *pri = 0;
        *sec = 0;
        if self.paint != 1 {
            return false;
        }
        *pri = Self::paint_slot(host, v, K_PAINT1);
        *sec = Self::paint_slot(host, v, K_PAINT2);
        *pri != 0 || *sec != 0
    }

    pub fn has_mod_comp<H: Host>(host: &mut H, v: u64) -> bool {
        let Some((_object, id)) = host.vehicle_object(v) else {
            return false;
        };
        host.look_comp(id) >= 0x10000
    }

    pub fn put_paint<H: Host>(host: &mut H, v: u64, slot: u32, item: u32) -> bool {
        let cur = Self::paint_slot(host, v, slot);
        if item == 0 || cur == item {
            return true;
        }
        if cur != 0 && !host.remove_mod_item(v, cur) {
            return false;
        }
        host.fit_mod(v, item)
    }

    pub fn apply_siren<H: Host>(host: &mut H, v: u64) {
        for part in K_SIREN_PARTS {
            let _ = host.fit_mod(v, part);
        }
    }

    pub fn ask_parts<H: Host>(host: &mut H, v: u64, b: &mut [u8; vehstate::K_PARTS]) -> bool {
        match host.ask_parts(v) {
            Some(p) => {
                *b = p;
                true
            }
            None => false,
        }
    }

    pub fn read_parts<H: Host>(
        &mut self,
        host: &mut H,
        v: u64,
        b: &mut [u8; vehstate::K_PARTS],
    ) -> bool {
        if !self.cfg.veh_parts || self.parts_broken {
            return false;
        }
        if Self::ask_parts(host, v, b) {
            return true;
        }
        self.parts_broken = true;
        host.log("veh state: parts off: a vehicle query failed (guarded)".to_string());
        false
    }

    pub fn put_parts<H: Host>(
        host: &mut H,
        v: u64,
        have0: &[u8; vehstate::K_PARTS],
        want: &[u8; vehstate::K_PARTS],
        made: bool,
        smash: bool,
        smashed: &mut u8,
    ) -> i32 {
        let mut have = *have0;
        let mut calls = 0;
        if vehstate::needs_repair(&have, want) {
            if !host.set_vehicle_fixed(v) {
                return -1;
            }
            calls += 1;
            have = State::default().parts;
        }
        if (i32::from(want[vehstate::K_BODY]) - i32::from(have[vehstate::K_BODY])).abs() >= 8 {
            if !host.set_body_health(v, f32::from(want[vehstate::K_BODY]) / 250.0) {
                return -1;
            }
            calls += 1;
        }
        if (i32::from(want[vehstate::K_ENGINE]) - i32::from(have[vehstate::K_ENGINE])).abs() >= 8 {
            if !host.set_engine_health(v, f32::from(want[vehstate::K_ENGINE]) / 250.0) {
                return -1;
            }
            calls += 1;
        }
        for i in 0..6usize {
            let bit = 1u8 << i;
            let broken = want[vehstate::K_DOORS_BROKEN] & bit != 0;
            if broken && have[vehstate::K_DOORS_BROKEN] & bit == 0 {
                if !host.set_door_broken(v, i, made) {
                    return -1;
                }
                calls += 1;
            } else if !broken
                && (want[vehstate::K_DOORS_OPEN] ^ have[vehstate::K_DOORS_OPEN]) & bit != 0
            {
                let ok = if want[vehstate::K_DOORS_OPEN] & bit != 0 {
                    host.set_door_open(v, i)
                } else {
                    host.set_door_shut(v, i)
                };
                if !ok {
                    return -1;
                }
                calls += 1;
            }
            if want[vehstate::K_TYRES] & bit != 0 && have[vehstate::K_TYRES] & bit == 0 {
                if !host.set_tyre_burst(v, i) {
                    return -1;
                }
                calls += 1;
            }
            if want[vehstate::K_WINDOWS] & bit != 0 && have[vehstate::K_WINDOWS] & bit == 0 {
                let ok = if smash {
                    if host.smash_window(v, i) {
                        *smashed |= bit;
                        true
                    } else {
                        false
                    }
                } else {
                    host.remove_window(v, i)
                };
                if !ok {
                    return -1;
                }
                calls += 1;
            }
        }
        calls
    }

    pub fn windows_intact<H: Host>(host: &mut H, v: u64, mask: u8, intact: &mut u8) -> bool {
        *intact = 0;
        for i in 0..6usize {
            let bit = 1u8 << i;
            if mask & bit != 0 {
                match host.window_intact(v, i) {
                    Some(true) => *intact |= bit,
                    Some(false) => {}
                    None => return false,
                }
            }
        }
        true
    }

    pub fn remove_windows<H: Host>(host: &mut H, v: u64, mask: u8) -> bool {
        for i in 0..6usize {
            if mask & (1u8 << i) != 0 && !host.remove_window(v, i) {
                return false;
            }
        }
        true
    }

    pub fn break_ours<H: Host>(host: &mut H, v: u64, windows: u8, tyres: u8) -> i32 {
        let mut calls = 0;
        for i in 0..6usize {
            let bit = 1u8 << i;
            if windows & bit != 0 {
                match host.window_intact(v, i) {
                    Some(true) => {
                        if !host.smash_window(v, i) {
                            return -1;
                        }
                        calls += 1;
                    }
                    Some(false) => {}
                    None => return -1,
                }
            }
            if tyres & bit != 0 {
                match host.tyre_burst(v, i) {
                    Some(false) => {
                        if !host.set_tyre_burst(v, i) {
                            return -1;
                        }
                        calls += 1;
                    }
                    Some(true) => {}
                    None => return -1,
                }
            }
        }
        calls
    }

    fn burnout_failed<H: Host>(&mut self, host: &mut H) {
        self.burnout_broken = true;
        host.log(
            "veh state: burnout off: IS_VEHICLE_IN_BURNOUT or SET_VEHICLE_BURNOUT failed (guarded)"
                .to_string(),
        );
    }

    pub fn parts_text(s: &State) -> String {
        let lights = if s.flags & vehstate::K_LIGHTS_KNOWN == 0 {
            "not read"
        } else if s.flags & vehstate::K_HIGH_BEAMS != 0 {
            "high beams"
        } else if s.flags & vehstate::K_LIGHTS != 0 {
            "on"
        } else {
            "off"
        };
        format!(
            "doors open 0x{:02X} broken 0x{:02X}, tyres 0x{:02X}, windows gone 0x{:02X}, body {} engine {}, lights {}{}",
            s.parts[0],
            s.parts[1],
            s.parts[2],
            s.parts[3],
            s.parts[4],
            s.parts[5],
            lights,
            if s.flags & vehstate::K_BURNOUT != 0 { ", burnout" } else { "" }
        )
    }

    pub fn forget(&mut self, net: u16) {
        self.known.remove(&net);
        self.copies.remove(&net);
    }

    pub fn is_wreck<H: Host>(host: &mut H, v: u64, dead: &mut bool) -> bool {
        match host.entity_dead(v) {
            Some(d) => {
                *dead = d;
                true
            }
            None => false,
        }
    }

    pub fn reset(&mut self) {
        self.known.clear();
        self.copies.clear();
        self.hits_in.clear();
        self.player_car.clear();
        self.player_left.clear();
    }

    pub fn on_node<H: Host>(&mut self, host: &mut H, net: u16, version: u16, d: &[u8]) {
        let Some(st) = vehstate::read(d) else {
            return;
        };
        let k = self.known.entry(net).or_default();
        if st.preset != 0 && (!k.any || st.preset != k.st.preset) {
            host.log(format!(
                "veh look: vehicle {} preset 0x{:08X} (its driver's)",
                net, st.preset
            ));
        }
        k.st = st;
        k.version = version;
        k.any = true;
    }

    pub fn send<H: Host>(&mut self, host: &mut H, net: u16, k: &mut Known, st: &State) {
        k.st = *st;
        k.any = true;
        k.sent_at = host.now_ms();
        let it = Item {
            kind: ITEM_NODE,
            net,
            node: vehstate::NODE_VEHSTATE,
            version: {
                k.version = k.version.wrapping_add(1);
                k.version
            },
            data: vehstate::data(st),
            ..Item::default()
        };
        host.push_item(it);
    }
}

fn roof_down(state: i32) -> bool {
    state == 1 || state == 2
}

impl VehSync {
    pub fn read_polish<H: Host>(
        &mut self,
        host: &mut H,
        v: u64,
        me: u64,
        st: &mut State,
    ) -> bool {
        if self.polish_broken {
            return false;
        }
        macro_rules! need {
            ($e:expr) => {
                match $e {
                    Some(v) => v,
                    None => {
                        self.polish_broken = true;
                        self.polish_errors += 1;
                        host.log("veh polish: off: readPolish failed (guarded)".to_string());
                        return false;
                    }
                }
            };
        }
        if host.ped_in_seat(v, -1) == me && need!(host.pressing_horn(me)) {
            st.flags2 |= vehstate::K_HORN;
            let now = host.now_ms();
            if now - self.horn_said_at >= 5000 {
                host.log("veh polish: ours: horn pressed".to_string());
            }
            self.horn_said_at = now;
        }
        if let Some(dirt) = host.dirt_level(v) {
            if dirt >= 0.0 && dirt <= 1.0 {
                st.dirt = (dirt * f32::from(vehstate::K_DIRT_STEPS) + 0.5) as u8;
            }
        }
        let roof = need!(host.roof_state(v));
        if roof != self.roof_seen {
            if self.roof_seen >= 0 || roof != 0 {
                host.log(format!(
                    "veh polish: ours: convertible roof state {} (was {})",
                    roof, self.roof_seen
                ));
            }
            self.roof_seen = roof;
        }
        st.flags3 = if roof_down(roof) { vehstate::K_ROOF_DOWN } else { 0 };
        if need!(host.on_fire_now(v)) {
            st.flags3 |= vehstate::K_ON_FIRE;
        }
        st.flags2 |= vehstate::K_BODY_KNOWN;
        if need!(host.siren_on(v)) {
            st.flags |= vehstate::K_SIREN;
        }
        if need!(host.siren_audio_on(v)) {
            st.flags2 |= vehstate::K_SIREN_AUDIO;
        }
        if need!(host.engine_health(v)) > 0.05 && host.ped_in_vehicle(me, v) {
            st.flags2 |= vehstate::K_ENGINE_ON;
        }
        let lock_st = if v == self.door_lock_here {
            self.door_lock_was
        } else {
            need!(host.door_lock_status(v))
        };
        if lock_st >= 2 {
            st.flags2 |= vehstate::K_DOORS_LOCKED;
        }
        if host.ped_in_vehicle(me, v) {
            let idx = need!(host.radio_station_index());
            if idx >= 0 && idx < 255 {
                st.radio_station = (idx + 1) as u32;
                st.flags2 |= vehstate::K_RADIO_KNOWN;
            }
        }
        true
    }

    fn polish_failed<H: Host>(&mut self, host: &mut H) {
        self.polish_broken = true;
        self.polish_errors += 1;
        host.log("veh polish: off: applyPolish failed (guarded)".to_string());
    }

    pub fn apply_polish<H: Host>(
        &mut self,
        host: &mut H,
        c: &mut Copy,
        net: u16,
        st: &State,
        now: u64,
        body: bool,
    ) {
        if self.polish_broken || now - c.since < 1500 {
            return;
        }
        macro_rules! check {
            ($e:expr) => {
                if !$e {
                    self.polish_failed(host);
                    return;
                }
            };
        }
        let want_horn = st.flags2 & vehstate::K_HORN != 0;
        if want_horn != c.horn {
            if want_horn {
                check!(host.horn_for(c.v, -1));
            } else {
                check!(host.stop_horn(c.v));
            }
            c.horn = want_horn;
            self.polish_applied += 1;
        }
        if body
            && !apply_body(
                host,
                c,
                net,
                st,
                now,
                &mut self.polish_applied,
                &mut self.roof_lines,
            )
        {
            self.polish_failed(host);
            return;
        }
        let want_ind = st.flags & (vehstate::K_INDICATOR_LEFT | vehstate::K_INDICATOR_RIGHT);
        if want_ind != c.indicators || (want_ind != 0 && now - c.indicators_at >= 3000) {
            check!(host.set_indicator(c.v, true, want_ind & vehstate::K_INDICATOR_LEFT != 0));
            check!(host.set_indicator(c.v, false, want_ind & vehstate::K_INDICATOR_RIGHT != 0));
            if want_ind != c.indicators {
                if self.indicator_lines < 40 {
                    self.indicator_lines += 1;
                    let what = if want_ind
                        == (vehstate::K_INDICATOR_LEFT | vehstate::K_INDICATOR_RIGHT)
                    {
                        "both (hazards)"
                    } else if want_ind == vehstate::K_INDICATOR_LEFT {
                        "left"
                    } else if want_ind != 0 {
                        "right"
                    } else {
                        "off"
                    };
                    host.log(format!(
                        "veh polish: copy of vehicle {}: indicators {}",
                        net, what
                    ));
                }
                self.polish_applied += 1;
            }
            c.indicators = want_ind;
            c.indicators_at = now;
        }
        let want_engine = st.flags2 & vehstate::K_ENGINE_ON != 0;
        if want_engine != c.engine_on {
            check!(host.set_engine_on(c.v, want_engine));
            c.engine_on = want_engine;
            self.polish_applied += 1;
        }
        let want_aud = st.flags2 & vehstate::K_SIREN_AUDIO != 0;
        if want_aud != c.siren_audio {
            check!(host.set_siren_no_driver(c.v, want_aud));
            c.siren_audio = want_aud;
            self.polish_applied += 1;
        }
        if !apply_siren_state(
            host,
            c,
            net,
            st,
            now,
            &mut self.polish_applied,
            &mut self.siren_lines,
        ) {
            self.polish_failed(host);
            return;
        }
        let want_lock = st.flags2 & vehstate::K_DOORS_LOCKED != 0;
        if want_lock != c.locked {
            check!(host.set_doors_locked(c.v, if want_lock { 2 } else { 1 }));
            c.locked = want_lock;
            self.polish_applied += 1;
        }
        if st.flags2 & vehstate::K_RADIO_KNOWN != 0 && st.radio_station != c.radio {
            c.radio = st.radio_station;
            self.polish_applied += 1;
        }
    }
}

fn apply_siren_state<H: Host>(
    host: &mut H,
    c: &mut Copy,
    net: u16,
    st: &State,
    now: u64,
    applied: &mut u32,
    lines: &mut i32,
) -> bool {
    let lights = st.flags & vehstate::K_SIREN != 0;
    let sound = lights && st.flags2 & vehstate::K_SIREN_AUDIO != 0;
    let Some(on) = host.siren_on(c.v) else {
        return false;
    };
    let heard = if on {
        match host.siren_audio_on(c.v) {
            Some(v) => v,
            None => return false,
        }
    } else {
        false
    };
    if (on == lights && heard == sound) || now - c.siren_at < 1500 {
        return true;
    }
    c.siren_at = now;
    if !host.set_muted_sirens(c.v, lights && !sound) {
        return false;
    }
    if on != lights && !host.set_siren_mode(c.v, lights) {
        return false;
    }
    *applied += 1;
    if *lines < 40 {
        *lines += 1;
        let want = if !lights {
            "off"
        } else if sound {
            "on with sound"
        } else {
            "on, lights alone"
        };
        let had = if !on {
            "off"
        } else if heard {
            "on with sound"
        } else {
            "on, lights alone"
        };
        host.log(format!(
            "veh polish: copy of vehicle {}: siren {} (it had it {}){}",
            net,
            want,
            had,
            if *lines == 40 { " (last siren line)" } else { "" }
        ));
    }
    true
}

fn apply_body<H: Host>(
    host: &mut H,
    c: &mut Copy,
    net: u16,
    st: &State,
    now: u64,
    applied: &mut u32,
    roof_lines: &mut i32,
) -> bool {
    if st.flags2 & vehstate::K_BODY_KNOWN == 0 {
        return true;
    }
    let want = f32::from(st.dirt) / f32::from(vehstate::K_DIRT_STEPS);
    if let Some(have) = host.dirt_level(c.v) {
        if have >= 0.0 && have <= 1.0 {
            let lo = want - 0.5f32 / f32::from(vehstate::K_DIRT_STEPS);
            let hi = want + 0.5f32 / f32::from(vehstate::K_DIRT_STEPS);
            if !(have >= lo && have <= hi) {
                if !host.set_dirt(c.v, want) {
                    return false;
                }
                *applied += 1;
            }
        }
    }
    let burn = st.flags3 & vehstate::K_ON_FIRE != 0;
    let Some(burning) = host.on_fire_now(c.v) else {
        return false;
    };
    if burn && !burning && now - c.fire_at >= 3000 {
        c.fire_at = now;
        c.fire_lit = true;
        if !host.start_fire(c.v, K_FIRE_INTENSITY) {
            return false;
        }
        *applied += 1;
        host.log(format!(
            "veh polish: copy of vehicle {}: on fire as its driver's",
            net
        ));
    } else if !burn && burning && c.fire_lit {
        c.fire_lit = false;
        if !host.stop_fire(c.v) {
            return false;
        }
        *applied += 1;
        host.log(format!(
            "veh polish: copy of vehicle {}: fire out as its driver's",
            net
        ));
    }
    if !burn && !burning {
        c.fire_lit = false;
    }
    let down = st.flags3 & vehstate::K_ROOF_DOWN != 0;
    let Some(roof) = host.roof_state(c.v) else {
        return false;
    };
    if down == roof_down(roof) || now - c.roof_at < 2000 {
        return true;
    }
    c.roof_at = now;
    let at_once = now - c.since < 5000;
    if !host.roof_move(c.v, down, at_once) {
        return false;
    }
    *applied += 1;
    if *roof_lines < 20 {
        *roof_lines += 1;
        host.log(format!(
            "veh polish: copy of vehicle {}: roof {}{} (its state was {})",
            net,
            if down { "lowered" } else { "raised" },
            if at_once { " at once" } else { "" },
            roof
        ));
    }
    true
}

impl VehSync {
    pub fn on_hit(&mut self, net: u16, windows: u8, tyres: u8) {
        if self.hits_in.len() < 64 {
            self.hits_in.push(HitIn { net, windows, tyres });
        }
    }

    pub fn take_hits<H: Host>(&mut self, host: &mut H, now: u64) {
        if self.hits_in.is_empty() {
            return;
        }
        let incoming = std::mem::take(&mut self.hits_in);
        for h in incoming {
            if host.tuningsync_blocked(h.net, now) || host.deformationsync_restoring(h.net) {
                self.hits_in.push(h);
                continue;
            }
            let mine = host
                .my_vehicles()
                .into_iter()
                .find(|mv| mv.net == h.net && host.entity_exists(mv.veh))
                .map(|mv| mv.veh);
            let Some(v) = mine else {
                host.log(format!(
                    "veh hits: vehicle {}: windows 0x{:02X} tyres 0x{:02X} broken by another player, but it is not one of ours here",
                    h.net, h.windows, h.tyres
                ));
                continue;
            };
            let calls = Self::break_ours(
                host,
                v,
                h.windows & vehstate::K_HIT_MASK,
                h.tyres & vehstate::K_HIT_MASK,
            );
            if calls < 0 {
                host.log(format!(
                    "veh hits: vehicle {}: breaking them failed (guarded)",
                    h.net
                ));
                continue;
            }
            self.known.entry(h.net).or_default().hit_at = now;
            host.log(format!(
                "veh hits: ours (vehicle {}): windows 0x{:02X} tyres 0x{:02X} broken by another player ({} calls)",
                h.net, h.windows, h.tyres, calls
            ));
        }
    }

    pub fn report_hits<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        net: u16,
        c: &mut Copy,
        want: &State,
        now: u64,
    ) {
        let shot = host.last_shot_sent();
        if !host.srv_veh_hits()
            || !c.have_read
            || shot == 0
            || now - shot > 3000
            || now - c.hit_scan_at < 300
        {
            return;
        }
        if now - c.since < 1500 || now < c.parts_after {
            return;
        }
        c.hit_scan_at = now;
        let at = host.entity_coords(me);
        let p = host.entity_coords(c.v);
        let dx = p[0] - at[0];
        let dy = p[1] - at[1];
        let dz = p[2] - at[2];
        if dx * dx + dy * dy + dz * dz > 150.0 * 150.0 {
            return;
        }
        let mut real = [0u8; vehstate::K_PARTS];
        if !self.read_parts(host, c.v, &mut real) {
            return;
        }
        let w = vehstate::broken_here(
            real[vehstate::K_WINDOWS],
            c.have.parts[vehstate::K_WINDOWS],
            want.parts[vehstate::K_WINDOWS],
            c.told_windows,
        );
        let t = vehstate::broken_here(
            real[vehstate::K_TYRES],
            c.have.parts[vehstate::K_TYRES],
            want.parts[vehstate::K_TYRES],
            c.told_tyres,
        );
        if w == 0 && t == 0 {
            return;
        }
        c.told_windows |= w;
        c.told_tyres |= t;
        host.send_blob(
            KIND_VEH_HIT,
            &[net as u8, (net >> 8) as u8, w, t],
        );
        host.log(format!(
            "veh hits: vehicle {}: we broke windows 0x{:02X} tyres 0x{:02X} on our copy: its owner is told",
            net, w, t
        ));
    }

    pub fn copy_for(&mut self, net: u16, vehicle: u64, now: u64) {
        let c = self.copies.entry(net).or_default();
        if c.v != vehicle {
            *c = Copy::default();
            c.v = vehicle;
            c.since = now;
        }
    }

    fn take_copy_for<H: Host>(&mut self, host: &mut H, net: u16, vehicle: u64, now: u64) -> Copy {
        let _ = host;
        let mut c = self.copies.remove(&net).unwrap_or_default();
        if c.v != vehicle {
            c = Copy::default();
            c.v = vehicle;
            c.since = now;
        }
        c
    }

    pub fn dress<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        c: &mut Copy,
        want: u32,
        now: u64,
    ) {
        if want == 0 || now - c.since < 1500 {
            return;
        }
        if c.preset != want {
            c.preset = want;
            c.tries = 0;
            c.said = false;
        }
        if c.said || (c.tries != 0 && now - c.tried_at < 2000) {
            return;
        }
        let mut have = 0u32;
        if !self.read_preset(host, c.v, &mut have) {
            return;
        }
        if have == want {
            if c.tries != 0 {
                host.log(format!(
                    "veh look: vehicle {}: preset 0x{:08X} applied (try {})",
                    net, want, c.tries
                ));
            }
            c.said = true;
            return;
        }
        if c.tries >= 3 {
            c.said = true;
            host.log(format!(
                "veh look: vehicle {}: preset 0x{:08X} refused after 3 tries (it has 0x{:08X}; another model made here?)",
                net, want, have
            ));
            return;
        }
        c.tries += 1;
        c.tried_at = now;
        c.have_read = false;
        c.parts_after = now + 500;
        c.paint_tries = 0;
        c.paint_at = now;
        c.paint_said = false;
        host.log(format!(
            "veh look: vehicle {} has preset 0x{:08X}: applying 0x{:08X} (try {})",
            net, have, want, c.tries
        ));
        if !host.apply_preset(c.v, want) {
            self.look = 0;
            host.log(
                "veh look: off: _APPLY_VEHICLE_PRESET_BY_HASH failed (guarded)".to_string(),
            );
        } else {
            host.platesync_after_preset(net, now);
            host.tuningsync_invalidate(net, now);
            host.deformationsync_invalidate(net, now);
        }
    }

    pub fn paint_up<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        c: &mut Copy,
        pri: u32,
        sec: u32,
        now: u64,
    ) {
        if self.paint != 1 || (pri == 0 && sec == 0) || now - c.since < 1500 {
            return;
        }
        if c.paint_pri != pri || c.paint_sec != sec {
            c.paint_pri = pri;
            c.paint_sec = sec;
            c.paint_tries = 0;
            c.paint_at = 0;
            c.paint_said = false;
        }
        if c.paint_at != 0 && now - c.paint_at < 2000 {
            return;
        }
        let mut have_pri = 0u32;
        let mut have_sec = 0u32;
        let _ = self.read_paint(host, c.v, &mut have_pri, &mut have_sec);
        if !vehstate::paint_differs(have_pri, have_sec, pri, sec) {
            if c.paint_tries != 0 && !c.paint_said {
                c.paint_said = true;
                host.log(format!(
                    "veh paint: vehicle {}: items 0x{:08X} 0x{:08X} applied (try {})",
                    net, pri, sec, c.paint_tries
                ));
            }
            if c.paint_tries != 0 && now - c.paint_at >= 10000 {
                c.paint_tries = 0;
                c.paint_said = false;
            }
            return;
        }
        if c.paint_tries >= 3 {
            if !c.paint_said {
                host.log(format!(
                    "veh paint: vehicle {}: items 0x{:08X} 0x{:08X} refused after 3 tries (it has 0x{:08X} 0x{:08X})",
                    net, pri, sec, have_pri, have_sec
                ));
            }
            c.paint_said = true;
            return;
        }
        if !Self::has_mod_comp(host, c.v) {
            return;
        }
        c.paint_tries += 1;
        c.paint_at = now;
        if !Self::put_paint(host, c.v, K_PAINT1, pri)
            || !Self::put_paint(host, c.v, K_PAINT2, sec)
        {
            self.paint = 0;
            host.log("veh paint: off: fitting a paint item failed (guarded)".to_string());
        }
    }
}

impl VehSync {
    fn copy_busy(&mut self, net: u16, now: u64) {
        if let Some(c) = self.copies.get_mut(&net) {
            c.busy_until = now + 3000;
        }
    }

    pub fn watch_boarding<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let remotes = host.remotes();
        for (pid, pr) in remotes {
            if pr.kind != K_ENTITY_PLAYER {
                continue;
            }
            let last = *self.player_car.get(&pid).unwrap_or(&0);
            if last != pr.veh_net {
                if last != 0 {
                    self.player_left.insert(pid, last);
                }
                self.copy_busy(last, now);
                self.copy_busy(pr.veh_net, now);
                self.player_car.insert(pid, pr.veh_net);
            }
            if pr.board.phase == anim::Phase::Boarding {
                self.copy_busy(pr.board.veh, now);
            }
            if pr.board.phase == anim::Phase::Leaving {
                let left = *self.player_left.get(&pid).unwrap_or(&0);
                self.copy_busy(left, now);
            }
            if pr.have_motion
                && now - pr.motion_at < 3000
                && pr.motion_bits & anim::MB_ENTERING != 0
            {
                self.copy_busy(pr.enter_net, now);
            }
        }
        let our_try = host.guarded_entering(me).map(|(v, _seat)| v).unwrap_or(0);
        let nets: Vec<u16> = self.copies.keys().copied().collect();
        for net in nets {
            let Some(c) = self.copies.get_mut(&net) else {
                continue;
            };
            if !host.entity_exists(c.v) {
                continue;
            }
            let we_in = host.ped_in_vehicle(me, c.v);
            let mut moved = c.seats_read && we_in != c.we_in;
            c.we_in = we_in;
            for s in -1..3i32 {
                let sits = host.ped_in_seat(c.v, s);
                if c.seats_read && sits != c.seats[(s + 1) as usize] {
                    moved = true;
                }
                c.seats[(s + 1) as usize] = sits;
            }
            c.seats_read = true;
            if moved || (our_try != 0 && our_try == c.v) {
                c.busy_until = now + 3000;
            }
        }
    }

    pub fn repair_and_break<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        c: &mut Copy,
        want: &State,
        now: u64,
    ) {
        if now - c.since < 1500 || now < c.parts_after {
            return;
        }
        if self.cfg.veh_parts && !self.parts_broken {
            if !c.have_read {
                if !self.read_parts(host, c.v, &mut c.have.parts) {
                    return;
                }
                c.have_read = true;
            }
            c.have.parts[vehstate::K_WINDOWS] |=
                c.told_windows & want.parts[vehstate::K_WINDOWS];
            c.told_windows &= !want.parts[vehstate::K_WINDOWS];
            c.have.parts[vehstate::K_TYRES] |= c.told_tyres & want.parts[vehstate::K_TYRES];
            c.told_tyres &= !want.parts[vehstate::K_TYRES];
            if c.smash_check != 0 && now >= c.smash_check_at {
                let mut intact = 0u8;
                if Self::windows_intact(host, c.v, c.smash_check, &mut intact) && intact != 0 {
                    let _ = Self::remove_windows(host, c.v, intact);
                    let model = host.model_of(c.v);
                    self.no_smash.insert(model);
                    host.log(format!(
                        "veh state: vehicle {}: windows 0x{:02X} did not smash: removed (model 0x{:016X}: removed at once from now)",
                        net, intact, model
                    ));
                }
                c.smash_check = 0;
            }
            let mut to = want.parts;
            let busy = now < c.busy_until;
            if busy {
                to[vehstate::K_DOORS_OPEN] = c.have.parts[vehstate::K_DOORS_OPEN];
                if vehstate::needs_repair(&c.have.parts, &to) {
                    to = c.have.parts;
                }
            }
            if to != c.have.parts {
                let repaired = vehstate::needs_repair(&c.have.parts, &to);
                let mut smashed = 0u8;
                let smash = if vehstate::smash_live(now - c.since) {
                    !self.no_smash.contains(&host.model_of(c.v))
                } else {
                    false
                };
                let calls = Self::put_parts(
                    host,
                    c.v,
                    &c.have.parts,
                    &to,
                    !c.parts_settled,
                    smash,
                    &mut smashed,
                );
                if calls < 0 {
                    self.parts_broken = true;
                    host.log("veh state: parts off: a vehicle setter failed (guarded)".to_string());
                    return;
                }
                if smashed != 0 {
                    c.smash_check |= smashed;
                    c.smash_check_at = now + 1000;
                }
                if repaired {
                    host.tuningsync_invalidate(net, now);
                    host.deformationsync_invalidate(net, now);
                    c.told_windows = 0;
                    c.told_tyres = 0;
                }
                c.have.parts = to;
                if calls != 0 && now - c.said_at >= 1000 {
                    c.said_at = now;
                    host.log(format!(
                        "veh state: vehicle {} applied ({} calls): {}{}{}",
                        net,
                        calls,
                        Self::parts_text(want),
                        if busy {
                            " (doors left: someone gets in or out)"
                        } else {
                            ""
                        },
                        if c.parts_settled { "" } else { " (made so)" }
                    ));
                }
            }
            c.parts_settled = true;
        }
        if self.cfg.veh_burnout && !self.burnout_broken {
            let kept = host.veh_owner(net) == Some(0);
            let on = (want.flags & vehstate::K_BURNOUT != 0) && !kept;
            if on != c.burnout {
                if !host.put_burnout(c.v, on) {
                    self.burnout_failed(host);
                    return;
                }
                c.burnout = on;
                host.log(format!(
                    "veh state: vehicle {} burnout {}",
                    net,
                    if on { "on" } else { "off" }
                ));
            }
        }
    }

    pub fn light_up<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        c: &mut Copy,
        flags: u8,
        now: u64,
    ) {
        if flags & vehstate::K_LIGHTS_KNOWN == 0
            || now - c.since < 1500
            || now - c.lights_at < 1000
        {
            return;
        }
        let Some((lit, high)) = self.read_lights(host, c.v) else {
            return;
        };
        let want = flags & (vehstate::K_LIGHTS | vehstate::K_HIGH_BEAMS);
        let have = (if lit { vehstate::K_LIGHTS } else { 0 })
            | (if high { vehstate::K_HIGH_BEAMS } else { 0 });
        if want != c.lights_want {
            c.lights_want = want;
            c.lights_tries = 0;
            if c.high_held && want & vehstate::K_HIGH_BEAMS == 0 {
                host.log(format!(
                    "veh lights: vehicle {} high beams off again (put back on {} times meanwhile)",
                    net, c.high_again
                ));
            }
            c.high_held = false;
        }
        if want == have {
            if now - c.lights_at >= 10000 {
                c.lights_tries = 0;
            }
            return;
        }
        if c.lights_tries > 3 {
            return;
        }
        c.lights_at = now;
        c.lights_tries += 1;
        if c.lights_tries > 3 {
            host.log(format!(
                "veh lights: vehicle {} keeps lights {} high {} against its driver's {} {}: left as it is",
                net,
                lit as i32,
                high as i32,
                (want & vehstate::K_LIGHTS != 0) as i32,
                (want & vehstate::K_HIGH_BEAMS != 0) as i32
            ));
            return;
        }
        if !host.put_lights(
            c.v,
            want & vehstate::K_LIGHTS != 0,
            want & vehstate::K_HIGH_BEAMS != 0,
            (want ^ have) & vehstate::K_LIGHTS != 0,
            (want ^ have) & vehstate::K_HIGH_BEAMS != 0,
        ) {
            self.lights = 0;
            host.log(
                "veh lights: off: SET_VEHICLE_LIGHTS or SET_VEHICLE_FULLBEAM failed (guarded)"
                    .to_string(),
            );
            return;
        }
        if want & vehstate::K_HIGH_BEAMS != 0 {
            if let Some((_lit_now, high_now)) = self.read_lights(host, c.v) {
                if high_now {
                    c.high_held = true;
                    c.high_again = 0;
                }
            }
        }
        if now - c.lights_said_at >= 1000 {
            c.lights_said_at = now;
            host.log(format!(
                "veh lights: vehicle {} had lights {} high {}: putting {} {} (try {})",
                net,
                lit as i32,
                high as i32,
                (want & vehstate::K_LIGHTS != 0) as i32,
                (want & vehstate::K_HIGH_BEAMS != 0) as i32,
                c.lights_tries
            ));
        }
    }

    pub fn keep_high_beams<H: Host>(&mut self, host: &mut H) {
        if self.lights != 1 {
            return;
        }
        let nets: Vec<u16> = self.copies.keys().copied().collect();
        for net in nets {
            let Some(mut c) = self.copies.remove(&net) else {
                continue;
            };
            if c.high_held {
                let gone = match host.remote(net) {
                    Some(rm) => {
                        !rm.spawned || rm.ped != c.v || !host.entity_exists(c.v)
                    }
                    None => true,
                };
                if gone {
                    c.high_held = false;
                } else {
                    match self.read_lights(host, c.v) {
                        Some((_lit, high)) => {
                            if !high {
                                c.high_again += 1;
                                if !host.put_lights(c.v, true, true, false, true) {
                                    c.high_held = false;
                                } else {
                                    match self.read_lights(host, c.v) {
                                        Some((_l2, high2)) if high2 => {}
                                        _ => c.high_held = false,
                                    }
                                }
                            }
                        }
                        None => {}
                    }
                }
            }
            self.copies.insert(net, c);
        }
    }
}

impl VehSync {
    pub fn copies<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let remotes = host.remotes();
        for (net, rm) in remotes {
            if rm.kind != ENTITY_VEHICLE
                || !rm.spawned
                || net >= 0xFF00
                || !host.entity_exists(rm.ped)
            {
                continue;
            }
            self.copy_for(net, rm.ped, now);
        }
        let nets: Vec<u16> = self.copies.keys().copied().collect();
        for net in nets.clone() {
            let Some(c) = self.copies.get_mut(&net) else {
                continue;
            };
            if !c.burnout {
                continue;
            }
            let still = match host.remote(net) {
                Some(rm) => rm.spawned && rm.ped == c.v,
                None => false,
            };
            if still {
                continue;
            }
            if host.entity_exists(c.v) {
                let _ = host.put_burnout(c.v, false);
            }
            c.burnout = false;
            host.log(format!(
                "veh state: vehicle {} burnout off (no longer a copy)",
                net
            ));
        }
        for net in nets.clone() {
            let Some(c) = self.copies.get_mut(&net) else {
                continue;
            };
            if !c.horn {
                continue;
            }
            let still = match host.remote(net) {
                Some(rm) => rm.spawned && rm.ped == c.v,
                None => false,
            };
            if still {
                continue;
            }
            if host.entity_exists(c.v) {
                let _ = host.stop_horn(c.v);
            }
            c.horn = false;
        }
        for net in nets {
            let Some(c) = self.copies.get_mut(&net) else {
                continue;
            };
            if !c.locked {
                continue;
            }
            let still = match host.remote(net) {
                Some(rm) => rm.spawned && rm.ped == c.v,
                None => false,
            };
            if still {
                continue;
            }
            c.locked = false;
            if !host.entity_exists(c.v) {
                continue;
            }
            let _ = host.set_doors_locked(c.v, 1);
            host.log(format!(
                "veh polish: vehicle {} is no longer a copy: unlocked (it was locked as its last driver's)",
                net
            ));
        }
        self.watch_boarding(host, me, now);
        let nets: Vec<u16> = self.copies.keys().copied().collect();
        for net in nets {
            let Some(cs) = self.copies.get(&net) else {
                continue;
            };
            let v = cs.v;
            let matched = match host.remote(net) {
                Some(rm) => rm.spawned && rm.ped == v && host.entity_exists(v),
                None => false,
            };
            if !matched {
                continue;
            }
            let Some(st) = self.known.get(&net).and_then(|k| if k.any { Some(k.st) } else { None })
            else {
                continue;
            };
            let mut c = self.copies.remove(&net).unwrap();
            if self.look == 1 {
                self.dress(host, net, &mut c, st.preset, now);
            }
            if host.tuningsync_blocked(net, now) || host.deformationsync_restoring(net) {
                if !c.wrecked {
                    self.light_up(host, net, &mut c, st.flags, now);
                    self.apply_polish(host, &mut c, net, &st, now, false);
                }
                self.copies.insert(net, c);
                continue;
            }
            let full = host.tuningsync_equipped(net);
            if !full {
                self.paint_up(host, net, &mut c, st.paint_pri, st.paint_sec, now);
            }
            if !full
                && st.flags & vehstate::K_SIREN != 0
                && now - c.since >= 1500
                && !c.siren_parts
                && Self::has_mod_comp(host, c.v)
            {
                Self::apply_siren(host, c.v);
                c.siren_parts = true;
            }
            let wreck =
                st.flags2 & vehstate::K_WRECKED != 0 && self.cfg.veh_wreck && !self.wreck_broken;
            if wreck && !c.wrecked && now - c.since >= 1500 {
                c.wrecked = true;
                let quiet = now - c.since < 3000;
                let at = host.entity_coords(c.v);
                host.boom_theirs(at[0], at[1], at[2], now);
                if !host.explode_vehicle(c.v, quiet) {
                    self.wreck_broken = true;
                    host.log("veh state: wrecks off: EXPLODE_VEHICLE failed (guarded)".to_string());
                } else {
                    host.log(format!(
                        "veh state: vehicle {} blew up in its driver's game: blown up here{}",
                        net,
                        if quiet { " (quietly: a wreck when made)" } else { "" }
                    ));
                }
            }
            if !wreck {
                c.wrecked = false;
            }
            if c.wrecked {
                self.copies.insert(net, c);
                continue;
            }
            self.repair_and_break(host, net, &mut c, &st, now);
            self.report_hits(host, me, net, &mut c, &st, now);
            self.light_up(host, net, &mut c, st.flags, now);
            self.apply_polish(host, &mut c, net, &st, now, true);
            self.copies.insert(net, c);
        }
        if now - self.polish_log_at >= 60000 {
            if self.polish_log_at != 0 && (self.polish_applied != 0 || self.polish_errors != 0) {
                host.log(format!(
                    "veh polish: applied {}, err {}",
                    self.polish_applied, self.polish_errors
                ));
            }
            self.polish_log_at = now;
        }
    }

    pub fn ours<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        self.take_hits(host, now);
        let at = host.entity_coords(me);
        let my = host.my_vehicles();
        for mv in my {
            if mv.net == 0 || !host.entity_exists(mv.veh) {
                continue;
            }
            let c = host.entity_coords(mv.veh);
            let dx = c[0] - at[0];
            let dy = c[1] - at[1];
            let dz = c[2] - at[2];
            let hit = match self.known.get(&mv.net) {
                Some(hk) => hk.hit_at != 0 && now - hk.hit_at < 3000,
                None => false,
            };
            if dx * dx + dy * dy + dz * dz > 30.0 * 30.0
                && !hit
                && !host.ped_in_vehicle(me, mv.veh)
            {
                continue;
            }
            self.known.entry(mv.net).or_default();
            self.ours_one(host, me, &mv, now);
        }
    }

    fn ours_one<H: Host>(&mut self, host: &mut H, me: u64, mv: &MyVehicle, now: u64) {
        let mut k = self.known.get(&mv.net).cloned().unwrap_or_default();
        let fitting = host.tuningsync_blocked(mv.net, now);
        let restoring = fitting || host.deformationsync_restoring(mv.net);
        if restoring && !k.any {
            return;
        }
        if mv.handed && fitting && self.look == 1 && k.st.preset != 0 {
            let mut c = self.take_copy_for(host, mv.net, mv.veh, now);
            self.dress(host, mv.net, &mut c, k.st.preset, now);
            self.copies.insert(mv.net, c);
        }
        let mut st = k.st;
        let mut preset = 0u32;
        if !restoring
            && self.read_preset(host, mv.veh, &mut preset)
            && preset != 0
            && !(mv.handed && st.preset != 0)
        {
            st.preset = preset;
        }
        let mut parts = [0u8; vehstate::K_PARTS];
        if !restoring && self.read_parts(host, mv.veh, &mut parts) {
            st.parts = parts;
        }
        let mut burning = false;
        if self.cfg.veh_burnout && !self.burnout_broken {
            match host.ask_burnout(mv.veh) {
                Some(b) => burning = b,
                None => self.burnout_failed(host),
            }
        }
        st.flags = if burning { vehstate::K_BURNOUT } else { 0 };
        if let Some((lit, high)) = self.read_lights(host, mv.veh) {
            st.flags |= vehstate::K_LIGHTS_KNOWN
                | (if lit { vehstate::K_LIGHTS } else { 0 })
                | (if high { vehstate::K_HIGH_BEAMS } else { 0 });
        }
        if !restoring && self.paint == 1 {
            let mut pri = 0u32;
            let mut sec = 0u32;
            if self.read_paint(host, mv.veh, &mut pri, &mut sec) {
                st.paint_pri = pri;
                st.paint_sec = sec;
            }
        }
        st.flags2 = 0;
        st.radio_station = 0;
        let mut dead = false;
        if !restoring
            && self.cfg.veh_wreck
            && !self.wreck_broken
            && Self::is_wreck(host, mv.veh, &mut dead)
            && dead
        {
            st.flags2 |= vehstate::K_WRECKED;
        }
        self.read_polish(host, mv.veh, me, &mut st);
        if restoring {
            let body = vehstate::K_WRECKED | vehstate::K_BODY_KNOWN;
            st.flags2 = (st.flags2 & !body) | (k.st.flags2 & body);
            st.dirt = k.st.dirt;
            st.flags3 = k.st.flags3;
        }
        if k.read != mv.veh {
            k.read = mv.veh;
            host.log(format!(
                "veh state: ours (vehicle {}) first reading: {}, preset 0x{:08X}",
                mv.net,
                Self::parts_text(&st),
                st.preset
            ));
        }
        let changed = vehstate::differs(&st, &k.st);
        let again = !vehstate::intact(&k.st) && k.sent_at != 0 && now - k.sent_at >= 15000;
        if !changed && !again {
            self.known.insert(mv.net, k);
            return;
        }
        if st.preset != k.st.preset {
            host.log(format!(
                "veh look: ours (vehicle {}) preset 0x{:08X} sent",
                mv.net, st.preset
            ));
        }
        if changed && now - k.said_at >= 1000 {
            k.said_at = now;
            host.log(format!(
                "veh state: ours (vehicle {}) sent: {}",
                mv.net,
                Self::parts_text(&st)
            ));
        }
        let to_send = if changed { st } else { k.st };
        self.send(host, mv.net, &mut k, &to_send);
        self.known.insert(mv.net, k);
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if host.my_id() < 0 || !host.ped_valid(me) || !self.on(host) {
            return;
        }
        self.keep_high_beams(host);
        if now - self.last_step < 250 {
            return;
        }
        self.last_step = now;
        self.ours(host, me, now);
        self.copies(host, me, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        id: i32,
        now: u64,
        ped_valid: bool,
        base: u64,
        bad_heads: BTreeSet<u32>,
        head_texts: BTreeMap<u32, String>,
        absent_natives: BTreeSet<u64>,
        exists: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        dead: BTreeSet<u64>,
        dead_fault: BTreeSet<u64>,
        vehicles: BTreeMap<u64, (u64, u32)>,
        comps: BTreeMap<u32, u64>,
        mem: BTreeMap<u64, u32>,
        lights_ask: BTreeMap<u32, LightsAsk>,
        put_lights_calls: Vec<(u64, bool, bool, bool, bool)>,
        preset_calls: Vec<(u64, u32)>,
        preset_noop: BTreeSet<u32>,
        paint_raw: BTreeMap<(u64, u32), u32>,
        fit_calls: Vec<(u64, u32)>,
        remove_calls: Vec<(u64, u32)>,
        parts_ask: BTreeMap<u64, [u8; vehstate::K_PARTS]>,
        parts_fault: BTreeSet<u64>,
        fixed_calls: Vec<u64>,
        body_health_calls: Vec<(u64, f32)>,
        engine_health_calls: Vec<(u64, f32)>,
        door_broken_calls: Vec<(u64, usize, bool)>,
        door_open_calls: Vec<(u64, usize)>,
        door_shut_calls: Vec<(u64, usize)>,
        tyre_set_calls: Vec<(u64, usize)>,
        smash_calls: Vec<(u64, usize)>,
        remove_window_calls: Vec<(u64, usize)>,
        windows_intact_map: BTreeMap<u64, u8>,
        tyres_burst_map: BTreeMap<u64, u8>,
        window_query_fault: BTreeSet<u64>,
        tyre_query_fault: BTreeSet<u64>,
        burnout_map: BTreeMap<u64, bool>,
        burnout_fault: BTreeSet<u64>,
        put_burnout_calls: Vec<(u64, bool)>,
        explode_calls: Vec<(u64, bool)>,
        ped_in_vehicle_map: BTreeSet<(u64, u64)>,
        ped_seats: BTreeMap<(u64, i32), u64>,
        pressing_horn: bool,
        pressing_horn_fault: bool,
        dirt_map: BTreeMap<u64, f32>,
        dirt_fault: BTreeSet<u64>,
        set_dirt_calls: Vec<(u64, f32)>,
        roof_map: BTreeMap<u64, i32>,
        roof_fault: BTreeSet<u64>,
        roof_move_calls: Vec<(u64, bool, bool)>,
        on_fire: BTreeSet<u64>,
        on_fire_fault: BTreeSet<u64>,
        start_fire_calls: Vec<(u64, f32)>,
        stop_fire_calls: Vec<u64>,
        siren_on_map: BTreeSet<u64>,
        siren_audio_map: BTreeSet<u64>,
        siren_fault: BTreeSet<u64>,
        engine_health_map: BTreeMap<u64, f32>,
        engine_health_fault: BTreeSet<u64>,
        lock_map: BTreeMap<u64, i32>,
        lock_fault: BTreeSet<u64>,
        radio_index: i32,
        radio_fault: bool,
        horn_for_calls: Vec<(u64, i64)>,
        stop_horn_calls: Vec<u64>,
        set_indicator_calls: Vec<(u64, bool, bool)>,
        engine_on_calls: Vec<(u64, bool)>,
        siren_no_driver_calls: Vec<(u64, bool)>,
        muted_calls: Vec<(u64, bool)>,
        siren_mode_calls: Vec<(u64, bool)>,
        doors_locked_calls: Vec<(u64, i32)>,
        fail: BTreeSet<String>,
        my: Vec<MyVehicle>,
        remotes: BTreeMap<u16, Remote>,
        owners: BTreeMap<u16, u16>,
        guarded: Option<(u64, i32)>,
        models: BTreeMap<u64, u64>,
        srv_hits: bool,
        last_shot: u64,
        tuning_blocked: BTreeSet<u16>,
        tuning_equipped: BTreeSet<u16>,
        tuning_invalidated: Vec<(u16, u64)>,
        deform_restoring: BTreeSet<u16>,
        deform_invalidated: Vec<(u16, u64)>,
        plates_after: Vec<(u16, u64)>,
        boom_calls: Vec<(f32, f32, f32, u64)>,
        items: Vec<Item>,
        blobs: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now: 0,
                ped_valid: true,
                base: 0x1000_0000,
                bad_heads: BTreeSet::new(),
                head_texts: BTreeMap::new(),
                absent_natives: BTreeSet::new(),
                exists: BTreeSet::new(),
                coords: BTreeMap::new(),
                dead: BTreeSet::new(),
                dead_fault: BTreeSet::new(),
                vehicles: BTreeMap::new(),
                comps: BTreeMap::new(),
                mem: BTreeMap::new(),
                lights_ask: BTreeMap::new(),
                put_lights_calls: Vec::new(),
                preset_calls: Vec::new(),
                preset_noop: BTreeSet::new(),
                paint_raw: BTreeMap::new(),
                fit_calls: Vec::new(),
                remove_calls: Vec::new(),
                parts_ask: BTreeMap::new(),
                parts_fault: BTreeSet::new(),
                fixed_calls: Vec::new(),
                body_health_calls: Vec::new(),
                engine_health_calls: Vec::new(),
                door_broken_calls: Vec::new(),
                door_open_calls: Vec::new(),
                door_shut_calls: Vec::new(),
                tyre_set_calls: Vec::new(),
                smash_calls: Vec::new(),
                remove_window_calls: Vec::new(),
                windows_intact_map: BTreeMap::new(),
                tyres_burst_map: BTreeMap::new(),
                window_query_fault: BTreeSet::new(),
                tyre_query_fault: BTreeSet::new(),
                burnout_map: BTreeMap::new(),
                burnout_fault: BTreeSet::new(),
                put_burnout_calls: Vec::new(),
                explode_calls: Vec::new(),
                ped_in_vehicle_map: BTreeSet::new(),
                ped_seats: BTreeMap::new(),
                pressing_horn: false,
                pressing_horn_fault: false,
                dirt_map: BTreeMap::new(),
                dirt_fault: BTreeSet::new(),
                set_dirt_calls: Vec::new(),
                roof_map: BTreeMap::new(),
                roof_fault: BTreeSet::new(),
                roof_move_calls: Vec::new(),
                on_fire: BTreeSet::new(),
                on_fire_fault: BTreeSet::new(),
                start_fire_calls: Vec::new(),
                stop_fire_calls: Vec::new(),
                siren_on_map: BTreeSet::new(),
                siren_audio_map: BTreeSet::new(),
                siren_fault: BTreeSet::new(),
                engine_health_map: BTreeMap::new(),
                engine_health_fault: BTreeSet::new(),
                lock_map: BTreeMap::new(),
                lock_fault: BTreeSet::new(),
                radio_index: -1,
                radio_fault: false,
                horn_for_calls: Vec::new(),
                stop_horn_calls: Vec::new(),
                set_indicator_calls: Vec::new(),
                engine_on_calls: Vec::new(),
                siren_no_driver_calls: Vec::new(),
                muted_calls: Vec::new(),
                siren_mode_calls: Vec::new(),
                doors_locked_calls: Vec::new(),
                fail: BTreeSet::new(),
                my: Vec::new(),
                remotes: BTreeMap::new(),
                owners: BTreeMap::new(),
                guarded: None,
                models: BTreeMap::new(),
                srv_hits: false,
                last_shot: 0,
                tuning_blocked: BTreeSet::new(),
                tuning_equipped: BTreeSet::new(),
                tuning_invalidated: Vec::new(),
                deform_restoring: BTreeSet::new(),
                deform_invalidated: Vec::new(),
                plates_after: Vec::new(),
                boom_calls: Vec::new(),
                items: Vec::new(),
                blobs: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn ok(&self, name: &str) -> bool {
            !self.fail.contains(name)
        }

        fn add_car(&mut self, v: u64, id: u32, comp: u64, preset: u32) {
            self.exists.insert(v);
            self.vehicles.insert(v, (0x5000 + v, id));
            if comp != 0 {
                self.comps.insert(id, comp);
                self.mem.insert(comp + u64::from(K_PRESET_AT), preset);
            }
        }

        fn set_lights(&mut self, v: u64, lights: bool, high: bool) {
            if let Some((_, id)) = self.vehicles.get(&v).copied() {
                self.lights_ask.insert(id, LightsAsk::Read(lights, high));
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn ped_valid(&mut self, ped: u64) -> bool {
            self.ped_valid && ped != 0
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn game_base(&mut self) -> u64 {
            self.base
        }
        fn head_matches(&mut self, rva: u32) -> bool {
            !self.bad_heads.contains(&rva)
        }
        fn head_text(&mut self, rva: u32) -> String {
            self.head_texts.get(&rva).cloned().unwrap_or_else(|| "deadbeef".to_string())
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            !self.absent_natives.contains(&hash)
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn entity_dead(&mut self, entity: u64) -> Option<bool> {
            if self.dead_fault.contains(&entity) {
                None
            } else {
                Some(self.dead.contains(&entity))
            }
        }
        fn vehicle_object(&mut self, v: u64) -> Option<(u64, u32)> {
            self.vehicles.get(&v).copied()
        }
        fn look_comp(&mut self, id: u32) -> u64 {
            self.comps.get(&id).copied().unwrap_or(0)
        }
        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.mem.get(&addr).copied()
        }
        fn ask_lights(&mut self, id: u32) -> LightsAsk {
            self.lights_ask
                .get(&id)
                .copied()
                .unwrap_or(LightsAsk::Read(false, false))
        }
        fn put_lights(&mut self, v: u64, lights: bool, high: bool, set_lights: bool, set_high: bool) -> bool {
            self.put_lights_calls.push((v, lights, high, set_lights, set_high));
            if !self.ok("put_lights") {
                return false;
            }
            if let Some((_, id)) = self.vehicles.get(&v).copied() {
                let cur = match self.lights_ask.get(&id).copied().unwrap_or(LightsAsk::Read(false, false)) {
                    LightsAsk::Read(l, h) => (l, h),
                    _ => (false, false),
                };
                let next = (
                    if set_lights { lights } else { cur.0 },
                    if set_high { high } else { cur.1 },
                );
                self.lights_ask.insert(id, LightsAsk::Read(next.0, next.1));
            }
            true
        }
        fn apply_preset(&mut self, v: u64, preset: u32) -> bool {
            self.preset_calls.push((v, preset));
            if !self.ok("apply_preset") {
                return false;
            }
            if !self.preset_noop.contains(&preset) {
                if let Some((_, id)) = self.vehicles.get(&v).copied() {
                    if let Some(comp) = self.comps.get(&id).copied() {
                        self.mem.insert(comp + u64::from(K_PRESET_AT), preset);
                    }
                }
            }
            true
        }
        fn paint_slot(&mut self, v: u64, slot: u32) -> u32 {
            self.paint_raw.get(&(v, slot)).copied().unwrap_or(0)
        }
        fn fit_mod(&mut self, v: u64, item: u32) -> bool {
            self.fit_calls.push((v, item));
            self.ok("fit_mod")
        }
        fn remove_mod_item(&mut self, v: u64, item: u32) -> bool {
            self.remove_calls.push((v, item));
            self.ok("remove_mod_item")
        }
        fn ask_parts(&mut self, v: u64) -> Option<[u8; vehstate::K_PARTS]> {
            if self.parts_fault.contains(&v) {
                None
            } else {
                Some(
                    self.parts_ask
                        .get(&v)
                        .copied()
                        .unwrap_or(State::default().parts),
                )
            }
        }
        fn set_vehicle_fixed(&mut self, v: u64) -> bool {
            self.fixed_calls.push(v);
            self.ok("set_vehicle_fixed")
        }
        fn set_body_health(&mut self, v: u64, health: f32) -> bool {
            self.body_health_calls.push((v, health));
            self.ok("set_body_health")
        }
        fn set_engine_health(&mut self, v: u64, health: f32) -> bool {
            self.engine_health_calls.push((v, health));
            self.ok("set_engine_health")
        }
        fn set_door_broken(&mut self, v: u64, i: usize, destroy: bool) -> bool {
            self.door_broken_calls.push((v, i, destroy));
            self.ok("set_door_broken")
        }
        fn set_door_open(&mut self, v: u64, i: usize) -> bool {
            self.door_open_calls.push((v, i));
            self.ok("set_door_open")
        }
        fn set_door_shut(&mut self, v: u64, i: usize) -> bool {
            self.door_shut_calls.push((v, i));
            self.ok("set_door_shut")
        }
        fn tyre_burst(&mut self, v: u64, i: usize) -> Option<bool> {
            if self.tyre_query_fault.contains(&v) {
                None
            } else {
                Some(self.tyres_burst_map.get(&v).copied().unwrap_or(0) & (1 << i) != 0)
            }
        }
        fn set_tyre_burst(&mut self, v: u64, i: usize) -> bool {
            self.tyre_set_calls.push((v, i));
            self.ok("set_tyre_burst")
        }
        fn window_intact(&mut self, v: u64, _i: usize) -> Option<bool> {
            if self.window_query_fault.contains(&v) {
                None
            } else {
                let mask = self.windows_intact_map.get(&v).copied().unwrap_or(0x3F);
                Some(mask & (1 << _i) != 0)
            }
        }
        fn smash_window(&mut self, v: u64, i: usize) -> bool {
            self.smash_calls.push((v, i));
            self.ok("smash_window")
        }
        fn remove_window(&mut self, v: u64, i: usize) -> bool {
            self.remove_window_calls.push((v, i));
            self.ok("remove_window")
        }
        fn ask_burnout(&mut self, v: u64) -> Option<bool> {
            if self.burnout_fault.contains(&v) {
                None
            } else {
                Some(self.burnout_map.get(&v).copied().unwrap_or(false))
            }
        }
        fn put_burnout(&mut self, v: u64, on: bool) -> bool {
            self.put_burnout_calls.push((v, on));
            if !self.ok("put_burnout") {
                return false;
            }
            self.burnout_map.insert(v, on);
            true
        }
        fn explode_vehicle(&mut self, v: u64, quiet: bool) -> bool {
            self.explode_calls.push((v, quiet));
            self.ok("explode_vehicle")
        }
        fn ped_in_vehicle(&mut self, ped: u64, v: u64) -> bool {
            self.ped_in_vehicle_map.contains(&(ped, v))
        }
        fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64 {
            self.ped_seats.get(&(v, seat)).copied().unwrap_or(0)
        }
        fn pressing_horn(&mut self, _ped: u64) -> Option<bool> {
            if self.pressing_horn_fault {
                None
            } else {
                Some(self.pressing_horn)
            }
        }
        fn dirt_level(&mut self, v: u64) -> Option<f32> {
            if self.dirt_fault.contains(&v) {
                None
            } else {
                Some(self.dirt_map.get(&v).copied().unwrap_or(0.0))
            }
        }
        fn roof_state(&mut self, v: u64) -> Option<i32> {
            if self.roof_fault.contains(&v) {
                None
            } else {
                Some(self.roof_map.get(&v).copied().unwrap_or(0))
            }
        }
        fn on_fire_now(&mut self, v: u64) -> Option<bool> {
            if self.on_fire_fault.contains(&v) {
                None
            } else {
                Some(self.on_fire.contains(&v))
            }
        }
        fn siren_on(&mut self, v: u64) -> Option<bool> {
            if self.siren_fault.contains(&v) {
                None
            } else {
                Some(self.siren_on_map.contains(&v))
            }
        }
        fn siren_audio_on(&mut self, v: u64) -> Option<bool> {
            if self.siren_fault.contains(&v) {
                None
            } else {
                Some(self.siren_audio_map.contains(&v))
            }
        }
        fn engine_health(&mut self, v: u64) -> Option<f32> {
            if self.engine_health_fault.contains(&v) {
                None
            } else {
                Some(self.engine_health_map.get(&v).copied().unwrap_or(1.0))
            }
        }
        fn door_lock_status(&mut self, v: u64) -> Option<i32> {
            if self.lock_fault.contains(&v) {
                None
            } else {
                Some(self.lock_map.get(&v).copied().unwrap_or(1))
            }
        }
        fn radio_station_index(&mut self) -> Option<i32> {
            if self.radio_fault {
                None
            } else {
                Some(self.radio_index)
            }
        }
        fn horn_for(&mut self, v: u64, ms: i64) -> bool {
            self.horn_for_calls.push((v, ms));
            self.ok("horn_for")
        }
        fn stop_horn(&mut self, v: u64) -> bool {
            self.stop_horn_calls.push(v);
            self.ok("stop_horn")
        }
        fn set_dirt(&mut self, v: u64, dirt: f32) -> bool {
            self.set_dirt_calls.push((v, dirt));
            if self.ok("set_dirt") {
                self.dirt_map.insert(v, dirt);
                true
            } else {
                false
            }
        }
        fn start_fire(&mut self, v: u64, intensity: f32) -> bool {
            self.start_fire_calls.push((v, intensity));
            self.ok("start_fire")
        }
        fn stop_fire(&mut self, v: u64) -> bool {
            self.stop_fire_calls.push(v);
            self.ok("stop_fire")
        }
        fn roof_move(&mut self, v: u64, down: bool, at_once: bool) -> bool {
            self.roof_move_calls.push((v, down, at_once));
            self.ok("roof_move")
        }
        fn set_indicator(&mut self, v: u64, left: bool, on: bool) -> bool {
            self.set_indicator_calls.push((v, left, on));
            self.ok("set_indicator")
        }
        fn set_engine_on(&mut self, v: u64, on: bool) -> bool {
            self.engine_on_calls.push((v, on));
            self.ok("set_engine_on")
        }
        fn set_siren_no_driver(&mut self, v: u64, on: bool) -> bool {
            self.siren_no_driver_calls.push((v, on));
            self.ok("set_siren_no_driver")
        }
        fn set_muted_sirens(&mut self, v: u64, muted: bool) -> bool {
            self.muted_calls.push((v, muted));
            self.ok("set_muted_sirens")
        }
        fn set_siren_mode(&mut self, v: u64, on: bool) -> bool {
            self.siren_mode_calls.push((v, on));
            self.ok("set_siren_mode")
        }
        fn set_doors_locked(&mut self, v: u64, mode: i32) -> bool {
            self.doors_locked_calls.push((v, mode));
            self.ok("set_doors_locked")
        }
        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            self.my.clone()
        }
        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(n, r)| (*n, r.clone())).collect()
        }
        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes.get(&net).cloned()
        }
        fn veh_owner(&mut self, net: u16) -> Option<u16> {
            self.owners.get(&net).copied()
        }
        fn guarded_entering(&mut self, _me: u64) -> Option<(u64, i32)> {
            self.guarded
        }
        fn model_of(&mut self, v: u64) -> u64 {
            self.models.get(&v).copied().unwrap_or(0)
        }
        fn srv_veh_hits(&mut self) -> bool {
            self.srv_hits
        }
        fn last_shot_sent(&mut self) -> u64 {
            self.last_shot
        }
        fn tuningsync_blocked(&mut self, net: u16, _now: u64) -> bool {
            self.tuning_blocked.contains(&net)
        }
        fn tuningsync_equipped(&mut self, net: u16) -> bool {
            self.tuning_equipped.contains(&net)
        }
        fn tuningsync_invalidate(&mut self, net: u16, now: u64) {
            self.tuning_invalidated.push((net, now));
        }
        fn deformationsync_restoring(&mut self, net: u16) -> bool {
            self.deform_restoring.contains(&net)
        }
        fn deformationsync_invalidate(&mut self, net: u16, now: u64) {
            self.deform_invalidated.push((net, now));
        }
        fn platesync_after_preset(&mut self, net: u16, now: u64) {
            self.plates_after.push((net, now));
        }
        fn boom_theirs(&mut self, x: f32, y: f32, z: f32, now: u64) {
            self.boom_calls.push((x, y, z, now));
        }
        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn on_reports_every_part_and_caches() {
        let mut h = Mock::new();
        let mut c = VehSync::new();
        assert!(c.on(&mut h));
        assert_eq!((c.on_state, c.look, c.paint, c.lights), (1, 1, 1, 1));
        assert_eq!(c.base, h.base);
        assert_eq!(
            h.logs,
            vec![
                "veh state: on (node 8; parts 1, burnout 1)".to_string(),
                "veh look: on (appearance lookup matches the dump)".to_string(),
                "veh paint: on (mod-slot natives found; Kerosene vehcustom path)".to_string(),
                "veh lights: on (the lights' reader matches the dump)".to_string(),
            ]
        );
        assert!(c.on(&mut h));
        assert_eq!(h.logs.len(), 4);
    }

    #[test]
    fn on_respects_config_and_missing_game_image() {
        let mut h = Mock::new();
        let mut c = VehSync::new();
        c.cfg.veh_state = false;
        assert!(!c.on(&mut h));
        assert_eq!(
            h.logs,
            vec![
                "veh state: off: veh_state=0".to_string(),
                "veh look: off: veh_state=0".to_string(),
                "veh lights: off: veh_state=0".to_string(),
            ]
        );
        assert_eq!((c.on_state, c.look, c.lights, c.paint), (0, 0, 0, -1));

        let mut h = Mock::new();
        h.base = 0;
        let mut c = VehSync::new();
        assert!(c.on(&mut h));
        assert_eq!(
            h.logs,
            vec![
                "veh state: on (node 8; parts 1, burnout 1)".to_string(),
                "veh look: off: no game image".to_string(),
                "veh paint: off: the mod component's lookup is not what the dump has".to_string(),
                "veh lights: off: no game image".to_string(),
            ]
        );
        assert_eq!((c.look, c.paint, c.lights), (0, 0, 0));

        let mut h = Mock::new();
        let mut c = VehSync::new();
        c.cfg.veh_look = false;
        c.cfg.veh_lights = false;
        assert!(c.on(&mut h));
        assert_eq!(h.logs[1], "veh look: off: veh_look=0");
        assert_eq!(h.logs[2], "veh paint: on (mod-slot natives found; Kerosene vehcustom path)");
        assert_eq!(h.logs[3], "veh lights: off: veh_lights=0");
    }

    #[test]
    fn on_logs_header_mismatches_and_missing_natives() {
        let mut h = Mock::new();
        h.bad_heads.insert(K_LOOK_COMP_RVA);
        h.head_texts.insert(K_LOOK_COMP_RVA, "11 22".to_string());
        let mut c = VehSync::new();
        assert!(c.on(&mut h));
        assert_eq!(
            h.logs[1],
            "veh look: off: the appearance lookup at +0x4E68150 is not what the dump has (11 22)"
        );
        assert_eq!(
            h.logs[2],
            "veh paint: off: the mod component's lookup is not what the dump has"
        );
        assert_eq!((c.look, c.paint, c.lights), (0, 0, 1));

        let mut h = Mock::new();
        h.bad_heads.insert(K_STATE_STORE_RVA);
        h.head_texts.insert(K_STATE_STORE_RVA, "aabb".to_string());
        let mut c = VehSync::new();
        assert!(c.on(&mut h));
        assert_eq!(
            h.logs[3],
            "veh lights: off: the vehicle variables lookup at +0x4E9DBE0 is not what the dump has (aabb)"
        );
        assert_eq!((c.look, c.paint, c.lights), (1, 1, 0));

        let mut h = Mock::new();
        h.absent_natives.insert(K_FIT_MOD_ITEM);
        let mut c = VehSync::new();
        assert!(c.on(&mut h));
        assert_eq!(h.logs[2], "veh paint: off: mod-slot natives not in this game");
        assert_eq!((c.look, c.paint, c.lights), (1, 0, 1));
    }

    #[test]
    fn read_preset_checks_look_component_and_memory() {
        let mut h = Mock::new();
        h.add_car(0xAA, 7, 0x20000, 0xCAFE_BABE);
        let mut c = VehSync::new();
        let mut p = 0u32;
        c.look = 0;
        assert!(!c.read_preset(&mut h, 0xAA, &mut p));
        c.look = 1;
        assert!(c.read_preset(&mut h, 0xAA, &mut p));
        assert_eq!(p, 0xCAFE_BABE);
        p = 0x1111;
        assert!(!c.read_preset(&mut h, 0xBB, &mut p));
        assert_eq!(p, 0x1111);
        h.comps.insert(7, 0x8000);
        assert!(!c.read_preset(&mut h, 0xAA, &mut p));
        h.comps.insert(7, 0x20000);
        h.mem.clear();
        assert!(!c.read_preset(&mut h, 0xAA, &mut p));
    }

    #[test]
    fn read_lights_reads_answers_and_latches_faults() {
        let mut h = Mock::new();
        h.add_car(0xAA, 7, 0, 0);
        let mut c = VehSync::new();
        assert!(c.read_lights(&mut h, 0xAA).is_none());
        c.lights = 1;
        h.set_lights(0xAA, true, true);
        assert_eq!(c.read_lights(&mut h, 0xAA), Some((true, true)));
        h.lights_ask.insert(7, LightsAsk::NoVars);
        assert_eq!(c.read_lights(&mut h, 0xAA), None);
        assert_eq!(c.lights, 1);
        h.lights_ask.insert(7, LightsAsk::Fault);
        assert_eq!(c.read_lights(&mut h, 0xAA), None);
        assert_eq!(c.lights, 0);
        assert_eq!(h.logs, vec!["veh lights: off: reading them failed (guarded)".to_string()]);
    }

    #[test]
    fn parts_text_prints_damage_and_lights() {
        let mut s = State::default();
        assert_eq!(
            VehSync::parts_text(&s),
            "doors open 0x00 broken 0x00, tyres 0x00, windows gone 0x00, body 250 engine 250, lights not read"
        );
        s.parts = [1, 2, 3, 4, 200, 150];
        s.flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS;
        assert_eq!(
            VehSync::parts_text(&s),
            "doors open 0x01 broken 0x02, tyres 0x03, windows gone 0x04, body 200 engine 150, lights on"
        );
        s.flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS | vehstate::K_HIGH_BEAMS | vehstate::K_BURNOUT;
        assert_eq!(
            VehSync::parts_text(&s),
            "doors open 0x01 broken 0x02, tyres 0x03, windows gone 0x04, body 200 engine 150, lights high beams, burnout"
        );
        s.flags = vehstate::K_LIGHTS_KNOWN;
        assert!(VehSync::parts_text(&s).ends_with(", lights off"));
    }

    #[test]
    fn read_parts_honours_cfg_and_latches_a_fault() {
        let mut h = Mock::new();
        let mut c = VehSync::new();
        let mut b = [0u8; vehstate::K_PARTS];
        c.cfg.veh_parts = false;
        assert!(!c.read_parts(&mut h, 0xAA, &mut b));
        assert!(!c.parts_broken);
        c.cfg.veh_parts = true;
        h.parts_fault.insert(0xAA);
        assert!(!c.read_parts(&mut h, 0xAA, &mut b));
        assert!(c.parts_broken);
        assert!(!c.read_parts(&mut h, 0xAA, &mut b));
        assert_eq!(
            h.logs,
            vec!["veh state: parts off: a vehicle query failed (guarded)".to_string()]
        );
        let mut c = VehSync::new();
        let mut want = State::default().parts;
        want[vehstate::K_WINDOWS] = 0x0C;
        h.parts_ask.insert(0xAA, want);
        h.parts_fault.clear();
        assert!(c.read_parts(&mut h, 0xAA, &mut b));
        assert_eq!(b, want);
    }

    #[test]
    fn put_parts_repairs_and_sets_health() {
        let mut h = Mock::new();
        let mut smashed = 0u8;
        let have = [0, 1, 0, 0, 242, 250];
        let want = State::default().parts;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, false, &mut smashed), 1);
        assert_eq!(h.fixed_calls, vec![0xAA]);
        assert!(h.body_health_calls.is_empty());
        assert!(h.engine_health_calls.is_empty());
        assert_eq!(smashed, 0);

        let mut h = Mock::new();
        let have = State::default().parts;
        let mut want = have;
        want[vehstate::K_BODY] = 242;
        want[vehstate::K_ENGINE] = 240;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, false, &mut smashed), 2);
        assert_eq!(h.body_health_calls.len(), 1);
        assert_eq!(h.body_health_calls[0].0, 0xAA);
        assert!((h.body_health_calls[0].1 - 242.0 / 250.0).abs() < 1e-6);
        assert_eq!(h.engine_health_calls.len(), 1);
        assert!((h.engine_health_calls[0].1 - 240.0 / 250.0).abs() < 1e-6);

        let mut h = Mock::new();
        let mut want = have;
        want[vehstate::K_BODY] = 243;
        want[vehstate::K_ENGINE] = 243;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, false, &mut smashed), 0);
        assert!(h.body_health_calls.is_empty());
        assert!(h.engine_health_calls.is_empty());
    }

    #[test]
    fn put_parts_breaks_doors_tyres_and_windows() {
        let mut h = Mock::new();
        let have = State::default().parts;
        let mut want = have;
        want[vehstate::K_DOORS_OPEN] = 1 << 1;
        want[vehstate::K_DOORS_BROKEN] = 1 << 0;
        want[vehstate::K_TYRES] = 1 << 2;
        want[vehstate::K_WINDOWS] = 1 << 3;
        let mut smashed = 0u8;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, false, &mut smashed), 4);
        assert_eq!(h.door_broken_calls, vec![(0xAA, 0, false)]);
        assert_eq!(h.door_open_calls, vec![(0xAA, 1)]);
        assert_eq!(h.tyre_set_calls, vec![(0xAA, 2)]);
        assert_eq!(h.remove_window_calls, vec![(0xAA, 3)]);
        assert_eq!(h.smash_calls, Vec::<(u64, usize)>::new());
        assert_eq!(smashed, 0);

        let mut h = Mock::new();
        let mut have = State::default().parts;
        have[vehstate::K_DOORS_OPEN] = 1 << 0;
        let want = State::default().parts;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, false, &mut smashed), 1);
        assert_eq!(h.door_shut_calls, vec![(0xAA, 0)]);

        let mut h = Mock::new();
        let have = State::default().parts;
        let mut want = have;
        want[vehstate::K_DOORS_BROKEN] = 1 << 1;
        want[vehstate::K_WINDOWS] = 1 << 2;
        let mut smashed = 0u8;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, true, true, &mut smashed), 2);
        assert_eq!(h.door_broken_calls, vec![(0xAA, 1, true)]);
        assert_eq!(h.smash_calls, vec![(0xAA, 2)]);
        assert_eq!(smashed, 1 << 2);
        assert!(h.remove_window_calls.is_empty());
    }

    #[test]
    fn put_parts_returns_negative_when_a_setter_fails() {
        let mut h = Mock::new();
        h.fail.insert("set_body_health".to_string());
        let have = State::default().parts;
        let mut want = have;
        want[vehstate::K_BODY] = 240;
        let mut smashed = 0u8;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, false, &mut smashed), -1);
        assert_eq!(h.body_health_calls.len(), 1);
        assert!(h.engine_health_calls.is_empty());

        let mut h = Mock::new();
        h.fail.insert("smash_window".to_string());
        let mut want = have;
        want[vehstate::K_WINDOWS] = 1;
        let mut smashed = 0u8;
        assert_eq!(VehSync::put_parts(&mut h, 0xAA, &have, &want, false, true, &mut smashed), -1);
        assert_eq!(smashed, 0);
    }

    #[test]
    fn windows_intact_and_remove_windows_step_through_mask() {
        let mut h = Mock::new();
        h.windows_intact_map.insert(0xAA, 0b1011);
        let mut intact = 0x55u8;
        assert!(VehSync::windows_intact(&mut h, 0xAA, 0b1010, &mut intact));
        assert_eq!(intact, 0b1010);
        h.windows_intact_map.insert(0xAA, 0b0001);
        assert!(VehSync::windows_intact(&mut h, 0xAA, 0b1010, &mut intact));
        assert_eq!(intact, 0);
        h.window_query_fault.insert(0xAA);
        assert!(!VehSync::windows_intact(&mut h, 0xAA, 0b1010, &mut intact));

        let mut h = Mock::new();
        assert!(VehSync::remove_windows(&mut h, 0xAA, 0b101));
        assert_eq!(h.remove_window_calls, vec![(0xAA, 0), (0xAA, 2)]);
        h.fail.insert("remove_window".to_string());
        assert!(!VehSync::remove_windows(&mut h, 0xAA, 0b11));
    }

    #[test]
    fn break_ours_smashes_intact_windows_and_bursts_tyres() {
        let mut h = Mock::new();
        h.tyres_burst_map.insert(0xAA, 1 << 0);
        assert_eq!(VehSync::break_ours(&mut h, 0xAA, 0b11, 0b11), 3);
        assert_eq!(h.smash_calls, vec![(0xAA, 0), (0xAA, 1)]);
        assert_eq!(h.tyre_set_calls, vec![(0xAA, 1)]);

        let mut h = Mock::new();
        h.windows_intact_map.insert(0xAA, 0b0001);
        assert_eq!(VehSync::break_ours(&mut h, 0xAA, 0b11, 0), 1);
        assert_eq!(h.smash_calls, vec![(0xAA, 0)]);

        let mut h = Mock::new();
        h.window_query_fault.insert(0xAA);
        assert_eq!(VehSync::break_ours(&mut h, 0xAA, 1, 0), -1);
        let mut h = Mock::new();
        h.tyre_query_fault.insert(0xAA);
        assert_eq!(VehSync::break_ours(&mut h, 0xAA, 0, 1), -1);
    }

    #[test]
    fn burnout_helpers_update_state_and_latch() {
        let mut h = Mock::new();
        h.burnout_map.insert(0xAA, true);
        assert_eq!(h.ask_burnout(0xAA), Some(true));
        h.burnout_fault.insert(0xAA);
        assert_eq!(h.ask_burnout(0xAA), None);
        let mut c = VehSync::new();
        c.burnout_failed(&mut h);
        assert!(c.burnout_broken);
        assert_eq!(
            h.logs,
            vec![
                "veh state: burnout off: IS_VEHICLE_IN_BURNOUT or SET_VEHICLE_BURNOUT failed (guarded)"
                    .to_string()
            ]
        );
        assert!(h.put_burnout(0xAA, false));
        h.fail.insert("put_burnout".to_string());
        assert!(!h.put_burnout(0xAA, true));
    }

    #[test]
    fn read_polish_fills_body_flags_and_logs_horn_and_roof() {
        let mut h = Mock::new();
        let v = 0xAA;
        let me = 0x10;
        h.now = 10000;
        h.ped_seats.insert((v, -1), me);
        h.pressing_horn = true;
        h.dirt_map.insert(v, 0.5);
        h.roof_map.insert(v, 2);
        h.on_fire.insert(v);
        h.siren_on_map.insert(v);
        h.siren_audio_map.insert(v);
        h.ped_in_vehicle_map.insert((me, v));
        h.lock_map.insert(v, 2);
        h.radio_index = 42;
        let mut c = VehSync::new();
        let mut st = State::default();
        assert!(c.read_polish(&mut h, v, me, &mut st));
        assert_eq!(st.dirt, 8);
        assert_eq!(st.flags, vehstate::K_SIREN);
        assert_eq!(
            st.flags2,
            vehstate::K_HORN
                | vehstate::K_BODY_KNOWN
                | vehstate::K_SIREN_AUDIO
                | vehstate::K_ENGINE_ON
                | vehstate::K_DOORS_LOCKED
                | vehstate::K_RADIO_KNOWN
        );
        assert_eq!(st.flags3, vehstate::K_ROOF_DOWN | vehstate::K_ON_FIRE);
        assert_eq!(st.radio_station, 43);
        assert_eq!(c.roof_seen, 2);
        assert_eq!(c.horn_said_at, 10000);
        assert_eq!(
            h.logs,
            vec![
                "veh polish: ours: horn pressed".to_string(),
                "veh polish: ours: convertible roof state 2 (was -1)".to_string(),
            ]
        );

        h.now = 12000;
        let mut st2 = State::default();
        assert!(c.read_polish(&mut h, v, me, &mut st2));
        assert_eq!(c.horn_said_at, 12000);
        assert_eq!(h.logs.len(), 2);

        h.now = 18000;
        h.pressing_horn = false;
        h.ped_seats.clear();
        h.roof_map.insert(v, 0);
        let mut st3 = State::default();
        assert!(c.read_polish(&mut h, v, me, &mut st3));
        assert_eq!(h.logs.len(), 3);
        assert_eq!(h.logs[2], "veh polish: ours: convertible roof state 0 (was 2)");
        assert_eq!(st3.flags3, vehstate::K_ON_FIRE);
    }

    #[test]
    fn read_polish_latches_faults_and_keeps_dirt_guarded() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.roof_fault.insert(v);
        let mut c = VehSync::new();
        let mut st = State::default();
        assert!(!c.read_polish(&mut h, v, 0, &mut st));
        assert!(c.polish_broken);
        assert_eq!(c.polish_errors, 1);
        assert!(!c.read_polish(&mut h, v, 0, &mut st));
        assert_eq!(
            h.logs,
            vec!["veh polish: off: readPolish failed (guarded)".to_string()]
        );

        let mut h = Mock::new();
        h.dirt_fault.insert(v);
        h.pressing_horn_fault = false;
        let mut c = VehSync::new();
        let mut st = State::default();
        assert!(c.read_polish(&mut h, v, 0, &mut st));
        assert_eq!(st.dirt, 0);
        assert_eq!(st.flags2, vehstate::K_BODY_KNOWN);
        assert!(!c.polish_broken);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn read_polish_door_lock_override_and_radio_bounds() {
        let mut h = Mock::new();
        let v = 0xAA;
        let me = 0x10;
        h.lock_map.insert(v, 2);
        h.radio_index = 42;
        h.ped_in_vehicle_map.insert((me, v));
        h.engine_health_map.insert(v, 0.05);
        let mut c = VehSync::new();
        c.door_lock_here = v;
        c.door_lock_was = 1;
        let mut st = State::default();
        assert!(c.read_polish(&mut h, v, me, &mut st));
        assert_eq!(st.flags2 & vehstate::K_DOORS_LOCKED, 0);
        assert_eq!(st.flags2 & vehstate::K_ENGINE_ON, 0);
        assert_eq!(st.radio_station, 43);
        assert!(st.flags2 & vehstate::K_RADIO_KNOWN != 0);

        c.door_lock_was = 11;
        h.radio_index = 255;
        h.engine_health_map.insert(v, 0.06);
        let mut st = State::default();
        assert!(c.read_polish(&mut h, v, me, &mut st));
        assert!(st.flags2 & vehstate::K_DOORS_LOCKED != 0);
        assert!(st.flags2 & vehstate::K_ENGINE_ON != 0);
        assert_eq!(st.radio_station, 0);
        assert_eq!(st.flags2 & vehstate::K_RADIO_KNOWN, 0);

        h.radio_index = 254;
        let mut st = State::default();
        assert!(c.read_polish(&mut h, v, me, &mut st));
        assert_eq!(st.radio_station, 255);
        assert!(st.flags2 & vehstate::K_RADIO_KNOWN != 0);
    }

    #[test]
    fn apply_polish_sets_horn_indicators_engine_siren_lock_radio() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 1000;
        let mut st = State::default();
        st.flags = vehstate::K_INDICATOR_LEFT | vehstate::K_SIREN;
        st.flags2 = vehstate::K_HORN
            | vehstate::K_ENGINE_ON
            | vehstate::K_DOORS_LOCKED
            | vehstate::K_RADIO_KNOWN;
        st.radio_station = 77;
        c.apply_polish(&mut h, &mut cp, 9, &st, 3000, false);
        assert_eq!(h.horn_for_calls, vec![(v, -1)]);
        assert_eq!(h.set_indicator_calls, vec![(v, true, true), (v, false, false)]);
        assert_eq!(h.engine_on_calls, vec![(v, true)]);
        assert_eq!(h.muted_calls, vec![(v, true)]);
        assert_eq!(h.siren_mode_calls, vec![(v, true)]);
        assert_eq!(h.doors_locked_calls, vec![(v, 2)]);
        assert_eq!(cp.radio, 77);
        assert_eq!(c.polish_applied, 6);
        assert!(cp.horn && cp.engine_on && cp.locked);
        assert_eq!(cp.indicators, vehstate::K_INDICATOR_LEFT);
        assert_eq!(cp.indicators_at, 3000);
        assert_eq!(cp.siren_at, 3000);
        assert_eq!(
            h.logs,
            vec![
                "veh polish: copy of vehicle 9: indicators left".to_string(),
                "veh polish: copy of vehicle 9: siren on, lights alone (it had it off)".to_string(),
            ]
        );

        c.apply_polish(&mut h, &mut cp, 9, &st, 3000, false);
        assert_eq!(c.polish_applied, 6);
        assert_eq!(h.muted_calls.len(), 1);
        assert_eq!(h.set_indicator_calls.len(), 2);

        let mut off = State::default();
        off.radio_station = 77;
        c.apply_polish(&mut h, &mut cp, 9, &off, 7000, false);
        assert_eq!(h.stop_horn_calls, vec![v]);
        assert_eq!(h.set_indicator_calls.len(), 4);
        assert_eq!(h.set_indicator_calls[2], (v, true, false));
        assert_eq!(h.set_indicator_calls[3], (v, false, false));
        assert_eq!(h.engine_on_calls, vec![(v, true), (v, false)]);
        assert_eq!(h.doors_locked_calls, vec![(v, 2), (v, 1)]);
        assert_eq!(c.polish_applied, 10);
        assert_eq!(h.logs[2], "veh polish: copy of vehicle 9: indicators off");
        assert_eq!(h.muted_calls.len(), 1);

        let mut ind = State::default();
        ind.flags = vehstate::K_INDICATOR_LEFT | vehstate::K_INDICATOR_RIGHT;
        c.apply_polish(&mut h, &mut cp, 9, &ind, 8500, false);
        let last = h.logs.last().unwrap().as_str();
        assert_eq!(last, "veh polish: copy of vehicle 9: indicators both (hazards)");
        assert_eq!(h.set_indicator_calls[4], (v, true, true));
        assert_eq!(h.set_indicator_calls[5], (v, false, true));

        c.polish_broken = false;
        cp.since = 10000;
        c.apply_polish(&mut h, &mut cp, 9, &ind, 20000, false);
        assert_eq!(c.polish_broken, false);
    }

    #[test]
    fn apply_siren_state_latches_mutes_and_caps_lines() {
        let mut h = Mock::new();
        let v = 0xAA;
        let net = 9;
        let mut cp = Copy::default();
        cp.v = v;
        let mut applied = 0u32;
        let mut lines = 0i32;
        let mut st = State::default();
        st.flags = vehstate::K_SIREN;
        st.flags2 = vehstate::K_SIREN_AUDIO;
        assert!(apply_siren_state(&mut h, &mut cp, net, &st, 3000, &mut applied, &mut lines));
        assert_eq!(h.muted_calls, vec![(v, false)]);
        assert_eq!(h.siren_mode_calls, vec![(v, true)]);
        assert_eq!(applied, 1);
        assert_eq!(lines, 1);
        assert_eq!(
            h.logs,
            vec!["veh polish: copy of vehicle 9: siren on with sound (it had it off)".to_string()]
        );

        assert!(apply_siren_state(&mut h, &mut cp, net, &st, 3100, &mut applied, &mut lines));
        assert_eq!(h.muted_calls.len(), 1);
        assert_eq!(applied, 1);

        h.siren_on_map.insert(v);
        h.siren_audio_map.insert(v);
        assert!(apply_siren_state(&mut h, &mut cp, net, &st, 5000, &mut applied, &mut lines));
        assert_eq!(h.muted_calls.len(), 1);
        h.siren_audio_map.remove(&v);
        assert!(apply_siren_state(&mut h, &mut cp, net, &st, 5000, &mut applied, &mut lines));
        assert_eq!(h.muted_calls, vec![(v, false), (v, false)]);
        assert_eq!(h.siren_mode_calls.len(), 1);
        assert_eq!(applied, 2);
        assert_eq!(
            h.logs[1],
            "veh polish: copy of vehicle 9: siren on with sound (it had it on, lights alone)"
        );

        let mut quiet = st;
        quiet.flags2 = 0;
        h.siren_on_map.clear();
        h.siren_audio_map.clear();
        assert!(apply_siren_state(&mut h, &mut cp, net, &quiet, 8000, &mut applied, &mut lines));
        assert_eq!(h.muted_calls.last().copied(), Some((v, true)));
        assert_eq!(h.siren_mode_calls, vec![(v, true), (v, true)]);
        assert_eq!(applied, 3);
        assert_eq!(
            h.logs[2],
            "veh polish: copy of vehicle 9: siren on, lights alone (it had it off)"
        );

        h.siren_on_map.clear();
        h.siren_audio_map.clear();
        lines = 39;
        assert!(apply_siren_state(&mut h, &mut cp, net, &st, 12000, &mut applied, &mut lines));
        assert_eq!(lines, 40);
        assert_eq!(
            h.logs[3],
            "veh polish: copy of vehicle 9: siren on with sound (it had it off) (last siren line)"
        );
        h.siren_on_map.insert(v);
        assert!(apply_siren_state(&mut h, &mut cp, net, &st, 16000, &mut applied, &mut lines));
        assert_eq!(lines, 40);
        assert_eq!(h.logs.len(), 4);

        h.siren_fault.insert(v);
        assert!(!apply_siren_state(&mut h, &mut cp, net, &st, 20000, &mut applied, &mut lines));
    }

    #[test]
    fn apply_body_sets_dirt_fire_and_roof() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 1000;
        let mut applied = 0u32;
        let mut lines = 0i32;
        let mut st = State::default();
        st.flags2 = vehstate::K_BODY_KNOWN;
        st.dirt = 9;
        assert!(apply_body(&mut h, &mut cp, 9, &st, 3000, &mut applied, &mut lines));
        assert_eq!(h.set_dirt_calls.len(), 1);
        assert!((h.set_dirt_calls[0].1 - 0.6).abs() < 1e-6);
        assert_eq!(applied, 1);
        assert!(h.start_fire_calls.is_empty());

        let mut fire = st;
        fire.flags3 = vehstate::K_ON_FIRE;
        assert!(apply_body(&mut h, &mut cp, 9, &fire, 4000, &mut applied, &mut lines));
        assert_eq!(h.start_fire_calls, vec![(v, 1.0)]);
        assert_eq!(applied, 2);
        assert!(cp.fire_lit);
        assert_eq!(cp.fire_at, 4000);
        assert!(apply_body(&mut h, &mut cp, 9, &fire, 4500, &mut applied, &mut lines));
        assert_eq!(h.start_fire_calls.len(), 1);

        h.on_fire.insert(v);
        assert!(apply_body(&mut h, &mut cp, 9, &st, 5000, &mut applied, &mut lines));
        assert_eq!(h.stop_fire_calls, vec![v]);
        assert!(!cp.fire_lit);
        assert_eq!(applied, 3);
        assert_eq!(
            h.logs,
            vec![
                "veh polish: copy of vehicle 9: on fire as its driver's".to_string(),
                "veh polish: copy of vehicle 9: fire out as its driver's".to_string(),
            ]
        );

        cp.fire_lit = false;
        let fire_again = h.on_fire.clone();
        let _ = fire_again;
        h.stop_fire_calls.clear();
        assert!(apply_body(&mut h, &mut cp, 9, &st, 5500, &mut applied, &mut lines));
        assert!(h.stop_fire_calls.is_empty());

        let mut roof = State::default();
        roof.flags2 = vehstate::K_BODY_KNOWN;
        roof.flags3 = vehstate::K_ROOF_DOWN;
        assert!(apply_body(&mut h, &mut cp, 9, &roof, 10000, &mut applied, &mut lines));
        assert_eq!(h.roof_move_calls, vec![(v, true, false)]);
        assert_eq!(h.set_dirt_calls.len(), 2);
        assert_eq!(h.set_dirt_calls[1], (v, 0.0));
        assert_eq!(cp.roof_at, 10000);
        assert_eq!(applied, 5);
        assert_eq!(
            h.logs.last().unwrap(),
            "veh polish: copy of vehicle 9: roof lowered (its state was 0)"
        );
        assert!(apply_body(&mut h, &mut cp, 9, &roof, 10200, &mut applied, &mut lines));
        assert_eq!(h.roof_move_calls.len(), 1);

        h.roof_map.insert(v, 2);
        let mut up = State::default();
        up.flags2 = vehstate::K_BODY_KNOWN;
        assert!(apply_body(&mut h, &mut cp, 9, &up, 14000, &mut applied, &mut lines));
        assert_eq!(h.roof_move_calls[1], (v, false, false));
        assert_eq!(
            h.logs.last().unwrap(),
            "veh polish: copy of vehicle 9: roof raised (its state was 2)"
        );

        assert!(apply_body(&mut h, &mut cp, 9, &State::default(), 20000, &mut applied, &mut lines));
        h.on_fire_fault.insert(v);
        assert!(!apply_body(&mut h, &mut cp, 9, &roof, 22000, &mut applied, &mut lines));
    }

    #[test]
    fn apply_polish_faults_latch_and_stop() {
        let mut h = Mock::new();
        let mut c = VehSync::new();
        let mut cp = Copy::default();
        cp.v = 0xAA;
        cp.since = 0;
        let mut st = State::default();
        st.flags2 = vehstate::K_HORN;
        h.fail.insert("horn_for".to_string());
        c.apply_polish(&mut h, &mut cp, 9, &st, 2000, false);
        assert!(c.polish_broken);
        assert_eq!(c.polish_errors, 1);
        assert!(!cp.horn);
        assert_eq!(
            h.logs,
            vec!["veh polish: off: applyPolish failed (guarded)".to_string()]
        );
        h.fail.clear();
        c.apply_polish(&mut h, &mut cp, 9, &st, 3000, false);
        assert_eq!(h.horn_for_calls.len(), 1);

        let mut h = Mock::new();
        let mut c = VehSync::new();
        cp.since = 11000;
        c.apply_polish(&mut h, &mut cp, 9, &st, 12000, false);
        assert!(!c.polish_broken);
        assert!(h.horn_for_calls.is_empty());
    }

    #[test]
    fn on_node_parses_state_and_send_pushes_versioned_node() {
        let mut h = Mock::new();
        h.now = 500;
        let mut c = VehSync::new();
        c.on_node(&mut h, 9, 3, &[0u8; 10]);
        assert!(c.known.is_empty());
        let mut st = State::default();
        st.preset = 0x1234;
        let d = vehstate::data(&st);
        c.on_node(&mut h, 9, 3, &d);
        let k = &c.known[&9];
        assert_eq!(k.version, 3);
        assert_eq!(k.st, st);
        assert!(k.any);
        assert_eq!(
            h.logs,
            vec!["veh look: vehicle 9 preset 0x00001234 (its driver's)".to_string()]
        );
        c.on_node(&mut h, 9, 4, &d);
        assert_eq!(h.logs.len(), 1);
        st.preset = 0xABCD_EF01;
        c.on_node(&mut h, 9, 5, &vehstate::data(&st));
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "veh look: vehicle 9 preset 0xABCDEF01 (its driver's)"
        );

        let mut kn = Known::default();
        kn.version = 7;
        c.send(&mut h, 9, &mut kn, &st);
        assert!(kn.any);
        assert_eq!(kn.sent_at, 500);
        assert_eq!(kn.version, 8);
        assert_eq!(h.items.len(), 1);
        let it = &h.items[0];
        assert_eq!(it.kind, ITEM_NODE);
        assert_eq!(it.net, 9);
        assert_eq!(it.node, vehstate::NODE_VEHSTATE);
        assert_eq!(it.version, 8);
        assert_eq!(it.data, vehstate::data(&st));
        kn.version = u16::MAX;
        c.send(&mut h, 9, &mut kn, &st);
        assert_eq!(kn.version, 0);
        assert_eq!(h.items[1].version, 0);
    }

    #[test]
    fn forget_and_reset_clear_the_right_maps() {
        let mut c = VehSync::new();
        c.known.insert(1, Known::default());
        c.known.insert(2, Known::default());
        c.copies.insert(1, Copy::default());
        c.copies.insert(2, Copy::default());
        c.hits_in.push(HitIn { net: 2, windows: 1, tyres: 0 });
        c.forget(1);
        assert!(!c.known.contains_key(&1));
        assert!(!c.copies.contains_key(&1));
        assert!(c.known.contains_key(&2));
        assert!(c.copies.contains_key(&2));
        assert_eq!(c.hits_in.len(), 1);

        c.player_car.insert(5, 2);
        c.player_left.insert(5, 1);
        c.no_smash.insert(0x1234);
        c.polish_applied = 3;
        c.door_lock_here = 0xAA;
        c.reset();
        assert!(c.known.is_empty());
        assert!(c.copies.is_empty());
        assert!(c.hits_in.is_empty());
        assert!(c.player_car.is_empty());
        assert!(c.player_left.is_empty());
        assert!(c.no_smash.contains(&0x1234));
        assert_eq!(c.polish_applied, 3);
        assert_eq!(c.door_lock_here, 0xAA);
    }

    #[test]
    fn take_hits_breaks_ours_and_requeues_blocked() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.exists.insert(v);
        h.my.push(MyVehicle { net: 9, veh: v, handed: false });
        let mut c = VehSync::new();
        c.on_hit(9, 0b101, 0b1);
        h.tuning_blocked.insert(9);
        c.take_hits(&mut h, 1000);
        assert_eq!(c.hits_in.len(), 1);
        assert!(h.smash_calls.is_empty());
        assert!(!c.known.contains_key(&9));

        h.tuning_blocked.clear();
        h.deform_restoring.insert(9);
        c.take_hits(&mut h, 1100);
        assert_eq!(c.hits_in.len(), 1);
        h.deform_restoring.clear();
        c.take_hits(&mut h, 1200);
        assert!(c.hits_in.is_empty());
        assert_eq!(h.smash_calls, vec![(v, 0), (v, 2)]);
        assert_eq!(h.tyre_set_calls, vec![(v, 0)]);
        assert_eq!(c.known[&9].hit_at, 1200);
        assert_eq!(
            h.logs,
            vec![
                "veh hits: ours (vehicle 9): windows 0x05 tyres 0x01 broken by another player (3 calls)"
                    .to_string()
            ]
        );

        c.on_hit(9, 0, 0);
        c.take_hits(&mut h, 1300);
        assert_eq!(c.known[&9].hit_at, 1300);
        assert_eq!(
            h.logs[1],
            "veh hits: ours (vehicle 9): windows 0x00 tyres 0x00 broken by another player (0 calls)"
        );

        c.on_hit(8, 0xFF, 0xFF);
        c.take_hits(&mut h, 1400);
        assert_eq!(
            h.logs[2],
            "veh hits: vehicle 8: windows 0xFF tyres 0xFF broken by another player, but it is not one of ours here"
        );
        assert!(c.hits_in.is_empty());

        c.on_hit(9, 1, 0);
        h.fail.insert("smash_window".to_string());
        let before = h.smash_calls.len();
        c.take_hits(&mut h, 1500);
        assert!(h.smash_calls.len() > before);
        assert_eq!(
            h.logs[3],
            "veh hits: vehicle 9: breaking them failed (guarded)"
        );
        assert_eq!(c.known[&9].hit_at, 1300);
    }

    #[test]
    fn take_hits_queue_caps_at_sixty_four() {
        let mut c = VehSync::new();
        for i in 0..70u16 {
            c.on_hit(i + 1, 0, 0);
        }
        assert_eq!(c.hits_in.len(), 64);
        assert_eq!(c.hits_in[0].net, 1);
        assert_eq!(c.hits_in[63].net, 64);
    }

    #[test]
    fn report_hits_tells_once_within_window_and_gates() {
        let mut h = Mock::new();
        let me = 0x10;
        let v = 0xAA;
        h.exists.insert(v);
        h.srv_hits = true;
        h.last_shot = 3000;
        h.coords.insert(me, [0.0, 0.0, 0.0]);
        h.coords.insert(v, [100.0, 0.0, 0.0]);
        let mut real = State::default().parts;
        real[vehstate::K_WINDOWS] = 0xFF;
        real[vehstate::K_TYRES] = 0b100;
        h.parts_ask.insert(v, real);
        let mut c = VehSync::new();
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 1000;
        cp.have_read = true;
        let want = State::default();
        c.report_hits(&mut h, me, 9, &mut cp, &want, 5000);
        assert_eq!(cp.hit_scan_at, 5000);
        assert_eq!(cp.told_windows, 0x3F);
        assert_eq!(cp.told_tyres, 0b100);
        assert_eq!(h.blobs.len(), 1);
        assert_eq!(h.blobs[0], (KIND_VEH_HIT, vec![9, 0, 0x3F, 0b100]));
        assert_eq!(
            h.logs,
            vec![
                "veh hits: vehicle 9: we broke windows 0x3F tyres 0x04 on our copy: its owner is told"
                    .to_string()
            ]
        );
        c.report_hits(&mut h, me, 9, &mut cp, &want, 5200);
        assert_eq!(cp.hit_scan_at, 5000);
        c.report_hits(&mut h, me, 9, &mut cp, &want, 5300);
        assert_eq!(cp.hit_scan_at, 5300);
        assert_eq!(h.blobs.len(), 1);
        assert_eq!(h.logs.len(), 1);

        let mut cp2 = Copy::default();
        cp2.v = v;
        cp2.since = 1000;
        cp2.have_read = false;
        h.srv_hits = true;
        h.last_shot = 3000;
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 0);
        cp2.have_read = true;
        h.srv_hits = false;
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 0);
        h.srv_hits = true;
        h.last_shot = 0;
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 0);
        h.last_shot = 1999;
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 0);
        h.last_shot = 3000;
        cp2.since = 4000;
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 0);
        cp2.since = 1000;
        cp2.parts_after = 6000;
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 0);
        cp2.parts_after = 0;
        h.coords.insert(v, [160.0, 0.0, 0.0]);
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert_eq!(cp2.hit_scan_at, 5000);
        assert_eq!(h.blobs.len(), 1);
        h.coords.insert(v, [100.0, 0.0, 0.0]);
        cp2.hit_scan_at = 0;
        h.parts_fault.insert(v);
        c.report_hits(&mut h, me, 9, &mut cp2, &want, 5000);
        assert!(c.parts_broken);
        assert_eq!(h.blobs.len(), 1);
    }

    #[test]
    fn paint_helpers_read_slots_and_fit_items() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.paint_raw.insert((v, K_PAINT1), 0x1111);
        h.paint_raw.insert((v, K_PAINT2), K_PAINT2);
        assert_eq!(VehSync::paint_slot(&mut h, v, K_PAINT1), 0x1111);
        assert_eq!(VehSync::paint_slot(&mut h, v, K_PAINT2), 0);
        h.paint_raw.insert((v, K_PAINT2), 0xFFFF_FFFF);
        assert_eq!(VehSync::paint_slot(&mut h, v, K_PAINT2), 0);

        let mut c = VehSync::new();
        let mut pri = 9u32;
        let mut sec = 9u32;
        assert!(!c.read_paint(&mut h, v, &mut pri, &mut sec));
        assert_eq!((pri, sec), (0, 0));
        c.paint = 1;
        h.paint_raw.insert((v, K_PAINT2), 0x2222);
        assert!(c.read_paint(&mut h, v, &mut pri, &mut sec));
        assert_eq!((pri, sec), (0x1111, 0x2222));
        h.paint_raw.clear();
        assert!(!c.read_paint(&mut h, v, &mut pri, &mut sec));
        assert_eq!((pri, sec), (0, 0));
    }

    #[test]
    fn put_paint_fits_removes_and_reports_faults() {
        let mut h = Mock::new();
        let v = 0xAA;
        assert!(VehSync::put_paint(&mut h, v, K_PAINT1, 0));
        assert!(h.fit_calls.is_empty() && h.remove_calls.is_empty());
        h.paint_raw.insert((v, K_PAINT1), 0x1111);
        assert!(VehSync::put_paint(&mut h, v, K_PAINT1, 0x1111));
        assert!(h.fit_calls.is_empty() && h.remove_calls.is_empty());
        assert!(VehSync::put_paint(&mut h, v, K_PAINT1, 0x2222));
        assert_eq!(h.remove_calls, vec![(v, 0x1111)]);
        assert_eq!(h.fit_calls, vec![(v, 0x2222)]);
        h.paint_raw.remove(&(v, K_PAINT1));
        assert!(VehSync::put_paint(&mut h, v, K_PAINT1, 0x3333));
        assert_eq!(h.remove_calls.len(), 1);
        assert_eq!(h.fit_calls, vec![(v, 0x2222), (v, 0x3333)]);

        let mut h = Mock::new();
        h.paint_raw.insert((v, K_PAINT2), 0x4444);
        h.fail.insert("remove_mod_item".to_string());
        assert!(!VehSync::put_paint(&mut h, v, K_PAINT2, 0x5555));
        assert!(h.fit_calls.is_empty());
    }

    #[test]
    fn apply_siren_fits_every_part_and_has_mod_comp_checks_lookup() {
        let mut h = Mock::new();
        let v = 0xAA;
        VehSync::apply_siren(&mut h, v);
        assert_eq!(
            h.fit_calls,
            K_SIREN_PARTS.iter().map(|p| (v, *p)).collect::<Vec<_>>()
        );
        h.fail.insert("fit_mod".to_string());
        h.fit_calls.clear();
        VehSync::apply_siren(&mut h, v);
        assert_eq!(h.fit_calls.len(), 4);

        let mut h = Mock::new();
        assert!(!VehSync::has_mod_comp(&mut h, v));
        h.vehicles.insert(v, (0x5000, 7));
        assert!(!VehSync::has_mod_comp(&mut h, v));
        h.comps.insert(7, 0x8000);
        assert!(!VehSync::has_mod_comp(&mut h, v));
        h.comps.insert(7, 0x10000);
        assert!(VehSync::has_mod_comp(&mut h, v));
    }

    #[test]
    fn dress_applies_preset_retries_and_refuses() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0x20000, 0x100);
        let mut c = VehSync::new();
        c.look = 1;
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 0;
        c.dress(&mut h, 9, &mut cp, 0, 2000);
        assert_eq!(h.preset_calls.len(), 0);
        c.dress(&mut h, 9, &mut cp, 0x200, 1000);
        assert_eq!(h.preset_calls.len(), 0);
        c.dress(&mut h, 9, &mut cp, 0x200, 2000);
        assert_eq!(h.preset_calls, vec![(v, 0x200)]);
        assert_eq!(cp.tries, 1);
        assert_eq!(cp.tried_at, 2000);
        assert_eq!(cp.preset, 0x200);
        assert_eq!(cp.parts_after, 2500);
        assert!(!cp.have_read);
        assert_eq!(cp.paint_at, 2000);
        assert_eq!(cp.paint_tries, 0);
        assert!(!cp.paint_said);
        assert_eq!(h.plates_after, vec![(9, 2000)]);
        assert_eq!(h.tuning_invalidated, vec![(9, 2000)]);
        assert_eq!(h.deform_invalidated, vec![(9, 2000)]);
        assert_eq!(
            h.logs,
            vec!["veh look: vehicle 9 has preset 0x00000100: applying 0x00000200 (try 1)".to_string()]
        );
        c.dress(&mut h, 9, &mut cp, 0x200, 2500);
        assert_eq!(h.preset_calls.len(), 1);
        c.dress(&mut h, 9, &mut cp, 0x200, 3999);
        assert_eq!(h.preset_calls.len(), 1);
        c.dress(&mut h, 9, &mut cp, 0x200, 4000);
        assert_eq!(h.preset_calls.len(), 1);
        assert!(cp.said);
        assert_eq!(
            h.logs[1],
            "veh look: vehicle 9: preset 0x00000200 applied (try 1)"
        );
        c.dress(&mut h, 9, &mut cp, 0x200, 9000);
        assert_eq!(h.logs.len(), 2);

        let mut h = Mock::new();
        h.add_car(v, 7, 0x20000, 0x100);
        h.preset_noop.insert(0x300);
        let mut c = VehSync::new();
        c.look = 1;
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 0;
        c.dress(&mut h, 9, &mut cp, 0x300, 2000);
        c.dress(&mut h, 9, &mut cp, 0x300, 4000);
        c.dress(&mut h, 9, &mut cp, 0x300, 6000);
        assert_eq!(cp.tries, 3);
        c.dress(&mut h, 9, &mut cp, 0x300, 8000);
        assert!(cp.said);
        assert_eq!(h.preset_calls.len(), 3);
        assert_eq!(
            h.logs[3],
            "veh look: vehicle 9: preset 0x00000300 refused after 3 tries (it has 0x00000100; another model made here?)"
        );
        c.dress(&mut h, 9, &mut cp, 0x300, 20000);
        assert_eq!(h.preset_calls.len(), 3);

        let mut h = Mock::new();
        h.add_car(v, 7, 0x20000, 0x100);
        h.fail.insert("apply_preset".to_string());
        let mut c = VehSync::new();
        c.look = 1;
        let mut cp = Copy::default();
        cp.v = v;
        c.dress(&mut h, 9, &mut cp, 0x200, 2000);
        assert_eq!(c.look, 0);
        assert_eq!(
            h.logs[1],
            "veh look: off: _APPLY_VEHICLE_PRESET_BY_HASH failed (guarded)"
        );
        assert!(h.plates_after.is_empty());
        assert!(h.tuning_invalidated.is_empty());
    }

    #[test]
    fn dress_resets_tries_when_wanted_preset_changes() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0x20000, 0x100);
        h.preset_noop.insert(0x200);
        h.preset_noop.insert(0x300);
        let mut c = VehSync::new();
        c.look = 1;
        let mut cp = Copy::default();
        cp.v = v;
        c.dress(&mut h, 9, &mut cp, 0x200, 2000);
        assert_eq!((cp.tries, cp.said, cp.preset), (1, false, 0x200));
        c.dress(&mut h, 9, &mut cp, 0x300, 2500);
        assert_eq!((cp.tries, cp.said, cp.preset), (1, false, 0x300));
        assert_eq!(h.preset_calls.len(), 2);
        assert_eq!(
            h.logs[1],
            "veh look: vehicle 9 has preset 0x00000100: applying 0x00000300 (try 1)"
        );
    }

    #[test]
    fn paint_up_fits_announces_resets_and_refuses() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0x20000, 0);
        let mut c = VehSync::new();
        c.paint = 1;
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 0;
        c.paint_up(&mut h, 9, &mut cp, 0, 0, 2000);
        assert!(h.fit_calls.is_empty());
        c.paint_up(&mut h, 9, &mut cp, 0x1111, 0, 1000);
        assert!(h.fit_calls.is_empty());
        c.paint_up(&mut h, 9, &mut cp, 0x1111, 0, 2000);
        assert_eq!(h.fit_calls, vec![(v, 0x1111)]);
        assert_eq!((cp.paint_pri, cp.paint_sec, cp.paint_tries), (0x1111, 0, 1));
        assert_eq!(cp.paint_at, 2000);
        h.paint_raw.insert((v, K_PAINT1), 0x1111);
        c.paint_up(&mut h, 9, &mut cp, 0x1111, 0, 3000);
        assert_eq!(h.fit_calls.len(), 1);
        c.paint_up(&mut h, 9, &mut cp, 0x1111, 0, 4000);
        assert!(cp.paint_said);
        assert_eq!(
            h.logs,
            vec!["veh paint: vehicle 9: items 0x00001111 0x00000000 applied (try 1)".to_string()]
        );
        assert_eq!(cp.paint_tries, 1);
        c.paint_up(&mut h, 9, &mut cp, 0x1111, 0, 12000);
        assert_eq!(cp.paint_tries, 0);
        assert!(!cp.paint_said);
        h.paint_raw.clear();
        c.paint_up(&mut h, 9, &mut cp, 0x1111, 0, 14000);
        assert_eq!(h.fit_calls.len(), 2);
        assert_eq!(cp.paint_tries, 1);
        h.comps.insert(7, 0x8000);
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 16000);
        assert_eq!(h.fit_calls.len(), 2);
        assert_eq!(cp.paint_tries, 0);

        let mut h = Mock::new();
        h.add_car(v, 7, 0x20000, 0);
        let mut c = VehSync::new();
        c.paint = 1;
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 0;
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 2000);
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 4000);
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 6000);
        assert_eq!(h.fit_calls.len(), 3);
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 8000);
        assert!(cp.paint_said);
        assert_eq!(h.fit_calls.len(), 3);
        assert_eq!(
            h.logs,
            vec![
                "veh paint: vehicle 9: items 0x00002222 0x00000000 refused after 3 tries (it has 0x00000000 0x00000000)"
                    .to_string()
            ]
        );
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 20000);
        assert_eq!(h.fit_calls.len(), 3);

        let mut h = Mock::new();
        h.add_car(v, 7, 0x20000, 0);
        let mut c = VehSync::new();
        c.paint = 1;
        let mut cp = Copy::default();
        cp.v = v;
        cp.since = 0;
        h.fail.insert("fit_mod".to_string());
        c.paint_up(&mut h, 9, &mut cp, 0x2222, 0, 2000);
        assert_eq!(c.paint, 0);
        assert_eq!(
            h.logs,
            vec!["veh paint: off: fitting a paint item failed (guarded)".to_string()]
        );
    }

    #[test]
    fn watch_boarding_marks_moving_copies_busy() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        h.exists.insert(v);
        let mut rm = Remote {
            kind: crate::syncreport::K_ENTITY_PLAYER,
            spawned: true,
            ..Remote::default()
        };
        rm.veh_net = 9;
        h.remotes.insert(5, rm.clone());
        c.watch_boarding(&mut h, 0x10, 1000);
        assert_eq!(c.player_car[&5], 9);
        assert_eq!(c.player_left.get(&5), None);
        assert_eq!(c.copies[&9].busy_until, 4000);
        assert!(c.copies[&9].seats_read);

        rm.veh_net = 0;
        h.remotes.insert(5, rm.clone());
        c.watch_boarding(&mut h, 0x10, 5000);
        assert_eq!(c.player_left[&5], 9);
        assert_eq!(c.player_car[&5], 0);
        assert_eq!(c.copies[&9].busy_until, 8000);

        rm.veh_net = 9;
        rm.board.phase = crate::anim::Phase::Boarding;
        rm.board.veh = 9;
        h.remotes.insert(5, rm.clone());
        c.watch_boarding(&mut h, 0x10, 9000);
        assert_eq!(c.copies[&9].busy_until, 12000);

        rm.board.phase = crate::anim::Phase::Leaving;
        h.remotes.insert(5, rm.clone());
        c.watch_boarding(&mut h, 0x10, 13000);
        assert_eq!(c.copies[&9].busy_until, 16000);

        rm.board.phase = crate::anim::Phase::None;
        h.remotes.insert(5, rm.clone());
        h.ped_in_vehicle_map.insert((0x10, v));
        c.watch_boarding(&mut h, 0x10, 17000);
        assert_eq!(c.copies[&9].busy_until, 20000);
        assert!(c.copies[&9].we_in);

        h.ped_seats.insert((v, 0), 0x77);
        c.watch_boarding(&mut h, 0x10, 21000);
        assert_eq!(c.copies[&9].busy_until, 24000);
        assert_eq!(c.copies[&9].seats[1], 0x77);

        h.ped_seats.clear();
        h.ped_in_vehicle_map.clear();
        rm.have_motion = true;
        rm.motion_at = 24000;
        rm.motion_bits = crate::anim::MB_ENTERING;
        rm.enter_net = 9;
        h.remotes.insert(5, rm);
        c.watch_boarding(&mut h, 0x10, 25000);
        assert_eq!(c.copies[&9].busy_until, 28000);
        c.watch_boarding(&mut h, 0x10, 27001);
        assert_eq!(c.copies[&9].busy_until, 28000);
    }

    #[test]
    fn watch_boarding_marks_guarded_entering_copy_busy() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        h.exists.insert(v);
        h.guarded = Some((v, -1));
        c.watch_boarding(&mut h, 0x10, 1000);
        assert_eq!(c.copies[&9].busy_until, 4000);
        assert!(!c.copies[&9].we_in);

        h.guarded = Some((0xBB, -1));
        c.watch_boarding(&mut h, 0x10, 2000);
        assert_eq!(c.copies[&9].busy_until, 4000);
    }

    #[test]
    fn repair_and_break_applies_parts_and_burnout() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut want_parts = State::default().parts;
        want_parts[vehstate::K_DOORS_OPEN] = 1;
        want_parts[vehstate::K_TYRES] = 2;
        want_parts[vehstate::K_WINDOWS] = 1;
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let mut st = State::default();
        st.parts = want_parts;
        st.flags = vehstate::K_BURNOUT;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 1000);
        assert!(h.door_open_calls.is_empty());
        assert!(!cp.have_read);
        c.repair_and_break(&mut h, 9, &mut cp, &st, 6000);
        assert!(cp.have_read);
        assert_eq!(h.door_open_calls, vec![(v, 0)]);
        assert_eq!(h.tyre_set_calls, vec![(v, 1)]);
        assert_eq!(h.smash_calls, vec![(v, 0)]);
        assert!(h.remove_window_calls.is_empty());
        assert_eq!(cp.smash_check, 1);
        assert_eq!(cp.smash_check_at, 7000);
        assert_eq!(cp.have.parts, want_parts);
        assert!(cp.parts_settled);
        assert_eq!(cp.said_at, 6000);
        assert!(cp.burnout);
        assert_eq!(h.put_burnout_calls, vec![(v, true)]);
        assert_eq!(
            h.logs,
            vec![
                format!(
                    "veh state: vehicle 9 applied (3 calls): {} (made so)",
                    VehSync::parts_text(&st)
                ),
                "veh state: vehicle 9 burnout on".to_string(),
            ]
        );
        c.repair_and_break(&mut h, 9, &mut cp, &st, 6500);
        assert_eq!(h.smash_calls.len(), 1);
        assert_eq!(h.put_burnout_calls.len(), 1);
        assert_eq!(h.logs.len(), 2);

        let mut st2 = st;
        st2.parts[vehstate::K_TYRES] = 6;
        c.repair_and_break(&mut h, 9, &mut cp, &st2, 6500);
        assert_eq!(h.tyre_set_calls, vec![(v, 1), (v, 2)]);
        assert_eq!(h.logs.len(), 2);
        st2.parts[vehstate::K_TYRES] = 14;
        c.repair_and_break(&mut h, 9, &mut cp, &st2, 6700);
        assert_eq!(h.tyre_set_calls.len(), 3);
        assert_eq!(h.logs.len(), 2);
        st2.parts[vehstate::K_TYRES] = 30;
        c.repair_and_break(&mut h, 9, &mut cp, &st2, 7000);
        assert_eq!(h.tyre_set_calls.len(), 4);
        assert_eq!(h.remove_window_calls, vec![(v, 0)]);
        assert_eq!(h.logs.len(), 4);
        assert_eq!(
            h.logs[2],
            "veh state: vehicle 9: windows 0x01 did not smash: removed (model 0x0000000000000000: removed at once from now)"
        );
        assert_eq!(
            h.logs[3],
            format!(
                "veh state: vehicle 9 applied (1 calls): {}",
                VehSync::parts_text(&st2)
            )
        );
    }

    #[test]
    fn repair_and_break_starts_smash_only_after_five_seconds() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let mut st = State::default();
        st.parts[vehstate::K_WINDOWS] = 1;
        h.parts_ask.insert(v, State::default().parts);
        c.repair_and_break(&mut h, 9, &mut cp, &st, 4000);
        assert!(h.smash_calls.is_empty());
        assert_eq!(h.remove_window_calls, vec![(v, 0)]);
        assert_eq!(cp.smash_check, 0);

        let mut h = Mock::new();
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        h.parts_ask.insert(v, State::default().parts);
        c.repair_and_break(&mut h, 9, &mut cp, &st, 6000);
        assert_eq!(h.smash_calls, vec![(v, 0)]);
        assert!(h.remove_window_calls.is_empty());
        assert_eq!(cp.smash_check, 1);
    }

    #[test]
    fn repair_and_break_skips_burnout_for_ownerless_car() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.owners.insert(9, 0);
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        h.parts_ask.insert(v, State::default().parts);
        let mut st = State::default();
        st.flags = vehstate::K_BURNOUT;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert!(!cp.burnout);
        assert!(h.put_burnout_calls.is_empty());
        assert!(h.logs.is_empty());

        h.owners.clear();
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert!(cp.burnout);
        assert_eq!(h.put_burnout_calls, vec![(v, true)]);
        assert_eq!(h.logs, vec!["veh state: vehicle 9 burnout on".to_string()]);
        st.flags = 0;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert!(!cp.burnout);
        assert_eq!(h.put_burnout_calls, vec![(v, true), (v, false)]);
        assert_eq!(h.logs[1], "veh state: vehicle 9 burnout off");

        let mut h = Mock::new();
        let v2 = 0xBB;
        h.fail.insert("put_burnout".to_string());
        let mut c = VehSync::new();
        let mut cp2 = Copy {
            v: v2,
            since: 0,
            ..Copy::default()
        };
        h.parts_ask.insert(v2, State::default().parts);
        let mut st2 = State::default();
        st2.flags = vehstate::K_BURNOUT;
        c.repair_and_break(&mut h, 9, &mut cp2, &st2, 2000);
        assert!(c.burnout_broken);
        assert!(!cp2.burnout);
        assert_eq!(h.put_burnout_calls, vec![(v2, true)]);
        assert_eq!(
            h.logs,
            vec![
                "veh state: burnout off: IS_VEHICLE_IN_BURNOUT or SET_VEHICLE_BURNOUT failed (guarded)"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        let v3 = 0xCC;
        h.fail.insert("put_burnout".to_string());
        let mut c = VehSync::new();
        let mut cp3 = Copy {
            v: v3,
            since: 0,
            ..Copy::default()
        };
        h.parts_ask.insert(v3, State::default().parts);
        let mut st3 = State::default();
        st3.flags = vehstate::K_BURNOUT;
        c.repair_and_break(&mut h, 9, &mut cp3, &st3, 2000);
        assert!(c.burnout_broken);
        assert!(!cp3.burnout);
        assert_eq!(h.put_burnout_calls, vec![(v3, true)]);
        assert_eq!(
            h.logs,
            vec![
                "veh state: burnout off: IS_VEHICLE_IN_BURNOUT or SET_VEHICLE_BURNOUT failed (guarded)"
                    .to_string()
            ]
        );
    }

    #[test]
    fn repair_and_break_setter_failure_latches_parts() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.parts_ask.insert(v, State::default().parts);
        h.fail.insert("set_tyre_burst".to_string());
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let mut st = State::default();
        st.parts[vehstate::K_TYRES] = 1;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert!(c.parts_broken);
        assert_eq!(cp.have.parts, State::default().parts);
        assert!(!cp.parts_settled);
        assert_eq!(
            h.logs,
            vec!["veh state: parts off: a vehicle setter failed (guarded)".to_string()]
        );
    }

    #[test]
    fn repair_and_break_leaves_doors_while_busy() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            busy_until: 5000,
            ..Copy::default()
        };
        h.parts_ask.insert(v, State::default().parts);
        let mut st = State::default();
        st.parts[vehstate::K_DOORS_OPEN] = 1;
        st.parts[vehstate::K_TYRES] = 4;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert!(h.door_open_calls.is_empty());
        assert!(h.fixed_calls.is_empty());
        assert_eq!(h.tyre_set_calls, vec![(v, 2)]);
        assert_eq!(cp.have.parts[vehstate::K_DOORS_OPEN], 0);
        assert!(cp.parts_settled);
        assert_eq!(
            h.logs,
            vec![format!(
                "veh state: vehicle 9 applied (1 calls): {} (doors left: someone gets in or out) (made so)",
                VehSync::parts_text(&st)
            )]
        );

        let mut h = Mock::new();
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            busy_until: 5000,
            ..Copy::default()
        };
        let mut st = State::default();
        st.parts[vehstate::K_DOORS_OPEN] = 1;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert!(h.door_open_calls.is_empty());
        assert!(h.fixed_calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn repair_and_break_repairs_body_and_doors() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut have = State::default().parts;
        have[vehstate::K_WINDOWS] = 1;
        have[vehstate::K_BODY] = 200;
        h.parts_ask.insert(v, have);
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let mut st = State::default();
        st.parts[vehstate::K_DOORS_OPEN] = 1;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert_eq!(h.fixed_calls, vec![v]);
        assert!(h.body_health_calls.is_empty());
        assert_eq!(h.door_open_calls, vec![(v, 0)]);
        assert_eq!(cp.have.parts, st.parts);
        assert_eq!(cp.told_windows, 0);
        assert_eq!(h.tuning_invalidated, vec![(9, 2000)]);
        assert_eq!(h.deform_invalidated, vec![(9, 2000)]);
        assert_eq!(
            h.logs,
            vec![format!(
                "veh state: vehicle 9 applied (2 calls): {} (made so)",
                VehSync::parts_text(&st)
            )]
        );
    }

    #[test]
    fn repair_and_break_told_masks_merge_and_clear() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut have = State::default().parts;
        have[vehstate::K_WINDOWS] = 1;
        h.parts_ask.insert(v, have);
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            told_windows: 1,
            told_tyres: 2,
            ..Copy::default()
        };
        let mut st = State::default();
        st.parts[vehstate::K_WINDOWS] = 1;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert_eq!(cp.told_windows, 0);
        assert_eq!(cp.told_tyres, 2);
        assert_eq!(cp.have.parts[vehstate::K_WINDOWS], 1);
        assert!(h.fixed_calls.is_empty());
        assert!(h.remove_window_calls.is_empty());

        let mut h = Mock::new();
        let v = 0xAA;
        h.parts_ask.insert(v, have);
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            told_windows: 1,
            told_tyres: 2,
            ..Copy::default()
        };
        let st = State::default();
        c.repair_and_break(&mut h, 9, &mut cp, &st, 2000);
        assert_eq!(cp.told_windows, 0);
        assert_eq!(cp.told_tyres, 0);
        assert_eq!(h.fixed_calls, vec![v]);
        assert_eq!(h.tuning_invalidated, vec![(9, 2000)]);
        assert_eq!(h.deform_invalidated, vec![(9, 2000)]);
    }

    #[test]
    fn repair_and_break_smash_check_removes_windows_and_marks_model() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.models.insert(v, 0xABC);
        h.windows_intact_map.insert(v, 0b11);
        let mut c = VehSync::new();
        let mut cp = Copy {
            v,
            since: 0,
            have_read: true,
            parts_settled: true,
            smash_check: 0b11,
            smash_check_at: 0,
            ..Copy::default()
        };
        let mut st = State::default();
        c.repair_and_break(&mut h, 9, &mut cp, &st, 6000);
        assert_eq!(h.remove_window_calls, vec![(v, 0), (v, 1)]);
        assert!(c.no_smash.contains(&0xABC));
        assert_eq!(cp.smash_check, 0);
        assert_eq!(
            h.logs,
            vec![
                "veh state: vehicle 9: windows 0x03 did not smash: removed (model 0x0000000000000ABC: removed at once from now)"
                    .to_string()
            ]
        );
        assert_eq!(h.smash_calls.len(), 0);

        cp.have.parts[vehstate::K_WINDOWS] = 0;
        st.parts[vehstate::K_WINDOWS] = 0b11;
        cp.smash_check = 0;
        h.remove_window_calls.clear();
        h.fixed_calls.clear();
        c.repair_and_break(&mut h, 9, &mut cp, &st, 7000);
        assert!(h.smash_calls.is_empty());
        assert_eq!(h.remove_window_calls, vec![(v, 0), (v, 1)]);
        assert_eq!(cp.smash_check, 0);
        assert_eq!(cp.have.parts[vehstate::K_WINDOWS], 0b11);
    }

    #[test]
    fn repair_and_break_uses_model_list_to_skip_smash() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        c.no_smash.insert(0xABC);
        h.models.insert(v, 0xABC);
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        h.parts_ask.insert(v, State::default().parts);
        let mut st = State::default();
        st.parts[vehstate::K_WINDOWS] = 1;
        c.repair_and_break(&mut h, 9, &mut cp, &st, 6000);
        assert!(h.smash_calls.is_empty());
        assert_eq!(h.remove_window_calls, vec![(v, 0)]);
    }

    #[test]
    fn light_up_puts_lights_and_tracks_holds() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.set_lights(v, true, false);
        let mut c = VehSync::new();
        c.lights = 1;
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS | vehstate::K_HIGH_BEAMS;
        c.light_up(&mut h, 9, &mut cp, flags, 1499);
        assert!(h.put_lights_calls.is_empty());
        c.light_up(&mut h, 9, &mut cp, flags, 2000);
        assert_eq!(h.put_lights_calls, vec![(v, true, true, false, true)]);
        assert_eq!(cp.lights_want, flags & (vehstate::K_LIGHTS | vehstate::K_HIGH_BEAMS));
        assert_eq!(cp.lights_tries, 1);
        assert_eq!(cp.lights_at, 2000);
        assert_eq!(cp.lights_said_at, 2000);
        assert!(cp.high_held);
        assert_eq!(cp.high_again, 0);
        assert_eq!(
            h.logs,
            vec!["veh lights: vehicle 9 had lights 1 high 0: putting 1 1 (try 1)".to_string()]
        );
        c.light_up(&mut h, 9, &mut cp, flags, 2500);
        assert_eq!(h.put_lights_calls.len(), 1);
        c.light_up(&mut h, 9, &mut cp, flags, 3000);
        assert_eq!(h.put_lights_calls.len(), 1);
        assert_eq!(cp.lights_tries, 1);
        assert!(cp.high_held);
        h.set_lights(v, true, false);
        c.light_up(&mut h, 9, &mut cp, flags, 4000);
        assert_eq!(h.put_lights_calls.len(), 2);
        assert_eq!(cp.lights_tries, 2);
        assert!(cp.high_held);
        assert_eq!(
            h.logs[1],
            "veh lights: vehicle 9 had lights 1 high 0: putting 1 1 (try 2)"
        );
    }

    #[test]
    fn light_up_gives_up_after_four_tries() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.set_lights(v, false, false);
        let mut c = VehSync::new();
        c.lights = 1;
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS;
        for now in [2000u64, 3000, 4000] {
            c.light_up(&mut h, 9, &mut cp, flags, now);
            h.set_lights(v, false, false);
        }
        assert_eq!(h.put_lights_calls.len(), 3);
        assert_eq!(cp.lights_tries, 3);
        c.light_up(&mut h, 9, &mut cp, flags, 5000);
        assert_eq!(h.put_lights_calls.len(), 3);
        assert_eq!(cp.lights_tries, 4);
        assert_eq!(
            h.logs[3],
            "veh lights: vehicle 9 keeps lights 0 high 0 against its driver's 1 0: left as it is"
        );
        assert_eq!(h.logs.len(), 4);
        c.light_up(&mut h, 9, &mut cp, flags, 6000);
        assert_eq!(h.put_lights_calls.len(), 3);
        assert_eq!(h.logs.len(), 4);
    }

    #[test]
    fn light_up_faults_and_high_beam_switch_off_log() {
        let mut h = Mock::new();
        let v = 0xAA;
        let mut c = VehSync::new();
        c.lights = 1;
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        let flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS;
        c.light_up(&mut h, 9, &mut cp, flags, 2000);
        assert!(h.put_lights_calls.is_empty());

        let mut h = Mock::new();
        h.add_car(v, 7, 0, 0);
        h.set_lights(v, false, false);
        let mut c = VehSync::new();
        c.lights = 1;
        let mut cp = Copy {
            v,
            since: 0,
            lights_want: vehstate::K_LIGHTS | vehstate::K_HIGH_BEAMS,
            high_held: true,
            high_again: 2,
            ..Copy::default()
        };
        c.light_up(&mut h, 9, &mut cp, flags, 2000);
        assert!(!cp.high_held);
        assert_eq!(
            h.logs[0],
            "veh lights: vehicle 9 high beams off again (put back on 2 times meanwhile)"
        );
        assert_eq!(
            h.logs[1],
            "veh lights: vehicle 9 had lights 0 high 0: putting 1 0 (try 1)"
        );
        assert_eq!(h.put_lights_calls, vec![(v, true, false, true, false)]);

        let mut h = Mock::new();
        h.add_car(v, 7, 0, 0);
        let mut c = VehSync::new();
        c.lights = 1;
        let mut cp = Copy {
            v,
            since: 0,
            ..Copy::default()
        };
        h.fail.insert("put_lights".to_string());
        c.light_up(&mut h, 9, &mut cp, flags, 2000);
        assert_eq!(c.lights, 0);
        assert_eq!(
            h.logs,
            vec![
                "veh lights: off: SET_VEHICLE_LIGHTS or SET_VEHICLE_FULLBEAM failed (guarded)"
                    .to_string()
            ]
        );
    }

    #[test]
    fn keep_high_beams_puts_them_back_and_drops_dead_copies() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.exists.insert(v);
        h.set_lights(v, true, false);
        let mut c = VehSync::new();
        c.lights = 1;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                high_held: true,
                ..Copy::default()
            },
        );
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.keep_high_beams(&mut h);
        assert_eq!(h.put_lights_calls, vec![(v, true, true, false, true)]);
        assert_eq!(c.copies[&9].high_again, 1);
        assert!(c.copies[&9].high_held);
        h.set_lights(v, true, false);
        c.keep_high_beams(&mut h);
        assert_eq!(h.put_lights_calls.len(), 2);
        assert_eq!(c.copies[&9].high_again, 2);
        assert!(c.copies[&9].high_held);

        h.remotes.get_mut(&9).unwrap().spawned = false;
        c.keep_high_beams(&mut h);
        assert!(!c.copies[&9].high_held);
        assert_eq!(h.put_lights_calls.len(), 2);

        c.copies.get_mut(&9).unwrap().high_held = true;
        h.remotes.get_mut(&9).unwrap().spawned = true;
        h.remotes.get_mut(&9).unwrap().ped = 0xBB;
        c.keep_high_beams(&mut h);
        assert!(!c.copies[&9].high_held);

        c.copies.get_mut(&9).unwrap().high_held = true;
        h.remotes.get_mut(&9).unwrap().ped = v;
        h.remotes.clear();
        c.keep_high_beams(&mut h);
        assert!(!c.copies[&9].high_held);

        c.copies.get_mut(&9).unwrap().high_held = true;
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        h.set_lights(v, true, false);
        h.fail.insert("put_lights".to_string());
        c.keep_high_beams(&mut h);
        assert!(!c.copies[&9].high_held);

        h.fail.clear();
        c.copies.get_mut(&9).unwrap().high_held = true;
        h.lights_ask.insert(7, LightsAsk::Fault);
        c.keep_high_beams(&mut h);
        assert_eq!(c.lights, 0);
        assert!(c.copies[&9].high_held);
        assert_eq!(
            h.logs.last().unwrap(),
            "veh lights: off: reading them failed (guarded)"
        );

        let mut h = Mock::new();
        let mut c = VehSync::new();
        c.lights = 0;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                high_held: true,
                ..Copy::default()
            },
        );
        c.keep_high_beams(&mut h);
        assert!(h.put_lights_calls.is_empty());
        assert!(c.copies[&9].high_held);
    }

    #[test]
    fn copies_applies_state_and_cleans_up_lost_copies() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.set_lights(v, true, false);
        let mut c = VehSync::new();
        let mut st = State::default();
        st.parts[vehstate::K_WINDOWS] = 1;
        st.flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS | vehstate::K_SIREN | vehstate::K_BURNOUT;
        st.flags2 = vehstate::K_HORN | vehstate::K_BODY_KNOWN;
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.copies(&mut h, 0x10, 2000);
        assert_eq!(c.copies.len(), 1);
        let cp = &c.copies[&9];
        assert_eq!(cp.v, v);
        assert_eq!(cp.since, 2000);
        assert!(!cp.have_read);
        assert_eq!(cp.busy_until, 0);
        assert!(h.logs.is_empty());

        c.copies(&mut h, 0x10, 7000);
        let cp = &c.copies[&9];
        assert!(cp.have_read);
        assert!(cp.parts_settled);
        assert_eq!(cp.have.parts, st.parts);
        assert_eq!(cp.smash_check, 1);
        assert_eq!(cp.smash_check_at, 8000);
        assert!(cp.burnout);
        assert!(cp.horn);
        assert_eq!(cp.siren_at, 7000);
        assert_eq!(cp.said_at, 7000);
        assert_eq!(h.smash_calls, vec![(v, 0)]);
        assert_eq!(h.put_burnout_calls, vec![(v, true)]);
        assert_eq!(h.horn_for_calls, vec![(v, -1)]);
        assert_eq!(h.muted_calls, vec![(v, true)]);
        assert_eq!(h.siren_mode_calls, vec![(v, true)]);
        assert_eq!(c.polish_applied, 2);
        assert_eq!(c.siren_lines, 1);
        assert_eq!(
            h.logs,
            vec![
                format!(
                    "veh state: vehicle 9 applied (1 calls): {} (made so)",
                    VehSync::parts_text(&st)
                ),
                "veh state: vehicle 9 burnout on".to_string(),
                "veh polish: copy of vehicle 9: siren on, lights alone (it had it off)".to_string(),
            ]
        );

        h.remotes.clear();
        c.copies(&mut h, 0x10, 8000);
        assert!(!c.copies[&9].burnout);
        assert!(!c.copies[&9].horn);
        assert_eq!(h.put_burnout_calls, vec![(v, true), (v, false)]);
        assert_eq!(h.stop_horn_calls, vec![v]);
        assert_eq!(h.logs.len(), 4);
        assert_eq!(
            h.logs[3],
            "veh state: vehicle 9 burnout off (no longer a copy)"
        );

        c.copies.get_mut(&9).unwrap().locked = true;
        c.copies(&mut h, 0x10, 9000);
        assert!(!c.copies[&9].locked);
        assert_eq!(h.doors_locked_calls, vec![(v, 1)]);
        assert_eq!(
            h.logs[4],
            "veh polish: vehicle 9 is no longer a copy: unlocked (it was locked as its last driver's)"
        );

        h.logs.clear();
        c.polish_log_at = 1000;
        c.polish_applied = 2;
        c.polish_errors = 1;
        c.copies(&mut h, 0x10, 61000);
        assert_eq!(c.polish_log_at, 61000);
        assert_eq!(h.logs, vec!["veh polish: applied 2, err 1".to_string()]);
        c.copies(&mut h, 0x10, 62000);
        assert_eq!(h.logs.len(), 1);
        c.copies(&mut h, 0x10, 121000);
        assert_eq!(h.logs.len(), 2);
    }

    #[test]
    fn copies_filters_remotes_and_skips_full_equipment() {
        let mut h = Mock::new();
        let v = 0xAA;
        let v2 = 0xBB;
        h.exists.insert(v);
        h.remotes.insert(
            10,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        h.remotes.insert(
            11,
            Remote {
                kind: crate::syncreport::K_ENTITY_PLAYER,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        h.remotes.insert(
            0xFF00,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        h.remotes.insert(
            12,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: false,
                ped: v,
                ..Remote::default()
            },
        );
        h.remotes.insert(
            13,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v2,
                ..Remote::default()
            },
        );
        let mut c = VehSync::new();
        c.copies(&mut h, 0x10, 2000);
        assert_eq!(c.copies.keys().copied().collect::<Vec<_>>(), vec![10]);
        assert_eq!(c.copies[&10].since, 2000);

        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0x20000, 0);
        h.exists.insert(v);
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        let mut c = VehSync::new();
        c.look = 0;
        c.paint = 1;
        c.lights = 0;
        c.polish_broken = true;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        let mut st = State::default();
        st.flags = vehstate::K_SIREN;
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.tuning_equipped.insert(9);
        c.copies(&mut h, 0x10, 5000);
        assert!(h.fit_calls.is_empty());
        assert!(!c.copies[&9].siren_parts);
        assert_eq!(c.copies[&9].have.parts, State::default().parts);
        assert!(c.copies[&9].parts_settled);

        h.tuning_equipped.clear();
        c.copies(&mut h, 0x10, 6000);
        assert_eq!(
            h.fit_calls,
            K_SIREN_PARTS.iter().map(|p| (v, *p)).collect::<Vec<_>>()
        );
        assert!(c.copies[&9].siren_parts);
        c.copies(&mut h, 0x10, 7000);
        assert_eq!(h.fit_calls.len(), 4);

        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.set_lights(v, false, false);
        h.exists.insert(v);
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        let mut c = VehSync::new();
        c.lights = 1;
        c.polish_broken = true;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        let mut st = State::default();
        st.flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS;
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.tuning_blocked.insert(9);
        c.copies(&mut h, 0x10, 8000);
        assert_eq!(h.put_lights_calls.len(), 1);
        assert_eq!(c.copies[&9].lights_tries, 1);
        assert!(!c.copies[&9].have_read);

        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.exists.insert(v);
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        let mut c = VehSync::new();
        c.lights = 0;
        c.paint = 0;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        let mut st = State::default();
        st.flags2 = vehstate::K_BODY_KNOWN;
        st.dirt = 9;
        st.flags3 = vehstate::K_ROOF_DOWN;
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.tuning_blocked.insert(9);
        c.copies(&mut h, 0x10, 8000);
        assert!(h.set_dirt_calls.is_empty());
        assert!(h.roof_move_calls.is_empty());
        assert!(h.start_fire_calls.is_empty());
        assert!(!c.copies[&9].have_read);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn copies_blows_up_wrecked_copies_loud_and_quiet() {
        let mut h = Mock::new();
        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.exists.insert(v);
        h.coords.insert(v, [10.0, 20.0, 30.0]);
        let mut st = State::default();
        st.flags2 = vehstate::K_WRECKED;
        let mut c = VehSync::new();
        c.look = 0;
        c.paint = 0;
        c.lights = 0;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 4000,
                ..Copy::default()
            },
        );
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.copies(&mut h, 0x10, 5800);
        assert!(c.copies[&9].wrecked);
        assert_eq!(h.explode_calls, vec![(v, true)]);
        assert_eq!(h.boom_calls, vec![(10.0, 20.0, 30.0, 5800)]);
        assert_eq!(
            h.logs,
            vec![
                "veh state: vehicle 9 blew up in its driver's game: blown up here (quietly: a wreck when made)"
                    .to_string()
            ]
        );
        assert!(!c.copies[&9].have_read);
        c.copies(&mut h, 0x10, 7000);
        assert_eq!(h.explode_calls.len(), 1);
        assert!(h.smash_calls.is_empty());

        let mut h = Mock::new();
        h.add_car(v, 7, 0, 0);
        h.exists.insert(v);
        h.coords.insert(v, [1.0, 2.0, 3.0]);
        let mut c = VehSync::new();
        c.look = 0;
        c.paint = 0;
        c.lights = 0;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.copies(&mut h, 0x10, 6000);
        assert_eq!(h.explode_calls, vec![(v, false)]);
        assert_eq!(h.boom_calls, vec![(1.0, 2.0, 3.0, 6000)]);
        assert_eq!(
            h.logs,
            vec!["veh state: vehicle 9 blew up in its driver's game: blown up here".to_string()]
        );

        let mut h = Mock::new();
        h.add_car(v, 7, 0, 0);
        h.exists.insert(v);
        h.fail.insert("explode_vehicle".to_string());
        let mut c = VehSync::new();
        c.look = 0;
        c.paint = 0;
        c.lights = 0;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.copies(&mut h, 0x10, 6000);
        assert!(c.wreck_broken);
        assert!(c.copies[&9].wrecked);
        assert_eq!(
            h.logs,
            vec!["veh state: wrecks off: EXPLODE_VEHICLE failed (guarded)".to_string()]
        );
        assert!(!c.copies[&9].have_read);

        let mut h = Mock::new();
        h.add_car(v, 7, 0, 0);
        h.exists.insert(v);
        let mut c = VehSync::new();
        c.look = 0;
        c.paint = 0;
        c.lights = 0;
        c.cfg.veh_wreck = false;
        c.polish_broken = true;
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        c.known.insert(
            9,
            Known {
                st,
                version: 1,
                any: true,
                ..Known::default()
            },
        );
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.copies(&mut h, 0x10, 6000);
        assert!(h.explode_calls.is_empty());
        assert!(!c.copies[&9].wrecked);
        assert!(c.copies[&9].have_read);
    }

    #[test]
    fn ours_reads_sends_and_repeats_damaged_state() {
        let mut h = Mock::new();
        let me = 0x10;
        let v = 0xAA;
        h.now = 2000;
        h.add_car(v, 7, 0x20000, 0x1234);
        h.set_lights(v, true, false);
        h.exists.insert(v);
        h.coords.insert(me, [0.0, 0.0, 0.0]);
        h.coords.insert(v, [5.0, 0.0, 0.0]);
        let mut parts = State::default().parts;
        parts[vehstate::K_BODY] = 200;
        parts[vehstate::K_ENGINE] = 150;
        h.parts_ask.insert(v, parts);
        h.my.push(MyVehicle {
            net: 9,
            veh: v,
            handed: false,
        });
        let mut c = VehSync::new();
        c.look = 1;
        c.paint = 0;
        c.lights = 1;
        c.ours(&mut h, me, 2000);
        let mut expected = State::default();
        expected.parts = parts;
        expected.preset = 0x1234;
        expected.flags = vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS;
        expected.flags2 = vehstate::K_BODY_KNOWN;
        let text = VehSync::parts_text(&expected);
        assert_eq!(
            h.logs,
            vec![
                format!(
                    "veh state: ours (vehicle 9) first reading: {}, preset 0x00001234",
                    text
                ),
                "veh look: ours (vehicle 9) preset 0x00001234 sent".to_string(),
                format!("veh state: ours (vehicle 9) sent: {}", text),
            ]
        );
        assert_eq!(h.items.len(), 1);
        let it = &h.items[0];
        assert_eq!(it.kind, ITEM_NODE);
        assert_eq!(it.net, 9);
        assert_eq!(it.node, vehstate::NODE_VEHSTATE);
        assert_eq!(it.version, 1);
        assert_eq!(it.data, vehstate::data(&expected));
        let k = &c.known[&9];
        assert!(k.any);
        assert_eq!(k.version, 1);
        assert_eq!(k.sent_at, 2000);
        assert_eq!(k.said_at, 2000);
        assert_eq!(k.read, v);
        assert_eq!(k.st, expected);

        h.now = 2100;
        c.ours(&mut h, me, 2100);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.logs.len(), 3);

        h.now = 17000;
        c.ours(&mut h, me, 17000);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[1].version, 2);
        assert_eq!(h.items[1].data, vehstate::data(&expected));
        assert_eq!(h.logs.len(), 3);
        assert_eq!(c.known[&9].sent_at, 17000);

        let mut parts100 = parts;
        parts100[vehstate::K_BODY] = 100;
        h.parts_ask.insert(v, parts100);
        h.now = 18000;
        c.ours(&mut h, me, 18000);
        let mut expected100 = expected;
        expected100.parts = parts100;
        assert_eq!(h.logs.len(), 4);
        assert_eq!(
            h.logs[3],
            format!(
                "veh state: ours (vehicle 9) sent: {}",
                VehSync::parts_text(&expected100)
            )
        );
        assert_eq!(h.items.len(), 3);
        assert_eq!(h.items[2].version, 3);
        assert_eq!(h.items[2].data, vehstate::data(&expected100));
        assert_eq!(c.known[&9].said_at, 18000);

        h.coords.insert(v, [40.0, 0.0, 0.0]);
        h.now = 19000;
        c.ours(&mut h, me, 19000);
        assert_eq!(h.items.len(), 3);
        assert_eq!(h.logs.len(), 4);

        c.known.get_mut(&9).unwrap().hit_at = 17500;
        let mut parts60 = parts;
        parts60[vehstate::K_BODY] = 60;
        h.parts_ask.insert(v, parts60);
        c.ours(&mut h, me, 19000);
        let mut expected60 = expected;
        expected60.parts = parts60;
        assert_eq!(h.items.len(), 4);
        assert_eq!(h.items[3].version, 4);
        assert_eq!(h.items[3].data, vehstate::data(&expected60));
        assert_eq!(c.known[&9].st.parts[vehstate::K_BODY], 60);
        assert_eq!(h.logs.len(), 5);
        assert_eq!(
            h.logs[4],
            format!(
                "veh state: ours (vehicle 9) sent: {}",
                VehSync::parts_text(&expected60)
            )
        );

        c.known.get_mut(&9).unwrap().hit_at = 0;
        h.coords.insert(v, [100.0, 0.0, 0.0]);
        h.ped_in_vehicle_map.insert((me, v));
        h.parts_ask.insert(v, parts100);
        h.now = 20000;
        c.ours(&mut h, me, 20000);
        let mut expected_in = expected100;
        expected_in.flags2 |= vehstate::K_ENGINE_ON;
        assert_eq!(h.items.len(), 5);
        assert_eq!(h.items[4].version, 5);
        assert_eq!(h.items[4].data, vehstate::data(&expected_in));
        let got = vehstate::read(&h.items[4].data).unwrap();
        assert_eq!(got.flags2, vehstate::K_BODY_KNOWN | vehstate::K_ENGINE_ON);
    }

    #[test]
    fn ours_keeps_state_while_restoring_and_skips_unknown() {
        let mut h = Mock::new();
        let me = 0x10;
        let v = 0xAA;
        h.now = 2000;
        h.add_car(v, 7, 0x20000, 0x7777);
        h.set_lights(v, true, false);
        h.exists.insert(v);
        h.coords.insert(me, [0.0; 3]);
        h.coords.insert(v, [1.0, 0.0, 0.0]);
        h.my.push(MyVehicle {
            net: 9,
            veh: v,
            handed: false,
        });
        let mut prev = State::default();
        prev.parts[vehstate::K_WINDOWS] = 1;
        prev.parts[vehstate::K_BODY] = 100;
        prev.parts[vehstate::K_ENGINE] = 150;
        prev.preset = 0x1111;
        prev.flags2 = vehstate::K_WRECKED | vehstate::K_BODY_KNOWN;
        prev.dirt = 7;
        prev.flags3 = vehstate::K_ROOF_DOWN;
        let mut c = VehSync::new();
        c.look = 1;
        c.paint = 1;
        c.lights = 1;
        c.known.insert(
            9,
            Known {
                st: prev,
                version: 5,
                any: true,
                read: v,
                sent_at: 1000,
                ..Known::default()
            },
        );
        h.deform_restoring.insert(9);
        c.ours(&mut h, me, 2000);
        assert!(h.fit_calls.is_empty());
        assert_eq!(h.items.len(), 1);
        let it = &h.items[0];
        assert_eq!(it.version, 6);
        let got = vehstate::read(&it.data).unwrap();
        assert_eq!(got.parts, prev.parts);
        assert_eq!(got.preset, 0x1111);
        assert_eq!(got.flags, vehstate::K_LIGHTS_KNOWN | vehstate::K_LIGHTS);
        assert_eq!(got.flags2, vehstate::K_WRECKED | vehstate::K_BODY_KNOWN);
        assert_eq!(got.dirt, 7);
        assert_eq!(got.flags3, vehstate::K_ROOF_DOWN);
        assert_eq!(
            h.logs,
            vec![
                "veh state: ours (vehicle 9) sent: doors open 0x00 broken 0x00, tyres 0x00, windows gone 0x01, body 100 engine 150, lights on"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.now = 2000;
        h.add_car(v, 7, 0x20000, 0x7777);
        h.exists.insert(v);
        h.coords.insert(v, [1.0, 0.0, 0.0]);
        h.my.push(MyVehicle {
            net: 9,
            veh: v,
            handed: false,
        });
        let mut c = VehSync::new();
        c.look = 1;
        c.paint = 1;
        c.lights = 1;
        h.deform_restoring.insert(9);
        c.ours(&mut h, me, 2000);
        assert!(c.known.contains_key(&9));
        assert!(!c.known[&9].any);
        assert!(h.items.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn ours_finishes_preset_on_handed_copy_and_keeps_its_preset() {
        let mut h = Mock::new();
        let me = 0x10;
        let v = 0xAA;
        h.now = 2000;
        h.add_car(v, 7, 0x20000, 0x0000);
        h.exists.insert(v);
        h.coords.insert(me, [0.0; 3]);
        h.coords.insert(v, [1.0, 0.0, 0.0]);
        h.my.push(MyVehicle {
            net: 9,
            veh: v,
            handed: true,
        });
        let mut prev = State::default();
        prev.preset = 0x1234;
        let mut c = VehSync::new();
        c.look = 1;
        c.paint = 0;
        c.lights = 0;
        c.known.insert(
            9,
            Known {
                st: prev,
                version: 2,
                any: true,
                read: v,
                ..Known::default()
            },
        );
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        h.tuning_blocked.insert(9);
        c.ours(&mut h, me, 2000);
        assert_eq!(h.preset_calls, vec![(v, 0x1234)]);
        assert_eq!(
            h.logs,
            vec!["veh look: vehicle 9 has preset 0x00000000: applying 0x00001234 (try 1)".to_string()]
        );
        let cp = &c.copies[&9];
        assert_eq!(cp.preset, 0x1234);
        assert_eq!(cp.tries, 1);
        assert!(!cp.have_read);
        assert_eq!(cp.parts_after, 2500);
        assert_eq!(cp.paint_at, 2000);
        assert_eq!(c.known[&9].st.preset, 0x1234);
        assert!(h.items.is_empty());

        h.tuning_blocked.clear();
        c.known.get_mut(&9).unwrap().sent_at = 0;
        c.known.get_mut(&9).unwrap().said_at = 0;
        c.ours(&mut h, me, 3000);
        assert_eq!(c.known[&9].st.preset, 0x1234);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "veh state: ours (vehicle 9) sent: doors open 0x00 broken 0x00, tyres 0x00, windows gone 0x00, body 250 engine 250, lights not read"
        );
    }

    #[test]
    fn step_gates_and_keeps_high_beams_before_cadence() {
        let mut h = Mock::new();
        let me = 0x10;
        let mut c = VehSync::new();
        h.ped_valid = false;
        c.step(&mut h, me, 1000);
        assert!(h.logs.is_empty());
        assert_eq!(c.last_step, 0);

        let mut h = Mock::new();
        let mut c = VehSync::new();
        c.cfg.veh_state = false;
        c.step(&mut h, me, 1000);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(c.last_step, 0);

        let mut h = Mock::new();
        h.id = -1;
        let mut c = VehSync::new();
        c.step(&mut h, me, 1000);
        assert!(h.logs.is_empty());
        assert_eq!(c.on_state, -1);

        let mut h = Mock::new();
        let mut c = VehSync::new();
        c.cfg.veh_look = false;
        c.cfg.veh_lights = false;
        c.step(&mut h, me, 1000);
        assert_eq!(c.on_state, 1);
        assert_eq!(c.last_step, 1000);
        assert_eq!(h.logs.len(), 4);

        let v = 0xAA;
        h.add_car(v, 7, 0, 0);
        h.set_lights(v, true, false);
        h.exists.insert(v);
        h.remotes.insert(
            9,
            Remote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: v,
                ..Remote::default()
            },
        );
        c.copies.insert(
            9,
            Copy {
                v,
                since: 0,
                ..Copy::default()
            },
        );
        c.copies.get_mut(&9).unwrap().high_held = true;
        c.lights = 1;
        c.last_step = 1000;
        c.step(&mut h, me, 1100);
        assert_eq!(c.last_step, 1000);
        assert_eq!(h.put_lights_calls, vec![(v, true, true, false, true)]);
        assert_eq!(c.copies[&9].high_again, 1);
        c.step(&mut h, me, 1250);
        assert_eq!(c.last_step, 1250);
        assert_eq!(h.put_lights_calls.len(), 1);
        assert!(c.copies[&9].high_held);
    }
}
