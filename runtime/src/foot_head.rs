use crate::anim;
use crate::blend;
use crate::jitter;
use crate::remote_timing::{self, TimingConfig, TimingRemote};
use crate::wire::{self, Pose, ENTITY_PED, ENTITY_PLAYER, ENTITY_VEHICLE};

pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_RECREATE_DELAY_MS: u64 = 1000;

#[derive(Debug, Clone, Copy, Default)]
pub struct HeadCfg {
    pub teleport_m: f32,
    pub error_blend_ms: i32,
    pub death_sync: bool,
    pub mirror_id: u16,
    pub timing: TimingConfig,
    pub jitter: jitter::Params,
}

impl HeadCfg {
    pub fn defaults() -> Self {
        HeadCfg {
            teleport_m: 8.0,
            error_blend_ms: 200,
            death_sync: true,
            mirror_id: K_MIRROR_ID,
            timing: TimingConfig::default(),
            jitter: jitter::Params::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeadRemote {
    pub name: String,
    pub kind: u8,
    pub ped: u64,
    pub spawned: bool,
    pub next_spawn_try: u64,
    pub veh_net: u16,
    pub blend: blend::Offset,
    pub follow_last_issued: u64,
    pub follow_last_task: u64,
    pub follow_standing: bool,
    pub ps_at: u64,
}

impl HeadRemote {
    pub fn player() -> Self {
        HeadRemote {
            kind: ENTITY_PLAYER,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeadOut {
    pub vehicle: bool,
    pub recreated: bool,
    pub dead_held: bool,
    pub carried: bool,
    pub npc_dead: bool,
    pub death_gated: bool,
    pub no_pose: bool,
    pub teleported: bool,
    pub guarded: bool,
    pub rode: bool,
    pub boarding: bool,
    pub seated: bool,
}

impl HeadOut {
    pub fn returned(&self) -> bool {
        self.vehicle
            || self.recreated
            || self.dead_held
            || self.carried
            || self.npc_dead
            || self.death_gated
            || self.no_pose
            || self.guarded
            || self.rode
            || self.boarding
            || self.seated
    }
}

pub trait Host: remote_timing::Host {
    fn car_controls_remote(&mut self, id: u16, now: u64);
    fn drive_vehicle(&mut self, id: u16, now: u64);
    fn does_entity_exist(&mut self, ped: u64) -> bool;
    fn forget_phone_copy(&mut self, id: u16);
    fn forget_body_playback(&mut self, id: u16);
    fn hold_dead(&mut self, id: u16, now: u64) -> bool;
    fn suspend_phone(&mut self, id: u16, now: u64);
    fn carry_held(&mut self, id: u16, ped: u64) -> bool;
    fn npc_hold_dead(&mut self, id: u16) -> bool;
    fn is_entity_dead(&mut self, ped: u64) -> bool;
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn entity_coords(&mut self, ped: u64) -> [f32; 3];
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]);
    fn set_entity_heading(&mut self, ped: u64, heading: f32);
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]);
    fn remote_orders_ok(&mut self, id: u16, now: u64) -> bool;
    fn phone_remote(&mut self, id: u16, now: u64);
    fn apply_weapon(&mut self, id: u16);
    fn injured_remote(&mut self, id: u16, injured: bool);
    fn ride_follow(&mut self, id: u16, ped: u64, in_vehicle: bool, now: u64) -> bool;
    fn play_seated_events(&mut self, id: u16, now: u64);
    fn board_remote(&mut self, id: u16, now: u64) -> bool;
    fn seat_ped(&mut self, id: u16, now: u64) -> bool;
    fn log(&mut self, line: String);
}

pub fn foot_drive_head<H: Host>(
    host: &mut H,
    id: u16,
    rm: &mut HeadRemote,
    timing: &mut TimingRemote,
    cfg: &HeadCfg,
    p: &mut Pose,
    now: u64,
) -> HeadOut {
    let mut out = HeadOut::default();
    if rm.kind == ENTITY_VEHICLE {
        host.car_controls_remote(id, now);
        host.drive_vehicle(id, now);
        out.vehicle = true;
        return out;
    }
    remote_timing::motion_step(host, &cfg.timing, &cfg.jitter, timing, now);
    if !host.does_entity_exist(rm.ped) {
        host.log(format!(
            "player {} ({}): the game removed our ped; creating it again",
            id, rm.name
        ));
        host.forget_phone_copy(id);
        rm.spawned = false;
        rm.ped = 0;
        host.forget_body_playback(id);
        rm.next_spawn_try = now + K_RECREATE_DELAY_MS;
        out.recreated = true;
        return out;
    }
    if host.hold_dead(id, now) {
        host.suspend_phone(id, now);
        out.dead_held = true;
        return out;
    }
    if rm.kind == ENTITY_PED && host.carry_held(id, rm.ped) {
        out.carried = true;
        return out;
    }
    if rm.kind == ENTITY_PED && host.npc_hold_dead(id) {
        out.npc_dead = true;
        return out;
    }
    if cfg.death_sync && id != cfg.mirror_id && rm.kind == ENTITY_PLAYER && host.is_entity_dead(rm.ped)
    {
        host.suspend_phone(id, now);
        out.death_gated = true;
        return out;
    }
    let rt = remote_timing::render_time(host, &cfg.timing, &cfg.jitter, timing, now);
    match remote_timing::pose_at(&cfg.timing, timing, rt) {
        Some(pp) => *p = pp,
        None => {
            out.no_pose = true;
            return out;
        }
    }
    if !timing.teleports.is_empty()
        && rm.ped != 0
        && !timing.samples.is_empty()
    {
        let tp_front = *timing.teleports.front().unwrap();
        if wire::tdiff(rt, tp_front) >= 0
            && wire::tdiff(timing.samples.back().unwrap().0, tp_front) >= 0
        {
            let tp = timing.teleports.pop_front().unwrap();
            while timing.samples.len() > 1
                && wire::tdiff(timing.samples.front().unwrap().0, tp) < 0
            {
                timing.samples.pop_front();
            }
            let rt2 = remote_timing::render_time(host, &cfg.timing, &cfg.jitter, timing, now);
            if let Some(pp) = remote_timing::pose_at(&cfg.timing, timing, rt2) {
                *p = pp;
                if !host.is_ped_in_any_vehicle(rm.ped) {
                    let was = host.entity_coords(rm.ped);
                    host.blackbox(id, "teleport", p.pos);
                    host.set_entity_coords_no_offset(rm.ped, p.pos);
                    host.set_entity_heading(rm.ped, p.heading);
                    rm.follow_last_issued = 0;
                    rm.follow_last_task = 0;
                    rm.follow_standing = false;
                    rm.ps_at = 0;
                    let dx = p.pos[0] - was[0];
                    let dy = p.pos[1] - was[1];
                    host.log(format!(
                        "player {} ({}): teleported {:.0} m (EVENT_TELEPORT): placed at {:.1} {:.1} {:.1}",
                        id,
                        rm.name,
                        (dx * dx + dy * dy).sqrt(),
                        p.pos[0],
                        p.pos[1],
                        p.pos[2]
                    ));
                    out.teleported = true;
                }
            }
            blend::reset(&mut rm.blend);
        }
    }
    if cfg.error_blend_ms > 0 && id != cfg.mirror_id {
        let eased = blend::step(
            &mut rm.blend,
            p.pos,
            p.vel,
            now,
            cfg.error_blend_ms as u32,
            cfg.teleport_m,
        );
        p.pos = eased;
    }
    if !host.remote_orders_ok(id, now) {
        let c = host.entity_coords(rm.ped);
        if (p.pos[0] - c[0]).hypot(p.pos[1] - c[1]) > cfg.teleport_m
            && !host.is_ped_in_any_vehicle(rm.ped)
        {
            host.blackbox(id, "guard-place", p.pos);
            host.set_entity_coords_no_offset(rm.ped, p.pos);
        }
        out.guarded = true;
        return out;
    }
    host.phone_remote(id, now);
    host.apply_weapon(id);
    if timing.have_motion_shown {
        host.injured_remote(id, (timing.motion_shown.bits & anim::MB_INJURED) != 0);
    }
    if rm.kind == ENTITY_PLAYER && host.ride_follow(id, rm.ped, rm.veh_net != 0, now) {
        host.play_seated_events(id, now);
        out.rode = true;
        return out;
    }
    if host.board_remote(id, now) {
        out.boarding = true;
        return out;
    }
    if host.seat_ped(id, now) {
        host.play_seated_events(id, now);
        out.seated = true;
        return out;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        exists: bool,
        hold_dead: bool,
        carried: bool,
        npc_dead: bool,
        dead: bool,
        in_vehicle: bool,
        coords: [f32; 3],
        orders_ok: bool,
        ride: bool,
        board: bool,
        seat: bool,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                exists: true,
                hold_dead: false,
                carried: false,
                npc_dead: false,
                dead: false,
                in_vehicle: false,
                coords: [0.0; 3],
                orders_ok: true,
                ride: false,
                board: false,
                seat: false,
            }
        }
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, now: u64) -> u32 {
            self.calls.push(format!("shared {}", now));
            now as u32
        }
        fn entity_speed(&mut self, net: u16) -> f32 {
            self.calls.push(format!("net_speed {}", net));
            0.0
        }
    }

    impl Host for Mock {
        fn car_controls_remote(&mut self, id: u16, now: u64) {
            self.calls.push(format!("car_controls {} {}", id, now));
        }
        fn drive_vehicle(&mut self, id: u16, now: u64) {
            self.calls.push(format!("drive_vehicle {} {}", id, now));
        }
        fn does_entity_exist(&mut self, ped: u64) -> bool {
            self.calls.push(format!("exists {}", ped));
            self.exists
        }
        fn forget_phone_copy(&mut self, id: u16) {
            self.calls.push(format!("forget_phone {}", id));
        }
        fn forget_body_playback(&mut self, id: u16) {
            self.calls.push(format!("forget_body {}", id));
        }
        fn hold_dead(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("hold_dead {} {}", id, now));
            self.hold_dead
        }
        fn suspend_phone(&mut self, id: u16, now: u64) {
            self.calls.push(format!("suspend_phone {} {}", id, now));
        }
        fn carry_held(&mut self, id: u16, ped: u64) -> bool {
            self.calls.push(format!("carry {} {}", id, ped));
            self.carried
        }
        fn npc_hold_dead(&mut self, id: u16) -> bool {
            self.calls.push(format!("npc_dead {}", id));
            self.npc_dead
        }
        fn is_entity_dead(&mut self, ped: u64) -> bool {
            self.calls.push(format!("dead {}", ped));
            self.dead
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.calls.push(format!("in_vehicle {}", ped));
            self.in_vehicle
        }
        fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
            self.calls.push(format!("coords {}", ped));
            self.coords
        }
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
            self.calls.push(format!(
                "set_coords {} {:.4},{:.4},{:.4}",
                ped, pos[0], pos[1], pos[2]
            ));
        }
        fn set_entity_heading(&mut self, ped: u64, heading: f32) {
            self.calls
                .push(format!("set_heading {} {:.4}", ped, heading));
        }
        fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
            self.calls.push(format!(
                "bb {} {} {:.2},{:.2},{:.2}",
                id, tag, pos[0], pos[1], pos[2]
            ));
        }
        fn remote_orders_ok(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("orders_ok {} {}", id, now));
            self.orders_ok
        }
        fn phone_remote(&mut self, id: u16, now: u64) {
            self.calls.push(format!("phone {} {}", id, now));
        }
        fn apply_weapon(&mut self, id: u16) {
            self.calls.push(format!("weapon {}", id));
        }
        fn injured_remote(&mut self, id: u16, injured: bool) {
            self.calls.push(format!("injured {} {}", id, injured));
        }
        fn ride_follow(&mut self, id: u16, ped: u64, in_vehicle: bool, now: u64) -> bool {
            self.calls
                .push(format!("ride {} {} {} {}", id, ped, in_vehicle, now));
            self.ride
        }
        fn play_seated_events(&mut self, id: u16, now: u64) {
            self.calls.push(format!("seated_events {} {}", id, now));
        }
        fn board_remote(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("board {} {}", id, now));
            self.board
        }
        fn seat_ped(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("seat {} {}", id, now));
            self.seat
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn cfg() -> HeadCfg {
        let mut c = HeadCfg::defaults();
        c.timing.adaptive_delay = false;
        c.timing.delay_ms = 0;
        c.timing.motion_timeline = false;
        c
    }

    fn timing_with(p: Pose, t: u32) -> TimingRemote {
        let mut timing = TimingRemote::default();
        timing.teleports.clear();
        timing.samples.push_back((t, p));
        timing
    }

    fn remote() -> HeadRemote {
        let mut rm = HeadRemote::player();
        rm.ped = 77;
        rm.name = "ann".into();
        rm.spawned = true;
        rm
    }

    fn pose(pos: [f32; 3]) -> Pose {
        Pose {
            pos,
            heading: 1.25,
            ..Default::default()
        }
    }

    #[test]
    fn vehicle_kind_returns_before_motion_or_existence() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.kind = ENTITY_VEHICLE;
        let mut timing = TimingRemote::default();
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.vehicle);
        assert!(out.returned());
        assert_eq!(
            h.calls,
            vec!["car_controls 9 5000", "drive_vehicle 9 5000"]
        );
    }

    #[test]
    fn missing_ped_logs_resets_state_and_sets_spawn_retry() {
        let mut h = Mock {
            exists: false,
            ..Default::default()
        };
        let mut rm = remote();
        rm.kind = ENTITY_PED;
        let mut timing = TimingRemote::default();
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.recreated);
        assert!(out.returned());
        assert_eq!(rm.ped, 0);
        assert!(!rm.spawned);
        assert_eq!(rm.next_spawn_try, 6000);
        assert_eq!(h.logs, vec!["player 9 (ann): the game removed our ped; creating it again"]);
        assert_eq!(
            h.calls,
            vec![
                "exists 77",
                "log",
                "forget_phone 9",
                "forget_body 9"
            ]
        );
    }

    #[test]
    fn dead_carried_npc_and_death_gates_return_early() {
        let mut h = Mock {
            hold_dead: true,
            ..Default::default()
        };
        let mut rm = remote();
        let mut timing = timing_with(pose([1.0, 2.0, 3.0]), 10);
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.dead_held);
        assert_eq!(
            h.calls,
            vec![
                "exists 77",
                "hold_dead 9 5000",
                "suspend_phone 9 5000"
            ]
        );
        h.calls.clear();
        h.logs.clear();

        let mut h = Mock {
            carried: true,
            ..Default::default()
        };
        let mut rm = remote();
        rm.kind = ENTITY_PED;
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.carried);
        assert_eq!(
            h.calls,
            vec![
                "exists 77",
                "hold_dead 9 5000",
                "carry 9 77"
            ]
        );

        let mut h = Mock {
            npc_dead: true,
            ..Default::default()
        };
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.npc_dead);
        assert_eq!(
            h.calls,
            vec![
                "exists 77",
                "hold_dead 9 5000",
                "carry 9 77",
                "npc_dead 9"
            ]
        );

        let mut h = Mock {
            dead: true,
            ..Default::default()
        };
        let mut rm = remote();
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.death_gated);
        assert_eq!(
            h.calls,
            vec![
                "exists 77",
                "hold_dead 9 5000",
                "dead 77",
                "suspend_phone 9 5000"
            ]
        );

        h.calls.clear();
        let mut c = cfg();
        c.death_sync = false;
        h.calls.clear();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &c, &mut p, 5000);
        assert!(!out.death_gated);
        assert!(!out.returned());
    }

    #[test]
    fn mirror_id_skips_death_gate_and_missing_samples_return_no_pose() {
        let mut h = Mock {
            dead: true,
            ..Default::default()
        };
        let mut rm = remote();
        let mut timing = TimingRemote::default();
        let mut p = pose([0.0; 3]);
        let out = foot_drive_head(&mut h, K_MIRROR_ID, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.no_pose);
        assert!(out.returned());
        assert_eq!(
            h.calls,
            vec![
                "exists 77",
                "hold_dead 65535 5000",
                "shared 5000"
            ]
        );
    }

    #[test]
    fn teleport_mark_pops_old_samples_places_and_logs_distance() {
        let mut h = Mock {
            coords: [1.0, 2.0, 3.0],
            ..Default::default()
        };
        let mut rm = remote();
        rm.ps_at = 500;
        rm.follow_last_issued = 600;
        rm.follow_last_task = 700;
        rm.follow_standing = true;
        rm.blend.have = true;
        rm.blend.at = 1;
        rm.blend.prev = [1.0, 1.0, 1.0];
        rm.blend.blends = 4;
        rm.blend.largest = 2.5;
        let mut timing = TimingRemote::default();
        timing.samples.push_back((100, pose([1.0, 0.0, 0.0])));
        timing.samples.push_back((200, pose([2.0, 0.0, 0.0])));
        let dest = pose([4.0, 6.0, 3.0]);
        timing.samples.push_back((300, dest));
        timing.teleports.push_back(250);
        let mut p = pose([0.0; 3]);
        let mut c = cfg();
        c.error_blend_ms = 0;
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &c, &mut p, 5000);
        assert!(out.teleported);
        assert_eq!(p.pos, [4.0, 6.0, 3.0]);
        assert_eq!(timing.samples.len(), 1);
        assert!(timing.teleports.is_empty());
        assert_eq!(rm.follow_last_issued, 0);
        assert_eq!(rm.follow_last_task, 0);
        assert!(!rm.follow_standing);
        assert_eq!(rm.ps_at, 0);
        assert!(!rm.blend.have);
        assert_eq!(rm.blend.at, 0);
        assert_eq!(rm.blend.blends, 4);
        assert_eq!(rm.blend.largest, 2.5);
        assert_eq!(
            h.logs,
            vec!["player 9 (ann): teleported 5 m (EVENT_TELEPORT): placed at 4.0 6.0 3.0"]
        );
        let teleport_bb = h
            .calls
            .iter()
            .position(|x| x == "bb 9 teleport 4.00,6.00,3.00")
            .expect("teleport blackbox");
        assert_eq!(h.calls[teleport_bb - 2], "in_vehicle 77");
        assert_eq!(h.calls[teleport_bb - 1], "coords 77");
        assert_eq!(
            h.calls[teleport_bb + 1],
            "set_coords 77 4.0000,6.0000,3.0000"
        );
        assert_eq!(h.calls[teleport_bb + 2], "set_heading 77 1.2500");
        assert_eq!(h.calls[teleport_bb + 3], "log");
    }

    #[test]
    fn teleport_mark_in_vehicle_still_resets_blend_without_placing() {
        let mut h = Mock {
            in_vehicle: true,
            ..Default::default()
        };
        let mut rm = remote();
        rm.blend.have = true;
        rm.blend.at = 5;
        let mut timing = TimingRemote::default();
        timing.samples.push_back((300, pose([4.0, 6.0, 3.0])));
        timing.teleports.push_back(250);
        let mut p = pose([0.0; 3]);
        let mut c = cfg();
        c.error_blend_ms = 0;
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &c, &mut p, 5000);
        assert!(!out.teleported);
        assert_eq!(p.pos, [4.0, 6.0, 3.0]);
        assert!(!rm.blend.have);
        assert_eq!(rm.blend.at, 0);
        assert!(h.logs.is_empty());
        assert!(h.calls.iter().all(|x| !x.starts_with("bb 9 teleport")));
    }

    #[test]
    fn error_blend_eases_pose_except_for_mirror() {
        let mut h = Mock::default();
        let mut rm = remote();
        rm.blend.have = true;
        rm.blend.prev_t = 900;
        rm.blend.prev = [0.0; 3];
        rm.blend.prev_vel = [0.0; 3];
        let mut timing = timing_with(pose([0.9, 0.0, 0.0]), 10);
        let mut p = Pose::default();
        let c = cfg();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &c, &mut p, 1000);
        assert!(!out.returned());
        assert_eq!(p.pos[0], 0.0);
        assert!((p.pos[1]).abs() < 1e-6);
        assert_eq!(rm.blend.blends, 1);
        assert!((rm.blend.largest - 0.9).abs() < 1e-5);
        assert_eq!(rm.blend.at, 1000);
        assert!((rm.blend.off[0] + 0.9).abs() < 1e-5);

        let mut h = Mock::default();
        let mut rm = remote();
        let mut timing = timing_with(pose([0.9, 0.0, 0.0]), 10);
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, K_MIRROR_ID, &mut rm, &mut timing, &c, &mut p, 1000);
        assert!(!out.returned());
        assert_eq!(p.pos[0], 0.9);
        assert_eq!(rm.blend.blends, 0);
    }

    #[test]
    fn remote_orders_not_ok_places_only_when_far_and_never_in_vehicle() {
        let mut h = Mock {
            orders_ok: false,
            coords: [0.0; 3],
            ..Default::default()
        };
        let mut rm = remote();
        let mut timing = timing_with(pose([20.0, 0.0, 0.0]), 10);
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.guarded);
        assert!(out.returned());
        let bb = h
            .calls
            .iter()
            .position(|x| x == "bb 9 guard-place 20.00,0.00,0.00")
            .expect("guard blackbox");
        assert_eq!(h.calls[bb - 3], "orders_ok 9 5000");
        assert_eq!(h.calls[bb - 2], "coords 77");
        assert_eq!(h.calls[bb - 1], "in_vehicle 77");
        assert_eq!(h.calls[bb + 1], "set_coords 77 20.0000,0.0000,0.0000");
        assert_eq!(h.calls.len(), bb + 2);

        let mut h = Mock {
            orders_ok: false,
            coords: [15.0, 0.0, 0.0],
            ..Default::default()
        };
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.guarded);
        assert!(h.calls.iter().all(|x| x != "set_coords 77 20.0000,0.0000,0.0000"));

        let mut h = Mock {
            orders_ok: false,
            coords: [0.0; 3],
            in_vehicle: true,
            ..Default::default()
        };
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.guarded);
        assert!(h.calls.iter().all(|x| !x.starts_with("set_coords")));
    }

    #[test]
    fn post_guard_calls_phone_weapon_injury_ride_board_seat_in_order() {
        let mut h = Mock::default();
        let mut rm = remote();
        let mut timing = timing_with(pose([0.0, 0.0, 0.0]), 10);
        timing.have_motion = true;
        timing.motion.bits = anim::MB_INJURED;
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(!out.returned());
        let phone = h.calls.iter().position(|x| x == "phone 9 5000").unwrap();
        assert_eq!(h.calls[phone - 1], "orders_ok 9 5000");
        assert_eq!(h.calls[phone + 1], "weapon 9");
        assert_eq!(h.calls[phone + 2], "injured 9 true");
        assert_eq!(h.calls[phone + 3], "ride 9 77 false 5000");
        assert_eq!(h.calls[phone + 4], "board 9 5000");
        assert_eq!(h.calls[phone + 5], "seat 9 5000");

        let mut h = Mock {
            ride: true,
            ..Default::default()
        };
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.rode);
        assert_eq!(h.calls.last().unwrap(), "seated_events 9 5000");

        let mut h = Mock {
            board: true,
            ..Default::default()
        };
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.boarding);
        assert_eq!(h.calls.last().unwrap(), "board 9 5000");

        let mut h = Mock {
            seat: true,
            ..Default::default()
        };
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(out.seated);
        assert_eq!(h.calls[h.calls.len() - 2], "seat 9 5000");
        assert_eq!(h.calls.last().unwrap(), "seated_events 9 5000");

        let mut h = Mock {
            ride: true,
            ..Default::default()
        };
        let mut ped_rm = remote();
        ped_rm.kind = ENTITY_PED;
        let mut timing = timing_with(pose([0.0, 0.0, 0.0]), 10);
        timing.have_motion_shown = false;
        let mut p = Pose::default();
        let out = foot_drive_head(&mut h, 9, &mut ped_rm, &mut timing, &cfg(), &mut p, 5000);
        assert!(!out.rode);
        assert!(h.calls.iter().all(|x| !x.starts_with("ride ")));
    }
}
