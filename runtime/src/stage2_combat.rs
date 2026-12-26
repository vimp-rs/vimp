use crate::aim;
use crate::burst;
use crate::stage2;
use crate::syncrates;
use crate::syncreport;
use crate::wire;

pub const K_FLIPS_LOG_MS: u64 = 60000;
pub const K_WEAPON_LOG_MAX: i32 = 20;
pub const K_SHOT_LOG_FIRST: u32 = 8;
pub const K_HEALTH_EVERY_MS: u64 = 250;
pub const K_WEAPON_BYTES: usize = 9;
pub const K_WEAPON_AIM_BYTES: usize = 21;
pub const K_SHOT_BYTES: usize = 13;
pub const K_HEALTH_BYTES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorEvent {
    pub t: u32,
    pub kind: u8,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirrorCombat {
    pub weapon: u64,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub health: i16,
    pub dead: bool,
    pub have_health: bool,
    pub events: Vec<MirrorEvent>,
}

impl Default for MirrorCombat {
    fn default() -> Self {
        MirrorCombat {
            weapon: 0,
            aiming: false,
            aim_at: [0.0; 3],
            aim_at_when: 0,
            aim_prev: [0.0; 3],
            aim_prev_when: 0,
            health: 0,
            dead: false,
            have_health: false,
            events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MirrorCombatStats {
    pub weapon_changes: u32,
    pub aim_frames: u32,
    pub shots_out: u32,
}

#[derive(Debug, Clone)]
pub struct CombatState {
    pub own_weapon: aim::OwnWeapon,
    pub weapon_ped: u64,
    pub last_weapon_sample: u64,
    pub weapon_owner: i32,
    pub flips_log_at: u64,
    pub flips_logged: u32,
    pub next_aim: f64,
    pub weapon_logged: i32,
    pub shot_count: burst::Count,
    pub shot_ped: u64,
    pub shot_was_connected: bool,
    pub shot_sent_log: u32,
    pub own_aim: aim::OwnAim,
    pub sent_weapon: u64,
    pub sent_health: i32,
    pub last_health_sent: u64,
    pub last_shot_sent: u64,
    pub own_shots: syncreport::OwnShots,
}

impl Default for CombatState {
    fn default() -> Self {
        CombatState {
            own_weapon: aim::OwnWeapon::default(),
            weapon_ped: 0,
            last_weapon_sample: 0,
            weapon_owner: -1,
            flips_log_at: 0,
            flips_logged: 0,
            next_aim: 0.0,
            weapon_logged: 0,
            shot_count: burst::Count::default(),
            shot_ped: 0,
            shot_was_connected: false,
            shot_sent_log: 0,
            own_aim: aim::OwnAim::default(),
            sent_weapon: aim::NO_SENT_WEAPON,
            sent_health: i32::MIN,
            last_health_sent: 0,
            last_shot_sent: 0,
            own_shots: syncreport::OwnShots::default(),
        }
    }
}

impl CombatState {
    pub fn new() -> CombatState {
        CombatState::default()
    }
}

pub trait Host: stage2::Host {
    fn entity_dead(&mut self, me: u64) -> bool;
    fn entity_health(&mut self, me: u64) -> i32;
    fn ped_shooting(&mut self, me: u64) -> bool;
    fn wsync_sendable(&mut self, me: u64, raw: u32, now: u64) -> u64;
    fn player_index(&mut self) -> i32;
    fn player_free_aiming(&mut self, player: i32) -> bool;
    fn binoculars_up(&mut self, me: u64, weapon: u64) -> bool;
    fn aim_every_ms(&mut self) -> f64;
    fn set_held_item(&mut self, item: u64);
    fn mirror_present(&mut self) -> bool;
    fn mirror_combat(&mut self) -> &mut MirrorCombat;
    fn mirror_stats(&mut self) -> &mut MirrorCombatStats;
    fn syncrep_frame(
        &mut self,
        now: u64,
        connected: bool,
        shots: syncreport::OwnShots,
        aim_blips: u32,
    ) -> syncreport::FrameOut;
    fn send_blob(&mut self, kind: u8, body: Vec<u8>);
}

pub fn send_combat_part<H: Host>(
    host: &mut H,
    out: &mut stage2::OutState,
    st: &mut CombatState,
    me: u64,
    now: u64,
) {
    let my_id = host.my_id();
    let connected = my_id >= 0;
    let mirror = host.mirror_present();

    let weapon_alive = !host.entity_dead(me);
    if !weapon_alive || st.weapon_ped != me || st.weapon_owner != my_id {
        st.weapon_ped = me;
        st.weapon_owner = my_id;
        st.own_weapon = aim::OwnWeapon::default();
        st.last_weapon_sample = 0;
        st.sent_weapon = aim::NO_SENT_WEAPON;
        st.own_aim.drop();
    }
    let mut weapon_confirmed = false;
    let mut observed_weapon = 0u32;
    let mut sampled = false;
    if weapon_alive {
        if let Some(w) = stage2::read_current_weapon(host, me) {
            observed_weapon = w;
            sampled = true;
        }
    }
    if sampled {
        let candidate = host.wsync_sendable(me, observed_weapon, now);
        st.own_weapon.step(candidate, now);
        if st.own_weapon.out == candidate {
            weapon_confirmed = true;
            st.last_weapon_sample = now;
        }
    } else {
        st.own_weapon.unknown();
    }
    let weapon = st.own_weapon.out;
    let weapon_recent = st.last_weapon_sample != 0
        && now.wrapping_sub(st.last_weapon_sample) <= aim::WEAPON_AIM_GRACE_MS;

    if now.wrapping_sub(st.flips_log_at) >= K_FLIPS_LOG_MS {
        if st.own_weapon.flips != st.flips_logged {
            let diff = st.own_weapon.flips.wrapping_sub(st.flips_logged);
            host.log(format!(
                "our weapon: {} changes of the game's weapon that did not last 200 ms were not sent (held 0x{:08X})",
                diff, weapon
            ));
        }
        st.flips_logged = st.own_weapon.flips;
        st.flips_log_at = now;
    }

    host.set_held_item(weapon);
    let player = host.player_index();
    let mut aiming = false;
    if weapon != 0 {
        let raw = host.player_free_aiming(player) || host.binoculars_up(me, weapon);
        aiming = st.own_aim.step(raw, now);
    } else {
        st.own_aim.drop();
    }

    let mut aim_p = [0.0f32; 3];
    if aiming {
        aim_p = stage2::aim_point(host);
    }
    let aim_due = if aiming {
        let every = host.aim_every_ms();
        syncrates::due(&mut st.next_aim, now, every)
    } else {
        false
    };
    let update = aim::weapon_update(
        weapon_confirmed,
        weapon_recent,
        weapon,
        aiming,
        aim_due,
        st.sent_weapon,
    );
    if connected && update.send {
        let advertised_weapon = update.packed & !aim::WEAPON_AIM_BIT;
        let advertised_aim = (update.packed & aim::WEAPON_AIM_BIT) != 0;
        let mut d = vec![0u8; if advertised_aim {
            K_WEAPON_AIM_BYTES
        } else {
            K_WEAPON_BYTES
        }];
        d[..8].copy_from_slice(&advertised_weapon.to_le_bytes());
        d[8] = advertised_aim as u8;
        if advertised_aim {
            for k in 0..3 {
                d[9 + 4 * k..13 + 4 * k].copy_from_slice(&aim_p[k].to_le_bytes());
            }
        }
        stage2::push_node(host, out, my_id as u16, wire::NODE_WEAPON, d);
        if st.weapon_logged < K_WEAPON_LOG_MAX {
            host.log(format!(
                "our weapon 0x{:016X}{}",
                advertised_weapon,
                if advertised_aim { " (aiming)" } else { "" }
            ));
        }
        st.weapon_logged = st.weapon_logged.wrapping_add(1);
        st.sent_weapon = update.packed;
    }

    if mirror {
        let (old_weapon, old_aiming) = {
            let mc = host.mirror_combat();
            (mc.weapon, mc.aiming)
        };
        if old_weapon != weapon {
            {
                let s = host.mirror_stats();
                s.weapon_changes = s.weapon_changes.wrapping_add(1);
            }
            host.log(format!("autotest: weapon now 0x{:016X}", weapon));
        }
        if aiming {
            let s = host.mirror_stats();
            s.aim_frames = s.aim_frames.wrapping_add(1);
        }
        let continuing = old_aiming && aiming && old_weapon == weapon;
        let mc = host.mirror_combat();
        if !continuing {
            mc.aim_prev_when = 0;
        }
        if old_weapon != weapon {
            mc.aim_at_when = 0;
        }
        mc.weapon = weapon;
        mc.aiming = aiming;
        if aiming {
            if continuing && mc.aim_at_when != 0 {
                mc.aim_prev = mc.aim_at;
                mc.aim_prev_when = mc.aim_at_when;
            }
            mc.aim_at = aim_p;
            mc.aim_at_when = now;
        }
    }

    let shooting = host.ped_shooting(me);
    if st.shot_ped != me || st.shot_was_connected != connected {
        st.shot_ped = me;
        st.shot_was_connected = connected;
        st.shot_count = burst::Count::default();
        st.shot_count.was_shooting = shooting;
    }
    let edge = st.shot_count.sample(shooting);
    if edge && now.wrapping_sub(st.last_shot_sent) < burst::K_SEND_EVERY_MS && connected {
        st.own_shots.capped = st.own_shots.capped.wrapping_add(1);
    }
    if st.shot_count.ready(now.wrapping_sub(st.last_shot_sent)) {
        let at = stage2::aim_point(host);
        let mut d = [0u8; K_SHOT_BYTES];
        for k in 0..3 {
            d[4 * k..4 * k + 4].copy_from_slice(&at[k].to_le_bytes());
        }
        let count = st.shot_count.take();
        d[12] = count;
        if connected {
            stage2::push_event(host, wire::EVENT_SHOOT, d.to_vec(), now);
            st.own_shots.sent = st.own_shots.sent.wrapping_add(1);
            st.own_shots.sent_new = st.own_shots.sent_new.wrapping_add(1);
        }
        if connected {
            st.shot_sent_log = st.shot_sent_log.wrapping_add(1);
            let sent = st.shot_sent_log;
            if sent <= K_SHOT_LOG_FIRST || (sent & sent.wrapping_sub(1)) == 0 {
                host.log(format!(
                    "shot: ours sent, at {:.1} {:.1} {:.1}, {} shot{} ({} so far)",
                    at[0],
                    at[1],
                    at[2],
                    count,
                    if count == 1 { "" } else { "s" },
                    sent
                ));
            }
        }
        if mirror {
            let mc = host.mirror_combat();
            mc.events.push(MirrorEvent {
                t: now as u32,
                kind: wire::EVENT_SHOOT,
                data: d.to_vec(),
            });
        }
        st.last_shot_sent = now;
        let s = host.mirror_stats();
        s.shots_out = s.shots_out.wrapping_add(1);
    }

    let frame = host.syncrep_frame(now, connected, st.own_shots, st.own_aim.blips);
    if let Some(packet) = frame.report {
        st.own_shots.sent_new = 0;
        host.send_blob(syncreport::KIND_SYNC_REPORT, packet);
    }
    for line in frame.logs {
        host.log(line);
    }

    let hp = host.entity_health(me);
    let dead = host.entity_dead(me);
    let packed_h = (hp & 0xFFFF) | if dead { 1 << 16 } else { 0 };
    let death_changed = (packed_h >> 16) != (st.sent_health >> 16);
    if connected
        && packed_h != st.sent_health
        && (now.wrapping_sub(st.last_health_sent) >= K_HEALTH_EVERY_MS || death_changed)
    {
        let h16 = hp as i16;
        let mut d = [0u8; K_HEALTH_BYTES];
        d[..2].copy_from_slice(&h16.to_le_bytes());
        d[2] = dead as u8;
        stage2::push_node(host, out, my_id as u16, wire::NODE_HEALTH, d.to_vec());
        st.sent_health = packed_h;
        st.last_health_sent = now;
    }
    if mirror {
        let mc = host.mirror_combat();
        mc.health = hp as i16;
        mc.dead = dead;
        mc.have_health = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage2::{Host as Stage2Host, MirrorVeh};
    use crate::wire;
    use std::collections::BTreeMap;

    struct Mock {
        me_valid: bool,
        weapon: Option<u32>,
        cam: [f32; 3],
        cam_rot: [f32; 3],
        my_id: i32,
        shared_shift: u32,
        logs: Vec<String>,
        items: Vec<wire::Item>,
        mirror_present: bool,
        mirror: MirrorCombat,
        stats: MirrorCombatStats,
        mirror_vehs: BTreeMap<u16, MirrorVeh>,
        dead: bool,
        health: i32,
        shooting: bool,
        sendable: BTreeMap<u32, u64>,
        sendable_calls: Vec<(u64, u32, u64)>,
        player: i32,
        free_aiming: bool,
        binocular: bool,
        every_ms: f64,
        every_calls: u32,
        held: u64,
        sync_out: syncreport::FrameOut,
        sync_calls: Vec<(u64, bool, syncreport::OwnShots, u32)>,
        blobs: Vec<(u8, Vec<u8>)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                me_valid: true,
                weapon: Some(0),
                cam: [1.0, 2.0, 3.0],
                cam_rot: [0.0, 0.0, 0.0],
                my_id: 7,
                shared_shift: 0,
                logs: Vec::new(),
                items: Vec::new(),
                mirror_present: false,
                mirror: MirrorCombat::default(),
                stats: MirrorCombatStats::default(),
                mirror_vehs: BTreeMap::new(),
                dead: false,
                health: 100,
                shooting: false,
                sendable: BTreeMap::new(),
                sendable_calls: Vec::new(),
                player: 3,
                free_aiming: false,
                binocular: false,
                every_ms: 100.0,
                every_calls: 0,
                held: 0,
                sync_out: syncreport::FrameOut::default(),
                sync_calls: Vec::new(),
                blobs: Vec::new(),
            }
        }
    }

    impl Stage2Host for Mock {
        fn me_valid(&mut self, _me: u64) -> bool {
            self.me_valid
        }
        fn current_ped_weapon(&mut self, _me: u64) -> Option<u32> {
            self.weapon
        }
        fn final_cam_coord(&mut self) -> [f32; 3] {
            self.cam
        }
        fn final_cam_rot(&mut self) -> [f32; 3] {
            self.cam_rot
        }
        fn push_item(&mut self, item: wire::Item) {
            self.items.push(item);
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            now as u32 + self.shared_shift
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn mirror_veh(&mut self, net: u16) -> &mut MirrorVeh {
            self.mirror_vehs.entry(net).or_insert_with(MirrorVeh::default)
        }
        fn push_sample(&mut self, _net: u16, _t: u32, _pose: wire::Pose, _cap: usize) -> bool {
            true
        }
        fn trafficsync_taken_by_us(&mut self, _veh: u64) {}
        fn vehicle_model_of(&mut self, _veh: u64) -> u64 {
            0
        }
        fn set_mission_entity(&mut self, _veh: u64) {}
        fn store_my_vehicle(&mut self, _local: u16, _veh: u64, _model: u64, _now: u64) {}
        fn claim_anew(&mut self, _local: u16) {}
    }

    impl Host for Mock {
        fn entity_dead(&mut self, _me: u64) -> bool {
            self.dead
        }
        fn entity_health(&mut self, _me: u64) -> i32 {
            self.health
        }
        fn ped_shooting(&mut self, _me: u64) -> bool {
            self.shooting
        }
        fn wsync_sendable(&mut self, me: u64, raw: u32, now: u64) -> u64 {
            self.sendable_calls.push((me, raw, now));
            self.sendable
                .get(&raw)
                .copied()
                .unwrap_or(u64::from(raw))
        }
        fn player_index(&mut self) -> i32 {
            self.player
        }
        fn player_free_aiming(&mut self, _player: i32) -> bool {
            self.free_aiming
        }
        fn binoculars_up(&mut self, _me: u64, _weapon: u64) -> bool {
            self.binocular
        }
        fn aim_every_ms(&mut self) -> f64 {
            self.every_calls += 1;
            self.every_ms
        }
        fn set_held_item(&mut self, item: u64) {
            self.held = item;
        }
        fn mirror_present(&mut self) -> bool {
            self.mirror_present
        }
        fn mirror_combat(&mut self) -> &mut MirrorCombat {
            &mut self.mirror
        }
        fn mirror_stats(&mut self) -> &mut MirrorCombatStats {
            &mut self.stats
        }
        fn syncrep_frame(
            &mut self,
            now: u64,
            connected: bool,
            shots: syncreport::OwnShots,
            aim_blips: u32,
        ) -> syncreport::FrameOut {
            self.sync_calls.push((now, connected, shots, aim_blips));
            self.sync_out.clone()
        }
        fn send_blob(&mut self, kind: u8, body: Vec<u8>) {
            self.blobs.push((kind, body));
        }
    }

    fn node_items(h: &Mock, node: u8) -> Vec<&wire::Item> {
        h.items
            .iter()
            .filter(|it| it.kind == wire::ITEM_NODE && it.node == node)
            .collect()
    }

    #[test]
    fn weapon_settles_aim_flags_and_node_payloads() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.weapon = Some(0x1234);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        assert_eq!(st.sent_weapon, aim::NO_SENT_WEAPON);
        assert_eq!(st.weapon_logged, 0);
        assert_eq!(h.sendable_calls, vec![(50, 0x1234, 1000)]);
        assert_eq!(h.held, 0);
        assert_eq!(node_items(&h, wire::NODE_WEAPON).len(), 0);

        send_combat_part(&mut h, &mut out, &mut st, 50, 1200);
        assert_eq!(st.own_weapon.out, 0x1234);
        assert_eq!(st.sent_weapon, 0x1234);
        assert_eq!(h.held, 0x1234);
        let nodes = node_items(&h, wire::NODE_WEAPON);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].net, 7);
        assert_eq!(nodes[0].data.len(), K_WEAPON_BYTES);
        assert_eq!(u64::from_le_bytes(nodes[0].data[..8].try_into().unwrap()), 0x1234);
        assert_eq!(nodes[0].data[8], 0);
        assert_eq!(h.logs, vec!["our weapon 0x0000000000001234"]);

        h.items.clear();
        h.logs.clear();
        h.free_aiming = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1300);
        assert_eq!(st.sent_weapon, 0x1234 | aim::WEAPON_AIM_BIT);
        assert_eq!(h.every_calls, 1);
        let nodes = node_items(&h, wire::NODE_WEAPON);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].data.len(), K_WEAPON_AIM_BYTES);
        assert_eq!(nodes[0].data[8], 1);
        let ax = f32::from_le_bytes(nodes[0].data[9..13].try_into().unwrap());
        let ay = f32::from_le_bytes(nodes[0].data[13..17].try_into().unwrap());
        let az = f32::from_le_bytes(nodes[0].data[17..21].try_into().unwrap());
        assert_eq!([ax, ay, az], [1.0, 62.0, 3.0]);
        assert_eq!(h.logs, vec!["our weapon 0x0000000000001234 (aiming)"]);

        h.items.clear();
        h.logs.clear();
        send_combat_part(&mut h, &mut out, &mut st, 50, 1310);
        assert_eq!(h.every_calls, 2);
        assert!(node_items(&h, wire::NODE_WEAPON).is_empty());
        assert!(h.logs.is_empty());

        send_combat_part(&mut h, &mut out, &mut st, 50, 1350);
        assert_eq!(h.every_calls, 3);
        assert_eq!(node_items(&h, wire::NODE_WEAPON).len(), 1);
        assert_eq!(st.weapon_logged, 3);

        h.items.clear();
        h.free_aiming = false;
        h.binocular = true;
        h.weapon = Some(0x1234);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1360);
        assert_eq!(h.every_calls, 4);
        assert!(node_items(&h, wire::NODE_WEAPON).is_empty());
        assert_eq!(st.sent_weapon, 0x1234 | aim::WEAPON_AIM_BIT);
    }

    #[test]
    fn dead_ped_owner_or_ped_change_resets_and_unknown_holds_aim_then_drops() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.weapon = Some(0x10);
        h.free_aiming = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1200);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1250);
        assert_eq!(st.sent_weapon, 0x10 | aim::WEAPON_AIM_BIT);
        assert!(st.own_aim.out);
        h.logs.clear();
        h.items.clear();

        h.weapon = None;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1300);
        assert_eq!(st.sent_weapon, 0x10 | aim::WEAPON_AIM_BIT);
        assert!(node_items(&h, wire::NODE_WEAPON).is_empty());

        h.weapon = None;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1751);
        assert_eq!(st.sent_weapon, 0x10);
        let nodes = node_items(&h, wire::NODE_WEAPON);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].data.len(), K_WEAPON_BYTES);
        assert_eq!(h.logs, vec!["our weapon 0x0000000000000010"]);
        h.items.clear();
        h.logs.clear();

        h.dead = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1800);
        assert_eq!(st.sent_weapon, aim::NO_SENT_WEAPON);
        assert_eq!(st.weapon_ped, 50);
        assert_eq!(st.weapon_owner, 7);
        assert_eq!(st.own_weapon.out, 0);
        assert_eq!(h.held, 0);
        assert!(node_items(&h, wire::NODE_WEAPON).is_empty());
        assert!(!st.own_aim.out);

        h.dead = false;
        h.free_aiming = false;
        h.weapon = Some(0x10);
        send_combat_part(&mut h, &mut out, &mut st, 50, 2000);
        assert_eq!(st.sent_weapon, aim::NO_SENT_WEAPON);
        send_combat_part(&mut h, &mut out, &mut st, 50, 2200);
        assert_eq!(st.sent_weapon, 0x10);

        h.logs.clear();
        h.items.clear();
        h.my_id = 8;
        send_combat_part(&mut h, &mut out, &mut st, 50, 2300);
        assert_eq!(st.sent_weapon, aim::NO_SENT_WEAPON);
        assert_eq!(st.weapon_owner, 8);

        send_combat_part(&mut h, &mut out, &mut st, 50, 2500);
        assert_eq!(st.sent_weapon, 0x10);
        h.my_id = 8;
        h.logs.clear();
        h.items.clear();
        send_combat_part(&mut h, &mut out, &mut st, 51, 2600);
        assert_eq!(st.sent_weapon, aim::NO_SENT_WEAPON);
        assert_eq!(st.weapon_ped, 51);
    }

    #[test]
    fn flips_log_once_a_minute_with_unsent_changes() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.weapon = Some(0xAAA);
        send_combat_part(&mut h, &mut out, &mut st, 50, 10);
        h.weapon = Some(0xBBB);
        send_combat_part(&mut h, &mut out, &mut st, 50, 20);
        h.weapon = Some(0xCCC);
        send_combat_part(&mut h, &mut out, &mut st, 50, 30);
        assert_eq!(st.own_weapon.flips, 2);
        assert_eq!(st.weapon_logged, 0);
        h.logs.clear();

        send_combat_part(&mut h, &mut out, &mut st, 50, 59999);
        assert!(!h.logs.iter().any(|l| l.starts_with("our weapon: ")));
        assert_eq!(st.flips_logged, 0);

        send_combat_part(&mut h, &mut out, &mut st, 50, 60000);
        assert_eq!(st.flips_logged, 2);
        let flips_logs: Vec<String> = h
            .logs
            .iter()
            .filter(|l| l.starts_with("our weapon: "))
            .cloned()
            .collect();
        assert_eq!(
            flips_logs,
            vec!["our weapon: 2 changes of the game's weapon that did not last 200 ms were not sent (held 0x00000CCC)"]
        );

        h.logs.clear();
        send_combat_part(&mut h, &mut out, &mut st, 50, 60001);
        assert!(!h.logs.iter().any(|l| l.starts_with("our weapon: ")));
        h.weapon = Some(0xDDD);
        send_combat_part(&mut h, &mut out, &mut st, 50, 60002);
        h.weapon = Some(0xEEE);
        send_combat_part(&mut h, &mut out, &mut st, 50, 60003);
        assert_eq!(st.own_weapon.flips, 3);
        h.logs.clear();
        send_combat_part(&mut h, &mut out, &mut st, 50, 120000);
        let flips_logs: Vec<String> = h
            .logs
            .iter()
            .filter(|l| l.starts_with("our weapon: "))
            .cloned()
            .collect();
        assert_eq!(
            flips_logs,
            vec!["our weapon: 1 changes of the game's weapon that did not last 200 ms were not sent (held 0x00000EEE)"]
        );
        assert_eq!(st.flips_logged, 3);
    }

    #[test]
    fn mirror_tracks_weapon_aim_history_and_stats() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.mirror_present = true;
        h.weapon = Some(0x200);
        h.free_aiming = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1200);
        assert_eq!(h.stats.weapon_changes, 1);
        assert_eq!(h.stats.aim_frames, 1);
        assert_eq!(h.mirror.weapon, 0x200);
        assert!(h.mirror.aiming);
        assert_eq!(h.mirror.aim_at, [1.0, 62.0, 3.0]);
        assert_eq!(h.mirror.aim_at_when, 1200);
        assert_eq!(h.mirror.aim_prev_when, 0);
        assert_eq!(
            h.logs,
            vec![
                "our weapon 0x0000000000000200 (aiming)",
                "autotest: weapon now 0x0000000000000200",
            ]
        );

        h.logs.clear();
        h.cam = [10.0, 20.0, 30.0];
        send_combat_part(&mut h, &mut out, &mut st, 50, 1250);
        assert_eq!(h.stats.weapon_changes, 1);
        assert_eq!(h.stats.aim_frames, 2);
        assert_eq!(h.mirror.aim_prev, [1.0, 62.0, 3.0]);
        assert_eq!(h.mirror.aim_prev_when, 1200);
        assert_eq!(h.mirror.aim_at, [10.0, 80.0, 30.0]);
        assert_eq!(h.mirror.aim_at_when, 1250);

        h.free_aiming = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1500);
        assert!(!h.mirror.aiming);
        assert_eq!(h.mirror.aim_prev_when, 0);
        assert_eq!(h.mirror.aim_at_when, 1250);

        h.weapon = Some(0x300);
        h.free_aiming = true;
        h.logs.clear();
        send_combat_part(&mut h, &mut out, &mut st, 50, 1600);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1800);
        assert_eq!(h.stats.weapon_changes, 2);
        assert_eq!(h.mirror.weapon, 0x300);
        assert_eq!(h.mirror.aim_at_when, 1800);
        assert_eq!(h.mirror.aim_prev_when, 0);
        assert!(h.logs.iter().any(|l| l == "autotest: weapon now 0x0000000000000300"));
    }

    #[test]
    fn shots_count_edges_respect_send_gap_and_log_cap() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.mirror_present = true;
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        assert!(h
            .items
            .iter()
            .all(|it| !(it.kind == wire::ITEM_EVENT && it.event == wire::EVENT_SHOOT)));
        assert!(st.own_shots.sent == 0);
        h.items.clear();
        h.logs.clear();
        h.shooting = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1050);
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1100);
        let evs: Vec<&wire::Item> = h
            .items
            .iter()
            .filter(|it| it.kind == wire::ITEM_EVENT && it.event == wire::EVENT_SHOOT)
            .collect();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].net, 7);
        assert_eq!(evs[0].t, 1100);
        assert_eq!(evs[0].data.len(), K_SHOT_BYTES);
        assert_eq!(evs[0].data[12], 1);
        assert_eq!(h.mirror.events.len(), 1);
        assert_eq!(
            h.mirror.events[0],
            MirrorEvent { t: 1100, kind: wire::EVENT_SHOOT, data: evs[0].data.clone() }
        );
        assert_eq!(h.stats.shots_out, 1);
        assert_eq!(st.own_shots.sent, 1);
        assert_eq!(st.own_shots.sent_new, 1);
        assert_eq!(st.own_shots.capped, 0);
        assert_eq!(st.last_shot_sent, 1100);
        assert_eq!(
            h.logs,
            vec!["shot: ours sent, at 1.0 62.0 3.0, 1 shot (1 so far)"]
        );

        h.logs.clear();
        h.items.clear();
        h.shooting = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1110);
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1120);
        assert_eq!(st.own_shots.capped, 1);
        assert_eq!(st.shot_count.pending, 1);
        assert!(h.items.is_empty());
        h.shooting = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1130);
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1140);
        assert_eq!(st.own_shots.capped, 2);
        assert_eq!(st.shot_count.pending, 2);
        h.shooting = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1150);
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1160);
        assert_eq!(st.own_shots.capped, 3);
        assert_eq!(st.shot_count.pending, 3);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1220);
        let evs: Vec<&wire::Item> = h
            .items
            .iter()
            .filter(|it| it.kind == wire::ITEM_EVENT && it.event == wire::EVENT_SHOOT)
            .collect();
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].data[12], 3);
        assert_eq!(st.own_shots.sent, 2);
        assert_eq!(st.own_shots.sent_new, 2);
        assert_eq!(h.stats.shots_out, 2);
        assert_eq!(h.mirror.events.len(), 2);
        assert_eq!(h.mirror.events[1].t, 1220);
        assert_eq!(
            h.logs,
            vec!["shot: ours sent, at 1.0 62.0 3.0, 3 shots (2 so far)"]
        );

        h.shooting = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1230);
        h.logs.clear();
        h.items.clear();
        for i in 0..20u64 {
            h.shooting = false;
            send_combat_part(&mut h, &mut out, &mut st, 50, 1300 + i * 300);
            h.shooting = true;
            send_combat_part(&mut h, &mut out, &mut st, 50, 1400 + i * 300);
        }
        let logs: Vec<String> = h
            .logs
            .iter()
            .filter(|l| l.starts_with("shot: ours sent"))
            .cloned()
            .collect();
        assert_eq!(logs.len(), 7);
        assert!(logs[0].ends_with("(3 so far)"));
        assert!(logs[5].ends_with("(8 so far)"));
        assert!(logs[6].ends_with("(16 so far)"));
        assert_eq!(st.own_shots.sent, 22);
        assert_eq!(h.stats.shots_out, 22);
        assert_eq!(h.mirror.events.len(), 22);
    }

    #[test]
    fn offline_shots_still_take_count_and_mirror_without_sending() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.my_id = -1;
        h.mirror_present = true;
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        h.shooting = false;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1050);
        h.shooting = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1100);
        assert!(h.items.is_empty());
        assert_eq!(st.own_shots.sent, 0);
        assert_eq!(st.own_shots.sent_new, 0);
        assert_eq!(st.own_shots.capped, 0);
        assert_eq!(h.mirror.events.len(), 1);
        assert_eq!(h.mirror.events[0].t, 1100);
        assert_eq!(st.last_shot_sent, 1100);
        assert_eq!(h.stats.shots_out, 1);
        assert_eq!(st.shot_count.pending, 0);
        assert!(h.logs.is_empty());
        assert_eq!(h.sync_calls.last().unwrap().1, false);
    }

    #[test]
    fn health_sends_on_250ms_or_death_change_and_updates_mirror() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        h.mirror_present = true;
        h.health = 100;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        let nodes = node_items(&h, wire::NODE_HEALTH);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].net, 7);
        assert_eq!(nodes[0].data, vec![100, 0, 0]);
        assert_eq!(st.sent_health, 100);
        assert_eq!(st.last_health_sent, 1000);
        assert_eq!(h.mirror.health, 100);
        assert!(!h.mirror.dead);
        assert!(h.mirror.have_health);

        h.items.clear();
        h.health = 99;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1100);
        assert!(node_items(&h, wire::NODE_HEALTH).is_empty());
        assert_eq!(h.mirror.health, 99);

        send_combat_part(&mut h, &mut out, &mut st, 50, 1250);
        let nodes = node_items(&h, wire::NODE_HEALTH);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].data, vec![99, 0, 0]);
        assert_eq!(st.last_health_sent, 1250);

        h.items.clear();
        h.health = 0;
        h.dead = true;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1300);
        let nodes = node_items(&h, wire::NODE_HEALTH);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].data, vec![0, 0, 1]);
        assert_eq!(st.sent_health, 0x1_0000);
        assert_eq!(st.last_health_sent, 1300);
        assert!(h.mirror.dead);
        assert_eq!(h.mirror.health, 0);

        h.items.clear();
        h.dead = false;
        h.health = 50;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1310);
        let nodes = node_items(&h, wire::NODE_HEALTH);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].data, vec![50, 0, 0]);
        assert_eq!(st.last_health_sent, 1310);

        h.items.clear();
        h.my_id = -1;
        h.health = 25;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1500);
        assert!(node_items(&h, wire::NODE_HEALTH).is_empty());
        assert_eq!(st.sent_health, 50);
        assert_eq!(h.mirror.health, 25);

        h.my_id = 7;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1510);
        assert!(node_items(&h, wire::NODE_HEALTH).is_empty());
        send_combat_part(&mut h, &mut out, &mut st, 50, 1560);
        let nodes = node_items(&h, wire::NODE_HEALTH);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].data, vec![25, 0, 0]);
    }

    #[test]
    fn syncrep_report_is_sent_before_logs_and_own_counts_forwarded() {
        let mut h = Mock::new();
        let mut out = stage2::OutState::new();
        let mut st = CombatState::new();
        st.own_shots = syncreport::OwnShots { sent: 4, sent_new: 2, capped: 1 };
        st.own_aim.blips = 3;
        h.free_aiming = true;
        h.weapon = Some(0x55);
        send_combat_part(&mut h, &mut out, &mut st, 50, 1000);
        h.sync_out = syncreport::FrameOut {
            report: Some(vec![1, 2, 3]),
            logs: vec!["sync: on: test".to_string(), "sync: ours: test".to_string()],
        };
        send_combat_part(&mut h, &mut out, &mut st, 50, 1200);
        assert_eq!(h.sync_calls.len(), 2);
        assert_eq!(h.sync_calls[1].0, 1200);
        assert_eq!(h.sync_calls[1].1, true);
        assert_eq!(
            h.sync_calls[1].2,
            syncreport::OwnShots { sent: 4, sent_new: 2, capped: 1 }
        );
        assert_eq!(h.sync_calls[1].3, st.own_aim.blips);
        assert_eq!(st.own_shots.sent_new, 0);
        assert_eq!(st.own_shots.sent, 4);
        assert_eq!(h.blobs, vec![(syncreport::KIND_SYNC_REPORT, vec![1, 2, 3])]);
        assert_eq!(
            h.logs[h.logs.len() - 2..].to_vec(),
            vec!["sync: on: test".to_string(), "sync: ours: test".to_string()]
        );

        h.blobs.clear();
        h.sync_out = syncreport::FrameOut { report: None, logs: vec![] };
        h.my_id = -2;
        send_combat_part(&mut h, &mut out, &mut st, 50, 1300);
        assert_eq!(h.sync_calls[2].1, false);
        assert_eq!(h.sync_calls[2].2.sent_new, 0);
        assert!(h.blobs.is_empty());
    }
}
