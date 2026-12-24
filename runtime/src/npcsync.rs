use std::collections::{BTreeMap, BTreeSet};

use crate::combatsync;
use crate::npcowner;
use crate::outfit;
use crate::syncrates;
use crate::wire::{
    self, Item, Pose, Writer, ENTITY_PED, ENTITY_PLAYER, ITEM_CLAIM, ITEM_EVENT, ITEM_GONE, ITEM_NODE,
};

pub fn often(n: u32) -> bool {
    n <= 8 || (n & (n - 1)) == 0
}

pub type Ped = u64;
pub type Entity = u64;
pub type Vehicle = u64;

pub const KIND_HELLO_NPCS: u8 = 27;
pub const KIND_NPC_HIT: u8 = 28;
pub const KIND_NPC_HURT: u8 = 29;
pub const KIND_NPC_RELEASE: u8 = 44;
pub const NODE_NPC_REACT: u8 = 15;
pub const REACT_NONE: u8 = 0;
pub const REACT_FLINCH: u8 = 1;
pub const REACT_KNOCKDOWN: u8 = 2;
pub const REACT_HANDS_UP: u8 = 3;
pub const REACT_FLEE: u8 = 4;
pub const REACT_COWER: u8 = 5;
pub const K_LOCAL_BASE: u16 = 0x1000;
pub const K_LOCAL_SPAN: u16 = 0xE000;
pub const K_MIRROR_ID: u16 = 0xFFFF;

pub const K_FLINCH: u64 = 0xD4EB_CC4A_F61C_873A;
pub const K_IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
pub const K_IS_PED_FLEEING: u64 = 0xC7E0_7B7D_4433_1FF4;
pub const K_GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
pub const K_IS_PED_SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7;
pub const K_IS_ENTITY_A_MISSION_ENTITY: u64 = 0xB24B_442E_EC7E_6F09;
pub const K_IS_PED_A_PLAYER: u64 = 0x7393_4974_EDAC_B3CB;
pub const K_TASK_FLEE_COORD: u64 = 0x40B4_9B1B_A7BD_7DB7;
pub const K_TASK_COWER: u64 = 0x716F_71EA_C14E_0161;
pub const K_TASK_HANDS_UP: u64 = 0x8658_06EF_0D15_4CE6;
pub const K_SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub spawned: bool,
    pub stale: bool,
    pub left: bool,
    pub dead: bool,
    pub kind: u8,
    pub ped: Ped,
    pub name: String,
    pub model: u64,
    pub spawned_model: u64,
    pub have_info: bool,
    pub owner: u16,
    pub have_health: bool,
    pub health: i32,
    pub npc_reaction: u8,
    pub last_pos: [f32; 3],
    pub has_samples: bool,
    pub first_seen: u64,
    pub last_seen: u64,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            spawned: false,
            stale: false,
            left: false,
            dead: false,
            kind: ENTITY_PLAYER,
            ped: 0,
            name: String::new(),
            model: 0,
            spawned_model: 0,
            have_info: false,
            owner: 0,
            have_health: false,
            health: 0,
            npc_reaction: REACT_NONE,
            last_pos: [0.0; 3],
            has_samples: false,
            first_seen: 0,
            last_seen: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mine {
    pub r#ref: Entity,
    pub ptr: u64,
    pub net: u16,
    pub model: u64,
    pub model_sent: bool,
    pub dead_sent: bool,
    pub prev: [f32; 3],
    pub prev_t: u64,
    pub last_move: u64,
    pub claimed_at: u64,
    pub next_move: f64,
    pub sent_health: i32,
    pub health_at: u64,
    pub version: [u16; 16],
    pub outfit_fold: u32,
    pub refs_sent: Vec<u8>,
    pub outfit_at: u64,
    pub outfit_fails: i32,
    pub sent_react: u8,
    pub sent_veh_net: u16,
    pub sent_seat: i8,
    pub sent_weapon: u64,
    pub last_shot_at: u64,
}

