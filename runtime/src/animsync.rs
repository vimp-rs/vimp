use std::collections::BTreeSet;

use crate::anim;
use crate::arm;
use crate::crouch;
use crate::emote;
use crate::follow;
use crate::outfit_metaped::GameFn;
use crate::ridesync::{F_CLIMB, F_DUCK, F_JUMP, F_SWIM, F_VEHICLE, GAIT_MASK};
use crate::syncrates;
use crate::wire::{Pose, ENTITY_PED, ENTITY_PLAYER, ENTITY_VEHICLE};

pub type Ped = u64;
pub type Entity = u64;
pub type Vehicle = u64;

pub const K_PED_PARTS: [GameFn; 6] = [
    GameFn {
        rva: 0x4DA10F0,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        what: "tasks",
    },
    GameFn {
        rva: 0x4E59150,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        what: "clear tasks",
    },
    GameFn {
        rva: 0x4E371C0,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x34, 0x81, 0xE1],
        what: "give task",
    },
    GameFn {
        rva: 0x4EF6280,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        what: "give task 2",
    },
    GameFn {
        rva: 0x4F03110,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x23, 0x81, 0xE1],
        what: "damage",
    },
    GameFn {
        rva: 0x50A16E0,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x34, 0x81, 0xE1],
        what: "clothes",
    },
];
pub const K_PED_ORDER_PARTS: i32 = 4;

pub const K_MELEE_TASK_FN: GameFn = GameFn {
    rva: 0x52F0240,
    head: [0xBA, 0x8B, 0x00, 0x00, 0x00, 0xE9, 0xF6, 0xE7, 0xC4, 0xFF, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC],
    what: "melee task finder",
};

pub const K_CAR_FNS: [GameFn; 7] = [
    GameFn {
        rva: 0x4B40,
        head: [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48],
        what: "script lock",
    },
    GameFn {
        rva: 0x4D9DAB0,
        head: [0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF],
        what: "script unlock",
    },
    GameFn {
        rva: 0xD35050,
        head: [0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x76, 0x22, 0x70, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48],
        what: "vehicle from reference",
    },
    GameFn {
        rva: 0x4EC2D10,
        head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A, 0x81, 0xE1],
        what: "controls store",
    },
    GameFn {
        rva: 0x54943E0,
        head: [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x89, 0xCF, 0x8B, 0x49, 0x1C, 0x48, 0xBE, 0x00],
        what: "read steering",
    },
    GameFn {
        rva: 0x4EC2DA0,
        head: [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xD6, 0x4C, 0x89, 0xC2, 0x4C],
        what: "read control",
    },
    GameFn {
        rva: 0x5299A50,
        head: [0x48, 0x83, 0xEC, 0x38, 0x8B, 0x44, 0x24, 0x60, 0x4D, 0x8B, 0x10, 0x4C, 0x8D, 0x44, 0x24, 0x30],
        what: "write control",
    },
];

pub const K_SCRIPT_LOCK_RVA: u32 = 0xAAD44E0;
pub const K_KEY_STEER: u64 = 0x74D5E091u64 << 32;
pub const K_KEY_THROTTLE: u64 = 0xEA0151DCu64 << 32;
pub const K_KEY_BRAKE: u64 = 0x0E83633Cu64 << 32;
pub const K_KEY_HANDBRAKE: u64 = 0x281E61A5u64 << 32;

