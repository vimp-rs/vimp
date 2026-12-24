use crate::tuning_pace::{Change, Pace};
use crate::tuning_replica::{
    change as tuning_change, compatible, restore, same_equipment, validate, Equipment, Hashes,
    Replica, Shop, Snapshot,
};
use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

pub const KIND_HELLO_TUNING: u8 = 70;
pub const KIND_TUNING: u8 = 71;
pub const KIND_TUNING_ASK: u8 = 77;
pub const K_MAX_TUNING_ASK: usize = 6 + 4 * 64;
pub const K_STEP_MS: u64 = 50;
pub const K_SEND_MS: u64 = 150;
pub const K_REPORT_MS: u64 = 60000;
pub const K_REFIT_TIMEOUT_MS: u64 = 9000;
pub const K_AUDIT_MS: u64 = 5000;
pub const K_RETRY_FAST_MS: u64 = 2000;
pub const K_RETRY_SLOW_MS: u64 = 8000;
pub const K_REL_MAX_PENDING: usize = 128;

pub type Vehicle = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    pub net: u16,
    pub vehicle: Vehicle,
    pub local: bool,
    pub traffic: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Car {
    pub replica: Replica,
    pub vehicle: Vehicle,
    pub seen: u64,
    pub next_read: u64,
    pub retry_at: u64,
    pub first_seen: u64,
    pub deadline: u64,
    pub audit: u64,
    pub touched: bool,
    pub emptied: Hashes,
    pub items: Hashes,
    pub asked: bool,
}

impl Deref for Car {
    type Target = Replica;

    fn deref(&self) -> &Self::Target {
        &self.replica
    }
}

impl DerefMut for Car {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.replica
    }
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
    pub pace: Pace<Vehicle>,
}

pub trait Host {
    fn available(&mut self) -> bool;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: &str);
    fn is_owner(&mut self, net: u16) -> bool;
    fn faulted(&mut self) -> bool;
    fn rel_pending(&mut self) -> usize;
    fn sent_vehicle_net(&mut self) -> u16;
    fn shared_vehicle_net(&mut self, vehicle: Vehicle) -> (u16, bool);
    fn vehicle_valid(&mut self, vehicle: Vehicle) -> bool;
    fn visits(&mut self) -> Vec<Visit>;
    fn has_remote(&mut self, net: u16) -> bool;
    fn slot_of(&mut self, item: u32) -> u32;
    fn after_preset(&mut self, net: u16, now: u64);
    fn invalidate_deformation(&mut self, net: u16, now: u64);
    fn refit_copy(&mut self, net: u16, vehicle: Vehicle, now: u64);
    fn shop_open(&mut self, vehicle: Vehicle) -> Option<&'static str>;
    fn shop_identity(&mut self, vehicle: Vehicle, out: &mut Snapshot) -> Option<&'static str>;
    fn shop_waiting(&mut self, vehicle: Vehicle, pending: &mut bool) -> Option<&'static str>;
    fn shop_installed(&mut self, vehicle: Vehicle, out: &mut Hashes) -> Option<&'static str>;
    fn shop_list(&mut self, vehicle: Vehicle, slot: u32, out: &mut Hashes) -> Option<&'static str>;
    fn shop_unchanged(&mut self, vehicle: Vehicle, before: &Snapshot) -> Option<&'static str>;
    fn shop_writable(&mut self, vehicle: Vehicle, copy_net: Option<u16>) -> bool;
    fn shop_links(&mut self, vehicle: Vehicle, out: &mut Hashes) -> bool;
    fn shop_read(&mut self, vehicle: Vehicle, slot: u32, item: &mut u32) -> Option<&'static str>;
    fn shop_replace(&mut self, vehicle: Vehicle, old: u32, item: u32) -> Option<&'static str>;
    fn shop_apply(
        &mut self,
        vehicle: Vehicle,
        copy_net: Option<u16>,
        now: &Snapshot,
        remove: &Hashes,
        add: &Hashes,
    ) -> Option<&'static str>;
}

pub fn read_tuning_ask(body: &[u8]) -> Option<(u16, u16, Hashes, Hashes)> {
    if body.len() < 10
        || body.len() > K_MAX_TUNING_ASK
        || body.len() != 6 + 4 * (body[4] as usize + body[5] as usize)
    {
        return None;
    }
    let net = u16::from_le_bytes(body[..2].try_into().ok()?);
    let epoch = u16::from_le_bytes(body[2..4].try_into().ok()?);
    let emptied_len = body[4] as usize;
    let items_len = body[5] as usize;
    let mut emptied = Vec::with_capacity(emptied_len);
    for bytes in body[6..6 + 4 * emptied_len].chunks_exact(4) {
        emptied.push(u32::from_le_bytes(bytes.try_into().ok()?));
    }
    let mut items = Vec::with_capacity(items_len);
    for bytes in body[6 + 4 * emptied_len..].chunks_exact(4) {
        items.push(u32::from_le_bytes(bytes.try_into().ok()?));
    }
    if net == 0 || emptied.contains(&0) || items.contains(&0) {
        return None;
    }
    Some((net, epoch, emptied, items))
}

fn to_proto(parts: &Equipment) -> vimp_proto::blob::Equipment {
    vimp_proto::blob::Equipment {
        model: parts.model,
        kit: parts.kit,
        preset: parts.preset,
        installed: parts.installed.clone().into_boxed_slice(),
    }
}

fn from_proto(parts: vimp_proto::blob::Equipment) -> Equipment {
    Equipment {
        model: parts.model,
        kit: parts.kit,
        preset: parts.preset,
        installed: Vec::from(parts.installed),
    }
}

struct HostShop<'a, H: Host> {
    host: &'a mut H,
    vehicle: Vehicle,
    copy_net: Option<u16>,
}