impl Default for Mine {
    fn default() -> Self {
        Mine {
            r#ref: 0,
            ptr: 0,
            net: 0,
            model: 0,
            model_sent: false,
            dead_sent: false,
            prev: [0.0; 3],
            prev_t: 0,
            last_move: 0,
            claimed_at: 0,
            next_move: 0.0,
            sent_health: i32::MIN,
            health_at: 0,
            version: [0; 16],
            outfit_fold: 0,
            refs_sent: Vec::new(),
            outfit_at: 0,
            outfit_fails: 0,
            sent_react: 0,
            sent_veh_net: 0,
            sent_seat: -2,
            sent_weapon: 0,
            last_shot_at: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NpcSync {
    pub asked: bool,
    pub active: bool,
    pub damage: bool,
    pub handover: bool,
    pub max: i32,
    pub mine: BTreeMap<u16, Mine>,
    pub by_ptr: BTreeMap<u64, u16>,
    pub not_ours: BTreeMap<u64, u64>,
    pub next_local: u16,
    pub last_scan: u64,
    pub said_at: u64,
    pub claimed: i32,
    pub dropped: i32,
    pub deaths: i32,
    pub unanswered: i32,
    pub hurts: u32,
    pub hurts_lost: u32,
    pub hurts_set: u32,
    pub copy_health: BTreeMap<u16, i32>,
    pub shielded: BTreeMap<u16, u64>,
    pub shields: i32,
    pub reacted: i32,
    pub react_broken: i32,
    pub outfit_read_at: u64,
    pub outfits_sent: i32,
    pub outfits_failed: i32,
    pub refs_sent: i32,
    pub react_sent: i32,
    pub react_applied: i32,
    pub handovers_in: i32,
    pub handovers_out: i32,
    pub dedup_adopted: i32,
    pub in_veh_seated: i32,
    pub weapons_sent: i32,
    pub shots_sent: i32,
    pub sharers: npcowner::Sharers,
    pub others: Vec<npcowner::Sharer>,
    pub yield_said: BTreeSet<u16>,
    pub my_pos: [f32; 3],
    pub yielded_out: i32,
    pub yielded_deleted: i32,
    pub yield_failed: i32,
}

impl Default for NpcSync {
    fn default() -> Self {
        NpcSync {
            asked: false,
            active: false,
            damage: false,
            handover: false,
            max: 0,
            mine: BTreeMap::new(),
            by_ptr: BTreeMap::new(),
            not_ours: BTreeMap::new(),
            next_local: 0,
            last_scan: 0,
            said_at: 0,
            claimed: 0,
            dropped: 0,
            deaths: 0,
            unanswered: 0,
            hurts: 0,
            hurts_lost: 0,
            hurts_set: 0,
            copy_health: BTreeMap::new(),
            shielded: BTreeMap::new(),
            shields: 0,
            reacted: 0,
            react_broken: 0,
            outfit_read_at: 0,
            outfits_sent: 0,
            outfits_failed: 0,
            refs_sent: 0,
            react_sent: 0,
            react_applied: 0,
            handovers_in: 0,
            handovers_out: 0,
            dedup_adopted: 0,
            in_veh_seated: 0,
            weapons_sent: 0,
            shots_sent: 0,
            sharers: npcowner::Sharers::default(),
            others: Vec::new(),
            yield_said: BTreeSet::new(),
            my_pos: [0.0; 3],
            yielded_out: 0,
            yielded_deleted: 0,
            yield_failed: 0,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn shared_now(&mut self, now: u64) -> u32;
    fn now_ms(&mut self) -> u64;
    fn next_seq(&mut self) -> u32;
    fn log(&mut self, line: String);
    fn push_item(&mut self, item: Item);
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn send_msg(&mut self, msg: Vec<u8>);

    fn npc_sync_on(&mut self) -> bool;
    fn npc_damage_on(&mut self) -> bool;
    fn npc_outfit_on(&mut self) -> bool;
    fn npc_react_on(&mut self) -> bool;
    fn npc_max(&mut self) -> i32;
    fn npc_radius(&mut self) -> f32;
    fn npc_rate(&mut self) -> i32;
    fn npc_show_max(&mut self) -> i32;
    fn players_only(&mut self) -> bool;
    fn npc_every_ms(&mut self) -> f64;

    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn put_remote(&mut self, net: u16, rm: Remote);
    fn erase_remote(&mut self, net: u16);
    fn tame_npc(&mut self, id: u16, rm: &Remote);

    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_dead(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]>;
    fn entity_health(&mut self, entity: u64) -> i32;
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn set_invincible(&mut self, entity: u64, on: bool);
    fn set_entity_health(&mut self, entity: u64, health: i32, by: u64);
    fn set_entity_as_mission_entity(&mut self, entity: u64);
    fn resolve_entity(&mut self, entity: u64) -> u64;
    fn model_of(&mut self, entity: u64) -> u64;
    fn bad_model(&mut self, model: u64) -> bool;
    fn state_flags(&mut self, ped: u64) -> u8;
    fn current_weapon(&mut self, ped: u64) -> u64;

    fn guarded_react_check(&mut self, ped: u64) -> Option<u8>;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn vehicle_ped_is_using(&mut self, ped: u64) -> Option<u64>;
    fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool);
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn guarded_ped_shooting(&mut self, ped: u64) -> Option<bool>;
    fn guarded_mission(&mut self, entity: u64) -> Option<(bool, bool)>;
    fn guarded_flinch(&mut self, ped: u64, dir: [f32; 3], strength: f32) -> bool;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn guarded_hurt(&mut self, ped: u64, dmg: i32, by: u64, weapon: u32) -> bool;
    fn npc_hit_at(&mut self, id: u16) -> Option<u64>;

    fn pos_at(&mut self) -> i32;
    fn find_pos(&mut self, me: u64);
    fn entity_pos(&mut self, ptr: u64) -> Option<[f32; 3]>;
    fn pool_entries(&mut self, kind: i32, max: usize) -> Vec<u64>;
    fn ref_of(&mut self, ptr: u64) -> Option<u64>;
    fn guarded_delete(&mut self, entity: u64, vehicle: bool) -> bool;

    fn outfits_on(&mut self) -> bool;
    fn wears_refs(&mut self, ped: u64) -> Option<(outfit::List, outfit::Refs)>;
    fn outfit_refs_applied(&mut self) -> i32;
    fn outfit_refs_failed(&mut self) -> i32;

    fn apply_reaction(&mut self, ped: Ped, reaction: u8, at: Option<[f32; 3]>) -> bool;
}

impl NpcSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active<H: Host>(&self, host: &mut H) -> bool {
        self.active && host.npc_sync_on()
    }

    pub fn damage<H: Host>(&self, host: &mut H) -> bool {
        self.active(host) && self.damage && host.npc_damage_on()
    }

    pub fn shares(&self, ptr: u64) -> bool {
        self.by_ptr.contains_key(&ptr)
    }

    pub fn full(&self) -> bool {
        self.mine.len() as i32 >= self.max
    }

    pub fn radius<H: Host>(&self, host: &mut H) -> f32 {
        host.npc_radius()
    }

    pub fn look_at_sharers<H: Host>(&mut self, host: &mut H, now: u64) {
        let remotes = host.remotes();
        let my_id = host.my_id();
        for (id, rm) in &remotes {
            let _ = id;
            if rm.kind == ENTITY_PED && !rm.left && rm.owner != 0 && i64::from(rm.owner) != i64::from(my_id) {
                self.sharers.saw(rm.owner, now);
            }
        }
        self.sharers.forget(now);
        self.others.clear();
        for (id, rm) in &remotes {
            if rm.kind != ENTITY_PLAYER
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
            if i64::from(*id) < i64::from(my_id) && self.yield_said.insert(*id) {
                host.log(format!(
                    "npcs: player {} shares people too and has the lower id: where its area meets ours, its game makes the people and ours are removed",
                    id
                ));
            }
        }
    }

    pub fn yields_at<H: Host>(&mut self, host: &mut H, x: f32, y: f32, z: f32) -> bool {
        if !self.active(host) {
            return false;
        }
        let my_id = host.my_id();
        let radius = host.npc_radius();
        npcowner::yields(
            my_id,
            self.my_pos,
            [x, y, z],
            &self.others,
            radius,
            npcowner::MARGIN,
        )
    }

    fn node<H: Host>(host: &mut H, m: &mut Mine, kind: u8, data: Vec<u8>) {
        let net = m.net;
        let slot = &mut m.version[usize::from(kind & 15)];
        *slot = slot.wrapping_add(1);
        let version = *slot;
        host.push_item(Item {
            kind: ITEM_NODE,
            net,
            node: kind,
            version,
            data,
            ..Item::default()
        });
    }

    pub fn gone<H: Host>(&mut self, host: &mut H, net: u16) {
        if net == 0 {
            return;
        }
        host.push_item(Item {
            kind: ITEM_GONE,
            net,
            ..Item::default()
        });
    }

    pub fn drop_mine<H: Host>(&mut self, host: &mut H, local: u16, release_handover: bool) {
        let Some(m) = self.mine.get(&local) else {
            return;
        };
        let net = m.net;
        let r = m.r#ref;
        let ptr = m.ptr;
        if net != 0 && self.shielded.remove(&net).is_some() && host.entity_exists(r) {
            host.set_invincible(r, false);
        }
        if release_handover && net != 0 && self.handover {
            host.send_blob(KIND_NPC_RELEASE, &net.to_le_bytes());
            self.handovers_out += 1;
        } else {
            self.gone(host, net);
        }
        self.by_ptr.remove(&ptr);
        self.mine.remove(&local);
        self.dropped += 1;
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.shielded.clear();
        self.mine.clear();
        self.by_ptr.clear();
        self.not_ours.clear();
        let remotes = host.remotes();
        for (id, mut rm) in remotes {
            rm.npc_reaction = REACT_NONE;
            host.put_remote(id, rm);
        }
        self.sharers = npcowner::Sharers::default();
        self.others.clear();
        self.yield_said.clear();
        self.active = false;
        self.damage = false;
        self.handover = false;
        self.asked = host.npc_sync_on();
        if self.asked {
            host.send_blob(KIND_HELLO_NPCS, &[]);
        }
    }

    pub fn apply_react<H: Host>(&mut self, host: &mut H, rm: &Remote) {
        let react_kind = rm.npc_reaction;
        if react_kind == 0 || rm.left || !rm.spawned || !host.entity_exists(rm.ped) {
            return;
        }
        if react_kind > REACT_COWER {
            return;
        }
        let at = if react_kind == REACT_FLEE {
            match host.entity_coords(rm.ped) {
                Some(c) => Some(c),
                None => return,
            }
        } else {
            None
        };
        if host.apply_reaction(rm.ped, react_kind, at) {
            self.react_applied += 1;
        }
    }

    pub fn on_react_node<H: Host>(&mut self, host: &mut H, net: u16, d: &[u8]) {
        if d.len() < 7 || d[0] > REACT_COWER {
            return;
        }
        let Some(mut rm) = host.remote(net) else {
            return;
        };
        if rm.kind != ENTITY_PED || rm.left || rm.npc_reaction == d[0] {
            return;
        }
        rm.npc_reaction = d[0];
        host.put_remote(net, rm.clone());
        self.apply_react(host, &rm);
    }

    pub fn on_owner<H: Host>(&mut self, host: &mut H, net: u16, owner: u16) -> bool {
        if i64::from(owner) == i64::from(host.my_id()) {
            if !self.handover {
                return false;
            }
            let Some(rm) = host.remote(net) else {
                return false;
            };
            if rm.kind != ENTITY_PED || !rm.spawned || !host.entity_exists(rm.ped) {
                return false;
            }
            let ptr = host.resolve_entity(rm.ped);
            if ptr == 0 || self.by_ptr.contains_key(&ptr) {
                return true;
            }
            let local = K_LOCAL_BASE.wrapping_add(self.next_local);
            self.next_local = (self.next_local + 1) % K_LOCAL_SPAN;
            let now = host.now_ms();
            host.set_invincible(rm.ped, false);
            self.mine.insert(
                local,
                Mine {
                    r#ref: rm.ped,
                    ptr,
                    net,
                    model: rm.model,
                    model_sent: true,
                    claimed_at: now,
                    ..Default::default()
                },
            );
            self.by_ptr.insert(ptr, local);
            host.erase_remote(net);
            self.handovers_in += 1;
            host.log(format!("npcs: took over person {} seamlessly (handover)", net));
            return true;
        }
        let found = self
            .mine
            .iter()
            .find(|(_, m)| m.net == net)
            .map(|(local, m)| (*local, m.r#ref, m.model, m.ptr));
        let Some((local, r, model, ptr)) = found else {
            return false;
        };
        if host.entity_exists(r) {
            let now = host.now_ms();
            let mut rm = host.remote(net).unwrap_or_default();
            rm.kind = ENTITY_PED;
            rm.owner = owner;
            rm.ped = r;
            rm.spawned = true;
            rm.model = model;
            rm.spawned_model = model;
            rm.have_info = true;
            rm.left = false;
            if rm.name.is_empty() {
                rm.name = "npc".to_string();
            }
            rm.first_seen = now;
            rm.last_seen = now;
            host.put_remote(net, rm);
        }
        self.by_ptr.remove(&ptr);
        self.mine.remove(&local);
        self.handovers_out += 1;
        true
    }
}

impl NpcSync {
    pub fn guarded_mission<H: Host>(&mut self, host: &mut H, entity: Entity) -> Option<(bool, bool)> {
        host.guarded_mission(entity)
    }

    fn rides_unshared<H: Host>(&mut self, host: &mut H, ped: Ped) -> bool {
        if !host.ped_in_any_vehicle(ped) {
            return false;
        }
        let Some(v) = host.vehicle_ped_is_using(ped) else {
            return true;
        };
        let (_, shared) = host.shared_vehicle_net(v);
        !shared
    }

    pub fn adopt_ambient<H: Host>(&mut self, host: &mut H, rm: &Remote) -> Option<Ped> {
        if rm.kind != ENTITY_PED || rm.model == 0 || host.pos_at() < 0 || !rm.has_samples {
            return None;
        }
        let p = rm.last_pos;
        let r2 = 2.5f32 * 2.5f32;
        for ptr in host.pool_entries(3, 4096) {
            if self.by_ptr.contains_key(&ptr) {
                continue;
            }
            let Some([x, y, z]) = host.entity_pos(ptr) else {
                continue;
            };
            let dx = x - p[0];
            let dy = y - p[1];
            let dz = z - p[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 > r2 {
                continue;
            }
            let Some(r) = host.ref_of(ptr) else {
                continue;
            };
            if !host.entity_exists(r) {
                continue;
            }
            if host.model_of(r) != rm.model {
                continue;
            }
            let Some((mission, player)) = host.guarded_mission(r) else {
                continue;
            };
            if mission || player || host.entity_dead(r) {
                continue;
            }
            host.set_entity_as_mission_entity(r);
            self.dedup_adopted += 1;
            return Some(r);
        }
        None
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, b: &[u8]) -> bool {
        if kind == KIND_NPC_HURT {
            self.on_hurt(host, b);
            return true;
        }
        if kind != KIND_HELLO_NPCS {
            return false;
        }
        let server = if b.is_empty() { 24 } else { i32::from(b[0]) };
        let cfg_max = host.npc_max();
        self.max = server.min(cfg_max).max(0);
        self.active = self.asked && self.max > 0;
        self.damage = b.len() >= 2 && (b[1] & 1) != 0;
        self.handover = b.len() >= 2 && (b[1] & 2) != 0;
        let dmg = if !self.damage {
            "are not passed by this server: copies stay invincible"
        } else if host.npc_damage_on() {
            "go to their owner (copies can be hurt)"
        } else {
            "off here (npc_damage=0)"
        };
        host.log(format!("npcs: hits on people {}", dmg));
        let remotes = host.remotes();
        for (id, rm) in remotes {
            host.tame_npc(id, &rm);
        }
        let radius = host.npc_radius();
        let rate = host.npc_rate();
        let show_max = host.npc_show_max();
        let po = if host.players_only() {
            "; the game makes people again (npc_density)"
        } else {
            ""
        };
        host.log(format!(
            "npcs: the server shares the game's own people (up to {} a player): we share the nearest {} on foot within {:.0} m, {} times a second, and show the others' (up to {} copies){}",
            server, self.max, radius, rate, show_max, po
        ));
        true
    }

    pub fn on_entity<H: Host>(&mut self, host: &mut H, net: u16, local: u16) -> bool {
        if local < K_LOCAL_BASE {
            return false;
        }
        match self.mine.get_mut(&local) {
            None => {
                self.gone(host, net);
                true
            }
            Some(m) => {
                m.net = net;
                true
            }
        }
    }

    pub fn scan<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if host.pos_at() == -1 {
            host.find_pos(me);
        }
        if host.pos_at() < 0 {
            return;
        }
        self.look_at_sharers(host, now);
        let Some(at) = host.entity_coords(me) else {
            return;
        };
        self.my_pos = at;
        let radius = host.npc_radius();
        let r2 = radius * radius;
        let out2 = (radius + 20.0) * (radius + 20.0);
        let locals: Vec<u16> = self.mine.keys().copied().collect();
        for local in locals {
            let (r, ptr, net, claimed_at) = {
                let m = &self.mine[&local];
                (m.r#ref, m.ptr, m.net, m.claimed_at)
            };
            let same = host.resolve_entity(r) == ptr && host.entity_exists(r);
            let mut x = 0.0f32;
            let mut y = 0.0f32;
            let mut z = 0.0f32;
            let in_reach = if same {
                match host.entity_pos(ptr) {
                    Some(p) => {
                        x = p[0];
                        y = p[1];
                        z = p[2];
                        let dx = x - at[0];
                        let dy = y - at[1];
                        let dz = z - at[2];
                        dx * dx + dy * dy + dz * dz <= out2
                    }
                    None => false,
                }
            } else {
                false
            };
            if in_reach && self.yields_at(host, x, y, z) {
                self.drop_mine(host, local, false);
                self.yielded_out += 1;
                if !host.guarded_delete(r, false) {
                    self.yield_failed += 1;
                }
                continue;
            }
            let in_car = same && self.rides_unshared(host, r);
            let unanswered = net == 0 && now.wrapping_sub(claimed_at) > 10000;
            if unanswered {
                let n = self.unanswered;
                self.unanswered += 1;
                if n < 3 {
                    host.log("npcs: a person's CLAIM got no answer in 10 s: dropped".to_string());
                }
            }
            if !same || !in_reach || in_car || unanswered {
                self.drop_mine(host, local, same && !in_reach && !unanswered);
            }
        }
        let mut skip = BTreeSet::new();
        let p_me = host.resolve_entity(me);
        if p_me != 0 {
            skip.insert(p_me);
        }
        let remotes = host.remotes();
        for (_, rm) in &remotes {
            if rm.spawned && rm.ped != 0 {
                let p = host.resolve_entity(rm.ped);
                if p != 0 {
                    skip.insert(p);
                }
            }
        }
        let expired: Vec<u64> = self
            .not_ours
            .iter()
            .filter(|(_, until)| now >= **until)
            .map(|(p, _)| *p)
            .collect();
        for p in expired {
            self.not_ours.remove(&p);
        }
        struct Near {
            d2: f32,
            p: u64,
            pos: [f32; 3],
        }
        let mut close: Vec<Near> = Vec::new();
        for p in host.pool_entries(3, 8192) {
            if skip.contains(&p) || self.by_ptr.contains_key(&p) || self.not_ours.contains_key(&p) {
                continue;
            }
            let Some([x, y, z]) = host.entity_pos(p) else {
                continue;
            };
            let dx = x - at[0];
            let dy = y - at[1];
            let dz = z - at[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= r2 {
                close.push(Near {
                    d2,
                    p,
                    pos: [x, y, z],
                });
            }
        }
        close.sort_by(|a, b| a.d2.total_cmp(&b.d2));
        let mut deletes = 0;
        for n in close {
            let p = n.p;
            let yields = self.yields_at(host, n.pos[0], n.pos[1], n.pos[2]);
            if if yields { deletes >= 16 } else { self.full() } {
                continue;
            }
            let Some(r) = host.ref_of(p) else {
                continue;
            };
            let rejection = match host.guarded_mission(r) {
                None => true,
                Some((mission, player)) => {
                    mission || player || self.rides_unshared(host, r) || host.entity_dead(r)
                }
            };
            if rejection {
                self.not_ours.insert(p, now + 5000);
                continue;
            }
            if yields {
                deletes += 1;
                if host.guarded_delete(r, false) && !host.entity_exists(r) {
                    self.yielded_deleted += 1;
                } else {
                    self.yield_failed += 1;
                    self.not_ours.insert(p, now + 5000);
                }
                continue;
            }
            let local = K_LOCAL_BASE.wrapping_add(self.next_local);
            self.next_local = (self.next_local + 1) % K_LOCAL_SPAN;
            let model = host.model_of(r);
            self.mine.insert(
                local,
                Mine {
                    r#ref: r,
                    ptr: p,
                    model,
                    claimed_at: now,
                    ..Default::default()
                },
            );
            self.by_ptr.insert(p, local);
            self.claimed += 1;
            host.push_item(Item {
                kind: ITEM_CLAIM,
                local,
                entity_kind: ENTITY_PED,
                ..Item::default()
            });
        }
    }

    pub fn keeps_new<H: Host>(&mut self, host: &mut H, p: u64, me: Ped) -> bool {
        if !self.active(host) || self.full() || host.pos_at() < 0 {
            return false;
        }
        let Some([x, y, z]) = host.entity_pos(p) else {
            return false;
        };
        let Some(at) = host.entity_coords(me) else {
            return false;
        };
        let dx = x - at[0];
        let dy = y - at[1];
        let dz = z - at[2];
        let radius = host.npc_radius();
        dx * dx + dy * dy + dz * dz <= radius * radius && !self.yields_at(host, x, y, z)
    }

    pub fn net_of<H: Host>(&mut self, host: &mut H, e: Entity) -> u16 {
        let _ = host;
        if e == 0 {
            return 0;
        }
        for m in self.mine.values() {
            if m.net != 0 && m.r#ref == e {
                return m.net;
            }
        }
        0
    }

    pub fn ref_of<H: Host>(&mut self, host: &mut H, net: u16) -> Entity {
        if net == 0 {
            return 0;
        }
        for m in self.mine.values() {
            if m.net == net && host.entity_exists(m.r#ref) {
                return m.r#ref;
            }
        }
        0
    }

    pub fn person_of<H: Host>(&mut self, host: &mut H, net: u16) -> Entity {
        let p = self.ref_of(host, net);
        if p != 0 {
            return p;
        }
        if let Some(r) = host.remote(net) {
            if r.kind == ENTITY_PED && r.spawned && host.entity_exists(r.ped) {
                return r.ped;
            }
        }
        0
    }

    pub fn shield<H: Host>(&mut self, host: &mut H, net: u16, until: u64) {
        let p = self.person_of(host, net);
        if p == 0 {
            return;
        }
        if !self.shielded.contains_key(&net) {
            host.set_invincible(p, true);
            self.shields += 1;
            if often(self.shields as u32) {
                host.log(format!(
                    "npcs: person {} is fought by another player's copy here: shielded from its blows (theirs come through the server; {} so far)",
                    net, self.shields
                ));
            }
        }
        self.shielded.insert(net, until);
    }

    pub fn unshield<H: Host>(&mut self, host: &mut H, now: u64, all: bool) {
        let keys: Vec<u16> = self.shielded.keys().copied().collect();
        for net in keys {
            let until = self.shielded[&net];
            if !all && now < until {
                continue;
            }
            let p = self.person_of(host, net);
            if p != 0 && !host.entity_dead(p) {
                host.set_invincible(p, false);
            }
            self.shielded.remove(&net);
        }
    }
}

impl NpcSync {
    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if !self.active(host) || host.my_id() < 0 || me == 0 {
            return;
        }
        if now.wrapping_sub(self.last_scan) >= 250 {
            self.last_scan = now;
            self.scan(host, me, now);
        }
        self.copies_react(host, now);
        self.unshield(host, now, false);
        let every = host.npc_every_ms();
        let locals: Vec<u16> = self.mine.keys().copied().collect();
        for local in locals {
            let Some(m) = self.mine.get_mut(&local) else {
                continue;
            };
            if m.net == 0 || (now as f64) < m.next_move {
                continue;
            }
            if !host.entity_exists(m.r#ref) {
                continue;
            }
            syncrates::due(&mut m.next_move, now, every);
            m.last_move = now;
            if !m.model_sent {
                let mut d = vec![0u8; 16];
                d[0..8].copy_from_slice(&m.model.to_le_bytes());
                Self::node(host, m, wire::NODE_APPEARANCE, d);
                m.model_sent = true;
            }
            let dead = host.entity_dead(m.r#ref);
            let health = if dead { 0 } else { host.entity_health(m.r#ref) };
            if dead && !m.dead_sent {
                self.deaths += 1;
            }
            if (dead && !m.dead_sent)
                || (health != m.sent_health && now.wrapping_sub(m.health_at) >= 250)
            {
                let h = health.clamp(0, 32767) as i16;
                let mut d = vec![0u8; 3];
                d[0..2].copy_from_slice(&h.to_le_bytes());
                d[2] = if dead { 1 } else { 0 };
                Self::node(host, m, wire::NODE_HEALTH, d);
                m.sent_health = health;
                m.health_at = now;
                m.dead_sent = dead;
            }
            let Some(c) = host.entity_coords(m.r#ref) else {
                continue;
            };
            let heading = host.entity_heading(m.r#ref);
            let mut p = Pose {
                pos: c,
                heading,
                ..Pose::default()
            };
            if m.prev_t != 0 && now > m.prev_t {
                let dt = (now - m.prev_t) as f32 / 1000.0;
                for k in 0..3 {
                    p.vel[k] = (p.pos[k] - m.prev[k]) / dt;
                }
                if p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] > 50.0 * 50.0 {
                    p.vel = [0.0; 3];
                }
            }
            m.prev = p.pos;
            m.prev_t = now;
            p.flags = host.state_flags(m.r#ref);
            let rk = host.guarded_react_check(m.r#ref).unwrap_or(REACT_NONE);
            if rk != m.sent_react {
                m.sent_react = rk;
                let mut rd = vec![0u8; 7];
                rd[0] = rk;
                let ts = host.shared_now(now);
                rd[3..7].copy_from_slice(&ts.to_le_bytes());
                Self::node(host, m, NODE_NPC_REACT, rd);
                self.react_sent += 1;
            }
            let mut vnet: u16 = 0;
            let mut seat: i8 = -1;
            if host.ped_in_any_vehicle(m.r#ref) {
                let mut v_used: Option<u64> = None;
                if let Some(v) = host.vehicle_ped_is_using(m.r#ref) {
                    let (net, _shared) = host.shared_vehicle_net(v);
                    vnet = net;
                    v_used = Some(v);
                }
                if vnet != 0 {
                    if let Some(v) = v_used {
                        for s in -1..15 {
                            if host.ped_in_seat(v, s) == m.r#ref {
                                seat = s as i8;
                                break;
                            }
                        }
                    }
                }
            }
            if vnet != m.sent_veh_net || seat != m.sent_seat {
                m.sent_veh_net = vnet;
                m.sent_seat = seat;
                let mut vd = vec![0u8; 3];
                vd[0..2].copy_from_slice(&vnet.to_le_bytes());
                vd[2] = seat as u8;
                Self::node(host, m, wire::NODE_VEHICLE, vd);
                if vnet != 0 {
                    self.in_veh_seated += 1;
                }
            }
            if !dead {
                let w = host.current_weapon(m.r#ref);
                if w != m.sent_weapon {
                    m.sent_weapon = w;
                    let mut wd = vec![0u8; 9];
                    wd[0..8].copy_from_slice(&w.to_le_bytes());
                    Self::node(host, m, wire::NODE_WEAPON, wd);
                    self.weapons_sent += 1;
                }
                if w != 0 && now.wrapping_sub(m.last_shot_at) >= 100 {
                    let shooting = host.guarded_ped_shooting(m.r#ref).unwrap_or(false);
                    if shooting {
                        m.last_shot_at = now;
                        let hr = p.heading;
                        let aim = [
                            p.pos[0] - hr.sin() * 40.0,
                            p.pos[1] + hr.cos() * 40.0,
                            p.pos[2] + 0.5,
                        ];
                        let mut data = vec![0u8; 12];
                        for (i, v) in aim.iter().enumerate() {
                            data[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
                        }
                        let t = host.shared_now(now);
                        host.push_item(Item {
                            kind: ITEM_EVENT,
                            net: m.net,
                            t,
                            event: wire::EVENT_SHOOT,
                            data,
                            ..Item::default()
                        });
                        self.shots_sent += 1;
                    }
                }
            }
            let mut w = Writer::new(wire::MOVE);
            w.put_u16(m.net);
            w.put_u32(host.next_seq());
            w.put_u32(host.shared_now(now));
            w.pose(&p);
            host.send_msg(w.b);
        }
        if host.npc_outfit_on()
            && host.outfits_on()
            && now.wrapping_sub(self.outfit_read_at) >= 100
        {
            let locals: Vec<u16> = self.mine.keys().copied().collect();
            for local in locals {
                let (net, outfit_at, outfit_fails, r) = {
                    let m = &self.mine[&local];
                    (m.net, m.outfit_at, m.outfit_fails, m.r#ref)
                };
                if net == 0 || now < outfit_at || outfit_fails >= 3 {
                    continue;
                }
                if !host.entity_exists(r) {
                    continue;
                }
                self.outfit_read_at = now;
                let read = host.wears_refs(r);
                let (ok, mut l, refs) = match read {
                    Some((l, refs)) => (true, l, outfit::keep_plausible(&refs)),
                    None => (false, Vec::new(), outfit::Refs::default()),
                };
                let Some(m) = self.mine.get_mut(&local) else {
                    break;
                };
                if !ok || (l.is_empty() && refs.empty()) {
                    m.outfit_at = now.wrapping_add(3000);
                    m.outfit_fails += 1;
                    if m.outfit_fails == 3 {
                        self.outfits_failed += 1;
                    }
                    break;
                }
                m.outfit_fails = 0;
                m.outfit_at = now.wrapping_add(15000);
                if !refs.empty() {
                    let d = outfit::pack_refs(&refs);
                    if d != m.refs_sent {
                        Self::node(host, m, outfit::NODE_OUTFIT_REF, d.clone());
                        m.refs_sent = d;
                        self.refs_sent += 1;
                    }
                }
                if l.is_empty() {
                    break;
                }
                if l.len() > outfit::K_MAX {
                    l.truncate(outfit::K_MAX);
                }
                let f = outfit::fold(&l);
                if f != m.outfit_fold {
                    let parts = outfit::pack(l);
                    for (i, part) in parts.into_iter().enumerate() {
                        Self::node(host, m, outfit::NODE_OUTFIT + i as u8, part);
                    }
                    m.outfit_fold = f;
                    self.outfits_sent += 1;
                }
                break;
            }
        }
        if self.said_at == 0 {
            self.said_at = now;
        }
        if now.wrapping_sub(self.said_at) >= 60000 {
            let mut copies = 0;
            let mut waiting = 0;
            let remotes = host.remotes();
            for (_, rm) in &remotes {
                if rm.kind == ENTITY_PED && !rm.left {
                    if rm.spawned {
                        copies += 1;
                    } else {
                        waiting += 1;
                    }
                }
            }
            let refs_applied = host.outfit_refs_applied();
            let refs_failed = host.outfit_refs_failed();
            host.log(format!(
                "npcs: we share {} ({} claimed, {} dropped, {} died in the last {} s; clothes sent {}, assets sent {}, unreadable {}; react tx {} rx {}, handover in {} out {}, dedup {}, inVeh {}, combat w={} s={}); {} copies of others' shown, {} waiting; copies dressed from assets {}, not {}",
                self.mine.len(),
                self.claimed,
                self.dropped,
                self.deaths,
                now.wrapping_sub(self.said_at) / 1000,
                self.outfits_sent,
                self.refs_sent,
                self.outfits_failed,
                self.react_sent,
                self.react_applied,
                self.handovers_in,
                self.handovers_out,
                self.dedup_adopted,
                self.in_veh_seated,
                self.weapons_sent,
                self.shots_sent,
                copies,
                waiting,
                refs_applied,
                refs_failed
            ));
            if self.yielded_out != 0 || self.yielded_deleted != 0 || self.yield_failed != 0 {
                host.log(format!(
                    "npcs: where a lower id makes the people: {} of ours dropped, {} of the game's own removed, {} not removed ({} sharing players near)",
                    self.yielded_out,
                    self.yielded_deleted,
                    self.yield_failed,
                    self.others.len()
                ));
            }
            self.said_at = now;
            self.claimed = 0;
            self.dropped = 0;
            self.deaths = 0;
            self.outfits_sent = 0;
            self.outfits_failed = 0;
            self.refs_sent = 0;
            self.yielded_out = 0;
            self.yielded_deleted = 0;
            self.yield_failed = 0;
        }
    }

    pub fn react<H: Host>(&mut self, host: &mut H, p: Ped, from: Option<[f32; 3]>, damage: i32) {
        if !host.npc_react_on()
            || self.react_broken != 0
            || p == 0
            || !host.entity_exists(p)
            || host.entity_dead(p)
        {
            return;
        }
        if !host.native_exists(K_FLINCH) {
            self.react_broken = 1;
            host.log(
                "npcs: _TOGGLE_PLAYER_PED_FLINCH is not in this game: hits on people are not shown where they did not happen"
                    .to_string(),
            );
            return;
        }
        let Some(at) = host.entity_coords(p) else {
            return;
        };
        let mut dir = [0.0f32; 3];
        if let Some(f) = from {
            dir[0] = at[0] - f[0];
            dir[1] = at[1] - f[1];
        } else {
            let h = host.entity_heading(p) * 0.01745329252f32;
            dir[0] = h.sin();
            dir[1] = -h.cos();
        }
        let l = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if l > 0.01 {
            dir[0] /= l;
            dir[1] /= l;
        }
        let strength = 1.0f32.min(0.3 + damage as f32 / 100.0);
        if !host.guarded_flinch(p, dir, strength) {
            self.react_broken = 2;
            host.log(
                "npcs: _TOGGLE_PLAYER_PED_FLINCH faulted (guarded): hits on people are no longer shown where they did not happen"
                    .to_string(),
            );
            return;
        }
        self.reacted += 1;
        if often(self.reacted as u32) {
            host.log(format!(
                "npcs: a person hurt in another game flinches here ({} so far)",
                self.reacted
            ));
        }
    }

    pub fn copies_react<H: Host>(&mut self, host: &mut H, now: u64) {
        let ids: Vec<u16> = self.copy_health.keys().copied().collect();
        for id in ids {
            let drop_entry = match host.remote(id) {
                None => true,
                Some(r) => r.kind != ENTITY_PED,
            };
            if drop_entry {
                self.copy_health.remove(&id);
            }
        }
        let remotes = host.remotes();
        for (id, rm) in remotes {
            if rm.kind != ENTITY_PED || !rm.have_health {
                continue;
            }
            let before = self.copy_health.get(&id).copied().unwrap_or(rm.health);
            self.copy_health.insert(id, rm.health);
            if rm.health >= before || rm.dead || !rm.spawned {
                continue;
            }
            if let Some(t) = host.npc_hit_at(id) {
                if now.wrapping_sub(t) < 1500 {
                    continue;
                }
            }
            self.react(host, rm.ped, None, before - rm.health);
        }
    }

    pub fn on_hurt<H: Host>(&mut self, host: &mut H, b: &[u8]) {
        if b.len() < 14 {
            return;
        }
        let npc = u16::from_le_bytes([b[0], b[1]]);
        let from = u16::from_le_bytes([b[2], b[3]]);
        let dmg = u16::from_le_bytes([b[4], b[5]]);
        let weapon = u64::from_le_bytes([
            b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        ]);
        self.hurts += 1;
        let mut found: Option<Entity> = None;
        for x in self.mine.values() {
            if x.net == npc {
                found = Some(x.r#ref);
            }
        }
        let valid = match found {
            Some(r) => host.entity_exists(r) && !host.entity_dead(r),
            None => false,
        };
        if !valid {
            self.hurts_lost += 1;
            if often(self.hurts_lost) {
                host.log(format!(
                    "npcs: person {} hurt by player {} ({} damage): not ours now, or dead ({} so far)",
                    npc, from, dmg, self.hurts_lost
                ));
            }
            return;
        }
        let r = found.unwrap();
        let mut by: Entity = 0;
        if let Some(f) = host.remote(from) {
            if f.spawned && host.entity_exists(f.ped) {
                by = f.ped;
            }
        }
        let shielded_now = self.shielded.contains_key(&npc);
        if shielded_now {
            host.set_invincible(r, false);
        }
        let before = host.entity_health(r);
        let w = (weapon & 0xFFFF_FFFF) as u32;
        let hurt_weapon = if w != 0 { w } else { combatsync::K_NO_WEAPON };
        let ok = host.guarded_hurt(r, i32::from(dmg), by, hurt_weapon);
        let after = host.entity_health(r);
        let mut set = false;
        if !ok || after >= before {
            let target = std::cmp::max(0, before - i32::from(dmg));
            host.set_entity_health(r, target, by);
            set = true;
            self.hurts_set += 1;
        }
        if shielded_now && host.entity_health(r) > 0 {
            host.set_invincible(r, true);
        }
        if by != 0 && host.entity_health(r) > 0 {
            let by_at = host.entity_coords(by);
            self.react(host, r, by_at, i32::from(dmg));
        } else if host.entity_health(r) > 0 {
            self.react(host, r, None, i32::from(dmg));
        }
        if often(self.hurts) {
            let name = host
                .remote(from)
                .map(|f| f.name)
                .unwrap_or_else(|| "?".to_string());
            let cur = host.entity_health(r);
            let suffix = if set {
                " (set: the game did not take it)"
            } else {
                ""
            };
            host.log(format!(
                "npcs: person {} hurt by player {} ({}): {} damage, weapon 0x{:X}, health {} -> {}{} ({} so far)",
                npc, from, name, dmg, weapon, before, cur, suffix, self.hurts
            ));
        }
    }

    pub fn may_make<H: Host>(&mut self, host: &mut H, rm: &Remote) -> bool {
        if !host.npc_sync_on() || !rm.have_info || rm.model == 0 || host.bad_model(rm.model) {
            return false;
        }
        let mut shown = 0;
        let remotes = host.remotes();
        for (id, o) in &remotes {
            if o.kind == ENTITY_PLAYER
                && *id != K_MIRROR_ID
                && !o.spawned
                && !o.left
                && !o.stale
            {
                return false;
            }
            if o.kind == ENTITY_PED && o.spawned {
                shown += 1;
            }
        }
        shown < host.npc_show_max()
    }

    pub fn hold_dead<H: Host>(&mut self, host: &mut H, rm: &Remote) -> bool {
        if !rm.have_health || !rm.dead {
            return false;
        }
        if !host.entity_dead(rm.ped) {
            host.set_invincible(rm.ped, false);
            host.set_entity_health(rm.ped, 0, 0);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        id: i32,
        now: u64,
        shared_skew: u32,
        seq: u32,
        items: Vec<Item>,
        logs: Vec<String>,
        blobs: Vec<(u8, Vec<u8>)>,
        msgs: Vec<Vec<u8>>,
        sync_on: bool,
        damage_on: bool,
        npc_outfit_on: bool,
        react_on: bool,
        max: i32,
        radius: f32,
        rate: i32,
        show_max: i32,
        players_only: bool,
        every: f64,
        remotes: BTreeMap<u16, Remote>,
        tame_calls: Vec<u16>,
        missing: BTreeSet<u64>,
        dead: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        health: BTreeMap<u64, i32>,
        headings: BTreeMap<u64, f32>,
        invincible: Vec<(u64, bool)>,
        health_sets: Vec<(u64, i32, u64)>,
        mission_sets: Vec<u64>,
        resolved: BTreeMap<u64, u64>,
        models: BTreeMap<u64, u64>,
        bad_models: BTreeSet<u64>,
        flags: BTreeMap<u64, u8>,
        weapons: BTreeMap<u64, u64>,
        react: BTreeMap<u64, u8>,
        react_fault: BTreeSet<u64>,
        in_vehicle: BTreeSet<u64>,
        veh_using: BTreeMap<u64, u64>,
        veh_fault: BTreeSet<u64>,
        shared_veh: BTreeMap<u64, (u16, bool)>,
        seats: BTreeMap<(u64, i32), u64>,
        shooting: BTreeMap<u64, Option<bool>>,
        missions: BTreeMap<u64, (bool, bool)>,
        mission_fault: BTreeSet<u64>,
        flinch_calls: Vec<(u64, [f32; 3], f32)>,
        flinch_ok: bool,
        natives_missing: BTreeSet<u64>,
        hurt_calls: Vec<(u64, i32, u64, u32)>,
        hurt_fault: bool,
        hurt_ignored: bool,
        hit_at: BTreeMap<u16, u64>,
        pos_at: i32,
        find_pos_calls: Vec<u64>,
        found_pos_at: i32,
        pop_pos: BTreeMap<u64, [f32; 3]>,
        pool: Vec<u64>,
        pool_calls: Vec<(i32, usize)>,
        refs: BTreeMap<u64, u64>,
        delete_fail: BTreeSet<u64>,
        delete_keep: BTreeSet<u64>,
        delete_calls: Vec<(u64, bool)>,
        outfits_on_flag: bool,
        wears: BTreeMap<u64, Option<(outfit::List, outfit::Refs)>>,
        wears_calls: Vec<u64>,
        outfit_applied: i32,
        outfit_failed: i32,
        reaction_calls: Vec<(u64, u8, Option<[f32; 3]>)>,
        reaction_ok: bool,
        erased: Vec<u16>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now: 1000,
                shared_skew: 0,
                seq: 0,
                items: Vec::new(),
                logs: Vec::new(),
                blobs: Vec::new(),
                msgs: Vec::new(),
                sync_on: true,
                damage_on: true,
                npc_outfit_on: true,
                react_on: true,
                max: 24,
                radius: 120.0,
                rate: 10,
                show_max: 64,
                players_only: true,
                every: 100.0,
                remotes: BTreeMap::new(),
                tame_calls: Vec::new(),
                missing: BTreeSet::new(),
                dead: BTreeSet::new(),
                coords: BTreeMap::new(),
                health: BTreeMap::new(),
                headings: BTreeMap::new(),
                invincible: Vec::new(),
                health_sets: Vec::new(),
                mission_sets: Vec::new(),
                resolved: BTreeMap::new(),
                models: BTreeMap::new(),
                bad_models: BTreeSet::new(),
                flags: BTreeMap::new(),
                weapons: BTreeMap::new(),
                react: BTreeMap::new(),
                react_fault: BTreeSet::new(),
                in_vehicle: BTreeSet::new(),
                veh_using: BTreeMap::new(),
                veh_fault: BTreeSet::new(),
                shared_veh: BTreeMap::new(),
                seats: BTreeMap::new(),
                shooting: BTreeMap::new(),
                missions: BTreeMap::new(),
                mission_fault: BTreeSet::new(),
                flinch_calls: Vec::new(),
                flinch_ok: true,
                natives_missing: BTreeSet::new(),
                hurt_calls: Vec::new(),
                hurt_fault: false,
                hurt_ignored: false,
                hit_at: BTreeMap::new(),
                pos_at: 1,
                find_pos_calls: Vec::new(),
                found_pos_at: 1,
                pop_pos: BTreeMap::new(),
                pool: Vec::new(),
                pool_calls: Vec::new(),
                refs: BTreeMap::new(),
                delete_fail: BTreeSet::new(),
                delete_keep: BTreeSet::new(),
                delete_calls: Vec::new(),
                outfits_on_flag: true,
                wears: BTreeMap::new(),
                wears_calls: Vec::new(),
                outfit_applied: 0,
                outfit_failed: 0,
                reaction_calls: Vec::new(),
                reaction_ok: true,
                erased: Vec::new(),
            }
        }

        fn add_remote(&mut self, net: u16, rm: Remote) {
            self.remotes.insert(net, rm);
        }
    }

    fn ped_remote(ped: u64) -> Remote {
        Remote {
            kind: ENTITY_PED,
            spawned: true,
            ped,
            ..Remote::default()
        }
    }

    fn player_remote(name: &str) -> Remote {
        Remote {
            kind: ENTITY_PLAYER,
            name: name.to_string(),
            ..Remote::default()
        }
    }

    fn active_sync() -> (NpcSync, Mock) {
        let mut s = NpcSync::new();
        let mut h = Mock::new();
        s.asked = true;
        s.max = 24;
        s.active = true;
        let _ = &mut h;
        (s, h)
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            (now as u32).wrapping_add(self.shared_skew)
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn next_seq(&mut self) -> u32 {
            self.seq = self.seq.wrapping_add(1);
            self.seq
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.msgs.push(msg);
        }
        fn npc_sync_on(&mut self) -> bool {
            self.sync_on
        }
        fn npc_damage_on(&mut self) -> bool {
            self.damage_on
        }
        fn npc_outfit_on(&mut self) -> bool {
            self.npc_outfit_on
        }
        fn npc_react_on(&mut self) -> bool {
            self.react_on
        }
        fn npc_max(&mut self) -> i32 {
            self.max
        }
        fn npc_radius(&mut self) -> f32 {
            self.radius
        }
        fn npc_rate(&mut self) -> i32 {
            self.rate
        }
        fn npc_show_max(&mut self) -> i32 {
            self.show_max
        }
        fn players_only(&mut self) -> bool {
            self.players_only
        }
        fn npc_every_ms(&mut self) -> f64 {
            self.every
        }
        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(k, v)| (*k, v.clone())).collect()
        }
        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes.get(&net).cloned()
        }
        fn put_remote(&mut self, net: u16, rm: Remote) {
            self.remotes.insert(net, rm);
        }
        fn erase_remote(&mut self, net: u16) {
            self.erased.push(net);
            self.remotes.remove(&net);
        }
        fn tame_npc(&mut self, id: u16, _rm: &Remote) {
            self.tame_calls.push(id);
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            entity != 0 && !self.missing.contains(&entity)
        }
        fn entity_dead(&mut self, entity: u64) -> bool {
            self.dead.contains(&entity)
        }
        fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]> {
            self.coords.get(&entity).copied()
        }
        fn entity_health(&mut self, entity: u64) -> i32 {
            self.health.get(&entity).copied().unwrap_or(0)
        }
        fn entity_heading(&mut self, entity: u64) -> f32 {
            self.headings.get(&entity).copied().unwrap_or(0.0)
        }
        fn set_invincible(&mut self, entity: u64, on: bool) {
            self.invincible.push((entity, on));
        }
        fn set_entity_health(&mut self, entity: u64, health: i32, by: u64) {
            self.health_sets.push((entity, health, by));
            self.health.insert(entity, health);
        }
        fn set_entity_as_mission_entity(&mut self, entity: u64) {
            self.mission_sets.push(entity);
        }
        fn resolve_entity(&mut self, entity: u64) -> u64 {
            self.resolved.get(&entity).copied().unwrap_or(0)
        }
        fn model_of(&mut self, entity: u64) -> u64 {
            self.models.get(&entity).copied().unwrap_or(0)
        }
        fn bad_model(&mut self, model: u64) -> bool {
            self.bad_models.contains(&model)
        }
        fn state_flags(&mut self, ped: u64) -> u8 {
            self.flags.get(&ped).copied().unwrap_or(0)
        }
        fn current_weapon(&mut self, ped: u64) -> u64 {
            self.weapons.get(&ped).copied().unwrap_or(0)
        }
        fn guarded_react_check(&mut self, ped: u64) -> Option<u8> {
            if self.react_fault.contains(&ped) {
                None
            } else {
                Some(self.react.get(&ped).copied().unwrap_or(REACT_NONE))
            }
        }
        fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.in_vehicle.contains(&ped)
        }
        fn vehicle_ped_is_using(&mut self, ped: u64) -> Option<u64> {
            if self.veh_fault.contains(&ped) {
                None
            } else {
                Some(self.veh_using.get(&ped).copied().unwrap_or(0))
            }
        }
        fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool) {
            self.shared_veh.get(&vehicle).copied().unwrap_or((0, false))
        }
        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }
        fn guarded_ped_shooting(&mut self, ped: u64) -> Option<bool> {
            match self.shooting.get(&ped) {
                Some(v) => *v,
                None => Some(false),
            }
        }
        fn guarded_mission(&mut self, entity: u64) -> Option<(bool, bool)> {
            if self.mission_fault.contains(&entity) {
                None
            } else {
                Some(self.missions.get(&entity).copied().unwrap_or((false, false)))
            }
        }
        fn guarded_flinch(&mut self, ped: u64, dir: [f32; 3], strength: f32) -> bool {
            self.flinch_calls.push((ped, dir, strength));
            self.flinch_ok
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            !self.natives_missing.contains(&hash)
        }
        fn guarded_hurt(&mut self, ped: u64, dmg: i32, by: u64, weapon: u32) -> bool {
            self.hurt_calls.push((ped, dmg, by, weapon));
            if self.hurt_fault {
                return false;
            }
            if !self.hurt_ignored {
                let h = self.health.get(&ped).copied().unwrap_or(0);
                self.health.insert(ped, (h - dmg).max(0));
            }
            true
        }
        fn npc_hit_at(&mut self, id: u16) -> Option<u64> {
            self.hit_at.get(&id).copied()
        }
        fn pos_at(&mut self) -> i32 {
            self.pos_at
        }
        fn find_pos(&mut self, me: u64) {
            self.find_pos_calls.push(me);
            self.pos_at = self.found_pos_at;
        }
        fn entity_pos(&mut self, ptr: u64) -> Option<[f32; 3]> {
            self.pop_pos.get(&ptr).copied()
        }
        fn pool_entries(&mut self, kind: i32, max: usize) -> Vec<u64> {
            self.pool_calls.push((kind, max));
            self.pool.clone()
        }
        fn ref_of(&mut self, ptr: u64) -> Option<u64> {
            self.refs.get(&ptr).copied()
        }
        fn guarded_delete(&mut self, entity: u64, vehicle: bool) -> bool {
            self.delete_calls.push((entity, vehicle));
            if self.delete_fail.contains(&entity) {
                return false;
            }
            if !self.delete_keep.contains(&entity) {
                self.missing.insert(entity);
            }
            true
        }
        fn outfits_on(&mut self) -> bool {
            self.outfits_on_flag
        }
        fn wears_refs(&mut self, ped: u64) -> Option<(outfit::List, outfit::Refs)> {
            self.wears_calls.push(ped);
            match self.wears.get(&ped) {
                Some(v) => v.clone(),
                None => None,
            }
        }
        fn outfit_refs_applied(&mut self) -> i32 {
            self.outfit_applied
        }
        fn outfit_refs_failed(&mut self) -> i32 {
            self.outfit_failed
        }
        fn apply_reaction(&mut self, ped: Ped, reaction: u8, at: Option<[f32; 3]>) -> bool {
            self.reaction_calls.push((ped, reaction, at));
            self.reaction_ok
        }
    }

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{} != {}", a, b);
    }

    fn person_logs(h: &Mock) -> Vec<String> {
        h.logs
            .iter()
            .filter(|l| l.starts_with("npcs: person "))
            .cloned()
            .collect()
    }

    fn hurt_body(npc: u16, from: u16, dmg: u16, weapon: u64) -> Vec<u8> {
        let mut b = vec![0u8; 14];
        b[0..2].copy_from_slice(&npc.to_le_bytes());
        b[2..4].copy_from_slice(&from.to_le_bytes());
        b[4..6].copy_from_slice(&dmg.to_le_bytes());
        b[6..14].copy_from_slice(&weapon.to_le_bytes());
        b
    }

    #[test]
    fn constants_helpers_hello_and_claims() {
        assert!(often(1));
        assert!(often(8));
        assert!(!often(9));
        assert!(often(16));
        assert!(often(64));
        assert!(!often(65));
        assert_eq!(K_LOCAL_BASE, 0x1000);
        assert_eq!(KIND_HELLO_NPCS, 27);
        assert_eq!(KIND_NPC_HURT, 29);

        let mut s = NpcSync::new();
        let mut h = Mock::new();
        assert!(!s.active(&mut h));
        s.asked = true;
        s.active = true;
        s.damage = true;
        h.sync_on = false;
        assert!(!s.active(&mut h));
        assert!(!s.damage(&mut h));
        h.sync_on = true;
        assert!(s.active(&mut h));
        assert!(s.damage(&mut h));
        h.damage_on = false;
        assert!(!s.damage(&mut h));
        assert!(s.active(&mut h));
        h.radius = 77.0;
        assert_eq!(s.radius(&mut h), 77.0);
        s.max = 2;
        assert!(!s.full());
        s.mine.insert(1, Mine::default());
        assert!(!s.full());
        s.mine.insert(2, Mine::default());
        assert!(s.full());
        s.by_ptr.insert(0xABC, 1);
        assert!(s.shares(0xABC));
        assert!(!s.shares(0xABD));

        let mut s = NpcSync::new();
        let mut h = Mock::new();
        h.add_remote(1, Remote { npc_reaction: REACT_FLEE, kind: ENTITY_PED, spawned: true, ped: 50, ..Remote::default() });
        h.add_remote(2, Remote { npc_reaction: REACT_COWER, kind: ENTITY_PLAYER, ..Remote::default() });
        s.mine.insert(K_LOCAL_BASE, Mine::default());
        s.by_ptr.insert(0x1111, K_LOCAL_BASE);
        s.shielded.insert(4, 999);
        s.not_ours.insert(0x2222, 999);
        s.sharers.saw(3, 10);
        s.others.push(npcowner::Sharer { id: 3, pos: [1.0, 2.0, 3.0] });
        s.yield_said.insert(3);
        s.active = true;
        s.damage = true;
        s.handover = true;
        h.sync_on = true;
        s.hello(&mut h);
        assert!(s.mine.is_empty());
        assert!(s.by_ptr.is_empty());
        assert!(s.shielded.is_empty());
        assert!(s.not_ours.is_empty());
        assert!(s.others.is_empty());
        assert!(s.yield_said.is_empty());
        assert!(s.sharers.is_empty());
        assert!(!s.active);
        assert!(!s.damage);
        assert!(!s.handover);
        assert!(s.asked);
        assert_eq!(h.blobs, vec![(KIND_HELLO_NPCS, Vec::new())]);
        assert_eq!(h.remotes[&1].npc_reaction, REACT_NONE);
        assert_eq!(h.remotes[&2].npc_reaction, REACT_NONE);
        h.sync_on = false;
        s.hello(&mut h);
        assert!(!s.asked);
        assert_eq!(h.blobs.len(), 1);

        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { net: 0, ptr: 0x10, r#ref: 100, ..Mine::default() },
        );
        assert!(s.on_entity(&mut h, 7, K_LOCAL_BASE));
        assert_eq!(s.mine[&K_LOCAL_BASE].net, 7);
        assert!(!s.on_entity(&mut h, 7, K_LOCAL_BASE - 1));
        assert!(s.on_entity(&mut h, 9, K_LOCAL_BASE + 1));
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, ITEM_GONE);
        assert_eq!(h.items[0].net, 9);
        assert!(s.on_entity(&mut h, 0, K_LOCAL_BASE + 2));
        assert_eq!(h.items.len(), 1);
    }

    #[test]
    fn on_blob_hello_npcs_and_hurt_dispatch() {
        let (mut s, mut h) = active_sync();
        h.max = 16;
        h.radius = 120.0;
        h.rate = 10;
        h.show_max = 64;
        h.players_only = true;
        h.add_remote(3, ped_remote(300));
        h.add_remote(4, player_remote("bob"));
        assert!(!s.on_blob(&mut h, 99, &[1, 2, 3]));
        assert!(s.on_blob(&mut h, KIND_HELLO_NPCS, &[]));
        assert_eq!(s.max, 16);
        assert!(s.active);
        assert!(!s.damage);
        assert!(!s.handover);
        assert_eq!(h.tame_calls, vec![3, 4]);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[0],
            "npcs: hits on people are not passed by this server: copies stay invincible"
        );
        assert_eq!(
            h.logs[1],
            "npcs: the server shares the game's own people (up to 24 a player): we share the nearest 16 on foot within 120 m, 10 times a second, and show the others' (up to 64 copies); the game makes people again (npc_density)"
        );

        h.logs.clear();
        h.tame_calls.clear();
        assert!(s.on_blob(&mut h, KIND_HELLO_NPCS, &[10, 3]));
        assert_eq!(s.max, 10);
        assert!(s.damage);
        assert!(s.handover);
        assert!(s.active);
        assert_eq!(h.tame_calls, vec![3, 4]);
        assert_eq!(
            h.logs[0],
            "npcs: hits on people go to their owner (copies can be hurt)"
        );
        assert!(h.logs[1].ends_with("; the game makes people again (npc_density)"));

        h.logs.clear();
        h.damage_on = false;
        h.players_only = false;
        assert!(s.on_blob(&mut h, KIND_HELLO_NPCS, &[200, 1]));
        assert_eq!(s.max, 16);
        assert!(s.damage);
        assert!(!s.handover);
        assert_eq!(h.logs[0], "npcs: hits on people off here (npc_damage=0)");
        assert!(h.logs[1].starts_with("npcs: the server shares the game's own people (up to 200 a player): we share the nearest 16"));
        assert!(!h.logs[1].contains("npc_density"));

        assert!(s.on_blob(&mut h, KIND_HELLO_NPCS, &[0]));
        assert_eq!(s.max, 0);
        assert!(!s.active);
        assert!(!s.damage);

        let (mut s, mut h) = active_sync();
        assert!(s.on_blob(&mut h, KIND_NPC_HURT, &[0u8; 3]));
        assert_eq!(s.hurts, 0);
        assert!(s.on_blob(&mut h, KIND_NPC_HURT, &hurt_body(5, 6, 7, 8)));
        assert_eq!(s.hurts, 1);
        assert_eq!(s.hurts_lost, 1);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(
            h.logs[0],
            "npcs: person 5 hurt by player 6 (7 damage): not ours now, or dead (1 so far)"
        );
    }

    #[test]
    fn on_react_node_sets_reaction_and_applies_it() {
        let (mut s, mut h) = active_sync();
        h.add_remote(5, ped_remote(500));
        h.coords.insert(500, [10.0, 20.0, 30.0]);
        s.on_react_node(&mut h, 5, &[0, 0, 0, 0, 0, 0, 0]);
        assert!(h.reaction_calls.is_empty());
        s.on_react_node(&mut h, 5, &[6, 0, 0, 0, 0, 0, 0]);
        s.on_react_node(&mut h, 5, &[1, 0, 0, 0, 0, 0]);
        s.on_react_node(&mut h, 9, &[1, 0, 0, 0, 0, 0, 0]);
        h.add_remote(6, player_remote("p"));
        s.on_react_node(&mut h, 6, &[1, 0, 0, 0, 0, 0, 0]);
        h.add_remote(
            7,
            Remote { kind: ENTITY_PED, spawned: true, ped: 700, left: true, ..Remote::default() },
        );
        s.on_react_node(&mut h, 7, &[1, 0, 0, 0, 0, 0, 0]);
        h.add_remote(
            8,
            Remote { kind: ENTITY_PED, spawned: false, ped: 800, ..Remote::default() },
        );
        s.on_react_node(&mut h, 8, &[REACT_FLEE, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.remotes[&8].npc_reaction, REACT_FLEE);
        assert!(h.reaction_calls.is_empty());
        assert_eq!(h.remotes[&5].npc_reaction, REACT_NONE);
        assert_eq!(h.remotes[&6].npc_reaction, REACT_NONE);
        assert_eq!(h.remotes[&7].npc_reaction, REACT_NONE);

        s.on_react_node(&mut h, 5, &[REACT_FLEE, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.remotes[&5].npc_reaction, REACT_FLEE);
        assert_eq!(
            h.reaction_calls,
            vec![(500, REACT_FLEE, Some([10.0, 20.0, 30.0]))]
        );
        assert_eq!(s.react_applied, 1);
        s.on_react_node(&mut h, 5, &[REACT_FLEE, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.reaction_calls.len(), 1);
        assert_eq!(s.react_applied, 1);

        s.on_react_node(&mut h, 5, &[REACT_COWER, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.remotes[&5].npc_reaction, REACT_COWER);
        assert_eq!(h.reaction_calls[1], (500, REACT_COWER, None));
        assert_eq!(s.react_applied, 2);

        h.reaction_ok = false;
        s.on_react_node(&mut h, 5, &[REACT_HANDS_UP, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.remotes[&5].npc_reaction, REACT_HANDS_UP);
        assert_eq!(h.reaction_calls[2], (500, REACT_HANDS_UP, None));
        assert_eq!(s.react_applied, 2);
        h.reaction_ok = true;
        s.on_react_node(&mut h, 5, &[REACT_KNOCKDOWN, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.reaction_calls[3], (500, REACT_KNOCKDOWN, None));
        assert_eq!(s.react_applied, 3);

        let ghost = Remote {
            kind: ENTITY_PED,
            spawned: true,
            ped: 999,
            npc_reaction: REACT_FLEE,
            ..Remote::default()
        };
        s.apply_react(&mut h, &ghost);
        assert_eq!(h.reaction_calls.len(), 4);
        let offline = Remote {
            kind: ENTITY_PED,
            spawned: true,
            ped: 998,
            npc_reaction: REACT_COWER,
            ..Remote::default()
        };
        h.missing.insert(998);
        s.apply_react(&mut h, &offline);
        assert_eq!(h.reaction_calls.len(), 4);
        let mut zero = ped_remote(500);
        zero.npc_reaction = REACT_NONE;
        s.apply_react(&mut h, &zero);
        zero.npc_reaction = REACT_FLEE;
        zero.left = true;
        s.apply_react(&mut h, &zero);
        zero.left = false;
        zero.spawned = false;
        s.apply_react(&mut h, &zero);
        assert_eq!(h.reaction_calls.len(), 4);
    }

    #[test]
    fn react_gates_direction_strength_flinch_and_log_rate() {
        let (mut s, mut h) = active_sync();
        h.coords.insert(100, [5.0, 5.0, 0.0]);
        h.headings.insert(100, 0.0);
        s.react(&mut h, 100, None, 20);
        assert_eq!(h.flinch_calls.len(), 1);
        let (p, dir, strength) = h.flinch_calls[0];
        assert_eq!(p, 100);
        approx(dir[0], 0.0);
        approx(dir[1], -1.0);
        approx(dir[2], 0.0);
        approx(strength, 0.5);
        assert_eq!(s.reacted, 1);
        assert_eq!(
            h.logs,
            vec!["npcs: a person hurt in another game flinches here (1 so far)"]
        );

        h.headings.insert(100, 90.0);
        s.react(&mut h, 100, Some([1.0, 9.0, 7.0]), 100);
        let (_, dir, strength) = h.flinch_calls[1];
        approx(dir[0], 4.0 / 32.0f32.sqrt());
        approx(dir[1], -4.0 / 32.0f32.sqrt());
        approx(dir[2], 0.0);
        approx(strength, 1.0);

        s.react(&mut h, 100, None, 0);
        let (_, dir, strength) = h.flinch_calls[2];
        approx(dir[0], 1.0);
        approx(dir[1], 0.0);
        approx(strength, 0.3);

        s.react(&mut h, 100, Some([5.0, 5.0, 9.0]), 500);
        let (_, dir, strength) = h.flinch_calls[3];
        approx(dir[0], 0.0);
        approx(dir[1], 0.0);
        approx(strength, 1.0);

        h.react_on = false;
        s.react(&mut h, 100, None, 10);
        h.react_on = true;
        s.react(&mut h, 0, None, 10);
        s.react(&mut h, 777, None, 10);
        h.dead.insert(100);
        s.react(&mut h, 100, None, 10);
        h.dead.remove(&100);
        assert_eq!(h.flinch_calls.len(), 4);

        let (mut s, mut h) = active_sync();
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.natives_missing.insert(K_FLINCH);
        s.react(&mut h, 100, None, 10);
        assert!(h.flinch_calls.is_empty());
        assert_eq!(s.react_broken, 1);
        assert_eq!(
            h.logs,
            vec!["npcs: _TOGGLE_PLAYER_PED_FLINCH is not in this game: hits on people are not shown where they did not happen"]
        );
        h.natives_missing.remove(&K_FLINCH);
        s.react(&mut h, 100, None, 10);
        assert!(h.flinch_calls.is_empty());
        assert_eq!(s.reacted, 0);

        let (mut s, mut h) = active_sync();
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.flinch_ok = false;
        s.react(&mut h, 100, None, 10);
        assert_eq!(s.react_broken, 2);
        assert_eq!(h.flinch_calls.len(), 1);
        assert_eq!(
            h.logs,
            vec!["npcs: _TOGGLE_PLAYER_PED_FLINCH faulted (guarded): hits on people are no longer shown where they did not happen"]
        );
        h.flinch_ok = true;
        s.react(&mut h, 100, None, 10);
        assert_eq!(h.flinch_calls.len(), 1);
        assert_eq!(s.reacted, 0);

        let (mut s, mut h) = active_sync();
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        for _ in 0..20 {
            s.react(&mut h, 100, None, 0);
        }
        assert_eq!(s.reacted, 20);
        assert_eq!(h.flinch_calls.len(), 20);
        assert_eq!(h.logs.len(), 9);
        assert!(h.logs[7].ends_with("(8 so far)"));
        assert!(h.logs[8].ends_with("(16 so far)"));
    }

    #[test]
    fn copies_react_tracks_health_drops_and_rate_limits() {
        let (mut s, mut h) = active_sync();
        h.now = 1000;
        let mut r10 = ped_remote(100);
        r10.have_health = true;
        r10.health = 100;
        h.add_remote(10, r10);
        let mut r20 = ped_remote(200);
        r20.have_health = true;
        r20.health = 50;
        h.add_remote(20, r20);
        h.add_remote(30, player_remote("p"));
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.headings.insert(100, 0.0);
        s.copy_health.insert(30, 5);
        s.copy_health.insert(99, 7);
        s.copy_health.insert(20, 55);
        s.copies_react(&mut h, 1000);
        assert!(!s.copy_health.contains_key(&30));
        assert!(!s.copy_health.contains_key(&99));
        assert_eq!(s.copy_health[&10], 100);
        assert_eq!(s.copy_health[&20], 50);
        assert!(h.flinch_calls.is_empty());

        let h_now = 2000;
        h.now = h_now;
        let mut c = NpcSync::new();
        c.copy_health = s.copy_health.clone();
        {
            let r = h.remotes.get_mut(&10).unwrap();
            r.health = 80;
        }
        c.copies_react(&mut h, 2000);
        assert_eq!(c.copy_health[&10], 80);
        assert_eq!(h.flinch_calls.len(), 1);
        assert_eq!(h.flinch_calls[0].0, 100);
        let (_, dir, strength) = h.flinch_calls[0];
        approx(dir[1], -1.0);
        approx(strength, 0.5);

        h.hit_at.insert(10, 3000);
        {
            let r = h.remotes.get_mut(&10).unwrap();
            r.health = 60;
        }
        c.copies_react(&mut h, 4499);
        assert_eq!(c.copy_health[&10], 60);
        assert_eq!(h.flinch_calls.len(), 1);
        {
            let r = h.remotes.get_mut(&10).unwrap();
            r.health = 50;
        }
        c.copies_react(&mut h, 4500);
        assert_eq!(c.copy_health[&10], 50);
        assert_eq!(h.flinch_calls.len(), 2);

        {
            let r = h.remotes.get_mut(&10).unwrap();
            r.health = 70;
        }
        c.copies_react(&mut h, 5000);
        assert_eq!(c.copy_health[&10], 70);
        assert_eq!(h.flinch_calls.len(), 2);
        {
            let r = h.remotes.get_mut(&10).unwrap();
            r.health = 10;
            r.dead = true;
        }
        c.copies_react(&mut h, 6000);
        assert_eq!(c.copy_health[&10], 10);
        assert_eq!(h.flinch_calls.len(), 2);
        {
            let r = h.remotes.get_mut(&10).unwrap();
            r.dead = false;
            r.spawned = false;
            r.health = 5;
        }
        c.copies_react(&mut h, 7000);
        assert_eq!(c.copy_health[&10], 5);
        assert_eq!(h.flinch_calls.len(), 2);
        {
            let r = h.remotes.get_mut(&20).unwrap();
            r.have_health = false;
            r.health = 1;
        }
        c.copies_react(&mut h, 8000);
        assert_eq!(c.copy_health[&20], 50);
        assert_eq!(h.flinch_calls.len(), 2);
    }

    #[test]
    fn on_hurt_applies_damage_falls_back_and_reports() {
        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x100, net: 10, ..Mine::default() },
        );
        let mut alice = player_remote("alice");
        alice.spawned = true;
        alice.ped = 700;
        h.add_remote(7, alice);
        h.coords.insert(500, [5.0, 0.0, 0.0]);
        h.coords.insert(700, [0.0, 0.0, 0.0]);
        h.headings.insert(500, 0.0);
        h.health.insert(500, 100);

        s.on_hurt(&mut h, &hurt_body(10, 7, 25, 0x1122_3344_5566_7788));
        assert_eq!(s.hurts, 1);
        assert_eq!(s.hurts_lost, 0);
        assert_eq!(h.hurt_calls, vec![(500, 25, 700, 0x5566_7788)]);
        assert_eq!(h.health[&500], 75);
        assert!(h.health_sets.is_empty());
        assert_eq!(s.hurts_set, 0);
        assert_eq!(h.flinch_calls.len(), 1);
        let (fp, dir, strength) = h.flinch_calls[0];
        assert_eq!(fp, 500);
        approx(dir[0], 1.0);
        approx(dir[1], 0.0);
        approx(strength, 0.55);
        let hurt_logs = person_logs(&h);
        assert_eq!(
            hurt_logs[0],
            "npcs: person 10 hurt by player 7 (alice): 25 damage, weapon 0x1122334455667788, health 100 -> 75 (1 so far)"
        );
        assert_eq!(
            h.logs[0],
            "npcs: a person hurt in another game flinches here (1 so far)"
        );

        s.on_hurt(&mut h, &hurt_body(10, 8, 5, 0));
        assert_eq!(h.hurt_calls[1], (500, 5, 0, combatsync::K_NO_WEAPON));
        assert_eq!(h.health[&500], 70);
        let (_, dir, strength) = h.flinch_calls[1];
        approx(dir[0], 0.0);
        approx(dir[1], -1.0);
        approx(strength, 0.35);
        assert_eq!(
            person_logs(&h)[1],
            "npcs: person 10 hurt by player 8 (?): 5 damage, weapon 0x0, health 75 -> 70 (2 so far)"
        );

        h.hurt_ignored = true;
        s.on_hurt(&mut h, &hurt_body(10, 8, 30, 0));
        assert_eq!(h.health_sets, vec![(500, 40, 0)]);
        assert_eq!(s.hurts_set, 1);
        assert_eq!(h.health[&500], 40);
        assert_eq!(
            person_logs(&h)[2],
            "npcs: person 10 hurt by player 8 (?): 30 damage, weapon 0x0, health 70 -> 40 (set: the game did not take it) (3 so far)"
        );

        s.on_hurt(&mut h, &hurt_body(10, 8, 100, 0));
        assert_eq!(h.health_sets[1], (500, 0, 0));
        assert_eq!(s.hurts_set, 2);
        assert_eq!(h.health[&500], 0);
        assert_eq!(h.flinch_calls.len(), 3);
        assert_eq!(
            person_logs(&h)[3],
            "npcs: person 10 hurt by player 8 (?): 100 damage, weapon 0x0, health 40 -> 0 (set: the game did not take it) (4 so far)"
        );

        h.hurt_ignored = false;
        h.hurt_fault = true;
        h.health.insert(500, 50);
        s.on_hurt(&mut h, &hurt_body(10, 8, 20, 0));
        assert_eq!(h.health_sets[2], (500, 30, 0));
        assert_eq!(s.hurts_set, 3);

        h.hurt_fault = false;
        s.mine.get_mut(&K_LOCAL_BASE).unwrap().r#ref = 501;
        h.health.insert(501, 100);
        h.coords.insert(501, [5.0, 0.0, 0.0]);
        h.headings.insert(501, 0.0);
        h.invincible.clear();
        s.shielded.insert(10, 9999);
        s.on_hurt(&mut h, &hurt_body(10, 7, 10, 0));
        assert_eq!(h.invincible, vec![(501, false), (501, true)]);
        assert_eq!(h.health[&501], 90);
        h.invincible.clear();
        s.on_hurt(&mut h, &hurt_body(10, 7, 500, 0));
        assert_eq!(h.health[&501], 0);
        assert_eq!(h.invincible, vec![(501, false)]);
        assert!(s.shielded.contains_key(&10));

        let (mut s, mut h) = active_sync();
        for _ in 0..10 {
            s.on_hurt(&mut h, &hurt_body(1, 2, 3, 4));
        }
        assert_eq!(s.hurts, 10);
        assert_eq!(s.hurts_lost, 10);
        assert_eq!(h.logs.len(), 8);
        assert_eq!(
            h.logs[0],
            "npcs: person 1 hurt by player 2 (3 damage): not ours now, or dead (1 so far)"
        );
        assert!(h.logs[7].ends_with("(8 so far)"));

        s.hurts_lost = 0;
        s.hurts = 0;
        h.logs.clear();
        s.mine.insert(
            K_LOCAL_BASE + 1,
            Mine { r#ref: 600, ptr: 0x200, net: 11, ..Mine::default() },
        );
        h.dead.insert(600);
        s.on_hurt(&mut h, &hurt_body(11, 2, 3, 4));
        assert_eq!(s.hurts_lost, 1);
        assert_eq!(h.logs.len(), 1);
        h.dead.remove(&600);
        h.missing.insert(600);
        s.on_hurt(&mut h, &hurt_body(11, 2, 3, 4));
        assert_eq!(s.hurts_lost, 2);
    }

    #[test]
    fn shield_and_unshield_person_lookup_and_rate_limit() {
        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x100, net: 20, ..Mine::default() },
        );
        h.add_remote(21, ped_remote(600));
        h.add_remote(30, ped_remote(700));
        s.shield(&mut h, 20, 5000);
        assert_eq!(h.invincible, vec![(500, true)]);
        assert_eq!(s.shields, 1);
        assert_eq!(s.shielded[&20], 5000);
        assert_eq!(
            h.logs[0],
            "npcs: person 20 is fought by another player's copy here: shielded from its blows (theirs come through the server; 1 so far)"
        );
        s.shield(&mut h, 20, 6000);
        assert_eq!(h.invincible.len(), 1);
        assert_eq!(s.shields, 1);
        assert_eq!(s.shielded[&20], 6000);
        s.shield(&mut h, 21, 7000);
        assert_eq!(h.invincible, vec![(500, true), (600, true)]);
        assert_eq!(s.shields, 2);
        assert_eq!(h.logs.len(), 2);
        s.shield(&mut h, 23, 8000);
        assert_eq!(s.shields, 2);
        assert!(!s.shielded.contains_key(&23));

        for id in 30..47u16 {
            h.add_remote(id, ped_remote(700 + u64::from(id)));
        }
        for id in 30..47u16 {
            s.shield(&mut h, id, 9000);
        }
        assert_eq!(s.shields, 19);
        assert_eq!(h.logs.len(), 2 + 6 + 1);
        assert_eq!(
            h.logs.last().unwrap(),
            "npcs: person 43 is fought by another player's copy here: shielded from its blows (theirs come through the server; 16 so far)"
        );
        assert_eq!(h.logs[2], "npcs: person 30 is fought by another player's copy here: shielded from its blows (theirs come through the server; 3 so far)");
        assert!(h.logs[7].ends_with("; 8 so far)"));
        assert!(h.logs[8].ends_with("; 16 so far)"));

        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x100, net: 5, ..Mine::default() },
        );
        h.add_remote(6, ped_remote(600));
        let mut dead_rm = ped_remote(700);
        dead_rm.spawned = true;
        h.add_remote(7, dead_rm);
        h.dead.insert(700);
        h.add_remote(8, ped_remote(800));
        h.missing.insert(800);
        s.shielded.insert(5, 1000);
        s.shielded.insert(6, 1000);
        s.shielded.insert(7, 1000);
        s.shielded.insert(8, 500);
        s.unshield(&mut h, 499, false);
        assert_eq!(s.shielded.len(), 4);
        assert!(h.invincible.is_empty());
        s.unshield(&mut h, 500, false);
        assert!(!s.shielded.contains_key(&8));
        assert!(h.invincible.is_empty());
        s.unshield(&mut h, 1000, false);
        assert!(s.shielded.is_empty());
        assert_eq!(h.invincible, vec![(500, false), (600, false)]);
        s.shielded.insert(5, 9999);
        s.shielded.insert(6, 9999);
        h.invincible.clear();
        s.unshield(&mut h, 1, true);
        assert!(s.shielded.is_empty());
        assert_eq!(h.invincible, vec![(500, false), (600, false)]);

        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x100, net: 5, ..Mine::default() },
        );
        h.add_remote(6, ped_remote(600));
        let mut player = player_remote("p");
        player.spawned = true;
        player.ped = 650;
        h.add_remote(9, player);
        assert_eq!(s.net_of(&mut h, 500), 5);
        assert_eq!(s.net_of(&mut h, 501), 0);
        assert_eq!(s.net_of(&mut h, 0), 0);
        assert_eq!(s.ref_of(&mut h, 5), 500);
        assert_eq!(s.ref_of(&mut h, 0), 0);
        h.missing.insert(500);
        assert_eq!(s.ref_of(&mut h, 5), 0);
        assert_eq!(s.person_of(&mut h, 5), 0);
        assert_eq!(s.person_of(&mut h, 6), 600);
        assert_eq!(s.person_of(&mut h, 9), 0);
        h.missing.insert(600);
        assert_eq!(s.person_of(&mut h, 6), 0);
    }

    #[test]
    fn scan_claims_nearest_and_skips_unavailable_people() {
        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.radius = 120.0;
        h.pos_at = 1;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.resolved.insert(50, 0x100);
        h.add_remote(9, ped_remote(60));
        h.resolved.insert(60, 0x101);
        s.by_ptr.insert(0x102, 0x900);
        s.not_ours.insert(0x103, 2000);
        h.pool = vec![
            0x100, 0x101, 0x102, 0x103, 0x11, 0x10, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
            0x18,
        ];
        h.pop_pos.insert(0x11, [5.0, 0.0, 0.0]);
        h.pop_pos.insert(0x10, [10.0, 0.0, 0.0]);
        h.pop_pos.insert(0x12, [200.0, 0.0, 0.0]);
        for ptr in [0x13u64, 0x14, 0x15, 0x16, 0x18] {
            h.pop_pos.insert(ptr, [10.0, 0.0, 0.0]);
            let r = ptr + 0x1000;
            h.refs.insert(ptr, r);
            h.models.insert(r, ptr % 100);
        }
        h.refs.insert(0x11, 0x2011);
        h.refs.insert(0x10, 0x2010);
        h.resolved.insert(0x2011, 0x11);
        h.resolved.insert(0x2010, 0x10);
        h.models.insert(0x2011, 11);
        h.models.insert(0x2010, 10);
        h.missions.insert(0x1013, (true, false));
        h.missions.insert(0x1014, (false, true));
        h.dead.insert(0x1015);
        h.in_vehicle.insert(0x1016);
        h.resolved.insert(0x1016, 0x16);
        h.mission_fault.insert(0x1018);

        s.scan(&mut h, 50, 1000);
        assert_eq!(h.pool_calls, vec![(3, 8192)]);
        assert_eq!(h.find_pos_calls, Vec::<u64>::new());
        assert_eq!(s.my_pos, [0.0, 0.0, 0.0]);
        assert_eq!(s.claimed, 2);
        assert_eq!(s.mine.len(), 2);
        assert_eq!(s.next_local, 2);
        let m1 = &s.mine[&K_LOCAL_BASE];
        assert_eq!(m1.ptr, 0x11);
        assert_eq!(m1.r#ref, 0x2011);
        assert_eq!(m1.model, 11);
        assert_eq!(m1.claimed_at, 1000);
        let m2 = &s.mine[&(K_LOCAL_BASE + 1)];
        assert_eq!(m2.ptr, 0x10);
        assert_eq!(m2.r#ref, 0x2010);
        assert_eq!(m2.model, 10);
        assert_eq!(s.by_ptr[&0x11], K_LOCAL_BASE);
        assert_eq!(s.by_ptr[&0x10], K_LOCAL_BASE + 1);
        assert_eq!(h.items.len(), 2);
        for (i, (local, ptr)) in [(K_LOCAL_BASE, 0x11u64), (K_LOCAL_BASE + 1, 0x10u64)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(h.items[i].kind, ITEM_CLAIM);
            assert_eq!(h.items[i].local, local);
            assert_eq!(h.items[i].entity_kind, ENTITY_PED);
            assert_eq!(h.items[i].net, 0);
            assert_eq!(s.mine[&local].ptr, ptr);
        }
        for ptr in [0x13u64, 0x14, 0x15, 0x16, 0x18] {
            assert_eq!(s.not_ours.get(&ptr), Some(&6000), "ptr {:x}", ptr);
        }
        assert!(!s.not_ours.contains_key(&0x12));
        assert!(!s.not_ours.contains_key(&0x17));
        assert!(!s.not_ours.contains_key(&0x102));
        assert!(s.not_ours.contains_key(&0x103));

        h.in_vehicle.remove(&0x1016);
        s.scan(&mut h, 50, 6000);
        assert!(s.mine.len() == 3);
        assert_eq!(s.by_ptr[&0x16], K_LOCAL_BASE + 2);
        assert_eq!(s.not_ours[&0x13], 11000);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 2)].model, 22);

        s.max = 3;
        s.scan(&mut h, 50, 7000);
        assert_eq!(s.mine.len(), 3);
        assert_eq!(s.claimed, 3);

        let (mut s, mut h) = active_sync();
        h.radius = 120.0;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pos_at = -1;
        h.found_pos_at = 1;
        h.pool = vec![0x30];
        h.pop_pos.insert(0x30, [1.0, 0.0, 0.0]);
        h.refs.insert(0x30, 0x4030);
        h.models.insert(0x4030, 30);
        s.scan(&mut h, 50, 1000);
        assert_eq!(h.find_pos_calls, vec![50]);
        assert_eq!(h.pos_at, 1);
        assert_eq!(s.mine.len(), 1);

        let (mut s, mut h) = active_sync();
        h.pos_at = -1;
        h.found_pos_at = -2;
        h.pool = vec![0x30];
        s.scan(&mut h, 50, 1000);
        assert_eq!(h.find_pos_calls, vec![50]);
        assert!(h.pool_calls.is_empty());
        assert!(s.mine.is_empty());

        let (mut s, mut h) = active_sync();
        h.pos_at = -2;
        h.pool = vec![0x30];
        s.scan(&mut h, 50, 1000);
        assert!(h.find_pos_calls.is_empty());
        assert!(h.pool_calls.is_empty());

        let (mut s, mut h) = active_sync();
        s.max = 1;
        h.radius = 120.0;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pool = vec![0x41, 0x40];
        h.pop_pos.insert(0x41, [50.0, 0.0, 0.0]);
        h.pop_pos.insert(0x40, [10.0, 0.0, 0.0]);
        h.refs.insert(0x41, 0x5041);
        h.refs.insert(0x40, 0x5040);
        h.models.insert(0x5041, 41);
        h.models.insert(0x5040, 40);
        s.scan(&mut h, 50, 1000);
        assert_eq!(s.mine.len(), 1);
        assert_eq!(s.by_ptr[&0x40], K_LOCAL_BASE);
        assert_eq!(s.claimed, 1);
    }

    #[test]
    fn scan_drops_gone_far_unshared_unanswered_and_shielded() {
        let (mut s, mut h) = active_sync();
        s.handover = false;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.resolved.insert(500, 0x10);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pop_pos.insert(0x10, [10.0, 0.0, 0.0]);
        h.pool = vec![0x10];
        s.scan(&mut h, 50, 1000);
        assert_eq!(s.mine.len(), 1);
        assert_eq!(s.dropped, 0);
        assert!(h.items.is_empty());

        h.pop_pos.insert(0x10, [141.0, 0.0, 0.0]);
        s.scan(&mut h, 50, 1000);
        assert!(s.mine.is_empty());
        assert!(s.by_ptr.is_empty());
        assert_eq!(s.dropped, 1);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, ITEM_GONE);
        assert_eq!(h.items[0].net, 5);
        assert!(h.blobs.is_empty());
        assert_eq!(s.handovers_out, 0);

        let (mut s, mut h) = active_sync();
        s.handover = true;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.resolved.insert(500, 0x10);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pop_pos.insert(0x10, [141.0, 0.0, 0.0]);
        h.pool = vec![0x10];
        s.shielded.insert(5, 9999);
        s.scan(&mut h, 50, 1000);
        assert!(s.mine.is_empty());
        assert!(s.shielded.is_empty());
        assert_eq!(s.dropped, 1);
        assert_eq!(s.handovers_out, 1);
        assert_eq!(h.blobs, vec![(KIND_NPC_RELEASE, 5u16.to_le_bytes().to_vec())]);
        assert!(h.items.is_empty());
        assert_eq!(h.invincible, vec![(500, false)]);

        let (mut s, mut h) = active_sync();
        s.handover = true;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.resolved.insert(500, 0x11);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pool = vec![];
        s.scan(&mut h, 50, 1000);
        assert!(s.mine.is_empty());
        assert!(h.blobs.is_empty());
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, ITEM_GONE);
        assert_eq!(h.items[0].net, 5);

        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.resolved.insert(500, 0x10);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pop_pos.insert(0x10, [10.0, 0.0, 0.0]);
        h.pool = vec![0x10];
        h.in_vehicle.insert(500);
        s.scan(&mut h, 50, 1000);
        assert!(s.mine.is_empty());
        assert_eq!(s.dropped, 1);
        assert_eq!(h.items[0].kind, ITEM_GONE);

