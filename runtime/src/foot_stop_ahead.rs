use crate::gait;
use crate::wire::Pose;

pub const K_STOP_MS: i32 = 600;
pub const K_STOP_WINDOW_MS: u64 = 2500;
pub const K_STOP_SPEED_MPS: f32 = 1.0;
pub const K_STOP_STILL_MPS: f32 = 0.3;
pub const K_STOP_DRAWN_MPS: f32 = 0.5;
pub const K_STOP_NEAR_M: f32 = 1.5;
pub const K_STOP_RUN_MS: u64 = 350;
pub const K_STOP_DIR_MIN_M: f32 = 0.01;
pub const K_STOP_HOLD_M: f32 = 0.25;
pub const K_STOP_HEADING: f32 = 40000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StopCfg {
    pub stop_ahead: bool,
    pub teleport_m: f32,
    pub stop_slide: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StopRemote {
    pub name: String,
    pub ped: u64,
    pub running_at: u64,
    pub ps_at: u64,
    pub ps_stopping: bool,
    pub stop_at: u64,
    pub ps_mbr: f32,
    pub ps_target: [f32; 2],
    pub ps_dir: [f32; 2],
}

pub trait Host {
    fn entity_speed(&mut self, ped: u64) -> f32;
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32);
    fn task_stand_still(&mut self, ped: u64, ms: i32);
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
}

