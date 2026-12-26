use crate::animsync::K_MIRROR_ID;
use crate::diag_log::MoveDiag;
use crate::jitter;
use crate::remote_timing::{self, TimingConfig, TimingRemote};
use crate::wire;

pub const K_REPORT_EVERY_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FootReportCfg {
    pub observe: bool,
    pub ahead_ms: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FootReportRemote {
    pub name: String,
    pub kind: u8,
    pub ped: u64,
    pub last_report: u64,
    pub last_err: f32,
    pub diag_move: MoveDiag,
}

pub trait Host: remote_timing::Host {
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn player_ped(&mut self) -> u64;
    fn is_entity_visible(&mut self, entity: u64) -> bool;
    fn set_entity_visible(&mut self, entity: u64, visible: bool);
    fn set_entity_alpha(&mut self, entity: u64, alpha: i32, skin: bool);
    fn mirror_measure(&mut self, id: u16, pose: &wire::Pose, err: f32, now: u64);
    fn log(&mut self, line: String);
}

pub fn foot_report<H: Host>(
    host: &mut H,
    cfg: &FootReportCfg,
    tcfg: &TimingConfig,
    params: &jitter::Params,
    id: u16,
    rm: &mut FootReportRemote,
    p: &mut wire::Pose,
    timing: &TimingRemote,
    now: u64,
) {
    let cur = host.entity_coords(rm.ped);
    if now.wrapping_sub(rm.last_report) >= K_REPORT_EVERY_MS {
        rm.last_report = now;
        let mine_ped = host.player_ped();
        let mine = host.entity_coords(mine_ped);
        let mx = cur[0] - mine[0];
        let my = cur[1] - mine[1];
        let mz = cur[2] - mine[2];
        let vis = host.is_entity_visible(rm.ped);
        host.log(format!(
            "player {} ({}): ped at {:.1} {:.1} {:.1}, {:.1} m from us (dz {:.1}), pose {:.1} {:.1} {:.1}, visible {}",
            id,
            rm.name,
            cur[0],
            cur[1],
            cur[2],
            (mx * mx + my * my + mz * mz).sqrt(),
            mz,
            p.pos[0],
            p.pos[1],
            p.pos[2],
            vis as i32
        ));
        if !vis {
            host.set_entity_visible(rm.ped, true);
            host.set_entity_alpha(rm.ped, 255, false);
        }
    }
    let dx = p.pos[0] - cur[0];
    let dy = p.pos[1] - cur[1];
    let dz = p.pos[2] - cur[2];
    let err = (dx * dx + dy * dy + dz * dz).sqrt();
    let speed = (p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1]).sqrt();
    if id == K_MIRROR_ID || (cfg.observe && rm.kind == wire::ENTITY_PLAYER) {
        host.mirror_measure(id, p, err, now);
    }
    rm.last_err = err;
    if speed > 0.5 {
        rm.diag_move.n += 1;
        rm.diag_move.behind_sum += ((dx * p.vel[0] + dy * p.vel[1]) / speed) as f64;
        rm.diag_move.beside_sum += ((dx * p.vel[1] - dy * p.vel[0]).abs() / speed) as f64;
    }
    if cfg.ahead_ms > 0 && speed > 1.0 {
        let mut ahead = cfg.ahead_ms as u32;
        ahead = remote_timing::ahead_room(host, tcfg, params, timing, now, ahead);
        let rt = remote_timing::render_time(host, tcfg, params, timing, now);
        if let Some(pf) = remote_timing::pose_at(tcfg, timing, rt.wrapping_add(ahead)) {
            let hx = pf.pos[0] - p.pos[0];
            let hy = pf.pos[1] - p.pos[1];
            if hx.hypot(hy) < 8.0 {
                p.pos[0] = pf.pos[0];
                p.pos[1] = pf.pos[1];
                p.vel[0] = pf.vel[0];
                p.vel[1] = pf.vel[1];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        coords: std::collections::BTreeMap<u64, [f32; 3]>,
        player_ped: u64,
        visible: bool,
        shared: u32,
        speed: f32,
        measures: Vec<(u16, f32)>,
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.calls.push("shared_now".into());
            self.shared
        }
        fn entity_speed(&mut self, _net: u16) -> f32 {
            self.speed
        }
    }

    impl Host for Mock {
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls.push(format!("coords {}", entity));
            *self.coords.get(&entity).unwrap_or(&[0.0; 3])
        }
        fn player_ped(&mut self) -> u64 {
            self.calls.push("player_ped".into());
            self.player_ped
        }
        fn is_entity_visible(&mut self, entity: u64) -> bool {
            self.calls.push(format!("visible {}", entity));
            self.visible
        }
        fn set_entity_visible(&mut self, entity: u64, visible: bool) {
            self.calls.push(format!("set_visible {} {}", entity, visible));
        }
        fn set_entity_alpha(&mut self, entity: u64, alpha: i32, skin: bool) {
            self.calls.push(format!("set_alpha {} {} {}", entity, alpha, skin));
        }
        fn mirror_measure(&mut self, id: u16, pose: &wire::Pose, err: f32, now: u64) {
            self.calls.push(format!("measure {} {:.2} {}", id, err, now));
            self.measures.push((id, err));
            let _ = pose;
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn base_remote() -> FootReportRemote {
        FootReportRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ped: 77,
            ..Default::default()
        }
    }

    fn quiet_tcfg() -> TimingConfig {
        TimingConfig {
            adaptive_delay: false,
            delay_ms: 0,
            ahead_cap: false,
            ..Default::default()
        }
    }

    fn timing_with_sample(sample: (u32, wire::Pose)) -> TimingRemote {
        let mut t = TimingRemote::default();
        t.samples = VecDeque::from(vec![sample]);
        t
    }

    #[test]
    fn report_interval_logs_position_and_restores_hidden_ped() {
        let mut h = Mock {
            player_ped: 5,
            visible: false,
            shared: 0,
            ..Default::default()
        };
        h.coords.insert(77, [1.0, 2.0, 3.0]);
        h.coords.insert(5, [4.0, 6.0, 3.0]);
        let mut rm = base_remote();
        let mut p = wire::Pose::default();
        p.pos = [1.5, 2.25, 4.0];
        let timing = TimingRemote::default();
        let cfg = FootReportCfg::default();
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();

        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 4999);
        assert!(h.logs.is_empty());
        assert_eq!(rm.last_report, 0);

        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 5000);
        assert_eq!(rm.last_report, 5000);
        assert_eq!(
            h.logs,
            vec!["player 9 (ann): ped at 1.0 2.0 3.0, 5.0 m from us (dz 0.0), pose 1.5 2.2 4.0, visible 0"]
        );
        assert!(h.calls.contains(&"set_visible 77 true".to_string()));
        assert!(h.calls.contains(&"set_alpha 77 255 false".to_string()));
        assert_eq!(
            h.calls
                .iter()
                .filter(|c| c.starts_with("set_"))
                .cloned()
                .collect::<Vec<_>>(),
            vec!["set_visible 77 true", "set_alpha 77 255 false"]
        );

        h.calls.clear();
        h.logs.clear();
        h.visible = true;
        p.pos = [4.0, 6.0, 3.0];
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 9999);
        assert!(h.logs.is_empty());
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 10000);
        assert_eq!(h.logs.len(), 1);
        assert!(h.logs[0].ends_with("visible 1"));
        assert!(!h.calls.iter().any(|c| c.starts_with("set_")));
    }

    #[test]
    fn error_stats_track_error_behind_and_beside_only_when_moving() {
        let mut h = Mock::default();
        h.coords.insert(77, [0.0, 0.0, 0.0]);
        let mut rm = base_remote();
        rm.last_report = 9000;
        let mut p = wire::Pose::default();
        p.pos = [3.0, 4.0, 0.0];
        p.vel = [3.0, 4.0, 0.0];
        let timing = TimingRemote::default();
        let cfg = FootReportCfg::default();
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        foot_report(&mut h, &cfg, &tcfg, &params, 2, &mut rm, &mut p, &timing, 100);
        assert_eq!(rm.last_err, 5.0);
        assert_eq!(rm.diag_move.n, 1);
        assert!((rm.diag_move.behind_sum - 5.0).abs() < 1e-5);
        assert!(rm.diag_move.beside_sum.abs() < 1e-5);

        p.vel = [0.0, 4.0, 0.0];
        rm.last_report = 9000;
        foot_report(&mut h, &cfg, &tcfg, &params, 2, &mut rm, &mut p, &timing, 200);
        assert_eq!(rm.diag_move.n, 2);
        assert!((rm.diag_move.behind_sum - (5.0 + 4.0)).abs() < 1e-5);
        assert!((rm.diag_move.beside_sum - 3.0).abs() < 1e-5);

        p.vel = [0.0, 0.4, 0.0];
        rm.last_report = 9000;
        foot_report(&mut h, &cfg, &tcfg, &params, 2, &mut rm, &mut p, &timing, 300);
        assert_eq!(rm.diag_move.n, 2);
    }

    #[test]
    fn mirror_measure_fires_for_mirror_or_observed_players_only() {
        let mut h = Mock::default();
        h.coords.insert(77, [0.0; 3]);
        let mut p = wire::Pose::default();
        let timing = TimingRemote::default();
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        let cfg = FootReportCfg::default();

        let mut rm = base_remote();
        rm.last_report = 9000;
        foot_report(&mut h, &cfg, &tcfg, &params, K_MIRROR_ID, &mut rm, &mut p, &timing, 10);
        assert_eq!(h.measures, vec![(K_MIRROR_ID, 0.0)]);

        let mut rm = base_remote();
        rm.last_report = 9000;
        rm.kind = wire::ENTITY_PED;
        let cfg_obs = FootReportCfg {
            observe: true,
            ..Default::default()
        };
        foot_report(&mut h, &cfg_obs, &tcfg, &params, 9, &mut rm, &mut p, &timing, 20);
        assert_eq!(h.measures.len(), 1);

        rm.last_report = 9000;
        rm.kind = wire::ENTITY_PLAYER;
        foot_report(&mut h, &cfg_obs, &tcfg, &params, 9, &mut rm, &mut p, &timing, 30);
        assert_eq!(h.measures.len(), 2);

        let mut rm = base_remote();
        rm.last_report = 9000;
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 40);
        assert_eq!(h.measures.len(), 2);
    }

    #[test]
    fn ahead_uses_capped_room_and_applies_near_pose() {
        let mut sample_pose = wire::Pose::default();
        sample_pose.pos = [0.0, 0.0, 0.0];
        sample_pose.vel = [4.0, 0.0, 0.0];
        let timing = timing_with_sample((1000, sample_pose));
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        let cfg = FootReportCfg {
            observe: false,
            ahead_ms: 50,
        };

        let mut h = Mock::default();
        h.coords.insert(77, [0.0; 3]);
        h.shared = 1000;
        let mut rm = base_remote();
        rm.last_report = 9000;
        let mut p = wire::Pose::default();
        p.vel = [2.0, 0.0, 0.0];
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 999);
        let expected = remote_timing::pose_at(&tcfg, &timing, 1050).unwrap();
        assert_eq!(h.shared, 1000);
        assert_eq!(p.pos, expected.pos);
        assert_eq!(p.vel, expected.vel);
        assert!(p.pos[0] > 0.0);
        assert!(h.calls.iter().any(|c| c == "shared_now"));
    }

    #[test]
    fn ahead_skips_slow_stationary_and_far_poses() {
        let mut sample_pose = wire::Pose::default();
        sample_pose.pos = [0.0, 0.0, 0.0];
        let timing = timing_with_sample((1000, sample_pose));
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        let cfg = FootReportCfg {
            observe: false,
            ahead_ms: 50,
        };
        let mut h = Mock::default();
        h.coords.insert(77, [0.0; 3]);
        h.shared = 1000;
        let mut rm = base_remote();
        rm.last_report = 9000;
        let mut p = wire::Pose::default();
        p.pos = [10.0, 0.0, 0.0];
        p.vel = [1.0, 0.0, 0.0];
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 999);
        assert!(h.calls.iter().all(|c| c != "shared_now"));
        assert_eq!(p.pos, [10.0, 0.0, 0.0]);

        p.vel = [0.9, 0.0, 0.0];
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 999);
        assert!(h.calls.iter().all(|c| c != "shared_now"));

        let mut rm = base_remote();
        rm.last_report = 9000;
        let mut p2 = wire::Pose::default();
        p2.pos = [20.0, 0.0, 0.0];
        p2.vel = [5.0, 0.0, 0.0];
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p2, &timing, 999);
        assert!(h.calls.iter().any(|c| c == "shared_now"));
        assert_eq!(p2.pos, [20.0, 0.0, 0.0]);
        assert_eq!(p2.vel, [5.0, 0.0, 0.0]);
    }

    #[test]
    fn ahead_cap_limits_lookahead_to_newest_pose_room() {
        let mut sample_pose = wire::Pose::default();
        sample_pose.pos = [0.0, 0.0, 0.0];
        sample_pose.vel = [4.0, 0.0, 0.0];
        let timing = timing_with_sample((1010, sample_pose));
        let tcfg = TimingConfig {
            adaptive_delay: false,
            delay_ms: 0,
            ahead_cap: true,
            ..Default::default()
        };
        let params = jitter::Params::default();
        let cfg = FootReportCfg {
            observe: false,
            ahead_ms: 100,
        };
        let mut h = Mock::default();
        h.coords.insert(77, [0.0; 3]);
        h.shared = 1000;
        let mut rm = base_remote();
        rm.last_report = 9000;
        let mut p = wire::Pose::default();
        p.vel = [2.0, 0.0, 0.0];
        foot_report(&mut h, &cfg, &tcfg, &params, 9, &mut rm, &mut p, &timing, 999);
        let expected = remote_timing::pose_at(&tcfg, &timing, 1010).unwrap();
        assert_eq!(p.pos, expected.pos);
        assert_eq!(p.vel, expected.vel);
    }
}
