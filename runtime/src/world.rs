use std::collections::BTreeMap;
use vimp_proto::{
    newer16, read_health, read_shot, read_vehicle, Pose as GamePose, ENTITY_PLAYER, EVENT_SHOOT,
    NODE_HEALTH, NODE_IDENTITY, NODE_TYPING, NODE_VEHICLE, NODE_WEAPON,
};
use vimp_wire::{Pose as WirePose, SnapshotEntry};

use crate::playback::PoseTimeline;

pub const MIRROR_ID: u16 = 0xFFFF;
pub const TYPING_SHOW_MS: u64 = 12_000;

fn read_f32_le(bytes: &[u8]) -> f32 {
    f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[derive(Debug)]
pub struct RemotePlayer {
    pub net: u16,
    pub owner: u16,
    pub kind: u8,
    pub name: String,
    pub timeline: PoseTimeline,
    pub last_entry_time: u32,
    pub last_seen_local_ms: u64,
    pub samples_received: u64,
    pub baseline_at: Option<u32>,
    pub nodes: BTreeMap<u8, (u16, Vec<u8>)>,
    pub typing_version: u16,
    pub have_health: bool,
    pub health: i16,
    pub dead: bool,
    pub aiming: bool,
    pub weapon: u64,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
    pub veh_net: u16,
    pub seat: i8,
    pub last_shot_local_ms: u64,
    pub typing_on: bool,
    pub typing_at: u64,
}

impl RemotePlayer {
    fn new(net: u16, owner: u16, kind: u8) -> Self {
        RemotePlayer {
            net,
            owner,
            kind,
            name: String::new(),
            timeline: PoseTimeline::default(),
            last_entry_time: 0,
            last_seen_local_ms: 0,
            samples_received: 0,
            baseline_at: None,
            nodes: BTreeMap::new(),
            typing_version: 0,
            have_health: false,
            health: 0,
            dead: false,
            aiming: false,
            weapon: 0,
            aim_at: [0.0; 3],
            aim_at_when: 0,
            aim_prev: [0.0; 3],
            aim_prev_when: 0,
            shot_at: [0.0; 3],
            shot_at_when: 0,
            veh_net: 0,
            seat: 0,
            last_shot_local_ms: 0,
            typing_on: false,
            typing_at: 0,
        }
    }

    pub fn spawned(&self) -> bool {
        !self.timeline.is_empty()
    }

    pub fn last_pose(&self) -> Option<GamePose> {
        self.timeline.last().map(|pose| pose.to_legacy())
    }

    pub fn typing_now(&self, now: u64) -> bool {
        self.typing_on && now >= self.typing_at && now.saturating_sub(self.typing_at) < TYPING_SHOW_MS
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemotePose {
    pub net: u16,
    pub pose: GamePose,
}

#[derive(Debug, Default)]
pub struct RemoteWorld {
    players: BTreeMap<u16, RemotePlayer>,
    pub timeout_ms: u64,
}

impl RemoteWorld {
    pub fn new(timeout_ms: u64) -> Self {
        RemoteWorld { players: BTreeMap::new(), timeout_ms }
    }

    pub fn apply_entry(&mut self, entry: SnapshotEntry, now: u64) {
        let player = self
            .players
            .entry(entry.net)
            .or_insert_with(|| RemotePlayer::new(entry.net, entry.net, ENTITY_PLAYER));
        player.timeline.push(entry.time, entry.pose);
        player.last_entry_time = player.timeline.last_t().unwrap_or(entry.time);
        player.last_seen_local_ms = now;
        player.samples_received += 1;
    }

    pub fn set_entity(&mut self, net: u16, owner: u16, kind: u8, now: u64) {
        let fresh = !self.players.contains_key(&net);
        let player = self
            .players
            .entry(net)
            .or_insert_with(|| RemotePlayer::new(net, owner, kind));
        let changed = player.owner != owner || player.kind != kind;
        player.owner = owner;
        player.kind = kind;
        if fresh || changed {
            player.last_seen_local_ms = now;
        }
    }

    pub fn apply_baseline(&mut self, net: u16, t: u32, pose: GamePose, now: u64) {
        let mut player = RemotePlayer::new(net, net, ENTITY_PLAYER);
        player.baseline_at = Some(t);
        player.timeline.push(t, WirePose::from_legacy(&pose));
        player.last_entry_time = t;
        player.last_seen_local_ms = now;
        player.samples_received = 1;
        self.players.insert(net, player);
    }

    pub fn apply_legacy_pose(&mut self, net: u16, t: u32, pose: GamePose, now: u64) -> bool {
        let Some(player) = self.players.get_mut(&net) else { return false };
        if player.baseline_at.is_some_and(|floor| (t.wrapping_sub(floor) as i32) < 0) {
            return false;
        }
        let pushed = player.timeline.push(t, WirePose::from_legacy(&pose));
        if pushed {
            player.last_entry_time = player.timeline.last_t().unwrap_or(t);
            player.samples_received += 1;
            player.last_seen_local_ms = now;
        }
        player.last_entry_time = player.timeline.last_t().unwrap_or(player.last_entry_time);
        pushed
    }

    pub fn apply_node(&mut self, net: u16, node: u8, version: u16, data: &[u8], now: u64) -> bool {
        let Some(player) = self.players.get_mut(&net) else { return false };
        if node == NODE_TYPING {
            if data.is_empty() || !newer16(version, player.typing_version) {
                return false;
            }
            player.typing_version = version;
            player.typing_on = data[0] == 1;
            player.typing_at = now;
            player.last_seen_local_ms = now;
            return true;
        }
        let take = player.nodes.get(&node).is_none_or(|(v, _)| newer16(version, *v));
        if !take {
            return false;
        }
        match node {
            NODE_IDENTITY => player.name = String::from_utf8_lossy(data).into_owned(),
            NODE_HEALTH => {
                if let Some((health, dead)) = read_health(data) {
                    player.have_health = true;
                    player.health = health;
                    player.dead = dead;
                }
            }
            NODE_WEAPON => {
                if data.len() >= 8 {
                    let weapon = u64::from_le_bytes(data[0..8].try_into().unwrap());
                    let aiming = data.len() > 8 && (data[8] & 1) != 0;
                    let continuing = player.aiming && aiming && player.weapon == weapon;
                    if !continuing {
                        player.aim_prev_when = 0;
                    }
                    if player.weapon != weapon {
                        player.aim_at_when = 0;
                    }
                    player.weapon = weapon;
                    player.aiming = aiming;
                    if aiming && data.len() >= 21 {
                        if continuing && player.aim_at_when != 0 {
                            player.aim_prev = player.aim_at;
                            player.aim_prev_when = player.aim_at_when;
                        }
                        player.aim_at = [
                            read_f32_le(&data[9..13]),
                            read_f32_le(&data[13..17]),
                            read_f32_le(&data[17..21]),
                        ];
                        player.aim_at_when = now;
                    }
                }
            }
            NODE_VEHICLE => {
                if let Some((veh, seat)) = read_vehicle(data) {
                    player.veh_net = veh;
                    player.seat = seat;
                }
            }
            _ => {}
        }
        player.nodes.insert(node, (version, data.to_vec()));
        player.last_seen_local_ms = now;
        true
    }

    pub fn apply_event(&mut self, net: u16, event: u8, data: &[u8], now: u64) -> bool {
        if event != EVENT_SHOOT {
            return false;
        }
        let Some(player) = self.players.get_mut(&net) else { return false };
        player.last_shot_local_ms = now;
        if let Some(at) = read_shot(data) {
            player.shot_at = at;
            player.shot_at_when = now;
        }
        player.last_seen_local_ms = now;
        true
    }

    pub fn remove_expired(&mut self, now: u64) -> Vec<u16> {
        let timeout = self.timeout_ms;
        let expired: Vec<u16> = self
            .players
            .iter()
            .filter(|(_, p)| now.saturating_sub(p.last_seen_local_ms) > timeout)
            .map(|(&net, _)| net)
            .collect();
        for net in &expired {
            self.players.remove(net);
        }
        expired
    }

    pub fn playback(&self, render_time: u32) -> Vec<RemotePose> {
        self.players
            .values()
            .filter_map(|player| {
                player
                    .timeline
                    .at(render_time)
                    .map(|pose| RemotePose { net: player.net, pose: pose.to_legacy() })
            })
            .collect()
    }

    pub fn get(&self, net: u16) -> Option<&RemotePlayer> {
        self.players.get(&net)
    }

    pub fn players(&self) -> impl Iterator<Item = &RemotePlayer> + '_ {
        self.players.values()
    }

    pub fn contains(&self, net: u16) -> bool {
        self.players.contains_key(&net)
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    pub fn forget(&mut self, net: u16) -> bool {
        self.players.remove(&net).is_some()
    }

    pub fn clear(&mut self) {
        self.players.clear();
    }

    pub fn nets(&self) -> impl Iterator<Item = u16> + '_ {
        self.players.keys().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_proto::{appearance, health, vehicle, weapon};
    use vimp_wire::Pose as WirePose;

    fn wire_pose(x: f32, heading_deg: f32) -> WirePose {
        WirePose {
            pos: [x, 5.0, 10.0],
            heading: heading_deg.to_radians(),
            vel: [2.0, 0.0, 0.0],
            flags: 1,
            rot: [0.0, 0.0],
        }
    }

    fn game_pose(x: f32) -> GamePose {
        GamePose { pos: [x, 5.0, 10.0], heading: 90.0, vel: [0.0; 3], flags: 0, rot: [0.0; 2], spin: None }
    }

    #[test]
    fn entries_build_timelines_and_play_back_game_poses() {
        let mut world = RemoteWorld::new(1000);
        world.apply_entry(SnapshotEntry { net: 7, time: 0, pose: wire_pose(0.0, 90.0) }, 100);
        world.apply_entry(SnapshotEntry { net: 7, time: 100, pose: wire_pose(10.0, 90.0) }, 150);
        assert_eq!(world.len(), 1);
        let player = world.get(7).unwrap();
        assert_eq!(player.samples_received, 2);
        assert_eq!(player.last_entry_time, 100);
        assert_eq!(player.last_seen_local_ms, 150);

        let at_mid = world.playback(50);
        assert_eq!(at_mid.len(), 1);
        assert_eq!(at_mid[0].net, 7);
        assert!((at_mid[0].pose.pos[0] - 5.0).abs() < 1e-5);
        assert!((at_mid[0].pose.heading - 90.0).abs() < 1e-3);
        assert_eq!(at_mid[0].pose.vel[0], 2.0);
        assert_eq!(at_mid[0].pose.flags, 1);
    }

    #[test]
    fn stale_entries_expire_after_timeout() {
        let mut world = RemoteWorld::new(1000);
        world.apply_entry(SnapshotEntry { net: 1, time: 0, pose: wire_pose(0.0, 0.0) }, 100);
        world.apply_entry(SnapshotEntry { net: 2, time: 0, pose: wire_pose(0.0, 0.0) }, 500);
        assert_eq!(world.remove_expired(1200), vec![1]);
        assert_eq!(world.len(), 1);
        assert!(world.contains(2));
        assert_eq!(world.remove_expired(2000), vec![2]);
        assert!(world.is_empty());
    }

    #[test]
    fn nodes_decode_metadata_health_weapon_vehicle_name_and_typing() {
        let mut world = RemoteWorld::new(1000);
        world.set_entity(9, 9, ENTITY_PLAYER, 10);
        assert!(world.apply_node(9, NODE_IDENTITY, 1, b"Ben", 10));
        assert!(world.apply_node(9, NODE_HEALTH, 1, &health(64, false), 10));
        assert!(world.apply_node(9, NODE_WEAPON, 1, &weapon(0x1234, true), 10));
        assert!(world.apply_node(9, NODE_VEHICLE, 1, &vehicle(77, -1), 10));
        assert!(world.apply_node(9, NODE_TYPING, 1, &[1], 100));
        let p = world.get(9).unwrap();
        assert_eq!(p.name, "Ben");
        assert!(p.have_health);
        assert_eq!(p.health, 64);
        assert!(!p.dead);
        assert_eq!((p.weapon, p.aiming), (0x1234, true));
        assert_eq!((p.veh_net, p.seat), (77, -1));
        assert!(p.typing_now(100));
        assert!(p.typing_now(11_099));
        assert!(p.typing_now(12_099));
        assert!(!p.typing_now(12_100));

        assert!(!world.apply_node(9, NODE_HEALTH, 1, &health(10, true), 20));
        assert!(!world.apply_node(9, NODE_TYPING, 1, &[0], 200));
        assert!(world.apply_node(9, NODE_TYPING, 2, &[0], 200));
        let p = world.get(9).unwrap();
        assert!(!p.typing_now(200));
        assert!(world.apply_node(9, NODE_HEALTH, 2, &health(10, true), 30));
        assert!(world.apply_node(9, NODE_WEAPON, 2, &weapon(0, false), 30));
        assert!(world.apply_node(9, NODE_VEHICLE, 2, &vehicle(0, 0), 30));
        assert!(world.apply_node(9, NODE_IDENTITY, 2, b"Ben2", 30));
        let p = world.get(9).unwrap();
        assert_eq!((p.health, p.dead), (10, true));
        assert_eq!((p.weapon, p.aiming), (0, false));
        assert_eq!((p.veh_net, p.seat), (0, 0));
        assert_eq!(p.name, "Ben2");
        assert!(p.nodes.contains_key(&NODE_WEAPON));
        assert!(!p.nodes.contains_key(&NODE_TYPING));
        assert!(!world.apply_node(9, NODE_TYPING, 2, &[], 40));
        assert!(!world.apply_node(404, NODE_HEALTH, 1, &health(5, false), 40));
        assert!(world.apply_node(9, vimp_proto::NODE_APPEARANCE, 1, &appearance(1, 2), 40));
    }

    #[test]
    fn legacy_poses_respect_baseline_floor_and_deduplicate() {
        let mut world = RemoteWorld::new(5000);
        world.apply_baseline(9, 1000, game_pose(7.0), 10);
        assert!(world.get(9).unwrap().spawned());
        assert!(!world.apply_legacy_pose(9, 900, game_pose(1.0), 20));
        assert!(!world.apply_legacy_pose(9, 1000, game_pose(7.0), 20));
        assert!(!world.apply_legacy_pose(9, 1000, game_pose(7.0), 20));
        assert!(world.apply_legacy_pose(9, 1100, game_pose(8.0), 30));
        let p = world.get(9).unwrap();
        assert_eq!(p.samples_received, 2);
        assert_eq!(p.last_entry_time, 1100);
        assert_eq!(p.last_seen_local_ms, 30);
        let at = world.playback(1000);
        assert_eq!(at.len(), 1);
        assert_eq!(at[0].pose.pos[0], 7.0);
    }

    fn weapon_with_aim(weapon: u64, aiming: bool, at: Option<[f32; 3]>) -> Vec<u8> {
        let mut data = weapon.to_le_bytes().to_vec();
        data.push(u8::from(aiming));
        if let Some(at) = at {
            for value in at {
                data.extend_from_slice(&value.to_le_bytes());
            }
        }
        data
    }

    #[test]
    fn weapon_nodes_track_aim_point_previous_and_clear_on_breaks() {
        let mut world = RemoteWorld::new(1000);
        world.set_entity(9, 9, ENTITY_PLAYER, 10);
        assert!(world.apply_node(9, NODE_WEAPON, 1, &weapon_with_aim(0x1234, true, Some([1.0, 2.0, 3.0])), 10));
        let p = world.get(9).unwrap();
        assert_eq!((p.weapon, p.aiming), (0x1234, true));
        assert_eq!(p.aim_at, [1.0, 2.0, 3.0]);
        assert_eq!((p.aim_at_when, p.aim_prev_when), (10, 0));
        assert_eq!(p.aim_prev, [0.0; 3]);

        assert!(world.apply_node(9, NODE_WEAPON, 2, &weapon_with_aim(0x1234, true, Some([4.0, 5.0, 6.0])), 90));
        let p = world.get(9).unwrap();
        assert_eq!(p.aim_at, [4.0, 5.0, 6.0]);
        assert_eq!((p.aim_at_when, p.aim_prev_when), (90, 10));
        assert_eq!(p.aim_prev, [1.0, 2.0, 3.0]);

        assert!(world.apply_node(9, NODE_WEAPON, 3, &weapon_with_aim(0x1234, false, None), 95));
        let p = world.get(9).unwrap();
        assert!(!p.aiming);
        assert_eq!((p.aim_at_when, p.aim_prev_when), (90, 0));

        assert!(world.apply_node(9, NODE_WEAPON, 4, &weapon_with_aim(0x5678, true, Some([7.0, 8.0, 9.0])), 100));
        let p = world.get(9).unwrap();
        assert_eq!(p.weapon, 0x5678);
        assert!(p.aiming);
        assert_eq!(p.aim_at, [7.0, 8.0, 9.0]);
        assert_eq!((p.aim_at_when, p.aim_prev_when), (100, 0));
        assert_eq!(p.aim_prev, [1.0, 2.0, 3.0]);

        assert!(world.apply_node(9, NODE_WEAPON, 5, &weapon_with_aim(0x5678, true, None), 110));
        let p = world.get(9).unwrap();
        assert_eq!(p.aim_at, [7.0, 8.0, 9.0]);
        assert_eq!(p.aim_at_when, 100);

        assert!(world.apply_node(9, NODE_WEAPON, 6, &[1, 2, 3], 120));
        let p = world.get(9).unwrap();
        assert_eq!((p.weapon, p.aiming), (0x5678, true));
    }

    #[test]
    fn events_stamp_shots_and_only_for_known_remotes() {
        let mut world = RemoteWorld::new(1000);
        assert!(!world.apply_event(9, EVENT_SHOOT, &vimp_proto::shot([1.0, 2.0, 3.0]), 50));
        world.set_entity(9, 9, ENTITY_PLAYER, 10);
        assert!(!world.apply_event(9, 1, &vimp_proto::shot([1.0, 2.0, 3.0]), 50));
        let p = world.get(9).unwrap();
        assert_eq!(p.last_shot_local_ms, 0);
        assert_eq!((p.shot_at, p.shot_at_when), ([0.0; 3], 0));
        assert!(world.apply_event(9, EVENT_SHOOT, &[], 50));
        let p = world.get(9).unwrap();
        assert_eq!(p.last_shot_local_ms, 50);
        assert_eq!((p.shot_at, p.shot_at_when), ([0.0; 3], 0));
        assert!(world.apply_event(9, EVENT_SHOOT, &vimp_proto::shot([7.0, 8.0, 9.0]), 60));
        let p = world.get(9).unwrap();
        assert_eq!(p.last_shot_local_ms, 60);
        assert_eq!((p.shot_at, p.shot_at_when), ([7.0, 8.0, 9.0], 60));
        assert!(world.apply_event(9, EVENT_SHOOT, &vimp_proto::shot_group([4.0, 5.0, 6.0], 3), 70));
        let p = world.get(9).unwrap();
        assert_eq!((p.shot_at, p.shot_at_when), ([4.0, 5.0, 6.0], 70));
    }
}
