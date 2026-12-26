use std::collections::{BTreeMap, VecDeque};

use crate::tuning_replica::{
    contains as tuning_contains, validate as tuning_validate, Equipment, Hashes, K_MAX_INSTALLED,
};

pub const K_VERSION: u16 = 2;
pub const KIND_HELLO_PLATES: u8 = 64;
pub const KIND_HELLO_BLANK_PLATES: u8 = 76;
pub const NODE_PLATE: u8 = 26;

pub const HELLO: u8 = 1;
pub const MOVE: u8 = 2;
pub const BYE: u8 = 3;
pub const PING: u8 = 4;
pub const PONG: u8 = 5;
pub const WELCOME: u8 = 10;
pub const REFUSE: u8 = 11;
pub const SNAPSHOT: u8 = 12;
pub const CONNECTING: u8 = 16;
pub const REL: u8 = 20;
pub const ACK: u8 = 21;
pub const REL_BATCH: u8 = 22;
pub const TOKEN_WRAP: u8 = 23;
pub const SNAPSHOT_QUANT: u8 = 24;
pub const GLOBAL_BLIPS: u8 = 25;
pub const SNAPSHOT_PACKED: u8 = 26;

pub const SNAP_SPIN: u8 = 1;
pub const SNAP_ACK: u8 = 2;

pub const Q_POS: u8 = 1 << 0;
pub const Q_POS_DELTA: u8 = 1 << 1;
pub const Q_HEADING: u8 = 1 << 2;
pub const Q_VEL: u8 = 1 << 3;
pub const Q_FLAGS: u8 = 1 << 4;
pub const Q_ROT: u8 = 1 << 5;
pub const Q_SPIN: u8 = 1 << 6;

pub const NET_BATCH: u8 = 1 << 0;
pub const NET_QUANT: u8 = 1 << 1;
pub const NET_DELTA: u8 = 1 << 2;
pub const NET_TOKEN: u8 = 1 << 3;
pub const NET_PLAYER_BASELINE: u8 = 1 << 4;
pub const NET_PACKED: u8 = 1 << 5;

pub const ITEM_ENTITY: u8 = 1;
pub const ITEM_GONE: u8 = 2;
pub const ITEM_NODE: u8 = 3;
pub const ITEM_EVENT: u8 = 4;
pub const ITEM_CLAIM: u8 = 5;
pub const ITEM_BLOB: u8 = 6;
pub const ITEM_PLAYER_BASELINE: u8 = 7;

pub const ENTITY_PLAYER: u8 = 1;
pub const ENTITY_VEHICLE: u8 = 2;
pub const ENTITY_PED: u8 = 3;

pub const NODE_IDENTITY: u8 = 1;
pub const NODE_APPEARANCE: u8 = 2;
pub const NODE_WEAPON: u8 = 3;
pub const NODE_VEHICLE: u8 = 4;
pub const NODE_HEALTH: u8 = 5;

pub const EVENT_JUMP: u8 = 1;
pub const EVENT_ENTER_VEHICLE: u8 = 2;
pub const EVENT_LEAVE_VEHICLE: u8 = 3;
pub const EVENT_SHOOT: u8 = 4;
pub const EVENT_TELEPORT: u8 = 10;

pub const KIND_HELLO_DEFORMATION: u8 = 65;
pub const KIND_DEFORMATION: u8 = 66;
pub const KIND_HELLO_VEH_HITS: u8 = 68;
pub const KIND_VEH_HIT: u8 = 69;
pub const KIND_HELLO_TUNING: u8 = 70;
pub const KIND_TUNING: u8 = 71;
pub const KIND_TUNING_ASK: u8 = 77;

pub const K_MAX_DATA: usize = 200;
pub const K_SPIN_MAX: f32 = 32.767;
pub const K_MAX_TUNING_ASK: usize = 6 + 4 * 64;
pub const K_MAX_TUNING: usize = 26 + 4 * K_MAX_INSTALLED;
pub const K_MAX_DEFORMATION: usize = 8 + 24 + 256 * 2 + 2048 * 12;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pose {
    pub pos: [f32; 3],
    pub heading: f32,
    pub vel: [f32; 3],
    pub flags: u8,
    pub rot: [f32; 2],
    pub has_spin: bool,
    pub spin: [f32; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub kind: u8,
    pub net: u16,
    pub owner: u16,
    pub local: u16,
    pub entity_kind: u8,
    pub node: u8,
    pub event: u8,
    pub blob_kind: u8,
    pub more: u8,
    pub version: u16,
    pub t: u32,
    pub data: Vec<u8>,
    pub baseline: Pose,
}

pub fn vehicle_tuning(net: u16, epoch: u16, revision: u32, equipment: &Equipment) -> Vec<u8> {
    if net == 0 || revision == 0 || tuning_validate(equipment).is_some() {
        return Vec::new();
    }
    let count = equipment.installed.len() as u16;
    let mut data = Vec::with_capacity(26 + 4 * equipment.installed.len());
    data.extend_from_slice(&net.to_le_bytes());
    data.extend_from_slice(&epoch.to_le_bytes());
    data.extend_from_slice(&revision.to_le_bytes());
    data.extend_from_slice(&equipment.model.to_le_bytes());
    data.extend_from_slice(&equipment.kit.to_le_bytes());
    data.extend_from_slice(&equipment.preset.to_le_bytes());
    data.extend_from_slice(&count.to_le_bytes());
    for item in &equipment.installed {
        data.extend_from_slice(&item.to_le_bytes());
    }
    data
}

pub fn read_vehicle_tuning(data: &[u8]) -> Option<(u16, u16, u32, Equipment)> {
    if data.len() < 30 || data.len() > K_MAX_TUNING {
        return None;
    }
    let count = u16::from_le_bytes(data[24..26].try_into().ok()?);
    if data.len() != 26 + 4 * usize::from(count) {
        return None;
    }
    let net = u16::from_le_bytes(data[0..2].try_into().ok()?);
    let epoch = u16::from_le_bytes(data[2..4].try_into().ok()?);
    let revision = u32::from_le_bytes(data[4..8].try_into().ok()?);
    let model = u64::from_le_bytes(data[8..16].try_into().ok()?);
    let kit = u32::from_le_bytes(data[16..20].try_into().ok()?);
    let preset = u32::from_le_bytes(data[20..24].try_into().ok()?);
    let mut installed = Vec::with_capacity(usize::from(count));
    for chunk in data[26..].chunks_exact(4) {
        installed.push(u32::from_le_bytes(chunk.try_into().ok()?));
    }
    let equipment = Equipment {
        model,
        kit,
        preset,
        installed,
    };
    if net == 0 || revision == 0 || tuning_validate(&equipment).is_some() {
        return None;
    }
    Some((net, epoch, revision, equipment))
}

pub fn read_tuning_ask(data: &[u8]) -> Option<(u16, u16, Hashes, Hashes)> {
    if data.len() < 10
        || data.len() > K_MAX_TUNING_ASK
        || data.len() != 6 + 4 * (usize::from(data[4]) + usize::from(data[5]))
    {
        return None;
    }
    let net = u16::from_le_bytes(data[0..2].try_into().ok()?);
    let epoch = u16::from_le_bytes(data[2..4].try_into().ok()?);
    let emptied_len = usize::from(data[4]);
    let items_len = usize::from(data[5]);
    let mut emptied = Vec::with_capacity(emptied_len);
    let mut items = Vec::with_capacity(items_len);
    for chunk in data[6..6 + 4 * emptied_len].chunks_exact(4) {
        emptied.push(u32::from_le_bytes(chunk.try_into().ok()?));
    }
    for chunk in data[6 + 4 * emptied_len..].chunks_exact(4) {
        items.push(u32::from_le_bytes(chunk.try_into().ok()?));
    }
    if net == 0 || tuning_contains(&emptied, 0) || tuning_contains(&items, 0) {
        return None;
    }
    Some((net, epoch, emptied, items))
}

pub fn deformation(net: u16, epoch: u16, revision: u32, shape: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(8 + shape.len());
    data.extend_from_slice(&net.to_le_bytes());
    data.extend_from_slice(&epoch.to_le_bytes());
    data.extend_from_slice(&revision.to_le_bytes());
    data.extend_from_slice(shape);
    data
}

pub fn wrap_token(token: u32, dgram: &[u8]) -> Vec<u8> {
    if dgram.len() < 3 || dgram[0] != b'V' || dgram[1] != b'M' {
        return dgram.to_vec();
    }
    let mut out = Vec::with_capacity(dgram.len() + 5);
    out.push(b'V');
    out.push(b'M');
    out.push(TOKEN_WRAP);
    out.extend_from_slice(&token.to_le_bytes());
    out.extend_from_slice(&dgram[2..]);
    out
}

pub fn unwrap_token(b: &[u8]) -> Option<(u32, Vec<u8>)> {
    if b.len() < 8 || b[0] != b'V' || b[1] != b'M' || b[2] != TOKEN_WRAP {
        return None;
    }
    let token = u32::from_le_bytes(b[3..7].try_into().ok()?);
    let mut inner = Vec::with_capacity(b.len() - 5);
    inner.push(b'V');
    inner.push(b'M');
    inner.extend_from_slice(&b[7..]);
    Some((token, inner))
}

pub fn tdiff(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b) as i32
}

