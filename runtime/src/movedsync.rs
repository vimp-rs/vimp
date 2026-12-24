use std::collections::BTreeMap;

use crate::moved::{self, apart, our_doing, Msg, Params, Phase, Say, Track, KIND_OBJ_MOVED, OBJECTS_MOVES};
use crate::propshare::{Glide, Prop};

pub const K_IS_ATTACHED: u64 = 0x40A6_3F48_1195_29C5;
pub const K_GET_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
pub const K_IS_MISSION: u64 = 0xB24B_442E_EC7E_6F09;
pub const K_LOOK_M: f32 = 40.0;
pub const K_SHOW_M: f32 = 80.0;
pub const K_MOST_RECS: usize = 1024;
pub const K_POOL_OBJECTS: i32 = 4;
pub const K_POOL_LIMIT: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteKind {
    Player,
    Vehicle,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remote {
    pub net: u16,
    pub left: bool,
    pub spawned: bool,
    pub kind: RemoteKind,
    pub ped: u64,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;
    fn pos_at(&mut self) -> i32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn is_ped_in_any_vehicle(&mut self, me: u64) -> bool;
    fn vehicle_ped_is_using(&mut self, me: u64) -> Option<u64>;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn pool_entries(&mut self, pool: i32, limit: usize) -> Vec<u64>;
    fn entity_pos(&mut self, entry: u64) -> Option<[f32; 3]>;
    fn ref_of(&mut self, entry: u64) -> Option<u64>;
    fn guarded_bool(&mut self, hash: u64, entity: u64) -> Option<bool>;
    fn model_of(&mut self, entity: u64) -> u32;
    fn turn_of(&mut self, entity: u64) -> Result<([f32; 3], bool), ()>;
    fn put(&mut self, entity: u64, p: [f32; 6]) -> bool;
    fn resolve_entity(&mut self, entity: u64) -> Option<u64>;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn remotes(&mut self) -> Vec<Remote>;
    fn remote_has_player(&mut self, net: u16) -> bool;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: String);
}

#[derive(Debug, Clone)]
pub struct Seen {
    pub r#ref: u64,
    pub model: u32,
    pub t: Track,
    pub skip: bool,
    pub look: u32,
}

