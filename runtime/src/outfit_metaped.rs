use crate::outfit;

pub type Ped = u64;

pub const K_RESOLVE_RVA: u32 = 0x0526E340;
pub const K_META_RVA: u32 = 0x00FE83B0;
pub const K_NEW_INV_RVA: u32 = 0x01AD8D40;
pub const K_ATTACH_RVA: u32 = 0x01AD8A60;
pub const K_FILL_RVA: u32 = 0x02772770;
pub const K_BUILD_RVA: u32 = 0x027993D0;
pub const K_BUILT_RVA: u32 = 0x0384FD20;
pub const K_COPY20_RVA: u32 = 0x02FA9450;
pub const K_FAILED_RVA: u32 = 0x02799220;
pub const K_COPY4_RVA: u32 = 0x013B41F0;
pub const K_NOP_RVA: u32 = 0x00004380;
pub const K_PED_POOL_RVA: u32 = 0x0ABB6918;

pub const K_KEY_RVA: u32 = 0x01A67930;
pub const K_RESIDENT_RVA: u32 = 0x019E4DD0;
pub const K_REQUEST_RVA: u32 = 0x007A0E80;

pub const K_MODEL_INFO_OFF: u64 = 0x20;
pub const K_GENDER_OFF: u64 = 0x264;
pub const K_GENDER_OTHER: u32 = 0xF6A70676;
pub const K_WEAR_NATIVE: u64 = 0x33E8_0177_B03D_A5B6;
pub const K_TAKE_OFF_NATIVE: u64 = 0xD91A_A37E_72B9_1618;

pub const K_NEW_LOOK: u64 = 0xF3C8_7E2F_9F2F_F6B1;
pub const K_FREE_LOOK: u64 = 0x8D7F_C247_5110_7432;