pub struct Writer {
    pub b: Vec<u8>,
}

impl Writer {
    pub fn new(kind: u8) -> Self {
        Writer {
            b: vec![b'V', b'M', kind],
        }
    }

    pub fn put_u8(&mut self, v: u8) {
        self.b.push(v);
    }

    pub fn put_u16(&mut self, v: u16) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub fn put_u32(&mut self, v: u32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub fn put_i16(&mut self, v: i16) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub fn put_f32(&mut self, v: f32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }

    pub fn str(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let n = bytes.len().min(32);
        self.put_u8(n as u8);
        self.b.extend_from_slice(&bytes[..n]);
    }

    pub fn pose(&mut self, p: &Pose) {
        for v in p.pos {
            self.put_f32(v);
        }
        self.put_f32(p.heading);
        for v in p.vel {
            self.put_f32(v);
        }
        self.put_u8(p.flags);
        self.put_f32(p.rot[0]);
        self.put_f32(p.rot[1]);
    }

    pub fn spin(&mut self, s: &[f32; 3]) {
        for v in s {
            let value = if v.is_finite() {
                v.clamp(-K_SPIN_MAX, K_SPIN_MAX)
            } else {
                0.0
            };
            let rounded = (value * 1000.0).round() as i16;
            self.put_i16(rounded);
        }
    }

    pub fn bytes(&mut self, d: &[u8]) {
        let n = d.len().min(K_MAX_DATA);
        self.put_u8(n as u8);
        self.b.extend_from_slice(&d[..n]);
    }

    pub fn item(&mut self, it: &Item) {
        self.put_u8(it.kind);
        match it.kind {
            ITEM_ENTITY => {
                self.put_u16(it.net);
                self.put_u16(it.owner);
                self.put_u8(it.entity_kind);
                self.put_u16(it.local);
            }
            ITEM_PLAYER_BASELINE => {
                self.put_u16(it.net);
                self.put_u32(it.t);
                self.pose(&it.baseline);
            }
            ITEM_GONE => {
                self.put_u16(it.net);
            }
            ITEM_NODE => {
                self.put_u16(it.net);
                self.put_u8(it.node);
                self.put_u16(it.version);
                self.bytes(&it.data);
            }
            ITEM_EVENT => {
                self.put_u16(it.net);
                self.put_u32(it.t);
                self.put_u8(it.event);
                self.bytes(&it.data);
            }
            ITEM_CLAIM => {
                self.put_u16(it.local);
                self.put_u8(it.entity_kind);
            }
            ITEM_BLOB => {
                self.put_u8(it.blob_kind);
                self.put_u8(it.more);
                self.bytes(&it.data);
            }
            _ => {}
        }
    }
}

pub struct Reader<'a> {
    pub p: &'a [u8],
    pub ok: bool,
}

fn read_i24(r: &mut Reader<'_>) -> i32 {
    if r.p.len() < 3 {
        r.ok = false;
        return 0;
    }
    let v = i32::from(r.p[0]) | (i32::from(r.p[1]) << 8) | (i32::from(r.p[2]) << 16);
    let v = if v & 0x800000 != 0 { v | !0xFFFFFF } else { v };
    r.p = &r.p[3..];
    v
}

impl<'a> Reader<'a> {
    pub fn new(p: &'a [u8]) -> Self {
        Reader { p, ok: true }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.p.len() < n {
            self.ok = false;
            return None;
        }
        let (head, tail) = self.p.split_at(n);
        self.p = tail;
        Some(head)
    }

    pub fn get_u8(&mut self) -> u8 {
        self.take(1).map_or(0, |b| b[0])
    }

