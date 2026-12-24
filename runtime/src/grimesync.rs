use std::collections::BTreeMap;

use crate::grime;
use crate::wire::ENTITY_PLAYER;

pub const K_BLOOD_PACK: u32 = 0xFA2C_AD42;
pub const K_LINES: u32 = 40;

pub type Ped = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub stale: bool,
    pub dead: bool,
    pub ped: Ped,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Theirs {
    pub s: grime::State,
    pub have: bool,
    pub blood: grime::Blood,
    pub fire: grime::Fire,
    pub ped: Ped,
    pub wet_at: u64,
    pub said_wet: bool,
    pub said_bloody: bool,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn entity_exists(&mut self, entity: Ped) -> bool;
    fn entity_dead(&mut self, entity: Ped) -> bool;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn read_grime(&mut self, ped: Ped) -> Result<(f32, bool), ()>;
    fn is_on_fire(&mut self, ped: Ped) -> Result<bool, ()>;
    fn wet_copy(&mut self, ped: Ped, what: grime::WetDo, step: u8) -> bool;
    fn blood_copy(&mut self, ped: Ped, what: grime::BloodDo) -> bool;
    fn fire_copy(&mut self, ped: Ped, what: grime::FireDo) -> bool;
    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>);
    fn log(&mut self, line: String);
}

#[derive(Debug, Default)]
pub struct GrimeSync {
    pub theirs: BTreeMap<u16, Theirs>,
    pub sent: grime::Sender,
    pub broken: bool,
    pub fire_broken: bool,
    pub said: u32,
}

impl GrimeSync {
    pub fn new() -> Self {
        Self::default()
    }

    fn broke<H: Host>(host: &mut H, broken: &mut bool, what: &str) {
        if *broken {
            return;
        }
        *broken = true;
        host.log(format!(
            "grime: {} faulted (guarded): wet and bloody clothes are not shared",
            what
        ));
    }

    fn fire_broke<H: Host>(host: &mut H, broken: &mut bool, what: &str) {
        if !*broken {
            host.log(format!(
                "grime: {} faulted (guarded): players on fire are not shared",
                what
            ));
        }
        *broken = true;
    }

