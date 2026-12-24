use std::collections::{BTreeMap, BTreeSet};

use crate::outfit;
use crate::outfit_metaped::{self, GameFn, MetaPed};
use crate::wire::{ENTITY_PED, ENTITY_PLAYER};

pub type Ped = u64;

pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_OWNER_SCRIPT: i32 = 6;
pub const K_CLOTHES_PART: i32 = 5;
pub const K_MAX_ITEMS: u32 = 255;
pub const K_ITEM_COUNT: u32 = 76;
pub const K_ITEMS: u32 = 80;
pub const K_REF_SCALE: u32 = 0x5C;
pub const K_REF_COUNT: u32 = 0x6C;
pub const K_REFS: u32 = 0x70;
pub const K_LOCK_READ: u32 = 0x27724C7;
pub const K_LOCK: u32 = 0x7895AB8;
pub const K_LOCK_READ_HEAD: [u8; 7] = [0x48, 0x8D, 0x0D, 0xEA, 0x35, 0x12, 0x05];
pub const K_ITEM_BODY: u32 = 0x3E49960;
pub const K_ITEM_BODY_HEAD: [u8; 17] = [
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD6, 0x89, 0xCA, 0x44, 0x89, 0xC3, 0x44, 0x89, 0xC1,
];
pub const K_BODIES_ADD: u32 = 0x2776A40;
pub const K_BODIES_COUNT: u32 = 0x78A94DC;
pub const K_BODIES_ADD_HEAD: [u8; 24] = [
    0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x05, 0x8E, 0x2A, 0x13, 0x05, 0x8B,
    0x15, 0x84, 0x2A, 0x13, 0x05,
];

pub const K_CREATE: u64 = 0xF3C8_7E2F_9F2F_F6B1;
pub const K_RELEASE: u64 = 0x8D7F_C247_5110_7432;
pub const K_CAPTURE: u64 = 0xB50C_7619_AE6B_8700;
pub const K_ADD_ITEM: u64 = 0x7022_29C7_0178_11F7;
pub const K_REQUEST_ID: u64 = 0xAFA0_9F8B_EEEE_7FB7;
pub const K_IS_LOADED: u64 = 0xFCB8_DFE9_6657_55DB;
pub const K_APPLY: u64 = 0x33E8_0177_B03D_A5B6;
pub const K_BODY: u64 = 0xC4A6_6B60_B1AB_2291;
pub const K_SLOT: u64 = 0xDD88_0D8F_2B94_52E2;
pub const K_FITS: u64 = 0x8822_848B_713C_385E;

pub const K_REQUEST: GameFn = GameFn {
    rva: 0x027993D0,
    head: [
        0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, 0x89, 0xCE, 0x48, 0x8D,
    ],
    what: "outfit request",
};
pub const K_LOCK_ENTER: GameFn = GameFn {
    rva: 0x00004B40,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48,
    ],
    what: "lock enter",
};
pub const K_LOCK_LEAVE: GameFn = GameFn {
    rva: 0x04D9DAB0,
    head: [
        0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
    ],
    what: "lock leave",
};
pub const K_LOOKUP: GameFn = GameFn {
    rva: 0x02772490,
    head: [
        0x0F, 0xB7, 0xC1, 0x3B, 0x05, 0x3B, 0x10, 0x13, 0x05, 0x73, 0x21, 0xC1, 0xE0, 0x07, 0x48, 0x8D,
    ],
    what: "outfit lookup",
};
pub const K_REF_STREAM: GameFn = GameFn {
    rva: 0x007A0E80,
    head: [
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x78, 0x4C, 0x89, 0xC8, 0x4C, 0x8B, 0x8C, 0x24, 0xB8, 0x00, 0x00,
    ],
    what: "outfit asset stream",
};
pub const K_OBJECT_FROM_REF: GameFn = GameFn {
    rva: 0x00C51680,
    head: [
        0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48,
    ],
    what: "object lookup",
};
pub const K_PED_CLOTHES: GameFn = GameFn {
    rva: 0x050A16E0,
    head: [
        0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x34, 0x81, 0xE1,
    ],
    what: "clothes",
};

pub const ON_FUNCTIONS: [GameFn; 6] = [
    K_REQUEST,
    K_LOCK_ENTER,
    K_LOCK_LEAVE,
    K_LOOKUP,
    K_OBJECT_FROM_REF,
    K_PED_CLOTHES,
];

pub const ON_NATIVES: [u64; 7] = [
    K_CREATE, K_RELEASE, K_CAPTURE, K_ADD_ITEM, K_REQUEST_ID, K_IS_LOADED, K_APPLY,
];

pub const BODY_NATIVES: [u64; 3] = [K_BODY, K_SLOT, K_FITS];

pub const RATE_LIMIT: i32 = 30;
pub const RATE_WINDOW_MS: u64 = 60_000;

#[derive(Debug, Clone, Default)]
pub struct RateLog {
    pub start: u64,
    pub n: i32,
    pub dropped: i32,
}

impl RateLog {
    pub fn ok<H: Host + ?Sized>(&mut self, host: &mut H, now: u64, prefix: &str) -> bool {
        if now.wrapping_sub(self.start) >= RATE_WINDOW_MS {
            if self.dropped != 0 {
                host.log(format!(
                    "{} {} more lines not written in the last minute",
                    prefix, self.dropped
                ));
            }
            self.start = now;
            self.n = 0;
            self.dropped = 0;
        }
        if self.n >= RATE_LIMIT {
            self.dropped += 1;
            return false;
        }
        self.n += 1;
        true
    }
}

#[derive(Debug, Clone, Default)]
pub struct Remote {
    pub spawned: bool,
    pub kind: u8,
    pub ped: Ped,
    pub name: String,
    pub model: u64,
    pub spawned_model: u64,
    pub outfit_want: u32,
    pub outfit_have: u32,
    pub outfit_miss: u32,
}

pub trait Host: outfit_metaped::Host {
    fn my_id(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;

    fn outfit_sync(&mut self) -> bool;
    fn outfit_body(&mut self) -> i32;
    fn outfit_allow(&mut self) -> bool;
    fn outfit_mode(&mut self) -> i32;
    fn outfit_ref(&mut self) -> i32;
    fn npc_outfit(&mut self) -> bool;
    fn npc_outfit_ref(&mut self) -> i32;
    fn npc_outfit_fallback(&mut self) -> bool;

    fn push_node(&mut self, net: u16, node: u8, body: &[u8]);
    fn head_text(&mut self, rva: u32) -> String;
    fn plausible_ptr(&mut self, p: u64) -> bool;

    fn ped_id(&mut self, p: Ped) -> u32;
    fn ped_part(&mut self, base: u64, part: i32, id: u32) -> u64;
    fn ped_orders_ok(&mut self, p: Ped) -> bool;

    fn n_create(&mut self) -> Option<u32>;
    fn n_release(&mut self, h: u32);
    fn n_capture(&mut self, p: Ped, h: u32) -> bool;
    fn n_add_item(&mut self, h: u32, key: u64) -> bool;
    fn n_request_id(&mut self, h: u32) -> Option<[u64; 2]>;
    fn n_is_loaded(&mut self, req: &[u64; 2]) -> bool;
    fn n_body(&mut self, p: Ped, h: u32) -> bool;
    fn n_slot(&mut self, item: u32) -> u32;
    fn n_fits(&mut self, p: Ped, item: u32) -> bool;
    fn n_apply(&mut self, p: Ped, req: &[u64; 2]) -> bool;
    fn request_outfit(&mut self, h: u32) -> bool;
    fn lock_call(&mut self, rva: u32) -> bool;
    fn lookup(&mut self, h: u32) -> u64;

    fn stream_ref_raw(&mut self, r: &outfit::AssetRef) -> Option<[u32; 3]>;
    fn remove_local_piece(&mut self, p: Ped, item: u32) -> bool;
    fn wear_local_piece(&mut self, p: Ped, key: &[u8; 16]) -> bool;
    fn item_body(&mut self, hash: u32, variant: u32) -> u64;
    fn add_body(&mut self, key: u64) -> bool;

    fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]>;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn set_outfit_report(&mut self, net: u16, want: u32, have: u32, miss: u32);
}

#[derive(Debug, Clone, Default)]
pub struct LoosePiece {
    pub hash: u32,
    pub key: [u8; 16],
    pub retry: u64,
    pub asked: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Loose {
    pub owner: Ped,
    pub pieces: Vec<LoosePiece>,
    pub started: u64,
    pub total: usize,
    pub on: usize,
}

impl Loose {
    pub fn clear(&mut self) {
        self.pieces.clear();
        self.total = 0;
        self.on = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RefState {
    #[default]
    None,
    Streaming,
    Applied,
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct Copy {
    pub parts: outfit::Assembler,
    pub list: outfit::List,
    pub fold: u32,
    pub ped: Ped,
    pub ped_since: u64,
    pub dressed_fold: u32,
    pub model_said: u64,
    pub waits_since: u64,
    pub busy: bool,
    pub job: outfit::Dress,
    pub job_fold: u32,
    pub handle: u32,
    pub holding: bool,
    pub req: [u64; 2],
    pub refused: i32,
    pub refused_hashes: Vec<u32>,
    pub own: outfit::List,
    pub own_read: bool,
    pub own_tried: bool,
    pub use_own: bool,
    pub put: outfit::List,
    pub left: i32,
    pub metaped_path: bool,
    pub metaped_tried: bool,
    pub refs: outfit::Refs,
    pub ref_state: RefState,
    pub ref_used: outfit::AssetRef,
    pub ref_req: [u64; 2],
    pub ref_since: u64,
    pub ref_fold: u32,
    pub ref_applied_at: u64,
    pub loose: Loose,
}

#[derive(Debug, Clone, Default)]
pub struct LocalPiece {
    pub owner: Ped,
    pub key: [u8; 16],
    pub started: u64,
    pub retry: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LocalRefs {
    pub owner: Ped,
    pub r#ref: outfit::AssetRef,
    pub req: [u64; 2],
    pub started: u64,
    pub state: i32,
}

#[derive(Debug, Clone, Default)]
pub struct LocalDress {
    pub owner: Ped,
    pub list: outfit::List,
    pub put: outfit::List,
    pub job: outfit::Dress,
    pub handle: u32,
    pub req: [u64; 2],
    pub refused: i32,
    pub left: i32,
    pub active: bool,
    pub holding: bool,
}

#[derive(Debug, Clone)]
pub struct OutfitSync {
    pub on_state: i32,
    pub allow: bool,
    pub allow_seen: BTreeSet<u64>,
    pub bodies_added: i32,
    pub body: i32,
    pub base: u64,
    pub rate: RateLog,
    pub fallbacks: i32,
    pub mine: outfit::List,
    pub mine_fold: u32,
    pub sent_fold: u32,
    pub have_mine: bool,
    pub last_read: u64,
    pub read_fails: i32,
    pub mine_refs_sent: Vec<u8>,
    pub ref_stream: i32,
    pub refs_applied: i32,
    pub refs_failed: i32,
    pub refs_streaming: i32,
    pub copies: BTreeMap<u16, Copy>,
    pub active: u16,
    pub active_set: bool,
    pub dressed: i32,
    pub partial: i32,
    pub failed: i32,
    pub local_piece: LocalPiece,
    pub local_refs: LocalRefs,
    pub local_dress: LocalDress,
    pub local_loose: Loose,
    pub local_worn: Vec<(u32, u64)>,
    pub meta: MetaPed,
    pub diff_rate: RateLog,
}

impl Default for OutfitSync {
    fn default() -> Self {
        OutfitSync {
            on_state: -1,
            allow: false,
            allow_seen: BTreeSet::new(),
            bodies_added: 0,
            body: 0,
            base: 0,
            rate: RateLog::default(),
            fallbacks: 0,
            mine: outfit::List::new(),
            mine_fold: 0,
            sent_fold: 0,
            have_mine: false,
            last_read: 0,
            read_fails: 0,
            mine_refs_sent: Vec::new(),
            ref_stream: -1,
            refs_applied: 0,
            refs_failed: 0,
            refs_streaming: 0,
            copies: BTreeMap::new(),
            active: 0,
            active_set: false,
            dressed: 0,
            partial: 0,
            failed: 0,
            local_piece: LocalPiece::default(),
            local_refs: LocalRefs::default(),
            local_dress: LocalDress::default(),
            local_loose: Loose::default(),
            local_worn: Vec::new(),
            meta: MetaPed::default(),
            diff_rate: RateLog::default(),
        }
    }
}

pub fn text(l: &[outfit::Item], max: usize) -> String {
    let mut s = String::new();
    for (i, it) in l.iter().take(max).enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("{:08X}:{}", it.hash, it.variant));
    }
    if l.len() > max {
        s.push_str(" ...");
    }
    s
}

pub fn has_clothes<H: Host + ?Sized>(host: &mut H, base: u64, p: Ped) -> bool {
    let id = host.ped_id(p);
    id != 0 && (id & 0x3E0000) == 0x60000 && host.ped_part(base, K_CLOTHES_PART, id) != 0
}

pub fn ref_mode<H: Host + ?Sized>(host: &mut H, kind: u8) -> i32 {
    if kind == ENTITY_PED {
        if host.npc_outfit() {
            host.npc_outfit_ref()
        } else {
            0
        }
    } else if kind == ENTITY_PLAYER {
        host.outfit_ref()
    } else {
        0
    }
}

pub fn refs_dress(c: &mut Copy, kind: u8, mode: i32, ref_stream: i32) -> bool {
    if mode == 0 || ref_stream != 1 {
        return false;
    }
    match c.ref_state {
        RefState::None => !c.refs.refs.is_empty() && c.refs.refs[0].plausible(),
        RefState::Streaming => true,
        RefState::Applied => {
            if mode != 1 {
                return false;
            }
            if kind != ENTITY_PLAYER {
                return true;
            }
            if c.ref_fold == 0 {
                c.ref_fold = c.fold;
            }
            c.ref_fold == c.fold
        }
        RefState::Failed => false,
    }
}

pub fn release_job<H: Host + ?Sized>(host: &mut H, c: &mut Copy) {
    if c.holding {
        host.n_release(c.handle);
    }
    c.holding = false;
    c.handle = 0;
}

pub fn choose<H: Host + ?Sized>(
    host: &mut H,
    p: Ped,
    l: &outfit::List,
    put: &mut outfit::List,
    left: &mut i32,
    body: i32,
) {
    put.clear();
    *left = 0;
    if body == 0 {
        put.extend_from_slice(l);
        return;
    }
    for it in l {
        if host.n_slot(it.hash) != 0 {
            put.push(*it);
        } else {
            *left += 1;
        }
    }
    if body < 2 {
        return;
    }
    let mut fit = outfit::List::new();
    for it in put.iter() {
        if host.n_fits(p, it.hash) {
            fit.push(*it);
        }
    }
    if fit.is_empty() {
        return;
    }
    *left += (put.len() - fit.len()) as i32;
    put.clear();
    put.extend_from_slice(&fit);
}

impl OutfitSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.on_state >= 0 {
            return self.on_state == 1;
        }
        self.on_state = 0;
        if !host.outfit_sync() {
            host.log("outfit: off: outfit_sync=0".to_string());
            return false;
        }
        self.base = host.game_base();
        if self.base == 0 {
            host.log("outfit: off: no game image".to_string());
            return false;
        }
        for f in ON_FUNCTIONS.iter() {
            if !host.head_matches(f.rva) {
                let ht = host.head_text(f.rva);
                host.log(format!(
                    "outfit: off: the {} at +0x{:X} is not what the dump has ({})",
                    f.what, f.rva, ht
                ));
                return false;
            }
        }
        let mut head = [0u8; 7];
        if !host.read_bytes(self.base.wrapping_add(K_LOCK_READ as u64), &mut head)
            || head != K_LOCK_READ_HEAD
        {
            let ht = host.head_text(K_LOCK_READ);
            host.log(format!(
                "outfit: off: the read of the outfit lock at +0x{:X} is not what the dump has ({})",
                K_LOCK_READ, ht
            ));
            return false;
        }
        for n in ON_NATIVES.iter() {
            if !host.native_exists(*n) {
                host.log(format!(
                    "outfit: off: native 0x{:016X} is not in this game",
                    n
                ));
                return false;
            }
        }
        self.on_state = 1;
        host.log(format!(
            "outfit: on (node {}; 5 functions match the dump, 7 natives found; ours read once a second, copies dressed one at a time, nearest first, the next once one is read back: up to {} passes, {} attempts, kept {} s)",
            outfit::NODE_OUTFIT,
            outfit::K_PASSES,
            outfit::K_ATTEMPTS,
            outfit::K_KEEP / 1000
        ));
        self.body = host.outfit_body();
        for n in BODY_NATIVES.iter() {
            if self.body == 0 || (*n == K_FITS && self.body < 2) || host.native_exists(*n) {
                continue;
            }
            host.log(format!(
                "outfit: native 0x{:016X} is not in this game: {}",
                n,
                if *n == K_FITS {
                    "no fit test (outfit_body=1)"
                } else {
                    "body step off, every item put in"
                }
            ));
            self.body = if *n == K_FITS { 1 } else { 0 };
        }
        self.allow = false;
        if !host.outfit_allow() {
            host.log("outfit: allowed bodies off (outfit_allow=0)".to_string());
        } else {
            let mut a = [0u8; 17];
            let mut b = [0u8; 24];
            if !host.read_bytes(self.base.wrapping_add(K_ITEM_BODY as u64), &mut a)
                || a != K_ITEM_BODY_HEAD
            {
                let ht = host.head_text(K_ITEM_BODY);
                host.log(format!(
                    "outfit: allowed bodies off: the item body lookup at +0x{:X} is not what the dump has ({})",
                    K_ITEM_BODY, ht
                ));
            } else if !host.read_bytes(self.base.wrapping_add(K_BODIES_ADD as u64), &mut b)
                || b != K_BODIES_ADD_HEAD
            {
                let ht = host.head_text(K_BODIES_ADD);
                host.log(format!(
                    "outfit: allowed bodies off: the body list add at +0x{:X} is not what the dump has ({})",
                    K_BODIES_ADD, ht
                ));
            } else {
                self.allow = true;
                let n = host
                    .read_u32(self.base.wrapping_add(K_BODIES_COUNT as u64))
                    .unwrap_or(0);
                host.log(format!(
                    "outfit: allowed bodies on (2 functions match the dump; {} bodies in the game's list now)",
                    n
                ));
            }
        }
        if self.body == 0 {
            let off = if host.outfit_body() != 0 {
                ""
            } else {
                " (outfit_body=0)"
            };
            host.log(format!("outfit: body step off{}", off));
        } else {
            host.log(format!(
                "outfit: body step on: the copy's body first, then only items with a slot{}",
                if self.body == 2 { " that fit it" } else { "" }
            ));
        }
        let mode = host.outfit_mode();
        if mode == 1 || mode == 2 {
            let _ = self.meta.ready(host);
        }
        host.log(format!(
            "outfit: mode {} (outfit_mode={})",
            if mode == 1 {
                "metaped"
            } else if mode == 2 {
                "auto"
            } else {
                "pool"
            },
            mode
        ));
        true
    }