pub const K_COVER_TASK: i32 = 0x19D;
pub const K_DIVE_IDLE: u32 = 0x4848CDED;
pub const K_DIVE_SWIM: u32 = 0x916E828C;
pub const K_TREAD_WATER: u32 = 0xD1BF11C7;
pub const K_CROUCH_IDLE: u32 = 0x43FB099E;
pub const K_CROUCH_WALK: u32 = 0x08C31A98;
pub const K_STEALTH_IDLE: u32 = 0x422D7A25;
pub const K_STEALTH_WALK: u32 = 0x042AB6A2;
pub const K_MELEE_TASK_VT: u32 = 0x66605F0;
pub const K_MELEE_WAITS_CLIP: u32 = 2;
pub const K_PUT_PED_INTO_MELEE: u64 = 0x789001C6E3932EB5;
pub const K_IS_PED_PERFORMING_MELEE_ACTION: u64 = 0x0667F0282335E6E2;
pub const K_CIV_GROUP: u32 = 0xE884F9B9;
pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_SET_ENTITY_NO_COLLISION_ENTITY: u64 = 0x7DDC3C721FC840F9;
pub const K_IS_ENTITY_IN_AIR: u64 = 0xB68DFF497791C813;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub ped_guard: bool,
    pub enter_anim: bool,
    pub enter_no_jack: bool,
    pub leave_flags: i32,
    pub jump_vz: f32,
    pub jump_vz_air: f32,
    pub ladder_sync: bool,
    pub duck_sync: bool,
    pub climb_sync: bool,
    pub climb_follow: i32,
    pub car_controls_send: bool,
    pub jack_guard: bool,
    pub jack_sync: bool,
    pub melee_npc: bool,
    pub melee_at_us: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ped_guard: true,
            enter_anim: true,
            enter_no_jack: true,
            leave_flags: 1,
            jump_vz: 2.5,
            jump_vz_air: 1.2,
            ladder_sync: true,
            duck_sync: false,
            climb_sync: false,
            climb_follow: 2,
            car_controls_send: true,
            jack_guard: true,
            jack_sync: true,
            melee_npc: true,
            melee_at_us: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Remote {
    pub name: String,
    pub ped: Ped,
    pub kind: u8,
    pub spawned: bool,
    pub dead: bool,
    pub weapon: u64,
    pub veh_net: u16,
    pub seat: i8,
    pub last_seat_try: u64,
    pub leaving: u64,
    pub motion: anim::MotionNode,
    pub have_motion: bool,
    pub motion_at: u64,
    pub motion_shown: anim::MotionNode,
    pub have_motion_shown: bool,
    pub board: anim::BoardState,
    pub guard_blocked: bool,
    pub guard_blocks: i32,
    pub follow: follow::State,
    pub stance: u8,
    pub stance_at: u64,
    pub fall_since: u64,
    pub duck_renew: u64,
    pub dive_state: u32,
    pub dive_at: u64,
    pub dive_check_at: u64,
    pub ladder_took: i8,
    pub chute: u8,
    pub scenario: u32,
    pub climb_took: i8,
    pub climb_given: bool,
    pub cover_took: i8,
    pub cover_put_at: u64,
    pub duck_head_before: f32,
    pub duck_check_at: u64,
    pub crouch_state: u32,
    pub crouch_bone: i32,
    pub crouch_way: i32,
    pub crouch_checked: bool,
    pub crouch_task: i32,
    pub crouch_task_on: bool,
    pub crouch_task_check_at: u64,
    pub crouch_task_check_until: u64,
    pub crouch_verify: crouch::Verify,
    pub crouch_check_until: u64,
    pub crouch_at: u64,
    pub crouch_check_at: u64,
    pub crouch_head_before: f32,
    pub prev_motion: u8,
    pub melee: anim::Melee,
    pub melee_faced_said: bool,
    pub melee_on: bool,
    pub melee_at: u64,
    pub melee_tasked: u64,
    pub reacts_at: u64,
    pub struck: bool,
    pub move_misses: i32,
    pub frozen: bool,
    pub frozen_at: u64,
    pub melee_hold_until: u64,
    pub melee_leashed: bool,
    pub melee_leashes: u32,
    pub melee_since: u64,
    pub moves_heard: bool,
    pub move_want: u32,
    pub move_clips: u32,
    pub move_at: u64,
    pub move_ask_at: u64,
    pub move_asks: i32,
    pub strike_move: u32,
    pub strike_at: u64,
    pub move_playing: u32,
    pub move_play_at: u64,
    pub move_slid_at: u64,
    pub controls: anim::Controls,
    pub controls_at: u64,
    pub bailed_at: u64,
    pub bailed_from: Vehicle,
    pub ragdoll_since: u64,
    pub up_at: u64,
    pub down_again: u64,
    pub fall_took: i8,
    pub fall_placed_at: u64,
    pub down_took: i8,
    pub ps_at: u64,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            name: String::new(),
            ped: 0,
            kind: ENTITY_PLAYER,
            spawned: false,
            dead: false,
            weapon: 0,
            veh_net: 0,
            seat: 0,
            last_seat_try: 0,
            leaving: 0,
            motion: anim::MotionNode::default(),
            have_motion: false,
            motion_at: 0,
            motion_shown: anim::MotionNode::default(),
            have_motion_shown: false,
            board: anim::BoardState::default(),
            guard_blocked: false,
            guard_blocks: 0,
            follow: follow::State::default(),
            stance: 0,
            stance_at: 0,
            fall_since: 0,
            duck_renew: 0,
            dive_state: 0,
            dive_at: 0,
            dive_check_at: 0,
            ladder_took: -1,
            chute: 0,
            scenario: 0,
            climb_took: -1,
            climb_given: false,
            cover_took: -1,
            cover_put_at: 0,
            duck_head_before: 0.0,
            duck_check_at: 0,
            crouch_state: 0,
            crouch_bone: -2,
            crouch_way: 0,
            crouch_checked: false,
            crouch_task: 0,
            crouch_task_on: false,
            crouch_task_check_at: 0,
            crouch_task_check_until: 0,
            crouch_verify: crouch::Verify::default(),
            crouch_check_until: 0,
            crouch_at: 0,
            crouch_check_at: 0,
            crouch_head_before: 0.0,
            prev_motion: 0,
            melee: anim::Melee::default(),
            melee_faced_said: false,
            melee_on: false,
            melee_at: 0,
            melee_tasked: 0,
            reacts_at: 0,
            struck: false,
            move_misses: 0,
            frozen: false,
            frozen_at: 0,
            melee_hold_until: 0,
            melee_leashed: false,
            melee_leashes: 0,
            melee_since: 0,
            moves_heard: false,
            move_want: 0,
            move_clips: 0,
            move_at: 0,
            move_ask_at: 0,
            move_asks: 0,
            strike_move: 0,
            strike_at: 0,
            move_playing: 0,
            move_play_at: 0,
            move_slid_at: 0,
            controls: anim::Controls::default(),
            controls_at: 0,
            bailed_at: 0,
            bailed_from: 0,
            ragdoll_since: 0,
            up_at: 0,
            down_again: 0,
            fall_took: -1,
            fall_placed_at: 0,
            down_took: -1,
            ps_at: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeleeNow {
    pub mv: u32,
    pub clips: u32,
    pub reaction: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveStats {
    pub tried: i32,
    pub played: i32,
    pub not_played: i32,
    pub lines: i32,
    pub broken: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeleeGuard {
    pub on: bool,
    pub who: Ped,
    pub until: u64,
    pub broken: bool,
    pub lines: i32,
}

impl Default for MeleeGuard {
    fn default() -> Self {
        MeleeGuard {
            on: false,
            who: 0,
            until: 0,
            broken: false,
            lines: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeleeProof {
    pub is: anim::BlowProof,
    pub broken: bool,
    pub who: Ped,
    pub until: u64,
}

impl Default for MeleeProof {
    fn default() -> Self {
        MeleeProof {
            is: anim::BlowProof::default(),
            broken: false,
            who: 0,
            until: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JackTry {
    pub veh: Vehicle,
    pub seat: i32,
    pub at: u64,
}

impl Default for JackTry {
    fn default() -> Self {
        JackTry {
            veh: 0,
            seat: -3,
            at: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JackRefused {
    pub veh: Vehicle,
    pub seat: i32,
    pub until: u64,
}

impl Default for JackRefused {
    fn default() -> Self {
        JackRefused {
            veh: 0,
            seat: -3,
            until: 0,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn player_ped_id(&mut self) -> Ped;
    fn game_base(&mut self) -> u64;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn head_text(&mut self, rva: u32) -> String;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn now_ms(&mut self) -> u64;
    fn shared_now(&mut self, now: u64) -> u32;
    fn rate_every_ms(&mut self, kind: usize) -> f64;
    fn log(&mut self, line: String);
    fn bb(&mut self, id: u16, what: &str, extra: f32);

    fn ped_valid(&mut self, p: Ped) -> bool;
    fn ped_id(&mut self, p: Ped) -> u32;
    fn ped_part(&mut self, base: u64, part: i32, id: u32) -> u64;
    fn ped_ragdoll(&mut self, p: Ped) -> bool;
    fn ped_falling(&mut self, p: Ped) -> bool;
    fn ped_climbing(&mut self, p: Ped) -> bool;
    fn ped_vaulting(&mut self, p: Ped) -> bool;
    fn ped_in_any_vehicle(&mut self, p: Ped) -> bool;
    fn ped_in_vehicle(&mut self, p: Ped, v: Vehicle) -> bool;
    fn ped_in_seat(&mut self, v: Vehicle, seat: i32) -> Entity;
    fn ped_jacking(&mut self, p: Ped) -> bool;
    fn jack_target(&mut self, p: Ped) -> Entity;
    fn vehicle_ped_is_using(&mut self, p: Ped) -> Vehicle;
    fn vehicle_for(&mut self, net: u16) -> Vehicle;
    fn my_vehicles(&mut self) -> Vec<(u16, Vehicle)>;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn set_remote(&mut self, net: u16, rm: Remote);

    fn entity_exists(&mut self, e: u64) -> bool;
    fn entity_dead(&mut self, e: u64) -> bool;
    fn entity_coords(&mut self, e: u64) -> Option<[f32; 3]>;
    fn entity_speed(&mut self, e: u64) -> f32;
    fn entity_health(&mut self, e: u64) -> i32;
    fn entity_in_air(&mut self, e: u64) -> bool;
    fn max_passengers(&mut self, v: Vehicle) -> i32;
    fn vehicle_seat_free(&mut self, v: Vehicle, seat: i32) -> bool;

    fn no_collision(&mut self, p: Ped, from: Vehicle);
    fn guarded_entering(&mut self, me: Ped) -> Option<(Vehicle, i32)>;
    fn guarded_melee(&mut self, me: Ped) -> Option<(bool, Entity)>;
    fn guarded_in_cover(&mut self, p: Ped) -> Option<bool>;
    fn guarded_cover_task(&mut self, p: Ped, at: [f32; 3]) -> bool;
    fn guarded_on_ladder(&mut self, p: Ped) -> Option<bool>;
    fn guarded_ladder_task(&mut self, p: Ped, at: [f32; 3]) -> bool;
    fn guarded_under_water(&mut self, p: Ped) -> Option<bool>;
    fn guarded_airborne(&mut self, p: Ped) -> Option<bool>;
    fn head_offset(&mut self, p: Ped, bone: i32) -> Option<f32>;
    fn find_head_bone(&mut self, p: Ped, bone: &mut i32, allow_scan: bool) -> bool;
    fn guarded_set_weapon(&mut self, p: Ped, weapon: u64) -> bool;
    fn guarded_melee_move(&mut self, base: u64, id: u32, give: u32) -> Option<MeleeNow>;
    fn guarded_put_move(&mut self, p: Ped, target: Entity, mv: u32) -> bool;
    fn guarded_plays_move(&mut self, p: Ped, mv: u32) -> Option<bool>;
    fn guarded_immune(&mut self, p: Ped, immune: bool) -> bool;
    fn guarded_grabbed(&mut self, p: Ped) -> Option<bool>;

    fn current_weapon(&mut self, p: Ped) -> u64;
    fn clear_ped_tasks(&mut self, p: Ped);
    fn clear_ped_tasks_immediately(&mut self, p: Ped);
    fn set_ped_into_vehicle(&mut self, p: Ped, v: Vehicle, seat: i32);
    fn task_enter_vehicle(&mut self, p: Ped, v: Vehicle, timeout: i32, seat: i32, speed: f32, flag: i32);
    fn task_leave_vehicle(&mut self, p: Ped, v: Vehicle, flags: i32);
    fn task_jump(&mut self, p: Ped, flag: bool);
    fn task_duck(&mut self, p: Ped, ms: i32);
    fn task_climb(&mut self, p: Ped, flag: bool);
    fn task_stand_still(&mut self, p: Ped, ms: i32);
    fn task_combat_ped(&mut self, p: Ped, target: Entity, a: i32, b: i32, c: i32, d: i32);
    fn task_knocked_out(&mut self, p: Ped, duration: i32, flag: bool);
    fn task_knocked_out_set_duration(&mut self, p: Ped, duration: i32);
    fn task_set_crouch_movement(&mut self, p: Ped, on: bool);
    fn force_motion_state(&mut self, p: Ped, hash: u32);
    fn set_ped_can_ragdoll(&mut self, p: Ped, on: bool);
    fn set_ped_move_rate_override(&mut self, p: Ped, rate: f32);
    fn set_ped_relationship_group_hash(&mut self, p: Ped, hash: u32);
    fn set_entity_coords_no_offset(&mut self, p: Ped, pos: [f32; 3], a: bool, b: bool, c: bool, d: f32);
    fn set_entity_heading(&mut self, p: Ped, heading: f32);
    fn set_entity_velocity(&mut self, p: Ped, vel: [f32; 3]);
    fn get_entity_proofs(&mut self, p: Ped) -> Option<i32>;
    fn set_entity_proofs(&mut self, p: Ped, proofs: i32);
    fn force_ped_update(&mut self, p: Ped);

    fn render_time(&mut self, rm: &Remote, now: u64) -> u32;
    fn pose_at(&mut self, rm: &Remote, t: u32) -> Option<Pose>;
    fn emote_copy(&mut self, id: u16, rm: &Remote, ours: bool, may_start: bool, may_go_on: bool, now: u64) -> emote::Do;
    fn polish_chuting(&mut self) -> bool;
    fn polish_chute_open(&mut self) -> bool;
    fn polish_injured(&mut self) -> bool;
    fn polish_chute(&mut self, p: Ped, state: i32) -> bool;
    fn scenario_for(&mut self, net: u16) -> u32;
    fn scenario_start(&mut self, p: Ped, hash: u32) -> bool;
    fn npc_ref(&mut self, net: u16) -> Entity;
    fn npc_net_of(&mut self, e: Entity) -> u16;
    fn npc_shield(&mut self, net: u16, until: u64);

    fn key_f_down(&mut self) -> bool;
    fn game_in_front(&mut self) -> bool;
    fn ui_typing(&mut self) -> bool;
    fn ui_menu_open(&mut self) -> bool;
    fn ui_console_open(&mut self) -> bool;
    fn nui_focused(&mut self) -> bool;

    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>);
    fn push_controls(&mut self, net: u16, data: Vec<u8>);
    fn push_event(&mut self, event: u8, data: Vec<u8>, now: u64);
    fn send_blob(&mut self, kind: u8, body: &[u8]);

    fn srv_vehicles(&mut self) -> bool;
    fn script_lock(&mut self) -> bool;
    fn script_unlock(&mut self);
    fn car_store(&mut self, v: Vehicle) -> u64;
    fn car_read(&mut self, store: u64) -> Option<anim::Controls>;
    fn car_write(&mut self, store: u64, c: &anim::Controls) -> bool;

    fn ask_seat_jack(&mut self, net: u16, seat: i8, now: u64);
    fn hold_seat_jack(&mut self, net: u16, seat: i8, victim: u16, until: u64);
    fn note_enter_stop(&mut self, why: &str);
    fn chat_note(&mut self, key: &str, msg: &str);
}

#[derive(Debug, Clone)]
pub struct AnimSync {
    pub cfg: Config,
    pub ped_guard: i32,
    pub jump: anim::JumpDetector,
    pub motion_sent: anim::MotionNode,
    pub motion_sent_once: bool,
    pub motion_sent_at: u64,
    pub our_cover: bool,
    pub board_no_hit: Option<bool>,
    pub air_have: Option<bool>,
    pub entering_broken: bool,
    pub fell_at: u64,
    pub cover_broken: bool,
    pub cover_was: bool,
    pub ladder_broken: bool,
    pub ladder_was: bool,
    pub underwater_broken: bool,
    pub underwater_was: bool,
    pub leave: anim::LeaveSignal,
    pub logged_motion: u8,
    pub no_jack: i32,
    pub ladder_lines: i32,
    pub ladder_said: bool,
    pub dive_lines: i32,
    pub down_lines: i32,
    pub fall_lines: i32,
    pub cover_lines: i32,
    pub cover_said: bool,
    pub climb_lines: i32,
    pub duck_said: i32,
    pub melee: anim::OurFight,
    pub melee_last: u64,
    pub melee_broken: bool,
    pub melee_sent: i32,
    pub melee_moves_sent: i32,
    pub melee_moves: i32,
    pub move_stats: MoveStats,
    pub grab_moves: BTreeSet<u32>,
    pub melee_guard: MeleeGuard,
    pub melee_proof: MeleeProof,
    pub watch_broken: bool,
    pub grabs: i32,
    pub held_since: u64,
    pub car_fns: i32,
    pub car_base: u64,
    pub car_last_sent: u64,
    pub car_last_log: u64,
    pub car_sent: Vec<u8>,
    pub car_sent_for: u16,
    pub car_said: i32,
    pub car_slow: i32,
    pub car_next: f64,
    pub car_remote_last_log: u64,
    pub jack: JackTry,
    pub jack_refused: JackRefused,
    pub jack_broken: bool,
}

impl AnimSync {
    pub fn new() -> Self {
        AnimSync {
            cfg: Config::default(),
            ped_guard: -1,
            jump: anim::JumpDetector::default(),
            motion_sent: anim::MotionNode::default(),
            motion_sent_once: false,
            motion_sent_at: 0,
            our_cover: false,
            board_no_hit: None,
            air_have: None,
            entering_broken: false,
            fell_at: 0,
            cover_broken: false,
            cover_was: false,
            ladder_broken: false,
            ladder_was: false,
            underwater_broken: false,
            underwater_was: false,
            leave: anim::LeaveSignal::default(),
            logged_motion: 0,
            no_jack: 0,
            ladder_lines: 0,
            ladder_said: false,
            dive_lines: 0,
            down_lines: 0,
            fall_lines: 0,
            cover_lines: 0,
            cover_said: false,
            climb_lines: 0,
            duck_said: 0,
            melee: anim::OurFight::default(),
            melee_last: 0,
            melee_broken: false,
            melee_sent: 0,
            melee_moves_sent: 0,
            melee_moves: -1,
            move_stats: MoveStats::default(),
            grab_moves: BTreeSet::new(),
            melee_guard: MeleeGuard::default(),
            melee_proof: MeleeProof::default(),
            watch_broken: false,
            grabs: 0,
            held_since: 0,
            car_fns: -1,
            car_base: 0,
            car_last_sent: 0,
            car_last_log: 0,
            car_sent: Vec::new(),
            car_sent_for: 0,
            car_said: 0,
            car_slow: 0,
            car_next: 0.0,
            car_remote_last_log: 0,
            jack: JackTry::default(),
            jack_refused: JackRefused::default(),
            jack_broken: false,
        }
    }
}

impl Default for AnimSync {
    fn default() -> Self {
        Self::new()
    }
}

fn coords<H: Host>(host: &mut H, e: u64) -> [f32; 3] {
    host.entity_coords(e).unwrap_or([0.0, 0.0, 0.0])
}

impl AnimSync {
    pub fn ped_guard_init<H: Host>(&mut self, host: &mut H, me: Ped) {
        if self.ped_guard >= 0 {
            return;
        }
        if !self.cfg.ped_guard {
            self.ped_guard = 0;
            host.log("ped guard: off (ped_guard=0)".to_string());
            return;
        }
        let base = host.game_base();
        if base == 0 {
            self.ped_guard = 0;
            host.log("ped guard: off (no game image)".to_string());
            return;
        }
        for f in K_PED_PARTS.iter() {
            if !host.head_matches(f.rva) {
                self.ped_guard = 0;
                let head = host.head_text(f.rva);
                host.log(format!(
                    "ped guard: off: the {} lookup at +0x{:X} is not what the dump has ({})",
                    f.what, f.rva, head
                ));
                return;
            }
        }
        let id = host.ped_id(me);
        if (id & 0x3E0000) != 0x60000 {
            self.ped_guard = 0;
            host.log(format!(
                "ped guard: off: our own ped's id 0x{:08X} is no ped id (+0x9C is not the id in this build?)",
                id
            ));
            return;
        }
        let mut parts = String::new();
        for i in 0..6usize {
            let c = host.ped_part(base, i as i32, id);
            parts.push_str(&format!(" {} {}", K_PED_PARTS[i].what, if c != 0 { "yes" } else { "NO" }));
            if (i as i32) < K_PED_ORDER_PARTS && c == 0 {
                self.ped_guard = 0;
                host.log(format!(
                    "ped guard: off: our own ped has no {} part (id 0x{:08X})",
                    K_PED_PARTS[i].what, id
                ));
                return;
            }
        }
        self.ped_guard = 1;
        host.log(format!(
            "ped guard: on (6 lookups match the dump; our ped id 0x{:08X}:{})",
            id, parts
        ));
    }

    pub fn ped_orders_ok_why<H: Host>(&mut self, host: &mut H, p: Ped) -> Result<(), &'static str> {
        if self.ped_guard != 1 {
            return Ok(());
        }
        let base = host.game_base();
        let id = host.ped_id(p);
        if id == 0 {
            return Err("it does not resolve");
        }
        if (id & 0x3E0000) != 0x60000 {
            return Err("its id is no ped id");
        }
        for i in 0..K_PED_ORDER_PARTS as usize {
            if host.ped_part(base, i as i32, id) == 0 {
                return Err(K_PED_PARTS[i].what);
            }
        }
        Ok(())
    }

    pub fn ped_orders_ok<H: Host>(&mut self, host: &mut H, p: Ped) -> bool {
        self.ped_orders_ok_why(host, p).is_ok()
    }

    pub fn remote_orders_ok<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, now: u64) -> bool {
        let res = self.ped_orders_ok_why(host, rm.ped);
        let ok = res.is_ok();
        if ok == !rm.guard_blocked {
            return ok;
        }
        rm.guard_blocked = !ok;
        if !ok {
            rm.guard_blocks += 1;
            let why = res.unwrap_err();
            host.log(format!(
                "ped guard: player {} ({}) cannot take orders (no {} part: simplified, far?): none until it can (time {})",
                id, rm.name, why, rm.guard_blocks
            ));
            host.bb(id, "guard-block", 0.0);
        } else {
            host.log(format!("ped guard: player {} ({}) takes orders again", id, rm.name));
            rm.follow.last_issued = 0;
            rm.follow.last_task = 0;
            rm.follow.standing = false;
        }
        let _ = now;
        ok
    }

    pub fn net_of_vehicle<H: Host>(&mut self, host: &mut H, v: Vehicle) -> u16 {
        if v == 0 {
            return 0;
        }
        for (n, rm) in host.remotes() {
            if rm.kind == ENTITY_VEHICLE && rm.spawned && rm.ped == v && n < 0xFF00 {
                return n;
            }
        }
        for (net, veh) in host.my_vehicles() {
            if veh == v {
                return net;
            }
        }
        0
    }

    pub fn dist_to<H: Host>(&mut self, host: &mut H, a: Entity, b: Entity) -> f32 {
        let p = coords(host, a);
        let q = coords(host, b);
        ((p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]) + (p[2] - q[2]) * (p[2] - q[2])).sqrt()
    }

    pub fn player_at<H: Host>(&mut self, host: &mut H, p: Ped) -> bool {
        if p == 0 {
            return false;
        }
        if p == host.player_ped_id() {
            return true;
        }
        for (_, r) in host.remotes() {
            if r.kind == ENTITY_PLAYER && r.spawned && r.ped == p {
                return true;
            }
        }
        false
    }

    fn have_no_hit<H: Host>(&mut self, host: &mut H) -> bool {
        if let Some(v) = self.board_no_hit {
            return v;
        }
        let v = host.native_exists(K_SET_ENTITY_NO_COLLISION_ENTITY);
        self.board_no_hit = Some(v);
        v
    }

    pub fn board_remote<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, now: u64) -> bool {
        let k = anim::BoardParams::default();
        let have_no_hit = self.have_no_hit(host);
        if have_no_hit
            && rm.bailed_at != 0
            && now.wrapping_sub(rm.bailed_at) < 1000
            && rm.bailed_from != 0
            && host.entity_exists(rm.bailed_from)
        {
            host.no_collision(rm.ped, rm.bailed_from);
        }
        let mut input = anim::BoardIn::default();
        input.enabled = self.cfg.enter_anim;
        input.seated_net = rm.veh_net;
        input.seated_seat = rm.seat;
        let fresh = rm.have_motion && now.wrapping_sub(rm.motion_at) < 3000;
        input.entering = fresh && (rm.motion.bits & anim::MB_ENTERING) != 0 && rm.motion.enter_net != 0;
        input.leaving = fresh && (rm.motion.bits & anim::MB_LEAVING) != 0 && rm.veh_net != 0;
        input.enter_net = rm.motion.enter_net;
        input.enter_seat = rm.motion.enter_seat;
        let target = if rm.board.phase == anim::Phase::Boarding {
            rm.board.veh
        } else if input.entering {
            input.enter_net
        } else {
            rm.veh_net
        };
        let v = host.vehicle_for(target);
        input.veh_exists = v != 0 && host.entity_exists(v);
        input.dist = if input.veh_exists { self.dist_to(host, rm.ped, v) } else { 1e9 };
        input.drives_off = input.veh_exists && host.entity_speed(v) > anim::K_DRIVES_OFF_MPS;
        input.in_any = host.ped_in_any_vehicle(rm.ped);
        if input.in_any {
            let mine = host.vehicle_ped_is_using(rm.ped);
            input.fast = mine != 0 && anim::car_fast(host.entity_speed(mine));
            if input.fast && rm.veh_net == 0 {
                let rt = host.render_time(rm, now);
                if let Some(drawn) = host.pose_at(rm, rt) {
                    input.drawn_seated = (drawn.flags & F_VEHICLE) != 0;
                }
            }
        }
        input.in_target = input.veh_exists && host.ped_in_vehicle(rm.ped, v);
        if rm.board.phase == anim::Phase::None
            && !input.entering
            && !(input.in_any && (rm.veh_net == 0 || input.leaving))
        {
            if rm.veh_net == 0 {
                rm.board.refused = 0;
            }
            if !input.in_any {
                rm.board.leave_gave_up = false;
            }
            return false;
        }
        if self.cfg.enter_no_jack
            && rm.board.phase == anim::Phase::Boarding
            && input.veh_exists
            && !input.in_target
            && host.ped_jacking(rm.ped)
        {
            let victim = host.jack_target(rm.ped);
            if self.player_at(host, victim) && rm.board.seat >= 0 {
                host.clear_ped_tasks_immediately(rm.ped);
                host.set_ped_into_vehicle(rm.ped, v, rm.board.seat as i32);
                self.no_jack += 1;
                host.log(format!(
                    "enter anim: player {} ({}) was pulling a player out of vehicle {}: stopped, seated in seat {} ({} so far)",
                    id, rm.name, rm.board.veh, rm.board.seat, self.no_jack
                ));
                rm.board = anim::BoardState::default();
                rm.board.refused = target;
                return false;
            }
        }
        let o = anim::board_step(&k, &mut rm.board, &input, now);
        if o.act == anim::Act::None {
            return o.hold;
        }
        let (can_order, guard_why) = match self.ped_orders_ok_why(host, rm.ped) {
            Ok(()) => (true, ""),
            Err(w) => (false, w),
        };
        match o.act {
            anim::Act::Enter => {
                let vf = host.vehicle_for(o.veh);
                let sitting = host.ped_in_seat(vf, o.seat as i32);
                if sitting != 0 && sitting != rm.ped {
                    host.log(format!(
                        "enter anim: player {} ({}) gets into seat {} of vehicle {}, taken here: no animation (seated when its VEHICLE node says)",
                        id, rm.name, o.seat, o.veh
                    ));
                    rm.board = anim::BoardState::default();
                    rm.board.refused = o.veh;
                    return false;
                }
                if self.cfg.enter_no_jack && o.seat >= 0 && can_order {
                    let vf2 = host.vehicle_for(o.veh);
                    let at_wheel = host.ped_in_seat(vf2, -1);
                    if self.player_at(host, at_wheel) {
                        host.set_ped_into_vehicle(rm.ped, vf2, o.seat as i32);
                        self.no_jack += 1;
                        host.log(format!(
                            "enter anim: player {} ({}) gets into seat {} of vehicle {}, a player at its wheel: seated at once, no animation (it could pull them out; {} so far)",
                            id, rm.name, o.seat, o.veh, self.no_jack
                        ));
                        rm.board = anim::BoardState::default();
                        rm.board.refused = o.veh;
                        rm.last_seat_try = now;
                        return false;
                    }
                }
                if !can_order {
                    host.log(format!(
                        "enter anim: player {} ({}) cannot take orders (no {} part): no animation into vehicle {}",
                        id, rm.name, guard_why, o.veh
                    ));
                    rm.board = anim::BoardState::default();
                    rm.board.refused = o.veh;
                    return false;
                }
                host.bb(id, "enter-vehicle", o.seat as f32);
                let vf3 = host.vehicle_for(o.veh);
                host.task_enter_vehicle(rm.ped, vf3, 20000, o.seat as i32, 2.0, 1);
                host.log(format!(
                    "enter anim: player {} ({}) TASK_ENTER_VEHICLE into vehicle {} seat {}, {:.1} m away ({})",
                    id, rm.name, o.veh, o.seat, input.dist, o.why
                ));
                rm.follow.last_issued = 0;
                true
            }
            anim::Act::Seat => {
                let sv = host.vehicle_for(rm.veh_net);
                let sitting = if sv != 0 { host.ped_in_seat(sv, rm.seat as i32) } else { 0 };
                if sitting != 0 && sitting != rm.ped {
                    host.log(format!(
                        "enter anim: player {} ({}) gave up the animation ({}): seat {} of vehicle {} is taken here",
                        id, rm.name, o.why, rm.seat, rm.veh_net
                    ));
                    return false;
                }
                if sv != 0 && can_order {
                    host.bb(id, "enter-seat-now", rm.seat as f32);
                    host.set_ped_into_vehicle(rm.ped, sv, rm.seat as i32);
                }
                rm.last_seat_try = now;
                host.log(format!(
                    "enter anim: player {} ({}) gave up the animation ({}): put in vehicle {} seat {}",
                    id, rm.name, o.why, rm.veh_net, rm.seat
                ));
                false
            }
            anim::Act::Cancel => {
                if can_order {
                    host.bb(id, "enter-cancel", 0.0);
                    host.clear_ped_tasks(rm.ped);
                }
                rm.follow.last_issued = 0;
                rm.follow.last_task = 0;
                rm.follow.standing = false;
                host.log(format!(
                    "enter anim: player {} ({}) stops getting into vehicle {} ({})",
                    id, rm.name, o.veh, o.why
                ));
                false
            }
            anim::Act::Leave => {
                let cur = host.vehicle_ped_is_using(rm.ped);
                if !can_order || cur == 0 {
                    rm.board.phase = anim::Phase::None;
                    rm.board.leave_gave_up = true;
                    host.log(format!(
                        "leave anim: player {} ({}) cannot be told to get out ({}): the old way",
                        id,
                        rm.name,
                        if cur != 0 { guard_why } else { "no vehicle" }
                    ));
                    return false;
                }
                let car_speed = host.entity_speed(cur);
                let flags = self.cfg.leave_flags;
                host.bb(id, "leave-vehicle", flags as f32);
                host.task_leave_vehicle(rm.ped, cur, flags);
                host.log(format!(
                    "leave anim: player {} ({}) TASK_LEAVE_VEHICLE flags {} (car at {:.1} m/s)",
                    id, rm.name, flags, car_speed
                ));
                true
            }
            anim::Act::Bail => {
                if !can_order {
                    return false;
                }
                let rt = host.render_time(rm, now);
                let Some(p) = host.pose_at(rm, rt) else { return false };
                host.bb(id, "bail", 0.0);
                let from = host.vehicle_ped_is_using(rm.ped);
                if have_no_hit && from != 0 {
                    host.no_collision(rm.ped, from);
                }
                host.clear_ped_tasks_immediately(rm.ped);
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.set_entity_heading(rm.ped, p.heading);
                host.set_entity_velocity(rm.ped, p.vel);
                host.force_ped_update(rm.ped);
                rm.bailed_at = now;
                rm.bailed_from = from;
                rm.leaving = 0;
                rm.follow.last_issued = 0;
                rm.follow.last_task = 0;
                rm.follow.standing = false;
                let still = if host.ped_in_any_vehicle(rm.ped) { "still in it this frame" } else { "out" };
                host.log(format!(
                    "leave anim: player {} ({}) jumped out of a moving car: its copy taken out to its pose ({})",
                    id, rm.name, still
                ));
                false
            }
            anim::Act::LeaveFail => {
                host.log(format!(
                    "leave anim: player {} ({}) still in after 4 s (flags {}): the old way (TASK_LEAVE_ANY_VEHICLE)",
                    id, rm.name, self.cfg.leave_flags
                ));
                rm.leaving = 0;
                false
            }
            anim::Act::Done => {
                let c = coords(host, rm.ped);
                let mut off = 0.0f32;
                let rt = host.render_time(rm, now);
                if let Some(p) = host.pose_at(rm, rt) {
                    off = (p.pos[0] - c[0]).hypot(p.pos[1] - c[1]);
                }
                let prefix = if o.why.as_bytes().first() == Some(&b'o') { "leave" } else { "enter" };
                host.log(format!(
                    "{} anim: player {} ({}) {} after {} ms, {:.1} m from its pose",
                    prefix,
                    id,
                    rm.name,
                    o.why,
                    now.wrapping_sub(rm.board.since),
                    off
                ));
                rm.follow.last_issued = 0;
                rm.follow.last_task = 0;
                rm.follow.standing = false;
                if o.why == "sat down with the animation" {
                    rm.last_seat_try = now;
                }
                false
            }
            _ => o.hold,
        }
    }

    pub fn our_entering<H: Host>(&mut self, host: &mut H, me: Ped) -> Option<(u16, i8)> {
        if self.entering_broken {
            return None;
        }
        let Some((v, s)) = host.guarded_entering(me) else {
            self.entering_broken = true;
            host.log("motion: GET_VEHICLE_PED_IS_ENTERING failed; getting in is not sent".to_string());
            return None;
        };
        if v == 0 || s < -1 || s > 14 {
            return None;
        }
        let net = self.net_of_vehicle(host, v);
        if net == 0 {
            return None;
        }
        Some((net, s as i8))
    }

    fn air_read<H: Host>(&mut self, host: &mut H, me: Ped) -> (bool, bool) {
        let have = match self.air_have {
            Some(v) => v,
            None => {
                let v = host.native_exists(K_IS_ENTITY_IN_AIR);
                self.air_have = Some(v);
                v
            }
        };
        if !have {
            return (false, false);
        }
        let in_air = host.entity_in_air(me);
        let ragdoll = host.ped_ragdoll(me);
        (in_air, ragdoll)
    }

    pub fn guarded_head_offset<H: Host>(&mut self, host: &mut H, p: Ped, bone: i32) -> Option<f32> {
        if bone < 0 {
            return None;
        }
        host.head_offset(p, bone)
    }

    pub fn our_motion<H: Host>(&mut self, host: &mut H, me: Ped, mut flags: u8, vz: f32, now: u64) -> (u8, bool) {
        self.jump.vz = self.cfg.jump_vz;
        let in_veh = (flags & F_VEHICLE) != 0;
        let native = (flags & F_JUMP) != 0;
        self.jump.vz_air = self.cfg.jump_vz_air;
        let swimming = (flags & F_SWIM) != 0;
        let mut in_air = false;
        let mut ragdoll = false;
        if !swimming && self.jump.needs_air_check(vz) && !in_veh && host.ped_valid(me) {
            let r = self.air_read(host, me);
            in_air = r.0;
            ragdoll = r.1;
        }
        let rag_now = host.ped_ragdoll(me);
        if rag_now {
            self.jump.unsettle(now);
        }
        let settled_before = self.jump.settled_out;
        let jumped = self.jump.step(now, native, vz, !in_veh, (flags & F_CLIMB) != 0, in_air, ragdoll, swimming);
        if jumped {
            host.log(format!(
                "jump: ours starts ({}, rising {:.1} m/s)",
                if native { "IS_PED_JUMPING" } else { "rising fast" },
                vz
            ));
        } else if self.jump.settled_out != settled_before && self.jump.settled_out <= 50 {
            host.log(format!(
                "jump: ours rises {:.1} m/s just out of a vehicle, a ragdoll or a teleport: no jump ({} so far)",
                vz, self.jump.settled_out
            ));
        }
        flags = if self.jump.held { flags | F_JUMP } else { flags & !F_JUMP };
        {
            let falling = host.ped_falling(me);
            if falling && self.fell_at == 0 {
                self.fell_at = now;
                host.log("motion: ours falls (IS_PED_FALLING)".to_string());
            } else if !falling && self.fell_at != 0 {
                host.log(format!(
                    "motion: ours lands after {:.1} s falling",
                    now.wrapping_sub(self.fell_at) as f32 / 1000.0
                ));
                self.fell_at = 0;
            }
        }
        let mut s = anim::MotionIn::default();
        s.dead = host.entity_dead(me);
        s.in_vehicle = in_veh;
        s.ragdoll = rag_now;
        s.climbing = (flags & F_CLIMB) != 0;
        s.swimming = swimming;
        s.jumping = self.jump.held;
        s.falling = host.ped_falling(me);
        s.gait = (flags & GAIT_MASK) as i32;
        if !in_veh {
            let mut inside = false;
            if !self.cover_broken {
                match host.guarded_in_cover(me) {
                    Some(v) => inside = v,
                    None => {
                        self.cover_broken = true;
                        host.log("cover: GET_IS_TASK_ACTIVE(413) failed (guarded): cover not sent".to_string());
                    }
                }
            }
            if inside != self.our_cover {
                host.log(format!("motion: ours {}", if inside { "in cover (task 413)" } else { "out of cover" }));
            }
            self.our_cover = inside;
            s.cover = inside;
        } else {
            self.our_cover = false;
        }
        let mut m = anim::MotionNode::default();
        m.motion = anim::motion_of(&s);
        if host.polish_chuting() {
            m.motion = anim::M_PARACHUTE;
            if host.polish_chute_open() {
                m.bits |= anim::MB_CHUTE_OPEN;
            }
        }
        if (flags & F_DUCK) != 0 {
            m.bits |= anim::MB_DUCK;
        }
        if self.cfg.ladder_sync && !in_veh {
            let mut on = false;
            if !self.ladder_broken {
                match host.guarded_on_ladder(me) {
                    Some(v) => on = v,
                    None => {
                        self.ladder_broken = true;
                        host.log("ladder: _IS_PED_CLIMBING_LADDER failed (guarded): ladders not sent".to_string());
                    }
                }
            }
            if on {
                m.bits |= anim::MB_LADDER;
            }
            if on != self.ladder_was {
                host.log(format!("motion: ours {}", if on { "on a ladder" } else { "off the ladder" }));
            }
            self.ladder_was = on;
        }
        {
            let mut under = false;
            if !in_veh && (flags & F_SWIM) != 0 && !self.underwater_broken {
                match host.guarded_under_water(me) {
                    Some(v) => under = v,
                    None => {
                        self.underwater_broken = true;
                        host.log("dive: IS_PED_SWIMMING_UNDER_WATER failed (guarded): dives not sent".to_string());
                    }
                }
            }
            if under {
                m.bits |= anim::MB_UNDER;
            }
            if under != self.underwater_was {
                host.log(format!("motion: ours {}", if under { "under water" } else { "out from under water" }));
            }
            self.underwater_was = under;
        }
        if host.polish_injured() {
            m.bits |= anim::MB_INJURED;
        }
        {
            let key = host.key_f_down();
            let game_front = host.game_in_front();
            let typing = host.ui_typing();
            let menu_open = host.ui_menu_open();
            let console_open = host.ui_console_open();
            let page = host.nui_focused();
            let for_game = game_front && !typing && !menu_open && !console_open && !page;
            let was = self.leave.since != 0;
            if key && !self.leave.key_was && in_veh && !for_game {
                host.log(format!(
                    "motion: F down while seated, not for the game (front {}, chat {}, menu {}, console {}, page {}): not getting out",
                    u8::from(game_front),
                    u8::from(typing),
                    u8::from(menu_open),
                    u8::from(console_open),
                    u8::from(page)
                ));
            }
            if self.leave.step(now, in_veh, key, for_game) {
                m.bits |= anim::MB_LEAVING;
            }
            if (self.leave.since != 0) != was {
                let line = if self.leave.since != 0 {
                    "getting out (the leave key while seated)"
                } else if in_veh {
                    "still seated 5 s after the leave key: not getting out"
                } else {
                    "out"
                };
                host.log(format!("motion: {}", line));
            }
        }
        if !in_veh {
            if let Some((net, seat)) = self.our_entering(host, me) {
                m.bits |= anim::MB_ENTERING;
                m.enter_net = net;
                m.enter_seat = seat;
            }
        }
        if m.motion != self.logged_motion && (m.motion >= anim::M_JUMP || self.logged_motion >= anim::M_JUMP) {
            if m.motion >= anim::M_JUMP {
                host.log(format!("motion: ours {}", anim::motion_name(m.motion)));
            }
            self.logged_motion = m.motion;
        } else if m.motion < anim::M_JUMP {
            self.logged_motion = m.motion;
        }
        m.t = host.shared_now(now);
        m.has_t = true;
        let my = host.my_id();
        if my >= 0
            && (!self.motion_sent_once || m != self.motion_sent)
            && now.wrapping_sub(self.motion_sent_at) as f64 >= host.rate_every_ms(syncrates::MOTION) - 0.5
        {
            if (m.bits & anim::MB_ENTERING) != (self.motion_sent.bits & anim::MB_ENTERING) || m.enter_net != self.motion_sent.enter_net {
                let text = if (m.bits & anim::MB_ENTERING) != 0 {
                    format!("getting into vehicle {} seat {}", m.enter_net, m.enter_seat)
                } else {
                    "not getting into a vehicle".to_string()
                };
                host.log(format!("motion: {}", text));
            }
            let data = anim::motion_data(&m);
            host.push_node(my as u16, anim::NODE_MOTION, data);
            self.motion_sent = m;
            self.motion_sent_once = true;
            self.motion_sent_at = now;
        }
        if let Some(mut mirror) = host.remote(K_MIRROR_ID) {
            mirror.motion = m;
            mirror.motion.bits &= !anim::MB_ENTERING;
            mirror.have_motion = true;
            mirror.motion_at = now;
            mirror.motion_shown = mirror.motion;
            mirror.have_motion_shown = true;
            host.set_remote(K_MIRROR_ID, mirror);
        }
        (flags, jumped)
    }

    pub fn jump_way15<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote) {
        if !self.ped_orders_ok(host, rm.ped) {
            host.log(format!("jump: player {} ({}) cannot take orders now: no jump", id, rm.name));
            return;
        }
        host.set_ped_move_rate_override(rm.ped, 1.0);
        host.task_jump(rm.ped, false);
    }

    fn clear_to<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, st: u8, why: &str, now: u64) {
        host.log(format!("stance: player {} ({}) {}", id, rm.name, why));
        rm.stance = st;
        rm.stance_at = now;
        rm.follow.last_issued = 0;
        rm.follow.last_task = 0;
        rm.follow.standing = false;
    }

    pub fn stance_remote<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, p: &Pose, now: u64) -> bool {
        if !rm.have_motion_shown || id == K_MIRROR_ID {
            return false;
        }
        let m = rm.motion_shown.motion;
        let ducking = (rm.motion_shown.bits & anim::MB_DUCK) != 0;
        let speed = p.vel[0].hypot(p.vel[1]);
        if m == anim::M_FALL {
            if rm.fall_since == 0 {
                rm.fall_since = now;
            }
        } else {
            rm.fall_since = 0;
        }
        if m == anim::M_RAGDOLL {
            if rm.ragdoll_since == 0 {
                rm.ragdoll_since = now;
            }
        } else {
            rm.ragdoll_since = 0;
        }
        let down_now = rm.ragdoll_since != 0
            && (now.wrapping_sub(rm.ragdoll_since) >= 250
                || (rm.bailed_at != 0 && now.wrapping_sub(rm.bailed_at) < 1000));
        if m == anim::M_PARACHUTE && rm.stance != 1 {
            let want: u8 = if (rm.motion_shown.bits & anim::MB_CHUTE_OPEN) != 0 { 2 } else { 1 };
            if rm.stance != 4 || rm.chute != want {
                if !self.ped_orders_ok(host, rm.ped) {
                    return false;
                }
                host.bb(id, if want == 2 { "chute-open" } else { "sky-dive" }, 0.0);
                if host.polish_chute(rm.ped, want as i32) {
                    if rm.stance != 4 {
                        self.clear_to(
                            host,
                            id,
                            rm,
                            4,
                            if want == 2 { "opens its parachute: TASK_PARACHUTE" } else { "free falls: TASK_SKY_DIVE" },
                            now,
                        );
                    } else {
                        host.log(format!("stance: player {} ({}) opens its parachute: TASK_PARACHUTE", id, rm.name));
                    }
                    rm.chute = want;
                } else {
                    return false;
                }
            }
            host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
            host.set_entity_heading(rm.ped, p.heading);
            return true;
        }
        if rm.stance == 4 {
            if self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "chute-end", 0.0);
                host.clear_ped_tasks(rm.ped);
            }
            rm.chute = 0;
            self.clear_to(host, id, rm, 0, "lands (parachute over)", now);
            return false;
        }
        let scen = host.scenario_for(id);
        if rm.stance == 5 {
            if scen != 0 && scen == rm.scenario && speed < 1.0 {
                return true;
            }
            if self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "scenario-end", 0.0);
                host.clear_ped_tasks(rm.ped);
            }
            rm.scenario = 0;
            self.clear_to(host, id, rm, 0, "scenario over", now);
            return false;
        }
        if scen != 0 && rm.stance == 0 && m <= anim::M_WALK && speed < 0.5 {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "scenario", 0.0);
            host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
            host.set_entity_heading(rm.ped, p.heading);
            if !host.scenario_start(rm.ped, scen) {
                return false;
            }
            rm.scenario = scen;
            let why = format!("scenario 0x{:08X}: TASK_START_SCENARIO_IN_PLACE_HASH", scen);
            self.clear_to(host, id, rm, 5, &why, now);
            return true;
        }
        if rm.stance == 10 || rm.stance == 0 {
            let stands = m <= anim::M_WALK && !rm.dead;
            let orders = self.ped_orders_ok(host, rm.ped);
            let what = host.emote_copy(id, rm, rm.stance == 10, orders && stands && speed < 0.5, orders && stands && speed < 2.0, now);
            if what == emote::Do::Play && rm.stance == 0 {
                host.bb(id, "emote", 0.0);
                self.clear_to(host, id, rm, 10, "plays an animation of a resource", now);
            }
            if what == emote::Do::Stop || what == emote::Do::Over {
                host.bb(id, "emote-end", 0.0);
                self.clear_to(host, id, rm, 0, "its animation is over", now);
                return false;
            }
            if rm.stance == 10 {
                let c = coords(host, rm.ped);
                let dx = c[0] - p.pos[0];
                let dy = c[1] - p.pos[1];
                let dz = c[2] - p.pos[2];
                if orders && dx * dx + dy * dy + dz * dz > 0.25 {
                    host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                    host.set_entity_heading(rm.ped, p.heading);
                }
                return true;
            }
        }
        let on_ladder = self.cfg.ladder_sync && (rm.motion_shown.bits & anim::MB_LADDER) != 0;
        if rm.stance == 6 {
            let held = now.wrapping_sub(rm.stance_at);
            if rm.ladder_took < 0 && held >= 300 {
                let on = host.guarded_on_ladder(rm.ped).unwrap_or(false);
                rm.ladder_took = if on { 1 } else { 0 };
                if self.ladder_lines < 40 {
                    self.ladder_lines += 1;
                    host.log(format!(
                        "ladder: player {} ({}): the copy {}{}",
                        id,
                        rm.name,
                        if on {
                            "is on the ladder (TASK_CLIMB_LADDER took): its animation plays"
                        } else {
                            "is not on the ladder: put at its pose while its player climbs"
                        },
                        if self.ladder_lines == 40 { " (last ladder line)" } else { "" }
                    ));
                }
            }
            let c = coords(host, rm.ped);
            let off = ((c[0] - p.pos[0]) * (c[0] - p.pos[0])
                + (c[1] - p.pos[1]) * (c[1] - p.pos[1])
                + (c[2] - p.pos[2]) * (c[2] - p.pos[2]))
                .sqrt();
            if on_ladder && held < 60000 {
                if rm.ladder_took == 0 || off > 1.5 {
                    host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                    host.set_entity_heading(rm.ped, p.heading);
                }
                return true;
            }
            if off > 1.0 {
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
            }
            let why = format!("off the ladder, {:.1} m off its pose{}", off, if off > 1.0 { ": placed" } else { "" });
            self.clear_to(host, id, rm, 0, &why, now);
            return false;
        }
        if on_ladder && (rm.stance == 0 || rm.stance == 3) {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "ladder", 0.0);
            host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
            host.set_entity_heading(rm.ped, p.heading);
            host.set_entity_velocity(rm.ped, [0.0, 0.0, 0.0]);
            host.clear_ped_tasks(rm.ped);
            if !host.guarded_ladder_task(rm.ped, p.pos) {
                if !self.ladder_said {
                    host.log("ladder: TASK_CLIMB_LADDER failed (guarded): copies follow their pose on ladders".to_string());
                }
                self.ladder_said = true;
            }
            rm.ladder_took = -1;
            self.clear_to(host, id, rm, 6, "gets on a ladder: placed there, TASK_CLIMB_LADDER", now);
            return true;
        }
        let diving = m == anim::M_SWIM && (rm.motion_shown.bits & anim::MB_UNDER) != 0;
        if rm.stance == 7 {
            if diving {
                let moving = speed >= 0.3 || p.vel[2].abs() >= 0.3;
                let st = if moving { K_DIVE_SWIM } else { K_DIVE_IDLE };
                if (st != rm.dive_state || now.wrapping_sub(rm.dive_at) >= 1500) && self.ped_orders_ok(host, rm.ped) {
                    host.force_motion_state(rm.ped, st);
                    rm.dive_state = st;
                    rm.dive_at = now;
                }
                if rm.dive_check_at != 0 && now >= rm.dive_check_at {
                    rm.dive_check_at = 0;
                    let read = host.guarded_under_water(rm.ped);
                    let z = coords(host, rm.ped)[2];
                    if self.dive_lines < 30 {
                        self.dive_lines += 1;
                        let what = match read {
                            None => "could not be read (guarded)",
                            Some(true) => "is under water, diving",
                            Some(false) => "is NOT under water 700 ms on",
                        };
                        host.log(format!(
                            "dive: player {} ({}): its copy {} (copy at z {:.2}, its pose {:.2}){}",
                            id,
                            rm.name,
                            what,
                            z,
                            p.pos[2],
                            if self.dive_lines == 30 { " (last dive line)" } else { "" }
                        ));
                    }
                }
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.set_entity_heading(rm.ped, p.heading);
                host.set_entity_velocity(rm.ped, p.vel);
                return true;
            }
            let swimming = m == anim::M_SWIM;
            if swimming && self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "dive-end", 0.0);
                host.force_motion_state(rm.ped, K_TREAD_WATER);
            }
            rm.dive_state = 0;
            rm.dive_check_at = 0;
            self.clear_to(
                host,
                id,
                rm,
                0,
                if swimming { "surfaces: MotionState_Swimming_TreadWater" } else { "out of the water" },
                now,
            );
            return false;
        }
        if diving && rm.stance == 0 {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "dive", 0.0);
            host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
            host.set_entity_heading(rm.ped, p.heading);
            host.clear_ped_tasks(rm.ped);
            let moving = speed >= 0.3 || p.vel[2].abs() >= 0.3;
            rm.dive_state = if moving { K_DIVE_SWIM } else { K_DIVE_IDLE };
            host.force_motion_state(rm.ped, rm.dive_state);
            rm.dive_at = now;
            rm.dive_check_at = now + 700;
            self.clear_to(
                host,
                id,
                rm,
                7,
                if moving { "dives: MotionState_Diving_Swim" } else { "dives: MotionState_Diving_Idle" },
                now,
            );
            return true;
        }
        if rm.stance == 1 {
            if down_now && now.wrapping_sub(rm.stance_at) < 30000 {
                if rm.down_took < 0 && now.wrapping_sub(rm.stance_at) >= 400 {
                    rm.down_took = if host.ped_ragdoll(rm.ped) { 1 } else { 0 };
                    if self.down_lines < 30 {
                        self.down_lines += 1;
                        host.log(format!(
                            "stance: player {} ({}): its copy {}{}",
                            id,
                            rm.name,
                            if rm.down_took != 0 {
                                "is down (ragdoll)"
                            } else {
                                "is not in a ragdoll 400 ms after TASK_KNOCKED_OUT"
                            },
                            if self.down_lines == 30 { " (last such line)" } else { "" }
                        ));
                    }
                }
                let c = coords(host, rm.ped);
                let off = (c[0] - p.pos[0]).hypot(c[1] - p.pos[1]);
                if off > 2.5 && now.wrapping_sub(rm.up_at) >= 1000 {
                    rm.up_at = now;
                    host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                    rm.down_again = now + 100;
                }
                if rm.down_again != 0 && now >= rm.down_again {
                    rm.down_again = 0;
                    if !host.ped_ragdoll(rm.ped) && self.ped_orders_ok(host, rm.ped) {
                        host.clear_ped_tasks_immediately(rm.ped);
                        host.task_knocked_out(rm.ped, -1, true);
                        host.log(format!(
                            "stance: player {} ({}): its copy stood up when put at its pose: down again",
                            id, rm.name
                        ));
                    }
                }
                return true;
            }
            rm.down_took = -1;
            rm.down_again = 0;
            rm.up_at = now;
            if self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "get-up", 0.0);
                host.task_knocked_out_set_duration(rm.ped, 0);
                host.clear_ped_tasks(rm.ped);
                host.set_ped_can_ragdoll(rm.ped, false);
            }
            self.clear_to(host, id, rm, 0, "gets up (knocked out ended, ragdoll off again)", now);
            return false;
        }
        let falling_now = m == anim::M_FALL;
        if rm.stance == 8 {
            let held = now.wrapping_sub(rm.stance_at);
            let c = coords(host, rm.ped);
            let off = ((c[0] - p.pos[0]) * (c[0] - p.pos[0])
                + (c[1] - p.pos[1]) * (c[1] - p.pos[1])
                + (c[2] - p.pos[2]) * (c[2] - p.pos[2]))
                .sqrt();
            if falling_now && held < 15000 {
                if rm.fall_took < 0 && held >= 250 {
                    let read = host.guarded_airborne(rm.ped);
                    let air = read.unwrap_or(false);
                    rm.fall_took = if air { 1 } else { 0 };
                    if self.fall_lines < 30 {
                        self.fall_lines += 1;
                        let what = match read {
                            None => "could not be read (guarded)",
                            Some(true) => "falls itself",
                            Some(false) => "is NOT in the air",
                        };
                        host.log(format!(
                            "fall: player {} ({}): its copy {} 250 ms on ({:.1} m off its pose){}",
                            id,
                            rm.name,
                            what,
                            off,
                            if self.fall_lines == 30 { " (last fall line)" } else { "" }
                        ));
                    }
                }
                if off > 3.0 && now.wrapping_sub(rm.fall_placed_at) >= 500 && self.ped_orders_ok(host, rm.ped) {
                    rm.fall_placed_at = now;
                    host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                    host.set_entity_heading(rm.ped, p.heading);
                    host.set_entity_velocity(rm.ped, p.vel);
                    host.force_ped_update(rm.ped);
                }
                return true;
            }
            if off > 1.5 && self.ped_orders_ok(host, rm.ped) {
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.force_ped_update(rm.ped);
            }
            let why = format!(
                "lands ({:.1} s falling), {:.1} m off its pose{}",
                held as f32 / 1000.0,
                off,
                if off > 1.5 { ": placed" } else { "" }
            );
            self.clear_to(host, id, rm, 0, &why, now);
            return false;
        }
        if falling_now && rm.stance == 0 {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "fall", 0.0);
            let air = host.guarded_airborne(rm.ped).unwrap_or(false);
            if !air {
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.set_entity_heading(rm.ped, p.heading);
                host.set_entity_velocity(rm.ped, p.vel);
                host.force_ped_update(rm.ped);
            }
            rm.fall_took = -1;
            rm.fall_placed_at = now;
            self.clear_to(
                host,
                id,
                rm,
                8,
                if air {
                    "falls (in the air already): left to fall and land"
                } else {
                    "falls: put at its pose with its player's speed"
                },
                now,
            );
            return true;
        }
        if rm.stance == 0 && rm.up_at != 0 && !down_now && now > rm.up_at {
            let lies = host.ped_ragdoll(rm.ped);
            if lies && now.wrapping_sub(rm.up_at) < 1500 {
                return true;
            }
            if now.wrapping_sub(rm.up_at) < 5000 && self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "up", 0.0);
                host.clear_ped_tasks_immediately(rm.ped);
                rm.ps_at = 0;
                rm.follow.last_issued = 0;
                rm.follow.last_task = 0;
                if lies {
                    host.log(format!(
                        "stance: player {} ({}): its copy still lay 1.5 s after getting up: stood up at once",
                        id, rm.name
                    ));
                }
            }
            rm.up_at = 0;
        }
        if down_now && rm.stance == 0 {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "knocked-out", 0.0);
            let c = coords(host, rm.ped);
            let off = ((c[0] - p.pos[0]) * (c[0] - p.pos[0])
                + (c[1] - p.pos[1]) * (c[1] - p.pos[1])
                + (c[2] - p.pos[2]) * (c[2] - p.pos[2]))
                .sqrt();
            let speed3 = (speed * speed + p.vel[2] * p.vel[2]).sqrt();
            let ds = anim::down_start(off, speed3);
            if ds.place {
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.set_entity_heading(rm.ped, p.heading);
                host.force_ped_update(rm.ped);
            }
            host.set_ped_can_ragdoll(rm.ped, true);
            host.task_knocked_out(rm.ped, -1, true);
            if ds.thrown {
                host.set_entity_velocity(rm.ped, p.vel);
            }
            let why = format!(
                "{}: TASK_KNOCKED_OUT ({:.1} m off{}, {:.1} m/s{})",
                if m == anim::M_RAGDOLL { "goes down (ragdoll)" } else { "goes down (falling over 1 s)" },
                off,
                if ds.place { ": placed" } else { "" },
                speed3,
                if ds.thrown { ": thrown with it" } else { "" }
            );
            self.clear_to(host, id, rm, 1, &why, now);
            return true;
        }
        let in_cover = m == anim::M_COVER;
        if rm.stance == 9 {
            let held = now.wrapping_sub(rm.stance_at);
            if rm.cover_took < 0 && held >= 400 {
                let inside = host.guarded_in_cover(rm.ped).unwrap_or(false);
                rm.cover_took = if inside { 1 } else { 0 };
                if self.cover_lines < 40 {
                    self.cover_lines += 1;
                    host.log(format!(
                        "cover: player {} ({}): the copy {}{}",
                        id,
                        rm.name,
                        if inside {
                            "is in cover (TASK_PUT_PED_DIRECTLY_INTO_COVER took)"
                        } else {
                            "is not in cover 400 ms after TASK_PUT_PED_DIRECTLY_INTO_COVER"
                        },
                        if self.cover_lines == 40 { " (last such line)" } else { "" }
                    ));
                }
            }
            if in_cover && held < 300000 {
                let c = coords(host, rm.ped);
                if (c[0] - p.pos[0]).hypot(c[1] - p.pos[1]) > 1.5
                    && now.wrapping_sub(rm.cover_put_at) >= 1000
                    && self.ped_orders_ok(host, rm.ped)
                {
                    rm.cover_put_at = now;
                    host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                    host.set_entity_heading(rm.ped, p.heading);
                    host.guarded_cover_task(rm.ped, p.pos);
                }
                return true;
            }
            if self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "cover-end", 0.0);
                host.clear_ped_tasks(rm.ped);
            }
            self.clear_to(host, id, rm, 0, "leaves cover", now);
            return false;
        }
        if in_cover && rm.stance == 0 {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "cover", 0.0);
            host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
            host.set_entity_heading(rm.ped, p.heading);
            host.clear_ped_tasks(rm.ped);
            if !host.guarded_cover_task(rm.ped, p.pos) {
                if !self.cover_said {
                    host.log("cover: TASK_PUT_PED_DIRECTLY_INTO_COVER failed (guarded): copies are not put into cover".to_string());
                }
                self.cover_said = true;
                return false;
            }
            rm.cover_took = -1;
            rm.cover_put_at = now;
            self.clear_to(host, id, rm, 9, "takes cover: placed there, TASK_PUT_PED_DIRECTLY_INTO_COVER", now);
            return true;
        }
        if rm.stance == 3 {
            let held = now.wrapping_sub(rm.stance_at);
            let climbing = (m == anim::M_CLIMB || held < 600) && held < 3000;
            if !rm.climb_given && held >= 40 {
                rm.climb_given = true;
                host.task_climb(rm.ped, false);
            }
            if self.cfg.climb_follow == 2 && rm.climb_took < 0 && held >= 250 {
                let c = host.ped_climbing(rm.ped) || host.ped_vaulting(rm.ped);
                rm.climb_took = if c { 1 } else { 0 };
                if self.climb_lines < 40 {
                    self.climb_lines += 1;
                    host.log(format!(
                        "climb: player {} ({}): the copy {}{}",
                        id,
                        rm.name,
                        if c {
                            "climbs (TASK_CLIMB took): its animation plays"
                        } else {
                            "does not climb: put at its pose while its player climbs"
                        },
                        if self.climb_lines == 40 { " (last climb line)" } else { "" }
                    ));
                }
            }
            let follow = self.cfg.climb_follow == 1 || (self.cfg.climb_follow == 2 && rm.climb_took == 0);
            if follow && climbing {
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.set_entity_heading(rm.ped, p.heading);
                return true;
            }
            if self.cfg.climb_follow == 2 && rm.climb_took != 0 {
                let still = host.ped_climbing(rm.ped) || host.ped_vaulting(rm.ped);
                if (climbing || still) && held < 3000 {
                    return true;
                }
                let c = coords(host, rm.ped);
                let off = ((c[0] - p.pos[0]) * (c[0] - p.pos[0])
                    + (c[1] - p.pos[1]) * (c[1] - p.pos[1])
                    + (c[2] - p.pos[2]) * (c[2] - p.pos[2]))
                    .sqrt();
                if off > 1.0 {
                    host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                }
                let why = format!("climb done, {:.1} m off its pose{}", off, if off > 1.0 { ": placed" } else { "" });
                self.clear_to(host, id, rm, 0, &why, now);
                return false;
            }
            if self.cfg.climb_follow == 0 && held < 1500 {
                return true;
            }
            if climbing && self.cfg.climb_follow == 2 {
                return true;
            }
            self.clear_to(host, id, rm, 0, "climb done", now);
            return false;
        }
        if self.cfg.climb_sync && m == anim::M_CLIMB && rm.prev_motion != anim::M_CLIMB && !on_ladder {
            rm.prev_motion = m;
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "climb", 0.0);
            if self.cfg.climb_follow == 2 {
                host.set_entity_coords_no_offset(rm.ped, p.pos, false, false, false, -1.0);
                host.set_entity_velocity(rm.ped, [0.0, 0.0, 0.0]);
            }
            host.set_entity_heading(rm.ped, p.heading);
            rm.climb_given = self.cfg.climb_follow != 2;
            if rm.climb_given {
                host.task_climb(rm.ped, false);
            } else {
                host.task_stand_still(rm.ped, 100);
            }
            rm.climb_took = -1;
            self.clear_to(
                host,
                id,
                rm,
                3,
                if self.cfg.climb_follow == 2 {
                    "climbs: placed at take-off, TASK_CLIMB next"
                } else if self.cfg.climb_follow == 1 {
                    "climbs: TASK_CLIMB, put at its pose while it climbs"
                } else {
                    "climbs: TASK_CLIMB"
                },
                now,
            );
            return true;
        }
        rm.prev_motion = m;
        if self.cfg.duck_sync && rm.crouch_task != 2 {
            let want = ducking && m <= anim::M_WALK && speed < 3.0;
            if want != rm.crouch_task_on {
                if !self.ped_orders_ok(host, rm.ped) {
                    return false;
                }
                if want && rm.crouch_task == 0 {
                    rm.crouch_head_before = 0.0;
                    if rm.crouch_bone == -2 {
                        host.find_head_bone(rm.ped, &mut rm.crouch_bone, false);
                    }
                    if let Some(v) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                        rm.crouch_head_before = v;
                    }
                    rm.crouch_verify = crouch::Verify::default();
                    rm.crouch_task_check_at = now + 700;
                    rm.crouch_task_check_until = now + 1400;
                }
                if !want {
                    rm.crouch_task_check_at = 0;
                }
                host.bb(id, if want { "crouch-task" } else { "crouch-task-end" }, 0.0);
                host.task_set_crouch_movement(rm.ped, want);
                rm.crouch_task_on = want;
                host.log(format!(
                    "duck: player {} ({}) {}: TASK_SET_CROUCH_MOVEMENT",
                    id,
                    rm.name,
                    if want { "crouches" } else { "stands up" }
                ));
            }
            if rm.crouch_task == 0 && rm.crouch_task_check_at != 0 && now >= rm.crouch_task_check_at {
                rm.crouch_task_check_at = 0;
                let mut after = 0.0f32;
                let mut read = false;
                if rm.crouch_head_before > 0.0 {
                    if let Some(v) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                        after = v;
                        read = true;
                    }
                }
                let evidence = rm.crouch_verify.step(read, rm.crouch_head_before, after);
                if evidence == crouch::Evidence::Pending && now + 100 <= rm.crouch_task_check_until {
                    rm.crouch_task_check_at = now + 100;
                } else if evidence != crouch::Evidence::Pending {
                    let low = evidence == crouch::Evidence::Lowered;
                    host.log(format!(
                        "duck: player {} ({}): TASK_SET_CROUCH_MOVEMENT {} its copy's head ({:.2} m over it before, {:.2} after){}",
                        id,
                        rm.name,
                        if low { "lowered" } else { "did NOT lower" },
                        rm.crouch_head_before,
                        after,
                        if low { "" } else { ": the crouched motion states from here" }
                    ));
                    rm.crouch_verify = crouch::Verify::default();
                    if low {
                        rm.crouch_task = 1;
                    } else {
                        rm.crouch_task = 2;
                        if self.ped_orders_ok(host, rm.ped) {
                            host.task_set_crouch_movement(rm.ped, false);
                        }
                        rm.crouch_task_on = false;
                        rm.crouch_state = 0;
                    }
                }
            }
            if rm.crouch_task != 2 {
                return false;
            }
        }
        if self.cfg.duck_sync && rm.crouch_way < 2 {
            if rm.stance == 2 {
                self.clear_to(host, id, rm, 0, "stands up (crouched motion from here)", now);
            }
            let want = ducking && m <= anim::M_WALK && speed < 3.0;
            let moving = speed >= 0.3;
            let mut st: u32 = 0;
            if want {
                st = if rm.crouch_way == 0 {
                    if moving { K_CROUCH_WALK } else { K_CROUCH_IDLE }
                } else if moving {
                    K_STEALTH_WALK
                } else {
                    K_STEALTH_IDLE
                };
            }
            let mut renew = st != 0 && st == rm.crouch_state && now.wrapping_sub(rm.crouch_at) >= 1500;
            if renew && rm.crouch_checked {
                if rm.crouch_head_before > 0.0 {
                    if let Some(head) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                        if rm.crouch_head_before - head >= 0.2 {
                            renew = false;
                            rm.crouch_at = now;
                        }
                    } else if now.wrapping_sub(rm.crouch_at) < 6000 {
                        renew = false;
                    }
                } else if now.wrapping_sub(rm.crouch_at) < 6000 {
                    renew = false;
                }
            }
            if st != rm.crouch_state || renew {
                if !self.ped_orders_ok(host, rm.ped) {
                    return false;
                }
                if st != 0 && rm.crouch_state == 0 {
                    rm.crouch_head_before = 0.0;
                    if rm.crouch_bone == -2 {
                        host.find_head_bone(rm.ped, &mut rm.crouch_bone, false);
                    }
                    if let Some(v) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                        rm.crouch_head_before = v;
                    }
                    rm.crouch_verify = crouch::Verify::default();
                    rm.crouch_check_at = if rm.crouch_checked { 0 } else { now + 700 };
                    rm.crouch_check_until = now + 1400;
                    host.log(format!(
                        "duck: player {} ({}) crouches: {}",
                        id,
                        rm.name,
                        if rm.crouch_way == 0 { "MotionState_Crouch" } else { "MotionState_Stealth" }
                    ));
                }
                let give = if st != 0 {
                    st
                } else if moving {
                    0xD827C3DB
                } else {
                    0x9072A713
                };
                if st != 0 || rm.crouch_state != 0 {
                    host.bb(id, if st != 0 { "crouch-motion" } else { "crouch-end" }, 0.0);
                    host.force_motion_state(rm.ped, give);
                }
                if st == 0 && rm.crouch_state != 0 {
                    rm.crouch_check_at = 0;
                    host.log(format!("duck: player {} ({}) stands up", id, rm.name));
                }
                rm.crouch_state = st;
                rm.crouch_at = now;
            }
            if rm.crouch_check_at != 0 && now >= rm.crouch_check_at {
                rm.crouch_check_at = 0;
                let mut after = 0.0f32;
                let mut read = false;
                if rm.crouch_head_before > 0.0 {
                    if let Some(v) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                        after = v;
                        read = true;
                    }
                }
                let evidence = rm.crouch_verify.step(read, rm.crouch_head_before, after);
                if evidence == crouch::Evidence::Pending && now + 100 <= rm.crouch_check_until {
                    rm.crouch_check_at = now + 100;
                } else if evidence != crouch::Evidence::Pending {
                    let low = evidence == crouch::Evidence::Lowered;
                    host.log(format!(
                        "duck: player {} ({}): {} {} its copy's head ({:.2} m over it before, {:.2} after){}",
                        id,
                        rm.name,
                        if rm.crouch_way == 0 { "MotionState_Crouch" } else { "MotionState_Stealth" },
                        if low { "lowered" } else { "did NOT lower" },
                        rm.crouch_head_before,
                        after,
                        if low {
                            ""
                        } else if rm.crouch_way == 0 {
                            ": MotionState_Stealth next"
                        } else {
                            ": TASK_DUCK while still from here"
                        }
                    ));
                    if low {
                        rm.crouch_checked = true;
                    } else {
                        rm.crouch_way += 1;
                        rm.crouch_state = 0;
                    }
                }
            }
            return false;
        }
        let duck_still = ducking && m <= anim::M_WALK && speed < 0.3;
        if rm.stance == 2 {
            if !duck_still {
                if self.ped_orders_ok(host, rm.ped) {
                    host.bb(id, "duck-end", 0.0);
                    host.clear_ped_tasks(rm.ped);
                }
                self.clear_to(host, id, rm, 0, "stands up", now);
                return false;
            }
            if now >= rm.duck_renew && self.ped_orders_ok(host, rm.ped) {
                host.task_duck(rm.ped, 2600);
                rm.duck_renew = now + 2000;
            }
            if rm.duck_check_at != 0 && now >= rm.duck_check_at {
                rm.duck_check_at = 0;
                if rm.duck_head_before > 0.0 {
                    if let Some(after) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                        let said = self.duck_said;
                        self.duck_said += 1;
                        if said < 20 {
                            host.log(format!(
                                "duck: player {} ({}): TASK_DUCK {} its copy's head ({:.2} m over it before, {:.2} after)",
                                id,
                                rm.name,
                                if rm.duck_head_before - after >= 0.2 { "lowered" } else { "did NOT lower" },
                                rm.duck_head_before,
                                after
                            ));
                        }
                    }
                }
            }
            return true;
        }
        if self.cfg.duck_sync && duck_still {
            if !self.ped_orders_ok(host, rm.ped) {
                return false;
            }
            host.bb(id, "duck", 0.0);
            rm.duck_head_before = 0.0;
            if let Some(v) = self.guarded_head_offset(host, rm.ped, rm.crouch_bone) {
                rm.duck_head_before = v;
            }
            rm.duck_check_at = now + 800;
            host.task_duck(rm.ped, 2600);
            rm.duck_renew = now + 2000;
            self.clear_to(host, id, rm, 2, "ducks: TASK_DUCK 2600 ms", now);
            return true;
        }
        false
    }
    pub fn melee_now<H: Host>(&mut self, host: &mut H, p: Ped, give: u32) -> MeleeNow {
        let m = MeleeNow::default();
        let base = host.game_base();
        if self.melee_moves < 0 {
            self.melee_moves = 0;
            if base == 0 {
                host.log("melee: moves: off (no game image)".to_string());
                return m;
            }
            let fns: [&GameFn; 2] = [&K_PED_PARTS[0], &K_MELEE_TASK_FN];
            for f in fns.iter() {
                if !host.head_matches(f.rva) {
                    let head = host.head_text(f.rva);
                    host.log(format!(
                        "melee: moves: off: the {} at +0x{:X} is not what the dump has ({}); our moves are not sent",
                        f.what, f.rva, head
                    ));
                    return m;
                }
            }
            self.melee_moves = 1;
            host.log("melee: moves: on (the 2 functions match the dump): each move we start in a fight is sent".to_string());
        }
        if self.melee_moves != 1 {
            return m;
        }
        let id = host.ped_id(p);
        if (id & 0x3E0000) != 0x60000 {
            return m;
        }
        match host.guarded_melee_move(base, id, give) {
            Some(v) => v,
            None => {
                self.melee_moves = 0;
                host.log("melee: moves: reading our move failed (guarded): off for this session".to_string());
                MeleeNow::default()
            }
        }
    }

    fn move_line<H: Host>(&mut self, host: &mut H, id: u16, rm: &Remote, mv: u32, what: &str, ms: u64) {
        if self.move_stats.lines >= 300 {
            return;
        }
        self.move_stats.lines += 1;
        host.log(format!(
            "melee: player {} ({}) move 0x{:08X}: {} after {} ms ({} tried: {} played, {} not)",
            id, rm.name, mv, what, ms, self.move_stats.tried, self.move_stats.played, self.move_stats.not_played
        ));
    }

    fn melee_move_missed(&mut self, rm: &mut Remote, now: u64) {
        self.move_stats.not_played += 1;
        rm.move_misses += 1;
        let since = if rm.frozen_at != 0 {
            now.wrapping_sub(rm.frozen_at)
        } else {
            anim::K_FROZEN_REMAKE_MS
        };
        rm.frozen = !rm.dead && anim::frozen_copy(rm.struck, rm.move_misses, since);
    }

    pub fn melee_move_remote<H: Host>(&mut self, host: &mut H, rm: &mut Remote, mv: u32, clips: u32, now: u64) {
        if mv == 0 {
            return;
        }
        rm.moves_heard = true;
        let my = host.my_id();
        if self.move_stats.broken
            || (rm.melee.target as i32 == my
                && (now < rm.melee_hold_until || self.grab_moves.contains(&mv)))
        {
            return;
        }
        if rm.move_want != 0 && rm.move_asks > 1 {
            self.melee_move_missed(rm, now);
        } else if rm.move_want != 0 {
            self.move_stats.not_played += 1;
        }
        self.move_stats.tried += 1;
        rm.move_want = mv;
        rm.move_clips = clips;
        rm.move_at = now;
        rm.move_asks = 0;
    }

    pub fn melee_target<H: Host>(&mut self, host: &mut H, rm: &Remote) -> (Entity, bool) {
        if rm.melee.target == 0 {
            return (0, false);
        }
        let my = host.my_id();
        if rm.melee.target as i32 == my && my >= 0 {
            return (host.player_ped_id(), false);
        }
        let mut person = false;
        let mut target: Entity = 0;
        let mut found = false;
        if let Some(r) = host.remote(rm.melee.target) {
            if (r.kind == ENTITY_PLAYER || (self.cfg.melee_npc && r.kind == ENTITY_PED)) && r.spawned {
                target = r.ped;
                person = r.kind == ENTITY_PED;
                found = true;
            }
        }
        if !found && self.cfg.melee_npc {
            target = host.npc_ref(rm.melee.target);
            if target != 0 {
                person = true;
            }
        }
        if target != 0 && host.entity_exists(target) {
            (target, person)
        } else {
            (0, person)
        }
    }

    pub fn melee_let_go<H: Host>(&mut self, host: &mut H, rm: &mut Remote) {
        if self.ped_orders_ok(host, rm.ped) {
            host.clear_ped_tasks(rm.ped);
        }
        rm.melee_tasked = 0;
        rm.follow.last_issued = 0;
        rm.follow.last_task = 0;
        rm.follow.standing = false;
    }

    pub fn melee_move_frame<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, now: u64) {
        if rm.kind != ENTITY_PLAYER {
            return;
        }
        if !rm.spawned || !host.entity_exists(rm.ped) {
            rm.move_want = 0;
            rm.move_playing = 0;
            return;
        }
        let give = rm.move_clips;
        let m = self.melee_now(host, rm.ped, give);
        let cur = m.mv;
        if anim::own_move(cur, m.reaction, rm.move_want, rm.move_playing, rm.melee_tasked != 0)
            && self.ped_orders_ok(host, rm.ped)
        {
            host.clear_ped_tasks_immediately(rm.ped);
            rm.move_playing = 0;
            self.melee_let_go(host, rm);
        }
        if cur == 0 || !m.reaction {
            rm.reacts_at = 0;
        } else if rm.reacts_at == 0 {
            rm.reacts_at = now;
        }
        if rm.reacts_at != 0 {
            rm.struck = true;
        }
        if rm.move_playing != 0
            && rm.move_want == 0
            && anim::move_over(rm.move_playing, cur, now.wrapping_sub(rm.move_play_at))
        {
            rm.move_playing = 0;
            self.melee_let_go(host, rm);
        }
        if rm.move_want == 0 {
            return;
        }
        let plays = match host.guarded_plays_move(rm.ped, rm.move_want) {
            Some(v) => v,
            None => {
                self.move_stats.broken = true;
                rm.move_want = 0;
                host.log("melee: IS_PED_PERFORMING_MELEE_ACTION failed (guarded): the others' moves are not played for this session".to_string());
                return;
            }
        };
        let orders = self.ped_orders_ok(host, rm.ped);
        let todo = anim::move_step(
            plays,
            cur,
            rm.move_asks,
            now.wrapping_sub(rm.move_at),
            now.wrapping_sub(rm.move_ask_at),
            orders,
        );
        match todo {
            anim::MoveDo::Plays => {
                self.move_stats.played += 1;
                self.move_line(host, id, rm, rm.move_want, "its copy plays it", now.wrapping_sub(rm.move_at));
                rm.move_playing = rm.move_want;
                rm.move_play_at = now;
                rm.move_want = 0;
                rm.melee_tasked = 0;
                rm.struck = false;
                rm.move_misses = 0;
                return;
            }
            anim::MoveDo::TooLate => {
                self.melee_move_missed(rm, now);
                self.move_line(
                    host,
                    id,
                    rm,
                    rm.move_want,
                    "its copy does not play it",
                    now.wrapping_sub(rm.move_at),
                );
                rm.move_want = 0;
                return;
            }
            anim::MoveDo::Wait => return,
            _ => {}
        }
        let my = host.my_id();
        if rm.melee.target as i32 == my && !self.cfg.melee_at_us && !self.melee_strikes_us(host, rm, now) {
            rm.move_want = 0;
            return;
        }
        if todo == anim::MoveDo::CutAndTell {
            host.clear_ped_tasks_immediately(rm.ped);
            rm.melee_tasked = 0;
            rm.move_playing = 0;
        }
        let (mut target, person) = self.melee_target(host, rm);
        if target != 0 && host.entity_dead(target) {
            target = 0;
        }
        if person {
            host.npc_shield(rm.melee.target, now + 2500);
        }
        if rm.melee.target as i32 == my && !self.cfg.melee_at_us {
            host.set_ped_relationship_group_hash(rm.ped, K_CIV_GROUP);
        }
        if rm.move_asks == 0 && arm::normalize(rm.melee.weapon) == 0 && arm::normalize(rm.weapon) == 0 {
            host.guarded_set_weapon(rm.ped, arm::UNARMED as u64);
        }
        rm.move_asks += 1;
        rm.move_ask_at = now;
        if !host.guarded_put_move(rm.ped, target, rm.move_want) {
            self.move_stats.broken = true;
            rm.move_want = 0;
            host.log("melee: TASK_PUT_PED_DIRECTLY_INTO_MELEE failed (guarded): the others' moves are not played for this session".to_string());
        }
    }

    pub fn melee_slide<H: Host>(&mut self, host: &mut H, rm: &mut Remote, pose: [f32; 3], now: u64) {
        let dt = if now > rm.move_slid_at && now.wrapping_sub(rm.move_slid_at) < 100 {
            now.wrapping_sub(rm.move_slid_at) as f32 / 1000.0
        } else {
            0.016
        };
        rm.move_slid_at = now;
        let c = coords(host, rm.ped);
        let dx = pose[0] - c[0];
        let dy = pose[1] - c[1];
        let d = dx.hypot(dy);
        if d < 0.02 || d > 3.0 {
            return;
        }
        let k = 1.0 - (-8.0 * dt).exp();
        host.set_entity_coords_no_offset(
            rm.ped,
            [c[0] + dx * k, c[1] + dy * k, c[2]],
            true,
            true,
            false,
            -1.0,
        );
    }

    pub fn net_of_ped<H: Host>(&mut self, host: &mut H, e: Entity) -> u16 {
        if e == 0 {
            return 0;
        }
        if e == host.player_ped_id() {
            let my = host.my_id();
            return if my >= 0 { my as u16 } else { 0 };
        }
        for (n, rm) in host.remotes() {
            if rm.kind == ENTITY_PLAYER && rm.spawned && rm.ped == e && n != K_MIRROR_ID {
                return n;
            }
        }
        if self.cfg.melee_npc {
            for (n, rm) in host.remotes() {
                if rm.kind == ENTITY_PED && rm.spawned && rm.ped == e {
                    return n;
                }
            }
            let n = host.npc_net_of(e);
            if n != 0 {
                return n;
            }
        }
        0
    }
    pub fn melee_ours<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        let my = host.my_id();
        if self.melee_broken || my < 0 {
            return;
        }
        let mut our = self.melee_now(host, me, 0);
        if our.reaction {
            for (_, rm) in host.remotes() {
                if self.melee_struck_us(&rm, now) {
                    our = MeleeNow::default();
                }
            }
        }
        let starts = self.melee.starts(our.mv, our.clips, now);
        if !starts && now.wrapping_sub(self.melee_last) < 100 {
            return;
        }
        self.melee_last = now;
        let (mut inside, t) = match host.guarded_melee(me) {
            Some(v) => v,
            None => {
                self.melee_broken = true;
                host.log("melee: IS_PED_IN_MELEE_COMBAT / GET_MELEE_TARGET_FOR_PED failed (guarded): punches are not sent".to_string());
                return;
            }
        };
        inside = inside || starts;
        let target = if inside { self.net_of_ped(host, t) } else { 0 };
        let mut action = 0u32;
        let move_now = if starts { our.mv } else { self.melee.last_move };
        let say = self.melee.look(inside, target, move_now, now, &mut action);
        if say == anim::Say::Nothing {
            return;
        }
        let mut m = anim::Melee::default();
        m.phase = if inside { 1 } else { 0 };
        m.target = target;
        m.action = action;
        m.clips = if action != 0 { our.clips } else { 0 };
        m.weapon = host.current_weapon(me);
        let c = coords(host, me);
        m.pos = c;
        host.push_event(anim::EVENT_MELEE, anim::melee_data(&m), now);
        self.melee_sent += 1;
        if m.action != 0 {
            self.melee_moves_sent += 1;
            if self.melee_moves_sent <= 100 {
                host.log(format!("melee: ours move 0x{:08X} ({} sent)", m.action, self.melee_moves_sent));
            }
        }
        if say == anim::Say::Again {
            return;
        }
        let what = if say == anim::Say::Changes {
            "changes target"
        } else if inside {
            "starts"
        } else {
            "ends"
        };
        let tgt = if target != 0 { format!("#{}", target) } else { "none".to_string() };
        let ent = if t != 0 { "known" } else { "none" };
        host.log(format!(
            "melee: ours {}, target {} (entity {}), weapon 0x{:X}",
            what, tgt, ent, m.weapon
        ));
    }

    pub fn melee_event<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, d: &[u8], now: u64) {
        let mut m = anim::Melee::default();
        if !anim::read_melee(d, &mut m) {
            return;
        }
        rm.moves_heard = rm.moves_heard || m.moves_come;
        if rm.melee_on && m.phase != 0 && m.target == rm.melee.target {
            rm.melee_at = now;
            rm.melee.weapon = m.weapon;
            self.melee_move_remote(host, rm, m.action, m.clips, now);
            return;
        }
        rm.melee_faced_said = false;
        let my = host.my_id();
        let what = if m.phase != 0 { "fights" } else { "stops fighting" };
        let target = if m.target != 0 {
            if m.target as i32 == my && my >= 0 {
                format!("#{} (us)", m.target)
            } else {
                format!("#{}", m.target)
            }
        } else {
            "none".to_string()
        };
        host.log(format!(
            "melee: player {} ({}) {}, target {}, weapon 0x{:X}",
            id, rm.name, what, target, m.weapon
        ));
        let was = rm.melee_on;
        rm.melee = m;
        rm.melee_on = m.phase != 0;
        rm.melee_at = now;
        if rm.melee_on && !was {
            rm.melee_since = now;
        }
        if rm.melee_tasked != 0 && rm.melee_on {
            rm.melee_tasked = 1;
        }
        if rm.melee_on {
            self.melee_move_remote(host, rm, m.action, m.clips, now);
        }
        if was && !rm.melee_on && rm.melee_tasked != 0 {
            if self.ped_orders_ok(host, rm.ped) {
                host.bb(id, "melee-end", 0.0);
                host.clear_ped_tasks(rm.ped);
            }
            rm.melee_tasked = 0;
            rm.follow.last_issued = 0;
            rm.follow.last_task = 0;
            rm.follow.standing = false;
            host.log(format!("melee: player {} ({}) tasks cleared: it follows its pose again", id, rm.name));
        }
        if !rm.melee_on {
            rm.melee_tasked = 0;
            rm.melee_leashed = false;
        }
    }

    pub fn guarded_melee_proof<H: Host>(&mut self, host: &mut H, p: Ped, is: &mut anim::BlowProof, new_ped: bool, want: bool) -> bool {
        let Some(proofs) = host.get_entity_proofs(p) else {
            return false;
        };
        let to = is.step(new_ped, want, (proofs & anim::K_MELEE_PROOF) != 0);
        if to >= 0 {
            let next = if to != 0 {
                proofs | anim::K_MELEE_PROOF
            } else {
                proofs & !anim::K_MELEE_PROOF
            };
            host.set_entity_proofs(p, next);
        }
        true
    }

    pub fn melee_proof<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) -> bool {
        if self.melee_proof.broken || me == 0 {
            return false;
        }
        let new_ped = me != self.melee_proof.who;
        let want = now < self.melee_proof.until;
        if self.melee_proof.is.due(new_ped, want) {
            let mut is = self.melee_proof.is;
            let ok = self.guarded_melee_proof(host, me, &mut is, new_ped, want);
            self.melee_proof.is = is;
            if !ok {
                self.melee_proof.broken = true;
                host.log("melee: SET_ENTITY_PROOFS failed (guarded): with little health a copy fighting us only faces us".to_string());
                return false;
            }
        }
        self.melee_proof.who = me;
        self.melee_proof.is.on
    }

    pub fn melee_strikes_us<H: Host>(&mut self, host: &mut H, rm: &mut Remote, now: u64) -> bool {
        let mv = if rm.move_want != 0 { rm.move_want } else { rm.move_playing };
        if mv == 0 || now < rm.melee_hold_until {
            return false;
        }
        let me = host.player_ped_id();
        self.melee_proof.until = now + anim::K_MELEE_PROOF_MS;
        let proof = self.melee_proof(host, me, now);
        let health = host.entity_health(me);
        if !anim::melee_at_us_safe(proof, health) {
            return false;
        }
        rm.strike_move = mv;
        rm.strike_at = now;
        true
    }

    pub fn melee_struck_us(&mut self, rm: &Remote, now: u64) -> bool {
        rm.strike_at != 0 && now.wrapping_sub(rm.strike_at) < 3000
    }

    pub fn melee_guard<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.melee_guard.on && me != self.melee_guard.who {
            self.melee_guard.on = false;
        }
        let want = !self.melee_guard.broken && now < self.melee_guard.until && me != 0 && !host.entity_dead(me);
        if want != self.melee_guard.on && me != 0 {
            if !host.guarded_immune(me, want) {
                self.melee_guard.broken = true;
                self.melee_guard.until = 0;
                host.log("melee: guard: SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP failed (guarded): copies fighting us only face us".to_string());
                return;
            }
            self.melee_guard.on = want;
            self.melee_guard.who = me;
            if self.melee_guard.lines < 20 {
                self.melee_guard.lines += 1;
                host.log(format!(
                    "melee: guard {}",
                    if want {
                        "on: a copy fires its own weapon; its bullets cannot hurt us here"
                    } else {
                        "off: civilians can hurt us again"
                    }
                ));
            }
        }
    }

    pub fn melee_watch<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        let proof = self.melee_proof(host, me, now);
        let mut any = false;
        for (_, rm) in host.remotes() {
            any = any || self.melee_struck_us(&rm, now);
        }
        if !any || me == 0 {
            return;
        }
        let mut grabbed = false;
        if !self.watch_broken {
            match host.guarded_grabbed(me) {
                Some(v) => grabbed = v,
                None => {
                    self.watch_broken = true;
                    host.log("melee: GET_PED_IS_BEING_GRAPPLED failed (guarded): copies fighting us only face us".to_string());
                }
            }
        }
        if !grabbed {
            self.held_since = 0;
        } else if self.held_since == 0 {
            self.held_since = now;
        }
        grabbed = grabbed && anim::grab_stops(proof, now.wrapping_sub(self.held_since));
        let health = host.entity_health(me);
        let low = !anim::melee_at_us_safe(proof, health);
        if !self.watch_broken && !grabbed && !low {
            return;
        }
        let ids: Vec<u16> = host.remotes().iter().map(|(id, _)| *id).collect();
        for id in ids {
            let Some(mut rm) = host.remote(id) else { continue };
            if !self.melee_struck_us(&rm, now) || !host.entity_exists(rm.ped) {
                continue;
            }
            if grabbed {
                self.grab_moves.insert(rm.strike_move);
                self.grabs += 1;
                let grabs = self.grabs;
                host.log(format!(
                    "melee: we are grabbed while player {} ({})'s copy fights us: it is stopped ({} so far)",
                    id, rm.name, grabs
                ));
            }
            rm.move_want = 0;
            rm.move_playing = 0;
            rm.strike_at = 0;
            if grabbed || self.watch_broken {
                rm.melee_hold_until = now + anim::K_GRAB_HOLD_MS;
            }
            host.clear_ped_tasks_immediately(rm.ped);
            rm.melee_tasked = 0;
            rm.follow.last_issued = 0;
            rm.follow.last_task = 0;
            rm.follow.standing = false;
            host.set_remote(id, rm);
        }
    }

    pub fn melee_remote<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, pose: [f32; 3], now: u64) -> bool {
        self.melee_move_frame(host, id, rm, now);
        if rm.reacts_at != 0 && rm.move_want == 0 && !rm.dead {
            let c = coords(host, rm.ped);
            if anim::reaction_cut(now.wrapping_sub(rm.reacts_at), (c[0] - pose[0]).hypot(c[1] - pose[1]))
                && self.ped_orders_ok(host, rm.ped)
            {
                host.clear_ped_tasks_immediately(rm.ped);
                rm.reacts_at = 0;
                self.melee_let_go(host, rm);
            }
        }
        if rm.move_playing != 0 && rm.move_want == 0 {
            self.melee_slide(host, rm, pose, now);
            return true;
        }
        if rm.move_want != 0 && rm.move_asks != 0 {
            return true;
        }
        if !rm.melee_on || rm.melee.target == 0 {
            return false;
        }
        if now.wrapping_sub(rm.melee_at) > 8000 {
            rm.melee_on = false;
            rm.move_want = 0;
            if rm.melee_tasked != 0 {
                self.melee_let_go(host, rm);
            }
            rm.melee_leashed = false;
            rm.follow.last_issued = 0;
            host.log(format!("melee: player {} ({}) no news for 8 s: stops fighting here", id, rm.name));
            return false;
        }
        let (target, person) = self.melee_target(host, rm);
        if person {
            host.npc_shield(rm.melee.target, now + 2500);
        }
        if target == 0 {
            return false;
        }
        let my = host.my_id();
        if rm.melee.target as i32 == my && !self.cfg.melee_at_us {
            if rm.melee_tasked != 0 {
                self.melee_let_go(host, rm);
            }
            let a = coords(host, rm.ped);
            let b = coords(host, target);
            if (b[0] - a[0]).hypot(b[1] - a[1]) < 4.0 {
                host.set_entity_heading(rm.ped, (-(b[0] - a[0])).atan2(b[1] - a[1]));
            }
            if !rm.melee_faced_said {
                rm.melee_faced_said = true;
                host.log(format!(
                    "melee: player {} ({}) fights us: its copy faces us and plays only their moves (melee_at_us=0); its hits come as HURT",
                    id, rm.name
                ));
            }
            return false;
        }
        if !anim::melee_ai_fights(rm.moves_heard, now.wrapping_sub(rm.melee_since)) {
            if rm.melee_tasked != 0 {
                self.melee_let_go(host, rm);
            }
            return false;
        }
        {
            let c = coords(host, rm.ped);
            let off = (c[0] - pose[0]).hypot(c[1] - pose[1]);
            let was = rm.melee_leashed;
            rm.melee_leashed = anim::melee_leashed(was, off);
            if rm.melee_leashed {
                if !was {
                    self.melee_let_go(host, rm);
                    rm.melee_leashes += 1;
                    if rm.melee_leashes <= 20 {
                        host.log(format!(
                            "melee: player {} ({}) copy {:.1} m from its pose while fighting: walks back to it ({} so far)",
                            id, rm.name, off, rm.melee_leashes
                        ));
                    }
                }
                return false;
            }
        }
        if rm.melee_tasked != 0 && now.wrapping_sub(rm.melee_tasked) < 2000 {
            return true;
        }
        if !self.ped_orders_ok(host, rm.ped) {
            return false;
        }
        host.bb(id, "combat", rm.melee.target as f32);
        if arm::normalize(rm.melee.weapon) == 0 && arm::normalize(rm.weapon) == 0 {
            host.guarded_set_weapon(rm.ped, arm::UNARMED as u64);
        }
        host.task_combat_ped(rm.ped, target, 0, 0, 0, 0);
        let us = if rm.melee.target as i32 == my && my >= 0 { " (us)" } else { "" };
        let renewal = if rm.melee_tasked != 0 { "renewed" } else { "first" };
        host.log(format!(
            "melee: player {} ({}) TASK_COMBAT_PED at #{}{} ({})",
            id, rm.name, rm.melee.target, us, renewal
        ));
        rm.melee_tasked = now;
        true
    }

    pub fn car_fns_ready<H: Host>(&mut self, host: &mut H) -> bool {
        if self.car_fns >= 0 {
            return self.car_fns == 1;
        }
        self.car_fns = 0;
        let base = host.game_base();
        self.car_base = base;
        if base == 0 {
            host.log("car controls: off (no game image)".to_string());
            return false;
        }
        for f in K_CAR_FNS.iter() {
            if !host.head_matches(f.rva) {
                let head = host.head_text(f.rva);
                host.log(format!(
                    "car controls: off: the {} at +0x{:X} is not what the dump has ({}); nothing is called",
                    f.what, f.rva, head
                ));
                return false;
            }
        }
        self.car_fns = 1;
        host.log("car controls: the 7 functions match the dump".to_string());
        true
    }

    pub fn car_controls_broken<H: Host>(&mut self, host: &mut H, what: &str) {
        self.car_fns = 0;
        host.log(format!("car controls: {} failed (guarded): off for this session", what));
    }

    pub fn car_controls_ours<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.car_said == 0 {
            self.car_said = 1;
            if self.car_fns_ready(host) {
                host.log("car controls: on (sending ours, writing the others' into their copies)".to_string());
            }
        }
        let my = host.my_id();
        let every = host.rate_every_ms(syncrates::CONTROLS);
        if !self.cfg.car_controls_send || my < 0 || !syncrates::due(&mut self.car_next, now, every) {
            return;
        }
        if !host.ped_in_any_vehicle(me) {
            return;
        }
        let v = host.vehicle_ped_is_using(me);
        if v == 0 || host.ped_in_seat(v, -1) != me {
            return;
        }
        let mut net: u16 = 0;
        for (l, mv) in host.my_vehicles() {
            if mv == v {
                net = l;
            }
        }
        if net == 0 || !self.car_fns_ready(host) {
            return;
        }
        let began = host.now_ms();
        if !host.script_lock() {
            self.car_controls_broken(host, "the script lock");
            return;
        }
        let store = host.car_store(v);
        let c = if store != 0 && store != u64::MAX {
            host.car_read(store)
        } else {
            None
        };
        host.script_unlock();
        let ok = store != 0 && store != u64::MAX && c.is_some();
        self.car_slow = if host.now_ms().wrapping_sub(began) > 50 {
            self.car_slow + 1
        } else {
            0
        };
        if self.car_slow >= 3 {
            self.cfg.car_controls_send = false;
            host.log("car controls: sending off for this session: reading ours took over 50 ms 3 times in a row".to_string());
            return;
        }
        if store == u64::MAX {
            self.car_controls_broken(host, "the vehicle's store lookup");
            return;
        }
        let c = match c {
            Some(v) if ok => v,
            _ => {
                if store != 0 {
                    self.car_controls_broken(host, "reading our controls");
                }
                return;
            }
        };
        let d = anim::controls_data(&c);
        if net != self.car_sent_for
            || anim::controls_changed(&d, &self.car_sent)
            || now.wrapping_sub(self.car_last_sent) >= 1000
        {
            host.push_controls(net, d.clone());
            self.car_sent = d;
            self.car_sent_for = net;
            self.car_last_sent = now;
        }
        if now.wrapping_sub(self.car_last_log) >= 1000 {
            self.car_last_log = now;
            host.log(format!(
                "car controls: ours (vehicle {}) steer {:.2} throttle {:.2} brake {:.2} handbrake {:.2}",
                net, c.steer, c.throttle, c.brake, c.handbrake
            ));
        }
    }

    pub fn car_controls_remote<H: Host>(&mut self, host: &mut H, id: u16, rm: &Remote, now: u64) {
        if rm.controls_at == 0 || now.wrapping_sub(rm.controls_at) > 2000 || !host.entity_exists(rm.ped) {
            return;
        }
        let do_log = now.wrapping_sub(self.car_remote_last_log) >= 1000;
        if !self.car_fns_ready(host) {
            return;
        }
        if !host.script_lock() {
            self.car_controls_broken(host, "the script lock");
            return;
        }
        let store = host.car_store(rm.ped);
        let ok = store != 0 && store != u64::MAX && host.car_write(store, &rm.controls);
        let back = if ok && do_log { host.car_read(store) } else { None };
        host.script_unlock();
        if store == u64::MAX {
            self.car_controls_broken(host, "the vehicle's store lookup");
            return;
        }
        if store != 0 && !ok {
            self.car_controls_broken(host, "writing a copy's controls");
            return;
        }
        if do_log {
            self.car_remote_last_log = now;
            if store == 0 {
                host.log(format!("car controls: vehicle {} has no controls store", id));
            } else {
                let tail = match back {
                    Some(b) => format!(" | read back steer {:.6}", b.steer),
                    None => String::new(),
                };
                host.log(format!(
                    "car controls: vehicle {} written steer {:.2} throttle {:.2} brake {:.2} handbrake {:.2}{}",
                    id, rm.controls.steer, rm.controls.throttle, rm.controls.brake, rm.controls.handbrake, tail
                ));
            }
        }
    }

    pub fn jack_guard<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) -> bool {
        if !self.cfg.jack_guard || self.jack_broken || me == 0 {
            return false;
        }
        if self.jack.at != 0 && now.wrapping_sub(self.jack.at) < 600 {
            return true;
        }
        let (v, seat) = match host.guarded_entering(me) {
            Some(pair) => pair,
            None => {
                self.jack_broken = true;
                host.log("jack guard: GET_VEHICLE_PED_IS_ENTERING failed: off".to_string());
                return false;
            }
        };
        if v == 0 || seat < -1 || seat > 14 {
            self.jack = JackTry::default();
            return false;
        }
        let r = self.jack_refused;
        let jack_refused_now = r.veh == v && r.seat == seat && now < r.until;
        if jack_refused_now
            && self.jack.veh == v
            && self.jack.seat == seat
            && self.jack.at < r.until.wrapping_sub(5000)
        {
            self.jack = JackTry::default();
        }
        if self.jack.veh == v && self.jack.seat == seat && now.wrapping_sub(self.jack.at) < 5000 {
            return false;
        }
        let inside = host.ped_in_seat(v, seat);
        if inside == 0 || inside == me {
            return false;
        }
        let mut who: u16 = 0;
        for (n, rm) in host.remotes() {
            if rm.kind == ENTITY_PLAYER && rm.spawned && rm.ped == inside {
                who = n;
            }
        }
        if who == 0 {
            return false;
        }
        self.jack = JackTry { veh: v, seat, at: now };
        let jnet = self.net_of_vehicle(host, v);
        let refused_here = self.jack_refused.veh == v
            && self.jack_refused.seat == seat
            && now < self.jack_refused.until;
        if self.cfg.jack_sync && host.srv_vehicles() && jnet != 0 && !refused_here {
            host.ask_seat_jack(jnet, seat as i8, now);
            host.hold_seat_jack(jnet, seat as i8, who, now + 6000);
            let body = [(jnet & 0xFF) as u8, (jnet >> 8) as u8, seat as i8 as u8, 2];
            host.send_blob(12, &body);
            host.log(format!(
                "jack: seat {} of vehicle {} is #{}'s: we ask the server to take it (the game pulls them out)",
                seat, jnet, who
            ));
            return true;
        }
        let mut max = host.max_passengers(v);
        if !(0..=15).contains(&max) {
            max = 3;
        }
        let mut occupied = vec![false; (max + 1) as usize];
        for s in -1..max {
            let free = host.vehicle_seat_free(v, s);
            let taken = host.ped_in_seat(v, s) != 0;
            occupied[(s + 1) as usize] = !free || taken;
        }
        let to = anim::first_free_seat(&occupied, -2);
        let net = self.net_of_vehicle(host, v);
        if to < -1 {
            if self.ped_orders_ok(host, me) {
                host.clear_ped_tasks(me);
            }
            host.note_enter_stop("jack guard: the seat is another player's and the car is full");
            host.log(format!(
                "jack guard: seat {} of vehicle {} is #{}'s and no seat is free (of {}): we stop getting in",
                seat,
                net,
                who,
                max + 1
            ));
            host.chat_note("seat", "that seat is taken and the car is full");
            return true;
        }
        if host.srv_vehicles() && net != 0 {
            host.task_enter_vehicle(me, v, 20000, to, 1.0, 1);
            host.log(format!(
                "jack guard: seat {} of vehicle {} is #{}'s: we get into free seat {} instead (the server is asked for it)",
                seat, net, who, to
            ));
        } else {
            host.set_ped_into_vehicle(me, v, to);
            host.log(format!(
                "jack guard: seat {} of vehicle {} is #{}'s: put in free seat {}",
                seat, net, who, to
            ));
        }
        self.jack.seat = to;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap, HashSet};

    #[derive(Default)]
    struct Mock {
        my_id: i32,
        player_ped: Ped,
        base: u64,
        heads_bad: HashSet<u32>,
        native_set: HashSet<u64>,
        now_ms_value: u64,
        now_ms_calls: Vec<u64>,
        shared_now_value: u32,
        rate: f64,
        logs: Vec<String>,
        bbs: Vec<(u16, String, f32)>,
        calls: Vec<String>,
        ped_ids: HashMap<Ped, u32>,
        parts: HashMap<(u32, i32), bool>,
        ragdoll: HashSet<Ped>,
        falling: HashSet<Ped>,
        climbing: HashSet<Ped>,
        vaulting: HashSet<Ped>,
        ped_in_any: HashSet<Ped>,
        ped_in_vehicles: HashSet<(Ped, Vehicle)>,
        seats: HashMap<(Vehicle, i32), Entity>,
        jacking: HashSet<Ped>,
        jack_targets: HashMap<Ped, Entity>,
        ped_using: HashMap<Ped, Vehicle>,
        vehicles_by_net: HashMap<u16, Vehicle>,
        my_vehicles: Vec<(u16, Vehicle)>,
        remotes: BTreeMap<u16, Remote>,
        exists: HashSet<u64>,
        dead: HashSet<u64>,
        coords: HashMap<u64, [f32; 3]>,
        speeds: HashMap<u64, f32>,
        health: HashMap<u64, i32>,
        in_air: HashSet<u64>,
        max_pax: HashMap<Vehicle, i32>,
        seat_free: HashMap<(Vehicle, i32), bool>,
        entering: Option<(Vehicle, i32)>,
        melee: Option<(bool, Entity)>,
        in_cover: Option<bool>,
        cover_task: bool,
        on_ladder: Option<bool>,
        ladder_task: bool,
        under_water: Option<bool>,
        airborne: Option<bool>,
        head_offsets: HashMap<(Ped, i32), f32>,
        find_bone: bool,
        set_weapon: bool,
        melee_move: Option<MeleeNow>,
        melee_move_fail: bool,
        melee_give: u32,
        put_move: bool,
        plays: Option<bool>,
        immune: bool,
        grabbed: Option<bool>,
        weapon: HashMap<Ped, u64>,
        proofs: HashMap<Ped, i32>,
        render_t: u32,
        pose: Option<Pose>,
        emote_do: Option<emote::Do>,
        chuting: bool,
        chute_open: bool,
        injured: bool,
        chute_ok: bool,
        scenario: HashMap<u16, u32>,
        scenario_ok: bool,
        npc_refs: HashMap<u16, Entity>,
        npc_nets: HashMap<u64, u16>,
        shields: Vec<(u16, u64)>,
        key_f: bool,
        game_front: bool,
        typing: bool,
        menu_open: bool,
        console_open: bool,
        page: bool,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        controls: Vec<(u16, Vec<u8>)>,
        events: Vec<(u8, Vec<u8>, u64)>,
        blobs: Vec<(u8, Vec<u8>)>,
        srv: bool,
        lock_ok: bool,
        unlocks: i32,
        store: u64,
        car_read_value: Option<anim::Controls>,
        car_write_ok: bool,
        seat_asks: Vec<(u16, i8, u64)>,
        seat_holds: Vec<(u16, i8, u16, u64)>,
        enter_stops: Vec<String>,
        chat_notes: Vec<(String, String)>,
    }

    impl Mock {
        fn new() -> Self {
            let mut m = Mock::default();
            m.my_id = 1;
            m.player_ped = 100;
            m.rate = 50.0;
            m.entering = Some((0, -3));
            m.cover_task = true;
            m.ladder_task = true;
            m.set_weapon = true;
            m.put_move = true;
            m.immune = true;
            m.chute_ok = true;
            m.scenario_ok = true;
            m.lock_ok = true;
            m.car_write_ok = true;
            m.in_cover = Some(false);
            m.on_ladder = Some(false);
            m.under_water = Some(false);
            m.airborne = Some(false);
            m.melee = Some((false, 0));
            m.plays = Some(false);
            m.grabbed = Some(false);
            m.remotes = BTreeMap::new();
            m
        }

        fn log_last(&self) -> &str {
            self.logs.last().map(|s| s.as_str()).unwrap_or("")
        }

        fn setup_ped(&mut self, ped: Ped, id: u32) {
            self.ped_ids.insert(ped, id);
            for i in 0..6 {
                self.parts.insert((id, i), true);
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 { self.my_id }
        fn player_ped_id(&mut self) -> Ped { self.player_ped }
        fn game_base(&mut self) -> u64 { self.base }
        fn head_matches(&mut self, rva: u32) -> bool { !self.heads_bad.contains(&rva) }
        fn head_text(&mut self, _rva: u32) -> String { "00 11 22".to_string() }
        fn native_exists(&mut self, hash: u64) -> bool { self.native_set.contains(&hash) }
        fn now_ms(&mut self) -> u64 {
            if !self.now_ms_calls.is_empty() {
                self.now_ms_calls.remove(0)
            } else {
                self.now_ms_value
            }
        }
        fn shared_now(&mut self, _now: u64) -> u32 { self.shared_now_value }
        fn rate_every_ms(&mut self, _kind: usize) -> f64 { self.rate }
        fn log(&mut self, line: String) { self.logs.push(line); }
        fn bb(&mut self, id: u16, what: &str, extra: f32) { self.bbs.push((id, what.to_string(), extra)); }

        fn ped_valid(&mut self, p: Ped) -> bool { self.ped_ids.contains_key(&p) }
        fn ped_id(&mut self, p: Ped) -> u32 { *self.ped_ids.get(&p).unwrap_or(&0) }
        fn ped_part(&mut self, _base: u64, part: i32, id: u32) -> u64 {
            if *self.parts.get(&(id, part)).unwrap_or(&false) { 1 } else { 0 }
        }
        fn ped_ragdoll(&mut self, p: Ped) -> bool { self.ragdoll.contains(&p) }
        fn ped_falling(&mut self, p: Ped) -> bool { self.falling.contains(&p) }
        fn ped_climbing(&mut self, p: Ped) -> bool { self.climbing.contains(&p) }
        fn ped_vaulting(&mut self, p: Ped) -> bool { self.vaulting.contains(&p) }
        fn ped_in_any_vehicle(&mut self, p: Ped) -> bool { self.ped_in_any.contains(&p) }
        fn ped_in_vehicle(&mut self, p: Ped, v: Vehicle) -> bool { self.ped_in_vehicles.contains(&(p, v)) }
        fn ped_in_seat(&mut self, v: Vehicle, seat: i32) -> Entity { *self.seats.get(&(v, seat)).unwrap_or(&0) }
        fn ped_jacking(&mut self, p: Ped) -> bool { self.jacking.contains(&p) }
        fn jack_target(&mut self, p: Ped) -> Entity { *self.jack_targets.get(&p).unwrap_or(&0) }
        fn vehicle_ped_is_using(&mut self, p: Ped) -> Vehicle { *self.ped_using.get(&p).unwrap_or(&0) }
        fn vehicle_for(&mut self, net: u16) -> Vehicle { *self.vehicles_by_net.get(&net).unwrap_or(&0) }
        fn my_vehicles(&mut self) -> Vec<(u16, Vehicle)> { self.my_vehicles.clone() }
        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(k, v)| (*k, v.clone())).collect()
        }
        fn remote(&mut self, net: u16) -> Option<Remote> { self.remotes.get(&net).cloned() }
        fn set_remote(&mut self, net: u16, rm: Remote) { self.remotes.insert(net, rm); }

        fn entity_exists(&mut self, e: u64) -> bool { self.exists.contains(&e) }
        fn entity_dead(&mut self, e: u64) -> bool { self.dead.contains(&e) }
        fn entity_coords(&mut self, e: u64) -> Option<[f32; 3]> { self.coords.get(&e).copied() }
        fn entity_speed(&mut self, e: u64) -> f32 { *self.speeds.get(&e).unwrap_or(&0.0) }
        fn entity_health(&mut self, e: u64) -> i32 { *self.health.get(&e).unwrap_or(&100) }
        fn entity_in_air(&mut self, e: u64) -> bool { self.in_air.contains(&e) }
        fn max_passengers(&mut self, v: Vehicle) -> i32 { *self.max_pax.get(&v).unwrap_or(&3) }
        fn vehicle_seat_free(&mut self, v: Vehicle, seat: i32) -> bool {
            *self.seat_free.get(&(v, seat)).unwrap_or(&true)
        }

        fn no_collision(&mut self, p: Ped, from: Vehicle) { self.calls.push(format!("no_collision {} {}", p, from)); }
        fn guarded_entering(&mut self, _me: Ped) -> Option<(Vehicle, i32)> { self.entering }
        fn guarded_melee(&mut self, _me: Ped) -> Option<(bool, Entity)> { self.melee }
        fn guarded_in_cover(&mut self, _p: Ped) -> Option<bool> { self.in_cover }
        fn guarded_cover_task(&mut self, _p: Ped, _at: [f32; 3]) -> bool { self.cover_task }
        fn guarded_on_ladder(&mut self, _p: Ped) -> Option<bool> { self.on_ladder }
        fn guarded_ladder_task(&mut self, _p: Ped, _at: [f32; 3]) -> bool { self.ladder_task }
        fn guarded_under_water(&mut self, _p: Ped) -> Option<bool> { self.under_water }
        fn guarded_airborne(&mut self, _p: Ped) -> Option<bool> { self.airborne }
        fn head_offset(&mut self, p: Ped, bone: i32) -> Option<f32> { self.head_offsets.get(&(p, bone)).copied() }
        fn find_head_bone(&mut self, _p: Ped, bone: &mut i32, _allow_scan: bool) -> bool {
            if self.find_bone { *bone = 7; true } else { false }
        }
        fn guarded_set_weapon(&mut self, p: Ped, weapon: u64) -> bool {
            self.calls.push(format!("set_weapon {} {}", p, weapon));
            self.set_weapon
        }
        fn guarded_melee_move(&mut self, _base: u64, _id: u32, give: u32) -> Option<MeleeNow> {
            self.melee_give = give;
            if self.melee_move_fail { None } else { Some(self.melee_move.unwrap_or_default()) }
        }
        fn guarded_put_move(&mut self, p: Ped, target: Entity, mv: u32) -> bool {
            self.calls.push(format!("put_move {} {} {}", p, target, mv));
            self.put_move
        }
        fn guarded_plays_move(&mut self, _p: Ped, _mv: u32) -> Option<bool> { self.plays }
        fn guarded_immune(&mut self, p: Ped, immune: bool) -> bool {
            self.calls.push(format!("immune {} {}", p, immune));
            self.immune
        }
        fn guarded_grabbed(&mut self, _p: Ped) -> Option<bool> { self.grabbed }

        fn current_weapon(&mut self, p: Ped) -> u64 { *self.weapon.get(&p).unwrap_or(&0) }
        fn clear_ped_tasks(&mut self, p: Ped) { self.calls.push(format!("clear_tasks {}", p)); }
        fn clear_ped_tasks_immediately(&mut self, p: Ped) { self.calls.push(format!("clear_imm {}", p)); }
        fn set_ped_into_vehicle(&mut self, p: Ped, v: Vehicle, seat: i32) {
            self.calls.push(format!("into_vehicle {} {} {}", p, v, seat));
        }
        fn task_enter_vehicle(&mut self, p: Ped, v: Vehicle, timeout: i32, seat: i32, speed: f32, flag: i32) {
            self.calls.push(format!("enter_vehicle {} {} {} {} {} {}", p, v, timeout, seat, speed, flag));
        }
        fn task_leave_vehicle(&mut self, p: Ped, v: Vehicle, flags: i32) {
            self.calls.push(format!("leave_vehicle {} {} {}", p, v, flags));
        }
        fn task_jump(&mut self, p: Ped, flag: bool) { self.calls.push(format!("jump {} {}", p, flag)); }
        fn task_duck(&mut self, p: Ped, ms: i32) { self.calls.push(format!("duck {} {}", p, ms)); }
        fn task_climb(&mut self, p: Ped, flag: bool) { self.calls.push(format!("climb {} {}", p, flag)); }
        fn task_stand_still(&mut self, p: Ped, ms: i32) { self.calls.push(format!("stand_still {} {}", p, ms)); }
        fn task_combat_ped(&mut self, p: Ped, target: Entity, a: i32, b: i32, c: i32, d: i32) {
            self.calls.push(format!("combat {} {} {} {} {} {}", p, target, a, b, c, d));
        }
        fn task_knocked_out(&mut self, p: Ped, duration: i32, flag: bool) {
            self.calls.push(format!("knocked_out {} {} {}", p, duration, flag));
        }
        fn task_knocked_out_set_duration(&mut self, p: Ped, duration: i32) {
            self.calls.push(format!("knocked_dur {} {}", p, duration));
        }
        fn task_set_crouch_movement(&mut self, p: Ped, on: bool) {
            self.calls.push(format!("crouch_move {} {}", p, on));
        }
        fn force_motion_state(&mut self, p: Ped, hash: u32) {
            self.calls.push(format!("motion_state {} {:08X}", p, hash));
        }
        fn set_ped_can_ragdoll(&mut self, p: Ped, on: bool) {
            self.calls.push(format!("can_ragdoll {} {}", p, on));
        }
        fn set_ped_move_rate_override(&mut self, p: Ped, rate: f32) {
            self.calls.push(format!("move_rate {} {}", p, rate));
        }
        fn set_ped_relationship_group_hash(&mut self, p: Ped, hash: u32) {
            self.calls.push(format!("rel_group {} {:08X}", p, hash));
        }
        fn set_entity_coords_no_offset(&mut self, p: Ped, pos: [f32; 3], a: bool, b: bool, c: bool, d: f32) {
            self.calls.push(format!("coords {} {:.1},{:.1},{:.1} {} {} {} {}", p, pos[0], pos[1], pos[2], a, b, c, d));
        }
        fn set_entity_heading(&mut self, p: Ped, heading: f32) {
            self.calls.push(format!("heading {} {:.2}", p, heading));
        }
        fn set_entity_velocity(&mut self, p: Ped, vel: [f32; 3]) {
            self.calls.push(format!("velocity {} {:.1},{:.1},{:.1}", p, vel[0], vel[1], vel[2]));
        }
        fn get_entity_proofs(&mut self, p: Ped) -> Option<i32> { Some(*self.proofs.get(&p).unwrap_or(&0)) }
        fn set_entity_proofs(&mut self, p: Ped, proofs: i32) {
            self.calls.push(format!("proofs {} {}", p, proofs));
            self.proofs.insert(p, proofs);
        }
        fn force_ped_update(&mut self, p: Ped) { self.calls.push(format!("ped_update {}", p)); }

        fn render_time(&mut self, _rm: &Remote, _now: u64) -> u32 { self.render_t }
        fn pose_at(&mut self, _rm: &Remote, _t: u32) -> Option<Pose> { self.pose }
        fn emote_copy(&mut self, _id: u16, _rm: &Remote, _ours: bool, _may_start: bool, _may_go_on: bool, _now: u64) -> emote::Do {
            self.emote_do.unwrap_or(emote::Do::None)
        }
        fn polish_chuting(&mut self) -> bool { self.chuting }
        fn polish_chute_open(&mut self) -> bool { self.chute_open }
        fn polish_injured(&mut self) -> bool { self.injured }
        fn polish_chute(&mut self, p: Ped, state: i32) -> bool {
            self.calls.push(format!("chute {} {}", p, state));
            self.chute_ok
        }
        fn scenario_for(&mut self, net: u16) -> u32 { *self.scenario.get(&net).unwrap_or(&0) }
        fn scenario_start(&mut self, p: Ped, hash: u32) -> bool {
            self.calls.push(format!("scenario_start {} {:08X}", p, hash));
            self.scenario_ok
        }
        fn npc_ref(&mut self, net: u16) -> Entity { *self.npc_refs.get(&net).unwrap_or(&0) }
        fn npc_net_of(&mut self, e: Entity) -> u16 { *self.npc_nets.get(&e).unwrap_or(&0) }
        fn npc_shield(&mut self, net: u16, until: u64) { self.shields.push((net, until)); }

        fn key_f_down(&mut self) -> bool { self.key_f }
        fn game_in_front(&mut self) -> bool { self.game_front }
        fn ui_typing(&mut self) -> bool { self.typing }
        fn ui_menu_open(&mut self) -> bool { self.menu_open }
        fn ui_console_open(&mut self) -> bool { self.console_open }
        fn nui_focused(&mut self) -> bool { self.page }

        fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) { self.nodes.push((net, node, data)); }
        fn push_controls(&mut self, net: u16, data: Vec<u8>) { self.controls.push((net, data)); }
        fn push_event(&mut self, event: u8, data: Vec<u8>, now: u64) { self.events.push((event, data, now)); }
        fn send_blob(&mut self, kind: u8, body: &[u8]) { self.blobs.push((kind, body.to_vec())); }

        fn srv_vehicles(&mut self) -> bool { self.srv }
        fn script_lock(&mut self) -> bool { self.lock_ok }
        fn script_unlock(&mut self) { self.unlocks += 1; }
        fn car_store(&mut self, _v: Vehicle) -> u64 { self.store }
        fn car_read(&mut self, _store: u64) -> Option<anim::Controls> { self.car_read_value }
        fn car_write(&mut self, _store: u64, _c: &anim::Controls) -> bool { self.car_write_ok }
        fn ask_seat_jack(&mut self, net: u16, seat: i8, now: u64) { self.seat_asks.push((net, seat, now)); }
        fn hold_seat_jack(&mut self, net: u16, seat: i8, victim: u16, until: u64) {
            self.seat_holds.push((net, seat, victim, until));
        }
        fn note_enter_stop(&mut self, why: &str) { self.enter_stops.push(why.to_string()); }
        fn chat_note(&mut self, key: &str, msg: &str) { self.chat_notes.push((key.to_string(), msg.to_string())); }
    }
    fn bob_remote(net: u16, ped: Ped, kind: u8) -> (u16, Remote) {
        let mut rm = Remote::default();
        rm.ped = ped;
        rm.name = "Bob".to_string();
        rm.kind = kind;
        rm.spawned = true;
        (net, rm)
    }

    #[test]
    fn ped_guard_init_checks_dump_and_ped_parts() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard_init(&mut h, 100);
        assert_eq!(s.ped_guard, 0);
        assert_eq!(h.log_last(), "ped guard: off (no game image)");

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.cfg.ped_guard = false;
        s.ped_guard_init(&mut h, 100);
        assert_eq!(s.ped_guard, 0);
        assert_eq!(h.log_last(), "ped guard: off (ped_guard=0)");

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.heads_bad.insert(K_PED_PARTS[1].rva);
        s.ped_guard_init(&mut h, 100);
        assert_eq!(s.ped_guard, 0);
        assert_eq!(
            h.log_last(),
            "ped guard: off: the clear tasks lookup at +0x4E59150 is not what the dump has (00 11 22)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.setup_ped(100, 0x50001);
        s.ped_guard_init(&mut h, 100);
        assert_eq!(s.ped_guard, 0);
        assert_eq!(
            h.log_last(),
            "ped guard: off: our own ped's id 0x00050001 is no ped id (+0x9C is not the id in this build?)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.setup_ped(100, 0x60001);
        h.parts.insert((0x60001, 2), false);
        s.ped_guard_init(&mut h, 100);
        assert_eq!(s.ped_guard, 0);
        assert_eq!(
            h.log_last(),
            "ped guard: off: our own ped has no give task part (id 0x00060001)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.setup_ped(100, 0x60001);
        s.ped_guard_init(&mut h, 100);
        assert_eq!(s.ped_guard, 1);
        assert_eq!(
            h.log_last(),
            "ped guard: on (6 lookups match the dump; our ped id 0x00060001: tasks yes clear tasks yes give task yes give task 2 yes damage yes clothes yes)"
        );
        s.ped_guard_init(&mut h, 100);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn ped_orders_ok_reasons_follow_the_guard() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.setup_ped(100, 0x60001);
        h.setup_ped(200, 0x60002);
        s.ped_guard_init(&mut h, 100);
        assert!(s.ped_orders_ok(&mut h, 200));
        assert!(!s.ped_orders_ok(&mut h, 999));
        assert_eq!(s.ped_orders_ok_why(&mut h, 999), Err("it does not resolve"));
        h.ped_ids.insert(201, 0);
        assert_eq!(s.ped_orders_ok_why(&mut h, 201), Err("it does not resolve"));
        h.ped_ids.insert(202, 0x50002);
        assert_eq!(s.ped_orders_ok_why(&mut h, 202), Err("its id is no ped id"));
        h.ped_ids.insert(203, 0x60003);
        for i in 0..6 {
            h.parts.insert((0x60003, i), true);
        }
        h.parts.insert((0x60003, 3), false);
        assert_eq!(s.ped_orders_ok_why(&mut h, 203), Err("give task 2"));
    }

    #[test]
    fn remote_orders_ok_logs_blocks_and_recovery() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.setup_ped(100, 0x60001);
        s.ped_guard_init(&mut h, 100);
        h.logs.clear();
        h.setup_ped(200, 0x60002);
        let mut rm = bob_remote(2, 200, ENTITY_PED).1;
        assert!(s.remote_orders_ok(&mut h, 2, &mut rm, 50));
        assert!(h.logs.is_empty());
        assert!(!rm.guard_blocked);

        h.parts.insert((0x60002, 1), false);
        assert!(!s.remote_orders_ok(&mut h, 2, &mut rm, 60));
        assert!(rm.guard_blocked);
        assert_eq!(rm.guard_blocks, 1);
        assert_eq!(
            h.log_last(),
            "ped guard: player 2 (Bob) cannot take orders (no clear tasks part: simplified, far?): none until it can (time 1)"
        );
        assert_eq!(h.bbs, vec![(2, "guard-block".to_string(), 0.0)]);

        rm.follow.last_issued = 5;
        rm.follow.last_task = 6;
        rm.follow.standing = true;
        h.parts.insert((0x60002, 1), true);
        assert!(s.remote_orders_ok(&mut h, 2, &mut rm, 70));
        assert_eq!(h.log_last(), "ped guard: player 2 (Bob) takes orders again");
        assert_eq!(rm.follow.last_issued, 0);
        assert_eq!(rm.follow.last_task, 0);
        assert!(!rm.follow.standing);
    }

    #[test]
    fn net_of_vehicle_and_player_at() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (n, rm) = bob_remote(5, 900, ENTITY_VEHICLE);
        h.remotes.insert(n, rm);
        assert_eq!(s.net_of_vehicle(&mut h, 900), 5);
        let (n2, rm2) = bob_remote(0xFF00, 901, ENTITY_VEHICLE);
        h.remotes.insert(n2, rm2);
        assert_eq!(s.net_of_vehicle(&mut h, 901), 0);
        h.my_vehicles.push((9, 901));
        assert_eq!(s.net_of_vehicle(&mut h, 901), 9);
        assert_eq!(s.net_of_vehicle(&mut h, 0), 0);

        assert!(s.player_at(&mut h, 100));
        assert!(!s.player_at(&mut h, 0));
        let (n3, rm3) = bob_remote(3, 300, ENTITY_PLAYER);
        h.remotes.insert(n3, rm3);
        assert!(s.player_at(&mut h, 300));
        let (n4, mut rm4) = bob_remote(4, 301, ENTITY_PLAYER);
        rm4.spawned = false;
        h.remotes.insert(n4, rm4);
        assert!(!s.player_at(&mut h, 301));
    }

    #[test]
    fn our_entering_maps_vehicle_and_seat_once() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.entering = Some((900, 1));
        h.my_vehicles.push((7, 900));
        assert_eq!(s.our_entering(&mut h, 100), Some((7, 1)));
        h.entering = Some((0, 1));
        assert_eq!(s.our_entering(&mut h, 100), None);
        h.entering = Some((900, 15));
        assert_eq!(s.our_entering(&mut h, 100), None);
        h.entering = None;
        assert_eq!(s.our_entering(&mut h, 100), None);
        assert!(s.entering_broken);
        assert_eq!(h.log_last(), "motion: GET_VEHICLE_PED_IS_ENTERING failed; getting in is not sent");
        assert_eq!(s.our_entering(&mut h, 100), None);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn board_remote_enter_seats_a_player_at_wheel_and_orders_the_rest() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (n, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion = true;
        rm.motion_at = 950;
        rm.motion.bits = anim::MB_ENTERING;
        rm.motion.enter_net = 5;
        rm.motion.enter_seat = 1;
        h.vehicles_by_net.insert(5, 900);
        h.exists.insert(900);
        h.coords.insert(200, [0.0, 0.0, 0.0]);
        h.coords.insert(900, [3.0, 0.0, 0.0]);
        assert!(s.board_remote(&mut h, 2, &mut rm, 1000));
        assert_eq!(rm.board.refused, 0);
        assert_eq!(h.bbs, vec![(2, "enter-vehicle".to_string(), 1.0)]);
        assert_eq!(
            h.calls,
            vec![
                "enter_vehicle 200 900 20000 1 2 1".to_string()
            ]
        );
        assert_eq!(
            h.log_last(),
            "enter anim: player 2 (Bob) TASK_ENTER_VEHICLE into vehicle 5 seat 1, 3.0 m away (getting in near the car)"
        );

        let mut s2 = AnimSync::new();
        let mut h2 = Mock::new();
        
        let (_, mut rm2) = bob_remote(2, 200, ENTITY_PED);
        rm2.have_motion = true;
        rm2.motion_at = 950;
        rm2.motion.bits = anim::MB_ENTERING;
        rm2.motion.enter_net = 5;
        rm2.motion.enter_seat = 1;
        h2.vehicles_by_net.insert(5, 900);
        h2.exists.insert(900);
        h2.coords.insert(200, [0.0, 0.0, 0.0]);
        h2.coords.insert(900, [3.0, 0.0, 0.0]);
        h2.seats.insert((900, -1), 100);
        assert!(!s2.board_remote(&mut h2, 2, &mut rm2, 1000));
        assert_eq!(s2.no_jack, 1);
        assert_eq!(h2.calls, vec!["into_vehicle 200 900 1".to_string()]);
        assert_eq!(
            h2.log_last(),
            "enter anim: player 2 (Bob) gets into seat 1 of vehicle 5, a player at its wheel: seated at once, no animation (it could pull them out; 1 so far)"
        );
        assert_eq!(rm2.board.refused, 5);
        assert_eq!(rm2.last_seat_try, 1000);
        let _ = n;
    }

    #[test]
    fn board_remote_stops_a_player_pulling_another_out_while_boarding() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.board.phase = anim::Phase::Boarding;
        rm.board.veh = 5;
        rm.board.seat = 2;
        rm.board.since = 900;
        rm.have_motion = true;
        rm.motion_at = 950;
        rm.motion.bits = anim::MB_ENTERING;
        rm.motion.enter_net = 5;
        rm.motion.enter_seat = 2;
        h.vehicles_by_net.insert(5, 900);
        h.exists.insert(900);
        h.coords.insert(200, [1.0, 0.0, 0.0]);
        h.coords.insert(900, [3.0, 0.0, 0.0]);
        h.jacking.insert(200);
        h.jack_targets.insert(200, 100);
        assert!(!s.board_remote(&mut h, 2, &mut rm, 1000));
        assert_eq!(s.no_jack, 1);
        assert_eq!(
            h.log_last(),
            "enter anim: player 2 (Bob) was pulling a player out of vehicle 5: stopped, seated in seat 2 (1 so far)"
        );
        assert_eq!(rm.board.refused, 5);
        assert_eq!(rm.board.phase, anim::Phase::None);
        assert_eq!(h.calls, vec!["clear_imm 200".to_string(), "into_vehicle 200 900 2".to_string()]);
    }

    #[test]
    fn board_remote_seat_leave_and_bail_actions() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.board.phase = anim::Phase::Boarding;
        rm.board.veh = 5;
        rm.board.seat = 1;
        rm.board.since = 0;
        rm.veh_net = 5;
        rm.seat = 1;
        rm.have_motion = true;
        rm.motion_at = 6900;
        rm.motion.bits = anim::MB_ENTERING;
        rm.motion.enter_net = 5;
        h.vehicles_by_net.insert(5, 900);
        h.exists.insert(900);
        h.coords.insert(200, [0.0, 0.0, 0.0]);
        h.coords.insert(900, [3.0, 0.0, 0.0]);
        assert!(!s.board_remote(&mut h, 2, &mut rm, 7000));
        assert_eq!(h.bbs, vec![(2, "enter-seat-now".to_string(), 1.0)]);
        assert_eq!(h.calls, vec!["into_vehicle 200 900 1".to_string()]);
        assert_eq!(
            h.log_last(),
            "enter anim: player 2 (Bob) gave up the animation (took too long): put in vehicle 5 seat 1"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        h.ped_in_any.insert(200);
        h.ped_using.insert(200, 900);
        h.speeds.insert(900, 1.0);
        assert!(s.board_remote(&mut h, 2, &mut rm, 1000));
        assert_eq!(h.bbs, vec![(2, "leave-vehicle".to_string(), 1.0)]);
        assert_eq!(h.calls, vec!["leave_vehicle 200 900 1".to_string()]);
        assert_eq!(
            h.log_last(),
            "leave anim: player 2 (Bob) TASK_LEAVE_VEHICLE flags 1 (car at 1.0 m/s)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        h.ped_in_any.insert(200);
        h.ped_using.insert(200, 900);
        h.speeds.insert(900, 6.0);
        h.native_set.insert(K_SET_ENTITY_NO_COLLISION_ENTITY);
        h.exists.insert(900);
        rm.bailed_at = 900;
        rm.bailed_from = 900;
        let mut pose = Pose::default();
        pose.pos = [10.0, 2.0, 0.5];
        pose.heading = 1.5;
        pose.vel = [3.0, 4.0, 0.0];
        pose.flags = 0;
        h.pose = Some(pose);
        assert!(!s.board_remote(&mut h, 2, &mut rm, 1000));
        assert!(h.calls.contains(&"no_collision 200 900".to_string()));
        assert_eq!(rm.bailed_at, 1000);
        assert_eq!(rm.bailed_from, 900);
        assert_eq!(
            h.log_last(),
            "leave anim: player 2 (Bob) jumped out of a moving car: its copy taken out to its pose (still in it this frame)"
        );
    }


    #[test]
    fn our_motion_jumps_sends_node_and_mirrors() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.shared_now_value = 1234;
        h.rate = 50.0;
        h.coords.insert(100, [1.0, 2.0, 3.0]);
        let (_, mut mirror) = bob_remote(K_MIRROR_ID, 999, ENTITY_PLAYER);
        mirror.spawned = false;
        h.remotes.insert(K_MIRROR_ID, mirror);
        let (flags, jumped) = s.our_motion(&mut h, 100, 0, 0.0, 1000);
        assert_eq!(flags, 0);
        assert!(!jumped);
        assert_eq!(h.nodes.len(), 1);
        let (net, node, data) = &h.nodes[0];
        assert_eq!(*net, 1);
        assert_eq!(*node, anim::NODE_MOTION);
        let mut want = anim::MotionNode::default();
        want.motion = anim::M_IDLE;
        want.t = 1234;
        want.has_t = true;
        assert_eq!(data, &anim::motion_data(&want));
        let mr = h.remotes.get(&K_MIRROR_ID).unwrap();
        assert!(mr.have_motion);
        assert_eq!(mr.motion.motion, anim::M_IDLE);
        assert_eq!(mr.motion.bits & anim::MB_ENTERING, 0);
        assert!(mr.have_motion_shown);
        assert_eq!(mr.motion_shown.motion, anim::M_IDLE);
        s.our_motion(&mut h, 100, 0, 0.0, 1020);
        assert_eq!(h.nodes.len(), 1);
        s.our_motion(&mut h, 100, 0, 0.0, 1060);
        assert_eq!(h.nodes.len(), 1);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        let (flags, jumped) = s.our_motion(&mut h, 100, 0, 3.0, 1000);
        assert!(jumped);
        assert_ne!(flags & F_JUMP, 0);
        assert!(h.logs.iter().any(|l| l == "jump: ours starts (rising fast, rising 3.0 m/s)"));
        assert!(h.logs.iter().any(|l| l == "motion: ours jump"));
        let want = h.nodes.last().unwrap().2.clone();
        assert_eq!(want.len(), 9);
    }

    #[test]
    fn our_motion_reports_cover_ladder_underwater_entering_and_f() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.in_cover = Some(true);
        s.our_motion(&mut h, 100, 0, 0.0, 1000);
        assert!(h.logs.iter().any(|l| l == "motion: ours in cover (task 413)"));
        assert!(s.our_cover);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.on_ladder = Some(true);
        h.under_water = Some(true);
        h.my_vehicles.push((7, 900));
        h.entering = Some((900, 1));
        s.our_motion(&mut h, 100, F_SWIM, 0.0, 1000);
        assert!(h.logs.iter().any(|l| l == "motion: ours on a ladder"));
        assert!(h.logs.iter().any(|l| l == "motion: ours under water"));
        assert!(s.ladder_was);
        assert!(s.underwater_was);
        let data = &h.nodes.last().unwrap().2;
        assert_eq!(data[0], anim::M_SWIM);
        assert_eq!(data[1] & anim::MB_LADDER, anim::MB_LADDER);
        assert_eq!(data[1] & anim::MB_UNDER, anim::MB_UNDER);
        assert_eq!(data[1] & anim::MB_ENTERING, anim::MB_ENTERING);
        assert_eq!(&data[2..4], &7u16.to_le_bytes());
        assert_eq!(data[4] as i8, 1);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.key_f = true;
        h.game_front = false;
        h.chuting = true;
        h.chute_open = true;
        h.injured = true;
        let (flags, _) = s.our_motion(&mut h, 100, F_VEHICLE, 0.0, 1000);
        assert_eq!(flags, F_VEHICLE);
        assert!(h
            .logs
            .iter()
            .any(|l| l == "motion: F down while seated, not for the game (front 0, chat 0, menu 0, console 0, page 0): not getting out"));
        let data = &h.nodes.last().unwrap().2;
        assert_eq!(data[0], anim::M_PARACHUTE);
        assert_eq!(data[1] & anim::MB_CHUTE_OPEN, anim::MB_CHUTE_OPEN);
        assert_eq!(data[1] & anim::MB_INJURED, anim::MB_INJURED);
    }

    #[test]
    fn jump_way15_orders_when_the_ped_can_take_orders() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (net, mut rm) = bob_remote(2, 200, ENTITY_PED);
        s.jump_way15(&mut h, net, &mut rm);
        assert_eq!(
            h.calls,
            vec!["move_rate 200 1".to_string(), "jump 200 false".to_string()]
        );
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.ped_valid(200);
        let (net, mut rm) = bob_remote(2, 200, ENTITY_PED);
        s.jump_way15(&mut h, net, &mut rm);
        assert_eq!(h.calls.len(), 2);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.setup_ped(100, 0x60001);
        s.ped_guard_init(&mut h, 100);
        h.ped_ids.insert(200, 0);
        let (net, mut rm) = bob_remote(2, 200, ENTITY_PED);
        s.jump_way15(&mut h, net, &mut rm);
        assert_eq!(h.log_last(), "jump: player 2 (Bob) cannot take orders now: no jump");
        assert!(h.calls.is_empty());
    }

    fn pose_at_origin() -> Pose {
        Pose {
            pos: [0.0, 0.0, 0.0],
            heading: 0.5,
            vel: [0.0, 0.0, 0.0],
            flags: 0,
            rot: [0.0, 0.0],
            has_spin: false,
            spin: [0.0, 0.0, 0.0],
        }
    }

    #[test]
    fn stance_chute_then_scenario() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let p = pose_at_origin();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_PARACHUTE;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 1000));
        assert_eq!(rm.stance, 4);
        assert_eq!(rm.chute, 1);
        assert_eq!(rm.stance_at, 1000);
        assert_eq!(h.bbs, vec![(2, "sky-dive".to_string(), 0.0)]);
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) free falls: TASK_SKY_DIVE"
        );
        assert_eq!(
            h.calls,
            vec![
                "chute 200 1".to_string(),
                "coords 200 0.0,0.0,0.0 false false false -1".to_string(),
                "heading 200 0.50".to_string()
            ]
        );

        rm.motion_shown.motion = anim::M_IDLE;
        assert!(!s.stance_remote(&mut h, 2, &mut rm, &p, 2000));
        assert_eq!(rm.stance, 0);
        assert_eq!(h.log_last(), "stance: player 2 (Bob) lands (parachute over)");
        assert!(h.bbs.contains(&(2, "chute-end".to_string(), 0.0)));

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_IDLE;
        h.scenario.insert(2, 0x1234);
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 3000));
        assert_eq!(rm.stance, 5);
        assert_eq!(rm.scenario, 0x1234);
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) scenario 0x00001234: TASK_START_SCENARIO_IN_PLACE_HASH"
        );
        assert!(h.calls.contains(&"scenario_start 200 00001234".to_string()));
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 3100));
    }

    #[test]
    fn stance_emote_and_ladder() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let p = pose_at_origin();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_IDLE;
        h.emote_do = Some(emote::Do::Play);
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 1000));
        assert_eq!(rm.stance, 10);
        assert!(h.bbs.contains(&(2, "emote".to_string(), 0.0)));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) plays an animation of a resource"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_WALK;
        rm.motion_shown.bits = anim::MB_LADDER;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 5000));
        assert_eq!(rm.stance, 6);
        assert_eq!(rm.ladder_took, -1);
        assert!(h.bbs.contains(&(2, "ladder".to_string(), 0.0)));
        assert!(h.calls.contains(&"velocity 200 0.0,0.0,0.0".to_string()));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) gets on a ladder: placed there, TASK_CLIMB_LADDER"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_WALK;
        rm.motion_shown.bits = anim::MB_LADDER;
        rm.stance = 6;
        rm.stance_at = 0;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 400));
        assert_eq!(rm.ladder_took, 0);
        assert_eq!(
            h.log_last(),
            "ladder: player 2 (Bob): the copy is not on the ladder: put at its pose while its player climbs"
        );
    }

    #[test]
    fn stance_dive_down_and_fall() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let p = pose_at_origin();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_SWIM;
        rm.motion_shown.bits = anim::MB_UNDER;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 2000));
        assert_eq!(rm.stance, 7);
        assert_eq!(rm.dive_state, K_DIVE_IDLE);
        assert_eq!(rm.dive_check_at, 2700);
        assert!(h.bbs.contains(&(2, "dive".to_string(), 0.0)));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) dives: MotionState_Diving_Idle"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_RAGDOLL;
        h.ragdoll.insert(200);
        assert!(!s.stance_remote(&mut h, 2, &mut rm, &p, 1000));
        assert_eq!(rm.stance, 0);
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 1300));
        assert_eq!(rm.stance, 1);
        assert!(h
            .bbs
            .contains(&(2, "knocked-out".to_string(), 0.0)));
        assert!(h.calls.contains(&"can_ragdoll 200 true".to_string()));
        assert!(h.calls.contains(&"knocked_out 200 -1 true".to_string()));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) goes down (ragdoll): TASK_KNOCKED_OUT (0.0 m off, 0.0 m/s)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_FALL;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 3000));
        assert_eq!(rm.stance, 8);
        assert_eq!(rm.fall_took, -1);
        assert_eq!(rm.fall_placed_at, 3000);
        assert!(h.bbs.contains(&(2, "fall".to_string(), 0.0)));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) falls: put at its pose with its player's speed"
        );
    }

    #[test]
    fn stance_cover_climb_and_crouch() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let p = pose_at_origin();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_COVER;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 4000));
        assert_eq!(rm.stance, 9);
        assert_eq!(rm.cover_took, -1);
        assert!(h.bbs.contains(&(2, "cover".to_string(), 0.0)));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) takes cover: placed there, TASK_PUT_PED_DIRECTLY_INTO_COVER"
        );

        let mut s = AnimSync::new();
        s.cfg.climb_sync = true;
        s.cfg.climb_follow = 2;
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_CLIMB;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 5000));
        assert_eq!(rm.stance, 3);
        assert_eq!(rm.climb_took, -1);
        assert!(h.bbs.contains(&(2, "climb".to_string(), 0.0)));
        assert!(h.calls.contains(&"stand_still 200 100".to_string()));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) climbs: placed at take-off, TASK_CLIMB next"
        );

        let mut s = AnimSync::new();
        s.cfg.duck_sync = true;
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_IDLE;
        rm.motion_shown.bits = anim::MB_DUCK;
        assert!(!s.stance_remote(&mut h, 2, &mut rm, &p, 6000));
        assert!(h.bbs.contains(&(2, "crouch-task".to_string(), 0.0)));
        assert!(h.calls.contains(&"crouch_move 200 true".to_string()));
        assert_eq!(
            h.log_last(),
            "duck: player 2 (Bob) crouches: TASK_SET_CROUCH_MOVEMENT"
        );
        assert!(rm.crouch_task_on);
        assert_eq!(rm.crouch_task_check_at, 6700);

        let mut s = AnimSync::new();
        s.cfg.duck_sync = true;
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PED);
        rm.have_motion_shown = true;
        rm.motion_shown.motion = anim::M_IDLE;
        rm.motion_shown.bits = anim::MB_DUCK;
        rm.crouch_task = 2;
        rm.crouch_way = 2;
        assert!(s.stance_remote(&mut h, 2, &mut rm, &p, 6000));
        assert_eq!(rm.stance, 2);
        assert!(h.bbs.contains(&(2, "duck".to_string(), 0.0)));
        assert!(h.calls.contains(&"duck 200 2600".to_string()));
        assert_eq!(
            h.log_last(),
            "stance: player 2 (Bob) ducks: TASK_DUCK 2600 ms"
        );
    }


    #[test]
    fn melee_now_checks_dump_and_reads_moves() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        let m = s.melee_now(&mut h, 100, 9);
        assert_eq!(m, MeleeNow::default());
        assert_eq!(s.melee_moves, 1);
        assert_eq!(
            h.log_last(),
            "melee: moves: on (the 2 functions match the dump): each move we start in a fight is sent"
        );
        assert_eq!(h.melee_give, 0);
        h.ped_ids.insert(100, 0x60001);
        h.melee_move = Some(MeleeNow { mv: 0x1234, clips: 5, reaction: true });
        assert_eq!(s.melee_now(&mut h, 100, 9), MeleeNow { mv: 0x1234, clips: 5, reaction: true });
        assert_eq!(h.melee_give, 9);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.heads_bad.insert(K_MELEE_TASK_FN.rva);
        s.melee_now(&mut h, 100, 0);
        assert_eq!(s.melee_moves, 0);
        assert_eq!(
            h.log_last(),
            "melee: moves: off: the melee task finder at +0x52F0240 is not what the dump has (00 11 22); our moves are not sent"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.ped_ids.insert(100, 0x60001);
        h.melee_move_fail = true;
        s.melee_now(&mut h, 100, 0);
        assert_eq!(s.melee_moves, 0);
        assert_eq!(
            h.log_last(),
            "melee: moves: reading our move failed (guarded): off for this session"
        );
    }

    #[test]
    fn melee_move_remote_counts_and_skips_held_or_grabbed_moves() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        s.melee_move_remote(&mut h, &mut rm, 0, 0, 100);
        assert!(!rm.moves_heard);
        s.melee_move_remote(&mut h, &mut rm, 0xAA, 5, 1000);
        assert!(rm.moves_heard);
        assert_eq!(rm.move_want, 0xAA);
        assert_eq!(rm.move_clips, 5);
        assert_eq!(rm.move_at, 1000);
        assert_eq!(rm.move_asks, 0);
        assert_eq!(s.move_stats.tried, 1);
        s.melee_move_remote(&mut h, &mut rm, 0xBB, 6, 1100);
        assert_eq!(s.move_stats.not_played, 1);
        assert_eq!(s.move_stats.tried, 2);
        rm.move_asks = 2;
        s.melee_move_remote(&mut h, &mut rm, 0xCC, 7, 1200);
        assert_eq!(s.move_stats.not_played, 2);
        assert_eq!(s.move_stats.tried, 3);
        assert_eq!(rm.move_misses, 1);
        assert!(!rm.frozen);

        rm.melee.target = 1;
        rm.melee_hold_until = 5000;
        s.grab_moves.insert(0xDD);
        s.melee_move_remote(&mut h, &mut rm, 0xDD, 1, 2000);
        assert_eq!(s.move_stats.tried, 3);
        assert_eq!(rm.move_want, 0xCC);
        rm.melee_hold_until = 0;
        s.melee_move_remote(&mut h, &mut rm, 0xDD, 1, 2000);
        assert_eq!(s.move_stats.tried, 3);
        s.melee_move_remote(&mut h, &mut rm, 0xEE, 1, 2000);
        assert_eq!(s.move_stats.tried, 4);
        assert_eq!(rm.move_want, 0xEE);
    }

    #[test]
    fn melee_move_frame_plays_or_breaks_on_the_move_call() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        h.exists.insert(200);
        h.ped_ids.insert(200, 0x60002);
        h.base = 7;
        h.plays = Some(true);
        rm.move_want = 0x44;
        rm.move_at = 900;
        rm.move_asks = 1;
        s.melee_move_frame(&mut h, 2, &mut rm, 1000);
        assert_eq!(s.move_stats.played, 1);
        assert_eq!(rm.move_playing, 0x44);
        assert_eq!(rm.move_play_at, 1000);
        assert_eq!(rm.move_want, 0);
        assert_eq!(rm.melee_tasked, 0);
        assert!(!rm.struck);
        assert_eq!(rm.move_misses, 0);
        assert_eq!(
            h.log_last(),
            "melee: player 2 (Bob) move 0x00000044: its copy plays it after 100 ms (0 tried: 1 played, 0 not)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        h.exists.insert(200);
        h.plays = None;
        rm.move_want = 0x44;
        s.melee_move_frame(&mut h, 2, &mut rm, 1000);
        assert!(s.move_stats.broken);
        assert_eq!(rm.move_want, 0);
        assert_eq!(
            h.log_last(),
            "melee: IS_PED_PERFORMING_MELEE_ACTION failed (guarded): the others' moves are not played for this session"
        );
    }

    #[test]
    fn melee_ours_sends_punch_events_and_moves() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        h.player_ped = 100;
        let (n, rm) = bob_remote(3, 300, ENTITY_PLAYER);
        h.remotes.insert(n, rm);
        h.melee = Some((true, 300));
        h.weapon.insert(100, 0xABC);
        h.coords.insert(100, [1.0, 2.0, 3.0]);
        s.melee_ours(&mut h, 100, 5000);
        assert_eq!(s.melee_sent, 1);
        assert_eq!(h.events.len(), 1);
        assert_eq!(h.events[0].0, anim::EVENT_MELEE);
        assert_eq!(h.events[0].2, 5000);
        let mut m = anim::Melee::default();
        m.phase = 1;
        m.target = 3;
        m.weapon = 0xABC;
        m.pos = [1.0, 2.0, 3.0];
        assert_eq!(h.events[0].1, anim::melee_data(&m));
        assert_eq!(
            h.log_last(),
            "melee: ours starts, target #3 (entity known), weapon 0xABC"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        h.player_ped = 100;
        let (n, rm) = bob_remote(3, 300, ENTITY_PLAYER);
        h.remotes.insert(n, rm);
        h.melee = Some((true, 300));
        h.weapon.insert(100, 0xABC);
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.base = 7;
        h.ped_ids.insert(100, 0x60001);
        h.melee_move = Some(MeleeNow { mv: 0x55, clips: 2, reaction: false });
        s.melee_ours(&mut h, 100, 6000);
        assert_eq!(s.melee_sent, 1);
        assert_eq!(s.melee_moves_sent, 1);
        let mut m = anim::Melee::default();
        m.phase = 1;
        m.target = 3;
        m.action = 0x55;
        m.clips = 2;
        m.weapon = 0xABC;
        assert_eq!(h.events[0].1, anim::melee_data(&m));
        assert!(h
            .logs
            .iter()
            .any(|l| l == "melee: ours move 0x00000055 (1 sent)"));
        assert_eq!(
            h.log_last(),
            "melee: ours starts, target #3 (entity known), weapon 0xABC"
        );
        s.melee_ours(&mut h, 100, 6010);
        assert_eq!(s.melee_sent, 1);
    }

    #[test]
    fn melee_event_repeats_updates_and_clears_tasks_on_end() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        let (_, mut rm) = bob_remote(7, 207, ENTITY_PLAYER);
        rm.melee_on = true;
        rm.melee.target = 3;
        rm.melee_at = 100;
        let mut m = anim::Melee::default();
        m.phase = 1;
        m.target = 3;
        m.action = 0x77;
        m.clips = 4;
        m.weapon = 9;
        let d = anim::melee_data(&m);
        s.melee_event(&mut h, 7, &mut rm, &d, 2000);
        assert!(rm.moves_heard);
        assert_eq!(rm.melee_at, 2000);
        assert_eq!(rm.melee.weapon, 9);
        assert_eq!(rm.move_want, 0x77);
        assert_eq!(rm.move_clips, 4);
        assert_eq!(rm.move_at, 2000);
        assert_eq!(s.move_stats.tried, 1);
        assert!(h.logs.is_empty());

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        let (_, mut rm) = bob_remote(7, 207, ENTITY_PLAYER);
        rm.name = "Eve".to_string();
        let mut m = anim::Melee::default();
        m.phase = 1;
        m.target = 1;
        m.weapon = 0x22;
        let d = anim::melee_data(&m);
        s.melee_event(&mut h, 7, &mut rm, &d[..11], 3000);
        assert_eq!(rm.melee_on, true);
        assert_eq!(rm.melee_since, 3000);
        assert_eq!(
            h.log_last(),
            "melee: player 7 (Eve) fights, target #1 (us), weapon 0x22"
        );
        assert!(!rm.moves_heard);

        rm.melee_tasked = 5;
        rm.melee_leashed = true;
        let m = anim::Melee::default();
        let d = anim::melee_data(&m);
        s.melee_event(&mut h, 7, &mut rm, &d, 4000);
        assert!(!rm.melee_on);
        assert_eq!(rm.melee_tasked, 0);
        assert!(!rm.melee_leashed);
        assert!(h.bbs.contains(&(7, "melee-end".to_string(), 0.0)));
        assert!(h.calls.contains(&"clear_tasks 207".to_string()));
        assert_eq!(
            h.log_last(),
            "melee: player 7 (Eve) tasks cleared: it follows its pose again"
        );
    }

    #[test]
    fn melee_proof_strikes_and_guard() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.my_id = 1;
        h.player_ped = 100;
        h.health.insert(100, 100);
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        rm.move_playing = 0x66;
        assert!(s.melee_strikes_us(&mut h, &mut rm, 1000));
        assert_eq!(rm.strike_move, 0x66);
        assert_eq!(rm.strike_at, 1000);
        assert_eq!(s.melee_proof.until, 1000 + anim::K_MELEE_PROOF_MS);
        assert!(s.melee_struck_us(&rm, 1000));
        assert!(!s.melee_struck_us(&rm, 4000));
        assert!(s.melee_proof(&mut h, 100, 1500));
        assert!(h.calls.contains(&"proofs 100 16".to_string()));
        assert!(!s.melee_proof(&mut h, 100, 5000));
        assert!(h.calls.contains(&"proofs 100 0".to_string()));
        h.health.insert(100, 50);
        s.melee_proof.broken = true;
        assert!(!s.melee_strikes_us(&mut h, &mut rm, 5100));

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.exists.insert(100);
        s.melee_guard.until = 2000;
        s.melee_guard(&mut h, 100, 1000);
        assert!(s.melee_guard.on);
        assert_eq!(s.melee_guard.who, 100);
        assert_eq!(s.melee_guard.lines, 1);
        assert_eq!(
            h.log_last(),
            "melee: guard on: a copy fires its own weapon; its bullets cannot hurt us here"
        );
        assert!(h.calls.contains(&"immune 100 true".to_string()));
        s.melee_guard(&mut h, 100, 2500);
        assert!(!s.melee_guard.on);
        assert_eq!(s.melee_guard.lines, 2);
        assert_eq!(h.log_last(), "melee: guard off: civilians can hurt us again");

        s.melee_guard.until = 3000;
        h.immune = false;
        s.melee_guard(&mut h, 100, 2600);
        assert!(s.melee_guard.broken);
        assert_eq!(s.melee_guard.until, 0);
        assert_eq!(
            h.log_last(),
            "melee: guard: SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP failed (guarded): copies fighting us only face us"
        );
    }

    #[test]
    fn melee_watch_stops_a_struck_copy_when_grabbed() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        h.player_ped = 100;
        h.health.insert(100, 100);
        h.exists.insert(204);
        let mut rm = bob_remote(4, 204, ENTITY_PLAYER).1;
        rm.strike_at = 900;
        rm.strike_move = 0x88;
        rm.move_want = 0x88;
        rm.move_playing = 0x88;
        rm.melee_tasked = 5;
        h.remotes.insert(4, rm);
        h.grabbed = Some(true);
        s.melee_watch(&mut h, 100, 1000);
        assert!(s.grab_moves.contains(&0x88));
        assert_eq!(s.grabs, 1);
        assert_eq!(s.held_since, 1000);
        assert_eq!(
            h.log_last(),
            "melee: we are grabbed while player 4 (Bob)'s copy fights us: it is stopped (1 so far)"
        );
        assert!(h.calls.contains(&"clear_imm 204".to_string()));
        let rm = h.remote(4).unwrap();
        assert_eq!(rm.move_want, 0);
        assert_eq!(rm.move_playing, 0);
        assert_eq!(rm.strike_at, 0);
        assert_eq!(rm.melee_hold_until, 6000);
        assert_eq!(rm.melee_tasked, 0);
    }

    #[test]
    fn melee_remote_face_us_ai_and_timeout() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        h.player_ped = 100;
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        h.exists.insert(200);
        h.coords.insert(200, [0.0, 0.0, 0.0]);
        h.coords.insert(100, [1.0, 0.0, 0.0]);
        rm.melee_on = true;
        rm.melee.target = 1;
        rm.melee_at = 2000;
        assert!(!s.melee_remote(&mut h, 2, &mut rm, [0.0, 0.0, 0.0], 3000));
        assert!(h.calls.iter().any(|c| c.starts_with("heading 200 -1.57")));
        assert_eq!(
            h.log_last(),
            "melee: player 2 (Bob) fights us: its copy faces us and plays only their moves (melee_at_us=0); its hits come as HURT"
        );
        assert!(rm.melee_faced_said);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        h.exists.insert(200);
        h.exists.insert(700);
        h.npc_refs.insert(7, 700);
        h.coords.insert(200, [0.0, 0.0, 0.0]);
        rm.melee_on = true;
        rm.melee.target = 7;
        rm.melee_at = 2000;
        rm.melee_since = 0;
        assert!(s.melee_remote(&mut h, 2, &mut rm, [0.0, 0.0, 0.0], 3000));
        assert_eq!(h.shields, vec![(7, 5500)]);
        assert!(h.bbs.contains(&(2, "combat".to_string(), 7.0)));
        assert!(h.calls.contains(&"combat 200 700 0 0 0 0".to_string()));
        assert!(h.calls.contains(&format!("set_weapon 200 {}", arm::UNARMED as u64)));
        assert_eq!(
            h.log_last(),
            "melee: player 2 (Bob) TASK_COMBAT_PED at #7 (first)"
        );
        assert_eq!(rm.melee_tasked, 3000);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        s.ped_guard = 0;
        h.my_id = 1;
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        h.exists.insert(200);
        rm.melee_on = true;
        rm.melee.target = 7;
        rm.melee_at = 0;
        assert!(!s.melee_remote(&mut h, 2, &mut rm, [0.0, 0.0, 0.0], 9000));
        assert!(!rm.melee_on);
        assert_eq!(
            h.log_last(),
            "melee: player 2 (Bob) no news for 8 s: stops fighting here"
        );
    }

    #[test]
    fn melee_slide_moves_a_fraction_towards_the_pose() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        let (_, mut rm) = bob_remote(2, 200, ENTITY_PLAYER);
        h.coords.insert(200, [0.0, 0.0, 0.0]);
        s.melee_slide(&mut h, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.move_slid_at, 1000);
        assert!(h.calls[0].starts_with("coords 200 0.1,0.0,0.0 true true false"));
        h.calls.clear();
        s.melee_slide(&mut h, &mut rm, [5.0, 0.0, 0.0], 1000);
        assert!(h.calls.is_empty());
        h.calls.clear();
        h.coords.insert(200, [0.0, 0.0, 0.0]);
        s.melee_slide(&mut h, &mut rm, [0.01, 0.0, 0.0], 1000);
        assert!(h.calls.is_empty());
    }


    #[test]
    fn car_fns_ready_checks_the_dump_once() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        assert!(!s.car_fns_ready(&mut h));
        assert_eq!(s.car_fns, 0);
        assert_eq!(h.log_last(), "car controls: off (no game image)");

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.heads_bad.insert(K_CAR_FNS[3].rva);
        assert!(!s.car_fns_ready(&mut h));
        assert_eq!(
            h.log_last(),
            "car controls: off: the controls store at +0x4EC2D10 is not what the dump has (00 11 22); nothing is called"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        assert!(s.car_fns_ready(&mut h));
        assert_eq!(h.log_last(), "car controls: the 7 functions match the dump");
        assert!(s.car_fns_ready(&mut h));
        assert_eq!(h.logs.len(), 1);
    }

    fn controls_fixture() -> anim::Controls {
        anim::Controls {
            steer: 0.5,
            throttle: 1.0,
            brake: 0.0,
            handbrake: 0.25,
        }
    }

    fn car_ours_host() -> Mock {
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.my_vehicles.push((5, 900));
        h.ped_in_any.insert(100);
        h.ped_using.insert(100, 900);
        h.seats.insert((900, -1), 100);
        h.store = 77;
        h.car_read_value = Some(controls_fixture());
        h
    }

    #[test]
    fn car_controls_ours_sends_on_change_and_keeps_pushing_while_due() {
        let mut s = AnimSync::new();
        let mut h = car_ours_host();
        s.car_controls_ours(&mut h, 100, 1000);
        assert!(h
            .logs
            .iter()
            .any(|l| l == "car controls: on (sending ours, writing the others' into their copies)"));
        assert_eq!(h.controls.len(), 1);
        assert_eq!(h.controls[0].0, 5);
        assert_eq!(h.controls[0].1, anim::controls_data(&controls_fixture()));
        assert_eq!(
            h.log_last(),
            "car controls: ours (vehicle 5) steer 0.50 throttle 1.00 brake 0.00 handbrake 0.25"
        );
        assert_eq!(h.unlocks, 1);
        assert_eq!(s.car_sent_for, 5);
        assert_eq!(s.car_last_sent, 1000);
        assert_eq!(s.car_last_log, 1000);

        s.car_controls_ours(&mut h, 100, 1100);
        assert_eq!(h.controls.len(), 1);
        assert_eq!(s.car_last_log, 1000);
        s.car_controls_ours(&mut h, 100, 2000);
        assert_eq!(h.controls.len(), 2);
        assert_eq!(s.car_last_log, 2000);
        assert_eq!(h.logs.iter().filter(|l| l.starts_with("car controls: ours")).count(), 2);
        assert_eq!(h.unlocks, 3);

        h.car_read_value = Some(anim::Controls {
            steer: -0.5,
            throttle: 0.0,
            brake: 0.0,
            handbrake: 0.0,
        });
        s.car_controls_ours(&mut h, 100, 2050);
        assert_eq!(h.controls.len(), 3);
    }

    #[test]
    fn car_controls_ours_turns_off_when_slow_or_broken() {
        let mut s = AnimSync::new();
        let mut h = car_ours_host();
        h.now_ms_calls = vec![0, 100, 0, 100, 0, 100];
        s.car_controls_ours(&mut h, 100, 1000);
        assert_eq!(s.car_slow, 1);
        assert!(s.cfg.car_controls_send);
        s.car_controls_ours(&mut h, 100, 2000);
        assert_eq!(s.car_slow, 2);
        s.car_controls_ours(&mut h, 100, 3000);
        assert_eq!(s.car_slow, 3);
        assert!(!s.cfg.car_controls_send);
        assert_eq!(
            h.log_last(),
            "car controls: sending off for this session: reading ours took over 50 ms 3 times in a row"
        );

        let mut s = AnimSync::new();
        let mut h = car_ours_host();
        h.store = u64::MAX;
        s.car_controls_ours(&mut h, 100, 1000);
        assert_eq!(s.car_fns, 0);
        assert_eq!(
            h.log_last(),
            "car controls: the vehicle's store lookup failed (guarded): off for this session"
        );

        let mut s = AnimSync::new();
        let mut h = car_ours_host();
        h.lock_ok = false;
        s.car_controls_ours(&mut h, 100, 1000);
        assert_eq!(s.car_fns, 0);
        assert_eq!(
            h.log_last(),
            "car controls: the script lock failed (guarded): off for this session"
        );
        assert_eq!(h.unlocks, 0);
    }

    #[test]
    fn car_controls_remote_writes_and_reads_back_once_a_second() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.exists.insert(900);
        h.store = 77;
        h.car_read_value = Some(controls_fixture());
        let (_, mut rm) = bob_remote(5, 900, ENTITY_VEHICLE);
        rm.controls_at = 1000;
        rm.controls = controls_fixture();
        s.car_controls_remote(&mut h, 5, &rm, 1000);
        assert_eq!(
            h.log_last(),
            "car controls: vehicle 5 written steer 0.50 throttle 1.00 brake 0.00 handbrake 0.25 | read back steer 0.500000"
        );
        assert_eq!(s.car_remote_last_log, 1000);
        assert_eq!(h.unlocks, 1);
        s.car_controls_remote(&mut h, 5, &rm, 1500);
        assert_eq!(s.car_remote_last_log, 1000);
        assert_eq!(h.unlocks, 2);

        h.store = 0;
        s.car_controls_remote(&mut h, 5, &rm, 2000);
        assert_eq!(h.log_last(), "car controls: vehicle 5 has no controls store");
        assert_eq!(s.car_remote_last_log, 2000);

        let mut h = Mock::new();
        h.exists.insert(900);
        let mut s = AnimSync::new();
        rm.controls_at = 0;
        s.car_controls_remote(&mut h, 5, &rm, 3000);
        assert_eq!(h.unlocks, 0);
        assert!(h.logs.is_empty());
    }

    fn jack_host(srv: bool) -> Mock {
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.player_ped = 100;
        h.srv = srv;
        h.entering = Some((900, 2));
        h.seats.insert((900, 2), 300);
        h.my_vehicles.push((7, 900));
        let rm = bob_remote(4, 300, ENTITY_PLAYER).1;
        h.remotes.insert(4, rm);
        h
    }

    #[test]
    fn jack_guard_asks_the_server_to_take_the_seat() {
        let mut s = AnimSync::new();
        let mut h = jack_host(true);
        assert!(s.jack_guard(&mut h, 100, 5000));
        assert_eq!(s.jack, JackTry { veh: 900, seat: 2, at: 5000 });
        assert_eq!(h.seat_asks, vec![(7, 2, 5000)]);
        assert_eq!(h.seat_holds, vec![(7, 2, 4, 11000)]);
        assert_eq!(h.blobs, vec![(12, vec![7, 0, 2, 2])]);
        assert_eq!(
            h.log_last(),
            "jack: seat 2 of vehicle 7 is #4's: we ask the server to take it (the game pulls them out)"
        );
        assert!(s.jack_guard(&mut h, 100, 5200));
        assert_eq!(h.seat_asks.len(), 1);
        assert_eq!(h.logs.len(), 1);
        assert!(!s.jack_guard(&mut h, 100, 5600));
        assert_eq!(h.seat_asks.len(), 1);
    }

    #[test]
    fn jack_guard_free_seat_and_full_car() {
        let mut s = AnimSync::new();
        s.cfg.jack_sync = false;
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.srv = true;
        h.entering = Some((900, 0));
        h.seats.insert((900, 0), 300);
        h.seats.insert((900, -1), 888);
        h.my_vehicles.push((7, 900));
        h.remotes.insert(4, bob_remote(4, 300, ENTITY_PLAYER).1);
        assert!(s.jack_guard(&mut h, 100, 5000));
        assert_eq!(h.seat_asks.len(), 0);
        assert_eq!(h.calls, vec!["enter_vehicle 100 900 20000 1 1 1".to_string()]);
        assert_eq!(
            h.log_last(),
            "jack guard: seat 0 of vehicle 7 is #4's: we get into free seat 1 instead (the server is asked for it)"
        );
        assert_eq!(s.jack.seat, 1);

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.entering = Some((900, 0));
        h.seats.insert((900, 0), 300);
        h.seats.insert((900, -1), 888);
        h.my_vehicles.push((7, 900));
        h.remotes.insert(4, bob_remote(4, 300, ENTITY_PLAYER).1);
        assert!(s.jack_guard(&mut h, 100, 5000));
        assert_eq!(h.calls, vec!["into_vehicle 100 900 1".to_string()]);
        assert_eq!(
            h.log_last(),
            "jack guard: seat 0 of vehicle 7 is #4's: put in free seat 1"
        );

        let mut s = AnimSync::new();
        s.cfg.jack_sync = false;
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.srv = true;
        h.entering = Some((900, 0));
        h.seats.insert((900, 0), 300);
        h.seats.insert((900, -1), 888);
        h.my_vehicles.push((7, 900));
        h.remotes.insert(4, bob_remote(4, 300, ENTITY_PLAYER).1);
        h.max_pax.insert(900, 2);
        for seat in -1..2 {
            h.seat_free.insert((900, seat), false);
        }
        assert!(s.jack_guard(&mut h, 100, 5000));
        assert_eq!(h.seat_asks.len(), 0);
        assert_eq!(h.calls, vec!["clear_tasks 100".to_string()]);
        assert_eq!(
            h.enter_stops,
            vec!["jack guard: the seat is another player's and the car is full".to_string()]
        );
        assert_eq!(
            h.log_last(),
            "jack guard: seat 0 of vehicle 7 is #4's and no seat is free (of 3): we stop getting in"
        );
        assert_eq!(
            h.chat_notes,
            vec![("seat".to_string(), "that seat is taken and the car is full".to_string())]
        );
    }

    #[test]
    fn jack_guard_refused_seat_falls_back_to_the_old_way_and_unknown_driver_ignored() {
        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.srv = true;
        h.entering = Some((900, 0));
        h.seats.insert((900, 0), 300);
        h.seats.insert((900, -1), 888);
        h.my_vehicles.push((7, 900));
        h.remotes.insert(4, bob_remote(4, 300, ENTITY_PLAYER).1);
        s.jack_refused = JackRefused { veh: 900, seat: 0, until: 8000 };
        assert!(s.jack_guard(&mut h, 100, 5000));
        assert_eq!(h.seat_asks.len(), 0);
        assert_eq!(h.calls, vec!["enter_vehicle 100 900 20000 1 1 1".to_string()]);
        assert_eq!(
            h.log_last(),
            "jack guard: seat 0 of vehicle 7 is #4's: we get into free seat 1 instead (the server is asked for it)"
        );

        let mut s = AnimSync::new();
        let mut h = Mock::new();
        h.base = 7;
        h.my_id = 1;
        h.entering = Some((900, 0));
        h.seats.insert((900, 0), 555);
        assert!(!s.jack_guard(&mut h, 100, 5000));
        assert_eq!(s.jack.veh, 0);
    }

}
