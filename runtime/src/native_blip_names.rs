pub const K_BUILD: u32 = 1_794_606_036;
pub const K_LOCK: u32 = 0x4B40;
pub const K_UNLOCK: u32 = 0x4D9D_AB0;
pub const K_GUARD: u32 = 0xAAD4_4E0;
pub const K_LOOKUP: u32 = 0x1544_6D0;
pub const K_MAKE: u32 = 0x375E_010;
pub const K_APPLY: u32 = 0xC1B_770;
pub const K_FREE: u32 = 0xC1B_950;
pub const K_LOCK_REFERENCE: u32 = 0x44BC_69F;
pub const K_HANDLE_FIELD: u32 = 0x2A58_495;
pub const K_HANDLE_OFFSET: u64 = 0x140;

pub const K_LOCK_HEAD: [u8; 12] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28];
pub const K_UNLOCK_HEAD: [u8; 10] = [0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8];
pub const K_LOOKUP_HEAD: [u8; 12] = [0x56, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xCE, 0xE8, 0x64, 0x44, 0x98, 0x03];
pub const K_MAKE_HEAD: [u8; 12] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xD6];
pub const K_APPLY_HEAD: [u8; 12] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8A, 0x81, 0x4B, 0x01, 0x00];
pub const K_FREE_HEAD: [u8; 10] = [0x56, 0x48, 0x83, 0xEC, 0x20, 0x31, 0xD2, 0x48, 0x89, 0xCE];
pub const K_LOCK_REFERENCE_HEAD: [u8; 7] = [0x48, 0x8D, 0x3D, 0x3A, 0x7E, 0x61, 0x06];
pub const K_HANDLE_FIELD_HEAD: [u8; 6] = [0x89, 0x8E, 0x40, 0x01, 0x00, 0x00];

pub const K_SITES: [(&str, u32, &[u8]); 8] = [
    ("lock at 0x4B40", K_LOCK, &K_LOCK_HEAD),
    ("unlock at 0x4D9DAB0", K_UNLOCK, &K_UNLOCK_HEAD),
    ("lookup at 0x15446D0", K_LOOKUP, &K_LOOKUP_HEAD),
    ("make at 0x375E010", K_MAKE, &K_MAKE_HEAD),
    ("apply at 0xC1B770", K_APPLY, &K_APPLY_HEAD),
    ("free at 0xC1B950", K_FREE, &K_FREE_HEAD),
    ("lock reference at 0x44BC69F", K_LOCK_REFERENCE, &K_LOCK_REFERENCE_HEAD),
    ("handle field at 0x2A58495", K_HANDLE_FIELD, &K_HANDLE_FIELD_HEAD),
];

pub trait Host {
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn call_lock(&mut self, addr: u64, guard: u64) -> bool;
    fn call_unlock(&mut self, addr: u64, guard: u64) -> bool;
    fn call_lookup(&mut self, addr: u64, handle: i32) -> Option<u64>;
    fn call_make(&mut self, addr: u64, label: &mut [u8; 16], text: &str, flag: bool) -> bool;
    fn call_apply(&mut self, addr: u64, blip: u64, label: &[u8; 16]) -> bool;
    fn call_free(&mut self, addr: u64, label: &[u8; 16]) -> bool;
    fn read_i32(&mut self, addr: u64) -> Option<i32>;
}

#[derive(Debug, Default)]
pub struct BlipNames {
    base: u64,
}

fn matches<H: Host + ?Sized>(host: &mut H, image: u64, rva: u32, want: &[u8]) -> bool {
    let mut have = vec![0u8; want.len()];
    if !host.read_bytes(image.wrapping_add(u64::from(rva)), &mut have) {
        return false;
    }
    have == want
}

