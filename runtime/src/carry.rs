use std::collections::BTreeMap;

pub const NODE_CARRY: u8 = 12;
pub const K_CHECK_MS: u64 = 100;
pub const K_HOLD_MS: u64 = 600;
pub const K_RETRY_MS: u64 = 1000;
pub const K_NEAR_M: f32 = 3.0;
pub const K_WRAP: f32 = 6.2831853;
pub const FIRST_BROKEN_LINE: &str = "carry: _GET_FIRST_ENTITY_PED_IS_CARRYING faulted (guarded): what we carry is read from what is attached to us";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Node {
    pub net: u16,
    pub off: [f32; 3],
    pub rot: [f32; 3],
}

pub fn write(n: &Node) -> Vec<u8> {
    let mut d = Vec::with_capacity(26);
    d.extend_from_slice(&n.net.to_le_bytes());
    for v in n.off {
        d.extend_from_slice(&v.to_le_bytes());
    }
    for v in n.rot {
        d.extend_from_slice(&v.to_le_bytes());
    }
    d
}

pub fn read(d: &[u8]) -> Option<Node> {
    if d.len() < 2 {
        return None;
    }
    let mut n = Node {
        net: u16::from_le_bytes([d[0], d[1]]),
        off: [0.0; 3],
        rot: [0.0; 3],
    };
    if d.len() >= 26 {
        for i in 0..3 {
            let at = 2 + i * 4;
            n.off[i] = f32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
        }
        for i in 0..3 {
            let at = 14 + i * 4;
            n.rot[i] = f32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
        }
    }
    Some(n)
}

pub fn often(n: u32) -> bool {
    n <= 8 || (n & (n - 1)) == 0
}

pub fn remainder(x: f32, y: f32) -> f32 {
    x - (x / y).round_ties_even() * y
}

pub fn held(carry_sync: bool, valid: bool, is_attached: bool) -> bool {
    carry_sync && valid && is_attached
}