    pub fn ours<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if host.my_id() < 0
            || self.broken
            || !host.entity_exists(me)
            || host.entity_dead(me)
        {
            return;
        }
        let mut s = grime::State::default();
        match host.read_grime(me) {
            Ok((amount, bloody)) => {
                s.wet = grime::wet_step(amount);
                s.bloody = bloody;
            }
            Err(()) => {
                Self::broke(host, &mut self.broken, "reading our wetness or blood");
                return;
            }
        }
        if !self.fire_broken {
            match host.is_on_fire(me) {
                Ok(on) => s.on_fire = on,
                Err(()) => Self::fire_broke(host, &mut self.fire_broken, "reading whether we burn"),
            }
        }
        s.tells_fire = !self.fire_broken;
        if !self.sent.due(&s, now) {
            return;
        }
        let id = host.my_id() as u16;
        host.push_node(id, grime::NODE_GRIME, grime::write(&s));
        self.sent.done(&s, now);
    }

    pub fn theirs<H: Host>(&mut self, host: &mut H, now: u64) {
        let ids: Vec<u16> = self.theirs.keys().copied().collect();
        for id in ids {
            let Some(rm) = host.remote(id) else {
                self.theirs.remove(&id);
                continue;
            };
            if self.broken {
                continue;
            }
            let Some(t) = self.theirs.get_mut(&id) else {
                continue;
            };
            if !t.have
                || rm.kind != ENTITY_PLAYER
                || !rm.spawned
                || rm.stale
                || rm.dead
                || !host.entity_exists(rm.ped)
            {
                continue;
            }
            if t.ped != rm.ped {
                t.ped = rm.ped;
                t.wet_at = 0;
                t.blood.fresh();
                t.fire = grime::Fire::default();
            }
            let (wet, bloody) = match host.read_grime(rm.ped) {
                Ok(v) => v,
                Err(()) => {
                    Self::broke(host, &mut self.broken, "reading a copy's wetness or blood");
                    return;
                }
            };
            let w = grime::wet_fix(wet, t.s.wet);
            if w != grime::WetDo::None
                && (t.wet_at == 0 || now.wrapping_sub(t.wet_at) >= grime::K_FIX_MS)
            {
                t.wet_at = if now != 0 { now } else { 1 };
                if !host.wet_copy(rm.ped, w, t.s.wet) {
                    Self::broke(host, &mut self.broken, "wetting a copy");
                    return;
                }
            }
            let b = t.blood.step(bloody, now);
            if b != grime::BloodDo::None && !host.blood_copy(rm.ped, b) {
                Self::broke(
                    host,
                    &mut self.broken,
                    if b == grime::BloodDo::Clear {
                        "washing a copy's blood"
                    } else {
                        "putting blood on a copy"
                    },
                );
                return;
            }
            if self.fire_broken || !t.s.tells_fire {
                continue;
            }
            let burns = match host.is_on_fire(rm.ped) {
                Ok(v) => v,
                Err(()) => {
                    Self::fire_broke(host, &mut self.fire_broken, "reading whether a copy burns");
                    continue;
                }
            };
            let f = t.fire.step(t.s.on_fire, burns, now);
            if f == grime::FireDo::None {
                continue;
            }
            if !host.fire_copy(rm.ped, f) {
                Self::fire_broke(
                    host,
                    &mut self.fire_broken,
                    if f == grime::FireDo::Light {
                        "setting a copy on fire"
                    } else {
                        "putting a copy's fire out"
                    },
                );
                continue;
            }
            self.said = self.said.wrapping_add(1);
            if self.said <= K_LINES {
                host.log(format!(
                    "grime: player {} ({}): its copy is {}, as its player",
                    id,
                    rm.name,
                    if f == grime::FireDo::Light {
                        "set on fire"
                    } else {
                        "put out"
                    }
                ));
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        self.ours(host, me, now);
        self.theirs(host, now);
    }

    pub fn on_node<H: Host>(&mut self, host: &mut H, from: u16, node: u8, d: &[u8]) -> bool {
        if node != grime::NODE_GRIME {
            return false;
        }
        let Some(s) = grime::read(d) else {
            return true;
        };
        let t = self.theirs.entry(from).or_default();
        if s.wet != 0 && !t.said_wet {
            t.said_wet = true;
            host.log(format!(
                "grime: player {} is wet ({} of {}): its copy is wetted",
                from,
                s.wet,
                grime::K_WET_STEPS
            ));
        }
        if s.bloody && !t.said_bloody {
            t.said_bloody = true;
            host.log(format!(
                "grime: player {} is bloody: its copy is bloodied",
                from
            ));
        }
        t.s = s;
        t.have = true;
        t.blood.told(s.bloody);
        true
    }

    pub fn hello(&mut self) {
        self.sent = grime::Sender::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        id: i32,
        exists: BTreeMap<Ped, bool>,
        dead: BTreeMap<Ped, bool>,
        remotes: BTreeMap<u16, Remote>,
        reads: BTreeMap<Ped, Result<(f32, bool), ()>>,
        fires: BTreeMap<Ped, Result<bool, ()>>,
        fail_wet: BTreeMap<Ped, bool>,
        fail_blood: BTreeMap<Ped, bool>,
        fail_fire: BTreeMap<Ped, bool>,
        read_calls: Vec<Ped>,
        fire_read_calls: Vec<Ped>,
        wet_calls: Vec<(Ped, grime::WetDo, u8)>,
        blood_calls: Vec<(Ped, grime::BloodDo)>,
        fire_calls: Vec<(Ped, grime::FireDo)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                exists: BTreeMap::new(),
                dead: BTreeMap::new(),
                remotes: BTreeMap::new(),
                reads: BTreeMap::new(),
                fires: BTreeMap::new(),
                fail_wet: BTreeMap::new(),
                fail_blood: BTreeMap::new(),
                fail_fire: BTreeMap::new(),
                read_calls: Vec::new(),
                fire_read_calls: Vec::new(),
                wet_calls: Vec::new(),
                blood_calls: Vec::new(),
                fire_calls: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn remote(&mut self, id: u16, ped: Ped, name: &str) {
            self.remotes.insert(
                id,
                Remote {
                    kind: ENTITY_PLAYER,
                    spawned: true,
                    stale: false,
                    dead: false,
                    ped,
                    name: name.to_string(),
                },
            );
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn entity_exists(&mut self, entity: Ped) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }

        fn entity_dead(&mut self, entity: Ped) -> bool {
            self.dead.get(&entity).copied().unwrap_or(false)
        }

        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes.get(&net).cloned()
        }

        fn read_grime(&mut self, ped: Ped) -> Result<(f32, bool), ()> {
            self.read_calls.push(ped);
            self.reads
                .get(&ped)
                .copied()
                .unwrap_or(Ok((0.0, false)))
        }

        fn is_on_fire(&mut self, ped: Ped) -> Result<bool, ()> {
            self.fire_read_calls.push(ped);
            self.fires.get(&ped).copied().unwrap_or(Ok(false))
        }

        fn wet_copy(&mut self, ped: Ped, what: grime::WetDo, step: u8) -> bool {
            self.wet_calls.push((ped, what, step));
            !self.fail_wet.get(&ped).copied().unwrap_or(false)
        }

        fn blood_copy(&mut self, ped: Ped, what: grime::BloodDo) -> bool {
            self.blood_calls.push((ped, what));
            !self.fail_blood.get(&ped).copied().unwrap_or(false)
        }

        fn fire_copy(&mut self, ped: Ped, what: grime::FireDo) -> bool {
            self.fire_calls.push((ped, what));
            if self.fail_fire.get(&ped).copied().unwrap_or(false) {
                return false;
            }
            match what {
                grime::FireDo::Light => {
                    self.fires.insert(ped, Ok(true));
                }
                grime::FireDo::PutOut => {
                    self.fires.insert(ped, Ok(false));
                }
                grime::FireDo::None => {}
            }
            true
        }

        fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
            self.nodes.push((net, node, data));
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn ours_reads_sends_changes_and_fire_read_fault() {
        let me = 50;
        let mut host = Mock::new();
        host.id = 3;
        host.exists.insert(me, true);
        host.reads.insert(me, Ok((0.5, false)));
        host.fires.insert(me, Ok(false));
        let mut sync = GrimeSync::new();

        sync.ours(&mut host, me, 1000);
        assert_eq!(
            host.nodes,
            vec![(3, grime::NODE_GRIME, vec![8, 4])]
        );
        assert_eq!(host.read_calls, vec![me]);
        assert_eq!(host.fire_read_calls, vec![me]);

        host.reads.insert(me, Ok((0.8, false)));
        sync.ours(&mut host, me, 1200);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(host.read_calls, vec![me, me]);

        sync.ours(&mut host, me, 1500);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.nodes[1].2, vec![12, 4]);

        host.reads.insert(me, Ok((1.0, true)));
        host.fires.insert(me, Ok(true));
        sync.ours(&mut host, me, 1700);
        assert_eq!(host.nodes.len(), 2);
        sync.ours(&mut host, me, 2000);
        assert_eq!(host.nodes.len(), 3);
        assert_eq!(host.nodes[2].2, vec![15, 7]);

        host.reads.insert(me, Ok((0.0, false)));
        host.fires.insert(me, Ok(false));
        sync.ours(&mut host, me, 2500);
        assert_eq!(host.nodes.len(), 4);
        assert_eq!(host.nodes[3].2, vec![0, 4]);

        sync.ours(&mut host, me, 12500);
        assert_eq!(host.nodes.len(), 5);
        assert_eq!(host.nodes[4].2, vec![0, 4]);
        assert_eq!(sync.sent.sent_when, 12500);

        host.fires.insert(me, Err(()));
        let fire_reads = host.fire_read_calls.len();
        sync.ours(&mut host, me, 12600);
        assert!(sync.fire_broken);
        assert!(!sync.broken);
        assert_eq!(host.nodes.len(), 5);
        assert_eq!(
            host.logs,
            vec![
                "grime: reading whether we burn faulted (guarded): players on fire are not shared"
                    .to_string()
            ]
        );
        assert_eq!(host.fire_read_calls.len(), fire_reads + 1);

        sync.ours(&mut host, me, 12700);
        assert_eq!(host.nodes.len(), 5);
        assert_eq!(host.fire_read_calls.len(), fire_reads + 1);

        sync.ours(&mut host, me, 13000);
        assert_eq!(host.nodes.len(), 6);
        assert_eq!(host.nodes[5].2, vec![0, 0]);
        assert_eq!(host.fire_read_calls.len(), fire_reads + 1);
        assert_eq!(host.logs.len(), 1);

        host.reads.insert(me, Ok((1.0, true)));
        host.fires.insert(me, Ok(true));
        sync.ours(&mut host, me, 13500);
        assert_eq!(host.nodes.len(), 7);
        assert_eq!(host.nodes[6].2, vec![15, 1]);
        assert_eq!(host.fire_read_calls.len(), fire_reads + 1);

        host.reads.insert(me, Err(()));
        let reads = host.read_calls.len();
        sync.ours(&mut host, me, 14000);
        assert!(sync.broken);
        assert_eq!(host.read_calls.len(), reads + 1);
        assert_eq!(host.nodes.len(), 7);
        assert_eq!(host.fire_read_calls.len(), fire_reads + 1);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "grime: reading our wetness or blood faulted (guarded): wet and bloody clothes are not shared"
        );
        sync.ours(&mut host, me, 20000);
        assert_eq!(host.read_calls.len(), reads + 1);
        assert_eq!(host.nodes.len(), 7);
        assert_eq!(host.logs.len(), 2);
    }

    #[test]
    fn ours_gates_and_fire_broken_retry() {
        let me = 50;
        let mut host = Mock::new();
        host.id = -1;
        host.exists.insert(me, true);
        let mut sync = GrimeSync::new();
        sync.ours(&mut host, me, 1000);
        assert!(host.read_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert!(host.nodes.is_empty());

        host.id = 0;
        host.exists.insert(me, false);
        sync.ours(&mut host, me, 1000);
        assert!(host.read_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert!(host.nodes.is_empty());

        host.exists.insert(me, true);
        host.dead.insert(me, true);
        sync.ours(&mut host, me, 1000);
        assert!(host.read_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert!(host.nodes.is_empty());

        host.dead.insert(me, false);
        host.reads.insert(me, Err(()));
        sync.ours(&mut host, me, 1000);
        assert!(sync.broken);
        assert_eq!(host.read_calls, vec![me]);
        assert!(host.fire_read_calls.is_empty());
        assert!(host.nodes.is_empty());
        assert_eq!(
            host.logs,
            vec![
                "grime: reading our wetness or blood faulted (guarded): wet and bloody clothes are not shared"
                    .to_string()
            ]
        );
        host.reads.insert(me, Ok((0.5, false)));
        sync.ours(&mut host, me, 2000);
        assert_eq!(host.read_calls, vec![me]);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.id = 1;
        host.exists.insert(me, true);
        host.reads.insert(me, Ok((0.25, false)));
        host.fires.insert(me, Err(()));
        let mut sync = GrimeSync::new();
        sync.ours(&mut host, me, 1000);
        assert!(sync.fire_broken);
        assert!(!sync.broken);
        assert_eq!(host.nodes, vec![(1, grime::NODE_GRIME, vec![4, 0])]);
        assert_eq!(
            host.logs,
            vec![
                "grime: reading whether we burn faulted (guarded): players on fire are not shared"
                    .to_string()
            ]
        );
        assert_eq!(host.fire_read_calls, vec![me]);

        sync.ours(&mut host, me, 1100);
        sync.ours(&mut host, me, 1600);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(host.fire_read_calls.len(), 1);
        sync.ours(&mut host, me, 11000);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.nodes[1].2, vec![4, 0]);
        assert_eq!(host.fire_read_calls.len(), 1);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn theirs_wet_fix_cadence_clear_and_new_copy_reset() {
        let id = 7;
        let ped = 30;
        let mut host = Mock::new();
        host.remote(id, ped, "alice");
        host.exists.insert(ped, true);
        host.reads.insert(ped, Ok((0.0, false)));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 5,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        assert_eq!(
            host.logs,
            vec!["grime: player 7 is wet (5 of 15): its copy is wetted".to_string()]
        );
        assert_eq!(sync.theirs[&id].s.wet, 5);
        assert!(sync.theirs[&id].have);
        assert!(sync.theirs[&id].said_wet);
        assert!(!sync.theirs[&id].said_bloody);

        sync.theirs(&mut host, 1000);
        assert_eq!(sync.theirs[&id].ped, ped);
        assert_eq!(sync.theirs[&id].wet_at, 1000);
        assert_eq!(host.wet_calls, vec![(ped, grime::WetDo::Set, 5)]);
        assert!(host.blood_calls.is_empty());
        assert!(host.fire_calls.is_empty());
        assert_eq!(host.fire_read_calls, vec![ped]);
        assert_eq!(host.logs.len(), 1);

        sync.theirs(&mut host, 1500);
        assert_eq!(host.wet_calls.len(), 1);
        assert_eq!(sync.theirs[&id].wet_at, 1000);

        sync.theirs(&mut host, 2000);
        assert_eq!(host.wet_calls.len(), 2);
        assert_eq!(host.wet_calls[1], (ped, grime::WetDo::Set, 5));
        assert_eq!(sync.theirs[&id].wet_at, 2000);

        host.reads
            .insert(ped, Ok((grime::wet_amount(5) + 0.05, false)));
        sync.theirs(&mut host, 3500);
        assert_eq!(host.wet_calls.len(), 2);
        assert_eq!(sync.theirs[&id].wet_at, 2000);

        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        assert_eq!(host.logs.len(), 1);
        host.reads.insert(ped, Ok((0.5, false)));
        sync.theirs(&mut host, 4000);
        assert_eq!(
            host.wet_calls.last(),
            Some(&(ped, grime::WetDo::Clear, 0))
        );
        assert_eq!(host.wet_calls.len(), 3);
        assert_eq!(sync.theirs[&id].wet_at, 4000);

        sync.theirs(&mut host, 4500);
        assert_eq!(host.wet_calls.len(), 3);

        let ped2 = 31;
        host.remotes.get_mut(&id).unwrap().ped = ped2;
        host.exists.insert(ped2, true);
        host.reads.insert(ped2, Ok((0.0, false)));
        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 5,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        assert_eq!(host.logs.len(), 1);

        sync.theirs(&mut host, 4600);
        assert_eq!(sync.theirs[&id].ped, ped2);
        assert_eq!(sync.theirs[&id].wet_at, 4600);
        assert_eq!(
            host.wet_calls.last(),
            Some(&(ped2, grime::WetDo::Set, 5))
        );
        assert_eq!(host.wet_calls.len(), 4);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn theirs_blood_turns_apply_tries_and_wash() {
        let id = 8;
        let ped = 40;
        let mut host = Mock::new();
        host.remote(id, ped, "bob");
        host.exists.insert(ped, true);
        host.reads.insert(ped, Ok((0.0, false)));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: true,
                on_fire: false,
                tells_fire: false,
            })
        ));
        assert_eq!(
            host.logs,
            vec!["grime: player 8 is bloody: its copy is bloodied".to_string()]
        );
        assert!(sync.theirs[&id].blood.want);

        sync.theirs(&mut host, 1000);
        assert_eq!(host.blood_calls, vec![(ped, grime::BloodDo::Apply)]);
        assert_eq!(sync.theirs[&id].blood.tries, 1);
        assert_eq!(sync.theirs[&id].blood.tried_at, 1000);
        assert!(host.fire_read_calls.is_empty());

        sync.theirs(&mut host, 1500);
        assert_eq!(host.blood_calls.len(), 1);

        sync.theirs(&mut host, 6000);
        assert_eq!(host.blood_calls.len(), 2);
        assert_eq!(host.blood_calls[1], (ped, grime::BloodDo::Apply));
        assert_eq!(sync.theirs[&id].blood.tries, 2);
        assert_eq!(sync.theirs[&id].blood.tried_at, 6000);

        sync.theirs(&mut host, 12000);
        assert_eq!(host.blood_calls.len(), 2);

        host.reads.insert(ped, Ok((0.0, true)));
        sync.theirs(&mut host, 13000);
        assert_eq!(host.blood_calls.len(), 2);
        assert_eq!(sync.theirs[&id].blood.tries, 2);

        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: false,
            })
        ));
        assert_eq!(host.logs.len(), 1);
        assert!(sync.theirs[&id].blood.clear);
        assert!(!sync.theirs[&id].blood.want);

        sync.theirs(&mut host, 14000);
        assert_eq!(host.blood_calls.len(), 3);
        assert_eq!(host.blood_calls[2], (ped, grime::BloodDo::Clear));
        assert!(!sync.theirs[&id].blood.clear);
        assert_eq!(sync.theirs[&id].blood.tries, 2);

        sync.theirs(&mut host, 15000);
        assert_eq!(host.blood_calls.len(), 3);

        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: true,
                on_fire: false,
                tells_fire: false,
            })
        ));
        assert_eq!(sync.theirs[&id].blood.tries, 0);
        assert_eq!(sync.theirs[&id].blood.tried_at, 0);
        host.reads.insert(ped, Ok((0.0, false)));
        sync.theirs(&mut host, 16000);
        assert_eq!(host.blood_calls.len(), 4);
        assert_eq!(host.blood_calls[3], (ped, grime::BloodDo::Apply));
        assert_eq!(sync.theirs[&id].blood.tries, 1);
        assert_eq!(sync.theirs[&id].blood.tried_at, 16000);

        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: false,
            })
        ));
        assert!(sync.theirs[&id].blood.clear);
        sync.theirs(&mut host, 17000);
        assert_eq!(host.blood_calls.len(), 4);
        assert!(!sync.theirs[&id].blood.clear);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn theirs_fire_light_putout_alone_and_tells_fire() {
        let id = 9;
        let ped = 50;
        let mut host = Mock::new();
        host.remote(id, ped, "carol");
        host.exists.insert(ped, true);
        host.reads.insert(ped, Ok((0.0, false)));
        host.fires.insert(ped, Ok(false));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: true,
                tells_fire: true,
            })
        ));
        assert!(host.logs.is_empty());

        sync.theirs(&mut host, 1000);
        assert_eq!(host.fire_calls, vec![(ped, grime::FireDo::Light)]);
        assert_eq!(host.fire_read_calls, vec![ped]);
        assert_eq!(
            host.logs,
            vec!["grime: player 9 (carol): its copy is set on fire, as its player".to_string()]
        );
        assert_eq!(sync.said, 1);

        sync.theirs(&mut host, 1500);
        assert_eq!(host.fire_calls.len(), 1);
        assert_eq!(host.logs.len(), 1);

        host.fires.insert(ped, Ok(false));
        sync.theirs(&mut host, 2600);
        assert_eq!(host.fire_calls.len(), 2);
        assert_eq!(host.fire_calls[1], (ped, grime::FireDo::Light));
        assert_eq!(host.logs.len(), 2);
        assert_eq!(sync.said, 2);

        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        sync.theirs(&mut host, 3000);
        assert_eq!(host.fire_calls.len(), 3);
        assert_eq!(host.fire_calls[2], (ped, grime::FireDo::PutOut));
        assert_eq!(host.logs.len(), 3);
        assert_eq!(
            host.logs[2],
            "grime: player 9 (carol): its copy is put out, as its player"
        );
        assert_eq!(sync.said, 3);

        sync.theirs(&mut host, 3100);
        assert_eq!(host.fire_calls.len(), 3);

        host.fires.insert(ped, Ok(true));
        sync.theirs(&mut host, 4000);
        sync.theirs(&mut host, 5000);
        assert_eq!(host.fire_calls.len(), 3);
        sync.theirs(&mut host, 5500);
        assert_eq!(host.fire_calls.len(), 4);
        assert_eq!(host.fire_calls[3], (ped, grime::FireDo::PutOut));
        assert_eq!(host.logs.len(), 4);
        assert_eq!(
            host.logs[3],
            "grime: player 9 (carol): its copy is put out, as its player"
        );
        assert_eq!(sync.said, 4);

        sync.theirs(&mut host, 5600);
        assert_eq!(host.fire_calls.len(), 4);

        host.fires.insert(ped, Ok(false));
        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: true,
                tells_fire: false,
            })
        ));
        let reads = host.fire_read_calls.len();
        sync.theirs(&mut host, 6000);
        assert_eq!(host.fire_read_calls.len(), reads);
        assert_eq!(host.fire_calls.len(), 4);
        assert_eq!(host.logs.len(), 4);

        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: true,
                tells_fire: true,
            })
        ));
        sync.theirs(&mut host, 6100);
        assert_eq!(host.fire_calls.len(), 5);
        assert_eq!(host.fire_calls[4], (ped, grime::FireDo::Light));
        assert_eq!(host.logs.len(), 5);
        assert_eq!(sync.said, 5);
    }

    #[test]
    fn theirs_faults_and_on_node_latches() {
        let mut host = Mock::new();
        host.remote(7, 30, "a");
        host.exists.insert(30, true);
        host.reads.insert(30, Err(()));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            7,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 5,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        host.logs.clear();
        sync.theirs(&mut host, 1000);
        assert!(sync.broken);
        assert_eq!(sync.theirs[&7].ped, 30);
        assert_eq!(sync.theirs[&7].wet_at, 0);
        assert_eq!(sync.theirs[&7].blood, grime::Blood::default());
        assert_eq!(sync.theirs[&7].fire, grime::Fire::default());
        assert!(host.wet_calls.is_empty());
        assert!(host.blood_calls.is_empty());
        assert!(host.fire_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert_eq!(host.read_calls, vec![30]);
        assert_eq!(
            host.logs,
            vec![
                "grime: reading a copy's wetness or blood faulted (guarded): wet and bloody clothes are not shared"
                    .to_string()
            ]
        );
        sync.theirs(&mut host, 2000);
        assert_eq!(host.read_calls, vec![30]);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.remote(7, 30, "a");
        host.exists.insert(30, true);
        host.reads.insert(30, Ok((0.0, false)));
        host.fail_wet.insert(30, true);
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            7,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 5,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        host.logs.clear();
        sync.theirs(&mut host, 1000);
        assert!(sync.broken);
        assert_eq!(sync.theirs[&7].wet_at, 1000);
        assert_eq!(sync.theirs[&7].blood, grime::Blood::default());
        assert_eq!(host.wet_calls, vec![(30, grime::WetDo::Set, 5)]);
        assert!(host.blood_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert!(host.fire_calls.is_empty());
        assert_eq!(
            host.logs,
            vec![
                "grime: wetting a copy faulted (guarded): wet and bloody clothes are not shared"
                    .to_string()
            ]
        );

        let mut host = Mock::new();
        host.remote(8, 40, "b");
        host.exists.insert(40, true);
        host.reads.insert(40, Ok((0.0, false)));
        host.fail_blood.insert(40, true);
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            8,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: true,
                on_fire: false,
                tells_fire: false,
            })
        ));
        host.logs.clear();
        sync.theirs(&mut host, 1000);
        assert!(sync.broken);
        assert_eq!(sync.theirs[&8].blood.tries, 1);
        assert_eq!(sync.theirs[&8].blood.tried_at, 1000);
        assert_eq!(host.blood_calls, vec![(40, grime::BloodDo::Apply)]);
        assert!(host.fire_read_calls.is_empty());
        assert_eq!(
            host.logs,
            vec![
                "grime: putting blood on a copy faulted (guarded): wet and bloody clothes are not shared"
                    .to_string()
            ]
        );

        let mut host = Mock::new();
        host.remote(8, 40, "b");
        host.exists.insert(40, true);
        host.reads.insert(40, Ok((0.0, true)));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            8,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: false,
            })
        ));
        sync.theirs(&mut host, 1000);
        assert_eq!(sync.theirs[&8].ped, 40);
        assert!(sync.on_node(
            &mut host,
            8,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: true,
                on_fire: false,
                tells_fire: false,
            })
        ));
        assert!(sync.on_node(
            &mut host,
            8,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: false,
            })
        ));
        assert!(sync.theirs[&8].blood.clear);
        host.fail_blood.insert(40, true);
        host.logs.clear();
        sync.theirs(&mut host, 2000);
        assert!(sync.broken);
        assert!(!sync.theirs[&8].blood.clear);
        assert!(!sync.theirs[&8].blood.want);
        assert_eq!(host.blood_calls, vec![(40, grime::BloodDo::Clear)]);
        assert_eq!(
            host.logs,
            vec![
                "grime: washing a copy's blood faulted (guarded): wet and bloody clothes are not shared"
                    .to_string()
            ]
        );

        let mut host = Mock::new();
        host.remote(9, 50, "c");
        host.exists.insert(50, true);
        host.reads.insert(50, Ok((0.0, false)));
        host.fires.insert(50, Ok(false));
        host.fail_fire.insert(50, true);
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            9,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: true,
                tells_fire: true,
            })
        ));
        sync.theirs(&mut host, 1000);
        assert!(!sync.broken);
        assert!(sync.fire_broken);
        assert_eq!(host.fire_calls, vec![(50, grime::FireDo::Light)]);
        assert_eq!(host.fire_read_calls, vec![50]);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "grime: setting a copy on fire faulted (guarded): players on fire are not shared"
        );
        host.fail_fire.insert(50, false);
        host.fires.insert(50, Ok(false));
        sync.theirs(&mut host, 2000);
        assert_eq!(host.fire_read_calls.len(), 1);
        assert_eq!(host.fire_calls.len(), 1);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.remote(9, 50, "c");
        host.exists.insert(50, true);
        host.reads.insert(50, Ok((0.0, false)));
        host.fires.insert(50, Ok(true));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            9,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: false,
                tells_fire: true,
            })
        ));
        sync.theirs(&mut host, 1000);
        assert!(host.fire_calls.is_empty());
        host.fail_fire.insert(50, true);
        sync.theirs(&mut host, 2500);
        assert!(sync.fire_broken);
        assert!(!sync.broken);
        assert_eq!(host.fire_calls, vec![(50, grime::FireDo::PutOut)]);
        assert_eq!(
            host.logs,
            vec![
                "grime: putting a copy's fire out faulted (guarded): players on fire are not shared"
                    .to_string()
            ]
        );
        assert!(!sync.theirs[&9].fire.lit);

        let mut host = Mock::new();
        host.remote(10, 60, "e");
        host.exists.insert(60, true);
        host.reads.insert(60, Ok((0.0, false)));
        host.fires.insert(60, Err(()));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            10,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: true,
                tells_fire: true,
            })
        ));
        sync.theirs(&mut host, 1000);
        assert!(!sync.broken);
        assert!(sync.fire_broken);
        assert_eq!(host.fire_read_calls, vec![60]);
        assert!(host.fire_calls.is_empty());
        assert_eq!(
            host.logs,
            vec![
                "grime: reading whether a copy burns faulted (guarded): players on fire are not shared"
                    .to_string()
            ]
        );
        host.fires.insert(60, Ok(true));
        sync.theirs(&mut host, 2000);
        assert_eq!(host.fire_read_calls.len(), 1);
        assert!(host.fire_calls.is_empty());
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.remote(11, 70, "f");
        let mut sync = GrimeSync::new();
        assert!(!sync.on_node(
            &mut host,
            11,
            31,
            &grime::write(&grime::State {
                wet: 3,
                ..grime::State::default()
            })
        ));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(&mut host, 11, grime::NODE_GRIME, &[3]));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 3,
                ..grime::State::default()
            })
        ));
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "grime: player 11 is wet (3 of 15): its copy is wetted"
        );
        assert!(sync.theirs[&11].said_wet);
        assert!(!sync.theirs[&11].said_bloody);
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                ..grime::State::default()
            })
        ));
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 9,
                ..grime::State::default()
            })
        ));
        assert_eq!(host.logs.len(), 1);
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 9,
                bloody: true,
                ..grime::State::default()
            })
        ));
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "grime: player 11 is bloody: its copy is bloodied"
        );
        assert!(sync.theirs[&11].said_bloody);
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 9,
                bloody: false,
                ..grime::State::default()
            })
        ));
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 9,
                bloody: true,
                ..grime::State::default()
            })
        ));
        assert_eq!(host.logs.len(), 2);
        assert!(sync.on_node(
            &mut host,
            12,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 2,
                ..grime::State::default()
            })
        ));
        assert_eq!(host.logs.len(), 3);
        assert_eq!(
            host.logs[2],
            "grime: player 12 is wet (2 of 15): its copy is wetted"
        );
        sync.hello();
        assert!(sync.theirs.contains_key(&11));
        assert!(sync.on_node(
            &mut host,
            11,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 5,
                ..grime::State::default()
            })
        ));
        assert_eq!(host.logs.len(), 3);
    }

    #[test]
    fn cleanup_eligibility_hello_and_fire_log_cap() {
        let mut host = Mock::new();
        host.remote(2, 20, "two");
        host.remote(3, 30, "three");
        host.remotes.get_mut(&3).unwrap().kind = crate::wire::ENTITY_VEHICLE;
        host.remote(4, 40, "four");
        host.remotes.get_mut(&4).unwrap().spawned = false;
        host.remote(5, 50, "five");
        host.remotes.get_mut(&5).unwrap().stale = true;
        host.remote(6, 60, "six");
        host.remotes.get_mut(&6).unwrap().dead = true;
        host.remote(7, 70, "seven");
        for ped in [20, 30, 40, 50, 60] {
            host.exists.insert(ped, true);
        }
        host.exists.insert(70, false);
        let mut sync = GrimeSync::new();
        sync.theirs.insert(1, Theirs::default());
        sync.theirs.insert(
            2,
            Theirs {
                have: false,
                ..Theirs::default()
            },
        );
        for id in 3..=7u16 {
            sync.theirs.insert(
                id,
                Theirs {
                    have: true,
                    ..Theirs::default()
                },
            );
        }
        sync.theirs.insert(
            9,
            Theirs {
                have: true,
                ..Theirs::default()
            },
        );
        sync.theirs(&mut host, 1000);
        let keys: Vec<u16> = sync.theirs.keys().copied().collect();
        assert_eq!(keys, vec![2, 3, 4, 5, 6, 7]);
        assert!(host.read_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert!(host.wet_calls.is_empty());
        assert!(host.blood_calls.is_empty());
        assert!(host.fire_calls.is_empty());
        assert!(host.logs.is_empty());

        let mut host = Mock::new();
        host.remote(2, 20, "two");
        let mut sync = GrimeSync::new();
        sync.broken = true;
        sync.theirs.insert(1, Theirs::default());
        sync.theirs.insert(
            2,
            Theirs {
                have: true,
                ..Theirs::default()
            },
        );
        sync.theirs(&mut host, 1000);
        let keys: Vec<u16> = sync.theirs.keys().copied().collect();
        assert_eq!(keys, vec![2]);
        assert!(host.read_calls.is_empty());
        assert!(host.fire_read_calls.is_empty());
        assert!(host.logs.is_empty());

        let me = 50;
        let mut host = Mock::new();
        host.id = 1;
        host.exists.insert(me, true);
        host.reads.insert(me, Ok((0.5, false)));
        host.fires.insert(me, Ok(false));
        host.remote(7, 30, "alice");
        host.exists.insert(30, true);
        host.reads.insert(30, Ok((0.0, false)));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            7,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 5,
                bloody: false,
                on_fire: false,
                tells_fire: false,
            })
        ));
        sync.step(&mut host, me, 1000);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(host.nodes[0].2, vec![8, 4]);
        assert_eq!(host.wet_calls, vec![(30, grime::WetDo::Set, 5)]);
        assert_eq!(sync.sent.sent_when, 1000);

        let theirs_before = sync.theirs.clone();
        sync.hello();
        assert_eq!(sync.sent, grime::Sender::default());
        assert_eq!(sync.theirs, theirs_before);
        sync.step(&mut host, me, 1100);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.nodes[1].2, vec![8, 4]);
        assert_eq!(sync.sent.sent_when, 1100);
        assert_eq!(host.wet_calls.len(), 1);

        let mut sync = GrimeSync::new();
        sync.theirs.insert(7, Theirs::default());
        sync.broken = true;
        sync.fire_broken = true;
        sync.said = 7;
        let kept = sync.theirs.clone();
        sync.hello();
        assert_eq!(sync.theirs, kept);
        assert!(sync.broken);
        assert!(sync.fire_broken);
        assert_eq!(sync.said, 7);

        let id = 12;
        let ped = 70;
        let mut host = Mock::new();
        host.remote(id, ped, "dan");
        host.exists.insert(ped, true);
        host.reads.insert(ped, Ok((0.0, false)));
        host.fires.insert(ped, Ok(false));
        let mut sync = GrimeSync::new();
        assert!(sync.on_node(
            &mut host,
            id,
            grime::NODE_GRIME,
            &grime::write(&grime::State {
                wet: 0,
                bloody: false,
                on_fire: true,
                tells_fire: true,
            })
        ));
        for i in 0..45u64 {
            host.fires.insert(ped, Ok(false));
            sync.theirs(&mut host, 1000 + i * 1500);
        }
        assert_eq!(host.fire_calls.len(), 45);
        assert_eq!(host.logs.len(), 40);
        assert_eq!(sync.said, 45);
        assert_eq!(
            host.logs[0],
            "grime: player 12 (dan): its copy is set on fire, as its player"
        );
        assert_eq!(
            host.logs[39],
            "grime: player 12 (dan): its copy is set on fire, as its player"
        );
        let theirs_before = sync.theirs.clone();
        sync.hello();
        assert_eq!(sync.said, 45);
        assert_eq!(sync.theirs, theirs_before);
        host.fires.insert(ped, Ok(false));
        sync.theirs(&mut host, 1000 + 45 * 1500);
        assert_eq!(host.fire_calls.len(), 46);
        assert_eq!(sync.said, 46);
        assert_eq!(host.logs.len(), 40);
    }
}