impl<H: Host> HostShop<'_, H> {
    fn open(&mut self) -> Option<&'static str> {
        self.host.shop_open(self.vehicle)
    }
}

impl<H: Host> Shop for HostShop<'_, H> {
    fn list(&mut self, slot: u32, out: &mut Hashes) -> Option<&'static str> {
        self.host.shop_list(self.vehicle, slot, out)
    }

    fn writable(&mut self) -> bool {
        self.host.shop_writable(self.vehicle, self.copy_net)
    }

    fn identity(&mut self, out: &mut Snapshot) -> Option<&'static str> {
        self.host.shop_identity(self.vehicle, out)
    }

    fn waiting(&mut self, pending: &mut bool) -> Option<&'static str> {
        self.host.shop_waiting(self.vehicle, pending)
    }

    fn installed(&mut self, out: &mut Hashes) -> Option<&'static str> {
        self.host.shop_installed(self.vehicle, out)
    }

    fn links(&mut self, linked: &mut Hashes) -> bool {
        self.host.shop_links(self.vehicle, linked)
    }

    fn apply(&mut self, now: &Snapshot, remove: &Hashes, add: &Hashes) -> Option<&'static str> {
        self.host
            .shop_apply(self.vehicle, self.copy_net, now, remove, add)
    }

    fn unchanged(&mut self, before: &Snapshot) -> Option<&'static str> {
        self.host.shop_unchanged(self.vehicle, before)
    }

    fn read(&mut self, slot: u32, item: &mut u32) -> Option<&'static str> {
        self.host.shop_read(self.vehicle, slot, item)
    }

    fn replace(&mut self, old: u32, item: u32) -> Option<&'static str> {
        self.host.shop_replace(self.vehicle, old, item)
    }
}

fn measure<H: Host>(shop: &mut HostShop<'_, H>, out: &mut Snapshot) -> Option<&'static str> {
    if let Some(error) = shop.open() {
        return Some(error);
    }
    if let Some(error) = shop.identity(out) {
        return Some(error);
    }
    if let Some(error) = shop.waiting(&mut out.pending) {
        return Some(error);
    }
    if out.pending {
        return Some("tuning pending");
    }
    if let Some(error) = shop.installed(&mut out.installed) {
        return Some(error);
    }
    validate(&out.equipment())
}

fn fit<H: Host>(vehicle: Vehicle, change: &Change, host: &mut H) -> Option<&'static str> {
    if let Some(error) = host.shop_open(vehicle) {
        return Some(error);
    }
    let mut shop = HostShop {
        host,
        vehicle,
        copy_net: None,
    };
    tuning_change(&mut shop, change.slot, change.item, true)
}

impl State {
    pub fn reset(&mut self) {
        let pace = std::mem::take(&mut self.pace);
        *self = State::default();
        self.pace = pace;
    }

    pub fn ours<H: Host>(&mut self, host: &mut H, net: u16) -> bool {
        host.is_owner(net)
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.reset();
        if !host.available() {
            return;
        }
        self.requested = true;
        host.send_blob(KIND_HELLO_TUNING, &[]);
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
        if c.replica.model != 0 && c.replica.model != model {
            let epoch = c.replica.epoch;
            *c = Car::default();
            c.replica.epoch = epoch;
        }
        c.replica.model = model;
    }

    pub fn handover(&mut self, net: u16, epoch: u16, now: u64) {
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if c.replica.epoch == epoch {
            return;
        }
        c.replica.handover(epoch);
        c.retry_at = 0;
        c.deadline = 0;
        c.emptied.clear();
        c.items.clear();
        c.next_read = now + if c.replica.version != 0 { 100 } else { 900 };
    }

    pub fn invalidate(&mut self, net: u16, now: u64) {
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if c.replica.version == 0 {
            return;
        }
        c.replica.reset_fit();
        c.next_read = now + 500;
        c.deadline = 0;
    }

    pub fn equipped<H: Host>(&self, host: &mut H, net: u16) -> bool {
        if !self.active || host.faulted() {
            return false;
        }
        match self.cars.get(&net) {
            Some(c) => c.replica.version != 0 && !c.replica.failed,
            None => false,
        }
    }

    pub fn blocked<H: Host>(&self, host: &mut H, net: u16, now: u64) -> bool {
        if !self.active {
            return false;
        }
        let Some(c) = self.cars.get(&net) else {
            return false;
        };
        if host.faulted() {
            return false;
        }
        if c.replica.applying {
            return true;
        }
        !host.is_owner(net)
            && c.replica.version == 0
            && (c.first_seen == 0 || now < c.first_seen + 1400)
    }

    pub fn receive<H: Host>(&mut self, kind: u8, body: &[u8], host: &mut H) {
        if kind == KIND_HELLO_TUNING {
            if self.requested && body.is_empty() && !self.active {
                self.active = true;
                host.log("tuning: negotiated vehicle equipment");
            }
            return;
        }
        if !self.active {
            return;
        }
        if kind == KIND_TUNING_ASK {
            let Some((net, epoch, emptied, items)) = read_tuning_ask(body) else {
                self.errors = self.errors.wrapping_add(1);
                return;
            };
            let Some(c) = self.cars.get_mut(&net) else {
                return;
            };
            if c.replica.epoch != epoch || !host.is_owner(net) {
                return;
            }
            c.emptied.extend_from_slice(&emptied);
            c.items.extend_from_slice(&items);
            c.asked = true;
            return;
        }
        if kind != KIND_TUNING {
            return;
        }
        let Some((net, epoch, version, incoming)) = vimp_proto::blob::read_tuning(body) else {
            self.errors = self.errors.wrapping_add(1);
            return;
        };
        let incoming = from_proto(incoming);
        let owner = host.is_owner(net);
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if !c.replica.receive(epoch, version, incoming, owner) {
            return;
        }
        self.received = self.received.wrapping_add(1);
        if c.replica.sent.installed.is_empty() {
            c.retry_at = 0;
        }
        if c.replica.applying {
            c.deadline = 0;
            c.next_read = 0;
        }
    }

