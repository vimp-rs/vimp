use crate::follow;
use crate::gait;
use crate::ridesync::GAIT_MASK;
use crate::turns;
use crate::wire::Pose;

pub const K_PLAN_FULL_BLEND: f32 = 3.0;
pub const K_PLAN_COAST: f32 = 0.6;
pub const K_PLAN_RUN_CAP: f32 = 2.4;
pub const K_PLAN_CATCH_BASE: f32 = 1.4;
pub const K_PLAN_CATCH_ADD: f32 = 1.0;
pub const K_PLAN_OWN_MIN: f32 = 0.3;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlanCfg {
    pub walk_catchup: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanRemote {
    pub ped: u64,
    pub stood_at: u64,
    pub ps_at: u64,
    pub ps_dir: [f32; 2],
    pub vel_faulted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlanOut {
    pub straight_mbr: f32,
    pub lead_off: [f32; 2],
    pub lead_sp: f32,
    pub lead_is_newest: bool,
    pub way: turns::Way,
    pub starts_run: bool,
    pub newest_sp: f32,
    pub own_way: f32,
    pub own_vel: [f32; 3],
    pub own_vel_read: bool,
    pub to_corner: bool,
}

pub trait Host {
    fn entity_speed(&mut self, ped: u64) -> f32;
    fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()>;
    fn log(&mut self, line: String);
}

fn guarded_vel<H: Host>(host: &mut H, rm: &mut PlanRemote, out: &mut [f32; 3]) -> bool {
    if rm.vel_faulted {
        return false;
    }
    match host.speed_vec_native(rm.ped) {
        Ok(v) => {
            *out = v;
            true
        }
        Err(()) => {
            rm.vel_faulted = true;
            host.log("jump: GET_ENTITY_SPEED_VECTOR faulted on a ped".to_string());
            false
        }
    }
}

pub fn foot_plan<H: Host>(
    host: &mut H,
    rm: &mut PlanRemote,
    cfg: &PlanCfg,
    o: &follow::Step,
    p: &Pose,
    cur: [f32; 3],
    samples: &[(u32, Pose)],
    on_foot: bool,
    may_stop: bool,
    now: u64,
) -> PlanOut {
    let mut out = PlanOut::default();
    let sp_now = p.vel[0].hypot(p.vel[1]);
    let mut catch_cap = K_PLAN_CATCH_BASE * sp_now + K_PLAN_CATCH_ADD;
    if sp_now < gait::K_RUN_MPS {
        catch_cap = catch_cap.min(gait::walk_cap(sp_now, o.behind, cfg.walk_catchup));
    }
    let mut pace_for = if o.behind >= 0.0 {
        gait::catch_pace(sp_now, o.behind)
    } else {
        (sp_now + K_PLAN_COAST * o.behind).max(K_PLAN_COAST * sp_now)
    };
    if may_stop {
        if let Some((_, last)) = samples.last() {
            pace_for = gait::eased_pace(
                pace_for,
                sp_now,
                last.vel[0].hypot(last.vel[1]),
            );
        }
    }
    let mut straight_mbr = gait::blend_for(pace_for.min(catch_cap));
    let newest_leads = match samples.last() {
        Some((_, last)) => {
            turns::newest_leads([p.vel[0], p.vel[1]], [last.vel[0], last.vel[1]])
        }
        None => false,
    };
    let lead = match samples.last() {
        Some((_, last)) if newest_leads => *last,
        _ => *p,
    };
    out.lead_is_newest = newest_leads;
    out.lead_off = [lead.pos[0] - cur[0], lead.pos[1] - cur[1]];
    out.lead_sp = lead.vel[0].hypot(lead.vel[1]);
    out.way = if on_foot && !may_stop {
        turns::way_to(out.lead_off, [lead.vel[0], lead.vel[1]])
    } else {
        turns::Way::default()
    };
    if out.way.mps > 0.0 {
        straight_mbr = gait::blend_for(out.way.mps);
    }
    if let Some((_, last)) = samples.last() {
        out.newest_sp = last.vel[0].hypot(last.vel[1]);
        out.own_way = host.entity_speed(rm.ped);
        let mut v = [0.0f32; 3];
        if out.own_way > K_PLAN_OWN_MIN && guarded_vel(host, rm, &mut v) {
            out.own_way = gait::own_along([v[0], v[1]], [last.vel[0], last.vel[1]]);
        }
        if out.newest_sp <= gait::K_STOOD_MPS {
            rm.stood_at = now;
        }
        out.starts_run = gait::starts_running(
            out.own_way,
            sp_now,
            out.newest_sp,
            last.flags & GAIT_MASK,
        );
    }
    if on_foot {
        straight_mbr = if out.starts_run {
            K_PLAN_FULL_BLEND
        } else {
            gait::walk_start(straight_mbr, out.own_way, sp_now, out.newest_sp)
        };
    }
    if on_foot {
        if let Some((_, last)) = samples.last() {
            let mut v = [0.0f32; 3];
            out.own_vel_read = guarded_vel(host, rm, &mut v);
            out.own_vel = v;
            let off = [last.pos[0] - cur[0], last.pos[1] - cur[1]];
            out.to_corner = rm.ps_at != 0
                && turns::short_of_corner(
                    rm.ps_dir,
                    off,
                    [last.vel[0], last.vel[1]],
                    v[0].hypot(v[1]),
                );
            if out.to_corner {
                straight_mbr = gait::blend_for(out.newest_sp);
            }
        }
    }
    out.straight_mbr = straight_mbr;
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
        vel: [f32; 3],
        vel_err: bool,
    }

    impl Host for Mock {
        fn entity_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
        }
        fn speed_vec_native(&mut self, ped: u64) -> Result<[f32; 3], ()> {
            self.calls.push(format!("velnative {}", ped));
            if self.vel_err {
                Err(())
            } else {
                Ok(self.vel)
            }
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn cfg() -> PlanCfg {
        PlanCfg { walk_catchup: 1.5 }
    }

    fn remote() -> PlanRemote {
        PlanRemote {
            ped: 77,
            ..Default::default()
        }
    }

    fn step(behind: f32) -> follow::Step {
        follow::Step {
            behind,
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

    fn sample(t: u32, pos: [f32; 3], vel: [f32; 3], flags: u8) -> (u32, Pose) {
        let mut p = pose(pos, vel);
        p.flags = flags;
        (t, p)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-4
    }

    #[test]
    fn empty_samples_yield_zero_blend_and_default_way() {
        let p = pose([0.0; 3], [0.0; 3]);
        let mut h = Mock::default();
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(0.0),
            &p,
            [0.0; 3],
            &[],
            true,
            false,
            1000,
        );
        assert_eq!(out, PlanOut::default());
        assert!(h.calls.is_empty());
        assert_eq!(rm.stood_at, 0);

        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(0.0),
            &p,
            [0.0; 3],
            &[],
            false,
            false,
            1000,
        );
        assert_eq!(out, PlanOut::default());
    }

    #[test]
    fn ahead_gap_clamps_to_coast_floor_walk_cap_and_walk_start() {
        let p = pose([0.0; 3], [1.0, 0.0, 0.0]);
        let samples = vec![sample(1000, [2.0, 0.0, 0.0], [0.0; 3], 0)];
        let mut h = Mock {
            speed: 0.2,
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(-1.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert_eq!(h.calls, vec!["speed 77", "velnative 77"]);
        assert_eq!(rm.stood_at, 1000);
        assert_eq!(out.newest_sp, 0.0);
        assert_eq!(out.own_way, 0.2);
        assert!(!out.starts_run);
        assert!(!out.lead_is_newest);
        assert!(close(out.straight_mbr, 0.9));
        assert!(out.own_vel_read);
        assert_eq!(out.own_vel, [0.0; 3]);
        assert!(!out.to_corner);
        assert_eq!(out.lead_off, [0.0, 0.0]);
        assert!(close(out.lead_sp, 1.0));
        assert!(close(out.way.mps, 1.0));
        assert_eq!(out.way.dir, [1.0, 0.0]);

        let mut h = Mock {
            speed: 0.6,
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(-1.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert_eq!(
            h.calls,
            vec!["speed 77", "velnative 77", "velnative 77"]
        );
        assert!(close(out.straight_mbr, 0.9));
    }

    #[test]
    fn behind_target_uses_catch_cap_and_way_speed_override() {
        let p = pose([0.0; 3], [2.0, 0.0, 0.0]);
        let samples = vec![sample(1000, [1.0, 0.0, 0.0], [0.8, 0.0, 0.0], 2)];
        let mut h = Mock {
            speed: 1.0,
            vel: [1.0, 0.0, 0.0],
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(1.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert_eq!(
            h.calls,
            vec!["speed 77", "velnative 77", "velnative 77"]
        );
        assert_eq!(rm.stood_at, 0);
        assert_eq!(out.own_way, 1.0);
        assert!(out.starts_run);
        assert!(close(out.straight_mbr, 3.0));
        assert_eq!(out.newest_sp, 0.8);
        assert!(out.own_vel_read);
        assert_eq!(out.own_vel, [1.0, 0.0, 0.0]);
        assert!(!out.to_corner);
        assert!(!out.lead_is_newest);
        assert!(close(out.lead_sp, 2.0));
        assert_eq!(out.lead_off, [0.0, 0.0]);
        assert!(close(out.way.mps, 2.0));
        assert!(!out.way.bends);
        assert_eq!(out.way.dir, [1.0, 0.0]);

        let samples_short = vec![sample(1000, [1.0, 0.0, 0.0], [0.8, 0.0, 0.0], 0)];
        let mut h = Mock {
            speed: 0.4,
            vel: [0.4, 0.0, 0.0],
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(-5.0),
            &pose([0.0; 3], [1.0, 0.0, 0.0]),
            [0.0; 3],
            &samples_short,
            true,
            false,
            1000,
        );
        assert_eq!(
            h.calls,
            vec!["speed 77", "velnative 77", "velnative 77"]
        );
        assert!(close(out.own_way, 0.4));
        assert!(!out.starts_run);
        assert!(close(out.way.mps, 1.0));
        assert!(close(out.straight_mbr, 0.9));
    }

    #[test]
    fn velocity_fault_logs_once_and_latches() {
        let p = pose([0.0; 3], [2.0, 0.0, 0.0]);
        let samples = vec![sample(1000, [1.0, 0.0, 0.0], [0.8, 0.0, 0.0], 0)];
        let mut h = Mock {
            speed: 1.0,
            vel_err: true,
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(1.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert_eq!(
            h.calls,
            vec!["speed 77", "velnative 77", "log"]
        );
        assert_eq!(
            h.logs,
            vec!["jump: GET_ENTITY_SPEED_VECTOR faulted on a ped"]
        );
        assert!(rm.vel_faulted);
        assert_eq!(out.own_way, 1.0);
        assert!(!out.starts_run);
        assert!(!out.own_vel_read);
        assert_eq!(out.own_vel, [0.0; 3]);
        assert!(!out.to_corner);

        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(1.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            2000,
        );
        assert_eq!(h.calls.len(), 4);
        assert!(!out.own_vel_read);
        assert_eq!(out.own_way, 1.0);
    }

    #[test]
    fn newest_pose_leads_when_its_direction_turns() {
        let p = pose([0.0; 3], [1.0, 0.0, 0.0]);
        let samples = vec![sample(1000, [2.0, 1.0, 0.0], [0.0, -2.0, 0.0], 2)];
        let mut h = Mock {
            speed: 0.2,
            vel: [0.2, 0.0, 0.0],
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(0.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert!(out.lead_is_newest);
        assert_eq!(out.lead_off, [2.0, 1.0]);
        assert!(close(out.lead_sp, 2.0));
        assert!(out.way.mps > 0.0);
        assert!(out.starts_run);
        assert!(close(out.straight_mbr, 3.0));
        assert_eq!(out.newest_sp, 2.0);
        assert_eq!(out.own_way, 0.2);
        assert_eq!(h.calls, vec!["speed 77", "velnative 77"]);
    }

    #[test]
    fn may_stop_eases_pace_without_way_and_disables_way() {
        let p = pose([0.0; 3], [4.0, 0.0, 0.0]);
        let samples = vec![sample(1000, [1.0, 0.0, 0.0], [0.2, 0.0, 0.0], 0)];
        let mut h = Mock {
            speed: 4.0,
            vel: [4.0, 0.0, 0.0],
            ..Default::default()
        };
        let mut rm = remote();
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(0.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            true,
            1000,
        );
        assert_eq!(out.way.mps, 0.0);
        assert_eq!(out.way, turns::Way::default());
        assert_eq!(out.own_way, 4.0);
        assert!(!out.starts_run);
        assert!(close(out.straight_mbr, 1.4375));
        assert_eq!(out.newest_sp, 0.2);
        assert_eq!(rm.stood_at, 0);
        assert_eq!(
            h.calls,
            vec!["speed 77", "velnative 77", "velnative 77"]
        );

        let examples = [0.2f32, 1.0];
        for speed_now in examples {
            let p = pose([0.0; 3], [speed_now, 0.0, 0.0]);
            let samples = vec![sample(1000, [0.0, 0.0, 0.0], [0.0; 3], 0)];
            let mut h = Mock {
                speed: 0.2,
                vel: [0.0; 3],
                ..Default::default()
            };
            let mut rm = remote();
            let out = foot_plan(
                &mut h,
                &mut rm,
                &cfg(),
                &step(0.0),
                &p,
                [0.0; 3],
                &samples,
                true,
                true,
                1000,
            );
            assert_eq!(out.way.mps, 0.0);
            assert!(close(out.lead_sp, speed_now));
            assert_eq!(rm.stood_at, 1000);
        }
    }

    #[test]
    fn to_corner_reblends_toward_newest_pose_speed() {
        let p = pose([0.0; 3], [1.0, 0.0, 0.0]);
        let samples = vec![sample(1000, [-0.4, 0.0, 0.0], [0.6, 0.0, 0.0], 2)];
        let mut h = Mock {
            speed: 0.2,
            vel: [0.6, 0.0, 0.0],
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_at = 100;
        rm.ps_dir = [-1.0, 0.0];
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(0.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert!(out.to_corner);
        assert!(out.own_vel_read);
        assert_eq!(out.own_vel, [0.6, 0.0, 0.0]);
        assert!(close(out.straight_mbr, 0.6 / 1.9));
        assert_eq!(out.newest_sp, 0.6);
        assert!(out.way.mps > 0.0);
        assert_eq!(h.calls, vec!["speed 77", "velnative 77"]);

        let mut rm = remote();
        rm.ps_at = 100;
        rm.ps_dir = [1.0, 0.0];
        let mut h = Mock {
            speed: 0.2,
            vel: [0.6, 0.0, 0.0],
            ..Default::default()
        };
        let out = foot_plan(
            &mut h,
            &mut rm,
            &cfg(),
            &step(0.0),
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            1000,
        );
        assert!(!out.to_corner);
        assert!(!close(out.straight_mbr, 0.6 / 1.9));
    }
}
