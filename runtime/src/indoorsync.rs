use std::collections::BTreeMap;

use crate::indoors::{self, Copy, Sender, NODE_INDOORS};
use crate::wire::ENTITY_PLAYER;

pub const K_ROOM_OF: u64 = 0x14AD_5039_F891_B91F;
pub const K_INTERIOR_AT: u64 = 0xA3B9_6F8F_322C_9361;
pub const K_VALID: u64 = 0xA608_6093_FE83_E4CE;
pub const K_READY: u64 = 0x2BA2_4037_6BEA_9F2D;
pub const K_PUT_IN: u64 = 0xB368_96BA_43D6_5676;
pub const K_PUT_OUT: u64 = 0x4035_EC57_5E89_D2A4;
pub const K_STEP_MS: u64 = 200;
pub const K_LINES: i32 = 40;

pub type Ped = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub stale: bool,
    pub dead: bool,
    pub veh_net: u16,
    pub ped: Ped,
    pub name: String,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn entity_exists(&mut self, ped: Ped) -> bool;
    fn entity_dead(&mut self, ped: Ped) -> bool;
    fn in_vehicle(&mut self, ped: Ped) -> bool;
    fn read_room(&mut self, ped: Ped) -> Result<u32, ()>;
    fn copy_interior(&mut self, ped: Ped) -> Result<i32, ()>;
    fn put_copy(&mut self, ped: Ped, interior: i32) -> bool;
    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>);
    fn log(&mut self, line: String);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Theirs {
    pub c: Copy,
    pub ped: Ped,
}

#[derive(Debug, Default)]
pub struct IndoorsSync {
    pub theirs: BTreeMap<u16, Theirs>,
    pub sent: Sender,
    pub next_at: u64,
    pub broken: bool,
    pub lines: i32,
}

impl IndoorsSync {
    pub fn new() -> Self {
        Self::default()
    }

    fn broke<H: Host>(&mut self, host: &mut H, what: &str) {
        if !self.broken {
            host.log(format!(
                "indoors: {} faulted (guarded): rooms are not shared",
                what
            ));
        }
        self.broken = true;
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        let id = host.my_id();
        if self.broken || id < 0 || now < self.next_at {
            return;
        }
        self.next_at = now + K_STEP_MS;
        if host.entity_exists(me) && !host.entity_dead(me) && !host.in_vehicle(me) {
            let room = match host.read_room(me) {
                Ok(room) => room,
                Err(()) => {
                    self.broke(host, "reading our room");
                    return;
                }
            };
            if self.sent.step(room, now) {
                host.push_node(id as u16, NODE_INDOORS, indoors::write(room));
                self.lines += 1;
                if self.lines <= K_LINES {
                    if room != 0 {
                        host.log(format!("indoors: we are in room 0x{:08X}; sent", room));
                    } else {
                        host.log(format!(
                            "indoors: we are outside (0x{:08X}); sent",
                            room
                        ));
                    }
                }
            }
        }
        self.theirs_step(host, now);
    }

    fn theirs_step<H: Host>(&mut self, host: &mut H, now: u64) {
        let keys: Vec<u16> = self.theirs.keys().copied().collect();
        for net in keys {
            let Some(rm) = host.remote(net) else {
                self.theirs.remove(&net);
                continue;
            };
            if rm.kind != ENTITY_PLAYER
                || !rm.spawned
                || rm.stale
                || rm.dead
                || rm.veh_net != 0
                || !host.entity_exists(rm.ped)
            {
                continue;
            }
            {
                let t = self.theirs.get_mut(&net).unwrap();
                if t.ped != rm.ped {
                    t.ped = rm.ped;
                    let want = t.c.want;
                    t.c = Copy::default();
                    t.c.want = want;
                }
            }
            let have = match host.read_room(rm.ped) {
                Ok(room) => room,
                Err(()) => {
                    self.broke(host, "reading a copy's room");
                    return;
                }
            };
            let want_now = self.theirs[&net].c.want;
            if have == want_now {
                let t = self.theirs.get_mut(&net).unwrap();
                t.c.step(have, have != 0, now);
                continue;
            }
            let interior = match host.copy_interior(rm.ped) {
                Ok(interior) => interior,
                Err(()) => {
                    self.broke(host, "reading the interior at a copy");
                    return;
                }
            };
            let what = {
                let t = self.theirs.get_mut(&net).unwrap();
                t.c.step(have, interior != 0, now)
            };
            if what == indoors::Do::None {
                continue;
            }
            let target = if what == indoors::Do::PutIn {
                interior
            } else {
                0
            };
            if !host.put_copy(rm.ped, target) {
                self.broke(host, "putting a copy in or out");
                return;
            }
            self.lines += 1;
            if self.lines <= K_LINES {
                let t = &self.theirs[&net];
                host.log(format!(
                    "indoors: player {} ({}) is in room 0x{:08X}, its copy in 0x{:08X}: put {} (try {})",
                    net,
                    rm.name,
                    t.c.want,
                    have,
                    if what == indoors::Do::PutIn {
                        "in"
                    } else {
                        "out"
                    },
                    t.c.tries
                ));
            }
        }
    }