    pub fn publish<H: Host>(&mut self, net: u16, now: u64, host: &mut H) {
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if c.replica.sent.installed.is_empty()
            || !host.is_owner(net)
            || c.replica.applying
            || c.replica.failed
            || now < c.retry_at
            || host.rel_pending() >= K_REL_MAX_PENDING
        {
            return;
        }
        let revision = c.replica.next();
        let body = vimp_proto::blob::tuning(net, c.replica.epoch, revision, &to_proto(&c.replica.sent));
        if body.is_empty() {
            return;
        }
        host.send_blob(KIND_TUNING, &body);
        c.retry_at = now + if c.retry_at != 0 { K_RETRY_SLOW_MS } else { K_RETRY_FAST_MS };
        self.next_send = now + K_SEND_MS;
        self.cursor = net;
        self.sent = self.sent.wrapping_add(1);
    }

    pub fn leaving<H: Host>(&mut self, net: u16, now: u64, host: &mut H) {
        if !self.active || !host.is_owner(net) {
            return;
        }
        let Some(c) = self.cars.get_mut(&net) else {
            return;
        };
        if !host.vehicle_valid(c.vehicle) || c.replica.applying || c.replica.failed {
            return;
        }
        let mut current = Snapshot::default();
        {
            let mut shop = HostShop {
                host: &mut *host,
                vehicle: c.vehicle,
                copy_net: None,
            };
            if measure(&mut shop, &mut current).is_some() {
                return;
            }
        }
        if c.replica.model != 0 && c.replica.model != current.model {
            return;
        }
        let current_parts = current.equipment();
        if c.retry_at != 0 && !c.replica.sent.installed.is_empty() {
            if !c.replica.on_exit.installed.is_empty()
                || same_equipment(&current_parts, &c.replica.sent)
                || host.rel_pending() >= K_REL_MAX_PENDING
            {
                return;
            }
            c.replica.on_exit = current_parts;
            let revision = Replica::successor(c.replica.next());
            let body = vimp_proto::blob::tuning(
                net,
                c.replica.epoch,
                revision,
                &to_proto(&c.replica.on_exit),
            );
            host.send_blob(KIND_TUNING, &body);
            self.sent = self.sent.wrapping_add(1);
            c.retry_at = now + K_RETRY_FAST_MS;
            return;
        }
        c.replica.sent = if same_equipment(&current_parts, &c.replica.confirmed) {
            Equipment::default()
        } else {
            current_parts
        };
        self.publish(net, now, host);
    }

    fn finish_car<H: Host>(
        &mut self,
        net: u16,
        c: &mut Car,
        now: u64,
        error: Option<&'static str>,
        host: &mut H,
    ) {
        c.replica.applying = false;
        c.replica.failed = error.is_some();
        c.replica.candidate = Equipment::default();
        c.next_read = now + 400;
        c.audit = now + K_AUDIT_MS;
        match error {
            Some(error) => {
                self.errors = self.errors.wrapping_add(1);
                host.log(&format!(
                    "tuning: vehicle {} revision {} skipped: {}",
                    net, c.replica.version, error
                ));
            }
            None => {
                self.applied = self.applied.wrapping_add(1);
                host.log(&format!(
                    "tuning: vehicle {} revision {} verified, {} items after {} passes",
                    net,
                    c.replica.version,
                    c.replica.confirmed.installed.len(),
                    c.replica.passes
                ));
            }
        }
        if c.touched {
            host.after_preset(net, now);
            host.invalidate_deformation(net, now);
            host.refit_copy(net, c.vehicle, now);
            c.touched = false;
        }
    }

    fn check_car<H: Host>(
        &mut self,
        net: u16,
        c: &mut Car,
        local: bool,
        now: u64,
        fit_budget: &mut bool,
        host: &mut H,
    ) {
        let vehicle = c.vehicle;
        if c.replica.applying && c.deadline == 0 {
            c.deadline = now + K_REFIT_TIMEOUT_MS;
        }
        let mut current = Snapshot::default();
        let measured = {
            let mut shop = HostShop {
                host: &mut *host,
                vehicle,
                copy_net: None,
            };
            measure(&mut shop, &mut current)
        };
        if let Some(error) = measured {
            c.replica.candidate = Equipment::default();
            c.next_read = now + if c.replica.applying { 200 } else { 750 };
            if c.replica.applying && now >= c.deadline {
                self.finish_car(net, c, now, Some(error), host);
            }
            return;
        }
        if c.replica.model != 0 && c.replica.model != current.model {
            if c.replica.applying {
                self.finish_car(net, c, now, Some("vehicle model mismatch"), host);
            }
            c.next_read = now + 2000;
            return;
        }
        c.replica.model = current.model;
        let current_parts = current.equipment();
        if !c.replica.applying && local {
            let sent = host.sent_vehicle_net();
            let driving = sent > 0 && (sent >> 8) == net;
            c.next_read = now + if driving { 175 } else { 1200 };
            if !c.replica.stable(&current_parts) {
                c.next_read = now + 150;
                return;
            }
            if c.replica.sent.installed.is_empty()
                && !same_equipment(&c.replica.confirmed, &current_parts)
            {
                c.replica.sent = current_parts;
            }
            return;
        }
        if !c.replica.applying {
            c.audit = now + K_AUDIT_MS;
            if same_equipment(&current_parts, &c.replica.confirmed) {
                return;
            }
            c.replica.reset_fit();
            c.deadline = now + K_REFIT_TIMEOUT_MS;
        }
        c.next_read = now + 175;
        if now >= c.deadline {
            self.finish_car(net, c, now, Some("refit timed out"), host);
            return;
        }
        if current.kit != c.replica.confirmed.kit || current.preset != c.replica.confirmed.preset {
            c.replica.candidate = Equipment::default();
            return;
        }
        if !c.replica.stable(&current_parts) {
            return;
        }
        if same_equipment(&current_parts, &c.replica.confirmed) {
            self.finish_car(net, c, now, None, host);
            return;
        }
        if c.replica.passes >= 3 {
            self.finish_car(net, c, now, Some("equipment still differs"), host);
            return;
        }
        if !*fit_budget {
            return;
        }
        *fit_budget = false;
        let incompatible = {
            let mut shop = HostShop {
                host: &mut *host,
                vehicle,
                copy_net: None,
            };
            compatible(&mut shop, &current_parts, &c.replica.confirmed)
        };
        if let Some(error) = incompatible {
            self.finish_car(net, c, now, Some(error), host);
            return;
        }
        let changed = {
            let mut shop = HostShop {
                host: &mut *host,
                vehicle,
                copy_net: None,
            };
            shop.unchanged(&current)
        };
        if changed.is_some() {
            c.replica.candidate = Equipment::default();
            return;
        }
        let copy_net = if local { None } else { Some(net) };
        c.touched = true;
        let restored = {
            let mut shop = HostShop {
                host: &mut *host,
                vehicle,
                copy_net,
            };
            restore(&mut shop, &c.replica.confirmed)
        };
        if let Some(error) = restored {
            if error == "tuning pending" {
                c.replica.candidate = Equipment::default();
                return;
            }
            self.finish_car(net, c, now, Some(error), host);
            return;
        }
        c.replica.passes += 1;
        c.replica.candidate = Equipment::default();
        c.next_read = now + 500;
    }

