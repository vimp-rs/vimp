pub const K_CLIENT_NAME: &str = "vimp.asi";
pub const K_ORDINAL_FLAG64: u64 = 0x8000_0000_0000_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportDescriptor {
    pub original_first_thunk: u32,
    pub first_thunk: u32,
}

pub trait Host {
    fn module_from_address(&mut self, at: u64) -> Option<u64>;
    fn module_file_name(&mut self, module: u64) -> Option<String>;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn read_c_string(&mut self, addr: u64) -> Option<Vec<u8>>;
}

pub fn is_client_name(path: &str) -> bool {
    let name = match path.rfind('\\') {
        Some(index) => &path[index + 1..],
        None => path,
    };
    name.eq_ignore_ascii_case(K_CLIENT_NAME)
}

pub fn is_client<H: Host + ?Sized>(host: &mut H, module: u64) -> bool {
    match host.module_file_name(module) {
        Some(path) => is_client_name(&path),
        None => false,
    }
}

pub fn in_older_client<H: Host + ?Sized>(host: &mut H, at: u64, self_module: u64) -> bool {
    if at == 0 {
        return false;
    }
    let Some(module) = host.module_from_address(at) else {
        return false;
    };
    if module == self_module {
        return false;
    }
    is_client(host, module)
}

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let mut raw = [0u8; 8];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(u64::from_le_bytes(raw))
}

pub fn import_name<H: Host + ?Sized>(
    host: &mut H,
    base: u64,
    descriptor: &ImportDescriptor,
    entry: u64,
) -> Result<Option<Vec<u8>>, ()> {
    if descriptor.original_first_thunk == 0 {
        return Ok(None);
    }
    let first = base.wrapping_add(u64::from(descriptor.first_thunk));
    let name_entry = base
        .wrapping_add(u64::from(descriptor.original_first_thunk))
        .wrapping_add(entry.wrapping_sub(first));
    let raw = read_u64(host, name_entry).ok_or(())?;
    if raw == 0 || (raw & K_ORDINAL_FLAG64) != 0 {
        return Ok(None);
    }
    let name_ptr = base.wrapping_add(raw).wrapping_add(2);
    let name = host.read_c_string(name_ptr).ok_or(())?;
    Ok(Some(name))
}

