use crate::jitter;
use crate::remote_state;
use crate::wire;
use std::collections::{BTreeMap, VecDeque};

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn blend_reset(&mut self, net: u16);
    fn log(&mut self, line: String);
    fn clock_have(&mut self) -> bool;
    fn pass_gap(&mut self) -> u64;
    fn jitter_params(&mut self) -> jitter::Params;
    fn shared_now(&mut self, now: u64) -> u32;
}

#[derive(Clone, Debug)]
pub struct SnapshotRemote {
    pub name: String,
    pub owner: u16,
    pub left: bool,
    pub stale: bool,
    pub stale_since: u64,
    pub player_baseline_at: Option<u32>,
    pub samples: VecDeque<(u32, wire::Pose)>,
    pub events: VecDeque<(u32, u8, Vec<u8>)>,
    pub teleports: VecDeque<u32>,
    pub interval: jitter::Interval,
    pub pose_stats: remote_state::PoseStats,
    pub last_data: u64,
    pub next_spawn_try: u64,
    pub last_seen: u64,
    pub local_clock: bool,
}

impl Default for SnapshotRemote {
    fn default() -> Self {
        SnapshotRemote {
            name: String::new(),
            owner: 0,
            left: false,
            stale: false,
            stale_since: 0,
            player_baseline_at: None,
            samples: VecDeque::new(),
            events: VecDeque::new(),
            teleports: VecDeque::new(),
            interval: jitter::Interval::default(),
            pose_stats: remote_state::PoseStats::default(),
            last_data: 0,
            next_spawn_try: 0,
            last_seen: 0,
            local_clock: false,
        }
    }
}

#[derive(Default)]
pub struct SnapshotState {
    pub remotes: BTreeMap<u16, SnapshotRemote>,
    pub lateness: BTreeMap<u16, jitter::Lateness>,
}