impl Default for Seen {
    fn default() -> Self {
        Seen {
            r#ref: 0,
            model: 0,
            t: Track::default(),
            skip: false,
            look: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rec {
    pub m: Msg,
    pub on: u64,
    pub fresh: bool,
    pub glide: Glide,
    pub at: u64,
}

impl Default for Rec {
    fn default() -> Self {
        Rec {
            m: Msg::default(),
            on: 0,
            fresh: false,
            glide: Glide::default(),
            at: 0,
        }
    }
}

pub struct MovedSync {
    pub active: bool,
    pub broken: bool,
    pub seen: BTreeMap<u64, Seen>,
    pub recs: Vec<Rec>,
    pub look_at: u64,
    pub budget_at: u64,
    pub sum_at: u64,
    pub looks: u32,
    pub moving: i32,
    pub budget: f32,
    pub told: u32,
    pub got: u32,
    pub shown: u32,
    pub said: u32,
    pub k: Params,
    pub glide_params: crate::propshare::Params,
}

impl Default for MovedSync {
    fn default() -> Self {
        MovedSync {
            active: false,
            broken: false,
            seen: BTreeMap::new(),
            recs: Vec::new(),
            look_at: 0,
            budget_at: 0,
            sum_at: 0,
            looks: 0,
            moving: 0,
            budget: 0.0,
            told: 0,
            got: 0,
            shown: 0,
            said: 0,
            k: Params::default(),
            glide_params: crate::propshare::Params::default(),
        }
    }
}

fn as_prop(m: &Msg) -> Prop {
    Prop {
        pos: m.pos,
        rot: m.rot,
        ..Prop::default()
    }
}

fn still<H: Host>(host: &mut H, p: u64, s: &Seen) -> bool {
    s.r#ref != 0 && host.entity_exists(s.r#ref) && host.resolve_entity(s.r#ref) == Some(p)
}

fn rec_of_in(recs: &[Rec], k: &Params, model: u32, home: [f32; 3]) -> Option<usize> {
    recs.iter()
        .position(|r| r.m.model == model && apart(r.m.home, home) <= k.match_m)
}

fn nearest_other<H: Host>(host: &mut H, p: [f32; 3]) -> f32 {
    let mut best = 1e9f32;
    for rm in host.remotes() {
        if rm.left || !rm.spawned || !host.entity_exists(rm.ped) {
            continue;
        }
        match rm.kind {
            RemoteKind::Vehicle => {
                if !host.remote_has_player(rm.net) {
                    continue;
                }
            }
            RemoteKind::Player => {}
            RemoteKind::Other => continue,
        }
        let c = host.entity_coords(rm.ped);
        best = best.min(apart(c, p));
    }
    best
}

impl MovedSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fault<H: Host>(&mut self, host: &mut H, what: &str) {
        self.broken = true;
        host.log(format!(
            "moved: {} faulted (guarded): loose objects are not shared",
            what
        ));
    }

    pub fn reset<H: Host>(&mut self, host: &mut H) {
        self.active = false;
        self.recs.clear();
        let now = host.now_ms();
        for s in self.seen.values_mut() {
            s.t.settle(s.t.pos, now);
        }
    }

    pub fn answered<H: Host>(&mut self, host: &mut H, b: &[u8]) {
        self.active = !b.is_empty() && (b[0] & OBJECTS_MOVES) != 0;
        if self.active {
            host.log("moved: the server shares the loose objects players move".to_string());
        }
    }

    fn push_rec(&mut self) -> usize {
        if self.recs.len() >= K_MOST_RECS {
            self.recs.remove(0);
        }
        self.recs.push(Rec::default());
        self.recs.len() - 1
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, b: &[u8], now: u64) -> bool {
        if kind != KIND_OBJ_MOVED {
            return false;
        }
        if b.is_empty() {
            for i in 0..self.recs.len() {
                let on = self.recs[i].on;
                let home_m = self.recs[i].m.home;
                let Some(s) = self.seen.get(&on) else {
                    continue;
                };
                if !still(host, on, s) {
                    continue;
                }
                let turn = s.t.home_rot;
                let r = s.r#ref;
                let home = [
                    home_m[0], home_m[1], home_m[2], turn[0], turn[1], turn[2],
                ];
                if !host.put(r, home) {
                    self.fault(host, "putting an object back");
                    return true;
                }
                if let Some(s) = self.seen.get_mut(&on) {
                    s.t.settle(home_m, now);
                }
            }
            self.recs.clear();
            return true;
        }
        let Some(m) = moved::read(b) else {
            return true;
        };
        self.got = self.got.wrapping_add(1);
        let idx = match rec_of_in(&self.recs, &self.k, m.model, m.home) {
            Some(i) => i,
            None => self.push_rec(),
        };
        let here = self.recs[idx].on != 0;
        self.recs[idx].m = m;
        self.recs[idx].at = now;
        if here {
            self.recs[idx]
                .glide
                .move_to(&self.glide_params, &as_prop(&m), now);
        } else {
            self.recs[idx].glide.place(&as_prop(&m));
        }
        self.recs[idx].fresh = true;
        true
    }

    fn look<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        self.looks = self.looks.wrapping_add(1);
        let c = host.entity_coords(me);
        let mut us = c;
        let mut driving = false;
        let mut rides = false;
        if host.is_ped_in_any_vehicle(me) {
            let v = host.vehicle_ped_is_using(me).unwrap_or(0);
            driving = v != 0 && host.ped_in_seat(v, -1) == me;
            rides = !driving;
            if driving {
                us = host.entity_coords(v);
            }
        }
        let mut moving = 0i32;
        for p in host.pool_entries(K_POOL_OBJECTS, K_POOL_LIMIT) {
            let Some(at) = host.entity_pos(p) else {
                continue;
            };
            let d = apart(at, us);
            if !self.seen.contains_key(&p) {
                if d > K_SHOW_M {
                    continue;
                }
                let Some(r) = host.ref_of(p) else {
                    continue;
                };
                let mission = match host.guarded_bool(K_IS_MISSION, r) {
                    Some(v) => v,
                    None => {
                        self.fault(host, "IS_ENTITY_A_MISSION_ENTITY");
                        return;
                    }
                };
                let model = host.model_of(r);
                let mut s = Seen::default();
                s.r#ref = r;
                s.model = model;
                s.skip = mission || model == 0;
                s.t.first(at, now);
                self.seen.insert(p, s);
            }
            let look_no = self.looks;
            if let Some(s) = self.seen.get_mut(&p) {
                s.look = look_no;
            }
            let (skip, phase) = {
                let s = &self.seen[&p];
                (s.skip, s.t.phase)
            };
            if skip
                || (d > K_LOOK_M && phase != Phase::Ours && phase != Phase::New)
            {
                continue;
            }
            let mut rot = [0.0f32; 3];
            let wants = self.seen[&p].t.wants_turn(&self.k, at, now);
            if wants {
                let ok = {
                    let s = &self.seen[&p];
                    still(host, p, s)
                };
                if !ok {
                    if let Some(s) = self.seen.get_mut(&p) {
                        s.look = 0;
                    }
                    continue;
                }
                let r = self.seen[&p].r#ref;
                let (turned, attached) = match host.turn_of(r) {
                    Ok(v) => v,
                    Err(()) => {
                        self.fault(host, "reading an object");
                        return;
                    }
                };
                rot = turned;
                if attached {
                    if let Some(s) = self.seen.get_mut(&p) {
                        s.t.known = false;
                        s.t.settle(at, now);
                    }
                    continue;
                }
            }
            let was = self.seen[&p].t.phase;
            let k = self.k;
            let budget = &mut self.budget;
            let mut nearest: Option<f32> = None;
            let say = {
                let s = self.seen.get_mut(&p).unwrap();
                s.t.step(
                    &k,
                    at,
                    rot,
                    || {
                        !rides
                            && moving < k.most
                            && our_doing(
                                &k,
                                driving,
                                d,
                                *nearest.get_or_insert_with(|| nearest_other(host, at)),
                            )
                    },
                    budget,
                    now,
                )
            };
            if self.seen[&p].t.phase == Phase::Ours {
                moving += 1;
            }
            if say == Say::Nothing {
                continue;
            }
            let s = &self.seen[&p];
            let m = Msg {
                model: s.model,
                home: s.t.home,
                rest: say == Say::Rests,
                pos: at,
                rot,
            };
            host.send_blob(KIND_OBJ_MOVED, &moved::write(&m));
            self.told = self.told.wrapping_add(1);
            let idx = match rec_of_in(&self.recs, &self.k, m.model, m.home) {
                Some(i) => i,
                None => self.push_rec(),
            };
            self.recs[idx].m = m;
            self.recs[idx].on = p;
            self.recs[idx].fresh = false;
            self.recs[idx].glide.going = false;
            self.recs[idx].at = now;
            if was != Phase::Ours && self.told <= 40 {
                host.log(format!(
                    "moved: we moved 0x{:08X} of {:.1} {:.1} {:.1}; told",
                    m.model, m.home[0], m.home[1], m.home[2]
                ));
            }
        }
        self.moving = moving;
        let looks = self.looks;
        self.seen.retain(|_, s| s.look == looks);
        for i in 0..self.recs.len() {
            let on = self.recs[i].on;
            if on != 0 {
                let bad = match self.seen.get(&on) {
                    None => true,
                    Some(s) => s.model != self.recs[i].m.model,
                };
                if bad {
                    self.recs[i].on = 0;
                }
            }
            let r = self.recs[i];
            if r.on != 0
                || (apart(r.m.home, us) > K_SHOW_M && apart(r.m.pos, us) > K_SHOW_M)
            {
                continue;
            }
            let mut best = self.k.match_m;
            let mut found: u64 = 0;
            for (&p, s) in &self.seen {
                let d = apart(s.t.home, r.m.home);
                if !s.skip && s.model == r.m.model && d <= best {
                    best = d;
                    found = p;
                }
            }
            if found == 0 {
                continue;
            }
            self.recs[i].on = found;
            self.recs[i].glide.place(&as_prop(&r.m));
            self.recs[i].fresh = true;
        }
    }

    fn show<H: Host>(&mut self, host: &mut H, now: u64) {
        for i in 0..self.recs.len() {
            let on = self.recs[i].on;
            if on == 0 {
                continue;
            }
            if !self.seen.contains_key(&on) {
                continue;
            }
            if self.recs[i].fresh {
                self.recs[i].fresh = false;
                let known = self.seen[&on].t.known;
                if !known {
                    let ok = {
                        let s = &self.seen[&on];
                        still(host, on, s)
                    };
                    if ok {
                        let r = self.seen[&on].r#ref;
                        match host.turn_of(r) {
                            Ok((rot, _)) => {
                                if let Some(s) = self.seen.get_mut(&on) {
                                    s.t.home_rot = rot;
                                }
                            }
                            Err(()) => {
                                self.fault(host, "reading an object");
                                return;
                            }
                        }
                    }
                }
                let m = self.recs[i].m;
                if let Some(s) = self.seen.get_mut(&on) {
                    s.t.theirs(m.home, now);
                }
                self.shown = self.shown.wrapping_add(1);
            }
            if self.seen[&on].t.phase != Phase::Theirs {
                continue;
            }
            let is_gone = {
                let s = &self.seen[&on];
                !still(host, on, s)
            };
            if is_gone {
                self.seen.remove(&on);
                self.recs[i].on = 0;
                continue;
            }
            let r = self.recs[i];
            let (p, there) = r.glide.read(&self.glide_params, now);
            let entity = self.seen[&on].r#ref;
            if !host.put(entity, p) {
                self.fault(host, "putting an object where another game has it");
                return;
            }
            if there && (r.m.rest || now.wrapping_sub(r.at) >= self.k.silent_ms) {
                if let Some(s) = self.seen.get_mut(&on) {
                    s.t.settle(r.m.pos, now);
                }
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.active || self.broken || host.my_id() < 0 || host.pos_at() < 0 {
            return;
        }
        let elapsed = now.wrapping_sub(self.budget_at) as f32;
        self.budget = self.k.per_s.min(self.budget + self.k.per_s * elapsed / 1000.0);
        self.budget_at = now;
        self.show(host, now);
        if !self.broken && now >= self.look_at {
            self.look_at = now + if self.moving != 0 { self.k.send_ms } else { 200 };
            self.look(host, me, now);
        }
        if now.wrapping_sub(self.sum_at) < 60_000 {
            return;
        }
        self.sum_at = now;
        let total = self.told.wrapping_add(self.got);
        if total == self.said {
            return;
        }
        self.said = total;
        host.log(format!(
            "moved: {} told, {} heard, {} shown; {} kept, {} objects near",
            self.told,
            self.got,
            self.shown,
            self.recs.len(),
            self.seen.len()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const ME: u64 = 100;

    struct Mock {
        id: i32,
        now_ms: u64,
        pos_at: i32,
        coords: BTreeMap<u64, [f32; 3]>,
        in_vehicle: bool,
        using: Option<u64>,
        seats: BTreeMap<(u64, i32), u64>,
        pool: Vec<u64>,
        positions: BTreeMap<u64, Option<[f32; 3]>>,
        refs: BTreeMap<u64, Option<u64>>,
        missions: BTreeMap<u64, Option<bool>>,
        models: BTreeMap<u64, u32>,
        turns: BTreeMap<u64, Result<([f32; 3], bool), ()>>,
        put_ok: bool,
        puts: Vec<(u64, [f32; 6])>,
        resolve: BTreeMap<u64, Option<u64>>,
        exists: BTreeSet<u64>,
        remotes: Vec<Remote>,
        has_player: BTreeSet<u16>,
        blobs: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now_ms: 0,
                pos_at: 0,
                coords: BTreeMap::new(),
                in_vehicle: false,
                using: None,
                seats: BTreeMap::new(),
                pool: Vec::new(),
                positions: BTreeMap::new(),
                refs: BTreeMap::new(),
                missions: BTreeMap::new(),
                models: BTreeMap::new(),
                turns: BTreeMap::new(),
                put_ok: true,
                puts: Vec::new(),
                resolve: BTreeMap::new(),
                exists: BTreeSet::new(),
                remotes: Vec::new(),
                has_player: BTreeSet::new(),
                blobs: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn obj(&mut self, entry: u64, entity: u64, pos: [f32; 3], model: u32) {
            self.pool.push(entry);
            self.positions.insert(entry, Some(pos));
            self.refs.insert(entry, Some(entity));
            self.exists.insert(entity);
            self.models.insert(entity, model);
            self.resolve.remove(&entity);
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn now_ms(&mut self) -> u64 {
            self.now_ms
        }

        fn pos_at(&mut self) -> i32 {
            self.pos_at
        }

        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }

        fn is_ped_in_any_vehicle(&mut self, _me: u64) -> bool {
            self.in_vehicle
        }

        fn vehicle_ped_is_using(&mut self, _me: u64) -> Option<u64> {
            self.using
        }

        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }

        fn pool_entries(&mut self, pool: i32, limit: usize) -> Vec<u64> {
            if pool != K_POOL_OBJECTS {
                return Vec::new();
            }
            self.pool.iter().copied().take(limit).collect()
        }

        fn entity_pos(&mut self, entry: u64) -> Option<[f32; 3]> {
            self.positions.get(&entry).copied().flatten()
        }

        fn ref_of(&mut self, entry: u64) -> Option<u64> {
            self.refs.get(&entry).copied().flatten()
        }

        fn guarded_bool(&mut self, _hash: u64, entity: u64) -> Option<bool> {
            self.missions.get(&entity).copied().unwrap_or(Some(false))
        }

        fn model_of(&mut self, entity: u64) -> u32 {
            self.models.get(&entity).copied().unwrap_or(0)
        }

        fn turn_of(&mut self, entity: u64) -> Result<([f32; 3], bool), ()> {
            self.turns.get(&entity).copied().unwrap_or(Ok(([0.0; 3], false)))
        }

        fn put(&mut self, entity: u64, p: [f32; 6]) -> bool {
            self.puts.push((entity, p));
            self.put_ok
        }

        fn resolve_entity(&mut self, entity: u64) -> Option<u64> {
            self.resolve.get(&entity).copied().unwrap_or(Some(entity))
        }

        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }

        fn remotes(&mut self) -> Vec<Remote> {
            self.remotes.clone()
        }

        fn remote_has_player(&mut self, net: u16) -> bool {
            self.has_player.contains(&net)
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn msg(model: u32, home: [f32; 3], pos: [f32; 3], rest: bool) -> Msg {
        Msg {
            model,
            home,
            rest,
            pos,
            rot: [0.0; 3],
        }
    }

    #[test]
    fn answered_sets_active_and_reset_settles_seen() {
        let mut host = Mock::new();
        host.now_ms = 555;
        let mut sync = MovedSync::new();
        sync.answered(&mut host, &[]);
        assert!(!sync.active);
        sync.answered(&mut host, &[1]);
        assert!(!sync.active);
        assert!(host.logs.is_empty());
        sync.answered(&mut host, &[OBJECTS_MOVES]);
        assert!(sync.active);
        sync.answered(&mut host, &[OBJECTS_MOVES | 1, 9, 9]);
        assert!(sync.active);
        assert_eq!(
            host.logs,
            vec![
                "moved: the server shares the loose objects players move".to_string(),
                "moved: the server shares the loose objects players move".to_string(),
            ]
        );

        let mut s = Seen::default();
        s.t.phase = Phase::Ours;
        s.t.pos = [3.0, 4.0, 5.0];
        s.t.home = [1.0, 2.0, 3.0];
        sync.seen.insert(77, s);
        sync.recs.push(Rec::default());
        sync.broken = true;
        sync.reset(&mut host);
        assert!(!sync.active);
        assert!(sync.recs.is_empty());
        assert!(sync.broken);
        let after = &sync.seen[&77];
        assert_eq!(after.t.phase, Phase::New);
        assert_eq!(after.t.pos, [3.0, 4.0, 5.0]);
        assert_eq!(after.t.home, [1.0, 2.0, 3.0]);
        assert_eq!(after.t.still_at, 555);
    }

    #[test]
    fn on_blob_empty_returns_objects_home_and_faults_put() {
        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        assert!(!sync.on_blob(&mut host, 99, &[], 1000));
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &[0u8; 3], 1000));
        assert_eq!(sync.got, 0);
        assert!(sync.recs.is_empty());

        let mut s = Seen {
            r#ref: 500,
            model: 9,
            ..Seen::default()
        };
        s.t.home_rot = [0.5, 0.6, 0.7];
        s.t.phase = Phase::Ours;
        sync.seen.insert(1000, s);
        host.exists.insert(500);
        host.resolve.insert(500, Some(1000));
        let r = Rec {
            m: msg(9, [1.0, 2.0, 3.0], [4.0, 5.0, 6.0], false),
            on: 1000,
            fresh: false,
            glide: Glide::default(),
            at: 10,
        };
        sync.recs.push(r);
        sync.recs.push(Rec {
            on: 2000,
            ..Rec::default()
        });
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &[], 4000));
        assert_eq!(host.puts, vec![(500, [1.0, 2.0, 3.0, 0.5, 0.6, 0.7])]);
        assert!(sync.recs.is_empty());
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert_eq!(sync.seen[&1000].t.pos, [1.0, 2.0, 3.0]);
        assert_eq!(sync.seen[&1000].t.still_at, 4000);
        assert!(!sync.broken);

        let mut host = Mock::new();
        host.put_ok = false;
        host.exists.insert(500);
        host.resolve.insert(500, Some(1000));
        let mut sync = MovedSync::new();
        let mut s = Seen {
            r#ref: 500,
            ..Seen::default()
        };
        s.t.home_rot = [0.5, 0.0, 0.0];
        sync.seen.insert(1000, s);
        sync.recs.push(Rec {
            m: msg(9, [1.0, 0.0, 0.0], [0.0; 3], false),
            on: 1000,
            ..Rec::default()
        });
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &[], 5000));
        assert!(sync.broken);
        assert_eq!(sync.recs.len(), 1);
        assert_eq!(
            host.logs,
            vec![
                "moved: putting an object back faulted (guarded): loose objects are not shared"
                    .to_string()
            ]
        );

        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        let mut s = Seen {
            r#ref: 501,
            ..Seen::default()
        };
        s.t.phase = Phase::Ours;
        sync.seen.insert(1001, s);
        host.exists.insert(501);
        host.resolve.insert(501, Some(9999));
        sync.recs.push(Rec {
            m: msg(9, [1.0, 0.0, 0.0], [0.0; 3], false),
            on: 1001,
            ..Rec::default()
        });
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &[], 5000));
        assert!(host.puts.is_empty());
        assert!(sync.recs.is_empty());
        assert_eq!(sync.seen[&1001].t.phase, Phase::Ours);
    }

    #[test]
    fn on_blob_adds_updates_glides_and_caps_records() {
        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        let m1 = msg(0x1234, [10.0, 0.0, 0.0], [11.0, 0.0, 0.0], false);
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &moved::write(&m1), 1000));
        assert_eq!(sync.got, 1);
        assert_eq!(sync.recs.len(), 1);
        let r = sync.recs[0];
        assert_eq!(r.m, m1);
        assert_eq!(r.on, 0);
        assert!(r.fresh);
        assert_eq!(r.at, 1000);
        assert!(r.glide.going);
        assert_eq!(r.glide.from, [11.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(r.glide.to, r.glide.from);
        assert_eq!(r.glide.at, 0);

        let m2 = msg(0x1234, [10.5, 0.0, 0.0], [11.5, 0.0, 0.0], true);
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &moved::write(&m2), 1100));
        assert_eq!(sync.got, 2);
        assert_eq!(sync.recs.len(), 1);
        let r = sync.recs[0];
        assert_eq!(r.m, m2);
        assert_eq!(r.glide.to, [11.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(r.glide.at, 0);
        assert_eq!(r.glide.from, r.glide.to);
        assert!(r.fresh);

        sync.recs[0].on = 777;
        let m3 = msg(0x1234, [10.5, 0.0, 0.0], [11.8, 0.0, 0.0], false);
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &moved::write(&m3), 1200));
        let r = sync.recs[0];
        assert_eq!(sync.got, 3);
        assert_eq!(r.m, m3);
        assert_eq!(r.on, 777);
        assert_eq!(r.glide.at, 1200);
        assert_eq!(r.glide.from[0], 11.5);
        assert!((r.glide.to[0] - 11.8).abs() < 1e-5);
        assert!(r.glide.going);
        assert!(r.fresh);

        let m4 = msg(0x1234, [10.5, 0.0, 0.0], [200.0, 0.0, 0.0], false);
        assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &moved::write(&m4), 1300));
        let r = sync.recs[0];
        assert_eq!(r.glide.from, [200.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(r.glide.to, r.glide.from);
        assert_eq!(r.glide.at, 0);
        assert!(r.glide.going);

        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        for i in 1..=(K_MOST_RECS + 2) {
            let m = msg(i as u32, [i as f32 * 10.0, 0.0, 0.0], [0.0; 3], false);
            assert!(sync.on_blob(&mut host, KIND_OBJ_MOVED, &moved::write(&m), 1000));
        }
        assert_eq!(sync.recs.len(), K_MOST_RECS);
        assert_eq!(sync.recs[0].m.model, 3);
        assert_eq!(sync.recs[K_MOST_RECS - 1].m.model, (K_MOST_RECS + 2) as u32);
        assert_eq!(sync.got, K_MOST_RECS as u32 + 2);
    }

    fn ready_obj(host: &mut Mock, entry: u64, entity: u64, pos: [f32; 3], model: u32) {
        host.obj(entry, entity, pos, model);
        host.resolve.insert(entity, Some(entry));
    }

    #[test]
    fn look_new_stands_moves_sends_and_rests() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [2.0, 0.0, 0.0], 5);
        host.turns.insert(200, Ok(([0.0, 0.0, 0.5], false)));
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        assert_eq!(sync.looks, 1);
        let s = &sync.seen[&1000];
        assert_eq!(s.r#ref, 200);
        assert_eq!(s.model, 5);
        assert!(!s.skip);
        assert_eq!(s.look, 1);
        assert_eq!(s.t.phase, Phase::New);
        assert_eq!(s.t.home, [2.0, 0.0, 0.0]);
        assert_eq!(s.t.home_rot, [0.0; 3]);
        assert!(host.blobs.is_empty());
        assert_eq!(sync.moving, 0);

        host.turns.insert(200, Ok(([0.1, 0.2, 0.3], false)));
        sync.look(&mut host, ME, 2000);
        let s = &sync.seen[&1000];
        assert_eq!(s.t.phase, Phase::Stands);
        assert!(s.t.known);
        assert_eq!(s.t.home_rot, [0.1, 0.2, 0.3]);
        assert!(host.blobs.is_empty());

        host.positions.insert(1000, Some([2.1, 0.0, 0.0]));
        host.turns.insert(200, Ok(([0.1, 0.2, 1.5], false)));
        sync.look(&mut host, ME, 2100);
        let s = &sync.seen[&1000];
        assert_eq!(s.t.phase, Phase::Ours);
        assert_eq!(s.t.still_at, 2100);
        assert_eq!(sync.moving, 1);
        assert_eq!(sync.told, 1);
        assert_eq!(host.blobs.len(), 1);
        assert_eq!(host.blobs[0].0, KIND_OBJ_MOVED);
        let expected = moved::write(&Msg {
            model: 5,
            home: [2.0, 0.0, 0.0],
            rest: false,
            pos: [2.1, 0.0, 0.0],
            rot: [0.1, 0.2, 1.5],
        });
        assert_eq!(host.blobs[0].1, expected);
        assert_eq!(sync.recs.len(), 1);
        let r = sync.recs[0];
        assert_eq!(r.m.model, 5);
        assert_eq!(r.on, 1000);
        assert!(!r.fresh);
        assert!(!r.glide.going);
        assert_eq!(r.at, 2100);
        assert_eq!(
            host.logs,
            vec!["moved: we moved 0x00000005 of 2.0 0.0 0.0; told".to_string()]
        );
        assert_eq!(sync.budget, 19.0);

        sync.look(&mut host, ME, 2700);
        assert_eq!(sync.told, 2);
        assert_eq!(host.blobs.len(), 2);
        let expected = moved::write(&Msg {
            model: 5,
            home: [2.0, 0.0, 0.0],
            rest: true,
            pos: [2.1, 0.0, 0.0],
            rot: [0.1, 0.2, 1.5],
        });
        assert_eq!(host.blobs[1].1, expected);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        assert_eq!(sync.recs[0].at, 2700);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(sync.moving, 0);
    }

    #[test]
    fn look_skips_far_and_skipped_objects_and_prunes_missing() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [81.0, 0.0, 0.0], 5);
        ready_obj(&mut host, 1001, 201, [10.0, 0.0, 0.0], 6);
        host.missions.insert(201, Some(true));
        ready_obj(&mut host, 1002, 202, [5.0, 0.0, 0.0], 0);
        let mut sync = MovedSync::new();
        sync.look(&mut host, ME, 1000);
        assert!(!sync.seen.contains_key(&1000));
        assert!(sync.seen[&1001].skip);
        assert_eq!(sync.seen[&1001].look, 1);
        assert!(sync.seen[&1002].skip);
        assert_eq!(sync.seen[&1002].look, 1);

        sync.look(&mut host, ME, 2000);
        assert_eq!(sync.seen[&1001].t.phase, Phase::New);
        assert_eq!(sync.seen[&1002].t.phase, Phase::New);
        assert!(host.blobs.is_empty());

        host.positions.insert(1001, Some([10.0, 0.0, 0.0]));
        host.positions.insert(1002, None);
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.seen.len(), 1);
        assert!(sync.seen.contains_key(&1001));

        host.pool.clear();
        ready_obj(&mut host, 1003, 203, [5.0, 0.0, 0.0], 7);
        sync.look(&mut host, ME, 2200);
        assert!(sync.seen.contains_key(&1003));
        assert!(!sync.seen.contains_key(&1001));
    }

    #[test]
    fn look_skips_existing_stand_object_beyond_look_range() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [50.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.look(&mut host, ME, 1000);
        assert!(sync.seen.contains_key(&1000));
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        sync.look(&mut host, ME, 2000);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        host.turns.insert(200, Err(()));
        sync.look(&mut host, ME, 3000);
        assert!(!sync.broken);
        assert_eq!(sync.seen[&1000].look, 3);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        assert!(host.logs.is_empty());
    }

    #[test]
    fn look_guards_mission_ref_and_turn_faults() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [2.0, 0.0, 0.0], 5);
        host.missions.insert(200, None);
        let mut sync = MovedSync::new();
        sync.look(&mut host, ME, 1000);
        assert!(sync.broken);
        assert!(sync.seen.is_empty());
        assert_eq!(
            host.logs,
            vec![
                "moved: IS_ENTITY_A_MISSION_ENTITY faulted (guarded): loose objects are not shared"
                    .to_string()
            ]
        );

        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [2.0, 0.0, 0.0], 5);
        host.turns.insert(200, Err(()));
        let mut sync = MovedSync::new();
        sync.look(&mut host, ME, 1000);
        assert!(!sync.broken);
        sync.look(&mut host, ME, 2000);
        assert!(sync.broken);
        assert_eq!(
            host.logs,
            vec!["moved: reading an object faulted (guarded): loose objects are not shared"
                .to_string()]
        );
    }

    #[test]
    fn look_still_rejects_reused_place_and_attached_restarts_stand() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [2.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.look(&mut host, ME, 1000);
        assert!(sync.seen.contains_key(&1000));
        host.resolve.insert(200, Some(9999));
        sync.look(&mut host, ME, 2000);
        assert!(!sync.seen.contains_key(&1000));
        assert!(host.blobs.is_empty());

        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [2.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        host.turns.insert(200, Ok(([1.0, 2.0, 3.0], true)));
        host.positions.insert(1000, Some([2.2, 0.0, 0.0]));
        sync.look(&mut host, ME, 2100);
        let s = &sync.seen[&1000];
        assert_eq!(s.t.phase, Phase::New);
        assert!(!s.t.known);
        assert_eq!(s.t.pos, [2.2, 0.0, 0.0]);
        assert_eq!(s.t.still_at, 2100);
        assert!(host.blobs.is_empty());

        host.turns.insert(200, Ok(([0.5, 0.0, 0.0], false)));
        sync.look(&mut host, ME, 2500);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        sync.look(&mut host, ME, 3100);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        assert_eq!(sync.seen[&1000].t.home_rot, [0.5, 0.0, 0.0]);
    }

    #[test]
    fn look_driving_uses_vehicle_position_and_rides_do_not_send() {
        let mut host = Mock::new();
        host.in_vehicle = true;
        host.using = Some(500);
        host.seats.insert((500, -1), ME);
        host.coords.insert(500, [0.0, 0.0, 0.0]);
        host.coords.insert(ME, [100.0, 0.0, 0.0]);
        ready_obj(&mut host, 1000, 200, [5.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        host.positions.insert(1000, Some([5.5, 0.0, 0.0]));
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Ours);
        assert_eq!(sync.told, 1);
        assert_eq!(host.blobs.len(), 1);

        let mut host = Mock::new();
        host.in_vehicle = true;
        host.using = Some(500);
        host.seats.insert((500, -1), 0);
        ready_obj(&mut host, 1000, 200, [1.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        host.positions.insert(1000, Some([1.5, 0.0, 0.0]));
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert!(host.blobs.is_empty());
        assert_eq!(sync.told, 0);
    }

    #[test]
    fn look_nearest_other_blocks_when_player_is_closer() {
        let mut host = Mock::new();
        host.in_vehicle = true;
        host.using = Some(500);
        host.seats.insert((500, -1), ME);
        host.coords.insert(500, [0.0, 0.0, 0.0]);
        host.remotes.push(Remote {
            net: 7,
            left: false,
            spawned: true,
            kind: RemoteKind::Player,
            ped: 400,
        });
        host.exists.insert(400);
        host.coords.insert(400, [5.05, 0.0, 0.0]);
        ready_obj(&mut host, 1000, 200, [5.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Stands);
        host.positions.insert(1000, Some([5.5, 0.0, 0.0]));
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert!(host.blobs.is_empty());

        let mut host = Mock::new();
        host.in_vehicle = true;
        host.using = Some(500);
        host.seats.insert((500, -1), ME);
        host.coords.insert(500, [0.0, 0.0, 0.0]);
        host.remotes.push(Remote {
            net: 7,
            left: false,
            spawned: true,
            kind: RemoteKind::Vehicle,
            ped: 400,
        });
        host.exists.insert(400);
        host.coords.insert(400, [5.05, 0.0, 0.0]);
        ready_obj(&mut host, 1000, 200, [5.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        host.positions.insert(1000, Some([5.5, 0.0, 0.0]));
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Ours);
        assert_eq!(host.blobs.len(), 1);

        let mut host = Mock::new();
        host.has_player.insert(7);
        let mut remotes = vec![
            Remote {
                net: 7,
                left: false,
                spawned: true,
                kind: RemoteKind::Vehicle,
                ped: 400,
            },
            Remote {
                net: 8,
                left: false,
                spawned: true,
                kind: RemoteKind::Player,
                ped: 401,
            },
            Remote {
                net: 9,
                left: true,
                spawned: true,
                kind: RemoteKind::Player,
                ped: 402,
            },
            Remote {
                net: 10,
                left: false,
                spawned: false,
                kind: RemoteKind::Player,
                ped: 403,
            },
            Remote {
                net: 11,
                left: false,
                spawned: true,
                kind: RemoteKind::Other,
                ped: 404,
            },
        ];
        host.remotes = remotes.clone();
        for p in [400, 401, 402, 403, 404] {
            host.exists.insert(p);
            host.coords.insert(p, [10.0, 0.0, 0.0]);
        }
        host.coords.insert(400, [1.0, 0.0, 0.0]);
        host.coords.insert(401, [0.5, 0.0, 0.0]);
        assert_eq!(nearest_other(&mut host, [0.0; 3]), 0.5);
        host.exists.remove(&401);
        assert_eq!(nearest_other(&mut host, [0.0; 3]), 1.0);
        host.has_player.remove(&7);
        assert_eq!(nearest_other(&mut host, [0.0; 3]), 1e9);
        remotes.clear();
        host.remotes = remotes;
    }

    #[test]
    fn look_logs_only_first_forty_tolds() {
        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        sync.budget = 1000.0;
        sync.k.most = 100;
        for i in 0..45u64 {
            ready_obj(&mut host, 1000 + i, 200 + i, [1.0, 0.0, 0.0], 5 + i as u32);
        }
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        for i in 0..45u64 {
            host.positions.insert(1000 + i, Some([1.5, 0.0, 0.0]));
        }
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.told, 45);
        assert_eq!(host.blobs.len(), 45);
        assert_eq!(host.logs.len(), 40);
        assert!(host.logs[39].starts_with("moved: we moved 0x"));
        assert!(host.logs[39].ends_with("of 1.0 0.0 0.0; told"));
        assert_eq!(sync.moving, 45);
        assert_eq!(sync.seen.len(), 45);
    }

    #[test]
    fn look_reassociates_records_with_nearest_seen_object() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [2.0, 0.0, 0.0], 5);
        ready_obj(&mut host, 1001, 201, [2.4, 0.0, 0.0], 5);
        ready_obj(&mut host, 1002, 202, [2.3, 0.0, 0.0], 6);
        host.missions.insert(202, Some(true));
        let mut sync = MovedSync::new();
        sync.budget = 20.0;
        sync.look(&mut host, ME, 1000);
        sync.look(&mut host, ME, 2000);
        for e in [1000u64, 1001, 1002] {
            assert_eq!(sync.seen[&e].t.phase, if e == 1002 { Phase::New } else { Phase::Stands });
        }
        sync.recs.push(Rec {
            m: msg(5, [2.3, 0.0, 0.0], [3.0, 0.0, 0.0], false),
            on: 0,
            fresh: false,
            glide: Glide::default(),
            at: 0,
        });
        sync.recs.push(Rec {
            m: msg(9, [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], false),
            on: 1001,
            fresh: false,
            glide: Glide::default(),
            at: 0,
        });
        sync.recs.push(Rec {
            m: msg(5, [200.0, 0.0, 0.0], [200.0, 0.0, 0.0], false),
            on: 0,
            fresh: false,
            glide: Glide::default(),
            at: 0,
        });
        sync.look(&mut host, ME, 2100);
        assert_eq!(sync.recs[0].on, 1001);
        assert!(sync.recs[0].fresh);
        assert!(sync.recs[0].glide.going);
        assert_eq!(sync.recs[0].glide.to, [3.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(sync.recs[0].glide.from, sync.recs[0].glide.to);
        assert_eq!(sync.recs[0].glide.at, 0);
        assert_eq!(sync.recs[1].on, 0);
        assert!(!sync.recs[1].fresh);
        assert_eq!(sync.recs[2].on, 0);
        assert!(!sync.recs[2].fresh);

        let mut sync = MovedSync::new();
        sync.seen.insert(
            50,
            Seen {
                r#ref: 999,
                model: 4,
                skip: false,
                look: 1,
                t: Track::default(),
            },
        );
        sync.recs.push(Rec {
            m: msg(5, [0.0; 3], [0.0; 3], false),
            on: 50,
            ..Rec::default()
        });
        sync.recs.push(Rec {
            m: msg(8, [0.0; 3], [0.0; 3], false),
            on: 50,
            ..Rec::default()
        });
        let mut host = Mock::new();
        sync.look(&mut host, ME, 1000);
        assert_eq!(sync.seen.len(), 1);
        assert_eq!(sync.recs[0].on, 0);
        assert_eq!(sync.recs[1].on, 0);
        assert!(!sync.recs[0].fresh);
        assert!(!sync.recs[1].fresh);
    }

    #[test]
    fn show_fresh_reads_home_rotation_places_and_settles() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [3.0, 0.0, 0.0], 5);
        host.turns.insert(200, Ok(([0.2, 0.3, 0.4], false)));
        let mut sync = MovedSync::new();
        sync.seen.insert(
            1000,
            Seen {
                r#ref: 200,
                model: 5,
                t: Track::default(),
                skip: false,
                look: 1,
            },
        );
        let mut r = Rec {
            m: msg(5, [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], false),
            on: 1000,
            fresh: true,
            at: 1000,
            ..Rec::default()
        };
        r.glide.place(&as_prop(&r.m));
        sync.recs.push(r);

        sync.show(&mut host, 1500);
        assert_eq!(sync.seen[&1000].t.home_rot, [0.2, 0.3, 0.4]);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Theirs);
        assert!(sync.seen[&1000].t.known);
        assert_eq!(sync.seen[&1000].t.home, [2.0, 0.0, 0.0]);
        assert_eq!(sync.seen[&1000].t.heard_at, 1500);
        assert_eq!(sync.shown, 1);
        assert!(!sync.recs[0].fresh);
        assert_eq!(host.puts, vec![(200, [3.0, 0.0, 0.0, 0.0, 0.0, 0.0])]);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Theirs);

        sync.show(&mut host, 3600);
        assert_eq!(host.puts.len(), 2);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert_eq!(sync.seen[&1000].t.pos, [3.0, 0.0, 0.0]);
        assert_eq!(sync.seen[&1000].t.still_at, 3600);
        assert_eq!(sync.shown, 1);

        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [3.0, 0.0, 0.0], 5);
        host.turns.insert(200, Ok(([0.2, 0.3, 0.4], false)));
        let mut sync = MovedSync::new();
        let mut s = Seen {
            r#ref: 200,
            model: 5,
            ..Seen::default()
        };
        s.t.known = true;
        s.t.home_rot = [9.0, 9.0, 9.0];
        sync.seen.insert(1000, s);
        let mut r = Rec {
            m: msg(5, [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], true),
            on: 1000,
            fresh: true,
            at: 1000,
            ..Rec::default()
        };
        r.glide.place(&as_prop(&r.m));
        sync.recs.push(r);
        sync.show(&mut host, 1500);
        assert_eq!(sync.seen[&1000].t.home_rot, [9.0, 9.0, 9.0]);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert_eq!(sync.seen[&1000].t.still_at, 1500);
        assert_eq!(sync.shown, 1);
    }

    #[test]
    fn show_glides_interpolates_and_handles_gone_and_faults() {
        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [3.0, 0.0, 0.0], 5);
        let mut sync = MovedSync::new();
        let mut s = Seen {
            r#ref: 200,
            model: 5,
            ..Seen::default()
        };
        s.t.phase = Phase::Theirs;
        s.t.known = true;
        sync.seen.insert(1000, s);
        let mut r = Rec {
            m: msg(5, [2.0, 0.0, 0.0], [4.0, 0.0, 0.0], false),
            on: 1000,
            fresh: false,
            at: 1000,
            ..Rec::default()
        };
        r.glide = Glide {
            from: [3.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            to: [4.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            at: 2000,
            going: true,
        };
        sync.recs.push(r);
        sync.show(&mut host, 2060);
        assert_eq!(host.puts.len(), 1);
        assert!((host.puts[0].1[0] - 3.5).abs() < 1e-4);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Theirs);
        sync.show(&mut host, 2120);
        assert_eq!(host.puts.len(), 2);
        assert_eq!(host.puts[1].1, [4.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(sync.seen[&1000].t.phase, Phase::Theirs);
        sync.recs[0].m.rest = true;
        sync.show(&mut host, 2120);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert_eq!(sync.seen[&1000].t.pos, [4.0, 0.0, 0.0]);

        host.resolve.insert(200, Some(9999));
        let puts = host.puts.len();
        sync.seen.get_mut(&1000).unwrap().t.phase = Phase::Theirs;
        sync.show(&mut host, 2200);
        assert!(!sync.seen.contains_key(&1000));
        assert_eq!(sync.recs[0].on, 0);
        assert_eq!(host.puts.len(), puts);

        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [3.0, 0.0, 0.0], 5);
        host.turns.insert(200, Err(()));
        let mut sync = MovedSync::new();
        sync.seen.insert(1000, Seen { r#ref: 200, model: 5, ..Seen::default() });
        let mut r = Rec {
            m: msg(5, [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], false),
            on: 1000,
            fresh: true,
            ..Rec::default()
        };
        r.glide.place(&as_prop(&r.m));
        sync.recs.push(r);
        sync.show(&mut host, 1000);
        assert!(sync.broken);
        assert!(!sync.recs[0].fresh);
        assert_eq!(sync.shown, 0);
        assert_eq!(sync.seen[&1000].t.phase, Phase::New);
        assert_eq!(
            host.logs,
            vec!["moved: reading an object faulted (guarded): loose objects are not shared"
                .to_string()]
        );

        let mut host = Mock::new();
        ready_obj(&mut host, 1000, 200, [3.0, 0.0, 0.0], 5);
        host.put_ok = false;
        let mut sync = MovedSync::new();
        let mut s = Seen {
            r#ref: 200,
            model: 5,
            ..Seen::default()
        };
        s.t.phase = Phase::Theirs;
        sync.seen.insert(1000, s);
        sync.recs.push(r);
        sync.show(&mut host, 1000);
        assert!(sync.broken);
        assert_eq!(
            host.logs,
            vec![
                "moved: putting an object where another game has it faulted (guarded): loose objects are not shared"
                    .to_string()
            ]
        );
    }

    #[test]
    fn step_gates_budget_cadence_and_summary() {
        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        sync.budget_at = 0;
        sync.budget = 0.0;
        sync.step(&mut host, ME, 1000);
        assert_eq!(sync.budget, 0.0);
        sync.active = true;
        sync.broken = true;
        sync.step(&mut host, ME, 1000);
        assert_eq!(sync.budget, 0.0);
        sync.broken = false;
        host.id = -1;
        sync.step(&mut host, ME, 1000);
        assert_eq!(sync.budget, 0.0);
        host.id = 1;
        host.pos_at = -1;
        sync.step(&mut host, ME, 1000);
        assert_eq!(sync.budget, 0.0);

        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        sync.active = true;
        sync.budget_at = 0;
        sync.budget = 0.0;
        sync.step(&mut host, ME, 500);
        assert_eq!(sync.budget, 10.0);
        assert_eq!(sync.budget_at, 500);
        sync.step(&mut host, ME, 1000);
        assert_eq!(sync.budget, 20.0);
        sync.budget = 19.5;
        sync.step(&mut host, ME, 1100);
        assert_eq!(sync.budget, 20.0);
        assert_eq!(sync.budget_at, 1100);
        sync.budget = 0.0;
        sync.budget_at = 1100;
        sync.step(&mut host, ME, 1200);
        assert!((sync.budget - 2.0).abs() < 1e-4);
        assert_eq!(sync.look_at, 1400);
        assert_eq!(sync.looks, 3);
        assert_eq!(sync.moving, 0);

        let mut host = Mock::new();
        host.pos_at = 0;
        let mut sync = MovedSync::new();
        sync.active = true;
        sync.look_at = 0;
        sync.budget_at = 1000;
        sync.budget = 20.0;
        sync.step(&mut host, ME, 1000);
        assert_eq!(sync.looks, 1);
        assert_eq!(sync.look_at, 1200);
        sync.step(&mut host, ME, 1100);
        assert_eq!(sync.looks, 1);
        sync.step(&mut host, ME, 1200);
        assert_eq!(sync.looks, 2);
        assert_eq!(sync.look_at, 1400);
        sync.moving = 1;
        sync.step(&mut host, ME, 1400);
        assert_eq!(sync.looks, 3);
        assert_eq!(sync.moving, 0);
        assert_eq!(sync.look_at, 1500);

        let mut host = Mock::new();
        let mut sync = MovedSync::new();
        sync.active = true;
        sync.look_at = 1_000_000;
        sync.budget_at = 59_000;
        sync.budget = 20.0;
        sync.sum_at = 0;
        sync.step(&mut host, ME, 59_999);
        assert_eq!(sync.sum_at, 0);
        assert!(host.logs.is_empty());
        sync.step(&mut host, ME, 60_000);
        assert_eq!(sync.sum_at, 60_000);
        assert!(host.logs.is_empty());
        sync.told = 2;
        sync.got = 1;
        sync.shown = 3;
        sync.step(&mut host, ME, 119_999);
        assert_eq!(sync.sum_at, 60_000);
        assert!(host.logs.is_empty());
        sync.budget_at = 119_999;
        sync.budget = 20.0;
        sync.step(&mut host, ME, 120_000);
        assert_eq!(sync.sum_at, 120_000);
        assert_eq!(sync.said, 3);
        assert_eq!(
            host.logs,
            vec!["moved: 2 told, 1 heard, 3 shown; 0 kept, 0 objects near".to_string()]
        );
        sync.step(&mut host, ME, 180_000);
        assert_eq!(sync.sum_at, 180_000);
        assert_eq!(host.logs.len(), 1);
        sync.got = 2;
        sync.budget_at = 180_000;
        sync.budget = 20.0;
        sync.step(&mut host, ME, 240_000);
        assert_eq!(sync.said, 4);
        assert_eq!(
            host.logs[1],
            "moved: 2 told, 2 heard, 3 shown; 0 kept, 0 objects near"
        );
    }
}