        let (mut s, mut h) = active_sync();
        s.handover = true;
        for i in 0..4u16 {
            let local = K_LOCAL_BASE + i;
            s.mine.insert(
                local,
                Mine { r#ref: 500 + u64::from(i), ptr: 0x10 + u64::from(i), net: 0, claimed_at: 0, ..Mine::default() },
            );
            s.by_ptr.insert(0x10 + u64::from(i), local);
            h.resolved.insert(500 + u64::from(i), 0x10 + u64::from(i));
        }
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        for i in 0..4u64 {
            h.pop_pos.insert(0x10 + i, [10.0, 0.0, 0.0]);
        }
        h.pool = vec![];
        s.scan(&mut h, 50, 10000);
        assert_eq!(s.mine.len(), 4);
        assert_eq!(s.unanswered, 0);
        s.scan(&mut h, 50, 10001);
        assert!(s.mine.is_empty());
        assert_eq!(s.unanswered, 4);
        assert_eq!(h.logs.len(), 3);
        assert!(h.logs.iter().all(|l| l == "npcs: a person's CLAIM got no answer in 10 s: dropped"));
        assert_eq!(s.dropped, 4);
        assert!(h.blobs.is_empty());
        assert!(h.items.is_empty());

        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.resolved.insert(500, 0x99);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        s.shielded.insert(5, 9999);
        h.pool = vec![];
        s.scan(&mut h, 50, 1000);
        assert!(s.mine.is_empty());
        assert!(s.shielded.is_empty());
        assert_eq!(h.invincible, vec![(500, false)]);
        h.invincible.clear();
        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        s.shielded.insert(5, 9999);
        h.missing.insert(500);
        h.pool = vec![];
        s.scan(&mut h, 50, 1000);
        assert!(s.mine.is_empty());
        assert!(s.shielded.is_empty());
        assert!(h.invincible.is_empty());
    }