    pub fn items<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        h: u32,
        out: &mut outfit::List,
    ) -> bool {
        out.clear();
        if !host.lock_call(K_LOCK_ENTER.rva) {
            return false;
        }
        let e = host.lookup(h);
        let mut p = 0u64;
        let mut n = 0u32;
        let mut ok = false;
        if e != 0 {
            if let Some(v) = host.read_u32(e.wrapping_add(K_ITEM_COUNT as u64)) {
                n = v;
                if let Some(pv) = host.read_u64(e.wrapping_add(K_ITEMS as u64)) {
                    p = pv;
                    ok = true;
                }
            }
        }
        if ok && n != 0 && host.plausible_ptr(p) {
            n = n.min(K_MAX_ITEMS);
            let mut i = 0u32;
            while i < n && ok {
                let addr = p.wrapping_add(8 * i as u64);
                if let Some(hash) = host.read_u32(addr) {
                    if let Some(variant) = host.read_u32(addr.wrapping_add(4)) {
                        out.push(outfit::Item {
                            hash,
                            variant,
                            cat: 0,
                        });
                    } else {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
                i += 1;
            }
        }
        host.lock_call(K_LOCK_LEAVE.rva);
        ok
    }

    pub fn has_clothes_here<H: Host + ?Sized>(&mut self, host: &mut H, p: Ped) -> bool {
        has_clothes(host, self.base, p)
    }

    pub fn wears<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        p: Ped,
        out: &mut outfit::List,
    ) -> bool {
        if !has_clothes(host, self.base, p) {
            return false;
        }
        let Some(h) = host.n_create() else {
            return false;
        };
        let ok = host.n_capture(p, h) && self.items(host, h, out);
        host.n_release(h);
        ok
    }

    pub fn entry_refs<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        h: u32,
        out: &mut outfit::Refs,
        exact: bool,
    ) -> bool {
        *out = outfit::Refs::default();
        if !host.lock_call(K_LOCK_ENTER.rva) {
            return false;
        }
        let e = host.lookup(h);
        let mut p = 0u64;
        let mut n = 0u32;
        let mut scale = 0u32;
        let mut ok = false;
        if e != 0 {
            if let Some(nv) = host.read_u32(e.wrapping_add(K_REF_COUNT as u64)) {
                n = nv;
                if let Some(pv) = host.read_u64(e.wrapping_add(K_REFS as u64)) {
                    p = pv;
                    if let Some(sv) = host.read_u32(e.wrapping_add(K_REF_SCALE as u64)) {
                        scale = sv;
                        ok = true;
                    }
                }
            }
        }
        if ok {
            out.scale = f32::from_bits(scale);
        }
        let valid_ptr = p > 0x10000 && p < 0x7FFFFFFFFFFF;
        if exact && (n as usize > outfit::K_MAX_REFS || (n != 0 && !valid_ptr)) {
            ok = false;
        }
        if ok && n != 0 && valid_ptr {
            n = n.min(outfit::K_MAX_REFS as u32);
            let mut i = 0u32;
            while i < n && ok {
                let base = p.wrapping_add(12 * i as u64);
                let a = host.read_u32(base);
                let b = if a.is_some() {
                    host.read_u32(base.wrapping_add(4))
                } else {
                    None
                };
                let c = if b.is_some() {
                    host.read_u32(base.wrapping_add(8))
                } else {
                    None
                };
                match (a, b, c) {
                    (Some(w0), Some(w1), Some(w2)) => out.refs.push(outfit::AssetRef {
                        w: [w0, w1, w2],
                    }),
                    _ => ok = false,
                }
                i += 1;
            }
        }
        let released = host.lock_call(K_LOCK_LEAVE.rva);
        ok && (!exact || released)
    }

    pub fn wears_refs<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        p: Ped,
        out: &mut outfit::List,
        refs: &mut outfit::Refs,
    ) -> bool {
        *refs = outfit::Refs::default();
        if !has_clothes(host, self.base, p) {
            return false;
        }
        let Some(h) = host.n_create() else {
            return false;
        };
        let ok = host.n_capture(p, h) && self.items(host, h, out);
        if ok {
            let _ = self.entry_refs(host, h, refs, false);
        }
        host.n_release(h);
        ok
    }

    pub fn capture_refs<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        p: Ped,
        refs: &mut outfit::Refs,
    ) -> bool {
        let Some(h) = host.n_create() else {
            return false;
        };
        let ok = host.n_capture(p, h) && self.entry_refs(host, h, refs, true);
        host.n_release(h);
        ok
    }

    pub fn ref_stream_ok<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.ref_stream < 0 {
            self.ref_stream = if host.head_matches(K_REF_STREAM.rva) {
                1
            } else {
                0
            };
            if self.ref_stream == 0 {
                let ht = host.head_text(K_REF_STREAM.rva);
                host.log(format!(
                    "outfit: assets off: the {} at +0x{:X} is not what the dump has ({})",
                    K_REF_STREAM.what, K_REF_STREAM.rva, ht
                ));
            }
        }
        self.ref_stream == 1
    }

    pub fn stream_ref<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        r: &outfit::AssetRef,
        req: &mut [u64; 2],
    ) -> bool {
        if !self.ref_stream_ok(host) {
            return false;
        }
        let Some(w) = host.stream_ref_raw(r) else {
            return false;
        };
        if w[0] == 0 && w[1] == 0 && w[2] == 0 {
            return false;
        }
        req[0] = w[0] as u64 | ((w[1] as u64) << 32);
        req[1] = w[2] as u64;
        true
    }

    pub fn send_mine<H: Host + ?Sized>(&mut self, host: &mut H) {
        let parts = outfit::pack(self.mine.clone());
        let my = host.my_id() as u16;
        for (i, part) in parts.iter().enumerate() {
            host.push_node(my, outfit::NODE_OUTFIT + i as u8, part);
        }
        self.sent_fold = self.mine_fold;
    }

    pub fn read_mine<H: Host + ?Sized>(&mut self, host: &mut H, me: Ped, now: u64) {
        if now.wrapping_sub(self.last_read) < 1000 {
            return;
        }
        self.last_read = now;
        let mut l = outfit::List::new();
        let mut refs = outfit::Refs::default();
        let with_refs = host.outfit_ref() != 0;
        let ok = if with_refs {
            self.wears_refs(host, me, &mut l, &mut refs)
        } else {
            self.wears(host, me, &mut l)
        };
        if !ok {
            self.read_fails += 1;
            if self.read_fails == 1 || self.read_fails % 60 == 0 {
                host.log(format!(
                    "outfit: our own clothes could not be read ({} times so far)",
                    self.read_fails
                ));
            }
            return;
        }
        if with_refs && host.my_id() >= 0 {
            refs = outfit::keep_plausible(&refs);
            let none = refs.refs.is_empty();
            if none {
                refs.refs.push(outfit::AssetRef::default());
            }
            let d = outfit::pack_refs(&refs);
            if d != self.mine_refs_sent && !(none && self.mine_refs_sent.is_empty()) {
                let my = host.my_id() as u16;
                host.push_node(my, outfit::NODE_OUTFIT_REF, &d);
                if self.rate.ok(host, now, "outfit:") {
                    if none {
                        host.log("outfit: our ped has no outfit asset now: told the others".to_string());
                    } else {
                        let r = refs.refs[0];
                        host.log(format!(
                            "outfit: sent our outfit asset {:08X}.{:08X}.{:08X} ({} in all)",
                            r.w[0],
                            r.w[1],
                            r.w[2],
                            refs.refs.len()
                        ));
                    }
                }
                self.mine_refs_sent = d;
            }
        }
        if l.len() > outfit::K_MAX {
            l.truncate(outfit::K_MAX);
        }
        let f = outfit::fold(&l);
        if !self.have_mine || f != self.mine_fold {
            if self.rate.ok(host, now, "outfit:") {
                host.log(format!(
                    "outfit: we wear {} items now: {}",
                    l.len(),
                    text(&l, 12)
                ));
            }
            self.mine = l;
            self.mine_fold = f;
            self.have_mine = true;
        }
        if host.my_id() >= 0 && self.sent_fold != self.mine_fold {
            self.send_mine(host);
            if self.rate.ok(host, now, "outfit:") {
                let nodes = outfit::pack(self.mine.clone()).len();
                host.log(format!(
                    "outfit: sent our {} items ({} nodes)",
                    self.mine.len(),
                    nodes
                ));
            }
        }
    }

    pub fn on_node<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        net: u16,
        node: u8,
        d: &[u8],
    ) {
        if self.on_state == 0 {
            return;
        }
        let mut c = self.copies.remove(&net).unwrap_or_default();
        let mut l = outfit::List::new();
        if !c.parts.feed(node, d, &mut l) {
            self.copies.insert(net, c);
            return;
        }
        c.list = l;
        c.fold = outfit::fold(&c.list);
        c.use_own = false;
        c.own_tried = false;
        let now = host.now_ms();
        if c.ref_state == RefState::Applied
            && now.wrapping_sub(c.ref_applied_at) < 5000
        {
            c.ref_fold = c.fold;
        }
        let f = host.remote(net);
        let person = f
            .as_ref()
            .map(|r| r.kind == ENTITY_PED)
            .unwrap_or(false);
        if self.rate.ok(host, now, "outfit:") {
            let name = f.as_ref().map(|r| r.name.as_str()).unwrap_or("?");
            host.log(format!(
                "outfit: {} {} ({}) wears {} items: {}",
                if person { "person" } else { "player" },
                net,
                name,
                c.list.len(),
                text(&c.list, 12)
            ));
        }
        self.copies.insert(net, c);
    }

    pub fn on_refs_node(&mut self, net: u16, d: &[u8]) {
        if self.on_state == 0 {
            return;
        }
        let mut r = outfit::Refs::default();
        if !outfit::read_refs(d, &mut r) {
            return;
        }
        let mut c = self.copies.remove(&net).unwrap_or_default();
        if r == c.refs {
            self.copies.insert(net, c);
            return;
        }
        c.refs = r;
        if c.ref_state != RefState::None
            && (c.refs.refs.is_empty() || c.refs.refs[0] != c.ref_used)
        {
            c.ref_state = RefState::None;
            c.ref_fold = 0;
        }
        self.copies.insert(net, c);
    }

    pub fn step_refs<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        if ref_mode(host, ENTITY_PED) == 0 && ref_mode(host, ENTITY_PLAYER) == 0 {
            return;
        }
        if !self.ref_stream_ok(host) {
            return;
        }
        const AT_ONCE: i32 = 4;
        const GIVE_UP: u64 = 15_000;
        self.refs_streaming = 0;
        for c in self.copies.values() {
            if c.ref_state == RefState::Streaming {
                self.refs_streaming += 1;
            }
        }
        let ids: Vec<u16> = self.copies.keys().copied().collect();
        let base = self.base;
        for id in ids {
            let Some(rm) = host.remote(id) else {
                continue;
            };
            if id == K_MIRROR_ID || !rm.spawned {
                continue;
            }
            let Some(mut c) = self.copies.remove(&id) else {
                continue;
            };
            if !host.ped_valid(c.ped) {
                self.copies.insert(id, c);
                continue;
            }
            let mode = ref_mode(host, rm.kind);
            if mode == 0 {
                self.copies.insert(id, c);
                continue;
            }
            let who = if rm.kind == ENTITY_PED { "person" } else { "player" };
            if c.refs.refs.is_empty() || !c.refs.refs[0].plausible() {
                self.copies.insert(id, c);
                continue;
            }
            if c.ref_state == RefState::None {
                if self.refs_streaming >= AT_ONCE
                    || now.wrapping_sub(c.ped_since) < 1000
                    || c.busy
                {
                    self.copies.insert(id, c);
                    continue;
                }
                if rm.model == 0
                    || rm.spawned_model != rm.model
                    || !host.ped_orders_ok(rm.ped)
                    || !has_clothes(host, base, rm.ped)
                {
                    self.copies.insert(id, c);
                    continue;
                }
                c.ref_used = c.refs.refs[0];
                c.ref_since = now;
                if self.stream_ref(host, &c.ref_used, &mut c.ref_req) {
                    c.ref_state = RefState::Streaming;
                    self.refs_streaming += 1;
                } else {
                    c.ref_state = RefState::Failed;
                    self.refs_failed += 1;
                    if self.rate.ok(host, now, "outfit:") {
                        host.log(format!(
                            "outfit: {} {}: the game did not take its outfit asset {:08X}.{:08X}.{:08X}: dressed from the items",
                            who, id, c.ref_used.w[0], c.ref_used.w[1], c.ref_used.w[2]
                        ));
                    }
                }
                self.copies.insert(id, c);
                continue;
            }
            if c.ref_state != RefState::Streaming {
                self.copies.insert(id, c);
                continue;
            }
            if !host.ped_orders_ok(rm.ped) || !has_clothes(host, base, rm.ped) {
                self.copies.insert(id, c);
                continue;
            }
            if host.n_is_loaded(&c.ref_req) {
                let ok = host.n_apply(rm.ped, &c.ref_req);
                c.ref_state = if ok {
                    RefState::Applied
                } else {
                    RefState::Failed
                };
                self.refs_streaming -= 1;
                if ok {
                    self.refs_applied += 1;
                } else {
                    self.refs_failed += 1;
                }
                if ok && mode == 1 && c.fold != 0 {
                    c.dressed_fold = c.fold;
                }
                if ok {
                    c.ref_fold = c.fold;
                    c.ref_applied_at = now;
                }
                if self.rate.ok(host, now, "outfit:") {
                    host.log(format!(
                        "outfit: {} {}: {} its outfit asset {:08X}.{:08X}.{:08X} after {} ms ({} applied, {} not, so far)",
                        who,
                        id,
                        if ok { "dressed from" } else { "the game refused" },
                        c.ref_used.w[0],
                        c.ref_used.w[1],
                        c.ref_used.w[2],
                        now.wrapping_sub(c.ref_since),
                        self.refs_applied,
                        self.refs_failed
                    ));
                }
            } else if now.wrapping_sub(c.ref_since) > GIVE_UP {
                c.ref_state = RefState::Failed;
                self.refs_streaming -= 1;
                self.refs_failed += 1;
                if self.rate.ok(host, now, "outfit:") {
                    host.log(format!(
                        "outfit: {} {}: its outfit asset did not load in {} s: dressed from the items",
                        who,
                        id,
                        GIVE_UP / 1000
                    ));
                }
            }
            self.copies.insert(id, c);
        }
    }

    pub fn free_turn(&mut self, id: u16) {
        if self.active_set && self.active == id {
            self.active_set = false;
        }
    }

    pub fn cancel<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        id: u16,
        c: &mut Copy,
        why: &str,
        now: u64,
    ) {
        if !c.busy {
            return;
        }
        release_job(host, c);
        c.busy = false;
        self.free_turn(id);
        if self.rate.ok(host, now, "outfit:") {
            host.log(format!("outfit: player {}: dressing stopped ({})", id, why));
        }
    }

    pub fn forget_copy<H: Host + ?Sized>(&mut self, host: &mut H, net: u16, now: u64) {
        let Some(mut c) = self.copies.remove(&net) else {
            return;
        };
        self.cancel(host, net, &mut c, "its player left", now);
    }

    pub fn forget_all<H: Host + ?Sized>(&mut self, host: &mut H) {
        for c in self.copies.values_mut() {
            release_job(host, c);
        }
        self.copies.clear();
        self.active_set = false;
    }

    pub fn mode_changed<H: Host + ?Sized>(&mut self, host: &mut H) {
        let mode = host.outfit_mode();
        if mode == 1 || mode == 2 {
            let _ = self.meta.ready(host);
        }
        let mut n = 0;
        for c in self.copies.values_mut() {
            if !c.busy {
                c.dressed_fold = 0;
                c.metaped_tried = false;
                n += 1;
            }
        }
        host.log(format!(
            "outfit: mode {} (outfit_mode={}, from the settings menu): {} copies dressed again",
            if mode == 1 {
                "metaped"
            } else if mode == 2 {
                "auto"
            } else {
                "pool"
            },
            mode,
            n
        ));
    }
}

pub fn start_loose<H: Host + ?Sized>(
    host: &mut H,
    meta: &mut MetaPed,
    body: i32,
    l: &mut Loose,
    p: Ped,
    mut want: outfit::List,
    mut worn: outfit::List,
    now: u64,
) {
    l.clear();
    if body == 0
        || !meta.piece_ready(host)
        || !host.native_exists(outfit_metaped::K_WEAR_NATIVE)
    {
        return;
    }
    for it in want.iter_mut() {
        it.cat = host.n_slot(it.hash);
    }
    for it in worn.iter_mut() {
        it.cat = host.n_slot(it.hash);
    }
    for it in outfit::left_off(&want, &worn) {
        let mut piece = LoosePiece::default();
        piece.hash = it.hash;
        let mut key = [0u8; 16];
        if meta.any_piece_key(
            host,
            p,
            it.hash,
            outfit::piece_pack(it.variant),
            it.cat != 0,
            &mut key,
        ) {
            piece.key = key;
            l.pieces.push(piece);
        }
    }
    l.owner = p;
    l.started = now;
    l.total = l.pieces.len();
}

pub fn step_loose<H: Host + ?Sized>(
    host: &mut H,
    meta: &mut MetaPed,
    rate: &mut RateLog,
    base: u64,
    l: &mut Loose,
    p: Ped,
    who: &str,
    now: u64,
) {
    let _ = rate;
    if l.pieces.is_empty() {
        return;
    }
    if !host.ped_valid(p) || p != l.owner || !has_clothes(host, base, p) {
        l.clear();
        return;
    }
    let mut left = String::new();
    let late = outfit::piece_expired(l.started, now);
    let mut i = l.pieces.len();
    while i > 0 {
        i -= 1;
        let mut drop = late;
        if !drop && !meta.piece_resident(host, &l.pieces[i].key) {
            if !l.pieces[i].asked {
                let key = l.pieces[i].key;
                drop = !meta.piece_request(host, &key);
            }
            l.pieces[i].asked = true;
            if !drop {
                continue;
            }
        } else if !drop {
            if now < l.pieces[i].retry {
                continue;
            }
            let key = l.pieces[i].key;
            if host.wear_local_piece(p, &key) {
                l.on += 1;
                l.pieces.remove(i);
                continue;
            }
            if l.pieces[i].retry == 0 {
                l.pieces[i].retry = now + 600;
                continue;
            }
        }
        let hash = l.pieces[i].hash;
        left.push_str(&format!(" {:08X}", hash));
        l.pieces.remove(i);
    }
    if !left.is_empty() {
        host.log(format!("outfit: {}: pieces that would not go on:{}", who, left));
    }
    if l.pieces.is_empty() {
        host.log(format!(
            "outfit: {}: {} of {} pieces the outfit left off put on one by one",
            who, l.on, l.total
        ));
    }
}

impl OutfitSync {
    pub fn wanted(&self, id: u16, c: &Copy, fold: &mut u32) -> Option<outfit::List> {
        if id == K_MIRROR_ID {
            if !self.have_mine {
                return None;
            }
            *fold = self.mine_fold;
            return Some(self.mine.clone());
        }
        if c.fold == 0 {
            return None;
        }
        *fold = c.fold;
        Some(if c.use_own {
            c.own.clone()
        } else {
            c.list.clone()
        })
    }

