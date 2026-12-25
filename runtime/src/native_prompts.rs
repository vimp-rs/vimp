use std::collections::{BTreeMap, BTreeSet};

pub const K_BUILD: u32 = 1_794_606_036;
pub const K_GROUP: u32 = 0x5649_4D50;

pub const K_PROMPT_LOOKUP: u32 = 0x029E_8D30;
pub const K_GROUP_DESC: u32 = 0x0223_C1B0;
pub const K_ADD_GROUP: u32 = 0x0223_C3B0;
pub const K_STR_MAKE: u32 = 0x001B_D1F0;
pub const K_STR_FREE: u32 = 0x003C_9020;
pub const K_LOCK: u32 = 0x4B40;
pub const K_UNLOCK: u32 = 0x04D9_DAB0;
pub const K_SET_TEXT: u32 = 0x0050_8EC0;
pub const K_REBUILD: u32 = 0x0050_AC40;
pub const K_PROMPT_GROUP: u32 = 0x022D_60E0;
pub const K_MANAGER_SITE: u32 = 0x0050_4F61;
pub const K_LOCAL_PLAYER_SITE: u32 = 0x0538_9130;
pub const K_MANAGER: u32 = 0x09E2_5800;
pub const K_LOCAL_PLAYER: u32 = 0x0AB5_6E38;

pub const K_TEXT: u64 = 0xB50;
pub const K_TEXT_HASH: u64 = 0xB60;
pub const K_UI_STATE: u64 = 0xBD8;
pub const K_GROUP_ID: u64 = 0xC48;
pub const K_ATTRS: u64 = 0xC0;
pub const K_VISIBLE: u64 = 0x124;
pub const K_TYPES: u64 = 0xC60;

pub const K_ACTIVE: u64 = 0x118;
pub const K_ACTIVE_N: u64 = 0x120;
pub const K_PENDING: u64 = 0x128;
pub const K_PENDING_N: u64 = 0x130;
pub const K_MGR_LOCK: u64 = 0x1E0;

pub const K_CHECKS: [(&str, u32, &[u8]); 12] = [
    (
        "prompt lookup",
        K_PROMPT_LOOKUP,
        &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x36, 0x38, 0xED, 0xFD, 0x48, 0x85, 0xC0, 0x74, 0x1B, 0x4C,
            0x8B, 0x00, 0x48, 0x89, 0xC1, 0xBA, 0x17, 0xF0,
        ],
    ),
    (
        "group descriptor",
        K_GROUP_DESC,
        &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x38,
            0xC5, 0xF8, 0x29, 0x74, 0x24, 0x20, 0x48, 0x89,
        ],
    ),
    (
        "add group",
        K_ADD_GROUP,
        &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x38,
            0x48, 0x89, 0xCB, 0x48, 0x81, 0xC1, 0xE0, 0x01,
        ],
    ),
    (
        "string make",
        K_STR_MAKE,
        &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0xC5, 0xF8, 0x57,
            0xC0, 0xC5, 0xF8, 0x11, 0x01, 0x48, 0x85, 0xD2,
        ],
    ),
    (
        "string free",
        K_STR_FREE,
        &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x80, 0x79, 0x0F, 0x00, 0x48, 0x89, 0xCE, 0x78, 0x0D, 0x48, 0x8B,
            0x0E, 0x48, 0x85, 0xC9, 0x74, 0x05, 0xE8, 0xF5,
        ],
    ),
    (
        "lock",
        K_LOCK,
        &[
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48,
            0x8B, 0x19,
        ],
    ),
    (
        "unlock",
        K_UNLOCK,
        &[
            0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
            0xFF, 0xFF, 0x44, 0x8D, 0x48, 0xFF, 0x48, 0x89,
        ],
    ),
    (
        "set text",
        K_SET_TEXT,
        &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x81, 0xC1, 0x50, 0x0B, 0x00, 0x00, 0xE8,
            0xEC, 0x27, 0xDD, 0x01, 0x84, 0xC0, 0x74, 0x07, 0x80, 0x8E, 0x24, 0x01, 0x00, 0x00, 0x02, 0x48,
            0x89, 0xF1, 0x31, 0xD2, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xE9, 0x52, 0x1D, 0x00, 0x00,
        ],
    ),
    (
        "prompt rebuild",
        K_REBUILD,
        &[
            0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8D, 0x99, 0xB0, 0x0B, 0x00, 0x00, 0x48, 0x89,
            0xCE, 0x48, 0x89, 0xD7, 0x48, 0x89, 0xD9, 0xE8,
        ],
    ),
    ("prompt group", K_PROMPT_GROUP, &[0x89, 0x91, 0x48, 0x0C, 0x00, 0x00, 0xC3]),
    ("manager", K_MANAGER_SITE, &[0x48, 0x8B, 0x0D, 0x98, 0x08, 0x92, 0x09]),
    (
        "local player",
        K_LOCAL_PLAYER_SITE,
        &[0x48, 0x8B, 0x05, 0x01, 0xDD, 0x7C, 0x05, 0xC3],
    ),
];

pub trait Host {
    fn now(&mut self) -> u64;
    fn log(&mut self, line: &str);
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn read_u16(&mut self, addr: u64) -> Option<u16>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn write_u32(&mut self, addr: u64, value: u32) -> bool;
    fn or_byte(&mut self, addr: u64, mask: u8) -> bool;
    fn lookup(&mut self, prompt: i32) -> Option<u64>;
    fn scratch(&mut self) -> (u64, u64, u64);
    fn call_str_make(&mut self, addr: u64, out: u64, text: Option<&[u8]>) -> bool;
    fn call_build(
        &mut self,
        addr: u64,
        desc: u64,
        title: u64,
        src: u64,
        id: u32,
        mode: i32,
        owner: u64,
        flags: i32,
        distance: f32,
    ) -> bool;
    fn call_add_group(&mut self, addr: u64, mgr: u64, desc: u64) -> bool;
    fn call_str_free(&mut self, addr: u64, s: u64) -> bool;
    fn call_rebuild(&mut self, addr: u64, prompt: u64, arg: i32) -> bool;
    fn call_lock(&mut self, addr: u64) -> bool;
    fn call_unlock(&mut self, addr: u64) -> bool;
}

#[derive(Debug)]
struct Tracked {
    owner: String,
    last_key: u64,
    last_log: u64,
}

#[derive(Debug, Default)]
pub struct NativePrompts {
    base: u64,
    ready: bool,
    debug: bool,
    tracked: BTreeMap<i32, Tracked>,
    seen_labels: BTreeSet<u32>,
    last_scan: u64,
}

#[derive(Debug, Default, Clone, Copy)]
struct PromptState {
    ui: u32,
    group: u32,
    types: u32,
    text_hash: u32,
    attrs: u64,
    visible: u8,
    active: bool,
    pending: bool,
}