impl BlipNames {
    pub fn new() -> Self {
        BlipNames { base: 0 }
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn valid_text(text: &[u8]) -> bool {
        if text.is_empty() || text.len() > 64 {
            return false;
        }
        let Ok(s) = std::str::from_utf8(text) else {
            return false;
        };
        let mut visible = false;
        for c in s.encode_utf16() {
            if c < 32
                || (127..=159).contains(&c)
                || c == 0x7E
                || c == 0x22
                || c == 0x2028
                || c == 0x2029
            {
                return false;
            }
            if c != 0x20 {
                visible = true;
            }
        }
        visible
    }

    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        image: u64,
        build: u32,
    ) -> Result<(), &'static str> {
        self.base = 0;
        if image == 0 || build != K_BUILD {
            return Err("unsupported game build");
        }
        for (message, rva, bytes) in K_SITES {
            if !matches(host, image, rva, bytes) {
                return Err(message);
            }
        }
        self.base = image;
        Ok(())
    }

    pub fn set<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        handle: i32,
        text: &[u8],
    ) -> Result<(), &'static str> {
        if handle <= 0 {
            return Err("invalid_handle");
        }
        if !Self::valid_text(text) {
            return Err("invalid_text");
        }
        if self.base == 0 {
            return Err("unsupported");
        }
        let Ok(s) = std::str::from_utf8(text) else {
            return Err("invalid_text");
        };
        self.submit(host, handle, s)
    }

    fn submit<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        handle: i32,
        text: &str,
    ) -> Result<(), &'static str> {
        let base = self.base;
        let guard = base.wrapping_add(u64::from(K_GUARD));
        let mut fault = false;
        let mut outcome: Result<(), &'static str> = Err("blip_missing");
        if !host.call_lock(base.wrapping_add(u64::from(K_LOCK)), guard) {
            fault = true;
        } else {
            match host.call_lookup(base.wrapping_add(u64::from(K_LOOKUP)), handle) {
                None => fault = true,
                Some(blip) => {
                    let mut matched = false;
                    if blip != 0 {
                        match host.read_i32(blip.wrapping_add(K_HANDLE_OFFSET)) {
                            None => fault = true,
                            Some(v) => matched = v == handle,
                        }
                    }
                    if !fault && blip != 0 && matched {
                        let mut label = [0u8; 16];
                        if !host.call_make(
                            base.wrapping_add(u64::from(K_MAKE)),
                            &mut label,
                            text,
                            true,
                        ) {
                            fault = true;
                        } else {
                            let applied = host.call_apply(
                                base.wrapping_add(u64::from(K_APPLY)),
                                blip,
                                &label,
                            );
                            let freed = host.call_free(
                                base.wrapping_add(u64::from(K_FREE)),
                                &label,
                            );
                            if applied && freed {
                                outcome = Ok(());
                            } else {
                                fault = true;
                            }
                        }
                    }
                }
            }
            if !host.call_unlock(base.wrapping_add(u64::from(K_UNLOCK)), guard) {
                fault = true;
            }
        }
        if fault {
            self.base = 0;
            return Err("game_fault");
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const IMAGE: u64 = 0x1_4000_0000;
    const BLIP: u64 = 0x2_0000_0000;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        read_calls: Vec<(u64, usize)>,
        order: Vec<String>,
        lock_fail: bool,
        unlock_fail: bool,
        lookup_fault: bool,
        lookup_blip: u64,
        handle_at_blip: Option<i32>,
        handle_read_addr: Option<u64>,
        handle_reads: usize,
        make_fail: bool,
        make_flag: Option<bool>,
        make_text: Option<String>,
        make_label: [u8; 16],
        apply_fail: bool,
        free_fail: bool,
        applied_label: Option<[u8; 16]>,
        freed_label: Option<[u8; 16]>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                read_calls: Vec::new(),
                order: Vec::new(),
                lock_fail: false,
                unlock_fail: false,
                lookup_fault: false,
                lookup_blip: BLIP,
                handle_at_blip: Some(42),
                handle_read_addr: None,
                handle_reads: 0,
                make_fail: false,
                make_flag: None,
                make_text: None,
                make_label: [0xAB; 16],
                apply_fail: false,
                free_fail: false,
                applied_label: None,
                freed_label: None,
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn block_read(&mut self, addr: u64, len: usize) {
            self.bad_reads.push((addr, addr.saturating_add(len as u64)));
        }

        fn blocked(&self, addr: u64, len: usize) -> bool {
            let end = addr.saturating_add(len as u64);
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn loaded() -> Self {
            let mut m = Mock::new();
            for (_, rva, bytes) in K_SITES {
                m.put(IMAGE + u64::from(rva), bytes);
            }
            m
        }
    }

    impl Host for Mock {
        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.read_calls.push((addr, out.len()));
            if self.blocked(addr, out.len()) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self
                    .mem
                    .get(&addr.wrapping_add(i as u64))
                    .copied()
                    .unwrap_or(0);
            }
            true
        }

        fn call_lock(&mut self, addr: u64, guard: u64) -> bool {
            self.order.push(format!("lock {:X} {:X}", addr, guard));
            !self.lock_fail
        }

        fn call_unlock(&mut self, addr: u64, guard: u64) -> bool {
            self.order.push(format!("unlock {:X} {:X}", addr, guard));
            !self.unlock_fail
        }

        fn call_lookup(&mut self, addr: u64, handle: i32) -> Option<u64> {
            self.order.push(format!("lookup {:X} {}", addr, handle));
            if self.lookup_fault {
                None
            } else {
                Some(self.lookup_blip)
            }
        }

        fn call_make(&mut self, addr: u64, label: &mut [u8; 16], text: &str, flag: bool) -> bool {
            self.order.push(format!("make {:X} {} {}", addr, text, flag));
            self.make_flag = Some(flag);
            self.make_text = Some(text.to_string());
            if !self.make_fail {
                *label = self.make_label;
            }
            !self.make_fail
        }

        fn call_apply(&mut self, addr: u64, blip: u64, label: &[u8; 16]) -> bool {
            self.order.push(format!("apply {:X} {:X}", addr, blip));
            self.applied_label = Some(*label);
            !self.apply_fail
        }

        fn call_free(&mut self, addr: u64, label: &[u8; 16]) -> bool {
            self.order.push(format!("free {:X}", addr));
            self.freed_label = Some(*label);
            !self.free_fail
        }

        fn read_i32(&mut self, addr: u64) -> Option<i32> {
            self.order.push(format!("read {:X}", addr));
            self.handle_read_addr = Some(addr);
            self.handle_reads += 1;
            let mut b = [0u8; 4];
            if self.blocked(addr, 4) {
                return None;
            }
            for (i, v) in b.iter_mut().enumerate() {
                *v = self
                    .mem
                    .get(&addr.wrapping_add(i as u64))
                    .copied()
                    .unwrap_or(0);
            }
            if let Some(v) = self.handle_at_blip {
                Some(v)
            } else {
                Some(i32::from_le_bytes(b))
            }
        }
    }

    fn ready() -> (Mock, BlipNames) {
        let mut m = Mock::loaded();
        m.put(BLIP + K_HANDLE_OFFSET, &42i32.to_le_bytes());
        let mut b = BlipNames::new();
        assert_eq!(b.init(&mut m, IMAGE, K_BUILD), Ok(()));
        m.read_calls.clear();
        m.order.clear();
        (m, b)
    }

    #[test]
    fn constants_and_sites_match_client_tables() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_LOCK, 0x4B40);
        assert_eq!(K_UNLOCK, 0x4D9D_AB0);
        assert_eq!(K_GUARD, 0xAAD4_4E0);
        assert_eq!(K_LOOKUP, 0x1544_6D0);
        assert_eq!(K_MAKE, 0x375E_010);
        assert_eq!(K_APPLY, 0xC1B_770);
        assert_eq!(K_FREE, 0xC1B_950);
        assert_eq!(K_LOCK_REFERENCE, 0x44BC_69F);
        assert_eq!(K_HANDLE_FIELD, 0x2A58_495);
        assert_eq!(K_HANDLE_OFFSET, 0x140);
        assert_eq!(K_SITES.len(), 8);
        assert_eq!(K_SITES[0].0, "lock at 0x4B40");
        assert_eq!(K_SITES[0].1, K_LOCK);
        assert_eq!(K_SITES[0].2.len(), 12);
        assert_eq!(K_SITES[1].0, "unlock at 0x4D9DAB0");
        assert_eq!(K_SITES[1].2.len(), 10);
        assert_eq!(K_SITES[2].0, "lookup at 0x15446D0");
        assert_eq!(K_SITES[3].0, "make at 0x375E010");
        assert_eq!(K_SITES[4].0, "apply at 0xC1B770");
        assert_eq!(K_SITES[5].0, "free at 0xC1B950");
        assert_eq!(K_SITES[6].0, "lock reference at 0x44BC69F");
        assert_eq!(K_SITES[6].2.len(), 7);
        assert_eq!(K_SITES[7].0, "handle field at 0x2A58495");
        assert_eq!(K_SITES[7].2.len(), 6);
        assert_eq!(BlipNames::new().base(), 0);
    }

    #[test]
    fn valid_text_matches_windows_rules() {
        assert!(!BlipNames::valid_text(b""));
        assert!(!BlipNames::valid_text(b" "));
        assert!(!BlipNames::valid_text(b"   "));
        assert!(BlipNames::valid_text(b"a"));
        assert!(BlipNames::valid_text(b" a "));
        assert!(BlipNames::valid_text(b"Hello, world"));
        assert!(BlipNames::valid_text("caf\u{e9}".as_bytes()));
        assert!(BlipNames::valid_text("\u{1F600}".as_bytes()));
        assert!(!BlipNames::valid_text(b"\x01"));
        assert!(!BlipNames::valid_text(b"a\x1fb"));
        assert!(!BlipNames::valid_text(b"a\x7fb"));
        assert!(!BlipNames::valid_text("\u{9f}".as_bytes()));
        assert!(BlipNames::valid_text("\u{a0}".as_bytes()));
        assert!(!BlipNames::valid_text(b"a~b"));
        assert!(!BlipNames::valid_text(b"a\"b"));
        assert!(!BlipNames::valid_text("\u{2028}".as_bytes()));
        assert!(!BlipNames::valid_text("\u{2029}".as_bytes()));
        assert!(!BlipNames::valid_text(&[0xFF]));
        assert!(!BlipNames::valid_text(&[0xC0, 0xAF]));
        assert!(!BlipNames::valid_text(&[0xED, 0xA0, 0x80]));
        assert!(!BlipNames::valid_text(&[0xE2, 0x82]));
        assert!(!BlipNames::valid_text(b"a\0b"));
        let sixty_four = [b'a'; 64];
        assert!(BlipNames::valid_text(&sixty_four));
        let sixty_five = [b'a'; 65];
        assert!(!BlipNames::valid_text(&sixty_five));
        let mut pad = vec![b'a'; 64];
        pad[0] = b' ';
        assert!(BlipNames::valid_text(&pad));
    }

    #[test]
    fn init_checks_build_image_and_every_site() {
        let mut b = BlipNames::new();
        let mut m = Mock::loaded();
        assert_eq!(b.init(&mut m, IMAGE, K_BUILD + 1), Err("unsupported game build"));
        assert_eq!(b.base(), 0);
        assert!(m.read_calls.is_empty());
        assert_eq!(b.init(&mut m, 0, K_BUILD), Err("unsupported game build"));
        assert!(m.read_calls.is_empty());

        for (i, (message, _, _)) in K_SITES.iter().enumerate() {
            let mut m = Mock::loaded();
            m.put(IMAGE + u64::from(K_SITES[i].1), &[0u8; 1]);
            let mut b = BlipNames::new();
            assert_eq!(b.init(&mut m, IMAGE, K_BUILD), Err(*message));
            assert_eq!(b.base(), 0, "{message}");
            assert_eq!(m.read_calls.len(), i + 1);
        }

        let mut m = Mock::loaded();
        m.block_read(IMAGE + u64::from(K_MAKE), 4);
        let mut b = BlipNames::new();
        assert_eq!(b.init(&mut m, IMAGE, K_BUILD), Err("make at 0x375E010"));
        assert_eq!(b.base(), 0);

        let mut m = Mock::loaded();
        let mut b = BlipNames::new();
        assert_eq!(b.init(&mut m, IMAGE, K_BUILD), Ok(()));
        assert_eq!(b.base(), IMAGE);
        assert_eq!(m.read_calls.len(), 8);
        for (i, (_, rva, bytes)) in K_SITES.iter().enumerate() {
            assert_eq!(m.read_calls[i], (IMAGE + u64::from(*rva), bytes.len()));
        }
        assert!(m.order.is_empty());

        let mut m2 = Mock::loaded();
        m2.put(IMAGE + u64::from(K_FREE), &[0x00]);
        assert_eq!(b.init(&mut m2, IMAGE, K_BUILD), Err("free at 0xC1B950"));
        assert_eq!(b.base(), 0);
    }

    #[test]
    fn set_checks_handle_text_and_base_before_submit() {
        let mut b = BlipNames::new();
        let mut m = Mock::loaded();
        assert_eq!(b.set(&mut m, 0, b"ok"), Err("invalid_handle"));
        assert_eq!(b.set(&mut m, -5, b"ok"), Err("invalid_handle"));
        assert_eq!(b.set(&mut m, 0, b""), Err("invalid_handle"));
        assert_eq!(b.set(&mut m, 0, b"\xff"), Err("invalid_handle"));
        assert_eq!(b.set(&mut m, 1, b""), Err("invalid_text"));
        assert_eq!(b.set(&mut m, 1, b" "), Err("invalid_text"));
        assert_eq!(b.set(&mut m, 1, b"a\x01"), Err("invalid_text"));
        assert_eq!(b.set(&mut m, 1, &[b'x'; 65]), Err("invalid_text"));
        assert_eq!(b.set(&mut m, 1, b"\xff"), Err("invalid_text"));
        assert_eq!(b.set(&mut m, 1, b"ok"), Err("unsupported"));
        assert_eq!(b.base(), 0);
        assert!(m.order.is_empty());
        assert!(m.read_calls.is_empty());
        let mut m = Mock::loaded();
        m.put(BLIP + K_HANDLE_OFFSET, &42i32.to_le_bytes());
        assert_eq!(b.init(&mut m, IMAGE, K_BUILD), Ok(()));
        m.order.clear();
        assert_eq!(b.set(&mut m, 0, b"ok"), Err("invalid_handle"));
        assert_eq!(b.set(&mut m, 1, b""), Err("invalid_text"));
        assert_eq!(b.set(&mut m, 7, &[b'x'; 64]), Err("blip_missing"));
        assert_eq!(b.base(), IMAGE);
    }

    #[test]
    fn set_success_walks_lock_lookup_make_apply_free_unlock() {
        let (mut m, mut b) = ready();
        assert_eq!(b.set(&mut m, 42, b"Garage"), Ok(()));
        assert_eq!(b.base(), IMAGE);
        let base = IMAGE;
        assert_eq!(
            m.order,
            vec![
                format!("lock {:X} {:X}", base + u64::from(K_LOCK), base + u64::from(K_GUARD)),
                format!("lookup {:X} 42", base + u64::from(K_LOOKUP)),
                format!("read {:X}", BLIP + K_HANDLE_OFFSET),
                format!("make {:X} Garage true", base + u64::from(K_MAKE)),
                format!("apply {:X} {:X}", base + u64::from(K_APPLY), BLIP),
                format!("free {:X}", base + u64::from(K_FREE)),
                format!("unlock {:X} {:X}", base + u64::from(K_UNLOCK), base + u64::from(K_GUARD)),
            ]
        );
        assert_eq!(m.make_flag, Some(true));
        assert_eq!(m.make_text.as_deref(), Some("Garage"));
        assert_eq!(m.applied_label, Some([0xAB; 16]));
        assert_eq!(m.freed_label, Some([0xAB; 16]));
        assert_eq!(m.handle_reads, 1);
        assert_eq!(m.handle_read_addr, Some(BLIP + K_HANDLE_OFFSET));
        assert_eq!(
            b.set(&mut m, 42, "caf\u{e9} \u{1F600}".as_bytes()),
            Ok(())
        );
        assert_eq!(m.make_text.as_deref(), Some("caf\u{e9} \u{1F600}"));
    }

    #[test]
    fn set_blip_missing_paths_unlock_without_writing() {
        let (mut m, mut b) = ready();
        m.lookup_blip = 0;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("blip_missing"));
        assert_eq!(b.base(), IMAGE);
        let base = IMAGE;
        assert_eq!(
            m.order,
            vec![
                format!("lock {:X} {:X}", base + u64::from(K_LOCK), base + u64::from(K_GUARD)),
                format!("lookup {:X} 42", base + u64::from(K_LOOKUP)),
                format!("unlock {:X} {:X}", base + u64::from(K_UNLOCK), base + u64::from(K_GUARD)),
            ]
        );
        assert_eq!(m.handle_reads, 0);
        assert_eq!(m.make_text, None);
        assert_eq!(m.applied_label, None);
        assert_eq!(m.freed_label, None);

        let (mut m, mut b) = ready();
        m.handle_at_blip = Some(41);
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("blip_missing"));
        assert_eq!(b.base(), IMAGE);
        assert_eq!(m.handle_reads, 1);
        assert_eq!(m.make_text, None);
        assert_eq!(m.applied_label, None);
        assert_eq!(m.freed_label, None);
        assert_eq!(m.order.len(), 4);
        assert!(m.order[2].starts_with("read "));
        assert!(m.order[3].starts_with("unlock "));

        let (mut m, mut b) = ready();
        m.handle_at_blip = None;
        m.put(BLIP + K_HANDLE_OFFSET, &(-3i32).to_le_bytes());
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("blip_missing"));
        assert_eq!(m.order.len(), 4);
        assert_eq!(m.make_text, None);
        assert_eq!(b.base(), IMAGE);
    }

    #[test]
    fn set_faults_clear_base_and_unwind_unlock_and_free() {
        let base = IMAGE;
        let guard = base + u64::from(K_GUARD);
        let lock = format!("lock {:X} {:X}", base + u64::from(K_LOCK), guard);
        let unlock = format!("unlock {:X} {:X}", base + u64::from(K_UNLOCK), guard);
        let lookup = format!("lookup {:X} 42", base + u64::from(K_LOOKUP));
        let make = format!("make {:X} Garage true", base + u64::from(K_MAKE));
        let apply = format!("apply {:X} {:X}", base + u64::from(K_APPLY), BLIP);
        let free = format!("free {:X}", base + u64::from(K_FREE));

        let (mut m, mut b) = ready();
        m.lock_fail = true;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order, vec![lock.clone()]);
        assert_eq!(b.base(), 0);
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("unsupported"));

        let (mut m, mut b) = ready();
        m.lookup_fault = true;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order, vec![lock.clone(), lookup.clone(), unlock.clone()]);
        assert_eq!(b.base(), 0);
        assert_eq!(m.make_text, None);

        let (mut m, mut b) = ready();
        m.block_read(BLIP + K_HANDLE_OFFSET, 4);
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order.len(), 4);
        assert_eq!(m.order[0], lock);
        assert_eq!(m.order[1], lookup);
        assert!(m.order[2].starts_with("read "));
        assert_eq!(m.order[3], unlock);
        assert_eq!(m.make_text, None);
        assert_eq!(b.base(), 0);

        let (mut m, mut b) = ready();
        m.make_fail = true;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order.len(), 5);
        assert_eq!(m.order[0], lock);
        assert_eq!(m.order[1], lookup);
        assert!(m.order[2].starts_with("read "));
        assert_eq!(m.order[3], make);
        assert_eq!(m.order[4], unlock);
        assert_eq!(m.applied_label, None);
        assert_eq!(m.freed_label, None);
        assert_eq!(b.base(), 0);

        let (mut m, mut b) = ready();
        m.apply_fail = true;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order.len(), 7);
        assert_eq!(m.order[3], make);
        assert_eq!(m.order[4], apply);
        assert_eq!(m.order[5], free);
        assert_eq!(m.order[6], unlock);
        assert_eq!(m.applied_label, Some([0xAB; 16]));
        assert_eq!(m.freed_label, Some([0xAB; 16]));
        assert_eq!(b.base(), 0);

        let (mut m, mut b) = ready();
        m.free_fail = true;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order.len(), 7);
        assert_eq!(m.order[4], apply);
        assert_eq!(m.order[5], free);
        assert_eq!(m.order[6], unlock);
        assert_eq!(m.applied_label, Some([0xAB; 16]));
        assert_eq!(m.freed_label, Some([0xAB; 16]));
        assert_eq!(b.base(), 0);

        let (mut m, mut b) = ready();
        m.unlock_fail = true;
        assert_eq!(b.set(&mut m, 42, b"Garage"), Err("game_fault"));
        assert_eq!(m.order.len(), 7);
        assert_eq!(m.order[4], apply);
        assert_eq!(m.order[5], free);
        assert_eq!(m.order[6], unlock);
        assert_eq!(b.base(), 0);
    }
}
