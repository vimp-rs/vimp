use crate::plate;
use std::collections::BTreeMap;

pub const K_NODE_PLATE: u8 = 26;
pub const K_ITEM_NODE: u8 = 3;
pub const K_PROPOSE_GAP_MS: u64 = 2000;
pub const K_CHECK_MS: u64 = 10000;
pub const K_TRIES: u32 = 12;
pub const K_RETRY_MS: u64 = 250;
pub const K_OUTAGE_MS: u64 = 30000;
pub const K_STEP_MS: u64 = 100;
pub const K_REPORT_MS: u64 = 60000;
pub const K_PRESET_DELAY_MS: u64 = 500;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Car {
    pub vehicle: u64,
    pub confirmed: String,
    pub wanted: String,
    pub sent: String,
    pub version: u16,
    pub pinned: bool,
    pub superseded: bool,
    pub read_failed: bool,
    pub check_at: u64,
    pub sent_at: u64,
    pub seen: u64,
    pub tries: u32,
    pub sends: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub kind: u8,
    pub net: u16,
    pub node: u8,
    pub version: u16,
    pub data: Vec<u8>,
}

impl Sent {
    pub fn new(net: u16, version: u16, data: Vec<u8>) -> Self {
        Sent {
            kind: K_ITEM_NODE,
            net,
            node: K_NODE_PLATE,
            version,
            data,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub active: bool,
    pub blanks: bool,
    pub cars: BTreeMap<u16, Car>,
    pub next: u64,
    pub report: u64,
    pub sent: u32,
    pub received: u32,
    pub applied: u32,
    pub errors: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalResult {
    Done { actual: String },
    Pending,
    Failed { why: String },
}

pub trait Host {
    fn owner(&self, net: u16) -> Option<u16>;
    fn my_id(&self) -> u16;
    fn shared_vehicle_net(&self, v: u64) -> Option<u16>;
    fn local_set(&mut self, v: u64, text: Option<&str>) -> LocalResult;
    fn log(&mut self, _line: &str) {}
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn ready(&mut self) {
        self.active = true;
    }

    pub fn blanks_ready(&mut self) {
        self.blanks = true;
    }

    pub fn reset(&mut self) {
        *self = State::default();
    }

    pub fn forget(&mut self, net: u16) {
        self.cars.remove(&net);
    }

    pub fn ours(&self, net: u16, host: &impl Host) -> bool {
        host.owner(net) == Some(host.my_id())
    }

    pub fn on_node(&mut self, net: u16, version: u16, data: &[u8], host: &impl Host) {
        if !self.active || net == 0 || host.owner(net).is_none() {
            return;
        }
        if data.is_empty() || data.len() > 9 || data[0] > 1 {
            self.errors += 1;
            return;
        }
        let raw_bytes = &data[1..];
        let Ok(raw) = std::str::from_utf8(raw_bytes) else {
            self.errors += 1;
            return;
        };
        let mut text = raw.to_string();
        if !plate::parse(&mut text) || plate::plain(&text) != raw {
            self.errors += 1;
            return;
        }
        let ours = self.ours(net, host);
        let c = self.cars.entry(net).or_default();
        if !c.confirmed.is_empty()
            && (version == c.version || version.wrapping_sub(c.version) >= 0x8000)
        {
            return;
        }
        let echo = !c.sent.is_empty()
            && version == c.version.wrapping_add(1)
            && (c.sent == text || c.superseded);
        if data[0] != 0 || !ours || !echo || c.wanted == text {
            c.wanted.clear();
        }
        c.sent.clear();
        c.superseded = false;
        c.sends = 0;
        c.tries = 0;
        c.version = version;
        c.pinned = data[0] == 1;
        c.confirmed = text;
        c.check_at = 0;
        self.received += 1;
    }

    pub fn script(
        &mut self,
        v: u64,
        text: &str,
        actual: &mut String,
        pending: &mut bool,
        host: &mut impl Host,
    ) -> bool {
        *pending = false;
        if text.is_empty() {
            return match host.local_set(v, None) {
                LocalResult::Done { actual: a } => {
                    *actual = a;
                    true
                }
                LocalResult::Pending => {
                    *pending = true;
                    false
                }
                LocalResult::Failed { .. } => false,
            };
        }
        let net = host.shared_vehicle_net(v).unwrap_or(0);
        if net != 0 && !self.ours(net, host) {
            return false;
        }
        if net != 0 && self.active && !self.blanks && text == plate::BLANK {
            return false;
        }
        if let Some(c) = self.cars.get(&net) {
            if c.pinned {
                return false;
            }
        }
        match host.local_set(v, Some(text)) {
            LocalResult::Done { actual: a } => *actual = a,
            LocalResult::Pending => {
                *pending = true;
                return false;
            }
            LocalResult::Failed { why } => {
                host.log(&format!("plate: local write failed: {}", why));
                return false;
            }
        }
        if net != 0 && self.active {
            let c = self.cars.entry(net).or_default();
            c.wanted = text.to_string();
            c.read_failed = false;
            c.tries = 0;
        }
        true
    }

    fn propose(&mut self, net: u16, c: &mut Car, now: u64, out: &mut Vec<Sent>) {
        if c.sent.is_empty() && c.wanted == c.confirmed {
            c.wanted.clear();
        }
        if c.wanted.is_empty()
            || (!c.sent.is_empty() && now.saturating_sub(c.sent_at) < K_PROPOSE_GAP_MS)
        {
            return;
        }
        if c.sends >= 3 {
            c.superseded = c.sent != c.wanted;
            c.sent.clear();
            c.sends = 0;
            self.errors += 1;
            if !c.superseded {
                c.wanted.clear();
                c.check_at = now + if c.confirmed.is_empty() { K_OUTAGE_MS } else { 0 };
                return;
            }
        }
        let version = c.version.wrapping_add(1);
        if c.sent.is_empty() {
            c.sent = c.wanted.clone();
        }
        let text = plate::plain(&c.sent);
        let mut data = vec![0u8];
        data.extend_from_slice(text.as_bytes());
        out.push(Sent::new(net, version, data));
        c.sent_at = now;
        c.sends += 1;
        self.sent += 1;
    }

    fn visit(
        &mut self,
        net: u16,
        v: u64,
        now: u64,
        budget: &mut u32,
        host: &mut impl Host,
        out: &mut Vec<Sent>,
    ) {
        if net == 0 || v == 0 {
            return;
        }
        let owner = self.ours(net, host);
        if !owner && !self.cars.contains_key(&net) {
            return;
        }
        let mut c = self.cars.remove(&net).unwrap_or_default();
        c.seen = now;
        if !owner && !c.wanted.is_empty() {
            c.sent.clear();
            c.wanted.clear();
            c.superseded = false;
            c.sends = 0;
            c.check_at = 0;
        }
        if c.vehicle != v {
            c.vehicle = v;
            c.read_failed = false;
            c.check_at = 0;
            c.tries = 0;
        }
        if owner && !c.wanted.is_empty() {
            self.propose(net, &mut c, now, out);
        }
        if now < c.check_at || *budget == 0 || !c.wanted.is_empty() || (!owner && c.confirmed.is_empty()) {
            self.cars.insert(net, c);
            return;
        }
        *budget -= 1;
        let read_result = host.local_set(v, None);
        let mut pending = matches!(read_result, LocalResult::Pending);
        let read = match &read_result {
            LocalResult::Done { .. } => true,
            LocalResult::Pending | LocalResult::Failed { .. } => false,
        };
        let mut have = match read_result {
            LocalResult::Done { actual } => Some(actual),
            _ => None,
        };
        let mut ok = read;
        if read {
            c.read_failed = false;
        }
        if ok && c.confirmed.is_empty() {
            let h = have.clone().unwrap_or_default();
            let accepted = if h == plate::BLANK {
                self.blanks
            } else {
                let mut norm = h.clone();
                if plate::normalize(&mut norm) {
                    have = Some(norm);
                    true
                } else {
                    false
                }
            };
            if accepted {
                c.wanted = have.take().unwrap_or_default();
                self.propose(net, &mut c, now, out);
            } else {
                ok = h == plate::BLANK;
            }
        } else if ok && have.as_deref() != Some(c.confirmed.as_str()) {
            let write = host.local_set(v, Some(&c.confirmed));
            pending = matches!(write, LocalResult::Pending);
            ok = matches!(write, LocalResult::Done { .. });
            if ok {
                self.applied += 1;
            }
        }
        if ok {
            c.tries = 0;
            c.check_at = now + K_CHECK_MS;
        } else if pending && {
            c.tries += 1;
            c.tries < K_TRIES
        } {
            c.check_at = now + K_RETRY_MS;
        } else {
            if !c.read_failed {
                self.errors += 1;
            }
            c.read_failed = !read;
            c.tries = 0;
            c.check_at = now + K_OUTAGE_MS;
        }
        self.cars.insert(net, c);
    }

    pub fn after_preset(&mut self, net: u16, now: u64) {
        if let Some(c) = self.cars.get_mut(&net) {
            c.check_at = now + K_PRESET_DELAY_MS;
        }
    }

    pub fn step(
        &mut self,
        now: u64,
        my_vehicles: &[(u16, u64)],
        traffic: &[(u16, u64)],
        remotes: &[(u16, u64, bool)],
        host: &mut impl Host,
        out: &mut Vec<Sent>,
    ) {
        if !self.active || now < self.next {
            return;
        }
        self.next = now + K_STEP_MS;
        let mut budget = 8u32;
        for &(net, veh) in my_vehicles {
            self.visit(net, veh, now, &mut budget, host, out);
        }
        for &(net, veh) in traffic {
            self.visit(net, veh, now, &mut budget, host, out);
        }
        for &(net, veh, spawned) in remotes {
            if spawned {
                self.visit(net, veh, now, &mut budget, host, out);
            }
        }
        let remote_nets: Vec<u16> = remotes.iter().map(|&(net, _, _)| net).collect();
        self.cars
            .retain(|net, c| c.seen == now || remote_nets.contains(net));
        if now >= self.report {
            let line = format!(
                "plates: {} tracked, sent {}, received {}, applied {}, errors {}",
                self.cars.len(),
                self.sent,
                self.received,
                self.applied,
                self.errors
            );
            host.log(&line);
            self.report = now + K_REPORT_MS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Default)]
    struct Remote {
        vehicle: bool,
        spawned: bool,
        ped: u64,
    }

    #[derive(Default)]
    struct Fake {
        visual: BTreeMap<u64, String>,
        fail_read: bool,
        fail_write: bool,
        my_id: u16,
        net_owner: BTreeMap<u16, u16>,
        my_vehicles: BTreeMap<u16, (u16, u64)>,
        remotes: BTreeMap<u16, Remote>,
        traffic_mine: BTreeMap<u16, (u16, u64)>,
    }

    impl Host for Fake {
        fn owner(&self, net: u16) -> Option<u16> {
            self.net_owner.get(&net).copied()
        }
        fn my_id(&self) -> u16 {
            self.my_id
        }
        fn shared_vehicle_net(&self, v: u64) -> Option<u16> {
            for (_, &(net, veh)) in &self.my_vehicles {
                if veh == v {
                    return Some(net);
                }
            }
            for (net, r) in &self.remotes {
                if r.ped == v {
                    return Some(*net);
                }
            }
            None
        }
        fn local_set(&mut self, v: u64, text: Option<&str>) -> LocalResult {
            let failing = match text {
                None => self.fail_read,
                Some(_) => self.fail_write,
            };
            if failing {
                return LocalResult::Failed { why: "failed".to_string() };
            }
            if !self.visual.contains_key(&v) {
                return LocalResult::Pending;
            }
            if let Some(t) = text {
                self.visual.insert(v, t.to_string());
            }
            LocalResult::Done { actual: self.visual[&v].clone() }
        }
    }

    impl Fake {
        fn script(&mut self, state: &mut State, v: u64, text: &str) -> bool {
            let mut actual = String::new();
            let mut pending = false;
            state.script(v, text, &mut actual, &mut pending, self)
        }
        fn read(&mut self, state: &mut State, v: u64) -> (bool, String) {
            let mut actual = String::new();
            let mut pending = false;
            let ok = state.script(v, "", &mut actual, &mut pending, self);
            (ok, actual)
        }
        fn step(&mut self, state: &mut State, sent: &mut Vec<Sent>, now: u64) {
            let mine: Vec<(u16, u64)> = self.my_vehicles.values().copied().collect();
            let traffic: Vec<(u16, u64)> = self.traffic_mine.values().copied().collect();
            let remotes: Vec<(u16, u64, bool)> = self
                .remotes
                .iter()
                .filter(|(_, r)| r.vehicle)
                .map(|(&net, r)| (net, r.ped, r.spawned))
                .collect();
            state.step(now, &mine, &traffic, &remotes, self, sent);
        }
    }

    #[test]
    fn plate_exchange_handover_retries_and_blanks() {
        let mut f = Fake::default();
        f.my_id = 1;
        let mut s = State::new();
        let mut sent: Vec<Sent> = Vec::new();
        f.visual.insert(10, "GTA 123".to_string());
        assert!(f.script(&mut s, 10, "SN2026"));
        f.my_vehicles.insert(3, (77, 10));
        f.net_owner.insert(77, 1);
        f.step(&mut s, &mut sent, 100);
        assert!(sent.is_empty());
        s.ready();
        f.step(&mut s, &mut sent, 200);
        assert!(sent.len() == 1 && sent[0].net == 77 && sent[0].node == 26 && sent[0].version == 1);
        assert_eq!(sent[0].data, b"\0SN2026");
        assert!(f.script(&mut s, 10, "NEW  123"));
        f.step(&mut s, &mut sent, 300);
        assert_eq!(sent.len(), 1);
        let data = sent[0].data.clone();
        s.on_node(77, 1, &data, &f);
        f.step(&mut s, &mut sent, 400);
        assert!(sent.len() == 2 && sent[1].version == 2 && f.visual[&10] == "NEW  123");
        let data = sent[1].data.clone();
        s.on_node(77, 2, &data, &f);
        f.step(&mut s, &mut sent, 500);
        assert_eq!(sent.len(), 2);

        s.reset();
        s.ready();
        f.my_vehicles.clear();
        f.my_id = 2;
        f.remotes.insert(
            77,
            Remote {
                vehicle: true,
                spawned: false,
                ped: 20,
            },
        );
        s.on_node(77, 2, &sent[1].data.clone(), &f);
        f.step(&mut s, &mut sent, 600);
        f.remotes.get_mut(&77).unwrap().spawned = true;
        f.step(&mut s, &mut sent, 700);
        f.visual.insert(20, "OTHER".to_string());
        f.step(&mut s, &mut sent, 1000);
        assert!(f.visual[&20] == "NEW  123" && !f.script(&mut s, 20, "BAD"));
        f.visual.insert(20, "RESET".to_string());
        s.after_preset(77, 1000);
        f.step(&mut s, &mut sent, 1500);
        assert_eq!(f.visual[&20], "NEW  123");
        f.net_owner.insert(77, 2);
        f.remotes.clear();
        f.my_vehicles.insert(4, (77, 20));
        f.step(&mut s, &mut sent, 1600);
        assert_eq!(sent.len(), 2);
        assert!(f.script(&mut s, 20, "B"));
        let old = sent[1].data.clone();
        s.on_node(77, 2, &old, &f);
        f.step(&mut s, &mut sent, 1700);
        assert!(sent.len() == 3 && sent.last().unwrap().version == 3);
        s.on_node(77, 3, &[1, b'R', b'P'], &f);
        s.on_node(77, 2, &old, &f);
        s.on_node(77, 4, &[0, b'a'], &f);
        s.on_node(77, 4, &[2, b'A'], &f);
        s.on_node(77, 4, &[0, 0], &f);
        f.step(&mut s, &mut sent, 1800);
        assert!(f.visual[&20] == "RP" && !f.script(&mut s, 20, "BAD"));
        s.forget(77);
        assert!(!s.cars.contains_key(&77));
        s.on_node(77, 65535, &[0, b'A'], &f);
        assert!(f.script(&mut s, 20, "B"));
        f.step(&mut s, &mut sent, 1900);
        assert!(sent.len() == 4 && sent.last().unwrap().version == 0);
        let last = sent.last().unwrap().data.clone();
        s.on_node(77, 0, &last, &f);
        f.my_vehicles.get_mut(&4).unwrap().1 = 30;
        f.visual.insert(30, "NEW".to_string());
        f.step(&mut s, &mut sent, 2000);
        assert!(f.visual[&30] == "B" && sent.len() == 4);
        f.my_vehicles.clear();
        f.step(&mut s, &mut sent, 2100);
        assert!(s.cars.is_empty());

        f.net_owner.insert(90, 2);
        f.traffic_mine.insert(1, (90, 40));
        f.visual.insert(40, "XYZ 4567".to_string());
        f.step(&mut s, &mut sent, 2300);
        assert!(sent.len() == 5 && sent.last().unwrap().net == 90 && sent.last().unwrap().version == 1);
        let last = sent.last().unwrap().data.clone();
        s.on_node(90, 1, &last, &f);
        f.step(&mut s, &mut sent, 2400);
        f.step(&mut s, &mut sent, 13000);
        assert_eq!(sent.len(), 5);

        f.traffic_mine.clear();
        f.my_vehicles.insert(5, (91, 41));
        f.net_owner.insert(91, 2);
        for late in [false, true] {
            s.reset();
            s.ready();
            sent.clear();
            f.visual.insert(41, "A".to_string());
            s.on_node(91, 4, &[0, b'A'], &f);
            assert!(f.script(&mut s, 41, "B"));
            for now in [100u64, 2100, 4100] {
                f.step(&mut s, &mut sent, now);
            }
            assert!(sent.len() == 3 && sent.last().unwrap().version == 5);
            assert!(f.script(&mut s, 41, "C"));
            f.step(&mut s, &mut sent, 6100);
            assert!(
                sent.len() == 4
                    && sent.last().unwrap().version == 5
                    && sent.last().unwrap().data == [0, b'C']
            );
            if late {
                s.on_node(91, 5, &[0, b'B'], &f);
                f.step(&mut s, &mut sent, 6200);
                assert!(
                    sent.len() == 5
                        && sent.last().unwrap().version == 6
                        && sent.last().unwrap().data == [0, b'C']
                );
            }
            let boot = sent.last().unwrap().clone();
            s.on_node(91, boot.version, &boot.data, &f);
            f.step(&mut s, &mut sent, 6300);
            assert!(f.visual[&41] == "C" && s.cars[&91].wanted.is_empty());
            assert!(f.script(&mut s, 41, "D"));
            for now in [6400u64, 8400, 10400, 12400] {
                f.step(&mut s, &mut sent, now);
            }
            assert!(f.visual[&41] == "C" && s.cars[&91].wanted.is_empty());
        }

        s.reset();
        s.ready();
        s.on_node(91, 1, &[1, b'P'], &f);
        f.fail_read = true;
        f.step(&mut s, &mut sent, 100);
        f.step(&mut s, &mut sent, 30100);
        assert_eq!(s.errors, 1);
        f.fail_read = false;
        f.fail_write = true;
        f.step(&mut s, &mut sent, 60100);
        f.step(&mut s, &mut sent, 90100);
        assert_eq!(s.errors, 3);
        f.fail_write = false;
        f.my_vehicles.get_mut(&5).unwrap().1 = 42;
        for i in 0..12i64 {
            let now = 91000 + 300 * i;
            f.step(&mut s, &mut sent, now as u64);
        }
        assert_eq!(s.errors, 4);
        f.step(&mut s, &mut sent, 124300);
        f.visual.insert(42, "READY".to_string());
        f.step(&mut s, &mut sent, 124600);
        assert!(f.visual[&42] == "P" && s.errors == 4);

        s.reset();
        s.ready();
        sent.clear();
        f.visual.insert(42, "A".to_string());
        s.on_node(91, 1, &[0, b'A'], &f);
        assert!(!f.script(&mut s, 42, " ") && f.visual[&42] == "A");
        s.blanks_ready();
        assert!(f.script(&mut s, 42, " ") && f.visual[&42] == " ");
        f.step(&mut s, &mut sent, 200000);
        assert!(
            sent.len() == 1
                && sent[0].version == 2
                && sent[0].data == [0u8]
        );
        let data = sent[0].data.clone();
        s.on_node(91, 2, &data, &f);
        f.visual.insert(42, "RESET".to_string());
        s.after_preset(91, 200000);
        f.step(&mut s, &mut sent, 200500);
        assert!(f.visual[&42] == " " && sent.len() == 1);
        s.on_node(91, 3, &[0, b' '], &f);
        assert!(s.cars[&91].version == 2 && s.errors == 1);
        assert!(f.script(&mut s, 42, "B"));
        f.step(&mut s, &mut sent, 200600);
        assert!(sent.len() == 2 && sent[1].data == [0, b'B']);
        s.on_node(91, 3, &[1], &f);
        f.step(&mut s, &mut sent, 200700);
        assert!(f.visual[&42] == " " && !f.script(&mut s, 42, "BAD"));

        for known in [false, true] {
            s.reset();
            s.ready();
            if known {
                s.blanks_ready();
            }
            sent.clear();
            f.visual.insert(42, " ".to_string());
            f.step(&mut s, &mut sent, 300000);
            f.step(&mut s, &mut sent, 310000);
            assert!(
                f.visual[&42] == " "
                    && s.errors == 0
                    && sent.len() == if known { 2 } else { 0 },
                "known={} visual={:?} errors={} sent={} cars={:?}",
                known,
                f.visual.get(&42),
                s.errors,
                sent.len(),
                s.cars
            );
            assert!(!known || sent[0].data == [0u8]);
        }
        s.reset();
        assert!(!s.active && !s.blanks);
        let (ok, actual) = f.read(&mut s, 0);
        assert!(!ok && actual.is_empty());
    }
}
