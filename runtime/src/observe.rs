use crate::client_settings::Settings;
use crate::remote_state::{gait_matrix, MirrorStats};
use crate::stage2_autotest::K_MIRROR_ID;
use crate::wire::ENTITY_PLAYER;

pub const K_OBSERVE_NEAR_M: f32 = 40.0;
pub const K_OBSERVE_MOVE_MS: u64 = 3000;
pub const K_OBSERVE_SIDE_M: f32 = 6.0;
pub const K_OBSERVE_SUMMARY_MS: u64 = 30000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObserveRemote {
    pub id: u16,
    pub name: String,
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observe {
    pub last_move: u64,
    pub last_sum: u64,
}

impl Default for Observe {
    fn default() -> Self {
        Observe {
            last_move: 0,
            last_sum: 0,
        }
    }
}

impl Observe {
    pub fn new() -> Observe {
        Observe::default()
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn entity_coords(&mut self, ent: u64) -> [f32; 3];
    fn set_entity_coords(
        &mut self,
        ent: u64,
        at: [f32; 3],
        x_axis: bool,
        y_axis: bool,
        z_axis: bool,
        clear_area: bool,
        heading: f32,
    );
    fn remotes(&mut self) -> Vec<ObserveRemote>;
    fn total_stats(&mut self) -> MirrorStats;
    fn jump_summary(&mut self) -> String;
}

pub fn observe_step<H: Host>(
    host: &mut H,
    ob: &mut Observe,
    cfg: &Settings,
    me: u64,
    now: u64,
) {
    let remotes = host.remotes();
    for rm in remotes {
        if rm.id == K_MIRROR_ID || rm.kind != ENTITY_PLAYER || !rm.spawned {
            continue;
        }
        let them = host.entity_coords(rm.ped);
        let mine = host.entity_coords(me);
        let dx = them[0] - mine[0];
        let dy = them[1] - mine[1];
        if cfg.observe_move
            && dx * dx + dy * dy > K_OBSERVE_NEAR_M * K_OBSERVE_NEAR_M
            && now.wrapping_sub(ob.last_move) > K_OBSERVE_MOVE_MS
        {
            host.set_entity_coords(
                me,
                [
                    them[0] + K_OBSERVE_SIDE_M,
                    them[1] + K_OBSERVE_SIDE_M,
                    them[2],
                ],
                false,
                false,
                false,
                true,
                -1.0,
            );
            host.log(format!(
                "observe: moved beside player {} ({}) at {:.1} {:.1} {:.1}",
                rm.id, rm.name, them[0], them[1], them[2]
            ));
            ob.last_move = now;
        }
        break;
    }
    if now.wrapping_sub(ob.last_sum) >= K_OBSERVE_SUMMARY_MS {
        ob.last_sum = now;
        let m = host.total_stats();
        if m.n != 0 {
            let speed_pct = if m.want_speed_sum > 0.0 {
                m.speed_sum * 100.0 / m.want_speed_sum
            } else {
                0.0
            };
            let gaits = gait_matrix(&m, None, true);
            let jumps = host.jump_summary();
            host.log(format!(
                "observe: summary | remote off avg {:.2} m, max {:.2} m, along the motion {:+.2} m, speed {:.0}%, gait matches {}% (by speed {}%), placed {} | gaits by speed (asked: still/walk/run/sprint) {} | shots seen {}, aim facing off {:.0} deg ({} frames) | jumps:{}",
                m.err_sum / m.n as f64,
                m.err_max,
                if m.lag_n != 0 {
                    m.lag_sum / m.lag_n as f64
                } else {
                    0.0
                },
                speed_pct,
                m.gait_match * 100 / m.n,
                m.gait_speed_match * 100 / m.n,
                m.placed,
                gaits,
                m.shots_in,
                if m.aim_n != 0 {
                    m.aim_err_sum / m.aim_n as f64
                } else {
                    0.0
                },
                m.aim_n,
                jumps
            ));
        }
        if m.car_n != 0 {
            let driver_pct = if m.car_driver_n != 0 {
                m.car_driver_in * 100 / m.car_driver_n
            } else {
                0
            };
            host.log(format!(
                "observe: remote car | {} frames, off its pose before placing avg {:.2} m, max {:.2} m, rose above it up to {:.2} m | driver in its seat {}% ({} frames)",
                m.car_n,
                m.car_err_sum / m.car_n as f64,
                m.car_err_max,
                m.car_rise_max,
                driver_pct,
                m.car_driver_n
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{ENTITY_PED, ENTITY_VEHICLE};

    struct Mock {
        logs: Vec<String>,
        remotes: Vec<ObserveRemote>,
        coords: Vec<(u64, [f32; 3])>,
        moves: Vec<(u64, [f32; 3], bool, bool, bool, bool, f32)>,
        stats: MirrorStats,
        jump_summary: String,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                remotes: Vec::new(),
                coords: Vec::new(),
                moves: Vec::new(),
                stats: MirrorStats::default(),
                jump_summary: String::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn entity_coords(&mut self, ent: u64) -> [f32; 3] {
            self.coords
                .iter()
                .find(|(id, _)| *id == ent)
                .map(|(_, p)| *p)
                .unwrap_or([0.0, 0.0, 0.0])
        }
        fn set_entity_coords(
            &mut self,
            ent: u64,
            at: [f32; 3],
            x_axis: bool,
            y_axis: bool,
            z_axis: bool,
            clear_area: bool,
            heading: f32,
        ) {
            self.moves
                .push((ent, at, x_axis, y_axis, z_axis, clear_area, heading));
        }
        fn remotes(&mut self) -> Vec<ObserveRemote> {
            self.remotes.clone()
        }
        fn total_stats(&mut self) -> MirrorStats {
            self.stats.clone()
        }
        fn jump_summary(&mut self) -> String {
            self.jump_summary.clone()
        }
    }

    fn remote(id: u16, name: &str, kind: u8, spawned: bool, ped: u64) -> ObserveRemote {
        ObserveRemote {
            id,
            name: name.to_string(),
            kind,
            spawned,
            ped,
        }
    }

    #[test]
    fn moves_beside_first_spawned_player_remote_and_skips_others() {
        let mut h = Mock::new();
        let mut ob = Observe::new();
        let cfg = Settings::default();
        h.remotes = vec![
            remote(K_MIRROR_ID, "mirror", ENTITY_PLAYER, true, 60),
            remote(2, "Car", ENTITY_VEHICLE, true, 61),
            remote(3, "Pete", ENTITY_PED, true, 62),
            remote(4, "Nula", ENTITY_PLAYER, false, 63),
            remote(7, "Ana", ENTITY_PLAYER, true, 99),
            remote(8, "Bob", ENTITY_PLAYER, true, 100),
        ];
        h.coords = vec![
            (50, [0.0, 0.0, 0.0]),
            (99, [100.0, 200.0, 30.0]),
            (100, [500.0, 500.0, 5.0]),
        ];
        observe_step(&mut h, &mut ob, &cfg, 50, 5000);
        assert_eq!(
            h.moves,
            vec![(50, [106.0, 206.0, 30.0], false, false, false, true, -1.0)]
        );
        assert_eq!(
            h.logs,
            vec!["observe: moved beside player 7 (Ana) at 100.0 200.0 30.0"]
        );
        assert_eq!(ob.last_move, 5000);

        h.moves.clear();
        h.logs.clear();
        observe_step(&mut h, &mut ob, &cfg, 50, 8000);
        assert!(h.moves.is_empty());
        assert!(h.logs.is_empty());
        assert_eq!(ob.last_move, 5000);

        observe_step(&mut h, &mut ob, &cfg, 50, 8001);
        assert_eq!(h.moves.len(), 1);
        assert_eq!(ob.last_move, 8001);
    }

    #[test]
    fn no_move_when_disabled_close_or_at_exact_40_m() {
        let mut h = Mock::new();
        let mut ob = Observe::new();
        let mut cfg = Settings::default();
        h.remotes = vec![remote(7, "Ana", ENTITY_PLAYER, true, 99)];
        h.coords = vec![(50, [100.0, 200.0, 3.0]), (99, [140.0, 200.0, 3.0])];
        observe_step(&mut h, &mut ob, &cfg, 50, 5000);
        assert!(h.moves.is_empty());
        assert_eq!(ob.last_move, 0);

        h.coords[0] = (50, [99.0, 200.0, 3.0]);
        observe_step(&mut h, &mut ob, &cfg, 50, 5001);
        assert_eq!(h.moves, vec![(50, [146.0, 206.0, 3.0], false, false, false, true, -1.0)]);
        assert_eq!(ob.last_move, 5001);

        h.moves.clear();
        ob.last_move = 0;
        cfg.observe_move = false;
        observe_step(&mut h, &mut ob, &cfg, 50, 5002);
        assert!(h.moves.is_empty());
        assert_eq!(ob.last_move, 0);
    }

    #[test]
    fn no_spawned_player_remote_leaves_position_alone() {
        let mut h = Mock::new();
        let mut ob = Observe::new();
        let cfg = Settings::default();
        h.remotes = vec![
            remote(K_MIRROR_ID, "mirror", ENTITY_PLAYER, true, 99),
            remote(4, "Nula", ENTITY_PLAYER, false, 99),
            remote(5, "Car", ENTITY_VEHICLE, true, 99),
        ];
        h.coords = vec![(50, [0.0; 3]), (99, [100.0, 100.0, 0.0])];
        observe_step(&mut h, &mut ob, &cfg, 50, 1);
        assert!(h.moves.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn summary_logs_every_30_s_with_gaits_speed_and_jumps() {
        let mut h = Mock::new();
        let mut ob = Observe::new();
        let cfg = Settings::default();
        h.stats.n = 20;
        h.stats.err_sum = 4.0;
        h.stats.err_max = 0.75;
        h.stats.lag_n = 10;
        h.stats.lag_sum = 2.5;
        h.stats.want_speed_sum = 100.0;
        h.stats.speed_sum = 80.0;
        h.stats.gait_match = 18;
        h.stats.gait_speed_match = 9;
        h.stats.placed = 5;
        h.stats.shots_in = 7;
        h.stats.aim_n = 5;
        h.stats.aim_err_sum = 15.0;
        h.stats.gs[1][1] = 12;
        h.stats.gs[1][2] = 3;
        h.stats.car_n = 4;
        h.stats.car_err_sum = 1.2;
        h.stats.car_err_max = 0.9;
        h.stats.car_rise_max = 0.45;
        h.stats.car_driver_n = 8;
        h.stats.car_driver_in = 6;
        h.jump_summary = " way1 anim 1 rose 0 of 2".to_string();

        observe_step(&mut h, &mut ob, &cfg, 50, 29999);
        assert!(h.logs.is_empty());
        assert_eq!(ob.last_sum, 0);

        observe_step(&mut h, &mut ob, &cfg, 50, 30000);
        assert_eq!(ob.last_sum, 30000);
        assert_eq!(
            h.logs,
            vec![
                "observe: summary | remote off avg 0.20 m, max 0.75 m, along the motion +0.25 m, speed 80%, gait matches 90% (by speed 45%), placed 5 | gaits by speed (asked: still/walk/run/sprint) walk 15: 0/80/20/0% | shots seen 7, aim facing off 3 deg (5 frames) | jumps: way1 anim 1 rose 0 of 2",
                "observe: remote car | 4 frames, off its pose before placing avg 0.30 m, max 0.90 m, rose above it up to 0.45 m | driver in its seat 75% (8 frames)",
            ]
        );

        h.logs.clear();
        observe_step(&mut h, &mut ob, &cfg, 50, 30001);
        assert!(h.logs.is_empty());
        observe_step(&mut h, &mut ob, &cfg, 50, 60000);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(ob.last_sum, 60000);
    }

    #[test]
    fn summary_zero_frames_use_zero_defaults_and_skip_empty_blocks() {
        let mut h = Mock::new();
        let mut ob = Observe::new();
        let cfg = Settings::default();
        h.stats.n = 1;
        h.stats.err_sum = 2.0;
        h.stats.err_max = 2.0;
        h.jump_summary = " none".to_string();
        observe_step(&mut h, &mut ob, &cfg, 50, 30000);
        assert_eq!(
            h.logs,
            vec!["observe: summary | remote off avg 2.00 m, max 2.00 m, along the motion +0.00 m, speed 0%, gait matches 0% (by speed 0%), placed 0 | gaits by speed (asked: still/walk/run/sprint) - | shots seen 0, aim facing off 0 deg (0 frames) | jumps: none"]
        );

        h.logs.clear();
        ob.last_sum = 40000;
        h.stats = MirrorStats::default();
        h.stats.car_n = 3;
        h.stats.car_err_sum = 0.9;
        h.stats.car_err_max = 0.6;
        h.stats.car_rise_max = 0.2;
        observe_step(&mut h, &mut ob, &cfg, 50, 70000);
        assert_eq!(
            h.logs,
            vec!["observe: remote car | 3 frames, off its pose before placing avg 0.30 m, max 0.60 m, rose above it up to 0.20 m | driver in its seat 0% (0 frames)"]
        );
        assert_eq!(ob.last_sum, 70000);

        h.logs.clear();
        h.stats = MirrorStats::default();
        observe_step(&mut h, &mut ob, &cfg, 50, 100000);
        assert!(h.logs.is_empty());
        assert_eq!(ob.last_sum, 100000);
    }
}