    fn queue_asked<H: Host>(&mut self, net: u16, c: &mut Car, host: &mut H) {
        for slot in c.emptied.drain(..) {
            self.pace.put(c.vehicle, Change { slot, item: 0 });
        }
        for item in c.items.drain(..) {
            let slot = host.slot_of(item);
            if slot != 0 {
                self.pace.put(c.vehicle, Change { slot, item });
            } else {
                host.log(&format!(
                    "tuning: vehicle {}: the server asked for {:08X}, not an item of this game",
                    net, item
                ));
            }
        }
        c.emptied.clear();
        c.items.clear();
    }

    pub fn flush<H: Host>(&mut self, now: u64, host: &mut H) {
        if host.faulted() {
            self.pace.clear();
            return;
        }
        let mut pace = std::mem::take(&mut self.pace);
        {
            let cell = std::cell::RefCell::new(&mut *host);
            pace.step(
                now,
                |vehicle| {
                    let mut h = cell.borrow_mut();
                    let (net, _shared) = h.shared_vehicle_net(vehicle);
                    net == 0 || !self.blocked(&mut **h, net, now)
                },
                |vehicle, change| {
                    let mut h = cell.borrow_mut();
                    fit(vehicle, change, &mut **h)
                },
                |_vehicle, change, why| {
                    let mut h = cell.borrow_mut();
                    h.log(&format!(
                        "tuning: item {:08X} not fitted in slot {:08X}: {}",
                        change.item, change.slot, why
                    ));
                },
            );
        }
        self.pace = pace;
    }

    pub fn visit<H: Host>(
        &mut self,
        net: u16,
        vehicle: Vehicle,
        local: bool,
        now: u64,
        budget: &mut u32,
        fit_budget: &mut bool,
        host: &mut H,
    ) {
        let Some(mut c) = self.cars.remove(&net) else {
            return;
        };
        if !host.vehicle_valid(vehicle) {
            self.cars.insert(net, c);
            return;
        }
        c.seen = now;
        if vehicle != c.vehicle {
            c.vehicle = vehicle;
            c.replica.reset_fit();
            c.first_seen = now;
            c.next_read = c.next_read.max(now + 350);
            c.deadline = 0;
            c.touched = false;
        }
        if local && host.is_owner(net) && (!c.emptied.is_empty() || !c.items.is_empty()) {
            self.queue_asked(net, &mut c, host);
        }
        let ours = host.is_owner(net);
        if *budget == 0 || now < c.next_read || c.replica.failed || local != ours {
            self.cars.insert(net, c);
            return;
        }
        if !local && !c.replica.applying && (c.replica.version == 0 || now < c.audit) {
            self.cars.insert(net, c);
            return;
        }
        *budget -= 1;
        self.check_car(net, &mut c, local, now, fit_budget, host);
        self.cars.insert(net, c);
    }