    pub fn allow_items<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        who: &str,
        l: &outfit::List,
        now: u64,
    ) {
        if !self.allow {
            return;
        }
        let mut fresh = outfit::List::new();
        for it in l {
            if self.allow_seen.insert(it.key()) {
                fresh.push(*it);
            }
        }
        if fresh.is_empty() {
            return;
        }
        let mut carry = 0i32;
        let mut added = 0i32;
        let mut failed = 0i32;
        if !host.lock_call(K_LOCK_ENTER.rva) {
            return;
        }
        let base = self.base;
        for it in fresh.iter() {
            let e = host.item_body(it.hash, it.variant);
            if e < 0x10000 || e > 0x7FFFFFFFFFFF {
                continue;
            }
            let Some(key) = host.read_u64(e.wrapping_add(8)) else {
                continue;
            };
            if key == 0 {
                continue;
            }
            carry += 1;
            let before = host
                .read_u32(base.wrapping_add(K_BODIES_COUNT as u64))
                .unwrap_or(0);
            if !host.add_body(key) {
                failed += 1;
                continue;
            }
            let after = host
                .read_u32(base.wrapping_add(K_BODIES_COUNT as u64))
                .unwrap_or(0);
            if after != before {
                added += 1;
            }
        }
        let n = host
            .read_u32(base.wrapping_add(K_BODIES_COUNT as u64))
            .unwrap_or(0);
        host.lock_call(K_LOCK_LEAVE.rva);
        self.bodies_added += added;
        if added != 0 || failed != 0 || self.rate.ok(host, now, "outfit:") {
            let extra = if failed != 0 {
                format!(", {} adds failed", failed)
            } else {
                String::new()
            };
            host.log(format!(
                "outfit: {}: {} new items, {} carry a body: {} bodies added to the game's list{} ({} in it, {} added so far)",
                who,
                fresh.len(),
                carry,
                added,
                extra,
                n,
                self.bodies_added
            ));
        }
    }

    pub fn allow_for<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        l: &outfit::List,
        now: u64,
    ) {
        if self.allow {
            let who = format!("player {} ({})", id, rm.name);
            self.allow_items(host, &who, l, now);
        }
    }

    pub fn change_local_piece<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        me: Ped,
        hash: u32,
        variant: u32,
        remove: bool,
        expected_category: u32,
    ) -> Result<(), &'static str> {
        if !self.on(host)
            || self.body == 0
            || !host.ped_valid(me)
            || !has_clothes(host, self.base, me)
            || !self.meta.piece_ready(host)
            || !host.native_exists(outfit_metaped::K_WEAR_NATIVE)
            || !host.native_exists(outfit_metaped::K_TAKE_OFF_NATIVE)
        {
            return Err("not available");
        }
        if self.local_piece.active {
            return Err("busy");
        }
        if remove {
            let mut worn = outfit::List::new();
            if !self.wears(host, me, &mut worn) {
                return Err("capture failed");
            }
            if expected_category != 0 {
                for it in worn.iter_mut() {
                    it.cat = host.n_slot(it.hash);
                }
                if !outfit::exact_worn_piece(
                    &worn,
                    outfit::Item {
                        hash,
                        variant,
                        cat: expected_category,
                    },
                ) {
                    return Err("garment changed");
                }
                return if host.remove_local_piece(me, hash) {
                    Ok(())
                } else {
                    Err("remove failed")
                };
            }
            let matches = worn.iter().filter(|item| item.hash == hash).count();
            if matches != 1 {
                return Err("expected one worn item");
            }
            return if host.remove_local_piece(me, hash) {
                Ok(())
            } else {
                Err("remove failed")
            };
        }
        let mut job = LocalPiece::default();
        job.owner = me;
        let has_slot = host.n_slot(hash) != 0;
        if !self.meta.any_piece_key(
            host,
            me,
            hash,
            outfit::piece_pack(variant),
            has_slot,
            &mut job.key,
        ) {
            self.local_piece = job;
            return Err("unknown item");
        }
        if !self.meta.piece_resident(host, &job.key)
            && !self.meta.piece_request(host, &job.key)
        {
            self.local_piece = job;
            return Err("load failed");
        }
        job.started = host.now_ms();
        job.active = true;
        self.local_piece = job;
        Ok(())
    }

    pub fn step_local_piece<H: Host + ?Sized>(&mut self, host: &mut H, me: Ped, now: u64) {
        if !self.local_piece.active {
            return;
        }
        if !host.ped_valid(me)
            || me != self.local_piece.owner
            || outfit::piece_expired(self.local_piece.started, now)
            || !has_clothes(host, self.base, me)
        {
            self.local_piece = LocalPiece::default();
            return;
        }
        if now < self.local_piece.retry || !self.meta.piece_resident(host, &self.local_piece.key)
        {
            return;
        }
        if !host.wear_local_piece(me, &self.local_piece.key) {
            if self.local_piece.retry == 0 {
                self.local_piece.retry = now + 600;
                return;
            }
            host.log("outfit piece: game declined the item".to_string());
        }
        self.local_piece = LocalPiece::default();
    }

    pub fn wear_local_refs<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        me: Ped,
        refs: &outfit::Refs,
    ) -> Result<(), &'static str> {
        if !self.on(host)
            || !host.ped_valid(me)
            || !has_clothes(host, self.base, me)
            || !host.native_exists(K_IS_LOADED)
            || !host.native_exists(K_APPLY)
            || !self.ref_stream_ok(host)
        {
            return Err("not available");
        }
        if refs.refs.is_empty() || !refs.refs[0].plausible() {
            return Err("no outfit refs");
        }
        if self.local_refs.state == 1 || self.local_piece.active || self.dressing_local() {
            return Err("busy");
        }
        let mut job = LocalRefs::default();
        job.owner = me;
        job.r#ref = refs.refs[0];
        job.started = host.now_ms();
        if !self.stream_ref(host, &job.r#ref, &mut job.req) {
            return Err("load failed");
        }
        job.state = 1;
        self.retire_local_dress(host);
        self.local_refs = job;
        Ok(())
    }

    pub fn step_local_refs<H: Host + ?Sized>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.local_refs.state != 1 {
            return;
        }
        let base = self.base;
        let job = &mut self.local_refs;
        let mut done: Option<(bool, &'static str)> = None;
        if !host.ped_valid(me) || me != job.owner || !has_clothes(host, base, me) {
            done = Some((false, "the body is another one now"));
        } else if host.n_is_loaded(&job.req) {
            let ok = host.n_apply(me, &job.req);
            done = Some((ok, if ok { "put on" } else { "the game refused it" }));
        } else if outfit::refs_expired(job.started, now) {
            done = Some((false, "did not load"));
        }
        if let Some((ok, what)) = done {
            job.state = if ok { 2 } else { -1 };
            host.log(format!(
                "outfit: our own asset {:08X}.{:08X}.{:08X}: {} ({} ms)",
                job.r#ref.w[0],
                job.r#ref.w[1],
                job.r#ref.w[2],
                what,
                outfit::since(job.started, now)
            ));
        }
    }

    pub fn retire_local_dress<H: Host + ?Sized>(&mut self, host: &mut H) {
        self.local_loose.clear();
        let d = std::mem::take(&mut self.local_dress);
        if d.holding {
            if d.job.phase == outfit::Phase::Applied {
                self.local_worn.push((d.handle, d.job.at));
            } else {
                host.n_release(d.handle);
            }
        }
    }

    pub fn end_local_dress<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.local_dress.holding {
            host.n_release(self.local_dress.handle);
        }
        let worn = std::mem::take(&mut self.local_worn);
        for (h, _) in worn {
            host.n_release(h);
        }
        self.local_loose.clear();
        self.local_dress = LocalDress::default();
    }

    pub fn dressing_local(&self) -> bool {
        self.local_dress.active && self.local_dress.job.pass == 0
    }

    pub fn reset<H: Host + ?Sized>(&mut self, host: &mut H) {
        self.local_piece = LocalPiece::default();
        self.local_refs = LocalRefs::default();
        self.end_local_dress(host);
        self.forget_all(host);
        self.allow_seen.clear();
        self.sent_fold = 0;
        self.mine_refs_sent.clear();
    }

    pub fn rebuild_local<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        me: Ped,
    ) -> Result<(), &'static str> {
        if !self.on(host) || !self.meta.ready(host) {
            return Err("not available");
        }
        if self.local_piece.active
            || self.local_refs.state == 1
            || self.dressing_local()
            || !self.local_loose.pieces.is_empty()
        {
            return Err("busy");
        }
        if !host.ped_valid(me) || !has_clothes(host, self.base, me) {
            return Err("no clothing component");
        }
        let mut worn = outfit::List::new();
        if !self.wears(host, me, &mut worn) {
            return Err("capture failed");
        }
        let now = host.now_ms();
        self.allow_items(host, "us", &worn, now);
        let res = self.meta.rebuild_ped(host, me);
        if res.is_ok() {
            host.log(format!(
                "outfit: our look built again as a whole: {} items",
                worn.len()
            ));
        }
        res
    }

    pub fn dress_local<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        me: Ped,
        list: &outfit::List,
        now: u64,
    ) -> Result<(), &'static str> {
        if !self.on(host) || self.body == 0 {
            return Err("not available");
        }
        if !host.ped_valid(me) || !has_clothes(host, self.base, me) {
            return Err("no clothing component");
        }
        if self.local_piece.active || self.local_refs.state == 1 {
            return Err("busy");
        }
        self.retire_local_dress(host);
        let mut d = LocalDress::default();
        d.owner = me;
        d.list = list.clone();
        for it in d.list.iter_mut() {
            it.variant = outfit::pool_variant(it.variant);
        }
        d.job = outfit::Dress::new(now);
        d.active = true;
        self.local_dress = d;
        Ok(())
    }

    pub fn step_local_dress<H: Host + ?Sized>(&mut self, host: &mut H, me: Ped, now: u64) {
        let mut i = self.local_worn.len();
        while i > 0 {
            i -= 1;
            if now.wrapping_sub(self.local_worn[i].1) >= outfit::K_KEEP {
                let h = self.local_worn[i].0;
                host.n_release(h);
                self.local_worn.remove(i);
            }
        }
        let mut d = std::mem::take(&mut self.local_dress);
        if !d.active {
            self.local_dress = d;
            return;
        }
        if !host.ped_valid(me) || me != d.owner || !has_clothes(host, self.base, me) {
            if d.holding {
                host.n_release(d.handle);
            }
            d.holding = false;
            d = LocalDress::default();
            self.local_dress = d;
            host.log("outfit: dressing us stopped: the body is another one now".to_string());
            return;
        }
        let body = self.body;
        match d.job.next(now) {
            outfit::Do::Nothing => {}
            outfit::Do::Build => {
                choose(host, me, &d.list, &mut d.put, &mut d.left, body);
                let mut worn = outfit::List::new();
                if d.job.pass > 0
                    && self.wears(host, me, &mut worn)
                    && outfit::nothing_to_add(&d.put, &worn)
                {
                    d.job.keep();
                } else {
                    let mut why: &'static str = "the outfit could not be made or requested";
                    let mut ok = false;
                    if let Some(h) = host.n_create() {
                        d.handle = h;
                        d.holding = true;
                        d.refused = 0;
                        if self.body != 0 && !host.n_body(me, h) {
                            why = "the game could not read our body";
                        } else if d.put.is_empty() && !d.list.is_empty() {
                            why = "none of the items has a slot";
                        } else {
                            self.allow_items(host, "us", &d.put, now);
                            for it in d.put.iter() {
                                if !host.n_add_item(h, it.key()) {
                                    d.refused += 1;
                                }
                            }
                            ok = host.request_outfit(h);
                        }
                        if !ok {
                            if d.holding {
                                host.n_release(d.handle);
                            }
                            d.holding = false;
                        }
                    }
                    d.job.built(ok, now, why);
                }
            }
            outfit::Do::Poll => {
                let loaded = match host.n_request_id(d.handle) {
                    Some(req) => {
                        d.req = req;
                        host.n_is_loaded(&d.req)
                    }
                    None => false,
                };
                d.job.polled(loaded);
            }
            outfit::Do::Apply => {
                self.local_loose.clear();
                let ok = host.n_apply(me, &d.req);
                d.job.applied(ok, now);
            }
            outfit::Do::Verify => {
                let mut worn = outfit::List::new();
                let read = self.wears(host, me, &mut worn);
                d.job
                    .verified(if read { outfit::missing(&d.list, &worn) } else { -1 });
                if read {
                    start_loose(
                        host,
                        &mut self.meta,
                        body,
                        &mut self.local_loose,
                        me,
                        d.list.clone(),
                        worn.clone(),
                        now,
                    );
                }
                host.log(format!(
                    "outfit: us: pass {}: {} of {} items not on ({} refused by the game, {} without a slot), wearing {}",
                    d.job.pass,
                    d.job.last,
                    d.list.len(),
                    d.refused,
                    d.left,
                    worn.len()
                ));
            }
            outfit::Do::Release => {
                if d.holding {
                    host.n_release(d.handle);
                }
                d.holding = false;
                d.job.released(now);
            }
            outfit::Do::Done => {
                if d.job.pass == 0 {
                    host.log(format!(
                        "outfit: us: not dressed after {} attempts ({})",
                        d.job.attempts, d.job.why
                    ));
                }
                d = LocalDress::default();
            }
        }
        self.local_dress = d;
    }
}

impl OutfitSync {
    pub fn work<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        c: &mut Copy,
        now: u64,
    ) {
        if !host.ped_orders_ok(rm.ped) || !has_clothes(host, self.base, rm.ped) {
            self.cancel(
                host,
                id,
                c,
                "its ped cannot take orders or has no clothes part now",
                now,
            );
            c.ped_since = now;
            return;
        }
        let mut fold = 0u32;
        let Some(l) = self.wanted(id, c, &mut fold) else {
            return;
        };
        match c.job.next(now) {
            outfit::Do::Nothing => {}
            outfit::Do::Build => {
                if rm.kind == ENTITY_PED
                    && host.npc_outfit_fallback()
                    && !c.own_read
                    && !c.use_own
                {
                    let mut mine = outfit::List::new();
                    if self.wears(host, rm.ped, &mut mine) && !mine.is_empty() {
                        c.own = mine;
                        c.own_read = true;
                    }
                }
                if c.job.pass > 0 {
                    let mut put = outfit::List::new();
                    let mut left = 0i32;
                    choose(host, rm.ped, &l, &mut put, &mut left, self.body);
                    let mut worn = outfit::List::new();
                    if self.wears(host, rm.ped, &mut worn)
                        && outfit::nothing_to_add(&put, &worn)
                    {
                        if self.rate.ok(host, now, "outfit:") {
                            host.log(format!(
                                "outfit: player {} ({}): pass {} not applied: the copy wears all {} items it would put on ({} more have no slot): it stays as pass {} left it",
                                id,
                                rm.name,
                                c.job.pass + 1,
                                put.len(),
                                left,
                                c.job.pass
                            ));
                        }
                        c.job.keep();
                        return;
                    }
                }
                c.refused = 0;
                c.refused_hashes.clear();
                c.left = 0;
                c.put.clear();
                let why = "the outfit could not be made or requested";
                if c.metaped_path && self.meta.on_state == 1 {
                    choose(host, rm.ped, &l, &mut c.put, &mut c.left, self.body);
                    if c.put.is_empty() && !l.is_empty() {
                        c.job.built(false, now, "none of its items has a slot");
                        return;
                    }
                    self.allow_for(host, id, rm, &c.put, now);
                    let (ok, mwhy) = match self.meta.dress_ped(host, rm.ped, &c.put, false) {
                        Ok(()) => (true, ""),
                        Err(e) => (false, e),
                    };
                    c.job.built(ok, now, if mwhy.is_empty() { why } else { mwhy });
                    if ok {
                        c.job.phase = outfit::Phase::Applied;
                        c.job.at = now;
                        c.job.pass = 1;
                        c.job.checked = false;
                    }
                    if self.rate.ok(host, now, "outfit:") {
                        let suffix = if ok {
                            String::new()
                        } else {
                            format!(": {}", mwhy)
                        };
                        host.log(format!(
                            "outfit: player {} ({}): metaped dress from {} items, pass {}{}",
                            id,
                            rm.name,
                            l.len(),
                            c.job.pass + 1,
                            suffix
                        ));
                    }
                    return;
                }
                let mut why_now = why;
                let mut ok = false;
                if let Some(h) = host.n_create() {
                    c.handle = h;
                    c.holding = true;
                    ok = true;
                    if self.body != 0 && !host.n_body(rm.ped, h) {
                        ok = false;
                        why_now = "the game could not read the copy's body";
                    }
                    if ok {
                        choose(host, rm.ped, &l, &mut c.put, &mut c.left, self.body);
                        if c.put.is_empty() && !l.is_empty() {
                            ok = false;
                            why_now = "none of its items has a slot";
                        }
                    }
                    if ok {
                        self.allow_for(host, id, rm, &c.put, now);
                        for it in c.put.iter() {
                            if !host.n_add_item(h, it.key()) {
                                c.refused += 1;
                                c.refused_hashes.push(it.hash);
                            }
                        }
                        ok = host.request_outfit(h);
                    }
                    if !ok {
                        release_job(host, c);
                    }
                }
                c.job.built(ok, now, why_now);
                if self.rate.ok(host, now, "outfit:") {
                    let mut more = String::new();
                    if !ok {
                        more = format!(": {}", why_now);
                    } else {
                        if c.refused != 0 {
                            more.push_str(&format!(", {} refused by the game", c.refused));
                        }
                        if c.left != 0 {
                            more.push_str(&format!(
                                ", {} left off by the body step",
                                c.left
                            ));
                        }
                    }
                    host.log(format!(
                        "outfit: player {} ({}): dressing from {} items, pass {} attempt {}{}",
                        id,
                        rm.name,
                        l.len(),
                        c.job.pass + 1,
                        c.job.attempts + 1,
                        more
                    ));
                }
            }
            outfit::Do::Poll => {
                let loaded = match host.n_request_id(c.handle) {
                    Some(req) => {
                        c.req = req;
                        host.n_is_loaded(&c.req)
                    }
                    None => false,
                };
                c.job.polled(loaded);
            }
            outfit::Do::Apply => {
                c.loose.clear();
                let ok = host.n_apply(rm.ped, &c.req);
                c.job.applied(ok, now);
                if !ok && self.rate.ok(host, now, "outfit:") {
                    host.log(format!(
                        "outfit: player {} ({}): the game refused to apply the outfit",
                        id, rm.name
                    ));
                }
            }
            outfit::Do::Verify => {
                let mut worn = outfit::List::new();
                let read = self.wears(host, rm.ped, &mut worn);
                let mut miss = if read {
                    outfit::missing_strict(&l, &worn)
                } else {
                    -1
                };
                if read && rm.kind == ENTITY_PLAYER {
                    let body = self.body;
                    start_loose(
                        host,
                        &mut self.meta,
                        body,
                        &mut c.loose,
                        rm.ped,
                        l.clone(),
                        worn.clone(),
                        now,
                    );
                }
                if miss < 0 && self.wears(host, rm.ped, &mut worn) {
                    miss = outfit::missing(&c.put, &worn);
                }
                c.job.verified(miss);
                host.set_outfit_report(
                    id,
                    l.len() as u32,
                    if miss >= 0 {
                        outfit::items_on(l.len(), miss) as u32
                    } else {
                        0
                    },
                    if miss >= 0 { miss as u32 } else { 0 },
                );
                if self.rate.ok(host, now, "outfit:") {
                    if miss < 0 {
                        host.log(format!(
                            "outfit: player {} ({}): pass {} applied; what it wears could not be read back",
                            id, rm.name, c.job.pass
                        ));
                    } else {
                        host.log(format!(
                            "outfit: player {} ({}): pass {}: it wears {} of {} items ({} missing, {} worn in all){}",
                            id,
                            rm.name,
                            c.job.pass,
                            outfit::items_on(l.len(), miss),
                            l.len(),
                            miss,
                            worn.len(),
                            if c.job.again { ": again" } else { "" }
                        ));
                    }
                }
                if miss >= 0
                    && rm.kind == ENTITY_PED
                    && self.diff_rate.ok(host, now, "outfit differs:")
                {
                    let hashes = |v: &[u32]| -> String {
                        let mut s = String::new();
                        for x in v.iter().take(12) {
                            s.push_str(&format!(" {:08X}", x));
                        }
                        if s.is_empty() {
                            " none".to_string()
                        } else if v.len() > 12 {
                            format!("{} ...", s)
                        } else {
                            s
                        }
                    };
                    let mut missing = Vec::new();
                    for it in l.iter() {
                        let mut on = false;
                        for w in worn.iter() {
                            on = on || w.same_piece(it);
                        }
                        if !on {
                            missing.push(it.hash);
                        }
                    }
                    let mut extra = Vec::new();
                    for w in worn.iter() {
                        let mut sent = false;
                        for it in l.iter() {
                            sent = sent || w.same_piece(it);
                        }
                        if !sent {
                            extra.push(w.hash);
                        }
                    }
                    host.log(format!(
                        "outfit differs: player {} (npc): {} sent, {} worn | refused:{} | missing:{} | worn, not sent:{}",
                        id,
                        l.len(),
                        worn.len(),
                        hashes(&c.refused_hashes),
                        hashes(&missing),
                        hashes(&extra)
                    ));
                }
            }
            outfit::Do::Release => {
                release_job(host, c);
                c.job.released(now);
            }
            outfit::Do::Done => {
                let j = c.job.clone();
                let auto_retry = j.last > 0
                    && host.outfit_mode() == 2
                    && !c.metaped_tried
                    && self.meta.on_state == 1
                    && !c.metaped_path;
                c.busy = false;
                c.dressed_fold = if auto_retry {
                    c.dressed_fold
                } else {
                    c.job_fold
                };
                self.free_turn(id);
                if j.pass == 0 {
                    self.failed += 1;
                    host.log(format!(
                        "outfit: player {} ({}): not dressed after {} attempts ({})",
                        id, rm.name, j.attempts, j.why
                    ));
                } else if j.last < 0 {
                    self.dressed += 1;
                    host.log(format!(
                        "outfit: player {} ({}): dressed in {} items (not read back)",
                        id,
                        rm.name,
                        c.put.len()
                    ));
                } else {
                    if j.last == 0 {
                        self.dressed += 1;
                    } else {
                        self.partial += 1;
                    }
                    host.log(format!(
                        "outfit: player {} ({}): dressed, {} of {} items after {} pass{} ({} refused by the game, {} of {} left off)",
                        id,
                        rm.name,
                        outfit::items_on(l.len(), j.last),
                        l.len(),
                        j.pass,
                        if j.pass == 1 { "" } else { "es" },
                        c.refused,
                        c.left,
                        l.len()
                    ));
                }
                let missed = if j.pass > 0 && j.last > 0 { j.last } else { 0 };
                if !auto_retry
                    && rm.kind == ENTITY_PED
                    && host.npc_outfit_fallback()
                    && c.own_read
                    && !c.own_tried
                    && !c.use_own
                    && missed >= 3
                    && missed * 4 >= c.put.len() as i32
                {
                    c.own_tried = true;
                    c.use_own = true;
                    c.busy = true;
                    c.job = outfit::Dress::new(now);
                    c.job_fold = c.fold;
                    self.fallbacks += 1;
                    host.log(format!(
                        "outfit: player {} (npc): {} of {} items left off: dressed back in its own {} ({} so far)",
                        id,
                        missed,
                        c.put.len(),
                        c.own.len(),
                        self.fallbacks
                    ));
                    return;
                }
                if auto_retry {
                    c.metaped_tried = true;
                    c.metaped_path = true;
                    c.busy = true;
                    c.job = outfit::Dress::new(now);
                    c.job_fold = c.fold;
                    host.log(format!(
                        "outfit: player {} ({}): auto mode retry with metaped ({} missing)",
                        id, rm.name, j.last
                    ));
                }
            }
        }
    }

    pub fn step<H: Host + ?Sized>(&mut self, host: &mut H, me: Ped, now: u64) {
        self.step_local_piece(host, me, now);
        self.step_local_refs(host, me, now);
        self.step_local_dress(host, me, now);
        {
            let base = self.base;
            step_loose(
                host,
                &mut self.meta,
                &mut self.rate,
                base,
                &mut self.local_loose,
                me,
                "us",
                now,
            );
        }
        if !self.on(host) {
            return;
        }
        if host.ped_valid(me) {
            self.read_mine(host, me, now);
        }
        let ids: Vec<u16> = self.copies.keys().copied().collect();
        for id in ids {
            let Some(rm) = host.remote(id) else {
                if let Some(mut c) = self.copies.remove(&id) {
                    self.cancel(host, id, &mut c, "its player left", now);
                }
                continue;
            };
            let Some(mut c) = self.copies.remove(&id) else {
                continue;
            };
            if !rm.spawned || c.ped != rm.ped {
                self.cancel(host, id, &mut c, "its ped is another now", now);
                c.ped = if rm.spawned { rm.ped } else { 0 };
                c.ped_since = now;
                c.dressed_fold = 0;
                c.model_said = 0;
                c.own.clear();
                c.own_read = false;
                c.own_tried = false;
                c.use_own = false;
                c.ref_state = RefState::None;
                c.ref_fold = 0;
                c.loose.clear();
            }
            if !c.loose.pieces.is_empty() && host.ped_orders_ok(rm.ped) {
                let who = format!("player {} ({})", id, rm.name);
                let base = self.base;
                step_loose(
                    host,
                    &mut self.meta,
                    &mut self.rate,
                    base,
                    &mut c.loose,
                    rm.ped,
                    &who,
                    now,
                );
            }
            self.copies.insert(id, c);
        }
        self.step_refs(host, now);
        if host.remote(K_MIRROR_ID).is_some() && !self.copies.contains_key(&K_MIRROR_ID) {
            self.copies.entry(K_MIRROR_ID).or_default();
        }
        if self.active_set && !self.copies.contains_key(&self.active) {
            self.active_set = false;
        }
        let mut kept = 0usize;
        let ids: Vec<u16> = self.copies.keys().copied().collect();
        for id in ids {
            if !self
                .copies
                .get(&id)
                .map(|c| c.busy)
                .unwrap_or(false)
            {
                continue;
            }
            let Some(rm) = host.remote(id) else {
                continue;
            };
            let Some(mut c) = self.copies.remove(&id) else {
                continue;
            };
            if !c.busy {
                self.copies.insert(id, c);
                continue;
            }
            let mut fold = 0u32;
            let l = self.wanted(id, &c, &mut fold);
            if l.is_none() || fold != c.job_fold {
                self.cancel(host, id, &mut c, "its player's list changed", now);
                self.copies.insert(id, c);
                continue;
            }
            if !(self.active_set && self.active == id) && c.job.waits() {
                if self.active_set || now < c.job.at {
                    self.copies.insert(id, c);
                    continue;
                }
                self.active = id;
                self.active_set = true;
            }
            self.work(host, id, &rm, &mut c, now);
            if !c.busy || c.job.settled() || (c.job.waits() && now < c.job.at) {
                self.free_turn(id);
            }
            if c.holding {
                kept += 1;
            }
            self.copies.insert(id, c);
        }
        if self.active_set || kept >= outfit::K_MAX_KEPT {
            return;
        }
        if !host.ped_valid(me) {
            return;
        }
        let Some(at) = host.entity_coords(me) else {
            return;
        };
        let base = self.base;
        let ref_stream = self.ref_stream;
        let have_mine = self.have_mine;
        let mine_len = self.mine.len();
        let mine_fold = self.mine_fold;
        let passes = if host.npc_outfit() { 2 } else { 1 };
        for pass in 0..passes {
            let kind = if pass == 1 { ENTITY_PED } else { ENTITY_PLAYER };
            let mut best: Option<(u16, u32, f32)> = None;
            for (&id, c) in self.copies.iter_mut() {
                let Some(rm) = host.remote(id) else {
                    continue;
                };
                if rm.kind != kind
                    || !rm.spawned
                    || !host.ped_valid(c.ped)
                    || c.busy
                {
                    continue;
                }
                let Some((fold, len)) =
                    wanted_shape(id, c, have_mine, mine_len, mine_fold)
                else {
                    c.waits_since = 0;
                    continue;
                };
                if fold == c.dressed_fold {
                    c.waits_since = 0;
                    continue;
                }
                if now.wrapping_sub(c.ped_since) < 1000 {
                    continue;
                }
                if kind == ENTITY_PED && len == 0 {
                    continue;
                }
                let mode = ref_mode(host, kind);
                if id != K_MIRROR_ID && refs_dress(c, kind, mode, ref_stream) {
                    continue;
                }
                if rm.model == 0 || rm.spawned_model != rm.model {
                    if c.model_said != rm.spawned_model.wrapping_add(1) {
                        c.model_said = rm.spawned_model.wrapping_add(1);
                        host.log(format!(
                            "outfit: player {} ({}): its copy is model 0x{:016X}, its player 0x{:016X}: not dressed",
                            id, rm.name, rm.spawned_model, rm.model
                        ));
                    }
                    continue;
                }
                if !host.ped_orders_ok(rm.ped) || !has_clothes(host, base, rm.ped) {
                    continue;
                }
                if c.waits_since == 0 {
                    c.waits_since = now;
                }
                let Some(p) = host.entity_coords(rm.ped) else {
                    continue;
                };
                let dx = p[0] - at[0];
                let dy = p[1] - at[1];
                let dz = p[2] - at[2];
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                let t = outfit::turn(
                    dist,
                    now.wrapping_sub(c.waits_since),
                    c.dressed_fold != 0,
                );
                if let Some((_, _, bt)) = best {
                    if t >= bt {
                        continue;
                    }
                }
                best = Some((id, fold, t));
            }
            if let Some((best_id, best_fold, _)) = best {
                let Some(mut c) = self.copies.remove(&best_id) else {
                    continue;
                };
                c.busy = true;
                c.waits_since = 0;
                c.job = outfit::Dress::new(now);
                c.job_fold = best_fold;
                c.metaped_path = host.outfit_mode() == 1 && self.meta.on_state == 1;
                c.metaped_tried = c.metaped_path;
                self.active = best_id;
                self.active_set = true;
                let rm = host.remote(best_id).unwrap_or_default();
                self.work(host, best_id, &rm, &mut c, now);
                self.copies.insert(best_id, c);
                return;
            }
        }
    }
}