pub const K_ECS_OFF: u64 = 0x9C;
pub const K_BUILD: u32 = 1794606036;
pub const K_META_HEAD: [u8; 12] = [
    0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameFn {
    pub rva: u32,
    pub head: [u8; 16],
    pub what: &'static str,
}

pub const K_RESOLVE_FN: GameFn = GameFn {
    rva: K_RESOLVE_RVA,
    head: [
        0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48,
    ],
    what: "metaped resolve",
};
pub const K_NEW_INV_FN: GameFn = GameFn {
    rva: K_NEW_INV_RVA,
    head: [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x8D, 0x0D, 0x67, 0xCD, 0xDB,
    ],
    what: "metaped new inv",
};
pub const K_ATTACH_FN: GameFn = GameFn {
    rva: K_ATTACH_RVA,
    head: [
        0x41, 0xB0, 0x02, 0xE9, 0xA8, 0x03, 0x00, 0x00, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
    ],
    what: "metaped attach",
};
pub const K_FILL_FN: GameFn = GameFn {
    rva: K_FILL_RVA,
    head: [
        0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xA8,
    ],
    what: "metaped fill",
};
pub const K_BUILD_FN: GameFn = GameFn {
    rva: K_BUILD_RVA,
    head: [
        0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, 0x89, 0xCE, 0x48, 0x8D,
    ],
    what: "metaped build",
};
pub const K_BUILT_FN: GameFn = GameFn {
    rva: K_BUILT_RVA,
    head: [
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x78, 0x44, 0x8B, 0x01, 0x49, 0x81, 0xF8, 0xFF, 0xFF, 0x01, 0x00,
    ],
    what: "metaped built",
};
pub const K_COPY20_FN: GameFn = GameFn {
    rva: K_COPY20_RVA,
    head: [
        0x48, 0x85, 0xC9, 0x74, 0x0E, 0x8B, 0x02, 0x89, 0x01, 0xC5, 0xF8, 0x10, 0x42, 0x04, 0xC5, 0xF8,
    ],
    what: "metaped copy20",
};
pub const K_FAILED_FN: GameFn = GameFn {
    rva: K_FAILED_RVA,
    head: [
        0x8B, 0x09, 0xE9, 0x99, 0x92, 0xFD, 0xFF, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
    ],
    what: "metaped failed",
};
pub const K_COPY4_FN: GameFn = GameFn {
    rva: K_COPY4_RVA,
    head: [
        0x48, 0x85, 0xC9, 0x74, 0x04, 0x8B, 0x02, 0x89, 0x01, 0xC3, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
    ],
    what: "metaped copy4",
};

pub const ON_FUNCTIONS: [GameFn; 9] = [
    K_RESOLVE_FN,
    K_NEW_INV_FN,
    K_ATTACH_FN,
    K_FILL_FN,
    K_BUILD_FN,
    K_BUILT_FN,
    K_COPY20_FN,
    K_FAILED_FN,
    K_COPY4_FN,
];

pub const K_KEY_FN: GameFn = GameFn {
    rva: K_KEY_RVA,
    head: [
        0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x44, 0x89, 0xC0, 0x44, 0x89, 0xC5, 0x89, 0x11,
    ],
    what: "piece key",
};
pub const K_RESIDENT_FN: GameFn = GameFn {
    rva: K_RESIDENT_RVA,
    head: [
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0x48, 0x8D, 0x7C, 0x24, 0x20, 0x48, 0x89,
    ],
    what: "piece resident",
};
pub const K_REQUEST_FN: GameFn = GameFn {
    rva: K_REQUEST_RVA,
    head: [
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x78, 0x4C, 0x89, 0xC8, 0x4C, 0x8B, 0x8C, 0x24, 0xB8, 0x00, 0x00,
    ],
    what: "piece request",
};

pub const PIECE_FUNCTIONS: [GameFn; 3] = [K_KEY_FN, K_RESIDENT_FN, K_REQUEST_FN];

pub const STEP_DRESS: [&str; 6] = [
    "no ped slot",
    "no look inventory",
    "inventory not tied to ped",
    "fill",
    "build not started",
    "started",
];

pub const STEP_REBUILD: [&str; 6] = [
    "no ped slot",
    "no outfit free",
    "the game would not copy the ped",
    "outfit not tied to the ped",
    "build not started",
    "started",
];

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn log(&mut self, line: String);
    fn native_exists(&mut self, hash: u64) -> bool;
    fn ped_valid(&mut self, p: Ped) -> bool;
    fn game_version(&mut self) -> u32;
    fn resolve_ped(&mut self, p: Ped) -> u64;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn call_meta(&mut self, ecs: u32) -> u64;
    fn game_key(&mut self, item: u32, gender: u32, pack: u32) -> Option<[u8; 16]>;
    fn resident(&mut self, key: &[u8; 16]) -> bool;
    fn request_piece_raw(&mut self, key: &[u8; 16]) -> Option<[u8; 16]>;
    fn dress_at(&mut self, ped: u64, refs: &[u32], count: u32) -> (i32, i32);
    fn rebuild_at(&mut self, ped: u64, p: Ped) -> (i32, i32);
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetaPed {
    pub on_state: i32,
    pub piece_state: i32,
    pub base: u64,
}

impl Default for MetaPed {
    fn default() -> Self {
        MetaPed {
            on_state: -1,
            piece_state: -1,
            base: 0,
        }
    }
}

impl MetaPed {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ready<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.on_state >= 0 {
            return self.on_state == 1;
        }
        self.on_state = 0;
        self.base = host.game_base();
        if self.base == 0 {
            host.log("outfit metaped: off: no game image".to_string());
            return false;
        }
        for f in ON_FUNCTIONS.iter() {
            if !host.head_matches(f.rva) {
                host.log(format!(
                    "outfit metaped: off: the {} at +0x{:X} is not what the dump has",
                    f.what, f.rva
                ));
                return false;
            }
        }
        self.on_state = 1;
        host.log("outfit metaped: on (the game's look-inventory dress path matches the dump)".to_string());
        true
    }

    pub fn piece_gender<H: Host + ?Sized>(&mut self, host: &mut H, p: Ped, gender: &mut u32) -> bool {
        let ped = host.resolve_ped(p);
        if ped == 0 {
            return false;
        }
        let Some(mi) = host.read_u64(ped.wrapping_add(K_MODEL_INFO_OFF)) else {
            return false;
        };
        if mi == 0 {
            return false;
        }
        let Some(h) = host.read_u32(mi.wrapping_add(K_GENDER_OFF)) else {
            return false;
        };
        *gender = if h != 0 && h != K_GENDER_OTHER { 1 } else { 0 };
        true
    }

    pub fn piece_ready<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.piece_state >= 0 {
            return self.piece_state == 1;
        }
        self.piece_state = 0;
        if !self.ready(host) {
            return false;
        }
        for f in PIECE_FUNCTIONS.iter() {
            if !host.head_matches(f.rva) {
                host.log(format!(
                    "outfit piece: off: the {} at +0x{:X} is not what the dump has",
                    f.what, f.rva
                ));
                return false;
            }
        }
        self.piece_state = 1;
        host.log("outfit piece: on (item key, resident test and loader match the dump)".to_string());
        true
    }

    pub fn piece_key<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        p: Ped,
        item: u32,
        pack: u32,
        key: &mut [u8; 16],
    ) -> bool {
        let mut gender = 0u32;
        if !self.piece_ready(host) || !self.piece_gender(host, p, &mut gender) {
            return false;
        }
        *key = [0u8; 16];
        let Some(mut k) = host.game_key(item, gender, pack) else {
            return false;
        };
        k[10] = 0x0F;
        *key = k;
        u32::from_le_bytes([k[0], k[1], k[2], k[3]]) == item
    }

    pub fn any_piece_key<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        p: Ped,
        item: u32,
        pack: u32,
        has_slot: bool,
        key: &mut [u8; 16],
    ) -> bool {
        if self.piece_key(host, p, item, pack, key) {
            return true;
        }
        let mut gender = 0u32;
        if !has_slot || !self.piece_ready(host) || !self.piece_gender(host, p, &mut gender) {
            return false;
        }
        *key = outfit::plain_piece_key(item, pack, gender);
        true
    }

    pub fn piece_resident<H: Host + ?Sized>(&mut self, host: &mut H, key: &[u8; 16]) -> bool {
        host.resident(key)
    }

    pub fn piece_request<H: Host + ?Sized>(&mut self, host: &mut H, key: &[u8; 16]) -> bool {
        let Some(out) = host.request_piece_raw(key) else {
            return false;
        };
        out[..12] == key[..12]
    }

    pub fn component_owner<H: Host + ?Sized>(&mut self, host: &mut H, me: Ped) -> u64 {
        if host.game_version() != K_BUILD || !self.ready(host) {
            return 0;
        }
        let ped = host.resolve_ped(me);
        if ped == 0 {
            return 0;
        }
        let Some(ecs) = host.read_u32(ped.wrapping_add(K_ECS_OFF)) else {
            return 0;
        };
        let mut got = [0u8; 12];
        if !host.read_bytes(self.base.wrapping_add(K_META_RVA as u64), &mut got) || got != K_META_HEAD {
            return 0;
        }
        host.call_meta(ecs)
    }

    pub fn dress_ped<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        p: Ped,
        items: &[outfit::Item],
        variants: bool,
    ) -> Result<(), &'static str> {
        if !self.ready(host) {
            return Err("metaped path off");
        }
        if !host.ped_valid(p) {
            return Err("no ped");
        }
        let ped = host.resolve_ped(p);
        if ped == 0 {
            return Err("could not resolve ped");
        }
        let mut refs = Vec::with_capacity(items.len() * 2);
        for it in items {
            refs.push(it.hash);
            refs.push(if variants { it.variant } else { 0 });
        }
        let (r, step) = host.dress_at(ped, &refs, items.len() as u32);
        if r < 0 {
            host.log(format!("outfit metaped: dress fault at step {}", step));
            self.on_state = 0;
            return Err("dress faulted");
        }
        if r == 0 {
            let idx = if step < 0 {
                0
            } else if step > 5 {
                5
            } else {
                step as usize
            };
            return Err(STEP_DRESS[idx]);
        }
        Ok(())
    }

    pub fn rebuild_ped<H: Host + ?Sized>(&mut self, host: &mut H, p: Ped) -> Result<(), &'static str> {
        if !self.ready(host)
            || !host.native_exists(K_NEW_LOOK)
            || !host.native_exists(K_FREE_LOOK)
        {
            return Err("not available");
        }
        let ped = if host.ped_valid(p) { host.resolve_ped(p) } else { 0 };
        if ped == 0 {
            return Err("could not resolve ped");
        }
        let (r, step) = host.rebuild_at(ped, p);
        if r > 0 {
            return Ok(());
        }
        if r < 0 {
            host.log(format!("outfit metaped: rebuild fault at step {}", step));
            self.on_state = 0;
            return Err("rebuild faulted");
        }
        let idx = if step < 0 {
            0
        } else if step > 5 {
            5
        } else {
            step as usize
        };
        Err(STEP_REBUILD[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const PED: Ped = 0x100;

    struct Mock {
        base: u64,
        bad_heads: BTreeSet<u32>,
        logs: Vec<String>,
        w64: BTreeMap<u64, u64>,
        w32: BTreeMap<u64, u32>,
        bytes: BTreeMap<u64, u8>,
        natives: BTreeSet<u64>,
        valid_peds: BTreeSet<Ped>,
        resolution: BTreeMap<Ped, u64>,
        version: u32,
        meta_call: BTreeMap<u32, u64>,
        key_result: Option<[u8; 16]>,
        key_calls: Vec<(u32, u32, u32)>,
        resident: bool,
        request_result: Option<[u8; 16]>,
        request_calls: Vec<[u8; 16]>,
        dress_result: (i32, i32),
        dress_calls: Vec<(u64, Vec<u32>, u32)>,
        rebuild_result: (i32, i32),
        rebuild_calls: Vec<(u64, Ped)>,
    }

    impl Mock {
        fn new() -> Self {
            let mut valid_peds = BTreeSet::new();
            valid_peds.insert(PED);
            Mock {
                base: 0x1_4000_0000,
                bad_heads: BTreeSet::new(),
                logs: Vec::new(),
                w64: BTreeMap::new(),
                w32: BTreeMap::new(),
                bytes: BTreeMap::new(),
                natives: BTreeSet::new(),
                valid_peds,
                resolution: BTreeMap::new(),
                version: K_BUILD,
                meta_call: BTreeMap::new(),
                key_result: None,
                key_calls: Vec::new(),
                resident: false,
                request_result: None,
                request_calls: Vec::new(),
                dress_result: (1, 5),
                dress_calls: Vec::new(),
                rebuild_result: (1, 5),
                rebuild_calls: Vec::new(),
            }
        }

        fn with_meta_head(&mut self, good: bool) {
            for (i, b) in K_META_HEAD.iter().enumerate() {
                let v = if good || i != 0 { *b } else { 0 };
                self.bytes.insert(self.base + K_META_RVA as u64 + i as u64, v);
            }
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn head_matches(&mut self, rva: u32) -> bool {
            !self.bad_heads.contains(&rva)
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }

        fn ped_valid(&mut self, p: Ped) -> bool {
            self.valid_peds.contains(&p)
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn resolve_ped(&mut self, p: Ped) -> u64 {
            *self.resolution.get(&p).unwrap_or(&0)
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.w64.get(&addr).copied()
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.w32.get(&addr).copied()
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            let mut buf = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                match self.bytes.get(&addr.wrapping_add(i as u64)) {
                    Some(b) => buf.push(*b),
                    None => return false,
                }
            }
            out.copy_from_slice(&buf);
            true
        }

        fn call_meta(&mut self, ecs: u32) -> u64 {
            *self.meta_call.get(&ecs).unwrap_or(&0)
        }

        fn game_key(&mut self, item: u32, gender: u32, pack: u32) -> Option<[u8; 16]> {
            self.key_calls.push((item, gender, pack));
            self.key_result
        }

        fn resident(&mut self, _key: &[u8; 16]) -> bool {
            self.resident
        }

        fn request_piece_raw(&mut self, key: &[u8; 16]) -> Option<[u8; 16]> {
            self.request_calls.push(*key);
            self.request_result
        }

        fn dress_at(&mut self, ped: u64, refs: &[u32], count: u32) -> (i32, i32) {
            self.dress_calls.push((ped, refs.to_vec(), count));
            self.dress_result
        }

        fn rebuild_at(&mut self, ped: u64, p: Ped) -> (i32, i32) {
            self.rebuild_calls.push((ped, p));
            self.rebuild_result
        }
    }

    #[test]
    fn ready_latches_base_heads_and_logs() {
        let mut h = Mock::new();
        h.base = 0;
        let mut m = MetaPed::new();
        assert!(!m.ready(&mut h));
        assert_eq!(h.logs, vec!["outfit metaped: off: no game image".to_string()]);
        assert_eq!(m.on_state, 0);
        assert!(!m.ready(&mut h));
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        h.bad_heads.insert(K_RESOLVE_FN.rva);
        let mut m = MetaPed::new();
        assert!(!m.ready(&mut h));
        assert_eq!(
            h.logs,
            vec!["outfit metaped: off: the metaped resolve at +0x526E340 is not what the dump has".to_string()]
        );
        assert_eq!(m.on_state, 0);

        let mut h = Mock::new();
        let mut m = MetaPed::new();
        assert!(m.ready(&mut h));
        assert_eq!(m.on_state, 1);
        assert!(m.ready(&mut h));
        assert_eq!(
            h.logs,
            vec!["outfit metaped: on (the game's look-inventory dress path matches the dump)".to_string()]
        );
    }

    #[test]
    fn piece_ready_checks_three_heads_and_caches_refusal() {
        let mut h = Mock::new();
        h.bad_heads.insert(K_RESIDENT_FN.rva);
        let mut m = MetaPed::new();
        assert!(!m.piece_ready(&mut h));
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[0], "outfit metaped: on (the game's look-inventory dress path matches the dump)");
        assert_eq!(
            h.logs[1],
            "outfit piece: off: the piece resident at +0x19E4DD0 is not what the dump has"
        );
        assert_eq!(m.piece_state, 0);
        h.bad_heads.clear();
        assert!(!m.piece_ready(&mut h));
        assert_eq!(h.logs.len(), 2);

        let mut h = Mock::new();
        h.bad_heads.insert(K_RESOLVE_FN.rva);
        let mut m = MetaPed::new();
        assert!(!m.piece_ready(&mut h));
        assert_eq!(m.piece_state, 0);
        h.bad_heads.clear();
        assert!(!m.piece_ready(&mut h));
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        let mut m = MetaPed::new();
        assert!(m.piece_ready(&mut h));
        assert_eq!(m.piece_state, 1);
        assert_eq!(
            h.logs[1],
            "outfit piece: on (item key, resident test and loader match the dump)"
        );
        assert!(m.piece_ready(&mut h));
        assert_eq!(h.logs.len(), 2);
    }

    #[test]
    fn piece_key_gender_check_and_plain_fallback() {
        let mut h = Mock::new();
        h.resolution.insert(PED, 0x1000);
        h.w64.insert(0x1020, 0x2000);
        h.w32.insert(0x2264, 0x1234);
        let mut m = MetaPed::new();
        let item = 0xAABBCCDD;
        let pack = 0x44E21C90;
        let mut key = [0u8; 16];
        assert!(!m.piece_key(&mut h, PED, item, pack, &mut key));

        let mut raw = [0xAAu8; 16];
        raw[..4].copy_from_slice(&item.to_le_bytes());
        h.key_result = Some(raw);
        assert!(m.piece_key(&mut h, PED, item, pack, &mut key));
        assert_eq!(h.key_calls.len(), 2);
        assert_eq!(h.key_calls[0], (item, 1, pack));
        assert_eq!(h.key_calls[1], (item, 1, pack));
        assert_eq!(key[10], 0x0F);
        assert_eq!(u32::from_le_bytes([key[0], key[1], key[2], key[3]]), item);
        assert_eq!(key[15], 0xAA);

        let mut raw_bad = [0u8; 16];
        raw_bad[0] = 1;
        h.key_result = Some(raw_bad);
        assert!(!m.piece_key(&mut h, PED, item, pack, &mut key));

        h.key_result = None;
        let mut plain = [0u8; 16];
        assert!(m.any_piece_key(&mut h, PED, item, 0, true, &mut plain));
        assert_eq!(plain, outfit::plain_piece_key(item, 0, 1));
        assert!(!m.any_piece_key(&mut h, PED, item, 0, false, &mut plain));

        h.w32.insert(0x2264, K_GENDER_OTHER);
        let mut zero = [0u8; 16];
        assert!(m.any_piece_key(&mut h, PED, item, 9, true, &mut zero));
        assert_eq!(zero, outfit::plain_piece_key(item, 9, 0));

        h.resolution.clear();
        let mut g = 0u32;
        assert!(!m.piece_gender(&mut h, PED, &mut g));
        assert!(!m.any_piece_key(&mut h, PED, item, 0, true, &mut zero));
    }

    #[test]
    fn piece_resident_and_request_compare_twelve_bytes() {
        let mut m = MetaPed::new();
        let mut h = Mock::new();
        let mut key = [7u8; 16];
        key[15] = 0;
        h.resident = false;
        assert!(!m.piece_resident(&mut h, &key));
        h.resident = true;
        assert!(m.piece_resident(&mut h, &key));

        h.request_result = None;
        assert!(!m.piece_request(&mut h, &key));
        let mut out = key;
        out[12] = 0xFF;
        h.request_result = Some(out);
        assert!(m.piece_request(&mut h, &key));
        assert_eq!(h.request_calls.last(), Some(&key));
        out[11] = 0xFE;
        h.request_result = Some(out);
        assert!(!m.piece_request(&mut h, &key));
    }

    #[test]
    fn component_owner_requires_build_ecs_and_meta_head() {
        let mut h = Mock::new();
        h.version = 1794606035;
        let mut m = MetaPed::new();
        assert_eq!(m.component_owner(&mut h, PED), 0);
        assert_eq!(m.on_state, -1);

        h.version = K_BUILD;
        m = MetaPed::new();
        assert_eq!(m.component_owner(&mut h, PED), 0);
        assert_eq!(m.on_state, 1);

        h.resolution.insert(PED, 0x1000);
        assert_eq!(m.component_owner(&mut h, PED), 0);
        h.w32.insert(0x109C, 0x55);
        h.with_meta_head(false);
        assert_eq!(m.component_owner(&mut h, PED), 0);
        h.with_meta_head(true);
        h.meta_call.insert(0x55, 0x7777);
        assert_eq!(m.component_owner(&mut h, PED), 0x7777);
    }

    #[test]
    fn dress_ped_builds_pair_refs_and_maps_steps() {
        let mut h = Mock::new();
        h.resolution.insert(PED, 0x5000);
        let mut m = MetaPed::new();
        let items = vec![
            outfit::Item { hash: 0x11, variant: 0x22, cat: 0 },
            outfit::Item { hash: 0x33, variant: 0x44, cat: 0 },
        ];
        assert_eq!(m.dress_ped(&mut h, PED, &items, false), Ok(()));
        assert_eq!(h.dress_calls.last(), Some(&(0x5000, vec![0x11, 0, 0x33, 0], 2)));
        assert_eq!(m.dress_ped(&mut h, PED, &items, true), Ok(()));
        assert_eq!(h.dress_calls.last(), Some(&(0x5000, vec![0x11, 0x22, 0x33, 0x44], 2)));
        assert_eq!(m.dress_ped(&mut h, PED, &[], false), Ok(()));
        assert_eq!(h.dress_calls.last(), Some(&(0x5000, vec![], 0)));

        h.dress_result = (0, 2);
        assert_eq!(m.dress_ped(&mut h, PED, &items, false), Err("inventory not tied to ped"));
        h.dress_result = (0, 9);
        assert_eq!(m.dress_ped(&mut h, PED, &items, false), Err("started"));
        h.dress_result = (0, 0);
        assert_eq!(m.dress_ped(&mut h, PED, &items, false), Err("no ped slot"));

        h.dress_result = (-1, 3);
        assert_eq!(m.dress_ped(&mut h, PED, &items, false), Err("dress faulted"));
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit metaped: dress fault at step 3"));
        assert_eq!(m.on_state, 0);
        assert_eq!(m.dress_ped(&mut h, PED, &items, false), Err("metaped path off"));

        let mut h = Mock::new();
        h.resolution.insert(PED, 0x5000);
        let mut m = MetaPed::new();
        let mut bad = PED;
        bad += 1;
        assert_eq!(m.dress_ped(&mut h, bad, &items, false), Err("no ped"));
        h.valid_peds.insert(bad);
        assert_eq!(m.dress_ped(&mut h, bad, &items, false), Err("could not resolve ped"));
    }

    #[test]
    fn rebuild_ped_requires_natives_and_maps_steps() {
        let mut h = Mock::new();
        h.resolution.insert(PED, 0x5000);
        let mut m = MetaPed::new();
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("not available"));
        h.natives.insert(K_NEW_LOOK);
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("not available"));
        h.natives.insert(K_FREE_LOOK);
        assert_eq!(m.rebuild_ped(&mut h, PED), Ok(()));
        assert_eq!(h.rebuild_calls, vec![(0x5000, PED)]);

        h.rebuild_result = (0, 1);
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("no outfit free"));
        h.rebuild_result = (0, 3);
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("outfit not tied to the ped"));
        h.rebuild_result = (0, 5);
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("started"));
        h.rebuild_result = (-1, 4);
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("rebuild faulted"));
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit metaped: rebuild fault at step 4"));
        assert_eq!(m.on_state, 0);

        let mut h = Mock::new();
        h.natives.insert(K_NEW_LOOK);
        h.natives.insert(K_FREE_LOOK);
        let mut m = MetaPed::new();
        assert_eq!(m.rebuild_ped(&mut h, PED), Err("could not resolve ped"));
    }
}