    pub fn on_node(&mut self, from: u16, node: u8, d: &[u8]) -> bool {
        if node != NODE_INDOORS {
            return false;
        }
        if let Some(room) = indoors::read(d) {
            self.theirs.entry(from).or_default().c.told(room);
        }
        true
    }

    pub fn hello(&mut self) {
        self.sent = Sender::default();
        self.theirs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        id: i32,
        remotes: BTreeMap<u16, Remote>,
        exists: BTreeMap<Ped, bool>,
        dead: BTreeMap<Ped, bool>,
        in_veh: BTreeMap<Ped, bool>,
        rooms: BTreeMap<Ped, Result<u32, ()>>,
        interiors: BTreeMap<Ped, Result<i32, ()>>,
        put_ok: bool,
        puts: Vec<(Ped, i32)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                remotes: BTreeMap::new(),
                exists: BTreeMap::new(),
                dead: BTreeMap::new(),
                in_veh: BTreeMap::new(),
                rooms: BTreeMap::new(),
                interiors: BTreeMap::new(),
                put_ok: true,
                puts: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn add_remote(&mut self, net: u16, ped: Ped, name: &str) -> Remote {
            let rm = Remote {
                kind: ENTITY_PLAYER,
                spawned: true,
                stale: false,
                dead: false,
                veh_net: 0,
                ped,
                name: name.to_string(),
            };
            self.remotes.insert(net, rm.clone());
            self.exists.insert(ped, true);
            self
                .rooms
                .entry(ped)
                .or_insert(Ok(0));
            self
                .interiors
                .entry(ped)
                .or_insert(Ok(0));
            rm
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes.get(&net).cloned()
        }

        fn entity_exists(&mut self, ped: Ped) -> bool {
            self.exists.get(&ped).copied().unwrap_or(false)
        }

        fn entity_dead(&mut self, ped: Ped) -> bool {
            self.dead.get(&ped).copied().unwrap_or(false)
        }

        fn in_vehicle(&mut self, ped: Ped) -> bool {
            self.in_veh.get(&ped).copied().unwrap_or(false)
        }

        fn read_room(&mut self, ped: Ped) -> Result<u32, ()> {
            self.rooms.get(&ped).copied().unwrap_or(Ok(0))
        }

        fn copy_interior(&mut self, ped: Ped) -> Result<i32, ()> {
            self.interiors.get(&ped).copied().unwrap_or(Ok(0))
        }

        fn put_copy(&mut self, ped: Ped, interior: i32) -> bool {
            if !self.put_ok {
                return false;
            }
            self.puts.push((ped, interior));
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
    fn own_room_settle_cadence_and_hello_restart() {
        let mut host = Mock::new();
        let me = 7;
        host.exists.insert(me, true);
        host.rooms.insert(me, Ok(0xABCD));
        let mut sync = IndoorsSync::default();
        sync.step(&mut host, me, 100);
        assert_eq!(sync.next_at, 300);
        sync.step(&mut host, me, 300);
        sync.step(&mut host, me, 400);
        assert!(host.nodes.is_empty());
        sync.step(&mut host, me, 500);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(
            host.nodes[0],
            (1, NODE_INDOORS, indoors::write(0xABCD))
        );
        assert_eq!(host.logs[0], "indoors: we are in room 0x0000ABCD; sent");
        sync.step(&mut host, me, 700);
        assert_eq!(host.nodes.len(), 1);
        host.rooms.insert(me, Ok(0));
        sync.step(&mut host, me, 900);
        sync.step(&mut host, me, 1100);
        assert_eq!(host.nodes.len(), 1);
        sync.step(&mut host, me, 1300);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.nodes[1], (1, NODE_INDOORS, indoors::write(0)));
        assert_eq!(
            host.logs[1],
            "indoors: we are outside (0x00000000); sent"
        );
        sync.hello();
        assert_eq!(sync.sent, Sender::default());
        sync.next_at = 0;
        sync.step(&mut host, me, 1400);
        sync.step(&mut host, me, 1600);
        sync.step(&mut host, me, 1800);
        assert_eq!(host.nodes.len(), 3);
        host.in_veh.insert(me, true);
        sync.next_at = 0;
        host.rooms.insert(me, Ok(0x99));
        sync.step(&mut host, me, 2000);
        sync.step(&mut host, me, 2400);
        assert_eq!(host.nodes.len(), 3);
        host.id = -1;
        sync.next_at = 0;
        sync.step(&mut host, me, 3000);
        assert_eq!(sync.next_at, 0);
    }

    #[test]
    fn theirs_puts_in_out_filters_and_ped_reset() {
        let mut host = Mock::new();
        let mut sync = IndoorsSync::default();
        assert!(!sync.on_node(9, 99, &[]));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(9, NODE_INDOORS, &[1, 2]));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(9, NODE_INDOORS, &indoors::write(0x11)));
        assert_eq!(sync.theirs[&9].c.want, 0x11);
        host.add_remote(9, 100, "bob");
        host.rooms.insert(100, Ok(0));
        host.interiors.insert(100, Ok(0x55));
        sync.step(&mut host, 9999, 1000);
        assert!(host.puts.is_empty());
        sync.step(&mut host, 9999, 2000);
        assert_eq!(host.puts, vec![(100, 0x55)]);
        assert_eq!(
            host.logs[0],
            "indoors: player 9 (bob) is in room 0x00000011, its copy in 0x00000000: put in (try 1)"
        );
        assert_eq!(sync.theirs[&9].c.tries, 1);