pub fn takes<H: Host + ?Sized>(
    host: &mut H,
    base: u64,
    descriptor: &ImportDescriptor,
    entry: u64,
    real: u64,
    fn_name: &str,
    self_module: u64,
) -> Result<bool, ()> {
    let function = read_u64(host, entry).ok_or(())?;
    if function == real {
        return Ok(true);
    }
    let Some(name) = import_name(host, base, descriptor, entry)? else {
        return Ok(false);
    };
    let fn_bytes = fn_name.as_bytes();
    let wanted = match fn_bytes.iter().position(|&b| b == 0) {
        Some(end) => &fn_bytes[..end],
        None => fn_bytes,
    };
    if name != wanted {
        return Ok(false);
    }
    let current = read_u64(host, entry).ok_or(())?;
    Ok(in_older_client(host, current, self_module))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x1_4000_0000;
    const ORIG_RVA: u32 = 0x11000;
    const FIRST_RVA: u32 = 0x12000;
    const DESC: ImportDescriptor = ImportDescriptor {
        original_first_thunk: ORIG_RVA,
        first_thunk: FIRST_RVA,
    };
    const NAME_RVA: u64 = 0x13000;
    const HINT_ADDR: u64 = BASE + NAME_RVA;
    const NAME_PTR: u64 = HINT_ADDR + 2;
    const ENTRY: u64 = BASE + FIRST_RVA as u64 + 16;
    const NAME_ENTRY: u64 = BASE + ORIG_RVA as u64 + 16;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        cstr_reads: Vec<u64>,
        read_counts: BTreeMap<u64, usize>,
        fail_read_nth: Option<(u64, usize)>,
        fail_cstr: BTreeSet<u64>,
        module_from: BTreeMap<u64, Option<u64>>,
        file_names: BTreeMap<u64, Option<String>>,
        module_from_calls: Vec<u64>,
        file_calls: Vec<u64>,
        events: Vec<&'static str>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                reads: Vec::new(),
                cstr_reads: Vec::new(),
                read_counts: BTreeMap::new(),
                fail_read_nth: None,
                fail_cstr: BTreeSet::new(),
                module_from: BTreeMap::new(),
                file_names: BTreeMap::new(),
                module_from_calls: Vec::new(),
                file_calls: Vec::new(),
                events: Vec::new(),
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

        fn put_name(&mut self, rva: u64, name: &[u8]) {
            self.put(BASE + rva, &0x1234u16.to_le_bytes());
            self.put(BASE + rva + 2, name);
            self.put(BASE + rva + 2 + name.len() as u64, &[0]);
        }

        fn import_fixture() -> Self {
            let mut host = Mock::new();
            host.put_u64(ENTRY, 0x5555_0000);
            host.put_u64(NAME_ENTRY, NAME_RVA);
            host.put_name(NAME_RVA, b"CreateFileW");
            host
        }
    }

    impl Host for Mock {
        fn module_from_address(&mut self, at: u64) -> Option<u64> {
            self.events.push("from");
            self.module_from_calls.push(at);
            self.module_from.get(&at).copied().flatten()
        }

        fn module_file_name(&mut self, module: u64) -> Option<String> {
            self.events.push("file");
            self.file_calls.push(module);
            self.file_names.get(&module).cloned().flatten()
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.events.push("read");
            self.reads.push((addr, out.len()));
            let count = self.read_counts.entry(addr).or_insert(0);
            *count += 1;
            if self.fail_read_nth == Some((addr, *count)) {
                return false;
            }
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

        fn read_c_string(&mut self, addr: u64) -> Option<Vec<u8>> {
            self.events.push("cstr");
            self.cstr_reads.push(addr);
            if self.fail_cstr.contains(&addr) {
                return None;
            }
            let mut bytes = Vec::new();
            for offset in 0..1024u64 {
                let b = *self.mem.get(&addr.wrapping_add(offset))?;
                if b == 0 {
                    return Some(bytes);
                }
                bytes.push(b);
            }
            None
        }
    }

    #[test]
    fn is_client_name_matches_backslash_basename_case_insensitively() {
        assert!(is_client_name("vimp.asi"));
        assert!(is_client_name("VIMP.ASI"));
        assert!(is_client_name("C:\\Games\\vimp.asi"));
        assert!(is_client_name("C:\\Games\\VimP.AsI"));
        assert!(is_client_name("\\\\server\\share\\vimp.asi"));
        assert!(is_client_name("\\vimp.asi"));
        assert!(is_client_name("C:\\g\u{00e4}m\u{00eb}s\\vimp.asi"));

        assert!(!is_client_name(""));
        assert!(!is_client_name("vimp.as"));
        assert!(!is_client_name("xvimp.asi"));
        assert!(!is_client_name("vimp.asix"));
        assert!(!is_client_name("C:\\Games\\vimp.asi\\"));
        assert!(!is_client_name("C:\\Games\\vimp.asi.bak"));
        assert!(!is_client_name("/games/vimp.asi"));
        assert!(!is_client_name("C:/games/vimp.asi"));
        assert!(!is_client_name("vimp.asi "));
        assert!(!is_client_name("C:\\v\u{00ef}mp.asi"));
    }

    #[test]
    fn is_client_reads_module_file_name_and_requires_client_basename() {
        let mut host = Mock::new();
        host.file_names
            .insert(123, Some("C:\\Mods\\vimp.asi".to_string()));
        host.file_names
            .insert(124, Some("C:\\Mods\\other.asi".to_string()));
        host.file_names.insert(125, None);
        assert!(is_client(&mut host, 123));
        assert!(!is_client(&mut host, 124));
        assert!(!is_client(&mut host, 125));
        assert_eq!(host.file_calls, vec![123, 124, 125]);
        assert_eq!(
            host.events,
            vec!["file", "file", "file"]
        );
    }

    #[test]
    fn in_older_client_short_circuits_before_module_lookup() {
        let mut host = Mock::new();
        assert!(!in_older_client(&mut host, 0, 0x1000));
        assert!(host.events.is_empty());

        host.module_from.insert(0x5000, Some(0x1000));
        assert!(!in_older_client(&mut host, 0x5000, 0x1000));
        assert_eq!(host.module_from_calls, vec![0x5000]);
        assert!(host.file_calls.is_empty());

        assert!(!in_older_client(&mut host, 0x5001, 0x1000));
        assert_eq!(host.module_from_calls, vec![0x5000, 0x5001]);

        host.module_from.insert(0x5002, Some(0x2000));
        host.file_names
            .insert(0x2000, Some("C:\\old\\vimp.asi".to_string()));
        assert!(in_older_client(&mut host, 0x5002, 0x1000));
        assert_eq!(host.file_calls, vec![0x2000]);

        host.module_from.insert(0x5003, Some(0x2001));
        host.file_names.insert(0x2001, None);
        assert!(!in_older_client(&mut host, 0x5003, 0x1000));

        host.module_from.insert(0x5004, Some(0x2002));
        host.file_names
            .insert(0x2002, Some("C:\\old\\vimp.asi.bak".to_string()));
        assert!(!in_older_client(&mut host, 0x5004, 0x1000));
        assert_eq!(host.file_calls, vec![0x2000, 0x2001, 0x2002]);
    }

    #[test]
    fn import_name_reads_thunk_name_and_skips_null_or_ordinal() {
        let mut host = Mock::new();
        let empty = ImportDescriptor {
            original_first_thunk: 0,
            first_thunk: FIRST_RVA,
        };
        assert_eq!(import_name(&mut host, BASE, &empty, ENTRY), Ok(None));
        assert!(host.events.is_empty());

        let mut host = Mock::import_fixture();
        assert_eq!(
            import_name(&mut host, BASE, &DESC, ENTRY),
            Ok(Some(b"CreateFileW".to_vec()))
        );
        assert_eq!(host.reads, vec![(NAME_ENTRY, 8)]);
        assert_eq!(host.cstr_reads, vec![NAME_PTR]);
        assert_eq!(host.events, vec!["read", "cstr"]);

        let mut host = Mock::import_fixture();
        host.put_u64(NAME_ENTRY, 0);
        assert_eq!(import_name(&mut host, BASE, &DESC, ENTRY), Ok(None));
        assert_eq!(host.reads, vec![(NAME_ENTRY, 8)]);
        assert!(host.cstr_reads.is_empty());

        let mut host = Mock::import_fixture();
        host.put_u64(NAME_ENTRY, K_ORDINAL_FLAG64 | 5);
        assert_eq!(import_name(&mut host, BASE, &DESC, ENTRY), Ok(None));
        assert_eq!(host.reads, vec![(NAME_ENTRY, 8)]);
        assert!(host.cstr_reads.is_empty());

        let mut host = Mock::import_fixture();
        let first_entry = BASE + FIRST_RVA as u64;
        let first_name_entry = BASE + ORIG_RVA as u64;
        host.put_u64(first_name_entry, NAME_RVA);
        assert_eq!(
            import_name(&mut host, BASE, &DESC, first_entry),
            Ok(Some(b"CreateFileW".to_vec()))
        );
        assert_eq!(host.reads, vec![(first_name_entry, 8)]);
        assert_eq!(host.cstr_reads, vec![NAME_PTR]);

        let mut host = Mock::import_fixture();
        host.put_name(NAME_RVA, b"");
        assert_eq!(import_name(&mut host, BASE, &DESC, ENTRY), Ok(Some(Vec::new())));

        let mut host = Mock::import_fixture();
        host.put_u64(NAME_ENTRY, 5);
        host.put_name(5, b"Ordinary");
        assert_eq!(
            import_name(&mut host, BASE, &DESC, ENTRY),
            Ok(Some(b"Ordinary".to_vec()))
        );
        assert_eq!(host.cstr_reads, vec![BASE + 7]);
    }

    #[test]
    fn import_name_propagates_faults() {
        let mut host = Mock::new();
        assert_eq!(import_name(&mut host, BASE, &DESC, ENTRY), Err(()));

        let mut host = Mock::import_fixture();
        host.fail_cstr.insert(NAME_PTR);
        assert_eq!(import_name(&mut host, BASE, &DESC, ENTRY), Err(()));
        assert_eq!(host.reads, vec![(NAME_ENTRY, 8)]);
        assert_eq!(host.cstr_reads, vec![NAME_PTR]);

        let mut host = Mock::import_fixture();
        host.put_u64(NAME_ENTRY, NAME_RVA);
        host.mem.remove(&(NAME_PTR + 3));
        assert_eq!(import_name(&mut host, BASE, &DESC, ENTRY), Err(()));
    }

    #[test]
    fn takes_returns_true_when_entry_holds_real_function() {
        let mut host = Mock::new();
        host.put_u64(ENTRY, 0x1234_5678);
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234_5678, "CreateFileW", 0x9000),
            Ok(true)
        );
        assert_eq!(host.reads, vec![(ENTRY, 8)]);
        assert!(host.cstr_reads.is_empty());
        assert!(host.module_from_calls.is_empty());
        assert!(host.file_calls.is_empty());
    }

    #[test]
    fn takes_checks_imported_name_and_older_client_only_after_match() {
        let self_module = 0x9000;
        let older = 0x7000;
        let mut host = Mock::import_fixture();
        host.module_from.insert(0x5555_0000, Some(older));
        host.file_names
            .insert(older, Some("C:\\mods\\VIMP.ASI".to_string()));
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", self_module),
            Ok(true)
        );
        assert_eq!(
            host.events,
            vec!["read", "read", "cstr", "read", "from", "file"]
        );
        assert_eq!(host.reads, vec![(ENTRY, 8), (NAME_ENTRY, 8), (ENTRY, 8)]);
        assert_eq!(host.cstr_reads, vec![NAME_PTR]);
        assert_eq!(host.module_from_calls, vec![0x5555_0000]);
        assert_eq!(host.file_calls, vec![older]);

        let mut host = Mock::import_fixture();
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "OtherFunction", self_module),
            Ok(false)
        );
        assert_eq!(host.reads, vec![(ENTRY, 8), (NAME_ENTRY, 8)]);
        assert_eq!(host.cstr_reads, vec![NAME_PTR]);
        assert!(host.module_from_calls.is_empty());
        assert!(host.file_calls.is_empty());

        let mut host = Mock::import_fixture();
        host.put_u64(NAME_ENTRY, K_ORDINAL_FLAG64 | 7);
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", self_module),
            Ok(false)
        );
        assert_eq!(host.reads, vec![(ENTRY, 8), (NAME_ENTRY, 8)]);
        assert!(host.cstr_reads.is_empty());
        assert!(host.module_from_calls.is_empty());

        let mut host = Mock::import_fixture();
        host.put_u64(ENTRY, 0);
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", self_module),
            Ok(false)
        );
        assert_eq!(host.reads, vec![(ENTRY, 8), (NAME_ENTRY, 8), (ENTRY, 8)]);
        assert!(host.module_from_calls.is_empty());

        let mut host = Mock::import_fixture();
        host.module_from.insert(0x5555_0000, Some(self_module));
        host.file_names
            .insert(self_module, Some("C:\\mods\\vimp.asi".to_string()));
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", self_module),
            Ok(false)
        );
        assert_eq!(host.module_from_calls, vec![0x5555_0000]);
        assert!(host.file_calls.is_empty());

        let mut host = Mock::import_fixture();
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", self_module),
            Ok(false)
        );
        assert_eq!(host.module_from_calls, vec![0x5555_0000]);
        assert!(host.file_calls.is_empty());
    }

    #[test]
    fn takes_propagates_memory_faults_before_and_after_name_match() {
        let mut host = Mock::import_fixture();
        host.fail_read_nth = Some((ENTRY, 1));
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", 0x9000),
            Err(())
        );
        assert_eq!(host.reads, vec![(ENTRY, 8)]);

        let mut host = Mock::import_fixture();
        host.mem.remove(&(NAME_ENTRY + 6));
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", 0x9000),
            Err(())
        );
        assert_eq!(host.reads, vec![(ENTRY, 8), (NAME_ENTRY, 8)]);
        assert!(host.cstr_reads.is_empty());

        let mut host = Mock::import_fixture();
        host.fail_cstr.insert(NAME_PTR);
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", 0x9000),
            Err(())
        );

        let mut host = Mock::import_fixture();
        host.fail_read_nth = Some((ENTRY, 2));
        assert_eq!(
            takes(&mut host, BASE, &DESC, ENTRY, 0x1234, "CreateFileW", 0x9000),
            Err(())
        );
        assert_eq!(host.reads, vec![(ENTRY, 8), (NAME_ENTRY, 8), (ENTRY, 8)]);
        assert_eq!(host.cstr_reads, vec![NAME_PTR]);
        assert!(host.module_from_calls.is_empty());
    }
}