    pub fn get_u16(&mut self) -> u16 {
        self.take(2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn get_u32(&mut self) -> u32 {
        self.take(4).map_or(0, |b| {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    }

    pub fn get_u64(&mut self) -> u64 {
        self.take(8).map_or(0, |b| {
            u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        })
    }

    pub fn get_i16(&mut self) -> i16 {
        self.take(2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    }

    pub fn get_f32(&mut self) -> f32 {
        self.take(4).map_or(0.0, |b| {
            f32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    }

    pub fn f(&mut self) -> f32 {
        let v = self.get_f32();
        if !v.is_finite() {
            self.ok = false;
        }
        v
    }

    pub fn str_bytes(&mut self) -> Vec<u8> {
        let len = usize::from(self.get_u8());
        if !self.ok || len > 32 || self.p.len() < len {
            self.ok = false;
            return Vec::new();
        }
        let out = self.p[..len].to_vec();
        self.p = &self.p[len..];
        out
    }

    pub fn str(&mut self) -> String {
        String::from_utf8_lossy(&self.str_bytes()).into_owned()
    }

    pub fn pose(&mut self) -> Pose {
        let mut q = Pose::default();
        for v in &mut q.pos {
            *v = self.f();
        }
        q.heading = self.f();
        for v in &mut q.vel {
            *v = self.f();
        }
        q.flags = self.get_u8();
        q.rot[0] = self.f();
        q.rot[1] = self.f();
        q
    }

    pub fn spin(&mut self, out: &mut [f32; 3]) {
        for v in out.iter_mut() {
            *v = f32::from(self.get_i16()) / 1000.0;
        }
    }

    pub fn bytes(&mut self) -> Vec<u8> {
        let len = usize::from(self.get_u8());
        if !self.ok || len > K_MAX_DATA || self.p.len() < len {
            self.ok = false;
            return Vec::new();
        }
        let out = self.p[..len].to_vec();
        self.p = &self.p[len..];
        out
    }

    pub fn item(&mut self) -> Item {
        let mut it = Item::default();
        it.kind = self.get_u8();
        match it.kind {
            ITEM_ENTITY => {
                it.net = self.get_u16();
                it.owner = self.get_u16();
                it.entity_kind = self.get_u8();
                it.local = self.get_u16();
            }
            ITEM_PLAYER_BASELINE => {
                it.net = self.get_u16();
                it.t = self.get_u32();
                it.baseline = self.pose();
            }
            ITEM_GONE => {
                it.net = self.get_u16();
            }
            ITEM_NODE => {
                it.net = self.get_u16();
                it.node = self.get_u8();
                it.version = self.get_u16();
                it.data = self.bytes();
            }
            ITEM_EVENT => {
                it.net = self.get_u16();
                it.t = self.get_u32();
                it.event = self.get_u8();
                it.data = self.bytes();
            }
            ITEM_CLAIM => {
                it.local = self.get_u16();
                it.entity_kind = self.get_u8();
            }
            ITEM_BLOB => {
                it.blob_kind = self.get_u8();
                it.more = self.get_u8();
                it.data = self.bytes();
            }
            _ => {
                self.ok = false;
            }
        }
        it
    }
}

pub fn item_wire_size(it: &Item) -> usize {
    match it.kind {
        ITEM_ENTITY => 1 + 2 + 2 + 1 + 2,
        ITEM_GONE => 1 + 2,
        ITEM_PLAYER_BASELINE => 1 + 2 + 4 + 37,
        ITEM_NODE => 1 + 2 + 1 + 2 + 1 + it.data.len().min(K_MAX_DATA),
        ITEM_EVENT => 1 + 2 + 4 + 1 + 1 + it.data.len().min(K_MAX_DATA),
        ITEM_CLAIM => 1 + 2 + 1,
        ITEM_BLOB => 1 + 1 + 1 + 1 + it.data.len().min(K_MAX_DATA),
        _ => 1,
    }
}

pub fn unpack_snapshot(b: &[u8], out: &mut Vec<u8>) -> bool {
    if b.len() < 9 || b[8] > 1 {
        return false;
    }
    let header = if b[8] != 0 { 17 } else { 9 };
    if b.len() < header {
        return false;
    }
    out.clear();
    out.extend_from_slice(&b[..header]);
    out[2] = SNAPSHOT_QUANT;
    let mut pos = header;
    let mut row = [0u8; 25];
    for _ in 0..b[7] {
        if pos + 4 > b.len() {
            return false;
        }
        let changed = u32::from_le_bytes(b[pos..pos + 4].try_into().unwrap());
        pos += 4;
        if changed >> 25 != 0 {
            return false;
        }
        for (j, byte) in row.iter_mut().enumerate() {
            if changed & (1u32 << j) != 0 {
                if pos >= b.len() {
                    return false;
                }
                *byte = b[pos];
                pos += 1;
            }
        }
        let mask = row[6];
        if (mask & !(Q_ROT | Q_SPIN)) != (Q_POS | Q_HEADING | Q_VEL | Q_FLAGS) {
            return false;
        }
        let mut tail = 0usize;
        if mask & Q_ROT != 0 {
            tail += 4;
        }
        if mask & Q_SPIN != 0 {
            tail += 6;
        }
        if pos + tail > b.len() {
            return false;
        }
        out.extend_from_slice(&row);
        out.extend_from_slice(&b[pos..pos + tail]);
        pos += tail;
    }
    pos == b.len()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantEntry {
    pub net: u16,
    pub t: u32,
    pub pose: Pose,
}

#[derive(Debug, Default)]
pub struct QuantDecoder {
    pub history: VecDeque<(u32, BTreeMap<u16, Pose>)>,
    pub last_snap_tick: u32,
    pub has_snap_tick: bool,
}

impl QuantDecoder {
    pub fn reset(&mut self) {
        self.history.clear();
        self.last_snap_tick = 0;
        self.has_snap_tick = false;
    }

    pub fn lookup(&self, base_tick: u32, net: u16, out: &mut Pose) -> bool {
        for (tick, entries) in self.history.iter().rev() {
            if *tick == base_tick {
                if let Some(pose) = entries.get(&net) {
                    *out = *pose;
                    return true;
                }
                return false;
            }
        }
        false
    }

    pub fn decode(&mut self, b: &[u8], out: &mut Vec<QuantEntry>) -> Option<QuantHeader> {
        out.clear();
        if b.len() < 9 || b[0] != b'V' || b[1] != b'M' {
            return None;
        }
        let expanded;
        let src: &[u8] = if b[2] == SNAPSHOT_PACKED {
            let mut buf = Vec::new();
            if !unpack_snapshot(b, &mut buf) {
                return None;
            }
            expanded = buf;
            &expanded
        } else if b[2] == SNAPSHOT_QUANT {
            b
        } else {
            return None;
        };
        let mut r = Reader::new(&src[3..]);
        let tick = r.get_u32();
        let count = r.get_u8();
        let flags = r.get_u8();
        let ack = if flags & 1 != 0 {
            Some((r.get_u32(), r.get_u32()))
        } else {
            None
        };
        let base_tick = if flags & 2 != 0 { r.get_u32() } else { 0 };
        if !r.ok {
            return None;
        }
        let mut snap_map: BTreeMap<u16, Pose> = if base_tick != 0 {
            self.history
                .iter()
                .rev()
                .find(|(tick, _)| *tick == base_tick)
                .map(|(_, entries)| entries.clone())
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        out.reserve(usize::from(count));
        for _ in 0..count {
            let net = r.get_u16();
            let t = r.get_u32();
            let mask = r.get_u8();
            let mut p = Pose::default();
            if base_tick != 0 {
                self.lookup(base_tick, net, &mut p);
            }
            if mask & Q_POS != 0 {
                p.pos[0] = read_i24(&mut r) as f32 / 1000.0;
                p.pos[1] = read_i24(&mut r) as f32 / 1000.0;
                p.pos[2] = read_i24(&mut r) as f32 / 1000.0;
            } else if mask & Q_POS_DELTA != 0 {
                p.pos[0] += r.get_i16() as f32 / 1000.0;
                p.pos[1] += r.get_i16() as f32 / 1000.0;
                p.pos[2] += r.get_i16() as f32 / 1000.0;
            }
            if mask & Q_HEADING != 0 {
                p.heading = r.get_u16() as f32 * (360.0 / 65536.0);
            }
            if mask & Q_VEL != 0 {
                p.vel[0] = r.get_i16() as f32 / 100.0;
                p.vel[1] = r.get_i16() as f32 / 100.0;
                p.vel[2] = r.get_i16() as f32 / 100.0;
            }
            if mask & Q_FLAGS != 0 {
                p.flags = r.get_u8();
            }
            if mask & Q_ROT != 0 {
                p.rot[0] = r.get_i16() as f32 / 100.0;
                p.rot[1] = r.get_i16() as f32 / 100.0;
            }
            if mask & Q_SPIN != 0 {
                p.has_spin = true;
                r.spin(&mut p.spin);
            }
            if !r.ok {
                return None;
            }
            snap_map.insert(net, p);
            out.push(QuantEntry { net, t, pose: p });
        }
        if !r.ok {
            return None;
        }
        self.last_snap_tick = tick;
        self.has_snap_tick = true;
        let same = self
            .history
            .back()
            .is_some_and(|(hist_tick, _)| *hist_tick == tick);
        if same {
            let back = self.history.back_mut().unwrap();
            for entry in out.iter() {
                back.1.insert(entry.net, entry.pose);
            }
        } else {
            self.history.push_back((tick, snap_map));
            while self.history.len() > 128 {
                self.history.pop_front();
            }
        }
        Some(QuantHeader { tick, ack })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantHeader {
    pub tick: u32,
    pub ack: Option<(u32, u32)>,
}

#[derive(Debug)]
pub struct RelSend {
    pub next: u32,
    pub resent: u32,
    pub pending: BTreeMap<u32, (Item, u64)>,
    pub first_sent: BTreeMap<u32, u64>,
    pub srtt: f64,
    pub rttvar: f64,
    pub adaptive: bool,
    pub rto_mode: bool,
    pub fast_retransmit: bool,
    pub fast_resents: u32,
    pub fast_due: BTreeMap<u32, u64>,
    pub resend_ms: u64,
    pub min_resend_ms: u64,
}

impl Default for RelSend {
    fn default() -> Self {
        Self {
            next: 1,
            resent: 0,
            pending: BTreeMap::new(),
            first_sent: BTreeMap::new(),
            srtt: -1.0,
            rttvar: -1.0,
            adaptive: true,
            rto_mode: false,
            fast_retransmit: false,
            fast_resents: 0,
            fast_due: BTreeMap::new(),
            resend_ms: 200,
            min_resend_ms: 60,
        }
    }
}

impl RelSend {
    pub fn push(&mut self, it: Item) -> u32 {
        let seq = self.next;
        self.pending.insert(seq, (it, 0));
        self.next = self.next.wrapping_add(1);
        seq
    }

    pub fn resend_after(&self) -> u64 {
        if self.rto_mode && self.srtt >= 0.0 {
            let rto = if self.rttvar >= 0.0 {
                self.srtt + 4.0 * self.rttvar
            } else {
                self.srtt * 2.0
            };
            let w = rto.round() as u64;
            return if w < 40 {
                40
            } else if w > 500 {
                500
            } else {
                w
            };
        }
        if !self.adaptive || self.srtt < 0.0 {
            return self.resend_ms;
        }
        let w = (self.srtt * 2.0) as u64 + 30;
        if w < self.min_resend_ms {
            self.min_resend_ms
        } else if w > self.resend_ms {
            self.resend_ms
        } else {
            w
        }
    }

    fn fast_cool(&self) -> u64 {
        if self.srtt >= 0.0 {
            (self.srtt * 0.6).clamp(25.0, 150.0) as u64
        } else {
            40
        }
    }

    pub fn due<F: FnMut(&Writer)>(&mut self, now: u64, max: usize, mut send: F) {
        let mut n = 0usize;
        let wait = self.resend_after();
        let fast_cool = self.fast_cool();
        for (&seq, e) in self.pending.iter_mut() {
            if n >= max {
                break;
            }
            if e.1 != 0 {
                let is_fast = self.fast_retransmit
                    && self.fast_due.get(&seq).is_some_and(|&t| now >= t)
                    && now.wrapping_sub(e.1) >= fast_cool;
                if !is_fast && now.wrapping_sub(e.1) < wait {
                    continue;
                }
                self.resent += 1;
                if is_fast {
                    self.fast_resents += 1;
                    self.fast_due.remove(&seq);
                }
                self.first_sent.remove(&seq);
            } else {
                self.first_sent.insert(seq, now);
            }
            e.1 = if now != 0 { now } else { 1 };
            let mut w = Writer::new(REL);
            w.put_u32(seq);
            w.item(&e.0);
            send(&w);
            n += 1;
        }
    }

    pub fn due_batches<F: FnMut(&Writer)>(
        &mut self,
        now: u64,
        max_items: usize,
        max_bytes: usize,
        ack_upto: u32,
        ack_mask: u32,
        mut send: F,
    ) -> usize {
        let mut picked: Vec<u32> = Vec::new();
        let wait = self.resend_after();
        let fast_cool = self.fast_cool();
        for (&seq, e) in self.pending.iter_mut() {
            if picked.len() >= max_items {
                break;
            }
            if e.1 != 0 {
                let is_fast = self.fast_retransmit
                    && self.fast_due.get(&seq).is_some_and(|&t| now >= t)
                    && now.wrapping_sub(e.1) >= fast_cool;
                if !is_fast && now.wrapping_sub(e.1) < wait {
                    continue;
                }
                self.resent += 1;
                if is_fast {
                    self.fast_resents += 1;
                    self.fast_due.remove(&seq);
                }
                self.first_sent.remove(&seq);
            } else {
                self.first_sent.insert(seq, now);
            }
            e.1 = if now != 0 { now } else { 1 };
            picked.push(seq);
        }
        if picked.is_empty() {
            return 0;
        }
        let max_bytes = max_bytes.max(256);
        let mut sent_batches = 0usize;
        let mut idx = 0usize;
        while idx < picked.len() {
            let mut w = Writer::new(REL_BATCH);
            w.put_u32(ack_upto);
            w.put_u32(ack_mask);
            let count_at = w.b.len();
            w.put_u8(0);
            let mut count = 0u8;
            while idx < picked.len() && count < 255 {
                let seq = picked[idx];
                let need = {
                    let item = &self.pending[&seq].0;
                    4 + item_wire_size(item)
                };
                if count > 0 && w.b.len() + need > max_bytes {
                    break;
                }
                {
                    let item = &self.pending[&seq].0;
                    w.put_u32(seq);
                    w.item(item);
                }
                count += 1;
                idx += 1;
            }
            w.b[count_at] = count;
            send(&w);
            sent_batches += 1;
        }
        sent_batches
    }

    pub fn ack_one(&mut self, seq: u32, now: u64) {
        self.fast_due.remove(&seq);
        if self.pending.remove(&seq).is_none() {
            return;
        }
        let Some(&sent_at) = self.first_sent.get(&seq) else {
            return;
        };
        if now != 0 {
            let rtt = now.wrapping_sub(sent_at) as f64;
            if self.srtt < 0.0 {
                self.srtt = rtt;
                self.rttvar = rtt * 0.5;
            } else {
                self.rttvar = if self.rttvar < 0.0 {
                    (self.srtt - rtt).abs()
                } else {
                    self.rttvar * 0.75 + (self.srtt - rtt).abs() * 0.25
                };
                self.srtt = self.srtt * 0.875 + rtt * 0.125;
            }
        }
        self.first_sent.remove(&seq);
    }

    pub fn on_ack(&mut self, upto: u32, mask: u32, now: u64) {
        let mut acked: Vec<u32> = self
            .pending
            .range(..=upto)
            .map(|(&seq, _)| seq)
            .collect();
        let mut highest = upto;
        for i in 0..32u32 {
            if mask & (1u32 << i) != 0 {
                let s = upto.wrapping_add(2).wrapping_add(i);
                acked.push(s);
                highest = s;
            }
        }
        for s in acked {
            self.ack_one(s, now);
        }
        if self.fast_retransmit && mask != 0 {
            for (&seq, e) in self.pending.iter() {
                if e.1 != 0 && (highest.wrapping_sub(seq) as i32) > 0 {
                    self.fast_due.entry(seq).or_insert(now);
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct RelRecv {
    pub next: u32,
    pub early: BTreeMap<u32, Item>,
    pub ack_due: bool,
    pub held_since: u64,
    pub stalls: u32,
    pub stall_ms_sum: u64,
    pub stall_ms_max: u64,
}

impl Default for RelRecv {
    fn default() -> Self {
        Self {
            next: 1,
            early: BTreeMap::new(),
            ack_due: false,
            held_since: 0,
            stalls: 0,
            stall_ms_sum: 0,
            stall_ms_max: 0,
        }
    }
}

impl RelRecv {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_rel(&mut self, seq: u32, it: Item, now: u64) -> Vec<Item> {
        self.ack_due = true;
        let mut out = Vec::new();
        let ahead = seq.wrapping_sub(self.next);
        if ahead >= 4096 {
            return out;
        }
        if ahead > 0 {
            self.early.insert(seq, it);
            if now != 0 && self.held_since == 0 {
                self.held_since = now;
            }
            return out;
        }
        out.push(it);
        self.next = self.next.wrapping_add(1);
        while let Some(item) = self.early.remove(&self.next) {
            out.push(item);
            self.next = self.next.wrapping_add(1);
        }
        if self.held_since != 0 && self.early.is_empty() {
            let held = if now > self.held_since {
                now - self.held_since
            } else {
                0
            };
            self.stalls += 1;
            self.stall_ms_sum += held;
            if held > self.stall_ms_max {
                self.stall_ms_max = held;
            }
            self.held_since = 0;
        }
        out
    }

    pub fn ack_pair(&self) -> (u32, u32) {
        let upto = self.next.wrapping_sub(1);
        let mut mask = 0u32;
        for i in 0..32u32 {
            if self
                .early
                .contains_key(&upto.wrapping_add(2).wrapping_add(i))
            {
                mask |= 1u32 << i;
            }
        }
        (upto, mask)
    }

    pub fn ack(&self) -> Writer {
        let mut w = Writer::new(ACK);
        let (upto, mask) = self.ack_pair();
        w.put_u32(upto);
        w.put_u32(mask);
        w
    }

    pub fn ack_with_snap(&self, snap_tick: u32) -> Writer {
        let mut w = self.ack();
        w.put_u32(snap_tick);
        w
    }
}

#[derive(Debug)]
pub struct ClockSync {
    pub samples: VecDeque<(u64, i64)>,
    pub have: bool,
    pub offset: i64,
    pub rtt_ms: i32,
}

impl Default for ClockSync {
    fn default() -> Self {
        Self {
            samples: VecDeque::new(),
            have: false,
            offset: 0,
            rtt_ms: -1,
        }
    }
}

impl ClockSync {
    pub fn on_pong(&mut self, sent: u64, server_ms: u64, now: u64) {
        if sent > now {
            return;
        }
        let rtt = now - sent;
        let offset =
            server_ms as i64 + (rtt / 2) as i64 - now as i64;
        self.samples.push_back((rtt, offset));
        if self.samples.len() > 8 {
            self.samples.pop_front();
        }
        if let Some(&best) = self.samples.iter().min_by_key(|&&(rtt, off)| (rtt, off)) {
            self.offset = best.1;
            self.rtt_ms = best.0 as i32;
            self.have = true;
        }
    }

    pub fn server_now(&self, now: u64) -> u32 {
        (now as i64 + self.offset) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning_replica::Equipment;

    fn demo_pose() -> Pose {
        Pose {
            pos: [1.5, -2.25, 3.0],
            heading: 90.0,
            vel: [4.5, -6.0, 0.25],
            flags: 7,
            rot: [0.5, -0.75],
            has_spin: true,
            spin: [1.25, -2.0, 0.125],
        }
    }

    fn demo_item(kind: u8) -> Item {
        let mut it = Item {
            kind,
            net: 17,
            owner: 33,
            local: 9,
            entity_kind: ENTITY_VEHICLE,
            node: NODE_PLATE,
            event: 4,
            blob_kind: KIND_TUNING,
            more: 1,
            version: 3,
            t: 0x1234_5678,
            data: vec![1, 2, 3, 4],
            baseline: demo_pose(),
        };
        if kind == ITEM_GONE || kind == ITEM_CLAIM {
            it.data.clear();
        }
        it
    }

    fn read_item_from(b: &[u8]) -> Item {
        let mut r = Reader::new(b);
        r.item()
    }

    fn snapshot_header(
        kind: u8,
        tick: u32,
        count: u8,
        flags: u8,
        ack: Option<(u32, u32)>,
        base: Option<u32>,
    ) -> Vec<u8> {
        let mut d = vec![b'V', b'M', kind];
        d.extend_from_slice(&tick.to_le_bytes());
        d.push(count);
        d.push(flags);
        if let Some((u, m)) = ack {
            d.extend_from_slice(&u.to_le_bytes());
            d.extend_from_slice(&m.to_le_bytes());
        }
        if let Some(b) = base {
            d.extend_from_slice(&b.to_le_bytes());
        }
        d
    }

    fn put_i24(v: &mut Vec<u8>, x: i32) {
        let b = x.to_le_bytes();
        v.extend_from_slice(&b[..3]);
    }

    fn pack_rows(full: &[u8]) -> Vec<u8> {
        let header = if full[8] & 1 != 0 { 17 } else { 9 };
        let mut out = full[..header].to_vec();
        out[2] = SNAPSHOT_PACKED;
        let mut pos = header;
        let mut prev = [0u8; 25];
        for _ in 0..full[7] {
            let row = &full[pos..pos + 25];
            pos += 25;
            let mut changed = 0u32;
            let mut bytes = Vec::new();
            for i in 0..25 {
                if row[i] != prev[i] {
                    changed |= 1u32 << i;
                    bytes.push(row[i]);
                }
            }
            out.extend_from_slice(&changed.to_le_bytes());
            out.extend(bytes);
            let mut tail = 0usize;
            if row[6] & Q_ROT != 0 {
                tail += 4;
            }
            if row[6] & Q_SPIN != 0 {
                tail += 6;
            }
            out.extend_from_slice(&full[pos..pos + tail]);
            pos += tail;
            prev.copy_from_slice(row);
        }
        out
    }

    #[test]
    fn tuning_and_ask_wire_formats() {
        let eq = Equipment {
            model: 0x1122_3344_5566_7788,
            kit: 12,
            preset: 34,
            installed: vec![100, 200, 300],
        };
        let data = vehicle_tuning(7, 8, 9, &eq);
        assert_eq!(data.len(), 26 + 12);
        assert!(data.len() <= K_MAX_TUNING);
        let (net, epoch, rev, back) = read_vehicle_tuning(&data).unwrap();
        assert_eq!((net, epoch, rev), (7, 8, 9));
        assert_eq!(back, eq);
        assert!(vehicle_tuning(0, 8, 9, &eq).is_empty());
        assert!(vehicle_tuning(7, 8, 0, &eq).is_empty());
        let mut bad = eq.clone();
        bad.installed.push(100);
        assert!(vehicle_tuning(7, 8, 9, &bad).is_empty());
        assert!(read_vehicle_tuning(&data[..29]).is_none());
        let mut short_count = data.clone();
        short_count[24] = 4;
        assert!(read_vehicle_tuning(&short_count).is_none());
        assert!(read_vehicle_tuning(&[0u8; 40]).is_none());

        let mut ask = Vec::new();
        ask.extend_from_slice(&11u16.to_le_bytes());
        ask.extend_from_slice(&12u16.to_le_bytes());
        ask.push(2);
        ask.push(1);
        ask.extend_from_slice(&501u32.to_le_bytes());
        ask.extend_from_slice(&502u32.to_le_bytes());
        ask.extend_from_slice(&503u32.to_le_bytes());
        assert_eq!(ask.len(), 18);
        let (net, epoch, emptied, items) = read_tuning_ask(&ask).unwrap();
        assert_eq!((net, epoch), (11, 12));
        assert_eq!(emptied, vec![501, 502]);
        assert_eq!(items, vec![503]);
        let mut zero = ask.clone();
        zero[6..10].copy_from_slice(&0u32.to_le_bytes());
        assert!(read_tuning_ask(&zero).is_none());
        let mut zero_item = ask.clone();
        zero_item[14..18].copy_from_slice(&0u32.to_le_bytes());
        assert!(read_tuning_ask(&zero_item).is_none());
        assert!(read_tuning_ask(&ask[..ask.len() - 1]).is_none());
        assert!(read_tuning_ask(&[0u8; 9]).is_none());
        let mut net_zero = ask.clone();
        net_zero[0..2].copy_from_slice(&0u16.to_le_bytes());
        assert!(read_tuning_ask(&net_zero).is_none());
    }

    #[test]
    fn deformation_tokens_and_tdiff() {
        let shape = vec![1, 2, 3, 4, 5];
        let data = deformation(0x1234, 0x5678, 0x9ABC_DEF0, &shape);
        assert_eq!(&data[..2], &0x1234u16.to_le_bytes());
        assert_eq!(&data[2..4], &0x5678u16.to_le_bytes());
        assert_eq!(&data[4..8], &0x9ABC_DEF0u32.to_le_bytes());
        assert_eq!(&data[8..], &shape[..]);
        assert!(K_MAX_DEFORMATION >= data.len());

        let dgram = vec![b'V', b'M', 44, 1, 2];
        let wrapped = wrap_token(0xDEAD_BEEF, &dgram);
        assert_eq!(wrapped[2], TOKEN_WRAP);
        assert_eq!(&wrapped[..2], b"VM");
        assert_eq!(&wrapped[3..7], &0xDEAD_BEEFu32.to_le_bytes());
        assert_eq!(&wrapped[7..], &[44, 1, 2]);
        let (token, inner) = unwrap_token(&wrapped).unwrap();
        assert_eq!(token, 0xDEAD_BEEF);
        assert_eq!(inner, dgram);
        let raw = vec![1, 2, 3];
        assert_eq!(wrap_token(5, &raw), raw);
        assert_eq!(wrap_token(5, &[b'V', b'M']), vec![b'V', b'M']);
        assert!(unwrap_token(&wrapped[..7]).is_none());
        let mut wrong = wrapped.clone();
        wrong[2] = 99;
        assert!(unwrap_token(&wrong).is_none());
        let mut magic = wrapped.clone();
        magic[0] = b'X';
        assert!(unwrap_token(&magic).is_none());

        assert_eq!(tdiff(10, 4), 6);
        assert_eq!(tdiff(4, 10), -6);
        assert_eq!(tdiff(0, u32::MAX), 1);
        assert_eq!(tdiff(u32::MAX, 0), -1);
    }

    #[test]
    fn writer_reader_pose_spin_bytes_and_items() {
        let pose = demo_pose();
        let mut w = Writer::new(MOVE);
        w.str("hello world");
        w.pose(&pose);
        w.spin(&[f32::NAN, 40.0, -40.0]);
        w.bytes(&[9u8; 250]);
        let mut r = Reader::new(&w.b[3..]);
        assert_eq!(r.str(), "hello world");
        let back = r.pose();
        let expected_pose = Pose {
            has_spin: false,
            spin: [0.0; 3],
            ..pose
        };
        assert_eq!(back, expected_pose);
        let mut spin = [0.0f32; 3];
        r.spin(&mut spin);
        assert_eq!(spin, [0.0, K_SPIN_MAX, -K_SPIN_MAX]);
        assert_eq!(r.bytes(), vec![9u8; K_MAX_DATA]);
        assert!(r.ok);
        assert!(r.p.is_empty());

        let mut long = Writer::new(HELLO);
        long.str("abcdefghijklmnopqrstuvwxyz0123456789");
        let b = &long.b[3..];
        assert_eq!(b[0], 32);
        assert_eq!(b.len(), 33);

        let mut bad = Writer::new(PONG);
        bad.put_u8(33);
        bad.b.extend_from_slice(&[b'x'; 33]);
        let mut rb = Reader::new(&bad.b[3..]);
        assert_eq!(rb.str(), "");
        assert!(!rb.ok);

        let mut short = Reader::new(&[]);
        assert_eq!(short.get_u16(), 0);
        assert!(!short.ok);

        for &kind in &[
            ITEM_ENTITY,
            ITEM_GONE,
            ITEM_PLAYER_BASELINE,
            ITEM_NODE,
            ITEM_EVENT,
            ITEM_CLAIM,
            ITEM_BLOB,
        ] {
            let it = demo_item(kind);
            let mut iw = Writer::new(REL);
            iw.item(&it);
            let decoded = read_item_from(&iw.b[3..]);
            assert!(iw.b.len() - 3 == item_wire_size(&it));
            assert_eq!(decoded.kind, kind);
            match kind {
                ITEM_ENTITY => {
                    assert_eq!(decoded.net, 17);
                    assert_eq!(decoded.owner, 33);
                    assert_eq!(decoded.entity_kind, ENTITY_VEHICLE);
                    assert_eq!(decoded.local, 9);
                }
                ITEM_GONE => assert_eq!(decoded.net, 17),
                ITEM_PLAYER_BASELINE => {
                    assert_eq!(decoded.net, 17);
                    assert_eq!(decoded.t, 0x1234_5678);
                    let plain = Pose {
                        has_spin: false,
                        spin: [0.0; 3],
                        ..demo_pose()
                    };
                    assert_eq!(decoded.baseline, plain);
                }
                ITEM_NODE => {
                    assert_eq!(decoded.node, NODE_PLATE);
                    assert_eq!(decoded.version, 3);
                    assert_eq!(decoded.data, vec![1, 2, 3, 4]);
                }
                ITEM_EVENT => {
                    assert_eq!(decoded.event, 4);
                    assert_eq!(decoded.t, 0x1234_5678);
                    assert_eq!(decoded.data, vec![1, 2, 3, 4]);
                }
                ITEM_CLAIM => {
                    assert_eq!(decoded.local, 9);
                    assert_eq!(decoded.entity_kind, ENTITY_VEHICLE);
                }
                ITEM_BLOB => {
                    assert_eq!(decoded.blob_kind, KIND_TUNING);
                    assert_eq!(decoded.more, 1);
                    assert_eq!(decoded.data, vec![1, 2, 3, 4]);
                }
                _ => {}
            }
        }
        let unknown = Item { kind: 200, ..Item::default() };
        assert_eq!(item_wire_size(&unknown), 1);
        let mut uw = Writer::new(REL);
        uw.item(&unknown);
        assert_eq!(uw.b.len(), 4);
        let mut ur = Reader::new(&uw.b[3..]);
        assert_eq!(ur.item().kind, 200);
        assert!(!ur.ok);

        let big = Item {
            kind: ITEM_BLOB,
            blob_kind: 1,
            more: 0,
            data: vec![1; 220],
            ..Item::default()
        };
        let mut bw = Writer::new(REL);
        bw.item(&big);
        assert_eq!(bw.b.len() - 3, 1 + 1 + 1 + 1 + K_MAX_DATA);
        assert_eq!(item_wire_size(&big), 1 + 1 + 1 + 1 + K_MAX_DATA);
    }

    #[test]
    fn snapshot_unpack_and_quant_decode() {
        let mut full = snapshot_header(SNAPSHOT_QUANT, 1000, 2, 1, Some((77, 0x55)), None);
        for (net, t, pos, heading, vel, flags, rot, spin) in [
            (
                5u16,
                77u32,
                [1.25f32, -2.5, 3.0],
                90.0f32,
                [1.5f32, -2.0, 0.5],
                1u8,
                None,
                None,
            ),
            (
                6,
                88,
                [-4.0, 5.0, -6.5],
                180.0,
                [-0.25, 3.0, -4.0],
                2,
                Some([0.5f32, -0.75]),
                Some([1.25f32, -2.0, 0.125]),
            ),
        ] {
            full.extend_from_slice(&net.to_le_bytes());
            full.extend_from_slice(&t.to_le_bytes());
            let mut mask = Q_POS | Q_HEADING | Q_VEL | Q_FLAGS;
            if rot.is_some() {
                mask |= Q_ROT;
            }
            if spin.is_some() {
                mask |= Q_SPIN;
            }
            full.push(mask);
            for v in pos {
                put_i24(&mut full, (v * 1000.0).round() as i32);
            }
            full.extend_from_slice(&(((heading / 360.0) * 65536.0).round() as u16).to_le_bytes());
            for v in vel {
                full.extend_from_slice(&((v * 100.0).round() as i16).to_le_bytes());
            }
            full.push(flags);
            if let Some(r) = rot {
                for v in r {
                    full.extend_from_slice(&((v * 100.0).round() as i16).to_le_bytes());
                }
            }
            if let Some(s) = spin {
                for v in s {
                    full.extend_from_slice(&((v * 1000.0).round() as i16).to_le_bytes());
                }
            }
        }
        let packed = pack_rows(&full);
        assert_eq!(packed[2], SNAPSHOT_PACKED);
        assert!(packed.len() < full.len());
        let mut expanded = Vec::new();
        assert!(unpack_snapshot(&packed, &mut expanded));
        assert_eq!(expanded, full);
        let mut bad = packed.clone();
        bad[8] = 2;
        assert!(!unpack_snapshot(&bad, &mut expanded));
        assert!(!unpack_snapshot(&packed[..8], &mut expanded));
        let mut extra = packed.clone();
        extra.push(0);
        assert!(!unpack_snapshot(&extra, &mut expanded));

        let mut dec = QuantDecoder::default();
        let mut out = Vec::new();
        let header = dec.decode(&full, &mut out).unwrap();
        assert_eq!(header.tick, 1000);
        assert_eq!(header.ack, Some((77, 0x55)));
        assert!(dec.last_snap_tick == 1000 && dec.has_snap_tick);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].net, 5);
        assert_eq!(out[0].t, 77);
        assert!((out[0].pose.pos[0] - 1.25).abs() < 1e-4);
        assert!((out[0].pose.pos[1] + 2.5).abs() < 1e-4);
        assert!((out[0].pose.heading - 90.0).abs() < 0.01);
        assert_eq!(out[0].pose.vel, [1.5, -2.0, 0.5]);
        assert_eq!(out[0].pose.flags, 1);
        assert!(!out[0].pose.has_spin);
        assert_eq!(out[1].net, 6);
        assert_eq!(out[1].pose.rot, [0.5, -0.75]);
        assert!(out[1].pose.has_spin);
        assert_eq!(out[1].pose.spin, [1.25, -2.0, 0.125]);

        let mut out_packed = Vec::new();
        let mut dec2 = QuantDecoder::default();
        let h2 = dec2.decode(&packed, &mut out_packed).unwrap();
        assert_eq!(h2, header);
        assert_eq!(out_packed.len(), 2);
        assert_eq!(out_packed[1].pose, out[1].pose);

        let mut delta = snapshot_header(
            SNAPSHOT_QUANT,
            1001,
            1,
            2,
            None,
            Some(1000),
        );
        delta.extend_from_slice(&5u16.to_le_bytes());
        delta.extend_from_slice(&99u32.to_le_bytes());
        delta.push(Q_POS_DELTA | Q_HEADING | Q_VEL | Q_FLAGS);
        for d in [250i16, -500, 1000] {
            delta.extend_from_slice(&d.to_le_bytes());
        }
        delta.extend_from_slice(&32768u16.to_le_bytes());
        for d in [100i16, -200, 300] {
            delta.extend_from_slice(&d.to_le_bytes());
        }
        delta.push(9);
        let mut dout = Vec::new();
        let dh = dec.decode(&delta, &mut dout).unwrap();
        assert_eq!(dh.tick, 1001);
        assert_eq!(dout.len(), 1);
        assert!((dout[0].pose.pos[0] - 1.5).abs() < 1e-4);
        assert!((dout[0].pose.pos[1] + 3.0).abs() < 1e-4);
        assert!((dout[0].pose.pos[2] - 4.0).abs() < 1e-4);
        assert!((dout[0].pose.heading - 180.0).abs() < 0.01);
        assert_eq!(dout[0].pose.vel, [1.0, -2.0, 3.0]);
        assert_eq!(dout[0].pose.flags, 9);
        assert!(dec.lookup(1000, 5, &mut Pose::default()));
        assert!(!dec.lookup(1000, 999, &mut Pose::default()));
        assert!(dec.decode(&delta[..5], &mut dout).is_none());
        assert_eq!(dec.history.len(), 2);
        for i in 0..127u32 {
            let p = snapshot_header(SNAPSHOT_QUANT, 2000 + i, 0, 0, None, None);
            assert!(dec.decode(&p, &mut out).is_some());
        }
        assert_eq!(dec.history.len(), 128);
        dec.reset();
        assert!(dec.history.is_empty());
        assert!(!dec.has_snap_tick);
    }

    #[test]
    fn reliable_sender_retransmits_acks_and_batches() {
        let item = demo_item(ITEM_GONE);
        let mut tx = RelSend::default();
        assert_eq!(tx.push(item.clone()), 1);
        assert_eq!(tx.push(item.clone()), 2);
        assert_eq!(tx.resend_after(), 200);
        let mut sent = Vec::new();
        tx.due(1000, 10, |w| sent.push(w.b.clone()));
        assert_eq!(sent.len(), 2);
        assert_eq!(&sent[0][..3], &[b'V', b'M', REL]);
        assert_eq!(u32::from_le_bytes(sent[0][3..7].try_into().unwrap()), 1);
        assert_eq!(tx.first_sent.get(&1), Some(&1000));
        sent.clear();
        tx.due(1199, 10, |w| sent.push(w.b.clone()));
        assert!(sent.is_empty());
        tx.due(1200, 10, |w| sent.push(w.b.clone()));
        assert_eq!(sent.len(), 2);
        assert_eq!(tx.resent, 2);
        assert!(tx.first_sent.is_empty());

        let mut tx2 = RelSend::default();
        tx2.push(item.clone());
        let mut s2 = Vec::new();
        tx2.due(1000, 10, |w| s2.push(w.b.clone()));
        tx2.on_ack(1, 0, 1040);
        assert!(tx2.pending.is_empty());
        assert_eq!(tx2.srtt, 40.0);
        assert_eq!(tx2.rttvar, 20.0);
        assert_eq!(tx2.resend_after(), 110);
        tx2.pending.insert(2, (item.clone(), 0));
        tx2.due(2000, 10, |w| s2.push(w.b.clone()));
        tx2.on_ack(2, 0, 2030);
        assert!((tx2.srtt - 38.75).abs() < 1e-9);
        assert!((tx2.rttvar - 17.5).abs() < 1e-9);
        assert_eq!(tx2.resend_after(), 107);
        tx2.rto_mode = true;
        assert_eq!(tx2.resend_after(), 109);
        tx2.rttvar = -1.0;
        assert_eq!(tx2.resend_after(), 78);
        tx2.rto_mode = false;
        tx2.adaptive = false;
        assert_eq!(tx2.resend_after(), 200);

        let mut tx3 = RelSend::default();
        tx3.fast_retransmit = true;
        for _ in 0..3 {
            tx3.push(item.clone());
        }
        let mut s3 = Vec::new();
        tx3.due(1000, 10, |w| s3.push(w.b.clone()));
        tx3.on_ack(1, 1, 1050);
        assert_eq!(tx3.pending.keys().copied().collect::<Vec<_>>(), vec![2]);
        assert_eq!(tx3.fast_due.get(&2), Some(&1050));
        s3.clear();
        tx3.due(1051, 10, |w| s3.push(w.b.clone()));
        assert_eq!(s3.len(), 1);
        assert_eq!(tx3.fast_resents, 1);
        assert!(tx3.fast_due.is_empty());

        let mut tx4 = RelSend::default();
        for _ in 0..12 {
            tx4.push(Item {
                kind: ITEM_BLOB,
                blob_kind: 1,
                more: 0,
                data: vec![7; 20],
                ..Item::default()
            });
        }
        let mut batches = Vec::new();
        let n = tx4.due_batches(1000, 12, 256, 9, 3, |w| batches.push(w.b.clone()));
        assert_eq!(n, 2);
        assert_eq!(batches.len(), 2);
        assert_eq!(&batches[0][..3], &[b'V', b'M', REL_BATCH]);
        assert_eq!(u32::from_le_bytes(batches[0][3..7].try_into().unwrap()), 9);
        assert_eq!(u32::from_le_bytes(batches[0][7..11].try_into().unwrap()), 3);
        assert_eq!(batches[0][11] as usize + batches[1][11] as usize, 12);
        assert!(batches.iter().all(|b| b.len() <= 256));
        let mut acked = 0usize;
        for b in &batches {
            let count = b[11] as usize;
            let mut p = 12;
            for _ in 0..count {
                let seq = u32::from_le_bytes(b[p..p + 4].try_into().unwrap());
                assert!(seq >= 1 && seq <= 12);
                p += 4 + 1 + 1 + 1 + 1 + 20;
                acked += 1;
            }
            assert_eq!(p, b.len());
        }
        assert_eq!(acked, 12);
    }

    #[test]
    fn reliable_receiver_orders_acks_and_counts_stalls() {
        let mut rx = RelRecv::new();
        let a = Item { kind: ITEM_EVENT, event: 1, ..Item::default() };
        let b = Item { kind: ITEM_EVENT, event: 2, ..Item::default() };
        let c = Item { kind: ITEM_EVENT, event: 3, ..Item::default() };
        assert!(rx.on_rel(2, b.clone(), 100).is_empty());
        assert!(rx.ack_due);
        assert_eq!(rx.held_since, 100);
        let out = rx.on_rel(1, a.clone(), 130);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].event, 1);
        assert_eq!(out[1].event, 2);
        assert_eq!(rx.next, 3);
        assert_eq!(rx.stalls, 1);
        assert_eq!(rx.stall_ms_sum, 30);
        assert_eq!(rx.stall_ms_max, 30);
        assert_eq!(rx.held_since, 0);
        assert!(rx.on_rel(1, a.clone(), 140).is_empty());
        assert!(rx.on_rel(3, c.clone(), 150).is_empty() == false);
        assert_eq!(rx.next, 4);

        assert!(rx.on_rel(6, c.clone(), 200).is_empty());
        assert_eq!(rx.ack_pair(), (3, 1 << 1));
        let ack = rx.ack();
        assert_eq!(ack.b.len(), 11);
        assert_eq!(&ack.b[..3], &[b'V', b'M', ACK]);
        assert_eq!(u32::from_le_bytes(ack.b[3..7].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(ack.b[7..11].try_into().unwrap()), 2);
        let snap = rx.ack_with_snap(555);
        assert_eq!(snap.b.len(), 15);
        assert_eq!(u32::from_le_bytes(snap.b[11..15].try_into().unwrap()), 555);
        let out = rx.on_rel(4, b.clone(), 260);
        assert_eq!(out.len(), 1);
        let out = rx.on_rel(5, b.clone(), 260);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].event, 3);
        assert_eq!(rx.stalls, 2);
        assert_eq!(rx.stall_ms_sum, 90);
        assert_eq!(rx.stall_ms_max, 60);
        assert!(rx.on_rel(5, a, 300).is_empty());
        assert!(rx.early.is_empty());
        assert_eq!(rx.next, 7);
    }

    #[test]
    fn clock_sync_picks_best_of_last_eight() {
        let mut c = ClockSync::default();
        assert!(!c.have);
        assert_eq!(c.rtt_ms, -1);
        assert_eq!(c.server_now(100), 100);
        c.on_pong(200, 9999, 100);
        assert!(!c.have);
        c.on_pong(100, 500, 140);
        assert!(c.have);
        assert_eq!(c.rtt_ms, 40);
        assert_eq!(c.offset, 500 + 20 - 140);
        assert_eq!(c.server_now(200), 200 + 380);
        c.on_pong(200, 800, 300);
        assert_eq!(c.rtt_ms, 40);
        for i in 0..8u64 {
            let sent = 1000 + i * 100;
            c.on_pong(sent, 5000 + i, sent + 20);
        }
        assert_eq!(c.samples.len(), 8);
        assert_eq!(c.rtt_ms, 20);
        let expected = (5000 + 7) as i64 + 10 - (1700 + 20) as i64;
        assert_eq!(c.offset, expected);
    }
}
