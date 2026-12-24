use std::collections::BTreeSet;

use crate::moved::OBJECTS_MOVES;

pub const KIND_HELLO_OBJECTS: u8 = 42;
pub const KIND_OBJ_STATE: u8 = 43;
pub const OBJ_BROKEN: u8 = 1;
pub const OBJ_LOOTED: u8 = 2;
pub const OBJ_FRAG: u8 = 4;
pub const OBJECTS_TRUE_BROKEN: u8 = 1;
pub const K_HAS_BEEN_BROKEN: u64 = 0xB633_BC1D_7540_48F3;
pub const K_DAMAGE_OBJ_FRAG: u64 = 0x4064_66F5_5553_0CC3;
pub const K_BREAK_ALL_BONES: u64 = 0xBE5A_A490_7B9D_41DC;
pub const K_APPLY_TRIES: u8 = 2;
pub const K_MAX_REMOTE: usize = 2048;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rec {
    pub model: u32,
    pub pos: [f32; 3],
    pub state: u8,
    pub frag_idx: u8,
    pub flags: u16,
    pub on: u64,
    pub tries: u8,
    pub shown: bool,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn pos_at(&mut self) -> i32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn pool_entries(&mut self, pool: i32, limit: usize) -> Vec<u64>;
    fn entity_pos(&mut self, entry: u64) -> Option<[f32; 3]>;
    fn ref_of(&mut self, entry: u64) -> Option<u64>;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn model_of(&mut self, entity: u64) -> u32;
    fn read_broken(&mut self, entity: u64) -> Result<bool, ()>;
    fn apply_damage(&mut self, entity: u64, frag_idx: u8, try_no: i32) -> bool;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn moves_answered(&mut self, body: &[u8]);
    fn log(&mut self, line: String);
}

#[derive(Debug, Default)]
pub struct ObjSync {
    pub active: bool,
    pub broken: bool,
    pub remote: Vec<Rec>,
    pub sent_keys: BTreeSet<u64>,
    pub scan_at: u64,
    pub apply_at: u64,
    pub sum_at: u64,
    pub sent: u32,
    pub received: u32,
    pub applied: u32,
    pub errors: u32,
}

fn mix(h: u64, v: i32) -> u64 {
    h.wrapping_mul(0x100000001B3) ^ (v as u32 as u64)
}

pub fn obj_key(model: u32, x: f32, y: f32, z: f32) -> u64 {
    let mut h = model as u64;
    h = mix(h, (x * 2.0).round() as i32);
    h = mix(h, (y * 2.0).round() as i32);
    h = mix(h, (z * 2.0).round() as i32);
    h
}

