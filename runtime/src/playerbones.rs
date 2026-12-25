use crate::bonepreview::{self, Batch, Change, Scan};

pub const K_BUILD: u32 = 1_794_606_036;
pub const K_EVAL_RVA: u64 = 0x04DA_5740;
pub const K_PARENT_RVA: u64 = 0x04DA_5A50;
pub const K_RESOLVE_PED_RVA: u64 = 0x0526_E340;
pub const K_RESOLVE_STATE_RVA: u64 = 0x04E2_58A0;
pub const K_TAG_BONE_RVA: u64 = 0x04BE_A240;
pub const K_APPLY_STATE_RVA: u64 = 0x04DA_4DB0;
pub const K_LEASE_MS: u64 = 60_000;
pub const K_EXPIRY_MS: u64 = 3_500;

pub const K_HEADS: [(u64, [u8; 10]); 6] = [
    (
        0x0526_E340,
        [0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB],
    ),
    (
        0x04E2_58A0,
        [0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0xE8, 0x43],
    ),
    (
        0x04BE_A240,
        [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC9, 0x74],
    ),
    (
        0x04DA_5A50,
        [0x4C, 0x8B, 0x41, 0x18, 0x8B, 0x81, 0xD0, 0x01, 0x00, 0x00],
    ),
    (
        0x04DA_4DB0,
        [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x81, 0xD4, 0x01],
    ),
    (
        0x04DA_5740,
        [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MhInit {
    Ok,
    AlreadyInitialized,
    Failed,
}

pub trait Host {
    fn tick_ms(&mut self) -> u64;
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn resolve(&mut self, base: u64) -> Option<(u64, u64)>;
    fn parent(&mut self, base: u64, state: u64, id: i32) -> i32;
    fn tag_bone(&mut self, base: u64, ped: u64, tag: u32) -> i32;
    fn apply_state(&mut self, base: u64, state: u64) -> bool;
    fn write_bones(&mut self, base: u64, dest: u64, values: &[f32; 11]) -> bool;
    fn mh_initialize(&mut self) -> MhInit;
    fn mh_create_hook(&mut self, target: u64) -> Option<u64>;
    fn mh_enable_hook(&mut self, target: u64) -> bool;
    fn mh_remove_hook(&mut self, target: u64);
    fn mh_disable_hook(&mut self, target: u64);
    fn try_lock_gate(&mut self) -> bool;
    fn lock_gate(&mut self);
    fn unlock_gate(&mut self);
    fn original_eval(
        &mut self,
        original: u64,
        state: u64,
        frame: u64,
        records: u64,
        defaults: u64,
    ) -> u64;
}

#[derive(Debug, Default)]
pub struct PlayerBones {
    base: u64,
    original: Option<u64>,
    active: u64,
    skeleton: u64,
    owner: u64,
    resource: String,
    generation: u32,
    frames: u32,
    lease: u64,
    expiry: u64,
    rig: Scan,
    batch: Batch,
    failed: bool,
}

fn read_i16<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<i16> {
    let mut raw = [0u8; 2];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(i16::from_le_bytes(raw))
}

fn read_i32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<i32> {
    let mut raw = [0u8; 4];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(i32::from_le_bytes(raw))
}

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let mut raw = [0u8; 8];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(u64::from_le_bytes(raw))
}

fn read_f32s<H: Host + ?Sized, const N: usize>(host: &mut H, addr: u64) -> Option<[f32; N]> {
    let mut raw = [0u8; 44];
    if N > 11 {
        return None;
    }
    let len = N * 4;
    if !host.read_bytes(addr, &mut raw[..len]) {
        return None;
    }
    let mut out = [0.0f32; N];
    for i in 0..N {
        let mut b = [0u8; 4];
        b.copy_from_slice(&raw[i * 4..i * 4 + 4]);
        out[i] = f32::from_le_bytes(b);
    }
    Some(out)
}

impl PlayerBones {
    pub fn new() -> Self {
        PlayerBones::default()
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn original(&self) -> Option<u64> {
        self.original
    }

    pub fn active(&self) -> u64 {
        self.active
    }

    pub fn skeleton(&self) -> u64 {
        self.skeleton
    }

    pub fn owner(&self) -> u64 {
        self.owner
    }

    pub fn resource(&self) -> &str {
        &self.resource
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn lease(&self) -> u64 {
        self.lease
    }

    pub fn expiry(&self) -> u64 {
        self.expiry
    }

    pub fn rig(&self) -> &Scan {
        &self.rig
    }

    pub fn batch(&self) -> &Batch {
        &self.batch
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    pub fn parent<H: Host + ?Sized>(&mut self, host: &mut H, state: u64, id: i32) -> i32 {
        host.parent(self.base, state, id)
    }

    pub fn resolve<H: Host + ?Sized>(&mut self, host: &mut H) -> Option<(u64, u64)> {
        host.resolve(self.base)
    }

    pub fn sample<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        state: u64,
        ped: u64,
        out: Option<&mut Scan>,
    ) -> bool {
        if state == 0 {
            return false;
        }
        let Some(data) = read_u64(host, state) else {
            return false;
        };
        let Some(n) = read_i32(host, state.wrapping_add(0x1D8)) else {
            return false;
        };
        let Some(count) = read_i32(host, state.wrapping_add(0x1D4)) else {
            return false;
        };
        if data == 0
            || n < 1
            || n as usize > bonepreview::MAX_SLOTS
            || count < 1
            || count as usize > bonepreview::MAX_BONES
        {
            return false;
        }
        let map_base = data.wrapping_add(48u64.wrapping_mul((2 * n + 1) as u64));
        if let Some(out) = out {
            out.count = count;
            out.slots = n;
            out.bones.resize(count as usize, bonepreview::Bone::default());
            for bone in out.bones.iter_mut() {
                bone.slot = -1;
            }
            for i in 0..count as usize {
                let Some(mapped) = read_i16(host, map_base.wrapping_add((i as u64) * 2)) else {
                    return false;
                };
                let mapped_i32 = i32::from(mapped);
                if mapped_i32 < 0 || mapped_i32 >= n {
                    continue;
                }
                let q_addr = data.wrapping_add(48u64.wrapping_mul((n + 1 + mapped_i32) as u64));
                let Some(q) = read_f32s::<H, 11>(host, q_addr) else {
                    return false;
                };
                let quat = [q[0], q[1], q[2], q[3]];
                if !bonepreview::unit(&quat) || !(q[4] + q[5] + q[6]).is_finite() {
                    continue;
                }
                let parent = self.parent(host, state, i as i32);
                let bone = &mut out.bones[i];
                bone.slot = mapped_i32;
                bone.parent = parent;
                bone.rotation = quat;
                bone.position = [q[4], q[5], q[6]];
            }
            let tags = if out.tag_count < 0 {
                0usize
            } else {
                out.tag_count as usize
            };
            if tags > out.tags.len() || tags > bonepreview::MAX_TAGS {
                return false;
            }
            out.indices.resize(tags, -1);
            for j in 0..tags {
                let id = host.tag_bone(self.base, ped, out.tags[j]);
                let valid = id >= 0
                    && id < count
                    && (out.bones[id as usize].slot >= 0);
                out.indices[j] = if valid { id } else { -1 };
            }
            return true;
        }

        if count != self.rig.count || n != self.rig.slots {
            return false;
        }
        let batch_count = self.batch.count.max(0) as usize;
        if batch_count > self.batch.rows.len() || batch_count > bonepreview::MAX_EDITS {
            return false;
        }
        let mut changes = vec![Change::default(); batch_count];
        let mut dests = Vec::with_capacity(batch_count);
        for i in 0..batch_count {
            let e = self.batch.rows[i].clone();
            if e.bone <= 0 || e.bone as usize >= self.rig.bones.len() {
                return false;
            }
            let b = self.rig.bones[e.bone as usize];
            let Some(mapped_bone) = read_i16(host, map_base.wrapping_add((e.bone as u64) * 2))
            else {
                return false;
            };
            if i32::from(mapped_bone) != b.slot {
                return false;
            }
            if self.parent(host, state, e.bone) != b.parent {
                return false;
            }
            if b.parent < 0 || b.parent as usize >= self.rig.bones.len() {
                return false;
            }
            let Some(mapped_parent) =
                read_i16(host, map_base.wrapping_add((b.parent as u64) * 2))
            else {
                return false;
            };
            if i32::from(mapped_parent) != self.rig.bones[b.parent as usize].slot {
                return false;
            }
            let dest = data.wrapping_add(48u64.wrapping_mul(b.slot as u64));
            let Some(before) = read_f32s::<H, 11>(host, dest) else {
                return false;
            };
            if !bonepreview::stage(&mut changes[i], &before, &e) {
                return false;
            }
            dests.push(dest);
        }
        let mut wrote_ok = true;
        for i in 0..batch_count {
            if !host.write_bones(self.base, dests[i], &changes[i].after) {
                wrote_ok = false;
                break;
            }
        }
        let applied = wrote_ok && host.apply_state(self.base, state);
        let mut restored_ok = true;
        for i in 0..batch_count {
            if !host.write_bones(self.base, dests[i], &changes[i].before) {
                restored_ok = false;
            }
        }
        wrote_ok && applied && restored_ok
    }

    pub fn evaluate<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        state: u64,
        frame: u64,
        records: u64,
        defaults: u64,
    ) -> u64 {
        let original = self.original.unwrap_or(0);
        let result = host.original_eval(original, state, frame, records, defaults);
        if state != 0 && self.active == state && host.try_lock_gate() {
            if self.active == state {
                if host.tick_ms() >= self.expiry {
                    self.active = 0;
                } else if self.sample(host, state, 0, None) {
                    self.frames = self.frames.wrapping_add(1);
                } else {
                    self.failed = true;
                    self.active = 0;
                }
            }
            host.unlock_gate();
        }
        result
    }

    pub fn install<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.original.is_some() {
            return true;
        }
        self.base = host.game_base();
        if self.base == 0 || host.game_version() != K_BUILD {
            return false;
        }
        for (offset, expected) in K_HEADS {
            let mut bytes = [0u8; 10];
            if !host.read_bytes(self.base.wrapping_add(offset), &mut bytes) {
                return false;
            }
            if bytes != expected {
                return false;
            }
        }
        match host.mh_initialize() {
            MhInit::Ok | MhInit::AlreadyInitialized => {}
            MhInit::Failed => return false,
        }
        let target = self.base.wrapping_add(K_EVAL_RVA);
        let Some(original) = host.mh_create_hook(target) else {
            return false;
        };
        if host.mh_enable_hook(target) {
            self.original = Some(original);
            return true;
        }
        host.mh_remove_hook(target);
        false
    }

    pub fn clear<H: Host + ?Sized>(&mut self, host: &mut H, name: &str) {
        if self.resource != name {
            return;
        }
        host.lock_gate();
        self.active = 0;
        self.skeleton = 0;
        self.owner = 0;
        host.unlock_gate();
        self.resource.clear();
    }

    pub fn tick<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.skeleton == 0 {
            return;
        }
        if host.tick_ms() >= self.lease {
            let name = self.resource.clone();
            self.clear(host, &name);
            return;
        }
        let Some((p, s)) = self.resolve(host) else {
            let name = self.resource.clone();
            self.clear(host, &name);
            return;
        };
        if p != self.owner || s != self.skeleton {
            let name = self.resource.clone();
            self.clear(host, &name);
        }
    }

    pub fn scan<H: Host + ?Sized>(&mut self, host: &mut H, name: &str, out: &mut Scan) -> u32 {
        self.tick(host);
        if (self.skeleton != 0 && name != self.resource) || !self.install(host) {
            return 0;
        }
        self.clear(host, name);
        let Some((p, s)) = self.resolve(host) else {
            return 0;
        };
        if !self.sample(host, s, p, Some(out)) {
            return 0;
        }
        self.resource = name.to_string();
        self.rig = out.clone();
        self.skeleton = s;
        self.owner = p;
        self.frames = 0;
        self.failed = false;
        self.lease = host.tick_ms().wrapping_add(K_LEASE_MS);
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.generation += 1;
        }
        self.generation
    }

    pub fn preview<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        name: &str,
        token: u32,
        next: &Batch,
        passes: &mut u32,
    ) -> bool {
        self.tick(host);
        if self.skeleton == 0
            || name != self.resource
            || token != self.generation
            || (next.count != 0 && !bonepreview::valid(&self.rig, next))
        {
            return false;
        }
        host.lock_gate();
        self.batch = next.clone();
        *passes = self.frames;
        let now = host.tick_ms();
        self.lease = now.wrapping_add(K_LEASE_MS);
        let now2 = host.tick_ms();
        self.expiry = now2.wrapping_add(K_EXPIRY_MS);
        let ok = !self.failed;
        self.active = if ok && next.count != 0 { self.skeleton } else { 0 };
        host.unlock_gate();
        ok
    }

    pub fn shutdown<H: Host + ?Sized>(&mut self, host: &mut H) {
        self.active = 0;
        if self.original.is_some() {
            host.mh_disable_hook(self.base.wrapping_add(K_EVAL_RVA));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const BASE: u64 = 0x1_4000_0000;
    const STATE: u64 = 0x2_0000;
    const PED: u64 = 0x3_0000;
    const DATA: u64 = 0x4_0000;

    struct Mock {
        now: u64,
        base: u64,
        version: u32,
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        resolve_result: Option<(u64, u64)>,
        parents: BTreeMap<i32, i32>,
        parent_calls: Vec<(u64, i32)>,
        tags: BTreeMap<u32, i32>,
        tag_calls: Vec<(u64, u32)>,
        applies: Vec<u64>,
        apply_ok: bool,
        writes: Vec<(u64, [f32; 11])>,
        fail_write_addr: Option<u64>,
        mh_init: MhInit,
        mh_create: Option<u64>,
        mh_enabled: bool,
        mh_create_calls: Vec<u64>,
        mh_enable_calls: Vec<u64>,
        mh_remove_calls: Vec<u64>,
        mh_disable_calls: Vec<u64>,
        gate_locked: bool,
        try_lock_result: bool,
        lock_calls: usize,
        unlock_calls: usize,
        eval_original: u64,
        eval_args: Option<(u64, u64, u64, u64, u64)>,
        eval_result: u64,
        events: Vec<&'static str>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                now: 1000,
                base: BASE,
                version: K_BUILD,
                mem: BTreeMap::new(),
                reads: Vec::new(),
                resolve_result: Some((PED, STATE)),
                parents: BTreeMap::new(),
                parent_calls: Vec::new(),
                tags: BTreeMap::new(),
                tag_calls: Vec::new(),
                applies: Vec::new(),
                apply_ok: true,
                writes: Vec::new(),
                fail_write_addr: None,
                mh_init: MhInit::Ok,
                mh_create: Some(0xABCD),
                mh_enabled: true,
                mh_create_calls: Vec::new(),
                mh_enable_calls: Vec::new(),
                mh_remove_calls: Vec::new(),
                mh_disable_calls: Vec::new(),
                gate_locked: false,
                try_lock_result: true,
                lock_calls: 0,
                unlock_calls: 0,
                eval_original: 0xABCE,
                eval_args: None,
                eval_result: 77,
                events: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_i32(&mut self, addr: u64, v: i32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_i16(&mut self, addr: u64, v: i16) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_f32s(&mut self, addr: u64, values: &[f32]) {
            for (i, v) in values.iter().enumerate() {
                self.put(addr.wrapping_add((i * 4) as u64), &v.to_le_bytes());
            }
        }

        fn with_heads() -> Self {
            let mut host = Mock::new();
            for (offset, bytes) in K_HEADS {
                host.put(BASE.wrapping_add(offset), &bytes);
            }
            host
        }

        fn bone_addr(&self, n: i32, slot: i32) -> u64 {
            DATA.wrapping_add(48 * (n as u64 + 1 + slot as u64))
        }

        fn map_addr(&self, n: i32) -> u64 {
            DATA.wrapping_add(48 * (2 * n as u64 + 1))
        }

        fn layout(&mut self, n: i32, count: i32, map: &[i16]) {
            self.put_u64(STATE, DATA);
            self.put_i32(STATE + 0x1D8, n);
            self.put_i32(STATE + 0x1D4, count);
            let map_base = self.map_addr(n);
            for (i, v) in map.iter().enumerate() {
                self.put_i16(map_base.wrapping_add((i * 2) as u64), *v);
            }
        }

        fn pose(&mut self, n: i32, slot: i32, quat: [f32; 4], pos: [f32; 3]) {
            let addr = self.bone_addr(n, slot);
            let values = [
                quat[0], quat[1], quat[2], quat[3], pos[0], pos[1], pos[2], 0.0, 1.0, 1.0, 1.0,
            ];
            self.put_f32s(addr, &values);
        }
    }

    fn identity() -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn zero_batch() -> Batch {
        Batch { count: 0, rows: Vec::new() }
    }

    fn edit_for(bone: i32) -> bonepreview::Edit {
        bonepreview::Edit {
            bone,
            delta: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
            rotation: identity(),
        }
    }

    impl Host for Mock {
        fn tick_ms(&mut self) -> u64 {
            self.events.push("tick");
            self.now
        }

        fn game_base(&mut self) -> u64 {
            self.events.push("game_base");
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.events.push("version");
            self.version
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.events.push("read");
            self.reads.push((addr, out.len()));
            let mut bytes = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&addr.wrapping_add(i as u64)) else {
                    return false;
                };
                bytes.push(*b);
            }
            out.copy_from_slice(&bytes);
            true
        }

        fn resolve(&mut self, base: u64) -> Option<(u64, u64)> {
            self.events.push("resolve");
            assert_eq!(base, self.base);
            self.resolve_result
        }

        fn parent(&mut self, base: u64, state: u64, id: i32) -> i32 {
            self.events.push("parent");
            assert_eq!(base, self.base);
            self.parent_calls.push((state, id));
            self.parents.get(&id).copied().unwrap_or(0)
        }

        fn tag_bone(&mut self, base: u64, ped: u64, tag: u32) -> i32 {
            self.events.push("tag");
            assert_eq!(base, self.base);
            self.tag_calls.push((ped, tag));
            self.tags.get(&tag).copied().unwrap_or(-1)
        }

        fn apply_state(&mut self, base: u64, state: u64) -> bool {
            self.events.push("apply");
            assert_eq!(base, self.base);
            self.applies.push(state);
            self.apply_ok
        }

        fn write_bones(&mut self, base: u64, dest: u64, values: &[f32; 11]) -> bool {
            self.events.push("write");
            assert_eq!(base, self.base);
            if self.fail_write_addr == Some(dest) {
                self.fail_write_addr = None;
                return false;
            }
            self.writes.push((dest, *values));
            true
        }

        fn mh_initialize(&mut self) -> MhInit {
            self.events.push("mh_init");
            self.mh_init
        }

        fn mh_create_hook(&mut self, target: u64) -> Option<u64> {
            self.events.push("mh_create");
            self.mh_create_calls.push(target);
            self.mh_create
        }

        fn mh_enable_hook(&mut self, target: u64) -> bool {
            self.events.push("mh_enable");
            self.mh_enable_calls.push(target);
            self.mh_enabled
        }

        fn mh_remove_hook(&mut self, target: u64) {
            self.events.push("mh_remove");
            self.mh_remove_calls.push(target);
        }

        fn mh_disable_hook(&mut self, target: u64) {
            self.events.push("mh_disable");
            self.mh_disable_calls.push(target);
        }

        fn try_lock_gate(&mut self) -> bool {
            self.events.push("try_lock");
            if !self.try_lock_result || self.gate_locked {
                return false;
            }
            self.gate_locked = true;
            true
        }

        fn lock_gate(&mut self) {
            self.events.push("lock");
            self.lock_calls += 1;
            self.gate_locked = true;
        }

        fn unlock_gate(&mut self) {
            self.events.push("unlock");
            self.unlock_calls += 1;
            self.gate_locked = false;
        }

        fn original_eval(
            &mut self,
            original: u64,
            state: u64,
            frame: u64,
            records: u64,
            defaults: u64,
        ) -> u64 {
            self.events.push("original");
            self.eval_original = original;
            self.eval_args = Some((original, state, frame, records, defaults));
            self.eval_result
        }
    }

    fn ready_bones() -> (Mock, PlayerBones) {
        let mut host = Mock::with_heads();
        let mut bones = PlayerBones::new();
        assert!(bones.install(&mut host));
        host.events.clear();
        host.reads.clear();
        host.mh_create_calls.clear();
        host.mh_enable_calls.clear();
        (host, bones)
    }

    #[test]
    fn constants_and_head_bytes_match_client() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_EVAL_RVA, 0x04DA_5740);
        assert_eq!(K_PARENT_RVA, 0x04DA_5A50);
        assert_eq!(K_RESOLVE_PED_RVA, 0x0526_E340);
        assert_eq!(K_RESOLVE_STATE_RVA, 0x04E2_58A0);
        assert_eq!(K_TAG_BONE_RVA, 0x04BE_A240);
        assert_eq!(K_APPLY_STATE_RVA, 0x04DA_4DB0);
        assert_eq!(K_LEASE_MS, 60_000);
        assert_eq!(K_EXPIRY_MS, 3_500);
        assert_eq!(K_HEADS[0].0, K_RESOLVE_PED_RVA);
        assert_eq!(K_HEADS[1].0, K_RESOLVE_STATE_RVA);
        assert_eq!(K_HEADS[2].0, K_TAG_BONE_RVA);
        assert_eq!(K_HEADS[3].0, K_PARENT_RVA);
        assert_eq!(K_HEADS[4].0, K_APPLY_STATE_RVA);
        assert_eq!(K_HEADS[5].0, K_EVAL_RVA);
        for (_, bytes) in K_HEADS {
            assert_eq!(bytes.len(), 10);
        }
    }

    #[test]
    fn install_checks_base_version_and_heads_in_order() {
        let mut host = Mock::with_heads();
        host.base = 0;
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        assert_eq!(host.events, vec!["game_base"]);
        assert_eq!(bones.base(), 0);

        let mut host = Mock::with_heads();
        host.version = K_BUILD + 1;
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        assert_eq!(host.events, vec!["game_base", "version"]);
        assert_eq!(bones.base(), BASE);

        for index in 0..K_HEADS.len() {
            let mut host = Mock::with_heads();
            let (offset, _) = K_HEADS[index];
            host.mem.remove(&(BASE + offset + 3));
            let mut bones = PlayerBones::new();
            assert!(!bones.install(&mut host));
            assert_eq!(host.reads.len(), index + 1);
            assert_eq!(host.reads[index], (BASE + offset, 10));
            assert!(host.mh_create_calls.is_empty());

            let mut host = Mock::with_heads();
            let (offset, mut bytes) = K_HEADS[index];
            bytes[9] ^= 1;
            host.put(BASE + offset, &bytes);
            let mut bones = PlayerBones::new();
            assert!(!bones.install(&mut host));
            assert_eq!(host.reads.len(), index + 1);
            assert!(host.mh_create_calls.is_empty());
        }
    }

    #[test]
    fn install_bails_on_initialize_failure_and_recovers_from_hook_failure() {
        let mut host = Mock::with_heads();
        host.mh_init = MhInit::Failed;
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        assert_eq!(host.reads.len(), 6);
        assert!(host.mh_create_calls.is_empty());
        assert_eq!(bones.original(), None);

        for init in [MhInit::Ok, MhInit::AlreadyInitialized] {
            let mut host = Mock::with_heads();
            host.mh_init = init;
            let mut bones = PlayerBones::new();
            assert!(bones.install(&mut host));
            let target = BASE + K_EVAL_RVA;
            assert_eq!(host.mh_create_calls, vec![target]);
            assert_eq!(host.mh_enable_calls, vec![target]);
            assert_eq!(bones.original(), Some(0xABCD));
            assert_eq!(bones.base(), BASE);
            host.events.clear();
            assert!(bones.install(&mut host));
            assert!(host.events.is_empty());
        }

        let mut host = Mock::with_heads();
        host.mh_create = None;
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        assert!(host.mh_enable_calls.is_empty());
        assert_eq!(host.mh_remove_calls.len(), 0);
        assert_eq!(bones.original(), None);

        let mut host = Mock::with_heads();
        host.mh_enabled = false;
        let mut bones = PlayerBones::new();
        assert!(!bones.install(&mut host));
        let target = BASE + K_EVAL_RVA;
        assert_eq!(host.mh_create_calls, vec![target]);
        assert_eq!(host.mh_enable_calls, vec![target]);
        assert_eq!(host.mh_remove_calls, vec![target]);
        assert_eq!(bones.original(), None);

        let mut host = Mock::with_heads();
        let mut bones = PlayerBones::new();
        host.mh_enabled = false;
        assert!(!bones.install(&mut host));
        host.mh_enabled = true;
        host.reads.clear();
        assert!(bones.install(&mut host));
        assert_eq!(host.reads.len(), 6);
        assert_eq!(bones.original(), Some(0xABCD));
    }

    #[test]
    fn sample_out_fills_bones_parents_and_tag_indices() {
        let (mut host, mut bones) = ready_bones();
        host.layout(4, 4, &[0, -1, 5, 3]);
        host.pose(4, 0, identity(), [1.0, 2.0, 3.0]);
        let rot = [0.0, 1.0, 0.0, 0.0];
        host.pose(4, 3, rot, [4.0, 5.0, 6.0]);
        host.parents.insert(0, 2);
        host.parents.insert(3, 0);
        host.tags.insert(10, 0);
        host.tags.insert(11, 5);
        host.tags.insert(12, 3);
        host.tags.insert(13, 1);
        let mut out = Scan {
            count: 0,
            slots: 0,
            tag_count: 4,
            tags: vec![10, 11, 12, 13],
            indices: Vec::new(),
            bones: Vec::new(),
        };
        assert!(bones.sample(&mut host, STATE, PED, Some(&mut out)));
        assert_eq!(out.count, 4);
        assert_eq!(out.slots, 4);
        assert_eq!(out.bones.len(), 4);
        assert_eq!(out.bones[0].slot, 0);
        assert_eq!(out.bones[0].parent, 2);
        assert_eq!(out.bones[0].rotation, identity());
        assert_eq!(out.bones[0].position, [1.0, 2.0, 3.0]);
        assert_eq!(out.bones[1].slot, -1);
        assert_eq!(out.bones[1].parent, 0);
        assert_eq!(out.bones[2].slot, -1);
        assert_eq!(out.bones[2].parent, 0);
        assert_eq!(out.bones[3].slot, 3);
        assert_eq!(out.bones[3].parent, 0);
        assert_eq!(out.bones[3].rotation, rot);
        assert_eq!(out.bones[3].position, [4.0, 5.0, 6.0]);
        assert_eq!(out.indices, vec![0, -1, 3, -1]);
        assert_eq!(host.parent_calls, vec![(STATE, 0), (STATE, 3)]);
        assert_eq!(
            host.tag_calls,
            vec![(PED, 10), (PED, 11), (PED, 12), (PED, 13)]
        );
        assert_eq!(
            host.events,
            vec![
                "read", "read", "read", "read", "read", "parent", "read", "read", "read",
                "read", "parent", "tag", "tag", "tag", "tag"
            ]
        );
        assert_eq!(
            host.reads,
            vec![
                (STATE, 8),
                (STATE + 0x1D8, 4),
                (STATE + 0x1D4, 4),
                (host.map_addr(4), 2),
                (host.bone_addr(4, 0), 44),
                (host.map_addr(4) + 2, 2),
                (host.map_addr(4) + 4, 2),
                (host.map_addr(4) + 6, 2),
                (host.bone_addr(4, 3), 44),
            ]
        );
    }

    #[test]
    fn sample_out_skips_bad_quaternions_and_nonfinite_positions() {
        let (mut host, mut bones) = ready_bones();
        host.layout(4, 4, &[0, 1, 2, 3]);
        host.pose(4, 0, identity(), [1.0, 1.0, 1.0]);
        host.pose(4, 1, [0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        host.pose(4, 2, identity(), [f32::NAN, 0.0, 0.0]);
        host.pose(4, 3, identity(), [f32::INFINITY, 0.0, 0.0]);
        let mut out = Scan {
            count: 0,
            slots: 0,
            tag_count: 0,
            tags: Vec::new(),
            indices: Vec::new(),
            bones: Vec::new(),
        };
        assert!(bones.sample(&mut host, STATE, PED, Some(&mut out)));
        assert_eq!(out.count, 4);
        assert_eq!(out.bones[0].slot, 0);
        assert_eq!(out.bones[0].position, [1.0, 1.0, 1.0]);
        assert_eq!(out.bones[1].slot, -1);
        assert_eq!(out.bones[2].slot, -1);
        assert_eq!(out.bones[3].slot, -1);
        assert_eq!(host.parent_calls, vec![(STATE, 0)]);
        assert_eq!(host.tag_calls.len(), 0);
    }

    #[test]
    fn sample_out_bounds_and_faults_fail_closed() {
        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.base = BASE;
        let mut out = Scan::default();
        assert!(!bones.sample(&mut host, 0, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(0, 1, &[0]);
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(2049, 1, &[0]);
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 0, &[]);
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 4097, &[]);
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 1, &[0]);
        host.put_u64(STATE, 0);
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 1, &[0]);
        host.pose(1, 0, identity(), [0.0, 0.0, 0.0]);
        host.mem.remove(&(host.map_addr(1) + 1));
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 1, &[0]);
        host.pose(1, 0, identity(), [0.0, 0.0, 0.0]);
        host.mem.remove(&(host.bone_addr(1, 0) + 43));
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 1, &[0]);
        host.pose(1, 0, identity(), [0.0, 0.0, 0.0]);
        host.put_i32(STATE + 0x1D4, 1);
        host.mem.remove(&(STATE + 0x1D4 + 3));
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut out)));

        let mut host = Mock::new();
        host.layout(1, 2, &[0, 0]);
        host.pose(1, 0, identity(), [0.0, 0.0, 0.0]);
        let mut over = Scan {
            tag_count: 1,
            tags: Vec::new(),
            ..Scan::default()
        };
        assert!(!bones.sample(&mut host, STATE, PED, Some(&mut over)));

        let mut host = Mock::new();
        host.layout(1, 1, &[0]);
        host.pose(1, 0, identity(), [0.0, 0.0, 0.0]);
        let mut neg = Scan {
            tag_count: -3,
            ..Scan::default()
        };
        assert!(bones.sample(&mut host, STATE, PED, Some(&mut neg)));
        assert!(neg.indices.is_empty());
    }

    fn scan_fixture() -> (Mock, PlayerBones, Scan) {
        let mut host = Mock::with_heads();
        host.layout(2, 2, &[0, 1]);
        host.pose(2, 0, identity(), [0.0, 0.0, 0.0]);
        host.pose(2, 1, identity(), [0.0, 0.0, 0.0]);
        host.parents.insert(0, 1);
        host.parents.insert(1, 0);
        host.put_f32s(
            DATA + 48,
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        );
        let mut out = Scan {
            tag_count: 0,
            tags: Vec::new(),
            ..Scan::default()
        };
        let mut bones = PlayerBones::new();
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 1);
        assert_eq!(bones.skeleton(), STATE);
        assert_eq!(bones.owner(), PED);
        assert_eq!(bones.resource(), "ped");
        host.events.clear();
        host.reads.clear();
        host.parent_calls.clear();
        host.tag_calls.clear();
        (host, bones, out)
    }

    fn one_edit_batch() -> Batch {
        let mut e = edit_for(1);
        e.rotation = [0.0, 1.0, 0.0, 0.0];
        e.delta = [0.1, -0.12, 0.05];
        Batch {
            count: 1,
            rows: vec![e],
        }
    }

    #[test]
    fn preview_sample_writes_applies_and_restores_channels() {
        let (mut host, mut bones, _) = scan_fixture();
        let batch = one_edit_batch();
        let mut passes = 9;
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        assert_eq!(passes, 0);
        assert_eq!(bones.active(), STATE);
        assert_eq!(bones.lease(), host.now + K_LEASE_MS);
        assert_eq!(bones.expiry(), host.now + K_EXPIRY_MS);
        assert_eq!(bones.batch().count, 1);
        host.events.clear();
        host.reads.clear();
        host.writes.clear();
        host.applies.clear();
        host.parent_calls.clear();
        host.eval_result = 12345;
        let mut frames_before = bones.frames();
        assert_eq!(bones.evaluate(&mut host, STATE, 7, 8, 9), 12345);
        assert_eq!(
            host.eval_args,
            Some((0xABCD, STATE, 7, 8, 9))
        );
        assert_eq!(bones.frames(), frames_before + 1);
        frames_before = bones.frames();
        assert_eq!(frames_before, 1);
        assert_eq!(bones.active(), STATE);
        assert!(!bones.failed());
        assert_eq!(host.applies, vec![STATE]);
        assert_eq!(host.parent_calls, vec![(STATE, 1)]);
        let dest = DATA + 48;
        assert_eq!(
            host.writes,
            vec![
                (
                    dest,
                    [0.0, 1.0, 0.0, 0.0, 0.1, -0.12, 0.05, 0.0, 1.0, 1.0, 1.0]
                ),
                (
                    dest,
                    [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]
                ),
            ]
        );
        let n = host.events.len();
        assert_eq!(
            &host.events[n - 4..],
            &["write", "apply", "write", "unlock"]
        );
        assert_eq!(host.events[0], "original");
        assert_eq!(host.events[1], "try_lock");
        assert!(host.events.contains(&"tick"));
        assert!(!host.gate_locked);
        host.reads.clear();
        host.parent_calls.clear();
    }

    #[test]
    fn preview_sample_rejects_changed_rig_maps_parents_and_stage() {
        let before = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

        let (mut host, mut bones, _) = scan_fixture();
        let batch = one_edit_batch();
        let mut passes = 0;
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.put_i32(STATE + 0x1D4, 3);
        assert!(!bones.sample(&mut host, STATE, 0, None));

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.put_i32(STATE + 0x1D8, 3);
        assert!(!bones.sample(&mut host, STATE, 0, None));

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        let map_base = host.map_addr(2);
        host.put_i16(map_base + 2, 0);
        host.events.clear();
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert!(host.parent_calls.is_empty());

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.parents.insert(1, 9);
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert_eq!(host.parent_calls, vec![(STATE, 1)]);

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        let map_base = host.map_addr(2);
        host.put_i16(map_base, 1);
        host.events.clear();
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert_eq!(host.parent_calls, vec![(STATE, 1)]);

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.put_f32s(DATA + 48, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert!(host.writes.is_empty());
        assert!(host.applies.is_empty());

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.put_f32s(DATA + 48, &[0.0, 0.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert!(host.writes.is_empty());
        assert!(host.applies.is_empty());

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.fail_write_addr = Some(DATA + 48);
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert_eq!(host.writes, vec![(DATA + 48, before)]);
        assert!(host.applies.is_empty());
        assert_eq!(host.events.last().copied(), Some("write"));

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.apply_ok = false;
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert_eq!(host.writes.len(), 2);
        assert_eq!(host.writes[1], (DATA + 48, before));
        assert_eq!(host.applies, vec![STATE]);

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.mem.remove(&(DATA + 48 + 43));
        assert!(!bones.sample(&mut host, STATE, 0, None));
        assert!(host.writes.is_empty());
        assert!(host.applies.is_empty());
    }

    #[test]
    fn evaluate_calls_original_and_only_samples_matching_active_state() {
        let (mut host, mut bones, _) = scan_fixture();
        assert_eq!(bones.evaluate(&mut host, STATE, 1, 2, 3), 77);
        assert_eq!(host.eval_args, Some((0xABCD, STATE, 1, 2, 3)));
        assert_eq!(host.events, vec!["original"]);
        assert_eq!(bones.frames(), 0);

        let (mut host, mut bones, _) = scan_fixture();
        let batch = one_edit_batch();
        let mut passes = 0;
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.events.clear();
        host.writes.clear();
        host.eval_result = 55;
        assert_eq!(bones.evaluate(&mut host, 0x7777, 1, 2, 3), 55);
        assert_eq!(host.events, vec!["original"]);
        assert_eq!(bones.frames(), 0);
        assert_eq!(bones.active(), STATE);

        host.events.clear();
        host.try_lock_result = false;
        assert_eq!(bones.evaluate(&mut host, STATE, 1, 2, 3), 55);
        assert_eq!(host.events, vec!["original", "try_lock"]);
        assert_eq!(bones.frames(), 0);
        assert_eq!(bones.active(), STATE);
        assert!(!bones.failed());
        host.try_lock_result = true;

        host.events.clear();
        host.writes.clear();
        assert_eq!(bones.evaluate(&mut host, STATE, 1, 2, 3), 55);
        assert_eq!(bones.frames(), 1);
        assert_eq!(bones.active(), STATE);
        assert!(!bones.failed());
        assert_eq!(host.writes.len(), 2);
        assert!(!host.gate_locked);
        assert_eq!(host.events.last().copied(), Some("unlock"));
    }

    #[test]
    fn evaluate_expiry_and_sample_failure_disable_active() {
        let (mut host, mut bones, _) = scan_fixture();
        let batch = one_edit_batch();
        let mut passes = 0;
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        let expiry = bones.expiry();
        assert_eq!(expiry, 4500);
        host.now = expiry;
        host.events.clear();
        host.writes.clear();
        assert_eq!(bones.evaluate(&mut host, STATE, 1, 2, 3), 77);
        assert_eq!(bones.active(), 0);
        assert!(!bones.failed());
        assert_eq!(bones.frames(), 0);
        assert!(host.writes.is_empty());
        assert_eq!(
            host.events,
            vec!["original", "try_lock", "tick", "unlock"]
        );

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        host.put_i16(host.map_addr(2) + 2, 0);
        host.events.clear();
        host.writes.clear();
        assert_eq!(bones.evaluate(&mut host, STATE, 1, 2, 3), 77);
        assert_eq!(bones.active(), 0);
        assert!(bones.failed());
        assert_eq!(bones.frames(), 0);
        assert!(host.writes.is_empty());
        assert!(!host.gate_locked);
        assert_eq!(host.events.last().copied(), Some("unlock"));
    }

    #[test]
    fn clear_ignores_other_names_and_resets_matching_state_under_gate() {
        let (mut host, mut bones, _) = scan_fixture();
        bones.active = STATE;
        host.events.clear();
        host.lock_calls = 0;
        host.unlock_calls = 0;
        bones.clear(&mut host, "other");
        assert!(host.events.is_empty());
        assert_eq!(host.lock_calls, 0);
        assert_eq!(bones.skeleton(), STATE);
        assert_eq!(bones.owner(), PED);
        assert_eq!(bones.resource(), "ped");
        assert_eq!(bones.active(), STATE);

        bones.clear(&mut host, "ped");
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(host.lock_calls, 1);
        assert_eq!(host.unlock_calls, 1);
        assert_eq!(bones.active(), 0);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.owner(), 0);
        assert_eq!(bones.resource(), "");
        assert_eq!(bones.generation(), 1);
        assert_eq!(bones.frames(), 0);
        assert!(!host.gate_locked);

        let mut fresh_host = Mock::new();
        let mut fresh = PlayerBones::new();
        fresh.resource = "ghost".to_string();
        fresh.clear(&mut fresh_host, "ghost");
        assert_eq!(fresh_host.events, vec!["lock", "unlock"]);
        assert_eq!(fresh.resource(), "");
    }

    #[test]
    fn tick_checks_lease_before_resolve_and_clears_only_when_stale() {
        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.skeleton = 1;
        bones.base = BASE;
        bones.owner = 2;
        bones.resource = "r".to_string();
        bones.lease = 500;
        host.now = 499;
        host.resolve_result = Some((2, 1));
        host.events.clear();
        bones.tick(&mut host);
        assert_eq!(host.events, vec!["tick", "resolve"]);
        assert_eq!(bones.skeleton(), 1);
        assert_eq!(host.lock_calls, 0);

        host.now = 500;
        host.events.clear();
        host.resolve_result = None;
        bones.tick(&mut host);
        assert_eq!(host.events, vec!["tick", "lock", "unlock"]);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.owner(), 0);
        assert_eq!(bones.resource(), "");

        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.skeleton = 1;
        bones.base = BASE;
        bones.owner = 2;
        bones.resource = "r".to_string();
        bones.lease = 500;
        host.now = 100;
        host.resolve_result = None;
        bones.tick(&mut host);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.resource(), "");

        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.skeleton = 1;
        bones.base = BASE;
        bones.owner = 2;
        bones.resource = "r".to_string();
        bones.lease = 500;
        host.now = 100;
        host.resolve_result = Some((3, 1));
        bones.tick(&mut host);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.resource(), "");

        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.skeleton = 1;
        bones.base = BASE;
        bones.owner = 2;
        bones.resource = "r".to_string();
        bones.lease = 500;
        host.now = 100;
        host.resolve_result = Some((2, 1));
        host.events.clear();
        bones.tick(&mut host);
        assert_eq!(host.events, vec!["tick", "resolve"]);
        assert_eq!(bones.skeleton(), 1);
        assert_eq!(bones.owner(), 2);
        assert_eq!(bones.resource(), "r");
    }

    #[test]
    fn scan_refuses_name_change_while_active_and_retries_after_reset() {
        let (mut host, mut bones, _) = scan_fixture();
        host.events.clear();
        let mut other = Scan::default();
        assert_eq!(bones.scan(&mut host, "other", &mut other), 0);
        assert_eq!(host.events, vec!["tick", "resolve"]);
        assert_eq!(bones.resource(), "ped");
        assert_eq!(bones.skeleton(), STATE);
        assert_eq!(bones.generation(), 1);

        let mut host = Mock::new();
        host.version = K_BUILD + 1;
        let mut bones = PlayerBones::new();
        let mut out = Scan::default();
        assert_eq!(bones.scan(&mut host, "x", &mut out), 0);
        assert_eq!(host.events, vec!["game_base", "version"]);
        assert_eq!(bones.resource(), "");
        assert_eq!(bones.generation(), 0);
    }

    #[test]
    fn scan_clears_same_name_and_increments_generation_with_wrap() {
        let (mut host, mut bones, out) = scan_fixture();
        bones.frames = 9;
        bones.active = STATE;
        bones.generation = u32::MAX;
        let mut passes = 0;
        assert!(bones.preview(&mut host, "ped", u32::MAX, &one_edit_batch(), &mut passes));
        assert_eq!(bones.active(), STATE);
        bones.failed = true;
        host.events.clear();
        host.lock_calls = 0;
        host.unlock_calls = 0;
        let mut next = Scan::default();
        assert_eq!(bones.scan(&mut host, "ped", &mut next), 1);
        assert_eq!(bones.generation(), 1);
        assert_eq!(bones.frames(), 0);
        assert!(!bones.failed());
        assert_eq!(bones.resource(), "ped");
        assert_eq!(bones.skeleton(), STATE);
        assert_eq!(bones.owner(), PED);
        assert_eq!(bones.rig().count, 2);
        assert_eq!(bones.lease(), host.now + K_LEASE_MS);
        assert_eq!(bones.active(), 0);
        assert_eq!(host.lock_calls, 1);
        assert_eq!(host.unlock_calls, 1);
        assert_eq!(next.count, out.count);
    }

    #[test]
    fn scan_returns_zero_when_resolve_or_sample_fails() {
        let mut host = Mock::with_heads();
        host.resolve_result = None;
        let mut bones = PlayerBones::new();
        let mut out = Scan::default();
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 0);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.resource(), "");
        assert_eq!(bones.generation(), 0);
        assert!(bones.original().is_some());

        let mut host = Mock::with_heads();
        let mut bones = PlayerBones::new();
        host.resolve_result = Some((PED, STATE));
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 0);
        assert_eq!(bones.skeleton(), 0);
        assert_eq!(bones.resource(), "");
        assert_eq!(bones.generation(), 0);
        assert_eq!(host.tag_calls.len(), 0);

        let mut host = Mock::with_heads();
        host.layout(1, 1, &[0]);
        host.parents.insert(0, 0);
        let mut bones = PlayerBones::new();
        assert_eq!(bones.scan(&mut host, "ped", &mut out), 0);
        assert_eq!(bones.resource(), "");
        assert_eq!(bones.generation(), 0);
    }

    #[test]
    fn preview_rejects_bad_state_name_token_and_invalid_batch_without_locking() {
        let (mut host, mut bones, _) = scan_fixture();
        let batch = one_edit_batch();
        let mut passes = 7;
        host.events.clear();
        host.lock_calls = 0;
        assert!(!bones.preview(&mut host, "other", 1, &batch, &mut passes));
        assert_eq!(host.events, vec!["tick", "resolve"]);
        assert_eq!(host.lock_calls, 0);
        assert_eq!(passes, 7);
        assert_eq!(bones.batch().count, 0);

        host.events.clear();
        assert!(!bones.preview(&mut host, "ped", 2, &batch, &mut passes));
        assert_eq!(host.lock_calls, 0);
        assert_eq!(passes, 7);
        assert_eq!(host.events, vec!["tick", "resolve"]);

        let mut bad = Batch {
            count: 1,
            rows: vec![edit_for(0)],
        };
        host.events.clear();
        assert!(!bones.preview(&mut host, "ped", 1, &bad, &mut passes));
        assert_eq!(host.lock_calls, 0);
        assert_eq!(passes, 7);
        assert_eq!(host.events, vec!["tick", "resolve"]);

        bad.count = -1;
        host.events.clear();
        assert!(!bones.preview(&mut host, "ped", 1, &bad, &mut passes));
        assert_eq!(host.lock_calls, 0);

        let mut fresh_host = Mock::new();
        let mut fresh = PlayerBones::new();
        assert!(!fresh.preview(&mut fresh_host, "ped", 1, &batch, &mut passes));
        assert!(fresh_host.events.is_empty());
        assert_eq!(fresh_host.lock_calls, 0);
    }

    #[test]
    fn preview_zero_batch_clears_active_and_failed_returns_false() {
        let (mut host, mut bones, _) = scan_fixture();
        let batch = one_edit_batch();
        let mut passes = 0;
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        assert_eq!(bones.active(), STATE);
        bones.frames = 4;
        host.now = 2000;
        host.events.clear();
        host.lock_calls = 0;
        let empty = zero_batch();
        assert!(bones.preview(&mut host, "ped", 1, &empty, &mut passes));
        assert_eq!(passes, 4);
        assert_eq!(bones.active(), 0);
        assert_eq!(bones.batch().count, 0);
        assert_eq!(bones.lease(), 62_000);
        assert_eq!(bones.expiry(), 5_500);
        assert_eq!(host.lock_calls, 1);
        assert_eq!(host.events.last().copied(), Some("unlock"));
        assert!(!host.gate_locked);

        let (mut host, mut bones, _) = scan_fixture();
        assert!(bones.preview(&mut host, "ped", 1, &batch, &mut passes));
        bones.failed = true;
        bones.frames = 6;
        let mut passes2 = 0;
        assert!(!bones.preview(&mut host, "ped", 1, &batch, &mut passes2));
        assert_eq!(passes2, 6);
        assert_eq!(bones.active(), 0);
        assert_eq!(bones.batch().count, 1);
        assert_eq!(bones.expiry(), 4500);
        assert!(!host.gate_locked);
    }

    #[test]
    fn shutdown_clears_active_and_disables_hook_only_when_installed() {
        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.active = STATE;
        bones.shutdown(&mut host);
        assert_eq!(bones.active(), 0);
        assert!(host.events.is_empty());
        assert!(host.mh_disable_calls.is_empty());

        let (mut host, mut bones, _) = scan_fixture();
        bones.active = STATE;
        host.events.clear();
        bones.shutdown(&mut host);
        assert_eq!(bones.active(), 0);
        assert_eq!(host.mh_disable_calls, vec![BASE + K_EVAL_RVA]);
        assert_eq!(host.events, vec!["mh_disable"]);
        assert_eq!(bones.original(), Some(0xABCD));
        assert_eq!(bones.skeleton(), STATE);
        assert_eq!(bones.resource(), "ped");
    }

    #[test]
    fn wrapper_methods_delegate_to_host_base() {
        let mut host = Mock::new();
        let mut bones = PlayerBones::new();
        bones.base = BASE;
        assert_eq!(bones.parent(&mut host, STATE, 5), 0);
        assert_eq!(host.parent_calls, vec![(STATE, 5)]);
        host.resolve_result = Some((PED, STATE));
        assert_eq!(bones.resolve(&mut host), Some((PED, STATE)));
        assert_eq!(host.events, vec!["parent", "resolve"]);
        host.events.clear();
        assert_eq!(bones.parent(&mut host, STATE, 5), 0);
        assert_eq!(host.events, vec!["parent"]);
    }
}
