use crate::dentpacket;
use std::collections::BTreeMap;

pub const KIND_HELLO_DEFORMATION: u8 = 65;
pub const KIND_DEFORMATION: u8 = 66;
pub const K_MAX_DEFORMATION: usize = crate::dentpacket::K_MAX_DEFORMATION;
pub const K_REL_MAX_PENDING: usize = 128;
pub const K_STEP_MS: u64 = 75;
pub const K_SEND_MS: u64 = 125;
pub const K_REPORT_MS: u64 = 60000;
pub const K_RETRY_FAST_MS: u64 = 2000;
pub const K_RETRY_SLOW_MS: u64 = 10000;

pub type Vehicle = u64;
pub type Entity = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    pub net: u16,
    pub vehicle: Vehicle,
    pub local: bool,
}

pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn available(&mut self) -> bool;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn decode(&mut self, packet: &[u8], model: u64) -> Result<(), &'static str>;
    fn restore(&mut self, vehicle: Vehicle, data: &[u8]) -> Result<(), &'static str>;
    fn capture(&mut self, vehicle: Vehicle) -> Result<Vec<u8>, &'static str>;
    fn shared_vehicle_net(&mut self, vehicle: Entity) -> (u16, bool);
    fn is_owner(&mut self, net: u16) -> bool;
    fn rel_pending(&mut self) -> usize;
    fn tuning_blocked(&mut self, net: u16, now: u64) -> bool;
    fn visits(&mut self) -> Vec<Visit>;
    fn has_remote(&mut self, net: u16) -> bool;
    fn sent_vehicle_net(&mut self) -> u16;
    fn log(&mut self, line: &str);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Car {
    pub epoch: u16,
    pub version: u32,
    pub model: u64,
    pub next_read: u64,
    pub next_apply: u64,
    pub retry_at: u64,
    pub last_seen: u64,
    pub vehicle: Vehicle,
    pub confirmed: Vec<u8>,
    pub observed: Vec<u8>,
    pub wanted: Vec<u8>,
    pub sent: Vec<u8>,
    pub failures: u32,
    pub attempts: u32,
    pub apply: bool,
    pub settling: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub requested: bool,
    pub active: bool,
    pub cars: BTreeMap<u16, Car>,
    pub next_step: u64,
    pub next_send: u64,
    pub report: u64,
    pub cursor: u16,
    pub sent: u32,
    pub received: u32,
    pub applied: u32,
    pub errors: u32,
}

fn schedule(c: &mut Car, packet: &[u8]) {
    if c.sent.is_empty() && (packet == c.confirmed.as_slice() || (packet.len() == 24 && c.confirmed.is_empty())) {
        c.wanted.clear();
    } else {
        c.wanted = packet.to_vec();
    }
}

fn failure<H: Host>(c: &mut Car, reason: &str, host: &mut H, errors: &mut u32) {
    if c.failures == 0 {
        host.log(&format!("deformation: {}", reason));
    }
    c.failures = c.failures.wrapping_add(1);
    *errors = errors.wrapping_add(1);
}

fn sample<H: Host>(c: &mut Car, now: u64, interval: u64, host: &mut H, errors: &mut u32) {
    match host.capture(c.vehicle) {
        Err(error) => {
            failure(c, error, host, errors);
            c.next_read = now + 3000;
        }
        Ok(packet) => {
            if !c.settling && packet != c.observed {
                schedule(c, &packet);
            }
            c.settling = false;
            c.observed = packet;
            c.next_read = now + interval;
            c.failures = 0;
        }
    }
}

impl State {
    pub fn reset(&mut self) {
        *self = State::default();
    }

    pub fn restoring(&self, net: u16) -> bool {
        match self.cars.get(&net) {
            Some(c) => self.active && c.apply && c.failures < 6,
            None => false,
        }
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.reset();
        if !host.available() {
            return;
        }
        self.requested = true;
        host.send_blob(KIND_HELLO_DEFORMATION, &[]);
    }

    pub fn introduce(&mut self, net: u16, vehicle: bool) {
        self.cars.remove(&net);
        if self.requested && vehicle && net != 0 {
            self.cars.entry(net).or_default();
        }
    }

