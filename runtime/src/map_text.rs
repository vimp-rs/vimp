pub const K_BUILD: u32 = 1794606036;
pub const K_LOOKUP_RVA: u32 = 0x37580D0;
pub const K_EXISTS_RVA: u32 = 0x1CD5270;
pub const K_ANY_TABLE: u64 = 0xFFFF_FFFE_A5B6_7FD4;
pub const K_FIRST: u32 = 0x564D_0000;
pub const K_CAPACITY: usize = 1024;
pub const K_MAX_BYTES: usize = 128;
pub const K_ENTRY_SIZE: usize = 16;
pub const K_TEXT_FIELD: u64 = 8;
pub const K_RECORD_TEXT_OFFSET: u64 = 0x18;
pub const K_METHOD_COUNT: usize = 6;

pub const K_EXISTS_HEAD: [u8; 10] = [
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8D, 0x3D,
];
pub const K_EXISTS_TAIL: [u8; 6] = [0x89, 0xCE, 0x48, 0x89, 0xF9, 0xE8];
pub const K_LOOKUP_PREFIX: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78,
];

pub fn valid_text(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > K_MAX_BYTES {
        return false;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut visible = false;
    for unit in text.encode_utf16() {
        if unit < 32
            || (127..=159).contains(&unit)
            || unit == b'~' as u16
            || unit == b'"' as u16
            || unit == 0x2028
            || unit == 0x2029
        {
            return false;
        }
        if unit != b' ' as u16 {
            visible = true;
        }
    }
    visible
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lookup {
    Entry(usize),
    Original(u64),
    Fault,
}

#[derive(Clone)]
struct Slot {
    present: bool,
    len: u8,
    bytes: [u8; K_MAX_BYTES + 1],
}

impl Default for Slot {
    fn default() -> Self {
        Slot {
            present: false,
            len: 0,
            bytes: [0u8; K_MAX_BYTES + 1],
        }
    }
}

pub struct MapText {
    labels: Vec<Slot>,
    published: u32,
    original: bool,
    exists_addr: Option<u64>,
}

impl MapText {
    pub fn new() -> Self {
        MapText {
            labels: (0..K_CAPACITY).map(|_| Slot::default()).collect(),
            published: 0,
            original: false,
            exists_addr: None,
        }
    }

    pub fn published(&self) -> u32 {
        self.published
    }

    pub fn installed(&self) -> bool {
        self.original
    }

    pub fn has_exists(&self) -> bool {
        self.exists_addr.is_some()
    }

    pub fn label(&self, index: usize) -> Option<&[u8]> {
        let slot = self.labels.get(index)?;
        if !slot.present {
            return None;
        }
        Some(&slot.bytes[..slot.len as usize])
    }
}

impl Default for MapText {
    fn default() -> Self {
        MapText::new()
    }
}

pub trait Host {
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_u64(&mut self, addr: u64, value: u64) -> bool;
    fn detour(&mut self, image: u64, build: u32, rva: u32, prefix: &[u8]) -> Option<String>;
    fn text_exists(&mut self, key: u32) -> Option<bool>;
    fn original_lookup(&mut self, table: u64, key: u32, exact: u8, found: u64) -> u64;
}

impl MapText {
    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        image: u64,
        build: u32,
    ) -> Option<String> {
        if image == 0 || build != K_BUILD || image > u64::MAX - u64::from(K_LOOKUP_RVA) {
            return Some("unsupported game build".to_string());
        }
        let exists_rva = u64::from(K_EXISTS_RVA);
        if self.original {
            return if self.exists_addr == Some(image + exists_rva) {
                None
            } else {
                Some("text disabled".to_string())
            };
        }
        let entry = image + exists_rva;
        let mut head = [0u8; 10];
        if !host.read_bytes(entry, &mut head) {
            return Some("text check unavailable at 0x1CD5270".to_string());
        }
        if head != K_EXISTS_HEAD {
            return Some("text exists at 0x1CD5270".to_string());
        }
        let mut tail = [0u8; 6];
        if !host.read_bytes(entry + 14, &mut tail) {
            return Some("text check unavailable at 0x1CD5270".to_string());
        }
        if tail != K_EXISTS_TAIL {
            return Some("text exists at 0x1CD5270".to_string());
        }
        if let Some(error) = host.detour(image, build, K_LOOKUP_RVA, &K_LOOKUP_PREFIX) {
            return Some(error);
        }
        self.original = true;
        self.exists_addr = Some(entry);
        None
    }

    pub fn add<H: Host + ?Sized>(&mut self, host: &mut H, text: &[u8]) -> u32 {
        if self.exists_addr.is_none() || !valid_text(text) {
            return 0;
        }
        let mut index = self.published;
        for old in 0..index as usize {
            let slot = &self.labels[old];
            if slot.present && text == &slot.bytes[..slot.len as usize] {
                return K_FIRST.wrapping_add(old as u32);
            }
        }
        while (index as usize) < K_CAPACITY {
            let key = K_FIRST.wrapping_add(index);
            match host.text_exists(key) {
                Some(true) => index += 1,
                Some(false) => break,
                None => {
                    self.exists_addr = None;
                    return 0;
                }
            }
        }
        if index as usize == K_CAPACITY {
            self.published = index;
            return 0;
        }
        let slot = &mut self.labels[index as usize];
        slot.bytes[..text.len()].copy_from_slice(text);
        slot.bytes[text.len()] = 0;
        slot.len = text.len() as u8;
        slot.present = true;
        self.published = index + 1;
        K_FIRST.wrapping_add(index)
    }

    pub fn lookup<H: Host + ?Sized>(
        &self,
        host: &mut H,
        table: u64,
        key: u32,
        exact: u8,
        found: u64,
    ) -> Lookup {
        let offset = key.wrapping_sub(K_FIRST);
        if (offset as usize) < K_CAPACITY && offset < self.published && self.labels[offset as usize].present
        {
            if table != 0 && !host.write_u64(table, K_ANY_TABLE) {
                return Lookup::Fault;
            }
            if found != 0 && !host.write_u64(found, K_ANY_TABLE) {
                return Lookup::Fault;
            }
            return Lookup::Entry(offset as usize);
        }
        if self.original {
            Lookup::Original(host.original_lookup(table, key, exact, found))
        } else {
            Lookup::Original(0)
        }
    }
}

pub fn read_text<H: Host + ?Sized>(host: &mut H, entry: u64, record: u64) -> bool {
    if entry == 0 || record == 0 {
        return false;
    }
    let mut raw = [0u8; 8];
    if !host.read_bytes(entry.wrapping_add(K_TEXT_FIELD), &mut raw) {
        return false;
    }
    let value = u64::from_le_bytes(raw);
    host.write_u64(record.wrapping_add(K_RECORD_TEXT_OFFSET), value)
}

pub fn unused(_state: u64, _record: u64) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const IMAGE: u64 = 0x1_4000_0000;
    const ENTRY: u64 = IMAGE + K_EXISTS_RVA as u64;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        writes: Vec<(u64, u64)>,
        write_fail: BTreeSet<u64>,
        detours: Vec<(u64, u32, u32, Vec<u8>)>,
        detour_error: Option<String>,
        exists_calls: Vec<u32>,
        exists_true: BTreeSet<u32>,
        exists_fault: BTreeSet<u32>,
        original_calls: Vec<(u64, u32, u8, u64)>,
        original_result: u64,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                reads: Vec::new(),
                writes: Vec::new(),
                write_fail: BTreeSet::new(),
                detours: Vec::new(),
                detour_error: None,
                exists_calls: Vec::new(),
                exists_true: BTreeSet::new(),
                exists_fault: BTreeSet::new(),
                original_calls: Vec::new(),
                original_result: 0,
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u64(&mut self, addr: u64, value: u64) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_exists(&mut self, image: u64) {
            let entry = image + u64::from(K_EXISTS_RVA);
            self.put(entry, &K_EXISTS_HEAD);
            self.put(entry + 14, &K_EXISTS_TAIL);
        }

        fn ready() -> (Self, MapText) {
            let mut host = Mock::new();
            host.put_exists(IMAGE);
            let mut map = MapText::new();
            assert_eq!(map.init(&mut host, IMAGE, K_BUILD), None);
            (host, map)
        }
    }

    impl Host for Mock {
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

        fn write_u64(&mut self, addr: u64, value: u64) -> bool {
            self.writes.push((addr, value));
            if self.write_fail.contains(&addr) {
                return false;
            }
            self.put_u64(addr, value);
            true
        }

        fn detour(
            &mut self,
            image: u64,
            build: u32,
            rva: u32,
            prefix: &[u8],
        ) -> Option<String> {
            self.detours.push((image, build, rva, prefix.to_vec()));
            self.detour_error.clone()
        }

        fn text_exists(&mut self, key: u32) -> Option<bool> {
            self.exists_calls.push(key);
            if self.exists_fault.contains(&key) {
                return None;
            }
            Some(self.exists_true.contains(&key))
        }

        fn original_lookup(&mut self, table: u64, key: u32, exact: u8, found: u64) -> u64 {
            self.original_calls.push((table, key, exact, found));
            self.original_result
        }
    }

    #[test]
    fn valid_text_enforces_utf8_controls_and_visible_content() {
        assert!(valid_text(b"Hello"));
        assert!(valid_text("Caf\u{00e9}".as_bytes()));
        assert!(valid_text("\u{1F600}".as_bytes()));
        assert!(valid_text("a\u{00a0}b".as_bytes()));
        assert!(valid_text(b" A "));
        assert!(valid_text(&[b'a'; K_MAX_BYTES]));
        assert!(!valid_text(&[b'a'; K_MAX_BYTES + 1]));
        assert!(!valid_text(b""));
        assert!(!valid_text(b"    "));
        assert!(!valid_text(b"a~b"));
        assert!(!valid_text(b"a\"b"));
        assert!(!valid_text(b"a\nb"));
        assert!(!valid_text(b"a\0b"));
        assert!(!valid_text(b"a\x1fb"));
        assert!(!valid_text("a\u{007f}b".as_bytes()));
        assert!(!valid_text("a\u{0085}b".as_bytes()));
        assert!(!valid_text("a\u{009f}b".as_bytes()));
        assert!(!valid_text("a\u{2028}b".as_bytes()));
        assert!(!valid_text("a\u{2029}b".as_bytes()));
        assert!(!valid_text(&[0xFF, 0xFE]));
        assert!(!valid_text(&[0xC0, 0xAF]));
        assert!(!valid_text(&[0xED, 0xA0, 0x80]));
        assert!(!valid_text(&[0xF4, 0x90, 0x80, 0x80]));
    }

    #[test]
    fn init_rejects_unsupported_build_and_out_of_range_image() {
        let mut host = Mock::new();
        let mut map = MapText::new();
        assert_eq!(
            map.init(&mut host, 0, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD + 1),
            Some("unsupported game build".to_string())
        );
        let too_high = u64::MAX - u64::from(K_LOOKUP_RVA) + 1;
        assert_eq!(
            map.init(&mut host, too_high, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert!(host.reads.is_empty());
        assert!(host.detours.is_empty());
        assert!(!map.installed());
    }

    #[test]
    fn init_checks_exists_bytes_before_installing_detour() {
        let mut host = Mock::new();
        let mut map = MapText::new();
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD),
            Some("text check unavailable at 0x1CD5270".to_string())
        );
        assert_eq!(host.reads, vec![(ENTRY, 10)]);
        assert!(host.detours.is_empty());

        let mut host = Mock::new();
        host.put(ENTRY, &[0u8; 10]);
        let mut map = MapText::new();
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD),
            Some("text exists at 0x1CD5270".to_string())
        );
        assert_eq!(host.reads, vec![(ENTRY, 10)]);
        assert!(host.detours.is_empty());

        let mut host = Mock::new();
        host.put(ENTRY, &K_EXISTS_HEAD);
        let mut map = MapText::new();
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD),
            Some("text check unavailable at 0x1CD5270".to_string())
        );
        assert_eq!(host.reads, vec![(ENTRY, 10), (ENTRY + 14, 6)]);
        assert!(host.detours.is_empty());

        let mut host = Mock::new();
        host.put(ENTRY, &K_EXISTS_HEAD);
        host.put(ENTRY + 14, &[0u8; 6]);
        let mut map = MapText::new();
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD),
            Some("text exists at 0x1CD5270".to_string())
        );
        assert_eq!(host.reads, vec![(ENTRY, 10), (ENTRY + 14, 6)]);
        assert!(host.detours.is_empty());
        assert!(!map.installed());
    }

    #[test]
    fn init_propagates_detour_error_and_installs_once() {
        let mut host = Mock::new();
        host.put_exists(IMAGE);
        host.detour_error = Some("map hook at 0x37580D0: unexpected map instruction".to_string());
        let mut map = MapText::new();
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD),
            Some("map hook at 0x37580D0: unexpected map instruction".to_string())
        );
        assert_eq!(
            host.detours,
            vec![(IMAGE, K_BUILD, K_LOOKUP_RVA, K_LOOKUP_PREFIX.to_vec())]
        );
        assert!(!map.installed());
        assert!(!map.has_exists());
        assert_eq!(map.add(&mut host, b"A"), 0);
        assert!(host.exists_calls.is_empty());

        let mut host = Mock::new();
        host.put_exists(IMAGE);
        let mut map = MapText::new();
        assert_eq!(map.init(&mut host, IMAGE, K_BUILD), None);
        assert!(map.installed());
        assert!(map.has_exists());
        assert_eq!(host.reads, vec![(ENTRY, 10), (ENTRY + 14, 6)]);
        assert_eq!(
            host.detours,
            vec![(IMAGE, K_BUILD, K_LOOKUP_RVA, K_LOOKUP_PREFIX.to_vec())]
        );
        assert_eq!(map.init(&mut host, IMAGE, K_BUILD), None);
        assert_eq!(host.reads.len(), 2);
        assert_eq!(host.detours.len(), 1);

        let other = IMAGE + 0x1000;
        assert_eq!(
            map.init(&mut host, other, K_BUILD + 1),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            map.init(&mut host, other, K_BUILD),
            Some("text disabled".to_string())
        );
        assert_eq!(host.reads.len(), 2);
        assert_eq!(host.detours.len(), 1);
        assert_eq!(map.add(&mut host, b"A"), K_FIRST);
    }

    impl Mock {
        fn u64_at(&self, addr: u64) -> Option<u64> {
            let mut raw = [0u8; 8];
            for i in 0..8u64 {
                raw[i as usize] = *self.mem.get(&addr.wrapping_add(i))?;
            }
            Some(u64::from_le_bytes(raw))
        }
    }

    #[test]
    fn add_allocates_and_deduplicates_labels() {
        let mut host = Mock::new();
        let mut map = MapText::new();
        assert_eq!(map.add(&mut host, b"Alpha"), 0);
        assert!(host.exists_calls.is_empty());

        let (mut host, mut map) = Mock::ready();
        assert_eq!(map.add(&mut host, b"Alpha"), K_FIRST);
        assert_eq!(host.exists_calls, vec![K_FIRST]);
        assert_eq!(map.label(0), Some(&b"Alpha"[..]));
        assert_eq!(map.published(), 1);

        assert_eq!(map.add(&mut host, b"Alpha"), K_FIRST);
        assert_eq!(host.exists_calls, vec![K_FIRST]);

        assert_eq!(map.add(&mut host, b"Beta"), K_FIRST + 1);
        assert_eq!(host.exists_calls, vec![K_FIRST, K_FIRST + 1]);
        assert_eq!(map.label(0), Some(&b"Alpha"[..]));
        assert_eq!(map.label(1), Some(&b"Beta"[..]));
        assert_eq!(map.label(2), None);
        assert_eq!(map.published(), 2);

        assert_eq!(map.add(&mut host, b"Alpha"), K_FIRST);
        assert_eq!(map.add(&mut host, b""), 0);
        assert_eq!(map.add(&mut host, b"   "), 0);
        assert_eq!(map.add(&mut host, b"bad~"), 0);
        assert_eq!(map.add(&mut host, &[0xFF]), 0);
        assert_eq!(host.exists_calls.len(), 2);
        assert_eq!(map.published(), 2);
    }

    #[test]
    fn add_skips_keys_the_game_already_uses() {
        let (mut host, mut map) = Mock::ready();
        host.exists_true.insert(K_FIRST);
        host.exists_true.insert(K_FIRST + 1);
        assert_eq!(map.add(&mut host, b"Label"), K_FIRST + 2);
        assert_eq!(host.exists_calls, vec![K_FIRST, K_FIRST + 1, K_FIRST + 2]);
        assert_eq!(map.published(), 3);
        assert_eq!(map.label(0), None);
        assert_eq!(map.label(1), None);
        assert_eq!(map.label(2), Some(&b"Label"[..]));

        assert_eq!(map.add(&mut host, b"Label"), K_FIRST + 2);
        assert_eq!(host.exists_calls.len(), 3);

        assert_eq!(map.add(&mut host, b"Next"), K_FIRST + 3);
        assert_eq!(
            host.exists_calls,
            vec![K_FIRST, K_FIRST + 1, K_FIRST + 2, K_FIRST + 3]
        );
        assert_eq!(map.label(3), Some(&b"Next"[..]));
        assert_eq!(map.published(), 4);
    }

    #[test]
    fn add_handles_full_registry_and_exists_faults() {
        let (mut host, mut map) = Mock::ready();
        for i in 0..K_CAPACITY as u32 {
            host.exists_true.insert(K_FIRST + i);
        }
        assert_eq!(map.add(&mut host, b"Full"), 0);
        assert_eq!(map.published(), 1024);
        assert_eq!(host.exists_calls.len(), 1024);
        assert_eq!(host.exists_calls[0], K_FIRST);
        assert_eq!(host.exists_calls[1023], K_FIRST + 1023);
        assert_eq!(map.label(0), None);

        assert_eq!(map.add(&mut host, b"Another"), 0);
        assert_eq!(host.exists_calls.len(), 1024);
        assert_eq!(map.published(), 1024);

        let (mut host, mut map) = Mock::ready();
        host.exists_true.insert(K_FIRST);
        host.exists_fault.insert(K_FIRST + 1);
        assert_eq!(map.add(&mut host, b"Broken"), 0);
        assert_eq!(host.exists_calls, vec![K_FIRST, K_FIRST + 1]);
        assert_eq!(map.published(), 0);
        assert_eq!(map.label(0), None);

        assert_eq!(map.add(&mut host, b"Again"), 0);
        assert_eq!(host.exists_calls.len(), 2);
        let detours = host.detours.len();
        let reads = host.reads.len();
        assert_eq!(
            map.init(&mut host, IMAGE, K_BUILD),
            Some("text disabled".to_string())
        );
        assert_eq!(host.detours.len(), detours);
        assert_eq!(host.reads.len(), reads);

        host.original_result = 0x88;
        assert_eq!(
            map.lookup(&mut host, 0x10, K_FIRST, 1, 0x20),
            Lookup::Original(0x88)
        );
        assert_eq!(host.original_calls, vec![(0x10, K_FIRST, 1, 0x20)]);
    }

    #[test]
    fn lookup_writes_any_table_and_returns_the_slot() {
        let (mut host, mut map) = Mock::ready();
        assert_eq!(map.add(&mut host, b"Alpha"), K_FIRST);
        assert_eq!(map.add(&mut host, b"Beta"), K_FIRST + 1);
        host.writes.clear();
        host.original_calls.clear();

        assert_eq!(
            map.lookup(&mut host, 0x1000, K_FIRST, 1, 0x2000),
            Lookup::Entry(0)
        );
        assert_eq!(
            host.writes,
            vec![(0x1000, K_ANY_TABLE), (0x2000, K_ANY_TABLE)]
        );
        assert_eq!(host.u64_at(0x1000), Some(K_ANY_TABLE));
        assert_eq!(host.u64_at(0x2000), Some(K_ANY_TABLE));
        assert!(host.original_calls.is_empty());

        host.writes.clear();
        assert_eq!(
            map.lookup(&mut host, 0, K_FIRST + 1, 0, 0x2000),
            Lookup::Entry(1)
        );
        assert_eq!(host.writes, vec![(0x2000, K_ANY_TABLE)]);

        host.writes.clear();
        assert_eq!(
            map.lookup(&mut host, 0x3000, K_FIRST, 255, 0),
            Lookup::Entry(0)
        );
        assert_eq!(host.writes, vec![(0x3000, K_ANY_TABLE)]);

        host.writes.clear();
        assert_eq!(map.lookup(&mut host, 0, K_FIRST, 0, 0), Lookup::Entry(0));
        assert!(host.writes.is_empty());
        assert!(host.original_calls.is_empty());
    }

    #[test]
    fn lookup_falls_back_for_misses_and_swallows_write_faults() {
        let (mut host, mut map) = Mock::ready();
        assert_eq!(map.add(&mut host, b"Alpha"), K_FIRST);
        assert_eq!(map.add(&mut host, b"Beta"), K_FIRST + 1);
        host.original_result = 0xABCDEF;
        host.writes.clear();
        host.original_calls.clear();

        let below = K_FIRST.wrapping_sub(1);
        assert_eq!(
            map.lookup(&mut host, 0x10, below, 1, 0x20),
            Lookup::Original(0xABCDEF)
        );
        assert_eq!(host.original_calls.last(), Some(&(0x10, below, 1, 0x20)));
        assert!(host.writes.is_empty());

        assert_eq!(
            map.lookup(&mut host, 0x10, K_FIRST + 2, 0, 0x20),
            Lookup::Original(0xABCDEF)
        );
        assert_eq!(
            map.lookup(&mut host, 0x10, K_FIRST + K_CAPACITY as u32, 1, 0x20),
            Lookup::Original(0xABCDEF)
        );
        assert_eq!(host.original_calls.len(), 3);
        assert!(host.writes.is_empty());

        host.original_calls.clear();
        host.write_fail.insert(0x1000);
        assert_eq!(
            map.lookup(&mut host, 0x1000, K_FIRST, 1, 0x2000),
            Lookup::Fault
        );
        assert_eq!(host.writes, vec![(0x1000, K_ANY_TABLE)]);
        assert!(host.original_calls.is_empty());

        host.writes.clear();
        host.write_fail.clear();
        host.write_fail.insert(0x2000);
        assert_eq!(
            map.lookup(&mut host, 0x1000, K_FIRST, 1, 0x2000),
            Lookup::Fault
        );
        assert_eq!(
            host.writes,
            vec![(0x1000, K_ANY_TABLE), (0x2000, K_ANY_TABLE)]
        );
        assert_eq!(host.u64_at(0x1000), Some(K_ANY_TABLE));
        assert!(host.original_calls.is_empty());

        host.writes.clear();
        assert_eq!(
            map.lookup(&mut host, 0, K_FIRST, 1, 0x2000),
            Lookup::Fault
        );
        assert_eq!(host.writes, vec![(0x2000, K_ANY_TABLE)]);
        assert!(host.original_calls.is_empty());

        let mut raw_host = Mock::new();
        let raw_map = MapText::new();
        raw_host.original_result = 0x55;
        assert_eq!(
            raw_map.lookup(&mut raw_host, 0x10, K_FIRST, 1, 0x20),
            Lookup::Original(0)
        );
        assert!(raw_host.original_calls.is_empty());
        assert!(raw_host.writes.is_empty());
    }

    #[test]
    fn lookup_ignores_skipped_slots_and_falls_back() {
        let (mut host, mut map) = Mock::ready();
        host.exists_true.insert(K_FIRST);
        assert_eq!(map.add(&mut host, b"Skipped"), K_FIRST + 1);
        host.original_result = 0x777;
        host.original_calls.clear();
        host.writes.clear();

        assert_eq!(
            map.lookup(&mut host, 0x30, K_FIRST, 1, 0x40),
            Lookup::Original(0x777)
        );
        assert_eq!(host.original_calls, vec![(0x30, K_FIRST, 1, 0x40)]);
        assert!(host.writes.is_empty());

        assert_eq!(
            map.lookup(&mut host, 0x30, K_FIRST + 1, 1, 0x40),
            Lookup::Entry(1)
        );
        assert_eq!(
            host.writes,
            vec![(0x30, K_ANY_TABLE), (0x40, K_ANY_TABLE)]
        );
        assert_eq!(host.original_calls.len(), 1);
    }

    #[test]
    fn read_text_copies_entry_pointer_into_record() {
        let mut host = Mock::new();
        host.put_u64(0x3008, 0x5000);
        assert!(read_text(&mut host, 0x3000, 0x4000));
        assert_eq!(host.reads, vec![(0x3008, 8)]);
        assert_eq!(host.writes, vec![(0x4018, 0x5000)]);
        assert_eq!(host.u64_at(0x4018), Some(0x5000));

        let mut host = Mock::new();
        assert!(!read_text(&mut host, 0, 0x4000));
        assert!(!read_text(&mut host, 0x3000, 0));
        assert!(host.reads.is_empty());
        assert!(host.writes.is_empty());

        let mut host = Mock::new();
        assert!(!read_text(&mut host, 0x3000, 0x4000));
        assert_eq!(host.reads, vec![(0x3008, 8)]);
        assert!(host.writes.is_empty());

        let mut host = Mock::new();
        host.put_u64(0x3008, 0x5000);
        host.write_fail.insert(0x4018);
        assert!(!read_text(&mut host, 0x3000, 0x4000));
        assert_eq!(host.writes, vec![(0x4018, 0x5000)]);
        assert_eq!(host.u64_at(0x4018), None);

        assert!(!unused(0, 0));
    }
}