pub fn stop_ahead<H: Host>(
    host: &mut H,
    cfg: &StopCfg,
    id: u16,
    rm: &mut StopRemote,
    last: Option<&Pose>,
    cur: [f32; 2],
    sp_now: f32,
    now: u64,
    aim_holds: bool,
    brakes: bool,
) -> bool {
    let mut stopping = false;
    if !cfg.stop_ahead || aim_holds || brakes {
        return false;
    }
    let Some(last) = last else {
        return false;
    };
    let last_sp = last.vel[0].hypot(last.vel[1]);
    let dx = last.pos[0] - cur[0];
    let dy = last.pos[1] - cur[1];
    let d = dx.hypot(dy);
    let still_going = rm.ps_at != 0 && host.entity_speed(rm.ped) > K_STOP_SPEED_MPS;
    if last_sp < K_STOP_STILL_MPS
        && (sp_now > K_STOP_DRAWN_MPS || rm.ps_stopping || still_going)
        && d < cfg.teleport_m
    {
        if !rm.ps_stopping {
            rm.ps_stopping = true;
            rm.stop_at = now;
            host.blackbox(id, "stop-ahead", last.pos, d);
            let own = host.entity_speed(rm.ped);
            let stop_mbr = if rm.running_at != 0
                && now.wrapping_sub(rm.running_at) < K_STOP_RUN_MS
                && d < K_STOP_NEAR_M
            {
                0.0
            } else {
                gait::blend_for(own).max(0.5)
            };
            if stop_mbr == 0.0 {
                host.task_stand_still(rm.ped, K_STOP_MS);
            } else {
                host.go_straight_cells(
                    rm.ped,
                    last.pos[0],
                    last.pos[1],
                    last.pos[2],
                    stop_mbr,
                    -1,
                    cfg.stop_slide,
                    K_STOP_HEADING,
                );
            }
            rm.ps_at = now;
            rm.ps_mbr = stop_mbr;
            rm.ps_target[0] = last.pos[0];
            rm.ps_target[1] = last.pos[1];
            if d > K_STOP_DIR_MIN_M {
                rm.ps_dir[0] = dx / d;
                rm.ps_dir[1] = dy / d;
            }
        }
        stopping = d > K_STOP_HOLD_M && now.wrapping_sub(rm.stop_at) < K_STOP_WINDOW_MS;
    } else if last_sp >= K_STOP_STILL_MPS {
        rm.ps_stopping = false;
    }
    stopping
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
        fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32) {
            self.calls.push(format!(
                "bb {} {} {:.2},{:.2},{:.2} {:.2}",
                id, tag, pos[0], pos[1], pos[2], value
            ));
        }
        fn task_stand_still(&mut self, ped: u64, ms: i32) {
            self.calls.push(format!("stand_still {} {}", ped, ms));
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
                "go_straight {} {:.2},{:.2},{:.2} {:.3} {} {:.2} {:.1}",
                ped, x, y, z, speed, timeout_ms, slide, heading
            ));
        }
    }

    fn cfg() -> StopCfg {
        StopCfg {
            stop_ahead: true,
            teleport_m: 8.0,
            stop_slide: 0.3,
        }
    }

    fn pose(pos: [f32; 3], vel: [f32; 3]) -> Pose {
        Pose {
            pos,
            vel,
            ..Default::default()
        }
    }

    fn remote() -> StopRemote {
        StopRemote {
            name: "ann".into(),
            ped: 77,
            ..Default::default()
        }
    }

    #[test]
    fn outer_gates_and_missing_last_skip_all_host_calls() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_stopping = true;
        let last = pose([10.0, 20.0, 5.0], [0.0, 0.0, 0.0]);

        let mut c = cfg();
        c.stop_ahead = false;
        assert!(!stop_ahead(&mut h, &c, 9, &mut rm, Some(&last), [0.0, 0.0], 1.0, 5000, false, false));
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), [0.0, 0.0], 1.0, 5000, true, false) == false);
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), [0.0, 0.0], 1.0, 5000, false, true));
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, None, [0.0, 0.0], 1.0, 5000, false, false));
        assert!(h.calls.is_empty());
        assert!(rm.ps_stopping);
    }

    #[test]
    fn still_going_reads_speed_only_when_ps_at_and_gates_start() {
        let mut h = Mock {
            speed: 1.01,
            ..Default::default()
        };
        let mut rm = remote();
        let last = pose([10.0, 20.0, 5.0], [0.0, 0.0, 0.0]);
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), [0.0, 0.0], 0.0, 5000, false, false));
        assert!(h.calls.is_empty());

        rm.ps_at = 100;
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), [9.0, 20.0], 0.0, 5000, false, false));
        assert_eq!(
            h.calls,
            vec![
                "speed 77",
                "bb 9 stop-ahead 10.00,20.00,5.00 1.00",
                "speed 77",
                "go_straight 77 10.00,20.00,5.00 0.532 -1 0.30 40000.0"
            ]
        );
        assert!(rm.ps_stopping);

        let mut h = Mock::default();
        h.speed = 1.0;
        let mut rm = remote();
        rm.ps_at = 100;
        let mut rm2 = remote();
        rm2.ps_at = 100;
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm2, Some(&last), [9.0, 20.0], 0.0, 5000, false, false));
        assert_eq!(h.calls, vec!["speed 77"]);
        let _ = rm;
    }

    #[test]
    fn stop_start_uses_stand_still_when_near_after_running() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.running_at = 4000;
        let last = pose([10.0, 20.0, 5.0], [0.0, 0.0, 0.0]);
        let cur = [9.0, 20.0];
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 4349, false, false));
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stop-ahead 10.00,20.00,5.00 1.00",
                "speed 77",
                "stand_still 77 600"
            ]
        );
        assert!(rm.ps_stopping);
        assert_eq!(rm.ps_at, 4349);
        assert_eq!(rm.stop_at, 4349);
        assert_eq!(rm.ps_mbr, 0.0);
        assert_eq!(rm.ps_target, [10.0, 20.0]);
        assert_eq!(rm.ps_dir, [1.0, 0.0]);

        h.calls.clear();
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 4350, false, false));
        assert_eq!(h.calls, vec!["speed 77"]);
        assert_eq!(rm.ps_at, 4349);

        let mut h = Mock::default();
        h.speed = 1.9;
        let mut rm = remote();
        rm.running_at = 4000;
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 4350, false, false));
        assert_eq!(rm.ps_mbr, 1.0);
        assert!(h.calls.contains(&"go_straight 77 10.00,20.00,5.00 1.000 -1 0.30 40000.0".to_string()));
    }

    #[test]
    fn stop_mbr_boundaries_choose_go_straight_with_clamped_blend() {
        let last = pose([10.0, 20.0, 5.0], [0.0, 0.0, 0.0]);

        let mut h = Mock {
            speed: 2.5,
            ..Default::default()
        };
        let mut rm = remote();
        let cur = [9.0, 20.0];
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 1000, false, false));
        assert_eq!(
            h.calls,
            vec![
                "bb 9 stop-ahead 10.00,20.00,5.00 1.00",
                "speed 77",
                "go_straight 77 10.00,20.00,5.00 1.475 -1 0.30 40000.0"
            ]
        );
        assert!((rm.ps_mbr - 1.475).abs() < 1e-6);

        let mut h = Mock {
            speed: 0.2,
            ..Default::default()
        };
        let mut rm = remote();
        stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 1000, false, false);
        assert_eq!(rm.ps_mbr, 0.5);
        assert!(h.calls[2].contains(" 0.500 -1 "));

        let mut h = Mock {
            speed: 2.5,
            ..Default::default()
        };
        let mut rm = remote();
        rm.running_at = 1000;
        stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 1350, false, false);
        assert!((rm.ps_mbr - 1.475).abs() < 1e-6);

        let mut h = Mock {
            speed: 2.5,
            ..Default::default()
        };
        let mut rm = remote();
        rm.running_at = 1000;
        stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 1200, false, false);
        assert_eq!(rm.ps_mbr, 0.0);
        assert!(h.calls.contains(&"stand_still 77 600".to_string()));
    }

    #[test]
    fn distance_gate_direction_floor_and_holding_window() {
        let last = pose([10.0, 20.0, 5.0], [0.0, 0.0, 0.0]);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_dir = [0.0, 1.0];
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), [10.0 - 8.0, 20.0], 1.0, 1000, false, false));
        assert!(h.calls.is_empty());
        assert!(!rm.ps_stopping);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_dir = [0.0, 1.0];
        stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), [10.0 - 7.99, 20.0], 1.0, 1000, false, false);
        assert!(rm.ps_stopping);
        assert_eq!(rm.ps_dir, [1.0, 0.0]);
        assert_eq!(rm.ps_target, [10.0, 20.0]);

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_dir = [0.0, 1.0];
        let cur = [10.0 - 0.005, 20.0];
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 1000, false, false));
        assert_eq!(rm.ps_dir, [0.0, 1.0]);
        assert_eq!(rm.ps_stopping, true);

        let mut h = Mock::default();
        let mut rm = remote();
        let cur = [10.0 - 0.25, 20.0];
        let cur2 = [10.0 - 0.26, 20.0];
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur, 1.0, 1000, false, false));
        let mut h = Mock::default();
        let mut rm = remote();
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur2, 1.0, 1000, false, false));
        assert!(stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur2, 1.0, 3499, false, false));
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&last), cur2, 1.0, 3500, false, false));
        assert!(rm.ps_stopping);
        assert_eq!(rm.ps_at, 1000);
    }

    #[test]
    fn last_speed_resets_stopping_only_at_or_above_threshold() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_stopping = true;
        let slow = pose([10.0, 20.0, 5.0], [0.2, 0.2, 0.0]);
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&slow), [0.0, 0.0], 0.0, 1000, false, false));
        assert!(rm.ps_stopping);

        rm.ps_stopping = true;
        let edge = pose([10.0, 20.0, 5.0], [0.3, 0.0, 0.0]);
        assert!(!stop_ahead(&mut h, &cfg(), 9, &mut rm, Some(&edge), [0.0, 0.0], 0.0, 1000, false, false));
        assert!(!rm.ps_stopping);
    }
}
