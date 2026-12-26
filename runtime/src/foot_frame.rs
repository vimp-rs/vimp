use std::collections::VecDeque;

use crate::blend;
use crate::foot_drive::{self, CoreBudget, CoreCfg, CoreOut, CoreRemote};
use crate::foot_events::{self, EventRemote, FootEvent};
use crate::foot_gate::{self, FootGateCfg, GateRemote, GateState};
use crate::foot_head::{self, HeadCfg, HeadOut, HeadRemote, K_MIRROR_ID};
use crate::foot_hold;
use crate::foot_jump::{self, JumpCfg, JumpRemote};
use crate::foot_jump_prep::{self, JumpPrepRemote};
use crate::foot_jump_verdict::{self, JumpVerdictRemote};
use crate::foot_land::{self, LandRemote};
use crate::foot_report::{self, FootReportCfg, FootReportRemote};
use crate::diag_log::NetStats;
use crate::jump_mirror::JumpTest;
use crate::remote_state::MirrorStats;
use crate::remote_timing;
use crate::ridesync::F_VEHICLE;
use crate::taskgate;
use crate::wire::Pose;

#[derive(Debug, Clone, Copy)]
pub struct FrameCfg {
    pub core: CoreCfg,
    pub report: FootReportCfg,
    pub jump_place: i32,
    pub jump_hold_ms: i32,
    pub error_blend_ms: i32,
    pub death_sync: bool,
    pub mirror_id: u16,
}

impl FrameCfg {
    pub fn defaults() -> Self {
        FrameCfg {
            core: CoreCfg::defaults(),
            report: FootReportCfg {
                observe: false,
                ahead_ms: 500,
            },
            jump_place: 2,
            jump_hold_ms: 800,
            error_blend_ms: 200,
            death_sync: true,
            mirror_id: K_MIRROR_ID,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FrameRemote {
    pub core: CoreRemote,
    pub blend: blend::Offset,
    pub spawned: bool,
    pub next_spawn_try: u64,
    pub veh_net: u16,
    pub last_report: u64,
    pub last_err: f32,
    pub stance: i32,
    pub up_at: u64,
    pub events: VecDeque<FootEvent>,
    pub events_played: i32,
    pub net: NetStats,
    pub reload_ped: u64,
    pub reload_at: u64,
    pub reload_took: i32,
    pub jump_variant: i32,
    pub jump_anim_at: u64,
    pub jump_seen: bool,
    pub jump_z: f32,
    pub jump_x: f32,
    pub jump_y: f32,
    pub jump_to_x: f32,
    pub jump_to_y: f32,
    pub jump_to_h: f32,
    pub jump_rise: f32,
    pub jump_travel: f32,
    pub jump_sender_z: f32,
    pub jump_speed: f32,
    pub jump_way: i32,
    pub jump_following: bool,
    pub jump_landed: bool,
    pub jump_landed_at: u64,
    pub jump_retries: i32,
    pub jump_force_at: u64,
    pub delayed_jump_at: u64,
    pub jump_delayed: bool,
    pub jump_game: bool,
    pub jump_still: bool,
    pub jump_placed_now: bool,
    pub run_jump_at: u64,
    pub run_jump_low: f32,
    pub jump_retries_total: i32,
    pub gated: u32,
}

impl Default for FrameRemote {
    fn default() -> Self {
        FrameRemote {
            core: CoreRemote::player(),
            blend: blend::Offset::default(),
            spawned: false,
            next_spawn_try: 0,
            veh_net: 0,
            last_report: 0,
            last_err: 0.0,
            stance: 0,
            up_at: 0,
            events: VecDeque::new(),
            events_played: 0,
            net: NetStats::default(),
            reload_ped: 0,
            reload_at: 0,
            reload_took: -1,
            jump_variant: -1,
            jump_anim_at: 0,
            jump_seen: false,
            jump_z: 0.0,
            jump_x: 0.0,
            jump_y: 0.0,
            jump_to_x: 0.0,
            jump_to_y: 0.0,
            jump_to_h: 0.0,
            jump_rise: 0.0,
            jump_travel: 0.0,
            jump_sender_z: 0.0,
            jump_speed: 0.0,
            jump_way: -1,
            jump_following: false,
            jump_landed: false,
            jump_landed_at: 0,
            jump_retries: 0,
            jump_force_at: 0,
            delayed_jump_at: 0,
            jump_delayed: false,
            jump_game: false,
            jump_still: false,
            jump_placed_now: false,
            run_jump_at: 0,
            run_jump_low: 0.0,
            jump_retries_total: 0,
            gated: 0,
        }
    }
}

impl FrameRemote {
    pub fn player() -> Self {
        FrameRemote::default()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameOut {
    pub head: HeadOut,
    pub gated: bool,
    pub back23: bool,
    pub held: bool,
    pub stanced: bool,
    pub meleed: bool,
    pub ran_core: bool,
    pub core: CoreOut,
}

pub trait Host {
    fn shared_now(&mut self, now: u64) -> u32;
    fn net_speed(&mut self, net: u16) -> f32;
    fn ped_speed(&mut self, ped: u64) -> f32;
    fn ped_heading(&mut self, ped: u64) -> f32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn set_ped_coords(&mut self, ped: u64, pos: [f32; 3], last: f32);
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]);
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn force_ped_update(&mut self, ped: u64);
    fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32);
    fn clear_ped_tasks(&mut self, ped: u64);
    fn clear_ped_tasks_immediately(&mut self, ped: u64);
    fn task_stand_still(&mut self, ped: u64, ms: i32);
    fn task_jump(&mut self, ped: u64, force: bool);
    fn task_jump_2(&mut self, ped: u64, to: [f32; 3]);
    fn task_jump_4(&mut self, ped: u64);
    fn task_jump_11(&mut self, ped: u64);
    fn jump_game_task(&mut self, ped: u64);
    fn task_climb(&mut self, ped: u64);
    fn force_ped_motion_state(&mut self, ped: u64, state: u32);
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()>;
    fn go_straight_cells(
        &mut self,
        ped: u64,
        x: f32,
        y: f32,
        z: f32,
        speed: f32,
        timeout_ms: i32,
        slide: f32,
        heading: f32,
    );
    fn task_go_to_coord_any_means(&mut self, ped: u64, goal: [f32; 3], gait: f32);
    fn is_ped_jumping(&mut self, ped: u64) -> bool;
    fn is_ped_climbing(&mut self, ped: u64) -> bool;
    fn ped_orders_ok(&mut self, ped: u64) -> bool;
    fn state_flags(&mut self, ped: u64) -> u8;
    fn blackbox_pos(&mut self, id: u16, tag: &str, pos: [f32; 3]);
    fn blackbox_val(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32);
    fn log(&mut self, line: String);
    fn car_controls_remote(&mut self, id: u16, now: u64);
    fn drive_vehicle(&mut self, id: u16, now: u64);
    fn does_entity_exist(&mut self, ped: u64) -> bool;
    fn forget_phone_copy(&mut self, id: u16);
    fn forget_body_playback(&mut self, id: u16);
    fn hold_dead(&mut self, id: u16, now: u64) -> bool;
    fn suspend_phone(&mut self, id: u16, now: u64);
    fn carry_held(&mut self, id: u16, ped: u64) -> bool;
    fn npc_hold_dead(&mut self, id: u16) -> bool;
    fn is_entity_dead(&mut self, ped: u64) -> bool;
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn remote_orders_ok(&mut self, id: u16, now: u64) -> bool;
    fn phone_remote(&mut self, id: u16, now: u64);
    fn apply_weapon(&mut self, id: u16);
    fn injured_remote(&mut self, id: u16, injured: bool);
    fn ride_follow(&mut self, id: u16, ped: u64, in_vehicle: bool, now: u64) -> bool;
    fn play_seated_events(&mut self, id: u16, now: u64);
    fn board_remote(&mut self, id: u16, now: u64) -> bool;
    fn seat_ped(&mut self, id: u16, now: u64) -> bool;
    fn player_ped(&mut self) -> u64;
    fn is_entity_visible(&mut self, ped: u64) -> bool;
    fn set_entity_visible(&mut self, ped: u64, visible: bool);
    fn set_entity_alpha(&mut self, ped: u64, alpha: i32, skin: bool);
    fn mirror_measure(&mut self, id: u16, pose: &Pose, err: f32, now: u64);
    fn synctest_expire(&mut self, id: u16, t: u32);
    fn shot_skipped(&mut self, id: u16, skip: usize);
    fn melee_event(&mut self, id: u16, data: &[u8], now: u64);
    fn play_shot(&mut self, id: u16, event: &FootEvent, now: u64);
    fn play_reload(&mut self, id: u16, data: &[u8], late: i32) -> bool;
    fn task_gate_ask(&mut self, c: taskgate::Cond) -> i32;
    fn stance_remote(&mut self, id: u16, pose: &Pose, now: u64) -> bool;
    fn melee_remote(&mut self, id: u16, pos: [f32; 3], now: u64) -> bool;
}

struct HeadBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> remote_timing::Host for HeadBridge<'_, H> {
    fn shared_now(&mut self, now: u64) -> u32 {
        self.h.shared_now(now)
    }
    fn entity_speed(&mut self, net: u16) -> f32 {
        self.h.net_speed(net)
    }
}

impl<H: Host> foot_head::Host for HeadBridge<'_, H> {
    fn car_controls_remote(&mut self, id: u16, now: u64) {
        self.h.car_controls_remote(id, now)
    }
    fn drive_vehicle(&mut self, id: u16, now: u64) {
        self.h.drive_vehicle(id, now)
    }
    fn does_entity_exist(&mut self, ped: u64) -> bool {
        self.h.does_entity_exist(ped)
    }
    fn forget_phone_copy(&mut self, id: u16) {
        self.h.forget_phone_copy(id)
    }
    fn forget_body_playback(&mut self, id: u16) {
        self.h.forget_body_playback(id)
    }
    fn hold_dead(&mut self, id: u16, now: u64) -> bool {
        self.h.hold_dead(id, now)
    }
    fn suspend_phone(&mut self, id: u16, now: u64) {
        self.h.suspend_phone(id, now)
    }
    fn carry_held(&mut self, id: u16, ped: u64) -> bool {
        self.h.carry_held(id, ped)
    }
    fn npc_hold_dead(&mut self, id: u16) -> bool {
        self.h.npc_hold_dead(id)
    }
    fn is_entity_dead(&mut self, ped: u64) -> bool {
        self.h.is_entity_dead(ped)
    }
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.h.is_ped_in_any_vehicle(ped)
    }
    fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
        self.h.entity_coords(ped)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        self.h.set_ped_coords(ped, pos, -1.0)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        self.h.set_entity_heading(ped, heading)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
        self.h.blackbox_pos(id, tag, pos)
    }
    fn remote_orders_ok(&mut self, id: u16, now: u64) -> bool {
        self.h.remote_orders_ok(id, now)
    }
    fn phone_remote(&mut self, id: u16, now: u64) {
        self.h.phone_remote(id, now)
    }
    fn apply_weapon(&mut self, id: u16) {
        self.h.apply_weapon(id)
    }
    fn injured_remote(&mut self, id: u16, injured: bool) {
        self.h.injured_remote(id, injured)
    }
    fn ride_follow(&mut self, id: u16, ped: u64, in_vehicle: bool, now: u64) -> bool {
        self.h.ride_follow(id, ped, in_vehicle, now)
    }
    fn play_seated_events(&mut self, id: u16, now: u64) {
        self.h.play_seated_events(id, now)
    }
    fn board_remote(&mut self, id: u16, now: u64) -> bool {
        self.h.board_remote(id, now)
    }
    fn seat_ped(&mut self, id: u16, now: u64) -> bool {
        self.h.seat_ped(id, now)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

struct ReportBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> remote_timing::Host for ReportBridge<'_, H> {
    fn shared_now(&mut self, now: u64) -> u32 {
        self.h.shared_now(now)
    }
    fn entity_speed(&mut self, net: u16) -> f32 {
        self.h.net_speed(net)
    }
}

