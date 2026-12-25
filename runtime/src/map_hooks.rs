pub const K_BUILD: u32 = 1_794_606_036;
pub const K_IMAGE_SIZE: u64 = 0x0B06_D000;
pub const K_STUB_HEAD: u64 = 16;

pub const K_REGISTER_SOURCE: u64 = 0x044C_CEE0;
pub const K_UNREGISTER_SOURCE: u64 = 0x044C_E460;
pub const K_REGISTER_TYPE: u64 = 0x044C_D140;
pub const K_FILTER_NODE: u64 = 0x022A_D500;
pub const K_COLOUR: u64 = 0x0059_1A70;
pub const K_TEXT: u64 = 0x0375_80D0;

pub const K_PREFIX_SOURCE: [u8; 12] = [
    0x56, 0x48, 0x83, 0xEC, 0x30, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE,
];
pub const K_PREFIX_FILTER: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28];
pub const K_PREFIX_COLOUR: [u8; 12] = [
    0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xD6, 0x48, 0x89, 0xCF,
];
pub const K_PREFIX_TEXT: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchOutcome {
    pub committed: bool,
    pub error: Option<String>,
}

pub trait Host {
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn exec_block(&mut self, near: u64) -> Option<u64>;
    fn write_abs_jmp64(&mut self, at: u64, target: u64);
    fn write_bytes(&mut self, at: u64, bytes: &[u8]);
    fn make_executable(&mut self, stub: u64) -> bool;
    fn retain_block(&mut self, stub: u64);
    fn patch_code(
        &mut self,
        site: u64,
        expected: &[u8],
        offset: usize,
        replacement: &[u8],
        original: &mut u64,
        callee: u64,
    ) -> PatchOutcome;
}

pub fn valid_image(image: u64, build: u32) -> bool {
    image != 0 && build == K_BUILD && image <= u64::MAX - K_IMAGE_SIZE
}

fn at(rva: u64, error: Option<String>) -> Option<String> {
    error.map(|e| format!("map hook at 0x{:X}: {}", rva as u32, e))
}

pub fn prefix(rva: u64) -> &'static [u8] {
    match rva {
        K_REGISTER_SOURCE | K_UNREGISTER_SOURCE | K_REGISTER_TYPE => &K_PREFIX_SOURCE,
        K_FILTER_NODE => &K_PREFIX_FILTER,
        K_COLOUR => &K_PREFIX_COLOUR,
        K_TEXT => &K_PREFIX_TEXT,
        _ => &[],
    }
}

fn rel32(next: u64, target: u64) -> Option<i32> {
    let delta = i128::from(target) - i128::from(next);
    if delta < i128::from(i32::MIN) || delta > i128::from(i32::MAX) {
        None
    } else {
        Some(delta as i32)
    }
}

fn matches<H: Host + ?Sized>(host: &mut H, site: u64, expected: &[u8]) -> bool {
    let mut have = vec![0u8; expected.len()];
    host.read_bytes(site, &mut have) && have == expected
}

fn install<H: Host + ?Sized>(
    host: &mut H,
    address: u64,
    expected: &[u8],
    handler: u64,
    original: &mut u64,
    callee: u64,
) -> Option<String> {
    if handler == 0 || *original != 0 {
        return Some("invalid or already installed map hook".to_string());
    }
    if !matches(host, address, expected) {
        return Some("unexpected map instruction".to_string());
    }
    let Some(stub) = host.exec_block(address) else {
        return Some("no room near map code".to_string());
    };
    host.write_abs_jmp64(stub, handler);
    let mut callee = callee;
    if callee == 0 {
        let resume = stub.wrapping_add(K_STUB_HEAD);
        host.write_bytes(resume, expected);
        host.write_abs_jmp64(
            resume.wrapping_add(expected.len() as u64),
            address.wrapping_add(expected.len() as u64),
        );
        callee = resume;
    }
    if !host.make_executable(stub) {
        return Some("map stub unavailable".to_string());
    }
    let mut jump = [0u8; 5];
    jump[0] = 0xE9;
    let Some(delta) = rel32(address.wrapping_add(5), stub) else {
        return Some("map stub out of range".to_string());
    };
    jump[1..].copy_from_slice(&delta.to_le_bytes());
    let offset = if expected.first() == Some(&0xE8) { 1 } else { 0 };
    let outcome = host.patch_code(address, expected, offset, &jump[offset..], original, callee);
    if outcome.committed {
        host.retain_block(stub);
    }
    outcome.error
}