        host.remotes.get_mut(&9).unwrap().veh_net = 3;
        host.puts.clear();
        sync.theirs.get_mut(&9).unwrap().c = Copy { want: 0x22, ..Copy::default() };
        sync.theirs.get_mut(&9).unwrap().c.told(0x22);
        sync.step(&mut host, 9999, 4000);
        assert!(host.puts.is_empty());
        host.remotes.get_mut(&9).unwrap().veh_net = 0;
        host.remotes.get_mut(&9).unwrap().stale = true;
        sync.step(&mut host, 9999, 6000);
        assert!(host.puts.is_empty());

        host.remotes.get_mut(&9).unwrap().stale = false;
        host.add_remote(9, 101, "carol");
        host.rooms.insert(101, Ok(0x22));
        {
            let t = sync.theirs.get_mut(&9).unwrap();
            t.c.tries = 2;
            t.c.wrong_at = 77;
            t.c.tried_at = 88;
        }
        sync.step(&mut host, 9999, 8000);
        let t = &sync.theirs[&9];
        assert_eq!(t.ped, 101);
        assert_eq!(t.c.want, 0x22);
        assert_eq!(t.c.tries, 0);
        assert_eq!(t.c.wrong_at, 0);
        assert_eq!(t.c.tried_at, 0);

        {
            let c = &mut sync.theirs.get_mut(&9).unwrap().c;
            c.want = 0x33;
            c.wrong_at = 0;
            c.tried_at = 0;
            c.tries = 0;
        }
        host.remotes.remove(&9);
        sync.step(&mut host, 9999, 10000);
        assert!(sync.theirs.is_empty());
    }

    #[test]
    fn copy_put_out_and_fault_latches() {
        let mut host = Mock::new();
        let mut sync = IndoorsSync::default();
        assert!(sync.on_node(4, NODE_INDOORS, &indoors::write(0)));
        host.add_remote(4, 50, "dan");
        host.rooms.insert(50, Ok(0x77));
        host.interiors.insert(50, Ok(0));
        sync.step(&mut host, 9999, 1000);
        sync.step(&mut host, 9999, 2100);
        assert_eq!(host.puts, vec![(50, 0)]);
        assert_eq!(
            host.logs[0],
            "indoors: player 4 (dan) is in room 0x00000000, its copy in 0x00000077: put out (try 1)"
        );

        let mut h1 = Mock::new();
        h1.exists.insert(7, true);
        h1.rooms.insert(7, Err(()));
        let mut s1 = IndoorsSync::default();
        s1.step(&mut h1, 7, 100);
        assert!(s1.broken);
        assert_eq!(
            h1.logs,
            vec!["indoors: reading our room faulted (guarded): rooms are not shared"]
        );
        s1.next_at = 0;
        s1.step(&mut h1, 7, 1000);
        assert_eq!(h1.logs.len(), 1);

        let mut h2 = Mock::new();
        let mut s2 = IndoorsSync::default();
        s2.on_node(5, NODE_INDOORS, &indoors::write(0x44));
        h2.add_remote(5, 60, "eve");
        h2.rooms.insert(60, Err(()));
        s2.step(&mut h2, 9999, 100);
        assert!(s2.broken);
        assert_eq!(
            h2.logs,
            vec!["indoors: reading a copy's room faulted (guarded): rooms are not shared"]
        );

        let mut h3 = Mock::new();
        let mut s3 = IndoorsSync::default();
        s3.on_node(5, NODE_INDOORS, &indoors::write(0x44));
        h3.add_remote(5, 60, "eve");
        h3.interiors.insert(60, Err(()));
        s3.step(&mut h3, 9999, 100);
        assert!(s3.broken);
        assert_eq!(
            h3.logs,
            vec!["indoors: reading the interior at a copy faulted (guarded): rooms are not shared"]
        );

        let mut h4 = Mock::new();
        let mut s4 = IndoorsSync::default();
        s4.on_node(5, NODE_INDOORS, &indoors::write(0x44));
        h4.add_remote(5, 60, "eve");
        h4.interiors.insert(60, Ok(10));
        h4.put_ok = false;
        s4.step(&mut h4, 9999, 100);
        s4.step(&mut h4, 9999, 1200);
        assert!(s4.broken);
        assert_eq!(
            h4.logs,
            vec!["indoors: putting a copy in or out faulted (guarded): rooms are not shared"]
        );

        s1.hello();
        assert!(s1.theirs.is_empty());
        assert_eq!(s1.sent, Sender::default());
    }
}