impl<H: Host> foot_report::Host for ReportBridge<'_, H> {
    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.h.entity_coords(entity)
    }
    fn player_ped(&mut self) -> u64 {
        self.h.player_ped()
    }
    fn is_entity_visible(&mut self, entity: u64) -> bool {
        self.h.is_entity_visible(entity)
    }
    fn set_entity_visible(&mut self, entity: u64, visible: bool) {
        self.h.set_entity_visible(entity, visible)
    }
    fn set_entity_alpha(&mut self, entity: u64, alpha: i32, skin: bool) {
        self.h.set_entity_alpha(entity, alpha, skin)
    }
    fn mirror_measure(&mut self, id: u16, pose: &Pose, err: f32, now: u64) {
        self.h.mirror_measure(id, pose, err, now)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

struct VerdictBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_jump_verdict::Host for VerdictBridge<'_, H> {
    fn is_ped_jumping(&mut self, ped: u64) -> bool {
        self.h.is_ped_jumping(ped)
    }
    fn is_ped_climbing(&mut self, ped: u64) -> bool {
        self.h.is_ped_climbing(ped)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

struct GateBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_gate::Host for GateBridge<'_, H> {
    fn task_gate_ask(&mut self, c: taskgate::Cond) -> i32 {
        self.h.task_gate_ask(c)
    }
    fn stance_remote(&mut self, id: u16, pose: &Pose, now: u64) -> bool {
        self.h.stance_remote(id, pose, now)
    }
    fn is_entity_dead(&mut self, ped: u64) -> bool {
        self.h.is_entity_dead(ped)
    }
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.h.is_ped_in_any_vehicle(ped)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
        self.h.blackbox_pos(id, tag, pos)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        self.h.set_ped_coords(ped, pos, -1.0)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

struct EventsBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> remote_timing::Host for EventsBridge<'_, H> {
    fn shared_now(&mut self, now: u64) -> u32 {
        self.h.shared_now(now)
    }
    fn entity_speed(&mut self, net: u16) -> f32 {
        self.h.net_speed(net)
    }
}

impl<H: Host> foot_events::Host for EventsBridge<'_, H> {
    fn synctest_expire(&mut self, id: u16, t: u32) {
        self.h.synctest_expire(id, t)
    }
    fn shot_skipped(&mut self, id: u16, skip: usize) {
        self.h.shot_skipped(id, skip)
    }
    fn melee_event(&mut self, id: u16, data: &[u8], now: u64) {
        self.h.melee_event(id, data, now)
    }
    fn play_shot(&mut self, id: u16, event: &FootEvent, now: u64) {
        self.h.play_shot(id, event, now)
    }
    fn play_reload(&mut self, id: u16, data: &[u8], late: i32) -> bool {
        self.h.play_reload(id, data, late)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

struct JumpBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_hold::Host for JumpBridge<'_, H> {
    fn is_ped_jumping(&mut self, ped: u64) -> bool {
        self.h.is_ped_jumping(ped)
    }
    fn is_ped_climbing(&mut self, ped: u64) -> bool {
        self.h.is_ped_climbing(ped)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
        self.h.blackbox_pos(id, tag, pos)
    }
    fn clear_ped_tasks(&mut self, ped: u64) {
        self.h.clear_ped_tasks(ped)
    }
    fn force_ped_motion_state(&mut self, ped: u64, state: u32) {
        self.h.force_ped_motion_state(ped, state)
    }
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
        self.h.speed_vec_native(ped)
    }
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
        self.h.set_entity_velocity(ped, vel)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        self.h.set_ped_coords(ped, pos, -1.0)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        self.h.set_entity_heading(ped, heading)
    }
    fn ped_orders_ok(&mut self, ped: u64) -> bool {
        self.h.ped_orders_ok(ped)
    }
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
        self.h.set_ped_move_rate_override(ped, rate)
    }
    fn task_jump(&mut self, ped: u64, force: bool) {
        self.h.task_jump(ped, force)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

impl<H: Host> foot_jump::Host for JumpBridge<'_, H> {
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.h.set_ped_desired_move_blend_ratio(ped, ratio)
    }
    fn task_jump_2(&mut self, ped: u64, to: [f32; 3]) {
        self.h.task_jump_2(ped, to)
    }
    fn task_jump_11(&mut self, ped: u64) {
        self.h.task_jump_11(ped)
    }
    fn jump_game_task(&mut self, ped: u64) {
        self.h.jump_game_task(ped)
    }
    fn task_climb(&mut self, ped: u64) {
        self.h.task_climb(ped)
    }
    fn clear_ped_tasks_immediately(&mut self, ped: u64) {
        self.h.clear_ped_tasks_immediately(ped)
    }
    fn task_jump_4(&mut self, ped: u64) {
        self.h.task_jump_4(ped)
    }
    fn entity_heading(&mut self, entity: u64) -> f32 {
        self.h.entity_heading(entity)
    }
    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.h.entity_coords(entity)
    }
    fn state_flags(&mut self, ped: u64) -> u8 {
        self.h.state_flags(ped)
    }
    fn blackbox_value(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
        self.h.blackbox_val(id, tag, Some(pos), value)
    }
}