    #[test]
    fn scan_sharers_yields_and_lower_id_handover() {
        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.radius = 120.0;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pop_pos.insert(0x10, [10.0, 0.0, 0.0]);
        h.resolved.insert(500, 0x10);
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 5, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        let mut owner_ped = ped_remote(700);
        owner_ped.owner = 3;
        h.add_remote(70, owner_ped);
        let mut sharp = player_remote("three");
        sharp.has_samples = true;
        sharp.last_pos = [10.0, 0.0, 0.0];
        h.add_remote(3, sharp);
        h.add_remote(
            8,
            player_remote("stale"),
        );
        h.remotes.get_mut(&8).unwrap().has_samples = true;
        h.remotes.get_mut(&8).unwrap().stale = true;
        h.add_remote(
            K_MIRROR_ID,
            Remote { has_samples: true, ..player_remote("mirror") },
        );
        let mut zero_owner = ped_remote(701);
        zero_owner.owner = 0;
        h.add_remote(71, zero_owner);
        let mut left_owner = ped_remote(702);
        left_owner.owner = 6;
        left_owner.left = true;
        h.add_remote(72, left_owner);
        s.scan(&mut h, 50, 1000);
        assert_eq!(s.others.len(), 1);
        assert_eq!(s.others[0].id, 3);
        assert_eq!(s.others[0].pos, [10.0, 0.0, 0.0]);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(
            h.logs[0],
            "npcs: player 3 shares people too and has the lower id: where its area meets ours, its game makes the people and ours are removed"
        );
        assert_eq!(s.yielded_out, 1);
        assert_eq!(s.yielded_deleted, 0);
        assert_eq!(s.yield_failed, 0);
        assert!(s.mine.is_empty());
        assert_eq!(h.delete_calls, vec![(500, false)]);
        assert!(h.items.iter().any(|i| i.kind == ITEM_GONE && i.net == 5));
        assert!(!s.not_ours.contains_key(&0x10));

        s.scan(&mut h, 50, 1001);
        assert_eq!(h.logs.len(), 1);

        h.remotes.remove(&70);
        s.scan(&mut h, 50, 11002);
        assert!(s.others.is_empty());

        let (mut s, mut h) = active_sync();
        h.id = 2;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.radius = 120.0;
        let mut owner_ped = ped_remote(700);
        owner_ped.owner = 3;
        h.add_remote(70, owner_ped);
        let mut sharp = player_remote("three");
        sharp.has_samples = true;
        sharp.last_pos = [20.0, 0.0, 0.0];
        h.add_remote(3, sharp);
        let mut other = player_remote("six");
        other.has_samples = true;
        other.last_pos = [30.0, 0.0, 0.0];
        h.add_remote(6, other);
        let mut owner6 = ped_remote(702);
        owner6.owner = 6;
        h.add_remote(76, owner6);
        s.scan(&mut h, 50, 1000);
        assert!(h.logs.is_empty());
        assert_eq!(s.others.len(), 2);
        assert_eq!(s.others[0].id, 3);
        assert_eq!(s.others[1].id, 6);
        assert_eq!(s.others[1].pos, [30.0, 0.0, 0.0]);

        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.radius = 120.0;
        s.my_pos = [0.0, 0.0, 0.0];
        let mut owner_ped = ped_remote(700);
        owner_ped.owner = 3;
        h.add_remote(70, owner_ped);
        let mut sharp = player_remote("three");
        sharp.has_samples = true;
        sharp.last_pos = [10.0, 0.0, 0.0];
        h.add_remote(3, sharp);
        h.pool = (0x200..0x211).map(|p| p as u64).collect();
        for ptr in h.pool.clone() {
            h.pop_pos.insert(ptr, [10.0, 0.0, 0.0]);
            let r = ptr + 0x1000;
            h.refs.insert(ptr, r);
            h.models.insert(r, 1);
            h.delete_fail.insert(r);
        }
        s.scan(&mut h, 50, 1000);
        assert_eq!(s.yielded_deleted, 0);
        assert_eq!(s.yield_failed, 16);
        assert_eq!(h.delete_calls.len(), 16);
        assert_eq!(s.not_ours.get(&0x200), Some(&6000));
        assert_eq!(s.not_ours.len(), 16);
        assert!(s.mine.is_empty());

        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.radius = 120.0;
        let mut owner_ped = ped_remote(700);
        owner_ped.owner = 3;
        h.add_remote(70, owner_ped);
        let mut sharp = player_remote("three");
        sharp.has_samples = true;
        sharp.last_pos = [10.0, 0.0, 0.0];
        h.add_remote(3, sharp);
        s.my_pos = [0.0, 0.0, 0.0];
        s.others.push(npcowner::Sharer { id: 3, pos: [10.0, 0.0, 0.0] });
        assert!(s.yields_at(&mut h, 10.0, 0.0, 0.0));
        assert!(!s.yields_at(&mut h, 300.0, 0.0, 0.0));
        s.active = false;
        assert!(!s.yields_at(&mut h, 10.0, 0.0, 0.0));
    }