    pub fn step<H: Host>(&mut self, now: u64, host: &mut H) {
        self.flush(now, host);
        if !self.active || now < self.next_step || host.faulted() {
            return;
        }
        self.next_step = now + K_STEP_MS;
        let mut budget = 6u32;
        let mut fit_budget = true;
        for v in host.visits() {
            if v.traffic {
                let eligible = self
                    .cars
                    .get(&v.net)
                    .map(|c| c.replica.version != 0 || c.asked)
                    .unwrap_or(false);
                if !eligible {
                    continue;
                }
            }
            self.visit(
                v.net,
                v.vehicle,
                v.local,
                now,
                &mut budget,
                &mut fit_budget,
                host,
            );
        }
        let gone: Vec<u16> = self
            .cars
            .iter()
            .filter(|(net, c)| {
                c.seen != 0 && c.seen != now && !host.has_remote(**net)
            })
            .map(|(net, _)| *net)
            .collect();
        for net in gone {
            self.cars.remove(&net);
        }
        if now >= self.next_send {
            let keys: Vec<u16> = self.cars.keys().copied().collect();
            if !keys.is_empty() {
                let start = keys.partition_point(|&key| key <= self.cursor);
                for i in 0..keys.len() {
                    let net = keys[(start + i) % keys.len()];
                    let eligible = match self.cars.get(&net) {
                        Some(c) => {
                            !c.replica.sent.installed.is_empty()
                                && now >= c.retry_at
                                && host.is_owner(net)
                        }
                        None => false,
                    };
                    if eligible {
                        self.publish(net, now, host);
                        break;
                    }
                }
            }
        }
        if now >= self.report {
            host.log(&format!(
                "tuning: {} tracked, sent {}, received {}, applied {}, errors {}",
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

    const K_NET: u16 = 17;
    const K_CAR: Vehicle = 7;
    const K_MODEL: u64 = 0xFEDC_BA98_7654_3210;
    const ENTITY_VEHICLE: i32 = 2;

    fn factory() -> Equipment {
        Equipment {
            model: K_MODEL,
            kit: 2,
            preset: 0,
            installed: vec![99, 1],
        }
    }

    fn tuned() -> Equipment {
        Equipment {
            model: K_MODEL,
            kit: 2,
            preset: 0,
            installed: vec![99, 3, 0xE000_0001],
        }
    }

    #[derive(Clone)]
    struct Remote {
        kind: i32,
        left: bool,
        spawned: bool,
        ped: Vehicle,
    }

    #[derive(Clone)]
    struct Copy {
        v: Vehicle,
        have_read: bool,
        parts_settled: bool,
        told_windows: u8,
        told_tyres: u8,
        smash_check: u8,
        parts_after: u64,
    }

    impl Copy {
        fn new(v: Vehicle) -> Self {
            Copy {
                v,
                have_read: true,
                parts_settled: true,
                told_windows: 1,
                told_tyres: 1,
                smash_check: 1,
                parts_after: 0,
            }
        }
    }

    struct Game {
        clock: u64,
        equipment: Equipment,
        pending: bool,
        reject: bool,
        extra_on_first_fit: bool,
        fits: Vec<u64>,
        reads: u32,
        queries: u32,
        writes: u32,
        plates: u32,
        dents: u32,
        hellos: u32,
        uploads: Vec<Vec<u8>>,
    }

    impl Game {
        fn new() -> Self {
            Game {
                clock: 0,
                equipment: factory(),
                pending: false,
                reject: false,
                extra_on_first_fit: false,
                fits: Vec::new(),
                reads: 0,
                queries: 0,
                writes: 0,
                plates: 0,
                dents: 0,
                hellos: 0,
                uploads: Vec::new(),
            }
        }
    }

    struct Mock {
        game: Game,
        object_from_ref: bool,
        faulted: bool,
        my_id: u16,
        sent_vehicle: u16,
        net_owner: BTreeMap<u16, u16>,
        my_vehicles: BTreeMap<u8, (u16, Vehicle)>,
        remotes: BTreeMap<u16, Remote>,
        copies: BTreeMap<u16, Copy>,
        rel_pending: usize,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                game: Game::new(),
                object_from_ref: true,
                faulted: false,
                my_id: 1,
                sent_vehicle: (K_NET << 8) | 255,
                net_owner: BTreeMap::new(),
                my_vehicles: BTreeMap::new(),
                remotes: BTreeMap::new(),
                copies: BTreeMap::new(),
                rel_pending: 0,
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn available(&mut self) -> bool {
            self.object_from_ref && !self.faulted
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            if kind == KIND_HELLO_TUNING && body.is_empty() {
                self.game.hellos += 1;
            }
            if kind == KIND_TUNING {
                self.game.uploads.push(body.to_vec());
            }
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn is_owner(&mut self, net: u16) -> bool {
            self.my_id > 0 && self.net_owner.get(&net).copied() == Some(self.my_id)
        }

        fn faulted(&mut self) -> bool {
            self.faulted
        }

        fn rel_pending(&mut self) -> usize {
            self.rel_pending
        }

        fn sent_vehicle_net(&mut self) -> u16 {
            self.sent_vehicle
        }

        fn shared_vehicle_net(&mut self, vehicle: Vehicle) -> (u16, bool) {
            if vehicle == K_CAR {
                (K_NET, true)
            } else {
                (0, false)
            }
        }

        fn vehicle_valid(&mut self, vehicle: Vehicle) -> bool {
            vehicle != 0
        }

        fn visits(&mut self) -> Vec<Visit> {
            let mut out = Vec::new();
            for &(net, vehicle) in self.my_vehicles.values() {
                out.push(Visit {
                    net,
                    vehicle,
                    local: true,
                    traffic: false,
                });
            }
            for (&net, r) in &self.remotes {
                if r.kind == ENTITY_VEHICLE && !r.left && r.spawned && net < 0xFF00 {
                    out.push(Visit {
                        net,
                        vehicle: r.ped,
                        local: false,
                        traffic: false,
                    });
                }
            }
            out
        }

        fn has_remote(&mut self, net: u16) -> bool {
            self.remotes.contains_key(&net)
        }

        fn slot_of(&mut self, item: u32) -> u32 {
            if item != 0 && item < 5 {
                10
            } else if item == 0xE000_0001 {
                11
            } else {
                0
            }
        }

        fn after_preset(&mut self, net: u16, _now: u64) {
            if net == K_NET {
                self.game.plates += 1;
            }
        }

        fn invalidate_deformation(&mut self, net: u16, _now: u64) {
            if net == K_NET {
                self.game.dents += 1;
            }
        }

        fn refit_copy(&mut self, net: u16, vehicle: Vehicle, now: u64) {
            if let Some(copy) = self.copies.get_mut(&net) {
                if copy.v == vehicle {
                    copy.have_read = false;
                    copy.parts_settled = false;
                    copy.told_windows = 0;
                    copy.told_tyres = 0;
                    copy.smash_check = 0;
                    copy.parts_after = now + 500;
                }
            }
        }

        fn shop_open(&mut self, vehicle: Vehicle) -> Option<&'static str> {
            if vehicle == K_CAR {
                None
            } else {
                Some("invalid vehicle")
            }
        }

        fn shop_identity(&mut self, _vehicle: Vehicle, out: &mut Snapshot) -> Option<&'static str> {
            out.model = self.game.equipment.model;
            out.kit = self.game.equipment.kit;
            out.preset = self.game.equipment.preset;
            None
        }

        fn shop_waiting(&mut self, _vehicle: Vehicle, pending: &mut bool) -> Option<&'static str> {
            *pending = self.game.pending;
            None
        }

        fn shop_installed(&mut self, _vehicle: Vehicle, out: &mut Hashes) -> Option<&'static str> {
            self.game.reads += 1;
            *out = self.game.equipment.installed.clone();
            None
        }

        fn shop_list(&mut self, _vehicle: Vehicle, slot: u32, out: &mut Hashes) -> Option<&'static str> {
            self.game.queries += 1;
            match slot {
                0 => *out = vec![10, 11],
                10 => *out = vec![1, 3, 4],
                11 => *out = vec![0xE000_0001],
                _ => return Some("unknown slot"),
            }
            None
        }

        fn shop_unchanged(&mut self, _vehicle: Vehicle, before: &Snapshot) -> Option<&'static str> {
            if same_equipment(&before.equipment(), &self.game.equipment) {
                None
            } else {
                Some("changed")
            }
        }

