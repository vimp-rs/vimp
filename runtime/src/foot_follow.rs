use crate::diag_log::MoveDiag;
use crate::follow;
use crate::gait;
use crate::jitter;
use crate::remote_timing;
use crate::ridesync::{F_CLIMB, F_DUCK, F_FALL, F_JUMP, F_SWIM, F_VEHICLE, GAIT_MASK};
use crate::turns;
use crate::wire::{Pose, ENTITY_PLAYER};

pub const K_FOLLOW_DEG: f32 = 0.01745329252;
pub const K_FOLLOW_AHEAD_MAX_M: f32 = 15.0;
pub const K_FOLLOW_BUDGET_LOG_TAIL: u32 = 4;

#[derive(Debug, Clone, Copy)]
pub struct FollowCfg {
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
    pub timing: remote_timing::TimingConfig,
    pub jitter: jitter::Params,
}

impl Default for FollowCfg {
    fn default() -> Self {
        FollowCfg {
            teleport_m: 8.0,
            max_rate: 1.4,
            min_rate: 0.8,
            task_ms: 0,
            trim_max_m: 0.0,
            rate_cap: 0.0,
            lead_goal_min_m: 0.0,
            blend_gain: 0.0,
            lead_ms: 0,
            order_budget: 16,
            timing: remote_timing::TimingConfig::default(),
            jitter: jitter::Params::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FollowRemote {
    pub ped: u64,
    pub name: String,
    pub kind: u8,
    pub aiming: bool,
    pub timing: remote_timing::TimingRemote,
    pub follow: follow::State,
    pub diag_move: MoveDiag,
    pub prev_z: f32,
    pub prev_zt: u64,
    pub ps_at: u64,
    pub ps_dir: [f32; 2],
}

impl Default for FollowRemote {
    fn default() -> Self {
        FollowRemote {
            ped: 0,
            name: String::new(),
            kind: ENTITY_PLAYER,
            aiming: false,
            timing: remote_timing::TimingRemote::default(),
            follow: follow::State::default(),
            diag_move: MoveDiag::default(),
            prev_z: 0.0,
            prev_zt: 0,
            ps_at: 0,
            ps_dir: [0.0; 2],
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FollowOut {
    pub o: follow::Step,
    pub on_foot: bool,
    pub z_vel: f32,
    pub own_speed: f32,
    pub own_head: f32,
    pub cur_vel: [f32; 3],
    pub runner: bool,
}

pub trait Host: remote_timing::Host {
    fn ped_speed(&mut self, ped: u64) -> f32;
    fn ped_heading(&mut self, ped: u64) -> f32;
    fn log(&mut self, line: String);
}

pub fn foot_follow<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut FollowRemote,
    cfg: &FollowCfg,
    budget: &mut follow::OrderBudget,
    logged: &mut u32,
    p: &Pose,
    cur: [f32; 3],
    now: u64,
) -> FollowOut {
    let mut out = FollowOut::default();
    if rm.prev_zt != 0 && now > rm.prev_zt {
        out.z_vel = (cur[2] - rm.prev_z) / ((now - rm.prev_zt) as f32 / 1000.0);
    }
    rm.prev_z = cur[2];
    rm.prev_zt = now;

    let mut fk = follow::Params::default();
    fk.teleport_m = cfg.teleport_m;
    fk.max_rate = cfg.max_rate;
    fk.min_rate = cfg.min_rate;
    if cfg.task_ms > 0 {
        fk.task_every_ms = cfg.task_ms as u32;
    }
    fk.retask_turn_deg = 0.0;
    fk.snap = true;
    fk.trim_max_m = cfg.trim_max_m;
    fk.rate_cap = cfg.rate_cap;
    fk.lead_goal_min_m = cfg.lead_goal_min_m;
    fk.blend_gain = cfg.blend_gain;

    let mut tg = follow::Target {
        pos: p.pos,
        vel: p.vel,
        heading: p.heading,
        gait: (p.flags & GAIT_MASK) as i32,
        ..Default::default()
    };
    if cfg.lead_ms > 0 {
        let rt = remote_timing::render_time(host, &cfg.timing, &cfg.jitter, &rm.timing, now);
        let room = remote_timing::ahead_room(
            host,
            &cfg.timing,
            &cfg.jitter,
            &rm.timing,
            now,
            cfg.lead_ms as u32,
        );
        if let Some(pa) = remote_timing::pose_at(&cfg.timing, &rm.timing, rt.wrapping_add(room)) {
            if pa.pos[0].is_finite()
                && pa.pos[1].is_finite()
                && (pa.pos[0] - p.pos[0]).hypot(pa.pos[1] - p.pos[1]) < K_FOLLOW_AHEAD_MAX_M
            {
                tg.have_ahead = true;
                tg.ahead = pa.pos;
            }
        }
    }

    out.own_speed = if cfg.trim_max_m > 0.0 {
        host.ped_speed(rm.ped)
    } else {
        0.0
    };
    out.own_head = if out.own_speed > 0.0 {
        host.ped_heading(rm.ped) * K_FOLLOW_DEG
    } else {
        0.0
    };
    out.cur_vel = [
        -out.own_head.sin() * out.own_speed,
        out.own_head.cos() * out.own_speed,
        out.z_vel,
    ];
    out.on_foot = rm.kind == ENTITY_PLAYER
        && !rm.aiming
        && (p.flags & (F_DUCK | F_SWIM | F_CLIMB | F_FALL | F_JUMP | F_VEHICLE)) == 0;
    if out.on_foot && rm.ps_at != 0 {
        if let Some((_, last)) = rm.timing.samples.back() {
            if turns::leaves_order(
                rm.ps_dir,
                [last.vel[0], last.vel[1]],
                now.wrapping_sub(rm.ps_at),
            ) {
                rm.follow.last_task = 0;
            }
        }
    }
    let follow_before = rm.follow;
    let mut o = follow::step(
        follow::Mode::Lead,
        &fk,
        &mut rm.follow,
        &tg,
        cur,
        out.cur_vel,
        now,
    );
    if (o.task || o.stand) && !o.place && !budget.take() {
        rm.follow = follow_before;
        o.task = false;
        o.stand = false;
        *logged += 1;
        if *logged <= K_FOLLOW_BUDGET_LOG_TAIL || (*logged & (*logged - 1)) == 0 {
            host.log(format!(
                "order budget: {} orders a frame used up: player {} ({}) waits for the next frame ({} deferred so far)",
                cfg.order_budget, id, rm.name, budget.deferred
            ));
        }
    }
    if rm.diag_move.held_base < 0 {
        rm.diag_move.held_base = rm.follow.skipped;
        rm.diag_move.slow_base = rm.follow.slow_retasks;
    }
    rm.diag_move.held = rm.follow.skipped - rm.diag_move.held_base;
    rm.diag_move.slow_orders = rm.follow.slow_retasks - rm.diag_move.slow_base;
    if o.task {
        rm.diag_move.orders += 1;
    }
    out.o = o;
    out.runner = out.on_foot && (p.flags & GAIT_MASK) >= gait::RUN;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::ENTITY_VEHICLE;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        speed: f32,
        heading: f32,
        shared: u32,
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, now: u64) -> u32 {
            self.calls.push(format!("shared {}", now));
            self.shared
        }
        fn entity_speed(&mut self, net: u16) -> f32 {
            self.calls.push(format!("net_speed {}", net));
            0.0
        }
    }

    impl Host for Mock {
        fn ped_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("ped_speed {}", ped));
            self.speed
        }
        fn ped_heading(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("ped_heading {}", ped));
            self.heading
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn cfg() -> FollowCfg {
        FollowCfg::default()
    }

    fn remote() -> FollowRemote {
        FollowRemote {
            ped: 77,
            name: "ann".into(),
            ..Default::default()
        }
    }

    fn pose(pos: [f32; 3], vel: [f32; 3]) -> Pose {
        Pose {
            pos,
            vel,
            ..Default::default()
        }
    }

    fn sample(t: u32, pos: [f32; 3], vel: [f32; 3]) -> (u32, Pose) {
        (t, pose(pos, vel))
    }

    #[test]
    fn z_velocity_uses_previous_z_and_time_and_starts_at_zero() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let c = cfg();
        let p = pose([100.0, 0.0, 10.0], [2.0, 0.0, 0.0]);

        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 10.0], 1000);
        assert_eq!(out.z_vel, 0.0);
        assert_eq!(rm.prev_z, 10.0);
        assert_eq!(rm.prev_zt, 1000);
        assert_eq!(out.cur_vel, [0.0, 0.0, 0.0]);
        assert_eq!(out.own_speed, 0.0);
        assert_eq!(out.own_head, 0.0);
        assert!(h.calls.is_empty());

        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 12.0], 1500);
        assert!((out.z_vel - 4.0).abs() < 1e-4);
        assert_eq!(rm.prev_z, 12.0);
        assert_eq!(rm.prev_zt, 1500);
        assert_eq!(out.o.task, true);
    }

    #[test]
    fn trim_max_reads_ped_speed_and_heading_into_cur_vel() {
        let mut h = Mock {
            speed: 2.0,
            heading: 90.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut c = cfg();
        c.trim_max_m = 0.5;
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert_eq!(out.own_speed, 2.0);
        assert!((out.own_head - 1.5707963).abs() < 1e-4);
        assert!((out.cur_vel[0] + 2.0).abs() < 1e-3);
        assert!(out.cur_vel[1].abs() < 1e-3);
        assert_eq!(
            h.calls,
            vec!["ped_speed 77".to_string(), "ped_heading 77".to_string()]
        );

        h.calls.clear();
        h.speed = 0.0;
        h.heading = 45.0;
        let mut rm = remote();
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert_eq!(out.own_speed, 0.0);
        assert_eq!(out.own_head, 0.0);
        assert_eq!(h.calls, vec!["ped_speed 77".to_string()]);
        assert_eq!(out.cur_vel, [0.0; 3]);
    }

    #[test]
    fn on_foot_requires_player_not_aiming_and_clear_flags() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let base = remote();
        let mut h = Mock::default();
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let c = cfg();

        let mut run = |rm: &mut FollowRemote, p: &Pose| {
            foot_follow(&mut h, 9, rm, &c, &mut budget, &mut logged, p, [99.0, 0.0, 0.0], 1000).on_foot
        };
        let mut rm = base.clone();
        assert!(run(&mut rm, &p));
        let mut rm = base.clone();
        rm.kind = ENTITY_VEHICLE;
        assert!(!run(&mut rm, &p));
        let mut rm = base.clone();
        rm.aiming = true;
        assert!(!run(&mut rm, &p));
        for flag in [F_DUCK, F_SWIM, F_CLIMB, F_FALL, F_JUMP, F_VEHICLE] {
            let mut rm = base.clone();
            let mut pf = p;
            pf.flags = flag;
            assert!(!run(&mut rm, &pf));
        }
        let mut rm = base.clone();
        let mut pf = p;
        pf.flags = gait::RUN;
        assert!(run(&mut rm, &pf));
    }

    #[test]
    fn runner_uses_gait_mask_on_foot() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let c = cfg();
        for (flags, on, runner) in [
            (gait::WALK, true, false),
            (gait::RUN, true, true),
            (gait::SPRINT, true, true),
            (gait::RUN, false, false),
        ] {
            let mut rm = remote();
            rm.kind = if on { ENTITY_PLAYER } else { ENTITY_VEHICLE };
            let mut pf = p;
            pf.flags = flags;
            let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &pf, [99.0, 0.0, 0.0], 1000);
            assert_eq!(out.on_foot, on);
            assert_eq!(out.runner, runner);
        }
    }

    #[test]
    fn leaves_order_clears_last_task_on_foot() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let c = cfg();
        for (kind, aiming, age, newest, clears) in [
            (ENTITY_PLAYER, false, 200u64, [0.0, -3.0, 0.0], true),
            (ENTITY_PLAYER, false, 59, [0.0, -3.0, 0.0], false),
            (ENTITY_PLAYER, false, 200, [0.0, 3.0, 0.0], false),
            (ENTITY_PLAYER, false, 200, [0.0, 0.0, 0.0], false),
            (ENTITY_PLAYER, true, 200, [0.0, -3.0, 0.0], false),
            (ENTITY_VEHICLE, false, 200, [0.0, -3.0, 0.0], false),
        ] {
            let mut rm = remote();
            rm.kind = kind;
            rm.aiming = aiming;
            rm.ps_at = 1000 - age;
            rm.ps_dir = [0.0, 1.0];
            rm.follow.last_task = 990;
            rm.timing.samples.push_back(sample(900, [100.0, 0.0, 0.0], newest));
            let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
            assert_eq!(out.o.task, clears, "kind={} aim={} age={} newest={:?}", kind, aiming, age, newest);
            assert_eq!(rm.follow.last_task, if clears { 1000 } else { 990 });
        }
        let mut rm = remote();
        rm.ps_at = 1090;
        rm.ps_dir = [0.0, 1.0];
        rm.follow.last_task = 1000;
        rm.timing.samples.push_back(sample(900, [100.0, 0.0, 0.0], [0.0, -3.0, 0.0]));
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1099);
        assert!(!out.o.task);
        assert_eq!(rm.follow.last_task, 1000);
    }

    #[test]
    fn budget_defer_restores_follow_clears_task_and_stand_and_logs_sparsely() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let c = cfg();
        let mut logged = 0u32;
        let mut rm = remote();
        let mut budget = follow::OrderBudget::default();
        budget.reset(1);
        budget.left = 0;
        let before = rm.follow;
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert!(!out.o.task);
        assert!(!out.o.stand);
        assert_eq!(rm.follow, before);
        assert_eq!(budget.deferred, 1);
        assert_eq!(logged, 1);
        assert_eq!(
            h.logs,
            vec!["order budget: 16 orders a frame used up: player 9 (ann) waits for the next frame (1 deferred so far)"]
        );
        assert_eq!(rm.diag_move.orders, 0);
        assert_eq!(rm.diag_move.held_base, 0);
        assert_eq!(rm.diag_move.slow_base, 0);
        assert_eq!(rm.diag_move.held, 0);
        assert_eq!(rm.diag_move.slow_orders, 0);

        for step in 2..=10u32 {
            let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000 + step as u64);
            assert!(!out.o.task);
        }
        assert_eq!(logged, 10);
        let expects = [1, 2, 3, 4, 8];
        assert_eq!(
            h.logs.len(),
            expects.len(),
            "logs at counts <=4 and powers of two, got {:?}",
            h.logs
        );
        assert!(h.logs[4].contains("(8 deferred so far)"));

        let mut h = Mock::default();
        let mut rm = remote();
        let mut budget = follow::OrderBudget::default();
        budget.reset(1);
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert!(out.o.task);
        assert_eq!(budget.deferred, 0);
        assert_eq!(rm.diag_move.orders, 1);
        assert!(!h.logs.iter().any(|l| l.contains("order budget")));
    }

    #[test]
    fn task_and_stand_suppressed_skips_budget_and_place_skips_budget() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let c = cfg();
        let mut logged = 0u32;

        let still = pose([100.0, 0.0, 0.0], [0.0; 3]);
        let mut rm = remote();
        rm.follow.last_task = 0;
        let mut budget = follow::OrderBudget::default();
        budget.reset(1);
        budget.left = 0;
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &still, [100.0, 0.0, 0.0], 1000);
        assert!(!out.o.stand);
        assert!(!out.o.task);
        assert_eq!(budget.deferred, 1);
        assert_eq!(logged, 1);
        assert!(h.logs[0].contains("order budget: 16 orders a frame used up: player 9 (ann) waits for the next frame (1 deferred so far)"));

        let mut h = Mock::default();
        let mut rm = remote();
        let mut c2 = cfg();
        c2.teleport_m = 1.0;
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let out = foot_follow(&mut h, 9, &mut rm, &c2, &mut budget, &mut logged, &p, [0.0, 0.0, 0.0], 1000);
        assert!(out.o.place);
        assert_eq!(budget.deferred, 0);
        assert_eq!(logged, 0);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn diag_move_tracks_held_and_slow_deltas_after_first_frame() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let c = cfg();
        let mut logged = 0u32;
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut rm = remote();
        rm.diag_move.held_base = 3;
        rm.diag_move.slow_base = 1;
        rm.follow.skipped = 5;
        rm.follow.slow_retasks = 4;
        foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert_eq!(rm.diag_move.held, 2);
        assert_eq!(rm.diag_move.slow_orders, 3);
        assert_eq!(rm.diag_move.held_base, 3);
        assert_eq!(rm.diag_move.slow_base, 1);
    }

    #[test]
    fn ahead_pose_sets_target_only_when_near_and_lead_ms_positive_and_feeds_lead_goal() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let mut c = cfg();
        c.lead_ms = 100;
        c.lead_goal_min_m = 0.0;
        c.timing.motion_timeline = false;
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let mut rm = remote();
        rm.timing.local_clock = false;
        h.shared = 1000;
        rm.timing.samples.push_back(sample(1000, [100.0, 2.0, 0.0], [2.0, 0.0, 0.0]));

        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert_eq!(out.o.task, true);
        assert!(h.calls.iter().any(|x| x == "shared 1000"));
        assert!((out.o.goal[1] - 2.0).abs() < 1e-3, "goal {:?}", out.o.goal);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.timing.samples.push_back(sample(1000, [130.0, 2.0, 0.0], [2.0, 0.0, 0.0]));
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert!(out.o.goal[1].abs() < 1e-3, "far ahead ignored, goal {:?}", out.o.goal);

        let mut rm = remote();
        rm.timing.samples.push_back(sample(1000, [100.0, 2.0, 0.0], [2.0, 0.0, 0.0]));
        let mut c2 = c;
        c2.lead_ms = 0;
        foot_follow(&mut h, 9, &mut rm, &c2, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert_eq!(rm.timing.kind, ENTITY_PLAYER);
    }

    #[test]
    fn timing_config_passes_task_ms_and_follow_defaults() {
        let p = pose([100.0, 0.0, 0.0], [2.0, 0.0, 0.0]);
        let mut h = Mock::default();
        let mut c = cfg();
        c.task_ms = 50;
        c.rate_cap = 1.1;
        c.max_rate = 2.0;
        c.min_rate = 0.5;
        c.teleport_m = 5.0;
        let mut budget = follow::OrderBudget::default();
        budget.reset(0);
        let mut logged = 0u32;
        let mut rm = remote();
        rm.follow.last_task = 0;
        let out = foot_follow(&mut h, 9, &mut rm, &c, &mut budget, &mut logged, &p, [99.0, 0.0, 0.0], 1000);
        assert!(out.o.task);
        assert!(out.o.move_rate <= 1.1 + 1e-6);
        assert_eq!(rm.follow.last_task, 1000);
        assert!(out.o.move_rate >= 0.5);
    }
}
