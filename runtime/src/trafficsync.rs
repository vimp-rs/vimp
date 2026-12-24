use std::collections::{BTreeMap, BTreeSet};

use crate::anim;
use crate::npcowner;
use crate::syncrates;
use crate::wire::{self, Item, Pose, Writer};

pub const KIND_HELLO_TRAFFIC: u8 = 45;
pub const KIND_TRAFFIC_RELEASE: u8 = 46;
pub const NODE_TRAFFIC: u8 = 16;
pub const TRAFFIC_DRIVEN: u8 = 1;
pub const TRAFFIC_PARKED: u8 = 2;
pub const LOCAL_TRAFFIC_BASE: u16 = 0x5000;
pub const K_KEEP_MARGIN: f32 = 25.0;
pub const K_YIELD_DELETES: usize = 8;
pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_LOCAL_SPAN: u16 = 0x1FFF;
pub const K_LOCAL_COUNT: u16 = 0x2000;

#[derive(Debug, Clone, PartialEq)]
pub struct SharedVeh {
    pub veh: u64,
    pub ptr: u64,
    pub net: u16,
    pub model: u64,
    pub kind: u8,
    pub meta_sent: bool,
    pub last_move: u64,
    pub claimed_at: u64,
    pub next_move: f64,
    pub prev: [f32; 3],
    pub prev_t: u64,
    pub version: u16,
}

