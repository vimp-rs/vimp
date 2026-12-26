use crate::diag_log::MoveDiag;
use crate::follow;
use crate::foot_aim_face::{self, AimFaceCfg, AimFaceRemote};
use crate::foot_blend::{self, BlendRemote};
use crate::foot_brake::{self, BrakeCfg, BrakeRemote};
use crate::foot_follow::{self, FollowCfg};
use crate::foot_order::{self, OrderCfg, OrderRemote};
use crate::foot_place::{self, PlaceCfg, PlaceRemote};
use crate::foot_place_end::{self, PlaceEndRemote};
use crate::foot_plan::{self, PlanCfg, PlanRemote};
use crate::foot_stand::{self, StandCfg, StandRemote};
use crate::foot_stand_turn::{self, StandTurnCfg, StandTurnRemote};
use crate::foot_stop_ahead::{self, StopCfg, StopRemote};
use crate::jitter;
use crate::remote_state::MirrorStats;
use crate::remote_timing::{self, TimingConfig, TimingRemote};
use crate::ridesync::GAIT_MASK;
use crate::wire::{Pose, ENTITY_PLAYER};

#[derive(Debug, Clone, Copy, Default)]
pub struct CoreCfg {
    pub teleport_m: f32,
    pub max_rate: f32,
    pub min_rate: f32,
    pub task_ms: i32,
    pub trim_max_m: f32,
    pub rate_cap: f32,
    pub lead_goal_min_m: f32,
    pub blend_gain: f32,
    pub lead_ms: i32,
    pub order_budget: i32,
    pub timing: TimingConfig,
    pub jitter: jitter::Params,
    pub walk_catchup: f32,
    pub observe: bool,
    pub stop_ahead: bool,
    pub stop_slide: f32,
    pub jump_mode: i32,
    pub stand_turn: bool,
    pub stand_heading_deg: f32,
    pub stand_turn_dps: f32,
    pub jump_turn_pause_ms: i32,
    pub aim_face: bool,
    pub aim_extrap_ms: i32,
    pub input_gait: bool,
    pub path_aim: bool,
}

impl CoreCfg {
    pub fn defaults() -> Self {
        CoreCfg {
            teleport_m: 8.0,
            max_rate: 1.4,
            min_rate: 0.8,
            task_ms: 0,
            trim_max_m: 0.0,
            rate_cap: 1.15,
            lead_goal_min_m: 5.0,
            blend_gain: 2.0,
            lead_ms: 700,
            order_budget: 16,
            timing: TimingConfig::default(),
            jitter: jitter::Params::default(),
            walk_catchup: 1.25,
            observe: false,
            stop_ahead: true,
            stop_slide: 0.0,
            jump_mode: 23,
            stand_turn: true,
            stand_heading_deg: 6.0,
            stand_turn_dps: 540.0,
            jump_turn_pause_ms: 300,
            aim_face: true,
            aim_extrap_ms: 80,
            input_gait: true,
            path_aim: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CoreRemote {
    pub name: String,
    pub kind: u8,
    pub ped: u64,
    pub aiming: bool,
    pub weapon: u64,
    pub timing: TimingRemote,
    pub follow: follow::State,
    pub diag_move: MoveDiag,
    pub prev_z: f32,
    pub prev_zt: u64,
    pub ps_at: u64,
    pub ps_dir: [f32; 2],
    pub ps_mbr: f32,
    pub ps_target: [f32; 2],
    pub ps_stopping: bool,
    pub ps_stop_at: u64,
    pub ps_reset: [i32; 3],
    pub go_to_at: u64,
    pub go_to_pos: [f32; 2],
    pub stop_logs: i32,
    pub stood_at: u64,
    pub last_jump: u64,
    pub jump_anim: bool,
    pub running_at: u64,
    pub brake_at: u64,
    pub brake_low: f32,
    pub stand_pending: bool,
    pub stand_renew_at: u64,
    pub face_turning: bool,
    pub stand_conv_at: u64,
    pub stand_turn_at: u64,
    pub stand_turning: bool,
    pub turn_log_at: u64,
    pub turn_logs: i32,
    pub far_placed: i32,
    pub far_log_at: u64,
    pub vel_faulted: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
}

impl CoreRemote {
    pub fn player() -> Self {
        CoreRemote {
            kind: ENTITY_PLAYER,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CoreOut {
    pub o: follow::Step,
    pub on_foot: bool,
    pub runner: bool,
    pub may_stop: bool,
    pub brakes: bool,
    pub stopping: bool,
    pub jump_turn_pause: bool,
}

pub struct CoreBudget {
    pub order_budget: follow::OrderBudget,
    pub logged: u32,
}

impl Default for CoreBudget {
    fn default() -> Self {
        let mut order_budget = follow::OrderBudget::default();
        order_budget.reset(16);
        CoreBudget {
            order_budget,
            logged: 0,
        }
    }
}

pub trait Host {
    fn shared_now(&mut self, now: u64) -> u32;
    fn net_speed(&mut self, net: u16) -> f32;
    fn ped_speed(&mut self, ped: u64) -> f32;
    fn ped_heading(&mut self, ped: u64) -> f32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3], last: f32);
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]);
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn force_ped_update(&mut self, ped: u64);
    fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32);
    fn clear_ped_tasks(&mut self, ped: u64);
    fn task_stand_still(&mut self, ped: u64, ms: i32);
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32);
    fn log(&mut self, line: String);
}