struct HoldBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_hold::Host for HoldBridge<'_, H> {
    fn is_ped_jumping(&mut self, ped: u64) -> bool {
        self.h.is_ped_jumping(ped)
    }
    fn is_ped_climbing(&mut self, ped: u64) -> bool {
        self.h.is_ped_climbing(ped)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
        self.h.blackbox_pos(id, tag, pos)
    }
    fn clear_ped_tasks(&mut self, ped: u64) {
        self.h.clear_ped_tasks(ped)
    }
    fn force_ped_motion_state(&mut self, ped: u64, state: u32) {
        self.h.force_ped_motion_state(ped, state)
    }
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
        self.h.speed_vec_native(ped)
    }
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
        self.h.set_entity_velocity(ped, vel)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        self.h.set_ped_coords(ped, pos, -1.0)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        self.h.set_entity_heading(ped, heading)
    }
    fn ped_orders_ok(&mut self, ped: u64) -> bool {
        self.h.ped_orders_ok(ped)
    }
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
        self.h.set_ped_move_rate_override(ped, rate)
    }
    fn task_jump(&mut self, ped: u64, force: bool) {
        self.h.task_jump(ped, force)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

struct LandBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_land::Host for LandBridge<'_, H> {
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        self.h.set_ped_coords(ped, pos, -1.0)
    }
    fn is_ped_jumping(&mut self, ped: u64) -> bool {
        self.h.is_ped_jumping(ped)
    }
    fn is_ped_climbing(&mut self, ped: u64) -> bool {
        self.h.is_ped_climbing(ped)
    }
}

struct CoreBridge<'a, H: Host> {
    h: &'a mut H,
}