fn c_string(buf: &[u8; 128]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

fn read_game_string<H: Host + ?Sized>(host: &mut H, s: u64, out: &mut [u8; 128]) -> bool {
    out.fill(0);
    let mut tag = [0u8; 1];
    if !host.read_bytes(s.wrapping_add(15), &mut tag) {
        return false;
    }
    let (t, n) = if tag[0] & 0x80 != 0 {
        (s, usize::from(tag[0] & 0x7F))
    } else {
        let Some(ptr) = host.read_u64(s) else {
            return false;
        };
        let Some(len) = host.read_u16(s.wrapping_add(8)) else {
            return false;
        };
        (ptr, usize::from(len))
    };
    if t == 0 {
        return true;
    }
    let n = n.min(out.len() - 1);
    if n > 0 && !host.read_bytes(t, &mut out[..n]) {
        out.fill(0);
        return false;
    }
    out[n] = 0;
    true
}

fn list_has<H: Host + ?Sized>(
    host: &mut H,
    mgr: u64,
    list: u64,
    count: u64,
    p: u64,
) -> Result<bool, ()> {
    let items = host.read_u64(mgr.wrapping_add(list)).ok_or(())?;
    let n = host.read_u16(mgr.wrapping_add(count)).ok_or(())?;
    if items == 0 {
        return Ok(false);
    }
    for i in 0..n {
        let item = host
            .read_u64(items.wrapping_add(u64::from(i) * 8))
            .ok_or(())?;
        if item == p {
            return Ok(true);
        }
    }
    Ok(false)
}

impl NativePrompts {
    pub fn new() -> Self {
        NativePrompts::default()
    }

    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        game_base: u64,
        build: u32,
        debug: bool,
    ) -> bool {
        self.debug = debug;
        self.base = game_base;
        self.ready = false;
        if game_base == 0 {
            return false;
        }
        if build != K_BUILD {
            host.log(&format!(
                "prompts: game build {} is not {}: the scripts' prompts will not be shown",
                build, K_BUILD
            ));
            return false;
        }
        for (what, rva, want) in K_CHECKS {
            let mut have = vec![0u8; want.len()];
            if !host.read_bytes(game_base.wrapping_add(u64::from(rva)), &mut have) || have != want {
                host.log(&format!(
                    "prompts: the game's {} (+0x{:X}) is not as expected: the scripts' prompts will not be shown",
                    what, rva
                ));
                return false;
            }
        }
        self.ready = true;
        host.log(&format!(
            "prompts: ready (group 0x{:08X}{})",
            K_GROUP,
            if debug { ", debug" } else { "" }
        ));
        true
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn track<H: Host + ?Sized>(&mut self, host: &mut H, prompt: i32, owner: &str) {
        if prompt == 0 {
            return;
        }
        let entry = self.tracked.entry(prompt).or_insert_with(|| Tracked {
            owner: String::new(),
            last_key: u64::MAX,
            last_log: 0,
        });
        entry.owner = owner.to_string();
        if self.debug {
            host.log(&format!(
                "prompts: {} registered by {}{}",
                prompt,
                owner,
                if self.ready { "" } else { " (off: not shown)" }
            ));
        }
    }

    pub fn untrack(&mut self, prompt: i32) {
        self.tracked.remove(&prompt);
    }

    pub fn untrack_owner(&mut self, owner: &str) -> Vec<i32> {
        let mut out = Vec::new();
        self.tracked.retain(|&prompt, tracked| {
            if tracked.owner == owner {
                out.push(prompt);
                false
            } else {
                true
            }
        });
        out
    }

    fn set_group<H: Host + ?Sized>(&self, host: &mut H, p: u64) -> bool {
        host.write_u32(p.wrapping_add(K_GROUP_ID), K_GROUP)
    }

    fn add_group_raw<H: Host + ?Sized>(&self, host: &mut H) -> bool {
        let base = self.base;
        let Some(mgr) = host.read_u64(base.wrapping_add(u64::from(K_MANAGER))) else {
            return false;
        };
        let Some(owner) = host.read_u64(base.wrapping_add(u64::from(K_LOCAL_PLAYER))) else {
            return false;
        };
        if mgr == 0 || owner == 0 {
            return false;
        }
        let (title, src, desc) = host.scratch();
        if !host.call_str_make(base.wrapping_add(u64::from(K_STR_MAKE)), title, None) {
            return false;
        }
        if !host.call_build(
            base.wrapping_add(u64::from(K_GROUP_DESC)),
            desc,
            title,
            src,
            K_GROUP,
            2,
            owner,
            0,
            0.0,
        ) {
            return false;
        }
        if !host.call_add_group(base.wrapping_add(u64::from(K_ADD_GROUP)), mgr, desc) {
            return false;
        }
        if !host.call_str_free(
            base.wrapping_add(u64::from(K_STR_FREE)),
            desc.wrapping_add(0xE8),
        ) {
            return false;
        }
        host.call_str_free(base.wrapping_add(u64::from(K_STR_FREE)), title)
    }

    fn set_text_raw<H: Host + ?Sized>(
        &self,
        host: &mut H,
        p: u64,
        utf8: &[u8],
        hash: u32,
    ) -> bool {
        let base = self.base;
        if !host.call_str_free(
            base.wrapping_add(u64::from(K_STR_FREE)),
            p.wrapping_add(K_TEXT),
        ) {
            return false;
        }
        if !host.call_str_make(
            base.wrapping_add(u64::from(K_STR_MAKE)),
            p.wrapping_add(K_TEXT),
            Some(utf8),
        ) {
            return false;
        }
        if !host.write_u32(p.wrapping_add(K_TEXT_HASH), hash) {
            return false;
        }
        if !host.or_byte(p.wrapping_add(K_VISIBLE), 2) {
            return false;
        }
        host.call_rebuild(base.wrapping_add(u64::from(K_REBUILD)), p, 0)
    }

    pub fn set_text<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        prompt: i32,
        utf8: Option<&[u8]>,
    ) -> bool {
        if !self.ready {
            return false;
        }
        let Some(utf8) = utf8 else {
            return false;
        };
        let Some(p) = host.lookup(prompt) else {
            return false;
        };
        let capped = &utf8[..utf8.len().min(1000)];
        let len = capped
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(capped.len());
        let mut h: u32 = 2_166_136_261;
        for &b in &capped[..len] {
            h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
        }
        self.set_text_raw(host, p, &capped[..len], h | 1)
    }

    fn read_state<H: Host + ?Sized>(
        &self,
        host: &mut H,
        p: u64,
        s: &mut PromptState,
    ) -> bool {
        let Some(ui) = host.read_u32(p.wrapping_add(K_UI_STATE)) else {
            return false;
        };
        let Some(group) = host.read_u32(p.wrapping_add(K_GROUP_ID)) else {
            return false;
        };
        let Some(types) = host.read_u32(p.wrapping_add(K_TYPES)) else {
            return false;
        };
        let Some(text_hash) = host.read_u32(p.wrapping_add(K_TEXT_HASH)) else {
            return false;
        };
        let Some(attrs) = host.read_u64(p.wrapping_add(K_ATTRS)) else {
            return false;
        };
        let mut visible = [0u8; 1];
        if !host.read_bytes(p.wrapping_add(K_VISIBLE), &mut visible) {
            return false;
        }
        let Some(mgr) = host.read_u64(self.base.wrapping_add(u64::from(K_MANAGER))) else {
            return false;
        };
        let mut active = false;
        let mut pending = false;
        if mgr != 0 {
            if !host.call_lock(mgr.wrapping_add(K_MGR_LOCK)) {
                return false;
            }
            let Ok(a) = list_has(host, mgr, K_ACTIVE, K_ACTIVE_N, p) else {
                return false;
            };
            let Ok(b) = list_has(host, mgr, K_PENDING, K_PENDING_N, p) else {
                return false;
            };
            if !host.call_unlock(mgr.wrapping_add(K_MGR_LOCK)) {
                return false;
            }
            active = a;
            pending = b;
        }
        s.ui = ui;
        s.group = group;
        s.types = types;
        s.text_hash = text_hash;
        s.attrs = attrs;
        s.visible = visible[0];
        s.active = active;
        s.pending = pending;
        true
    }

    fn game_prompts<H: Host + ?Sized>(&self, host: &mut H, out: &mut [u64; 64]) -> usize {
        let Some(mgr) = host.read_u64(self.base.wrapping_add(u64::from(K_MANAGER))) else {
            return 0;
        };
        if mgr == 0 {
            return 0;
        }
        if !host.call_lock(mgr.wrapping_add(K_MGR_LOCK)) {
            return 0;
        }
        let Some(items) = host.read_u64(mgr.wrapping_add(K_ACTIVE)) else {
            return 0;
        };
        let Some(n) = host.read_u16(mgr.wrapping_add(K_ACTIVE_N)) else {
            return 0;
        };
        let mut k = 0usize;
        if items != 0 {
            let mut i: usize = 0;
            while i < usize::from(n) && k < 64 {
                let Some(item) = host
                    .read_u64(items.wrapping_add((i as u64) * 8))
                else {
                    return 0;
                };
                out[k] = item;
                k += 1;
                i += 1;
            }
        }
        if !host.call_unlock(mgr.wrapping_add(K_MGR_LOCK)) {
            return 0;
        }
        k
    }

    fn log_tracked<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        let keys: Vec<i32> = self.tracked.keys().copied().collect();
        for h in keys {
            let Some(p) = host.lookup(h) else {
                continue;
            };
            let mut s = PromptState::default();
            if !self.read_state(host, p, &mut s) {
                continue;
            }
            let mut text = [0u8; 128];
            read_game_string(host, p.wrapping_add(K_TEXT), &mut text);
            let key = (u64::from(s.ui) << 32)
                ^ u64::from(s.group)
                ^ (u64::from(s.active) << 62)
                ^ (u64::from(s.pending) << 61)
                ^ (u64::from(s.visible) << 40)
                ^ u64::from(s.text_hash);
            let Some(t) = self.tracked.get_mut(&h) else {
                continue;
            };
            if key == t.last_key && now.wrapping_sub(t.last_log) < 10_000 {
                continue;
            }
            t.last_key = key;
            t.last_log = now;
            let owner = t.owner.clone();
            host.log(&format!(
                "prompts: {} ({}) ui={}{} group=0x{:08X} active={} pending={} enabled={} visible={} types=0x{:X} text=0x{:08X} \"{}\"",
                h,
                owner,
                s.ui,
                if s.ui == 0 { " (drawn)" } else { "" },
                s.group,
                u8::from(s.active),
                u8::from(s.pending),
                s.attrs & 1,
                s.visible & 1,
                s.types,
                s.text_hash,
                c_string(&text)
            ));
        }
    }

    fn log_game_labels<H: Host + ?Sized>(&mut self, host: &mut H) {
        let mut ps = [0u64; 64];
        let n = self.game_prompts(host, &mut ps);
        for &p in ps.iter().take(n) {
            let Some(hash) = host.read_u32(p.wrapping_add(K_TEXT_HASH)) else {
                continue;
            };
            let Some(group) = host.read_u32(p.wrapping_add(K_GROUP_ID)) else {
                continue;
            };
            if hash == 0 || group == K_GROUP {
                continue;
            }
            if !self.seen_labels.insert(hash) {
                continue;
            }
            let mut text = [0u8; 128];
            read_game_string(host, p.wrapping_add(K_TEXT), &mut text);
            host.log(&format!(
                "prompts: game label 0x{:08X} \"{}\" (group 0x{:08X})",
                hash,
                c_string(&text),
                group
            ));
        }
    }

    pub fn tick<H: Host + ?Sized>(&mut self, host: &mut H) {
        if !self.ready {
            return;
        }
        let now = host.now();
        if !self.tracked.is_empty() {
            let keys: Vec<i32> = self.tracked.keys().copied().collect();
            for h in keys {
                let ok = match host.lookup(h) {
                    Some(p) => self.set_group(host, p),
                    None => false,
                };
                if !ok {
                    if self.debug {
                        let owner = self
                            .tracked
                            .get(&h)
                            .map(|t| t.owner.clone())
                            .unwrap_or_default();
                        host.log(&format!("prompts: {} ({}) is gone", h, owner));
                    }
                    self.tracked.remove(&h);
                }
            }
            if !self.tracked.is_empty() && !self.add_group_raw(host) {
                host.log("prompts: adding the group failed: the scripts' prompts are off");
                self.ready = false;
                return;
            }
        }
        if self.debug {
            self.log_tracked(host, now);
            if now.wrapping_sub(self.last_scan) > 500 {
                self.last_scan = now;
                self.log_game_labels(host);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: u64 = 0x1_4000_0000;
    const PROMPT: u64 = 0x2_0000_0000;
    const PROMPT2: u64 = 0x2_0000_1000;
    const MGR: u64 = 0x3_0000_0000;
    const ACTIVE_LIST: u64 = 0x4_0000_0000;
    const PENDING_LIST: u64 = 0x4_0001_0000;
    const TITLE: u64 = 0x5_0000_0000;
    const SRC: u64 = 0x5_0000_0100;
    const DESC: u64 = 0x5_0000_0200;
    const OWNER: u64 = 0x6_0000_0000;
    const TEXT_A: u64 = 0x7_0000_0000;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        bad_writes: Vec<(u64, u64)>,
        lookups: BTreeMap<i32, u64>,
        calls: Vec<String>,
        logs: Vec<String>,
        reads: usize,
        read_addrs: Vec<u64>,
        now: u64,
        lock_fail: bool,
        unlock_fail: bool,
        make_fail: bool,
        build_fail: bool,
        add_fail: bool,
        free_fail_at: Option<u64>,
        rebuild_fail: bool,
    }

    impl Mock {
        fn new() -> Self {
            let mut m = Mock {
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                bad_writes: Vec::new(),
                lookups: BTreeMap::new(),
                calls: Vec::new(),
                logs: Vec::new(),
                reads: 0,
                read_addrs: Vec::new(),
                now: 0,
                lock_fail: false,
                unlock_fail: false,
                make_fail: false,
                build_fail: false,
                add_fail: false,
                free_fail_at: None,
                rebuild_fail: false,
            };
            for (_, rva, bytes) in K_CHECKS {
                m.put_bytes(IMAGE + u64::from(rva), bytes);
            }
            m.put_u64(IMAGE + u64::from(K_MANAGER), MGR);
            m.put_u64(IMAGE + u64::from(K_LOCAL_PLAYER), OWNER);
            m.put_u64(MGR + K_ACTIVE, ACTIVE_LIST);
            m.put_u64(MGR + K_PENDING, PENDING_LIST);
            m
        }

        fn put_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u16(&mut self, addr: u64, value: u16) {
            self.put_bytes(addr, &value.to_le_bytes());
        }

        fn put_u32(&mut self, addr: u64, value: u32) {
            self.put_bytes(addr, &value.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, value: u64) {
            self.put_bytes(addr, &value.to_le_bytes());
        }

        fn fetch_u8(&self, addr: u64) -> u8 {
            self.mem.get(&addr).copied().unwrap_or(0)
        }

        fn fetch_u32(&self, addr: u64) -> u32 {
            let mut b = [0u8; 4];
            for (i, v) in b.iter_mut().enumerate() {
                *v = self.fetch_u8(addr.wrapping_add(i as u64));
            }
            u32::from_le_bytes(b)
        }

        fn block_read(&mut self, addr: u64, len: u64) {
            self.bad_reads.push((addr, addr.saturating_add(len)));
        }

        fn block_write(&mut self, addr: u64, len: u64) {
            self.bad_writes.push((addr, addr.saturating_add(len)));
        }

        fn blocked_in(ranges: &[(u64, u64)], addr: u64, len: u64) -> bool {
            let end = addr.saturating_add(len);
            ranges.iter().any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn blocked_read(&self, addr: u64, len: u64) -> bool {
            Self::blocked_in(&self.bad_reads, addr, len)
        }

        fn blocked_write(&self, addr: u64, len: u64) -> bool {
            Self::blocked_in(&self.bad_writes, addr, len)
        }
    }

    impl Host for Mock {
        fn now(&mut self) -> u64 {
            self.now
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.reads += 1;
            self.read_addrs.push(addr);
            if self.blocked_read(addr, out.len() as u64) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self.mem.get(&addr.wrapping_add(i as u64)).copied().unwrap_or(0);
            }
            true
        }

        fn read_u16(&mut self, addr: u64) -> Option<u16> {
            let mut b = [0u8; 2];
            if !self.read_bytes(addr, &mut b) {
                return None;
            }
            Some(u16::from_le_bytes(b))
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            let mut b = [0u8; 4];
            if !self.read_bytes(addr, &mut b) {
                return None;
            }
            Some(u32::from_le_bytes(b))
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            let mut b = [0u8; 8];
            if !self.read_bytes(addr, &mut b) {
                return None;
            }
            Some(u64::from_le_bytes(b))
        }

        fn write_u32(&mut self, addr: u64, value: u32) -> bool {
            let ok = !self.blocked_write(addr, 4);
            self.calls.push(format!(
                "w32 {:X} {:08X}{}",
                addr,
                value,
                if ok { "" } else { " fail" }
            ));
            if ok {
                self.put_bytes(addr, &value.to_le_bytes());
            }
            ok
        }

        fn or_byte(&mut self, addr: u64, mask: u8) -> bool {
            let ok = !self.blocked_read(addr, 1) && !self.blocked_write(addr, 1);
            self.calls.push(format!(
                "or8 {:X} {:02X}{}",
                addr,
                mask,
                if ok { "" } else { " fail" }
            ));
            if ok {
                let v = self.fetch_u8(addr) | mask;
                self.mem.insert(addr, v);
            }
            ok
        }

        fn lookup(&mut self, prompt: i32) -> Option<u64> {
            let found = self.lookups.get(&prompt).copied();
            self.calls.push(match found {
                Some(p) => format!("lookup {} -> {:X}", prompt, p),
                None => format!("lookup {} -> null", prompt),
            });
            found
        }

        fn scratch(&mut self) -> (u64, u64, u64) {
            self.calls.push("scratch".to_string());
            (TITLE, SRC, DESC)
        }

        fn call_str_make(&mut self, addr: u64, out: u64, text: Option<&[u8]>) -> bool {
            let repr = match text {
                None => "null".to_string(),
                Some(b) => format!(
                    "Some({:?})",
                    String::from_utf8_lossy(b).into_owned()
                ),
            };
            self.calls
                .push(format!("make {:X} {:X} {}", addr, out, repr));
            !self.make_fail
        }

        fn call_build(
            &mut self,
            addr: u64,
            desc: u64,
            title: u64,
            src: u64,
            id: u32,
            mode: i32,
            owner: u64,
            flags: i32,
            distance: f32,
        ) -> bool {
            self.calls.push(format!(
                "build {:X} desc={:X} title={:X} src={:X} id={:X} mode={} owner={:X} flags={} dist={}",
                addr, desc, title, src, id, mode, owner, flags, distance
            ));
            !self.build_fail
        }

        fn call_add_group(&mut self, addr: u64, mgr: u64, desc: u64) -> bool {
            self.calls
                .push(format!("add {:X} {:X} {:X}", addr, mgr, desc));
            !self.add_fail
        }

        fn call_str_free(&mut self, addr: u64, s: u64) -> bool {
            self.calls.push(format!("free {:X} {:X}", addr, s));
            self.free_fail_at != Some(s)
        }

        fn call_rebuild(&mut self, addr: u64, prompt: u64, arg: i32) -> bool {
            self.calls
                .push(format!("rebuild {:X} {:X} {}", addr, prompt, arg));
            !self.rebuild_fail
        }

        fn call_lock(&mut self, addr: u64) -> bool {
            self.calls.push(format!("lock {:X}", addr));
            !self.lock_fail
        }

        fn call_unlock(&mut self, addr: u64) -> bool {
            self.calls.push(format!("unlock {:X}", addr));
            !self.unlock_fail
        }
    }

    fn ready(debug: bool) -> (Mock, NativePrompts) {
        let mut m = Mock::new();
        let mut np = NativePrompts::new();
        assert!(np.init(&mut m, IMAGE, K_BUILD, debug));
        m.logs.clear();
        m.calls.clear();
        (m, np)
    }

    fn set_prompt(m: &mut Mock, p: u64) {
        m.put_u32(p + K_UI_STATE, 0);
        m.put_u32(p + K_GROUP_ID, 0);
        m.put_u32(p + K_TYPES, 0);
        m.put_u32(p + K_TEXT_HASH, 0);
        m.put_u64(p + K_ATTRS, 0);
        m.put_bytes(p + K_VISIBLE, &[0]);
        m.put_bytes(p + K_TEXT, &[0u8; 16]);
    }

    fn set_inline_text(m: &mut Mock, p: u64, text: &str) {
        let b = text.as_bytes();
        assert!(b.len() < 16);
        m.put_bytes(p + K_TEXT, b);
        m.put_bytes(p + K_TEXT + b.len() as u64, &[0]);
        m.put_bytes(p + K_TEXT + 15, &[0x80 | (b.len() as u8)]);
    }

    fn set_long_text(m: &mut Mock, p: u64, at: u64, text: &str) {
        m.put_u64(p + K_TEXT, at);
        m.put_u16(p + K_TEXT + 8, text.len() as u16);
        m.put_bytes(p + K_TEXT + 15, &[0]);
        m.put_bytes(at, text.as_bytes());
    }

    fn set_active(m: &mut Mock, items: &[u64]) {
        m.put_u64(MGR + K_ACTIVE, ACTIVE_LIST);
        for (i, p) in items.iter().enumerate() {
            m.put_u64(ACTIVE_LIST + (i as u64) * 8, *p);
        }
        m.put_u16(MGR + K_ACTIVE_N, items.len() as u16);
    }

    fn set_pending(m: &mut Mock, items: &[u64]) {
        m.put_u64(MGR + K_PENDING, PENDING_LIST);
        for (i, p) in items.iter().enumerate() {
            m.put_u64(PENDING_LIST + (i as u64) * 8, *p);
        }
        m.put_u16(MGR + K_PENDING_N, items.len() as u16);
    }

    fn tracked(m: &mut Mock, np: &mut NativePrompts, prompt: i32, p: u64, owner: &str) {
        set_prompt(m, p);
        np.track(m, prompt, owner);
        m.lookups.insert(prompt, p);
    }

    #[test]
    fn constants_and_checks_match_client_tables() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_GROUP, 0x5649_4D50);
        assert_eq!(K_PROMPT_LOOKUP, 0x029E_8D30);
        assert_eq!(K_GROUP_DESC, 0x0223_C1B0);
        assert_eq!(K_ADD_GROUP, 0x0223_C3B0);
        assert_eq!(K_STR_MAKE, 0x001B_D1F0);
        assert_eq!(K_STR_FREE, 0x003C_9020);
        assert_eq!(K_LOCK, 0x4B40);
        assert_eq!(K_UNLOCK, 0x04D9_DAB0);
        assert_eq!(K_SET_TEXT, 0x0050_8EC0);
        assert_eq!(K_REBUILD, 0x0050_AC40);
        assert_eq!(K_PROMPT_GROUP, 0x022D_60E0);
        assert_eq!(K_MANAGER_SITE, 0x0050_4F61);
        assert_eq!(K_LOCAL_PLAYER_SITE, 0x0538_9130);
        assert_eq!(K_MANAGER, 0x09E2_5800);
        assert_eq!(K_LOCAL_PLAYER, 0x0AB5_6E38);
        assert_eq!(K_TEXT, 0xB50);
        assert_eq!(K_TEXT_HASH, 0xB60);
        assert_eq!(K_UI_STATE, 0xBD8);
        assert_eq!(K_GROUP_ID, 0xC48);
        assert_eq!(K_ATTRS, 0xC0);
        assert_eq!(K_VISIBLE, 0x124);
        assert_eq!(K_TYPES, 0xC60);
        assert_eq!(K_ACTIVE, 0x118);
        assert_eq!(K_ACTIVE_N, 0x120);
        assert_eq!(K_PENDING, 0x128);
        assert_eq!(K_PENDING_N, 0x130);
        assert_eq!(K_MGR_LOCK, 0x1E0);
        let names: Vec<&str> = K_CHECKS.iter().map(|c| c.0).collect();
        assert_eq!(
            names,
            vec![
                "prompt lookup",
                "group descriptor",
                "add group",
                "string make",
                "string free",
                "lock",
                "unlock",
                "set text",
                "prompt rebuild",
                "prompt group",
                "manager",
                "local player",
            ]
        );
        let lens: Vec<usize> = K_CHECKS.iter().map(|c| c.2.len()).collect();
        assert_eq!(lens, vec![24, 24, 24, 24, 24, 18, 24, 46, 24, 7, 7, 8]);
        assert_eq!(K_CHECKS[0].1, K_PROMPT_LOOKUP);
        assert_eq!(K_CHECKS[1].1, K_GROUP_DESC);
        assert_eq!(K_CHECKS[2].1, K_ADD_GROUP);
        assert_eq!(K_CHECKS[3].1, K_STR_MAKE);
        assert_eq!(K_CHECKS[4].1, K_STR_FREE);
        assert_eq!(K_CHECKS[5].1, K_LOCK);
        assert_eq!(K_CHECKS[6].1, K_UNLOCK);
        assert_eq!(K_CHECKS[7].1, K_SET_TEXT);
        assert_eq!(K_CHECKS[8].1, K_REBUILD);
        assert_eq!(K_CHECKS[9].1, K_PROMPT_GROUP);
        assert_eq!(K_CHECKS[10].1, K_MANAGER_SITE);
        assert_eq!(K_CHECKS[11].1, K_LOCAL_PLAYER_SITE);
        let np = NativePrompts::new();
        assert!(!np.ready());
    }

    #[test]
    fn init_checks_base_build_and_every_site() {
        let mut np = NativePrompts::new();
        let mut m = Mock::new();
        assert!(!np.init(&mut m, 0, K_BUILD, false));
        assert!(m.logs.is_empty());
        assert_eq!(m.reads, 0);
        assert!(!np.ready());

        let mut m = Mock::new();
        assert!(!np.init(&mut m, IMAGE, K_BUILD.wrapping_add(7), false));
        assert_eq!(
            m.logs,
            vec![format!(
                "prompts: game build {} is not {}: the scripts' prompts will not be shown",
                K_BUILD.wrapping_add(7),
                K_BUILD
            )]
        );
        assert_eq!(m.reads, 0);
        assert!(!np.ready());

        for (i, (what, rva, bytes)) in K_CHECKS.iter().enumerate() {
            let mut m = Mock::new();
            let addr = IMAGE + u64::from(*rva);
            let last = addr + (bytes.len() as u64) - 1;
            let old = m.fetch_u8(last);
            m.mem.insert(last, old ^ 0x01);
            let mut np = NativePrompts::new();
            assert!(!np.init(&mut m, IMAGE, K_BUILD, true), "{what}");
            assert_eq!(
                m.logs,
                vec![format!(
                    "prompts: the game's {} (+0x{:X}) is not as expected: the scripts' prompts will not be shown",
                    what, rva
                )]
            );
            assert_eq!(m.reads, i + 1);
            assert!(!np.ready());
        }

        let mut m = Mock::new();
        m.block_read(IMAGE + u64::from(K_GROUP_DESC), 3);
        let mut np = NativePrompts::new();
        assert!(!np.init(&mut m, IMAGE, K_BUILD, false));
        assert_eq!(
            m.logs,
            vec!["prompts: the game's group descriptor (+0x223C1B0) is not as expected: the scripts' prompts will not be shown"]
        );
        assert_eq!(m.reads, 2);

        let mut m = Mock::new();
        let mut np = NativePrompts::new();
        assert!(np.init(&mut m, IMAGE, K_BUILD, false));
        assert!(np.ready());
        assert_eq!(m.reads, 12);
        assert_eq!(m.logs, vec!["prompts: ready (group 0x56494D50)"]);
        assert!(m.calls.is_empty());

        let mut m = Mock::new();
        assert!(np.init(&mut m, IMAGE, K_BUILD, true));
        assert!(np.ready());
        assert_eq!(m.logs, vec!["prompts: ready (group 0x56494D50, debug)"]);

        let mut m = Mock::new();
        assert!(!np.init(&mut m, IMAGE, K_BUILD.wrapping_add(1), true));
        assert!(!np.ready());
        m.logs.clear();
        assert!(np.init(&mut m, IMAGE, K_BUILD, false));
        assert!(np.ready());
        assert_eq!(m.logs, vec!["prompts: ready (group 0x56494D50)"]);
    }

    #[test]
    fn track_untrack_and_untrack_owner_rules() {
        let mut m = Mock::new();
        let mut np = NativePrompts::new();
        assert!(!np.init(&mut m, 0, K_BUILD, true));
        m.logs.clear();
        np.track(&mut m, 0, "res");
        assert!(m.logs.is_empty());
        assert!(np.tracked.is_empty());
        np.track(&mut m, 4, "res");
        assert_eq!(m.logs, vec!["prompts: 4 registered by res (off: not shown)"]);
        assert_eq!(np.tracked.get(&4).map(|t| t.owner.as_str()), Some("res"));

        let (mut m, mut np) = ready(true);
        np.track(&mut m, 5, "a");
        np.track(&mut m, 7, "b");
        np.track(&mut m, 3, "a");
        assert_eq!(
            m.logs,
            vec![
                "prompts: 5 registered by a",
                "prompts: 7 registered by b",
                "prompts: 3 registered by a",
            ]
        );
        m.logs.clear();
        let owners = np.untrack_owner("a");
        assert_eq!(owners, vec![3, 5]);
        assert!(m.logs.is_empty());
        assert_eq!(np.tracked.len(), 1);
        assert!(np.tracked.contains_key(&7));
        assert!(np.untrack_owner("missing").is_empty());
        np.untrack(7);
        assert!(np.tracked.is_empty());
        np.untrack(99);
        np.untrack(0);

        let (mut m, mut np) = ready(false);
        np.track(&mut m, 5, "old");
        {
            let t = np.tracked.get_mut(&5).unwrap();
            t.last_key = 123;
            t.last_log = 456;
        }
        np.track(&mut m, 5, "new");
        assert!(m.logs.is_empty());
        let t = np.tracked.get(&5).unwrap();
        assert_eq!(t.owner, "new");
        assert_eq!(t.last_key, 123);
        assert_eq!(t.last_log, 456);
        assert_eq!(np.untrack_owner("new"), vec![5]);
        assert!(np.tracked.is_empty());
    }

    fn fnv(bytes: &[u8]) -> u32 {
        let mut h: u32 = 2_166_136_261;
        for &b in bytes {
            h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
        }
        h
    }

    #[test]
    fn set_text_checks_ready_lookup_and_writes_hashed_text() {
        let mut m = Mock::new();
        let mut np = NativePrompts::new();
        assert!(!np.set_text(&mut m, 5, Some(b"x")));
        assert!(m.calls.is_empty());

        let (mut m, mut np) = ready(false);
        assert!(!np.set_text(&mut m, 5, None));
        assert!(m.calls.is_empty());
        assert!(!np.set_text(&mut m, 5, Some(b"x")));
        assert_eq!(m.calls, vec!["lookup 5 -> null"]);

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x01]);
        m.lookups.insert(5, PROMPT);
        assert!(np.set_text(&mut m, 5, Some(b"Garage")));
        let h = fnv(b"Garage") | 1;
        assert_eq!(h, (fnv(b"Garage") | 1));
        assert_eq!(
            m.calls,
            vec![
                format!("lookup 5 -> {:X}", PROMPT),
                format!("free {:X} {:X}", IMAGE + u64::from(K_STR_FREE), PROMPT + K_TEXT),
                format!(
                    "make {:X} {:X} Some(\"Garage\")",
                    IMAGE + u64::from(K_STR_MAKE),
                    PROMPT + K_TEXT
                ),
                format!("w32 {:X} {:08X}", PROMPT + K_TEXT_HASH, h),
                format!("or8 {:X} 02", PROMPT + K_VISIBLE),
                format!("rebuild {:X} {:X} 0", IMAGE + u64::from(K_REBUILD), PROMPT),
            ]
        );
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), h);
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0x03);

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0xFE]);
        m.lookups.insert(1, PROMPT);
        assert!(np.set_text(&mut m, 1, Some(b"")));
        assert_eq!(fnv(b"") | 1, 0x811C_9DC5);
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), 0x811C_9DC5);
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0xFE);
        assert_eq!(m.calls[2], format!("make {:X} {:X} Some(\"\")", IMAGE + u64::from(K_STR_MAKE), PROMPT + K_TEXT));

        assert_eq!(fnv(b"a") | 1, 0xE40C_292D);
        assert_eq!(fnv(b"foobar") | 1, 0xBF9C_F969);
        assert!(np.set_text(&mut m, 1, Some(b"a")));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), 0xE40C_292D);
        assert!(np.set_text(&mut m, 1, Some(b"foobar")));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), 0xBF9C_F969);
    }

    #[test]
    fn set_text_stops_at_nul_and_caps_at_1000_bytes() {
        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.lookups.insert(5, PROMPT);
        m.calls.clear();
        assert!(np.set_text(&mut m, 5, Some(b"ab\0cd")));
        assert_eq!(
            m.calls[2],
            format!("make {:X} {:X} Some(\"ab\")", IMAGE + u64::from(K_STR_MAKE), PROMPT + K_TEXT)
        );
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(b"ab") | 1);

        let thousand = vec![b'x'; 1000];
        let mut thousand_one = vec![b'x'; 1001];
        thousand_one[1000] = b'y';
        m.calls.clear();
        assert!(np.set_text(&mut m, 5, Some(&thousand)));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(&thousand) | 1);
        let expected = format!(
            "make {:X} {:X} Some(\"{}\")",
            IMAGE + u64::from(K_STR_MAKE),
            PROMPT + K_TEXT,
            "x".repeat(1000)
        );
        assert_eq!(m.calls[2], expected);
        m.calls.clear();
        assert!(np.set_text(&mut m, 5, Some(&thousand_one)));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(&thousand) | 1);
        assert_eq!(m.calls[2], expected);

        m.calls.clear();
        let raw = [0xFFu8, 0xFE, b'A'];
        assert!(np.set_text(&mut m, 5, Some(&raw)));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(&raw) | 1);
        assert_eq!(m.calls.len(), 6);

        let mut with_nul_early = vec![b'z'; 1001];
        with_nul_early[0] = 0;
        m.calls.clear();
        assert!(np.set_text(&mut m, 5, Some(&with_nul_early)));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(b"") | 1);
        assert_eq!(
            m.calls[2],
            format!("make {:X} {:X} Some(\"\")", IMAGE + u64::from(K_STR_MAKE), PROMPT + K_TEXT)
        );
    }

    #[test]
    fn set_text_each_raw_fault_stops_the_rest() {
        let base_free = format!("free {:X} {:X}", IMAGE + u64::from(K_STR_FREE), PROMPT + K_TEXT);
        let base_make = format!(
            "make {:X} {:X} Some(\"ok\")",
            IMAGE + u64::from(K_STR_MAKE),
            PROMPT + K_TEXT
        );

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x01]);
        m.lookups.insert(5, PROMPT);
        m.free_fail_at = Some(PROMPT + K_TEXT);
        assert!(!np.set_text(&mut m, 5, Some(b"ok")));
        assert_eq!(m.calls, vec![format!("lookup 5 -> {:X}", PROMPT), base_free.clone()]);
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), 0);
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0x01);

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x01]);
        m.lookups.insert(5, PROMPT);
        m.make_fail = true;
        assert!(!np.set_text(&mut m, 5, Some(b"ok")));
        assert_eq!(
            m.calls,
            vec![format!("lookup 5 -> {:X}", PROMPT), base_free.clone(), base_make.clone()]
        );
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), 0);
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0x01);

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x01]);
        m.lookups.insert(5, PROMPT);
        m.block_write(PROMPT + K_TEXT_HASH, 4);
        assert!(!np.set_text(&mut m, 5, Some(b"ok")));
        assert_eq!(m.calls.len(), 4);
        assert_eq!(m.calls[3], format!("w32 {:X} {:08X} fail", PROMPT + K_TEXT_HASH, fnv(b"ok") | 1));
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0x01);

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x01]);
        m.lookups.insert(5, PROMPT);
        m.block_write(PROMPT + K_VISIBLE, 1);
        assert!(!np.set_text(&mut m, 5, Some(b"ok")));
        assert_eq!(m.calls.len(), 5);
        assert_eq!(m.calls[4], format!("or8 {:X} 02 fail", PROMPT + K_VISIBLE));
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(b"ok") | 1);
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0x01);

        let (mut m, mut np) = ready(false);
        set_prompt(&mut m, PROMPT);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x01]);
        m.lookups.insert(5, PROMPT);
        m.rebuild_fail = true;
        assert!(!np.set_text(&mut m, 5, Some(b"ok")));
        assert_eq!(m.calls.len(), 6);
        assert_eq!(
            m.calls[5],
            format!("rebuild {:X} {:X} 0", IMAGE + u64::from(K_REBUILD), PROMPT)
        );
        assert_eq!(m.fetch_u32(PROMPT + K_TEXT_HASH), fnv(b"ok") | 1);
        assert_eq!(m.fetch_u8(PROMPT + K_VISIBLE), 0x03);
    }

    fn add_calls() -> Vec<String> {
        vec![
            "scratch".to_string(),
            format!("make {:X} {:X} null", IMAGE + u64::from(K_STR_MAKE), TITLE),
            format!(
                "build {:X} desc={:X} title={:X} src={:X} id={:X} mode=2 owner={:X} flags=0 dist=0",
                IMAGE + u64::from(K_GROUP_DESC),
                DESC,
                TITLE,
                SRC,
                K_GROUP,
                OWNER
            ),
            format!(
                "add {:X} {:X} {:X}",
                IMAGE + u64::from(K_ADD_GROUP),
                MGR,
                DESC
            ),
            format!("free {:X} {:X}", IMAGE + u64::from(K_STR_FREE), DESC + 0xE8),
            format!("free {:X} {:X}", IMAGE + u64::from(K_STR_FREE), TITLE),
        ]
    }

    #[test]
    fn tick_sets_group_and_adds_the_group_each_frame() {
        let mut m = Mock::new();
        let mut np = NativePrompts::new();
        np.tick(&mut m);
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        tracked(&mut m, &mut np, 9, PROMPT2, "other");
        m.calls.clear();
        m.logs.clear();
        np.tick(&mut m);
        assert_eq!(np.tracked.len(), 2);
        assert!(m.logs.is_empty());
        assert_eq!(m.fetch_u32(PROMPT + K_GROUP_ID), K_GROUP);
        assert_eq!(m.fetch_u32(PROMPT2 + K_GROUP_ID), K_GROUP);
        let mut want = vec![
            format!("lookup 5 -> {:X}", PROMPT),
            format!("w32 {:X} {:08X}", PROMPT + K_GROUP_ID, K_GROUP),
            format!("lookup 9 -> {:X}", PROMPT2),
            format!("w32 {:X} {:08X}", PROMPT2 + K_GROUP_ID, K_GROUP),
        ];
        want.extend(add_calls());
        assert_eq!(m.calls, want);

        m.calls.clear();
        np.tick(&mut m);
        assert_eq!(m.calls, want);
    }

    #[test]
    fn tick_erases_missing_or_unwritable_prompts() {
        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "gone");
        tracked(&mut m, &mut np, 9, PROMPT2, "kept");
        m.lookups.remove(&5);
        m.calls.clear();
        np.tick(&mut m);
        assert_eq!(np.tracked.len(), 1);
        assert!(np.tracked.contains_key(&9));
        let mut want = vec![
            "lookup 5 -> null".to_string(),
            format!("lookup 9 -> {:X}", PROMPT2),
            format!("w32 {:X} {:08X}", PROMPT2 + K_GROUP_ID, K_GROUP),
        ];
        want.extend(add_calls());
        assert_eq!(m.calls, want);
        assert!(m.logs.is_empty());

        let (mut m, mut np) = ready(true);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.logs.clear();
        m.block_write(PROMPT + K_GROUP_ID, 4);
        np.tick(&mut m);
        assert!(np.tracked.is_empty());
        assert_eq!(
            m.calls,
            vec![
                format!("lookup 5 -> {:X}", PROMPT),
                format!("w32 {:X} {:08X} fail", PROMPT + K_GROUP_ID, K_GROUP),
            ]
        );
        assert_eq!(m.logs, vec!["prompts: 5 (res) is gone"]);
        m.calls.clear();
        m.logs.clear();
        m.now = 100;
        np.tick(&mut m);
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.lookups.remove(&5);
        np.tick(&mut m);
        assert!(np.tracked.is_empty());
        assert_eq!(m.calls, vec!["lookup 5 -> null".to_string()]);
        assert!(m.logs.is_empty());
    }

    #[test]
    fn tick_add_group_failures_turn_prompts_off() {
        let prefix = |m: &Mock| {
            let _ = m;
            vec![
                format!("lookup 5 -> {:X}", PROMPT),
                format!("w32 {:X} {:08X}", PROMPT + K_GROUP_ID, K_GROUP),
            ]
        };
        let fail_log = "prompts: adding the group failed: the scripts' prompts are off";

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.logs.clear();
        m.put_u64(IMAGE + u64::from(K_LOCAL_PLAYER), 0);
        np.tick(&mut m);
        assert!(!np.ready());
        assert_eq!(m.calls, prefix(&m));
        assert_eq!(m.logs, vec![fail_log]);
        let calls = m.calls.len();
        m.now = 2000;
        np.tick(&mut m);
        assert_eq!(m.calls.len(), calls);
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.put_u64(IMAGE + u64::from(K_MANAGER), 0);
        np.tick(&mut m);
        assert!(!np.ready());
        assert_eq!(m.calls, prefix(&m));
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.block_read(IMAGE + u64::from(K_MANAGER), 8);
        np.tick(&mut m);
        assert!(!np.ready());
        assert_eq!(m.calls, prefix(&m));
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.block_read(IMAGE + u64::from(K_LOCAL_PLAYER), 8);
        np.tick(&mut m);
        assert!(!np.ready());
        assert_eq!(m.calls, prefix(&m));
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.make_fail = true;
        np.tick(&mut m);
        assert!(!np.ready());
        let mut want = prefix(&m);
        want.push("scratch".to_string());
        want.push(format!("make {:X} {:X} null", IMAGE + u64::from(K_STR_MAKE), TITLE));
        assert_eq!(m.calls, want);
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.build_fail = true;
        np.tick(&mut m);
        assert!(!np.ready());
        let mut want = prefix(&m);
        want.extend(add_calls().into_iter().take(3));
        assert_eq!(m.calls, want);
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.add_fail = true;
        np.tick(&mut m);
        assert!(!np.ready());
        let mut want = prefix(&m);
        want.extend(add_calls().into_iter().take(4));
        assert_eq!(m.calls, want);
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.free_fail_at = Some(DESC + 0xE8);
        np.tick(&mut m);
        assert!(!np.ready());
        let mut want = prefix(&m);
        want.extend(add_calls().into_iter().take(5));
        assert_eq!(m.calls, want);
        assert_eq!(m.logs, vec![fail_log]);

        let (mut m, mut np) = ready(false);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.calls.clear();
        m.free_fail_at = Some(TITLE);
        np.tick(&mut m);
        assert!(!np.ready());
        let mut want = prefix(&m);
        want.extend(add_calls());
        assert_eq!(m.calls, want);
        assert_eq!(m.logs, vec![fail_log]);
    }

    #[test]
    fn debug_tracked_logs_state_and_throttles() {
        let (mut m, mut np) = ready(true);
        tracked(&mut m, &mut np, 5, PROMPT, "res");
        m.put_u32(PROMPT + K_UI_STATE, 0);
        m.put_u32(PROMPT + K_TYPES, 0xAB);
        m.put_u32(PROMPT + K_TEXT_HASH, 0xDEAD_BEEF);
        m.put_u64(PROMPT + K_ATTRS, 3);
        m.put_bytes(PROMPT + K_VISIBLE, &[1]);
        set_inline_text(&mut m, PROMPT, "Press E");
        set_active(&mut m, &[PROMPT]);
        m.now = 1000;
        m.calls.clear();
        m.logs.clear();
        np.tick(&mut m);
        let mut want = vec![
            format!("lookup 5 -> {:X}", PROMPT),
            format!("w32 {:X} {:08X}", PROMPT + K_GROUP_ID, K_GROUP),
        ];
        want.extend(add_calls());
        want.push(format!("lookup 5 -> {:X}", PROMPT));
        want.push(format!("lock {:X}", MGR + K_MGR_LOCK));
        want.push(format!("unlock {:X}", MGR + K_MGR_LOCK));
        want.push(format!("lock {:X}", MGR + K_MGR_LOCK));
        want.push(format!("unlock {:X}", MGR + K_MGR_LOCK));
        assert_eq!(m.calls, want);
        let line = "prompts: 5 (res) ui=0 (drawn) group=0x56494D50 active=1 pending=0 enabled=1 visible=1 types=0xAB text=0xDEADBEEF \"Press E\"".to_string();
        assert_eq!(m.logs, vec![line]);

        m.calls.clear();
        m.logs.clear();
        m.now = 1500;
        np.tick(&mut m);
        let mut want2 = vec![
            format!("lookup 5 -> {:X}", PROMPT),
            format!("w32 {:X} {:08X}", PROMPT + K_GROUP_ID, K_GROUP),
        ];
        want2.extend(add_calls());
        want2.push(format!("lookup 5 -> {:X}", PROMPT));
        want2.push(format!("lock {:X}", MGR + K_MGR_LOCK));
        want2.push(format!("unlock {:X}", MGR + K_MGR_LOCK));
        assert_eq!(m.calls, want2);
        assert!(m.logs.is_empty());

        m.calls.clear();
        m.put_u32(PROMPT + K_UI_STATE, 5);
        m.now = 1600;
        np.tick(&mut m);
        let changed = "prompts: 5 (res) ui=5 group=0x56494D50 active=1 pending=0 enabled=1 visible=1 types=0xAB text=0xDEADBEEF \"Press E\"".to_string();
        assert_eq!(m.logs, vec![changed.clone()]);
        assert_eq!(m.calls.len(), 13);
        assert_eq!(m.calls[9], format!("lock {:X}", MGR + K_MGR_LOCK));
        assert_eq!(m.calls[10], format!("unlock {:X}", MGR + K_MGR_LOCK));
        assert_eq!(m.calls[11], format!("lock {:X}", MGR + K_MGR_LOCK));
        assert_eq!(m.calls[12], format!("unlock {:X}", MGR + K_MGR_LOCK));

        m.logs.clear();
        m.now = 11_599;
        np.tick(&mut m);
        assert!(m.logs.is_empty());

        m.logs.clear();
        m.now = 11_600;
        np.tick(&mut m);
        assert_eq!(m.logs, vec![changed.clone()]);

        m.logs.clear();
        m.put_bytes(PROMPT + K_VISIBLE, &[3]);
        m.now = 11_700;
        np.tick(&mut m);
        assert_eq!(m.logs, vec![changed]);

        m.logs.clear();
        m.block_read(PROMPT + K_ATTRS, 8);
        m.now = 12_000;
        np.tick(&mut m);
        assert!(m.logs.is_empty());

        m.bad_reads.clear();
        m.logs.clear();
        m.now = 12_000;
        np.tick(&mut m);
        assert!(m.logs.is_empty());

        m.now = 21_700;
        np.tick(&mut m);
        assert_eq!(
            m.logs,
            vec!["prompts: 5 (res) ui=5 group=0x56494D50 active=1 pending=0 enabled=1 visible=1 types=0xAB text=0xDEADBEEF \"Press E\""]
        );
    }

    #[test]
    fn debug_tracked_formats_pending_disabled_long_text_and_null_manager() {
        let (mut m, mut np) = ready(true);
        tracked(&mut m, &mut np, 8, PROMPT, "res2");
        m.put_u32(PROMPT + K_UI_STATE, 3);
        m.put_u32(PROMPT + K_TYPES, 0x10);
        m.put_u32(PROMPT + K_TEXT_HASH, 0x0BAD_F00D);
        m.put_u64(PROMPT + K_ATTRS, 2);
        m.put_bytes(PROMPT + K_VISIBLE, &[0x02]);
        set_long_text(&mut m, PROMPT, TEXT_A, "Long game prompt text");
        set_active(&mut m, &[]);
        set_pending(&mut m, &[PROMPT]);
        m.now = 100;
        m.calls.clear();
        m.logs.clear();
        np.tick(&mut m);
        let mut want = vec![
            format!("lookup 8 -> {:X}", PROMPT),
            format!("w32 {:X} {:08X}", PROMPT + K_GROUP_ID, K_GROUP),
        ];
        want.extend(add_calls());
        want.push(format!("lookup 8 -> {:X}", PROMPT));
        want.push(format!("lock {:X}", MGR + K_MGR_LOCK));
        want.push(format!("unlock {:X}", MGR + K_MGR_LOCK));
        assert_eq!(m.calls, want);
        assert_eq!(
            m.logs,
            vec!["prompts: 8 (res2) ui=3 group=0x56494D50 active=0 pending=1 enabled=0 visible=0 types=0x10 text=0x0BADF00D \"Long game prompt text\""]
        );

        m.calls.clear();
        m.logs.clear();
        m.now = 150;
        m.put_u32(PROMPT + K_TEXT_HASH, 0x0BAD_F00E);
        m.block_read(TEXT_A, 4);
        np.tick(&mut m);
        assert_eq!(
            m.logs,
            vec!["prompts: 8 (res2) ui=3 group=0x56494D50 active=0 pending=1 enabled=0 visible=0 types=0x10 text=0x0BADF00E \"\""]
        );

        let mut s = PromptState::default();
        m.calls.clear();
        m.put_u64(IMAGE + u64::from(K_MANAGER), 0);
        assert!(np.read_state(&mut m, PROMPT, &mut s));
        assert!(m.calls.is_empty());
        assert_eq!(s.ui, 3);
        assert_eq!(s.group, K_GROUP);
        assert_eq!(s.types, 0x10);
        assert_eq!(s.text_hash, 0x0BAD_F00E);
        assert_eq!(s.attrs, 2);
        assert_eq!(s.visible, 0x02);
        assert!(!s.active);
        assert!(!s.pending);
    }

    #[test]
    fn debug_game_labels_scan_and_seen_set() {
        let g1 = 0x3000_0000u64;
        let g2 = 0x3000_1000u64;
        let g3 = 0x3000_2000u64;
        let g4 = 0x3000_3000u64;
        let g5 = 0x3000_4000u64;
        let g6 = 0x3000_5000u64;
        let (mut m, mut np) = ready(true);
        set_prompt(&mut m, g1);
        m.put_u32(g1 + K_TEXT_HASH, 0x1111_1111);
        m.put_u32(g1 + K_GROUP_ID, 0x2222_2222);
        set_inline_text(&mut m, g1, "Enter shop");
        set_prompt(&mut m, g2);
        m.put_u32(g2 + K_TEXT_HASH, 0x1111_1111);
        m.put_u32(g2 + K_GROUP_ID, 0x3333_3333);
        set_inline_text(&mut m, g2, "Dup");
        set_prompt(&mut m, g3);
        m.put_u32(g3 + K_TEXT_HASH, 0);
        m.put_u32(g3 + K_GROUP_ID, 0x4444_4444);
        set_inline_text(&mut m, g3, "Zero");
        set_prompt(&mut m, g4);
        m.put_u32(g4 + K_TEXT_HASH, 0x5555_5555);
        m.put_u32(g4 + K_GROUP_ID, K_GROUP);
        set_inline_text(&mut m, g4, "Ours");
        set_prompt(&mut m, g5);
        m.put_u32(g5 + K_TEXT_HASH, 0x6666_6666);
        m.put_u32(g5 + K_GROUP_ID, 0x7777_7777);
        set_long_text(&mut m, g5, TEXT_A, "A longer game label");
        set_active(&mut m, &[g1, g2, g3, g4, g5]);
        m.now = 600;
        m.calls.clear();
        m.logs.clear();
        np.tick(&mut m);
        assert_eq!(
            m.calls,
            vec![
                format!("lock {:X}", MGR + K_MGR_LOCK),
                format!("unlock {:X}", MGR + K_MGR_LOCK),
            ]
        );
        assert_eq!(
            m.logs,
            vec![
                "prompts: game label 0x11111111 \"Enter shop\" (group 0x22222222)",
                "prompts: game label 0x66666666 \"A longer game label\" (group 0x77777777)",
            ]
        );

        m.calls.clear();
        m.logs.clear();
        m.now = 1100;
        np.tick(&mut m);
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());

        m.calls.clear();
        m.logs.clear();
        m.now = 1101;
        np.tick(&mut m);
        assert_eq!(
            m.calls,
            vec![
                format!("lock {:X}", MGR + K_MGR_LOCK),
                format!("unlock {:X}", MGR + K_MGR_LOCK),
            ]
        );
        assert!(m.logs.is_empty());

        set_prompt(&mut m, g6);
        m.put_u32(g6 + K_TEXT_HASH, 0x8888_8888);
        m.put_u32(g6 + K_GROUP_ID, 0x9999_9999);
        set_inline_text(&mut m, g6, "New");
        set_active(&mut m, &[g1, g2, g3, g4, g5, g6]);
        m.calls.clear();
        m.logs.clear();
        m.now = 1602;
        np.tick(&mut m);
        assert_eq!(
            m.logs,
            vec!["prompts: game label 0x88888888 \"New\" (group 0x99999999)"]
        );
    }

    #[test]
    fn debug_game_labels_read_faults_and_lock_behavior() {
        let g_hash = 0x3100_0000u64;
        let g_group = 0x3100_1000u64;
        let g_text = 0x3100_2000u64;
        let g_lock = 0x3100_3000u64;
        let g_unlock = 0x3100_4000u64;
        let g_item = 0x3100_5000u64;
        let (mut m, mut np) = ready(true);
        for (p, hash, group, text) in [
            (g_hash, 0xA1A1_A1A1u32, 0xA2A2_A2A2u32, "HashFault"),
            (g_group, 0xB1B1_B1B1, 0xB2B2_B2B2, "GroupFault"),
            (g_text, 0xC1C1_C1C1, 0xC2C2_C2C2, "TextFault"),
            (g_lock, 0xD1D1_D1D1, 0xD2D2_D2D2, "LockFault"),
            (g_unlock, 0xE1E1_E1E1, 0xE2E2_E2E2, "UnlockFault"),
            (g_item, 0xF1F1_F1F1, 0xF2F2_F2F2, "ItemFault"),
        ] {
            set_prompt(&mut m, p);
            m.put_u32(p + K_TEXT_HASH, hash);
            m.put_u32(p + K_GROUP_ID, group);
            set_inline_text(&mut m, p, text);
        }
        set_active(&mut m, &[g_hash, g_group, g_text]);
        m.block_read(g_hash + K_TEXT_HASH, 4);
        m.block_read(g_text + K_TEXT + 15, 1);
        m.now = 600;
        m.calls.clear();
        m.logs.clear();
        m.read_addrs.clear();
        np.tick(&mut m);
        assert!(!m.read_addrs.contains(&(g_hash + K_GROUP_ID)));
        assert_eq!(
            m.logs,
            vec![
                "prompts: game label 0xB1B1B1B1 \"GroupFault\" (group 0xB2B2B2B2)",
                "prompts: game label 0xC1C1C1C1 \"\" (group 0xC2C2C2C2)",
            ]
        );

        m.bad_reads.clear();
        m.logs.clear();
        set_active(&mut m, &[g_hash, g_group, g_text, g_lock, g_unlock, g_item]);
        m.now = 1102;
        np.tick(&mut m);
        assert_eq!(
            m.logs,
            vec![
                "prompts: game label 0xA1A1A1A1 \"HashFault\" (group 0xA2A2A2A2)",
                "prompts: game label 0xD1D1D1D1 \"LockFault\" (group 0xD2D2D2D2)",
                "prompts: game label 0xE1E1E1E1 \"UnlockFault\" (group 0xE2E2E2E2)",
                "prompts: game label 0xF1F1F1F1 \"ItemFault\" (group 0xF2F2F2F2)",
            ]
        );
        m.logs.clear();
        m.now = 1603;
        np.tick(&mut m);
        assert!(m.logs.is_empty());

        let g_new = 0x3100_6000u64;
        set_prompt(&mut m, g_new);
        m.put_u32(g_new + K_TEXT_HASH, 0x4242_4242);
        m.put_u32(g_new + K_GROUP_ID, 0x4343_4343);
        set_inline_text(&mut m, g_new, "Blocked");
        set_active(&mut m, &[g_hash, g_group, g_text, g_lock, g_unlock, g_item, g_new]);
        m.lock_fail = true;
        m.logs.clear();
        m.now = 2104;
        np.tick(&mut m);
        assert!(m.logs.is_empty());
        m.lock_fail = false;
        m.unlock_fail = true;
        m.now = 2605;
        np.tick(&mut m);
        assert!(m.logs.is_empty());
        m.unlock_fail = false;
        m.block_read(ACTIVE_LIST + 8, 8);
        m.now = 3106;
        np.tick(&mut m);
        assert!(m.logs.is_empty());
        m.bad_reads.clear();
        m.now = 3607;
        np.tick(&mut m);
        assert_eq!(
            m.logs,
            vec!["prompts: game label 0x42424242 \"Blocked\" (group 0x43434343)"]
        );

        let g_mgr = 0x3100_7000u64;
        set_prompt(&mut m, g_mgr);
        m.put_u32(g_mgr + K_TEXT_HASH, 0x5252_5252);
        m.put_u32(g_mgr + K_GROUP_ID, 0x5353_5353);
        set_inline_text(&mut m, g_mgr, "NoMgr");
        set_active(&mut m, &[g_mgr]);
        m.put_u64(IMAGE + u64::from(K_MANAGER), 0);
        m.calls.clear();
        m.logs.clear();
        m.now = 4108;
        np.tick(&mut m);
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());
        m.put_u64(IMAGE + u64::from(K_MANAGER), MGR);
        m.now = 4609;
        np.tick(&mut m);
        assert_eq!(
            m.logs,
            vec!["prompts: game label 0x52525252 \"NoMgr\" (group 0x53535353)"]
        );
    }

    #[test]
    fn debug_game_labels_cap_at_64() {
        let (mut m, mut np) = ready(true);
        let mut items = Vec::new();
        for i in 0..70u64 {
            let p = 0x3_1000_0000u64 + i * 0x1000;
            set_prompt(&mut m, p);
            m.put_u32(p + K_TEXT_HASH, 0x1000_0000 + i as u32);
            m.put_u32(p + K_GROUP_ID, 0x2000_0000 + i as u32);
            set_inline_text(&mut m, p, "T");
            items.push(p);
        }
        set_active(&mut m, &items);
        m.now = 600;
        m.logs.clear();
        np.tick(&mut m);
        let want: Vec<String> = (0..64u32)
            .map(|i| {
                format!(
                    "prompts: game label 0x{:08X} \"T\" (group 0x{:08X})",
                    0x1000_0000 + i,
                    0x2000_0000 + i
                )
            })
            .collect();
        assert_eq!(m.logs, want);
    }
}
