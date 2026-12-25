use crate::pending;

pub type Vehicle = u64;

pub const K_REMOVE_RVA: u32 = 0x3F30D40;
pub const K_REMOVE_HEAD: [u8; 22] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x81,
    0x58, 0x34, 0x00, 0x00,
];
pub const K_OBJECT_FROM_REF_RVA: u32 = 0xC51680;
pub const K_OBJECT_FROM_REF_HEAD: [u8; 16] = [
    0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48,
];
pub const K_OBJECT_FROM_REF_WHAT: &str = "object lookup";
pub const K_WAIT_LOG_MS: u64 = 5000;
pub const K_TABLE_LOG_MS: u64 = 5000;
pub const K_POOL_LOG_MS: u64 = 60000;
pub const K_HIGH_MIN: usize = 10;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fresh {
    pub v: Vehicle,
    pub at: u64,
}

#[derive(Debug, Default)]
pub struct PendingGuard {
    state: i32,
    base: u64,
    fresh: Vec<Fresh>,
    taken: i32,
    waits: i32,
    waiting: bool,
    high: u32,
    last_table: u64,
    last_pool: u64,
    last_wait_log: u64,
}

impl PendingGuard {
    pub fn new() -> Self {
        PendingGuard {
            state: -1,
            ..PendingGuard::default()
        }
    }

    pub fn state(&self) -> i32 {
        self.state
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn fresh(&self) -> &[Fresh] {
        &self.fresh
    }

    pub fn taken(&self) -> i32 {
        self.taken
    }

    pub fn waits(&self) -> i32 {
        self.waits
    }

    pub fn waiting(&self) -> bool {
        self.waiting
    }

    pub fn high(&self) -> u32 {
        self.high
    }
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn head_text(&mut self, rva: u32) -> String;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn pending_guard_mode(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: String);
    fn vehicle_valid(&mut self, v: Vehicle) -> bool;
    fn does_entity_exist(&mut self, v: Vehicle) -> bool;
    fn resolve_entity(&mut self, v: Vehicle) -> u64;
    fn guarded_remove(&mut self, manager: u64, object: u64) -> bool;
}

fn read_u32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u32> {
    let mut bytes = [0u8; 4];
    if !host.read_bytes(addr, &mut bytes) {
        return None;
    }
    Some(u32::from_le_bytes(bytes))
}

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let mut bytes = [0u8; 8];
    if !host.read_bytes(addr, &mut bytes) {
        return None;
    }
    Some(u64::from_le_bytes(bytes))
}

pub fn vehicle_object<H: Host + ?Sized>(host: &mut H, v: Vehicle) -> Option<(u64, u32)> {
    let object = host.resolve_entity(v);
    if object == 0 {
        return None;
    }
    let id = read_u32(host, object.wrapping_add(0x9C))?;
    if (id & 0x3E0000) != 0x40000 {
        return None;
    }
    Some((object, id))
}

impl PendingGuard {
    fn table<H: Host + ?Sized>(&self, host: &mut H) -> Option<pending::Table> {
        let manager = read_u64(host, self.base.wrapping_add(u64::from(pending::MANAGER_RVA)))?;
        pending::read_table(manager, |addr, buf| host.read_bytes(addr, buf))
    }

    fn ref_pool<H: Host + ?Sized>(&self, host: &mut H) -> (f32, String) {
        let Some(pool) = read_u64(host, self.base.wrapping_add(u64::from(pending::REF_POOL_RVA))) else {
            return (-1.0, "not readable".to_string());
        };
        if pool < 0x10000 {
            return (-1.0, "not readable".to_string());
        }
        let mut header = [0u8; 0x14];
        if !host.read_bytes(pool, &mut header) {
            return (-1.0, "not readable".to_string());
        }
        let use_ratio = pending::pool_use(&header);
        let capacity = u32::from_le_bytes([header[0x0C], header[0x0D], header[0x0E], header[0x0F]]);
        let used = u32::from_le_bytes([header[0x10], header[0x11], header[0x12], header[0x13]]);
        if use_ratio < 0.0 {
            (use_ratio, format!("not shaped as a pool ({} of {})", used, capacity))
        } else {
            (
                use_ratio,
                format!("{} of {} in use ({:.0}%)", used, capacity, use_ratio * 100.0),
            )
        }
    }