impl Default for SharedVeh {
    fn default() -> Self {
        SharedVeh {
            veh: 0,
            ptr: 0,
            net: 0,
            model: 0,
            kind: TRAFFIC_DRIVEN,
            meta_sent: false,
            last_move: 0,
            claimed_at: 0,
            next_move: 0.0,
            prev: [0.0; 3],
            prev_t: 0,
            version: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemoteSnap {
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
    pub model: u64,
    pub spawned_model: u64,
    pub owner: u16,
    pub veh_net: u16,
    pub left: bool,
    pub stale: bool,
    pub have_info: bool,
    pub has_samples: bool,
    pub last_pos: [f32; 3],
    pub car_placed: bool,
}

impl Default for RemoteSnap {
    fn default() -> Self {
        RemoteSnap {
            kind: wire::ENTITY_PLAYER,
            spawned: false,
            ped: 0,
            model: 0,
            spawned_model: 0,
            owner: 0,
            veh_net: 0,
            left: false,
            stale: false,
            have_info: false,
            has_samples: false,
            last_pos: [0.0; 3],
            car_placed: false,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn traffic_radius(&mut self) -> f32;
    fn traffic_sync_on(&mut self) -> bool;
    fn parked_sync_on(&mut self) -> bool;
    fn traffic_every_ms(&mut self) -> f64;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn send_msg(&mut self, msg: Vec<u8>);
    fn queue_item(&mut self, item: Item);
    fn log(&mut self, line: &str);
    fn now_ms(&mut self) -> u64;
    fn next_seq(&mut self) -> u32;
    fn shared_now(&mut self, now: u64) -> u32;
    fn valid(&mut self, entity: u64) -> bool;
    fn my_ped(&mut self) -> u64;
    fn ped_in_vehicle(&mut self, ped: u64, vehicle: u64) -> bool;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn set_entity_invincible(&mut self, vehicle: u64, invincible: bool);
    fn set_entity_collision(&mut self, vehicle: u64, on: bool, keep: bool, flags: bool);
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn resolve_entity(&mut self, entity: u64) -> u64;
    fn model_of(&mut self, vehicle: u64) -> u64;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn entity_rotation(&mut self, entity: u64) -> [f32; 3];
    fn guarded_mission(&mut self, entity: u64) -> Option<(bool, bool)>;
    fn guarded_is_mission_veh(&mut self, vehicle: u64) -> Option<bool>;
    fn guarded_delete(&mut self, entity: u64, vehicle: bool) -> bool;
    fn delete_copy(&mut self, entity: u64, vehicle: bool);
    fn my_vehicles(&mut self) -> Vec<u64>;
    fn remotes(&mut self) -> Vec<(u16, RemoteSnap)>;
    fn remote(&mut self, net: u16) -> Option<RemoteSnap>;
    fn put_remote(&mut self, net: u16, rm: RemoteSnap);
    fn erase_remote(&mut self, net: u16);
    fn handover_remote(&mut self, net: u16, owner: u16, ped: u64, model: u64, now: u64);
    fn population_pos_at(&mut self) -> i32;
    fn population_entity_pos(&mut self, ptr: u64) -> Option<[f32; 3]>;
    fn pool_entries(&mut self, kind: i32, max: usize) -> Vec<u64>;
    fn ref_of(&mut self, ptr: u64) -> Option<u64>;
    fn me_in_any_vehicle(&mut self, me: u64) -> bool;
    fn vehicle_ped_using(&mut self, me: u64) -> u64;
}

#[derive(Debug, Default)]
pub struct TrafficSync {
    pub asked: bool,
    pub active: bool,
    pub handover: bool,
    pub driven_ok: bool,
    pub parked_ok: bool,
    pub max_driven: i32,
    pub max_parked: i32,
    pub mine: BTreeMap<u16, SharedVeh>,
    pub by_ptr: BTreeMap<u64, u16>,
    pub remote_kind: BTreeMap<u16, u8>,
    pub next_local: u16,
    pub scan_at: u64,
    pub sum_at: u64,
    pub claimed: u32,
    pub released: u32,
    pub handovers_in: u32,
    pub matched_on_entry: u32,
    pub parked_driven: u32,
    pub sharers: npcowner::Sharers,
    pub others: Vec<npcowner::Sharer>,
    pub yield_said: BTreeSet<u16>,
    pub my_pos: [f32; 3],
    pub yielded_out: u32,
    pub yielded_deleted: u32,
    pub yield_failed: u32,
}

impl TrafficSync {
    pub fn new() -> Self {
        TrafficSync::default()
    }

    pub fn ours(&self, e: u64) -> bool {
        self.mine.values().any(|sv| sv.net != 0 && sv.veh == e)
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn driven_active(&self) -> bool {
        self.active && self.driven_ok
    }

    pub fn parked_active(&self) -> bool {
        self.active && self.parked_ok
    }

    pub fn shares(&self, ptr: u64) -> bool {
        self.by_ptr.contains_key(&ptr)
    }

    pub fn radius<H: Host>(&self, host: &mut H) -> f32 {
        host.traffic_radius()
    }

    pub fn full(&self) -> bool {
        let mut driven = 0;
        let mut parked = 0;
        for sv in self.mine.values() {
            if sv.kind == TRAFFIC_PARKED {
                parked += 1;
            } else {
                driven += 1;
            }
        }
        (!self.driven_ok || driven >= self.max_driven)
            && (!self.parked_ok || parked >= self.max_parked)
    }

    pub fn reset(&mut self) {
        self.asked = false;
        self.active = false;
        self.handover = false;
        self.driven_ok = false;
        self.parked_ok = false;
        self.mine.clear();
        self.by_ptr.clear();
        self.remote_kind.clear();
        self.sharers = npcowner::Sharers::default();
        self.others.clear();
        self.yield_said.clear();
    }

    pub fn look_at_sharers<H: Host>(&mut self, host: &mut H, now: u64) {
        let my_id = host.my_id();
        let remotes = host.remotes();
        for (net, rm) in &remotes {
            if rm.kind == wire::ENTITY_VEHICLE
                && !rm.left
                && rm.owner != 0
                && rm.owner as i32 != my_id
                && self.remote_kind.contains_key(net)
            {
                self.sharers.saw(rm.owner, now);
            }
        }
        self.sharers.forget(now);
        self.others.clear();
        for (id, rm) in &remotes {
            if rm.kind != wire::ENTITY_PLAYER
                || *id == K_MIRROR_ID
                || rm.stale
                || !rm.has_samples
                || !self.sharers.is(*id, now)
            {
                continue;
            }
            self.others.push(npcowner::Sharer {
                id: *id,
                pos: rm.last_pos,
            });
            if (*id as i32) < my_id && self.yield_said.insert(*id) {
                host.log(&format!(
                    "traffic: player {} shares cars too and has the lower id: where its area meets ours, its game makes the cars and ours are removed",
                    id
                ));
            }
        }
    }

    pub fn yields_at<H: Host>(&mut self, host: &mut H, x: f32, y: f32, z: f32) -> bool {
        if !self.active {
            return false;
        }
        let my_id = host.my_id();
        let radius = host.traffic_radius();
        npcowner::yields(
            my_id,
            self.my_pos,
            [x, y, z],
            &self.others,
            radius,
            K_KEEP_MARGIN,
        )
    }

    pub fn forget(&mut self, net: u16) {
        self.remote_kind.remove(&net);
    }

    pub fn on_node(&mut self, net: u16, d: &[u8]) {
        if let Some(&k) = d.first() {
            if k == TRAFFIC_DRIVEN || k == TRAFFIC_PARKED {
                self.remote_kind.insert(net, k);
            }
        }
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.reset();
        if host.traffic_sync_on() || host.parked_sync_on() {
            self.asked = true;
            host.send_blob(KIND_HELLO_TRAFFIC, &[]);
        }
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, b: &[u8]) -> bool {
        if kind != KIND_HELLO_TRAFFIC {
            return false;
        }
        if b.len() < 3 {
            return true;
        }
        self.max_driven = i32::from(b[0]).min(48);
        self.max_parked = i32::from(b[1]).min(48);
        self.handover = (b[2] & 1) != 0;
        self.parked_ok = self.max_parked > 0 && (b[2] & 2) != 0;
        self.driven_ok = self.max_driven > 0;
        self.active = self.asked && (self.driven_ok || self.parked_ok);
        if self.active {
            host.log(&format!(
                "traffic: server shares traffic (up to {} driven, {} parked, handover {})",
                self.max_driven,
                self.max_parked,
                i32::from(self.handover)
            ));
        }
        true
    }

    pub fn on_entity<H: Host>(&mut self, host: &mut H, net: u16, local: u16) -> bool {
        if local < LOCAL_TRAFFIC_BASE || local >= LOCAL_TRAFFIC_BASE + K_LOCAL_COUNT {
            return false;
        }
        if let Some(sv) = self.mine.get_mut(&local) {
            sv.net = net;
        } else {
            host.queue_item(Item {
                kind: wire::ITEM_GONE,
                net,
                ..Item::default()
            });
        }
        true
    }

    pub fn taken_by_us<H: Host>(&mut self, host: &mut H, v: u64) {
        if !self.active || !host.entity_exists(v) {
            return;
        }
        let ptr = host.resolve_entity(v);
        if ptr == 0 {
            return;
        }
        let Some(local) = self.by_ptr.remove(&ptr) else {
            return;
        };
        let Some(sv) = self.mine.remove(&local) else {
            return;
        };
        if sv.net != 0 {
            host.queue_item(Item {
                kind: wire::ITEM_GONE,
                net: sv.net,
                ..Item::default()
            });
        }
        host.log(&format!(
            "traffic: we got into {} car {} we shared: it is our own car now",
            if sv.kind == TRAFFIC_PARKED {
                "parked"
            } else {
                "driven"
            },
            sv.net
        ));
    }

    pub fn on_owner<H: Host>(&mut self, host: &mut H, net: u16, owner: u16) -> bool {
        if !self.handover {
            self.remote_kind.remove(&net);
        }
        if i32::from(owner) == host.my_id() {
            if !self.handover {
                return false;
            }
            let Some(rk) = self.remote_kind.get(&net).copied() else {
                return false;
            };
            let Some(it) = host.remote(net) else {
                return false;
            };
            if it.kind != wire::ENTITY_VEHICLE || !it.spawned || !host.entity_exists(it.ped) {
                return false;
            }
            let me = host.my_ped();
            if host.valid(me) && host.ped_in_vehicle(me, it.ped) {
                return false;
            }
            let ptr = host.resolve_entity(it.ped);
            if ptr == 0 || self.by_ptr.contains_key(&ptr) {
                return true;
            }
            let local = LOCAL_TRAFFIC_BASE.wrapping_add(self.next_local);
            self.next_local = (self.next_local + 1) % K_LOCAL_SPAN;
            let now = host.now_ms();
            self.mine.insert(
                local,
                SharedVeh {
                    veh: it.ped,
                    ptr,
                    net,
                    model: it.model,
                    kind: rk,
                    meta_sent: true,
                    claimed_at: now,
                    ..SharedVeh::default()
                },
            );
            host.set_entity_invincible(it.ped, false);
            host.set_entity_collision(it.ped, true, true, false);
            self.by_ptr.insert(ptr, local);
            host.erase_remote(net);
            self.handovers_in += 1;
            return true;
        }
        let found = self
            .mine
            .iter()
            .find(|(_, sv)| sv.net == net)
            .map(|(local, sv)| (*local, sv.veh, sv.ptr, sv.model));
        if let Some((local, veh, ptr, model)) = found {
            if host.entity_exists(veh) {
                let now = host.now_ms();
                host.handover_remote(net, owner, veh, model, now);
            }
            self.by_ptr.remove(&ptr);
            self.mine.remove(&local);
            return true;
        }
        false
    }

    pub fn remote_has_player<H: Host>(&mut self, host: &mut H, net: u16) -> bool {
        let remotes = host.remotes();
        remotes
            .iter()
            .any(|(_, p)| p.kind == wire::ENTITY_PLAYER && p.veh_net == net)
    }

    pub fn match_parked_on_entry<H: Host>(&mut self, host: &mut H, v: u64) -> u16 {
        if !self.parked_active() || !host.entity_exists(v) {
            return 0;
        }
        let model = host.model_of(v);
        let at = host.entity_coords(v);
        let r2 = 4.0f32 * 4.0f32;
        let remotes = host.remotes();
        for (net, mut rm) in remotes {
            if rm.kind != wire::ENTITY_VEHICLE || rm.model != model || !rm.has_samples {
                continue;
            }
            match self.remote_kind.get(&net) {
                Some(&k) if k == TRAFFIC_PARKED => {}
                _ => continue,
            }
            if self.remote_has_player(host, net) {
                continue;
            }
            let p = rm.last_pos;
            let dx = p[0] - at[0];
            let dy = p[1] - at[1];
            let dz = p[2] - at[2];
            if dx * dx + dy * dy + dz * dz <= r2 {
                if rm.spawned && rm.ped != v {
                    host.delete_copy(rm.ped, rm.kind == wire::ENTITY_VEHICLE);
                    rm.spawned = false;
                    rm.ped = 0;
                }
                rm.ped = v;
                rm.spawned = true;
                rm.spawned_model = model;
                rm.have_info = true;
                rm.car_placed = true;
                self.matched_on_entry += 1;
                host.put_remote(net, rm);
                return net;
            }
        }
        0
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.active || host.my_id() < 0 || !host.valid(me) {
            return;
        }
        if now.wrapping_sub(self.sum_at) >= 60_000 {
            let mut driven = 0;
            let mut parked = 0;
            for sv in self.mine.values() {
                if sv.kind == TRAFFIC_PARKED {
                    parked += 1;
                } else {
                    driven += 1;
                }
            }
            if self.sum_at != 0
                && (driven + parked > 0
                    || self.claimed > 0
                    || self.released > 0
                    || self.handovers_in > 0
                    || self.matched_on_entry > 0)
            {
                host.log(&format!(
                    "traffic: sharing {} driven, {} parked (claimed {}, released {}, handoverIn {}, matched {}, parked then driven {})",
                    driven,
                    parked,
                    self.claimed,
                    self.released,
                    self.handovers_in,
                    self.matched_on_entry,
                    self.parked_driven
                ));
            }
            if self.yielded_out > 0 || self.yielded_deleted > 0 || self.yield_failed > 0 {
                host.log(&format!(
                    "traffic: where a lower id makes the cars: {} of ours dropped, {} of the game's own removed, {} kept (a player or a script's person in it) ({} sharing players near)",
                    self.yielded_out,
                    self.yielded_deleted,
                    self.yield_failed,
                    self.others.len()
                ));
            }
            self.yielded_out = 0;
            self.yielded_deleted = 0;
            self.yield_failed = 0;
            self.sum_at = now;
        }
        if host.population_pos_at() < 0 {
            return;
        }
        let at = host.entity_coords(me);
        if now.wrapping_sub(self.scan_at) >= 500 {
            self.scan_at = now;
            self.look_at_sharers(host, now);
            self.my_pos = at;
            let radius = host.traffic_radius();
            let out2 = (radius + 25.0) * (radius + 25.0);
            for local in self.mine.keys().copied().collect::<Vec<u16>>() {
                let Some(sv) = self.mine.get(&local).cloned() else {
                    continue;
                };
                let mut x = 0.0f32;
                let mut y = 0.0f32;
                let mut z = 0.0f32;
                let same =
                    host.resolve_entity(sv.veh) == sv.ptr && host.entity_exists(sv.veh);
                let in_reach = same
                    && match host.population_entity_pos(sv.ptr) {
                        Some(pos) => {
                            x = pos[0];
                            y = pos[1];
                            z = pos[2];
                            let dx = x - at[0];
                            let dy = y - at[1];
                            let dz = z - at[2];
                            dx * dx + dy * dy + dz * dz <= out2
                        }
                        None => false,
                    };
                let unanswered =
                    sv.net == 0 && now.wrapping_sub(sv.claimed_at) > 10_000;
                if in_reach && self.yields_at(host, x, y, z) {
                    if sv.net != 0 {
                        host.queue_item(Item {
                            kind: wire::ITEM_GONE,
                            net: sv.net,
                            ..Item::default()
                        });
                    }
                    self.by_ptr.remove(&sv.ptr);
                    self.mine.remove(&local);
                    self.yielded_out += 1;
                    if !remove_car(host, sv.veh) {
                        self.yield_failed += 1;
                    }
                    continue;
                }
                if !same || !in_reach || unanswered {
                    if sv.net != 0 {
                        if same && !in_reach && self.handover {
                            host.send_blob(KIND_TRAFFIC_RELEASE, &sv.net.to_le_bytes());
                        } else {
                            host.queue_item(Item {
                                kind: wire::ITEM_GONE,
                                net: sv.net,
                                ..Item::default()
                            });
                        }
                        self.released += 1;
                    }
                    self.by_ptr.remove(&sv.ptr);
                    self.mine.remove(&local);
                }
            }
            let mut driven = 0;
            let mut parked = 0;
            for sv in self.mine.values() {
                if sv.kind == TRAFFIC_PARKED {
                    parked += 1;
                } else {
                    driven += 1;
                }
            }
            let mut skip: BTreeSet<u64> = BTreeSet::new();
            for mv in host.my_vehicles() {
                if host.entity_exists(mv) {
                    let p = host.resolve_entity(mv);
                    if p != 0 {
                        skip.insert(p);
                    }
                }
            }
            for (_, rm) in host.remotes() {
                if rm.kind == wire::ENTITY_VEHICLE
                    && rm.spawned
                    && host.entity_exists(rm.ped)
                {
                    let p = host.resolve_entity(rm.ped);
                    if p != 0 {
                        skip.insert(p);
                    }
                }
            }
            if host.me_in_any_vehicle(me) {
                let v = host.vehicle_ped_using(me);
                if host.valid(v) {
                    let p = host.resolve_entity(v);
                    if p != 0 {
                        skip.insert(p);
                    }
                }
            }
            let radius = host.traffic_radius();
            let r2 = radius * radius;
            let mut deletes = 0usize;
            for ptr in host.pool_entries(2, 2048) {
                if skip.contains(&ptr) || self.by_ptr.contains_key(&ptr) {
                    continue;
                }
                let Some(pos) = host.population_entity_pos(ptr) else {
                    continue;
                };
                let dx = pos[0] - at[0];
                let dy = pos[1] - at[1];
                let dz = pos[2] - at[2];
                if dx * dx + dy * dy + dz * dz > r2 {
                    continue;
                }
                let Some(veh) = host.ref_of(ptr) else {
                    continue;
                };
                if !host.entity_exists(veh) {
                    continue;
                }
                let Some(is_mission) = host.guarded_is_mission_veh(veh) else {
                    continue;
                };
                if is_mission {
                    continue;
                }
                if self.yields_at(host, pos[0], pos[1], pos[2]) {
                    if deletes >= K_YIELD_DELETES {
                        continue;
                    }
                    deletes += 1;
                    if remove_car(host, veh) {
                        self.yielded_deleted += 1;
                    } else {
                        self.yield_failed += 1;
                    }
                    continue;
                }
                let driver = host.ped_in_seat(veh, -1);
                let has_driver = host.valid(driver) && host.entity_exists(driver);
                let k = if has_driver {
                    TRAFFIC_DRIVEN
                } else {
                    TRAFFIC_PARKED
                };
                if k == TRAFFIC_DRIVEN && (!self.driven_ok || driven >= self.max_driven) {
                    continue;
                }
                if k == TRAFFIC_PARKED && (!self.parked_ok || parked >= self.max_parked) {
                    continue;
                }
                let local = LOCAL_TRAFFIC_BASE.wrapping_add(self.next_local);
                self.next_local = (self.next_local + 1) % K_LOCAL_SPAN;
                let model = host.model_of(veh);
                {
                    let sv = self.mine.entry(local).or_default();
                    sv.veh = veh;
                    sv.ptr = ptr;
                    sv.model = model;
                    sv.kind = k;
                    sv.claimed_at = now;
                }
                self.by_ptr.insert(ptr, local);
                self.claimed += 1;
                if k == TRAFFIC_DRIVEN {
                    driven += 1;
                } else {
                    parked += 1;
                }
                host.queue_item(Item {
                    kind: wire::ITEM_CLAIM,
                    local,
                    entity_kind: wire::ENTITY_VEHICLE,
                    ..Item::default()
                });
            }
        }
        for local in self.mine.keys().copied().collect::<Vec<u16>>() {
            let net = self.mine[&local].net;
            let veh = self.mine[&local].veh;
            if net == 0 || !host.entity_exists(veh) {
                continue;
            }
            if self.mine[&local].kind == TRAFFIC_PARKED && self.mine[&local].meta_sent {
                let driver = host.ped_in_seat(veh, -1);
                let has_driver = host.valid(driver) && host.entity_exists(driver);
                let speed = host.entity_speed(veh);
                if anim::parked_car_driven(has_driver, speed) {
                    let version;
                    let kind;
                    {
                        let sv = self.mine.get_mut(&local).unwrap();
                        sv.kind = TRAFFIC_DRIVEN;
                        sv.next_move = 0.0;
                        sv.version = sv.version.wrapping_add(1);
                        version = sv.version;
                        kind = sv.kind;
                    }
                    host.queue_item(Item {
                        kind: wire::ITEM_NODE,
                        net,
                        node: NODE_TRAFFIC,
                        version,
                        data: vec![kind, 0, 0],
                        ..Item::default()
                    });
                    self.parked_driven += 1;
                    host.log(&format!(
                        "traffic: parked car {} is driven now ({}, {:.1} m/s): its poses go at the driven rate",
                        net,
                        if has_driver { "a driver in it" } else { "no driver" },
                        speed
                    ));
                }
            }
            let kind = self.mine[&local].kind;
            let every = if kind == TRAFFIC_PARKED {
                1000.0
            } else {
                host.traffic_every_ms()
            };
            let due = {
                let sv = self.mine.get_mut(&local).unwrap();
                syncrates::due(&mut sv.next_move, now, every)
            };
            if !due {
                continue;
            }
            let mut meta_items: Vec<Item> = Vec::new();
            {
                let sv = self.mine.get_mut(&local).unwrap();
                sv.last_move = now;
                if !sv.meta_sent {
                    sv.version = sv.version.wrapping_add(1);
                    let mut data = vec![0u8; 16];
                    data[..8].copy_from_slice(&sv.model.to_le_bytes());
                    meta_items.push(Item {
                        kind: wire::ITEM_NODE,
                        net: sv.net,
                        node: wire::NODE_APPEARANCE,
                        version: sv.version,
                        data,
                        ..Item::default()
                    });
                    sv.version = sv.version.wrapping_add(1);
                    meta_items.push(Item {
                        kind: wire::ITEM_NODE,
                        net: sv.net,
                        node: NODE_TRAFFIC,
                        version: sv.version,
                        data: vec![sv.kind, 0, 0],
                        ..Item::default()
                    });
                    sv.meta_sent = true;
                }
            }
            for it in meta_items {
                host.queue_item(it);
            }
            let c = host.entity_coords(veh);
            let heading = host.entity_heading(veh);
            let rot = host.entity_rotation(veh);
            let mut p = Pose {
                pos: c,
                heading,
                rot: [rot[0], rot[1]],
                ..Pose::default()
            };
            {
                let sv = self.mine.get_mut(&local).unwrap();
                if sv.prev_t != 0 && now > sv.prev_t {
                    let dt = (now - sv.prev_t) as f32 / 1000.0;
                    for k in 0..3 {
                        p.vel[k] = (p.pos[k] - sv.prev[k]) / dt;
                    }
                    if p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1]
                        > 200.0f32 * 200.0f32
                    {
                        p.vel = [0.0; 3];
                    }
                }
                sv.prev = p.pos;
                sv.prev_t = now;
            }
            p.flags = 1 << 5;
            let mut w = Writer::new(wire::MOVE);
            w.put_u16(net);
            let seq = host.next_seq();
            w.put_u32(seq);
            let st = host.shared_now(now);
            w.put_u32(st);
            w.pose(&p);
            host.send_msg(w.b);
        }
    }
}

pub fn remove_car<H: Host>(host: &mut H, v: u64) -> bool {
    let mut riders: Vec<u64> = Vec::new();
    for s in -1..8 {
        let p = host.ped_in_seat(v, s);
        if !host.valid(p) || !host.entity_exists(p) {
            continue;
        }
        let Some((mission, player)) = host.guarded_mission(p) else {
            return false;
        };
        if mission || player {
            return false;
        }
        riders.push(p);
    }
    for p in riders {
        host.guarded_delete(p, false);
    }
    host.guarded_delete(v, true) && !host.entity_exists(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn veh_remote(owner: u16) -> RemoteSnap {
        RemoteSnap {
            kind: wire::ENTITY_VEHICLE,
            owner,
            ..RemoteSnap::default()
        }
    }

    fn player_remote(pos: [f32; 3]) -> RemoteSnap {
        RemoteSnap {
            kind: wire::ENTITY_PLAYER,
            has_samples: true,
            last_pos: pos,
            ..RemoteSnap::default()
        }
    }

    struct Mock {
        my_id: i32,
        radius: f32,
        traffic_sync: bool,
        parked_sync: bool,
        traffic_every: f64,
        blobs: Vec<(u8, Vec<u8>)>,
        msgs: Vec<Vec<u8>>,
        items: Vec<Item>,
        logs: Vec<String>,
        now: u64,
        seq: u32,
        shared_skew: u32,
        invalid: BTreeSet<u64>,
        my_ped: u64,
        ped_in_veh: BTreeSet<(u64, u64)>,
        seats: BTreeMap<(u64, i32), u64>,
        invincible: Vec<(u64, bool)>,
        collisions: Vec<(u64, bool, bool, bool)>,
        missing: BTreeSet<u64>,
        gone: BTreeSet<u64>,
        keep_alive: BTreeSet<u64>,
        delete_fail: BTreeSet<u64>,
        ptrs: BTreeMap<u64, u64>,
        models: BTreeMap<u64, u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        speeds: BTreeMap<u64, f32>,
        headings: BTreeMap<u64, f32>,
        rotations: BTreeMap<u64, [f32; 3]>,
        missions: BTreeMap<u64, (bool, bool)>,
        mission_fault: BTreeSet<u64>,
        mission_veh: BTreeMap<u64, bool>,
        mission_veh_fault: BTreeSet<u64>,
        deleted: Vec<(u64, bool)>,
        copy_deletes: Vec<(u64, bool)>,
        my_vehicles: Vec<u64>,
        remotes: BTreeMap<u16, RemoteSnap>,
        handover_calls: Vec<(u16, u16, u64, u64, u64)>,
        population_pos_at: i32,
        population_pos: BTreeMap<u64, [f32; 3]>,
        pool: Vec<u64>,
        pool_calls: Vec<(i32, usize)>,
        refs: BTreeMap<u64, u64>,
        me_in_vehicle: bool,
        ped_using: u64,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                my_id: 5,
                radius: 120.0,
                traffic_sync: false,
                parked_sync: false,
                traffic_every: 100.0,
                blobs: Vec::new(),
                msgs: Vec::new(),
                items: Vec::new(),
                logs: Vec::new(),
                now: 0,
                seq: 0,
                shared_skew: 0,
                invalid: BTreeSet::new(),
                my_ped: 1,
                ped_in_veh: BTreeSet::new(),
                seats: BTreeMap::new(),
                invincible: Vec::new(),
                collisions: Vec::new(),
                missing: BTreeSet::new(),
                gone: BTreeSet::new(),
                keep_alive: BTreeSet::new(),
                delete_fail: BTreeSet::new(),
                ptrs: BTreeMap::new(),
                models: BTreeMap::new(),
                coords: BTreeMap::new(),
                speeds: BTreeMap::new(),
                headings: BTreeMap::new(),
                rotations: BTreeMap::new(),
                missions: BTreeMap::new(),
                mission_fault: BTreeSet::new(),
                mission_veh: BTreeMap::new(),
                mission_veh_fault: BTreeSet::new(),
                deleted: Vec::new(),
                copy_deletes: Vec::new(),
                my_vehicles: Vec::new(),
                remotes: BTreeMap::new(),
                handover_calls: Vec::new(),
                population_pos_at: 1,
                population_pos: BTreeMap::new(),
                pool: Vec::new(),
                pool_calls: Vec::new(),
                refs: BTreeMap::new(),
                me_in_vehicle: false,
                ped_using: 0,
            }
        }

        fn add_remote(&mut self, net: u16, rm: RemoteSnap) {
            self.remotes.insert(net, rm);
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn traffic_radius(&mut self) -> f32 {
            self.radius
        }
        fn traffic_sync_on(&mut self) -> bool {
            self.traffic_sync
        }
        fn parked_sync_on(&mut self) -> bool {
            self.parked_sync
        }
        fn traffic_every_ms(&mut self) -> f64 {
            self.traffic_every
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.msgs.push(msg);
        }
        fn queue_item(&mut self, item: Item) {
            self.items.push(item);
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn next_seq(&mut self) -> u32 {
            self.seq = self.seq.wrapping_add(1);
            self.seq
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            (now as u32).wrapping_add(self.shared_skew)
        }
        fn valid(&mut self, entity: u64) -> bool {
            entity != 0 && !self.invalid.contains(&entity)
        }
        fn my_ped(&mut self) -> u64 {
            self.my_ped
        }
        fn ped_in_vehicle(&mut self, ped: u64, vehicle: u64) -> bool {
            self.ped_in_veh.contains(&(ped, vehicle))
        }
        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }
        fn set_entity_invincible(&mut self, vehicle: u64, invincible: bool) {
            self.invincible.push((vehicle, invincible));
        }
        fn set_entity_collision(&mut self, vehicle: u64, on: bool, keep: bool, flags: bool) {
            self.collisions.push((vehicle, on, keep, flags));
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            entity != 0 && !self.missing.contains(&entity) && !self.gone.contains(&entity)
        }
        fn resolve_entity(&mut self, entity: u64) -> u64 {
            self.ptrs.get(&entity).copied().unwrap_or(0)
        }
        fn model_of(&mut self, vehicle: u64) -> u64 {
            self.models.get(&vehicle).copied().unwrap_or(0)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn entity_speed(&mut self, entity: u64) -> f32 {
            self.speeds.get(&entity).copied().unwrap_or(0.0)
        }
        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.headings.get(&entity).copied().unwrap_or(0.0)
        }
        fn entity_rotation(&mut self, entity: u64) -> [f32; 3] {
            self.rotations.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn guarded_mission(&mut self, entity: u64) -> Option<(bool, bool)> {
            if self.mission_fault.contains(&entity) {
                return None;
            }
            Some(self.missions.get(&entity).copied().unwrap_or((false, false)))
        }
        fn guarded_is_mission_veh(&mut self, vehicle: u64) -> Option<bool> {
            if self.mission_veh_fault.contains(&vehicle) {
                return None;
            }
            Some(self.mission_veh.get(&vehicle).copied().unwrap_or(false))
        }
        fn guarded_delete(&mut self, entity: u64, vehicle: bool) -> bool {
            self.deleted.push((entity, vehicle));
            if self.delete_fail.contains(&entity) {
                return false;
            }
            if !self.keep_alive.contains(&entity) {
                self.gone.insert(entity);
            }
            true
        }
        fn delete_copy(&mut self, entity: u64, vehicle: bool) {
            self.copy_deletes.push((entity, vehicle));
            self.gone.insert(entity);
        }
        fn my_vehicles(&mut self) -> Vec<u64> {
            self.my_vehicles.clone()
        }
        fn remotes(&mut self) -> Vec<(u16, RemoteSnap)> {
            self.remotes.iter().map(|(k, v)| (*k, *v)).collect()
        }
        fn remote(&mut self, net: u16) -> Option<RemoteSnap> {
            self.remotes.get(&net).copied()
        }
        fn put_remote(&mut self, net: u16, rm: RemoteSnap) {
            self.remotes.insert(net, rm);
        }
        fn erase_remote(&mut self, net: u16) {
            self.remotes.remove(&net);
        }
        fn handover_remote(&mut self, net: u16, owner: u16, ped: u64, model: u64, now: u64) {
            self.handover_calls.push((net, owner, ped, model, now));
            let rm = self.remotes.entry(net).or_default();
            rm.kind = wire::ENTITY_VEHICLE;
            rm.owner = owner;
            rm.ped = ped;
            rm.spawned = true;
            rm.model = model;
            rm.spawned_model = model;
            rm.have_info = true;
            rm.left = false;
            rm.car_placed = true;
        }
        fn population_pos_at(&mut self) -> i32 {
            self.population_pos_at
        }
        fn population_entity_pos(&mut self, ptr: u64) -> Option<[f32; 3]> {
            self.population_pos.get(&ptr).copied()
        }
        fn pool_entries(&mut self, kind: i32, max: usize) -> Vec<u64> {
            self.pool_calls.push((kind, max));
            self.pool.clone()
        }
        fn ref_of(&mut self, ptr: u64) -> Option<u64> {
            self.refs.get(&ptr).copied()
        }
        fn me_in_any_vehicle(&mut self, _me: u64) -> bool {
            self.me_in_vehicle
        }
        fn vehicle_ped_using(&mut self, _me: u64) -> u64 {
            self.ped_using
        }
    }

    #[test]
    fn hello_resets_and_sends_only_when_enabled() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.asked = true;
        c.active = true;
        c.handover = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.mine.insert(0x5000, SharedVeh::default());
        c.by_ptr.insert(10, 0x5000);
        c.remote_kind.insert(7, TRAFFIC_DRIVEN);
        c.sharers.saw(3, 1000);
        c.others.push(npcowner::Sharer {
            id: 3,
            pos: [0.0; 3],
        });
        c.yield_said.insert(3);
        c.max_driven = 2;
        c.claimed = 9;
        c.next_local = 4;
        c.hello(&mut h);
        assert!(!c.asked);
        assert!(!c.active);
        assert!(!c.handover);
        assert!(!c.driven_ok);
        assert!(!c.parked_ok);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert!(c.remote_kind.is_empty());
        assert!(!c.sharers.is(3, 1000));
        assert!(c.others.is_empty());
        assert!(c.yield_said.is_empty());
        assert_eq!(c.max_driven, 2);
        assert_eq!(c.claimed, 9);
        assert_eq!(c.next_local, 4);
        assert!(h.blobs.is_empty());

        h.traffic_sync = true;
        c.hello(&mut h);
        assert!(c.asked);
        assert_eq!(h.blobs, vec![(KIND_HELLO_TRAFFIC, Vec::new())]);

        h.blobs.clear();
        h.traffic_sync = false;
        h.parked_sync = true;
        c.hello(&mut h);
        assert!(c.asked);
        assert_eq!(h.blobs, vec![(KIND_HELLO_TRAFFIC, Vec::new())]);
    }

    #[test]
    fn on_blob_validates_and_activates() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        assert!(!c.on_blob(&mut h, KIND_WORLD_UNRELATED, &[2, 3, 1]));
        c.asked = true;
        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[2, 3]));
        assert_eq!(c.max_driven, 0);
        assert_eq!(c.max_parked, 0);
        assert!(!c.active);
        assert!(h.logs.is_empty());

        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[]));
        assert_eq!(c.max_driven, 0);

        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[0, 5, 0]));
        assert!(!c.driven_ok);
        assert!(!c.parked_ok);
        assert!(!c.active);
        assert!(h.logs.is_empty());

        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[2, 3, 3]));
        assert_eq!(c.max_driven, 2);
        assert_eq!(c.max_parked, 3);
        assert!(c.handover);
        assert!(c.parked_ok);
        assert!(c.driven_ok);
        assert!(c.active);
        assert_eq!(
            h.logs,
            vec![
                "traffic: server shares traffic (up to 2 driven, 3 parked, handover 1)".to_string()
            ]
        );

        h.logs.clear();
        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[200, 200, 2]));
        assert_eq!(c.max_driven, 48);
        assert_eq!(c.max_parked, 48);
        assert!(!c.handover);
        assert!(c.parked_ok);
        assert!(c.driven_ok);
        assert!(c.active);
        assert_eq!(
            h.logs,
            vec![
                "traffic: server shares traffic (up to 48 driven, 48 parked, handover 0)".to_string()
            ]
        );

        h.logs.clear();
        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[0, 5, 2]));
        assert!(!c.driven_ok);
        assert!(c.parked_ok);
        assert!(c.active);
        assert_eq!(
            h.logs,
            vec![
                "traffic: server shares traffic (up to 0 driven, 5 parked, handover 0)".to_string()
            ]
        );

        h.logs.clear();
        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[0, 0, 3]));
        assert!(!c.driven_ok);
        assert!(!c.parked_ok);
        assert!(!c.active);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        assert!(c.on_blob(&mut h, KIND_HELLO_TRAFFIC, &[2, 3, 1]));
        assert_eq!(c.max_driven, 2);
        assert_eq!(c.max_parked, 3);
        assert!(c.handover);
        assert!(c.driven_ok);
        assert!(!c.parked_ok);
        assert!(!c.active);
        assert!(h.logs.is_empty());
    }

    const KIND_WORLD_UNRELATED: u8 = 40;

    #[test]
    fn accessors_report_active_shares_full_and_ours() {
        let mut h = Mock::new();
        h.radius = 77.0;
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.max_driven = 1;
        c.max_parked = 1;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 100,
                ptr: 10,
                net: 5,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.mine.insert(
            0x5001,
            SharedVeh {
                veh: 200,
                ptr: 20,
                net: 6,
                kind: TRAFFIC_PARKED,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(10, 0x5000);
        c.by_ptr.insert(20, 0x5001);
        assert!(c.active());
        assert!(c.driven_active());
        assert!(c.parked_active());
        assert!(c.shares(10));
        assert!(c.shares(20));
        assert!(!c.shares(30));
        assert!(close(c.radius(&mut h), 77.0));
        assert!(c.ours(100));
        assert!(c.ours(200));
        assert!(!c.ours(300));
        assert!(c.full());

        c.max_driven = 2;
        assert!(!c.full());
        c.driven_ok = false;
        assert!(c.full());
        c.max_parked = 2;
        assert!(!c.full());
        c.parked_ok = false;
        assert!(c.full());
        c.driven_ok = true;
        c.parked_ok = true;
        c.max_parked = 1;
        c.max_driven = 0;
        assert!(c.full());
        c.max_driven = 1;
        c.mine.get_mut(&0x5001).unwrap().kind = TRAFFIC_DRIVEN;
        assert!(!c.full());
        c.mine.get_mut(&0x5000).unwrap().kind = TRAFFIC_PARKED;
        assert!(c.full());
        c.mine.get_mut(&0x5001).unwrap().kind = TRAFFIC_PARKED;
        assert!(!c.full());

        c.driven_ok = false;
        assert!(!c.driven_active());
        assert!(c.parked_active());
        c.parked_ok = false;
        assert!(!c.parked_active());
        c.active = false;
        assert!(!c.active());
        assert!(!c.parked_active());

        c.active = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.mine.get_mut(&0x5000).unwrap().net = 0;
        assert!(!c.ours(100));
        assert!(c.ours(200));
    }

    #[test]
    fn forget_and_on_node_filter_bytes() {
        let mut c = TrafficSync::new();
        c.on_node(7, &[TRAFFIC_DRIVEN]);
        assert_eq!(c.remote_kind.get(&7), Some(&TRAFFIC_DRIVEN));
        c.on_node(7, &[TRAFFIC_PARKED]);
        assert_eq!(c.remote_kind.get(&7), Some(&TRAFFIC_PARKED));
        c.on_node(7, &[3]);
        assert_eq!(c.remote_kind.get(&7), Some(&TRAFFIC_PARKED));
        c.on_node(7, &[]);
        assert_eq!(c.remote_kind.get(&7), Some(&TRAFFIC_PARKED));
        c.on_node(8, &[0]);
        assert!(!c.remote_kind.contains_key(&8));
        c.on_node(9, &[TRAFFIC_DRIVEN, 99]);
        assert_eq!(c.remote_kind.get(&9), Some(&TRAFFIC_DRIVEN));
        c.forget(7);
        assert!(!c.remote_kind.contains_key(&7));
        c.forget(1234);
        assert_eq!(c.remote_kind.len(), 1);
    }

    #[test]
    fn look_at_sharers_tracks_owners_expires_and_logs_once() {
        let mut h = Mock::new();
        h.my_id = 5;
        let mut c = TrafficSync::new();
        for net in [10u16, 13, 15, 16, 17, 18] {
            c.remote_kind.insert(net, TRAFFIC_DRIVEN);
        }
        h.add_remote(10, veh_remote(3));
        let mut left = veh_remote(4);
        left.left = true;
        h.add_remote(11, left);
        h.add_remote(12, veh_remote(0));
        h.add_remote(13, veh_remote(5));
        h.add_remote(14, veh_remote(6));
        h.add_remote(15, veh_remote(K_MIRROR_ID));
        h.add_remote(16, veh_remote(9));
        h.add_remote(17, veh_remote(7));
        h.add_remote(18, veh_remote(8));
        h.add_remote(3, player_remote([1.0, 2.0, 3.0]));
        h.add_remote(4, player_remote([9.0, 9.0, 9.0]));
        h.add_remote(6, player_remote([4.0, 4.0, 4.0]));
        h.add_remote(9, player_remote([5.0, 6.0, 7.0]));
        let mut stale = player_remote([8.0, 8.0, 8.0]);
        stale.stale = true;
        h.add_remote(7, stale);
        let mut nosamples = player_remote([0.0; 3]);
        nosamples.has_samples = false;
        h.add_remote(8, nosamples);
        h.add_remote(K_MIRROR_ID, player_remote([1.0, 1.0, 1.0]));
        let mut ped = player_remote([2.0, 2.0, 2.0]);
        ped.kind = wire::ENTITY_PED;
        h.add_remote(19, ped);

        c.look_at_sharers(&mut h, 1000);
        assert_eq!(
            c.others,
            vec![
                npcowner::Sharer {
                    id: 3,
                    pos: [1.0, 2.0, 3.0]
                },
                npcowner::Sharer {
                    id: 9,
                    pos: [5.0, 6.0, 7.0]
                }
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "traffic: player 3 shares cars too and has the lower id: where its area meets ours, its game makes the cars and ours are removed"
                    .to_string()
            ]
        );

        c.look_at_sharers(&mut h, 1000);
        assert_eq!(c.others.len(), 2);
        assert_eq!(h.logs.len(), 1);

        h.remotes.clear();
        h.add_remote(3, player_remote([1.0, 2.0, 3.0]));
        h.add_remote(9, player_remote([5.0, 6.0, 7.0]));
        c.look_at_sharers(&mut h, 11_000);
        assert_eq!(c.others.len(), 2);
        assert_eq!(h.logs.len(), 1);

        c.look_at_sharers(&mut h, 11_001);
        assert!(c.others.is_empty());
        assert_eq!(h.logs.len(), 1);

        h.add_remote(16, veh_remote(9));
        c.look_at_sharers(&mut h, 20_000);
        assert_eq!(c.others.len(), 1);
        assert_eq!(c.others[0].id, 9);
        assert_eq!(h.logs.len(), 1);

        h.add_remote(10, veh_remote(3));
        c.look_at_sharers(&mut h, 20_000);
        assert_eq!(c.others.len(), 2);
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        h.my_id = 2;
        let mut c = TrafficSync::new();
        c.remote_kind.insert(10, TRAFFIC_DRIVEN);
        h.add_remote(10, veh_remote(3));
        h.add_remote(3, player_remote([1.0, 2.0, 3.0]));
        c.look_at_sharers(&mut h, 1000);
        assert_eq!(c.others.len(), 1);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn yields_at_requires_active_reach_and_lower_id() {
        let mut h = Mock::new();
        h.my_id = 5;
        h.radius = 120.0;
        let mut c = TrafficSync::new();
        c.my_pos = [100.0, 0.0, 0.0];
        c.others.push(npcowner::Sharer {
            id: 3,
            pos: [0.0, 0.0, 0.0],
        });
        assert!(!c.yields_at(&mut h, 50.0, 0.0, 0.0));
        c.active = true;
        assert!(c.yields_at(&mut h, 50.0, 0.0, 0.0));
        assert!(!c.yields_at(&mut h, 230.0, 0.0, 0.0));
        assert!(c.yields_at(&mut h, -30.0, 0.0, 0.0));
        assert!(!c.yields_at(&mut h, 300.0, 0.0, 0.0));

        h.my_id = 2;
        assert!(!c.yields_at(&mut h, 50.0, 0.0, 0.0));
        c.my_pos = [-500.0, 0.0, 0.0];
        assert!(c.yields_at(&mut h, -30.0, 0.0, 0.0));
        assert!(!c.yields_at(&mut h, 300.0, 0.0, 0.0));

        h.my_id = -1;
        assert!(!c.yields_at(&mut h, -30.0, 0.0, 0.0));

        h.my_id = 5;
        c.others.clear();
        c.my_pos = [0.0; 3];
        c.others.push(npcowner::Sharer {
            id: 3,
            pos: [0.0; 3],
        });
        assert!(c.yields_at(&mut h, 145.0, 0.0, 0.0));
        assert!(!c.yields_at(&mut h, 145.01, 0.0, 0.0));
    }

    #[test]
    fn on_entity_updates_net_or_queues_gone() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        assert!(!c.on_entity(&mut h, 7, LOCAL_TRAFFIC_BASE - 1));
        assert!(!c.on_entity(&mut h, 7, LOCAL_TRAFFIC_BASE + K_LOCAL_COUNT));
        assert!(h.items.is_empty());
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ..SharedVeh::default()
            },
        );
        assert!(c.on_entity(&mut h, 7, LOCAL_TRAFFIC_BASE));
        assert_eq!(c.mine[&LOCAL_TRAFFIC_BASE].net, 7);
        assert!(h.items.is_empty());
        assert!(c.on_entity(&mut h, 8, LOCAL_TRAFFIC_BASE));
        assert_eq!(c.mine[&LOCAL_TRAFFIC_BASE].net, 8);
        assert!(h.items.is_empty());

        assert!(c.on_entity(&mut h, 9, LOCAL_TRAFFIC_BASE + 1));
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_GONE);
        assert_eq!(h.items[0].net, 9);

        assert!(c.on_entity(&mut h, 10, LOCAL_TRAFFIC_BASE - 1 + K_LOCAL_COUNT));
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[1].net, 10);
    }

    #[test]
    fn taken_by_us_drops_share_and_remembers_own_car() {
        let mut h = Mock::new();
        h.ptrs.insert(100, 0x1000);
        let mut c = TrafficSync::new();
        c.active = true;
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 7,
                kind: TRAFFIC_PARKED,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.taken_by_us(&mut h, 100);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_GONE);
        assert_eq!(h.items[0].net, 7);
        assert_eq!(
            h.logs,
            vec![
                "traffic: we got into parked car 7 we shared: it is our own car now".to_string()
            ]
        );

        let mut h = Mock::new();
        h.ptrs.insert(100, 0x1000);
        let mut c = TrafficSync::new();
        c.active = true;
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 0,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.taken_by_us(&mut h, 100);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert!(h.items.is_empty());
        assert_eq!(
            h.logs,
            vec!["traffic: we got into driven car 0 we shared: it is our own car now".to_string()]
        );

        let mut h = Mock::new();
        h.ptrs.insert(100, 0x1000);
        let mut c = TrafficSync::new();
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 7,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.taken_by_us(&mut h, 100);
        assert!(c.mine.len() == 1);
        assert!(h.items.is_empty());
        assert!(h.logs.is_empty());

        c.active = true;
        c.taken_by_us(&mut h, 999);
        assert!(c.mine.len() == 1);
        assert!(h.logs.is_empty());
        c.taken_by_us(&mut h, 100);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 7,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.taken_by_us(&mut h, 100);
        assert!(c.mine.len() == 1);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.ptrs.insert(100, 0x2000);
        let mut c = TrafficSync::new();
        c.active = true;
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.taken_by_us(&mut h, 100);
        assert!(c.by_ptr.contains_key(&0x1000));
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.ptrs.insert(100, 0x1000);
        let mut c = TrafficSync::new();
        c.active = true;
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.taken_by_us(&mut h, 100);
        assert!(c.by_ptr.is_empty());
        assert!(h.items.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn on_owner_without_handover_erases_kind_and_moves_car_to_remote() {
        let mut h = Mock::new();
        h.my_id = 5;
        let mut c = TrafficSync::new();
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert!(!c.on_owner(&mut h, 9, 5));
        assert!(!c.remote_kind.contains_key(&9));
        assert!(h.handover_calls.is_empty());

        let mut h = Mock::new();
        h.my_id = 5;
        h.now = 2222;
        let mut c = TrafficSync::new();
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 9,
                model: 77,
                kind: TRAFFIC_PARKED,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        assert!(c.on_owner(&mut h, 9, 6));
        assert!(!c.remote_kind.contains_key(&9));
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert_eq!(h.handover_calls, vec![(9, 6, 100, 77, 2222)]);
        let rm = h.remotes.get(&9).unwrap();
        assert_eq!(rm.kind, wire::ENTITY_VEHICLE);
        assert_eq!(rm.owner, 6);
        assert_eq!(rm.ped, 100);
        assert!(rm.spawned);
        assert_eq!(rm.model, 77);
        assert_eq!(rm.spawned_model, 77);
        assert!(rm.have_info);
        assert!(!rm.left);
        assert!(rm.car_placed);

        let mut h = Mock::new();
        h.my_id = 5;
        let mut c = TrafficSync::new();
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 9,
                model: 77,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        h.missing.insert(100);
        assert!(c.on_owner(&mut h, 9, 6));
        assert!(h.handover_calls.is_empty());
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert!(!c.on_owner(&mut h, 9, 6));
        assert!(!c.remote_kind.contains_key(&9));
    }

    #[test]
    fn on_owner_with_handover_promotes_remote_into_mine() {
        let mut h = Mock::new();
        h.my_id = 5;
        h.now = 1234;
        h.ptrs.insert(300, 0x9999);
        let mut c = TrafficSync::new();
        c.handover = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        let mut rm = veh_remote(8);
        rm.spawned = true;
        rm.ped = 300;
        rm.model = 0xABCD;
        h.add_remote(9, rm);
        assert!(c.on_owner(&mut h, 9, 5));
        let sv = c.mine.get(&LOCAL_TRAFFIC_BASE).unwrap();
        assert_eq!(sv.veh, 300);
        assert_eq!(sv.ptr, 0x9999);
        assert_eq!(sv.net, 9);
        assert_eq!(sv.model, 0xABCD);
        assert_eq!(sv.kind, TRAFFIC_PARKED);
        assert!(sv.meta_sent);
        assert_eq!(sv.claimed_at, 1234);
        assert_eq!(c.by_ptr.get(&0x9999), Some(&LOCAL_TRAFFIC_BASE));
        assert_eq!(c.next_local, 1);
        assert_eq!(c.handovers_in, 1);
        assert_eq!(h.invincible, vec![(300, false)]);
        assert_eq!(h.collisions, vec![(300, true, true, false)]);
        assert!(!h.remotes.contains_key(&9));

        let mut h = Mock::new();
        h.my_id = 5;
        h.ptrs.insert(300, 0x9999);
        let mut c = TrafficSync::new();
        c.handover = true;
        c.remote_kind.insert(9, TRAFFIC_DRIVEN);
        c.remote_kind.insert(10, TRAFFIC_PARKED);
        let mut rm = veh_remote(8);
        rm.spawned = true;
        rm.ped = 300;
        rm.model = 42;
        h.add_remote(10, rm);
        h.ped_in_veh.insert((1, 300));
        assert!(!c.on_owner(&mut h, 10, 5));
        assert!(h.invincible.is_empty());
        assert!(c.mine.is_empty());

        let mut h = Mock::new();
        h.my_id = 5;
        let mut c = TrafficSync::new();
        c.handover = true;
        assert!(!c.on_owner(&mut h, 9, 5));
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert!(!c.on_owner(&mut h, 9, 5));

        let mut h = Mock::new();
        h.my_id = 5;
        h.ptrs.insert(300, 0x9999);
        let mut c = TrafficSync::new();
        c.handover = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        let mut rm = veh_remote(8);
        rm.spawned = true;
        rm.ped = 300;
        h.add_remote(9, rm);
        rm.spawned = false;
        h.add_remote(11, rm);
        c.remote_kind.insert(11, TRAFFIC_PARKED);
        assert!(!c.on_owner(&mut h, 11, 5));
        let mut rm2 = rm;
        rm2.spawned = true;
        rm2.kind = wire::ENTITY_PLAYER;
        h.add_remote(12, rm2);
        c.remote_kind.insert(12, TRAFFIC_PARKED);
        assert!(!c.on_owner(&mut h, 12, 5));
        let mut rm3 = rm2;
        rm3.kind = wire::ENTITY_VEHICLE;
        h.add_remote(13, rm3);
        c.remote_kind.insert(13, TRAFFIC_PARKED);
        h.missing.insert(300);
        assert!(!c.on_owner(&mut h, 13, 5));
        h.missing.remove(&300);

        assert!(c.on_owner(&mut h, 9, 5));
        assert_eq!(c.mine.len(), 1);
        assert_eq!(c.handovers_in, 1);

        let mut h = Mock::new();
        h.my_id = 5;
        let mut c = TrafficSync::new();
        c.handover = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        c.by_ptr.insert(0x9999, 77);
        let mut rm = veh_remote(8);
        rm.spawned = true;
        rm.ped = 300;
        h.add_remote(9, rm);
        assert!(c.on_owner(&mut h, 9, 5));
        assert!(c.mine.is_empty());
        assert_eq!(c.handovers_in, 0);
        assert!(h.remotes.contains_key(&9));

        let mut h = Mock::new();
        h.my_id = 5;
        let mut c = TrafficSync::new();
        c.handover = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        let mut rm = veh_remote(8);
        rm.spawned = true;
        rm.ped = 300;
        h.add_remote(9, rm);
        assert!(c.on_owner(&mut h, 9, 5));
        assert!(c.mine.is_empty());
        assert_eq!(c.handovers_in, 0);
        assert!(h.remotes.contains_key(&9));

        h.ptrs.insert(301, 0);
        c.remote_kind.insert(20, TRAFFIC_DRIVEN);
        let mut rm2 = veh_remote(8);
        rm2.spawned = true;
        rm2.ped = 301;
        h.add_remote(20, rm2);
        assert!(c.on_owner(&mut h, 20, 5));
        assert!(c.mine.is_empty());
        assert!(h.remotes.contains_key(&20));
    }

    #[test]
    fn match_parked_on_entry_replaces_duplicate_remote_copy() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 0);
        c.active = true;
        c.parked_ok = true;
        h.missing.insert(100);
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 0);
        h.missing.remove(&100);

        h.models.insert(100, 0xABC);
        h.coords.insert(100, [10.0, 0.0, 0.0]);
        let mut r1 = veh_remote(0);
        r1.model = 0x999;
        r1.has_samples = true;
        r1.last_pos = [10.0, 0.0, 0.0];
        h.add_remote(1, r1);
        let mut r2 = veh_remote(0);
        r2.model = 0xABC;
        r2.has_samples = false;
        h.add_remote(2, r2);
        let mut r3 = veh_remote(0);
        r3.model = 0xABC;
        r3.has_samples = true;
        r3.last_pos = [10.0, 0.0, 0.0];
        h.add_remote(3, r3);
        let mut r4 = veh_remote(0);
        r4.model = 0xABC;
        r4.has_samples = true;
        r4.last_pos = [10.1, 0.0, 0.0];
        h.add_remote(4, r4);
        c.remote_kind.insert(4, TRAFFIC_PARKED);
        let mut p5 = player_remote([0.0; 3]);
        p5.veh_net = 4;
        h.add_remote(50, p5);
        let mut r7 = RemoteSnap {
            has_samples: true,
            last_pos: [10.0, 0.0, 0.0],
            ..RemoteSnap::default()
        };
        r7.kind = wire::ENTITY_PED;
        r7.model = 0xABC;
        h.add_remote(7, r7);
        h.add_remote(8, {
            let mut r = veh_remote(0);
            r.model = 0xABC;
            r.has_samples = true;
            r.last_pos = [10.0, 0.0, 0.0];
            r
        });
        c.remote_kind.insert(8, TRAFFIC_DRIVEN);
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 0);
        assert_eq!(c.matched_on_entry, 0);
        assert!(h.copy_deletes.is_empty());

        let mut r5 = veh_remote(0);
        r5.model = 0xABC;
        r5.has_samples = true;
        r5.last_pos = [10.0, 3.9, 0.0];
        r5.spawned = true;
        r5.ped = 500;
        h.add_remote(5, r5);
        c.remote_kind.insert(5, TRAFFIC_PARKED);
        let mut r6 = veh_remote(0);
        r6.model = 0xABC;
        r6.has_samples = true;
        r6.last_pos = [10.0, 0.0, 0.0];
        r6.spawned = true;
        r6.ped = 600;
        h.add_remote(6, r6);
        c.remote_kind.insert(6, TRAFFIC_PARKED);

        assert_eq!(c.match_parked_on_entry(&mut h, 100), 5);
        assert_eq!(c.matched_on_entry, 1);
        assert_eq!(h.copy_deletes, vec![(500, true)]);
        let rm = h.remotes.get(&5).unwrap();
        assert_eq!(rm.ped, 100);
        assert!(rm.spawned);
        assert_eq!(rm.spawned_model, 0xABC);
        assert!(rm.have_info);
        assert!(rm.car_placed);
        assert_eq!(h.remotes.get(&6).unwrap().ped, 600);

        h.remotes.remove(&5);
        c.remote_kind.remove(&5);
        h.copy_deletes.clear();
        h.remotes.get_mut(&6).unwrap().ped = 100;
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 6);
        assert_eq!(c.matched_on_entry, 2);
        assert!(h.copy_deletes.is_empty());
        assert_eq!(h.remotes.get(&6).unwrap().ped, 100);

        let mut h = Mock::new();
        h.models.insert(100, 0xABC);
        h.coords.insert(100, [10.0, 0.0, 0.0]);
        let mut c = TrafficSync::new();
        c.active = true;
        c.parked_ok = true;
        let mut r = veh_remote(0);
        r.model = 0xABC;
        r.has_samples = true;
        r.last_pos = [10.0, 4.0, 0.0];
        r.spawned = true;
        r.ped = 700;
        h.add_remote(9, r);
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 9);
        assert_eq!(h.copy_deletes, vec![(700, true)]);

        let mut h = Mock::new();
        h.models.insert(100, 0xABC);
        h.coords.insert(100, [10.0, 0.0, 0.0]);
        let mut r = veh_remote(0);
        r.model = 0xABC;
        r.has_samples = true;
        r.last_pos = [10.0, 4.001, 0.0];
        h.add_remote(9, r);
        let mut c = TrafficSync::new();
        c.active = true;
        c.parked_ok = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 0);
        assert_eq!(c.matched_on_entry, 0);

        let mut h = Mock::new();
        h.models.insert(100, 0xABC);
        h.coords.insert(100, [10.0, 0.0, 0.0]);
        let mut r = veh_remote(0);
        r.model = 0xABC;
        r.has_samples = true;
        r.last_pos = [10.0, 0.0, 0.0];
        r.spawned = false;
        r.ped = 111;
        h.add_remote(9, r);
        let mut c = TrafficSync::new();
        c.active = true;
        c.parked_ok = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 9);
        assert!(h.copy_deletes.is_empty());
        assert_eq!(h.remotes.get(&9).unwrap().ped, 100);
        assert!(h.remotes.get(&9).unwrap().spawned);

        let mut h = Mock::new();
        h.models.insert(100, 0xABC);
        h.coords.insert(100, [10.0, 0.0, 0.0]);
        let mut r = veh_remote(0);
        r.model = 0xABC;
        r.has_samples = true;
        r.last_pos = [10.0, 0.0, 0.0];
        h.add_remote(9, r);
        let mut c = TrafficSync::new();
        c.active = true;
        c.remote_kind.insert(9, TRAFFIC_PARKED);
        assert_eq!(c.match_parked_on_entry(&mut h, 100), 0);
    }

    #[test]
    fn remove_car_checks_riders_missions_and_deletes() {
        let mut h = Mock::new();
        assert!(remove_car(&mut h, 100));
        assert_eq!(h.deleted, vec![(100, true)]);
        assert!(h.gone.contains(&100));

        let mut h = Mock::new();
        h.seats.insert((200, -1), 601);
        h.seats.insert((200, 0), 602);
        h.seats.insert((200, 1), 603);
        h.missions.insert(603, (false, true));
        assert!(!remove_car(&mut h, 200));
        assert!(h.deleted.is_empty());

        let mut h = Mock::new();
        h.seats.insert((200, -1), 601);
        h.missions.insert(601, (true, false));
        assert!(!remove_car(&mut h, 200));
        assert!(h.deleted.is_empty());

        let mut h = Mock::new();
        h.seats.insert((200, -1), 601);
        h.mission_fault.insert(601);
        assert!(!remove_car(&mut h, 200));
        assert!(h.deleted.is_empty());

        let mut h = Mock::new();
        h.seats.insert((200, -1), 601);
        h.seats.insert((200, 0), 602);
        assert!(remove_car(&mut h, 200));
        assert_eq!(h.deleted, vec![(601, false), (602, false), (200, true)]);
        assert!(h.gone.contains(&601));
        assert!(h.gone.contains(&602));
        assert!(h.gone.contains(&200));

        let mut h = Mock::new();
        h.seats.insert((200, -1), 601);
        h.invalid.insert(601);
        assert!(remove_car(&mut h, 200));
        assert_eq!(h.deleted, vec![(200, true)]);

        let mut h = Mock::new();
        h.seats.insert((200, -1), 601);
        h.missing.insert(601);
        assert!(remove_car(&mut h, 200));
        assert_eq!(h.deleted, vec![(200, true)]);

        let mut h = Mock::new();
        h.delete_fail.insert(200);
        assert!(!remove_car(&mut h, 200));
        assert_eq!(h.deleted, vec![(200, true)]);
        assert!(!h.gone.contains(&200));

        let mut h = Mock::new();
        h.keep_alive.insert(200);
        assert!(!remove_car(&mut h, 200));
        assert_eq!(h.deleted, vec![(200, true)]);
    }

    #[test]
    fn step_summary_reports_counts_and_yield_stats() {
        let mut h = Mock::new();
        h.population_pos_at = -1;
        let mut c = TrafficSync::new();
        c.active = true;
        c.sum_at = 1000;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 100,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.mine.insert(
            0x5001,
            SharedVeh {
                veh: 101,
                kind: TRAFFIC_PARKED,
                ..SharedVeh::default()
            },
        );
        c.mine.insert(
            0x5002,
            SharedVeh {
                veh: 102,
                kind: TRAFFIC_PARKED,
                ..SharedVeh::default()
            },
        );
        c.claimed = 3;
        c.released = 4;
        c.handovers_in = 5;
        c.matched_on_entry = 6;
        c.parked_driven = 7;
        c.yielded_out = 8;
        c.yielded_deleted = 9;
        c.yield_failed = 10;
        c.others.push(npcowner::Sharer {
            id: 3,
            pos: [0.0; 3],
        });
        c.others.push(npcowner::Sharer {
            id: 4,
            pos: [0.0; 3],
        });
        c.step(&mut h, 1, 61_000);
        assert_eq!(
            h.logs,
            vec![
                "traffic: sharing 1 driven, 2 parked (claimed 3, released 4, handoverIn 5, matched 6, parked then driven 7)"
                    .to_string(),
                "traffic: where a lower id makes the cars: 8 of ours dropped, 9 of the game's own removed, 10 kept (a player or a script's person in it) (2 sharing players near)"
                    .to_string(),
            ]
        );
        assert_eq!(c.sum_at, 61_000);
        assert_eq!((c.yielded_out, c.yielded_deleted, c.yield_failed), (0, 0, 0));
        assert_eq!(c.claimed, 3);
        assert_eq!(c.parked_driven, 7);
        c.step(&mut h, 1, 61_500);
        assert_eq!(h.logs.len(), 2);

        let mut h = Mock::new();
        h.population_pos_at = -1;
        let mut c = TrafficSync::new();
        c.active = true;
        c.yield_failed = 1;
        c.parked_driven = 2;
        c.step(&mut h, 1, 61_000);
        assert_eq!(c.sum_at, 61_000);
        assert_eq!(
            h.logs,
            vec![
                "traffic: where a lower id makes the cars: 0 of ours dropped, 0 of the game's own removed, 1 kept (a player or a script's person in it) (0 sharing players near)"
                    .to_string()
            ]
        );
        assert_eq!(c.yield_failed, 0);

        let mut h = Mock::new();
        h.population_pos_at = -1;
        let mut c = TrafficSync::new();
        c.active = true;
        c.step(&mut h, 1, 61_000);
        assert_eq!(c.sum_at, 61_000);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.population_pos_at = -1;
        let mut c = TrafficSync::new();
        c.active = false;
        c.sum_at = 1000;
        c.claimed = 1;
        c.step(&mut h, 1, 61_000);
        assert_eq!(c.sum_at, 1000);
        assert!(h.logs.is_empty());
        c.active = true;
        c.step(&mut h, 0, 61_000);
        assert_eq!(c.sum_at, 1000);
        h.invalid.insert(1);
        c.step(&mut h, 1, 61_000);
        assert_eq!(c.sum_at, 1000);
        h.my_id = -1;
        h.population_pos_at = -1;
        c.step(&mut h, 1, 61_000);
        assert_eq!(c.sum_at, 1000);
        h.my_id = 5;
        h.invalid.clear();
        c.step(&mut h, 1, 61_000);
        assert_eq!(c.sum_at, 61_000);
    }

    #[test]
    fn step_scan_yields_releases_and_drops_unanswered() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.max_driven = 2;
        c.max_parked = 2;
        c.remote_kind.insert(50, TRAFFIC_DRIVEN);
        h.add_remote(50, veh_remote(3));
        h.add_remote(3, player_remote([0.0, 0.0, 0.0]));
        h.ptrs.insert(100, 0x1000);
        h.population_pos.insert(0x1000, [10.0, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 8,
                kind: TRAFFIC_DRIVEN,
                claimed_at: 0,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 500);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert_eq!(c.yielded_out, 1);
        assert_eq!(c.yield_failed, 0);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_GONE);
        assert_eq!(h.items[0].net, 8);
        assert_eq!(h.deleted, vec![(100, true)]);
        assert_eq!(h.logs[0], "traffic: player 3 shares cars too and has the lower id: where its area meets ours, its game makes the cars and ours are removed");

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(102, 0x1002);
        h.population_pos.insert(0x1002, [500.0, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 102,
                ptr: 0x1002,
                net: 9,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1002, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 500);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert_eq!(c.released, 1);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_GONE);
        assert_eq!(h.items[0].net, 9);
        assert!(h.blobs.is_empty());

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.handover = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(102, 0x1002);
        h.population_pos.insert(0x1002, [500.0, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 102,
                ptr: 0x1002,
                net: 9,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1002, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 500);
        assert!(c.mine.is_empty());
        assert_eq!(c.released, 1);
        assert!(h.items.is_empty());
        assert_eq!(h.blobs, vec![(KIND_TRAFFIC_RELEASE, vec![9, 0])]);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.handover = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(102, 0x9999);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 102,
                ptr: 0x1002,
                net: 9,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1002, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 500);
        assert!(c.mine.is_empty());
        assert_eq!(c.released, 1);
        assert!(h.blobs.is_empty());
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_GONE);
        assert_eq!(h.items[0].net, 9);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(100, 0x1000);
        h.population_pos.insert(0x1000, [10.0, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 0,
                kind: TRAFFIC_DRIVEN,
                claimed_at: 0,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 10_000);
        assert_eq!(c.mine.len(), 1);
        assert!(c.by_ptr.contains_key(&0x1000));
        c.step(&mut h, 1, 10_501);
        assert!(c.mine.is_empty());
        assert!(c.by_ptr.is_empty());
        assert!(h.items.is_empty());
        assert_eq!(c.released, 0);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(100, 0x1000);
        h.population_pos.insert(0x1000, [10.0, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 7,
                kind: TRAFFIC_DRIVEN,
                claimed_at: 1000,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 10_500);
        assert_eq!(c.mine.len(), 1);
        assert!(c.by_ptr.contains_key(&0x1000));
        assert_eq!(c.released, 0);
    }

    #[test]
    fn step_scan_pool_claims_with_skips_quotas_and_park_fallback() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.max_driven = 1;
        c.max_parked = 1;
        h.my_vehicles = vec![900, 915];
        h.ptrs.insert(900, 0x200);
        h.missing.insert(915);
        h.ptrs.insert(915, 0x209);
        let mut pr = veh_remote(0);
        pr.spawned = true;
        pr.ped = 901;
        h.add_remote(4, pr);
        h.ptrs.insert(901, 0x201);
        h.add_remote(5, {
            let mut r = veh_remote(0);
            r.spawned = true;
            r.ped = 916;
            r
        });
        h.missing.insert(916);
        h.ptrs.insert(916, 0x20A);
        h.me_in_vehicle = true;
        h.ped_using = 902;
        h.ptrs.insert(902, 0x202);

        for (ptr, entity) in [
            (0x200u64, 920u64),
            (0x201, 921),
            (0x202, 922),
            (0x204, 904),
            (0x209, 909),
            (0x20A, 910),
            (0x20B, 911),
            (0x20C, 912),
        ] {
            h.refs.insert(ptr, entity);
        }
        for ptr in [0x200u64, 0x201, 0x202] {
            h.population_pos.insert(ptr, [10.0, 0.0, 0.0]);
        }
        h.population_pos.insert(0x204, [500.0, 0.0, 0.0]);
        for ptr in [0x205u64, 0x206, 0x207, 0x208, 0x209, 0x20A, 0x20B, 0x20C] {
            h.population_pos.insert(ptr, [10.0, 0.0, 0.0]);
        }
        h.refs.insert(0x206, 906);
        h.missing.insert(906);
        h.refs.insert(0x207, 907);
        h.mission_veh_fault.insert(907);
        h.refs.insert(0x208, 908);
        h.mission_veh.insert(908, true);
        h.models.insert(909, 0xAAA);
        h.models.insert(910, 0xBBB);
        h.seats.insert((910, -1), 610);
        h.seats.insert((912, -1), 612);

        h.pool = vec![
            0x200, 0x201, 0x202, 0x203, 0x204, 0x205, 0x206, 0x207, 0x208, 0x209, 0x20A, 0x20B,
            0x20C, 0x209,
        ];
        c.step(&mut h, 1, 500);
        assert_eq!(h.pool_calls, vec![(2, 2048)]);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[0].kind, wire::ITEM_CLAIM);
        assert_eq!(h.items[0].local, 0x5000);
        assert_eq!(h.items[0].entity_kind, wire::ENTITY_VEHICLE);
        assert_eq!(h.items[1].kind, wire::ITEM_CLAIM);
        assert_eq!(h.items[1].local, 0x5001);
        assert_eq!(h.items[1].entity_kind, wire::ENTITY_VEHICLE);
        assert_eq!(c.next_local, 2);
        assert_eq!(c.claimed, 2);
        let p0 = c.mine.get(&0x5000).unwrap();
        assert_eq!(p0.veh, 909);
        assert_eq!(p0.ptr, 0x209);
        assert_eq!(p0.model, 0xAAA);
        assert_eq!(p0.kind, TRAFFIC_PARKED);
        assert_eq!(p0.claimed_at, 500);
        assert_eq!(p0.net, 0);
        let d1 = c.mine.get(&0x5001).unwrap();
        assert_eq!(d1.veh, 910);
        assert_eq!(d1.ptr, 0x20A);
        assert_eq!(d1.model, 0xBBB);
        assert_eq!(d1.kind, TRAFFIC_DRIVEN);
        assert_eq!(c.by_ptr.get(&0x209), Some(&0x5000));
        assert_eq!(c.by_ptr.get(&0x20A), Some(&0x5001));
        assert!(h.msgs.is_empty());

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.parked_ok = true;
        c.max_parked = 5;
        h.pool = vec![0x300];
        h.population_pos.insert(0x300, [10.0, 0.0, 0.0]);
        h.refs.insert(0x300, 930);
        h.seats.insert((930, -1), 630);
        h.invalid.insert(630);
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine.len(), 1);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_PARKED);
        assert_eq!(h.items.len(), 1);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.max_driven = 1;
        h.population_pos_at = -1;
        h.pool = vec![0x300];
        c.step(&mut h, 1, 500);
        assert!(h.pool_calls.is_empty());

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.max_driven = 1;
        h.pool = vec![0x300];
        h.population_pos.insert(0x300, [10.0, 0.0, 0.0]);
        h.refs.insert(0x300, 930);
        h.seats.insert((930, -1), 630);
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine.len(), 1);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_DRIVEN);
    }

    #[test]
    fn step_scan_yield_deletes_cap_at_eight_per_scan() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.max_driven = 48;
        c.max_parked = 48;
        c.remote_kind.insert(50, TRAFFIC_DRIVEN);
        h.add_remote(50, veh_remote(3));
        h.add_remote(3, player_remote([0.0, 0.0, 0.0]));
        h.delete_fail.insert(930);
        for i in 0..10u64 {
            let ptr = 0x300 + i;
            let veh = 930 + i;
            h.pool.push(ptr);
            h.population_pos.insert(ptr, [10.0, 0.0, 0.0]);
            h.refs.insert(ptr, veh);
        }
        c.step(&mut h, 1, 500);
        assert_eq!(c.yielded_out, 0);
        assert_eq!(c.yielded_deleted, 7);
        assert_eq!(c.yield_failed, 1);
        assert!(c.mine.is_empty());
        assert_eq!(c.claimed, 0);
        assert_eq!(h.deleted.len(), 8);
        assert_eq!(h.deleted[0], (930, true));
        assert_eq!(h.deleted[7], (937, true));
        assert_eq!(h.logs.len(), 1);
    }

    fn read_move(msg: &[u8]) -> (u16, u32, u32, Pose) {
        let mut r = wire::Reader::new(msg);
        assert_eq!(r.get_u8(), b'V');
        assert_eq!(r.get_u8(), b'M');
        assert_eq!(r.get_u8(), wire::MOVE);
        let net = r.get_u16();
        let seq = r.get_u32();
        let at = r.get_u32();
        let p = r.pose();
        assert!(r.ok);
        assert_eq!(r.p.len(), 0);
        (net, seq, at, p)
    }

    #[test]
    fn step_emits_meta_once_then_poses_with_velocity() {
        let mut h = Mock::new();
        h.shared_skew = 7000;
        h.coords.insert(100, [1.0, 2.0, 3.0]);
        h.headings.insert(100, 1.5);
        h.rotations.insert(100, [0.1, 0.2, 0.3]);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        let model: u64 = 0x1122_3344_5566_7788;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 100,
                net: 7,
                model,
                kind: TRAFFIC_DRIVEN,
                meta_sent: false,
                next_move: 0.0,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[0].kind, wire::ITEM_NODE);
        assert_eq!(h.items[0].net, 7);
        assert_eq!(h.items[0].node, wire::NODE_APPEARANCE);
        assert_eq!(h.items[0].version, 1);
        assert_eq!(h.items[0].data.len(), 16);
        assert_eq!(&h.items[0].data[..8], &model.to_le_bytes());
        assert_eq!(&h.items[0].data[8..], &[0u8; 8]);
        assert_eq!(h.items[1].kind, wire::ITEM_NODE);
        assert_eq!(h.items[1].net, 7);
        assert_eq!(h.items[1].node, NODE_TRAFFIC);
        assert_eq!(h.items[1].version, 2);
        assert_eq!(h.items[1].data, vec![TRAFFIC_DRIVEN, 0, 0]);
        let sv = c.mine.get(&0x5000).unwrap();
        assert!(sv.meta_sent);
        assert_eq!(sv.version, 2);
        assert_eq!(sv.last_move, 500);
        assert_eq!(sv.next_move, 550.0);
        assert_eq!(h.msgs.len(), 1);
        let (net, seq, at, p) = read_move(&h.msgs[0]);
        assert_eq!(net, 7);
        assert_eq!(seq, 1);
        assert_eq!(at, 7500);
        assert_eq!(p.pos, [1.0, 2.0, 3.0]);
        assert_eq!(p.heading, 1.5);
        assert_eq!(p.vel, [0.0, 0.0, 0.0]);
        assert_eq!(p.flags, 1 << 5);
        assert!(close(p.rot[0], 0.1));
        assert!(close(p.rot[1], 0.2));
        assert_eq!(c.mine[&0x5000].prev, [1.0, 2.0, 3.0]);
        assert_eq!(c.mine[&0x5000].prev_t, 500);

        h.coords.insert(100, [6.0, 2.0, 3.0]);
        c.step(&mut h, 1, 600);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.msgs.len(), 2);
        let (net, seq, at, p) = read_move(&h.msgs[1]);
        assert_eq!(net, 7);
        assert_eq!(seq, 2);
        assert_eq!(at, 7600);
        assert!(close(p.vel[0], 50.0));
        assert_eq!(p.vel[1], 0.0);
        assert_eq!(p.vel[2], 0.0);
        assert_eq!(c.mine[&0x5000].prev, [6.0, 2.0, 3.0]);
        assert_eq!(c.mine[&0x5000].prev_t, 600);
        assert_eq!(c.mine[&0x5000].next_move, 650.0);

        c.step(&mut h, 1, 700);
        assert_eq!(h.msgs.len(), 3);
        let (_, seq, at, p) = read_move(&h.msgs[2]);
        assert_eq!(seq, 3);
        assert_eq!(at, 7700);
        assert_eq!(p.vel, [0.0, 0.0, 0.0]);
        assert_eq!(c.mine[&0x5000].next_move, 750.0);

        c.step(&mut h, 1, 740);
        assert_eq!(h.msgs.len(), 3);
        c.step(&mut h, 1, 750);
        assert_eq!(h.msgs.len(), 4);
        assert_eq!(c.mine[&0x5000].next_move, 850.0);

        let mut h = Mock::new();
        h.coords.insert(101, [30.0, 0.0, 0.0]);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 200;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 101,
                net: 8,
                kind: TRAFFIC_DRIVEN,
                meta_sent: true,
                next_move: 0.0,
                prev: [0.0; 3],
                prev_t: 100,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 200);
        assert_eq!(h.msgs.len(), 1);
        let (_, _, _, p) = read_move(&h.msgs[0]);
        assert_eq!(p.vel, [0.0, 0.0, 0.0]);

        let mut h = Mock::new();
        h.coords.insert(101, [20.0, 0.0, 0.0]);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 200;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 101,
                net: 8,
                kind: TRAFFIC_DRIVEN,
                meta_sent: true,
                next_move: 0.0,
                prev: [0.0; 3],
                prev_t: 100,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 200);
        let (_, _, _, p) = read_move(&h.msgs[0]);
        assert!(close(p.vel[0], 200.0));

        let mut h = Mock::new();
        h.coords.insert(101, [3.0, 0.0, 0.0]);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 200;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 101,
                net: 8,
                kind: TRAFFIC_DRIVEN,
                meta_sent: true,
                next_move: 0.0,
                prev: [3.0, 0.0, 0.0],
                prev_t: 200,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 200);
        let (_, _, _, p) = read_move(&h.msgs[0]);
        assert_eq!(p.vel, [0.0, 0.0, 0.0]);

        let mut h = Mock::new();
        h.missing.insert(102);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 102,
                net: 9,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.mine.insert(
            0x5001,
            SharedVeh {
                veh: 103,
                net: 0,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert!(h.msgs.is_empty());
        assert!(h.items.is_empty());
    }

    #[test]
    fn step_parked_cadence_and_becoming_driven() {
        let mut h = Mock::new();
        h.coords.insert(200, [5.0, 5.0, 5.0]);
        h.headings.insert(200, 2.0);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 200,
                net: 12,
                model: 0xAA,
                kind: TRAFFIC_PARKED,
                meta_sent: false,
                next_move: 0.0,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[0].node, wire::NODE_APPEARANCE);
        assert_eq!(h.items[1].node, NODE_TRAFFIC);
        assert_eq!(h.items[1].data, vec![TRAFFIC_PARKED, 0, 0]);
        assert_eq!(c.mine[&0x5000].next_move, 1000.0);
        assert_eq!(h.msgs.len(), 1);
        c.scan_at = 900;
        c.step(&mut h, 1, 900);
        assert_eq!(h.msgs.len(), 1);
        c.scan_at = 1000;
        c.step(&mut h, 1, 1000);
        assert_eq!(h.msgs.len(), 2);
        assert_eq!(c.mine[&0x5000].next_move, 2000.0);
        assert_eq!(h.logs.len(), 0);

        let mut h = Mock::new();
        h.coords.insert(200, [5.0, 5.0, 5.0]);
        h.speeds.insert(200, 1.0);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 200,
                net: 12,
                kind: TRAFFIC_PARKED,
                meta_sent: true,
                version: 5,
                next_move: 99_999.0,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_DRIVEN);
        assert_eq!(c.parked_driven, 1);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_NODE);
        assert_eq!(h.items[0].net, 12);
        assert_eq!(h.items[0].node, NODE_TRAFFIC);
        assert_eq!(h.items[0].version, 6);
        assert_eq!(h.items[0].data, vec![TRAFFIC_DRIVEN, 0, 0]);
        assert_eq!(c.mine[&0x5000].version, 6);
        assert_eq!(c.mine[&0x5000].next_move, 550.0);
        assert_eq!(
            h.logs,
            vec![
                "traffic: parked car 12 is driven now (no driver, 1.0 m/s): its poses go at the driven rate"
                    .to_string()
            ]
        );
        assert_eq!(h.msgs.len(), 1);

        let mut h = Mock::new();
        h.coords.insert(201, [0.0, 0.0, 0.0]);
        h.speeds.insert(201, 0.0);
        h.seats.insert((201, -1), 701);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 201,
                net: 13,
                kind: TRAFFIC_PARKED,
                meta_sent: true,
                next_move: 0.0,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_DRIVEN);
        assert_eq!(c.parked_driven, 1);
        assert_eq!(
            h.logs,
            vec![
                "traffic: parked car 13 is driven now (a driver in it, 0.0 m/s): its poses go at the driven rate"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.coords.insert(202, [0.0, 0.0, 0.0]);
        h.speeds.insert(202, 0.9);
        h.seats.insert((202, -1), 702);
        h.invalid.insert(702);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 202,
                net: 14,
                kind: TRAFFIC_PARKED,
                meta_sent: true,
                next_move: 0.0,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_PARKED);
        assert_eq!(c.parked_driven, 0);
        assert_eq!(c.mine[&0x5000].next_move, 1000.0);
        assert!(h.logs.is_empty());
        assert_eq!(h.msgs.len(), 1);

        let mut h = Mock::new();
        h.coords.insert(203, [0.0, 0.0, 0.0]);
        h.speeds.insert(203, 0.0);
        h.seats.insert((203, -1), 703);
        h.missing.insert(703);
        let mut c = TrafficSync::new();
        c.active = true;
        c.scan_at = 500;
        c.mine.insert(
            0x5000,
            SharedVeh {
                veh: 203,
                net: 15,
                kind: TRAFFIC_PARKED,
                meta_sent: true,
                next_move: 0.0,
                ..SharedVeh::default()
            },
        );
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_PARKED);
        assert_eq!(c.parked_driven, 0);
    }

    #[test]
    fn step_scan_reach_and_pool_radius_boundaries() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(100, 0x1000);
        h.population_pos.insert(0x1000, [145.0, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 7,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine.len(), 1);
        assert!(c.by_ptr.contains_key(&0x1000));
        assert_eq!(c.released, 0);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.ptrs.insert(100, 0x1000);
        h.population_pos.insert(0x1000, [145.001, 0.0, 0.0]);
        c.mine.insert(
            LOCAL_TRAFFIC_BASE,
            SharedVeh {
                veh: 100,
                ptr: 0x1000,
                net: 7,
                kind: TRAFFIC_DRIVEN,
                ..SharedVeh::default()
            },
        );
        c.by_ptr.insert(0x1000, LOCAL_TRAFFIC_BASE);
        c.step(&mut h, 1, 500);
        assert!(c.mine.is_empty());
        assert_eq!(c.released, 1);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_GONE);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.parked_ok = true;
        c.max_driven = 2;
        c.max_parked = 2;
        h.pool = vec![0x400, 0x401];
        h.population_pos.insert(0x400, [120.0, 0.0, 0.0]);
        h.population_pos.insert(0x401, [120.01, 0.0, 0.0]);
        h.refs.insert(0x400, 940);
        h.refs.insert(0x401, 941);
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine.len(), 1);
        assert_eq!(c.mine[&0x5000].veh, 940);
        assert_eq!(c.claimed, 1);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].local, 0x5000);
        assert!(!c.by_ptr.contains_key(&0x401));
    }

    #[test]
    fn step_scan_pool_quota_flags_gate_each_kind() {
        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = true;
        c.parked_ok = false;
        c.max_driven = 1;
        c.max_parked = 1;
        h.pool = vec![0x410, 0x411];
        h.population_pos.insert(0x410, [10.0, 0.0, 0.0]);
        h.population_pos.insert(0x411, [10.0, 0.0, 0.0]);
        h.refs.insert(0x410, 950);
        h.refs.insert(0x411, 951);
        h.seats.insert((951, -1), 651);
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine.len(), 1);
        assert_eq!(c.mine[&0x5000].veh, 951);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_DRIVEN);
        assert_eq!(h.items.len(), 1);

        let mut h = Mock::new();
        let mut c = TrafficSync::new();
        c.active = true;
        c.driven_ok = false;
        c.parked_ok = true;
        c.max_driven = 1;
        c.max_parked = 1;
        h.pool = vec![0x412, 0x413];
        h.population_pos.insert(0x412, [10.0, 0.0, 0.0]);
        h.population_pos.insert(0x413, [10.0, 0.0, 0.0]);
        h.refs.insert(0x412, 952);
        h.refs.insert(0x413, 953);
        h.seats.insert((952, -1), 652);
        c.step(&mut h, 1, 500);
        assert_eq!(c.mine.len(), 1);
        assert_eq!(c.mine[&0x5000].veh, 953);
        assert_eq!(c.mine[&0x5000].kind, TRAFFIC_PARKED);
        assert_eq!(c.claimed, 1);
    }
}
