use crate::dentpacket::{valid_point, Point, K_MAX_DESCRIPTORS, K_MAX_GROUPS, K_MAX_POINTS};

pub const K_BUILD: u32 = 1794606036;
pub const K_COUNT_RVA: u32 = 0x0A4B9C2C;
pub const K_TABLE_RVA: u32 = 0x0A4B9C30;
pub const K_MAX_RECORDS: u32 = 4096;
pub const K_MAX_ARRAY_COUNT: u32 = 65535;
pub const K_MASK: u64 = 0x1_0000_00FC;
pub const K_CAPTURE_FLAGS: u16 = 0x10;
pub const K_BLOCK_SIZE: usize = 40;
pub const K_BLOCK_OFFSET: u64 = 0x68;
pub const K_KEY_OFFSET: u64 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameFn {
    pub rva: u32,
    pub head: [u8; 16],
    pub what: &'static str,
}

pub const K_LOOKUP: GameFn = GameFn {
    rva: 0x024E_F550,
    head: [
        0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x05, 0xCF, 0xA6, 0xFC, 0x07, 0x48, 0x85,
        0xC0,
    ],
    what: "record count",
};

pub const K_TABLE: GameFn = GameFn {
    rva: 0x024E_F562,
    head: [
        0x4C, 0x8B, 0x15, 0xC7, 0xA6, 0xFC, 0x07, 0x48, 0xC1, 0xE0, 0x03, 0x45, 0x31, 0xDB, 0x4B,
        0x8B,
    ],
    what: "record table",
};

pub const K_CAPTURE: GameFn = GameFn {
    rva: 0x01C7_2D73,
    head: [
        0x48, 0x8D, 0x57, 0x68, 0x48, 0x89, 0xC1, 0x66, 0xC7, 0x47, 0x68, 0x10, 0x00, 0xE8, 0xEB,
        0x04,
    ],
    what: "deformation offset",
};

pub const K_POINTS: GameFn = GameFn {
    rva: 0x01C7_3472,
    head: [
        0x44, 0x89, 0x76, 0x0C, 0xF6, 0x06, 0x08, 0x75, 0x34, 0x48, 0x8B, 0x54, 0x24, 0x30, 0x41,
        0x89,
    ],
    what: "deformation points",
};

pub const K_GEOMETRY_FNS: [GameFn; 4] = [K_LOOKUP, K_TABLE, K_CAPTURE, K_POINTS];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Array {
    pub capacity: u32,
    pub count: u32,
    pub data: u64,
}

impl Array {
    pub fn valid<H: Host + ?Sized>(&self, host: &mut H) -> bool {
        if self.count > self.capacity {
            return false;
        }
        if self.count > K_MAX_ARRAY_COUNT {
            return false;
        }
        if self.count == 0 {
            return true;
        }
        host.plausible_ptr(self.data)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Block {
    pub flags: u16,
    pub reserved: [u8; 6],
    pub points: Array,
    pub groups: Array,
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn read_bytes(&mut self, addr: u64, len: usize) -> Option<Vec<u8>>;
    fn plausible_ptr(&mut self, p: u64) -> bool;
}

fn read_exact<H: Host + ?Sized>(host: &mut H, addr: u64, len: usize) -> Option<Vec<u8>> {
    let bytes = host.read_bytes(addr, len)?;
    if bytes.len() != len {
        return None;
    }
    Some(bytes)
}

fn read_u32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u32> {
    let b = read_exact(host, addr, 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let b = read_exact(host, addr, 8)?;
    Some(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn parse_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn parse_u64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
        bytes[at + 4],
        bytes[at + 5],
        bytes[at + 6],
        bytes[at + 7],
    ])
}

fn parse_array(bytes: &[u8], at: usize) -> Array {
    Array {
        capacity: parse_u32(bytes, at),
        count: parse_u32(bytes, at + 4),
        data: parse_u64(bytes, at + 8),
    }
}

pub fn parse_block(bytes: &[u8]) -> Option<Block> {
    if bytes.len() != K_BLOCK_SIZE {
        return None;
    }
    let flags = u16::from_le_bytes([bytes[0], bytes[1]]);
    let mut reserved = [0u8; 6];
    reserved.copy_from_slice(&bytes[2..8]);
    Some(Block {
        flags,
        reserved,
        points: parse_array(bytes, 8),
        groups: parse_array(bytes, 24),
    })
}

fn parse_point(bytes: &[u8], at: usize) -> Point {
    Point {
        x: f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]),
        y: f32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]),
        z: f32::from_le_bytes([bytes[at + 8], bytes[at + 9], bytes[at + 10], bytes[at + 11]]),
        unused: f32::from_le_bytes([bytes[at + 12], bytes[at + 13], bytes[at + 14], bytes[at + 15]]),
    }
}

