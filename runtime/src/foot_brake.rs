use crate::follow;
use crate::gait;
use crate::ridesync::{F_CLIMB, F_DUCK, F_FALL, F_JUMP, F_SWIM, F_VEHICLE, GAIT_MASK};
use crate::wire::{self, Pose};

pub const K_BRAKE_KEEP_MS: u64 = 2500;
pub const K_BRAKE_RUN_MPS: f32 = 0.3;
pub const K_BRAKE_SLOW_MPS2: f32 = 3.0;
pub const K_BRAKE_GO_HEADING: f32 = 40000.0;
pub const K_BRAKE_PATH_MIN_MPS: f32 = 0.3;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BrakeCfg {
    pub stop_slide: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BrakeRemote {
    pub ped: u64,
    pub running_at: u64,
    pub brake_at: u64,
    pub brake_low: f32,
    pub ps_at: u64,
    pub ps_stopping: bool,
}

pub trait Host {
    fn entity_speed(&mut self, ped: u64) -> f32;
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
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32);
}

pub fn foot_brake<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut BrakeRemote,
    cfg: &BrakeCfg,
    o: &mut follow::Step,
    p: &Pose,
    cur: [f32; 3],
    samples: &[(u32, Pose)],
    on_foot: bool,
    runner: bool,
    now: u64,
) -> bool {
    if runner && o.place && !o.trim && !o.caught {
        if let Some((_, last)) = samples.last() {
            let apart = (last.pos[0] - p.pos[0]).hypot(last.pos[1] - p.pos[1]);
            let blocked = last.flags
                & (F_DUCK | F_SWIM | F_CLIMB | F_FALL | F_JUMP | F_VEHICLE)
                != 0;
            if !blocked
                && gait::places_at_newest(
                    p.vel[0].hypot(p.vel[1]),
                    last.vel[0].hypot(last.vel[1]),
                    apart,
                )
            {
                o.place_pos = last.pos;
            }
        }
    }
    if !on_foot || o.place {
        rm.running_at = 0;
    } else if runner {
        rm.running_at = now;
    }
    let mut may_stop = false;
    if on_foot {
        if let Some((newest_t, last)) = samples.last() {
            let last_sp = last.vel[0].hypot(last.vel[1]);
            let own = host.entity_speed(rm.ped);
            let mut peaks = gait::Peaks::default();
            for (t, sample) in samples.iter().rev() {
                let back = wire::tdiff(*newest_t, *t);
                if back > gait::K_BEFORE_MS {
                    break;
                }
                peaks.add(back, sample.vel[0].hypot(sample.vel[1]));
            }
            let mut slows = 0.0f32;
            for (t, sample) in samples.iter().rev() {
                let back = wire::tdiff(*newest_t, *t);
                if back < 100 {
                    continue;
                }
                if back < 400 {
                    slows = (sample.vel[0].hypot(sample.vel[1]) - last_sp) * 1000.0
                        / back as f32;
                }
                break;
            }
            let gait_now = last.flags & GAIT_MASK;
            let lets_go =
                gait::letting_go(gait_now, last_sp, slows, gait::slows_down(&peaks, last_sp));
            let hx = last.pos[0] - cur[0];
            let hy = last.pos[1] - cur[1];
            let left = if last_sp > K_BRAKE_PATH_MIN_MPS {
                (hx * last.vel[0] + hy * last.vel[1]) / last_sp
            } else {
                hx.hypot(hy)
            };
            let way = left + gait::brake_path(last_sp);
            may_stop = rm.brake_at == 0
                && rm.ps_at != 0
                && !lets_go
                && slows > K_BRAKE_SLOW_MPS2
                && gait::brake_now(own, way, false);
            if rm.brake_at == 0
                && rm.ps_at != 0
                && lets_go
                && gait::brake_now(own, way, gait_now == gait::STILL)
            {
                rm.brake_at = now;
                rm.brake_low = last_sp;
                rm.ps_stopping = false;
                let on = if last_sp > K_BRAKE_PATH_MIN_MPS {
                    gait::brake_path(last_sp) / last_sp
                } else {
                    0.0
                };
                let to = [
                    last.pos[0] + last.vel[0] * on,
                    last.pos[1] + last.vel[1] * on,
                    last.pos[2],
                ];
                host.blackbox(id, "brake", to, own);
                host.go_straight_cells(
                    rm.ped,
                    to[0],
                    to[1],
                    to[2],
                    gait::blend_for(own),
                    -1,
                    cfg.stop_slide,
                    K_BRAKE_GO_HEADING,
                );
            } else if rm.brake_at != 0
                && (gait::goes_on(last_sp, rm.brake_low, gait_now, slows)
                    || (own < K_BRAKE_RUN_MPS && last_sp < K_BRAKE_RUN_MPS)
                    || now.wrapping_sub(rm.brake_at) > K_BRAKE_KEEP_MS)
            {
                rm.ps_at = 0;
                rm.brake_at = 0;
            }
            if rm.brake_at != 0 {
                rm.brake_low = rm.brake_low.min(last_sp);
            }
        } else {
            rm.brake_at = 0;
        }
    } else {
        rm.brake_at = 0;
    }
    may_stop
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        speed: f32,
    }

    impl Host for Mock {
        fn entity_speed(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("speed {}", ped));
            self.speed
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
        fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
            self.calls.push(format!(
                "bb {} {} {:.2},{:.2},{:.2} {:.2}",
                id, tag, pos[0], pos[1], pos[2], value
            ));
        }
    }

    fn cfg() -> BrakeCfg {
        BrakeCfg { stop_slide: 0.3 }
    }

    fn remote() -> BrakeRemote {
        BrakeRemote {
            ped: 77,
            ps_at: 500,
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

    #[test]
    fn runner_place_takes_newest_pose_when_clean_and_close() {
        let p = pose([0.0, 0.0, 0.0], [3.0, 0.0, 0.0]);
        let samples = vec![(1000u32, pose([1.0, 2.0, 3.0], [3.0, 0.0, 0.0]))];
        let mut h = Mock::default();
        let mut rm = remote();
        let mut o = step();
        o.place = true;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(o.place_pos, [1.0, 2.0, 3.0]);
        assert_eq!(rm.running_at, 0);
        assert_eq!(h.calls, vec!["speed 77"]);

        let mut o = step();
        o.place = true;
        o.trim = true;
        let samples = vec![(1000u32, pose([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]))];
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(o.place_pos, [0.0; 3]);

        let mut o = step();
        o.place = true;
        o.caught = true;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(o.place_pos, [0.0; 3]);
    }

    #[test]
    fn runner_place_skips_flags_far_apart_and_slow_speeds() {
        let p = pose([0.0, 0.0, 0.0], [3.0, 0.0, 0.0]);
        for flags in [F_DUCK, F_SWIM, F_CLIMB, F_FALL, F_JUMP, F_VEHICLE] {
            let mut sp = pose([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]);
            sp.flags = flags;
            let samples = vec![(1000u32, sp)];
            let mut h = Mock::default();
            let mut rm = remote();
            let mut o = step();
            o.place = true;
            foot_brake(
                &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
            );
            assert_eq!(o.place_pos, [0.0; 3], "flags {}", flags);
        }

        let samples = vec![(1000u32, pose([3.5, 0.0, 0.0], [3.0, 0.0, 0.0]))];
        let mut h = Mock::default();
        let mut rm = remote();
        let mut o = step();
        o.place = true;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(o.place_pos, [0.0; 3]);

        let samples = vec![(1000u32, pose([1.0, 0.0, 0.0], [2.4, 0.0, 0.0]))];
        let mut o = step();
        o.place = true;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(o.place_pos, [0.0; 3]);

        let mut o = step();
        o.place = true;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 2000,
        );
        assert_eq!(o.place_pos, [0.0; 3]);

        assert!(!h.calls.iter().any(|c| c.starts_with("bb")));
    }

    #[test]
    fn running_at_latches_only_for_on_foot_runner_without_place() {
        let p = pose([0.0, 0.0, 0.0], [3.0, 0.0, 0.0]);
        let samples = vec![(1000u32, pose([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]))];
        let mut h = Mock::default();
        let mut rm = remote();
        let mut o = step();
        o.place = true;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(rm.running_at, 0);

        let mut rm = remote();
        rm.running_at = 123;
        let mut o = step();
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, false, true, 2000,
        );
        assert_eq!(rm.running_at, 0);

        let mut rm = remote();
        let mut o = step();
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, true, 2000,
        );
        assert_eq!(rm.running_at, 2000);

        let mut rm = remote();
        rm.running_at = 123;
        let mut o = step();
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 2000,
        );
        assert_eq!(rm.running_at, 123);
    }

    #[test]
    fn brake_starts_with_still_short_stop_and_goes_straight() {
        let p = pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let mut sp = pose([5.0, 6.0, 7.0], [0.2, 0.0, 0.0]);
        sp.flags = gait::STILL;
        let samples = vec![(1000u32, sp)];
        let mut h = Mock {
            speed: 2.0,
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_stopping = true;
        let mut o = step();
        let may_stop = foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 2000,
        );
        assert!(!may_stop);
        assert_eq!(rm.brake_at, 2000);
        assert_eq!(rm.brake_low, 0.2);
        assert!(!rm.ps_stopping);
        assert_eq!(rm.ps_at, 500);
        assert_eq!(
            h.calls,
            vec![
                "speed 77",
                "bb 9 brake 5.00,6.00,7.00 2.00",
                "go_straight 77 5.0,6.0,7.0 1.100 -1 0.30 40000.0"
            ]
        );

        let mut sp = pose([5.0, 6.0, 7.0], [0.4, 0.0, 0.0]);
        sp.flags = gait::STILL;
        let samples = vec![(1000u32, sp)];
        let mut h = Mock {
            speed: 1.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut o = step();
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 2000,
        );
        assert_eq!(rm.brake_at, 0);
        assert_eq!(h.calls, vec!["speed 77"]);
    }

    #[test]
    fn brake_start_needs_ps_at_and_strong_enough_own_speed() {
        let p = pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let mut sp = pose([5.0, 6.0, 7.0], [0.2, 0.0, 0.0]);
        sp.flags = gait::STILL;
        let samples = vec![(1000u32, sp)];

        let mut h = Mock {
            speed: 0.5,
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_stopping = true;
        let mut o = step();
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 2000,
        );
        assert_eq!(rm.brake_at, 0);
        assert_eq!(rm.brake_low, 0.0);
        assert!(rm.ps_stopping);
        assert_eq!(h.calls, vec!["speed 77"]);

        let mut h = Mock {
            speed: 2.0,
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_at = 0;
        rm.ps_stopping = true;
        let mut o = step();
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 2000,
        );
        assert_eq!(rm.brake_at, 0);
        assert!(rm.ps_stopping);
        assert_eq!(h.calls, vec!["speed 77"]);
    }

    #[test]
    fn brake_holds_updates_low_and_clears_on_goes_on() {
        let p = pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let mut sp = pose([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        sp.flags = gait::RUN;
        let samples = vec![(1000u32, sp)];

        let mut h = Mock {
            speed: 2.0,
            ..Default::default()
        };
        let mut rm = remote();
        rm.brake_at = 1000;
        rm.brake_low = 1.5;
        let mut o = step();
        let may_stop = foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 1500,
        );
        assert!(!may_stop);
        assert_eq!(rm.brake_at, 1000);
        assert_eq!(rm.brake_low, 1.0);
        assert_eq!(rm.ps_at, 500);
        assert_eq!(h.calls, vec!["speed 77"]);

        let mut rm = remote();
        rm.brake_at = 1000;
        rm.brake_low = 0.1;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 1500,
        );
        assert_eq!(rm.brake_at, 0);
        assert_eq!(rm.ps_at, 0);
        assert_eq!(rm.brake_low, 0.1);

        let mut rm = remote();
        rm.brake_at = 1000;
        rm.brake_low = 0.5;
        rm.ps_at = 0;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 3500,
        );
        assert_eq!(rm.brake_at, 1000);
        assert_eq!(rm.ps_at, 0);

        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 3501,
        );
        assert_eq!(rm.brake_at, 0);
        assert_eq!(rm.ps_at, 0);

        let mut sp_still = pose([1.0, 0.0, 0.0], [0.2, 0.0, 0.0]);
        sp_still.flags = gait::STILL;
        let samples = vec![(1000u32, sp_still)];
        let mut h = Mock {
            speed: 0.2,
            ..Default::default()
        };
        let mut rm = remote();
        rm.brake_at = 1000;
        rm.brake_low = 0.5;
        foot_brake(
            &mut h, 9, &mut rm, &cfg(), &mut o, &p, [0.0; 3], &samples, true, false, 1500,
        );
        assert_eq!(rm.brake_at, 0);
        assert_eq!(rm.ps_at, 0);
    }

    #[test]
    fn brake_clears_when_off_foot_or_no_samples_and_skips_empty_start() {
        let p = pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let mut h = Mock {
            speed: 2.0,
            ..Default::default()
        };
        let mut o = step();
        let mut rm = remote();
        rm.brake_at = 1000;
        foot_brake(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut o,
            &p,
            [0.0; 3],
            &[],
            true,
            false,
            1500,
        );
        assert_eq!(rm.brake_at, 0);
        assert!(h.calls.is_empty());

        rm.brake_at = 1000;
        foot_brake(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut o,
            &p,
            [0.0; 3],
            &[],
            false,
            false,
            1500,
        );
        assert_eq!(rm.brake_at, 0);
        assert!(h.calls.is_empty());

        let mut sp = pose([5.0, 6.0, 7.0], [0.2, 0.0, 0.0]);
        sp.flags = gait::STILL;
        let samples = vec![(1000u32, sp)];
        let mut rm = remote();
        foot_brake(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut o,
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            2000,
        );
        assert_eq!(rm.brake_at, 2000);
    }

    #[test]
    fn may_stop_true_on_short_way_fast_own_without_letting_go() {
        let p = pose([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        let mut newest = pose([0.1, 0.0, 0.0], [3.8, 0.0, 0.0]);
        newest.flags = gait::RUN;
        let mut prev = pose([0.1, 0.0, 0.0], [4.5, 0.0, 0.0]);
        prev.flags = gait::RUN;
        let samples = vec![(800u32, prev), (1000u32, newest)];
        let mut h = Mock {
            speed: 4.0,
            ..Default::default()
        };
        let mut rm = remote();
        let mut o = step();
        let may_stop = foot_brake(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut o,
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            2000,
        );
        assert!(may_stop);
        assert_eq!(rm.brake_at, 0);
        assert_eq!(h.calls, vec!["speed 77"]);

        let mut rm = remote();
        rm.brake_at = 500;
        let may_stop = foot_brake(
            &mut h,
            9,
            &mut rm,
            &cfg(),
            &mut o,
            &p,
            [0.0; 3],
            &samples,
            true,
            false,
            2000,
        );
        assert!(!may_stop);
    }
}