impl<H: Host> foot_drive::Host for CoreBridge<'_, H> {
    fn shared_now(&mut self, now: u64) -> u32 {
        self.h.shared_now(now)
    }
    fn net_speed(&mut self, net: u16) -> f32 {
        self.h.net_speed(net)
    }
    fn ped_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
    }
    fn ped_heading(&mut self, ped: u64) -> f32 {
        self.h.ped_heading(ped)
    }
    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.h.entity_coords(entity)
    }
    fn entity_heading(&mut self, entity: u64) -> f32 {
        self.h.entity_heading(entity)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3], last: f32) {
        self.h.set_ped_coords(ped, pos, last)
    }
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
        self.h.set_entity_velocity(ped, vel)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        self.h.set_entity_heading(ped, heading)
    }
    fn force_ped_update(&mut self, ped: u64) {
        self.h.force_ped_update(ped)
    }
    fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.h.set_ped_max_move_blend_ratio(ped, ratio)
    }
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.h.set_ped_desired_move_blend_ratio(ped, ratio)
    }
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
        self.h.set_ped_move_rate_override(ped, rate)
    }
    fn clear_ped_tasks(&mut self, ped: u64) {
        self.h.clear_ped_tasks(ped)
    }
    fn task_stand_still(&mut self, ped: u64, ms: i32) {
        self.h.task_stand_still(ped, ms)
    }
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
        self.h.speed_vec_native(ped)
    }
    fn go_straight_cells(
        &mut self,
        ped: u64,
        x: f32,
        y: f32,
        z: f32,
        speed: f32,
        timeout_ms: i32,
        slide: f32,
        heading: f32,
    ) {
        self.h
            .go_straight_cells(ped, x, y, z, speed, timeout_ms, slide, heading)
    }
    fn task_go_to_coord_any_means(&mut self, ped: u64, goal: [f32; 3], gait: f32) {
        self.h.task_go_to_coord_any_means(ped, goal, gait)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32) {
        self.h.blackbox_val(id, tag, pos, value)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

fn jump_from(rm: &FrameRemote) -> JumpRemote {
    JumpRemote {
        name: rm.core.name.clone(),
        ped: rm.core.ped,
        jump_variant: rm.jump_variant,
        jump_anim: rm.core.jump_anim,
        jump_anim_at: rm.jump_anim_at,
        jump_seen: rm.jump_seen,
        jump_z: rm.jump_z,
        jump_x: rm.jump_x,
        jump_y: rm.jump_y,
        jump_to_x: rm.jump_to_x,
        jump_to_y: rm.jump_to_y,
        jump_to_h: rm.jump_to_h,
        jump_rise: rm.jump_rise,
        jump_travel: rm.jump_travel,
        jump_sender_z: rm.jump_sender_z,
        jump_speed: rm.jump_speed,
        jump_way: rm.jump_way,
        jump_following: rm.jump_following,
        jump_landed: rm.jump_landed,
        jump_landed_at: rm.jump_landed_at,
        jump_retries: rm.jump_retries,
        jump_force_at: rm.jump_force_at,
        delayed_jump_at: rm.delayed_jump_at,
        jump_delayed: rm.jump_delayed,
        jump_game: rm.jump_game,
        jump_still: rm.jump_still,
        jump_placed_now: rm.jump_placed_now,
        run_jump_at: rm.run_jump_at,
        run_jump_low: rm.run_jump_low,
        last_jump: rm.core.last_jump,
        follow_last_issued: rm.core.follow.last_issued,
        follow_last_task: rm.core.follow.last_task,
        follow_standing: rm.core.follow.standing,
    }
}

fn apply_jump(rm: &mut FrameRemote, j: &JumpRemote) {
    rm.core.ped = j.ped;
    rm.jump_variant = j.jump_variant;
    rm.core.jump_anim = j.jump_anim;
    rm.jump_anim_at = j.jump_anim_at;
    rm.jump_seen = j.jump_seen;
    rm.jump_z = j.jump_z;
    rm.jump_x = j.jump_x;
    rm.jump_y = j.jump_y;
    rm.jump_to_x = j.jump_to_x;
    rm.jump_to_y = j.jump_to_y;
    rm.jump_to_h = j.jump_to_h;
    rm.jump_rise = j.jump_rise;
    rm.jump_travel = j.jump_travel;
    rm.jump_sender_z = j.jump_sender_z;
    rm.jump_speed = j.jump_speed;
    rm.jump_way = j.jump_way;
    rm.jump_following = j.jump_following;
    rm.jump_landed = j.jump_landed;
    rm.jump_landed_at = j.jump_landed_at;
    rm.jump_retries = j.jump_retries;
    rm.jump_force_at = j.jump_force_at;
    rm.delayed_jump_at = j.delayed_jump_at;
    rm.jump_delayed = j.jump_delayed;
    rm.jump_game = j.jump_game;
    rm.jump_still = j.jump_still;
    rm.jump_placed_now = j.jump_placed_now;
    rm.run_jump_at = j.run_jump_at;
    rm.run_jump_low = j.run_jump_low;
    rm.core.last_jump = j.last_jump;
    rm.core.follow.last_issued = j.follow_last_issued;
    rm.core.follow.last_task = j.follow_last_task;
    rm.core.follow.standing = j.follow_standing;
}

fn hold_from(rm: &FrameRemote) -> foot_hold::HoldRemote {
    foot_hold::HoldRemote {
        name: rm.core.name.clone(),
        ped: rm.core.ped,
        jump_way: rm.jump_way,
        jump_speed: rm.jump_speed,
        jump_anim: rm.core.jump_anim,
        jump_following: rm.jump_following,
        jump_landed: rm.jump_landed,
        jump_landed_at: rm.jump_landed_at,
        jump_retries: rm.jump_retries,
        jump_force_at: rm.jump_force_at,
        delayed_jump_at: rm.delayed_jump_at,
        jump_delayed: rm.jump_delayed,
        jump_anim_at: rm.jump_anim_at,
        jump_z: rm.jump_z,
        jump_to_x: rm.jump_to_x,
        jump_to_y: rm.jump_to_y,
        jump_sender_z: rm.jump_sender_z,
        run_jump_low: rm.run_jump_low,
        last_jump: rm.core.last_jump,
        follow_standing: rm.core.follow.standing,
        vel_faulted: rm.core.vel_faulted,
        jump_retries_total: rm.jump_retries_total,
    }
}

fn apply_hold(rm: &mut FrameRemote, h: &foot_hold::HoldRemote) {
    rm.core.ped = h.ped;
    rm.jump_way = h.jump_way;
    rm.jump_speed = h.jump_speed;
    rm.core.jump_anim = h.jump_anim;
    rm.jump_following = h.jump_following;
    rm.jump_landed = h.jump_landed;
    rm.jump_landed_at = h.jump_landed_at;
    rm.jump_retries = h.jump_retries;
    rm.jump_force_at = h.jump_force_at;
    rm.delayed_jump_at = h.delayed_jump_at;
    rm.jump_delayed = h.jump_delayed;
    rm.core.last_jump = h.last_jump;
    rm.core.follow.standing = h.follow_standing;
    rm.core.vel_faulted = h.vel_faulted;
    rm.jump_retries_total = h.jump_retries_total;
}

fn land_from(rm: &FrameRemote) -> LandRemote {
    LandRemote {
        ped: rm.core.ped,
        jump_way: rm.jump_way,
        jump_speed: rm.jump_speed,
        jump_anim: rm.core.jump_anim,
        jump_landed: rm.jump_landed,
        jump_landed_at: rm.jump_landed_at,
        jump_following: rm.jump_following,
        last_jump: rm.core.last_jump,
        ps_at: rm.core.ps_at,
        follow_last_issued: rm.core.follow.last_issued,
    }
}

fn apply_land(rm: &mut FrameRemote, l: &LandRemote) {
    rm.jump_landed = l.jump_landed;
    rm.jump_landed_at = l.jump_landed_at;
    rm.core.ps_at = l.ps_at;
    rm.core.follow.last_issued = l.follow_last_issued;
}

pub fn foot_frame<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut FrameRemote,
    cfg: &FrameCfg,
    test: &mut JumpTest,
    budget: &mut CoreBudget,
    p: &mut Pose,
    now: u64,
    aim_holds: bool,
    aim_every_ms: f64,
    mstats: &mut MirrorStats,
    mtotal: &mut MirrorStats,
) -> FrameOut {
    let mut out = FrameOut::default();

    let mut hr = HeadRemote {
        name: rm.core.name.clone(),
        kind: rm.core.kind,
        ped: rm.core.ped,
        spawned: rm.spawned,
        next_spawn_try: rm.next_spawn_try,
        veh_net: rm.veh_net,
        blend: rm.blend,
        follow_last_issued: rm.core.follow.last_issued,
        follow_last_task: rm.core.follow.last_task,
        follow_standing: rm.core.follow.standing,
        ps_at: rm.core.ps_at,
    };
    let hcfg = HeadCfg {
        teleport_m: cfg.core.teleport_m,
        error_blend_ms: cfg.error_blend_ms,
        death_sync: cfg.death_sync,
        mirror_id: cfg.mirror_id,
        timing: cfg.core.timing,
        jitter: cfg.core.jitter,
    };
    let hout = {
        let mut bridge = HeadBridge { h: host };
        foot_head::foot_drive_head(
            &mut bridge,
            id,
            &mut hr,
            &mut rm.core.timing,
            &hcfg,
            p,
            now,
        )
    };
    rm.core.ped = hr.ped;
    rm.spawned = hr.spawned;
    rm.next_spawn_try = hr.next_spawn_try;
    rm.blend = hr.blend;
    rm.core.follow.last_issued = hr.follow_last_issued;
    rm.core.follow.last_task = hr.follow_last_task;
    rm.core.follow.standing = hr.follow_standing;
    rm.core.ps_at = hr.ps_at;
    out.head = hout;
    if hout.returned() {
        return out;
    }

    let cur = host.entity_coords(rm.core.ped);
    let speed = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1]).sqrt();

    let mut rr = FootReportRemote {
        name: rm.core.name.clone(),
        kind: rm.core.kind,
        ped: rm.core.ped,
        last_report: rm.last_report,
        last_err: rm.last_err,
        diag_move: rm.core.diag_move.clone(),
    };
    {
        let mut bridge = ReportBridge { h: host };
        foot_report::foot_report(
            &mut bridge,
            &cfg.report,
            &cfg.core.timing,
            &cfg.core.jitter,
            id,
            &mut rr,
            p,
            &rm.core.timing,
            now,
        );
    }
    rm.last_report = rr.last_report;
    rm.last_err = rr.last_err;
    rm.core.diag_move = rr.diag_move;

    let mut vr = JumpVerdictRemote {
        name: rm.core.name.clone(),
        ped: rm.core.ped,
        jump_variant: rm.jump_variant,
        jump_anim: rm.core.jump_anim,
        jump_anim_at: rm.jump_anim_at,
        jump_seen: rm.jump_seen,
        jump_z: rm.jump_z,
        jump_rise: rm.jump_rise,
        jump_travel: rm.jump_travel,
        jump_x: rm.jump_x,
        jump_y: rm.jump_y,
        jump_speed: rm.jump_speed,
        jump_way: rm.jump_way,
        jump_following: rm.jump_following,
        jump_retries: rm.jump_retries,
        last_jump: rm.core.last_jump,
    };
    {
        let mut bridge = VerdictBridge { h: host };
        foot_jump_verdict::foot_jump_verdict(&mut bridge, id, &mut vr, cur, test, now);
    }
    rm.jump_variant = vr.jump_variant;
    rm.core.jump_anim = vr.jump_anim;
    rm.jump_anim_at = vr.jump_anim_at;
    rm.jump_seen = vr.jump_seen;
    rm.jump_rise = vr.jump_rise;
    rm.jump_travel = vr.jump_travel;

    let mut gr = GateRemote {
        name: rm.core.name.clone(),
        ped: rm.core.ped,
        stance: rm.stance,
        up_at: rm.up_at,
        follow_last_issued: rm.core.follow.last_issued,
        follow_last_task: rm.core.follow.last_task,
        follow_standing: rm.core.follow.standing,
        ps_at: rm.core.ps_at,
        ps_stopping: rm.core.ps_stopping,
        stand_pending: rm.core.stand_pending,
        last_jump: rm.core.last_jump,
    };
    let mut gs = GateState { gated: rm.gated };
    let gated = {
        let gcfg = FootGateCfg {
            teleport_m: cfg.core.teleport_m,
        };
        let mut bridge = GateBridge { h: host };
        foot_gate::foot_task_gate(&mut bridge, &mut gs, id, &mut gr, p, cur, now, &gcfg)
    };
    rm.gated = gs.gated;
    rm.core.follow.last_issued = gr.follow_last_issued;
    rm.core.follow.last_task = gr.follow_last_task;
    rm.core.follow.standing = gr.follow_standing;
    rm.core.ps_at = gr.ps_at;
    rm.core.ps_stopping = gr.ps_stopping;
    rm.core.stand_pending = gr.stand_pending;
    if gated {
        out.gated = true;
        return out;
    }

    let mut er = EventRemote {
        name: rm.core.name.clone(),
        kind: rm.core.kind,
        ped: rm.core.ped,
        events: std::mem::take(&mut rm.events),
        events_played: rm.events_played,
        net: rm.net.clone(),
        reload_ped: rm.reload_ped,
        reload_at: rm.reload_at,
        reload_took: rm.reload_took,
    };
    let mut jump_now = {
        let mut bridge = EventsBridge { h: host };
        foot_events::drain_foot_events(
            &mut bridge,
            &cfg.core.timing,
            &cfg.core.jitter,
            id,
            &mut er,
            &rm.core.timing,
            now,
        )
    };
    rm.events = er.events;
    rm.events_played = er.events_played;
    rm.net = er.net;
    rm.reload_ped = er.reload_ped;
    rm.reload_at = er.reload_at;
    rm.reload_took = er.reload_took;

    let mut pr = JumpPrepRemote {
        run_jump_at: rm.run_jump_at,
        run_jump_low: rm.run_jump_low,
        last_jump: rm.core.last_jump,
    };
    let newest_z = rm
        .core
        .timing
        .samples
        .back()
        .map(|s| s.1.pos[2])
        .unwrap_or(p.pos[2]);
    jump_now = foot_jump_prep::foot_jump_prep(
        &mut pr,
        jump_now,
        p.flags,
        speed,
        newest_z,
        cfg.core.jump_mode,
        now,
    );
    rm.run_jump_at = pr.run_jump_at;
    rm.run_jump_low = pr.run_jump_low;

    let jcfg = JumpCfg {
        jump_mode: cfg.core.jump_mode,
        jump_place: cfg.jump_place,
    };
    if jump_now && now.wrapping_sub(rm.core.last_jump) > 500 && (p.flags & F_VEHICLE) == 0 {
        let mut jr = jump_from(rm);
        {
            let mut bridge = JumpBridge { h: host };
            foot_jump::jump_start(
                &mut bridge,
                id,
                &mut jr,
                &jcfg,
                test,
                p,
                cur,
                speed,
                now,
            );
        }
        apply_jump(rm, &jr);
    }

    {
        let mut jr = jump_from(rm);
        {
            let mut bridge = JumpBridge { h: host };
            foot_jump::jump_fire(&mut bridge, id, &mut jr, p, now);
        }
        apply_jump(rm, &jr);
    }

    let mut lr = land_from(rm);
    let back = {
        let mut bridge = LandBridge { h: host };
        foot_land::back23_slide(&mut bridge, &mut lr, p, cur, now, speed)
    };
    apply_land(rm, &lr);
    if back {
        out.back23 = true;
        return out;
    }
    {
        let mut bridge = LandBridge { h: host };
        foot_land::moving_land_latch(
            &mut bridge,
            &mut lr,
            now,
            cfg.jump_hold_ms,
        );
    }
    apply_land(rm, &lr);

    if foot_land::jump_still_held(&lr, speed, now, cfg.jump_hold_ms) {
        let mut hrm = hold_from(rm);
        {
            let mut bridge = HoldBridge { h: host };
            foot_hold::held_jump(&mut bridge, id, &mut hrm, p, cur, speed, now);
        }
        apply_hold(rm, &hrm);
        out.held = true;
        return out;
    }

    if host.stance_remote(id, p, now) {
        out.stanced = true;
        return out;
    }
    if host.melee_remote(id, p.pos, now) {
        out.meleed = true;
        return out;
    }

    let mut core = std::mem::take(&mut rm.core);
    let cout = {
        let mut bridge = CoreBridge { h: host };
        foot_drive::foot_drive_core(
            &mut bridge,
            id,
            &mut core,
            &cfg.core,
            budget,
            p,
            cur,
            now,
            aim_holds,
            aim_every_ms,
            mstats,
            mtotal,
        )
    };
    rm.core = core;
    out.core = cout;
    out.ran_core = true;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_timing::TimingRemote;
    use crate::wire;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        exists: bool,
        hold_dead: bool,
        carried: bool,
        npc_dead: bool,
        dead: bool,
        in_vehicle: bool,
        coords: [f32; 3],
        orders_ok: bool,
        ride: bool,
        board: bool,
        seat: bool,
        speed: f32,
        flags: u8,
        visible: bool,
        player_ped: u64,
        gate_dead: bool,
        stance_ok: bool,
        melee_ok: bool,
        jump: bool,
        climb: bool,
        orders_ped_ok: bool,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                exists: true,
                hold_dead: false,
                carried: false,
                npc_dead: false,
                dead: false,
                in_vehicle: false,
                coords: [0.0; 3],
                orders_ok: true,
                ride: false,
                board: false,
                seat: false,
                speed: 0.0,
                flags: 0,
                visible: true,
                player_ped: 500,
                gate_dead: false,
                stance_ok: false,
                melee_ok: false,
                jump: false,
                climb: false,
                orders_ped_ok: true,
            }
        }
    }

    impl Host for Mock {
        fn shared_now(&mut self, now: u64) -> u32 {
            self.calls.push(format!("shared {}", now));
            now as u32
        }
        fn net_speed(&mut self, net: u16) -> f32 {
            self.calls.push(format!("net_speed {}", net));
            0.0
        }
        fn ped_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
        }
        fn ped_heading(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("ped_heading {}", ped));
            0.0
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls.push(format!("coords {}", entity));
            self.coords
        }
        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.calls.push(format!("get_heading {}", entity));
            0.0
        }
        fn set_ped_coords(&mut self, ped: u64, pos: [f32; 3], last: f32) {
            self.calls.push(format!(
                "set_coords {} {:.4},{:.4},{:.4} {:.1}",
                ped, pos[0], pos[1], pos[2], last
            ));
        }
        fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
            self.calls.push(format!(
                "velocity {} {:.4},{:.4},{:.4}",
                ped, vel[0], vel[1], vel[2]
            ));
        }
        fn set_entity_heading(&mut self, ped: u64, heading: f32) {
            self.calls
                .push(format!("heading {} {:.4}", ped, heading));
        }
        fn force_ped_update(&mut self, ped: u64) {
            self.calls.push(format!("force_update {}", ped));
        }
        fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.calls.push(format!("max_blend {} {:.4}", ped, ratio));
        }
        fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.calls
                .push(format!("desired_blend {} {:.4}", ped, ratio));
        }
        fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
            self.calls.push(format!("rate {} {:.4}", ped, rate));
        }
        fn clear_ped_tasks(&mut self, ped: u64) {
            self.calls.push(format!("clear {}", ped));
        }
        fn clear_ped_tasks_immediately(&mut self, ped: u64) {
            self.calls.push(format!("clear_now {}", ped));
        }
        fn task_stand_still(&mut self, ped: u64, ms: i32) {
            self.calls.push(format!("stand_still {} {}", ped, ms));
        }
        fn task_jump(&mut self, ped: u64, force: bool) {
            self.calls.push(format!("task_jump {} {}", ped, force));
        }
        fn task_jump_2(&mut self, ped: u64, to: [f32; 3]) {
            self.calls.push(format!(
                "task_jump_2 {} {:.4},{:.4},{:.4}",
                ped, to[0], to[1], to[2]
            ));
        }
        fn task_jump_4(&mut self, ped: u64) {
            self.calls.push(format!("task_jump_4 {}", ped));
        }
        fn task_jump_11(&mut self, ped: u64) {
            self.calls.push(format!("task_jump_11 {}", ped));
        }
        fn jump_game_task(&mut self, ped: u64) {
            self.calls.push(format!("jump_game {}", ped));
        }
        fn task_climb(&mut self, ped: u64) {
            self.calls.push(format!("task_climb {}", ped));
        }
        fn force_ped_motion_state(&mut self, ped: u64, state: u32) {
            self.calls.push(format!("motion {} {:X}", ped, state));
        }
        fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
            self.calls.push(format!("velnative {}", ped));
            Ok([0.0; 3])
        }
        fn go_straight_cells(
            &mut self,
            ped: u64,
            x: f32,
            y: f32,
            z: f32,
            speed: f32,
            timeout_ms: i32,
            slide: f32,
            heading: f32,
        ) {
            self.calls.push(format!(
                "go_straight {} {:.4},{:.4},{:.4} {:.3} {} {:.2} {:.1}",
                ped, x, y, z, speed, timeout_ms, slide, heading
            ));
        }
        fn task_go_to_coord_any_means(&mut self, ped: u64, goal: [f32; 3], gait: f32) {
            self.calls.push(format!(
                "goto {} {:.4},{:.4},{:.4} {:.3}",
                ped, goal[0], goal[1], goal[2], gait
            ));
        }
        fn is_ped_jumping(&mut self, ped: u64) -> bool {
            self.calls.push(format!("jumping {}", ped));
            self.jump
        }
        fn is_ped_climbing(&mut self, ped: u64) -> bool {
            self.calls.push(format!("climbing {}", ped));
            self.climb
        }
        fn ped_orders_ok(&mut self, ped: u64) -> bool {
            self.calls.push(format!("orders_ped {}", ped));
            self.orders_ped_ok
        }
        fn state_flags(&mut self, ped: u64) -> u8 {
            self.calls.push(format!("flags {}", ped));
            self.flags
        }
        fn blackbox_pos(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
            self.calls.push(format!(
                "bb {} {} {:.2},{:.2},{:.2}",
                id, tag, pos[0], pos[1], pos[2]
            ));
        }
        fn blackbox_val(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32) {
            match pos {
                Some(p) => self.calls.push(format!(
                    "bbv {} {} {:.2},{:.2},{:.2} {:.2}",
                    id, tag, p[0], p[1], p[2], value
                )),
                None => self
                    .calls
                    .push(format!("bbv {} {} none {:.3}", id, tag, value)),
            }
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
        fn car_controls_remote(&mut self, id: u16, now: u64) {
            self.calls.push(format!("car_controls {} {}", id, now));
        }
        fn drive_vehicle(&mut self, id: u16, now: u64) {
            self.calls.push(format!("drive_vehicle {} {}", id, now));
        }
        fn does_entity_exist(&mut self, ped: u64) -> bool {
            self.calls.push(format!("exists {}", ped));
            self.exists
        }
        fn forget_phone_copy(&mut self, id: u16) {
            self.calls.push(format!("forget_phone {}", id));
        }
        fn forget_body_playback(&mut self, id: u16) {
            self.calls.push(format!("forget_body {}", id));
        }
        fn hold_dead(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("hold_dead {} {}", id, now));
            self.hold_dead
        }
        fn suspend_phone(&mut self, id: u16, now: u64) {
            self.calls.push(format!("suspend_phone {} {}", id, now));
        }
        fn carry_held(&mut self, id: u16, ped: u64) -> bool {
            self.calls.push(format!("carry {} {}", id, ped));
            self.carried
        }
        fn npc_hold_dead(&mut self, id: u16) -> bool {
            self.calls.push(format!("npc_dead {}", id));
            self.npc_dead
        }
        fn is_entity_dead(&mut self, ped: u64) -> bool {
            self.calls.push(format!("dead {}", ped));
            self.dead
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.calls.push(format!("in_vehicle {}", ped));
            self.in_vehicle
        }
        fn remote_orders_ok(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("orders_ok {} {}", id, now));
            self.orders_ok
        }
        fn phone_remote(&mut self, id: u16, now: u64) {
            self.calls.push(format!("phone {} {}", id, now));
        }
        fn apply_weapon(&mut self, id: u16) {
            self.calls.push(format!("weapon {}", id));
        }
        fn injured_remote(&mut self, id: u16, injured: bool) {
            self.calls.push(format!("injured {} {}", id, injured));
        }
        fn ride_follow(&mut self, id: u16, ped: u64, in_vehicle: bool, now: u64) -> bool {
            self.calls
                .push(format!("ride {} {} {} {}", id, ped, in_vehicle, now));
            self.ride
        }
        fn play_seated_events(&mut self, id: u16, now: u64) {
            self.calls.push(format!("seated_events {} {}", id, now));
        }
        fn board_remote(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("board {} {}", id, now));
            self.board
        }
        fn seat_ped(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("seat {} {}", id, now));
            self.seat
        }
        fn player_ped(&mut self) -> u64 {
            self.calls.push("player_ped".into());
            self.player_ped
        }
        fn is_entity_visible(&mut self, ped: u64) -> bool {
            self.calls.push(format!("visible {}", ped));
            self.visible
        }
        fn set_entity_visible(&mut self, ped: u64, visible: bool) {
            self.calls.push(format!("set_visible {} {}", ped, visible));
        }
        fn set_entity_alpha(&mut self, ped: u64, alpha: i32, skin: bool) {
            self.calls
                .push(format!("set_alpha {} {} {}", ped, alpha, skin));
        }
        fn mirror_measure(&mut self, id: u16, _pose: &Pose, err: f32, now: u64) {
            self.calls.push(format!("mirror {} {:.2} {}", id, err, now));
        }
        fn synctest_expire(&mut self, id: u16, t: u32) {
            self.calls.push(format!("synctest_expire {} {}", id, t));
        }
        fn shot_skipped(&mut self, id: u16, skip: usize) {
            self.calls.push(format!("shot_skipped {} {}", id, skip));
        }
        fn melee_event(&mut self, id: u16, _data: &[u8], now: u64) {
            self.calls.push(format!("melee_event {} {}", id, now));
        }
        fn play_shot(&mut self, id: u16, _event: &FootEvent, now: u64) {
            self.calls.push(format!("play_shot {} {}", id, now));
        }
        fn play_reload(&mut self, id: u16, _data: &[u8], late: i32) -> bool {
            self.calls.push(format!("play_reload {} {}", id, late));
            false
        }
        fn task_gate_ask(&mut self, c: taskgate::Cond) -> i32 {
            self.calls.push(format!("ask {:?}", c));
            if self.gate_dead && c == taskgate::Cond::Dead {
                taskgate::YES
            } else {
                taskgate::NO
            }
        }
        fn stance_remote(&mut self, id: u16, _pose: &Pose, now: u64) -> bool {
            self.calls.push(format!("stance {} {}", id, now));
            self.stance_ok
        }
        fn melee_remote(&mut self, id: u16, _pos: [f32; 3], now: u64) -> bool {
            self.calls.push(format!("melee_remote {} {}", id, now));
            self.melee_ok
        }
    }

    fn cfg() -> FrameCfg {
        let mut c = FrameCfg::defaults();
        c.core.stand_turn = false;
        c.core.lead_ms = 0;
        c.core.aim_face = false;
        c.core.stop_slide = 0.3;
        c.core.timing.adaptive_delay = false;
        c.core.timing.delay_ms = 0;
        c.core.timing.motion_timeline = false;
        c
    }

    fn remote(timing: TimingRemote) -> FrameRemote {
        let mut rm = FrameRemote::player();
        rm.core.ped = 77;
        rm.core.name = "ann".into();
        rm.core.kind = wire::ENTITY_PLAYER;
        rm.core.timing = timing;
        rm.spawned = true;
        rm.last_report = 4999;
        rm
    }

    fn timing_with(p: &Pose, t: u32) -> TimingRemote {
        let mut timing = TimingRemote::default();
        timing.samples.push_back((t, p.clone()));
        timing
    }

    fn pose(pos: [f32; 3], vel: [f32; 3]) -> Pose {
        Pose {
            pos,
            vel,
            ..Default::default()
        }
    }

    #[test]
    fn idle_frame_composes_head_gate_events_and_core() {
        let mut h = Mock::default();
        let p0 = pose([0.0; 3], [0.0; 3]);
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing);
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let c = cfg();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &c,
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(!out.head.returned());
        assert!(!out.gated);
        assert!(!out.held);
        assert!(out.ran_core);
        assert!(out.core.o.stand);
        assert!(out.core.o.heading);
        assert!(out.core.on_foot);
        assert!(rm.core.follow.standing);
        assert_eq!(rm.core.prev_zt, 5000);
        assert_eq!(budget.order_budget.left, 15);
        assert!(h
            .calls
            .iter()
            .any(|x| x == "bbv 9 stand none 0.000"));
        assert!(h.calls.iter().any(|x| x == "phone 9 5000"));
        assert!(h.calls.iter().any(|x| x == "weapon 9"));
        assert!(h.calls.iter().any(|x| x == "speed 77"));
        assert!(h.calls.iter().any(|x| x == "melee_remote 9 5000"));
    }

    #[test]
    fn vehicle_head_short_circuits_everything() {
        let mut h = Mock::default();
        let timing = TimingRemote::default();
        let mut rm = remote(timing);
        rm.core.kind = wire::ENTITY_VEHICLE;
        let mut p = pose([0.0; 3], [0.0; 3]);
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.head.vehicle);
        assert!(!out.ran_core);
        assert_eq!(
            h.calls,
            vec!["car_controls 9 5000", "drive_vehicle 9 5000"]
        );
    }

    #[test]
    fn gate_blocked_returns_before_events_and_core() {
        let mut h = Mock {
            gate_dead: true,
            ..Default::default()
        };
        let p0 = pose([5.0, 6.0, 7.0], [0.0; 3]);
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing);
        rm.events.push_back(FootEvent {
            t: 4990,
            kind: wire::EVENT_JUMP,
            data: Vec::new(),
        });
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.gated);
        assert!(!out.ran_core);
        assert_eq!(rm.events.len(), 1);
        assert_eq!(rm.gated, 1);
        assert_eq!(rm.core.follow.last_issued, 0);
        assert_eq!(
            h.logs,
            vec!["task gate: player 9 (ann) is dead or dying: no order for it (1 so far)"]
        );
        assert!(h.calls.iter().all(|x| !x.starts_with("speed ")));
    }

    #[test]
    fn jump_event_starts_jump_and_enters_hold() {
        let mut h = Mock {
            coords: [10.0, 20.0, 30.0],
            ..Default::default()
        };
        let mut p0 = pose([10.0, 20.0, 30.0], [0.0; 3]);
        p0.heading = 90.0;
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing);
        rm.events.push_back(FootEvent {
            t: 4990,
            kind: wire::EVENT_JUMP,
            data: Vec::new(),
        });
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(!out.gated);
        assert!(out.held);
        assert!(!out.ran_core);
        assert!(rm.events.is_empty());
        assert_eq!(rm.events_played, 1);
        assert_eq!(rm.core.last_jump, 5000);
        assert_eq!(rm.jump_variant, 23);
        assert_eq!(rm.jump_way, 23);
        assert_eq!(rm.jump_force_at, 5120);
        assert_eq!(rm.delayed_jump_at, 0);
        assert!(!rm.core.jump_anim);
        assert!(!rm.core.follow.standing);
        assert!(h
            .calls
            .iter()
            .any(|x| x.starts_with("bbv 9 jump 10.00,20.00,30.00")));
        assert!(h.calls.iter().any(|x| x == "heading 77 90.0000"));
        assert!(h.calls.iter().all(|x| !x.starts_with("speed ")));
    }

    #[test]
    fn back23_slide_returns_before_hold_and_core() {
        let mut h = Mock {
            coords: [10.0, 20.0, 30.0],
            ..Default::default()
        };
        let p0 = pose([10.4, 20.0, 30.0], [0.0; 3]);
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing);
        rm.core.last_jump = 5000;
        rm.jump_way = 23;
        rm.jump_landed = true;
        rm.jump_landed_at = 5100;
        rm.jump_speed = 0.0;
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5200,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.back23);
        assert!(!out.held);
        assert!(!out.ran_core);
        assert!(h
            .calls
            .iter()
            .any(|x| x.starts_with("set_coords 77 10.0050,20.0000,30.0000 -1.0")));
        assert!(h.calls.iter().all(|x| !x.starts_with("speed ")));
    }

    #[test]
    fn hold_window_runs_held_jump_and_skips_core() {
        let mut h = Mock::default();
        let p0 = pose([0.0; 3], [1.0, 0.0, 0.0]);
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing);
        rm.core.last_jump = 5000;
        rm.jump_way = 15;
        rm.jump_speed = 1.0;
        rm.core.jump_anim = false;
        rm.jump_landed = false;
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5100,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.held);
        assert!(!out.back23);
        assert!(!out.ran_core);
        assert_eq!(rm.core.last_jump, 5000);
        assert!(h.calls.iter().all(|x| !x.starts_with("speed ")));
        assert!(h.calls.iter().all(|x| !x.starts_with("bbv 9 stand")));
        assert!(h.calls.iter().all(|x| x != "stance 9 5100"));
    }

    #[test]
    fn stance_and_melee_return_before_core() {
        let mut h = Mock {
            stance_ok: true,
            ..Default::default()
        };
        let p0 = pose([0.0; 3], [0.0; 3]);
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing.clone());
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.stanced);
        assert!(!out.ran_core);
        assert!(h.calls.iter().all(|x| x != "melee_remote 9 5000"));
        assert!(h.calls.iter().all(|x| !x.starts_with("speed ")));

        let mut h = Mock {
            melee_ok: true,
            ..Default::default()
        };
        let mut rm = remote(timing.clone());
        let mut p = p0.clone();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(!out.stanced);
        assert!(out.meleed);
        assert!(!out.ran_core);
        assert!(h.calls.iter().any(|x| x == "melee_remote 9 5000"));
        assert!(h.calls.iter().all(|x| !x.starts_with("speed ")));
    }

    #[test]
    fn head_dead_hold_propagates_and_stops_before_gate() {
        let mut h = Mock {
            hold_dead: true,
            ..Default::default()
        };
        let p0 = pose([0.0; 3], [0.0; 3]);
        let timing = timing_with(&p0, 4000);
        let mut rm = remote(timing);
        let mut p = p0.clone();
        let mut test = JumpTest::default();
        let mut budget = CoreBudget::default();
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let out = foot_frame(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut test,
            &mut budget,
            &mut p,
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.head.dead_held);
        assert!(!out.gated);
        assert!(!out.ran_core);
        assert!(h.calls.iter().all(|x| !x.starts_with("ask ")));
        assert!(h.calls.iter().any(|x| x == "suspend_phone 9 5000"));
    }
}