    #[test]
    fn adopt_ambient_keeps_new_may_make_and_hold_dead() {
        let (mut s, mut h) = active_sync();
        h.pos_at = 1;
        let rm = Remote {
            kind: ENTITY_PED,
            model: 0x77,
            has_samples: true,
            last_pos: [0.0, 0.0, 0.0],
            ..Remote::default()
        };
        assert_eq!(s.adopt_ambient(&mut h, &rm), None);
        h.pos_at = -1;
        assert_eq!(s.adopt_ambient(&mut h, &rm), None);
        h.pos_at = 1;
        let mut bad = rm.clone();
        bad.kind = ENTITY_PLAYER;
        assert_eq!(s.adopt_ambient(&mut h, &bad), None);
        bad = rm.clone();
        bad.model = 0;
        assert_eq!(s.adopt_ambient(&mut h, &bad), None);
        bad = rm.clone();
        bad.has_samples = false;
        assert_eq!(s.adopt_ambient(&mut h, &bad), None);
        assert_eq!(h.pool_calls.len(), 1);
        h.pool_calls.clear();

        s.by_ptr.insert(0x50, 0x900);
        h.pool = vec![0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59];
        h.pop_pos.insert(0x51, [2.6, 0.0, 0.0]);
        h.pop_pos.insert(0x52, [2.5, 0.0, 0.0]);
        h.refs.insert(0x52, 0x2052);
        h.missing.insert(0x2052);
        h.pop_pos.insert(0x53, [0.0, 0.0, 0.0]);
        h.refs.insert(0x53, 0x2053);
        h.models.insert(0x2053, 0x88);
        h.pop_pos.insert(0x54, [0.0, 0.0, 0.0]);
        h.refs.insert(0x54, 0x2054);
        h.models.insert(0x2054, 0x77);
        h.mission_fault.insert(0x2054);
        h.pop_pos.insert(0x55, [0.0, 0.0, 0.0]);
        h.refs.insert(0x55, 0x2055);
        h.models.insert(0x2055, 0x77);
        h.missions.insert(0x2055, (true, false));
        h.pop_pos.insert(0x56, [0.0, 0.0, 0.0]);
        h.refs.insert(0x56, 0x2056);
        h.models.insert(0x2056, 0x77);
        h.missions.insert(0x2056, (false, true));
        h.pop_pos.insert(0x57, [0.0, 0.0, 0.0]);
        h.refs.insert(0x57, 0x2057);
        h.models.insert(0x2057, 0x77);
        h.dead.insert(0x2057);
        h.pop_pos.insert(0x58, [0.0, 0.0, 0.0]);
        h.refs.insert(0x58, 0x2058);
        h.models.insert(0x2058, 0x77);
        h.pop_pos.insert(0x59, [0.0, 2.5, 0.0]);
        h.refs.insert(0x59, 0x2059);
        h.models.insert(0x2059, 0x77);
        assert_eq!(s.adopt_ambient(&mut h, &rm), Some(0x2058));
        assert_eq!(s.dedup_adopted, 1);
        assert_eq!(h.mission_sets, vec![0x2058]);
        assert_eq!(h.pool_calls, vec![(3, 4096)]);

        let (mut s, mut h) = active_sync();
        h.pos_at = 1;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pop_pos.insert(0x60, [100.0, 0.0, 0.0]);
        assert!(s.keeps_new(&mut h, 0x60, 50));
        h.pop_pos.insert(0x60, [120.0, 0.0, 0.0]);
        assert!(s.keeps_new(&mut h, 0x60, 50));
        h.pop_pos.insert(0x60, [120.1, 0.0, 0.0]);
        assert!(!s.keeps_new(&mut h, 0x60, 50));
        h.pop_pos.insert(0x60, [100.0, 0.0, 0.0]);
        s.my_pos = [0.0, 0.0, 0.0];
        s.others.push(npcowner::Sharer { id: 0, pos: [100.0, 0.0, 0.0] });
        assert!(!s.keeps_new(&mut h, 0x60, 50));
        s.others.clear();
        h.pos_at = -1;
        assert!(!s.keeps_new(&mut h, 0x60, 50));
        h.pos_at = 1;
        h.pop_pos.remove(&0x60);
        assert!(!s.keeps_new(&mut h, 0x60, 50));
        h.pop_pos.insert(0x60, [100.0, 0.0, 0.0]);
        h.coords.remove(&50);
        assert!(!s.keeps_new(&mut h, 0x60, 50));
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        s.max = 0;
        assert!(!s.keeps_new(&mut h, 0x60, 50));
        s.max = 24;
        s.active = false;
        assert!(!s.keeps_new(&mut h, 0x60, 50));

        let (mut s, mut h) = active_sync();
        let rm = Remote {
            kind: ENTITY_PED,
            have_info: true,
            model: 100,
            ..Remote::default()
        };
        h.sync_on = false;
        assert!(!s.may_make(&mut h, &rm));
        h.sync_on = true;
        assert!(!s.may_make(&mut h, &Remote { have_info: false, ..rm.clone() }));
        assert!(!s.may_make(&mut h, &Remote { model: 0, ..rm.clone() }));
        h.bad_models.insert(100);
        assert!(!s.may_make(&mut h, &rm));
        h.bad_models.clear();
        h.add_remote(2, Remote { kind: ENTITY_PLAYER, name: "wait".into(), ..Remote::default() });
        assert!(!s.may_make(&mut h, &rm));
        h.remotes.get_mut(&2).unwrap().left = true;
        assert!(s.may_make(&mut h, &rm));
        h.remotes.get_mut(&2).unwrap().left = false;
        h.remotes.get_mut(&2).unwrap().stale = true;
        assert!(s.may_make(&mut h, &rm));
        h.remotes.get_mut(&2).unwrap().stale = false;
        h.remotes.get_mut(&2).unwrap().spawned = true;
        assert!(s.may_make(&mut h, &rm));
        h.add_remote(
            K_MIRROR_ID,
            Remote { kind: ENTITY_PLAYER, name: "m".into(), ..Remote::default() },
        );
        assert!(s.may_make(&mut h, &rm));
        h.add_remote(3, ped_remote(300));
        h.add_remote(4, ped_remote(400));
        h.show_max = 2;
        assert!(!s.may_make(&mut h, &rm));
        h.show_max = 3;
        assert!(s.may_make(&mut h, &rm));
        h.show_max = 0;
        assert!(!s.may_make(&mut h, &rm));

        let (mut s, mut h) = active_sync();
        let mut rm = Remote { have_health: true, dead: true, ped: 900, ..Remote::default() };
        assert!(!s.hold_dead(&mut h, &Remote { have_health: false, ..rm.clone() }));
        assert!(!s.hold_dead(&mut h, &Remote { dead: false, ..rm.clone() }));
        assert!(h.invincible.is_empty());
        assert!(h.health_sets.is_empty());
        h.dead.insert(900);
        assert!(s.hold_dead(&mut h, &rm));
        assert!(h.invincible.is_empty());
        assert!(h.health_sets.is_empty());
        h.dead.remove(&900);
        h.health.insert(900, 50);
        assert!(s.hold_dead(&mut h, &rm));
        assert_eq!(h.invincible, vec![(900, false)]);
        assert_eq!(h.health_sets, vec![(900, 0, 0)]);
        rm.ped = 901;
        assert!(s.hold_dead(&mut h, &rm));
        assert_eq!(h.invincible.last(), Some(&(901, false)));
    }