pub fn apply_snapshot_entries<H: Host>(
    host: &mut H,
    st: &mut SnapshotState,
    entries: &[wire::QuantEntry],
    now: u64,
) {
    let my = host.my_id();
    let mut newer: Vec<u16> = Vec::new();
    for e in entries {
        let net = e.net;
        if i32::from(net) == my {
            continue;
        }
        let Some(rm) = st.remotes.get_mut(&net) else {
            continue;
        };
        if rm.left {
            continue;
        }
        if let Some(base) = rm.player_baseline_at {
            if wire::tdiff(e.t, base) < 0 {
                continue;
            }
        }
        if rm.stale {
            host.log(format!(
                "player {} ({}): news again after {} s: shown again",
                net,
                rm.name,
                now.wrapping_sub(rm.stale_since) / 1000
            ));
            rm.stale = false;
            rm.samples.clear();
            rm.events.clear();
            rm.teleports.clear();
            host.blend_reset(net);
            rm.next_spawn_try = now;
        }
        let fresh = remote_state::push_sample(
            &mut rm.samples,
            &mut rm.interval,
            &mut rm.pose_stats,
            &mut rm.last_data,
            now,
            e.t,
            e.pose,
            64,
        );
        rm.last_seen = now;
        if fresh
            && rm.samples.back().map(|s| s.0) == Some(e.t)
            && newer.len() < 32
            && !newer.contains(&net)
        {
            newer.push(net);
        }
    }
    if host.clock_have() {
        let params = host.jitter_params();
        if !jitter::own_stall(host.pass_gap(), &params) {
            let sn = host.shared_now(now);
            let window = params.window;
            for net in newer {
                let info = match st.remotes.get(&net) {
                    Some(rm) if !rm.local_clock => rm
                        .samples
                        .back()
                        .map(|s| (rm.owner, s.0)),
                    _ => None,
                };
                if let Some((owner, t)) = info {
                    let late = wire::tdiff(sn, t);
                    st.lateness
                        .entry(owner)
                        .or_default()
                        .add(late, now, window);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        clock_have: bool,
        pass_gap: u64,
        params: jitter::Params,
        shared: u32,
        calls: Vec<String>,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn blend_reset(&mut self, net: u16) {
            self.calls.push(format!("blend {}", net));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn clock_have(&mut self) -> bool {
            self.clock_have
        }
        fn pass_gap(&mut self) -> u64 {
            self.pass_gap
        }
        fn jitter_params(&mut self) -> jitter::Params {
            self.params
        }
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
    }

    fn mock() -> Mock {
        Mock {
            my_id: 7,
            clock_have: false,
            pass_gap: 0,
            params: jitter::Params::default(),
            shared: 500,
            calls: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn entry(net: u16, t: u32, tag: f32) -> wire::QuantEntry {
        let mut pose = wire::Pose::default();
        pose.pos = [tag, 0.0, 0.0];
        wire::QuantEntry { net, t, pose }
    }

    #[test]
    fn snapshot_skips_self_missing_left_and_pre_baseline_entries() {
        let mut h = mock();
        let mut st = SnapshotState::default();
        st.remotes.insert(7, SnapshotRemote::default());
        let mut left = SnapshotRemote::default();
        left.left = true;
        st.remotes.insert(10, left);
        let mut based = SnapshotRemote::default();
        based.player_baseline_at = Some(100);
        based.owner = 2;
        st.remotes.insert(11, based);
        let entries = [
            entry(7, 50, 1.0),
            entry(99, 50, 1.0),
            entry(10, 50, 1.0),
            entry(11, 99, 1.0),
            entry(11, 100, 2.0),
            entry(11, 101, 3.0),
        ];
        apply_snapshot_entries(&mut h, &mut st, &entries, 600);
        assert_eq!(st.remotes[&7].pose_stats.poses, 0);
        assert_eq!(st.remotes[&7].last_seen, 0);
        assert_eq!(st.remotes[&10].pose_stats.poses, 0);
        assert_eq!(st.remotes[&11].pose_stats.poses, 2);
        let times: Vec<u32> = st.remotes[&11].samples.iter().map(|s| s.0).collect();
        assert_eq!(times, vec![100, 101]);
        assert_eq!(st.remotes[&11].last_seen, 600);
        assert_eq!(st.remotes[&11].samples[0].1.pos, [2.0, 0.0, 0.0]);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn snapshot_inserts_samples_dedupes_and_updates_lateness() {
        let mut h = mock();
        h.clock_have = true;
        h.shared = 500;
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.owner = 3;
        rm.samples.push_back((100, wire::Pose::default()));
        st.remotes.insert(10, rm);
        let entries = [
            entry(10, 110, 1.0),
            entry(10, 105, 2.0),
            entry(10, 110, 9.0),
            entry(10, 120, 3.0),
        ];
        apply_snapshot_entries(&mut h, &mut st, &entries, 700);
        let times: Vec<u32> = st.remotes[&10].samples.iter().map(|s| s.0).collect();
        assert_eq!(times, vec![100, 105, 110, 120]);
        assert_eq!(st.remotes[&10].pose_stats.poses, 3);
        assert_eq!(st.remotes[&10].samples[2].1.pos, [1.0, 0.0, 0.0]);
        assert_eq!(st.remotes[&10].last_seen, 700);
        assert_eq!(st.remotes[&10].last_data, 700);
        assert_eq!(st.lateness[&3].last_at, 700);
        assert_eq!(st.lateness.len(), 1);
    }

    #[test]
    fn snapshot_stale_remote_logs_resets_and_pushes() {
        let mut h = mock();
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.name = "Bob".to_string();
        rm.owner = 4;
        rm.stale = true;
        rm.stale_since = 1000;
        rm.samples.push_back((200, wire::Pose::default()));
        rm.events.push_back((200, 4, vec![1]));
        rm.teleports.push_back(200);
        rm.next_spawn_try = 0;
        st.remotes.insert(10, rm);
        apply_snapshot_entries(&mut h, &mut st, &[entry(10, 100, 5.0)], 3500);
        let rm = &st.remotes[&10];
        assert!(!rm.stale);
        assert_eq!(
            h.logs,
            vec!["player 10 (Bob): news again after 2 s: shown again"]
        );
        assert_eq!(h.calls, vec!["blend 10"]);
        assert_eq!(rm.next_spawn_try, 3500);
        assert_eq!(rm.last_seen, 3500);
        assert!(rm.events.is_empty());
        assert!(rm.teleports.is_empty());
        assert_eq!(rm.samples.len(), 1);
        assert_eq!(rm.samples[0].0, 100);
        assert_eq!(rm.pose_stats.poses, 1);
    }

    #[test]
    fn snapshot_duplicate_does_not_feed_lateness() {
        let mut h = mock();
        h.clock_have = true;
        h.shared = 1000;
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.owner = 5;
        rm.samples.push_back((100, wire::Pose::default()));
        st.remotes.insert(12, rm);
        apply_snapshot_entries(&mut h, &mut st, &[entry(12, 100, 1.0)], 800);
        assert_eq!(st.remotes[&12].pose_stats.poses, 0);
        assert_eq!(st.remotes[&12].last_seen, 800);
        assert_eq!(st.remotes[&12].last_data, 800);
        assert!(st.lateness.is_empty());

        apply_snapshot_entries(&mut h, &mut st, &[entry(12, 101, 1.0)], 850);
        assert_eq!(st.lateness[&5].last_at, 850);
    }

    #[test]
    fn snapshot_lateness_requires_clock_unless_stalled_or_local_clock() {
        let entries = [entry(10, 50, 1.0)];

        let mut h = mock();
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.owner = 6;
        st.remotes.insert(10, rm);
        apply_snapshot_entries(&mut h, &mut st, &entries, 100);
        assert!(st.lateness.is_empty());

        let mut h = mock();
        h.clock_have = true;
        h.pass_gap = 151;
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.owner = 6;
        st.remotes.insert(10, rm);
        apply_snapshot_entries(&mut h, &mut st, &entries, 100);
        assert!(st.lateness.is_empty());

        let mut h = mock();
        h.clock_have = true;
        h.pass_gap = 150;
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.owner = 6;
        st.remotes.insert(10, rm);
        apply_snapshot_entries(&mut h, &mut st, &entries, 100);
        assert_eq!(st.lateness[&6].last_at, 100);

        let mut h = mock();
        h.clock_have = true;
        let mut st = SnapshotState::default();
        let mut rm = SnapshotRemote::default();
        rm.owner = 6;
        rm.local_clock = true;
        st.remotes.insert(10, rm);
        apply_snapshot_entries(&mut h, &mut st, &entries, 100);
        assert!(st.lateness.is_empty());
    }

    #[test]
    fn snapshot_newer_list_caps_at_32_and_groups_by_owner() {
        let mut h = mock();
        h.my_id = 500;
        h.clock_have = true;
        h.shared = 800;
        let mut st = SnapshotState::default();
        let mut entries = Vec::new();
        for i in 1..=33u16 {
            let mut rm = SnapshotRemote::default();
            rm.owner = 100 + i;
            st.remotes.insert(i, rm);
            entries.push(entry(i, 10 + u32::from(i), 1.0));
        }
        apply_snapshot_entries(&mut h, &mut st, &entries, 900);
        assert_eq!(st.lateness.len(), 32);
        assert!(st.lateness.contains_key(&101));
        assert!(st.lateness.contains_key(&132));
        assert!(!st.lateness.contains_key(&133));

        let mut h2 = mock();
        h2.clock_have = true;
        h2.shared = 100;
        let mut st2 = SnapshotState::default();
        let mut a = SnapshotRemote::default();
        a.owner = 9;
        let mut b = SnapshotRemote::default();
        b.owner = 9;
        st2.remotes.insert(20, a);
        st2.remotes.insert(21, b);
        apply_snapshot_entries(&mut h2, &mut st2, &[entry(20, 5, 1.0), entry(21, 6, 1.0)], 50);
        assert_eq!(st2.lateness.len(), 1);
        assert_eq!(st2.lateness[&9].last_at, 50);
    }
}
