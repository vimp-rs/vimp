use crate::animsync::K_MIRROR_ID;
use crate::diag_log::MoveDiag;
use crate::follow;
use crate::remote_state::MirrorStats;
use crate::wire::Pose;

pub const K_FAR_LOG_GAP_MS: u64 = 2000;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PlaceCfg {
    pub teleport_m: f32,
    pub observe: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaceRemote {
    pub name: String,
    pub far_placed: i32,
    pub far_log_at: u64,
    pub diag_move: MoveDiag,
}

pub trait Host {
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3], last: f32);
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]);
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn force_ped_update(&mut self, ped: u64);
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3], value: f32);
    fn log(&mut self, line: String);
}

pub fn foot_place<H: Host>(
    host: &mut H,
    id: u16,
    ped: u64,
    rm: &mut PlaceRemote,
    o: &mut follow::Step,
    p: &Pose,
    cfg: &PlaceCfg,
    brakes: bool,
    now: u64,
    mstats: &mut MirrorStats,
    mtotal: &mut MirrorStats,
) {
    if brakes && o.place && o.trim {
        o.place = false;
        o.trim = false;
        o.caught = false;
    }
    if o.place && o.trim {
        rm.diag_move.trimmed += 1;
        host.set_entity_coords_no_offset(ped, o.place_pos, 0.0);
    } else if o.place && o.caught {
        rm.diag_move.caught += 1;
        host.set_entity_coords_no_offset(ped, o.place_pos, -1.0);
    } else if o.place {
        rm.diag_move.places += 1;
        let from_far = o.err > cfg.teleport_m;
        host.blackbox(id, if from_far { "place-far" } else { "place" }, o.place_pos, o.err);
        host.set_entity_coords_no_offset(ped, o.place_pos, -1.0);
        if o.err > cfg.teleport_m {
            host.set_entity_velocity(ped, [0.0, 0.0, 0.0]);
            if id == K_MIRROR_ID || cfg.observe {
                mstats.placed += 1;
                mtotal.placed += 1;
            }
            rm.far_placed += 1;
            if rm.far_log_at == 0 || now.wrapping_sub(rm.far_log_at) >= K_FAR_LOG_GAP_MS {
                if rm.far_placed > 1 {
                    host.log(format!(
                        "player {} ({}): {:.1} m off, placed ({} times since the last line)",
                        id, rm.name, o.err, rm.far_placed
                    ));
                } else {
                    host.log(format!(
                        "player {} ({}): {:.1} m off, placed",
                        id, rm.name, o.err
                    ));
                }
                rm.far_log_at = now;
                rm.far_placed = 0;
            }
        }
    }
    if o.heading && !o.stand {
        host.set_entity_heading(ped, p.heading);
    }
    if o.place && !o.trim && !o.caught {
        host.force_ped_update(ped);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3], last: f32) {
            self.calls.push(format!(
                "coords {} {:.2},{:.2},{:.2} {:.1}",
                ped, pos[0], pos[1], pos[2], last
            ));
        }
        fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
            self.calls.push(format!(
                "vel {} {:.1},{:.1},{:.1}",
                ped, vel[0], vel[1], vel[2]
            ));
        }
        fn set_entity_heading(&mut self, ped: u64, heading: f32) {
            self.calls.push(format!("heading {} {:.2}", ped, heading));
        }
        fn force_ped_update(&mut self, ped: u64) {
            self.calls.push(format!("force_update {}", ped));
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

    fn cfg() -> PlaceCfg {
        PlaceCfg {
            teleport_m: 8.0,
            observe: false,
        }
    }

    fn pose() -> Pose {
        Pose {
            heading: 1.25,
            ..Default::default()
        }
    }

    fn step_place() -> follow::Step {
        follow::Step {
            place: true,
            place_pos: [10.0, 20.0, 30.0],
            err: 2.0,
            ..Default::default()
        }
    }

    #[test]
    fn brakes_trim_clears_flags_and_places_with_zero_flag() {
        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.trim = true;
        o.heading = true;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), true, 1000, &mut ms, &mut mt);
        assert!(!o.place && !o.trim && !o.caught);
        assert_eq!(rm.diag_move.trimmed, 0);
        assert_eq!(
            h.calls,
            vec![
                "heading 77 1.25"
            ]
        );
        assert_eq!(ms.placed, 0);

        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.trim = true;
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 1000, &mut ms, &mut mt);
        assert_eq!(rm.diag_move.trimmed, 1);
        assert_eq!(h.calls, vec!["coords 77 10.00,20.00,30.00 0.0"]);
        assert!(o.place);
        assert!(o.trim);
    }

    #[test]
    fn caught_and_trim_do_not_force_update() {
        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.caught = true;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 1000, &mut ms, &mut mt);
        assert_eq!(rm.diag_move.caught, 1);
        assert_eq!(rm.diag_move.places, 0);
        assert_eq!(h.calls, vec!["coords 77 10.00,20.00,30.00 -1.0"]);
        assert!(!h.calls.iter().any(|c| c.starts_with("bb")));
        assert!(!h.calls.iter().any(|c| c.starts_with("force")));
    }

    #[test]
    fn near_place_logs_place_and_forces_update() {
        let mut h = Mock::default();
        let mut rm = PlaceRemote {
            name: "ann".into(),
            ..Default::default()
        };
        let mut o = step_place();
        o.heading = true;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 1000, &mut ms, &mut mt);
        assert_eq!(rm.diag_move.places, 1);
        assert_eq!(
            h.calls,
            vec![
                "bb 9 place 10.00,20.00,30.00 2.00",
                "coords 77 10.00,20.00,30.00 -1.0",
                "heading 77 1.25",
                "force_update 77"
            ]
        );
        assert!(h.logs.is_empty());
        assert_eq!(ms.placed, 0);
        assert_eq!(rm.far_placed, 0);

        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.heading = true;
        o.stand = true;
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 1000, &mut ms, &mut mt);
        assert!(!h.calls.iter().any(|c| c.starts_with("heading")));
        assert!(h.calls.contains(&"force_update 77".to_string()));
    }

    #[test]
    fn far_place_zeros_velocity_counts_and_logs_first_singular_line() {
        let mut h = Mock::default();
        let mut rm = PlaceRemote {
            name: "ann".into(),
            ..Default::default()
        };
        let mut o = step_place();
        o.err = 12.34;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats {
            placed: 4,
            ..Default::default()
        };
        foot_place(&mut h, K_MIRROR_ID, 77, &mut rm, &mut o, &pose(), &cfg(), false, 1000, &mut ms, &mut mt);
        assert_eq!(
            h.calls,
            vec![
                "bb 65535 place-far 10.00,20.00,30.00 12.34",
                "coords 77 10.00,20.00,30.00 -1.0",
                "vel 77 0.0,0.0,0.0",
                "log",
                "force_update 77"
            ]
        );
        assert_eq!(
            h.logs,
            vec!["player 65535 (ann): 12.3 m off, placed"]
        );
        assert_eq!(ms.placed, 1);
        assert_eq!(mt.placed, 5);
        assert_eq!(rm.far_placed, 0);
        assert_eq!(rm.far_log_at, 1000);

        let mut h = Mock::default();
        let mut rm = PlaceRemote {
            name: "ann".into(),
            ..Default::default()
        };
        let mut o = step_place();
        o.err = 12.0;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let mut c = cfg();
        c.observe = true;
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &c, false, 500, &mut ms, &mut mt);
        assert_eq!(ms.placed, 1);
        assert_eq!(mt.placed, 1);
        assert_eq!(rm.far_placed, 0);
    }

    #[test]
    fn far_log_gap_accumulates_and_prints_plural_count() {
        let mut h = Mock::default();
        let mut rm = PlaceRemote {
            name: "ann".into(),
            far_log_at: 1000,
            ..Default::default()
        };
        let mut o = step_place();
        o.err = 9.5;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 2999, &mut ms, &mut mt);
        assert!(h.logs.is_empty());
        assert_eq!(rm.far_placed, 1);
        assert_eq!(rm.far_log_at, 1000);
        assert_eq!(ms.placed, 0);

        h.calls.clear();
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 3000, &mut ms, &mut mt);
        assert_eq!(
            h.logs,
            vec!["player 9 (ann): 9.5 m off, placed (2 times since the last line)"]
        );
        assert_eq!(rm.far_placed, 0);
        assert_eq!(rm.far_log_at, 3000);

        let mut h = Mock::default();
        let mut rm = PlaceRemote {
            name: "ann".into(),
            far_placed: 2,
            far_log_at: 0,
            ..Default::default()
        };
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 10, &mut ms, &mut mt);
        assert_eq!(
            h.logs,
            vec!["player 9 (ann): 9.5 m off, placed (3 times since the last line)"]
        );
    }

    #[test]
    fn teleport_boundary_is_strict_and_observe_counts_only_on_far() {
        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.err = 8.0;
        let mut ms = MirrorStats::default();
        let mut mt = MirrorStats::default();
        let mut c = cfg();
        c.observe = true;
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &c, false, 1000, &mut ms, &mut mt);
        assert!(h.calls.contains(&"bb 9 place 10.00,20.00,30.00 8.00".to_string()));
        assert!(!h.calls.iter().any(|x| x.starts_with("vel")));
        assert_eq!(ms.placed, 0);
        assert!(h.logs.is_empty());

        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.err = 8.01;
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &c, false, 1000, &mut ms, &mut mt);
        assert!(h.calls.contains(&"bb 9 place-far 10.00,20.00,30.00 8.01".to_string()));
        assert_eq!(ms.placed, 1);
        assert_eq!(mt.placed, 1);

        let mut h = Mock::default();
        let mut rm = PlaceRemote::default();
        let mut o = step_place();
        o.err = 8.01;
        foot_place(&mut h, 9, 77, &mut rm, &mut o, &pose(), &cfg(), false, 1000, &mut ms, &mut mt);
        assert_eq!(ms.placed, 1);
        assert_eq!(mt.placed, 1);
    }
}