    #[test]
    fn on_owner_handover_both_directions() {
        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.now = 4321;
        s.handover = true;
        h.add_remote(
            30,
            Remote {
                kind: ENTITY_PED,
                spawned: true,
                ped: 300,
                model: 77,
                ..Remote::default()
            },
        );
        h.resolved.insert(300, 0x55);
        assert!(s.on_owner(&mut h, 30, 5));
        assert_eq!(h.invincible, vec![(300, false)]);
        assert_eq!(s.handovers_in, 1);
        assert_eq!(s.next_local, 1);
        let m = &s.mine[&K_LOCAL_BASE];
        assert_eq!(m.r#ref, 300);
        assert_eq!(m.ptr, 0x55);
        assert_eq!(m.net, 30);
        assert_eq!(m.model, 77);
        assert!(m.model_sent);
        assert_eq!(m.claimed_at, 4321);
        assert_eq!(s.by_ptr[&0x55], K_LOCAL_BASE);
        assert_eq!(h.erased, vec![30]);
        assert!(h.remotes.is_empty());
        assert_eq!(
            h.logs,
            vec!["npcs: took over person 30 seamlessly (handover)"]
        );

        let (mut s, mut h) = active_sync();
        h.id = 5;
        s.handover = false;
        h.add_remote(30, ped_remote(300));
        h.resolved.insert(300, 0x55);
        assert!(!s.on_owner(&mut h, 30, 5));
        s.handover = true;
        assert!(!s.on_owner(&mut h, 99, 5));
        h.add_remote(31, player_remote("p"));
        assert!(!s.on_owner(&mut h, 31, 5));
        h.remotes.get_mut(&30).unwrap().spawned = false;
        assert!(!s.on_owner(&mut h, 30, 5));
        h.remotes.get_mut(&30).unwrap().spawned = true;
        h.missing.insert(300);
        assert!(!s.on_owner(&mut h, 30, 5));
        h.missing.remove(&300);
        h.resolved.insert(300, 0);
        assert!(s.on_owner(&mut h, 30, 5));
        assert!(s.mine.is_empty());
        assert!(h.erased.is_empty());
        h.resolved.insert(300, 0x55);
        s.by_ptr.insert(0x55, 0x999);
        assert!(s.on_owner(&mut h, 30, 5));
        assert!(s.mine.is_empty());
        assert!(h.erased.is_empty());
        assert_eq!(s.handovers_in, 0);

        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.now = 4321;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 30, model: 55, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        assert!(s.on_owner(&mut h, 30, 7));
        let rm = &h.remotes[&30];
        assert_eq!(rm.kind, ENTITY_PED);
        assert_eq!(rm.owner, 7);
        assert_eq!(rm.ped, 500);
        assert!(rm.spawned);
        assert_eq!(rm.model, 55);
        assert_eq!(rm.spawned_model, 55);
        assert!(rm.have_info);
        assert!(!rm.left);
        assert_eq!(rm.name, "npc");
        assert_eq!(rm.first_seen, 4321);
        assert_eq!(rm.last_seen, 4321);
        assert_eq!(s.handovers_out, 1);
        assert!(s.mine.is_empty());
        assert!(s.by_ptr.is_empty());

        let (mut s, mut h) = active_sync();
        h.id = 5;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 30, model: 55, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.add_remote(30, Remote { name: "alice".into(), ..Remote::default() });
        assert!(s.on_owner(&mut h, 30, 7));
        assert_eq!(h.remotes[&30].name, "alice");
        assert_eq!(h.remotes[&30].owner, 7);
        assert_eq!(s.handovers_out, 1);
        assert!(!s.on_owner(&mut h, 30, 7));

        let (mut s, mut h) = active_sync();
        h.id = 5;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 30, model: 55, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.missing.insert(500);
        assert!(s.on_owner(&mut h, 30, 7));
        assert!(h.remotes.is_empty());
        assert!(s.mine.is_empty());
        assert!(s.by_ptr.is_empty());
        assert_eq!(s.handovers_out, 1);
    }

    #[test]
    fn step_sends_nodes_moves_shoots_and_rates() {
        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.every = 100.0;
        s.last_scan = 1000;
        s.said_at = 1000;
        h.npc_outfit_on = false;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 30, model: 77, ..Mine::default() },
        );
        s.by_ptr.insert(0x10, K_LOCAL_BASE);
        h.coords.insert(500, [10.0, 20.0, 30.0]);
        h.headings.insert(500, 0.0);
        h.health.insert(500, 250);
        h.flags.insert(500, 5);
        h.react.insert(500, REACT_FLEE);
        h.in_vehicle.insert(500);
        h.veh_using.insert(500, 900);
        h.shared_veh.insert(900, (42, true));
        h.seats.insert((900, 2), 500);
        h.weapons.insert(500, 0x1234_5678_90AB_CDEF);
        h.shooting.insert(500, Some(true));