struct Bridge<'a, H: Host> {
    h: &'a mut H,
}

struct NetHost<'a, H: Host> {
    h: &'a mut H,
}

struct OrderBridge<'a, H: Host> {
    h: &'a mut H,
    cfg: &'a TimingConfig,
    timing: &'a mut TimingRemote,
}

impl<H: Host> remote_timing::Host for NetHost<'_, H> {
    fn shared_now(&mut self, now: u64) -> u32 {
        self.h.shared_now(now)
    }
    fn entity_speed(&mut self, net: u16) -> f32 {
        self.h.net_speed(net)
    }
}

impl<H: Host> remote_timing::Host for Bridge<'_, H> {
    fn shared_now(&mut self, now: u64) -> u32 {
        self.h.shared_now(now)
    }
    fn entity_speed(&mut self, net: u16) -> f32 {
        self.h.net_speed(net)
    }
}

impl<H: Host> foot_follow::Host for Bridge<'_, H> {
    fn ped_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
    }
    fn ped_heading(&mut self, ped: u64) -> f32 {
        self.h.ped_heading(ped)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

impl<H: Host> foot_brake::Host for Bridge<'_, H> {
    fn entity_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
        self.h.blackbox(id, tag, Some(pos), value)
    }
}

impl<H: Host> foot_place::Host for Bridge<'_, H> {
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3], last: f32) {
        self.h.set_entity_coords_no_offset(ped, pos, last)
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
        self.h.blackbox(id, tag, Some(pos), value)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

impl<H: Host> foot_aim_face::Host for Bridge<'_, H> {
    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.h.entity_coords(entity)
    }
    fn entity_heading(&mut self, entity: u64) -> f32 {
        self.h.entity_heading(entity)
    }
    fn set_entity_heading(&mut self, entity: u64, heading: f32) {
        self.h.set_entity_heading(entity, heading)
    }
}

impl<H: Host> foot_plan::Host for Bridge<'_, H> {
    fn entity_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
    }
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
        self.h.speed_vec_native(ped)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

impl<H: Host> foot_stop_ahead::Host for Bridge<'_, H> {
    fn entity_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
    }
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
        self.h.blackbox(id, tag, Some(pos), value)
    }
    fn task_stand_still(&mut self, ped: u64, ms: i32) {
        self.h.task_stand_still(ped, ms)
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
}

impl<H: Host> foot_stand::Host for Bridge<'_, H> {
    fn entity_heading(&mut self, ped: u64) -> f32 {
        self.h.entity_heading(ped)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        self.h.set_entity_heading(ped, heading)
    }
    fn clear_ped_tasks(&mut self, ped: u64) {
        self.h.clear_ped_tasks(ped)
    }
    fn task_stand_still(&mut self, ped: u64, ms: i32) {
        self.h.task_stand_still(ped, ms)
    }
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.h.set_ped_desired_move_blend_ratio(ped, ratio)
    }
    fn entity_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32) {
        self.h.blackbox(id, tag, pos, value)
    }
}

impl<H: Host> foot_stand_turn::Host for Bridge<'_, H> {
    fn entity_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
    }
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
        self.h.set_entity_coords_no_offset(ped, pos, -1.0)
    }
    fn entity_heading(&mut self, ped: u64) -> f32 {
        self.h.entity_heading(ped)
    }
    fn set_entity_heading(&mut self, ped: u64, heading: f32) {
        self.h.set_entity_heading(ped, heading)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

impl<H: Host> foot_blend::Host for Bridge<'_, H> {
    fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.h.set_ped_max_move_blend_ratio(ped, ratio)
    }
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
        self.h.set_ped_desired_move_blend_ratio(ped, ratio)
    }
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
        self.h.set_ped_move_rate_override(ped, rate)
    }
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
        self.h.set_entity_velocity(ped, vel)
    }
}

