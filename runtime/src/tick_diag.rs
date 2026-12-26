use std::collections::BTreeMap;

use crate::diag_report::{self, DiagRemote, DiagState};
use crate::jump_mirror::{self, JumpTest};
use crate::remote_state::MirrorStats;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cfg {
    pub mirror: bool,
    pub observe: bool,
    pub autotest: bool,
    pub top_cam: i32,
}

pub trait Host: diag_report::Host + jump_mirror::Host {
    fn autotest_step(&mut self, me: u64, now: u64);
    fn top_cam_step(&mut self, me: u64, now: u64);
    fn observe_step(&mut self, me: u64, now: u64);
    fn ped_in_any_vehicle(&mut self, me: u64) -> bool;
    fn calibrate(&mut self, me: u64, now: u64);
    fn trace_sync_snapshot(&mut self, me: u64, now: u64);
    fn draw_debug(&mut self, me: u64, now: u64);
}

pub fn tick_diag<H: Host>(
    host: &mut H,
    diag: &mut DiagState,
    diag_remotes: &BTreeMap<u16, DiagRemote>,
    mirror: &mut MirrorStats,
    mirror_line: &mut String,
    jump: &JumpTest,
    cfg: &Cfg,
    me: Option<u64>,
    now: u64,
) {
    diag_report::diag_report(host, diag, me, diag_remotes, now);
    jump_mirror::mirror_report(host, now, cfg.mirror, cfg.observe, mirror, mirror_line, jump);
    if let Some(me) = me {
        if cfg.autotest {
            host.autotest_step(me, now);
        }
        if cfg.top_cam > 0 {
            host.top_cam_step(me, now);
        }
        if cfg.observe {
            host.observe_step(me, now);
        }
        if !host.ped_in_any_vehicle(me) {
            host.calibrate(me, now);
        }
        host.trace_sync_snapshot(me, now);
        host.draw_debug(me, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_state::MirrorStats;
    use crate::wire;
    use std::collections::BTreeMap;

    struct Mock {
        events: Vec<String>,
        logs: Vec<String>,
        coords: BTreeMap<u64, [f32; 3]>,
        cam: [f32; 3],
        screen: Option<(f32, f32)>,
        in_vehicle: bool,
    }

    impl Mock {
        fn new() -> Mock {
            let mut coords = BTreeMap::new();
            coords.insert(55, [0.0, 0.0, 0.0]);
            coords.insert(100, [3.0, 4.0, 0.0]);
            Mock {
                events: Vec::new(),
                logs: Vec::new(),
                coords,
                cam: [8.0, 9.0, 10.0],
                screen: Some((320.0, 180.0)),
                in_vehicle: false,
            }
        }
    }

    impl diag_report::Host for Mock {
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.events.push(format!("d_coords {}", entity));
            *self.coords.get(&entity).unwrap_or(&[0.0; 3])
        }
        fn final_rendered_cam_coord(&mut self) -> [f32; 3] {
            self.events.push("cam".into());
            self.cam
        }
        fn is_entity_visible(&mut self, entity: u64) -> bool {
            self.events.push(format!("visible {}", entity));
            true
        }
        fn is_entity_on_screen(&mut self, entity: u64) -> bool {
            self.events.push(format!("onscreen {}", entity));
            true
        }
        fn entity_alpha(&mut self, entity: u64) -> i32 {
            self.events.push(format!("alpha {}", entity));
            200
        }
        fn does_entity_exist(&mut self, entity: u64) -> bool {
            self.events.push(format!("exists {}", entity));
            true
        }
        fn is_entity_dead(&mut self, entity: u64) -> bool {
            self.events.push(format!("dead {}", entity));
            false
        }
        fn world_to_screen(&mut self, _pos: [f32; 3]) -> Option<(f32, f32)> {
            self.events.push("w2s".into());
            self.screen
        }
        fn tag_height(&mut self) -> f32 {
            self.events.push("tag_h".into());
            1.0
        }
        fn log(&mut self, line: String) {
            self.events.push("d_log".into());
            self.logs.push(line);
        }
    }

    impl jump_mirror::Host for Mock {
        fn set_entity_velocity(&mut self, _ped: u64, _vel: [f32; 3]) {
            self.events.push("velocity".into());
        }
        fn clear_ped_tasks(&mut self, _ped: u64) {
            self.events.push("clear".into());
        }
        fn task_climb(&mut self, _ped: u64) {
            self.events.push("climb".into());
        }
        fn task_jump_2(&mut self, _ped: u64, _to: [f32; 3]) {
            self.events.push("jump2".into());
        }
        fn clear_ped_tasks_immediately(&mut self, _ped: u64) {
            self.events.push("clear_now".into());
        }
        fn task_jump_4(&mut self, _ped: u64) {
            self.events.push("jump4".into());
        }
        fn task_jump(&mut self, _ped: u64, _force: bool) {
            self.events.push("jump".into());
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.events.push("heading".into());
            0.0
        }
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            self.events.push("coords".into());
            [0.0; 3]
        }
        fn state_flags(&mut self, _ped: u64) -> u8 {
            self.events.push("flags".into());
            0
        }
        fn log(&mut self, line: String) {
            self.events.push("m_log".into());
            self.logs.push(line);
        }
    }

    impl Host for Mock {
        fn autotest_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("autotest {} {}", me, now));
        }
        fn top_cam_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("top_cam {} {}", me, now));
        }
        fn observe_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("observe {} {}", me, now));
        }
        fn ped_in_any_vehicle(&mut self, me: u64) -> bool {
            self.events.push(format!("in_vehicle {}", me));
            self.in_vehicle
        }
        fn calibrate(&mut self, me: u64, now: u64) {
            self.events.push(format!("calibrate {} {}", me, now));
        }
        fn trace_sync_snapshot(&mut self, me: u64, now: u64) {
            self.events.push(format!("trace {} {}", me, now));
        }
        fn draw_debug(&mut self, me: u64, now: u64) {
            self.events.push(format!("debug {} {}", me, now));
        }
    }

    fn diag_remote(name: &str, kind: u8, spawned: bool, ped: u64) -> DiagRemote {
        DiagRemote {
            name: name.into(),
            kind,
            spawned,
            ped,
        }
    }

    #[test]
    fn full_pipeline_logs_diag_then_mirror_then_gated_steps_in_order() {
        let mut h = Mock::new();
        let mut diag = DiagState::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(10, diag_remote("van", wire::ENTITY_VEHICLE, true, 100));
        remotes.insert(11, diag_remote("ann", wire::ENTITY_PED, true, 101));
        remotes.insert(12, diag_remote("bob", wire::ENTITY_PLAYER, false, 102));
        let mut mirror = MirrorStats {
            since: 1,
            n: 4,
            gait_match: 3,
            placed: 1,
            err_sum: 2.0,
            err_max: 1.0,
            head_sum: 8.0,
            ..Default::default()
        };
        let mut line = String::new();
        let jump = JumpTest::default();
        let cfg = Cfg {
            mirror: true,
            observe: true,
            autotest: true,
            top_cam: 1,
        };
        tick_diag(
            &mut h,
            &mut diag,
            &remotes,
            &mut mirror,
            &mut line,
            &jump,
            &cfg,
            Some(55),
            20000,
        );
        assert_eq!(diag.last_diag, 20000);
        assert_eq!(mirror.since, 20000);
        assert_eq!(mirror.n, 0);
        assert_eq!(
            line,
            "mirror (10 s): off avg 0.50 m max 1.00 m | gait 75% | car same seat 0%, car off 0.00 m"
        );
        assert_eq!(
            h.events,
            vec![
                "d_coords 55".to_string(),
                "cam".to_string(),
                "visible 55".to_string(),
                "onscreen 55".to_string(),
                "alpha 55".to_string(),
                "d_log".to_string(),
                "tag_h".to_string(),
                "d_coords 100".to_string(),
                "w2s".to_string(),
                "exists 100".to_string(),
                "visible 100".to_string(),
                "onscreen 100".to_string(),
                "alpha 100".to_string(),
                "dead 100".to_string(),
                "d_log".to_string(),
                "m_log".to_string(),
                "autotest 55 20000".to_string(),
                "top_cam 55 20000".to_string(),
                "observe 55 20000".to_string(),
                "in_vehicle 55".to_string(),
                "calibrate 55 20000".to_string(),
                "trace 55 20000".to_string(),
                "debug 55 20000".to_string(),
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "diag: me 0.0 0.0 0.0 visible 1 onscreen 1 alpha 200 | cam 8.0 9.0 10.0".to_string(),
                "diag: player 10 (van) ped 3.0 4.0 0.0, 5.0 m from me, exists 1 visible 1 onscreen 1 alpha 200 dead 0, tag 1 at 320.00 180.00".to_string(),
                "mirror: 4 frames | position off avg 0.50 m, max 1.00 m | heading off avg 2 deg | gait matches 75% | placed 1 times | jumps".to_string(),
            ]
        );
    }

    #[test]
    fn missing_me_runs_only_mirror_report() {
        let mut h = Mock::new();
        let mut diag = DiagState::default();
        let remotes = BTreeMap::new();
        let mut mirror = MirrorStats::default();
        let mut line = String::new();
        let jump = JumpTest::default();
        let cfg = Cfg {
            mirror: true,
            observe: false,
            autotest: true,
            top_cam: 5,
        };
        tick_diag(
            &mut h,
            &mut diag,
            &remotes,
            &mut mirror,
            &mut line,
            &jump,
            &cfg,
            None,
            5000,
        );
        assert_eq!(diag.last_diag, 0);
        assert_eq!(mirror.since, 5000);
        assert_eq!(line, "");
        assert!(h.events.is_empty());
        tick_diag(
            &mut h,
            &mut diag,
            &remotes,
            &mut mirror,
            &mut line,
            &jump,
            &cfg,
            None,
            15000,
        );
        assert_eq!(
            line,
            "mirror (10 s): off avg 0.00 m max 0.00 m | gait 0% | car same seat 0%, car off 0.00 m"
        );
        assert_eq!(mirror.since, 15000);
        assert!(h.events.is_empty());
    }

    #[test]
    fn in_vehicle_skips_calibrate_and_missing_config_skips_optional_steps() {
        let mut h = Mock::new();
        h.in_vehicle = true;
        let mut diag = DiagState { last_diag: 1000 };
        let remotes = BTreeMap::new();
        let mut mirror = MirrorStats::default();
        let mut line = String::new();
        let jump = JumpTest::default();
        let cfg = Cfg::default();
        tick_diag(
            &mut h,
            &mut diag,
            &remotes,
            &mut mirror,
            &mut line,
            &jump,
            &cfg,
            Some(55),
            5999,
        );
        assert_eq!(
            h.events,
            vec![
                "in_vehicle 55".to_string(),
                "trace 55 5999".to_string(),
                "debug 55 5999".to_string(),
            ]
        );
        assert_eq!(diag.last_diag, 1000);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.in_vehicle = false;
        let mut diag = DiagState { last_diag: 1000 };
        let mut cfg = Cfg::default();
        cfg.top_cam = -1;
        tick_diag(
            &mut h,
            &mut diag,
            &remotes,
            &mut mirror,
            &mut line,
            &jump,
            &cfg,
            Some(55),
            5999,
        );
        assert_eq!(
            h.events,
            vec![
                "in_vehicle 55".to_string(),
                "calibrate 55 5999".to_string(),
                "trace 55 5999".to_string(),
                "debug 55 5999".to_string(),
            ]
        );
    }
}
