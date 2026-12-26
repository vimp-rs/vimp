use crate::own_pose::{self, OwnPose};
use crate::pass_tick::{set_step, PassState};
use crate::server_apply::{self, ServerSyncState};

pub trait Host: own_pose::Host + server_apply::Host {
    fn probe(&mut self, me: u64, now: u64);
    fn ped_guard_init(&mut self, me: u64);
    fn melee_ours(&mut self, me: u64, now: u64);
    fn melee_guard(&mut self, me: u64, now: u64);
    fn melee_watch(&mut self, me: u64, now: u64);
    fn car_controls_ours(&mut self, me: u64, now: u64);
}

pub fn tick_pose<H: Host>(
    host: &mut H,
    state: &mut PassState,
    pose: &mut OwnPose,
    sync: &mut ServerSyncState,
    me: Option<u64>,
    now: u64,
) -> bool {
    set_step(state, "our pose");
    server_apply::apply_server_sync(host, sync, now);
    pose.pose_every = sync.pose_every;
    let sent = own_pose::own_pose_step(host, pose, me, now);
    if let Some(me) = me {
        host.probe(me, now);
        host.ped_guard_init(me);
        host.melee_ours(me, now);
        host.melee_guard(me, now);
        host.melee_watch(me, now);
        host.car_controls_ours(me, now);
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own_pose::Host as PoseHost;
    use crate::server_apply::Host as ApplyHost;
    use crate::server_sync::Host as SyncHost;
    use crate::wire::{self, Item, Pose};
    use std::collections::BTreeMap;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        items: Vec<Item>,
        msgs: Vec<Vec<u8>>,
        unsettles: Vec<u64>,
        mirror_events: Vec<(u32, u8)>,
        stages: Vec<(u64, u64)>,
        records: Vec<(u64, Pose, u64)>,
        feeds: Vec<(u64, Pose, u64)>,
        coords: [f32; 3],
        heading: f32,
        state_flags: u8,
        duck_out: u8,
        gait_out: u8,
        motion_out: u8,
        jumped: bool,
        my_id: i32,
        shared: u32,
        model: u64,
        stale: bool,
        send_real: bool,
        cfg_model: u64,
        sent_model: u64,
        node_version: u16,
        convars: BTreeMap<String, String>,
        voice_calls: usize,
        empty_calls: usize,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                items: Vec::new(),
                msgs: Vec::new(),
                unsettles: Vec::new(),
                mirror_events: Vec::new(),
                stages: Vec::new(),
                records: Vec::new(),
                feeds: Vec::new(),
                coords: [1.0, 2.0, 3.0],
                heading: 0.5,
                state_flags: 0,
                duck_out: 0,
                gait_out: 0,
                motion_out: 0,
                jumped: false,
                my_id: 5,
                shared: 100,
                model: 77,
                stale: false,
                send_real: true,
                cfg_model: 0,
                sent_model: 0,
                node_version: 0,
                convars: BTreeMap::new(),
                voice_calls: 0,
                empty_calls: 0,
            }
        }
    }

    impl SyncHost for Mock {
        fn server_convar(&mut self, name: &str) -> String {
            self.convars.get(name).cloned().unwrap_or_default()
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    impl ApplyHost for Mock {
        fn voice_follow_resources(&mut self) {
            self.voice_calls += 1;
            self.calls.push("voice".into());
        }
        fn empty_world(&mut self) {
            self.empty_calls += 1;
        }
    }

    impl PoseHost for Mock {
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            self.calls.push("coords".into());
            self.coords
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.calls.push("heading".into());
            self.heading
        }
        fn state_flags(&mut self, _me: u64) -> u8 {
            self.calls.push("state_flags".into());
            self.state_flags
        }
        fn duck_watch(&mut self, _me: u64, flags: u8, _now: u64) -> u8 {
            self.calls.push(format!("duck_watch {}", flags));
            self.duck_out
        }
        fn input_gait(&mut self, flags: u8, speed: f32, _now: u64) -> u8 {
            self.calls.push(format!("input_gait {} {:.4}", flags, speed));
            self.gait_out
        }
        fn our_motion(&mut self, _me: u64, flags: u8, vz: f32, _now: u64) -> (u8, bool) {
            self.calls.push(format!("our_motion {} {:.4}", flags, vz));
            (self.motion_out, self.jumped)
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
        fn push_item(&mut self, item: Item) {
            self.calls.push(format!("item {}", item.kind));
            self.items.push(item);
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
        fn unsettle_jump(&mut self, now: u64) {
            self.calls.push("unsettle".into());
            self.unsettles.push(now);
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.calls.push("send_msg".into());
            self.msgs.push(msg);
        }
        fn model_of(&mut self, _me: u64) -> u64 {
            self.calls.push("model_of".into());
            self.model
        }
        fn my_model_stale(&mut self) -> bool {
            self.stale
        }
        fn clear_my_model_stale(&mut self) {
            self.calls.push("clear_stale".into());
            self.stale = false;
        }
        fn send_real_model(&mut self) -> bool {
            self.send_real
        }
        fn cfg_model(&mut self) -> u64 {
            self.cfg_model
        }
        fn sent_model(&mut self) -> u64 {
            self.sent_model
        }
        fn set_sent_model(&mut self, model: u64) {
            self.calls.push(format!("sent_model {}", model));
            self.sent_model = model;
        }
        fn next_node_version(&mut self) -> u16 {
            self.node_version = self.node_version.wrapping_add(1);
            self.node_version
        }
        fn push_mirror_event(&mut self, now: u32, event: u8) {
            self.calls.push("mirror_event".into());
            self.mirror_events.push((now, event));
        }
        fn send_stage2(&mut self, me: u64, now: u64) {
            self.calls.push("stage2".into());
            self.stages.push((me, now));
        }
        fn record_pose(&mut self, now: u64, pose: &Pose, my_model: u64) {
            self.calls.push("record".into());
            self.records.push((now, *pose, my_model));
        }
        fn feed_mirror(&mut self, now: u64, pose: &Pose, my_model: u64) {
            self.calls.push("feed".into());
            self.feeds.push((now, *pose, my_model));
        }
    }

    impl Host for Mock {
        fn probe(&mut self, me: u64, now: u64) {
            self.calls.push(format!("probe {} {}", me, now));
        }
        fn ped_guard_init(&mut self, me: u64) {
            self.calls.push(format!("ped_guard_init {}", me));
        }
        fn melee_ours(&mut self, me: u64, now: u64) {
            self.calls.push(format!("melee_ours {} {}", me, now));
        }
        fn melee_guard(&mut self, me: u64, now: u64) {
            self.calls.push(format!("melee_guard {} {}", me, now));
        }
        fn melee_watch(&mut self, me: u64, now: u64) {
            self.calls.push(format!("melee_watch {} {}", me, now));
        }
        fn car_controls_ours(&mut self, me: u64, now: u64) {
            self.calls.push(format!("car_controls_ours {} {}", me, now));
        }
    }

    fn hook_tail(me: u64, now: u64) -> Vec<String> {
        vec![
            format!("probe {} {}", me, now),
            format!("ped_guard_init {}", me),
            format!("melee_ours {} {}", me, now),
            format!("melee_guard {} {}", me, now),
            format!("melee_watch {} {}", me, now),
            format!("car_controls_ours {} {}", me, now),
        ]
    }

    fn parse_move(msg: &[u8]) -> (u16, u32) {
        assert_eq!(&msg[..3], &[b'V', b'M', wire::MOVE]);
        let mut r = wire::Reader::new(&msg[3..]);
        let net = r.get_u16();
        let seq = r.get_u32();
        assert!(r.ok);
        (net, seq)
    }

    #[test]
    fn applies_server_sync_then_pose_then_me_hooks_in_order() {
        let mut h = Mock::new();
        h.convars.insert("vimp_delay_ms".into(), "120".into());
        let mut s = PassState::default();
        let mut pose = OwnPose::new();
        pose.pose_every = 1.0;
        let mut sync = ServerSyncState::default();
        assert!(tick_pose(&mut h, &mut s, &mut pose, &mut sync, Some(55), 1000));
        assert_eq!(s.step, "our pose");
        assert_eq!(sync.cfg.delay_ms, 120);
        assert_eq!(sync.sync_read_at, 2000);
        assert_eq!(
            h.logs[0],
            "sync: delay 120 ms (server's vimp_delay_ms; vimp.ini says 70)"
        );
        assert_eq!(pose.pose_every, sync.pose_every);
        assert_eq!(pose.pose_every, 1000.0 / 30.0);
        assert_eq!(pose.last_pose, 1000);
        assert!((pose.next_pose - (1000.0 + pose.pose_every / 2.0)).abs() < 1e-9);
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(parse_move(&h.msgs[0]), (5, 1));
        let voice = h.calls.iter().position(|c| c == "voice").unwrap();
        let coords = h.calls.iter().position(|c| c == "coords").unwrap();
        assert!(voice < coords);
        let total = h.calls.len();
        assert_eq!(&h.calls[total - 6..], hook_tail(55, 1000).as_slice());
    }

    #[test]
    fn not_due_skips_pose_but_runs_sync_and_hooks() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        let mut pose = OwnPose::new();
        let mut sync = ServerSyncState::default();
        assert!(tick_pose(&mut h, &mut s, &mut pose, &mut sync, Some(55), 1000));
        assert_eq!(h.msgs.len(), 1);
        let calls_after_first = h.calls.len();
        assert!(!tick_pose(&mut h, &mut s, &mut pose, &mut sync, Some(55), 1010));
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(pose.last_pose, 1000);
        assert_eq!(h.voice_calls, 1);
        assert!(h.calls[calls_after_first..].iter().all(|c| !c.starts_with("coords")));
        assert_eq!(
            &h.calls[h.calls.len() - 6..],
            hook_tail(55, 1010).as_slice()
        );
    }

    #[test]
    fn invalid_me_skips_pose_and_hooks_keeps_server_sync() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        let mut pose = OwnPose::new();
        let mut sync = ServerSyncState::default();
        assert!(!tick_pose(&mut h, &mut s, &mut pose, &mut sync, None, 1000));
        assert_eq!(s.step, "our pose");
        assert_eq!(h.voice_calls, 1);
        assert_eq!(sync.sync_read_at, 2000);
        assert_eq!(pose.next_pose, 0.0);
        assert_eq!(pose.last_pose, 0);
        assert!(h.msgs.is_empty());
        assert!(h.calls.iter().all(|c| c == "voice"));
    }

    #[test]
    fn pose_cadence_comes_from_the_sync_state_before_scheduling() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        let mut pose = OwnPose::new();
        pose.pose_every = 5.0;
        let mut sync = ServerSyncState::default();
        sync.pose_every = 20.0;
        tick_pose(&mut h, &mut s, &mut pose, &mut sync, Some(55), 500);
        assert_eq!(pose.pose_every, sync.pose_every);
        assert_eq!(pose.pose_every, 1000.0 / 30.0);
        assert!((pose.next_pose - (500.0 + pose.pose_every / 2.0)).abs() < 1e-9);
    }
}
