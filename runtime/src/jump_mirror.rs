use crate::remote_state::MirrorStats;
use crate::ridesync::GAIT_MASK;
use crate::wire;

pub const K_JUMP_WAY_COUNT: usize = 26;

pub const K_JUMP_WAYS: [&str; K_JUMP_WAY_COUNT] = [
    "TASK_JUMP(ped,0)",
    "TASK_JUMP(ped,1)",
    "clear tasks + TASK_JUMP(ped,0)",
    "clear tasks + TASK_JUMP(ped,1,0,0)",
    "push up (SET_ENTITY_VELOCITY z 5.5)",
    "follow the sender's height (coords each frame)",
    "TASK_CLIMB(ped,0)",
    "_TASK_JUMP_2(ped, point ahead)",
    "_TASK_JUMP_2 + follow the height",
    "TASK_CLIMB + follow the height",
    "10",
    "11",
    "12",
    "13",
    "14",
    "move rate 1 + TASK_JUMP(ped,0), no clearing, hold jump_hold_ms",
    "TASK_JUMP as 15; no jump animation after 150 ms: follow the height",
    "15, a copy standing still cleared first (its TASK_STAND_STILL)",
    "16 waiting 400 ms for the jump animation",
    "18, a standing copy holds TASK_STAND_STILL(2600) given every 2 s, not -1",
    "18, a standing copy holds no task (move blend ratio 0), not TASK_STAND_STILL",
    "sixm: a standing copy holds no task; standing, put at the take-off pose, then TASK_JUMP; height after 200 ms",
    "21, a standing copy's tasks cleared when it stops (no TASK_STAND_STILL)",
    "18; standing: FORCE_PED_MOTION_STATE walk, _TASK_JUMP_TO_COORD to its take-off spot the next frame",
    "23; standing: the game's own jump task (0xD55E176AFBCE32A7) first, 23's walk + TASK_JUMP if none in 120 ms",
    "23; standing: SET_PED_DESIRED_MOVE_BLEND_RATIO 0 right after TASK_JUMP",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpStats {
    pub tried: i32,
    pub jumped: i32,
    pub anim: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JumpTest {
    pub jumps: [JumpStats; K_JUMP_WAY_COUNT],
    pub turn: u32,
    pub retries: i32,
}

impl Default for JumpTest {
    fn default() -> JumpTest {
        JumpTest {
            jumps: [JumpStats::default(); K_JUMP_WAY_COUNT],
            turn: 0,
            retries: 0,
        }
    }
}

impl JumpTest {
    pub fn summary(&self) -> String {
        let mut s = String::new();
        for i in 0..K_JUMP_WAY_COUNT {
            if self.jumps[i].tried == 0 {
                continue;
            }
            s.push_str(&format!(
                " way{} anim {} rose {} of {}",
                i, self.jumps[i].anim, self.jumps[i].jumped, self.jumps[i].tried
            ));
        }
        s
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeasureRemote {
    pub ped: u64,
    pub meas_xy: [f32; 2],
    pub meas_t: u64,
    pub meas_smooth: f32,
    pub meas_smooth_at: u64,
}

pub trait Host {
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]);
    fn clear_ped_tasks(&mut self, ped: u64);
    fn task_climb(&mut self, ped: u64);
    fn task_jump_2(&mut self, ped: u64, to: [f32; 3]);
    fn clear_ped_tasks_immediately(&mut self, ped: u64);
    fn task_jump_4(&mut self, ped: u64);
    fn task_jump(&mut self, ped: u64, force: bool);
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn state_flags(&mut self, ped: u64) -> u8;
    fn log(&mut self, line: String);
}

pub fn do_jump<H: Host>(host: &mut H, ped: u64, way: i32, p: &wire::Pose) {
    if way == 4 {
        host.set_entity_velocity(ped, [p.vel[0], p.vel[1], 5.5]);
        return;
    }
    if way == 5 {
        return;
    }
    if way == 6 || way == 9 {
        host.clear_ped_tasks(ped);
        host.task_climb(ped);
        return;
    }
    if way == 7 || way == 8 {
        let to = [
            p.pos[0] + p.vel[0] * 0.8,
            p.pos[1] + p.vel[1] * 0.8,
            p.pos[2],
        ];
        host.clear_ped_tasks(ped);
        host.task_jump_2(ped, to);
        return;
    }
    if way >= 2 {
        host.clear_ped_tasks_immediately(ped);
    }
    if way == 3 {
        host.task_jump_4(ped);
    } else {
        host.task_jump(ped, way == 1 || way == 3);
    }
}

fn gait_bin(speed: f32) -> i32 {
    if speed < 0.4 {
        0
    } else if speed < 2.4 {
        1
    } else if speed < 4.4 {
        2
    } else {
        3
    }
}

pub fn mirror_measure<H: Host>(
    host: &mut H,
    rm: &mut MeasureRemote,
    want: &wire::Pose,
    err: f32,
    now: u64,
    mstats: &mut MirrorStats,
    mtotal: &mut MirrorStats,
) {
    let h = host.entity_heading(rm.ped);
    let dh = (((h - want.heading) * 57.29578 + 540.0) % 360.0 - 180.0).abs();
    let got_gait = (host.state_flags(rm.ped) & GAIT_MASK) as usize;
    let want_gait = (want.flags & GAIT_MASK) as usize;
    let gait_ok = got_gait == want_gait;
    let sp = (want.vel[0] * want.vel[0] + want.vel[1] * want.vel[1]).sqrt();
    let mut lag = 0.0f64;
    let here = host.entity_coords(rm.ped);
    let mut ped_speed = 0.0f32;
    let last_t = rm.meas_t;
    if last_t != 0 && now > last_t && now - last_t < 500 {
        let dx = here[0] - rm.meas_xy[0];
        let dy = here[1] - rm.meas_xy[1];
        ped_speed = (dx * dx + dy * dy).sqrt() / ((now - last_t) as f32 / 1000.0);
    }
    rm.meas_xy = [here[0], here[1]];
    rm.meas_t = now;
    let mut speed_gait = -1i32;
    if rm.meas_t == now && rm.meas_smooth_at != 0 && now - rm.meas_smooth_at < 500 {
        let a = (((now - rm.meas_smooth_at) as f32) / 300.0).min(1.0);
        rm.meas_smooth += (ped_speed - rm.meas_smooth) * a;
        speed_gait = gait_bin(rm.meas_smooth);
    }
    rm.meas_smooth_at = now;
    if sp > 1.0 {
        let c = host.entity_coords(rm.ped);
        lag = (((c[0] - want.pos[0]) * want.vel[0] + (c[1] - want.pos[1]) * want.vel[1]) / sp)
            as f64;
    }
    for m in [&mut *mstats, &mut *mtotal] {
        if m.since == 0 {
            m.since = now;
        }
        m.n += 1;
        m.err_sum += err as f64;
        if err as f64 > m.err_max {
            m.err_max = err as f64;
        }
        m.head_sum += dh as f64;
        if gait_ok {
            m.gait_match += 1;
        }
        m.gm[want_gait][got_gait] += 1;
        if speed_gait >= 0 {
            let want_speed_gait = gait_bin(sp) as usize;
            m.gs[want_speed_gait][speed_gait as usize] += 1;
            if (speed_gait - want_speed_gait as i32).abs() <= if want_speed_gait >= 2 { 1 } else { 0 } {
                m.gait_speed_match += 1;
            }
        }
        if sp > 1.0 {
            m.lag_sum += lag;
            m.lag_n += 1;
            m.speed_sum += ped_speed as f64;
            m.want_speed_sum += sp as f64;
        }
    }
}

pub fn mirror_report<H: Host>(
    host: &mut H,
    now: u64,
    mirror: bool,
    observe: bool,
    m: &mut MirrorStats,
    line: &mut String,
    test: &JumpTest,
) {
    if !mirror && !observe {
        return;
    }
    if m.since == 0 {
        m.since = now;
    }
    if now - m.since < 10000 {
        return;
    }
    let off_avg = if m.n != 0 {
        m.err_sum / m.n as f64
    } else {
        0.0
    };
    let gait_pct = if m.n != 0 {
        m.gait_match * 100 / m.n
    } else {
        0
    };
    let seat_pct = if m.veh_frames != 0 {
        m.veh_match * 100 / m.veh_frames
    } else {
        0
    };
    let car_off = if m.car_n != 0 {
        m.car_err_sum / m.car_n as f64
    } else {
        0.0
    };
    *line = format!(
        "mirror (10 s): off avg {:.2} m max {:.2} m | gait {}% | car same seat {}%, car off {:.2} m",
        off_avg, m.err_max, gait_pct, seat_pct, car_off
    );
    if m.n != 0 {
        host.log(format!(
            "mirror: {} frames | position off avg {:.2} m, max {:.2} m | heading off avg {:.0} deg | gait matches {}% | placed {} times | jumps{}",
            m.n,
            m.err_sum / m.n as f64,
            m.err_max,
            m.head_sum / m.n as f64,
            gait_pct,
            m.placed,
            test.summary()
        ));
    }
    if m.veh_frames != 0 || m.car_n != 0 {
        host.log(format!(
            "mirror: in a vehicle {} ticks, mirror in its copy's same seat {}% | its car off avg {:.2} m, max {:.2} m ({} frames)",
            m.veh_frames, seat_pct, car_off, m.car_err_max, m.car_n
        ));
    }
    *m = MirrorStats::default();
    m.since = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Call {
        Velocity(u64, [f32; 3]),
        Clear(u64),
        Climb(u64),
        Jump2(u64, [f32; 3]),
        ClearNow(u64),
        Jump4(u64),
        Jump(u64, bool),
    }

    struct Mock {
        heading: f32,
        coords: [f32; 3],
        flags: u8,
        coords_calls: Vec<u64>,
        calls: Vec<Call>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                heading: 0.0,
                coords: [0.0; 3],
                flags: 0,
                coords_calls: Vec::new(),
                calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
            self.calls.push(Call::Velocity(ped, vel));
        }
        fn clear_ped_tasks(&mut self, ped: u64) {
            self.calls.push(Call::Clear(ped));
        }
        fn task_climb(&mut self, ped: u64) {
            self.calls.push(Call::Climb(ped));
        }
        fn task_jump_2(&mut self, ped: u64, to: [f32; 3]) {
            self.calls.push(Call::Jump2(ped, to));
        }
        fn clear_ped_tasks_immediately(&mut self, ped: u64) {
            self.calls.push(Call::ClearNow(ped));
        }
        fn task_jump_4(&mut self, ped: u64) {
            self.calls.push(Call::Jump4(ped));
        }
        fn task_jump(&mut self, ped: u64, force: bool) {
            self.calls.push(Call::Jump(ped, force));
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.heading
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords_calls.push(entity);
            self.coords
        }
        fn state_flags(&mut self, _ped: u64) -> u8 {
            self.flags
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn pose(pos: [f32; 3], heading: f32, vel: [f32; 3], flags: u8) -> wire::Pose {
        wire::Pose {
            pos,
            heading,
            vel,
            flags,
            rot: [0.0; 2],
            has_spin: false,
            spin: [0.0; 3],
        }
    }

    #[test]
    fn jump_summary_lists_only_tried_ways() {
        let mut t = JumpTest::default();
        assert_eq!(t.summary(), "");
        t.jumps[4].tried = 3;
        t.jumps[4].jumped = 2;
        t.jumps[4].anim = 1;
        t.jumps[25].tried = 1;
        t.jumps[25].anim = 1;
        assert_eq!(
            t.summary(),
            " way4 anim 1 rose 2 of 3 way25 anim 1 rose 0 of 1"
        );
        assert_eq!(t.turn, 0);
        assert_eq!(t.retries, 0);
        assert_eq!(K_JUMP_WAYS[4], "push up (SET_ENTITY_VELOCITY z 5.5)");
        assert_eq!(K_JUMP_WAYS[25], "23; standing: SET_PED_DESIRED_MOVE_BLEND_RATIO 0 right after TASK_JUMP");
    }

    #[test]
    fn do_jump_dispatches_each_way_like_the_legacy_switch() {
        let p = pose([1.0, 2.0, 3.0], 0.0, [5.0, 6.0, 7.0], 0);
        let mut h = Mock::new();
        do_jump(&mut h, 9, 4, &p);
        assert_eq!(h.calls, vec![Call::Velocity(9, [5.0, 6.0, 5.5])]);
        h.calls.clear();
        do_jump(&mut h, 9, 5, &p);
        assert!(h.calls.is_empty());
        do_jump(&mut h, 9, 6, &p);
        do_jump(&mut h, 9, 9, &p);
        assert_eq!(
            h.calls,
            vec![
                Call::Clear(9),
                Call::Climb(9),
                Call::Clear(9),
                Call::Climb(9),
            ]
        );
        h.calls.clear();
        do_jump(&mut h, 9, 7, &p);
        do_jump(&mut h, 9, 8, &p);
        assert_eq!(
            h.calls,
            vec![
                Call::Clear(9),
                Call::Jump2(9, [5.0, 6.8, 3.0]),
                Call::Clear(9),
                Call::Jump2(9, [5.0, 6.8, 3.0]),
            ]
        );
        h.calls.clear();
        do_jump(&mut h, 9, 0, &p);
        assert_eq!(h.calls, vec![Call::Jump(9, false)]);
        h.calls.clear();
        do_jump(&mut h, 9, 1, &p);
        assert_eq!(h.calls, vec![Call::Jump(9, true)]);
        h.calls.clear();
        do_jump(&mut h, 9, 2, &p);
        assert_eq!(
            h.calls,
            vec![Call::ClearNow(9), Call::Jump(9, false)]
        );
        h.calls.clear();
        do_jump(&mut h, 9, 3, &p);
        assert_eq!(
            h.calls,
            vec![Call::ClearNow(9), Call::Jump4(9)]
        );
        h.calls.clear();
        do_jump(&mut h, 9, 10, &p);
        assert_eq!(
            h.calls,
            vec![Call::ClearNow(9), Call::Jump(9, false)]
        );
    }

    #[test]
    fn mirror_measure_first_frame_and_lag() {
        let mut h = Mock::new();
        h.heading = 0.5;
        h.coords = [3.0, 4.0, 0.0];
        h.flags = 1;
        let mut rm = MeasureRemote {
            ped: 44,
            ..MeasureRemote::default()
        };
        let want = pose([0.0, 0.0, 0.0], 0.0, [2.0, 0.0, 0.0], 1);
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        mirror_measure(&mut h, &mut rm, &want, 1.5, 1000, &mut ms, &mut mt);
        let dh = (((0.5f32 - 0.0) * 57.29578 + 540.0) % 360.0 - 180.0).abs() as f64;
        assert_eq!(h.coords_calls, vec![44, 44]);
        assert_eq!(ms.since, 1000);
        assert_eq!(ms.n, 1);
        assert_eq!(ms.err_sum, 1.5);
        assert_eq!(ms.err_max, 1.5);
        assert_eq!(ms.head_sum, dh);
        assert_eq!(ms.gait_match, 1);
        assert_eq!(ms.gm[1][1], 1);
        assert_eq!(ms.gs, [[0; 4]; 4]);
        assert_eq!(ms.lag_n, 1);
        assert_eq!(ms.lag_sum, 3.0);
        assert_eq!(ms.speed_sum, 0.0);
        assert_eq!(ms.want_speed_sum, 2.0);
        assert_eq!(ms.gait_speed_match, 0);
        assert_eq!(mt, ms);
        assert_eq!(rm.meas_xy, [3.0, 4.0]);
        assert_eq!(rm.meas_t, 1000);
        assert_eq!(rm.meas_smooth, 0.0);
        assert_eq!(rm.meas_smooth_at, 1000);

        h.flags = 2;
        h.heading = 1.5;
        let mut h2 = Mock::new();
        h2.heading = 1.5;
        h2.coords = [3.0, 4.0, 0.0];
        h2.flags = 2;
        let want_gait0 = pose([0.0, 0.0, 0.0], 1.5, [0.0, 0.0, 0.0], 0);
        let mut rm2 = MeasureRemote {
            ped: 44,
            ..MeasureRemote::default()
        };
        let mut ms2 = MirrorStats::default();
        let mut mt2 = MirrorStats::default();
        mirror_measure(&mut h2, &mut rm2, &want_gait0, 0.25, 50, &mut ms2, &mut mt2);
        assert_eq!(ms2.head_sum, 0.0);
        assert_eq!(ms2.gait_match, 0);
        assert_eq!(ms2.gm[0][2], 1);
        assert_eq!(ms2.lag_n, 0);
        assert_eq!(ms2.lag_sum, 0.0);
    }

    #[test]
    fn mirror_measure_speed_gait_and_error_max() {
        let mut h = Mock::new();
        h.coords = [0.0, 0.0, 0.0];
        h.flags = 2;
        let mut rm = MeasureRemote {
            ped: 44,
            ..MeasureRemote::default()
        };
        let want = pose([0.0, 0.0, 0.0], 0.0, [3.0, 0.0, 0.0], 2);
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        mirror_measure(&mut h, &mut rm, &want, 2.0, 1000, &mut ms, &mut mt);
        assert_eq!(ms.gs, [[0; 4]; 4]);
        h.coords = [0.9, 0.0, 0.0];
        mirror_measure(&mut h, &mut rm, &want, 1.0, 1300, &mut ms, &mut mt);
        assert!((rm.meas_smooth - 3.0).abs() < 1e-4);
        assert_eq!(ms.n, 2);
        assert_eq!(ms.err_sum, 3.0);
        assert_eq!(ms.err_max, 2.0);
        assert_eq!(ms.gs[2][2], 1);
        assert_eq!(ms.gait_speed_match, 1);
        assert_eq!(ms.lag_n, 2);
        assert_eq!(mt.lag_n, 2);
        assert!((ms.speed_sum - 3.0).abs() < 1e-4);
        assert_eq!(ms.want_speed_sum, 6.0);
        assert_eq!(mt.n, 2);
        assert_eq!(mt.gm[2][2], 2);

        h.coords = [100.0, 0.0, 0.0];
        mirror_measure(&mut h, &mut rm, &want, 4.0, 2000, &mut ms, &mut mt);
        assert!((rm.meas_smooth - 3.0).abs() < 1e-4);
        assert_eq!(ms.lag_n, 3);
        assert!((ms.speed_sum - 3.0).abs() < 1e-4);
        assert_eq!(ms.err_max, 4.0);
        assert_eq!(ms.gs[2][2], 1);
        assert_eq!(ms.gait_speed_match, 1);
    }

    #[test]
    fn mirror_measure_slow_bin_tolerance_and_mismatch() {
        let mut h = Mock::new();
        h.coords = [0.0, 0.0, 0.0];
        let mut rm = MeasureRemote {
            ped: 1,
            ..MeasureRemote::default()
        };
        let want_slow = pose([0.0, 0.0, 0.0], 0.0, [0.3, 0.0, 0.0], 0);
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        mirror_measure(&mut h, &mut rm, &want_slow, 0.0, 100, &mut ms, &mut mt);
        h.coords = [0.03, 0.0, 0.0];
        mirror_measure(&mut h, &mut rm, &want_slow, 0.0, 1100, &mut ms, &mut mt);
        assert_eq!(ms.n, 2);
        assert_eq!(ms.gs, [[0; 4]; 4]);
        h.coords = [0.06, 0.0, 0.0];
        mirror_measure(&mut h, &mut rm, &want_slow, 0.0, 1200, &mut ms, &mut mt);
        assert_eq!(ms.n, 3);
        assert!((rm.meas_smooth - 0.1).abs() < 1e-4);
        assert_eq!(ms.gs[0][0], 1);
        assert_eq!(ms.gait_speed_match, 1);
        assert_eq!(ms.speed_sum, 0.0);
        assert_eq!(ms.lag_n, 0);

        h.coords = [0.0, 0.0, 0.0];
        rm = MeasureRemote {
            ped: 1,
            ..MeasureRemote::default()
        };
        let want_run = pose([0.0, 0.0, 0.0], 0.0, [1.8, 0.0, 0.0], 1);
        ms = MirrorStats::default();
        mt = MirrorStats::default();
        mirror_measure(&mut h, &mut rm, &want_run, 0.0, 100, &mut ms, &mut mt);
        h.coords = [2.0, 0.0, 0.0];
        mirror_measure(&mut h, &mut rm, &want_run, 0.0, 400, &mut ms, &mut mt);
        assert!((rm.meas_smooth - 6.666_667).abs() < 1e-3);
        assert_eq!(ms.gs[1][3], 1);
        assert_eq!(ms.gait_speed_match, 0);
        assert_eq!(ms.lag_n, 2);
    }

    #[test]
    fn mirror_report_gates_on_config_and_interval() {
        let mut h = Mock::new();
        let mut m = MirrorStats {
            since: 7,
            n: 4,
            err_sum: 6.0,
            err_max: 3.5,
            head_sum: 8.0,
            gait_match: 3,
            placed: 2,
            veh_frames: 4,
            veh_match: 3,
            car_n: 2,
            car_err_sum: 1.0,
            car_err_max: 1.5,
            ..MirrorStats::default()
        };
        let mut line = "mirror: waiting for 10 s of data".to_string();
        let mut test = JumpTest::default();
        test.jumps[4].tried = 2;
        test.jumps[4].jumped = 1;
        test.jumps[4].anim = 1;
        mirror_report(&mut h, 5000, false, false, &mut m, &mut line, &test);
        assert_eq!(m.since, 7);
        assert_eq!(m.n, 4);
        assert_eq!(line, "mirror: waiting for 10 s of data");
        assert!(h.logs.is_empty());

        mirror_report(&mut h, 5000, true, false, &mut m, &mut line, &test);
        assert_eq!(line, "mirror: waiting for 10 s of data");
        assert!(h.logs.is_empty());
        mirror_report(&mut h, 10006, true, false, &mut m, &mut line, &test);
        assert!(h.logs.is_empty());
        assert_eq!(m.n, 4);

        mirror_report(&mut h, 10007, true, false, &mut m, &mut line, &test);
        assert_eq!(
            line,
            "mirror (10 s): off avg 1.50 m max 3.50 m | gait 75% | car same seat 75%, car off 0.50 m"
        );
        assert_eq!(
            h.logs,
            vec![
                "mirror: 4 frames | position off avg 1.50 m, max 3.50 m | heading off avg 2 deg | gait matches 75% | placed 2 times | jumps way4 anim 1 rose 1 of 2",
                "mirror: in a vehicle 4 ticks, mirror in its copy's same seat 75% | its car off avg 0.50 m, max 1.50 m (2 frames)",
            ]
        );
        assert_eq!(m.since, 10007);
        assert_eq!(m.n, 0);
        assert_eq!(m.err_sum, 0.0);
        assert_eq!(m.gm, [[0; 4]; 4]);
    }

    #[test]
    fn mirror_report_handles_zero_frames_and_observe_only() {
        let mut h = Mock::new();
        let mut m = MirrorStats::default();
        let mut line = String::new();
        let test = JumpTest::default();
        mirror_report(&mut h, 500, false, true, &mut m, &mut line, &test);
        assert_eq!(m.since, 500);
        assert_eq!(line, "");
        mirror_report(&mut h, 10500, false, true, &mut m, &mut line, &test);
        assert_eq!(
            line,
            "mirror (10 s): off avg 0.00 m max 0.00 m | gait 0% | car same seat 0%, car off 0.00 m"
        );
        assert!(h.logs.is_empty());
        assert_eq!(m.since, 10500);

        m.veh_frames = 2;
        m.veh_match = 1;
        m.car_n = 1;
        m.car_err_max = 0.75;
        mirror_report(&mut h, 20500, true, false, &mut m, &mut line, &test);
        assert_eq!(
            h.logs,
            vec![
                "mirror: in a vehicle 2 ticks, mirror in its copy's same seat 50% | its car off avg 0.00 m, max 0.75 m (1 frames)",
            ]
        );
        assert_eq!(m.since, 20500);
        assert_eq!(m.veh_frames, 0);
        assert_eq!(m.car_n, 0);
    }
}
