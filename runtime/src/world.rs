use std::collections::BTreeMap;
use vimp_proto::Pose as GamePose;
use vimp_wire::SnapshotEntry;

use crate::playback::PoseTimeline;

#[derive(Debug)]
pub struct RemotePlayer {
    pub net: u16,
    pub timeline: PoseTimeline,
    pub last_entry_time: u32,
    pub last_seen_local_ms: u64,
    pub samples_received: u64,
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
        let player = self.players.entry(entry.net).or_insert_with(|| RemotePlayer {
            net: entry.net,
            timeline: PoseTimeline::default(),
            last_entry_time: entry.time,
            last_seen_local_ms: now,
            samples_received: 0,
        });
        player.timeline.push(entry.time, entry.pose);
        player.last_entry_time = player.timeline.last_t().unwrap_or(entry.time);
        player.last_seen_local_ms = now;
        player.samples_received += 1;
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
}
