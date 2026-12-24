pub const NODE_OUTFIT: u8 = 9;
pub const K_PARTS: usize = 3;
pub const K_PER_PART: usize = 24;
pub const K_MAX: usize = 64;
pub const K_FORMAT: u8 = 1;
pub const K_FORMAT_KEYS: u8 = 2;
pub const K_HEADER: usize = 8;
pub const K_PER_PART_KEYS: usize = 15;
pub const K_ITEM_BYTES1: usize = 8;
pub const K_ITEM_BYTES2: usize = 12;
pub const NODE_OUTFIT_REF: u8 = 13;
pub const K_MAX_REFS: usize = 6;
pub const K_MAX_LOOSE: usize = 24;
pub const K_MAX_KEPT: usize = 6;

pub fn is_node(node: u8) -> bool {
    node >= NODE_OUTFIT && node < NODE_OUTFIT + K_PARTS as u8
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AssetRef {
    pub w: [u32; 3],
}

impl AssetRef {
    pub fn plausible(&self) -> bool {
        self.w[0] != 0 && (self.w[2] >> 24) == 0xFF && (self.w[2] & 0xF) == 4
    }

    pub fn lo(&self) -> u64 {
        self.w[0] as u64 | (self.w[1] as u64) << 32
    }

    pub fn hi(&self) -> u64 {
        self.w[2] as u64
    }
}

#[derive(Debug, Clone, Default)]
pub struct Refs {
    pub scale: f32,
    pub refs: Vec<AssetRef>,
}

impl Refs {
    pub fn empty(&self) -> bool {
        self.refs.is_empty()
    }

    pub fn same_as(&self, o: &Refs) -> bool {
        self.scale.to_bits() == o.scale.to_bits()
            && self.refs.len() == o.refs.len()
            && self.refs.iter().zip(o.refs.iter()).all(|(a, b)| a == b)
    }
}

impl PartialEq for Refs {
    fn eq(&self, other: &Self) -> bool {
        self.same_as(other)
    }
}

pub fn pack_refs(r: &Refs) -> Vec<u8> {
    let n = r.refs.len().min(K_MAX_REFS);
    let mut d = vec![0u8; 8 + 12 * n];
    d[0] = 1;
    d[1] = n as u8;
    d[4..8].copy_from_slice(&r.scale.to_le_bytes());
    for (i, a) in r.refs.iter().take(n).enumerate() {
        for (j, w) in a.w.iter().enumerate() {
            d[8 + 12 * i + 4 * j..12 + 12 * i + 4 * j].copy_from_slice(&w.to_le_bytes());
        }
    }
    d
}

pub fn read_refs(d: &[u8], out: &mut Refs) -> bool {
    if d.len() < 8 || d[0] != 1 || d[1] == 0 || d[1] as usize > K_MAX_REFS {
        return false;
    }
    if d.len() != 8 + 12 * d[1] as usize {
        return false;
    }
    let mut r = Refs {
        scale: f32::from_le_bytes([d[4], d[5], d[6], d[7]]),
        refs: Vec::with_capacity(d[1] as usize),
    };
    for i in 0..d[1] as usize {
        let at = 8 + 12 * i;
        let mut w = [0u32; 3];
        for j in 0..3 {
            w[j] = u32::from_le_bytes([
                d[at + 4 * j],
                d[at + 4 * j + 1],
                d[at + 4 * j + 2],
                d[at + 4 * j + 3],
            ]);
        }
        r.refs.push(AssetRef { w });
    }
    *out = r;
    true
}

pub fn keep_plausible(input: &Refs) -> Refs {
    let mut out = Refs {
        scale: input.scale,
        refs: Vec::new(),
    };
    for a in &input.refs {
        if a.plausible() && out.refs.len() < K_MAX_REFS {
            out.refs.push(*a);
        }
    }
    out
}

pub fn refs_token(build: u32, model: u64, refs: &Refs) -> String {
    if build == 0
        || model == 0
        || refs.empty()
        || refs.refs.len() > K_MAX_REFS
        || !refs.scale.is_finite()
    {
        return String::new();
    }
    if refs.refs.iter().any(|r| !r.plausible()) {
        return String::new();
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut token = String::new();
    token.push_str("v1:");
    let append_hex = |value: u64, digits: usize, s: &mut String| {
        for shift in (0..digits).rev() {
            s.push(HEX[((value >> (shift * 4)) & 0xF) as usize] as char);
        }
    };
    append_hex(build as u64, 8, &mut token);
    token.push(':');
    append_hex(model, 16, &mut token);
    token.push(':');
    for byte in pack_refs(refs) {
        append_hex(byte as u64, 2, &mut token);
    }
    token
}

pub fn refs_from_token(
    token: &str,
    build: u32,
    model: u64,
    out: &mut Refs,
) -> Result<(), &'static str> {
    const K_BUILD_AT: usize = 3;
    const K_MODEL_AT: usize = K_BUILD_AT + 8 + 1;
    const K_REFS_AT: usize = K_MODEL_AT + 16 + 1;
    let bytes = token.as_bytes();
    if bytes.len() <= K_REFS_AT
        || bytes.len() > K_REFS_AT + 2 * (8 + 12 * K_MAX_REFS)
        || (bytes.len() - K_REFS_AT) % 2 != 0
        || &bytes[..K_BUILD_AT] != b"v1:"
        || bytes[K_MODEL_AT - 1] != b':'
        || bytes[K_REFS_AT - 1] != b':'
    {
        return Err("not a snapshot");
    }
    let digit = |c: u8| -> i32 {
        if c.is_ascii_digit() {
            (c - b'0') as i32
        } else if (b'a'..=b'f').contains(&c) {
            (c - b'a' + 10) as i32
        } else {
            -1
        }
    };
    let mut head = [0u64; 2];
    for i in K_BUILD_AT..K_REFS_AT - 1 {
        if i == K_MODEL_AT - 1 {
            continue;
        }
        let d = digit(bytes[i]);
        if d < 0 {
            return Err("not a snapshot");
        }
        let slot = if i >= K_MODEL_AT { 1 } else { 0 };
        head[slot] = (head[slot] << 4) | d as u64;
    }
    if head[0] != build as u64 {
        return Err("another build's snapshot");
    }
    if head[1] != model {
        return Err("another model's snapshot");
    }
    let mut raw = Vec::new();
    let mut i = K_REFS_AT;
    while i < bytes.len() {
        let hi = digit(bytes[i]);
        let lo = digit(bytes[i + 1]);
        if hi < 0 || lo < 0 {
            return Err("not a snapshot");
        }
        raw.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    let mut refs = Refs::default();
    if !read_refs(&raw, &mut refs) {
        return Err("not a snapshot");
    }
    if refs_token(build, model, &refs) != token {
        return Err("not a snapshot");
    }
    *out = refs;
    Ok(())
}

pub fn pool_variant(variant: u32) -> u32 {
    if variant != 0 {
        variant
    } else {
        0x44E21C90
    }
}

pub fn piece_pack(variant: u32) -> u32 {
    if variant == 0x44E21C90 {
        0
    } else {
        variant
    }
}

pub fn piece_expired(started: u64, now: u64) -> bool {
    now >= started && now - started >= 8000
}

pub fn since(started: u64, now: u64) -> u64 {
    if now > started {
        now - started
    } else {
        0
    }
}

pub fn refs_expired(started: u64, now: u64) -> bool {
    since(started, now) > 15000
}

pub fn plain_piece_key(item: u32, pack: u32, gender: u32) -> [u8; 16] {
    let p = if pack != 0 { pack } else { 0x44E21C90 };
    let mut key = [0u8; 16];
    key[0..4].copy_from_slice(&item.to_le_bytes());
    key[4..8].copy_from_slice(&p.to_le_bytes());
    key[8] = (((gender & 1) << 4) | 1) as u8;
    key[9] = 0x04;
    key[10] = 0x0F;
    key[11] = 0xFF;
    key
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Item {
    pub hash: u32,
    pub variant: u32,
    pub cat: u32,
}

impl Item {
    pub fn key(&self) -> u64 {
        self.hash as u64 | (self.variant as u64) << 32
    }

    pub fn same_piece(&self, o: &Item) -> bool {
        self.hash == o.hash && self.variant == o.variant
    }
}

pub type List = Vec<Item>;

pub fn exact_worn_piece(worn: &[Item], expected: Item) -> bool {
    if expected.hash == 0 || expected.cat == 0 {
        return false;
    }
    let mut found = false;
    for it in worn {
        if it.hash != expected.hash && it.cat != expected.cat {
            continue;
        }
        if found || *it != expected {
            return false;
        }
        found = true;
    }
    found
}

pub fn replace_worn_item(
    body: &[Item],
    worn: &mut List,
    next: Item,
) -> Result<(), &'static str> {
    if body.is_empty() || worn.is_empty() || next.hash == 0 || next.cat == 0 {
        return Err("incomplete outfit");
    }
    if body.len() > K_MAX || worn.len() > K_MAX {
        return Err("outfit too large");
    }
    let mut index = worn.len();
    for (i, w) in worn.iter().enumerate() {
        if w.hash == 0 || w.cat == 0 {
            return Err("unknown worn slot");
        }
        if w.cat != next.cat {
            continue;
        }
        if index != worn.len() {
            return Err("ambiguous slot");
        }
        index = i;
    }
    if index == worn.len() {
        return Err("slot not worn");
    }
    let mut missing = Vec::new();
    for base in body {
        if base.hash == 0 || base.cat == 0 {
            return Err("unknown body slot");
        }
        if base.cat == next.cat {
            return Err("body slot");
        }
        let mut present = false;
        for item in worn.iter() {
            if item.cat != base.cat {
                continue;
            }
            if !item.same_piece(base) {
                return Err("conflicting body layer");
            }
            present = true;
        }
        if !present {
            missing.push(*base);
        }
    }
    if missing.len() + worn.len() > K_MAX {
        return Err("outfit too large");
    }
    worn[index] = next;
    worn.splice(0..0, missing);
    Ok(())
}

pub fn fold(l: &[Item]) -> u32 {
    let mut h: u32 = 2166136261;
    let mix = |v: u32, h: &mut u32| {
        for i in 0..4 {
            *h ^= (v >> (8 * i)) & 0xFF;
            *h = h.wrapping_mul(16777619);
        }
    };
    mix(l.len() as u32, &mut h);
    for it in l {
        mix(it.hash, &mut h);
        mix(it.variant, &mut h);
    }
    if h != 0 {
        h
    } else {
        1
    }
}

pub fn wants_key_format(l: &[Item]) -> bool {
    l.iter().any(|it| it.cat != 0)
}

pub fn per_part_for(fmt: u8) -> usize {
    if fmt == K_FORMAT_KEYS {
        K_PER_PART_KEYS
    } else {
        K_PER_PART
    }
}

pub fn item_bytes_for(fmt: u8) -> usize {
    if fmt == K_FORMAT_KEYS {
        K_ITEM_BYTES2
    } else {
        K_ITEM_BYTES1
    }
}

pub fn pack(mut l: List) -> Vec<Vec<u8>> {
    if l.len() > K_MAX {
        l.truncate(K_MAX);
    }
    let f = fold(&l);
    let fmt = if wants_key_format(&l) {
        K_FORMAT_KEYS
    } else {
        K_FORMAT
    };
    let per = per_part_for(fmt);
    let ib = item_bytes_for(fmt);
    let parts = if l.is_empty() {
        1
    } else {
        (l.len() + per - 1) / per
    };
    let mut out = Vec::with_capacity(parts);
    for p in 0..parts {
        let mut d = vec![
            fmt,
            parts as u8,
            l.len() as u8,
            if fmt == K_FORMAT_KEYS {
                K_ITEM_BYTES2 as u8
            } else {
                0
            },
        ];
        for i in 0..4 {
            d.push((f >> (8 * i)) as u8);
        }
        let start = p * per;
        let end = ((p + 1) * per).min(l.len());
        for it in l.iter().take(end).skip(start) {
            d.extend_from_slice(&it.hash.to_le_bytes());
            d.extend_from_slice(&it.variant.to_le_bytes());
            if fmt == K_FORMAT_KEYS {
                d.extend_from_slice(&it.cat.to_le_bytes());
            } else {
                debug_assert!(ib == 8);
            }
        }
        out.push(d);
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    pub parts: u8,
    pub total: u8,
    pub fold: u32,
    pub items: List,
}

pub fn read_part(d: &[u8], p: &mut Part) -> bool {
    if d.len() < K_HEADER || d[1] < 1 || d[1] as usize > K_PARTS || d[2] as usize > K_MAX {
        return false;
    }
    let fmt = d[0];
    if fmt != K_FORMAT && fmt != K_FORMAT_KEYS {
        return false;
    }
    let hdr = K_HEADER;
    let ib = item_bytes_for(fmt);
    if (d.len() - hdr) % ib != 0 {
        return false;
    }
    let n = (d.len() - hdr) / ib;
    if n > per_part_for(fmt) {
        return false;
    }
    if fmt == K_FORMAT_KEYS && d[3] as usize != K_ITEM_BYTES2 {
        return false;
    }
    let mut out = Part {
        parts: d[1],
        total: d[2],
        fold: u32::from_le_bytes([d[4], d[5], d[6], d[7]]),
        items: Vec::with_capacity(n),
    };
    for i in 0..n {
        let at = hdr + ib * i;
        let hash = u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
        let variant =
            u32::from_le_bytes([d[at + 4], d[at + 5], d[at + 6], d[at + 7]]);
        let cat = if fmt == K_FORMAT_KEYS {
            u32::from_le_bytes([d[at + 8], d[at + 9], d[at + 10], d[at + 11]])
        } else {
            0
        };
        out.items.push(Item { hash, variant, cat });
    }
    *p = out;
    true
}

#[derive(Debug, Clone, Default)]
pub struct Assembler {
    pub got: [Part; K_PARTS],
    pub have: [bool; K_PARTS],
    pub done: u32,
}

impl Assembler {
    pub fn feed(&mut self, node: u8, d: &[u8], out: &mut List) -> bool {
        if !is_node(node) {
            return false;
        }
        let k = (node - NODE_OUTFIT) as usize;
        let mut p = Part::default();
        if !read_part(d, &mut p) {
            return false;
        }
        self.got[k] = p;
        self.have[k] = true;
        if !self.have[0] {
            return false;
        }
        let total = self.got[0].total as usize;
        let parts = self.got[0].parts;
        let fold0 = self.got[0].fold;
        let mut l = List::new();
        for i in 0..parts as usize {
            if !self.have[i]
                || self.got[i].fold != fold0
                || self.got[i].parts != parts
                || self.got[i].total != self.got[0].total
            {
                return false;
            }
            l.extend_from_slice(&self.got[i].items);
        }
        if l.len() != total || fold(&l) != fold0 || fold0 == self.done {
            return false;
        }
        self.done = fold0;
        *out = l;
        true
    }
}

pub fn missing(want: &[Item], worn: &[Item]) -> i32 {
    let mut n = 0;
    for w in want {
        let mut found = false;
        for x in worn {
            if x.same_piece(w) {
                found = true;
                break;
            }
        }
        if !found {
            n += 1;
        }
    }
    n
}

pub fn left_off(want: &[Item], worn: &[Item]) -> List {
    let mut out = List::new();
    for w in want {
        let mut skip = w.hash == 0;
        for x in worn {
            if x.same_piece(w) {
                skip = true;
            }
            if skip {
                break;
            }
            if w.cat == 0 || x.cat != w.cat {
                continue;
            }
            for other in want {
                skip = skip || other.same_piece(x);
            }
        }
        for o in out.iter() {
            skip = skip || o.same_piece(w);
        }
        if !skip && out.len() < K_MAX_LOOSE {
            out.push(*w);
        }
    }
    out
}

pub fn missing_strict(want: &[Item], worn: &[Item]) -> i32 {
    if !wants_key_format(want) {
        return missing(want, worn);
    }
    let mut n = 0;
    for w in want {
        let mut found = false;
        for x in worn {
            if x == w {
                found = true;
                break;
            }
        }
        if !found {
            n += 1;
        }
    }
    n
}

pub fn nothing_to_add(put: &[Item], worn: &[Item]) -> bool {
    !put.is_empty() && missing(put, worn) == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Nothing,
    Build,
    Poll,
    Apply,
    Verify,
    Release,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Start,
    Streaming,
    Loaded,
    Applied,
    Failed,
    Finished,
}

pub const K_LOAD_WAIT: u64 = 10000;
pub const K_KEEP: u64 = 8000;
pub const K_CHECK_AFTER: u64 = 1500;
pub const K_RETRY_AFTER: u64 = 2000;
pub const K_ATTEMPTS: i32 = 3;
pub const K_PASSES: i32 = 4;

#[derive(Debug, Clone)]
pub struct Dress {
    pub phase: Phase,
    pub at: u64,
    pub attempts: i32,
    pub pass: i32,
    pub best: i32,
    pub last: i32,
    pub checked: bool,
    pub again: bool,
    pub succeeded: bool,
    pub why: &'static str,
}

impl Default for Dress {
    fn default() -> Self {
        Dress::new(0)
    }
}

impl Dress {
    pub fn new(not_before: u64) -> Self {
        Dress {
            phase: Phase::Start,
            at: not_before,
            attempts: 0,
            pass: 0,
            best: -1,
            last: -1,
            checked: false,
            again: false,
            succeeded: false,
            why: "",
        }
    }

    pub fn next(&self, now: u64) -> Do {
        match self.phase {
            Phase::Start => {
                if now >= self.at {
                    Do::Build
                } else {
                    Do::Nothing
                }
            }
            Phase::Streaming => {
                if now - self.at > K_LOAD_WAIT {
                    Do::Release
                } else {
                    Do::Poll
                }
            }
            Phase::Loaded => Do::Apply,
            Phase::Applied => {
                if !self.checked {
                    if now - self.at >= K_CHECK_AFTER {
                        Do::Verify
                    } else {
                        Do::Nothing
                    }
                } else if now - self.at >= K_KEEP {
                    Do::Release
                } else {
                    Do::Nothing
                }
            }
            Phase::Failed => Do::Release,
            Phase::Finished => Do::Done,
        }
    }

    pub fn fail(&mut self, reason: &'static str, now: u64, holding: bool) {
        self.why = reason;
        if holding {
            self.phase = Phase::Failed;
            return;
        }
        self.attempts += 1;
        if self.attempts < K_ATTEMPTS {
            self.phase = Phase::Start;
            self.at = now + K_RETRY_AFTER;
        } else {
            self.phase = Phase::Finished;
        }
    }

    pub fn built(&mut self, ok: bool, now: u64, reason: &'static str) {
        if ok {
            self.phase = Phase::Streaming;
            self.at = now;
        } else {
            self.fail(reason, now, false);
        }
    }

    pub fn built_default(&mut self, ok: bool, now: u64) {
        self.built(ok, now, "the outfit could not be made or requested");
    }

    pub fn polled(&mut self, loaded: bool) {
        if loaded {
            self.phase = Phase::Loaded;
        }
    }

    pub fn applied(&mut self, ok: bool, now: u64) {
        if !ok {
            self.fail("the game refused to apply it", now, true);
            return;
        }
        self.phase = Phase::Applied;
        self.at = now;
        self.checked = false;
        self.pass += 1;
    }

    pub fn verified(&mut self, missing_now: i32) {
        self.checked = true;
        self.last = missing_now;
        self.again = missing_now > 0
            && self.pass < K_PASSES
            && (self.best < 0 || missing_now < self.best);
        if missing_now >= 0 && (self.best < 0 || missing_now < self.best) {
            self.best = missing_now;
        }
        if missing_now == 0 {
            self.succeeded = true;
        }
    }

    pub fn released(&mut self, now: u64) {
        if self.phase == Phase::Failed || self.phase == Phase::Streaming {
            if self.phase == Phase::Streaming {
                self.why = "it did not load in 10 s";
            }
            self.phase = Phase::Start;
            let reason = self.why;
            self.fail(reason, now, false);
            return;
        }
        if self.again {
            self.again = false;
            self.phase = Phase::Start;
            self.at = now;
            return;
        }
        if self.last <= 0 && self.pass > 0 {
            self.succeeded = true;
        }
        self.phase = Phase::Finished;
    }

    pub fn keep(&mut self) {
        self.again = false;
        self.phase = Phase::Finished;
    }

    pub fn settled(&self) -> bool {
        self.phase == Phase::Applied && self.checked
    }

    pub fn waits(&self) -> bool {
        self.phase == Phase::Start
    }

    pub fn ok(&self) -> bool {
        self.succeeded
    }
}

pub fn turn(dist: f32, waited_ms: u64, dressed_before: bool) -> f32 {
    dist - waited_ms as f32 * 0.01 + if dressed_before { 200.0 } else { 0.0 }
}

pub fn items_on(total: usize, missing: i32) -> usize {
    let off = if missing > 0 { missing as usize } else { 0 };
    if off < total {
        total - off
    } else {
        0
    }
}

pub fn components<F32, F64>(
    meta: u64,
    out: &mut Vec<[u32; 3]>,
    mut read32: F32,
    mut read64: F64,
) -> bool
where
    F32: FnMut(u64, &mut u32) -> bool,
    F64: FnMut(u64, &mut u64) -> bool,
{
    out.clear();
    if meta == 0 {
        return false;
    }
    let mut v = 0u32;
    if !read32(meta.wrapping_add(0x160), &mut v) || v > 512 {
        return false;
    }
    let count = v;
    let mut rows: Vec<[u32; 3]> = Vec::with_capacity(count as usize);
    let mut block = 0u64;
    for i in 0..count {
        if i % 3 == 0 {
            if !read64(
                meta.wrapping_add(0x168 + 8 * (i as u64 / 3)),
                &mut block,
            ) || block == 0
            {
                return false;
            }
        }
        let mut def = 0u64;
        let mut item = 0u32;
        let mut slot = 0u32;
        if !read64(block.wrapping_add(0x28 * (i % 3) as u64), &mut def)
            || def == 0
            || !read32(def.wrapping_add(0x50), &mut item)
            || !read32(def.wrapping_add(0x54), &mut slot)
        {
            return false;
        }
        rows.push([item, 0, slot]);
    }
    let mut end = 0u32;
    if !read32(meta.wrapping_add(0x160), &mut end) || end != count {
        return false;
    }
    *out = rows;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn list(n: usize, seed: u32) -> List {
        (0..n)
            .map(|i| Item {
                hash: 0x10000000 + seed * 1000 + i as u32,
                variant: (i % 3) as u32,
                cat: 0,
            })
            .collect()
    }

    fn round_trip(l: &[Item], parts: usize) -> bool {
        let p = pack(l.to_vec());
        let mut ok = p.len() == parts && p.iter().all(|d| d.len() <= 200);
        let mut a = Assembler::default();
        let mut got = List::new();
        let mut whole = false;
        for (i, d) in p.iter().enumerate() {
            whole = a.feed(NODE_OUTFIT + i as u8, d, &mut got);
        }
        let mut want = l.to_vec();
        if want.len() > K_MAX {
            want.truncate(K_MAX);
        }
        ok = ok && whole && got == want;
        ok
    }

    fn read_components(words: &HashMap<u64, u64>, meta: u64, rows: &mut Vec<[u32; 3]>) -> bool {
        let r32 = |at: u64, out: &mut u32| -> bool {
            match words.get(&at) {
                Some(v) => {
                    *out = *v as u32;
                    true
                }
                None => false,
            }
        };
        let r64 = |at: u64, out: &mut u64| -> bool {
            match words.get(&at) {
                Some(v) => {
                    *out = *v;
                    true
                }
                None => false,
            }
        };
        components(meta, rows, r32, r64)
    }

    #[test]
    fn worn_items_replace_pack_and_fold() {
        let piece = Item { hash: 1, variant: 2, cat: 3 };
        assert!(exact_worn_piece(&[Item { hash: 4, variant: 5, cat: 6 }, piece], piece));
        assert!(!exact_worn_piece(&[], piece));
        assert!(!exact_worn_piece(&[piece], Item { hash: 1, variant: 9, cat: 3 }));
        assert!(!exact_worn_piece(&[piece], Item { hash: 1, variant: 2, cat: 9 }));
        assert!(!exact_worn_piece(&[piece, Item { hash: 4, variant: 5, cat: 3 }], piece));
        assert!(!exact_worn_piece(&[piece, Item { hash: 1, variant: 2, cat: 6 }], piece));
        assert!(!exact_worn_piece(&[piece, piece], piece));

        let mut words: HashMap<u64, u64> = HashMap::new();
        for (k, v) in [
            (0x1160u64, 4u64),
            (0x1168, 0x2000),
            (0x1170, 0x3000),
            (0x2000, 0x4000),
            (0x2028, 0x4100),
            (0x2050, 0x4200),
            (0x3000, 0x4300),
        ] {
            words.insert(k, v);
        }
        for i in 0..4u64 {
            words.insert(0x4050 + i * 256, 0x80000000 + i);
            words.insert(0x4054 + i * 256, 7);
        }
        let mut rows = Vec::new();
        assert!(read_components(&words, 0x1000, &mut rows));
        assert!(rows.len() == 4 && rows[0][2] == 7 && rows[3][2] == 7 && rows[3][0] == 0x80000003);
        words.remove(&0x1170);
        assert!(!read_components(&words, 0x1000, &mut rows) && rows.is_empty());
        words.insert(0x1160, 0);
        assert!(read_components(&words, 0x1000, &mut rows) && rows.is_empty());
        words.insert(0x1160, 513);
        assert!(!read_components(&words, 0x1000, &mut rows));
        assert!(!read_components(&words, 0, &mut rows));

        assert_eq!(piece_pack(0x44E21C90), 0);
        assert_eq!(piece_pack(0), 0);
        assert_eq!(pool_variant(0), 0x44E21C90);
        assert_eq!(pool_variant(0xCF0F312F), 0xCF0F312F);
        assert_eq!(piece_pack(0xCF0F312F), 0xCF0F312F);
        assert!(!piece_expired(100, 99));
        assert!(!piece_expired(100, 8099));
        assert!(piece_expired(100, 8100));

        let body = vec![Item { hash: 1, variant: 11, cat: 101 }, Item { hash: 2, variant: 22, cat: 102 }];
        let before = vec![
            Item { hash: 2, variant: 22, cat: 102 },
            Item { hash: 3, variant: 0xC6AAD2B1, cat: 103 },
            Item { hash: 4, variant: 0xFF123456, cat: 104 },
        ];
        let shirt = Item { hash: 5, variant: 0xFEDCBA98, cat: 103 };
        let mut worn = before.clone();
        assert!(replace_worn_item(&body, &mut worn, shirt).is_ok());
        assert_eq!(worn, vec![body[0], body[1], shirt, before[2]]);
        worn = before.clone();
        assert!(replace_worn_item(&body, &mut worn, Item { hash: 6, variant: 0, cat: 102 }).is_err());
        assert_eq!(worn, before);
        assert!(replace_worn_item(&body, &mut worn, Item { hash: 6, variant: 0, cat: 105 }).is_err());
        assert_eq!(worn, before);
        assert!(replace_worn_item(&[], &mut worn, shirt).is_err());
        assert!(replace_worn_item(&[Item { hash: 2, variant: 23, cat: 102 }], &mut worn, shirt).is_err());
        worn.push(Item { hash: 7, variant: 1, cat: 103 });
        assert!(replace_worn_item(&body, &mut worn, shirt).is_err());
        worn = before.clone();
        worn.resize(K_MAX, Item { hash: 9, variant: 1, cat: 109 });
        assert!(replace_worn_item(&body, &mut worn, shirt).is_err());
        assert_eq!(worn.len(), K_MAX);

        assert!(is_node(9) && is_node(11) && !is_node(8) && !is_node(12));
        assert!(fold(&list(3, 0)) != fold(&list(3, 1)));
        assert_eq!(fold(&list(3, 0)), fold(&list(3, 0)));
        assert!(fold(&[]) != 0);
        let a = list(2, 0);
        let mut b = a.clone();
        b.swap(0, 1);
        assert!(fold(&a) != fold(&b));

        assert!(round_trip(&[], 1));
        assert!(round_trip(&list(1, 0), 1));
        assert!(round_trip(&list(24, 0), 1));
        assert!(round_trip(&list(25, 0), 2));
        assert!(round_trip(&list(64, 0), 3));
        assert!(round_trip(&list(70, 0), 3));

        let p = pack(list(40, 0));
        let mut a = Assembler::default();
        let mut got = List::new();
        assert!(!a.feed(10, &p[1], &mut got));
        assert!(a.feed(9, &p[0], &mut got) && got == list(40, 0));
        assert!(!a.feed(9, &p[0], &mut got) && !a.feed(10, &p[1], &mut got));
        let q = pack(list(5, 7));
        assert!(a.feed(9, &q[0], &mut got) && got == list(5, 7));
        let r = pack(list(30, 9));
        assert!(!a.feed(9, &r[0], &mut got));
        assert!(a.feed(10, &r[1], &mut got) && got == list(30, 9));

        let mut part = Part::default();
        let d = pack(list(3, 0))[0].clone();
        assert!(read_part(&d, &mut part) && part.items.len() == 3 && part.total == 3);
        let mut bad = d.clone();
        bad[0] = 99;
        assert!(!read_part(&bad, &mut part));

        let mut l = list(3, 0);
        for it in l.iter_mut() {
            it.cat = 0x1B3E549C;
        }
        let want_parts = (l.len() + K_PER_PART_KEYS - 1) / K_PER_PART_KEYS;
        assert!(round_trip(&l, want_parts));
        let packed = pack(l.clone())[0].clone();
        assert_eq!(packed[0], K_FORMAT_KEYS);
        assert!(read_part(&packed, &mut part) && part.items.len() == l.len() && part.items[0].cat == l[0].cat);

        let mut bad = d.clone();
        bad.pop();
        assert!(!read_part(&bad, &mut part));
        let mut bad = d.clone();
        bad[2] = 4;
        let mut a = Assembler::default();
        let mut got = List::new();
        assert!(!a.feed(9, &bad, &mut got));
        assert!(!a.feed(8, &d, &mut got));

        let want = list(5, 0);
        let mut worn = list(5, 0);
        assert_eq!(missing(&want, &worn), 0);
        worn.remove(1);
        worn[0].variant = 9;
        assert_eq!(missing(&want, &worn), 2);
    }

    #[test]
    fn dress_turns_and_budget() {
        let mut d = Dress::new(1000);
        assert!(d.next(500) == Do::Nothing && d.next(1000) == Do::Build);
        d.built_default(true, 1000);
        assert_eq!(d.next(1016), Do::Poll);
        d.polled(false);
        assert_eq!(d.next(5000), Do::Poll);
        d.polled(true);
        assert_eq!(d.next(5016), Do::Apply);
        d.applied(true, 5016);
        assert!(d.next(6000) == Do::Nothing && d.next(6516) == Do::Verify);
        d.verified(0);
        assert!(d.next(7000) == Do::Nothing && d.next(13016) == Do::Release);
        d.released(13016);
        assert!(d.next(13016) == Do::Done && d.ok() && d.pass == 1);

        let mut d = Dress::new(0);
        assert!(d.waits() && !d.settled());
        d.built_default(true, 0);
        assert!(!d.waits() && !d.settled());
        d.polled(true);
        d.applied(true, 200);
        assert!(!d.settled());
        d.verified(3);
        assert!(d.settled() && !d.waits() && d.next(1700) == Do::Nothing);
        d.released(200 + K_KEEP);
        assert!(d.waits() && d.next(200 + K_KEEP) == Do::Build);

        assert!(turn(5.0, 0, false) < turn(60.0, 0, false));
        assert!(turn(150.0, 0, false) < turn(5.0, 0, true));
        assert!(turn(150.0, 40000, true) < turn(5.0, 0, false));
        assert!(items_on(14, 21) == 0 && items_on(24, 9) == 15 && items_on(24, 0) == 24 && items_on(5, -1) == 5);

        let mut all: Vec<Dress> = (0..20).map(|_| Dress::default()).collect();
        let mut active: i32 = -1;
        let mut most = 0;
        let mut first_on = 0u64;
        let mut now = 0u64;
        while now < 200000 {
            let mut kept = 0;
            let mut on = 0;
            for i in 0..20 {
                let d = &mut all[i];
                if d.phase == Phase::Finished {
                    on += 1;
                    continue;
                }
                if i as i32 != active && d.waits() {
                    if active >= 0 || kept >= K_MAX_KEPT as i32 {
                        continue;
                    }
                    active = i as i32;
                }
                match d.next(now) {
                    Do::Build => d.built_default(true, now),
                    Do::Poll => {
                        let loaded = now - d.at >= 200;
                        d.polled(loaded);
                    }
                    Do::Apply => d.applied(true, now),
                    Do::Verify => d.verified(0),
                    Do::Release => d.released(now),
                    _ => {}
                }
                if active == i as i32 && (d.settled() || d.phase == Phase::Finished) {
                    active = -1;
                }
                if d.phase == Phase::Applied || d.phase == Phase::Streaming {
                    kept += 1;
                }
                if d.pass > 0 {
                    on += 1;
                }
            }
            most = most.max(kept);
            if on == 20 {
                first_on = now;
                break;
            }
            now += 16;
        }
        assert!(first_on > 0 && first_on < 45000);
        assert!(most <= K_MAX_KEPT as i32);

        let mut d = Dress::default();
        for _ in 0..3 {
            let t = d.at;
            assert_eq!(d.next(t), Do::Build);
            d.built_default(true, t);
            assert_eq!(d.next(t + 10001), Do::Release);
            d.released(t + 10001);
        }
        assert!(d.next(999999) == Do::Done && !d.ok() && d.attempts == 3);

        let mut d = Dress::default();
        d.built_default(false, 0);
        assert!(d.phase == Phase::Start && d.at == 2000 && d.attempts == 1);
        d.built(false, 2000, "the body could not be read");
        assert!(d.attempts == 2 && d.why == "the body could not be read");

        let mut d = Dress::default();
        d.built_default(true, 0);
        d.polled(true);
        d.applied(false, 100);
        assert_eq!(d.next(100), Do::Release);
        d.released(100);
        assert!(d.phase == Phase::Start && d.attempts == 1);

        let mut d = Dress::default();
        let mut t = 0u64;
        let missing_after = [6, 3, 3];
        for i in 0..3 {
            assert_eq!(d.next(t), Do::Build);
            d.built_default(true, t);
            d.polled(true);
            d.applied(true, t + 100);
            d.verified(missing_after[i]);
            t += 100 + K_KEEP;
            assert_eq!(d.next(t), Do::Release);
            d.released(t);
        }
        assert!(d.next(t) == Do::Done && !d.ok() && d.pass == 3 && d.last == 3);

        let mut d = Dress::default();
        let mut t = 0u64;
        for i in 0..4 {
            d.built_default(true, t);
            d.polled(true);
            d.applied(true, t);
            d.verified(4 - i);
            t += K_KEEP;
            d.released(t);
        }
        assert!(d.next(t) == Do::Done && d.pass == 4 && d.last == 1);

        let mut d = Dress::default();
        d.built_default(true, 0);
        d.polled(true);
        d.applied(true, 0);
        d.verified(-1);
        d.released(K_KEEP);
        assert!(d.next(K_KEEP) == Do::Done && d.ok() && d.pass == 1);
    }

    #[test]
    fn refs_tokens_and_leftovers() {
        let r = Refs {
            scale: 1.0,
            refs: vec![
                AssetRef { w: [0x1234ABCD, 0x00000007, 0xFF070404] },
                AssetRef { w: [0x0BADF00D, 0x00000003, 0xFF030404] },
            ],
        };
        let d = pack_refs(&r);
        let mut got = Refs::default();
        assert!(d.len() == 8 + 24 && read_refs(&d, &mut got) && got == r);
        assert!(got.refs[0].lo() == 0x000000071234ABCD && got.refs[0].hi() == 0xFF070404);
        let mut bad = d.clone();
        bad.pop();
        assert!(!read_refs(&bad, &mut got));
        let mut bad = d.clone();
        bad[0] = 2;
        assert!(!read_refs(&bad, &mut got));
        let mut bad = d.clone();
        bad[1] = 0;
        bad.resize(8, 0);
        assert!(!read_refs(&bad, &mut got));
        assert!(!is_node(NODE_OUTFIT_REF) && NODE_OUTFIT_REF == 13);
        let mixed = Refs {
            scale: 0.0,
            refs: vec![
                AssetRef { w: [0, 1, 0xFF070404] },
                AssetRef { w: [5, 1, 0x00070404] },
                AssetRef { w: [5, 1, 0xFF070405] },
                r.refs[0],
            ],
        };
        let kept = keep_plausible(&mixed);
        assert!(kept.refs.len() == 1 && kept.refs[0] == r.refs[0]);
        let many = Refs {
            scale: 0.0,
            refs: (0..9)
                .map(|i| AssetRef { w: [i + 1, 0, 0xFF070404] })
                .collect(),
        };
        assert!(keep_plausible(&many).refs.len() == K_MAX_REFS && pack_refs(&many).len() == 8 + 12 * K_MAX_REFS);

        let mut r = Refs {
            scale: 1.0,
            refs: vec![
                AssetRef { w: [0x1234ABCD, 7, 0xFF070404] },
                AssetRef { w: [0x0BADF00D, 3, 0xFF030404] },
            ],
        };
        let build = 0xffffffffu32;
        let model = 0x0123456789abcdefu64;
        let token = refs_token(build, model, &r);
        assert_eq!(token, "v1:ffffffff:0123456789abcdef:010200000000803fcdab341207000000040407ff0df0ad0b03000000040403ff");
        assert_eq!(refs_token(build, model, &r), token);
        let mut back = Refs::default();
        assert!(refs_from_token(&token, build, model, &mut back).is_ok());
        assert!(back == r && back.scale == r.scale);
        let mut kept = back.clone();
        assert!(refs_from_token(&token, build - 1, model, &mut kept).is_err());
        assert!(refs_from_token(&token, build, model + 1, &mut kept).is_err());
        assert!(refs_from_token("", build, model, &mut kept).is_err());
        assert!(refs_from_token("v1:", build, model, &mut kept).is_err());
        assert!(refs_from_token(&token[..token.len() - 1], build, model, &mut kept).is_err());
        assert!(refs_from_token(&token[..token.len() - 24], build, model, &mut kept).is_err());
        assert!(refs_from_token(&format!("{}00", token), build, model, &mut kept).is_err());
        assert!(refs_from_token(&format!("{}{}", token, "0".repeat(400)), build, model, &mut kept).is_err());
        let mut bad = token.clone().into_bytes();
        bad[2] = b'-';
        assert!(refs_from_token(std::str::from_utf8(&bad).unwrap(), build, model, &mut kept).is_err());
        let mut bad = token.clone().into_bytes();
        let n = bad.len();
        bad[n - 1] = b'x';
        assert!(refs_from_token(std::str::from_utf8(&bad).unwrap(), build, model, &mut kept).is_err());
        let mut bad = token.clone().into_bytes();
        let n = bad.len();
        bad[n - 1] = b'0';
        assert!(refs_from_token(std::str::from_utf8(&bad).unwrap(), build, model, &mut kept).is_err());
        assert!(kept == r);
        assert!(refs_token(build - 1, model, &r) != token);
        assert!(refs_token(build, model + 1, &r) != token);
        r.refs.swap(0, 1);
        assert!(refs_token(build, model, &r) != token);
        r.refs[1].w[2] = 0;
        assert!(refs_token(build, model, &r).is_empty());
        r.refs.truncate(1);
        r.refs[0].w = [1, 2, 0xFF070404];
        r.scale = f32::NAN;
        assert!(refs_token(build, model, &r).is_empty());
        r.scale = 1.0;
        r.refs = vec![r.refs[0]; K_MAX_REFS + 1];
        assert!(refs_token(build, model, &r).is_empty());
        assert!(refs_token(build, model, &Refs::default()).is_empty());

        let want = list(31, 0);
        let worn = list(20, 0);
        let put = list(20, 0);
        assert!(nothing_to_add(&put, &worn));
        assert!(!nothing_to_add(&want, &worn));
        assert!(!nothing_to_add(&[], &worn));
        let mut d = Dress::new(0);
        assert_eq!(d.next(0), Do::Build);
        d.built_default(true, 0);
        d.polled(true);
        d.applied(true, 100);
        d.verified(11);
        assert!(d.again);
        d.released(100 + K_KEEP);
        assert_eq!(d.next(100 + K_KEEP), Do::Build);
        d.keep();
        assert!(d.next(100 + K_KEEP) == Do::Done && d.pass == 1 && d.last == 11 && !d.ok());

        let shirt = Item { hash: 10, variant: 1, cat: 100 };
        let beard = Item { hash: 20, variant: 1, cat: 0 };
        let head = Item { hash: 30, variant: 1, cat: 300 };
        let hat_a = Item { hash: 40, variant: 1, cat: 400 };
        let hat_b = Item { hash: 41, variant: 1, cat: 400 };
        let other_head = Item { hash: 31, variant: 1, cat: 300 };
        let left = left_off(&[shirt, beard, head], &[shirt]);
        assert!(left.len() == 2 && left[0] == beard && left[1] == head);
        assert!(left_off(&[shirt, beard], &[shirt, beard]).is_empty());
        assert!(left_off(&[hat_a, hat_b], &[hat_a]).is_empty());
        let left = left_off(&[head], &[other_head]);
        assert!(left.len() == 1 && left[0] == head);
        assert!(left_off(&[beard, beard, Item::default()], &[]).len() == 1);
        assert!(left_off(&list(60, 0), &[]).len() == K_MAX_LOOSE);

        assert!(since(108, 100) == 0 && since(100, 163) == 63);
        assert!(!refs_expired(108, 100) && !refs_expired(100, 15100) && refs_expired(100, 15101));
        let key = plain_piece_key(0x378AD10C, 0, 1);
        assert_eq!(
            key,
            [0x0C, 0xD1, 0x8A, 0x37, 0x90, 0x1C, 0xE2, 0x44, 0x11, 0x04, 0x0F, 0xFF, 0, 0, 0, 0]
        );
        let key = plain_piece_key(1, 7, 0);
        assert!(key[0] == 1 && key[4] == 7 && key[8] == 1);
    }
}
