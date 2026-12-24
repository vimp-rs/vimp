use std::collections::BTreeMap;
use std::ops::Bound;

use crate::propshare::{self, Act, Glide, Held, Look, Own, Params, Prop, HIDDEN, NO_COLLISION};

pub const KIND_HELLO_PROPS: u8 = propshare::KIND_HELLO_PROPS;
pub const KIND_PROP_SET: u8 = propshare::KIND_PROP_SET;
pub const KIND_PROP_GONE: u8 = propshare::KIND_PROP_GONE;
pub const KNOWS_HELD: u8 = propshare::KNOWS_HELD;
pub const K_MAKING: i32 = 4;

pub type Entity = u64;
pub type Ped = u64;
pub type Object = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Raw {
    pub exists: bool,
    pub attached: bool,
    pub visible: bool,
    pub no_collision: bool,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Networked {
    pub entity: Entity,
    pub net: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Attach {
    pub what: Object,
    pub to: Entity,
    pub bone: i32,
    pub off: [f32; 3],
    pub rot: [f32; 3],
    pub bits: u8,
    pub order: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mine {
    pub own: Own,
    pub r#ref: Object,
    pub born: u8,
    pub holder: Entity,
    pub how: Held,
    pub holder_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theirs {
    pub prop: Prop,
    pub obj: Object,
    pub ticket: i32,
    pub tries: i32,
    pub shown_flags: u8,
    pub solid: bool,
    pub ask_at: u64,
    pub look_at: u64,
    pub glide: Glide,
    pub on: Entity,
    pub shown_held: Held,
    pub held_at: u64,
}

impl Default for Theirs {
    fn default() -> Self {
        Theirs {
            prop: Prop::default(),
            obj: 0,
            ticket: 0,
            tries: 0,
            shown_flags: 0,
            solid: true,
            ask_at: 0,
            look_at: 0,
            glide: Glide::default(),
            on: 0,
            shown_held: Held::default(),
            held_at: 0,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn now(&mut self) -> u64;
    fn script_prop_ticket(&mut self) -> i32;
    fn networked_entities(&mut self) -> Vec<Networked>;
    fn read_prop(&mut self, object: Object) -> Result<Raw, ()>;
    fn is_attached_to(&mut self, object: Object, to: Entity) -> bool;
    fn put_on(&mut self, object: Object, to: Entity, how: &Held) -> bool;
    fn take_off(&mut self, object: Object) -> bool;
    fn entity_exists(&mut self, entity: Entity) -> bool;
    fn entity_coords(&mut self, entity: Entity) -> [f32; 3];
    fn set_visible(&mut self, object: Object, visible: bool);
    fn set_collision(&mut self, object: Object, on: bool);
    fn set_coords(&mut self, object: Object, pos: [f32; 3]);
    fn set_rotation(&mut self, object: Object, rot: [f32; 3]);
    fn delete_prop(&mut self, object: Object);
    fn script_prop_result(&mut self, ticket: i32) -> (i32, Entity);
    fn ask_shared_prop(&mut self, model: u64, pos: [f32; 3], rot: [f32; 3], solid: bool) -> i32;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: String);
}

#[derive(Debug, Default)]
pub struct PropSync {
    pub k: Params,
    pub active: bool,
    pub broken: bool,
    pub full: bool,
    pub holds: bool,
    pub hold_broken: bool,
    pub max: i32,
    pub left_ticket: i32,
    pub next_id: u16,
    pub budget: f32,
    pub budget_at: u64,
    pub sum_at: u64,
    pub mine: BTreeMap<u16, Mine>,
    pub theirs: BTreeMap<u32, Theirs>,
    pub orphans: Vec<i32>,
    pub sets: u32,
    pub gones: u32,
    pub got: u32,
    pub made: u32,
    pub failed: u32,
    pub held: u32,
    pub said: u32,
    pub last: u16,
}

fn flags_of(r: &Raw) -> u8 {
    (if r.visible { 0 } else { HIDDEN }) | (if r.no_collision { NO_COLLISION } else { 0 })
}

fn flags_here(t: &Theirs) -> u8 {
    if t.prop.held.net != 0 {
        t.prop.flags | NO_COLLISION
    } else {
        t.prop.flags
    }
}

impl PropSync {
    pub fn new() -> Self {
        Self::default()
    }

    fn fault<H: Host>(&mut self, host: &mut H) {
        self.broken = true;
        host.log("props: reading a prop faulted (guarded): the props of our scripts stay in this game".to_string());
    }

    fn hold_fault<H: Host>(&mut self, host: &mut H) {
        self.hold_broken = true;
        host.log("props: attaching a prop faulted (guarded): the ones others hold are not shown".to_string());
    }

    fn drop_theirs<H: Host>(&mut self, host: &mut H, t: &mut Theirs) {
        if t.ticket != 0 {
            self.orphans.push(t.ticket);
        }
        t.ticket = 0;
        if t.obj != 0 {
            host.delete_prop(t.obj);
        }
        t.obj = 0;
        t.on = 0;
    }

    fn net_of_holder<H: Host>(host: &mut H, e: Entity) -> u16 {
        for n in host.networked_entities() {
            if n.entity == e {
                return n.net as u16;
            }
        }
        0
    }

    pub fn made<H: Host>(&mut self, host: &mut H, object: Object, model: u64, ticket: i32) {
        if self.broken || ticket <= self.left_ticket {
            return;
        }
        let r = match host.read_prop(object) {
            Ok(v) => v,
            Err(()) => {
                self.fault(host);
                return;
            }
        };
        if !r.exists {
            return;
        }
        loop {
            self.next_id = self.next_id.wrapping_add(1);
            if self.next_id != 0 && !self.mine.contains_key(&self.next_id) {
                break;
            }
        }
        let id = self.next_id;
        let born = flags_of(&r);
        let mut own = Own::default();
        own.made_at = host.now();
        own.said.id = id;
        own.said.model = model;
        self.mine.insert(
            id,
            Mine {
                own,
                r#ref: object,
                born,
                holder: 0,
                how: Held::default(),
                holder_at: 0,
            },
        );
    }

    pub fn attached(&mut self, a: &Attach) {
        for m in self.mine.values_mut() {
            if m.r#ref != a.what {
                continue;
            }
            m.holder = a.to;
            m.how = Held {
                net: 0,
                bone: a.bone,
                off: a.off,
                rot: a.rot,
                bits: a.bits,
                order: a.order as u8,
            };
            m.holder_at = 0;
            return;
        }
    }

    pub fn reset<H: Host>(&mut self, host: &mut H) {
        let theirs = std::mem::take(&mut self.theirs);
        for (_, mut t) in theirs {
            self.drop_theirs(host, &mut t);
        }
        self.active = false;
        self.holds = false;
        for m in self.mine.values_mut() {
            m.own.shared = false;
        }
    }

    pub fn leave<H: Host>(&mut self, host: &mut H) {
        self.reset(host);
        self.mine.clear();
        self.left_ticket = host.script_prop_ticket();
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.reset(host);
        host.send_blob(KIND_HELLO_PROPS, &[KNOWS_HELD]);
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, b: &[u8], now: u64) -> bool {
        if kind == KIND_HELLO_PROPS {
            self.active = true;
            self.max = b.first().copied().unwrap_or(0) as i32;
            self.holds = b.len() > 1 && (b[1] & KNOWS_HELD) != 0;
            host.log(format!(
                "props: the server shares the props of scripts (up to {} of ours)",
                self.max
            ));
            return true;
        }
        if kind == KIND_PROP_SET {
            let mut p = Prop::default();
            if !propshare::read_shown(b, &mut p) || p.owner as i32 == host.my_id() {
                return true;
            }
            self.got = self.got.wrapping_add(1);
            let key = ((p.owner as u32) << 16) | p.id as u32;
            let mut fresh = !self.theirs.contains_key(&key);
            if !fresh {
                let old_model = self.theirs.get(&key).unwrap().prop.model;
                if old_model != p.model {
                    if let Some(mut old) = self.theirs.remove(&key) {
                        self.drop_theirs(host, &mut old);
                    }
                    fresh = true;
                }
            }
            if fresh {
                self.theirs.insert(key, Theirs::default());
            }
            let k = self.k;
            let t = self.theirs.get_mut(&key).unwrap();
            let let_go = t.prop.held.net != 0 && p.held.net == 0;
            t.prop = p;
            if fresh || let_go {
                t.glide.place(&p);
            } else {
                t.glide.move_to(&k, &p, now);
            }
            return true;
        }
        if kind != KIND_PROP_GONE {
            return false;
        }
        let Some((owner, id)) = propshare::read_hidden(b) else {
            return true;
        };
        if owner as i32 == host.my_id() {
            if let Some(m) = self.mine.get_mut(&id) {
                let k = self.k;
                m.own.refused(&k, now);
            }
            return true;
        }
        let key = ((owner as u32) << 16) | id as u32;
        if let Some(mut t) = self.theirs.remove(&key) {
            self.drop_theirs(host, &mut t);
        }
        true
    }

    fn dress<H: Host>(&mut self, host: &mut H, t: &mut Theirs) {
        let want = flags_here(t);
        let changed = want ^ t.shown_flags;
        if changed & HIDDEN != 0 {
            host.set_visible(t.obj, (want & HIDDEN) == 0);
        }
        if changed & NO_COLLISION != 0 {
            host.set_collision(t.obj, (want & NO_COLLISION) == 0);
        }
        t.shown_flags = want;
    }

    fn hold<H: Host>(&mut self, host: &mut H, t: &mut Theirs, to: Entity, now: u64) -> bool {
        let h = t.prop.held;
        if t.on == to && t.shown_held == h && now < t.held_at {
            return true;
        }
        t.held_at = now.wrapping_add(1000);
        if t.on == to && t.shown_held == h && host.is_attached_to(t.obj, to) {
            return true;
        }
        let again = t.on == to && t.shown_held == h;
        if t.on != 0 && !host.take_off(t.obj) {
            self.hold_fault(host);
            return false;
        }
        if !host.put_on(t.obj, to, &h) {
            self.hold_fault(host);
            return false;
        }
        t.on = to;
        t.shown_held = h;
        t.shown_flags &= !NO_COLLISION;
        self.dress(host, t);
        self.held = self.held.wrapping_add(1);
        if !again {
            host.log(format!(
                "props: #{} of player {} is held by {} (bone {})",
                t.prop.id, t.prop.owner, h.net, h.bone
            ));
        }
        true
    }

    fn step_one_theirs<H: Host>(
        &mut self,
        host: &mut H,
        t: &mut Theirs,
        now: u64,
        making: &mut i32,
        holders: &BTreeMap<u16, Entity>,
    ) {
        if t.ticket != 0 {
            let (r, e) = host.script_prop_result(t.ticket);
            if r == 0 {
                return;
            }
            t.ticket = 0;
            *making -= 1;
            if r < 0 {
                self.failed = self.failed.wrapping_add(1);
                t.tries += 1;
                t.ask_at = now.wrapping_add(30000);
                return;
            }
            self.made = self.made.wrapping_add(1);
            t.obj = e;
            t.tries = 0;
            t.shown_flags = if t.solid { 0 } else { NO_COLLISION };
            t.look_at = now.wrapping_add(1000);
            t.glide.place(&t.prop);
            host.log(format!(
                "props: #{} of player {} (0x{:016X}) shown",
                t.prop.id, t.prop.owner, t.prop.model
            ));
        }
        let to = if t.prop.held.net != 0 && !self.hold_broken {
            holders.get(&t.prop.held.net).copied().unwrap_or(0)
        } else {
            0
        };
        if t.prop.held.net != 0 && to == 0 {
            self.drop_theirs(host, t);
            return;
        }
        if t.obj == 0 {
            if t.tries >= 3 || now < t.ask_at || *making >= K_MAKING {
                return;
            }
            let mut at = t.prop.pos;
            if to != 0 {
                at = host.entity_coords(to);
            }
            t.solid = to == 0;
            t.ticket = host.ask_shared_prop(t.prop.model, at, t.prop.rot, t.solid);
            if t.ticket != 0 {
                *making += 1;
            }
            return;
        }
        if now >= t.look_at {
            t.look_at = now.wrapping_add(1000);
            if !host.entity_exists(t.obj) {
                t.obj = 0;
                t.on = 0;
                return;
            }
        }
        if t.shown_flags != flags_here(t) {
            self.dress(host, t);
        }
        if to != 0 {
            self.hold(host, t, to, now);
            return;
        }
        if t.on != 0 {
            t.on = 0;
            if !host.take_off(t.obj) {
                self.hold_fault(host);
            }
        }
        if !t.glide.going {
            return;
        }
        let (p, done) = t.glide.read(&self.k, now);
        t.glide.going = !done;
        host.set_coords(t.obj, [p[0], p[1], p[2]]);
        host.set_rotation(t.obj, [p[3], p[4], p[5]]);
    }

    pub fn step_theirs<H: Host>(&mut self, host: &mut H, now: u64) {
        let mut holders: BTreeMap<u16, Entity> = BTreeMap::new();
        for t in self.theirs.values() {
            if t.prop.held.net != 0 {
                holders.insert(t.prop.held.net, 0);
            }
        }
        if !holders.is_empty() {
            for n in host.networked_entities() {
                if let Some(h) = holders.get_mut(&(n.net as u16)) {
                    *h = n.entity;
                }
            }
        }
        let mut i = 0usize;
        while i < self.orphans.len() {
            let ticket = self.orphans[i];
            let (r, e) = host.script_prop_result(ticket);
            if r == 0 {
                i += 1;
                continue;
            }
            if r > 0 {
                host.delete_prop(e);
            }
            self.orphans.remove(i);
        }
        let mut making = self.orphans.len() as i32;
        for t in self.theirs.values() {
            if t.ticket != 0 {
                making += 1;
            }
        }
        let keys: Vec<u32> = self.theirs.keys().copied().collect();
        for key in keys {
            let mut t = self.theirs.get(&key).copied().unwrap();
            self.step_one_theirs(host, &mut t, now, &mut making, &holders);
            self.theirs.insert(key, t);
        }
    }

    pub fn step_mine<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        self.budget = self
            .k
            .per_s
            .min(self.budget + self.k.per_s * now.wrapping_sub(self.budget_at) as f32 / 1000.0);
        self.budget_at = now;
        if self.mine.is_empty() {
            return;
        }
        let mut shared: i32 = self.mine.values().filter(|m| m.own.shared).count() as i32;
        let at = host.entity_coords(me);
        let mut order: Vec<u16> = self
            .mine
            .range((Bound::Excluded(self.last), Bound::Unbounded))
            .map(|(id, _)| *id)
            .collect();
        order.extend(self.mine.range(..=self.last).map(|(id, _)| *id));
        for id in order {
            let mut m = *self.mine.get(&id).unwrap();
            let l = match host.read_prop(m.r#ref) {
                Ok(r) => {
                    let mut l = Look::default();
                    l.exists = r.exists;
                    if r.exists {
                        l.attached = r.attached;
                        if r.attached && self.holds && m.holder != 0 {
                            if now >= m.holder_at {
                                m.holder_at = now.wrapping_add(250);
                                m.how.net = if m.how.finite()
                                    && host.is_attached_to(m.r#ref, m.holder)
                                {
                                    Self::net_of_holder(host, m.holder)
                                } else {
                                    0
                                };
                            }
                            l.held = m.how;
                        }
                        l.flags = flags_of(&r) & !m.born;
                        l.pos = r.pos;
                        l.rot = r.rot;
                        let dx = r.pos[0] - at[0];
                        let dy = r.pos[1] - at[1];
                        let dz = r.pos[2] - at[2];
                        l.dist = dx.hypot(dy).hypot(dz);
                    }
                    l
                }
                Err(()) => {
                    self.fault(host);
                    return;
                }
            };
            let was = m.own.shared;
            let room = shared < self.max;
            if !was && l.exists && self.active && !room && !self.full {
                self.full = true;
                host.log(format!(
                    "props: this server takes {} props of one player: the others stay in this game",
                    self.max
                ));
            }
            let k = self.k;
            let active = self.active;
            let a = m.own.step(&k, &l, active, room, &mut self.budget, now);
            match a {
                Act::SaySet => {
                    host.send_blob(KIND_PROP_SET, &propshare::write_set(&m.own.said));
                    self.sets = self.sets.wrapping_add(1);
                    self.last = id;
                    if !was {
                        shared += 1;
                        host.log(format!(
                            "props: #{} (0x{:016X}) shared",
                            id, m.own.said.model
                        ));
                    }
                }
                Act::SayGone | Act::SayGoneForget => {
                    host.send_blob(KIND_PROP_GONE, &propshare::write_gone(id));
                    self.gones = self.gones.wrapping_add(1);
                    shared -= 1;
                }
                Act::Nothing | Act::Forget => {}
            }
            if a == Act::Forget || a == Act::SayGoneForget {
                self.mine.remove(&id);
            } else {
                self.mine.insert(id, m);
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if host.my_id() < 0 {
            return;
        }
        if !self.broken {
            self.step_mine(host, me, now);
        }
        self.step_theirs(host, now);
        if now.wrapping_sub(self.sum_at) < 60_000 {
            return;
        }
        self.sum_at = now;
        let all = self
            .sets
            .wrapping_add(self.gones)
            .wrapping_add(self.got)
            .wrapping_add(self.made)
            .wrapping_add(self.failed)
            .wrapping_add(self.held);
        if all == self.said {
            return;
        }
        self.said = all;
        host.log(format!(
            "props: ours {} ({} told, {} gone), others' {} ({} told, {} made, {} failed, {} attached)",
            self.mine.len(),
            self.sets,
            self.gones,
            self.theirs.len(),
            self.got,
            self.made,
            self.failed,
            self.held
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, VecDeque};

    const ME: Ped = 10;

    struct Mock {
        id: i32,
        now_ms: u64,
        script_ticket: i32,
        networked: Vec<Networked>,
        reads: BTreeMap<Entity, Result<Raw, ()>>,
        read_calls: Vec<Entity>,
        attached: BTreeSet<(Entity, Entity)>,
        attached_calls: Vec<(Entity, Entity)>,
        put_ok: bool,
        take_ok: bool,
        puts: Vec<(Entity, Entity, Held)>,
        takes: Vec<Entity>,
        exists: BTreeMap<Entity, bool>,
        coords: BTreeMap<Entity, [f32; 3]>,
        coord_calls: Vec<Entity>,
        visible_calls: Vec<(Entity, bool)>,
        collision_calls: Vec<(Entity, bool)>,
        coords_set: Vec<(Entity, [f32; 3])>,
        rot_set: Vec<(Entity, [f32; 3])>,
        deleted: Vec<Entity>,
        results: BTreeMap<i32, (i32, Entity)>,
        result_calls: Vec<i32>,
        ask_queue: VecDeque<i32>,
        asks: Vec<(u64, [f32; 3], [f32; 3], bool)>,
        blobs: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now_ms: 0,
                script_ticket: 0,
                networked: Vec::new(),
                reads: BTreeMap::new(),
                read_calls: Vec::new(),
                attached: BTreeSet::new(),
                attached_calls: Vec::new(),
                put_ok: true,
                take_ok: true,
                puts: Vec::new(),
                takes: Vec::new(),
                exists: BTreeMap::new(),
                coords: BTreeMap::new(),
                coord_calls: Vec::new(),
                visible_calls: Vec::new(),
                collision_calls: Vec::new(),
                coords_set: Vec::new(),
                rot_set: Vec::new(),
                deleted: Vec::new(),
                results: BTreeMap::new(),
                result_calls: Vec::new(),
                ask_queue: VecDeque::new(),
                asks: Vec::new(),
                blobs: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn now(&mut self) -> u64 {
            self.now_ms
        }

        fn script_prop_ticket(&mut self) -> i32 {
            self.script_ticket
        }

        fn networked_entities(&mut self) -> Vec<Networked> {
            self.networked.clone()
        }

        fn read_prop(&mut self, object: Object) -> Result<Raw, ()> {
            self.read_calls.push(object);
            self.reads.get(&object).copied().unwrap_or_else(|| Ok(Raw::default()))
        }

        fn is_attached_to(&mut self, object: Object, to: Entity) -> bool {
            self.attached_calls.push((object, to));
            self.attached.contains(&(object, to))
        }

        fn put_on(&mut self, object: Object, to: Entity, how: &Held) -> bool {
            self.puts.push((object, to, *how));
            self.put_ok
        }

        fn take_off(&mut self, object: Object) -> bool {
            self.takes.push(object);
            self.take_ok
        }

        fn entity_exists(&mut self, entity: Entity) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }

        fn entity_coords(&mut self, entity: Entity) -> [f32; 3] {
            self.coord_calls.push(entity);
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }

        fn set_visible(&mut self, object: Object, visible: bool) {
            self.visible_calls.push((object, visible));
        }

        fn set_collision(&mut self, object: Object, on: bool) {
            self.collision_calls.push((object, on));
        }

        fn set_coords(&mut self, object: Object, pos: [f32; 3]) {
            self.coords_set.push((object, pos));
        }

        fn set_rotation(&mut self, object: Object, rot: [f32; 3]) {
            self.rot_set.push((object, rot));
        }

        fn delete_prop(&mut self, object: Object) {
            self.deleted.push(object);
        }

        fn script_prop_result(&mut self, ticket: i32) -> (i32, Entity) {
            self.result_calls.push(ticket);
            self.results.get(&ticket).copied().unwrap_or((0, 0))
        }

        fn ask_shared_prop(
            &mut self,
            model: u64,
            pos: [f32; 3],
            rot: [f32; 3],
            solid: bool,
        ) -> i32 {
            self.asks.push((model, pos, rot, solid));
            self.ask_queue.pop_front().unwrap_or(0)
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn raw(pos: [f32; 3]) -> Raw {
        Raw {
            exists: true,
            attached: false,
            visible: true,
            no_collision: false,
            pos,
            rot: [0.0; 3],
        }
    }

    fn shown(p: &Prop) -> Vec<u8> {
        let mut v = p.owner.to_le_bytes().to_vec();
        v.extend_from_slice(&propshare::write_set(p));
        v
    }

    fn gone(owner: u16, id: u16) -> Vec<u8> {
        let mut v = owner.to_le_bytes().to_vec();
        v.extend_from_slice(&id.to_le_bytes());
        v
    }

    fn prop(owner: u16, id: u16, model: u64, pos: [f32; 3]) -> Prop {
        Prop {
            owner,
            id,
            flags: 0,
            model,
            pos,
            rot: [0.0; 3],
            held: Held::default(),
        }
    }

    #[test]
    fn made_allocates_ids_and_halts_on_faults() {
        let mut host = Mock::new();
        let mut sync = PropSync::new();
        sync.left_ticket = 5;
        host.reads.insert(10, Err(()));
        sync.made(&mut host, 10, 0xABC, 5);
        assert!(host.read_calls.is_empty());
        assert!(!sync.broken);
        assert!(sync.mine.is_empty());

        sync.made(&mut host, 10, 0xABC, 6);
        assert!(sync.broken);
        assert_eq!(host.read_calls, vec![10]);
        assert_eq!(
            host.logs,
            vec![
                "props: reading a prop faulted (guarded): the props of our scripts stay in this game"
                    .to_string()
            ]
        );
        assert!(sync.mine.is_empty());

        let mut host = Mock::new();
        let mut sync = PropSync::new();
        host.reads.insert(11, Ok(Raw::default()));
        sync.made(&mut host, 11, 0xABC, 1);
        assert!(!sync.broken);
        assert!(sync.mine.is_empty());
        assert_eq!(host.read_calls, vec![11]);

        let mut host = Mock::new();
        let mut sync = PropSync::new();
        host.now_ms = 1234;
        host.reads.insert(
            20,
            Ok(Raw {
                exists: true,
                attached: false,
                visible: false,
                no_collision: true,
                pos: [1.0, 2.0, 3.0],
                rot: [0.0; 3],
            }),
        );
        sync.made(&mut host, 20, 0xABC, 1);
        let m = sync.mine[&1];
        assert_eq!(m.r#ref, 20);
        assert_eq!(m.born, HIDDEN | NO_COLLISION);
        assert_eq!(m.own.made_at, 1234);
        assert_eq!(m.own.said.id, 1);
        assert_eq!(m.own.said.model, 0xABC);
        assert!(!m.own.shared);
        assert_eq!(m.holder, 0);
        assert_eq!(m.how, Held::default());
        assert_eq!(m.holder_at, 0);

        sync.mine.insert(2, Mine::default());
        host.reads.insert(21, Ok(raw([0.0; 3])));
        sync.made(&mut host, 21, 0xAC, 2);
        assert_eq!(sync.next_id, 3);
        assert!(sync.mine.contains_key(&3));
        assert_eq!(sync.mine[&3].born, 0);
        assert_eq!(sync.mine[&3].own.said.model, 0xAC);

        let mut host = Mock::new();
        let mut sync = PropSync::new();
        sync.next_id = 65534;
        sync.mine.insert(65535, Mine::default());
        sync.mine.insert(1, Mine::default());
        host.reads.insert(22, Ok(raw([0.0; 3])));
        sync.made(&mut host, 22, 9, 1);
        assert_eq!(sync.next_id, 2);
        assert!(sync.mine.contains_key(&2));
        assert_eq!(sync.mine[&2].own.said.id, 2);
        assert_eq!(sync.mine[&2].own.said.model, 9);
        assert_eq!(host.read_calls, vec![22]);
    }

    #[test]
    fn attached_records_holder_and_clears_network() {
        let mut sync = PropSync::new();
        let mut m1 = Mine {
            r#ref: 100,
            holder: 999,
            how: Held {
                net: 7,
                bone: 5,
                off: [1.0; 3],
                rot: [2.0; 3],
                bits: 0xF,
                order: 9,
            },
            holder_at: 555,
            ..Mine::default()
        };
        m1.own.said.id = 1;
        sync.mine.insert(1, m1);
        let mut m2 = Mine {
            r#ref: 200,
            ..Mine::default()
        };
        m2.own.said.id = 2;
        sync.mine.insert(2, m2);
        let mut m3 = Mine {
            r#ref: 200,
            holder: 42,
            ..Mine::default()
        };
        m3.own.said.id = 3;
        sync.mine.insert(3, m3);

        let a = Attach {
            what: 200,
            to: 300,
            bone: -4,
            off: [0.5, 0.25, -1.5],
            rot: [0.0, 1.5, 3.0],
            bits: 0b0101,
            order: 257,
        };
        sync.attached(&a);
        assert_eq!(sync.mine[&1].holder, 999);
        assert_eq!(sync.mine[&1].how.net, 7);
        assert_eq!(sync.mine[&1].holder_at, 555);
        let m = sync.mine[&2];
        assert_eq!(m.holder, 300);
        assert_eq!(m.how.net, 0);
        assert_eq!(m.how.bone, -4);
        assert_eq!(m.how.off, a.off);
        assert_eq!(m.how.rot, a.rot);
        assert_eq!(m.how.bits, 5);
        assert_eq!(m.how.order, 1);
        assert_eq!(m.holder_at, 0);
        assert_eq!(sync.mine[&3].holder, 42);

        let none = Attach {
            what: 999,
            to: 400,
            ..Attach::default()
        };
        sync.attached(&none);
        assert_eq!(sync.mine[&1].holder, 999);
        assert_eq!(sync.mine[&2].holder, 300);
        assert_eq!(sync.mine[&3].holder, 42);
    }

    #[test]
    fn reset_leave_hello_drop_copies_and_clear_mine() {
        let mut host = Mock::new();
        host.script_ticket = 99;
        let mut sync = PropSync::new();
        sync.active = true;
        sync.holds = true;
        sync.full = true;
        sync.broken = true;
        sync.hold_broken = true;
        sync.next_id = 9;
        sync.left_ticket = 3;
        sync.budget = 5.0;
        sync.budget_at = 10;
        sync.sum_at = 20;
        sync.sets = 1;
        sync.gones = 2;
        sync.got = 3;
        sync.made = 4;
        sync.failed = 5;
        sync.held = 6;
        sync.said = 7;
        sync.last = 8;
        sync.orphans.push(4);
        let mut m1 = Mine::default();
        m1.own.shared = true;
        let mut m2 = Mine::default();
        m2.own.shared = false;
        sync.mine.insert(1, m1);
        sync.mine.insert(2, m2);
        let mut t_hit = Theirs {
            ticket: 51,
            obj: 501,
            on: 777,
            ..Theirs::default()
        };
        t_hit.prop = prop(1, 7, 100, [0.0; 3]);
        sync.theirs.insert((1 << 16) | 7, t_hit);
        let mut t_zero = Theirs::default();
        t_zero.prop = prop(1, 8, 101, [0.0; 3]);
        sync.theirs.insert((1 << 16) | 8, t_zero);
        let mut t_other = Theirs {
            ticket: 50,
            obj: 500,
            on: 888,
            ..Theirs::default()
        };
        t_other.prop = prop(2, 9, 102, [0.0; 3]);
        sync.theirs.insert((2 << 16) | 9, t_other);

        sync.reset(&mut host);
        assert!(!sync.active);
        assert!(!sync.holds);
        assert!(sync.theirs.is_empty());
        assert_eq!(sync.orphans, vec![4, 51, 50]);
        assert_eq!(host.deleted, vec![501, 500]);
        assert_eq!(host.blobs.len(), 0);
        assert!(!sync.mine[&1].own.shared);
        assert!(!sync.mine[&2].own.shared);
        assert_eq!(sync.mine.len(), 2);
        assert!(sync.full);
        assert!(sync.broken);
        assert!(sync.hold_broken);
        assert_eq!(sync.next_id, 9);
        assert_eq!(sync.left_ticket, 3);
        assert_eq!(sync.budget, 5.0);
        assert_eq!(sync.budget_at, 10);
        assert_eq!(sync.sum_at, 20);
        assert_eq!(sync.sets, 1);
        assert_eq!(sync.gones, 2);
        assert_eq!(sync.got, 3);
        assert_eq!(sync.made, 4);
        assert_eq!(sync.failed, 5);
        assert_eq!(sync.held, 6);
        assert_eq!(sync.said, 7);
        assert_eq!(sync.last, 8);

        let mut host = Mock::new();
        let mut sync = PropSync::new();
        sync.active = true;
        sync.mine.insert(1, Mine::default());
        sync.theirs.insert(
            5,
            Theirs {
                ticket: 70,
                obj: 700,
                ..Theirs::default()
            },
        );
        sync.hello(&mut host);
        assert!(!sync.active);
        assert!(sync.theirs.is_empty());
        assert_eq!(sync.mine.len(), 1);
        assert_eq!(sync.orphans, vec![70]);
        assert_eq!(host.deleted, vec![700]);
        assert_eq!(host.blobs, vec![(KIND_HELLO_PROPS, vec![KNOWS_HELD])]);

        let mut host = Mock::new();
        host.script_ticket = 99;
        let mut sync = PropSync::new();
        sync.active = true;
        let mut m = Mine::default();
        m.own.shared = true;
        sync.mine.insert(1, m);
        sync.theirs.insert(
            5,
            Theirs {
                ticket: 71,
                obj: 701,
                ..Theirs::default()
            },
        );
        sync.leave(&mut host);
        assert!(!sync.active);
        assert!(!sync.holds);
        assert!(sync.mine.is_empty());
        assert!(sync.theirs.is_empty());
        assert_eq!(sync.left_ticket, 99);
        assert_eq!(sync.orphans, vec![71]);
        assert_eq!(host.deleted, vec![701]);
        assert!(host.blobs.is_empty());
    }

    #[test]
    fn on_blob_hello_props_sets_flags_and_logs() {
        let mut host = Mock::new();
        let mut sync = PropSync::new();
        sync.mine.insert(1, Mine::default());
        assert!(!sync.on_blob(&mut host, 99, &[1], 1000));
        assert!(!sync.active);
        assert!(sync.on_blob(&mut host, KIND_HELLO_PROPS, &[], 1000));
        assert!(sync.active);
        assert_eq!(sync.max, 0);
        assert!(!sync.holds);
        assert_eq!(sync.mine.len(), 1);
        assert!(sync.on_blob(&mut host, KIND_HELLO_PROPS, &[5], 1000));
        assert_eq!(sync.max, 5);
        assert!(!sync.holds);
        assert!(sync.on_blob(&mut host, KIND_HELLO_PROPS, &[7, 0], 1000));
        assert_eq!(sync.max, 7);
        assert!(!sync.holds);
        assert!(sync.on_blob(&mut host, KIND_HELLO_PROPS, &[7, 1], 1000));
        assert_eq!(sync.max, 7);
        assert!(sync.holds);
        assert!(sync.on_blob(&mut host, KIND_HELLO_PROPS, &[8, 0xFF, 9], 1000));
        assert_eq!(sync.max, 8);
        assert!(sync.holds);
        assert_eq!(
            host.logs,
            vec![
                "props: the server shares the props of scripts (up to 0 of ours)".to_string(),
                "props: the server shares the props of scripts (up to 5 of ours)".to_string(),
                "props: the server shares the props of scripts (up to 7 of ours)".to_string(),
                "props: the server shares the props of scripts (up to 7 of ours)".to_string(),
                "props: the server shares the props of scripts (up to 8 of ours)".to_string(),
            ]
        );
    }

    #[test]
    fn on_blob_prop_set_adds_updates_and_model_change() {
        let mut host = Mock::new();
        host.id = 1;
        let mut sync = PropSync::new();
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &[0u8; 36], 1000));
        assert_eq!(sync.got, 0);
        assert!(sync.theirs.is_empty());

        let mine = prop(1, 5, 0x10, [0.0; 3]);
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &shown(&mine), 1000));
        assert_eq!(sync.got, 0);
        assert!(sync.theirs.is_empty());

        let mut p = prop(2, 5, 0x1234, [1.0, 2.0, 3.0]);
        p.flags = HIDDEN;
        p.rot = [0.0, 0.0, 0.5];
        let body = shown(&p);
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &body, 1000));
        let key = (2u32 << 16) | 5;
        assert_eq!(sync.got, 1);
        let t = sync.theirs[&key];
        assert_eq!(t.prop, p);
        assert_eq!(t.glide.from, [p.pos[0], p.pos[1], p.pos[2], p.rot[0], p.rot[1], p.rot[2]]);
        assert_eq!(t.glide.to, t.glide.from);
        assert_eq!(t.glide.at, 0);
        assert!(t.glide.going);
        assert!(t.solid);
        assert_eq!(t.ticket, 0);
        assert_eq!(t.obj, 0);
        assert_eq!(t.on, 0);
        assert_eq!(t.tries, 0);

        let before = sync.theirs[&key];
        sync.theirs.get_mut(&key).unwrap().ticket = 7;
        sync.theirs.get_mut(&key).unwrap().obj = 70;
        sync.theirs.get_mut(&key).unwrap().on = 80;
        sync.theirs.get_mut(&key).unwrap().tries = 2;
        let mut p2 = p;
        p2.pos = [1.5, 2.0, 3.0];
        p2.rot = [0.0, 0.0, 3.0];
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &shown(&p2), 1100));
        assert_eq!(sync.got, 2);
        let t = sync.theirs[&key];
        assert_eq!(t.prop, p2);
        assert_eq!(t.obj, 70);
        assert_eq!(t.ticket, 7);
        assert_eq!(t.on, 80);
        assert_eq!(t.tries, 2);
        assert!(t.glide.going);
        assert_eq!(t.glide.at, 1100);
        assert_eq!(t.glide.from[0], before.glide.to[0]);
        assert_eq!(t.glide.to[0], 1.5);
        assert!((t.glide.from[5] - 0.5).abs() < 1e-5);
        assert!((t.glide.to[5] - 3.0).abs() < 1e-5);

        let mut p3 = p2;
        p3.pos = [200.0, 0.0, 0.0];
        p3.rot = [-1.0, 0.0, 0.0];
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &shown(&p3), 1120));
        let t = sync.theirs[&key];
        assert_eq!(sync.got, 3);
        assert_eq!(t.glide.from, [200.0, 0.0, 0.0, -1.0, 0.0, 0.0]);
        assert_eq!(t.glide.to, t.glide.from);
        assert_eq!(t.glide.at, 0);
        assert!(t.glide.going);

        let mut p_held = prop(2, 5, 0x1234, [200.5, 0.0, 0.0]);
        p_held.held = Held {
            net: 3,
            bone: 2,
            off: [0.1, 0.2, 0.3],
            rot: [0.0, 0.1, 0.0],
            bits: 1,
            order: 2,
        };
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &shown(&p_held), 2000));
        let t = sync.theirs[&key];
        assert_eq!(t.prop, p_held);
        assert_eq!(sync.got, 4);
        assert_eq!(t.glide.at, 2000);
        assert!(t.glide.going);
        let mut p_free = prop(2, 5, 0x1234, [200.6, 0.0, 0.0]);
        p_free.held = Held::default();
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &shown(&p_free), 2100));
        let t = sync.theirs[&key];
        assert_eq!(sync.got, 5);
        assert_eq!(t.prop, p_free);
        assert_eq!(t.glide.to, [200.6, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(t.glide.from, t.glide.to);
        assert_eq!(t.glide.at, 0);
        assert!(t.glide.going);

        sync.theirs.get_mut(&key).unwrap().ticket = 44;
        sync.theirs.get_mut(&key).unwrap().obj = 444;
        sync.theirs.get_mut(&key).unwrap().on = 55;
        sync.theirs.get_mut(&key).unwrap().tries = 2;
        sync.theirs.get_mut(&key).unwrap().shown_flags = NO_COLLISION;
        let p_new = prop(2, 5, 0x9999, [4.0, 5.0, 6.0]);
        assert!(sync.on_blob(&mut host, KIND_PROP_SET, &shown(&p_new), 3000));
        assert_eq!(sync.got, 6);
        assert_eq!(sync.orphans, vec![44]);
        assert_eq!(host.deleted, vec![444]);
        assert_eq!(sync.theirs.len(), 1);
        let t = sync.theirs[&key];
        assert_eq!(t.prop, p_new);
        assert_eq!(t.ticket, 0);
        assert_eq!(t.obj, 0);
        assert_eq!(t.on, 0);
        assert_eq!(t.tries, 0);
        assert_eq!(t.shown_flags, 0);
        assert!(t.solid);
        assert_eq!(t.glide.to, [4.0, 5.0, 6.0, 0.0, 0.0, 0.0]);
        assert_eq!(t.glide.from, t.glide.to);
        assert!(t.glide.going);
    }

    #[test]
    fn on_blob_prop_gone_refused_drops_and_ignores_malformed() {
        let mut host = Mock::new();
        host.id = 1;
        let mut sync = PropSync::new();
        assert!(sync.on_blob(&mut host, KIND_PROP_GONE, &[0, 0, 1], 1000));
        assert!(sync.theirs.is_empty());
        assert!(sync.orphans.is_empty());

        let mut m = Mine::default();
        m.own.shared = true;
        sync.mine.insert(3, m);
        assert!(sync.on_blob(&mut host, KIND_PROP_GONE, &gone(1, 3), 5000));
        assert!(!sync.mine[&3].own.shared);
        assert_eq!(sync.mine[&3].own.not_before, 10_000);
        assert!(sync.mine.contains_key(&3));
        assert!(sync.on_blob(&mut host, KIND_PROP_GONE, &gone(1, 4), 5000));
        assert_eq!(sync.mine.len(), 1);

        let key = (2u32 << 16) | 9;
        let mut t = Theirs {
            ticket: 60,
            obj: 600,
            on: 123,
            ..Theirs::default()
        };
        t.prop = prop(2, 9, 50, [0.0; 3]);
        sync.theirs.insert(key, t);
        assert!(sync.on_blob(&mut host, KIND_PROP_GONE, &gone(2, 9), 6000));
        assert!(sync.theirs.is_empty());
        assert_eq!(sync.orphans, vec![60]);
        assert_eq!(host.deleted, vec![600]);
        assert!(sync.on_blob(&mut host, KIND_PROP_GONE, &gone(2, 9), 6000));
        assert_eq!(sync.orphans, vec![60]);
        assert_eq!(host.deleted, vec![600]);
    }

    fn mine_at(r: Object, id: u16, model: u64) -> Mine {
        let mut m = Mine {
            r#ref: r,
            ..Mine::default()
        };
        m.own.said.id = id;
        m.own.said.model = model;
        m
    }

    #[test]
    fn step_mine_budget_accrual_and_empty_return() {
        let mut host = Mock::new();
        let mut sync = PropSync::new();
        sync.budget = 0.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1010);
        assert!((sync.budget - 0.2).abs() < 1e-5);
        assert_eq!(sync.budget_at, 1010);
        sync.step_mine(&mut host, ME, 1020);
        assert!((sync.budget - 0.4).abs() < 1e-5);
        assert_eq!(sync.budget_at, 1020);
        sync.budget = 19.5;
        sync.step_mine(&mut host, ME, 1120);
        assert_eq!(sync.budget, 20.0);
        assert_eq!(sync.budget_at, 1120);
        sync.budget = 0.0;
        sync.step_mine(&mut host, ME, 1210);
        assert!((sync.budget - 1.8).abs() < 1e-4);
        assert!(host.coord_calls.is_empty());
        assert!(host.read_calls.is_empty());
        assert!(host.blobs.is_empty());
    }

    #[test]
    fn step_gates_my_id_and_broken_mine_skip() {
        let mut host = Mock::new();
        host.id = -1;
        let mut sync = PropSync::new();
        sync.active = true;
        sync.mine.insert(1, mine_at(100, 1, 5));
        sync.orphans.push(4);
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.sets = 1;
        sync.step(&mut host, ME, 120_000);
        assert_eq!(sync.budget, 1.0);
        assert_eq!(sync.budget_at, 1000);
        assert_eq!(sync.sum_at, 0);
        assert_eq!(sync.orphans, vec![4]);
        assert!(!host.result_calls.contains(&4));
        assert!(host.logs.is_empty());
        assert!(host.read_calls.is_empty());

        let mut host = Mock::new();
        host.id = 1;
        host.reads.insert(100, Err(()));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.broken = true;
        sync.sets = 1;
        sync.mine.insert(1, mine_at(100, 1, 5));
        sync.step(&mut host, ME, 60_000);
        assert!(host.read_calls.is_empty());
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "props: ours 1 (1 told, 0 gone), others' 0 (0 told, 0 made, 0 failed, 0 attached)"
        );
        assert_eq!(sync.said, 1);
        assert_eq!(sync.sum_at, 60_000);
        assert_eq!(sync.mine.len(), 1);
    }

    #[test]
    fn step_mine_sends_order_budget_and_wrap() {
        let mut host = Mock::new();
        host.id = 1;
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 4;
        for (id, model) in [(10u16, 111u64), (20, 122), (30, 133), (40, 144)] {
            sync.mine.insert(id, mine_at(100 + id as u64, id, model));
            host.reads.insert(100 + id as u64, Ok(raw([0.0; 3])));
        }
        for (now, id, first) in [
            (1000u64, 10u16, true),
            (1100, 20, true),
            (1200, 30, true),
            (1300, 40, true),
        ] {
            sync.budget = 1.0;
            sync.budget_at = now;
            sync.step_mine(&mut host, ME, now);
            assert_eq!(sync.last, id);
            if first {
                assert_eq!(sync.sets, match id {
                    10 => 1,
                    20 => 2,
                    30 => 3,
                    _ => 4,
                });
            }
        }
        assert_eq!(host.blobs.len(), 4);
        assert_eq!(sync.sets, 4);
        assert_eq!(host.blobs[0].0, KIND_PROP_SET);
        assert_eq!(
            host.blobs[0].1,
            propshare::write_set(&Prop {
                id: 10,
                model: 111,
                pos: [0.0; 3],
                ..Prop::default()
            })
        );
        assert_eq!(host.blobs[1].1, propshare::write_set(&Prop {
            id: 20,
            model: 122,
            pos: [0.0; 3],
            ..Prop::default()
        }));
        assert_eq!(host.blobs[3].1, propshare::write_set(&Prop {
            id: 40,
            model: 144,
            pos: [0.0; 3],
            ..Prop::default()
        }));
        assert_eq!(
            host.logs,
            vec![
                "props: #10 (0x000000000000006F) shared".to_string(),
                "props: #20 (0x000000000000007A) shared".to_string(),
                "props: #30 (0x0000000000000085) shared".to_string(),
                "props: #40 (0x0000000000000090) shared".to_string(),
            ]
        );
        for id in [10u16, 20, 30, 40] {
            assert!(sync.mine[&id].own.shared);
            assert_eq!(sync.mine[&id].own.said.pos, [0.0; 3]);
        }
        assert_eq!(sync.budget, 0.0);

        sync.budget = 1.0;
        sync.budget_at = 1400;
        sync.step_mine(&mut host, ME, 1400);
        assert_eq!(host.blobs.len(), 4);
        assert_eq!(sync.sets, 4);
        assert_eq!(sync.budget, 1.0);
        assert_eq!(sync.last, 40);

        for id in [10u16, 20, 30, 40] {
            host.reads.insert(100 + id as u64, Ok(raw([1.0, 0.0, 0.0])));
        }
        sync.budget = 1.0;
        sync.budget_at = 1500;
        sync.step_mine(&mut host, ME, 1500);
        assert_eq!(host.blobs.len(), 5);
        assert_eq!(sync.sets, 5);
        assert_eq!(sync.last, 10);
        assert_eq!(host.logs.len(), 4);
        assert_eq!(
            host.blobs[4].1,
            propshare::write_set(&Prop {
                id: 10,
                model: 111,
                pos: [1.0, 0.0, 0.0],
                ..Prop::default()
            })
        );
        sync.budget = 1.0;
        sync.budget_at = 1600;
        sync.step_mine(&mut host, ME, 1600);
        assert_eq!(host.blobs.len(), 6);
        assert_eq!(sync.sets, 6);
        assert_eq!(sync.last, 20);
        assert_eq!(host.logs.len(), 4);
        assert_eq!(sync.mine[&10].own.said.pos, [1.0, 0.0, 0.0]);
        assert_eq!(sync.mine[&20].own.said.pos, [1.0, 0.0, 0.0]);
        assert_eq!(sync.mine[&30].own.said.pos, [0.0; 3]);
    }

    #[test]
    fn step_mine_full_cap_logs_once() {
        let mut host = Mock::new();
        host.reads.insert(100, Ok(raw([0.0; 3])));
        host.reads.insert(200, Ok(raw([0.0; 3])));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 1;
        sync.mine.insert(1, mine_at(100, 1, 0xAA));
        sync.mine.insert(2, mine_at(200, 2, 0xBB));
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert!(sync.full);
        assert_eq!(sync.sets, 1);
        assert_eq!(sync.last, 1);
        assert!(sync.mine[&1].own.shared);
        assert!(!sync.mine[&2].own.shared);
        assert_eq!(
            host.logs,
            vec![
                "props: #1 (0x00000000000000AA) shared".to_string(),
                "props: this server takes 1 props of one player: the others stay in this game"
                    .to_string(),
            ]
        );
        assert_eq!(host.blobs.len(), 1);

        sync.budget = 1.0;
        sync.budget_at = 1600;
        sync.step_mine(&mut host, ME, 1600);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(sync.sets, 1);
        assert_eq!(host.blobs.len(), 1);

        let mut host = Mock::new();
        host.reads.insert(300, Ok(raw([0.0; 3])));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 0;
        sync.mine.insert(3, mine_at(300, 3, 7));
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert!(sync.full);
        assert_eq!(sync.sets, 0);
        assert!(host.blobs.is_empty());
        assert_eq!(
            host.logs,
            vec!["props: this server takes 0 props of one player: the others stay in this game"
                .to_string()]
        );
    }

    #[test]
    fn step_mine_gone_forget_attached_and_missing_props() {
        let mut host = Mock::new();
        host.reads.insert(
            500,
            Ok(Raw {
                exists: true,
                attached: true,
                visible: true,
                no_collision: false,
                pos: [0.0; 3],
                rot: [0.0; 3],
            }),
        );
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 4;
        let mut m = mine_at(500, 5, 50);
        m.own.shared = true;
        sync.mine.insert(5, m);
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert_eq!(host.blobs, vec![(KIND_PROP_GONE, vec![5, 0])]);
        assert_eq!(sync.gones, 1);
        assert_eq!(sync.sets, 0);
        assert!(sync.mine.contains_key(&5));
        assert!(!sync.mine[&5].own.shared);

        host.reads.insert(500, Ok(Raw::default()));
        sync.budget = 1.0;
        sync.budget_at = 2000;
        sync.step_mine(&mut host, ME, 2000);
        assert!(!sync.mine.contains_key(&5));
        assert_eq!(sync.gones, 1);
        assert_eq!(host.blobs.len(), 1);

        let mut host = Mock::new();
        host.reads.insert(600, Ok(Raw::default()));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 4;
        let mut m = mine_at(600, 6, 60);
        m.own.shared = true;
        sync.mine.insert(6, m);
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert!(sync.mine.is_empty());
        assert_eq!(sync.gones, 1);
        assert_eq!(host.blobs, vec![(KIND_PROP_GONE, vec![6, 0])]);
    }

    #[test]
    fn step_mine_read_fault_latches_and_stops() {
        let mut host = Mock::new();
        host.reads.insert(100, Err(()));
        host.reads.insert(200, Ok(raw([0.0; 3])));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 4;
        sync.mine.insert(1, mine_at(100, 1, 11));
        sync.mine.insert(2, mine_at(200, 2, 22));
        sync.budget = 0.0;
        sync.budget_at = 0;
        sync.step_mine(&mut host, ME, 1000);
        assert!(sync.broken);
        assert_eq!(sync.budget, 20.0);
        assert_eq!(sync.budget_at, 1000);
        assert_eq!(host.read_calls, vec![100]);
        assert!(host.blobs.is_empty());
        assert_eq!(sync.sets, 0);
        assert_eq!(sync.mine.len(), 2);
        assert_eq!(
            host.logs,
            vec![
                "props: reading a prop faulted (guarded): the props of our scripts stay in this game"
                    .to_string()
            ]
        );
    }

    #[test]
    fn step_mine_holder_net_cadence_and_attached_gone() {
        let mut host = Mock::new();
        host.reads.insert(
            500,
            Ok(Raw {
                exists: true,
                attached: true,
                visible: true,
                no_collision: false,
                pos: [1.0, 0.0, 0.0],
                rot: [0.0; 3],
            }),
        );
        host.networked.push(Networked {
            entity: 600,
            net: 65538,
        });
        host.attached.insert((500, 600));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.holds = true;
        sync.max = 10;
        let mut m = mine_at(500, 5, 777);
        m.holder = 600;
        sync.mine.insert(5, m);
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert_eq!(sync.mine[&5].how.net, 2);
        assert_eq!(sync.mine[&5].holder_at, 1250);
        assert!(sync.mine[&5].own.shared);
        assert_eq!(sync.mine[&5].own.said.held.net, 2);
        assert_eq!(host.attached_calls, vec![(500, 600)]);
        assert_eq!(host.coord_calls, vec![ME]);
        assert_eq!(host.blobs.len(), 1);
        assert_eq!(
            host.blobs[0],
            (
                KIND_PROP_SET,
                propshare::write_set(&Prop {
                    id: 5,
                    model: 777,
                    pos: [1.0, 0.0, 0.0],
                    held: Held {
                        net: 2,
                        ..Held::default()
                    },
                    ..Prop::default()
                })
            )
        );
        assert_eq!(
            host.logs,
            vec!["props: #5 (0x0000000000000309) shared".to_string()]
        );

        sync.budget = 1.0;
        sync.budget_at = 1100;
        sync.step_mine(&mut host, ME, 1100);
        assert_eq!(sync.mine[&5].how.net, 2);
        assert_eq!(sync.mine[&5].holder_at, 1250);
        assert_eq!(host.attached_calls.len(), 1);
        assert_eq!(host.blobs.len(), 1);

        sync.budget = 1.0;
        sync.budget_at = 1250;
        sync.step_mine(&mut host, ME, 1250);
        assert_eq!(sync.mine[&5].how.net, 2);
        assert_eq!(sync.mine[&5].holder_at, 1500);
        assert_eq!(host.attached_calls.len(), 2);
        assert_eq!(host.blobs.len(), 1);

        host.attached.clear();
        sync.budget = 1.0;
        sync.budget_at = 1500;
        sync.step_mine(&mut host, ME, 1500);
        assert_eq!(sync.mine[&5].how.net, 0);
        assert_eq!(sync.mine[&5].holder_at, 1750);
        assert_eq!(host.attached_calls.len(), 3);
        assert!(!sync.mine[&5].own.shared);
        assert!(sync.mine.contains_key(&5));
        assert_eq!(sync.gones, 1);
        assert_eq!(host.blobs.len(), 2);
        assert_eq!(host.blobs[1], (KIND_PROP_GONE, vec![5, 0]));
    }

    #[test]
    fn step_mine_holder_skips_nonfinite_absent_false_and_invalid() {
        let mut host = Mock::new();
        host.reads.insert(
            600,
            Ok(Raw {
                exists: true,
                attached: true,
                visible: true,
                ..Raw::default()
            }),
        );
        host.networked.push(Networked {
            entity: 700,
            net: 9,
        });
        host.attached.insert((600, 700));
        let mut sync = PropSync::new();
        sync.active = true;
        sync.holds = true;
        sync.max = 10;
        let m = Mine {
            r#ref: 600,
            holder: 700,
            how: Held {
                net: 5,
                off: [f32::NAN, 0.0, 0.0],
                ..Held::default()
            },
            ..Mine::default()
        };
        sync.mine.insert(6, m);
        sync.step_mine(&mut host, ME, 2000);
        assert_eq!(sync.mine[&6].holder_at, 2250);
        assert_eq!(sync.mine[&6].how.net, 0);
        assert!(host.attached_calls.is_empty());

        let mut host = Mock::new();
        host.reads.insert(
            600,
            Ok(Raw {
                exists: true,
                attached: true,
                visible: true,
                ..Raw::default()
            }),
        );
        let mut sync = PropSync::new();
        sync.holds = true;
        let m = Mine {
            r#ref: 600,
            holder: 700,
            how: Held {
                net: 5,
                ..Held::default()
            },
            ..Mine::default()
        };
        sync.mine.insert(6, m);
        sync.step_mine(&mut host, ME, 1000);
        assert_eq!(host.attached_calls, vec![(600, 700)]);
        assert_eq!(sync.mine[&6].how.net, 0);
        assert_eq!(sync.mine[&6].holder_at, 1250);

        let mut host = Mock::new();
        host.reads.insert(
            700,
            Ok(Raw {
                exists: true,
                attached: true,
                visible: true,
                ..Raw::default()
            }),
        );
        let mut sync = PropSync::new();
        sync.holds = false;
        let m = Mine {
            r#ref: 700,
            holder: 800,
            how: Held {
                net: 5,
                ..Held::default()
            },
            ..Mine::default()
        };
        sync.mine.insert(7, m);
        sync.step_mine(&mut host, ME, 3000);
        assert!(host.attached_calls.is_empty());
        assert_eq!(sync.mine[&7].holder_at, 0);
        assert_eq!(sync.mine[&7].how.net, 5);
        assert!(!sync.mine[&7].own.shared);

        let mut host = Mock::new();
        host.reads.insert(
            700,
            Ok(Raw {
                exists: true,
                attached: true,
                visible: true,
                ..Raw::default()
            }),
        );
        let mut sync = PropSync::new();
        sync.holds = true;
        let m = Mine {
            r#ref: 700,
            holder: 0,
            how: Held {
                net: 5,
                ..Held::default()
            },
            ..Mine::default()
        };
        sync.mine.insert(7, m);
        sync.step_mine(&mut host, ME, 3000);
        assert!(host.attached_calls.is_empty());
        assert_eq!(sync.mine[&7].holder_at, 0);
        assert_eq!(sync.mine[&7].how.net, 5);
        assert!(!sync.mine[&7].own.shared);
    }

    #[test]
    fn step_mine_born_flags_and_distance_gate_sharing() {
        let mut host = Mock::new();
        host.reads.insert(
            800,
            Ok(Raw {
                exists: true,
                attached: false,
                visible: false,
                no_collision: true,
                pos: [0.0, 300.0, 0.0],
                rot: [0.0; 3],
            }),
        );
        let mut sync = PropSync::new();
        sync.active = true;
        sync.max = 10;
        let mut m = mine_at(800, 8, 0xABC);
        m.born = HIDDEN;
        sync.mine.insert(8, m);
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert!(!sync.mine[&8].own.shared);
        assert!(host.blobs.is_empty());
        assert_eq!(sync.budget, 1.0);
        assert_eq!(host.coord_calls, vec![ME]);
        assert_eq!(sync.mine[&8].own.said.flags, 0);

        host.reads.insert(
            800,
            Ok(Raw {
                exists: true,
                attached: false,
                visible: false,
                no_collision: true,
                pos: [3.0, 4.0, 0.0],
                rot: [0.0; 3],
            }),
        );
        sync.budget = 1.0;
        sync.budget_at = 1000;
        sync.step_mine(&mut host, ME, 1000);
        assert!(sync.mine[&8].own.shared);
        assert_eq!(sync.mine[&8].own.said.flags, 2);
        assert_eq!(sync.budget, 0.0);
        assert_eq!(host.coord_calls, vec![ME, ME]);
        assert_eq!(host.blobs.len(), 1);
        assert_eq!(
            host.blobs[0],
            (
                KIND_PROP_SET,
                propshare::write_set(&Prop {
                    id: 8,
                    flags: NO_COLLISION,
                    model: 0xABC,
                    pos: [3.0, 4.0, 0.0],
                    ..Prop::default()
                })
            )
        );
        assert_eq!(
            host.logs,
            vec!["props: #8 (0x0000000000000ABC) shared".to_string()]
        );
    }

    #[test]
    fn dress_visible_and_collision_flags() {
        let mut host = Mock::new();
        let mut sync = PropSync::new();
        let mut t = Theirs {
            obj: 100,
            ..Theirs::default()
        };
        t.prop = prop(1, 2, 3, [0.0; 3]);
        sync.dress(&mut host, &mut t);
        assert!(host.visible_calls.is_empty());
        assert!(host.collision_calls.is_empty());
        assert_eq!(t.shown_flags, 0);

        t.prop.flags = HIDDEN;
        sync.dress(&mut host, &mut t);
        assert_eq!(host.visible_calls, vec![(100, false)]);
        assert!(host.collision_calls.is_empty());
        assert_eq!(t.shown_flags, HIDDEN);

        sync.dress(&mut host, &mut t);
        assert_eq!(host.visible_calls.len(), 1);
        assert_eq!(t.shown_flags, HIDDEN);

        t.prop.flags = HIDDEN | NO_COLLISION;
        sync.dress(&mut host, &mut t);
        assert_eq!(host.visible_calls.len(), 1);
        assert_eq!(host.collision_calls, vec![(100, false)]);
        assert_eq!(t.shown_flags, HIDDEN | NO_COLLISION);

        t.prop.flags = NO_COLLISION;
        sync.dress(&mut host, &mut t);
        assert_eq!(host.visible_calls, vec![(100, false), (100, true)]);
        assert_eq!(host.collision_calls.len(), 1);
        assert_eq!(t.shown_flags, NO_COLLISION);

        t.prop.flags = 0;
        t.prop.held.net = 5;
        sync.dress(&mut host, &mut t);
        assert_eq!(host.visible_calls.len(), 2);
        assert_eq!(host.collision_calls.len(), 1);
        assert_eq!(t.shown_flags, NO_COLLISION);

        t.prop.held.net = 0;
        sync.dress(&mut host, &mut t);
        assert_eq!(host.visible_calls.len(), 2);
        assert_eq!(host.collision_calls, vec![(100, false), (100, true)]);
        assert_eq!(t.shown_flags, 0);
    }

    fn held_prop() -> Prop {
        let mut p = prop(3, 7, 0x55, [0.0; 3]);
        p.held = Held {
            net: 5,
            bone: 12,
            off: [0.1, 0.2, 0.3],
            rot: [1.0, 2.0, 3.0],
            bits: 1,
            order: 2,
        };
        p
    }

    #[test]
    fn hold_attach_log_reuse_and_faults() {
        let mut host = Mock::new();
        let mut sync = PropSync::new();
        let h = held_prop().held;
        let mut t = Theirs {
            obj: 100,
            ..Theirs::default()
        };
        t.prop = held_prop();
        assert!(sync.hold(&mut host, &mut t, 500, 1000));
        assert_eq!(t.on, 500);
        assert_eq!(t.shown_held, h);
        assert_eq!(t.shown_flags, NO_COLLISION);
        assert_eq!(t.held_at, 2000);
        assert_eq!(sync.held, 1);
        assert_eq!(host.puts.len(), 1);
        assert_eq!(host.puts[0].0, 100);
        assert_eq!(host.puts[0].1, 500);
        assert_eq!(host.puts[0].2, h);
        assert!(host.takes.is_empty());
        assert!(host.visible_calls.is_empty());
        assert_eq!(host.collision_calls, vec![(100, false)]);
        assert_eq!(
            host.logs,
            vec!["props: #7 of player 3 is held by 5 (bone 12)".to_string()]
        );

        assert!(sync.hold(&mut host, &mut t, 500, 1500));
        assert_eq!(host.puts.len(), 1);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(sync.held, 1);
        assert_eq!(t.held_at, 2000);

        assert!(sync.hold(&mut host, &mut t, 500, 2500));
        assert_eq!(t.held_at, 3500);
        assert_eq!(host.attached_calls, vec![(100, 500)]);
        assert_eq!(host.takes, vec![100]);
        assert_eq!(host.puts.len(), 2);
        assert_eq!(sync.held, 2);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(host.collision_calls.len(), 2);
        assert_eq!(t.on, 500);
        assert_eq!(t.shown_flags, NO_COLLISION);

        assert!(sync.hold(&mut host, &mut t, 600, 4000));
        assert_eq!(host.takes.len(), 2);
        assert_eq!(host.puts.len(), 3);
        assert_eq!(host.puts[2].1, 600);
        assert_eq!(sync.held, 3);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "props: #7 of player 3 is held by 5 (bone 12)"
        );
        assert_eq!(t.on, 600);

        let mut host = Mock::new();
        host.attached.insert((100, 500));
        let mut sync = PropSync::new();
        let mut t = Theirs {
            obj: 100,
            on: 500,
            shown_held: h,
            shown_flags: NO_COLLISION,
            ..Theirs::default()
        };
        t.prop = held_prop();
        assert!(sync.hold(&mut host, &mut t, 500, 1000));
        assert_eq!(host.attached_calls, vec![(100, 500)]);
        assert!(host.puts.is_empty());
        assert!(host.takes.is_empty());
        assert_eq!(t.held_at, 2000);
        assert_eq!(t.shown_flags, NO_COLLISION);
        assert_eq!(sync.held, 0);
        assert!(host.logs.is_empty());
        assert!(host.collision_calls.is_empty());

        let mut host = Mock::new();
        host.take_ok = false;
        let mut sync = PropSync::new();
        let mut t = Theirs {
            obj: 100,
            on: 500,
            ..Theirs::default()
        };
        t.prop = held_prop();
        assert!(!sync.hold(&mut host, &mut t, 500, 1000));
        assert!(sync.hold_broken);
        assert_eq!(t.on, 500);
        assert_eq!(t.shown_held, Held::default());
        assert_eq!(t.held_at, 2000);
        assert_eq!(sync.held, 0);
        assert_eq!(host.takes, vec![100]);
        assert!(host.puts.is_empty());
        assert!(host.visible_calls.is_empty());
        assert!(host.collision_calls.is_empty());
        assert_eq!(
            host.logs,
            vec![
                "props: attaching a prop faulted (guarded): the ones others hold are not shown"
                    .to_string()
            ]
        );

        let mut host = Mock::new();
        host.put_ok = false;
        let mut sync = PropSync::new();
        let mut t = Theirs {
            obj: 100,
            ..Theirs::default()
        };
        t.prop = held_prop();
        assert!(!sync.hold(&mut host, &mut t, 500, 1000));
        assert!(sync.hold_broken);
        assert_eq!(t.on, 0);
        assert_eq!(t.shown_held, Held::default());
        assert_eq!(sync.held, 0);
        assert_eq!(host.puts.len(), 1);
        assert!(host.takes.is_empty());
        assert!(host.collision_calls.is_empty());
        assert!(!sync.hold(&mut host, &mut t, 500, 1500));
        assert_eq!(host.puts.len(), 2);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(t.held_at, 2500);
    }

    #[test]
    fn step_theirs_orphans_ticket_retry_and_rules() {
        let mut host = Mock::new();
        host.results.insert(1, (0, 0));
        host.results.insert(2, (1, 222));
        host.results.insert(3, (-1, 333));
        host.results.insert(4, (2, 444));
        let mut sync = PropSync::new();
        sync.orphans = vec![1, 2, 3, 4];
        sync.step_theirs(&mut host, 1000);
        assert_eq!(host.result_calls, vec![1, 2, 3, 4]);
        assert_eq!(host.deleted, vec![222, 444]);
        assert_eq!(sync.orphans, vec![1]);
        host.results.insert(1, (-1, 0));
        sync.step_theirs(&mut host, 1000);
        assert!(sync.orphans.is_empty());
        assert_eq!(host.deleted, vec![222, 444]);
        assert_eq!(host.result_calls, vec![1, 2, 3, 4, 1]);

        let mut host = Mock::new();
        host.results.insert(88, (0, 0));
        host.exists.insert(777, true);
        let mut sync = PropSync::new();
        let mut t = Theirs {
            ticket: 88,
            obj: 777,
            on: 555,
            shown_flags: 0,
            look_at: 5000,
            ..Theirs::default()
        };
        t.prop = prop(1, 1, 5, [0.0; 3]);
        t.prop.flags = HIDDEN;
        t.glide.going = true;
        t.glide.to = [5.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        sync.theirs.insert((1 << 16) | 1, t);
        sync.step_theirs(&mut host, 1000);
        let after = sync.theirs[&((1 << 16) | 1)];
        assert_eq!(host.result_calls, vec![88]);
        assert_eq!(after.ticket, 88);
        assert_eq!(after.obj, 777);
        assert_eq!(after.on, 555);
        assert_eq!(after.shown_flags, 0);
        assert!(after.glide.going);
        assert!(host.visible_calls.is_empty());
        assert!(host.coords_set.is_empty());
        assert!(host.takes.is_empty());
        assert!(host.logs.is_empty());

        let mut host = Mock::new();
        host.results.insert(50, (-1, 0));
        host.results.insert(51, (-1, 0));
        host.results.insert(52, (-1, 0));
        host.ask_queue.extend([51, 52]);
        let mut sync = PropSync::new();
        let mut t = Theirs::default();
        t.prop = prop(2, 3, 0xAB, [1.0, 2.0, 3.0]);
        t.prop.rot = [4.0, 5.0, 6.0];
        t.ticket = 50;
        sync.theirs.insert(1, t);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(sync.failed, 1);
        assert_eq!(sync.made, 0);
        assert_eq!(sync.theirs[&1].ticket, 0);
        assert_eq!(sync.theirs[&1].tries, 1);
        assert_eq!(sync.theirs[&1].ask_at, 31_000);
        assert!(host.asks.is_empty());
        sync.step_theirs(&mut host, 2000);
        assert!(host.asks.is_empty());
        assert_eq!(sync.theirs[&1].tries, 1);
        sync.step_theirs(&mut host, 31_000);
        assert_eq!(host.asks.len(), 1);
        assert_eq!(host.asks[0], (0xAB, [1.0, 2.0, 3.0], [4.0, 5.0, 6.0], true));
        assert_eq!(sync.theirs[&1].ticket, 51);
        assert_eq!(sync.theirs[&1].tries, 1);

        sync.step_theirs(&mut host, 31_000);
        assert_eq!(sync.failed, 2);
        assert_eq!(sync.theirs[&1].tries, 2);
        assert_eq!(sync.theirs[&1].ask_at, 61_000);
        sync.step_theirs(&mut host, 61_000);
        assert_eq!(sync.theirs[&1].ticket, 52);
        assert_eq!(host.asks.len(), 2);
        sync.step_theirs(&mut host, 61_000);
        assert_eq!(sync.failed, 3);
        assert_eq!(sync.theirs[&1].tries, 3);
        assert_eq!(sync.theirs[&1].ask_at, 91_000);
        sync.step_theirs(&mut host, 200_000);
        assert_eq!(host.asks.len(), 2);
        assert_eq!(sync.theirs[&1].ticket, 0);
        assert_eq!(sync.theirs[&1].tries, 3);
        assert_eq!(host.result_calls, vec![50, 51, 52]);
        assert!(host.logs.is_empty());

        let mut host = Mock::new();
        host.results.insert(999, (0, 0));
        let mut sync = PropSync::new();
        sync.orphans = vec![999];
        for (key, ticket) in [(1u32, 41i32), (2, 42), (3, 43)] {
            let mut t = Theirs {
                ticket,
                ..Theirs::default()
            };
            t.prop = prop(1, key as u16, 0, [0.0; 3]);
            sync.theirs.insert(key, t);
        }
        let mut t4 = Theirs::default();
        t4.prop = prop(1, 4, 9, [0.0; 3]);
        sync.theirs.insert(4, t4);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(host.result_calls.last(), Some(&43));
        assert!(host.asks.is_empty());
        sync.theirs.remove(&3);
        host.ask_queue.push_back(77);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(host.asks.len(), 1);
        assert_eq!(host.asks[0], (9, [0.0; 3], [0.0; 3], true));
        assert_eq!(sync.theirs[&4].ticket, 77);
        assert_eq!(sync.theirs[&4].solid, true);
    }

    #[test]
    fn step_theirs_ticket_success_dress_glide_and_existence() {
        let mut host = Mock::new();
        host.results.insert(77, (1, 777));
        host.exists.insert(777, true);
        let mut sync = PropSync::new();
        let key = (2u32 << 16) | 7;
        let mut t = Theirs {
            ticket: 77,
            tries: 2,
            solid: true,
            ..Theirs::default()
        };
        t.prop = prop(2, 7, 0xABC, [1.0, 2.0, 3.0]);
        t.prop.flags = HIDDEN;
        t.prop.rot = [0.0, 0.0, 1.0];
        sync.theirs.insert(key, t);

        sync.step_theirs(&mut host, 1000);
        assert_eq!(host.result_calls, vec![77]);
        assert_eq!(sync.made, 1);
        assert_eq!(sync.failed, 0);
        let t = sync.theirs[&key];
        assert_eq!(t.ticket, 0);
        assert_eq!(t.obj, 777);
        assert_eq!(t.tries, 0);
        assert_eq!(t.shown_flags, HIDDEN);
        assert_eq!(t.look_at, 2000);
        assert_eq!(t.glide.to, [1.0, 2.0, 3.0, 0.0, 0.0, 1.0]);
        assert_eq!(t.glide.from, t.glide.to);
        assert!(!t.glide.going);
        assert_eq!(host.visible_calls, vec![(777, false)]);
        assert!(host.collision_calls.is_empty());
        assert_eq!(host.coords_set, vec![(777, [1.0, 2.0, 3.0])]);
        assert_eq!(host.rot_set, vec![(777, [0.0, 0.0, 1.0])]);
        assert_eq!(
            host.logs,
            vec!["props: #7 of player 2 (0x0000000000000ABC) shown".to_string()]
        );
        assert!(host.asks.is_empty());
        assert_eq!(sync.theirs.len(), 1);

        sync.step_theirs(&mut host, 2000);
        assert_eq!(sync.theirs[&key].look_at, 3000);
        assert_eq!(host.coords_set.len(), 1);
        assert_eq!(host.visible_calls.len(), 1);
        assert_eq!(sync.made, 1);

        host.exists.insert(777, false);
        sync.step_theirs(&mut host, 3000);
        let t = sync.theirs[&key];
        assert_eq!(t.look_at, 4000);
        assert_eq!(t.obj, 0);
        assert_eq!(t.on, 0);
        assert_eq!(host.coords_set.len(), 1);
        assert_eq!(host.visible_calls.len(), 1);

        host.ask_queue.push_back(90);
        sync.step_theirs(&mut host, 3000);
        assert_eq!(host.asks.len(), 1);
        assert_eq!(host.asks[0], (0xABC, [1.0, 2.0, 3.0], [0.0, 0.0, 1.0], true));
        assert_eq!(sync.theirs[&key].ticket, 90);
    }

    #[test]
    fn step_theirs_holder_ask_and_limits() {
        let mut host = Mock::new();
        host.networked.push(Networked {
            entity: 888,
            net: 5,
        });
        host.coords.insert(888, [50.0, 60.0, 70.0]);
        host.ask_queue.push_back(33);
        let mut sync = PropSync::new();
        let key = (2u32 << 16) | 9;
        let mut t = Theirs::default();
        t.prop = prop(2, 9, 0x55, [1.0, 2.0, 3.0]);
        t.prop.rot = [4.0, 5.0, 6.0];
        t.prop.held.net = 5;
        sync.theirs.insert(key, t);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(
            host.asks,
            vec![(0x55, [50.0, 60.0, 70.0], [4.0, 5.0, 6.0], false)]
        );
        assert_eq!(sync.theirs[&key].ticket, 33);
        assert!(!sync.theirs[&key].solid);
        assert_eq!(host.coord_calls, vec![888]);

        let mut host = Mock::new();
        host.networked.push(Networked {
            entity: 900,
            net: 5,
        });
        host.coords.insert(900, [1.0, 1.0, 1.0]);
        host.put_ok = true;
        let mut sync = PropSync::new();
        let key = (2u32 << 16) | 10;
        let mut t = Theirs {
            obj: 910,
            look_at: 5000,
            ..Theirs::default()
        };
        t.prop = held_prop();
        t.prop.owner = 2;
        t.prop.id = 10;
        t.prop.held.net = 5;
        t.prop.held.bone = -4;
        t.prop.flags = HIDDEN;
        sync.theirs.insert(key, t);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(sync.held, 1);
        assert_eq!(sync.theirs[&key].on, 900);
        assert_eq!(sync.theirs[&key].shown_held, t.prop.held);
        assert_eq!(sync.theirs[&key].shown_flags, HIDDEN | NO_COLLISION);
        assert_eq!(host.visible_calls, vec![(910, false)]);
        assert_eq!(host.collision_calls, vec![(910, false), (910, false)]);
        assert_eq!(host.puts.len(), 1);
        assert_eq!(host.puts[0].0, 910);
        assert_eq!(host.puts[0].1, 900);
        assert_eq!(
            host.logs,
            vec!["props: #10 of player 2 is held by 5 (bone -4)".to_string()]
        );

        let mut host = Mock::new();
        host.networked.push(Networked {
            entity: 888,
            net: 5,
        });
        let mut sync = PropSync::new();
        sync.hold_broken = true;
        let key = (2u32 << 16) | 9;
        let mut t = Theirs {
            ticket: 61,
            obj: 661,
            on: 111,
            ..Theirs::default()
        };
        t.prop = held_prop();
        t.prop.held.net = 5;
        host.results.insert(61, (0, 0));
        sync.theirs.insert(key, t);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(sync.theirs[&key].ticket, 61);
        assert_eq!(sync.theirs[&key].obj, 661);
        assert!(host.deleted.is_empty());
        host.results.insert(61, (1, 661));
        sync.step_theirs(&mut host, 1000);
        assert_eq!(sync.theirs[&key].obj, 0);
        assert_eq!(sync.theirs[&key].ticket, 0);
        assert_eq!(host.deleted, vec![661]);
        assert_eq!(sync.made, 1);
        sync.step_theirs(&mut host, 2000);
        assert_eq!(host.deleted, vec![661]);
        assert_eq!(sync.theirs.len(), 1);
    }

    #[test]
    fn step_theirs_glide_takeoff_and_hold_fault() {
        let mut host = Mock::new();
        host.exists.insert(900, true);
        let mut sync = PropSync::new();
        let key = (2u32 << 16) | 9;
        let mut t = Theirs {
            obj: 900,
            look_at: 5000,
            ..Theirs::default()
        };
        t.prop = prop(2, 9, 0x66, [0.0; 3]);
        t.glide.going = true;
        t.glide.to = [10.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        sync.theirs.insert(key, t);
        sync.step_theirs(&mut host, 1000);
        assert_eq!(host.coords_set, vec![(900, [10.0, 0.0, 0.0])]);
        assert_eq!(host.rot_set, vec![(900, [0.0, 0.0, 0.0])]);
        assert!(!sync.theirs[&key].glide.going);
        assert!(host.visible_calls.is_empty());
        assert!(host.collision_calls.is_empty());

        sync.step_theirs(&mut host, 1060);
        assert_eq!(host.coords_set.len(), 1);
        assert_eq!(host.rot_set.len(), 1);

        {
            let t = sync.theirs.get_mut(&key).unwrap();
            t.glide = Glide {
                from: [0.0; 6],
                to: [10.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                at: 2000,
                going: true,
            };
        }
        sync.step_theirs(&mut host, 2060);
        assert_eq!(host.coords_set.len(), 2);
        assert_eq!(host.coords_set[1], (900, [5.0, 0.0, 0.0]));
        assert_eq!(host.rot_set.len(), 2);
        assert!(sync.theirs[&key].glide.going);
        sync.step_theirs(&mut host, 2120);
        assert_eq!(host.coords_set.len(), 3);
        assert_eq!(host.coords_set[2], (900, [10.0, 0.0, 0.0]));
        assert_eq!(host.rot_set.len(), 3);
        assert!(!sync.theirs[&key].glide.going);

        sync.theirs.get_mut(&key).unwrap().on = 700;
        sync.theirs.get_mut(&key).unwrap().look_at = 10_000;
        sync.step_theirs(&mut host, 4000);
        assert_eq!(host.takes, vec![900]);
        assert_eq!(sync.theirs[&key].on, 0);
        assert!(!sync.hold_broken);
        sync.step_theirs(&mut host, 4100);
        assert_eq!(host.takes, vec![900]);

        host.take_ok = false;
        {
            let t = sync.theirs.get_mut(&key).unwrap();
            t.on = 700;
            t.obj = 900;
            t.look_at = 20_000;
            t.glide = Glide {
                from: [0.0; 6],
                to: [2.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                at: 0,
                going: true,
            };
        }
        sync.step_theirs(&mut host, 4100);
        assert_eq!(host.takes, vec![900, 900]);
        assert_eq!(sync.theirs[&key].on, 0);
        assert!(sync.hold_broken);
        assert_eq!(
            host.logs,
            vec![
                "props: attaching a prop faulted (guarded): the ones others hold are not shown"
                    .to_string()
            ]
        );
        assert_eq!(host.coords_set.last(), Some(&(900, [2.0, 0.0, 0.0])));
        assert!(!sync.theirs[&key].glide.going);
    }

    #[test]
    fn step_summary_rules_and_id_gate() {
        let inert = Theirs {
            tries: 3,
            ..Theirs::default()
        };
        let mut host = Mock::new();
        host.id = 0;
        let mut sync = PropSync::new();
        sync.broken = true;
        sync.step(&mut host, ME, 59_999);
        assert_eq!(sync.sum_at, 0);
        assert!(host.logs.is_empty());

        sync.step(&mut host, ME, 60_000);
        assert_eq!(sync.sum_at, 60_000);
        assert!(host.logs.is_empty());

        sync.sets = 2;
        sync.gones = 1;
        sync.got = 3;
        sync.made = 4;
        sync.failed = 5;
        sync.held = 6;
        sync.mine.insert(1, Mine::default());
        sync.mine.insert(2, Mine::default());
        sync.theirs.insert((1 << 16) | 1, inert);
        sync.theirs.insert((1 << 16) | 2, inert);
        sync.theirs.insert((2 << 16) | 3, inert);
        sync.step(&mut host, ME, 120_000);
        assert_eq!(sync.sum_at, 120_000);
        assert_eq!(sync.said, 21);
        assert_eq!(
            host.logs,
            vec![
                "props: ours 2 (2 told, 1 gone), others' 3 (3 told, 4 made, 5 failed, 6 attached)"
                    .to_string()
            ]
        );
        sync.step(&mut host, ME, 179_999);
        assert_eq!(sync.sum_at, 120_000);
        assert_eq!(host.logs.len(), 1);
        sync.step(&mut host, ME, 180_000);
        assert_eq!(sync.sum_at, 180_000);
        assert_eq!(host.logs.len(), 1);
        sync.step(&mut host, ME, 239_999);
        assert_eq!(sync.sum_at, 180_000);
        sync.held = 7;
        sync.step(&mut host, ME, 240_000);
        assert_eq!(sync.sum_at, 240_000);
        assert_eq!(sync.said, 22);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "props: ours 2 (2 told, 1 gone), others' 3 (3 told, 4 made, 5 failed, 7 attached)"
        );

        let mut host = Mock::new();
        host.id = -1;
        let mut sync = PropSync::new();
        sync.broken = true;
        sync.sets = 1;
        sync.step(&mut host, ME, 120_000);
        assert_eq!(sync.sum_at, 0);
        assert!(host.logs.is_empty());
    }
}