        fn shop_writable(&mut self, vehicle: Vehicle, copy_net: Option<u16>) -> bool {
            match copy_net {
                Some(net) => {
                    net == K_NET
                        && self
                            .remotes
                            .get(&net)
                            .map(|r| r.ped == vehicle)
                            .unwrap_or(false)
                }
                None => self.net_owner.get(&K_NET).copied().unwrap_or(0) == self.my_id,
            }
        }

        fn shop_links(&mut self, _vehicle: Vehicle, linked: &mut Hashes) -> bool {
            *linked = vec![0xE000_0001];
            true
        }

        fn shop_read(&mut self, vehicle: Vehicle, slot: u32, item: &mut u32) -> Option<&'static str> {
            *item = 0;
            let mut options = Vec::new();
            if let Some(error) = self.shop_list(vehicle, slot, &mut options) {
                return Some(error);
            }
            for &part in &self.game.equipment.installed {
                if options.contains(&part) {
                    *item = part;
                }
            }
            None
        }

        fn shop_replace(&mut self, _vehicle: Vehicle, old: u32, item: u32) -> Option<&'static str> {
            self.game.fits.push(self.game.clock);
            let installed = &mut self.game.equipment.installed;
            installed.retain(|&part| part != old);
            if item != 0 {
                installed.push(item);
            }
            None
        }

        fn shop_apply(
            &mut self,
            _vehicle: Vehicle,
            _copy_net: Option<u16>,
            _now: &Snapshot,
            remove: &Hashes,
            add: &Hashes,
        ) -> Option<&'static str> {
            self.game.writes += 1;
            if self.game.reject {
                return None;
            }
            let installed = &mut self.game.equipment.installed;
            for &part in remove {
                let Some(pos) = installed.iter().position(|&x| x == part) else {
                    return Some("invalid removal");
                };
                if part == 99 {
                    return Some("invalid removal");
                }
                installed.remove(pos);
            }
            installed.extend_from_slice(add);
            if self.game.extra_on_first_fit && self.game.writes == 1 {
                installed.push(4);
            }
            None
        }
    }

    fn advance(ms: u64, st: &mut State, h: &mut Mock) {
        let end = h.game.clock + ms;
        while h.game.clock < end {
            h.game.clock += 50;
            let now = h.game.clock;
            st.step(now, h);
        }
    }

    fn connect(owner: bool, st: &mut State, h: &mut Mock) {
        h.game = Game::new();
        st.pace.clear();
        h.my_vehicles.clear();
        h.remotes.clear();
        h.copies.clear();
        h.rel_pending = 0;
        st.hello(h);
        st.introduce(K_NET, true);
        st.appearance(K_NET, K_MODEL);
        h.net_owner.insert(K_NET, if owner { h.my_id } else { 2 });
        if owner {
            h.my_vehicles.insert(1, (K_NET, K_CAR));
        } else {
            h.remotes.insert(
                K_NET,
                Remote {
                    kind: ENTITY_VEHICLE,
                    left: false,
                    spawned: true,
                    ped: K_CAR,
                },
            );
            h.copies.insert(K_NET, Copy::new(K_CAR));
        }
    }

    fn accept(st: &mut State, h: &mut Mock) {
        st.receive(KIND_HELLO_TUNING, &[], h);
    }

    fn blocked(st: &State, h: &mut Mock) -> bool {
        let now = h.game.clock;
        st.blocked(h, K_NET, now)
    }

    fn deliver(version: u32, parts: &Equipment, st: &mut State, h: &mut Mock) {
        deliver_epoch(version, parts, 0, st, h);
    }

    fn deliver_epoch(version: u32, parts: &Equipment, epoch: u16, st: &mut State, h: &mut Mock) {
        let body = vimp_proto::blob::tuning(K_NET, epoch, version, &to_proto(parts));
        st.receive(KIND_TUNING, &body, h);
    }

    #[test]
    fn negotiation_initial_report_echo_leaving_and_epoch() {
        let mut st = State::default();
        let mut h = Mock::new();
        h.object_from_ref = false;
        connect(true, &mut st, &mut h);
        accept(&mut st, &mut h);
        assert!(!st.active && h.game.hellos == 0);
        h.object_from_ref = true;
        connect(true, &mut st, &mut h);
        st.receive(KIND_HELLO_TUNING, &[1], &mut h);
        deliver(1, &tuned(), &mut st, &mut h);
        advance(3000, &mut st, &mut h);
        assert!(h.game.hellos == 1 && !st.active && h.game.reads == 0 && h.game.uploads.is_empty());

        accept(&mut st, &mut h);
        advance(400, &mut st, &mut h);
        assert!(h.game.reads == 1 && h.game.uploads.is_empty());
        h.game.equipment = tuned();
        advance(150, &mut st, &mut h);
        assert!(h.game.uploads.is_empty());
        h.game.pending = true;
        advance(800, &mut st, &mut h);
        assert!(h.game.uploads.is_empty());
        h.game.pending = false;
        advance(1000, &mut st, &mut h);
        assert!(h.game.uploads.len() == 1 && h.game.uploads[0] == vimp_proto::blob::tuning(K_NET, 0, 1, &to_proto(&tuned())));
        h.game.equipment = factory();
        advance(500, &mut st, &mut h);
        assert!(h.game.uploads.len() == 1);
        st.receive(KIND_TUNING, &h.game.uploads[0].clone(), &mut h);
        advance(500, &mut st, &mut h);
        assert!(h.game.uploads.len() == 2 && h.game.uploads[1] == vimp_proto::blob::tuning(K_NET, 0, 2, &to_proto(&factory())));
        st.receive(KIND_TUNING, &h.game.uploads[1].clone(), &mut h);
        h.game.equipment.installed.reverse();
        advance(6000, &mut st, &mut h);
        assert!(h.game.uploads.len() == 2 && h.game.queries == 0 && h.game.writes == 0);
        h.game.equipment = tuned();
        let now = h.game.clock;
        st.leaving(K_NET, now, &mut h);
        assert!(h.game.uploads.len() == 3 && h.game.uploads[2] == vimp_proto::blob::tuning(K_NET, 0, 3, &to_proto(&tuned())));
        h.game.equipment = factory();
        st.leaving(K_NET, now, &mut h);
        st.leaving(K_NET, now, &mut h);
        assert!(h.game.uploads.len() == 4 && h.game.uploads[3] == vimp_proto::blob::tuning(K_NET, 0, 4, &to_proto(&factory())));
        deliver(3, &tuned(), &mut st, &mut h);
        assert!(!st.blocked(&mut h, K_NET, now) && same_equipment(&st.cars.get(&K_NET).unwrap().sent, &factory()));
        deliver(4, &factory(), &mut st, &mut h);
        assert!(!st.blocked(&mut h, K_NET, now) && st.cars.get(&K_NET).unwrap().sent.installed.is_empty());
        h.game.equipment = tuned();
        st.leaving(K_NET, now, &mut h);
        h.game.equipment = factory();
        st.leaving(K_NET, now, &mut h);
        deliver(6, &factory(), &mut st, &mut h);
        assert!(!st.blocked(&mut h, K_NET, now) && st.cars.get(&K_NET).unwrap().sent.installed.is_empty());
        advance(3000, &mut st, &mut h);
        assert!(h.game.uploads.len() == 6 && h.game.writes == 0);
    }

    #[test]
    fn legacy_owner_hold_extra_linked_part_and_promotion() {
        let mut st = State::default();
        let mut h = Mock::new();
        connect(false, &mut st, &mut h);
        accept(&mut st, &mut h);
        advance(500, &mut st, &mut h);
        assert!(blocked(&st, &mut h) && h.game.reads == 0);
        advance(1500, &mut st, &mut h);
        assert!(!blocked(&st, &mut h));
        let mut other = tuned();
        other.model ^= 1;
        deliver(1, &other, &mut st, &mut h);
        deliver_epoch(1, &tuned(), 1, &mut st, &mut h);
        assert!(st.received == 0 && h.game.writes == 0);

        h.game.extra_on_first_fit = true;
        deliver(1, &tuned(), &mut st, &mut h);
        let now = h.game.clock;
        assert!(st.blocked(&mut h, K_NET, now) && h.game.reads == 0);
        advance(350, &mut st, &mut h);
        assert!(h.game.writes == 1 && h.game.dents == 0 && blocked(&st, &mut h));
        advance(2000, &mut st, &mut h);
        assert!(h.game.writes == 2 && st.applied == 1 && st.errors == 0 && !blocked(&st, &mut h));
        assert!(h.game.dents == 1 && h.game.plates == 1 && h.game.uploads.is_empty());
        assert!(same_equipment(&h.game.equipment, &tuned()));
        let copy = h.copies.get(&K_NET).unwrap();
        assert!(!copy.have_read && !copy.parts_settled && copy.smash_check == 0 && copy.told_windows == 0 && copy.told_tyres == 0);
        assert!(copy.parts_after > 0);
        deliver(1, &factory(), &mut st, &mut h);
        assert!(st.received == 1 && st.equipped(&mut h, K_NET) && !blocked(&st, &mut h));
        h.faulted = true;
        assert!(!st.equipped(&mut h, K_NET) && !blocked(&st, &mut h));
        h.faulted = false;

        h.game.equipment = factory();
        h.net_owner.insert(K_NET, h.my_id);
        h.my_vehicles.insert(1, (K_NET, K_CAR));
        h.remotes.clear();
        st.handover(K_NET, 1, h.game.clock);
        deliver(2, &factory(), &mut st, &mut h);
        advance(2500, &mut st, &mut h);
        assert!(h.game.writes == 3 && same_equipment(&h.game.equipment, &tuned()) && h.game.uploads.is_empty());
        h.game.equipment = factory();
        advance(600, &mut st, &mut h);
        assert!(h.game.uploads.len() == 1 && h.game.uploads[0] == vimp_proto::blob::tuning(K_NET, 1, 2, &to_proto(&factory())));
        st.introduce(K_NET, false);
        deliver_epoch(3, &tuned(), 1, &mut st, &mut h);
        advance(10000, &mut st, &mut h);
        assert!(!st.cars.contains_key(&K_NET) && h.game.uploads.len() == 1);
    }

    #[test]
    fn preset_delay_and_kit_validation() {
        let mut st = State::default();
        let mut h = Mock::new();
        connect(false, &mut st, &mut h);
        accept(&mut st, &mut h);
        let mut preset = tuned();
        preset.preset = 123;
        deliver(1, &preset, &mut st, &mut h);
        advance(2000, &mut st, &mut h);
        assert!(h.game.queries == 0 && h.game.writes == 0 && blocked(&st, &mut h));
        h.game.equipment.preset = preset.preset;
        let now = h.game.clock;
        st.invalidate(K_NET, now);
        advance(2000, &mut st, &mut h);
        assert!(st.applied == 1 && same_equipment(&h.game.equipment, &preset));

        connect(false, &mut st, &mut h);
        accept(&mut st, &mut h);
        let mut foreign = tuned();
        foreign.installed.push(0xBAD);
        deliver(1, &foreign, &mut st, &mut h);
        advance(1000, &mut st, &mut h);
        assert!(h.game.writes == 0 && !st.equipped(&mut h, K_NET) && st.errors == 1);
        foreign.installed = vec![3];
        deliver(2, &foreign, &mut st, &mut h);
        advance(1000, &mut st, &mut h);
        assert!(h.game.writes == 0 && h.game.plates == 0 && h.game.dents == 0 && st.errors == 2);
        deliver(3, &tuned(), &mut st, &mut h);
        advance(1500, &mut st, &mut h);
        assert!(st.applied == 1 && h.game.writes == 1);
    }

    #[test]
    fn rejected_fit_and_busy_queue_give_up() {
        let mut st = State::default();
        let mut h = Mock::new();
        connect(false, &mut st, &mut h);
        accept(&mut st, &mut h);
        h.game.reject = true;
        deliver(1, &tuned(), &mut st, &mut h);
        advance(15000, &mut st, &mut h);
        assert!(h.game.writes == 3 && st.applied == 0 && st.errors == 1 && !blocked(&st, &mut h));
        assert!(h.game.uploads.is_empty() && h.game.dents == 1);
        h.game.pending = true;
        deliver(2, &tuned(), &mut st, &mut h);
        advance(15000, &mut st, &mut h);
        assert!(h.game.writes == 3 && st.applied == 0 && st.errors == 2 && !blocked(&st, &mut h));
    }

    #[test]
    fn script_pace_and_server_ask() {
        let mut st = State::default();
        let mut h = Mock::new();
        connect(true, &mut st, &mut h);
        for i in 0..40u32 {
            st.pace.put(K_CAR, Change { slot: 10, item: 1 + (i % 2) * 2 });
            advance(50, &mut st, &mut h);
        }
        assert!(!h.game.fits.is_empty() && h.game.fits.len() <= 6);
        for i in 1..h.game.fits.len() {
            assert!(h.game.fits[i] >= h.game.fits[i - 1] + 350);
        }
        advance(1000, &mut st, &mut h);
        assert!(h.game.equipment.installed.contains(&3) && !st.pace.waiting(K_CAR));
        h.game.fits.clear();
        st.pace.put(K_CAR, Change { slot: 10, item: 77 });
        advance(3000, &mut st, &mut h);
        assert!(st.pace.waiting(K_CAR));
        advance(1000, &mut st, &mut h);
        assert!(!st.pace.waiting(K_CAR) && h.game.fits.is_empty());
        let now = h.game.clock;
        st.pace.replaced(K_CAR, now);
        assert!(st.pace.recent(K_CAR, now + 349) && !st.pace.recent(K_CAR, now + 350));

        let wire_ask = vec![2, 0, 1, 0, 1, 2, 9, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 5, 0, 0, 0];
        let parsed = read_tuning_ask(&wire_ask).unwrap();
        assert_eq!(parsed, (2, 1, vec![9], vec![u32::MAX, 5]));
        let mut bad = wire_ask.clone();
        bad.pop();
        assert!(read_tuning_ask(&bad).is_none());
        assert!(read_tuning_ask(&[2, 0, 1, 0, 0, 0]).is_none());

        let ask = |epoch: u16, item: u32, st: &mut State, h: &mut Mock| {
            let mut body = Vec::with_capacity(10);
            body.extend_from_slice(&K_NET.to_le_bytes());
            body.extend_from_slice(&epoch.to_le_bytes());
            body.push(0);
            body.push(1);
            body.extend_from_slice(&item.to_le_bytes());
            st.receive(KIND_TUNING_ASK, &body, h);
        };

        connect(true, &mut st, &mut h);
        ask(0, 3, &mut st, &mut h);
        advance(2000, &mut st, &mut h);
        assert!(h.game.fits.is_empty());
        accept(&mut st, &mut h);
        ask(1, 3, &mut st, &mut h);
        advance(2000, &mut st, &mut h);
        assert!(h.game.fits.is_empty());
        ask(0, 200, &mut st, &mut h);
        ask(0, 3, &mut st, &mut h);
        advance(3000, &mut st, &mut h);
        assert!(h.game.fits.len() == 1 && h.game.equipment.installed.contains(&3));
        st.receive(KIND_TUNING, &h.game.uploads[0].clone(), &mut h);
        advance(1000, &mut st, &mut h);
        assert!(
            h.game.uploads.last() != h.game.uploads.first()
                && st.cars.get(&K_NET).unwrap().sent.installed.contains(&3)
        );
        let empty_slot = vec![K_NET as u8, 0, 0, 0, 1, 0, 10, 0, 0, 0];
        st.receive(KIND_TUNING_ASK, &empty_slot, &mut h);
        advance(1000, &mut st, &mut h);
        assert!(h.game.fits.len() == 2 && !h.game.equipment.installed.contains(&3));
        connect(false, &mut st, &mut h);
        accept(&mut st, &mut h);
        ask(0, 3, &mut st, &mut h);
        advance(2000, &mut st, &mut h);
        assert!(h.game.fits.is_empty());
    }
}