    pub fn appearance(&mut self, net: u16, model: u64) {
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if c.model != 0 && c.model != model {
            let epoch = c.epoch;
            *c = Car::default();
            c.epoch = epoch;
        }
        c.model = model;
    }

    pub fn invalidate(&mut self, net: u16, now: u64) {
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if c.confirmed.is_empty() {
            return;
        }
        c.apply = true;
        c.next_apply = now + 500;
        c.failures = 0;
    }

    pub fn handover<H: Host>(&mut self, net: u16, epoch: u16, now: u64, host: &mut H) {
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if c.epoch == epoch {
            return;
        }
        if host.is_owner(net) && !c.confirmed.is_empty() {
            c.apply = true;
            c.next_apply = now;
            c.failures = 0;
        } else if !c.wanted.is_empty() || !c.sent.is_empty() {
            let confirmed = !c.confirmed.is_empty();
            if confirmed {
                c.apply = true;
                c.next_apply = now + 500;
                c.failures = 0;
            }
        }
        c.sent.clear();
        c.wanted.clear();
        c.attempts = 0;
        c.retry_at = 0;
        c.epoch = epoch;
        c.next_read = now + 500;
    }

    pub fn receive<H: Host>(&mut self, kind: u8, body: &[u8], host: &mut H) {
        if kind == KIND_HELLO_DEFORMATION {
            if self.requested && body.is_empty() {
                self.active = true;
            }
            return;
        }
        if !self.active || kind != KIND_DEFORMATION || body.len() < 32 || body.len() > K_MAX_DEFORMATION {
            return;
        }
        let net = u16::from_le_bytes([body[0], body[1]]);
        let epoch = u16::from_le_bytes([body[2], body[3]]);
        let revision = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
        let model = u64::from_le_bytes([
            body[16], body[17], body[18], body[19], body[20], body[21], body[22], body[23],
        ]);
        let checked = match self.cars.get(&net) {
            Some(c) => {
                revision != 0
                    && epoch == c.epoch
                    && (c.model == 0 || c.model == model)
                    && (c.version == 0 || (revision.wrapping_sub(c.version) as i32) > 0)
            }
            None => false,
        };
        if !checked {
            return;
        }
        let packet = body[8..].to_vec();
        if host.decode(&packet, model).is_err() {
            self.errors = self.errors.wrapping_add(1);
            return;
        }
        let echo = match self.cars.get(&net) {
            Some(c) => {
                host.is_owner(net)
                    && revision == dentpacket::next_version(c.version)
                    && c.sent == packet
            }
            None => false,
        };
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        c.version = revision;
        c.model = model;
        c.confirmed = packet;
        c.sent.clear();
        c.attempts = 0;
        c.retry_at = 0;
        if !echo || c.wanted == c.confirmed {
            c.wanted.clear();
        }
        if !echo {
            c.apply = true;
            c.next_apply = 0;
            c.failures = 0;
        }
        self.received = self.received.wrapping_add(1);
    }

    fn propose<H: Host>(&mut self, net: u16, now: u64, host: &mut H) -> bool {
        let Some(c) = self.cars.get_mut(&net) else {
            return false;
        };
        if !host.is_owner(net)
            || c.apply
            || c.wanted.is_empty()
            || now < c.retry_at
            || host.rel_pending() >= K_REL_MAX_PENDING
        {
            return false;
        }
        if c.sent.is_empty() {
            c.sent = c.wanted.clone();
        }
        let body = dentpacket::deformation(net, c.epoch, dentpacket::next_version(c.version), &c.sent);
        host.send_blob(KIND_DEFORMATION, &body);
        c.retry_at = now + if c.attempts < 2 { K_RETRY_FAST_MS } else { K_RETRY_SLOW_MS };
        c.attempts = c.attempts.wrapping_add(1);
        self.sent = self.sent.wrapping_add(1);
        self.next_send = now + K_SEND_MS;
        true
    }