        s.step(&mut h, 50, 1000);
        assert_eq!(s.react_sent, 1);
        assert_eq!(s.in_veh_seated, 1);
        assert_eq!(s.weapons_sent, 1);
        assert_eq!(s.shots_sent, 1);
        assert_eq!(s.deaths, 0);
        assert_eq!(
            h.msgs,
            vec![expected_move(30, 1, 1000, [10.0, 20.0, 30.0], [0.0; 3], 5)]
        );
        assert_eq!(h.items.len(), 6);
        assert_eq!(h.items[0].kind, ITEM_NODE);
        assert_eq!(h.items[0].node, wire::NODE_APPEARANCE);
        assert_eq!(h.items[0].version, 1);
        assert_eq!(h.items[0].data.len(), 16);
        assert_eq!(
            h.items[0].data[0..8],
            77u64.to_le_bytes()
        );
        assert_eq!(h.items[1].node, wire::NODE_HEALTH);
        assert_eq!(h.items[1].data, vec![250u8, 0, 0]);
        assert_eq!(h.items[2].node, NODE_NPC_REACT);
        assert_eq!(h.items[2].data, vec![REACT_FLEE, 0, 0, 0xE8, 0x03, 0, 0]);
        assert_eq!(h.items[3].node, wire::NODE_VEHICLE);
        assert_eq!(h.items[3].data, vec![42, 0, 2]);
        assert_eq!(h.items[4].node, wire::NODE_WEAPON);
        assert_eq!(h.items[4].data.len(), 9);
        assert_eq!(
            h.items[4].data[0..8],
            0x1234_5678_90AB_CDEFu64.to_le_bytes()
        );
        assert_eq!(h.items[5].kind, ITEM_EVENT);
        assert_eq!(h.items[5].net, 30);
        assert_eq!(h.items[5].t, 1000);
        assert_eq!(h.items[5].event, wire::EVENT_SHOOT);
        let aim = [10.0f32, 60.0, 30.5];
        for (i, v) in aim.iter().enumerate() {
            assert_eq!(h.items[5].data[i * 4..i * 4 + 4], v.to_le_bytes());
        }
        {
            let m = &s.mine[&K_LOCAL_BASE];
            assert!(m.model_sent);
            assert_eq!(m.next_move, 1050.0);
            assert_eq!(m.last_move, 1000);
            assert_eq!(m.sent_health, 250);
            assert_eq!(m.health_at, 1000);
            assert!(!m.dead_sent);
            assert_eq!(m.prev, [10.0, 20.0, 30.0]);
            assert_eq!(m.prev_t, 1000);
            assert_eq!(m.sent_react, REACT_FLEE);
            assert_eq!(m.sent_veh_net, 42);
            assert_eq!(m.sent_seat, 2);
            assert_eq!(m.sent_weapon, 0x1234_5678_90AB_CDEF);
            assert_eq!(m.last_shot_at, 1000);
        }