    pub fn init<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.state >= 0 {
            return self.state == 1;
        }
        self.state = 0;
        let mode = host.pending_guard_mode();
        if mode == 0 {
            host.log("pending guard: off (pending_guard=0)".to_string());
            return false;
        }
        self.base = host.game_base();
        if self.base == 0 {
            host.log("pending guard: off: no game image".to_string());
            return false;
        }
        let mut head = [0u8; K_REMOVE_HEAD.len()];
        let remove_addr = self.base.wrapping_add(u64::from(K_REMOVE_RVA));
        let remove_ok = host.read_bytes(remove_addr, &mut head) && head == K_REMOVE_HEAD;
        if !remove_ok {
            let head_text = host.head_text(K_REMOVE_RVA);
            host.log(format!(
                "pending guard: off: the remove at +0x{:X} is not what the dump has ({})",
                K_REMOVE_RVA, head_text
            ));
            return false;
        }
        if !host.head_matches(K_OBJECT_FROM_REF_RVA) {
            let head_text = host.head_text(K_OBJECT_FROM_REF_RVA);
            host.log(format!(
                "pending guard: off: the {} at +0x{:X} is not what the dump has ({})",
                K_OBJECT_FROM_REF_WHAT, K_OBJECT_FROM_REF_RVA, head_text
            ));
            return false;
        }
        self.state = 1;
        let table = self.table(host);
        let (_, pool) = self.ref_pool(host);
        let listed = match &table {
            Some(t) => format!("{} of {} listed", t.ids.len(), t.capacity),
            None => "not readable yet".to_string(),
        };
        let mode_text = if mode == 2 { "watch only" } else { "takes stuck cars off" };
        host.log(format!(
            "pending guard: on ({}; table {}; new cars wait at {})",
            mode_text,
            listed,
            pending::MAX_PENDING
        ));
        host.log(format!("ref pool: {}", pool));
        true
    }

    pub fn room<H: Host + ?Sized>(&mut self, host: &mut H, what: &str) -> bool {
        if !self.init(host) {
            return true;
        }
        let table = self.table(host);
        let full = match &table {
            Some(t) => !t.room(),
            None => false,
        };
        if !full {
            if self.waiting {
                host.log("pending guard: room again: new cars are asked for".to_string());
            }
            self.waiting = false;
            return true;
        }
        let t = table.expect("checked full");
        let now = host.now_ms();
        if !self.waiting && now.wrapping_sub(self.last_wait_log) >= K_WAIT_LOG_MS {
            self.last_wait_log = now;
            self.waits += 1;
            host.log(format!(
                "pending guard: {} vehicles unfinished in the game's table: {} waits (time {})",
                t.ids.len(),
                what,
                self.waits
            ));
        }
        self.waiting = true;
        false
    }

    pub fn made<H: Host + ?Sized>(&mut self, host: &mut H, v: Vehicle) {
        if !self.init(host) || !host.vehicle_valid(v) {
            return;
        }
        let at = host.now_ms();
        self.fresh.push(Fresh { v, at });
    }

    pub fn take_off<H: Host + ?Sized>(&mut self, host: &mut H, v: Vehicle, when: &str) {
        if !host.does_entity_exist(v) {
            return;
        }
        let Some((object, id)) = vehicle_object(host, v) else {
            return;
        };
        let Some(table) = self.table(host) else {
            return;
        };
        if !table.has(id) {
            return;
        }
        if host.pending_guard_mode() == 2 {
            host.log(format!(
                "pending guard: a car of ours (id 0x{:08X}) is still listed {} (watch: left there)",
                id, when
            ));
            return;
        }
        let Some(manager) = read_u64(host, self.base.wrapping_add(u64::from(pending::MANAGER_RVA))) else {
            return;
        };
        if !host.guarded_remove(manager, object) {
            self.state = 0;
            host.log("pending guard: off: the game's remove failed (guarded)".to_string());
            return;
        }
        let after = self.table(host);
        let gone = after.as_ref().is_some_and(|t| !t.has(id));
        let listed = after.as_ref().map_or(0, |t| t.ids.len());
        self.taken += 1;
        host.log(format!(
            "pending guard: a car of ours (id 0x{:08X}) was still listed {}: taken off{} ({} so far, {} listed)",
            id,
            when,
            if gone { "" } else { " (it is still there)" },
            self.taken,
            listed
        ));
    }

    pub fn before_delete<H: Host + ?Sized>(&mut self, host: &mut H, v: Vehicle) {
        if !self.init(host) || !host.vehicle_valid(v) {
            return;
        }
        self.fresh.retain(|entry| entry.v != v);
        self.take_off(host, v, "when deleted");
    }

    pub fn step<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        if !self.init(host) {
            return;
        }
        let mut due = Vec::new();
        let mut kept = Vec::with_capacity(self.fresh.len());
        for entry in self.fresh.drain(..) {
            if now.wrapping_sub(entry.at) < pending::SETTLE_MS {
                kept.push(entry);
            } else {
                due.push(entry.v);
            }
        }
        self.fresh = kept;
        for v in due {
            if self.state == 1 {
                self.take_off(host, v, "3 s after it appeared");
            }
        }
        if now.wrapping_sub(self.last_table) >= K_TABLE_LOG_MS {
            self.last_table = now;
            if let Some(t) = self.table(host) {
                if t.ids.len() > self.high as usize && t.ids.len() >= K_HIGH_MIN {
                    self.high = t.ids.len() as u32;
                    host.log(format!(
                        "pending guard: {} vehicles unfinished in the game's table (of {}), the most so far",
                        self.high, t.capacity
                    ));
                }
            }
        }
        if now.wrapping_sub(self.last_pool) >= K_POOL_LOG_MS {
            self.last_pool = now;
            let (use_ratio, text) = self.ref_pool(host);
            if use_ratio > pending::REF_POOL_MAX_USE {
                host.log(format!("ref pool: {}", text));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pending::{CAPACITY, MANAGER_RVA, REF_POOL_RVA, VEHICLE_SET};
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x1_4000_0000;
    const MGR: u64 = 0x2_0000_0000;
    const POOL: u64 = 0x2_1000_0000;
    const OBJ_A: u64 = 0x2_2000_0000;
    const OBJ_B: u64 = 0x2_2000_1000;
    const CAR_A_ID: u32 = 0x0004_0123;
    const CAR_B_ID: u32 = 0x0004_0234;

    struct Mock {
        base: u64,
        mode: i32,
        bad_heads: BTreeSet<u32>,
        head_checks: Vec<u32>,
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        logs: Vec<String>,
        now: u64,
        now_calls: usize,
        existing: BTreeSet<Vehicle>,
        resolved: BTreeMap<Vehicle, u64>,
        resolve_calls: Vec<Vehicle>,
        remove_ok: bool,
        removes: Vec<(u64, u64)>,
        remove_writes: Vec<(u64, Vec<u8>)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                mode: 1,
                bad_heads: BTreeSet::new(),
                head_checks: Vec::new(),
                mem: BTreeMap::new(),
                reads: Vec::new(),
                logs: Vec::new(),
                now: 0,
                now_calls: 0,
                existing: BTreeSet::new(),
                resolved: BTreeMap::new(),
                resolve_calls: Vec::new(),
                remove_ok: true,
                removes: Vec::new(),
                remove_writes: Vec::new(),
            }
        }

        fn ready() -> Self {
            let mut m = Mock::new();
            m.put(BASE + u64::from(K_REMOVE_RVA), &K_REMOVE_HEAD);
            m.put_u64(BASE + u64::from(MANAGER_RVA), MGR);
            m.set_table(&[]);
            m.put_u64(BASE + u64::from(REF_POOL_RVA), POOL);
            m.set_pool(1000, 250);
            m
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

        fn set_table(&mut self, ids: &[u32]) {
            self.set_table_raw(CAPACITY, ids.len() as u32, ids);
        }

        fn set_table_raw(&mut self, capacity: u32, count: u32, ids: &[u32]) {
            self.put_u32(MGR + VEHICLE_SET, capacity);
            self.put_u32(MGR + VEHICLE_SET + 4, count);
            for (i, id) in ids.iter().enumerate() {
                self.put_u32(MGR + VEHICLE_SET + 8 + i as u64 * 4, *id);
            }
        }

        fn set_pool(&mut self, capacity: u32, used: u32) {
            let mut header = [0u8; 0x14];
            header[0x0C..0x10].copy_from_slice(&capacity.to_le_bytes());
            header[0x10..0x14].copy_from_slice(&used.to_le_bytes());
            self.put(POOL, &header);
        }

        fn car(&mut self, v: Vehicle, object: u64, id: u32) {
            self.existing.insert(v);
            self.resolved.insert(v, object);
            self.put_u32(object + 0x9C, id);
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn head_matches(&mut self, rva: u32) -> bool {
            self.head_checks.push(rva);
            !self.bad_heads.contains(&rva)
        }

        fn head_text(&mut self, rva: u32) -> String {
            let mut out = String::new();
            let start = self.base.wrapping_add(u64::from(rva));
            for i in 0..16u64 {
                let Some(b) = self.mem.get(&start.wrapping_add(i)) else {
                    out.push_str("??");
                    return out;
                };
                out.push_str(&format!("{:02X} ", b));
            }
            out
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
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

        fn pending_guard_mode(&mut self) -> i32 {
            self.mode
        }

        fn now_ms(&mut self) -> u64 {
            self.now_calls += 1;
            self.now
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn vehicle_valid(&mut self, v: Vehicle) -> bool {
            v != 0
        }

        fn does_entity_exist(&mut self, v: Vehicle) -> bool {
            self.existing.contains(&v)
        }

        fn resolve_entity(&mut self, v: Vehicle) -> u64 {
            self.resolve_calls.push(v);
            self.resolved.get(&v).copied().unwrap_or(0)
        }

        fn guarded_remove(&mut self, manager: u64, object: u64) -> bool {
            self.removes.push((manager, object));
            if !self.remove_ok {
                return false;
            }
            let writes = self.remove_writes.clone();
            for (addr, bytes) in writes {
                self.put(addr, &bytes);
            }
            true
        }
    }

    #[test]
    fn init_reports_off_and_unverified_image() {
        let mut h = Mock::new();
        h.mode = 0;
        let mut g = PendingGuard::new();
        assert!(!g.init(&mut h));
        assert_eq!(g.state(), 0);
        assert_eq!(h.logs, vec!["pending guard: off (pending_guard=0)"]);
        assert!(!g.init(&mut h));
        assert_eq!(h.logs.len(), 1);
        assert!(h.reads.is_empty());
        assert!(h.head_checks.is_empty());

        let mut h = Mock::new();
        h.base = 0;
        let mut g = PendingGuard::new();
        assert!(!g.init(&mut h));
        assert_eq!(g.base(), 0);
        assert_eq!(h.logs, vec!["pending guard: off: no game image"]);
        assert!(h.reads.is_empty());

        let mut h = Mock::new();
        let mut g = PendingGuard::new();
        assert!(!g.init(&mut h));
        assert_eq!(
            h.logs,
            vec!["pending guard: off: the remove at +0x3F30D40 is not what the dump has (??)"]
        );
        assert_eq!(h.reads, vec![(BASE + u64::from(K_REMOVE_RVA), 22)]);
        assert!(h.head_checks.is_empty());

        let mut h = Mock::new();
        h.put(BASE + u64::from(K_REMOVE_RVA), &[0xAA; 22]);
        let mut g = PendingGuard::new();
        assert!(!g.init(&mut h));
        let expected_head = "AA ".repeat(16);
        assert_eq!(
            h.logs,
            vec![format!(
                "pending guard: off: the remove at +0x3F30D40 is not what the dump has ({})",
                expected_head
            )]
        );
        assert!(h.head_checks.is_empty());

        let mut h = Mock::new();
        h.put(BASE + u64::from(K_REMOVE_RVA), &K_REMOVE_HEAD);
        h.bad_heads.insert(K_OBJECT_FROM_REF_RVA);
        h.put(BASE + u64::from(K_OBJECT_FROM_REF_RVA), &[0x55; 16]);
        let mut g = PendingGuard::new();
        assert!(!g.init(&mut h));
        assert_eq!(g.state(), 0);
        assert_eq!(h.head_checks, vec![K_OBJECT_FROM_REF_RVA]);
        let expected_head = "55 ".repeat(16);
        assert_eq!(
            h.logs,
            vec![format!(
                "pending guard: off: the object lookup at +0xC51680 is not what the dump has ({})",
                expected_head
            )]
        );
    }

    #[test]
    fn init_logs_table_and_ref_pool_state() {
        let mut h = Mock::ready();
        h.set_table(&[1, 2, 3]);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        assert_eq!(g.state(), 1);
        assert_eq!(g.base(), BASE);
        assert_eq!(
            h.logs,
            vec![
                "pending guard: on (takes stuck cars off; table 3 of 100 listed; new cars wait at 60)",
                "ref pool: 250 of 1000 in use (25%)",
            ]
        );
        assert!(g.init(&mut h));
        assert_eq!(h.logs.len(), 2);

        let mut h = Mock::new();
        h.mode = 2;
        h.put(BASE + u64::from(K_REMOVE_RVA), &K_REMOVE_HEAD);
        h.put_u64(BASE + u64::from(MANAGER_RVA), MGR);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        assert_eq!(
            h.logs,
            vec![
                "pending guard: on (watch only; table not readable yet; new cars wait at 60)",
                "ref pool: not readable",
            ]
        );

        let mut h = Mock::ready();
        h.put_u64(BASE + u64::from(REF_POOL_RVA), 0x1234);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        assert_eq!(h.logs[1], "ref pool: not readable");
    }

    #[test]
    fn ref_pool_formats_bounded_and_invalid_headers() {
        let mut h = Mock::ready();
        h.set_pool(0, 5);
        let mut g = PendingGuard::new();
        g.base = BASE;
        let (use_ratio, text) = g.ref_pool(&mut h);
        assert_eq!(use_ratio, -1.0);
        assert_eq!(text, "not shaped as a pool (5 of 0)");

        h.set_pool(10, 11);
        let (use_ratio, text) = g.ref_pool(&mut h);
        assert_eq!(use_ratio, -1.0);
        assert_eq!(text, "not shaped as a pool (11 of 10)");

        h.set_pool(3, 1);
        let (use_ratio, text) = g.ref_pool(&mut h);
        assert!((use_ratio - 1.0 / 3.0).abs() < f32::EPSILON);
        assert_eq!(text, "1 of 3 in use (33%)");

        h.set_pool(8, 6);
        let (use_ratio, text) = g.ref_pool(&mut h);
        assert_eq!(use_ratio, 0.75);
        assert_eq!(text, "6 of 8 in use (75%)");

        h.mem.remove(&(POOL + 0x13));
        let (use_ratio, text) = g.ref_pool(&mut h);
        assert_eq!(use_ratio, -1.0);
        assert_eq!(text, "not readable");
        assert_eq!(h.reads.last(), Some(&(POOL, 0x14)));
    }

    #[test]
    fn room_blocks_full_table_and_throttles_wait_log() {
        let mut h = Mock::ready();
        let full: Vec<u32> = (1..=60).collect();
        h.set_table(&full);
        h.now = 5000;
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();

        assert!(!g.room(&mut h, "test car"));
        assert_eq!(
            h.logs,
            vec!["pending guard: 60 vehicles unfinished in the game's table: test car waits (time 1)"]
        );
        assert_eq!(g.waits(), 1);
        assert!(g.waiting());

        h.now = 9999;
        assert!(!g.room(&mut h, "test car"));
        assert_eq!(h.logs.len(), 1);
        assert_eq!(g.waits(), 1);

        h.set_table(&full[..59]);
        h.now = 10000;
        assert!(g.room(&mut h, "test car"));
        assert!(!g.waiting());
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "pending guard: room again: new cars are asked for"
        );

        h.set_table(&full);
        h.now = 15000;
        assert!(!g.room(&mut h, "a player's car copy"));
        assert_eq!(g.waits(), 2);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("pending guard: 60 vehicles unfinished in the game's table: a player's car copy waits (time 2)")
        );
        assert_eq!(h.logs.len(), 3);

        h.set_table(&full[..59]);
        h.now = 15100;
        assert!(g.room(&mut h, "a resource's car"));
        assert_eq!(h.logs.len(), 4);
        h.set_table(&full);
        h.now = 15200;
        assert!(!g.room(&mut h, "a resource's car"));
        assert_eq!(h.logs.len(), 4);
        assert_eq!(g.waits(), 2);
        assert!(g.waiting());

        h.mem.remove(&(MGR + VEHICLE_SET));
        assert!(g.room(&mut h, "test car"));
        assert_eq!(h.logs.len(), 5);
        assert_eq!(
            h.logs[4],
            "pending guard: room again: new cars are asked for"
        );
        assert!(!g.waiting());
    }

    #[test]
    fn room_clamps_overflow_and_ignores_other_layouts() {
        let mut h = Mock::ready();
        let ids: Vec<u32> = (1..=100).collect();
        h.set_table_raw(CAPACITY, 101, &ids);
        h.now = 5000;
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        assert!(!g.room(&mut h, "test car"));
        assert_eq!(g.waits(), 1);

        let mut h = Mock::ready();
        h.set_table_raw(64, 60, &ids[..60]);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        assert!(g.room(&mut h, "test car"));
        assert_eq!(g.waits(), 0);

        let mut h = Mock::new();
        h.mode = 0;
        let mut g = PendingGuard::new();
        assert!(g.room(&mut h, "test car"));
        assert_eq!(h.logs, vec!["pending guard: off (pending_guard=0)"]);
        assert_eq!(h.now_calls, 0);
        assert!(h.reads.is_empty());
    }

    #[test]
    fn made_tracks_valid_fresh_entries() {
        let mut h = Mock::new();
        h.mode = 0;
        let mut g = PendingGuard::new();
        g.made(&mut h, 11);
        assert!(g.fresh().is_empty());
        assert_eq!(h.now_calls, 0);
        assert!(h.reads.is_empty());

        let mut h = Mock::ready();
        h.now = 100;
        let mut g = PendingGuard::new();
        g.made(&mut h, 0);
        assert!(g.fresh().is_empty());
        assert_eq!(h.now_calls, 0);
        assert_eq!(g.state(), 1);

        h.now = 250;
        g.made(&mut h, 11);
        h.now = 300;
        g.made(&mut h, 12);
        assert_eq!(
            g.fresh(),
            &[
                Fresh { v: 11, at: 250 },
                Fresh { v: 12, at: 300 }
            ]
        );
        assert_eq!(h.now_calls, 2);
    }

    #[test]
    fn vehicle_object_checks_lookup_and_vehicle_mask() {
        let mut h = Mock::ready();
        assert_eq!(vehicle_object(&mut h, 99), None);
        h.resolved.insert(1, OBJ_A);
        assert_eq!(vehicle_object(&mut h, 1), None);
        h.put_u32(OBJ_A + 0x9C, 0x0000_1234);
        assert_eq!(vehicle_object(&mut h, 1), None);
        h.put_u32(OBJ_A + 0x9C, CAR_A_ID);
        assert_eq!(vehicle_object(&mut h, 1), Some((OBJ_A, CAR_A_ID)));
        assert_eq!(h.resolve_calls, vec![99, 1, 1, 1]);
    }

    #[test]
    fn take_off_removes_listed_car_and_reports_aftermath() {
        let mut h = Mock::ready();
        h.set_table(&[CAR_A_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();

        g.take_off(&mut h, 11, "when deleted");
        assert_eq!(
            h.logs,
            vec!["pending guard: a car of ours (id 0x00040123) was still listed when deleted: taken off (it is still there) (1 so far, 1 listed)"]
        );
        assert_eq!(g.taken(), 1);
        assert_eq!(g.state(), 1);
        assert_eq!(h.removes, vec![(MGR, OBJ_A)]);

        h.remove_writes.push((
            MGR + VEHICLE_SET + 4,
            0u32.to_le_bytes().to_vec(),
        ));
        h.logs.clear();
        g.take_off(&mut h, 11, "3 s after it appeared");
        assert_eq!(
            h.logs,
            vec!["pending guard: a car of ours (id 0x00040123) was still listed 3 s after it appeared: taken off (2 so far, 0 listed)"]
        );
        assert_eq!(g.taken(), 2);
        assert_eq!(h.removes, vec![(MGR, OBJ_A), (MGR, OBJ_A)]);

        let mut h = Mock::ready();
        h.set_table(&[123]);
        h.car(11, OBJ_A, CAR_A_ID);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();
        g.take_off(&mut h, 11, "when deleted");
        assert!(h.logs.is_empty());
        assert!(h.removes.is_empty());
        assert_eq!(g.taken(), 0);

        let mut h = Mock::ready();
        h.set_table(&[CAR_A_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        h.existing.insert(22);
        h.car(33, OBJ_B, 0x1234);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();
        h.resolve_calls.clear();
        g.take_off(&mut h, 99, "when deleted");
        assert!(h.resolve_calls.is_empty());
        g.take_off(&mut h, 22, "when deleted");
        g.take_off(&mut h, 33, "when deleted");
        assert!(h.logs.is_empty());
        assert!(h.removes.is_empty());
        assert_eq!(h.resolve_calls, vec![22, 33]);
        assert_eq!(g.taken(), 0);
    }

    #[test]
    fn take_off_watch_mode_and_guarded_failure() {
        let mut h = Mock::ready();
        h.mode = 2;
        h.set_table(&[CAR_A_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();
        g.take_off(&mut h, 11, "when deleted");
        assert_eq!(
            h.logs,
            vec!["pending guard: a car of ours (id 0x00040123) is still listed when deleted (watch: left there)"]
        );
        assert!(h.removes.is_empty());
        assert_eq!(g.taken(), 0);
        assert_eq!(g.state(), 1);

        let mut h = Mock::ready();
        h.set_table(&[CAR_A_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        h.remove_ok = false;
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();
        g.take_off(&mut h, 11, "when deleted");
        assert_eq!(
            h.logs,
            vec!["pending guard: off: the game's remove failed (guarded)"]
        );
        assert_eq!(g.state(), 0);
        assert_eq!(g.taken(), 0);
        assert_eq!(h.removes, vec![(MGR, OBJ_A)]);
        assert!(!g.init(&mut h));
        assert_eq!(h.logs.len(), 1);
        assert!(g.room(&mut h, "test car"));
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn before_delete_drops_fresh_and_takes_off() {
        let mut h = Mock::ready();
        h.set_table(&[CAR_A_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.now = 10;
        g.made(&mut h, 11);
        h.now = 20;
        g.made(&mut h, 12);
        h.now = 30;
        g.made(&mut h, 11);
        assert_eq!(g.fresh().len(), 3);
        h.logs.clear();

        g.before_delete(&mut h, 11);
        assert_eq!(g.fresh(), &[Fresh { v: 12, at: 20 }]);
        assert_eq!(h.removes, vec![(MGR, OBJ_A)]);
        assert_eq!(
            h.logs,
            vec!["pending guard: a car of ours (id 0x00040123) was still listed when deleted: taken off (it is still there) (1 so far, 1 listed)"]
        );

        g.before_delete(&mut h, 0);
        assert_eq!(g.fresh(), &[Fresh { v: 12, at: 20 }]);
        assert_eq!(h.logs.len(), 1);

        g.before_delete(&mut h, 13);
        assert_eq!(g.fresh(), &[Fresh { v: 12, at: 20 }]);
        assert_eq!(h.logs.len(), 1);

        g.before_delete(&mut h, 12);
        assert!(g.fresh().is_empty());
        assert_eq!(h.logs.len(), 1);
        assert_eq!(g.taken(), 1);
    }

    #[test]
    fn step_takes_due_cars_and_stops_after_guard_failure() {
        let mut h = Mock::ready();
        h.set_table(&[CAR_A_ID, CAR_B_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        h.car(12, OBJ_B, CAR_B_ID);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();
        h.now = 100;
        g.made(&mut h, 11);
        h.now = 200;
        g.made(&mut h, 12);
        assert_eq!(g.fresh().len(), 2);

        g.step(&mut h, 3099);
        assert_eq!(g.fresh().len(), 2);
        assert!(h.logs.is_empty());
        assert!(h.removes.is_empty());

        g.step(&mut h, 3100);
        assert_eq!(g.fresh(), &[Fresh { v: 12, at: 200 }]);
        assert_eq!(h.removes, vec![(MGR, OBJ_A)]);
        assert_eq!(
            h.logs,
            vec!["pending guard: a car of ours (id 0x00040123) was still listed 3 s after it appeared: taken off (it is still there) (1 so far, 2 listed)"]
        );

        g.step(&mut h, 3200);
        assert!(g.fresh().is_empty());
        assert_eq!(h.removes, vec![(MGR, OBJ_A), (MGR, OBJ_B)]);
        assert_eq!(g.taken(), 2);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "pending guard: a car of ours (id 0x00040234) was still listed 3 s after it appeared: taken off (it is still there) (2 so far, 2 listed)"
        );

        let mut h = Mock::ready();
        h.set_table(&[CAR_A_ID, CAR_B_ID]);
        h.car(11, OBJ_A, CAR_A_ID);
        h.car(12, OBJ_B, CAR_B_ID);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();
        h.now = 100;
        g.made(&mut h, 11);
        g.made(&mut h, 12);
        h.remove_ok = false;
        g.step(&mut h, 3100);
        assert!(g.fresh().is_empty());
        assert_eq!(g.state(), 0);
        assert_eq!(g.taken(), 0);
        assert_eq!(h.removes, vec![(MGR, OBJ_A)]);
        assert_eq!(
            h.logs,
            vec!["pending guard: off: the game's remove failed (guarded)"]
        );
        g.step(&mut h, 4000);
        assert_eq!(h.removes, vec![(MGR, OBJ_A)]);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn step_logs_table_high_water_at_cadence_and_floor() {
        let mut h = Mock::ready();
        let nine: Vec<u32> = (1..=9).collect();
        h.set_table(&nine);
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();

        g.step(&mut h, 5000);
        assert!(h.logs.is_empty());
        g.step(&mut h, 9999);
        assert!(h.logs.is_empty());
        g.step(&mut h, 10000);
        assert!(h.logs.is_empty());

        let ten: Vec<u32> = (1..=10).collect();
        h.set_table(&ten);
        g.step(&mut h, 10000);
        assert!(h.logs.is_empty());
        g.step(&mut h, 15000);
        assert_eq!(
            h.logs,
            vec!["pending guard: 10 vehicles unfinished in the game's table (of 100), the most so far"]
        );
        assert_eq!(g.high(), 10);

        let twelve: Vec<u32> = (1..=12).collect();
        h.set_table(&twelve);
        g.step(&mut h, 19999);
        assert_eq!(h.logs.len(), 1);
        g.step(&mut h, 20000);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("pending guard: 12 vehicles unfinished in the game's table (of 100), the most so far")
        );
        assert_eq!(g.high(), 12);

        let eleven: Vec<u32> = (1..=11).collect();
        h.set_table(&eleven);
        g.step(&mut h, 25000);
        assert_eq!(h.logs.len(), 2);

        let thirteen: Vec<u32> = (1..=13).collect();
        h.set_table(&thirteen);
        g.step(&mut h, 30000);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(
            h.logs[2],
            "pending guard: 13 vehicles unfinished in the game's table (of 100), the most so far"
        );
        assert_eq!(g.high(), 13);
    }

    #[test]
    fn step_logs_ref_pool_every_minute_above_threshold() {
        let mut h = Mock::ready();
        let mut g = PendingGuard::new();
        assert!(g.init(&mut h));
        h.logs.clear();

        g.step(&mut h, 60000);
        assert!(h.logs.is_empty());

        h.set_pool(1000, 260);
        g.step(&mut h, 119999);
        assert!(h.logs.is_empty());
        g.step(&mut h, 120000);
        assert_eq!(h.logs, vec!["ref pool: 260 of 1000 in use (26%)"]);

        h.set_pool(1000, 300);
        g.step(&mut h, 179999);
        assert_eq!(h.logs.len(), 1);
        g.step(&mut h, 180000);
        assert_eq!(
            h.logs.last().map(String::as_str),
            Some("ref pool: 300 of 1000 in use (30%)")
        );

        h.set_pool(0, 5);
        g.step(&mut h, 240000);
        assert_eq!(h.logs.len(), 2);

        h.set_pool(1000, 500);
        g.step(&mut h, 240001);
        assert_eq!(h.logs.len(), 2);
        g.step(&mut h, 300000);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(h.logs[2], "ref pool: 500 of 1000 in use (50%)");
    }
}
