use crate::follow;
use crate::gait;
use crate::turns;
use crate::wire::Pose;

pub const K_ORDER_LEAVE_GAP_MS: u64 = 1500;
pub const K_ORDER_STOP_KEEP_MS: u64 = 2500;
pub const K_ORDER_NEAR_GOTO_M: f32 = 3.0;
pub const K_ORDER_STOP_LOG_MAX: i32 = 12;
pub const K_ORDER_STOP_SPEED: f32 = 0.5;
pub const K_ORDER_GO_HEADING: f32 = 40000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OrderCfg {
    pub stop_slide: f32,
    pub run_horizon: bool,
    pub input_gait: bool,
    pub path_aim: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrderRemote {
    pub name: String,
    pub ped: u64,
    pub stood_at: u64,
    pub last_jump: u64,
    pub ps_at: u64,
    pub ps_stopping: bool,
    pub ps_stop_at: u64,
    pub ps_reset: [i32; 3],
    pub go_to_at: u64,
    pub go_to_pos: [f32; 2],
    pub stop_logs: i32,
    pub last_task: u64,
    pub last_issued: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OrderOut {
    pub too_soon: bool,
    pub leaves: bool,
    pub hold_start: bool,
    pub stop_runs: bool,
}

pub trait Host {
    fn entity_speed(&mut self, ped: u64) -> f32;
    fn keep_straight(
        &mut self,
        cur: [f32; 2],
        tx: f32,
        ty: f32,
        mbr: f32,
        starting: bool,
        now: u64,
    ) -> bool;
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32);
    fn log(&mut self, line: String);
}

pub fn foot_order<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut OrderRemote,
    cfg: &OrderCfg,
    o: &follow::Step,
    p: &Pose,
    cur: [f32; 3],
    samples: &[(u32, Pose)],
    now: u64,
    on_foot: bool,
    runner: bool,
    tg_gait: u8,
    aim_holds: bool,
    stopping: bool,
    brakes: bool,
    newest_sp: f32,
    starts_run: bool,
    own_way: f32,
    straight_mbr: f32,
    way: &turns::Way,
    lead_is_newest: bool,
    to_corner: bool,
) -> OrderOut {
    let mut out = OrderOut::default();
    let sp_now = p.vel[0].hypot(p.vel[1]);
    out.too_soon = on_foot
        && rm.ps_at == 0
        && gait::too_soon_to_tell(
            newest_sp,
            now.wrapping_sub(rm.stood_at),
            starts_run,
        );
    if on_foot
        && !aim_holds
        && !stopping
        && !brakes
        && !o.place
        && !samples.is_empty()
        && now.wrapping_sub(rm.last_jump) > K_ORDER_LEAVE_GAP_MS
    {
        if let Some((_, last)) = samples.last() {
            let last_sp = last.vel[0].hypot(last.vel[1]);
            out.leaves = gait::leaves(host.entity_speed(rm.ped), sp_now, last_sp);
            if out.leaves && !out.too_soon {
                let way_m = gait::horizon(
                    gait::order_speed(
                        last_sp,
                        if starts_run { gait::RUN } else { gait::STILL },
                    ),
                    cfg.run_horizon,
                );
                let to = [
                    last.pos[0] + last.vel[0] / last_sp * way_m,
                    last.pos[1] + last.vel[1] / last_sp * way_m,
                    last.pos[2],
                ];
                let mbr = if starts_run {
                    3.0
                } else {
                    gait::blend_for(last_sp).max(gait::walk_start_blend(last_sp))
                };
                if !host.keep_straight([cur[0], cur[1]], to[0], to[1], mbr, true, now) {
                    host.blackbox(id, "leave", to, mbr);
                    host.go_straight_cells(
                        rm.ped,
                        to[0],
                        to[1],
                        to[2],
                        mbr,
                        -1,
                        0.0,
                        K_ORDER_GO_HEADING,
                    );
                }
            }
        }
    }
    out.hold_start =
        out.leaves || out.too_soon || (on_foot && rm.ps_at == 0 && starts_run && sp_now <= 0.5);
    if o.task && out.hold_start {
        rm.last_task = 0;
        rm.last_issued = 0;
    }
    out.stop_runs = rm.ps_stopping
        && rm.ps_at != 0
        && now.wrapping_sub(rm.ps_stop_at) < K_ORDER_STOP_KEEP_MS;
    if o.task
        && !aim_holds
        && !stopping
        && !out.stop_runs
        && !out.hold_start
        && !brakes
        && !to_corner
    {
        let b = o.blend;
        let sp = p.vel[0].hypot(p.vel[1]);
        if sp > K_ORDER_STOP_SPEED {
            let gx = o.goal[0] - cur[0];
            let gy = o.goal[1] - cur[1];
            let gl = (gx * gx + gy * gy).sqrt();
            let order_gait = if cfg.input_gait && runner {
                tg_gait
            } else {
                gait::STILL
            };
            let horizon = gait::horizon(gait::order_speed(sp, order_gait), cfg.run_horizon);
            let mut tx = o.goal[0];
            let mut ty = o.goal[1];
            if runner && cfg.path_aim {
                tx = p.pos[0] + p.vel[0] / sp * horizon;
                ty = p.pos[1] + p.vel[1] / sp * horizon;
            } else if cfg.path_aim && sp > K_ORDER_STOP_SPEED {
                tx = o.goal[0] + p.vel[0] / sp * horizon;
                ty = o.goal[1] + p.vel[1] / sp * horizon;
            } else if gl > 0.1 {
                tx = cur[0] + gx / gl * horizon;
                ty = cur[1] + gy / gl * horizon;
            }
            if way.mps > 0.0 && (way.bends || lead_is_newest) {
                tx = cur[0] + way.dir[0] * horizon;
                ty = cur[1] + way.dir[1] * horizon;
            }
            let mbr = gait::order_pace(straight_mbr, order_gait, starts_run);
            let starting = starts_run || own_way < gait::K_START_SHARE * sp;
            if !host.keep_straight([cur[0], cur[1]], tx, ty, mbr, starting, now) {
                let to = [tx, ty, o.goal[2]];
                host.blackbox(id, "straight", to, mbr);
                host.go_straight_cells(
                    rm.ped,
                    tx,
                    ty,
                    o.goal[2],
                    mbr,
                    -1,
                    0.0,
                    K_ORDER_GO_HEADING,
                );
            }
        } else {
            if rm.ps_at != 0 {
                if let Some((_, last)) = samples.last() {
                    let prev = rm.stop_logs;
                    rm.stop_logs += 1;
                    if prev < K_ORDER_STOP_LOG_MAX {
                        let last_sp = last.vel[0].hypot(last.vel[1]);
                        let d = (last.pos[0] - cur[0]).hypot(last.pos[1] - cur[1]);
                        host.log(format!(
                            "stop: player {} ({}) go-to the spot: newest pose {:.2} m/s, {:.2} m from the copy; drawn {:.2} m/s; stop_ahead {}",
                            id,
                            rm.name,
                            last_sp,
                            d,
                            sp,
                            if rm.ps_stopping { "on" } else { "off" }
                        ));
                    }
                }
                rm.ps_reset[0] += 1;
            }
            let same_go_to = rm.ps_at == 0
                && rm.go_to_at != 0
                && gait::go_to_repeats(
                    now.wrapping_sub(rm.go_to_at),
                    (o.goal[0] - rm.go_to_pos[0]).hypot(o.goal[1] - rm.go_to_pos[1]),
                );
            rm.ps_at = 0;
            if !same_go_to {
                rm.go_to_at = now;
                rm.go_to_pos[0] = o.goal[0];
                rm.go_to_pos[1] = o.goal[1];
                host.blackbox(id, "goto", o.goal, b);
                if (o.goal[0] - cur[0]).hypot(o.goal[1] - cur[1]) < K_ORDER_NEAR_GOTO_M {
                    host.go_straight_cells(
                        rm.ped,
                        o.goal[0],
                        o.goal[1],
                        o.goal[2],
                        b.min(1.0),
                        -1,
                        cfg.stop_slide,
                        K_ORDER_GO_HEADING,
                    );
                } else {
                    host.task_go_to_coord_any_means(rm.ped, o.goal, b);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        speed: f32,
        straight_kept: bool,
    }

    impl Host for Mock {
        fn entity_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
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
            self.calls.push(format!(
                "keep {:.1},{:.1} {:.2},{:.2} {:.3} {} {}",
                cur[0], cur[1], tx, ty, mbr, starting, now
            ));
            self.straight_kept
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
                "go_straight {} {:.1},{:.1},{:.1} {:.3} {} {:.2} {:.1}",
                ped, x, y, z, speed, timeout_ms, slide, heading
            ));
        }
        fn task_go_to_coord_any_means(&mut self, ped: u64, goal: [f32; 3], gait: f32) {
            self.calls.push(format!(
                "go_to {} {:.1},{:.1},{:.1} {:.2}",
                ped, goal[0], goal[1], goal[2], gait
            ));
        }
        fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
            self.calls.push(format!(
                "bb {} {} {:.2},{:.2},{:.2} {:.2}",
                id, tag, pos[0], pos[1], pos[2], value
            ));
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn cfg() -> OrderCfg {
        OrderCfg {
            stop_slide: 0.3,
            run_horizon: false,
            input_gait: true,
            path_aim: false,
        }
    }

    fn remote() -> OrderRemote {
        OrderRemote {
            name: "ann".into(),
            ped: 77,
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

    fn step() -> follow::Step {
        follow::Step::default()
    }

    fn args() -> (
        Pose,
        [f32; 3],
        Vec<(u32, Pose)>,
        u64,
        bool,
        bool,
        u8,
        bool,
        bool,
        bool,
        f32,
        bool,
        f32,
        f32,
        turns::Way,
        bool,
        bool,
    ) {
        let p = pose([0.0; 3], [1.0, 0.0, 0.0]);
        let cur = [0.0; 3];
        let samples = vec![(1000u32, pose([0.0; 3], [1.0, 0.0, 0.0]))];
        (
            p,
            cur,
            samples,
            2000,
            true,
            false,
            0,
            false,
            false,
            false,
            1.0,
            false,
            0.0,
            0.4,
            turns::Way::default(),
            false,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run<H: Host>(
        h: &mut H,
        id: u16,
        rm: &mut OrderRemote,
        c: &OrderCfg,
        o: &follow::Step,
        a: &(
            Pose,
            [f32; 3],
            Vec<(u32, Pose)>,
            u64,
            bool,
            bool,
            u8,
            bool,
            bool,
            bool,
            f32,
            bool,
            f32,
            f32,
            turns::Way,
            bool,
            bool,
        ),
    ) -> OrderOut {
        foot_order(
            h, id, rm, c, o, &a.0, a.1, &a.2, a.3, a.4, a.5, a.6, a.7, a.8, a.9, a.10, a.11,
            a.12, a.13, &a.14, a.15, a.16,
        )
    }

    #[test]
    fn too_soon_and_start_run_hold_start_clear_follow_timers() {
        let mut c = cfg();
        c.path_aim = false;
        let mut h = Mock::default();
        let mut rm = remote();
        rm.stood_at = 1900;
        rm.last_task = 55;
        rm.last_issued = 66;
        let mut o = step();
        o.task = true;
        let mut a = args();
        a.2.clear();
        a.10 = 0.5;
        a.12 = 0.0;
        a.13 = 0.4;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(out.too_soon);
        assert!(out.hold_start);
        assert!(!out.leaves);
        assert_eq!(rm.last_task, 0);
        assert_eq!(rm.last_issued, 0);
        assert!(h.calls.is_empty());

        let mut rm = remote();
        rm.stood_at = 1900;
        let mut o = step();
        o.task = false;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(out.hold_start);
        assert!(h.calls.is_empty());

        let mut rm = remote();
        rm.stood_at = 1000;
        let mut o = step();
        o.task = true;
        let mut a = args();
        a.2.clear();
        a.0 = pose([0.0; 3], [0.5, 0.0, 0.0]);
        a.10 = 0.5;
        a.11 = true;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(!out.too_soon);
        assert!(out.hold_start);
        assert!(h.calls.is_empty());

        let mut rm = remote();
        rm.stood_at = 1000;
        o.task = false;
        let mut a = args();
        a.2.clear();
        a.0 = pose([0.0; 3], [0.6, 0.0, 0.0]);
        a.10 = 0.5;
        a.11 = true;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(!out.hold_start);

        let mut rm = remote();
        rm.stood_at = 1900;
        rm.ps_at = 5;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(!out.too_soon);
    }

    #[test]
    fn leaves_order_places_horizon_ahead_and_falls_back_to_blend() {
        let mut c = cfg();
        c.stop_slide = 0.3;
        let p = pose([0.0; 3], [0.2, 0.0, 0.0]);
        let cur = [0.0; 3];
        let samples = vec![(1000u32, pose([1.0, 2.0, 3.0], [1.0, 0.0, 0.0]))];
        let mut h = Mock {
            speed: 0.1,
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let o = step();
        let a = (
            p, cur, samples, 2000, true, false, 0, false, false, false, 1.0, false, 0.0, 0.2,
            turns::Way::default(), false, false,
        );
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(out.leaves);
        assert!(!out.too_soon);
        assert!(out.hold_start);
        assert_eq!(
            h.calls,
            vec![
                "speed 77".to_string(),
                "keep 0.0,0.0 9.00,2.00 0.900 true 2000".to_string(),
                "bb 9 leave 9.00,2.00,3.00 0.90".to_string(),
                "go_straight 77 9.0,2.0,3.0 0.900 -1 0.00 40000.0".to_string()
            ]
        );

        let samples = vec![(1000u32, pose([1.0, 2.0, 3.0], [2.0, 0.0, 0.0]))];
        let mut h = Mock {
            speed: 0.1,
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let a = (
            pose([0.0; 3], [0.2, 0.0, 0.0]),
            cur,
            samples,
            2000,
            true,
            false,
            0,
            false,
            false,
            false,
            2.0,
            true,
            0.0,
            0.2,
            turns::Way::default(),
            false,
            false,
        );
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(out.leaves);
        assert!(out.hold_start);
        assert_eq!(
            h.calls,
            vec![
                "speed 77".to_string(),
                "keep 0.0,0.0 9.00,2.00 3.000 true 2000".to_string(),
                "bb 9 leave 9.00,2.00,3.00 3.00".to_string(),
                "go_straight 77 9.0,2.0,3.0 3.000 -1 0.00 40000.0".to_string()
            ]
        );

        let samples = vec![(1000u32, pose([1.0, 2.0, 3.0], [1.0, 0.0, 0.0]))];
        let mut h = Mock {
            speed: 0.1,
            straight_kept: true,
            ..Default::default()
        };
        let mut rm = remote();
        let a = (
            pose([0.0; 3], [0.2, 0.0, 0.0]),
            cur,
            samples,
            2000,
            true,
            false,
            0,
            false,
            false,
            false,
            1.0,
            false,
            0.0,
            0.2,
            turns::Way::default(),
            false,
            false,
        );
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(out.leaves);
        assert_eq!(h.calls.len(), 2);
        assert!(h.calls[0] == "speed 77");
        assert!(h.calls[1].starts_with("keep "));
    }

    #[test]
    fn leaves_gates_skip_on_aim_stop_brakes_place_recent_jump_and_place_flag() {
        let p = pose([0.0; 3], [0.2, 0.0, 0.0]);
        let samples = vec![(1000u32, pose([1.0, 2.0, 3.0], [1.0, 0.0, 0.0]))];
        let base = (
            p, [0.0; 3], samples, 2000, true, false, 0, false, false, false, 1.0, false, 0.0,
            0.2, turns::Way::default(), false, false,
        );
        for (aim, stopping, brakes, place, on_foot, last_jump) in [
            (true, false, false, false, true, 0u64),
            (false, true, false, false, true, 0),
            (false, false, true, false, true, 0),
            (false, false, false, true, true, 0),
            (false, false, false, false, false, 0),
            (false, false, false, false, true, 500),
        ] {
            let mut h = Mock {
                speed: 0.1,
                ..Default::default()
            };
            let mut rm = remote();
            rm.last_jump = last_jump;
            let mut c = cfg();
            c.stop_slide = 0.3;
            let o = step();
            let mut a = base.clone();
            a.0 = p;
            a.1 = [0.0; 3];
            a.3 = 2000;
            a.4 = on_foot;
            a.7 = aim;
            a.8 = stopping;
            a.9 = brakes;
            let _ = place;
            let _ = &mut a;
            let mut oo = o.clone();
            oo.place = place;
            let out = run(&mut h, 9, &mut rm, &c, &oo, &a);
            assert!(!out.leaves);
            assert!(!h.calls.iter().any(|x| x.starts_with("speed")));
        }

        let mut h = Mock {
            speed: 0.1,
            ..Default::default()
        };
        let mut rm = remote();
        rm.last_jump = 500;
        let o = step();
        let c = cfg();
        let a = base;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(!out.leaves);
        assert!(!h.calls.iter().any(|x| x.starts_with("speed")));
    }

    #[test]
    fn straight_order_path_aim_runner_uses_velocity_horizon_and_order_pace() {
        let mut c = cfg();
        c.path_aim = true;
        let p = pose([10.0, 20.0, 1.0], [2.0, 0.0, 0.0]);
        let cur = [0.0, 0.0, 0.0];
        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let mut o = step();
        o.task = true;
        o.goal = [5.0, 6.0, 7.0];
        o.blend = 1.2;
        let a = (
            p, cur, vec![], 2000, false, true, gait::RUN, false, false, false, 0.0, false, 0.0,
            0.4, turns::Way::default(), false, false,
        );
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(!out.hold_start);
        assert_eq!(
            h.calls,
            vec![
                "keep 0.0,0.0 18.00,20.00 1.550 true 2000".to_string(),
                "bb 9 straight 18.00,20.00,7.00 1.55".to_string(),
                "go_straight 77 18.0,20.0,7.0 1.550 -1 0.00 40000.0".to_string()
            ]
        );
        assert_eq!(rm.ps_at, 0);
    }

    #[test]
    fn straight_order_goal_and_way_horizon_overrides() {
        let mut c = cfg();
        c.path_aim = true;
        let p = pose([0.0, 0.0, 0.0], [0.0, 2.0, 0.0]);
        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let mut o = step();
        o.task = true;
        o.goal = [5.0, 6.0, 7.0];
        o.blend = 1.2;
        let a = (
            p.clone(), [0.0; 3], vec![], 2000, false, false, 0, false, false, false, 0.0, false,
            0.0, 0.4, turns::Way::default(), false, false,
        );
        run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(h.calls[0].starts_with("keep 0.0,0.0 5.00,14.00 0.400 true 2000"), "{:?}", h.calls);
        assert_eq!(h.calls[1], "bb 9 straight 5.00,14.00,7.00 0.40");

        c.path_aim = false;
        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let p2 = pose([0.0; 3], [1.0, 0.0, 0.0]);
        let mut o2 = o.clone();
        o2.goal = [3.0, 4.0, 5.0];
        let a2 = (
            p2, [0.0; 3], vec![], 2000, false, false, 0, false, false, false, 0.0, false, 0.0,
            0.4, turns::Way::default(), false, false,
        );
        run(&mut h, 9, &mut rm, &c, &o2, &a2);
        assert!(h.calls[0].starts_with("keep 0.0,0.0 4.80,6.40 0.400 true 2000"), "{:?}", h.calls);
        assert_eq!(h.calls[1], "bb 9 straight 4.80,6.40,5.00 0.40");

        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let way = turns::Way {
            dir: [0.0, 1.0],
            mps: 2.0,
            bends: true,
        };
        let a3 = (
            p2, [1.0, 2.0, 0.0], vec![], 2000, false, false, 0, false, false, false, 0.0, false,
            0.0, 0.4, way, false, false,
        );
        run(&mut h, 9, &mut rm, &c, &o2, &a3);
        assert!(h.calls[0].starts_with("keep 1.0,2.0 1.00,10.00 0.400 true 2000"), "{:?}", h.calls);
        assert_eq!(h.calls[1], "bb 9 straight 1.00,10.00,5.00 0.40");

        let way_lead = turns::Way {
            dir: [1.0, 0.0],
            mps: 2.0,
            bends: false,
        };
        let mut h = Mock {
            straight_kept: true,
            ..Default::default()
        };
        let mut rm = remote();
        let a4 = (
            p2, [1.0, 2.0, 0.0], vec![], 2000, false, false, 0, false, false, false, 0.0, false,
            0.0, 0.4, way_lead, true, false,
        );
        run(&mut h, 9, &mut rm, &c, &o2, &a4);
        assert!(h.calls[0].starts_with("keep 1.0,2.0 9.00,2.00 0.400 true 2000"), "{:?}", h.calls);
        assert_eq!(h.calls.len(), 1);

        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let mut o3 = o2.clone();
        o3.goal = [0.05, 0.02, 5.0];
        let a5 = (
            p2.clone(), [0.0; 3], vec![], 2000, false, false, 0, false, false, false, 0.0, false,
            0.0, 0.4, turns::Way::default(), false, false,
        );
        run(&mut h, 9, &mut rm, &c, &o3, &a5);
        assert!(h.calls[0].starts_with("keep 0.0,0.0 0.05,0.02 0.400 true 2000"), "{:?}", h.calls);
        assert_eq!(h.calls[1], "bb 9 straight 0.05,0.02,5.00 0.40");
    }

    #[test]
    fn straight_order_starting_and_input_gait_order_speed() {
        let mut c = cfg();
        c.path_aim = false;
        c.run_horizon = false;
        c.input_gait = true;
        let p = pose([0.0; 3], [0.6, 0.0, 0.0]);
        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let mut o = step();
        o.task = true;
        o.goal = [20.0, 0.0, 0.0];
        o.blend = 1.0;
        let a = (
            p, [0.0; 3], vec![], 2000, false, true, gait::RUN, false, false, false, 0.0, true,
            0.0, 0.4, turns::Way::default(), false, false,
        );
        run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(h.calls[0].starts_with("keep 0.0,0.0 8.00,0.00 3.000 true 2000"), "{:?}", h.calls);
        assert_eq!(h.calls[1], "bb 9 straight 8.00,0.00,0.00 3.00");
        assert_eq!(h.calls[2], "go_straight 77 8.0,0.0,0.0 3.000 -1 0.00 40000.0");

        let mut h = Mock {
            straight_kept: false,
            ..Default::default()
        };
        let mut rm = remote();
        let a = (
            pose([0.0; 3], [0.6, 0.0, 0.0]),
            [0.0; 3],
            vec![],
            2000,
            false,
            true,
            gait::RUN,
            false,
            false,
            false,
            0.0,
            false,
            0.9,
            0.4,
            turns::Way::default(),
            false,
            false,
        );
        run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(h.calls[0].starts_with("keep 0.0,0.0 8.00,0.00 1.550 false 2000"), "{:?}", h.calls);
        assert_eq!(h.calls[1], "bb 9 straight 8.00,0.00,0.00 1.55");
    }

    #[test]
    fn stop_branch_logs_resets_and_near_go_straight_with_blend_cap() {
        let c = cfg();
        let p = pose([0.0; 3], [0.4, 0.0, 0.0]);
        let cur = [19.0, 20.0, 0.0];
        let samples = vec![(1000u32, pose([10.0, 20.0, 29.0], [0.25, 0.0, 0.0]))];
        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 500;
        rm.ps_stopping = true;
        rm.ps_reset = [0, 1, 2];
        let mut o = step();
        o.task = true;
        o.goal = [20.0, 20.0, 5.0];
        o.blend = 1.3;
        let a = (
            p, cur, samples, 5000, false, false, 0, false, false, false, 0.0, false, 0.0, 0.4,
            turns::Way::default(), false, false,
        );
        run(&mut h, 9, &mut rm, &c, &o, &a);
        assert_eq!(
            h.logs,
            vec!["stop: player 9 (ann) go-to the spot: newest pose 0.25 m/s, 9.00 m from the copy; drawn 0.40 m/s; stop_ahead on"]
        );
        assert_eq!(rm.stop_logs, 1);
        assert_eq!(rm.ps_reset, [1, 1, 2]);
        assert_eq!(rm.ps_at, 0);
        assert_eq!(rm.go_to_at, 5000);
        assert_eq!(rm.go_to_pos, [20.0, 20.0]);
        assert_eq!(
            h.calls,
            vec![
                "log".to_string(),
                "bb 9 goto 20.00,20.00,5.00 1.30".to_string(),
                "go_straight 77 20.0,20.0,5.0 1.000 -1 0.30 40000.0".to_string()
            ]
        );

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 500;
        rm.ps_stopping = false;
        rm.ps_reset = [4, 0, 0];
        let mut o2 = o.clone();
        o2.goal = [0.0, 0.0, 5.0];
        let a2 = (
            pose([0.0; 3], [0.4, 0.0, 0.0]),
            [0.0; 3],
            vec![(1000u32, pose([0.0, 0.0, 0.0], [0.0; 3]))],
            2000,
            false,
            false,
            0,
            false,
            false,
            false,
            0.0,
            false,
            0.0,
            0.4,
            turns::Way::default(),
            false,
            false,
        );
        run(&mut h, 9, &mut rm, &c, &o2, &a2);
        assert_eq!(
            h.logs,
            vec!["stop: player 9 (ann) go-to the spot: newest pose 0.00 m/s, 0.00 m from the copy; drawn 0.40 m/s; stop_ahead off"]
        );
        assert_eq!(rm.ps_reset, [5, 0, 0]);
        assert_eq!(h.calls[2], "go_straight 77 0.0,0.0,5.0 1.000 -1 0.30 40000.0");
    }

    #[test]
    fn stop_branch_far_goto_task_and_same_goto_skip_and_log_quota() {
        let c = cfg();
        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 500;
        rm.ps_stopping = true;
        let mut o = step();
        o.task = true;
        o.goal = [10.0, 0.0, 5.0];
        o.blend = 1.3;
        let a = (
            pose([0.0; 3], [0.4, 0.0, 0.0]),
            [0.0; 3],
            vec![],
            5000,
            false,
            false,
            0,
            false,
            false,
            false,
            0.0,
            false,
            0.0,
            0.4,
            turns::Way::default(),
            false,
            false,
        );
        run(&mut h, 9, &mut rm, &c, &o, &a);
        assert_eq!(rm.stop_logs, 0);
        assert_eq!(rm.ps_reset[0], 1);
        assert_eq!(
            h.calls,
            vec![
                "bb 9 goto 10.00,0.00,5.00 1.30".to_string(),
                "go_to 77 10.0,0.0,5.0 1.30".to_string()
            ]
        );

        let mut h = Mock::default();
        let mut rm = remote();
        rm.go_to_at = 1000;
        rm.go_to_pos = [10.0, 0.0];
        let a = (
            pose([0.0; 3], [0.4, 0.0, 0.0]),
            [0.0; 3],
            vec![],
            1200,
            false,
            false,
            0,
            false,
            false,
            false,
            0.0,
            false,
            0.0,
            0.4,
            turns::Way::default(),
            false,
            false,
        );
        run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(h.calls.is_empty());
        assert_eq!(rm.go_to_at, 1000);
        assert_eq!(rm.ps_at, 0);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 500;
        rm.stop_logs = 12;
        let mut o2 = o.clone();
        o2.goal = [10.5, 0.0, 5.0];
        let samples = vec![(1000u32, pose([9.0, 0.0, 5.0], [0.0; 3]))];
        let a = (
            pose([0.0; 3], [0.4, 0.0, 0.0]),
            [0.0; 3],
            samples,
            5000,
            false,
            false,
            0,
            false,
            false,
            false,
            0.0,
            false,
            0.0,
            0.4,
            turns::Way::default(),
            false,
            false,
        );
        run(&mut h, 9, &mut rm, &c, &o2, &a);
        assert_eq!(rm.stop_logs, 13);
        assert!(h.logs.is_empty());
        assert!(h.calls.contains(&"bb 9 goto 10.50,0.00,5.00 1.30".to_string()));
        assert_eq!(rm.ps_at, 0);
    }

    #[test]
    fn task_block_gates_and_stop_runs_window() {
        let c = cfg();
        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_stopping = true;
        rm.ps_at = 500;
        rm.ps_stop_at = 100;
        let mut o = step();
        o.task = true;
        o.goal = [20.0, 0.0, 0.0];
        let base = (
            pose([0.0; 3], [0.4, 0.0, 0.0]),
            [0.0; 3],
            vec![],
            2599,
            false,
            false,
            0,
            false,
            false,
            false,
            0.0,
            false,
            0.0,
            0.4,
            turns::Way::default(),
            false,
            false,
        );
        let out = run(&mut h, 9, &mut rm, &c, &o, &base);
        assert!(out.stop_runs);
        assert!(h.calls.is_empty());
        assert_eq!(rm.ps_at, 500);

        let mut a = base.clone();
        a.3 = 2600;
        let mut rm = remote();
        rm.ps_stopping = true;
        rm.ps_at = 500;
        rm.ps_stop_at = 100;
        let out = run(&mut h, 9, &mut rm, &c, &o, &a);
        assert!(!out.stop_runs);
        assert_eq!(
            h.calls,
            vec![
                "bb 9 goto 20.00,0.00,0.00 1.00".to_string(),
                "go_to 77 20.0,0.0,0.0 1.00".to_string()
            ]
        );

        for (aim, stopping, brakes, to_corner, task) in [
            (true, false, false, false, true),
            (false, true, false, false, true),
            (false, false, true, false, true),
            (false, false, false, true, true),
            (false, false, false, false, false),
        ] {
            let mut h = Mock::default();
            let mut rm = remote();
            let mut a = base.clone();
            a.7 = aim;
            a.8 = stopping;
            a.9 = brakes;
            a.16 = to_corner;
            let mut oo = o.clone();
            oo.task = task;
            let out = run(&mut h, 9, &mut rm, &c, &oo, &a);
            assert!(!out.stop_runs);
            assert!(h.calls.is_empty());
        }
    }
}
