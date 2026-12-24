use std::collections::BTreeMap;

use crate::look;

pub const ENTITY_PLAYER: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theirs {
    pub on: bool,
    pub at: [f32; 3],
    pub said: bool,
}

impl Default for Theirs {
    fn default() -> Self {
        Theirs {
            on: false,
            at: [0.0; 3],
            said: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub stale: bool,
    pub ped: u64,
    pub dead: bool,
    pub veh_net: bool,
    pub aiming: bool,
}

pub trait Host {
    fn look_sync(&mut self) -> bool;
    fn my_id(&mut self) -> i32;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_dead(&mut self, entity: u64) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn ped_ragdoll(&mut self, ped: u64) -> bool;
    fn player_free_aiming(&mut self) -> bool;
    fn aim_point(&mut self) -> [f32; 3];
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn push_node(&mut self, from: u16, node: u8, data: Vec<u8>);
    fn remote(&mut self, id: u16) -> Option<Remote>;
    fn set_ik_target(&mut self, ped: u64, part: i32, at: [f32; 3]) -> bool;
    fn log(&mut self, line: &str);
}

#[derive(Debug, Default)]
pub struct State {
    pub theirs: BTreeMap<u16, Theirs>,
    pub sent: look::Sender,
    pub ik_broken: bool,
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn hello(&mut self) {
        self.sent = look::Sender::default();
    }

    pub fn ours<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if host.my_id() < 0 {
            return;
        }
        let mut on = false;
        let mut at = [0.0f32; 3];
        if host.look_sync()
            && host.entity_exists(me)
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me)
            && !host.ped_ragdoll(me)
            && !host.player_free_aiming()
        {
            at = host.aim_point();
            let pos = host.entity_coords(me);
            on = at[0].is_finite() && look::can_look(pos, host.entity_heading(me), at);
        }
        if self.sent.due(on, at, now) {
            let id = host.my_id() as u16;
            host.push_node(id, look::NODE_LOOK, look::write(on, at));
            self.sent.sent(on, at, now);
        }
    }