fn wanted_shape(
    id: u16,
    c: &Copy,
    have_mine: bool,
    mine_len: usize,
    mine_fold: u32,
) -> Option<(u32, usize)> {
    if id == K_MIRROR_ID {
        if !have_mine {
            return None;
        }
        return Some((mine_fold, mine_len));
    }
    if c.fold == 0 {
        return None;
    }
    let len = if c.use_own {
        c.own.len()
    } else {
        c.list.len()
    };
    Some((c.fold, len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outfit_metaped::Host as MetaHost;
    use std::collections::BTreeMap;

    const ME: Ped = 0x100;
    const OTHER: Ped = 0x200;
    const PED_ID: u32 = 0x60001;

    struct Mock {
        base: u64,
        bad_heads: BTreeSet<u32>,
        head_texts: BTreeMap<u32, String>,
        bytes: BTreeMap<u64, u8>,
        w32: BTreeMap<u64, u32>,
        w64: BTreeMap<u64, u64>,
        logs: Vec<String>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        outfit_sync: bool,
        outfit_body: i32,
        outfit_allow: bool,
        outfit_mode: i32,
        outfit_ref: i32,
        npc_outfit: bool,
        npc_outfit_ref: i32,
        npc_outfit_fallback: bool,
        my_id: i32,
        now: u64,
        version: u32,
        natives: BTreeSet<u64>,
        invalid_peds: BTreeSet<Ped>,
        resolution: BTreeMap<Ped, u64>,
        ped_ids: BTreeMap<Ped, u32>,
        bad_parts: BTreeSet<(i32, u32)>,
        orders_bad: BTreeSet<Ped>,
        meta_calls: BTreeMap<u32, u64>,
        key_result: Option<[u8; 16]>,
        key_calls: Vec<(u32, u32, u32)>,
        resident: bool,
        request_piece_result: Option<[u8; 16]>,
        request_piece_calls: Vec<[u8; 16]>,
        dress_at_result: (i32, i32),
        dress_at_calls: Vec<(u64, Vec<u32>, u32)>,
        rebuild_at_result: (i32, i32),
        rebuild_at_calls: Vec<(u64, Ped)>,

        next_handle: u32,
        create_fail: bool,
        release_calls: Vec<u32>,
        capture_ok: bool,
        capture_calls: Vec<(Ped, u32)>,
        add_item_fail_keys: BTreeSet<u64>,
        add_item_calls: Vec<(u32, u64)>,
        request_id_result: Option<[u64; 2]>,
        request_id_calls: Vec<u32>,
        is_loaded: bool,
        is_loaded_calls: Vec<[u64; 2]>,
        body_ok: bool,
        body_calls: Vec<(Ped, u32)>,
        slots: BTreeMap<u32, u32>,
        fits_false: BTreeSet<u32>,
        fits_calls: Vec<(Ped, u32)>,
        apply_ok: bool,
        apply_calls: Vec<(Ped, [u64; 2])>,
        request_ok: bool,
        request_calls: Vec<u32>,
        lock_enter_ok: bool,
        lock_leave_ok: bool,
        lock_calls: Vec<u32>,
        lookups: BTreeMap<u32, u64>,
        stream_result: Option<[u32; 3]>,
        stream_calls: Vec<outfit::AssetRef>,
        remove_ok: bool,
        remove_calls: Vec<(Ped, u32)>,
        wear_ok: bool,
        wear_calls: Vec<(Ped, [u8; 16])>,
        item_bodies: BTreeMap<(u32, u32), u64>,
        add_body_ok: bool,
        body_keys: BTreeSet<u64>,
        bodies_count: u32,
        add_body_calls: Vec<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        remotes: BTreeMap<u16, Remote>,
    }

    impl Mock {
        fn new() -> Self {
            let mut natives = BTreeSet::new();
            for n in ON_NATIVES.iter() {
                natives.insert(*n);
            }
            for n in BODY_NATIVES.iter() {
                natives.insert(*n);
            }
            natives.insert(outfit_metaped::K_WEAR_NATIVE);
            natives.insert(outfit_metaped::K_TAKE_OFF_NATIVE);
            natives.insert(outfit_metaped::K_NEW_LOOK);
            natives.insert(outfit_metaped::K_FREE_LOOK);
            let base = 0x1_4000_0000u64;
            let mut h = Mock {
                base,
                bad_heads: BTreeSet::new(),
                head_texts: BTreeMap::new(),
                bytes: BTreeMap::new(),
                w32: BTreeMap::new(),
                w64: BTreeMap::new(),
                logs: Vec::new(),
                nodes: Vec::new(),
                outfit_sync: true,
                outfit_body: 1,
                outfit_allow: false,
                outfit_mode: 0,
                outfit_ref: 0,
                npc_outfit: false,
                npc_outfit_ref: 0,
                npc_outfit_fallback: false,
                my_id: 3,
                now: 0,
                version: outfit_metaped::K_BUILD,
                natives,
                invalid_peds: BTreeSet::new(),
                resolution: BTreeMap::new(),
                ped_ids: BTreeMap::new(),
                bad_parts: BTreeSet::new(),
                orders_bad: BTreeSet::new(),
                meta_calls: BTreeMap::new(),
                key_result: None,
                key_calls: Vec::new(),
                resident: false,
                request_piece_result: None,
                request_piece_calls: Vec::new(),
                dress_at_result: (1, 5),
                dress_at_calls: Vec::new(),
                rebuild_at_result: (1, 5),
                rebuild_at_calls: Vec::new(),
                next_handle: 0x100,
                create_fail: false,
                release_calls: Vec::new(),
                capture_ok: true,
                capture_calls: Vec::new(),
                add_item_fail_keys: BTreeSet::new(),
                add_item_calls: Vec::new(),
                request_id_result: Some([11, 22]),
                request_id_calls: Vec::new(),
                is_loaded: true,
                is_loaded_calls: Vec::new(),
                body_ok: true,
                body_calls: Vec::new(),
                slots: BTreeMap::new(),
                fits_false: BTreeSet::new(),
                fits_calls: Vec::new(),
                apply_ok: true,
                apply_calls: Vec::new(),
                request_ok: true,
                request_calls: Vec::new(),
                lock_enter_ok: true,
                lock_leave_ok: true,
                lock_calls: Vec::new(),
                lookups: BTreeMap::new(),
                stream_result: None,
                stream_calls: Vec::new(),
                remove_ok: true,
                remove_calls: Vec::new(),
                wear_ok: true,
                wear_calls: Vec::new(),
                item_bodies: BTreeMap::new(),
                add_body_ok: true,
                body_keys: BTreeSet::new(),
                bodies_count: 0,
                add_body_calls: Vec::new(),
                coords: BTreeMap::new(),
                remotes: BTreeMap::new(),
            };
            let lock_head = K_LOCK_READ_HEAD;
            h.put_bytes(base + K_LOCK_READ as u64, &lock_head);
            h.ped_ids.insert(ME, PED_ID);
            h.resolution.insert(ME, 0x5000);
            h.coords.insert(ME, [0.0, 0.0, 0.0]);
            h
        }

        fn put_bytes(&mut self, addr: u64, data: &[u8]) {
            for (i, b) in data.iter().enumerate() {
                self.bytes.insert(addr + i as u64, *b);
            }
        }

        fn with_allow_heads(&mut self) {
            let a = K_ITEM_BODY_HEAD;
            let b = K_BODIES_ADD_HEAD;
            self.put_bytes(self.base + K_ITEM_BODY as u64, &a);
            self.put_bytes(self.base + K_BODIES_ADD as u64, &b);
        }

        fn meta_ped(&mut self, p: Ped, ped: u64, gender: u32) {
            self.resolution.insert(p, ped);
            const MI: u64 = 0x6000;
            self.w64.insert(ped + outfit_metaped::K_MODEL_INFO_OFF, MI);
            self.w32.insert(MI + outfit_metaped::K_GENDER_OFF, gender);
        }

        fn add_remote(&mut self, net: u16, kind: u8, ped: Ped) -> &mut Remote {
            self.remotes.insert(
                net,
                Remote {
                    spawned: true,
                    kind,
                    ped,
                    name: format!("P{}", net),
                    model: 0x1001,
                    spawned_model: 0x1001,
                    ..Remote::default()
                },
            );
            self.remotes.get_mut(&net).unwrap()
        }

        fn frame_entry(&mut self, h: u32, e: u64, count: u32, items_at: u64, ref_count: u32, refs_at: u64, scale: u32) {
            self.lookups.insert(h, e);
            self.w32.insert(e + K_ITEM_COUNT as u64, count);
            self.w64.insert(e + K_ITEMS as u64, items_at);
            self.w32.insert(e + K_REF_COUNT as u64, ref_count);
            self.w64.insert(e + K_REFS as u64, refs_at);
            self.w32.insert(e + K_REF_SCALE as u64, scale);
        }

        fn put_items(&mut self, at: u64, items: &[(u32, u32)]) {
            for (i, (hash, variant)) in items.iter().enumerate() {
                self.w32.insert(at + 8 * i as u64, *hash);
                self.w32.insert(at + 8 * i as u64 + 4, *variant);
            }
        }

        fn put_refs(&mut self, at: u64, refs: &[[u32; 3]]) {
            for (i, r) in refs.iter().enumerate() {
                for j in 0..3 {
                    self.w32.insert(at + 12 * i as u64 + 4 * j as u64, r[j]);
                }
            }
        }
    }

    impl MetaHost for Mock {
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
            p != 0 && !self.invalid_peds.contains(&p)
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
            if addr == self.base.wrapping_add(K_BODIES_COUNT as u64) {
                return Some(self.bodies_count);
            }
            self.w32.get(&addr).copied()
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            for (i, slot) in out.iter_mut().enumerate() {
                match self.bytes.get(&addr.wrapping_add(i as u64)) {
                    Some(b) => *slot = *b,
                    None => return false,
                }
            }
            true
        }

        fn call_meta(&mut self, ecs: u32) -> u64 {
            *self.meta_calls.get(&ecs).unwrap_or(&0)
        }

        fn game_key(&mut self, item: u32, gender: u32, pack: u32) -> Option<[u8; 16]> {
            self.key_calls.push((item, gender, pack));
            self.key_result
        }

        fn resident(&mut self, _key: &[u8; 16]) -> bool {
            self.resident
        }

        fn request_piece_raw(&mut self, key: &[u8; 16]) -> Option<[u8; 16]> {
            self.request_piece_calls.push(*key);
            self.request_piece_result
        }

        fn dress_at(&mut self, ped: u64, refs: &[u32], count: u32) -> (i32, i32) {
            self.dress_at_calls.push((ped, refs.to_vec(), count));
            self.dress_at_result
        }

        fn rebuild_at(&mut self, ped: u64, p: Ped) -> (i32, i32) {
            self.rebuild_at_calls.push((ped, p));
            self.rebuild_at_result
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn outfit_sync(&mut self) -> bool {
            self.outfit_sync
        }

        fn outfit_body(&mut self) -> i32 {
            self.outfit_body
        }

        fn outfit_allow(&mut self) -> bool {
            self.outfit_allow
        }

        fn outfit_mode(&mut self) -> i32 {
            self.outfit_mode
        }

        fn outfit_ref(&mut self) -> i32 {
            self.outfit_ref
        }

        fn npc_outfit(&mut self) -> bool {
            self.npc_outfit
        }

        fn npc_outfit_ref(&mut self) -> i32 {
            self.npc_outfit_ref
        }

        fn npc_outfit_fallback(&mut self) -> bool {
            self.npc_outfit_fallback
        }

        fn push_node(&mut self, net: u16, node: u8, body: &[u8]) {
            self.nodes.push((net, node, body.to_vec()));
        }

        fn head_text(&mut self, rva: u32) -> String {
            self.head_texts
                .get(&rva)
                .cloned()
                .unwrap_or_else(|| format!("head@{:X}", rva))
        }

        fn plausible_ptr(&mut self, p: u64) -> bool {
            p > 0x10000 && p < 0x7FFFFFFFFFFF
        }

        fn ped_id(&mut self, p: Ped) -> u32 {
            *self.ped_ids.get(&p).unwrap_or(&0)
        }

        fn ped_part(&mut self, _base: u64, part: i32, id: u32) -> u64 {
            if self.bad_parts.contains(&(part, id)) {
                0
            } else {
                0x5555
            }
        }

        fn ped_orders_ok(&mut self, p: Ped) -> bool {
            !self.orders_bad.contains(&p)
        }

        fn n_create(&mut self) -> Option<u32> {
            if self.create_fail {
                return None;
            }
            let h = self.next_handle;
            self.next_handle = self.next_handle.wrapping_add(1);
            Some(h)
        }

        fn n_release(&mut self, h: u32) {
            self.release_calls.push(h);
        }

        fn n_capture(&mut self, p: Ped, h: u32) -> bool {
            self.capture_calls.push((p, h));
            self.capture_ok
        }

        fn n_add_item(&mut self, h: u32, key: u64) -> bool {
            self.add_item_calls.push((h, key));
            !self.add_item_fail_keys.contains(&key)
        }

        fn n_request_id(&mut self, h: u32) -> Option<[u64; 2]> {
            self.request_id_calls.push(h);
            self.request_id_result
        }

        fn n_is_loaded(&mut self, req: &[u64; 2]) -> bool {
            self.is_loaded_calls.push(*req);
            self.is_loaded
        }

        fn n_body(&mut self, p: Ped, h: u32) -> bool {
            self.body_calls.push((p, h));
            self.body_ok
        }

        fn n_slot(&mut self, item: u32) -> u32 {
            *self.slots.get(&item).unwrap_or(&1)
        }

        fn n_fits(&mut self, p: Ped, item: u32) -> bool {
            self.fits_calls.push((p, item));
            !self.fits_false.contains(&item)
        }

        fn n_apply(&mut self, p: Ped, req: &[u64; 2]) -> bool {
            self.apply_calls.push((p, *req));
            self.apply_ok
        }

        fn request_outfit(&mut self, h: u32) -> bool {
            self.request_calls.push(h);
            self.request_ok
        }

        fn lock_call(&mut self, rva: u32) -> bool {
            self.lock_calls.push(rva);
            if rva == K_LOCK_ENTER.rva {
                self.lock_enter_ok
            } else {
                self.lock_leave_ok
            }
        }

        fn lookup(&mut self, h: u32) -> u64 {
            *self.lookups.get(&h).unwrap_or(&0)
        }

        fn stream_ref_raw(&mut self, r: &outfit::AssetRef) -> Option<[u32; 3]> {
            self.stream_calls.push(*r);
            self.stream_result
        }

        fn remove_local_piece(&mut self, p: Ped, item: u32) -> bool {
            self.remove_calls.push((p, item));
            self.remove_ok
        }

        fn wear_local_piece(&mut self, p: Ped, key: &[u8; 16]) -> bool {
            self.wear_calls.push((p, *key));
            self.wear_ok
        }

        fn item_body(&mut self, hash: u32, variant: u32) -> u64 {
            *self.item_bodies.get(&(hash, variant)).unwrap_or(&0)
        }

        fn add_body(&mut self, key: u64) -> bool {
            self.add_body_calls.push(key);
            if !self.add_body_ok {
                return false;
            }
            if self.body_keys.insert(key) {
                self.bodies_count += 1;
            }
            true
        }

        fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]> {
            self.coords.get(&entity).copied()
        }

        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes
                .iter()
                .map(|(k, v)| (*k, v.clone()))
                .collect()
        }

        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes.get(&net).cloned()
        }

        fn set_outfit_report(&mut self, net: u16, want: u32, have: u32, miss: u32) {
            if let Some(rm) = self.remotes.get_mut(&net) {
                rm.outfit_want = want;
                rm.outfit_have = have;
                rm.outfit_miss = miss;
            }
        }
    }

    fn list(items: &[(u32, u32)]) -> outfit::List {
        items
            .iter()
            .map(|(hash, variant)| outfit::Item {
                hash: *hash,
                variant: *variant,
                cat: 0,
            })
            .collect()
    }

    fn refs_one(w0: u32, w1: u32, w2: u32) -> outfit::Refs {
        outfit::Refs {
            scale: 1.0,
            refs: vec![outfit::AssetRef { w: [w0, w1, w2] }],
        }
    }

    #[test]
    fn on_latches_and_logs() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert_eq!(os.on_state, 1);
        assert_eq!(os.base, h.base);
        assert_eq!(os.body, 1);
        assert_eq!(
            h.logs,
            vec![
                "outfit: on (node 9; 5 functions match the dump, 7 natives found; ours read once a second, copies dressed one at a time, nearest first, the next once one is read back: up to 4 passes, 3 attempts, kept 8 s)".to_string(),
                "outfit: allowed bodies off (outfit_allow=0)".to_string(),
                "outfit: body step on: the copy's body first, then only items with a slot".to_string(),
                "outfit: mode pool (outfit_mode=0)".to_string(),
            ]
        );
        assert!(os.on(&mut h));
        assert_eq!(h.logs.len(), 4);
    }

    #[test]
    fn on_failures_and_body_degrade() {
        let mut h = Mock::new();
        h.outfit_sync = false;
        let mut os = OutfitSync::new();
        assert!(!os.on(&mut h));
        assert_eq!(h.logs, vec!["outfit: off: outfit_sync=0".to_string()]);
        assert_eq!(os.on_state, 0);
        assert!(!os.on(&mut h));
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        h.base = 0;
        let mut os = OutfitSync::new();
        assert!(!os.on(&mut h));
        assert_eq!(h.logs, vec!["outfit: off: no game image".to_string()]);

        let mut h = Mock::new();
        h.bad_heads.insert(K_REQUEST.rva);
        h.head_texts.insert(K_REQUEST.rva, "old".to_string());
        let mut os = OutfitSync::new();
        assert!(!os.on(&mut h));
        assert_eq!(
            h.logs,
            vec!["outfit: off: the outfit request at +0x27993D0 is not what the dump has (old)".to_string()]
        );

        let mut h = Mock::new();
        let addr = h.base + K_LOCK_READ as u64;
        h.put_bytes(addr, &[0u8; 7]);
        h.head_texts.insert(K_LOCK_READ, "oldlock".to_string());
        let mut os = OutfitSync::new();
        assert!(!os.on(&mut h));
        assert_eq!(
            h.logs,
            vec!["outfit: off: the read of the outfit lock at +0x27724C7 is not what the dump has (oldlock)".to_string()]
        );

        let mut h = Mock::new();
        h.natives.remove(&K_APPLY);
        let mut os = OutfitSync::new();
        assert!(!os.on(&mut h));
        assert_eq!(
            h.logs,
            vec!["outfit: off: native 0x33E80177B03DA5B6 is not in this game".to_string()]
        );

        let mut h = Mock::new();
        h.outfit_body = 2;
        h.natives.remove(&K_FITS);
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert_eq!(os.body, 1);
        assert!(h.logs.contains(&"outfit: native 0x8822848B713C385E is not in this game: no fit test (outfit_body=1)".to_string()));
        assert!(h.logs.contains(&"outfit: body step on: the copy's body first, then only items with a slot".to_string()));

        let mut h = Mock::new();
        h.outfit_body = 1;
        h.natives.remove(&K_BODY);
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert_eq!(os.body, 0);
        assert!(h.logs.contains(&"outfit: native 0xC4A66B60B1AB2291 is not in this game: body step off, every item put in".to_string()));
        assert!(h.logs.contains(&"outfit: body step off".to_string()));

        let mut h = Mock::new();
        h.outfit_body = 0;
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert_eq!(os.body, 0);
        assert!(h.logs.contains(&"outfit: body step off (outfit_body=0)".to_string()));
        assert!(!h.logs.iter().any(|l| l.starts_with("outfit: native")));
    }

    #[test]
    fn on_allow_heads_and_mode() {
        let mut h = Mock::new();
        h.outfit_allow = true;
        h.with_allow_heads();
        h.bodies_count = 12;
        h.outfit_mode = 1;
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert!(os.allow);
        assert_eq!(os.meta.on_state, 1);
        assert!(h.logs.contains(&"outfit: allowed bodies on (2 functions match the dump; 12 bodies in the game's list now)".to_string()));
        assert!(h.logs.contains(&"outfit: mode metaped (outfit_mode=1)".to_string()));

        let mut h = Mock::new();
        h.outfit_allow = true;
        h.with_allow_heads();
        h.put_bytes(h.base + K_ITEM_BODY as u64, &[0u8; 17]);
        h.head_texts.insert(K_ITEM_BODY, "badA".to_string());
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert!(!os.allow);
        assert!(h.logs.contains(&"outfit: allowed bodies off: the item body lookup at +0x3E49960 is not what the dump has (badA)".to_string()));

        let mut h = Mock::new();
        h.outfit_allow = true;
        h.with_allow_heads();
        h.put_bytes(h.base + K_BODIES_ADD as u64, &[0u8; 24]);
        h.head_texts.insert(K_BODIES_ADD, "badB".to_string());
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert!(!os.allow);
        assert!(h.logs.contains(&"outfit: allowed bodies off: the body list add at +0x2776A40 is not what the dump has (badB)".to_string()));
    }

    #[test]
    fn items_reads_clamps_and_guards() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(7, 0x3000, 3, 0x20000, 0, 0, 0);
        h.put_items(0x20000, &[(0x11, 2), (0x22, 3), (0x33, 4)]);
        let mut out = outfit::List::new();
        assert!(os.items(&mut h, 7, &mut out));
        assert_eq!(
            out,
            list(&[(0x11, 2), (0x22, 3), (0x33, 4)])
        );
        assert_eq!(h.lock_calls, vec![K_LOCK_ENTER.rva, K_LOCK_LEAVE.rva]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(7, 0x3000, 300, 0x20000, 0, 0, 0);
        for i in 0..255u32 {
            h.w32.insert(0x20000 + 8 * i as u64, i + 1);
            h.w32.insert(0x20000 + 8 * i as u64 + 4, i);
        }
        let mut out = outfit::List::new();
        assert!(os.items(&mut h, 7, &mut out));
        assert_eq!(out.len(), 255);
        assert_eq!(out[254].hash, 255);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(7, 0x3000, 2, 0x100, 0, 0, 0);
        let mut out = list(&[(9, 9)]);
        assert!(os.items(&mut h, 7, &mut out));
        assert!(out.is_empty());

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(7, 0x3000, 0, 0x20000, 0, 0, 0);
        let mut out = outfit::List::new();
        assert!(os.items(&mut h, 7, &mut out));
        assert!(out.is_empty());

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        let mut out = list(&[(1, 2)]);
        h.lock_enter_ok = false;
        assert!(!os.items(&mut h, 7, &mut out));
        assert!(out.is_empty());
        assert_eq!(h.lock_calls, vec![K_LOCK_ENTER.rva]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        let mut out = outfit::List::new();
        assert!(!os.items(&mut h, 7, &mut out));
        assert_eq!(h.lock_calls, vec![K_LOCK_ENTER.rva, K_LOCK_LEAVE.rva]);
    }

    #[test]
    fn wears_and_refs_paths() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.frame_entry(0x100, 0x3000, 2, 0x20000, 2, 0x21000, 0x3F800000);
        h.put_items(0x20000, &[(0x11, 2), (0x22, 3)]);
        h.put_refs(0x21000, &[[1, 2, 0], [4, 5, 6]]);
        let mut out = outfit::List::new();
        assert!(os.wears(&mut h, ME, &mut out));
        assert_eq!(out.len(), 2);
        assert_eq!(h.capture_calls, vec![(ME, 0x100)]);
        assert_eq!(h.release_calls, vec![0x100]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.capture_ok = false;
        let mut out = outfit::List::new();
        assert!(!os.wears(&mut h, ME, &mut out));
        assert!(h.capture_calls.len() == 1);
        assert!(h.lock_calls.is_empty());
        assert_eq!(h.release_calls, vec![0x100]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.bad_parts.insert((K_CLOTHES_PART, PED_ID));
        let mut out = outfit::List::new();
        assert!(!os.wears(&mut h, ME, &mut out));
        assert!(h.capture_calls.is_empty());

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.create_fail = true;
        let mut out = outfit::List::new();
        assert!(!os.wears(&mut h, ME, &mut out));

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.frame_entry(0x100, 0x3000, 1, 0x20000, 2, 0x21000, 0x3F800000);
        h.put_items(0x20000, &[(0x11, 2)]);
        h.put_refs(0x21000, &[[1, 2, 0xFF000004], [4, 5, 0xFF000014]]);
        let mut out = outfit::List::new();
        let mut refs = outfit::Refs::default();
        assert!(os.wears_refs(&mut h, ME, &mut out, &mut refs));
        assert_eq!(out.len(), 1);
        assert_eq!(refs.scale, 1.0);
        assert_eq!(refs.refs.len(), 2);
        assert_eq!(refs.refs[0].w, [1, 2, 0xFF000004]);
        assert_eq!(h.release_calls, vec![0x100]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.capture_ok = false;
        let mut refs = refs_one(1, 2, 0xFF000004);
        let mut out = outfit::List::new();
        assert!(!os.wears_refs(&mut h, ME, &mut out, &mut refs));
        assert_eq!(refs, outfit::Refs::default());
        assert!(h.lock_calls.is_empty());

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(0x100, 0x3000, 0, 0, 2, 0x21000, 0x3F800000);
        h.put_refs(0x21000, &[[7, 8, 0xFF000004], [9, 10, 0xFF000014]]);
        let mut refs = outfit::Refs::default();
        assert!(os.capture_refs(&mut h, 0x999, &mut refs));
        assert_eq!(refs.refs.len(), 2);
        assert_eq!(h.release_calls, vec![0x100]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(0x100, 0x3000, 0, 0, 2, 0x21000, 0x3F800000);
        h.put_refs(0x21000, &[[7, 8, 0xFF000004], [9, 10, 0xFF000014]]);
        h.lock_leave_ok = false;
        let mut refs = outfit::Refs::default();
        assert!(!os.capture_refs(&mut h, 0x999, &mut refs));
        assert_eq!(refs.refs.len(), 2);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        h.frame_entry(0x100, 0x3000, 0, 0, 7, 0x21000, 0x3F800000);
        h.put_refs(
            0x21000,
            &[
                [1, 0, 0],
                [2, 0, 0],
                [3, 0, 0],
                [4, 0, 0],
                [5, 0, 0],
                [6, 0, 0],
                [7, 0, 0],
            ],
        );
        let mut refs = outfit::Refs::default();
        assert!(!os.capture_refs(&mut h, 0x999, &mut refs));
        assert!(refs.refs.is_empty());
        assert_eq!(refs.scale, 1.0);
        let mut out = outfit::Refs::default();
        assert!(os.entry_refs(&mut h, 0x100, &mut out, false));
        assert_eq!(out.refs.len(), 6);
        assert_eq!(out.refs[5].w[0], 6);
    }

    #[test]
    fn allow_adds_body_keys_and_logs() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.allow = true;
        os.base = h.base;
        h.item_bodies.insert((1, 2), 0x30000);
        h.item_bodies.insert((3, 4), 0x0);
        h.w64.insert(0x30000 + 8, 0xABC);
        let l = list(&[(1, 2), (3, 4)]);
        os.allow_items(&mut h, "us", &l, 5);
        assert_eq!(h.add_body_calls, vec![0xABC]);
        assert_eq!(h.bodies_count, 1);
        assert_eq!(os.bodies_added, 1);
        assert_eq!(h.lock_calls, vec![K_LOCK_ENTER.rva, K_LOCK_LEAVE.rva]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: us: 2 new items, 1 carry a body: 1 bodies added to the game's list (1 in it, 1 added so far)")
        );
        let logs = h.logs.len();
        os.allow_items(&mut h, "us", &l, 6);
        assert_eq!(h.logs.len(), logs);
        assert_eq!(h.lock_calls.len(), 2);

        h.item_bodies.insert((5, 6), 0x30000);
        h.add_body_ok = false;
        os.allow_items(&mut h, "us", &list(&[(5, 6)]), 7);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: us: 1 new items, 1 carry a body: 0 bodies added to the game's list, 1 adds failed (1 in it, 1 added so far)")
        );
        assert_eq!(os.bodies_added, 1);

        h.item_bodies.insert((7, 8), 0x30000);
        h.lock_enter_ok = false;
        let locks = h.lock_calls.len();
        os.allow_items(&mut h, "us", &list(&[(7, 8)]), 8);
        assert_eq!(h.lock_calls.len(), locks + 1);
        assert!(os.allow_seen.contains(&(7u64 | (8u64 << 32))));
    }

    #[test]
    fn read_mine_sends_outfit_and_refs() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        h.lookups.insert(0x100, 0x3000);
        h.lookups.insert(0x101, 0x3000);
        h.lookups.insert(0x102, 0x3000);
        h.lookups.insert(0x103, 0x3000);
        h.lookups.insert(0x104, 0x3000);
        h.lookups.insert(0x105, 0x3000);
        h.w32.insert(0x3000 + K_ITEM_COUNT as u64, 1);
        h.w64.insert(0x3000 + K_ITEMS as u64, 0x20000);
        h.w32.insert(0x3000 + K_REF_COUNT as u64, 0);
        h.w64.insert(0x3000 + K_REFS as u64, 0);
        h.w32.insert(0x3000 + K_REF_SCALE as u64, 0);
        h.put_items(0x20000, &[(0xAA, 2)]);

        os.read_mine(&mut h, ME, 5000);
        assert_eq!(os.mine, list(&[(0xAA, 2)]));
        assert!(os.have_mine);
        assert_eq!(os.sent_fold, os.mine_fold);
        let packed = outfit::pack(os.mine.clone());
        assert_eq!(h.nodes.len(), packed.len());
        assert_eq!(h.nodes[0].0, 3);
        assert_eq!(h.nodes[0].1, outfit::NODE_OUTFIT);
        assert_eq!(h.nodes[0].2, packed[0]);
        assert_eq!(
            h.logs,
            vec![
                "outfit: we wear 1 items now: 000000AA:2".to_string(),
                format!("outfit: sent our 1 items ({} nodes)", packed.len()),
            ]
        );

        let nodes = h.nodes.len();
        os.read_mine(&mut h, ME, 5500);
        assert_eq!(h.nodes.len(), nodes);
        os.read_mine(&mut h, ME, 6000);
        assert_eq!(h.nodes.len(), nodes);
        assert_eq!(h.logs.len(), 2);

        h.put_items(0x20000, &[(0xBB, 3)]);
        os.read_mine(&mut h, ME, 7500);
        assert_eq!(os.mine, list(&[(0xBB, 3)]));
        assert_eq!(h.nodes.len(), nodes * 2);
        assert_eq!(h.logs.len(), 4);
        assert_eq!(h.logs[2], "outfit: we wear 1 items now: 000000BB:3");

        h.capture_ok = false;
        os.read_mine(&mut h, ME, 9000);
        assert_eq!(os.read_fails, 1);
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit: our own clothes could not be read (1 times so far)"));
        os.read_mine(&mut h, ME, 11000);
        assert_eq!(os.read_fails, 2);
        assert_eq!(h.logs.len(), 5);
        os.read_fails = 59;
        os.read_mine(&mut h, ME, 13000);
        assert_eq!(os.read_fails, 60);
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit: our own clothes could not be read (60 times so far)"));

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.outfit_ref = 1;
        h.my_id = 4;
        h.lookups.insert(0x100, 0x3000);
        h.lookups.insert(0x101, 0x3000);
        h.lookups.insert(0x102, 0x3000);
        h.lookups.insert(0x103, 0x3000);
        h.w32.insert(0x3000 + K_ITEM_COUNT as u64, 1);
        h.w64.insert(0x3000 + K_ITEMS as u64, 0x20000);
        h.w32.insert(0x3000 + K_REF_COUNT as u64, 2);
        h.w64.insert(0x3000 + K_REFS as u64, 0x21000);
        h.w32.insert(0x3000 + K_REF_SCALE as u64, 0x3F800000);
        h.put_items(0x20000, &[(0xCC, 0)]);
        h.put_refs(0x21000, &[[1, 2, 0xFF000004], [7, 8, 0xFF000014]]);
        os.read_mine(&mut h, ME, 5000);
        assert_eq!(h.nodes.len(), 2);
        assert_eq!(h.nodes[0].1, outfit::NODE_OUTFIT_REF);
        assert_eq!(
            h.logs[0],
            "outfit: sent our outfit asset 00000001.00000002.FF000004 (2 in all)"
        );
        assert_eq!(
            h.logs[1],
            "outfit: we wear 1 items now: 000000CC:0"
        );
        let saved_nodes = h.nodes.len();
        let saved_logs = h.logs.len();

        h.w32.insert(0x3000 + K_REF_COUNT as u64, 0);
        os.read_mine(&mut h, ME, 7500);
        assert_eq!(h.nodes.len(), saved_nodes + 1);
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit: our ped has no outfit asset now: told the others"));
        assert_eq!(h.logs.len(), saved_logs + 1);
        os.read_mine(&mut h, ME, 10000);
        assert_eq!(h.logs.len(), saved_logs + 1);
        assert_eq!(h.nodes.len(), saved_nodes + 1);

        h.my_id = -1;
        h.put_items(0x20000, &[(0xDD, 1)]);
        os.read_mine(&mut h, ME, 12500);
        assert_eq!(os.mine, list(&[(0xDD, 1)]));
        assert_eq!(h.nodes.len(), saved_nodes + 1);
    }

    #[test]
    fn nodes_feed_copies_and_refs() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.on_state = 1;
        h.add_remote(5, ENTITY_PED, 0x501);
        h.add_remote(6, ENTITY_PLAYER, 0x601);
        h.now = 1000;
        let l1 = list(&[(0x1234, 0)]);
        let p1 = outfit::pack(l1.clone());
        os.on_node(&mut h, 5, outfit::NODE_OUTFIT, &p1[0]);
        assert_eq!(os.copies[&5].list, l1);
        assert_eq!(os.copies[&5].fold, outfit::fold(&l1));
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: person 5 (P5) wears 1 items: 00001234:0")
        );
        os.on_node(&mut h, 6, outfit::NODE_OUTFIT, &p1[0]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6) wears 1 items: 00001234:0")
        );
        os.on_node(&mut h, 7, outfit::NODE_OUTFIT, &p1[0]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 7 (?) wears 1 items: 00001234:0")
        );
        os.on_node(&mut h, 8, outfit::NODE_OUTFIT, &vec![0u8; 8]);
        assert!(os.copies.contains_key(&8));

        let l2 = list(&[(0x2234, 1)]);
        let p2 = outfit::pack(l2.clone());
        let mut c = Copy::default();
        c.ref_state = RefState::Applied;
        c.ref_applied_at = 500;
        c.ref_fold = 0;
        c.use_own = true;
        c.own_tried = true;
        os.copies.insert(9, c);
        h.now = 1000;
        os.on_node(&mut h, 9, outfit::NODE_OUTFIT, &p2[0]);
        let c = &os.copies[&9];
        assert_eq!(c.fold, outfit::fold(&l2));
        assert_eq!(c.ref_fold, c.fold);
        assert!(!c.use_own);
        assert!(!c.own_tried);

        let l3 = list(&[(0x3234, 2)]);
        let p3 = outfit::pack(l3.clone());
        let mut c = Copy::default();
        c.ref_state = RefState::Applied;
        c.ref_applied_at = 0;
        c.ref_fold = 77;
        os.copies.insert(10, c);
        h.now = 6000;
        os.on_node(&mut h, 10, outfit::NODE_OUTFIT, &p3[0]);
        assert_eq!(os.copies[&10].ref_fold, 77);

        let r1 = refs_one(1, 2, 0xFF000004);
        let d1 = outfit::pack_refs(&r1);
        os.copies.entry(11).or_default().ref_state = RefState::Applied;
        os.copies.get_mut(&11).unwrap().ref_used = outfit::AssetRef { w: [1, 2, 0xFF000004] };
        os.on_refs_node(11, &d1);
        assert_eq!(os.copies[&11].refs, r1);
        assert_eq!(os.copies[&11].ref_state, RefState::Applied);
        let r2 = refs_one(3, 4, 0xFF000014);
        let d2 = outfit::pack_refs(&r2);
        os.on_refs_node(11, &d2);
        assert_eq!(os.copies[&11].ref_state, RefState::None);
        assert_eq!(os.copies[&11].ref_fold, 0);
        os.on_refs_node(11, &d2);
        assert_eq!(os.copies[&11].refs, r2);
        os.on_refs_node(12, &[0u8; 3]);
        assert!(!os.copies.contains_key(&12));

        os.on_state = 0;
        os.on_refs_node(11, &d1);
        assert_eq!(os.copies[&11].refs, r2);
        let before_nodes = h.nodes.len();
        let before_logs = h.logs.len();
        os.on_node(&mut h, 5, outfit::NODE_OUTFIT, &p2[0]);
        assert_eq!(h.nodes.len(), before_nodes);
        assert_eq!(h.logs.len(), before_logs);
        assert_eq!(os.copies[&5].list, l1);
    }

    #[test]
    fn refs_dress_state_table() {
        let mut c = Copy::default();
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 0, 1));
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, 0));
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, -1));

        let mut c = Copy::default();
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, 1));
        c.refs = refs_one(0, 0, 0);
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, 1));
        c.refs = refs_one(1, 2, 0xFF000004);
        assert!(refs_dress(&mut c, ENTITY_PLAYER, 1, 1));

        c.ref_state = RefState::Streaming;
        assert!(refs_dress(&mut c, ENTITY_PED, 2, 1));
        c.ref_state = RefState::Failed;
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, 1));

        let mut c = Copy::default();
        c.ref_state = RefState::Applied;
        c.fold = 10;
        c.ref_fold = 5;
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 2, 1));
        assert!(refs_dress(&mut c, ENTITY_PED, 1, 1));
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, 1));
        c.ref_fold = 0;
        assert!(refs_dress(&mut c, ENTITY_PLAYER, 1, 1));
        assert_eq!(c.ref_fold, 10);
        c.fold = 11;
        assert!(!refs_dress(&mut c, ENTITY_PLAYER, 1, 1));
    }

    #[test]
    fn step_refs_streams_applies_and_gives_up() {
        let mut h = Mock::new();
        h.outfit_ref = 1;
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.add_remote(1, ENTITY_PLAYER, 0x301);
        h.ped_ids.insert(0x301, 0x60031);
        let mut c = Copy::default();
        c.ped = 0x301;
        c.ped_since = 1000;
        c.fold = 42;
        c.refs = refs_one(1, 2, 0xFF000004);
        os.copies.insert(1, c);
        h.stream_result = Some([11, 22, 33]);
        os.step_refs(&mut h, 5000);
        let c = &os.copies[&1];
        assert_eq!(c.ref_state, RefState::Streaming);
        assert_eq!(c.ref_used.w, [1, 2, 0xFF000004]);
        assert_eq!(c.ref_req, [11 | (22u64 << 32), 33]);
        assert_eq!(os.refs_streaming, 1);
        assert_eq!(h.stream_calls.len(), 1);

        h.is_loaded = false;
        os.step_refs(&mut h, 5100);
        assert_eq!(os.copies[&1].ref_state, RefState::Streaming);
        assert_eq!(h.is_loaded_calls.len(), 1);
        os.step_refs(&mut h, 20001);
        assert_eq!(os.copies[&1].ref_state, RefState::Failed);
        assert_eq!(os.refs_streaming, 0);
        assert_eq!(os.refs_failed, 1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 1: its outfit asset did not load in 15 s: dressed from the items")
        );

        let mut h = Mock::new();
        h.outfit_ref = 1;
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.add_remote(1, ENTITY_PLAYER, 0x301);
        h.ped_ids.insert(0x301, 0x60031);
        let mut c = Copy::default();
        c.ped = 0x301;
        c.ped_since = 1000;
        c.fold = 42;
        c.refs = refs_one(1, 2, 0xFF000004);
        c.ref_state = RefState::Streaming;
        c.ref_used = outfit::AssetRef { w: [1, 2, 0xFF000004] };
        c.ref_req = [11, 22];
        c.ref_since = 5000;
        os.copies.insert(1, c);
        os.step_refs(&mut h, 6000);
        let c = &os.copies[&1];
        assert_eq!(c.ref_state, RefState::Applied);
        assert_eq!(c.ref_fold, 42);
        assert_eq!(c.dressed_fold, 42);
        assert_eq!(c.ref_applied_at, 6000);
        assert_eq!(os.refs_applied, 1);
        assert_eq!(os.refs_failed, 0);
        assert_eq!(os.refs_streaming, 0);
        assert_eq!(h.apply_calls.len(), 1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 1: dressed from its outfit asset 00000001.00000002.FF000004 after 1000 ms (1 applied, 0 not, so far)")
        );

        let mut c = Copy::default();
        c.ped = 0x301;
        c.ped_since = 1000;
        c.fold = 42;
        c.refs = refs_one(1, 2, 0xFF000004);
        c.ref_state = RefState::Streaming;
        c.ref_used = outfit::AssetRef { w: [1, 2, 0xFF000004] };
        c.ref_req = [11, 22];
        c.ref_since = 5000;
        os.copies.insert(1, c);
        h.apply_ok = false;
        os.step_refs(&mut h, 6100);
        assert_eq!(os.copies[&1].ref_state, RefState::Failed);
        assert_eq!(os.refs_failed, 1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 1: the game refused its outfit asset 00000001.00000002.FF000004 after 1100 ms (1 applied, 1 not, so far)")
        );

        let mut h = Mock::new();
        h.outfit_ref = 1;
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.add_remote(1, ENTITY_PLAYER, 0x301);
        h.ped_ids.insert(0x301, 0x60031);
        let mut c = Copy::default();
        c.ped = 0x301;
        c.ped_since = 1000;
        c.fold = 42;
        c.refs = refs_one(1, 2, 0xFF000004);
        os.copies.insert(1, c);
        h.stream_result = None;
        os.step_refs(&mut h, 5000);
        assert_eq!(os.copies[&1].ref_state, RefState::Failed);
        assert_eq!(os.refs_failed, 1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 1: the game did not take its outfit asset 00000001.00000002.FF000004: dressed from the items")
        );
    }

    #[test]
    fn step_refs_modes_and_skips() {
        let mut h = Mock::new();
        h.outfit_ref = 1;
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.stream_result = Some([1, 2, 3]);
        for id in [10u16, 20, 21, 22, 23, 24] {
            let ped = 0x300 + id as u64;
            h.add_remote(id, ENTITY_PLAYER, ped);
            h.ped_ids.insert(ped, 0x60000 + id as u32);
            let mut c = Copy::default();
            c.ped = ped;
            c.ped_since = 1000;
            c.fold = id as u32;
            c.refs = refs_one(id as u32, 2, 0xFF000004);
            os.copies.insert(id, c);
        }
        let skipped_ids: [(u16, fn(&mut Mock, u64, &mut Copy)); 8] = [
            (30, |h, p, c| {
                h.add_remote(30, ENTITY_PLAYER, p);
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
                c.busy = true;
            }),
            (31, |h, p, c| {
                h.add_remote(31, ENTITY_PLAYER, p);
                c.ped = p;
                c.ped_since = 4500;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
            }),
            (32, |h, p, c| {
                let rm = h.add_remote(32, ENTITY_PLAYER, p);
                rm.spawned_model = 2;
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
            }),
            (33, |h, p, c| {
                h.add_remote(33, ENTITY_PLAYER, p);
                h.orders_bad.insert(p);
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
            }),
            (34, |h, p, c| {
                h.add_remote(34, ENTITY_PLAYER, p);
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
                h.invalid_peds.insert(p);
            }),
            (35, |h, p, c| {
                let rm = h.add_remote(35, ENTITY_PLAYER, p);
                rm.spawned = false;
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
            }),
            (36, |h, p, c| {
                h.add_remote(36, ENTITY_PLAYER, p);
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0);
            }),
            (37, |h, p, c| {
                h.add_remote(37, ENTITY_PLAYER, p);
                c.ped = p;
                c.ped_since = 1000;
                c.fold = 1;
                c.refs = refs_one(1, 2, 0xFF000004);
                c.ref_state = RefState::Applied;
            }),
        ];
        for (id, setup) in skipped_ids {
            let mut c = Copy::default();
            let p = 0x300 + id as u64;
            setup(&mut h, p, &mut c);
            os.copies.insert(id, c);
        }
        h.add_remote(K_MIRROR_ID, ENTITY_PLAYER, 0x3FF);
        let mut cm = Copy::default();
        cm.ped = 0x3FF;
        cm.ped_since = 1000;
        cm.fold = 0;
        cm.refs = refs_one(9, 2, 0xFF000004);
        os.copies.insert(K_MIRROR_ID, cm);
        let mut c15 = Copy::default();
        c15.ped = 0x3F0;
        c15.ped_since = 1000;
        c15.fold = 1;
        c15.refs = refs_one(1, 2, 0xFF000004);
        h.add_remote(15, ENTITY_PLAYER, 0x3F0);
        h.ped_ids.insert(0x3F0, 0x60002);
        h.bad_parts.insert((K_CLOTHES_PART, 0x60002));
        os.copies.insert(15, c15);
        h.add_remote(14, ENTITY_PLAYER, 0x3F1);
        let mut c14 = Copy::default();
        c14.ped = 0x3F1;
        c14.ped_since = 1000;
        c14.fold = 1;
        c14.refs = refs_one(1, 2, 0xFF000004);
        h.orders_bad.insert(0x3F1);
        os.copies.insert(14, c14);

        os.step_refs(&mut h, 5000);
        for id in [10u16, 20, 21, 22] {
            assert_eq!(os.copies[&id].ref_state, RefState::Streaming, "id {}", id);
        }
        for id in [23u16, 24, 30, 31, 32, 33, 34, 35, 36, 14, 15, K_MIRROR_ID] {
            assert_eq!(os.copies[&id].ref_state, RefState::None, "id {}", id);
        }
        assert_eq!(os.copies[&37].ref_state, RefState::Applied);
        assert_eq!(os.refs_streaming, 4);
        assert_eq!(h.stream_calls.len(), 4);

        h.is_loaded = true;
        h.apply_ok = true;
        os.step_refs(&mut h, 5500);
        assert_eq!(os.copies[&10].ref_state, RefState::Applied);
        for id in [20u16, 21, 22] {
            assert_eq!(os.copies[&id].ref_state, RefState::Applied, "id {}", id);
        }
        assert_eq!(os.copies[&23].ref_state, RefState::Streaming);
        assert_eq!(os.copies[&24].ref_state, RefState::Streaming);
        assert_eq!(os.refs_streaming, 2);
        os.step_refs(&mut h, 5600);
        for id in [23u16, 24] {
            assert_eq!(os.copies[&id].ref_state, RefState::Applied, "id {}", id);
        }
        assert_eq!(os.refs_streaming, 0);

        let mut h = Mock::new();
        h.npc_outfit = true;
        h.npc_outfit_ref = 2;
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.add_remote(2, ENTITY_PED, 0x302);
        h.ped_ids.insert(0x302, 0x60032);
        let mut c = Copy::default();
        c.ped = 0x302;
        c.ped_since = 1000;
        c.fold = 42;
        c.dressed_fold = 7;
        c.refs = refs_one(1, 2, 0xFF000004);
        c.ref_state = RefState::Streaming;
        c.ref_used = outfit::AssetRef { w: [1, 2, 0xFF000004] };
        c.ref_req = [11, 22];
        c.ref_since = 5000;
        os.copies.insert(2, c);
        os.step_refs(&mut h, 6000);
        assert_eq!(os.copies[&2].ref_state, RefState::Applied);
        assert_eq!(os.copies[&2].dressed_fold, 7);
        assert_eq!(os.copies[&2].ref_fold, 42);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: person 2: dressed from its outfit asset 00000001.00000002.FF000004 after 1000 ms (1 applied, 0 not, so far)")
        );

        let mut h = Mock::new();
        h.bad_heads.insert(K_REF_STREAM.rva);
        h.outfit_ref = 1;
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.add_remote(1, ENTITY_PLAYER, 0x301);
        let mut c = Copy::default();
        c.ped = 0x301;
        c.ped_since = 1000;
        c.refs = refs_one(1, 2, 0xFF000004);
        os.copies.insert(1, c);
        os.step_refs(&mut h, 5000);
        assert_eq!(os.copies[&1].ref_state, RefState::None);
        assert_eq!(h.stream_calls.len(), 0);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: assets off: the outfit asset stream at +0x7A0E80 is not what the dump has (head@7A0E80)")
        );
    }

    #[test]
    fn start_loose_builds_piece_keys() {
        let mut h = Mock::new();
        h.meta_ped(ME, 0x5000, 0);
        let mut os = OutfitSync::new();
        os.body = 1;
        let mut raw = [0u8; 16];
        raw[..4].copy_from_slice(&1u32.to_le_bytes());
        raw[15] = 0xAA;
        h.key_result = Some(raw);
        let want = list(&[(1, 0), (2, 0)]);
        let mut l = Loose {
            owner: OTHER,
            pieces: vec![LoosePiece::default()],
            started: 5,
            total: 9,
            on: 8,
        };
        start_loose(&mut h, &mut os.meta, os.body, &mut l, ME, want.clone(), vec![], 100);
        assert_eq!(l.owner, ME);
        assert_eq!(l.started, 100);
        assert_eq!(l.total, 2);
        assert_eq!(l.on, 0);
        assert_eq!(l.pieces.len(), 2);
        assert_eq!(l.pieces[0].hash, 1);
        assert_eq!(l.pieces[0].key[15], 0xAA);
        assert_eq!(l.pieces[0].key[10], 0x0F);
        assert_eq!(l.pieces[1].hash, 2);
        assert_eq!(l.pieces[1].key, outfit::plain_piece_key(2, 0, 0));
        assert_eq!(h.key_calls, vec![(1, 0, 0), (2, 0, 0)]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.body = 1;
        let mut l = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 5,
            total: 1,
            on: 1,
        };
        start_loose(&mut h, &mut os.meta, 0, &mut l, ME, want.clone(), vec![], 100);
        assert!(l.pieces.is_empty());
        assert_eq!(l.total, 0);
        assert_eq!(l.on, 0);

        let mut h = Mock::new();
        h.meta_ped(ME, 0x5000, 0);
        h.natives.remove(&outfit_metaped::K_WEAR_NATIVE);
        let mut os = OutfitSync::new();
        os.body = 1;
        let mut l = Loose::default();
        start_loose(&mut h, &mut os.meta, 1, &mut l, ME, want.clone(), vec![], 100);
        assert!(l.pieces.is_empty());

        let mut h = Mock::new();
        h.bad_heads.insert(outfit_metaped::K_KEY_FN.rva);
        let mut os = OutfitSync::new();
        let mut l = Loose::default();
        start_loose(&mut h, &mut os.meta, 1, &mut l, ME, want, vec![], 100);
        assert!(l.pieces.is_empty());
    }

    #[test]
    fn step_loose_wears_retries_drops_and_times_out() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        let mut l = Loose {
            owner: ME,
            pieces: vec![
                LoosePiece { hash: 0x11, key: [1; 16], retry: 0, asked: false },
                LoosePiece { hash: 0x22, key: [1; 16], retry: 0, asked: false },
            ],
            started: 100,
            total: 2,
            on: 0,
        };
        h.request_piece_result = Some([1; 16]);
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1000);
        assert_eq!(l.pieces.len(), 2);
        assert!(l.pieces.iter().all(|p| p.asked));
        assert_eq!(h.request_piece_calls.len(), 2);
        assert!(h.wear_calls.is_empty());
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1100);
        assert_eq!(h.request_piece_calls.len(), 2);
        assert_eq!(l.pieces.len(), 2);

        h.resident = true;
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1200);
        assert!(l.pieces.is_empty());
        assert_eq!(l.on, 2);
        assert_eq!(h.wear_calls.len(), 2);
        assert_eq!(h.wear_calls[0], (ME, [1; 16]));
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: us: 2 of 2 pieces the outfit left off put on one by one")
        );

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        let mut l = Loose {
            owner: ME,
            pieces: vec![LoosePiece { hash: 0x33, key: [3; 16], retry: 0, asked: false }],
            started: 100,
            total: 1,
            on: 0,
        };
        h.request_piece_result = None;
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1000);
        assert!(l.pieces.is_empty());
        assert_eq!(h.request_piece_calls.len(), 1);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[0], "outfit: us: pieces that would not go on: 00000033");
        assert_eq!(h.logs[1], "outfit: us: 0 of 1 pieces the outfit left off put on one by one");

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.resident = true;
        h.wear_ok = false;
        let mut l = Loose {
            owner: ME,
            pieces: vec![LoosePiece { hash: 0x44, key: [4; 16], retry: 0, asked: false }],
            started: 100,
            total: 1,
            on: 0,
        };
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1000);
        assert_eq!(h.wear_calls.len(), 1);
        assert_eq!(l.pieces[0].retry, 1600);
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1599);
        assert_eq!(h.wear_calls.len(), 1);
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1600);
        assert_eq!(h.wear_calls.len(), 2);
        assert!(l.pieces.is_empty());
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit: us: 0 of 1 pieces the outfit left off put on one by one"));
        assert_eq!(h.logs[0], "outfit: us: pieces that would not go on: 00000044");

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        h.resident = true;
        let mut l = Loose {
            owner: ME,
            pieces: vec![LoosePiece { hash: 0x55, key: [5; 16], retry: 0, asked: false }],
            started: 100,
            total: 1,
            on: 0,
        };
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 8100);
        assert!(l.pieces.is_empty());
        assert!(h.wear_calls.is_empty());
        assert_eq!(h.logs[0], "outfit: us: pieces that would not go on: 00000055");

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.base = h.base;
        let mut l = Loose {
            owner: OTHER,
            pieces: vec![LoosePiece { hash: 0x66, key: [6; 16], retry: 0, asked: false }],
            started: 100,
            total: 1,
            on: 0,
        };
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1000);
        assert!(l.pieces.is_empty());
        assert_eq!(l.total, 0);
        assert!(h.logs.is_empty());

        let mut l = Loose::default();
        step_loose(&mut h, &mut os.meta, &mut os.rate, os.base, &mut l, ME, "us", 1000);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn change_local_piece_adds_and_removes() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        h.meta_ped(ME, 0x5000, 0);
        h.slots.insert(0x1234, 0);
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Err("unknown item")
        );
        assert_eq!(h.key_calls, vec![(0x1234, 0, 0)]);
        assert!(!os.local_piece.active);
        assert_eq!(os.local_piece.owner, ME);

        h.slots.remove(&0x1234);
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Err("load failed")
        );
        let expected_key = outfit::plain_piece_key(0x1234, 0, 0);
        assert_eq!(os.local_piece.key, expected_key);
        assert!(!os.local_piece.active);
        h.request_piece_calls.clear();
        h.request_piece_result = Some(expected_key);
        h.now = 12345;
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Ok(())
        );
        assert!(os.local_piece.active);
        assert_eq!(os.local_piece.owner, ME);
        assert_eq!(os.local_piece.started, 12345);
        assert_eq!(h.request_piece_calls, vec![expected_key]);
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Err("busy")
        );

        os.local_piece.active = false;
        h.bad_parts.insert((K_CLOTHES_PART, PED_ID));
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Err("not available")
        );
        os.local_piece.active = false;
        h.bad_parts.clear();
        h.natives.remove(&outfit_metaped::K_TAKE_OFF_NATIVE);
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Err("not available")
        );
        h.natives.insert(outfit_metaped::K_TAKE_OFF_NATIVE);
        os.body = 0;
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0x1234, 0, false, 0),
            Err("not available")
        );
        os.body = 1;

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.frame_entry(0x100, 0x3000, 2, 0x20000, 0, 0, 0);
        for hh in 0x101..=0x104 {
            h.frame_entry(hh, 0x3000, 2, 0x20000, 0, 0, 0);
        }
        h.put_items(0x20000, &[(0xAA, 1), (0xBB, 2)]);
        h.slots.insert(0xAA, 5);
        h.slots.insert(0xBB, 6);
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0xAA, 1, true, 9),
            Err("garment changed")
        );
        assert!(h.remove_calls.is_empty());
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0xAA, 1, true, 5),
            Ok(())
        );
        assert_eq!(h.remove_calls, vec![(ME, 0xAA)]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.frame_entry(0x100, 0x3000, 2, 0x20000, 0, 0, 0);
        h.put_items(0x20000, &[(0xAA, 1), (0xAA, 2)]);
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0xAA, 1, true, 0),
            Err("expected one worn item")
        );
        h.frame_entry(0x101, 0x3000, 1, 0x20000, 0, 0, 0);
        h.remove_ok = false;
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0xAA, 1, true, 0),
            Err("remove failed")
        );
        h.frame_entry(0x102, 0x3000, 1, 0x20000, 0, 0, 0);
        h.remove_ok = true;
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0xAA, 1, true, 0),
            Ok(())
        );
        h.capture_ok = false;
        assert_eq!(
            os.change_local_piece(&mut h, ME, 0xAA, 1, true, 0),
            Err("capture failed")
        );
    }

    #[test]
    fn step_local_piece_wears_retries_and_expires() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        os.local_piece = LocalPiece {
            owner: ME,
            key: [9; 16],
            started: 100,
            retry: 0,
            active: true,
        };
        h.resident = true;
        h.now = 200;
        os.step_local_piece(&mut h, ME, 200);
        assert_eq!(h.wear_calls, vec![(ME, [9; 16])]);
        assert!(!os.local_piece.active);
        assert_eq!(os.local_piece.key, [0; 16]);

        h.wear_ok = false;
        os.local_piece = LocalPiece {
            owner: ME,
            key: [8; 16],
            started: 100,
            retry: 0,
            active: true,
        };
        os.step_local_piece(&mut h, ME, 1000);
        assert!(os.local_piece.active);
        assert_eq!(os.local_piece.retry, 1600);
        let calls = h.wear_calls.len();
        os.step_local_piece(&mut h, ME, 1599);
        assert_eq!(h.wear_calls.len(), calls);
        os.step_local_piece(&mut h, ME, 1600);
        assert!(!os.local_piece.active);
        assert_eq!(h.logs.last().map(String::as_str), Some("outfit piece: game declined the item"));

        h.resident = false;
        h.wear_ok = true;
        os.local_piece = LocalPiece {
            owner: ME,
            key: [7; 16],
            started: 100,
            retry: 0,
            active: true,
        };
        let calls = h.wear_calls.len();
        os.step_local_piece(&mut h, ME, 200);
        assert!(os.local_piece.active);
        assert_eq!(h.wear_calls.len(), calls);

        os.local_piece.started = 1;
        os.step_local_piece(&mut h, ME, 8001);
        assert!(!os.local_piece.active);
        os.local_piece = LocalPiece {
            owner: OTHER,
            key: [7; 16],
            started: 100,
            retry: 0,
            active: true,
        };
        os.step_local_piece(&mut h, ME, 200);
        assert!(!os.local_piece.active);
        os.local_piece = LocalPiece {
            owner: ME,
            key: [7; 16],
            started: 100,
            retry: 0,
            active: true,
        };
        h.bad_parts.insert((K_CLOTHES_PART, PED_ID));
        os.step_local_piece(&mut h, ME, 200);
        assert!(!os.local_piece.active);
        h.bad_parts.clear();
        os.local_piece = LocalPiece {
            owner: ME,
            key: [7; 16],
            started: 100,
            retry: 0,
            active: true,
        };
        h.invalid_peds.insert(ME);
        os.step_local_piece(&mut h, ME, 200);
        assert!(!os.local_piece.active);
        os.local_piece.active = false;
        let before = h.wear_calls.len();
        os.step_local_piece(&mut h, ME, 200);
        assert_eq!(h.wear_calls.len(), before);
    }

    #[test]
    fn wear_and_step_local_refs() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        let refs = refs_one(1, 2, 0xFF000004);
        assert_eq!(
            os.wear_local_refs(&mut h, ME, &outfit::Refs::default()),
            Err("no outfit refs")
        );
        let bad_refs = refs_one(1, 2, 0);
        assert_eq!(
            os.wear_local_refs(&mut h, ME, &bad_refs),
            Err("no outfit refs")
        );
        h.stream_result = Some([11, 22, 33]);
        h.now = 1000;
        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            holding: true,
            handle: 0x77,
            job: outfit::Dress {
                phase: outfit::Phase::Applied,
                at: 777,
                pass: 1,
                ..outfit::Dress::new(0)
            },
            ..LocalDress::default()
        };
        os.local_loose = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 1,
            total: 1,
            on: 0,
        };
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Ok(()));
        assert_eq!(os.local_refs.owner, ME);
        assert_eq!(os.local_refs.r#ref.w, [1, 2, 0xFF000004]);
        assert_eq!(os.local_refs.req, [11 | (22u64 << 32), 33]);
        assert_eq!(os.local_refs.started, 1000);
        assert_eq!(os.local_refs.state, 1);
        assert_eq!(h.stream_calls.len(), 1);
        assert!(os.local_loose.pieces.is_empty());
        assert_eq!(os.local_worn, vec![(0x77, 777)]);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("load failed"));
        h.stream_result = Some([1, 2, 3]);
        os.local_refs.state = 1;
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("busy"));
        os.local_refs.state = 0;
        os.local_piece.active = true;
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("busy"));
        os.local_piece.active = false;
        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            job: outfit::Dress::new(0),
            ..LocalDress::default()
        };
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("busy"));
        os.local_dress = LocalDress::default();
        h.invalid_peds.insert(ME);
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("not available"));
        h.invalid_peds.clear();
        h.bad_parts.insert((K_CLOTHES_PART, PED_ID));
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("not available"));
        h.bad_parts.clear();
        h.natives.remove(&K_APPLY);
        assert_eq!(os.wear_local_refs(&mut h, ME, &refs), Err("not available"));

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        os.local_refs = LocalRefs {
            owner: ME,
            r#ref: outfit::AssetRef { w: [1, 2, 0xFF000004] },
            req: [11, 22],
            started: 1000,
            state: 1,
        };
        h.is_loaded = true;
        h.apply_ok = true;
        os.step_local_refs(&mut h, ME, 1300);
        assert_eq!(os.local_refs.state, 2);
        assert_eq!(h.apply_calls, vec![(ME, [11, 22])]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: our own asset 00000001.00000002.FF000004: put on (300 ms)")
        );

        os.local_refs.state = 1;
        os.local_refs.started = 1000;
        h.apply_ok = false;
        os.step_local_refs(&mut h, ME, 1300);
        assert_eq!(os.local_refs.state, -1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: our own asset 00000001.00000002.FF000004: the game refused it (300 ms)")
        );

        os.local_refs.state = 1;
        os.local_refs.started = 1000;
        h.is_loaded = false;
        os.step_local_refs(&mut h, ME, 16000);
        assert_eq!(os.local_refs.state, 1);
        os.step_local_refs(&mut h, ME, 16001);
        assert_eq!(os.local_refs.state, -1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: our own asset 00000001.00000002.FF000004: did not load (15001 ms)")
        );

        os.local_refs.state = 1;
        os.local_refs.started = 1000;
        os.local_refs.owner = OTHER;
        os.step_local_refs(&mut h, ME, 1000);
        assert_eq!(os.local_refs.state, -1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: our own asset 00000001.00000002.FF000004: the body is another one now (0 ms)")
        );

        os.local_refs.state = 1;
        os.local_refs.owner = ME;
        os.local_refs.started = 1000;
        h.invalid_peds.insert(ME);
        os.step_local_refs(&mut h, ME, 1000);
        assert_eq!(os.local_refs.state, -1);
        h.invalid_peds.clear();

        os.local_refs.state = 2;
        let calls = h.is_loaded_calls.len();
        os.step_local_refs(&mut h, ME, 5000);
        assert_eq!(h.is_loaded_calls.len(), calls);
        assert_eq!(os.local_refs.state, 2);
    }

    #[test]
    fn retire_end_and_worn_pruning() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        os.local_loose = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 1,
            total: 1,
            on: 0,
        };
        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            holding: true,
            handle: 5,
            job: outfit::Dress {
                phase: outfit::Phase::Applied,
                at: 777,
                ..outfit::Dress::new(0)
            },
            ..LocalDress::default()
        };
        os.retire_local_dress(&mut h);
        assert_eq!(os.local_worn, vec![(5, 777)]);
        assert!(!os.local_dress.active);
        assert!(!os.local_dress.holding);
        assert!(os.local_loose.pieces.is_empty());

        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            holding: true,
            handle: 6,
            job: outfit::Dress::new(0),
            ..LocalDress::default()
        };
        os.retire_local_dress(&mut h);
        assert_eq!(h.release_calls, vec![6]);
        assert_eq!(os.local_worn, vec![(5, 777)]);

        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            holding: true,
            handle: 7,
            ..LocalDress::default()
        };
        os.local_worn = vec![(8, 0), (9, 0)];
        os.local_loose = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 1,
            total: 1,
            on: 0,
        };
        os.end_local_dress(&mut h);
        assert_eq!(h.release_calls, vec![6, 7, 8, 9]);
        assert!(!os.local_dress.active);
        assert!(!os.local_dress.holding);
        assert!(os.local_worn.is_empty());
        assert!(os.local_loose.pieces.is_empty());

        os.local_worn = vec![(0x55, 1000), (0x66, 2000)];
        h.release_calls.clear();
        os.step_local_dress(&mut h, ME, 9000);
        assert_eq!(h.release_calls, vec![0x55]);
        assert_eq!(os.local_worn, vec![(0x66, 2000)]);
        os.step_local_dress(&mut h, ME, 9999);
        assert_eq!(os.local_worn.len(), 1);
        os.step_local_dress(&mut h, ME, 10000);
        assert!(os.local_worn.is_empty());
        assert_eq!(h.release_calls, vec![0x55, 0x66]);
    }

    #[test]
    fn work_pool_cycle_and_report() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        let ped = 0x501;
        h.add_remote(6, ENTITY_PLAYER, ped);
        h.ped_ids.insert(ped, 0x60501);
        h.frame_entry(0x101, 0x3000, 1, 0x20000, 0, 0, 0);
        h.put_items(0x20000, &[(0xAA, 2)]);
        let l = list(&[(0xAA, 2)]);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = l.clone();
        c.fold = outfit::fold(&l);
        c.job_fold = c.fold;
        c.busy = true;
        c.job = outfit::Dress::new(1000);
        let rm = h.remote(6).unwrap();
        os.work(&mut h, 6, &rm, &mut c, 1000);
        assert_eq!(c.handle, 0x100);
        assert!(c.holding);
        assert_eq!(c.job.phase, outfit::Phase::Streaming);
        assert_eq!(c.job.pass, 0);
        assert_eq!(h.body_calls, vec![(ped, 0x100)]);
        assert_eq!(h.request_calls, vec![0x100]);
        assert_eq!(h.add_item_calls, vec![(0x100, 0xAA | (2u64 << 32))]);
        assert_eq!(c.put, l);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): dressing from 1 items, pass 1 attempt 1")
        );

        os.work(&mut h, 6, &rm, &mut c, 1100);
        assert_eq!(c.req, [11, 22]);
        assert_eq!(c.job.phase, outfit::Phase::Loaded);
        assert_eq!(h.request_id_calls, vec![0x100]);
        assert_eq!(h.is_loaded_calls, vec![[11, 22]]);

        os.work(&mut h, 6, &rm, &mut c, 1101);
        assert_eq!(c.job.phase, outfit::Phase::Applied);
        assert_eq!(c.job.pass, 1);
        assert_eq!(c.job.at, 1101);
        assert_eq!(h.apply_calls, vec![(ped, [11, 22])]);

        let logs = h.logs.len();
        os.work(&mut h, 6, &rm, &mut c, 2000);
        assert_eq!(h.logs.len(), logs);
        assert_eq!(c.job.phase, outfit::Phase::Applied);

        os.work(&mut h, 6, &rm, &mut c, 2601);
        assert_eq!(c.job.last, 0);
        assert!(c.job.checked);
        assert!(!c.job.again);
        assert_eq!(h.remotes[&6].outfit_want, 1);
        assert_eq!(h.remotes[&6].outfit_have, 1);
        assert_eq!(h.remotes[&6].outfit_miss, 0);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): pass 1: it wears 1 of 1 items (0 missing, 1 worn in all)")
        );

        os.work(&mut h, 6, &rm, &mut c, 9100);
        assert_eq!(h.release_calls, vec![0x101]);
        assert_eq!(c.job.phase, outfit::Phase::Applied);
        os.work(&mut h, 6, &rm, &mut c, 9101);
        assert_eq!(h.release_calls, vec![0x101, 0x100]);
        assert!(!c.holding);
        assert_eq!(c.job.phase, outfit::Phase::Finished);
        os.work(&mut h, 6, &rm, &mut c, 9102);
        assert!(!c.busy);
        assert_eq!(c.dressed_fold, c.job_fold);
        assert_eq!(os.dressed, 1);
        assert_eq!(os.partial, 0);
        assert_eq!(os.failed, 0);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): dressed, 1 of 1 items after 1 pass (0 refused by the game, 0 of 1 left off)")
        );
    }

    #[test]
    fn work_build_failures_retry_and_give_up() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        let ped = 0x501;
        h.add_remote(6, ENTITY_PLAYER, ped);
        h.ped_ids.insert(ped, 0x60501);
        let l = list(&[(0xAA, 2)]);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = l.clone();
        c.fold = outfit::fold(&l);
        c.job_fold = c.fold;
        c.busy = true;
        c.job = outfit::Dress::new(1000);
        h.request_ok = false;
        h.add_item_fail_keys.insert(0xAA | (2u64 << 32));
        let rm = h.remote(6).unwrap();
        os.work(&mut h, 6, &rm, &mut c, 1000);
        assert_eq!(c.refused, 1);
        assert_eq!(c.refused_hashes, vec![0xAA]);
        assert!(!c.holding);
        assert_eq!(h.release_calls, vec![0x100]);
        assert_eq!(c.job.attempts, 1);
        assert_eq!(c.job.phase, outfit::Phase::Start);
        assert_eq!(c.job.at, 3000);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): dressing from 1 items, pass 1 attempt 2: the outfit could not be made or requested")
        );

        let logs = h.logs.len();
        os.work(&mut h, 6, &rm, &mut c, 2999);
        assert_eq!(h.logs.len(), logs);
        assert!(h.request_calls.len() == 1);

        h.request_ok = true;
        h.body_ok = false;
        os.work(&mut h, 6, &rm, &mut c, 3000);
        assert_eq!(c.job.attempts, 2);
        assert_eq!(c.job.phase, outfit::Phase::Start);
        assert_eq!(c.job.at, 5000);
        assert!(!c.holding);
        assert_eq!(c.refused, 0);
        assert!(h.release_calls.len() == 2);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): dressing from 1 items, pass 1 attempt 3: the game could not read the copy's body")
        );

        h.body_ok = true;
        h.slots.insert(0xAA, 0);
        os.work(&mut h, 6, &rm, &mut c, 5000);
        assert_eq!(c.job.attempts, 3);
        assert_eq!(c.job.phase, outfit::Phase::Finished);
        assert!(!c.holding);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): dressing from 1 items, pass 1 attempt 4: none of its items has a slot")
        );

        os.work(&mut h, 6, &rm, &mut c, 6000);
        assert!(!c.busy);
        assert_eq!(os.failed, 1);
        assert_eq!(c.dressed_fold, c.job_fold);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): not dressed after 3 attempts (none of its items has a slot)")
        );
    }

    #[test]
    fn work_metaped_path_and_dress_failure() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        os.meta.on_state = 1;
        h.logs.clear();
        let ped = 0x701;
        h.add_remote(7, ENTITY_PLAYER, ped);
        h.ped_ids.insert(ped, 0x60701);
        h.resolution.insert(ped, 0x7000);
        h.dress_at_result = (1, 5);
        let l = list(&[(0xAA, 2), (0xBB, 1)]);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = l.clone();
        c.fold = outfit::fold(&l);
        c.job_fold = c.fold;
        c.busy = true;
        c.metaped_path = true;
        c.job = outfit::Dress::new(1000);
        let rm = h.remote(7).unwrap();
        os.work(&mut h, 7, &rm, &mut c, 1000);
        assert_eq!(h.dress_at_calls.len(), 1);
        assert_eq!(h.dress_at_calls[0].0, 0x7000);
        assert_eq!(h.dress_at_calls[0].1, vec![0xAA, 0, 0xBB, 0]);
        assert_eq!(h.dress_at_calls[0].2, 2);
        assert_eq!(c.job.phase, outfit::Phase::Applied);
        assert_eq!(c.job.at, 1000);
        assert_eq!(c.job.pass, 1);
        assert!(!c.job.checked);
        assert!(!c.holding);
        assert!(h.request_calls.is_empty());
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 7 (P7): metaped dress from 2 items, pass 2")
        );

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        os.meta.on_state = 1;
        h.logs.clear();
        h.add_remote(8, ENTITY_PLAYER, ped);
        h.ped_ids.insert(ped, 0x60701);
        h.resolution.insert(ped, 0x7000);
        h.dress_at_result = (0, 1);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = l.clone();
        c.fold = outfit::fold(&l);
        c.job_fold = c.fold;
        c.busy = true;
        c.metaped_path = true;
        c.job = outfit::Dress::new(1000);
        let rm = h.remote(8).unwrap();
        os.work(&mut h, 8, &rm, &mut c, 1000);
        assert_eq!(c.job.phase, outfit::Phase::Start);
        assert_eq!(c.job.attempts, 1);
        assert!(h.logs.last().unwrap().starts_with("outfit: player 8 (P8): metaped dress from 2 items, pass 1: "));

        h.dress_at_result = (0, -1);
        h.slots.insert(0xAA, 0);
        h.slots.insert(0xBB, 0);
        c.job = outfit::Dress::new(2000);
        os.work(&mut h, 8, &rm, &mut c, 2000);
        assert_eq!(c.job.phase, outfit::Phase::Start);
        assert_eq!(c.job.attempts, 1);
        assert_eq!(c.job.why, "none of its items has a slot");
        assert_eq!(h.dress_at_calls.len(), 1);
    }

    #[test]
    fn work_partial_keep_fallback_and_auto_retry() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        let ped = 0x501;
        h.add_remote(6, ENTITY_PED, ped);
        h.ped_ids.insert(ped, 0x60501);
        let four = list(&[(1, 2), (3, 4), (5, 6), (7, 8)]);
        h.frame_entry(0x100, 0x3000, 4, 0x20000, 0, 0, 0);
        h.put_items(0x20000, &[(1, 2), (3, 4), (5, 6), (7, 8)]);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = four.clone();
        c.fold = outfit::fold(&four);
        c.job_fold = c.fold;
        c.put = four.clone();
        c.busy = true;
        c.own = list(&[(9, 1), (10, 1)]);
        c.own_read = true;
        c.job = outfit::Dress::new(100);
        c.job.phase = outfit::Phase::Start;
        c.job.pass = 1;
        c.job.at = 100;
        let rm = h.remote(6).unwrap();
        os.work(&mut h, 6, &rm, &mut c, 100);
        assert_eq!(c.job.phase, outfit::Phase::Finished);
        assert!(c.job.pass == 1);
        assert_eq!(c.handle, 0);
        assert!(!c.holding);
        assert_eq!(h.release_calls, vec![0x100]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): pass 2 not applied: the copy wears all 4 items it would put on (0 more have no slot): it stays as pass 1 left it")
        );
        assert!(c.busy);
        os.work(&mut h, 6, &rm, &mut c, 101);
        assert!(!c.busy);
        assert_eq!(os.dressed, 1);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 6 (P6): dressed in 4 items (not read back)")
        );

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        h.add_remote(7, ENTITY_PED, ped);
        h.ped_ids.insert(ped, 0x60501);
        let l = list(&[(1, 2), (3, 4), (5, 6), (7, 8)]);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = l.clone();
        c.fold = outfit::fold(&l);
        c.job_fold = c.fold;
        c.put = l.clone();
        c.own = list(&[(9, 1), (10, 1)]);
        c.own_read = true;
        c.busy = true;
        c.job = outfit::Dress::new(100);
        c.job.phase = outfit::Phase::Finished;
        c.job.pass = 1;
        c.job.last = 3;
        c.job.attempts = 1;
        h.npc_outfit_fallback = true;
        let rm = h.remote(7).unwrap();
        os.work(&mut h, 7, &rm, &mut c, 1000);
        assert_eq!(os.partial, 1);
        assert_eq!(os.fallbacks, 1);
        assert!(c.own_tried);
        assert!(c.use_own);
        assert!(c.busy);
        assert_eq!(c.job.phase, outfit::Phase::Start);
        assert_eq!(c.job.at, 1000);
        assert_eq!(c.job_fold, c.fold);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 7 (npc): 3 of 4 items left off: dressed back in its own 2 (1 so far)")
        );

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        os.meta.on_state = 1;
        h.outfit_mode = 2;
        h.logs.clear();
        h.add_remote(8, ENTITY_PED, ped);
        h.ped_ids.insert(ped, 0x60501);
        let mut c = Copy::default();
        c.ped = ped;
        c.list = l.clone();
        c.fold = outfit::fold(&l);
        c.job_fold = c.fold;
        c.dressed_fold = 77;
        c.put = l.clone();
        c.busy = true;
        c.job = outfit::Dress::new(100);
        c.job.phase = outfit::Phase::Finished;
        c.job.pass = 1;
        c.job.last = 2;
        c.job.attempts = 1;
        h.resolution.insert(ped, 0x5000);
        let rm = h.remote(8).unwrap();
        os.work(&mut h, 8, &rm, &mut c, 1000);
        assert_eq!(os.partial, 1);
        assert!(c.metaped_tried);
        assert!(c.metaped_path);
        assert!(c.busy);
        assert_eq!(c.job.phase, outfit::Phase::Start);
        assert_eq!(c.job.at, 1000);
        assert_eq!(c.dressed_fold, 77);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 8 (P8): auto mode retry with metaped (2 missing)")
        );
        os.work(&mut h, 8, &rm, &mut c, 1001);
        assert_eq!(c.job.phase, outfit::Phase::Applied);
        assert_eq!(c.job.pass, 1);
        assert_eq!(h.dress_at_calls.len(), 1);
        assert!(h.request_calls.is_empty());
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 8 (P8): metaped dress from 4 items, pass 2")
        );
    }

    #[test]
    fn wanted_picks_list_or_own_and_mirror() {
        let mut os = OutfitSync::new();
        let mut fold = 0u32;
        let a = list(&[(1, 2)]);
        let b = list(&[(3, 4)]);
        let mut c = Copy::default();
        assert!(os.wanted(5, &c, &mut fold).is_none());
        assert!(os.wanted(K_MIRROR_ID, &c, &mut fold).is_none());
        c.fold = 42;
        c.list = a.clone();
        assert_eq!(os.wanted(5, &c, &mut fold), Some(a.clone()));
        assert_eq!(fold, 42);
        c.use_own = true;
        c.own = b.clone();
        assert_eq!(os.wanted(5, &c, &mut fold), Some(b.clone()));
        assert_eq!(fold, 42);
        os.have_mine = true;
        os.mine = a.clone();
        os.mine_fold = 77;
        assert_eq!(os.wanted(K_MIRROR_ID, &c, &mut fold), Some(a.clone()));
        assert_eq!(fold, 77);
    }

    #[test]
    fn choose_and_allow_for_body_rules() {
        let mut h = Mock::new();
        h.slots.insert(1, 1);
        h.slots.insert(2, 0);
        h.slots.insert(3, 1);
        let l = list(&[(1, 0), (2, 0), (3, 0)]);
        let mut put = outfit::List::new();
        let mut left = 0;
        choose(&mut h, ME, &l, &mut put, &mut left, 0);
        assert_eq!(put, l);
        assert_eq!(left, 0);
        choose(&mut h, ME, &l, &mut put, &mut left, 1);
        assert_eq!(put, list(&[(1, 0), (3, 0)]));
        assert_eq!(left, 1);
        h.fits_false.insert(1);
        choose(&mut h, ME, &l, &mut put, &mut left, 2);
        assert_eq!(put, list(&[(3, 0)]));
        assert_eq!(left, 2);
        assert_eq!(h.fits_calls, vec![(ME, 1), (ME, 3)]);
        h.fits_false.clear();
        h.fits_false.insert(3);
        choose(&mut h, ME, &l, &mut put, &mut left, 2);
        assert_eq!(put, list(&[(1, 0)]));
        assert_eq!(left, 2);

        let mut h = Mock::new();
        h.outfit_allow = true;
        h.with_allow_heads();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        h.item_bodies.insert((9, 1), 0x30000);
        h.w64.insert(0x30000 + 8, 0xABCD);
        let rm = Remote {
            name: "N".to_string(),
            ..Remote::default()
        };
        os.allow_for(&mut h, 4, &rm, &list(&[(9, 1)]), 50);
        assert_eq!(h.add_body_calls, vec![0xABCD]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 4 (N): 1 new items, 1 carry a body: 1 bodies added to the game's list (1 in it, 1 added so far)")
        );
        os.allow_items(&mut h, "us", &list(&[(9, 1)]), 50);
        assert_eq!(h.add_body_calls, vec![0xABCD]);
    }

    #[test]
    fn dress_local_guards_retire_and_step_cycle() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        let items = list(&[(0xAA, 2), (0xBB, 2)]);
        assert!(os.dress_local(&mut h, ME, &items, 1000).is_ok());
        assert!(os.local_dress.active);
        assert_eq!(os.local_dress.owner, ME);
        assert_eq!(os.local_dress.list, items);
        assert_eq!(os.local_dress.job.phase, outfit::Phase::Start);
        assert_eq!(os.local_dress.job.at, 1000);
        let z = list(&[(1, 0)]);
        assert!(os.dress_local(&mut h, ME, &z, 1001).is_ok());
        assert_eq!(os.local_dress.list[0].variant, 0x44E21C90);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        assert_eq!(
            os.dress_local(&mut h, ME, &items, 1000),
            Ok(())
        );
        h.frame_entry(0x101, 0x3000, 2, 0x20000, 0, 0, 0);
        h.put_items(0x20000, &[(0xAA, 2), (0xBB, 2)]);
        h.meta_ped(ME, 0x5000, 0);
        os.meta.on_state = 1;
        os.meta.piece_state = 1;

        os.step_local_dress(&mut h, ME, 1000);
        assert_eq!(os.local_dress.job.phase, outfit::Phase::Streaming);
        assert_eq!(os.local_dress.handle, 0x100);
        assert!(os.local_dress.holding);
        assert_eq!(h.request_calls, vec![0x100]);
        assert_eq!(
            h.add_item_calls,
            vec![
                (0x100, 0xAA | (2u64 << 32)),
                (0x100, 0xBB | (2u64 << 32))
            ]
        );

        os.step_local_dress(&mut h, ME, 1100);
        assert_eq!(os.local_dress.job.phase, outfit::Phase::Loaded);
        assert_eq!(os.local_dress.req, [11, 22]);
        os.step_local_dress(&mut h, ME, 1200);
        assert_eq!(os.local_dress.job.phase, outfit::Phase::Applied);
        assert_eq!(os.local_dress.job.pass, 1);
        assert_eq!(os.local_dress.job.at, 1200);
        assert_eq!(h.apply_calls, vec![(ME, [11, 22])]);

        os.step_local_dress(&mut h, ME, 2700);
        assert!(os.local_dress.job.checked);
        assert_eq!(os.local_dress.job.last, 0);
        assert_eq!(os.local_loose.owner, ME);
        assert!(os.local_loose.pieces.is_empty());
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: us: pass 1: 0 of 2 items not on (0 refused by the game, 0 without a slot), wearing 2")
        );
        let logs = h.logs.len();
        os.step_local_dress(&mut h, ME, 9199);
        assert_eq!(h.logs.len(), logs);
        assert!(os.local_dress.holding);
        os.step_local_dress(&mut h, ME, 9200);
        assert!(!os.local_dress.holding);
        assert_eq!(os.local_dress.job.phase, outfit::Phase::Finished);
        assert_eq!(h.release_calls, vec![0x101, 0x100]);
        os.step_local_dress(&mut h, ME, 9201);
        assert!(!os.local_dress.active);
        assert_eq!(os.local_dress.owner, 0);
        assert_eq!(h.logs.len(), logs);

        let mut c = LocalDress::default();
        c.owner = ME;
        c.active = true;
        c.holding = true;
        c.handle = 0x77;
        c.job.phase = outfit::Phase::Applied;
        c.job.at = 777;
        os.local_dress = c;
        os.local_loose = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 1,
            total: 1,
            on: 0,
        };
        os.dress_local(&mut h, ME, &items, 5000).unwrap();
        assert_eq!(os.local_worn, vec![(0x77, 777)]);
        assert!(os.local_loose.pieces.is_empty());
        assert!(os.local_dress.active);
        assert_eq!(os.local_dress.job.at, 5000);

        os.local_piece.active = true;
        assert_eq!(os.dress_local(&mut h, ME, &items, 1), Err("busy"));
        os.local_piece.active = false;
        os.local_refs.state = 1;
        assert_eq!(os.dress_local(&mut h, ME, &items, 1), Err("busy"));
        os.local_refs.state = 0;
        h.invalid_peds.insert(ME);
        assert_eq!(
            os.dress_local(&mut h, ME, &items, 1),
            Err("no clothing component")
        );
        h.invalid_peds.clear();
        h.bad_parts.insert((K_CLOTHES_PART, PED_ID));
        assert_eq!(
            os.dress_local(&mut h, ME, &items, 1),
            Err("no clothing component")
        );
        h.bad_parts.clear();
        os.body = 0;
        assert_eq!(os.dress_local(&mut h, ME, &items, 1), Err("not available"));
        os.body = 1;
        os.on_state = 0;
        assert_eq!(os.dress_local(&mut h, ME, &items, 1), Err("not available"));
    }

    #[test]
    fn step_selects_players_then_peds_and_sets_turn() {
        let mut h = Mock::new();
        h.npc_outfit = true;
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        os.meta.on_state = 1;
        os.meta.piece_state = 1;
        let l1 = list(&[(0x11, 1)]);
        let l2 = list(&[(0x22, 2)]);
        let l3 = list(&[(0x33, 3)]);
        h.add_remote(1, ENTITY_PLAYER, 0x111);
        h.add_remote(2, ENTITY_PLAYER, 0x112);
        h.add_remote(3, ENTITY_PED, 0x113);
        h.ped_ids.insert(0x111, 0x60111);
        h.ped_ids.insert(0x112, 0x60112);
        h.ped_ids.insert(0x113, 0x60113);
        h.coords.insert(0x111, [10.0, 0.0, 0.0]);
        h.coords.insert(0x112, [2.0, 0.0, 0.0]);
        h.coords.insert(0x113, [1.0, 0.0, 0.0]);
        let mut c1 = Copy::default();
        c1.ped = 0x111;
        c1.list = l1.clone();
        c1.fold = outfit::fold(&l1);
        c1.dressed_fold = c1.fold;
        let mut c2 = Copy::default();
        c2.ped = 0x112;
        c2.list = l2.clone();
        c2.fold = outfit::fold(&l2);
        let mut c3 = Copy::default();
        c3.ped = 0x113;
        c3.list = l3.clone();
        c3.fold = outfit::fold(&l3);
        os.copies.insert(1, c1);
        os.copies.insert(2, c2);
        os.copies.insert(3, c3);
        os.last_read = 5000;

        os.step(&mut h, ME, 5000);
        assert_eq!(os.active, 2);
        assert!(os.active_set);
        assert!(os.copies[&2].busy);
        assert_eq!(os.copies[&2].job.phase, outfit::Phase::Streaming);
        assert_eq!(os.copies[&2].job_fold, outfit::fold(&l2));
        assert_eq!(os.copies[&2].handle, 0x100);
        assert!(os.copies[&2].holding);
        assert_eq!(h.request_calls, vec![0x100]);
        assert!(!os.copies[&1].busy);
        assert!(!os.copies[&3].busy);
        assert_eq!(os.copies[&2].waits_since, 0);

        h.request_id_result = Some([11, 22]);
        h.is_loaded = true;
        h.apply_ok = true;
        h.frame_entry(0x101, 0x3000, 1, 0x22000, 0, 0, 0);
        h.put_items(0x22000, &[(0x22, 2)]);
        os.last_read = 5100;
        os.step(&mut h, ME, 5100);
        assert_eq!(os.copies[&2].job.phase, outfit::Phase::Loaded);
        assert_eq!(os.active, 2);
        os.last_read = 5200;
        os.step(&mut h, ME, 5200);
        assert_eq!(os.copies[&2].job.phase, outfit::Phase::Applied);
        assert_eq!(os.copies[&2].job.pass, 1);
        assert!(os.active_set);
        assert_eq!(os.active, 2);

        os.last_read = 6700;
        os.step(&mut h, ME, 6700);
        assert!(os.copies[&2].job.checked);
        assert_eq!(os.copies[&2].job.last, 0);
        assert!(os.copies[&2].holding);
        assert_eq!(os.copies[&2].handle, 0x100);
        assert_eq!(os.active, 3);
        assert!(os.active_set);
        assert!(os.copies[&3].busy);
        assert_eq!(os.copies[&3].job.phase, outfit::Phase::Streaming);
        assert_eq!(os.copies[&3].job_fold, outfit::fold(&l3));
        assert_eq!(os.copies[&3].handle, 0x102);
        assert_eq!(h.request_calls, vec![0x100, 0x102]);
        assert!(!os.copies[&1].busy);
    }

    #[test]
    fn rebuild_local_paths_and_guards() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        os.meta.on_state = 1;
        h.meta_ped(ME, 0x5000, 0);
        h.frame_entry(0x100, 0x3000, 1, 0x20000, 0, 0, 0);
        h.put_items(0x20000, &[(0xAA, 2)]);
        h.rebuild_at_result = (1, 5);
        assert_eq!(os.rebuild_local(&mut h, ME), Ok(()));
        assert_eq!(h.rebuild_at_calls, vec![(0x5000, ME)]);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: our look built again as a whole: 1 items")
        );

        os.local_piece.active = true;
        assert_eq!(os.rebuild_local(&mut h, ME), Err("busy"));
        os.local_piece.active = false;
        os.local_refs.state = 1;
        assert_eq!(os.rebuild_local(&mut h, ME), Err("busy"));
        os.local_refs.state = 0;
        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            job: outfit::Dress::new(0),
            ..LocalDress::default()
        };
        assert_eq!(os.rebuild_local(&mut h, ME), Err("busy"));
        os.local_dress = LocalDress::default();
        os.local_loose = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 1,
            total: 1,
            on: 0,
        };
        assert_eq!(os.rebuild_local(&mut h, ME), Err("busy"));
        os.local_loose = Loose::default();
        h.invalid_peds.insert(ME);
        assert_eq!(os.rebuild_local(&mut h, ME), Err("no clothing component"));
        h.invalid_peds.clear();
        h.bad_parts.insert((K_CLOTHES_PART, PED_ID));
        assert_eq!(os.rebuild_local(&mut h, ME), Err("no clothing component"));
        h.bad_parts.clear();
        h.capture_ok = false;
        assert_eq!(os.rebuild_local(&mut h, ME), Err("capture failed"));
        h.capture_ok = true;
        h.frame_entry(0x101, 0x3000, 1, 0x20000, 0, 0, 0);
        h.rebuild_at_result = (0, 2);
        assert!(os.rebuild_local(&mut h, ME).is_err());
        os.meta.on_state = 0;
        assert_eq!(os.rebuild_local(&mut h, ME), Err("not available"));
        os.on_state = 0;
        assert_eq!(os.rebuild_local(&mut h, ME), Err("not available"));
    }

    #[test]
    fn reset_mode_changed_cancel_and_forget() {
        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        os.local_piece.active = true;
        os.local_refs.state = 1;
        os.local_dress = LocalDress {
            owner: ME,
            active: true,
            holding: true,
            handle: 0x55,
            ..LocalDress::default()
        };
        os.local_worn = vec![(0x66, 0)];
        os.local_loose = Loose {
            owner: ME,
            pieces: vec![LoosePiece::default()],
            started: 1,
            total: 1,
            on: 0,
        };
        os.allow_seen.insert(123);
        os.sent_fold = 99;
        os.mine_refs_sent = vec![1, 2, 3];
        let mut c = Copy::default();
        c.busy = true;
        c.holding = true;
        c.handle = 0x77;
        os.copies.insert(5, c);
        os.active = 5;
        os.active_set = true;
        os.reset(&mut h);
        assert_eq!(h.release_calls, vec![0x55, 0x66, 0x77]);
        assert!(!os.local_piece.active);
        assert_eq!(os.local_refs.state, 0);
        assert!(!os.local_dress.active);
        assert!(os.local_worn.is_empty());
        assert!(os.local_loose.pieces.is_empty());
        assert!(os.allow_seen.is_empty());
        assert_eq!(os.sent_fold, 0);
        assert!(os.mine_refs_sent.is_empty());
        assert!(os.copies.is_empty());
        assert!(!os.active_set);

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        os.meta.on_state = 0;
        h.logs.clear();
        let mut a = Copy::default();
        a.dressed_fold = 5;
        a.metaped_tried = true;
        let mut b = Copy::default();
        b.busy = true;
        b.dressed_fold = 6;
        os.copies.insert(1, a);
        os.copies.insert(2, b);
        h.outfit_mode = 2;
        os.mode_changed(&mut h);
        assert_eq!(os.copies[&1].dressed_fold, 0);
        assert!(!os.copies[&1].metaped_tried);
        assert_eq!(os.copies[&2].dressed_fold, 6);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: mode auto (outfit_mode=2, from the settings menu): 1 copies dressed again")
        );
        h.outfit_mode = 1;
        os.mode_changed(&mut h);
        assert!(h.logs.last().unwrap().starts_with("outfit: mode metaped (outfit_mode=1,"));
        h.outfit_mode = 0;
        os.mode_changed(&mut h);
        assert!(h.logs.last().unwrap().starts_with("outfit: mode pool (outfit_mode=0,"));

        let mut h = Mock::new();
        let mut os = OutfitSync::new();
        assert!(os.on(&mut h));
        h.logs.clear();
        let mut idle = Copy::default();
        os.cancel(&mut h, 1, &mut idle, "no", 10);
        assert!(h.logs.is_empty());
        let mut c = Copy::default();
        c.busy = true;
        c.holding = true;
        c.handle = 0x90;
        os.active = 1;
        os.active_set = true;
        os.cancel(&mut h, 1, &mut c, "its player left", 20);
        assert_eq!(h.release_calls, vec![0x90]);
        assert!(!c.busy);
        assert!(!c.holding);
        assert!(!os.active_set);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("outfit: player 1: dressing stopped (its player left)")
        );
        os.forget_copy(&mut h, 99, 30);
        let mut c2 = Copy::default();
        c2.busy = true;
        c2.holding = true;
        c2.handle = 0x91;
        os.copies.insert(2, c2);
        os.forget_copy(&mut h, 2, 40);
        assert!(!os.copies.contains_key(&2));
        assert_eq!(h.release_calls, vec![0x90, 0x91]);
        let mut c3 = Copy::default();
        c3.busy = true;
        c3.holding = true;
        c3.handle = 0x92;
        let mut c4 = Copy::default();
        c4.busy = true;
        c4.holding = true;
        c4.handle = 0x93;
        os.copies.insert(3, c3);
        os.copies.insert(4, c4);
        os.active = 3;
        os.active_set = true;
        os.forget_all(&mut h);
        assert!(os.copies.is_empty());
        assert!(!os.active_set);
        assert_eq!(h.release_calls, vec![0x90, 0x91, 0x92, 0x93]);
    }
}