pub fn sample<H: Host + ?Sized>(host: &mut H, id: u32) -> Result<Vec<u8>, &'static str> {
    let base = host.game_base();
    if base == 0 || host.game_version() != K_BUILD {
        return Err("unverified game build");
    }
    for f in K_GEOMETRY_FNS {
        if !host.head_matches(f.rva) {
            return Err("unverified game build");
        }
    }
    if id == 0 {
        return Err("no record table");
    }
    let Some(count) = read_u32(host, base.wrapping_add(u64::from(K_COUNT_RVA))) else {
        return Err("no record table");
    };
    if count == 0 || count > K_MAX_RECORDS {
        return Err("no record table");
    }
    let Some(table) = read_u64(host, base.wrapping_add(u64::from(K_TABLE_RVA))) else {
        return Err("no record table");
    };
    if !host.plausible_ptr(table) {
        return Err("no record table");
    }
    for i in 0..count {
        let entry = table.wrapping_add(u64::from(i) * 8);
        let Some(record) = read_u64(host, entry) else {
            continue;
        };
        if !host.plausible_ptr(record) {
            continue;
        }
        let Some(key) = read_u32(host, record.wrapping_add(K_KEY_OFFSET)) else {
            continue;
        };
        if key != id {
            continue;
        }
        let Some(mask) = read_u64(host, record) else {
            return Err("unsupported condition record");
        };
        if mask != K_MASK {
            return Err("unsupported condition record");
        }
        let Some(block_raw) = read_exact(host, record.wrapping_add(K_BLOCK_OFFSET), K_BLOCK_SIZE)
        else {
            return Err("unsupported condition record");
        };
        let b = parse_block(&block_raw).unwrap();
        if !b.points.valid(host) {
            return Err("unsupported condition record");
        }
        if !b.groups.valid(host) {
            return Err("unsupported condition record");
        }
        if b.groups.count as usize > K_MAX_GROUPS {
            return Err("unsupported condition record");
        }
        if b.points.count as usize > K_MAX_POINTS {
            return Err("unsupported condition record");
        }
        if (b.points.count == 0) != (b.groups.count == 0) {
            return Err("unsupported condition record");
        }
        if b.points.count != 0 && b.flags != K_CAPTURE_FLAGS {
            return Err("unsupported condition record");
        }
        let group_count = b.groups.count as usize;
        let point_count = b.points.count as usize;
        let mut groups = vec![0u16; group_count];
        let mut points = Vec::with_capacity(point_count);
        if group_count > 0 {
            let Some(group_bytes) = read_exact(host, b.groups.data, group_count * 2) else {
                return Err("unreadable geometry");
            };
            for (j, slot) in groups.iter_mut().enumerate() {
                *slot = u16::from_le_bytes([group_bytes[j * 2], group_bytes[j * 2 + 1]]);
            }
        }
        if point_count > 0 {
            let Some(point_bytes) = read_exact(host, b.points.data, point_count * 16) else {
                return Err("unreadable geometry");
            };
            for j in 0..point_count {
                points.push(parse_point(&point_bytes, j * 16));
            }
        }
        let Some(key_after) = read_u32(host, record.wrapping_add(K_KEY_OFFSET)) else {
            return Err("record changed");
        };
        if key_after != id {
            return Err("record changed");
        }
        let Some(block_after) =
            read_exact(host, record.wrapping_add(K_BLOCK_OFFSET), K_BLOCK_SIZE)
        else {
            return Err("record changed");
        };
        if block_after.as_slice() != block_raw.as_slice() {
            return Err("record changed");
        }
        for j in 0..groups.len() {
            if groups[j] as usize >= K_MAX_DESCRIPTORS || (j > 0 && groups[j - 1] >= groups[j]) {
                return Err("invalid group");
            }
        }
        for p in &points {
            if !valid_point(p) {
                return Err("invalid point");
            }
        }
        let mut out = Vec::with_capacity(8 + groups.len() * 2 + points.len() * 12);
        out.extend_from_slice(&b.groups.count.to_le_bytes());
        out.extend_from_slice(&b.points.count.to_le_bytes());
        for g in &groups {
            out.extend_from_slice(&g.to_le_bytes());
        }
        for p in &points {
            out.extend_from_slice(&p.x.to_le_bytes());
            out.extend_from_slice(&p.y.to_le_bytes());
            out.extend_from_slice(&p.z.to_le_bytes());
        }
        return Ok(out);
    }
    Err("record not found")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x1_4000_0000;
    const TABLE: u64 = 0x2_0000_0000;
    const RECORD: u64 = 0x2_0001_0000;
    const RECORD_B: u64 = 0x2_0001_1000;
    const GROUPS_AT: u64 = 0x2_0002_0000;
    const POINTS_AT: u64 = 0x2_0003_0000;

    struct Tamper {
        addr: u64,
        nth: usize,
        bytes: Vec<u8>,
    }

    struct Mock {
        base: u64,
        version: u32,
        bad_heads: BTreeSet<u32>,
        head_calls: Vec<u32>,
        mem: BTreeMap<u64, u8>,
        plausible: BTreeSet<u64>,
        plausible_calls: Vec<u64>,
        reads: Vec<(u64, usize)>,
        addr_reads: BTreeMap<u64, usize>,
        tampers: Vec<Tamper>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                version: K_BUILD,
                bad_heads: BTreeSet::new(),
                head_calls: Vec::new(),
                mem: BTreeMap::new(),
                plausible: BTreeSet::new(),
                plausible_calls: Vec::new(),
                reads: Vec::new(),
                addr_reads: BTreeMap::new(),
                tampers: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn setup_table(&mut self, records: &[u64]) {
            self.put_u32(BASE + u64::from(K_COUNT_RVA), records.len() as u32);
            self.put_u64(BASE + u64::from(K_TABLE_RVA), TABLE);
            self.plausible.insert(TABLE);
            for (i, rec) in records.iter().enumerate() {
                self.put_u64(TABLE + i as u64 * 8, *rec);
            }
        }

        fn header(&mut self, rec: u64, id: u32, mask: u64) {
            self.plausible.insert(rec);
            self.put_u64(rec, mask);
            self.put_u32(rec + K_KEY_OFFSET, id);
        }

        fn geometry(&mut self, rec: u64, id: u32, groups: &[u16], points: &[[f32; 4]]) {
            self.header(rec, id, K_MASK);
            let mut gb = Vec::new();
            for g in groups {
                gb.extend_from_slice(&g.to_le_bytes());
            }
            if !groups.is_empty() {
                self.put(GROUPS_AT, &gb);
                self.plausible.insert(GROUPS_AT);
            }
            let mut pb = Vec::new();
            for p in points {
                for v in p {
                    pb.extend_from_slice(&v.to_le_bytes());
                }
            }
            if !points.is_empty() {
                self.put(POINTS_AT, &pb);
                self.plausible.insert(POINTS_AT);
            }
            let gp = if groups.is_empty() { 0 } else { GROUPS_AT };
            let pp = if points.is_empty() { 0 } else { POINTS_AT };
            write_block(
                self,
                rec,
                K_CAPTURE_FLAGS,
                (points.len() as u32, points.len() as u32, pp),
                (groups.len() as u32, groups.len() as u32, gp),
            );
        }
    }

    fn array_bytes(a: (u32, u32, u64)) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&a.0.to_le_bytes());
        out[4..8].copy_from_slice(&a.1.to_le_bytes());
        out[8..16].copy_from_slice(&a.2.to_le_bytes());
        out
    }

    fn write_block(
        h: &mut Mock,
        rec: u64,
        flags: u16,
        points: (u32, u32, u64),
        groups: (u32, u32, u64),
    ) {
        let mut b = [0u8; 40];
        b[0..2].copy_from_slice(&flags.to_le_bytes());
        b[8..24].copy_from_slice(&array_bytes(points));
        b[24..40].copy_from_slice(&array_bytes(groups));
        h.put(rec + K_BLOCK_OFFSET, &b);
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn head_matches(&mut self, rva: u32) -> bool {
            self.head_calls.push(rva);
            !self.bad_heads.contains(&rva)
        }

        fn read_bytes(&mut self, addr: u64, len: usize) -> Option<Vec<u8>> {
            self.reads.push((addr, len));
            let mut out = Vec::with_capacity(len);
            for i in 0..len {
                out.push(*self.mem.get(&addr.wrapping_add(i as u64))?);
            }
            let n = self.addr_reads.entry(addr).or_insert(0);
            *n += 1;
            let nth = *n;
            let hit = self
                .tampers
                .iter()
                .find(|t| t.addr == addr && t.nth == nth)
                .map(|t| t.bytes.clone());
            if let Some(bytes) = hit {
                for (i, b) in bytes.iter().enumerate() {
                    self.mem.insert(addr.wrapping_add(i as u64), *b);
                }
            }
            Some(out)
        }

        fn plausible_ptr(&mut self, p: u64) -> bool {
            self.plausible_calls.push(p);
            self.plausible.contains(&p)
        }
    }

    #[test]
    fn unverified_game_build_checks_base_version_and_heads() {
        let mut h = Mock::new();
        h.base = 0;
        assert_eq!(sample(&mut h, 1), Err("unverified game build"));
        assert!(h.head_calls.is_empty());
        assert!(h.reads.is_empty());

        let mut h = Mock::new();
        h.version = K_BUILD + 1;
        assert_eq!(sample(&mut h, 1), Err("unverified game build"));
        assert!(h.head_calls.is_empty());

        let mut h = Mock::new();
        h.bad_heads.insert(K_TABLE.rva);
        assert_eq!(sample(&mut h, 1), Err("unverified game build"));
        assert_eq!(h.head_calls, vec![K_LOOKUP.rva, K_TABLE.rva]);

        let mut h = Mock::new();
        h.bad_heads.insert(K_POINTS.rva);
        assert_eq!(sample(&mut h, 1), Err("unverified game build"));
        assert_eq!(
            h.head_calls,
            vec![K_LOOKUP.rva, K_TABLE.rva, K_CAPTURE.rva, K_POINTS.rva]
        );

        let mut h = Mock::new();
        assert_eq!(sample(&mut h, 0), Err("no record table"));
        assert_eq!(
            h.head_calls,
            vec![K_LOOKUP.rva, K_TABLE.rva, K_CAPTURE.rva, K_POINTS.rva]
        );
        assert!(h.reads.is_empty());
    }

    #[test]
    fn no_record_table_read_checks() {
        let mut h = Mock::new();
        assert_eq!(sample(&mut h, 1), Err("no record table"));
        assert_eq!(h.reads, vec![(BASE + u64::from(K_COUNT_RVA), 4)]);

        let mut h = Mock::new();
        h.put_u32(BASE + u64::from(K_COUNT_RVA), 0);
        assert_eq!(sample(&mut h, 1), Err("no record table"));
        assert_eq!(h.reads.len(), 1);

        let mut h = Mock::new();
        h.put_u32(BASE + u64::from(K_COUNT_RVA), 4097);
        assert_eq!(sample(&mut h, 1), Err("no record table"));
        assert_eq!(h.reads.len(), 1);

        let mut h = Mock::new();
        h.put_u32(BASE + u64::from(K_COUNT_RVA), 1);
        assert_eq!(sample(&mut h, 1), Err("no record table"));
        assert_eq!(
            h.reads,
            vec![
                (BASE + u64::from(K_COUNT_RVA), 4),
                (BASE + u64::from(K_TABLE_RVA), 8)
            ]
        );

        let mut h = Mock::new();
        h.put_u32(BASE + u64::from(K_COUNT_RVA), 1);
        h.put_u64(BASE + u64::from(K_TABLE_RVA), 0x1234);
        assert_eq!(sample(&mut h, 1), Err("no record table"));
        assert_eq!(h.plausible_calls, vec![0x1234]);

        let mut h = Mock::new();
        h.put_u32(BASE + u64::from(K_COUNT_RVA), 4096);
        h.put_u64(BASE + u64::from(K_TABLE_RVA), TABLE);
        h.plausible.insert(TABLE);
        assert_eq!(sample(&mut h, 1), Err("record not found"));
        assert_eq!(h.reads.len(), 2 + 4096);
    }

    #[test]
    fn unsupported_mask_and_block_reads_are_rejected() {
        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.header(RECORD, 7, K_MASK + 1);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));
        assert_eq!(h.reads.last(), Some(&(RECORD, 8)));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.plausible.insert(RECORD);
        h.put_u32(RECORD + K_KEY_OFFSET, 7);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.header(RECORD, 7, K_MASK);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));
        assert_eq!(h.reads.last(), Some(&(RECORD + K_BLOCK_OFFSET, 40)));
    }

    #[test]
    fn unsupported_arrays_limits_zero_pair_and_flags() {
        let setup = |points: (u32, u32, u64), groups: (u32, u32, u64)| {
            let mut h = Mock::new();
            h.setup_table(&[RECORD]);
            h.header(RECORD, 7, K_MASK);
            write_block(&mut h, RECORD, K_CAPTURE_FLAGS, points, groups);
            h
        };

        let mut h = setup((1, 2, POINTS_AT), (1, 1, GROUPS_AT));
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));
        assert_eq!(h.plausible_calls, vec![TABLE, RECORD]);

        let mut h = setup((70000, 70000, POINTS_AT), (1, 1, GROUPS_AT));
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));
        assert_eq!(h.plausible_calls, vec![TABLE, RECORD]);

        let mut h = setup((1, 1, 0x2_0009_0000), (1, 1, GROUPS_AT));
        h.plausible.insert(GROUPS_AT);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));
        assert_eq!(h.plausible_calls, vec![TABLE, RECORD, 0x2_0009_0000]);

        let mut h = setup((1, 1, POINTS_AT), (257, 257, GROUPS_AT));
        h.plausible.insert(POINTS_AT);
        h.plausible.insert(GROUPS_AT);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));

        let mut h = setup((2049, 2049, POINTS_AT), (1, 1, GROUPS_AT));
        h.plausible.insert(POINTS_AT);
        h.plausible.insert(GROUPS_AT);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));

        let mut h = setup((0, 0, 0), (1, 1, GROUPS_AT));
        h.plausible.insert(GROUPS_AT);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[1.0, 2.0, 3.0, 0.0]]);
        h.put(RECORD + K_BLOCK_OFFSET, &[0x11]);
        assert_eq!(sample(&mut h, 7), Err("unsupported condition record"));
    }

    #[test]
    fn unreadable_geometry_and_record_changed_are_reported() {
        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[1.0, 2.0, 3.0, 0.0]]);
        h.mem.remove(&(GROUPS_AT + 1));
        assert_eq!(sample(&mut h, 7), Err("unreadable geometry"));
        assert_eq!(h.reads.last(), Some(&(GROUPS_AT, 2)));
        assert!(h.reads.iter().all(|r| r.0 != POINTS_AT));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[1.0, 2.0, 3.0, 0.0]]);
        h.mem.remove(&(POINTS_AT + 15));
        assert_eq!(sample(&mut h, 7), Err("unreadable geometry"));
        assert_eq!(h.reads.last(), Some(&(POINTS_AT, 16)));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[1.0, 2.0, 3.0, 0.0]]);
        h.tampers.push(Tamper {
            addr: RECORD + K_BLOCK_OFFSET,
            nth: 1,
            bytes: vec![0u8; 40],
        });
        assert_eq!(sample(&mut h, 7), Err("record changed"));
        assert_eq!(h.reads.last(), Some(&(RECORD + K_BLOCK_OFFSET, 40)));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[1.0, 2.0, 3.0, 0.0]]);
        h.tampers.push(Tamper {
            addr: RECORD + K_KEY_OFFSET,
            nth: 1,
            bytes: 8u32.to_le_bytes().to_vec(),
        });
        assert_eq!(sample(&mut h, 7), Err("record changed"));
        assert_eq!(h.reads.last(), Some(&(RECORD + K_KEY_OFFSET, 4)));
    }

    #[test]
    fn invalid_groups_and_points_are_rejected() {
        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[5, 2], &[[0.0, 0.0, 0.0, 0.0]]);
        assert_eq!(sample(&mut h, 7), Err("invalid group"));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[7, 7], &[[0.0, 0.0, 0.0, 0.0]]);
        assert_eq!(sample(&mut h, 7), Err("invalid group"));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[K_MAX_DESCRIPTORS as u16], &[[0.0, 0.0, 0.0, 0.0]]);
        assert_eq!(sample(&mut h, 7), Err("invalid group"));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[f32::NAN, 0.0, 0.0, 0.0]]);
        assert_eq!(sample(&mut h, 7), Err("invalid point"));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[1], &[[64.1, 0.0, 0.0, 0.0]]);
        assert_eq!(sample(&mut h, 7), Err("invalid point"));
    }

    #[test]
    fn sample_returns_compact_geometry_bytes() {
        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        let groups = [1u16, 100, 4095];
        let points = [
            [1.5f32, -2.25, 3.0, 99.0],
            [0.0, 64.0, -64.0, -7.0],
        ];
        h.geometry(RECORD, 0x1234, &groups, &points);
        let out = sample(&mut h, 0x1234).unwrap();
        let mut want = Vec::new();
        want.extend_from_slice(&3u32.to_le_bytes());
        want.extend_from_slice(&2u32.to_le_bytes());
        for g in groups {
            want.extend_from_slice(&g.to_le_bytes());
        }
        for p in points {
            for v in &p[..3] {
                want.extend_from_slice(&v.to_le_bytes());
            }
        }
        assert_eq!(out, want);
        assert_eq!(out.len(), 38);
        assert_eq!(&out[0..4], &3u32.to_le_bytes()[..]);
        assert_eq!(&out[4..8], &2u32.to_le_bytes()[..]);
        assert_eq!(&out[8..10], &1u16.to_le_bytes()[..]);
        assert_eq!(&out[10..12], &100u16.to_le_bytes()[..]);
        assert_eq!(&out[12..14], &4095u16.to_le_bytes()[..]);
        assert_eq!(&out[14..18], &1.5f32.to_le_bytes()[..]);
        assert_eq!(&out[18..22], &(-2.25f32).to_le_bytes()[..]);
        assert_eq!(&out[22..26], &3.0f32.to_le_bytes()[..]);
    }

    #[test]
    fn empty_geometry_carries_counts_only() {
        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[], &[]);
        let out = sample(&mut h, 7).unwrap();
        assert_eq!(out, vec![0u8; 8]);
        assert_eq!(h.plausible_calls, vec![TABLE, RECORD]);
        assert!(h.reads.iter().all(|r| r.0 != GROUPS_AT && r.0 != POINTS_AT));

        let mut h = Mock::new();
        h.setup_table(&[RECORD]);
        h.geometry(RECORD, 7, &[], &[]);
        h.put(RECORD + K_BLOCK_OFFSET, &0u16.to_le_bytes());
        assert_eq!(sample(&mut h, 7), Ok(vec![0u8; 8]));
    }

    #[test]
    fn scan_skips_bad_nonmatching_and_unreadable_records() {
        const MISSING: u64 = 0x2_0005_0000;
        let mut h = Mock::new();
        h.setup_table(&[0x1234, MISSING, RECORD, RECORD_B]);
        h.plausible.insert(MISSING);
        h.header(RECORD, 999, K_MASK);
        h.geometry(RECORD_B, 42, &[2], &[[1.0, 2.0, 3.0, 0.0]]);
        let out = sample(&mut h, 42).unwrap();
        let mut want = Vec::new();
        want.extend_from_slice(&1u32.to_le_bytes());
        want.extend_from_slice(&1u32.to_le_bytes());
        want.extend_from_slice(&2u16.to_le_bytes());
        for v in [1.0f32, 2.0, 3.0] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(out, want);
        assert_eq!(
            h.plausible_calls,
            vec![TABLE, 0x1234, MISSING, RECORD, RECORD_B, POINTS_AT, GROUPS_AT]
        );

        let mut h = Mock::new();
        h.setup_table(&[RECORD, RECORD_B]);
        h.header(RECORD, 42, 0);
        h.geometry(RECORD_B, 42, &[2], &[[1.0, 2.0, 3.0, 0.0]]);
        assert_eq!(sample(&mut h, 42), Err("unsupported condition record"));

        let mut h = Mock::new();
        h.put_u32(BASE + u64::from(K_COUNT_RVA), 2);
        h.put_u64(BASE + u64::from(K_TABLE_RVA), TABLE);
        h.plausible.insert(TABLE);
        h.put_u64(TABLE + 8, RECORD);
        h.geometry(RECORD, 7, &[3], &[[4.0, 5.0, 6.0, 0.0]]);
        assert_eq!(sample(&mut h, 7).is_ok(), true);
    }
}