        s.last_scan = 1249;
        h.coords.insert(500, [11.0, 20.0, 30.0]);
        h.health.insert(500, 100);
        h.shooting.insert(500, Some(false));
        s.step(&mut h, 50, 1250);
        assert_eq!(h.items.len(), 7);
        assert_eq!(h.items[6].node, wire::NODE_HEALTH);
        assert_eq!(h.items[6].version, 2);
        assert_eq!(h.items[6].data, vec![100, 0, 0]);
        assert_eq!(h.msgs.len(), 2);
        assert_eq!(
            h.msgs[1],
            expected_move(30, 2, 1250, [11.0, 20.0, 30.0], [4.0, 0.0, 0.0], 5)
        );
        assert_eq!(s.mine[&K_LOCAL_BASE].next_move, 1300.0);
        assert_eq!(s.mine[&K_LOCAL_BASE].health_at, 1250);
        assert_eq!(s.shots_sent, 1);

        s.last_scan = 1301;
        h.coords.insert(500, [100.0, 20.0, 30.0]);
        h.shooting.insert(500, Some(true));
        s.step(&mut h, 50, 1350);
        assert_eq!(h.items.len(), 8);
        assert_eq!(h.items[7].event, wire::EVENT_SHOOT);
        assert_eq!(h.items[7].net, 30);
        assert_eq!(h.items[7].t, 1350);
        assert_eq!(s.shots_sent, 2);
        assert_eq!(s.mine[&K_LOCAL_BASE].next_move, 1400.0);
        assert_eq!(s.mine[&K_LOCAL_BASE].last_shot_at, 1350);
        assert_eq!(
            h.msgs[2],
            expected_move(30, 3, 1350, [100.0, 20.0, 30.0], [0.0; 3], 5)
        );

        s.last_scan = 1399;
        h.health.insert(500, 80);
        h.shooting.insert(500, Some(false));
        s.step(&mut h, 50, 1400);
        assert_eq!(h.items.len(), 8);
        assert_eq!(h.msgs.len(), 4);
        assert_eq!(s.mine[&K_LOCAL_BASE].next_move, 1500.0);

        s.last_scan = 1499;
        s.step(&mut h, 50, 1500);
        assert_eq!(h.items.len(), 9);
        assert_eq!(h.items[8].node, wire::NODE_HEALTH);
        assert_eq!(h.items[8].data, vec![80, 0, 0]);
        assert_eq!(s.mine[&K_LOCAL_BASE].next_move, 1600.0);

        s.last_scan = 1599;
        h.dead.insert(500);
        h.health.insert(500, 80);
        s.step(&mut h, 50, 1600);
        assert_eq!(s.deaths, 1);
        assert_eq!(h.items.len(), 10);
        assert_eq!(h.items[9].node, wire::NODE_HEALTH);
        assert_eq!(h.items[9].data, vec![0, 0, 1]);
        {
            let m = &s.mine[&K_LOCAL_BASE];
            assert!(m.dead_sent);
            assert_eq!(m.sent_health, 0);
            assert_eq!(m.next_move, 1700.0);
        }

        s.last_scan = 1699;
        h.health.insert(500, 50);
        s.step(&mut h, 50, 1700);
        assert_eq!(s.deaths, 1);
        assert_eq!(h.items.len(), 10);
        assert_eq!(h.msgs.len(), 7);
        assert_eq!(s.weapons_sent, 1);
        assert_eq!(h.items.iter().filter(|i| i.node == wire::NODE_APPEARANCE).count(), 1);

        let (mut s, mut h) = active_sync();
        s.mine.insert(
            K_LOCAL_BASE,
            Mine { r#ref: 500, ptr: 0x10, net: 30, model: 77, ..Mine::default() },
        );
        h.coords.insert(500, [0.0, 0.0, 0.0]);
        h.sync_on = false;
        s.step(&mut h, 50, 1000);
        assert!(h.items.is_empty());
        assert!(h.msgs.is_empty());
        h.sync_on = true;
        h.id = -1;
        s.step(&mut h, 50, 1000);
        assert!(h.items.is_empty());
        assert!(h.msgs.is_empty());
        h.id = 5;
        s.step(&mut h, 0, 1000);
        assert!(h.items.is_empty());
        assert!(h.msgs.is_empty());
    }

    fn expected_move(net: u16, seq: u32, ts: u32, pos: [f32; 3], vel: [f32; 3], flags: u8) -> Vec<u8> {
        let mut w = Writer::new(wire::MOVE);
        w.put_u16(net);
        w.put_u32(seq);
        w.put_u32(ts);
        w.pose(&Pose {
            pos,
            vel,
            flags,
            ..Pose::default()
        });
        w.b
    }

    #[test]
    fn step_outfit_refs_parts_and_fail_backoff() {
        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.every = 100.0;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pool = vec![];
        s.last_scan = 1000;
        s.said_at = 1000;
        h.npc_outfit_on = true;
        h.outfits_on_flag = true;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine {
                r#ref: 500,
                ptr: 0x10,
                net: 30,
                model: 77,
                model_sent: true,
                sent_health: 100,
                ..Mine::default()
            },
        );
        h.health.insert(500, 100);
        let l = vec![
            outfit::Item { hash: 0x1111, variant: 2, cat: 3 },
            outfit::Item { hash: 0x2222, variant: 4, cat: 5 },
        ];
        let refs = outfit::Refs {
            scale: 1.0,
            refs: vec![outfit::AssetRef { w: [1, 2, 0xFF00_0004] }],
        };
        h.wears.insert(500, Some((l.clone(), refs.clone())));
        s.step(&mut h, 50, 1000);
        assert_eq!(s.outfits_sent, 1);
        assert_eq!(s.refs_sent, 1);
        assert_eq!(s.outfit_read_at, 1000);
        assert_eq!(h.wears_calls, vec![500]);
        assert_eq!(h.msgs.len(), 0);
        let packed = outfit::pack(l.clone());
        let packed_refs = outfit::pack_refs(&refs);
        assert_eq!(h.items.len(), 1 + packed.len());
        assert_eq!(h.items[0].kind, ITEM_NODE);
        assert_eq!(h.items[0].node, outfit::NODE_OUTFIT_REF);
        assert_eq!(h.items[0].data, packed_refs);
        for (i, part) in packed.into_iter().enumerate() {
            assert_eq!(h.items[1 + i].node, outfit::NODE_OUTFIT + i as u8);
            assert_eq!(h.items[1 + i].data, part);
        }
        {
            let m = &s.mine[&K_LOCAL_BASE];
            assert_eq!(m.outfit_at, 16000);
            assert_eq!(m.outfit_fails, 0);
            assert_eq!(m.outfit_fold, outfit::fold(&l));
            assert_eq!(m.refs_sent, packed_refs);
        }

        s.last_scan = 1049;
        s.step(&mut h, 50, 1050);
        assert_eq!(h.wears_calls, vec![500]);
        assert_eq!(s.outfit_read_at, 1000);
        assert_eq!(h.items.len(), 1 + outfit::pack(l).len() + 0);
        assert_eq!(h.msgs.len(), 0);

        s.mine.insert(
            K_LOCAL_BASE + 1,
            Mine {
                r#ref: 501,
                ptr: 0x11,
                net: 31,
                model: 77,
                model_sent: true,
                sent_health: 100,
                ..Mine::default()
            },
        );
        h.health.insert(501, 100);
        h.wears.insert(501, None);
        s.last_scan = 1999;
        s.step(&mut h, 50, 2000);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 1)].outfit_fails, 1);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 1)].outfit_at, 5000);
        assert_eq!(s.outfit_read_at, 2000);
        assert_eq!(h.wears_calls.len(), 2);

        s.last_scan = 4999;
        s.step(&mut h, 50, 5000);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 1)].outfit_fails, 2);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 1)].outfit_at, 8000);
        assert_eq!(s.outfit_read_at, 5000);

        s.last_scan = 7999;
        s.step(&mut h, 50, 8000);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 1)].outfit_fails, 3);
        assert_eq!(s.mine[&(K_LOCAL_BASE + 1)].outfit_at, 11000);
        assert_eq!(s.outfits_failed, 1);
        assert_eq!(s.outfit_read_at, 8000);

        s.last_scan = 10999;
        s.step(&mut h, 50, 11000);
        assert_eq!(h.wears_calls.len(), 4);
        assert_eq!(s.outfit_read_at, 8000);
        assert_eq!(s.outfits_failed, 1);

        let (mut s, mut h) = active_sync();
        h.id = 5;
        h.every = 100.0;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.pool = vec![];
        s.last_scan = 1000;
        s.said_at = 1000;
        h.npc_outfit_on = true;
        h.outfits_on_flag = true;
        s.mine.insert(
            K_LOCAL_BASE,
            Mine {
                r#ref: 502,
                ptr: 0x12,
                net: 32,
                model: 77,
                model_sent: true,
                sent_health: 100,
                ..Mine::default()
            },
        );
        h.health.insert(502, 100);
        h.wears.insert(502, Some((Vec::new(), refs.clone())));
        s.step(&mut h, 50, 1000);
        assert_eq!(s.outfits_sent, 0);
        assert_eq!(s.refs_sent, 1);
        assert_eq!(s.mine[&K_LOCAL_BASE].outfit_at, 16000);
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].node, outfit::NODE_OUTFIT_REF);
        assert_eq!(h.items[0].data, packed_refs);

        let (mut s2, mut h2) = active_sync();
        h2.id = 5;
        h2.every = 100.0;
        h2.npc_outfit_on = true;
        h2.outfits_on_flag = true;
        s2.last_scan = 1000;
        s2.said_at = 1000;
        s2.mine.insert(
            K_LOCAL_BASE,
            Mine {
                r#ref: 500,
                ptr: 0x10,
                net: 30,
                model: 77,
                model_sent: true,
                sent_health: 100,
                ..Mine::default()
            },
        );
        h2.health.insert(500, 100);
        h2.coords.insert(500, [0.0, 0.0, 0.0]);
        h2.wears.insert(500, None);
        s2.outfit_read_at = 0;
        s2.step(&mut h2, 50, 1000);
        assert_eq!(s2.mine[&K_LOCAL_BASE].outfit_fails, 1);
        s2.outfit_read_at = 950;
        h2.wears.remove(&500);
        s2.step(&mut h2, 50, 1000);
        assert_eq!(s2.mine[&K_LOCAL_BASE].outfit_fails, 1);
        assert_eq!(h2.wears_calls.len(), 1);
    }

    #[test]
    fn step_logs_and_resets_minute_summary() {
        let (mut s, mut h) = active_sync();
        h.id = 5;
        s.last_scan = 61000;
        s.said_at = 1000;
        h.npc_outfit_on = false;
        h.add_remote(10, ped_remote(100));
        let mut wait = ped_remote(101);
        wait.spawned = false;
        h.add_remote(11, wait);
        h.add_remote(12, player_remote("p"));
        h.add_remote(
            13,
            Remote {
                kind: ENTITY_PED,
                spawned: true,
                left: true,
                ped: 103,
                ..Remote::default()
            },
        );
        s.claimed = 2;
        s.dropped = 1;
        s.deaths = 3;
        s.outfits_sent = 4;
        s.refs_sent = 5;
        s.outfits_failed = 6;
        s.react_sent = 7;
        s.react_applied = 8;
        s.handovers_in = 9;
        s.handovers_out = 10;
        s.dedup_adopted = 11;
        s.in_veh_seated = 12;
        s.weapons_sent = 13;
        s.shots_sent = 14;
        s.yielded_out = 15;
        s.yielded_deleted = 16;
        s.yield_failed = 17;
        s.others.push(npcowner::Sharer { id: 3, pos: [1.0, 2.0, 3.0] });
        h.outfit_applied = 18;
        h.outfit_failed = 19;
        s.step(&mut h, 50, 61000);
        assert_eq!(
            h.logs,
            vec![
                "npcs: we share 0 (2 claimed, 1 dropped, 3 died in the last 60 s; clothes sent 4, assets sent 5, unreadable 6; react tx 7 rx 8, handover in 9 out 10, dedup 11, inVeh 12, combat w=13 s=14); 1 copies of others' shown, 1 waiting; copies dressed from assets 18, not 19",
                "npcs: where a lower id makes the people: 15 of ours dropped, 16 of the game's own removed, 17 not removed (1 sharing players near)"
            ]
        );
        assert_eq!(s.said_at, 61000);
        assert_eq!(s.claimed, 0);
        assert_eq!(s.dropped, 0);
        assert_eq!(s.deaths, 0);
        assert_eq!(s.outfits_sent, 0);
        assert_eq!(s.outfits_failed, 0);
        assert_eq!(s.refs_sent, 0);
        assert_eq!(s.yielded_out, 0);
        assert_eq!(s.yielded_deleted, 0);
        assert_eq!(s.yield_failed, 0);
        assert_eq!(s.react_sent, 7);
        assert_eq!(s.handovers_in, 9);
        assert_eq!(s.weapons_sent, 13);
        assert_eq!(s.others.len(), 1);

        s.last_scan = 60999;
        s.step(&mut h, 50, 61001);
        assert_eq!(h.logs.len(), 2);
    }
}