pub fn redirect<H: Host + ?Sized>(
    host: &mut H,
    image: u64,
    build: u32,
    call_rva: u64,
    target_rva: u64,
    handler: u64,
    original: &mut u64,
) -> Option<String> {
    if !valid_image(image, build) {
        return Some("unsupported game build".to_string());
    }
    if call_rva == 0
        || call_rva > K_IMAGE_SIZE - 5
        || target_rva == 0
        || target_rva >= K_IMAGE_SIZE
    {
        return Some("invalid map call".to_string());
    }
    let Some(delta) = rel32(
        image.wrapping_add(call_rva).wrapping_add(5),
        image.wrapping_add(target_rva),
    ) else {
        return Some("invalid map call".to_string());
    };
    let mut call = [0u8; 5];
    call[0] = 0xE8;
    call[1..].copy_from_slice(&delta.to_le_bytes());
    let error = install(
        host,
        image.wrapping_add(call_rva),
        &call,
        handler,
        original,
        image.wrapping_add(target_rva),
    );
    at(call_rva, error)
}

pub fn detour<H: Host + ?Sized>(
    host: &mut H,
    image: u64,
    build: u32,
    rva: u64,
    verified_prefix: &[u8],
    handler: u64,
    original: &mut u64,
) -> Option<String> {
    if !valid_image(image, build) {
        return Some("unsupported game build".to_string());
    }
    let bytes = prefix(rva);
    if bytes.is_empty() || bytes != verified_prefix {
        return Some("unsupported map function".to_string());
    }
    let error = install(
        host,
        image.wrapping_add(rva),
        bytes,
        handler,
        original,
        0,
    );
    at(rva, error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const IMAGE: u64 = 0x1_4000_0000;
    const STUB: u64 = 0x1_8000_0000;
    const HANDLER: u64 = 0x9000;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        calls: Vec<String>,
        stub: Option<u64>,
        make_exec_ok: bool,
        patch_committed: bool,
        patch_error: Option<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                calls: Vec::new(),
                stub: Some(STUB),
                make_exec_ok: true,
                patch_committed: true,
                patch_error: None,
            }
        }

        fn put_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn block_read(&mut self, addr: u64, len: u64) {
            self.bad_reads.push((addr, addr.saturating_add(len)));
        }

        fn blocked(&self, addr: u64, len: u64) -> bool {
            let end = addr.saturating_add(len);
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }
    }

    fn hx(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02X}", b)).collect()
    }

    impl Host for Mock {
        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            if self.blocked(addr, out.len() as u64) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self.mem.get(&addr.wrapping_add(i as u64)).copied().unwrap_or(0);
            }
            true
        }

        fn exec_block(&mut self, near: u64) -> Option<u64> {
            self.calls.push(format!("exec {:X}", near));
            self.stub
        }

        fn write_abs_jmp64(&mut self, at: u64, target: u64) {
            self.calls.push(format!("abs {:X} <- {:X}", at, target));
        }

        fn write_bytes(&mut self, at: u64, bytes: &[u8]) {
            self.calls.push(format!("write {:X} = {}", at, hx(bytes)));
        }

        fn make_executable(&mut self, stub: u64) -> bool {
            self.calls.push(format!("ro {:X}", stub));
            self.make_exec_ok
        }

        fn retain_block(&mut self, stub: u64) {
            self.calls.push(format!("keep {:X}", stub));
        }

        fn patch_code(
            &mut self,
            site: u64,
            expected: &[u8],
            offset: usize,
            replacement: &[u8],
            original: &mut u64,
            callee: u64,
        ) -> PatchOutcome {
            self.calls.push(format!(
                "patch {:X} exp={} off={} rep={} callee={:X} orig={:X}",
                site,
                hx(expected),
                offset,
                hx(replacement),
                callee,
                *original
            ));
            if self.patch_committed {
                *original = callee;
            }
            PatchOutcome {
                committed: self.patch_committed,
                error: self.patch_error.clone(),
            }
        }
    }

    fn call_bytes(site: u64, target: u64) -> [u8; 5] {
        let delta = (i128::from(target) - i128::from(site + 5)) as i32;
        let mut out = [0u8; 5];
        out[0] = 0xE8;
        out[1..].copy_from_slice(&delta.to_le_bytes());
        out
    }

    fn jump_bytes(site: u64, stub: u64) -> [u8; 5] {
        let delta = (i128::from(stub) - i128::from(site + 5)) as i32;
        let mut out = [0u8; 5];
        out[0] = 0xE9;
        out[1..].copy_from_slice(&delta.to_le_bytes());
        out
    }

    #[test]
    fn constants_prefixes_and_helpers_match_cpp() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_IMAGE_SIZE, 0x0B06_D000);
        assert_eq!(K_STUB_HEAD, 16);
        assert_eq!(K_REGISTER_SOURCE, 0x44C_CEE0);
        assert_eq!(K_UNREGISTER_SOURCE, 0x44C_E460);
        assert_eq!(K_REGISTER_TYPE, 0x44C_D140);
        assert_eq!(K_FILTER_NODE, 0x22A_D500);
        assert_eq!(K_COLOUR, 0x591_A70);
        assert_eq!(K_TEXT, 0x375_80D0);
        assert_eq!(
            K_PREFIX_SOURCE,
            [0x56, 0x48, 0x83, 0xEC, 0x30, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE]
        );
        assert_eq!(K_PREFIX_FILTER, [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28]);
        assert_eq!(
            K_PREFIX_COLOUR,
            [0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xD6, 0x48, 0x89, 0xCF]
        );
        assert_eq!(
            K_PREFIX_TEXT,
            [
                0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
                0xEC, 0x78
            ]
        );
        assert_eq!(prefix(K_REGISTER_SOURCE), &K_PREFIX_SOURCE[..]);
        assert_eq!(prefix(K_UNREGISTER_SOURCE), &K_PREFIX_SOURCE[..]);
        assert_eq!(prefix(K_REGISTER_TYPE), &K_PREFIX_SOURCE[..]);
        assert_eq!(prefix(K_FILTER_NODE), &K_PREFIX_FILTER[..]);
        assert_eq!(prefix(K_COLOUR), &K_PREFIX_COLOUR[..]);
        assert_eq!(prefix(K_TEXT), &K_PREFIX_TEXT[..]);
        assert!(prefix(0).is_empty());
        assert!(prefix(K_REGISTER_SOURCE + 1).is_empty());
        assert!(prefix(u64::MAX).is_empty());

        assert!(!valid_image(0, K_BUILD));
        assert!(!valid_image(IMAGE, K_BUILD + 1));
        assert!(!valid_image(u64::MAX - K_IMAGE_SIZE + 1, K_BUILD));
        assert!(valid_image(IMAGE, K_BUILD));
        assert!(valid_image(u64::MAX - K_IMAGE_SIZE, K_BUILD));

        assert_eq!(rel32(100, 100), Some(0));
        assert_eq!(rel32(0, 2_147_483_647), Some(i32::MAX));
        assert_eq!(rel32(0, 2_147_483_648), None);
        let next = 0x3_0000_0000u64;
        assert_eq!(rel32(next, next + 2_147_483_647), Some(i32::MAX));
        assert_eq!(rel32(next, next + 2_147_483_648), None);
        assert_eq!(rel32(next, next - 2_147_483_648), Some(i32::MIN));
        assert_eq!(rel32(next, next - 2_147_483_649), None);

        assert_eq!(at(0x1000, None), None);
        assert_eq!(
            at(0x1_0000_0042, Some("x".to_string())),
            Some("map hook at 0x42: x".to_string())
        );
        assert_eq!(
            at(0x591A70, Some("bad".to_string())),
            Some("map hook at 0x591A70: bad".to_string())
        );
    }

    #[test]
    fn redirect_checks_image_and_call_bounds_before_touching_memory() {
        let mut m = Mock::new();
        let mut orig = 0u64;
        let mut bad_build = |m: &mut Mock, image: u64, build: u32| {
            redirect(m, image, build, 0x1000, 0x2000, HANDLER, &mut orig)
        };
        assert_eq!(bad_build(&mut m, 0, K_BUILD), Some("unsupported game build".to_string()));
        assert_eq!(bad_build(&mut m, IMAGE, K_BUILD + 1), Some("unsupported game build".to_string()));
        assert_eq!(
            bad_build(&mut m, u64::MAX - K_IMAGE_SIZE + 1, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            redirect(&mut m, u64::MAX - K_IMAGE_SIZE, K_BUILD, 0, 0x2000, HANDLER, &mut orig),
            Some("invalid map call".to_string())
        );
        for (call_rva, target_rva) in [
            (0u64, 0x2000u64),
            (K_IMAGE_SIZE - 4, 0x2000),
            (0x1000, 0),
            (0x1000, K_IMAGE_SIZE),
            (0x1000, K_IMAGE_SIZE + 5),
        ] {
            assert_eq!(
                redirect(&mut m, IMAGE, K_BUILD, call_rva, target_rva, HANDLER, &mut orig),
                Some("invalid map call".to_string()),
                "{call_rva:X} {target_rva:X}"
            );
        }
        assert!(m.calls.is_empty());
        assert_eq!(orig, 0);

        let mut ok_bounds = redirect(
            &mut m,
            IMAGE,
            K_BUILD,
            K_IMAGE_SIZE - 5,
            0x2000,
            HANDLER,
            &mut orig,
        );
        assert_eq!(
            ok_bounds,
            Some(format!(
                "map hook at 0x{:X}: unexpected map instruction",
                K_IMAGE_SIZE - 5
            ))
        );
        ok_bounds = redirect(
            &mut m,
            IMAGE,
            K_BUILD,
            0x1000,
            K_IMAGE_SIZE - 1,
            HANDLER,
            &mut orig,
        );
        assert_eq!(
            ok_bounds,
            Some("map hook at 0x1000: unexpected map instruction".to_string())
        );
        assert!(m.calls.is_empty());
        assert_eq!(orig, 0);
    }

    #[test]
    fn detour_checks_image_rva_and_verified_prefix_before_memory() {
        let mut m = Mock::new();
        let mut orig = 0u64;
        assert_eq!(
            detour(&mut m, 0, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD + 1, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            detour(
                &mut m,
                u64::MAX - K_IMAGE_SIZE + 1,
                K_BUILD,
                K_COLOUR,
                &K_PREFIX_COLOUR,
                HANDLER,
                &mut orig
            ),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, 0x1234, &[], HANDLER, &mut orig),
            Some("unsupported map function".to_string())
        );
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, 0x1234, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("unsupported map function".to_string())
        );
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_SOURCE, HANDLER, &mut orig),
            Some("unsupported map function".to_string())
        );
        assert_eq!(
            detour(
                &mut m,
                IMAGE,
                K_BUILD,
                K_COLOUR,
                &K_PREFIX_COLOUR[..11],
                HANDLER,
                &mut orig
            ),
            Some("unsupported map function".to_string())
        );
        let mut extra = K_PREFIX_COLOUR.to_vec();
        extra.push(0);
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &extra, HANDLER, &mut orig),
            Some("unsupported map function".to_string())
        );
        let mut flipped = K_PREFIX_COLOUR;
        flipped[11] ^= 1;
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &flipped, HANDLER, &mut orig),
            Some("unsupported map function".to_string())
        );
        for (rva, pref) in [
            (K_REGISTER_SOURCE, &K_PREFIX_SOURCE[..]),
            (K_UNREGISTER_SOURCE, &K_PREFIX_SOURCE[..]),
            (K_REGISTER_TYPE, &K_PREFIX_SOURCE[..]),
            (K_FILTER_NODE, &K_PREFIX_FILTER[..]),
            (K_COLOUR, &K_PREFIX_COLOUR[..]),
            (K_TEXT, &K_PREFIX_TEXT[..]),
        ] {
            let mut wrong = pref.to_vec();
            let last = wrong.len() - 1;
            wrong[last] ^= 0x80;
            assert_eq!(
                detour(&mut m, IMAGE, K_BUILD, rva, &wrong, HANDLER, &mut orig),
                Some("unsupported map function".to_string()),
                "{rva:X}"
            );
        }
        assert!(m.calls.is_empty());
        assert_eq!(orig, 0);
    }

    #[test]
    fn redirect_installs_call_stub_and_publishes_original() {
        let mut m = Mock::new();
        let site = IMAGE + 0x1000;
        let target = IMAGE + 0x2000;
        let call = call_bytes(site, target);
        m.put_bytes(site, &call);
        let mut orig = 0u64;
        assert_eq!(
            redirect(&mut m, IMAGE, K_BUILD, 0x1000, 0x2000, HANDLER, &mut orig),
            None
        );
        assert_eq!(orig, target);
        let jump = jump_bytes(site, STUB);
        assert_eq!(
            m.calls,
            vec![
                format!("exec {:X}", site),
                format!("abs {:X} <- {:X}", STUB, HANDLER),
                format!("ro {:X}", STUB),
                format!(
                    "patch {:X} exp={} off=1 rep={} callee={:X} orig=0",
                    site,
                    hx(&call),
                    hx(&jump[1..]),
                    target
                ),
                format!("keep {:X}", STUB),
            ]
        );
        assert_eq!(jump[0], 0xE9);
        let again = redirect(&mut m, IMAGE, K_BUILD, 0x1000, 0x2000, HANDLER, &mut orig);
        assert_eq!(
            again,
            Some("map hook at 0x1000: invalid or already installed map hook".to_string())
        );
        assert_eq!(m.calls.len(), 5);
        assert_eq!(orig, target);

        let mut m = Mock::new();
        let mut orig = 0u64;
        assert_eq!(
            redirect(&mut m, IMAGE, K_BUILD, 0x1234, 0x2000, 0, &mut orig),
            Some("map hook at 0x1234: invalid or already installed map hook".to_string())
        );
        assert!(m.calls.is_empty());
        assert_eq!(orig, 0);
    }

    #[test]
    fn detour_installs_each_known_prefix_with_resume_stub() {
        let cases: [(u64, &[u8]); 6] = [
            (K_REGISTER_SOURCE, &K_PREFIX_SOURCE),
            (K_UNREGISTER_SOURCE, &K_PREFIX_SOURCE),
            (K_REGISTER_TYPE, &K_PREFIX_SOURCE),
            (K_FILTER_NODE, &K_PREFIX_FILTER),
            (K_COLOUR, &K_PREFIX_COLOUR),
            (K_TEXT, &K_PREFIX_TEXT),
        ];
        for (rva, pref) in cases {
            let mut m = Mock::new();
            let site = IMAGE + rva;
            m.put_bytes(site, pref);
            let mut orig = 0u64;
            assert_eq!(
                detour(&mut m, IMAGE, K_BUILD, rva, pref, HANDLER, &mut orig),
                None,
                "{rva:X}"
            );
            let resume = STUB + K_STUB_HEAD;
            assert_eq!(orig, resume, "{rva:X}");
            let jump = jump_bytes(site, STUB);
            assert_eq!(jump[0], 0xE9);
            assert_eq!(
                m.calls,
                vec![
                    format!("exec {:X}", site),
                    format!("abs {:X} <- {:X}", STUB, HANDLER),
                    format!("write {:X} = {}", resume, hx(pref)),
                    format!(
                        "abs {:X} <- {:X}",
                        resume + pref.len() as u64,
                        site + pref.len() as u64
                    ),
                    format!("ro {:X}", STUB),
                    format!(
                        "patch {:X} exp={} off=0 rep={} callee={:X} orig=0",
                        site,
                        hx(pref),
                        hx(&jump),
                        resume
                    ),
                    format!("keep {:X}", STUB),
                ],
                "{rva:X}"
            );
            let second = detour(&mut m, IMAGE, K_BUILD, rva, pref, HANDLER, &mut orig);
            assert_eq!(
                second,
                Some(format!(
                    "map hook at 0x{:X}: invalid or already installed map hook",
                    rva as u32
                ))
            );
            assert_eq!(m.calls.len(), 7);
        }
    }

    #[test]
    fn install_faults_wrap_at_rva_and_skip_later_steps() {
        let mut m = Mock::new();
        let site = IMAGE + K_COLOUR;
        let mut orig = 0u64;
        m.put_bytes(site, &K_PREFIX_COLOUR[..11]);
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("map hook at 0x591A70: unexpected map instruction".to_string())
        );
        assert!(m.calls.is_empty());
        assert_eq!(orig, 0);

        let mut m = Mock::new();
        let mut orig = 0u64;
        m.block_read(site, 12);
        m.put_bytes(site, &K_PREFIX_COLOUR);
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("map hook at 0x591A70: unexpected map instruction".to_string())
        );
        assert!(m.calls.is_empty());

        let mut m = Mock::new();
        let mut orig = 0u64;
        m.put_bytes(site, &K_PREFIX_COLOUR);
        m.stub = None;
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("map hook at 0x591A70: no room near map code".to_string())
        );
        assert_eq!(m.calls, vec![format!("exec {:X}", site)]);
        assert_eq!(orig, 0);

        let mut m = Mock::new();
        let mut orig = 0u64;
        m.put_bytes(site, &K_PREFIX_COLOUR);
        m.make_exec_ok = false;
        assert_eq!(
            detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
            Some("map hook at 0x591A70: map stub unavailable".to_string())
        );
        let resume = STUB + K_STUB_HEAD;
        assert_eq!(
            m.calls,
            vec![
                format!("exec {:X}", site),
                format!("abs {:X} <- {:X}", STUB, HANDLER),
                format!("write {:X} = {}", resume, hx(&K_PREFIX_COLOUR)),
                format!(
                    "abs {:X} <- {:X}",
                    resume + 12,
                    site + 12
                ),
                format!("ro {:X}", STUB),
            ]
        );
        assert_eq!(orig, 0);

        let mut m = Mock::new();
        let mut orig = 0u64;
        let rsite = IMAGE + 0x1000;
        let call = call_bytes(rsite, IMAGE + 0x2000);
        m.put_bytes(rsite, &call);
        m.make_exec_ok = false;
        assert_eq!(
            redirect(&mut m, IMAGE, K_BUILD, 0x1000, 0x2000, HANDLER, &mut orig),
            Some("map hook at 0x1000: map stub unavailable".to_string())
        );
        assert_eq!(
            m.calls,
            vec![
                format!("exec {:X}", rsite),
                format!("abs {:X} <- {:X}", STUB, HANDLER),
                format!("ro {:X}", STUB),
            ]
        );

        for far in [0x1000u64, 0x7_0000_0000u64] {
            let mut m = Mock::new();
            let mut orig = 0u64;
            m.put_bytes(site, &K_PREFIX_COLOUR);
            m.stub = Some(far);
            assert_eq!(
                detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig),
                Some("map hook at 0x591A70: map stub out of range".to_string())
            );
            let resume = far + K_STUB_HEAD;
            assert_eq!(
                m.calls,
                vec![
                    format!("exec {:X}", site),
                    format!("abs {:X} <- {:X}", far, HANDLER),
                    format!("write {:X} = {}", resume, hx(&K_PREFIX_COLOUR)),
                    format!("abs {:X} <- {:X}", resume + 12, site + 12),
                    format!("ro {:X}", far),
                ]
            );
            assert_eq!(orig, 0);
        }
    }

    #[test]
    fn install_reports_patch_outcomes_and_keeps_stub_when_committed() {
        let site = IMAGE + K_COLOUR;
        let run = |committed: bool, error: Option<&str>| {
            let mut m = Mock::new();
            m.put_bytes(site, &K_PREFIX_COLOUR);
            m.patch_committed = committed;
            m.patch_error = error.map(str::to_string);
            let mut orig = 0u64;
            let result =
                detour(&mut m, IMAGE, K_BUILD, K_COLOUR, &K_PREFIX_COLOUR, HANDLER, &mut orig);
            (m, orig, result)
        };

        let (m, orig, result) = run(false, Some("patch failed"));
        assert_eq!(
            result,
            Some("map hook at 0x591A70: patch failed".to_string())
        );
        assert_eq!(orig, 0);
        assert!(!m.calls.iter().any(|c| c.starts_with("keep ")));
        assert_eq!(m.calls.len(), 6);

        let (m, orig, result) = run(true, Some("flush warning"));
        assert_eq!(
            result,
            Some("map hook at 0x591A70: flush warning".to_string())
        );
        assert_eq!(orig, STUB + K_STUB_HEAD);
        assert_eq!(m.calls.last().unwrap(), &format!("keep {:X}", STUB));
        assert_eq!(m.calls.len(), 7);

        let (m, orig, result) = run(false, None);
        assert_eq!(result, None);
        assert_eq!(orig, 0);
        assert!(!m.calls.iter().any(|c| c.starts_with("keep ")));
        assert_eq!(m.calls.len(), 6);

        let (m, orig, result) = run(true, None);
        assert_eq!(result, None);
        assert_eq!(orig, STUB + K_STUB_HEAD);
        assert_eq!(m.calls.last().unwrap(), &format!("keep {:X}", STUB));
        assert_eq!(m.calls.len(), 7);
    }
}