impl<H: Host> foot_order::Host for OrderBridge<'_, H> {
    fn entity_speed(&mut self, ped: u64) -> f32 {
        self.h.ped_speed(ped)
    }
    fn keep_straight(
        &mut self,
        cur: [f32; 2],
        tx: f32,
        ty: f32,
        mbr: f32,
        starting: bool,
        now: u64,
    ) -> bool {
        let mut net = NetHost { h: &mut *self.h };
        remote_timing::keep_straight(&mut net, self.cfg, self.timing, cur, tx, ty, mbr, starting, now)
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
        self.h.blackbox(id, tag, Some(pos), value)
    }
    fn log(&mut self, line: String) {
        self.h.log(line)
    }
}

pub fn foot_drive_core<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut CoreRemote,
    cfg: &CoreCfg,
    budget: &mut CoreBudget,
    p: &Pose,
    cur: [f32; 3],
    now: u64,
    aim_holds: bool,
    aim_every_ms: f64,
    mstats: &mut MirrorStats,
    mtotal: &mut MirrorStats,
) -> CoreOut {
    let follow_cfg = FollowCfg {
        teleport_m: cfg.teleport_m,
        max_rate: cfg.max_rate,
        min_rate: cfg.min_rate,
        task_ms: cfg.task_ms,
        trim_max_m: cfg.trim_max_m,
        rate_cap: cfg.rate_cap,
        lead_goal_min_m: cfg.lead_goal_min_m,
        blend_gain: cfg.blend_gain,
        lead_ms: cfg.lead_ms,
        order_budget: cfg.order_budget,
        timing: cfg.timing,
        jitter: cfg.jitter,
    };
    let mut follow_rm = foot_follow::FollowRemote {
        ped: rm.ped,
        name: rm.name.clone(),
        kind: rm.kind,
        aiming: rm.aiming,
        timing: rm.timing.clone(),
        follow: rm.follow,
        diag_move: rm.diag_move.clone(),
        prev_z: rm.prev_z,
        prev_zt: rm.prev_zt,
        ps_at: rm.ps_at,
        ps_dir: rm.ps_dir,
    };
    let fout = {
        let mut bridge = Bridge { h: host };
        foot_follow::foot_follow(
            &mut bridge,
            id,
            &mut follow_rm,
            &follow_cfg,
            &mut budget.order_budget,
            &mut budget.logged,
            p,
            cur,
            now,
        )
    };
    rm.follow = follow_rm.follow;
    rm.diag_move = follow_rm.diag_move;
    rm.prev_z = follow_rm.prev_z;
    rm.prev_zt = follow_rm.prev_zt;

    let mut o = fout.o;
    let on_foot = fout.on_foot;
    let runner = fout.runner;
    let samples: Vec<(u32, Pose)> = rm.timing.samples.iter().cloned().collect();

    let brake_cfg = BrakeCfg {
        stop_slide: cfg.stop_slide,
    };
    let mut brake_rm = BrakeRemote {
        ped: rm.ped,
        running_at: rm.running_at,
        brake_at: rm.brake_at,
        brake_low: rm.brake_low,
        ps_at: rm.ps_at,
        ps_stopping: rm.ps_stopping,
    };
    let may_stop = {
        let mut bridge = Bridge { h: host };
        foot_brake::foot_brake(
            &mut bridge,
            id,
            &mut brake_rm,
            &brake_cfg,
            &mut o,
            p,
            cur,
            &samples,
            on_foot,
            runner,
            now,
        )
    };
    rm.running_at = brake_rm.running_at;
    rm.brake_at = brake_rm.brake_at;
    rm.brake_low = brake_rm.brake_low;
    rm.ps_at = brake_rm.ps_at;
    rm.ps_stopping = brake_rm.ps_stopping;
    let brakes = rm.brake_at != 0;

    let place_cfg = PlaceCfg {
        teleport_m: cfg.teleport_m,
        observe: cfg.observe,
    };
    let mut place_rm = PlaceRemote {
        name: rm.name.clone(),
        far_placed: rm.far_placed,
        far_log_at: rm.far_log_at,
        diag_move: rm.diag_move.clone(),
    };
    {
        let mut bridge = Bridge { h: host };
        foot_place::foot_place(
            &mut bridge,
            id,
            rm.ped,
            &mut place_rm,
            &mut o,
            p,
            &place_cfg,
            brakes,
            now,
            mstats,
            mtotal,
        );
    }
    rm.far_placed = place_rm.far_placed;
    rm.far_log_at = place_rm.far_log_at;
    rm.diag_move = place_rm.diag_move;

    let jump_turn_pause = cfg.jump_turn_pause_ms > 0
        && rm.last_jump != 0
        && now.wrapping_sub(rm.last_jump) < cfg.jump_turn_pause_ms as u64;

    let aim_cfg = AimFaceCfg {
        jump_turn_pause_ms: cfg.jump_turn_pause_ms,
        aim_extrap_ms: cfg.aim_extrap_ms,
        aim_face: cfg.aim_face,
        stand_heading_deg: cfg.stand_heading_deg,
        observe: cfg.observe,
    };
    let mut aim_rm = AimFaceRemote {
        ped: rm.ped,
        kind: rm.kind,
        weapon: rm.weapon,
        aiming: rm.aiming,
        aim_at: rm.aim_at,
        aim_at_when: rm.aim_at_when,
        shot_at: rm.shot_at,
        shot_at_when: rm.shot_at_when,
        aim_prev: rm.aim_prev,
        aim_prev_when: rm.aim_prev_when,
        face_turning: rm.face_turning,
        last_jump: rm.last_jump,
    };
    {
        let mut bridge = Bridge { h: host };
        foot_aim_face::foot_aim_face(
            &mut bridge,
            id,
            &mut aim_rm,
            &aim_cfg,
            p,
            now,
            aim_every_ms,
            mstats,
            mtotal,
        );
    }
    rm.face_turning = aim_rm.face_turning;

    let plan_cfg = PlanCfg {
        walk_catchup: cfg.walk_catchup,
    };
    let mut plan_rm = PlanRemote {
        ped: rm.ped,
        stood_at: rm.stood_at,
        ps_at: rm.ps_at,
        ps_dir: rm.ps_dir,
        vel_faulted: rm.vel_faulted,
    };
    let plan = {
        let mut bridge = Bridge { h: host };
        foot_plan::foot_plan(
            &mut bridge,
            &mut plan_rm,
            &plan_cfg,
            &o,
            p,
            cur,
            &samples,
            on_foot,
            may_stop,
            now,
        )
    };
    rm.stood_at = plan_rm.stood_at;
    rm.ps_at = plan_rm.ps_at;
    rm.ps_dir = plan_rm.ps_dir;
    rm.vel_faulted = plan_rm.vel_faulted;

    let stop_cfg = StopCfg {
        stop_ahead: cfg.stop_ahead,
        teleport_m: cfg.teleport_m,
        stop_slide: cfg.stop_slide,
    };
    let mut stop_rm = StopRemote {
        name: rm.name.clone(),
        ped: rm.ped,
        running_at: rm.running_at,
        ps_at: rm.ps_at,
        ps_stopping: rm.ps_stopping,
        stop_at: rm.ps_stop_at,
        ps_mbr: rm.ps_mbr,
        ps_target: rm.ps_target,
        ps_dir: rm.ps_dir,
    };
    let sp_now = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1]).sqrt();
    let last_pose = samples.last().map(|(_, pose)| *pose);
    let stopping = {
        let mut bridge = Bridge { h: host };
        foot_stop_ahead::stop_ahead(
            &mut bridge,
            &stop_cfg,
            id,
            &mut stop_rm,
            last_pose.as_ref(),
            [cur[0], cur[1]],
            sp_now,
            now,
            aim_holds,
            brakes,
        )
    };
    rm.running_at = stop_rm.running_at;
    rm.ps_at = stop_rm.ps_at;
    rm.ps_stopping = stop_rm.ps_stopping;
    rm.ps_stop_at = stop_rm.stop_at;
    rm.ps_mbr = stop_rm.ps_mbr;
    rm.ps_target = stop_rm.ps_target;
    rm.ps_dir = stop_rm.ps_dir;

    let order_cfg = OrderCfg {
        stop_slide: cfg.stop_slide,
        run_horizon: cfg.timing.run_horizon,
        input_gait: cfg.input_gait,
        path_aim: cfg.path_aim,
    };
    let mut order_rm = OrderRemote {
        name: rm.name.clone(),
        ped: rm.ped,
        stood_at: rm.stood_at,
        last_jump: rm.last_jump,
        ps_at: rm.ps_at,
        ps_stopping: rm.ps_stopping,
        ps_stop_at: rm.ps_stop_at,
        ps_reset: rm.ps_reset,
        go_to_at: rm.go_to_at,
        go_to_pos: rm.go_to_pos,
        stop_logs: rm.stop_logs,
        last_task: rm.follow.last_task,
        last_issued: rm.follow.last_issued,
    };
    let ps_before = rm.ps_at;
    rm.timing.ps_at = rm.ps_at;
    rm.timing.ps_dir = rm.ps_dir;
    rm.timing.ps_mbr = rm.ps_mbr;
    rm.timing.ps_target = rm.ps_target;
    {
        let mut bridge = OrderBridge {
            h: host,
            cfg: &cfg.timing,
            timing: &mut rm.timing,
        };
        foot_order::foot_order(
            &mut bridge,
            id,
            &mut order_rm,
            &order_cfg,
            &o,
            p,
            cur,
            &samples,
            now,
            on_foot,
            runner,
            p.flags & GAIT_MASK,
            aim_holds,
            stopping,
            brakes,
            plan.newest_sp,
            plan.starts_run,
            plan.own_way,
            plan.straight_mbr,
            &plan.way,
            plan.lead_is_newest,
            plan.to_corner,
        )
    };
    rm.stood_at = order_rm.stood_at;
    rm.ps_stopping = order_rm.ps_stopping;
    rm.ps_reset = order_rm.ps_reset;
    rm.go_to_at = order_rm.go_to_at;
    rm.go_to_pos = order_rm.go_to_pos;
    rm.stop_logs = order_rm.stop_logs;
    rm.follow.last_task = order_rm.last_task;
    rm.follow.last_issued = order_rm.last_issued;
    if ps_before != 0 && order_rm.ps_at == 0 {
        rm.ps_at = 0;
        rm.timing.ps_at = 0;
    } else {
        rm.ps_at = rm.timing.ps_at;
    }
    rm.ps_dir = rm.timing.ps_dir;
    rm.ps_mbr = rm.timing.ps_mbr;
    rm.ps_target = rm.timing.ps_target;

    let mut place_end_rm = PlaceEndRemote {
        ps_at: rm.ps_at,
        go_to_at: rm.go_to_at,
        ps_reset: rm.ps_reset,
    };
    foot_place_end::foot_place_end(&o, &mut place_end_rm);
    rm.ps_at = place_end_rm.ps_at;
    rm.go_to_at = place_end_rm.go_to_at;
    rm.ps_reset = place_end_rm.ps_reset;

    let stand_cfg = StandCfg {
        jump_mode: cfg.jump_mode,
        stand_turn: cfg.stand_turn,
        stand_heading_deg: cfg.stand_heading_deg,
        stop_slide: cfg.stop_slide,
    };
    let mut stand_rm = StandRemote {
        ped: rm.ped,
        follow_standing: rm.follow.standing,
        stand_pending: rm.stand_pending,
        stand_renew_at: rm.stand_renew_at,
        go_to_at: rm.go_to_at,
        ps_at: rm.ps_at,
        ps_stopping: rm.ps_stopping,
        ps_reset: rm.ps_reset,
        face_turning: rm.face_turning,
    };
    {
        let mut bridge = Bridge { h: host };
        foot_stand::stand_hold(
            &mut bridge,
            &stand_cfg,
            id,
            &mut stand_rm,
            p,
            now,
            o.stand,
            aim_holds,
            stopping,
            brakes,
            jump_turn_pause,
        );
    }
    rm.follow.standing = stand_rm.follow_standing;
    rm.stand_pending = stand_rm.stand_pending;
    rm.stand_renew_at = stand_rm.stand_renew_at;
    rm.go_to_at = stand_rm.go_to_at;
    rm.ps_at = stand_rm.ps_at;
    rm.ps_stopping = stand_rm.ps_stopping;
    rm.ps_reset = stand_rm.ps_reset;
    rm.face_turning = stand_rm.face_turning;

    let newest_mps = samples
        .last()
        .map(|(_, pose)| pose.vel[0].hypot(pose.vel[1]));
    let stand_turn_cfg = StandTurnCfg {
        jump_mode: cfg.jump_mode,
        stand_turn: cfg.stand_turn,
        stand_heading_deg: cfg.stand_heading_deg,
        stand_turn_dps: cfg.stand_turn_dps,
    };
    let mut stand_turn_rm = StandTurnRemote {
        name: rm.name.clone(),
        ped: rm.ped,
        follow_standing: rm.follow.standing,
        last_jump: rm.last_jump,
        jump_anim: rm.jump_anim,
        ps_at: rm.ps_at,
        stand_conv_at: rm.stand_conv_at,
        stand_turn_at: rm.stand_turn_at,
        stand_turning: rm.stand_turning,
        turn_log_at: rm.turn_log_at,
        turn_logs: rm.turn_logs,
    };
    {
        let mut bridge = Bridge { h: host };
        foot_stand_turn::stand_conv_turn(
            &mut bridge,
            &stand_turn_cfg,
            id,
            &mut stand_turn_rm,
            p,
            cur,
            sp_now,
            newest_mps,
            now,
            aim_holds,
            stopping,
            jump_turn_pause,
        );
    }
    rm.stand_conv_at = stand_turn_rm.stand_conv_at;
    rm.stand_turn_at = stand_turn_rm.stand_turn_at;
    rm.stand_turning = stand_turn_rm.stand_turning;
    rm.turn_log_at = stand_turn_rm.turn_log_at;
    rm.turn_logs = stand_turn_rm.turn_logs;

    let lead = match samples.last() {
        Some((_, last)) if plan.lead_is_newest => *last,
        _ => *p,
    };
    let lead_vel = [lead.vel[0], lead.vel[1]];
    let last_vel = samples
        .last()
        .map(|(_, last)| [last.vel[0], last.vel[1]])
        .unwrap_or([0.0, 0.0]);
    let mut blend_rm = BlendRemote {
        ped: rm.ped,
        ps_at: rm.ps_at,
        ps_stopping: rm.ps_stopping,
        diag_move: rm.diag_move.clone(),
    };
    {
        let mut bridge = Bridge { h: host };
        foot_blend::foot_blend(
            &mut bridge,
            &mut blend_rm,
            &o,
            plan.straight_mbr,
            aim_holds,
            brakes,
            sp_now,
            plan.newest_sp,
            plan.lead_sp,
            plan.lead_off,
            lead_vel,
            plan.own_vel_read,
            plan.own_vel,
            last_vel,
        );
    }
    rm.diag_move = blend_rm.diag_move;

    CoreOut {
        o,
        on_foot,
        runner,
        may_stop,
        brakes,
        stopping,
        jump_turn_pause,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Pose;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        speed: f32,
        heading: f32,
        entity_heading: f32,
        coords: [f32; 3],
        vel: Result<[f32; 3], ()>,
        shared: u32,
        net_speed: f32,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                speed: 0.0,
                heading: 0.0,
                entity_heading: 0.0,
                coords: [0.0; 3],
                vel: Ok([0.0; 3]),
                shared: 0,
                net_speed: 0.0,
            }
        }
    }

    impl Host for Mock {
        fn shared_now(&mut self, now: u64) -> u32 {
            self.calls.push(format!("shared {}", now));
            self.shared
        }
        fn net_speed(&mut self, net: u16) -> f32 {
            self.calls.push(format!("net_speed {}", net));
            self.net_speed
        }
        fn ped_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
        }
        fn ped_heading(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("ped_heading {}", ped));
            self.heading
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls.push(format!("coords {}", entity));
            self.coords
        }
        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.calls.push(format!("get_heading {}", entity));
            self.entity_heading
        }
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3], last: f32) {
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
            self.calls.push(format!("clear_tasks {}", ped));
        }
        fn task_stand_still(&mut self, ped: u64, ms: i32) {
            self.calls.push(format!("stand_still {} {}", ped, ms));
        }
        fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
            self.calls.push(format!("velnative {}", ped));
            self.vel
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
        fn blackbox(&mut self, id: u16, tag: &str, pos: Option<[f32; 3]>, value: f32) {
            match pos {
                Some(p) => self.calls.push(format!(
                    "bb {} {} {:.2},{:.2},{:.2} {:.2}",
                    id, tag, p[0], p[1], p[2], value
                )),
                None => self
                    .calls
                    .push(format!("bb {} {} none {:.3}", id, tag, value)),
            }
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn remote() -> CoreRemote {
        let mut rm = CoreRemote::player();
        rm.ped = 77;
        rm.name = "ann".into();
        rm.timing.net = 5;
        rm
    }

    fn cfg() -> CoreCfg {
        let mut c = CoreCfg::defaults();
        c.stand_turn = false;
        c.lead_ms = 0;
        c.aim_face = false;
        c.stop_slide = 0.3;
        c
    }

    fn pose(pos: [f32; 3], vel: [f32; 3]) -> Pose {
        Pose {
            pos,
            vel,
            ..Default::default()
        }
    }

    fn budget() -> CoreBudget {
        CoreBudget::default()
    }

    fn stats() -> (MirrorStats, MirrorStats) {
        (MirrorStats::default(), MirrorStats::default())
    }

    #[test]
    fn idle_first_frame_stands_and_logs_no_orders() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut b = budget();
        let (mut ms, mut mt) = stats();
        let p = pose([0.0; 3], [0.0; 3]);
        let out = foot_drive_core(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut b,
            &p,
            [0.0; 3],
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.o.stand);
        assert!(out.o.heading);
        assert!(out.on_foot);
        assert!(!out.runner);
        assert!(!out.may_stop);
        assert!(!out.brakes);
        assert!(!out.stopping);
        assert!(!out.jump_turn_pause);
        assert!(rm.follow.standing);
        assert_eq!(rm.prev_zt, 5000);
        assert_eq!(b.order_budget.left, 15);
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stand none 0.000",
                "get_heading 77",
                "speed 77",
                "rate 77 1.0000"
            ]
        );
        assert!(h.logs.is_empty());
    }

    #[test]
    fn braking_then_standing_tracks_ps_state_through_slices() {
        let mut rm = remote();
        rm.ps_at = 500;
        rm.ps_stopping = true;
        let mut sp = pose([5.0, 6.0, 7.0], [0.2, 0.0, 0.0]);
        sp.flags = crate::gait::STILL;
        rm.timing.samples.push_back((1000, sp));
        let mut h = Mock {
            speed: 2.0,
            ..Default::default()
        };
        let mut c = cfg();
        c.stop_ahead = false;
        let mut b = budget();
        let (mut ms, mut mt) = stats();
        let p = pose([0.0; 3], [0.0; 3]);
        let out = foot_drive_core(
            &mut h,
            9,
            &mut rm,
            &c,
            &mut b,
            &p,
            [0.0; 3],
            2000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.brakes);
        assert_eq!(rm.brake_at, 2000);
        assert_eq!(rm.brake_low, 0.2);
        assert!(!rm.ps_stopping);
        assert_eq!(rm.ps_at, 500);
        assert!(out.stopping == false);
        let brake_pos = h
            .calls
            .iter()
            .position(|c| c == "bb 9 brake 5.00,6.00,7.00 2.00")
            .expect("brake blackbox");
        let go_pos = h
            .calls
            .iter()
            .position(|c| c.starts_with("go_straight 77 5.0000,6.0000,7.0000"))
            .expect("brake go straight");
        assert_eq!(go_pos, brake_pos + 1);
        assert!(!out.o.place);
    }

    #[test]
    fn jump_turn_pause_and_aim_face_turn_when_approached() {
        let mut rm = remote();
        rm.last_jump = 4900;
        rm.weapon = 0x1_0000_0001;
        rm.aiming = true;
        rm.aim_at = [10.0, 0.0, 0.0];
        rm.aim_at_when = 4900;
        rm.shot_at = [10.0, 0.0, 0.0];
        rm.shot_at_when = 4900;
        rm.aim_prev = [10.0, 0.0, 0.0];
        rm.aim_prev_when = 4900;
        let mut h = Mock {
            coords: [0.0, 0.0, 0.0],
            entity_heading: 0.0,
            ..Default::default()
        };
        let mut c = cfg();
        c.jump_turn_pause_ms = 300;
        c.aim_face = true;
        c.stand_turn = true;
        let mut b = budget();
        let (mut ms, mut mt) = stats();
        let mut p = pose([0.0; 3], [0.0; 3]);
        p.heading = 1.0;
        let out = foot_drive_core(
            &mut h,
            9,
            &mut rm,
            &c,
            &mut b,
            &p,
            [0.0; 3],
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.jump_turn_pause);
        let aim_face_calls = h.calls.iter().filter(|c| c.as_str() == "coords 77").count();
        assert_eq!(aim_face_calls, 1);
        assert!(h.calls.iter().all(|c| !c.starts_with("heading 77 ")));
        assert_eq!(rm.stand_turn_at, 0);
    }

    #[test]
    fn order_budget_zero_defers_follow_order_and_logs_exactly() {
        let mut rm = remote();
        rm.timing.samples.push_back((900, pose([1.0, 2.0, 3.0], [1.0, 0.0, 0.0])));
        let mut h = Mock::default();
        let mut c = cfg();
        c.lead_ms = 700;
        let mut b = CoreBudget {
            order_budget: follow::OrderBudget {
                left: 0,
                unlimited: false,
                deferred: 0,
            },
            logged: 0,
        };
        let (mut ms, mut mt) = stats();
        let p = pose([1.0, 2.0, 3.0], [1.0, 0.0, 0.0]);
        let out = foot_drive_core(
            &mut h,
            9,
            &mut rm,
            &c,
            &mut b,
            &p,
            [0.0; 3],
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert_eq!(b.order_budget.deferred, 1);
        assert_eq!(b.logged, 1);
        assert!(!out.o.task);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(
            h.logs[0],
            "order budget: 16 orders a frame used up: player 9 (ann) waits for the next frame (1 deferred so far)"
        );
    }

    #[test]
    fn moving_straight_order_records_ps_state_and_blend_diagnostics() {
        let mut rm = remote();
        let mut h = Mock {
            speed: 0.0,
            ..Default::default()
        };
        let mut c = cfg();
        c.blend_gain = 0.0;
        c.lead_goal_min_m = 0.0;
        let mut b = budget();
        let (mut ms, mut mt) = stats();
        let p = pose([0.0; 3], [2.0, 0.0, 0.0]);
        let out = foot_drive_core(
            &mut h,
            9,
            &mut rm,
            &c,
            &mut b,
            &p,
            [0.0; 3],
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.o.task);
        assert_eq!(out.o.goal[0], 2.0);
        assert_eq!(rm.ps_at, 5000);
        assert_eq!(rm.timing.ps_at, 5000);
        assert_eq!(rm.timing.ps_given, 1);
        assert_eq!(rm.timing.ps_target, [18.0, 0.0]);
        assert_eq!(rm.timing.ps_dir, [1.0, 0.0]);
        assert_eq!(rm.ps_dir, [1.0, 0.0]);
        assert!((rm.timing.ps_mbr - 1.1).abs() < 1e-4);
        assert_eq!(rm.ps_mbr, rm.timing.ps_mbr);
        assert_eq!(rm.timing.ps_target[1], 0.0);
        assert_eq!(rm.diag_move.blend_n, 1);
        assert_eq!(rm.diag_move.rate_n, 1);
        assert!((rm.diag_move.rate_sum - 1.0).abs() < 1e-6);
        assert!(h.calls.contains(&"max_blend 77 3.0000".to_string()));
        assert!(h.calls.contains(&"desired_blend 77 1.1000".to_string()));
        assert!(h.calls.contains(&"rate 77 1.0000".to_string()));
        let straight_pos = h
            .calls
            .iter()
            .position(|c| c.starts_with("bb 9 straight "))
            .expect("straight blackbox");
        let go_pos = h
            .calls
            .iter()
            .position(|c| c.starts_with("go_straight 77 "))
            .expect("straight order");
        assert_eq!(go_pos, straight_pos + 1);
    }

    #[test]
    fn far_placement_places_logs_heading_updates_and_resets_ps() {
        let mut rm = remote();
        rm.ps_at = 500;
        rm.go_to_at = 700;
        rm.timing.ps_at = 500;
        let mut h = Mock::default();
        let mut b = budget();
        let (mut ms, mut mt) = stats();
        let mut p = pose([20.0, 0.0, 0.0], [0.0; 3]);
        p.heading = 0.0;
        let out = foot_drive_core(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut b,
            &p,
            [0.0; 3],
            5000,
            false,
            80.0,
            &mut ms,
            &mut mt,
        );
        assert!(out.o.place);
        assert_eq!(rm.far_placed, 0);
        assert_eq!(rm.far_log_at, 5000);
        assert_eq!(rm.ps_at, 0);
        assert_eq!(rm.go_to_at, 0);
        assert_eq!(rm.ps_reset[1], 1);
        assert_eq!(rm.diag_move.places, 1);
        assert_eq!(
            h.logs,
            vec!["player 9 (ann): 20.0 m off, placed".to_string()]
        );
        let place_pos = h
            .calls
            .iter()
            .position(|c| c == "bb 9 place-far 20.00,0.00,0.00 20.00")
            .expect("place-far blackbox");
        assert!(h.calls[place_pos + 1].starts_with("set_coords 77 20.0000,0.0000,0.0000 -1.0"));
        assert_eq!(h.calls[place_pos + 2], "velocity 77 0.0000,0.0000,0.0000");
        let heading_pos = h
            .calls
            .iter()
            .position(|c| c == "heading 77 0.0000")
            .expect("place heading");
        let update_pos = h
            .calls
            .iter()
            .position(|c| c == "force_update 77")
            .expect("force ped update");
        assert!(update_pos > heading_pos);
    }
}