pub fn near_attached(pos_me: [f32; 3], pos_p: [f32; 3], attached: bool) -> bool {
    let dx = pos_p[0] - pos_me[0];
    let dy = pos_p[1] - pos_me[1];
    dx.hypot(dy) < K_NEAR_M && attached
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ours {
    pub last_check: u64,
    pub since: u64,
    pub seen: u16,
    pub sent: u16,
    pub first_broken: bool,
    pub said: bool,
    pub sends: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OursSend {
    pub node: Node,
    pub bytes: Vec<u8>,
    pub log: String,
    pub carrying: bool,
}

impl Ours {
    pub fn mark_first_broken(&mut self) -> bool {
        if self.first_broken {
            false
        } else {
            self.first_broken = true;
            true
        }
    }

    pub fn step<F>(
        &mut self,
        now: u64,
        carried: u16,
        sample: F,
    ) -> Option<OursSend>
    where
        F: FnOnce(u16) -> Option<([f32; 3], [f32; 3])>,
    {
        if now.wrapping_sub(self.last_check) < K_CHECK_MS {
            return None;
        }
        self.last_check = now;
        if carried != self.seen {
            self.seen = carried;
            self.since = now;
        }
        if self.seen == self.sent
            || (self.seen != 0 && now.wrapping_sub(self.since) < K_HOLD_MS)
        {
            return None;
        }
        let mut node = Node {
            net: self.seen,
            off: [0.0; 3],
            rot: [0.0; 3],
        };
        if self.seen != 0 {
            let (off, rot) = sample(self.seen)?;
            node.off = off;
            node.rot = [rot[0], rot[1], remainder(rot[2], K_WRAP)];
        }
        let bytes = write(&node);
        self.sends += 1;
        let log = if self.seen != 0 {
            format!(
                "carry: we carry person {} (at {:.2} {:.2} {:.2} from us); sent",
                self.seen, node.off[0], node.off[1], node.off[2]
            )
        } else {
            format!("carry: we let person {} go; sent", self.sent)
        };
        self.sent = self.seen;
        Some(OursSend {
            node,
            bytes,
            log,
            carrying: self.seen != 0,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CarrierStatus {
    pub present: bool,
    pub ready: bool,
    pub ped: u64,
}

pub trait Host {
    fn carrier(&mut self, carrier: u16) -> CarrierStatus;
    fn person_of(&mut self, net: u16) -> Option<u64>;
    fn player_ped(&mut self) -> u64;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn attached_to(&mut self, a: u64, b: u64) -> bool;
    fn attach(&mut self, person: u64, to: u64, node: &Node) -> bool;
    fn detach(&mut self, person: u64);
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Held {
    pub n: Node,
    pub person: u64,
    pub to: u64,
    pub attached: bool,
    pub missed: bool,
    pub tried_at: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Theirs {
    pub held: BTreeMap<u16, Held>,
    pub attaches: u32,
    pub attach_fails: u32,
}

impl Theirs {
    pub fn release_copy<H: Host>(h: &mut Held, host: &mut H) {
        if h.attached
            && h.person != 0
            && h.to != 0
            && host.entity_exists(h.person)
            && host.entity_exists(h.to)
            && host.attached_to(h.person, h.to)
        {
            host.detach(h.person);
        }
        h.attached = false;
        h.person = 0;
        h.to = 0;
        h.tried_at = 0;
    }

    pub fn forget_carrier<H: Host>(&mut self, carrier: u16, host: &mut H) {
        if let Some(h) = self.held.remove(&carrier) {
            let mut copy = h;
            Self::release_copy(&mut copy, host);
        }
    }

    pub fn on_node<H: Host>(&mut self, carrier: u16, d: &[u8], host: &mut H) -> Option<String> {
        let n = read(d)?;
        let cs = host.carrier(carrier);
        if n.net == 0 || !cs.present {
            self.forget_carrier(carrier, host);
            return None;
        }
        let other = match self.held.get(&carrier) {
            Some(h) => n.net != h.n.net,
            None => true,
        };
        let h = self.held.entry(carrier).or_default();
        if other {
            Self::release_copy(h, host);
        }
        h.n = n;
        h.missed = false;
        if other {
            Some(format!(
                "carry: player {} carries person {}",
                carrier, n.net
            ))
        } else {
            None
        }
    }

    pub fn step<H: Host>(&mut self, now: u64, host: &mut H) -> Vec<String> {
        let mut logs = Vec::new();
        let keys: Vec<u16> = self.held.keys().copied().collect();
        for carrier in keys {
            let mut h = self.held.remove(&carrier).unwrap();
            let cs = host.carrier(carrier);
            if !cs.present {
                Self::release_copy(&mut h, host);
                continue;
            }
            if !cs.ready {
                Self::release_copy(&mut h, host);
                self.held.insert(carrier, h);
                continue;
            }
            let p = host.person_of(h.n.net);
            let to = cs.ped;
            if h.attached
                && p == Some(h.person)
                && to == h.to
                && p.is_some_and(|p| host.entity_exists(p))
            {
                self.held.insert(carrier, h);
                continue;
            }
            let p_opt = match p {
                Some(p) if p != host.player_ped() => p,
                _ => {
                    if !h.missed {
                        h.missed = true;
                        logs.push(format!(
                            "carry: player {} carries person {}, not seen here",
                            carrier, h.n.net
                        ));
                    }
                    h.attached = false;
                    self.held.insert(carrier, h);
                    continue;
                }
            };
            if h.tried_at != 0 && now.wrapping_sub(h.tried_at) < K_RETRY_MS {
                self.held.insert(carrier, h);
                continue;
            }
            let ok = host.attach(p_opt, to, &h.n);
            h.person = p_opt;
            h.to = to;
            h.attached = ok;
            if ok {
                self.attaches += 1;
                if often(self.attaches) {
                    logs.push(format!(
                        "carry: person {} put on player {}'s copy here ({} so far)",
                        h.n.net, carrier, self.attaches
                    ));
                }
            } else {
                h.tried_at = now;
                self.attach_fails += 1;
                if often(self.attach_fails) {
                    logs.push(format!(
                        "carry: person {} could not be put on player {}'s copy ({} so far)",
                        h.n.net, carrier, self.attach_fails
                    ));
                }
            }
            self.held.insert(carrier, h);
        }
        logs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[derive(Default)]
    struct MockHost {
        me: u64,
        carriers: BTreeMap<u16, CarrierStatus>,
        persons: BTreeMap<u16, u64>,
        exist: BTreeSet<u64>,
        attach_ok: bool,
        attached: BTreeSet<(u64, u64)>,
        attaches: Vec<(u64, u64, Node)>,
        detached: Vec<u64>,
    }

    impl Host for MockHost {
        fn carrier(&mut self, carrier: u16) -> CarrierStatus {
            self.carriers.get(&carrier).cloned().unwrap_or_default()
        }
        fn person_of(&mut self, net: u16) -> Option<u64> {
            self.persons.get(&net).copied()
        }
        fn player_ped(&mut self) -> u64 {
            self.me
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exist.contains(&entity)
        }
        fn attached_to(&mut self, a: u64, b: u64) -> bool {
            self.attached.contains(&(a, b))
        }
        fn attach(&mut self, person: u64, to: u64, node: &Node) -> bool {
            self.attaches.push((person, to, *node));
            if self.attach_ok {
                self.attached.insert((person, to));
                true
            } else {
                false
            }
        }
        fn detach(&mut self, person: u64) {
            self.detached.push(person);
            self.attached.retain(|&(p, _)| p != person);
        }
    }

    fn sample_node() -> Node {
        Node {
            net: 44,
            off: [1.25, -2.5, 0.5],
            rot: [0.0, 0.0, 6.5],
        }
    }

    #[test]
    fn node_wire_and_helpers() {
        let n = sample_node();
        let b = write(&n);
        assert_eq!(b.len(), 26);
        assert_eq!(&b[0..2], &44u16.to_le_bytes());
        assert_eq!(&b[2..6], &1.25f32.to_le_bytes());
        assert_eq!(&b[14..18], &0.0f32.to_le_bytes());
        assert_eq!(&b[22..26], &6.5f32.to_le_bytes());
        assert_eq!(read(&b), Some(n));
        assert_eq!(read(&[]), None);
        assert_eq!(read(&[1]), None);
        let short = read(&b[..2]).unwrap();
        assert_eq!(short, Node { net: 44, off: [0.0; 3], rot: [0.0; 3] });
        let mid = read(&b[..25]).unwrap();
        assert_eq!(mid, Node { net: 44, off: [0.0; 3], rot: [0.0; 3] });
        let long = [b.as_slice(), &[9u8; 4]].concat();
        assert_eq!(read(&long), Some(n));

        assert!(often(1) && often(8));
        assert!(!often(9));
        assert!(!often(10));
        assert!(!often(15));
        assert!(often(16));
        assert!(!often(17));
        assert!(often(256));
        assert!((remainder(6.5, K_WRAP) - (6.5 - K_WRAP)).abs() < 1e-6);
        assert!((remainder(-6.5, K_WRAP) + (6.5 - K_WRAP)).abs() < 1e-6);
        assert!((remainder(0.25, K_WRAP) - 0.25).abs() < 1e-6);
        assert!(held(true, true, true));
        assert!(!held(false, true, true));
        assert!(!held(true, false, true));
        assert!(!held(true, true, false));
        assert!(near_attached([0.0; 3], [2.9, 0.0, 10.0], true));
        assert!(!near_attached([0.0; 3], [3.0, 0.0, 0.0], true));
        assert!(!near_attached([0.0; 3], [1.0, 0.0, 0.0], false));
    }

    #[test]
    fn ours_hold_gate_send_and_release() {
        let mut ours = Ours::default();
        assert!(ours.step(99, 5, |_| Some(([0.0; 3], [0.0; 3]))).is_none());
        assert!(ours.step(100, 0, |_| None).is_none());
        assert_eq!(ours.last_check, 100);
        assert_eq!(ours.seen, 0);
        assert_eq!(ours.sent, 0);

        assert!(ours.step(200, 5, |_| Some(([0.0; 3], [0.0; 3]))).is_none());
        assert_eq!(ours.seen, 5);
        assert_eq!(ours.since, 200);
        assert!(ours.step(300, 5, |_| Some(([0.0; 3], [0.0; 3]))).is_none());
        assert_eq!(ours.sends, 0);
        assert!(ours.step(799, 5, |_| Some(([0.0; 3], [0.0; 3]))).is_none());
        assert!(ours.step(800, 5, |_| None).is_none());
        assert_eq!(ours.sends, 0);
        assert_eq!(ours.sent, 0);
        assert_eq!(ours.seen, 5);
        assert!(ours.mark_first_broken());
        assert!(!ours.mark_first_broken());
        assert!(ours.first_broken);

        let send = ours
            .step(900, 5, |net| {
                assert_eq!(net, 5);
                Some(([1.0, 2.0, 3.0], [0.1, 0.2, 6.5]))
            })
            .unwrap();
        assert_eq!(send.node.net, 5);
        assert_eq!(send.node.off, [1.0, 2.0, 3.0]);
        assert!((send.node.rot[2] - 0.216_814_7).abs() < 1e-5);
        assert_eq!(read(&send.bytes), Some(send.node));
        assert_eq!(
            send.log,
            "carry: we carry person 5 (at 1.00 2.00 3.00 from us); sent"
        );
        assert!(send.carrying);
        assert_eq!(ours.sends, 1);
        assert_eq!(ours.sent, 5);
        assert!(ours.step(1000, 5, |_| Some(([0.0; 3], [0.0; 3]))).is_none());
        assert_eq!(ours.sends, 1);

        let release = ours.step(1100, 0, |_| None).unwrap();
        assert_eq!(release.node.net, 0);
        assert_eq!(release.node.off, [0.0; 3]);
        assert_eq!(release.log, "carry: we let person 5 go; sent");
        assert!(!release.carrying);
        assert_eq!(ours.sends, 2);
        assert_eq!(ours.sent, 0);
        assert!(ours.step(1200, 0, |_| None).is_none());
    }

    #[test]
    fn theirs_on_node_and_release_rules() {
        let mut host = MockHost {
            attach_ok: true,
            ..MockHost::default()
        };
        host.carriers.insert(3, CarrierStatus { present: true, ready: true, ped: 300 });
        let mut t = Theirs::default();
        let n = sample_node();
        assert!(t.on_node(3, &[1], &mut host).is_none());
        let line = t.on_node(3, &write(&n), &mut host).unwrap();
        assert_eq!(line, "carry: player 3 carries person 44");
        assert_eq!(t.held.len(), 1);
        assert_eq!(t.held.get(&3).unwrap().n, n);

        let mut same = n;
        same.net = 44;
        same.off = [9.0; 3];
        assert!(t.on_node(3, &write(&same), &mut host).is_none());
        assert_eq!(t.held.get(&3).unwrap().n, same);

        let h = t.held.get_mut(&3).unwrap();
        h.person = 50;
        h.to = 300;
        h.attached = true;
        host.exist.insert(50);
        host.exist.insert(300);
        host.attached.insert((50, 300));
        let mut next = same;
        next.net = 45;
        let line = t.on_node(3, &write(&next), &mut host).unwrap();
        assert_eq!(line, "carry: player 3 carries person 45");
        assert_eq!(host.detached, vec![50]);
        let h = t.held.get(&3).unwrap();
        assert!(!h.attached && h.person == 0 && h.to == 0 && h.tried_at == 0);

        h_attach_again(&mut t, &mut host);
        let mut zero = same;
        zero.net = 0;
        assert!(t.on_node(3, &write(&zero), &mut host).is_none());
        assert!(t.held.is_empty());
        assert_eq!(host.detached, vec![50, 50]);

        t.on_node(3, &write(&n), &mut host);
        host.carriers.remove(&3);
        assert!(t.on_node(3, &write(&n), &mut host).is_none());
        assert!(t.held.is_empty());
    }

    #[test]
    fn theirs_step_refuses_own_ped_as_carried_person() {
        let mut host = MockHost {
            me: 500,
            ..MockHost::default()
        };
        host.carriers.insert(3, CarrierStatus { present: true, ready: true, ped: 300 });
        host.exist.insert(300);
        host.exist.insert(500);
        host.persons.insert(44, 500);
        let mut t = Theirs::default();
        let n = sample_node();
        t.on_node(3, &write(&n), &mut host);
        let logs = t.step(1000, &mut host);
        assert_eq!(logs, vec!["carry: player 3 carries person 44, not seen here"]);
        let h = t.held.get(&3).unwrap();
        assert!(h.missed && !h.attached);
        assert!(host.attaches.is_empty());
        assert!(t.step(1100, &mut host).is_empty());
        assert!(host.attaches.is_empty());
        assert_eq!(t.attach_fails, 0);
        assert_eq!(t.attaches, 0);
    }

    fn h_attach_again(t: &mut Theirs, host: &mut MockHost) {
        let h = t.held.get_mut(&3).unwrap();
        h.person = 50;
        h.to = 300;
        h.attached = true;
        host.exist.insert(50);
        host.exist.insert(300);
        host.attached.insert((50, 300));
    }

    #[test]
    fn theirs_step_attach_retry_miss_and_release() {
        let mut host = MockHost::default();
        host.carriers.insert(3, CarrierStatus { present: true, ready: true, ped: 300 });
        host.exist.insert(300);
        let mut t = Theirs::default();
        let n = sample_node();
        t.on_node(3, &write(&n), &mut host);

        let logs = t.step(1000, &mut host);
        assert_eq!(logs, vec!["carry: player 3 carries person 44, not seen here"]);
        let h = t.held.get(&3).unwrap();
        assert!(h.missed && !h.attached);
        assert!(t.step(1100, &mut host).is_empty());
        assert_eq!(host.attaches.len(), 0);

        host.persons.insert(44, 500);
        host.exist.insert(500);
        host.attach_ok = false;
        let logs = t.step(1200, &mut host);
        assert_eq!(
            logs,
            vec!["carry: person 44 could not be put on player 3's copy (1 so far)"]
        );
        let h = t.held.get(&3).unwrap();
        assert_eq!(h.tried_at, 1200);
        assert_eq!(h.person, 500);
        assert_eq!(h.to, 300);
        assert!(!h.attached);
        assert_eq!(t.attach_fails, 1);
        assert_eq!(host.attaches.len(), 1);

        assert!(t.step(2199, &mut host).is_empty());
        assert_eq!(host.attaches.len(), 1);
        host.attach_ok = true;
        let logs = t.step(2200, &mut host);
        assert_eq!(
            logs,
            vec!["carry: person 44 put on player 3's copy here (1 so far)"]
        );
        assert_eq!(t.attaches, 1);
        assert!(t.held.get(&3).unwrap().attached);
        assert_eq!(t.step(2300, &mut host).len(), 0);
        assert_eq!(host.attaches.len(), 2);

        host.exist.remove(&500);
        t.step(2400, &mut host);
        assert_eq!(host.attaches.len(), 3);
        host.exist.insert(500);

        host.carriers.get_mut(&3).unwrap().ready = false;
        t.step(2500, &mut host);
        let h = t.held.get(&3).unwrap();
        assert!(!h.attached && h.person == 0 && h.to == 0);
        assert_eq!(t.held.len(), 1);
        host.carriers.get_mut(&3).unwrap().ready = true;
        t.step(2600, &mut host);
        assert_eq!(host.attaches.len(), 4);
        assert!(t.held.get(&3).unwrap().attached);

        host.carriers.remove(&3);
        t.step(2700, &mut host);
        assert!(t.held.is_empty());
        assert_eq!(host.detached.len(), 2);

        let mut h = Held {
            n,
            person: 500,
            to: 300,
            attached: true,
            missed: false,
            tried_at: 9,
        };
        Theirs::release_copy(&mut h, &mut host);
        assert!(h.person == 0 && h.to == 0 && !h.attached && h.tried_at == 0);
        assert_eq!(host.detached.len(), 2);
        let mut h = Held {
            n,
            person: 500,
            to: 300,
            attached: true,
            missed: false,
            tried_at: 9,
        };
        Theirs::release_copy(&mut h, &mut host);
        assert_eq!(host.detached.len(), 2);
    }
}