    pub fn set<H: Host>(&mut self, vehicle: Entity, data: &[u8], host: &mut H) -> Result<(), &'static str> {
        let (net, _shared) = host.shared_vehicle_net(vehicle);
        if net != 0 && !host.is_owner(net) {
            return Err("not vehicle owner");
        }
        host.restore(vehicle, data)?;
        if let Some(c) = self.cars.get_mut(&net) {
            c.vehicle = vehicle;
            c.apply = false;
            c.settling = true;
            c.next_read = host.now_ms() + 350;
            schedule(c, data);
        }
        Ok(())
    }

    pub fn leaving<H: Host>(&mut self, net: u16, now: u64, host: &mut H) {
        if !self.active || !host.is_owner(net) || host.tuning_blocked(net, now) {
            return;
        }
        {
            let Some(c) = self.cars.get_mut(&net) else {
                return;
            };
            if c.vehicle == 0 || c.apply {
                return;
            }
            if !c.settling {
                sample(c, now, 2000, host, &mut self.errors);
            }
        }
        self.propose(net, now, host);
    }

    pub fn visit<H: Host>(
        &mut self,
        net: u16,
        v: Vehicle,
        local: bool,
        now: u64,
        budget: &mut u32,
        host: &mut H,
    ) {
        if v == 0 {
            return;
        }
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        c.last_seen = now;
        if host.tuning_blocked(net, now) {
            return;
        }
        if v != c.vehicle {
            c.vehicle = v;
            c.observed.clear();
            c.failures = 0;
            c.settling = false;
            c.apply = !c.confirmed.is_empty();
            c.next_apply = now + 350;
            c.next_read = now;
        }
        if *budget == 0 {
            return;
        }
        if c.apply {
            if now < c.next_apply {
                return;
            }
            *budget -= 1;
            match host.restore(v, &c.confirmed) {
                Err(error) => {
                    failure(c, error, host, &mut self.errors);
                    if error == dentpacket::K_INCOMPATIBLE_TOPOLOGY {
                        c.apply = false;
                        c.settling = false;
                        c.observed.clear();
                        c.next_read = now;
                        return;
                    }
                    c.next_apply = now + if c.failures < 6 { 300 } else { 10000 };
                    return;
                }
                Ok(()) => {}
            }
            self.applied = self.applied.wrapping_add(1);
            c.apply = false;
            c.settling = true;
            c.failures = 0;
            c.next_read = now + 350;
            return;
        }
        if now < c.next_read || (!c.settling && !(local && host.is_owner(net))) {
            return;
        }
        *budget -= 1;
        let interval = if host.sent_vehicle_net() == net { 250 } else { 2500 };
        sample(c, now, interval, host, &mut self.errors);
    }

    pub fn step<H: Host>(&mut self, now: u64, host: &mut H) {
        if !self.active || now < self.next_step {
            return;
        }
        self.next_step = now + K_STEP_MS;
        let mut budget = 4u32;
        for v in host.visits() {
            self.visit(v.net, v.vehicle, v.local, now, &mut budget, host);
        }
        let gone: Vec<u16> = self
            .cars
            .iter()
            .filter(|(net, c)| c.last_seen != now && !host.has_remote(**net))
            .map(|(net, _)| *net)
            .collect();
        for net in gone {
            self.cars.remove(&net);
        }
        if now >= self.next_send && !self.cars.is_empty() {
            let mut keys: Vec<u16> = self.cars.keys().copied().collect();
            let pos = keys.partition_point(|&k| k <= self.cursor);
            let len = keys.len();
            keys.rotate_left(pos % len);
            for net in keys {
                if self.propose(net, now, host) {
                    self.cursor = net;
                    break;
                }
            }
        }
        if now >= self.report {
            host.log(&format!(
                "deformation: {} tracked, sent {}, received {}, applied {}, errors {}",
                self.cars.len(),
                self.sent,
                self.received,
                self.applied,
                self.errors
            ));
            self.report = now + K_REPORT_MS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dentpacket::{decode, Shape, K_BUILD, K_INCOMPATIBLE_TOPOLOGY};
    use std::collections::{BTreeMap, BTreeSet};

    const K_MODEL: u64 = 0x1234567887654321;

    fn shape(x: f32) -> Vec<u8> {
        let count: u32 = if x != 0.0 { 1 } else { 0 };
        let mut s = vec![0u8; 24];
        s[0..4].copy_from_slice(b"VDF1");
        s[4..8].copy_from_slice(&K_BUILD.to_le_bytes());
        s[8..16].copy_from_slice(&K_MODEL.to_le_bytes());
        s[16..20].copy_from_slice(&count.to_le_bytes());
        s[20..24].copy_from_slice(&count.to_le_bytes());
        if count != 0 {
            s.resize(38, 0);
            s[26..30].copy_from_slice(&x.to_le_bytes());
        }
        s
    }

    #[derive(Clone)]
    struct Remote {
        kind: u8,
        left: bool,
        spawned: bool,
        vehicle: u64,
    }

    struct Mock {
        clock: u64,
        model: u64,
        enabled: bool,
        loaded: bool,
        visual: BTreeMap<u64, Vec<u8>>,
        reads: u32,
        writes: u32,
        my_id: u16,
        owner: BTreeMap<u16, u16>,
        my_vehicles: Vec<(u16, u64)>,
        traffic: Vec<(u16, u64)>,
        remotes: BTreeMap<u16, Remote>,
        rel_pending: usize,
        sent_vehicle: u16,
        tuning_block: BTreeSet<u16>,
        tuning_all: bool,
        logs: Vec<String>,
        uploads: Vec<(u8, Vec<u8>)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                clock: 0,
                model: K_MODEL,
                enabled: true,
                loaded: true,
                visual: BTreeMap::new(),
                reads: 0,
                writes: 0,
                my_id: 1,
                owner: BTreeMap::new(),
                my_vehicles: Vec::new(),
                traffic: Vec::new(),
                remotes: BTreeMap::new(),
                rel_pending: 0,
                sent_vehicle: 9,
                tuning_block: BTreeSet::new(),
                tuning_all: false,
                logs: Vec::new(),
                uploads: Vec::new(),
            }
        }

        fn tick(&mut self, ms: u64, st: &mut State) {
            self.clock += ms;
            st.step(self.clock, self);
        }

        fn hellos(&self) -> usize {
            self.uploads
                .iter()
                .filter(|(k, _)| *k == KIND_HELLO_DEFORMATION)
                .count()
        }

        fn deformations(&self) -> Vec<Vec<u8>> {
            self.uploads
                .iter()
                .filter(|(k, _)| *k == KIND_DEFORMATION)
                .map(|(_, b)| b.clone())
                .collect()
        }
    }

    impl Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.clock
        }

        fn available(&mut self) -> bool {
            self.enabled
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.uploads.push((kind, body.to_vec()));
        }

        fn decode(&mut self, packet: &[u8], model: u64) -> Result<(), &'static str> {
            let mut shape = Shape::default();
            decode(packet, model, &mut shape)
        }

        fn restore(&mut self, vehicle: Vehicle, data: &[u8]) -> Result<(), &'static str> {
            if !self.loaded || !self.visual.contains_key(&vehicle) {
                return Err("not loaded");
            }
            let mut shape = Shape::default();
            decode(data, self.model, &mut shape)?;
            if !shape.groups.is_empty() && shape.groups[0] != 0 {
                return Err(K_INCOMPATIBLE_TOPOLOGY);
            }
            self.visual.insert(vehicle, data.to_vec());
            self.writes += 1;
            Ok(())
        }

        fn capture(&mut self, vehicle: Vehicle) -> Result<Vec<u8>, &'static str> {
            self.reads += 1;
            match self.visual.get(&vehicle) {
                Some(v) => Ok(v.clone()),
                None => Err("missing"),
            }
        }

        fn shared_vehicle_net(&mut self, vehicle: Entity) -> (u16, bool) {
            for &(net, v) in self.my_vehicles.iter().chain(self.traffic.iter()) {
                if v == vehicle {
                    return (net, true);
                }
            }
            for (&net, r) in &self.remotes {
                if r.vehicle == vehicle {
                    return (net, true);
                }
            }
            (0, false)
        }

        fn is_owner(&mut self, net: u16) -> bool {
            self.my_id > 0 && self.owner.get(&net).copied() == Some(self.my_id)
        }

        fn rel_pending(&mut self) -> usize {
            self.rel_pending
        }

        fn tuning_blocked(&mut self, net: u16, _now: u64) -> bool {
            self.tuning_all || self.tuning_block.contains(&net)
        }

        fn visits(&mut self) -> Vec<Visit> {
            let mut out = Vec::new();
            for &(net, vehicle) in &self.my_vehicles {
                out.push(Visit {
                    net,
                    vehicle,
                    local: true,
                });
            }
            for &(net, vehicle) in &self.traffic {
                out.push(Visit {
                    net,
                    vehicle,
                    local: true,
                });
            }
            for (&net, r) in &self.remotes {
                if r.kind == 2 && !r.left && r.spawned {
                    out.push(Visit {
                        net,
                        vehicle: r.vehicle,
                        local: false,
                    });
                }
            }
            out
        }

        fn has_remote(&mut self, net: u16) -> bool {
            self.remotes.contains_key(&net)
        }

        fn sent_vehicle_net(&mut self) -> u16 {
            self.sent_vehicle
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn negotiation_sampling_echo_and_retry() {
        let mut host = Mock::new();
        let mut st = State::default();
        let clean = shape(0.0);
        let a = shape(1.0);
        let b = shape(2.0);
        let packet = dentpacket::deformation(9, 0, 1, &a);

        host.enabled = false;
        st.hello(&mut host);
        st.receive(KIND_HELLO_DEFORMATION, &[], &mut host);
        assert_eq!(host.hellos(), 0);
        assert!(!st.active);

        host.enabled = true;
        st.hello(&mut host);
        assert_eq!(host.hellos(), 1);
        assert!(st.requested);
        host.owner.insert(9, 1);
        host.my_vehicles.push((9, 11));
        host.visual.insert(11, clean.clone());
        st.introduce(9, true);
        st.receive(KIND_HELLO_DEFORMATION, &[1], &mut host);
        st.receive(KIND_DEFORMATION, &packet, &mut host);
        host.tick(5000, &mut st);
        assert!(host.hellos() == 1 && !st.active && host.reads == 0 && st.received == 0);

        st.receive(KIND_HELLO_DEFORMATION, &[], &mut host);
        host.tick(400, &mut st);
        assert!(host.deformations().is_empty() && host.reads == 1);
        assert!(host
            .logs
            .iter()
            .any(|l| l == "deformation: 1 tracked, sent 0, received 0, applied 0, errors 0"));

        host.visual.insert(11, a.clone());
        host.tick(300, &mut st);
        let ups = host.deformations();
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0], packet);

        host.visual.insert(11, b.clone());
        host.tick(300, &mut st);
        assert_eq!(host.deformations().len(), 1);

        st.receive(KIND_DEFORMATION, &packet, &mut host);
        host.tick(300, &mut st);
        let ups = host.deformations();
        assert_eq!(ups.len(), 2);
        assert_eq!(ups[1], dentpacket::deformation(9, 0, 2, &b));

        host.tick(2100, &mut st);
        let ups = host.deformations();
        assert_eq!(ups.len(), 3);
        assert_eq!(ups[1], ups[2]);

        let last = dentpacket::deformation(9, 0, 2, &b);
        st.receive(KIND_DEFORMATION, &last, &mut host);
        host.tick(3000, &mut st);
        assert_eq!(host.deformations().len(), 3);
        assert_eq!(host.writes, 0);
        assert_eq!(host.visual[&11], b);
        assert_eq!(st.sent, 3);
        assert_eq!(st.received, 2);
    }

    #[test]
    fn authority_validation_tuning_and_handover() {
        let mut host = Mock::new();
        let mut st = State::default();
        let clean = shape(0.0);
        let a = shape(1.0);
        let b = shape(2.0);
        let drift = shape(3.0);

        st.reset();
        host.my_vehicles.clear();
        host.my_id = 2;
        host.remotes.insert(
            9,
            Remote {
                kind: 2,
                left: false,
                spawned: false,
                vehicle: 0,
            },
        );
        st.hello(&mut host);
        st.receive(KIND_HELLO_DEFORMATION, &[], &mut host);
        st.introduce(9, true);
        st.appearance(9, K_MODEL);
        st.handover(9, 1, host.clock, &mut host);
        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 0, 1, &a), &mut host);
        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 1, 0, &a), &mut host);
        st.receive(
            KIND_DEFORMATION,
            &dentpacket::deformation(9, 1, 2, &shape(f32::INFINITY)),
            &mut host,
        );
        st.receive(
            KIND_DEFORMATION,
            &dentpacket::deformation(9, 1, 2, &a[..34]),
            &mut host,
        );
        let mut wrong = dentpacket::deformation(9, 1, 2, &b);
        wrong[16] ^= 1;
        st.receive(KIND_DEFORMATION, &wrong, &mut host);
        assert_eq!(st.received, 0);
        assert_eq!(st.errors, 2);

        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 1, 2, &b), &mut host);
        host.tick(3000, &mut st);
        assert_eq!(host.writes, 0);
        assert_eq!(st.received, 1);

        host.remotes.insert(
            9,
            Remote {
                kind: 2,
                left: false,
                spawned: true,
                vehicle: 23,
            },
        );
        host.visual.insert(23, clean.clone());
        assert_eq!(st.set(23, &a, &mut host), Err("not vehicle owner"));

        host.tuning_all = true;
        host.tick(900, &mut st);
        assert!(st.restoring(9) && host.writes == 0 && host.visual[&23] == clean);
        host.tuning_all = false;
        host.tick(100, &mut st);
        host.loaded = false;
        host.tick(450, &mut st);
        assert_eq!(host.writes, 0);
        host.loaded = true;
        host.tick(350, &mut st);
        assert!(!st.restoring(9) && host.visual[&23] == b && host.writes == 1);
        assert_eq!(st.applied, 1);
        assert_eq!(st.errors, 3);

        host.visual.insert(23, drift);
        host.tick(400, &mut st);
        host.visual.insert(23, a.clone());
        host.tick(500, &mut st);

        host.remotes.clear();
        host.owner.insert(9, 2);
        host.my_vehicles.push((9, 23));
        st.handover(9, 2, host.clock, &mut host);
        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 2, 2, &b), &mut host);
        host.tick(1000, &mut st);
        assert_eq!(host.deformations().len(), 0);
        assert_eq!(host.writes, 2);
        assert_eq!(host.visual[&23], b);

        host.tick(400, &mut st);
        assert_eq!(host.deformations().len(), 0);
        st.set(23, &clean, &mut host).unwrap();
        host.tick(100, &mut st);
        assert_eq!(
            host.deformations().last().unwrap(),
            &dentpacket::deformation(9, 2, 3, &clean)
        );
        let last = host.deformations().last().unwrap().clone();
        st.receive(KIND_DEFORMATION, &last, &mut host);
        host.tick(500, &mut st);
        host.visual.insert(23, a.clone());
        st.leaving(9, host.clock, &mut host);
        assert_eq!(
            host.deformations().last().unwrap(),
            &dentpacket::deformation(9, 2, 4, &a)
        );
        st.introduce(9, false);
        let last = host.deformations().last().unwrap().clone();
        st.receive(KIND_DEFORMATION, &last, &mut host);
        assert!(st.cars.is_empty());
    }

    #[test]
    fn reentry_invalidate_incompatible_and_pristine_set() {
        let mut host = Mock::new();
        let mut st = State::default();
        let clean = shape(0.0);
        let a = shape(1.0);
        let b = shape(2.0);
        st.hello(&mut host);
        st.receive(KIND_HELLO_DEFORMATION, &[], &mut host);
        host.my_id = 2;
        host.my_vehicles.clear();
        host.owner.insert(9, 1);
        host.remotes.insert(
            9,
            Remote {
                kind: 2,
                left: false,
                spawned: true,
                vehicle: 77,
            },
        );
        host.visual.insert(77, clean.clone());
        st.introduce(9, true);
        st.handover(9, 3, host.clock, &mut host);
        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 3, 4, &a), &mut host);
        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 3, 3, &clean), &mut host);
        host.tick(100, &mut st);
        host.tick(400, &mut st);
        assert_eq!(host.visual[&77], a);
        assert_eq!(st.received, 1);

        host.visual.insert(77, clean.clone());
        st.invalidate(9, host.clock);
        host.tick(600, &mut st);
        assert_eq!(host.visual[&77], a);

        let mut incompatible = b.clone();
        incompatible[24] = 1;
        st.receive(
            KIND_DEFORMATION,
            &dentpacket::deformation(9, 3, 5, &incompatible),
            &mut host,
        );
        let before = host.deformations().len();
        host.tick(400, &mut st);
        assert_eq!(host.deformations().len(), before);
        assert_eq!(host.visual[&77], a);
        assert!(!st.restoring(9));

        host.remotes.clear();
        host.owner.insert(9, 2);
        host.my_vehicles.push((9, 77));
        host.visual.insert(77, clean.clone());
        st.handover(9, 4, host.clock, &mut host);
        host.tick(400, &mut st);
        host.tick(400, &mut st);
        let ups = host.deformations();
        assert_eq!(ups.len(), before + 1);
        assert_eq!(ups.last().unwrap(), &dentpacket::deformation(9, 4, 6, &clean));

        let last = ups.last().unwrap().clone();
        st.receive(KIND_DEFORMATION, &last, &mut host);
        st.appearance(9, K_MODEL + 1);
        st.receive(KIND_DEFORMATION, &dentpacket::deformation(9, 4, 7, &b), &mut host);
        assert!(st.cars[&9].confirmed.is_empty());

        st.reset();
        host.visual.insert(45, clean);
        assert_eq!(st.set(45, &a, &mut host), Ok(()));
        assert_eq!(host.visual[&45], a);
        assert!(st.set(45, &a[..a.len() - 1], &mut host).is_err());
        assert_eq!(st.set(45, &a, &mut host), Ok(()));
    }

    #[test]
    fn rel_pending_blocks_proposal_and_retry_backs_off() {
        let mut host = Mock::new();
        let mut st = State::default();
        let clean = shape(0.0);
        let b = shape(2.0);
        host.owner.insert(9, 1);
        host.my_vehicles.push((9, 11));
        host.visual.insert(11, clean);
        st.hello(&mut host);
        st.receive(KIND_HELLO_DEFORMATION, &[], &mut host);
        st.introduce(9, true);
        host.clock = 1000;
        host.tick(0, &mut st);
        host.clock = 1300;
        host.tick(0, &mut st);
        assert!(host.deformations().is_empty());

        host.rel_pending = 128;
        host.visual.insert(11, b.clone());
        host.clock += 300;
        host.tick(0, &mut st);
        assert!(host.deformations().is_empty());
        host.rel_pending = 0;
        host.clock += 125;
        host.tick(0, &mut st);
        let ups = host.deformations();
        assert_eq!(ups.len(), 1);
        assert_eq!(ups[0], dentpacket::deformation(9, 0, 1, &b));
        assert_eq!(st.cars[&9].attempts, 1);
        assert_eq!(st.cars[&9].retry_at, host.clock + K_RETRY_FAST_MS);

        host.clock += K_RETRY_FAST_MS;
        host.tick(0, &mut st);
        assert_eq!(host.deformations().len(), 2);
        assert_eq!(st.cars[&9].attempts, 2);
        host.clock += K_RETRY_FAST_MS;
        host.tick(0, &mut st);
        assert_eq!(host.deformations().len(), 3);
        assert_eq!(st.cars[&9].attempts, 3);
        host.clock += K_RETRY_FAST_MS;
        host.tick(0, &mut st);
        assert_eq!(host.deformations().len(), 3);
        host.clock += K_RETRY_SLOW_MS - K_RETRY_FAST_MS;
        host.tick(0, &mut st);
        assert_eq!(host.deformations().len(), 4);
    }
}