    pub fn theirs<H: Host>(&mut self, host: &mut H) {
        let ids: Vec<u16> = self.theirs.keys().copied().collect();
        for id in ids {
            let Some(rm) = host.remote(id) else {
                self.theirs.remove(&id);
                continue;
            };
            let Some(&t) = self.theirs.get(&id) else {
                continue;
            };
            let here = rm.kind == ENTITY_PLAYER
                && rm.spawned
                && !rm.stale
                && host.entity_exists(rm.ped);
            if host.look_sync()
                && here
                && t.on
                && !rm.dead
                && !rm.veh_net
                && !rm.aiming
                && !self.ik_broken
            {
                if !host.set_ik_target(rm.ped, look::IK_HEAD, t.at) {
                    self.ik_broken = true;
                    host.log("look: SET_IK_TARGET faulted (guarded): copies' heads are not turned");
                }
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        self.ours(host, me, now);
        self.theirs(host);
    }

    pub fn on_node<H: Host>(&mut self, host: &mut H, from: u16, node: u8, d: &[u8]) -> bool {
        if node != look::NODE_LOOK {
            return false;
        }
        let Some((on, at)) = look::read(d) else {
            return true;
        };
        let mut log = None;
        let t = self.theirs.entry(from).or_default();
        if on != t.on && !t.said {
            t.said = !on;
            log = Some(if on {
                format!(
                    "look: player {} looks where its camera points: its copy's head follows",
                    from
                )
            } else {
                format!("look: player {} looks ahead again", from)
            });
        }
        t.on = on;
        if on {
            t.at = at;
        }
        if let Some(line) = log {
            host.log(&line);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        sync: bool,
        id: i32,
        missing: Vec<u64>,
        dead: Vec<u64>,
        in_vehicle: bool,
        ragdoll: bool,
        aiming: bool,
        aim: [f32; 3],
        coords: [f32; 3],
        heading: f32,
        remotes: BTreeMap<u16, Remote>,
        ik_fail_ped: Option<u64>,
        ik_targets: Vec<(u64, i32, [f32; 3])>,
        pushed: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                sync: true,
                id: 7,
                missing: Vec::new(),
                dead: Vec::new(),
                in_vehicle: false,
                ragdoll: false,
                aiming: false,
                aim: [0.0, 60.0, 1.0],
                coords: [0.0, 0.0, 0.0],
                heading: 0.0,
                remotes: BTreeMap::new(),
                ik_fail_ped: None,
                ik_targets: Vec::new(),
                pushed: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn player(ped: u64) -> Remote {
            Remote {
                kind: ENTITY_PLAYER,
                spawned: true,
                stale: false,
                ped,
                dead: false,
                veh_net: false,
                aiming: false,
            }
        }
    }

    impl Host for Mock {
        fn look_sync(&mut self) -> bool {
            self.sync
        }
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            !self.missing.contains(&entity)
        }
        fn entity_dead(&mut self, entity: u64) -> bool {
            self.dead.contains(&entity)
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_vehicle
        }
        fn ped_ragdoll(&mut self, _ped: u64) -> bool {
            self.ragdoll
        }
        fn player_free_aiming(&mut self) -> bool {
            self.aiming
        }
        fn aim_point(&mut self) -> [f32; 3] {
            self.aim
        }
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            self.coords
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.heading
        }
        fn push_node(&mut self, from: u16, node: u8, data: Vec<u8>) {
            self.pushed.push((from, node, data));
        }
        fn remote(&mut self, id: u16) -> Option<Remote> {
            self.remotes.get(&id).copied()
        }
        fn set_ik_target(&mut self, ped: u64, part: i32, at: [f32; 3]) -> bool {
            if self.ik_fail_ped == Some(ped) {
                return false;
            }
            self.ik_targets.push((ped, part, at));
            true
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    const ME: u64 = 100;

    #[test]
    fn ours_gates_visibility_and_sends_node() {
        let mut host = Mock::new();
        let mut st = State::new();
        host.id = -1;
        st.ours(&mut host, ME, 0);
        assert!(host.pushed.is_empty());

        host.id = 7;
        host.missing = vec![ME];
        st.ours(&mut host, ME, 100);
        assert!(host.pushed.is_empty());

        host.missing.clear();
        st.ours(&mut host, ME, 200);
        assert_eq!(host.pushed.len(), 1);
        assert_eq!(host.pushed[0].0, 7);
        assert_eq!(host.pushed[0].1, look::NODE_LOOK);
        assert_eq!(host.pushed[0].2, look::write(true, [0.0, 60.0, 1.0]));
        assert!(look::read(&host.pushed[0].2).unwrap().0);

        host.pushed.clear();
        st.ours(&mut host, ME, 300);
        assert!(host.pushed.is_empty());
        host.aim = [3.0, 60.0, 1.0];
        st.ours(&mut host, ME, 350);
        assert!(host.pushed.is_empty());
        st.ours(&mut host, ME, 400);
        assert_eq!(host.pushed.len(), 1);
        assert_eq!(host.pushed[0].2, look::write(true, [3.0, 60.0, 1.0]));

        host.pushed.clear();
        host.aim = [3.1, 60.0, 1.0];
        st.ours(&mut host, ME, 500);
        assert!(host.pushed.is_empty());
        st.ours(&mut host, ME, 3400);
        assert_eq!(host.pushed.len(), 1);

        host.pushed.clear();
        host.sync = false;
        st.ours(&mut host, ME, 3500);
        assert_eq!(host.pushed.len(), 1);
        assert_eq!(host.pushed[0].2, look::write(false, [0.0; 3]));

        host.pushed.clear();
        host.sync = true;
        host.aim = [0.0, 60.0, 1.0];
        st.ours(&mut host, ME, 3600);
        assert_eq!(host.pushed.len(), 1);
        assert_eq!(host.pushed[0].2, look::write(true, [0.0, 60.0, 1.0]));

        let gates: Vec<Box<dyn Fn(&mut Mock)>> = vec![
            Box::new(|h| h.missing = vec![ME]),
            Box::new(|h| h.dead = vec![ME]),
            Box::new(|h| h.in_vehicle = true),
            Box::new(|h| h.ragdoll = true),
            Box::new(|h| h.aiming = true),
            Box::new(|h| h.aim = [f32::NAN, 0.0, 0.0]),
            Box::new(|h| h.aim = [0.0, -60.0, 0.0]),
        ];
        for (i, gate) in gates.iter().enumerate() {
            let mut h = Mock::new();
            let mut s = State::new();
            s.ours(&mut h, ME, 0);
            assert_eq!(h.pushed.len(), 1);
            gate(&mut h);
            h.pushed.clear();
            s.ours(&mut h, ME, 100);
            assert_eq!(h.pushed.len(), 1, "gate {}", i);
            assert_eq!(h.pushed[0].2, look::write(false, [0.0; 3]), "gate {}", i);
        }

        host.pushed.clear();
        host.id = 0x1_0007;
        st.hello();
        st.ours(&mut host, ME, 4300);
        assert_eq!(host.pushed[0].0, 7);
    }

    #[test]
    fn theirs_turns_only_eligible_copies_and_latches_fault() {
        let mut host = Mock::new();
        let mut st = State::new();
        let at = [10.0, 20.0, 30.0];
        let on_bytes = look::write(true, at);
        for id in 1..=10u16 {
            assert!(st.on_node(&mut host, id, look::NODE_LOOK, &on_bytes));
        }
        host.remotes.insert(1, Mock::player(1001));
        host.remotes.insert(3, Mock::player(1003));
        host.remotes.insert(4, Mock::player(1004));
        host.remotes.insert(5, Mock::player(1005));
        host.remotes.insert(6, Mock::player(1006));
        host.remotes.insert(7, Mock::player(1007));
        host.remotes.insert(8, Mock::player(1008));
        host.remotes.insert(9, Mock::player(1009));
        let mut non_player = Mock::player(1010);
        non_player.kind = 3;
        host.remotes.insert(10, non_player);
        host.remotes.get_mut(&4).unwrap().aiming = true;
        host.remotes.get_mut(&5).unwrap().dead = true;
        host.remotes.get_mut(&6).unwrap().veh_net = true;
        host.remotes.get_mut(&7).unwrap().stale = true;
        host.remotes.get_mut(&8).unwrap().spawned = false;
        host.missing = vec![1009];

        st.theirs(&mut host);
        assert_eq!(
            host.ik_targets,
            vec![(1001, look::IK_HEAD, at), (1003, look::IK_HEAD, at)]
        );
        assert!(!st.theirs.contains_key(&2));
        assert!(st.theirs.contains_key(&1));
        assert_eq!(st.theirs.len(), 9);

        host.sync = false;
        host.ik_targets.clear();
        st.theirs(&mut host);
        assert!(host.ik_targets.is_empty());

        host.sync = true;
        host.ik_fail_ped = Some(1001);
        host.ik_targets.clear();
        st.theirs(&mut host);
        assert!(st.ik_broken);
        assert_eq!(st.theirs.len(), 9);
        assert_eq!(host.logs.iter().filter(|l| l.contains("SET_IK_TARGET faulted")).count(), 1);
        assert!(host.ik_targets.is_empty());

        host.ik_fail_ped = None;
        host.remotes.remove(&3);
        st.theirs(&mut host);
        assert!(host.ik_targets.is_empty());
        assert_eq!(st.theirs.len(), 8);
        assert!(!st.theirs.contains_key(&3));
        assert_eq!(host.logs.iter().filter(|l| l.contains("SET_IK_TARGET faulted")).count(), 1);

        let mut host2 = Mock::new();
        let mut st2 = State::new();
        st2.on_node(&mut host2, 1, look::NODE_LOOK, &on_bytes);
        host2.remotes.insert(1, Mock::player(1001));
        host2.missing = vec![1001];
        st2.theirs(&mut host2);
        assert!(host2.ik_targets.is_empty());
        assert!(st2.theirs.contains_key(&1));
    }

    #[test]
    fn on_node_logs_first_start_and_stop_and_hello_resets_sender() {
        let mut host = Mock::new();
        let mut st = State::new();
        assert!(!st.on_node(&mut host, 3, 99, &[]));
        assert!(st.theirs.is_empty());

        assert!(st.on_node(&mut host, 3, look::NODE_LOOK, &[1, 0]));
        assert!(st.theirs.is_empty());

        let at = [1.0, 60.0, 2.0];
        assert!(st.on_node(&mut host, 3, look::NODE_LOOK, &look::write(true, at)));
        let t = st.theirs.get(&3).unwrap();
        assert!(t.on);
        assert_eq!(t.at, at);
        assert!(!t.said);
        assert_eq!(host.logs_with("look: player 3 looks where its camera points: its copy's head follows"), 1);

        let at2 = [0.0, 60.0, 0.0];
        assert!(st.on_node(&mut host, 3, look::NODE_LOOK, &look::write(true, at2)));
        assert_eq!(st.theirs.get(&3).unwrap().at, at2);
        assert_eq!(host.logs.len(), 1);

        let off = look::write(false, [0.0; 3]);
        assert!(st.on_node(&mut host, 3, look::NODE_LOOK, &off));
        let t = st.theirs.get(&3).unwrap();
        assert!(!t.on);
        assert!(t.said);
        assert_eq!(t.at, at2);
        assert_eq!(host.logs_with("look: player 3 looks ahead again"), 1);

        assert!(st.on_node(&mut host, 3, look::NODE_LOOK, &look::write(true, at)));
        assert!(st.theirs.get(&3).unwrap().said);
        assert!(st.on_node(&mut host, 3, look::NODE_LOOK, &off));
        assert_eq!(host.logs.len(), 2);

        st.on_node(&mut host, 4, look::NODE_LOOK, &look::write(true, at));
        assert_eq!(host.logs.len(), 3);
        assert_eq!(host.logs_with("look: player 4 looks where its camera points: its copy's head follows"), 1);

        st.sent.sent(true, at, 1234);
        st.theirs.insert(9, Theirs::default());
        st.hello();
        assert_eq!(st.sent.sent_when, 0);
        assert!(!st.sent.sent_on);
        assert_eq!(st.theirs.len(), 3);
    }

    impl Mock {
        fn logs_with(&self, needle: &str) -> usize {
            self.logs.iter().filter(|l| l.contains(needle)).count()
        }
    }
}