impl ObjSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.remote.clear();
        self.sent_keys.clear();
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.reset();
        host.send_blob(
            KIND_HELLO_OBJECTS,
            &[OBJECTS_TRUE_BROKEN | OBJECTS_MOVES],
        );
    }

    pub fn on_blob<H: Host>(&mut self, host: &mut H, kind: u8, b: &[u8]) -> bool {
        if kind == KIND_HELLO_OBJECTS {
            self.active = true;
            host.moves_answered(b);
            host.log("objects: server shares broken/looted world objects".to_string());
            return true;
        }
        if kind != KIND_OBJ_STATE {
            return false;
        }
        if b.len() < 20 {
            return true;
        }
        let model = u32::from_le_bytes(b[0..4].try_into().unwrap());
        let pos = [
            f32::from_le_bytes(b[4..8].try_into().unwrap()),
            f32::from_le_bytes(b[8..12].try_into().unwrap()),
            f32::from_le_bytes(b[12..16].try_into().unwrap()),
        ];
        let state = b[16];
        let frag_idx = b[17];
        let flags = u16::from_le_bytes(b[18..20].try_into().unwrap());
        if !pos[0].is_finite() || !pos[1].is_finite() || !pos[2].is_finite() {
            return true;
        }
        let k = obj_key(model, pos[0], pos[1], pos[2]);
        self.sent_keys.insert(k);
        let mut updated = false;
        for e in &mut self.remote {
            if obj_key(e.model, e.pos[0], e.pos[1], e.pos[2]) == k {
                e.state |= state;
                e.frag_idx = frag_idx;
                e.flags |= flags;
                e.on = 0;
                e.tries = 0;
                e.shown = false;
                updated = true;
                break;
            }
        }
        if !updated && self.remote.len() < K_MAX_REMOTE {
            self.remote.push(Rec {
                model,
                pos,
                state,
                frag_idx,
                flags,
                on: 0,
                tries: 0,
                shown: false,
            });
        }
        self.received = self.received.wrapping_add(1);
        true
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.active || self.broken || host.my_id() < 0 {
            return;
        }
        if now.wrapping_sub(self.sum_at) >= 60_000 {
            if self.sum_at != 0
                && (self.sent != 0
                    || self.received != 0
                    || self.applied != 0
                    || self.errors != 0)
            {
                host.log(format!(
                    "objects: tracked {}, sent {}, recv {}, applied {}, err {}",
                    self.remote.len(),
                    self.sent,
                    self.received,
                    self.applied,
                    self.errors
                ));
            }
            self.sum_at = now;
        }
        if host.pos_at() < 0 {
            return;
        }
        if now.wrapping_sub(self.scan_at) < 500 {
            return;
        }
        self.scan_at = now;
        let at = host.entity_coords(me);
        let r2 = 80.0f32 * 80.0;
        let mut nearby = Vec::new();
        for (i, rec) in self.remote.iter().enumerate() {
            let dx = rec.pos[0] - at[0];
            let dy = rec.pos[1] - at[1];
            let dz = rec.pos[2] - at[2];
            if dx * dx + dy * dy + dz * dz <= 85.0f32 * 85.0 {
                nearby.push(i);
            }
        }
        for p in host.pool_entries(4, 2048) {
            let Some(pos) = host.entity_pos(p) else {
                continue;
            };
            let dx = pos[0] - at[0];
            let dy = pos[1] - at[1];
            let dz = pos[2] - at[2];
            if dx * dx + dy * dy + dz * dz > r2 {
                continue;
            }
            let Some(entity) = host.ref_of(p) else {
                continue;
            };
            if !host.entity_exists(entity) {
                continue;
            }
            let model = host.model_of(entity);
            if model == 0 {
                continue;
            }
            let k = obj_key(model, pos[0], pos[1], pos[2]);
            let is_broken = match host.read_broken(entity) {
                Ok(v) => v,
                Err(()) => {
                    self.errors = self.errors.wrapping_add(1);
                    self.broken = true;
                    host.log("objects: off: HAS_OBJECT_BEEN_BROKEN failed (guarded)".to_string());
                    return;
                }
            };
            for &idx in &nearby {
                let rec = &self.remote[idx];
                if rec.model != model {
                    continue;
                }
                let dx = rec.pos[0] - pos[0];
                let dy = rec.pos[1] - pos[1];
                let dz = rec.pos[2] - pos[2];
                if dx * dx + dy * dy + dz * dz > 2.25f32 {
                    continue;
                }
                self.sent_keys.insert(k);
                if self.remote[idx].on != p {
                    self.remote[idx].on = p;
                    self.remote[idx].tries = 0;
                    self.remote[idx].shown = false;
                }
                if is_broken {
                    if !self.remote[idx].shown && self.remote[idx].tries != 0 {
                        self.applied = self.applied.wrapping_add(1);
                    }
                    self.remote[idx].shown = true;
                    continue;
                }
                if self.remote[idx].tries >= K_APPLY_TRIES {
                    continue;
                }
                self.remote[idx].tries += 1;
                let tries = self.remote[idx].tries;
                let frag_idx = self.remote[idx].frag_idx;
                if !host.apply_damage(entity, frag_idx, tries as i32) {
                    self.errors = self.errors.wrapping_add(1);
                    self.broken = true;
                    host.log(format!(
                        "objects: off: breaking an object failed (try {}, guarded)",
                        tries
                    ));
                    return;
                }
            }
            if self.sent_keys.contains(&k) {
                continue;
            }
            if is_broken {
                self.sent_keys.insert(k);
                let mut body = [0u8; 20];
                body[0..4].copy_from_slice(&model.to_le_bytes());
                for i in 0..3 {
                    body[4 + i * 4..8 + i * 4].copy_from_slice(&pos[i].to_le_bytes());
                }
                body[16] = OBJ_BROKEN | OBJ_FRAG;
                body[17] = 0;
                host.send_blob(KIND_OBJ_STATE, &body);
                self.sent = self.sent.wrapping_add(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const PED: u64 = 100;

    struct Mock {
        id: i32,
        pos_at: i32,
        me_pos: [f32; 3],
        pools: BTreeMap<i32, Vec<u64>>,
        entity_positions: BTreeMap<u64, Option<[f32; 3]>>,
        refs: BTreeMap<u64, Option<u64>>,
        exists: BTreeMap<u64, bool>,
        models: BTreeMap<u64, u32>,
        broken: BTreeMap<u64, Result<bool, ()>>,
        fail_apply: BTreeSet<u64>,
        blobs: Vec<(u8, Vec<u8>)>,
        moves_answered: Vec<Vec<u8>>,
        damage_calls: Vec<(u64, u8, i32)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                pos_at: 0,
                me_pos: [0.0; 3],
                pools: BTreeMap::new(),
                entity_positions: BTreeMap::new(),
                refs: BTreeMap::new(),
                exists: BTreeMap::new(),
                models: BTreeMap::new(),
                broken: BTreeMap::new(),
                fail_apply: BTreeSet::new(),
                blobs: Vec::new(),
                moves_answered: Vec::new(),
                damage_calls: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn pool_object(&mut self, pool_entry: u64, entity: u64, pos: [f32; 3], model: u32, broken: Result<bool, ()>) {
            self.pools.entry(4).or_default().push(pool_entry);
            self.entity_positions.insert(pool_entry, Some(pos));
            self.refs.insert(pool_entry, Some(entity));
            self.exists.insert(entity, true);
            self.models.insert(entity, model);
            self.broken.insert(entity, broken);
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn pos_at(&mut self) -> i32 {
            self.pos_at
        }

        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            if entity == PED {
                self.me_pos
            } else {
                [0.0; 3]
            }
        }

        fn pool_entries(&mut self, pool: i32, limit: usize) -> Vec<u64> {
            self.pools
                .get(&pool)
                .map(|v| v.iter().copied().take(limit).collect())
                .unwrap_or_default()
        }

        fn entity_pos(&mut self, entry: u64) -> Option<[f32; 3]> {
            self.entity_positions.get(&entry).copied().flatten()
        }

        fn ref_of(&mut self, entry: u64) -> Option<u64> {
            self.refs.get(&entry).copied().flatten()
        }

        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }

        fn model_of(&mut self, entity: u64) -> u32 {
            self.models.get(&entity).copied().unwrap_or(0)
        }

        fn read_broken(&mut self, entity: u64) -> Result<bool, ()> {
            self.broken.get(&entity).copied().unwrap_or(Ok(false))
        }

        fn apply_damage(&mut self, entity: u64, frag_idx: u8, try_no: i32) -> bool {
            self.damage_calls.push((entity, frag_idx, try_no));
            !self.fail_apply.contains(&entity)
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn moves_answered(&mut self, body: &[u8]) {
            self.moves_answered.push(body.to_vec());
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn obj_state(model: u32, pos: [f32; 3], state: u8, frag_idx: u8, flags: u16) -> Vec<u8> {
        let mut body = vec![0u8; 20];
        body[0..4].copy_from_slice(&model.to_le_bytes());
        body[4..8].copy_from_slice(&pos[0].to_le_bytes());
        body[8..12].copy_from_slice(&pos[1].to_le_bytes());
        body[12..16].copy_from_slice(&pos[2].to_le_bytes());
        body[16] = state;
        body[17] = frag_idx;
        body[18..20].copy_from_slice(&flags.to_le_bytes());
        body
    }

    #[test]
    fn obj_key_mixes_model_and_rounded_halves() {
        assert_eq!(obj_key(0, 0.0, 0.0, 0.0), 0);
        const PRIME: u64 = 0x100000001B3;
        assert_eq!(
            obj_key(1, 0.0, 0.0, 0.0),
            PRIME.wrapping_mul(PRIME).wrapping_mul(PRIME)
        );
        assert_eq!(obj_key(7, 1.2, 2.2, 3.2), obj_key(7, 1.1, 2.0, 3.1));
        assert_ne!(obj_key(7, 1.0, 0.0, 0.0), obj_key(8, 1.0, 0.0, 0.0));
        assert_ne!(obj_key(7, 1.0, 0.0, 0.0), obj_key(7, 0.0, 1.0, 0.0));
        assert_ne!(obj_key(7, 1.0, 0.0, 0.0), obj_key(7, 1.0, 0.0, 1.0));
        assert_eq!(obj_key(7, 0.25, 0.0, 0.0), obj_key(7, 0.26, 0.0, 0.0));
        assert_ne!(obj_key(7, 0.24, 0.0, 0.0), obj_key(7, 0.25, 0.0, 0.0));
        assert_eq!(obj_key(5, -1.25, 0.0, 0.0), obj_key(5, -1.3, 0.0, 0.0));
    }

    #[test]
    fn hello_resets_tracking_and_announces_flags() {
        let mut host = Mock::new();
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.remote.push(Rec::default());
        sync.sent_keys.insert(9);
        sync.sent = 3;
        sync.received = 4;
        sync.applied = 5;
        sync.errors = 6;
        sync.scan_at = 7;
        sync.sum_at = 8;
        sync.broken = true;

        sync.hello(&mut host);
        assert!(!sync.active);
        assert!(sync.remote.is_empty());
        assert!(sync.sent_keys.is_empty());
        assert!(sync.broken);
        assert_eq!(sync.sent, 3);
        assert_eq!(sync.received, 4);
        assert_eq!(sync.applied, 5);
        assert_eq!(sync.errors, 6);
        assert_eq!(sync.scan_at, 7);
        assert_eq!(sync.sum_at, 8);
        assert_eq!(host.blobs, vec![(KIND_HELLO_OBJECTS, vec![3])]);
    }

    #[test]
    fn on_blob_hello_marks_active_and_hands_body_to_moves() {
        let mut host = Mock::new();
        let mut sync = ObjSync::new();
        assert!(sync.on_blob(&mut host, KIND_HELLO_OBJECTS, &[2, 5]));
        assert!(sync.active);
        assert_eq!(host.moves_answered, vec![vec![2, 5]]);
        assert_eq!(
            host.logs,
            vec!["objects: server shares broken/looted world objects".to_string()]
        );
        assert!(!sync.on_blob(&mut host, 99, &[1]));
        assert!(!sync.on_blob(&mut host, 44, &[1]));
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn on_blob_obj_state_short_or_nonfinite_is_ignored() {
        let mut host = Mock::new();
        let mut sync = ObjSync::new();
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &[0u8; 19]));
        assert!(sync.remote.is_empty());
        assert_eq!(sync.received, 0);
        assert!(sync.sent_keys.is_empty());

        let body = obj_state(4, [f32::NAN, 0.0, 0.0], OBJ_BROKEN, 1, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        assert!(sync.remote.is_empty());
        assert_eq!(sync.received, 0);
        assert!(sync.sent_keys.is_empty());

        let body = obj_state(4, [0.0, f32::INFINITY, 0.0], OBJ_BROKEN, 1, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        assert!(sync.remote.is_empty());
        assert_eq!(sync.received, 0);
    }

    #[test]
    fn on_blob_obj_state_adds_merges_and_marks_sent() {
        let mut host = Mock::new();
        let mut sync = ObjSync::new();
        let pos = [10.0, 20.0, 30.0];
        let body = obj_state(12, pos, OBJ_BROKEN, 3, 0x10);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        assert_eq!(sync.remote.len(), 1);
        assert_eq!(
            sync.remote[0],
            Rec {
                model: 12,
                pos,
                state: OBJ_BROKEN,
                frag_idx: 3,
                flags: 0x10,
                on: 0,
                tries: 0,
                shown: false,
            }
        );
        assert_eq!(sync.received, 1);
        assert!(sync.sent_keys.contains(&obj_key(12, 10.0, 20.0, 30.0)));

        sync.remote[0].on = 55;
        sync.remote[0].tries = 2;
        sync.remote[0].shown = true;
        let body = obj_state(12, pos, OBJ_LOOTED, 9, 0x01);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        assert_eq!(sync.remote.len(), 1);
        let r = sync.remote[0];
        assert_eq!(r.state, OBJ_BROKEN | OBJ_LOOTED);
        assert_eq!(r.frag_idx, 9);
        assert_eq!(r.flags, 0x11);
        assert_eq!(r.on, 0);
        assert_eq!(r.tries, 0);
        assert!(!r.shown);
        assert_eq!(sync.received, 2);

        let body = obj_state(12, pos, 0, 1, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        assert_eq!(sync.remote[0].state, OBJ_BROKEN | OBJ_LOOTED);
        assert_eq!(sync.received, 3);

        let other = obj_state(12, [10.0, 20.0, 30.1], 0, 0, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &other));
        assert_eq!(sync.remote.len(), 1);
        assert_eq!(sync.received, 4);

        let far = obj_state(13, [100.0, 0.0, 0.0], OBJ_LOOTED, 0, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &far));
        assert_eq!(sync.remote.len(), 2);
        assert_eq!(sync.remote[1].model, 13);
        assert!(!sync.remote[1].shown);
        assert_eq!(sync.received, 5);
    }

    #[test]
    fn on_blob_obj_state_caps_remote_but_counts_received() {
        let mut host = Mock::new();
        let mut sync = ObjSync::new();
        for i in 0..K_MAX_REMOTE {
            let pos = [i as f32, 0.0, 0.0];
            let body = obj_state(100 + i as u32, pos, 0, 0, 0);
            assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        }
        assert_eq!(sync.remote.len(), K_MAX_REMOTE);
        assert_eq!(sync.received as usize, K_MAX_REMOTE);

        let body = obj_state(9999, [9999.0, 0.0, 0.0], OBJ_BROKEN, 0, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &body));
        assert_eq!(sync.remote.len(), K_MAX_REMOTE);
        assert_eq!(sync.received as usize, K_MAX_REMOTE + 1);
        assert!(sync
            .sent_keys
            .contains(&obj_key(9999, 9999.0, 0.0, 0.0)));

        let existing = obj_state(100, [0.0, 0.0, 0.0], OBJ_BROKEN, 0, 0);
        assert!(sync.on_blob(&mut host, KIND_OBJ_STATE, &existing));
        assert_eq!(sync.remote[0].state, OBJ_BROKEN);
        assert_eq!(sync.received as usize, K_MAX_REMOTE + 2);
    }

    #[test]
    fn step_gates_active_broken_id_and_pos_at() {
        let cases = [
            (false, false, 1, 0),
            (true, true, 1, 0),
            (true, false, -1, 0),
            (true, false, 1, -1),
        ];
        for (active, broken, id, pos_at) in cases {
            let mut host = Mock::new();
            host.id = id;
            host.pos_at = pos_at;
            let mut sync = ObjSync::new();
            sync.active = active;
            sync.broken = broken;
            sync.step(&mut host, PED, 1000);
            assert_eq!(sync.scan_at, 0);
            assert_eq!(sync.sum_at, 0);
            assert!(host.logs.is_empty());
            assert!(host.damage_calls.is_empty());
            assert!(host.blobs.is_empty());
        }
    }

    #[test]
    fn step_summary_every_sixty_seconds_when_counters_nonzero() {
        let mut host = Mock::new();
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.sent = 1;
        sync.received = 2;
        sync.applied = 3;
        sync.errors = 4;
        sync.remote.push(Rec::default());
        sync.remote.push(Rec::default());
        sync.scan_at = 60_000;

        sync.step(&mut host, PED, 60_000);
        assert_eq!(sync.sum_at, 60_000);
        assert!(host.logs.is_empty());

        sync.step(&mut host, PED, 119_999);
        assert_eq!(sync.sum_at, 60_000);
        assert!(host.logs.is_empty());

        sync.scan_at = 119_999;
        sync.step(&mut host, PED, 120_000);
        assert_eq!(sync.sum_at, 120_000);
        assert_eq!(
            host.logs,
            vec!["objects: tracked 2, sent 1, recv 2, applied 3, err 4".to_string()]
        );

        sync.scan_at = 120_000;
        sync.step(&mut host, PED, 180_000);
        assert_eq!(host.logs.len(), 2);

        sync.sent = 0;
        sync.received = 0;
        sync.applied = 0;
        sync.errors = 0;
        sync.step(&mut host, PED, 240_000);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(sync.sum_at, 240_000);

        sync.sent = 1;
        sync.step(&mut host, PED, 300_000);
        assert_eq!(host.logs.len(), 3);
        assert_eq!(
            host.logs[2],
            "objects: tracked 2, sent 1, recv 0, applied 0, err 0"
        );
    }

    #[test]
    fn step_summary_precedes_pos_at_gate_and_scan_cadence() {
        let mut host = Mock::new();
        host.pos_at = -1;
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.sum_at = 60_000;
        sync.received = 1;
        sync.step(&mut host, PED, 120_000);
        assert_eq!(sync.sum_at, 120_000);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(sync.scan_at, 0);

        host.pos_at = 0;
        sync.step(&mut host, PED, 120_100);
        assert_eq!(sync.scan_at, 120_100);

        sync.step(&mut host, PED, 120_599);
        assert_eq!(sync.scan_at, 120_100);

        sync.step(&mut host, PED, 120_600);
        assert_eq!(sync.scan_at, 120_600);
    }

    #[test]
    fn scan_skips_unusable_entries_and_respects_radius() {
        let mut host = Mock::new();
        host.me_pos = [0.0, 0.0, 0.0];
        host.pools.insert(4, vec![1, 2, 3, 4, 5, 6, 7, 8, 9]);
        host.entity_positions.insert(1, None);
        host.entity_positions.insert(2, Some([200.0, 0.0, 0.0]));
        host.entity_positions.insert(3, Some([1.0, 0.0, 0.0]));
        host.refs.insert(3, None);
        host.entity_positions.insert(4, Some([1.0, 0.0, 0.0]));
        host.refs.insert(4, Some(400));
        host.exists.insert(400, false);
        host.entity_positions.insert(5, Some([1.0, 0.0, 0.0]));
        host.refs.insert(5, Some(500));
        host.exists.insert(500, true);
        host.models.insert(500, 0);
        host.pool_object(6, 600, [80.0, 0.0, 0.0], 60, Ok(true));
        host.pool_object(7, 700, [80.1, 0.0, 0.0], 70, Ok(true));
        host.pool_object(8, 800, [0.0, -300.0, 0.0], 80, Ok(true));
        host.pool_object(9, 900, [1.0, 1.0, 1.0], 90, Ok(false));

        let mut sync = ObjSync::new();
        sync.active = true;
        sync.step(&mut host, PED, 1000);
        assert_eq!(host.damage_calls, Vec::<(u64, u8, i32)>::new());
        assert_eq!(host.blobs, vec![(KIND_OBJ_STATE, obj_state(60, [80.0, 0.0, 0.0], OBJ_BROKEN | OBJ_FRAG, 0, 0))]);
        assert_eq!(sync.sent, 1);
        assert_eq!(sync.errors, 0);
        assert!(!sync.broken);
        assert_eq!(sync.scan_at, 1000);
    }

    #[test]
    fn read_broken_fault_turns_sync_off_and_logs_once() {
        let mut host = Mock::new();
        host.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Err(()));
        host.pool_object(11, 111, [6.0, 0.0, 0.0], 43, Ok(true));
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.received = 1;
        sync.step(&mut host, PED, 1000);
        assert_eq!(sync.errors, 1);
        assert!(sync.broken);
        assert_eq!(
            host.logs,
            vec!["objects: off: HAS_OBJECT_BEEN_BROKEN failed (guarded)".to_string()]
        );
        assert!(host.blobs.is_empty());
        assert_eq!(sync.sent, 0);

        sync.step(&mut host, PED, 5000);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(sync.errors, 1);
        assert_eq!(sync.scan_at, 1000);
    }

    #[test]
    fn apply_damage_tries_index_then_all_bones_then_stops() {
        let mut host = Mock::new();
        host.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Ok(false));
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.sent_keys.insert(obj_key(42, 5.0, 0.0, 0.0));
        assert!(sync.on_blob(
            &mut host,
            KIND_OBJ_STATE,
            &obj_state(42, [5.0, 0.0, 0.0], OBJ_BROKEN, 7, 0)
        ));
        host.blobs.clear();

        sync.step(&mut host, PED, 1000);
        assert_eq!(host.damage_calls, vec![(110, 7, 1)]);
        assert_eq!(sync.remote[0].on, 10);
        assert_eq!(sync.remote[0].tries, 1);
        assert_eq!(sync.applied, 0);
        assert!(host.blobs.is_empty());

        sync.step(&mut host, PED, 1600);
        assert_eq!(host.damage_calls.len(), 2);
        assert_eq!(host.damage_calls[1], (110, 7, 2));
        assert_eq!(sync.remote[0].tries, 2);
        assert_eq!(sync.applied, 0);

        sync.step(&mut host, PED, 2200);
        assert_eq!(host.damage_calls.len(), 2);
        assert_eq!(sync.remote[0].tries, 2);

        let mut host2 = Mock::new();
        host2.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Ok(false));
        host2.pool_object(20, 220, [5.0, 0.0, 0.0], 42, Ok(true));
        let mut sync2 = ObjSync::new();
        sync2.active = true;
        assert!(sync2.on_blob(
            &mut host2,
            KIND_OBJ_STATE,
            &obj_state(42, [5.0, 0.0, 0.0], OBJ_BROKEN, 8, 0)
        ));
        sync2.remote[0].tries = 2;
        sync2.remote[0].on = 10;
        sync2.sent_keys.clear();
        sync2.step(&mut host2, PED, 1000);
        assert_eq!(sync2.remote[0].on, 20);
        assert_eq!(sync2.remote[0].tries, 0);
        assert!(sync2.remote[0].shown);
        assert_eq!(sync2.applied, 0);
        assert!(host2.damage_calls.is_empty());
        assert!(sync2.sent_keys.contains(&obj_key(42, 5.0, 0.0, 0.0)));
    }

    #[test]
    fn broken_object_counts_applied_once_per_new_on_and_resets_shown() {
        let mut host = Mock::new();
        host.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Ok(true));
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.remote.push(Rec {
            model: 42,
            pos: [5.0, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 3,
            flags: 0,
            on: 10,
            tries: 1,
            shown: false,
        });
        sync.sent_keys.insert(obj_key(42, 5.0, 0.0, 0.0));

        sync.step(&mut host, PED, 1000);
        assert_eq!(sync.applied, 1);
        assert!(sync.remote[0].shown);
        assert_eq!(sync.remote[0].tries, 1);
        assert_eq!(sync.remote[0].on, 10);
        assert!(host.damage_calls.is_empty());

        sync.step(&mut host, PED, 1600);
        assert_eq!(sync.applied, 1);
        assert!(sync.remote[0].shown);

        sync.remote[0].shown = false;
        sync.remote[0].tries = 0;
        sync.step(&mut host, PED, 2200);
        assert_eq!(sync.applied, 1);
        assert!(sync.remote[0].shown);

        sync.remote[0].on = 99;
        sync.remote[0].shown = false;
        sync.remote[0].tries = 2;
        sync.step(&mut host, PED, 2800);
        assert_eq!(sync.remote[0].on, 10);
        assert_eq!(sync.remote[0].tries, 0);
        assert!(sync.remote[0].shown);
        assert_eq!(sync.applied, 1);

        sync.remote[0].tries = 2;
        sync.remote[0].shown = false;
        sync.step(&mut host, PED, 3400);
        assert_eq!(sync.applied, 2);
        assert_eq!(sync.remote[0].tries, 2);
    }

    #[test]
    fn apply_damage_fault_turns_sync_off_and_logs_try() {
        let mut host = Mock::new();
        host.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Ok(false));
        host.fail_apply.insert(110);
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.sent_keys.insert(obj_key(42, 5.01, 0.0, 0.0));
        sync.remote.push(Rec {
            model: 42,
            pos: [5.0, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 4,
            flags: 0,
            on: 10,
            tries: 1,
            shown: false,
        });
        sync.step(&mut host, PED, 1000);
        assert_eq!(sync.errors, 1);
        assert!(sync.broken);
        assert_eq!(sync.remote[0].tries, 2);
        assert_eq!(host.damage_calls, vec![(110, 4, 2)]);
        assert_eq!(
            host.logs,
            vec!["objects: off: breaking an object failed (try 2, guarded)".to_string()]
        );

        sync.step(&mut host, PED, 1600);
        assert_eq!(host.damage_calls.len(), 1);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(sync.errors, 1);
        assert_eq!(sync.scan_at, 1000);
    }

    #[test]
    fn remote_match_sets_sent_key_without_reporting_own_object() {
        let mut host = Mock::new();
        host.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Ok(true));
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.remote.push(Rec {
            model: 42,
            pos: [5.0, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 0,
            flags: 0,
            on: 0,
            tries: 0,
            shown: false,
        });
        sync.step(&mut host, PED, 1000);
        assert!(sync.sent_keys.contains(&obj_key(42, 5.0, 0.0, 0.0)));
        assert!(host.blobs.is_empty());
        assert_eq!(sync.sent, 0);
        assert_eq!(sync.applied, 0);
        assert_eq!(sync.remote[0].on, 10);
        assert!(sync.remote[0].shown);
    }

    #[test]
    fn nearby_remote_requires_same_model_and_within_one_and_a_half_metres() {
        let mut host = Mock::new();
        host.pool_object(10, 110, [5.0, 0.0, 0.0], 42, Ok(true));
        host.pool_object(11, 111, [20.0, 0.0, 0.0], 42, Ok(true));
        let mut sync = ObjSync::new();
        sync.active = true;
        sync.remote.push(Rec {
            model: 43,
            pos: [5.0, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 0,
            flags: 0,
            on: 0,
            tries: 0,
            shown: false,
        });
        sync.remote.push(Rec {
            model: 42,
            pos: [6.6, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 0,
            flags: 0,
            on: 0,
            tries: 0,
            shown: false,
        });
        sync.remote.push(Rec {
            model: 42,
            pos: [6.5, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 0,
            flags: 0,
            on: 0,
            tries: 0,
            shown: false,
        });
        sync.remote.push(Rec {
            model: 42,
            pos: [90.0, 0.0, 0.0],
            state: OBJ_BROKEN,
            frag_idx: 0,
            flags: 0,
            on: 0,
            tries: 0,
            shown: false,
        });
        sync.step(&mut host, PED, 1000);
        assert_eq!(sync.remote[0].on, 0);
        assert!(!sync.remote[0].shown);
        assert_eq!(sync.remote[1].on, 0);
        assert!(!sync.remote[1].shown);
        assert_eq!(sync.remote[2].on, 10);
        assert!(sync.remote[2].shown);
        assert_eq!(sync.remote[3].on, 0);
        assert!(!sync.remote[3].shown);
        assert_eq!(host.blobs.len(), 1);
        assert_eq!(host.blobs[0], (KIND_OBJ_STATE, obj_state(42, [20.0, 0.0, 0.0], OBJ_BROKEN | OBJ_FRAG, 0, 0)));
        assert_eq!(sync.sent, 1);
    }
}
