use crate::blip_text::valid_text;
use std::collections::BTreeMap;

pub const K_BUILD: u32 = 1794606036;
pub const K_IMAGE_SPAN: u64 = 0x232B940;
pub const K_CALL_RVA: u32 = 0x2325047;
pub const K_TARGET_RVA: u32 = 0x23259A0;
pub const K_RESOLVE_RVA: u32 = 0x232B930;
pub const K_HEAD_1_RVA: u32 = 0x2323356;
pub const K_HEAD_2_RVA: u32 = 0x232503A;
pub const K_HEAD_3_RVA: u32 = 0x23259A0;
pub const K_HEAD_4_RVA: u32 = 0x232B930;
pub const K_DETAIL_SIZE: usize = 65;
pub const K_OUT_SIZE: usize = 400;
pub const K_NAME_MAX: usize = 256;
pub const K_CASH_PREFIX: &[u8] = b"~BLIP_STYLE_TOOLTIP_CASH_DOLLAR~ ";
pub const K_CURSOR_FAULT_LOG: &str = "disabled after a cursor access fault at 0x2325047";
pub const K_LABEL_FAULT_LOG: &str = "disabled after a label access fault at 0x232B930";

pub const K_HEAD_1: [u8; 12] = [
    0x48, 0x89, 0xF1, 0x48, 0x8B, 0x56, 0x60, 0xE8, 0xAE, 0x1C, 0x00, 0x00,
];
pub const K_HEAD_2: [u8; 13] = [
    0x48, 0x8B, 0x97, 0xC0, 0x00, 0x00, 0x00, 0x48, 0x89, 0xF1, 0x41, 0x89, 0xD8,
];
pub const K_HEAD_3: [u8; 20] = [
    0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0x48, 0x89, 0xD1, 0x44, 0x89, 0xC2, 0xE8,
    0x7C, 0x5F, 0x00, 0x00,
];
pub const K_HEAD_4: [u8; 15] = [
    0x48, 0x85, 0xC9, 0x74, 0x04, 0x48, 0x89, 0xC8, 0xC3, 0x85, 0xD2, 0x74, 0x09, 0x89, 0xD1,
];

pub const K_HEAD_CHECKS: [(u32, &[u8]); 4] = [
    (K_HEAD_1_RVA, &K_HEAD_1),
    (K_HEAD_2_RVA, &K_HEAD_2),
    (K_HEAD_3_RVA, &K_HEAD_3),
    (K_HEAD_4_RVA, &K_HEAD_4),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detail {
    pub text: [u8; K_DETAIL_SIZE],
    pub cash: bool,
}

impl Default for Detail {
    fn default() -> Self {
        Detail {
            text: [0u8; K_DETAIL_SIZE],
            cash: false,
        }
    }
}

impl Detail {
    pub fn text_bytes(&self) -> &[u8] {
        let end = self
            .text
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(K_DETAIL_SIZE);
        &self.text[..end]
    }
}

#[derive(Debug, Default)]
pub struct MapTooltip {
    ready: bool,
    active: bool,
    details: BTreeMap<i32, Detail>,
}

impl MapTooltip {
    pub fn new() -> Self {
        MapTooltip::default()
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn detail(&self, handle: i32) -> Option<&Detail> {
        self.details.get(&handle)
    }
}

pub trait Host {
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn log(&mut self, line: String);
    fn redirect(&mut self, image: u64, build: u32, call_rva: u32, target_rva: u32)
        -> Option<String>;
    fn resolve(&mut self, literal: u64, key: u32) -> Option<u64>;
    fn next_caption(&mut self, cursor: u64, label: u64, text: Option<&[u8]>, key: u32);
}

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let mut raw = [0u8; 8];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(u64::from_le_bytes(raw))
}

fn read_u32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u32> {
    let mut raw = [0u8; 4];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(u32::from_le_bytes(raw))
}

fn read_i32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<i32> {
    let mut raw = [0u8; 4];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(i32::from_le_bytes(raw))
}

impl MapTooltip {
    fn disable<H: Host + ?Sized>(&mut self, host: &mut H, reason: &str) {
        self.active = false;
        if self.ready {
            self.ready = false;
            host.log(reason.to_string());
        }
    }

    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        image: u64,
        build: u32,
    ) -> Option<String> {
        if self.ready {
            return None;
        }
        if image == 0 || build != K_BUILD || image > u64::MAX - K_IMAGE_SPAN {
            return Some("unsupported game build".to_string());
        }
        for &(rva, expected) in &K_HEAD_CHECKS {
            let mut head = vec![0u8; expected.len()];
            let ok = host.read_bytes(image + u64::from(rva), &mut head) && head == expected;
            if !ok {
                return Some(format!("caption check failed at 0x{:X}", rva));
            }
        }
        if let Some(error) = host.redirect(image, build, K_CALL_RVA, K_TARGET_RVA) {
            return Some(error);
        }
        self.ready = true;
        None
    }

    pub fn forget(&mut self, handle: i32) {
        self.details.remove(&handle);
        if self.details.is_empty() {
            self.active = false;
        }
    }

    pub fn set(&mut self, handle: i32, text: &[u8], icon: &[u8]) -> Option<&'static str> {
        if handle <= 0 {
            return Some("invalid_handle");
        }
        if icon != b"none" && icon != b"cash" {
            return Some("invalid_icon");
        }
        if text.len() >= K_DETAIL_SIZE || (!text.is_empty() && !valid_text(text)) {
            return Some("invalid_text");
        }
        if !self.ready {
            return Some("unsupported");
        }
        if text.is_empty() {
            self.forget(handle);
            return None;
        }
        let mut detail = Detail::default();
        detail.text[..text.len()].copy_from_slice(text);
        detail.cash = icon == b"cash";
        self.details.insert(handle, detail);
        self.active = true;
        None
    }

    fn selected<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        cursor: u64,
        literal: u64,
        key: u32,
    ) -> i32 {
        let pin = match read_u64(host, cursor.wrapping_add(0x60)) {
            Some(pin) => pin,
            None => {
                self.disable(host, K_CURSOR_FAULT_LOG);
                return 0;
            }
        };
        if pin == 0 {
            return 0;
        }
        let ptr = match read_u64(host, pin.wrapping_add(0xC0)) {
            Some(ptr) => ptr,
            None => {
                self.disable(host, K_CURSOR_FAULT_LOG);
                return 0;
            }
        };
        if ptr != literal {
            return 0;
        }
        let found_key = match read_u32(host, pin.wrapping_add(0xC8)) {
            Some(found) => found,
            None => {
                self.disable(host, K_CURSOR_FAULT_LOG);
                return 0;
            }
        };
        if found_key != key {
            return 0;
        }
        match read_i32(host, pin.wrapping_add(0x140)) {
            Some(id) => id,
            None => {
                self.disable(host, K_CURSOR_FAULT_LOG);
                0
            }
        }
    }

    fn compose<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        literal: u64,
        key: u32,
        detail: &Detail,
    ) -> Option<Vec<u8>> {
        let name_ptr = match host.resolve(literal, key) {
            Some(ptr) => ptr,
            None => {
                self.disable(host, K_LABEL_FAULT_LOG);
                return None;
            }
        };
        if name_ptr == 0 {
            return None;
        }
        let mut name = Vec::new();
        let mut terminated = false;
        for i in 0..=K_NAME_MAX {
            let mut byte = [0u8; 1];
            if !host.read_bytes(name_ptr.wrapping_add(i as u64), &mut byte) {
                self.disable(host, K_LABEL_FAULT_LOG);
                return None;
            }
            if byte[0] == 0 {
                terminated = true;
                break;
            }
            name.push(byte[0]);
        }
        if !terminated || name.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        out.extend_from_slice(&name);
        out.extend_from_slice(b"~n~");
        if detail.cash {
            out.extend_from_slice(K_CASH_PREFIX);
        }
        out.extend_from_slice(detail.text_bytes());
        if !out.is_empty() && out.len() < K_OUT_SIZE {
            Some(out)
        } else {
            None
        }
    }

    pub fn caption<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        cursor: u64,
        label: u64,
        key: u32,
    ) {
        if self.active && self.ready {
            let id = self.selected(host, cursor, label, key);
            let mut detail = Detail::default();
            if id > 0 {
                if let Some(found) = self.details.get(&id) {
                    detail = *found;
                }
            }
            if detail.text[0] != 0 {
                if let Some(text) = self.compose(host, label, key, &detail) {
                    host.next_caption(cursor, label, Some(&text), key);
                    return;
                }
            }
        }
        host.next_caption(cursor, label, None, key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const IMAGE: u64 = 0x1_4000_0000;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        logs: Vec<String>,
        redirects: Vec<(u64, u32, u32, u32)>,
        redirect_error: Option<String>,
        resolve_calls: Vec<(u64, u32)>,
        resolve_fault: bool,
        resolve_name: u64,
        next_calls: Vec<(u64, u64, Option<Vec<u8>>, u32)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                reads: Vec::new(),
                logs: Vec::new(),
                redirects: Vec::new(),
                redirect_error: None,
                resolve_calls: Vec::new(),
                resolve_fault: false,
                resolve_name: 0,
                next_calls: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, value: u32) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, value: u64) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_heads(&mut self, image: u64) {
            for &(rva, bytes) in &K_HEAD_CHECKS {
                self.put(image + u64::from(rva), bytes);
            }
        }

        fn ready() -> (Self, MapTooltip) {
            let mut host = Mock::new();
            host.put_heads(IMAGE);
            let mut tip = MapTooltip::new();
            assert_eq!(tip.init(&mut host, IMAGE, K_BUILD), None);
            (host, tip)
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

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn redirect(
            &mut self,
            image: u64,
            build: u32,
            call_rva: u32,
            target_rva: u32,
        ) -> Option<String> {
            self.redirects.push((image, build, call_rva, target_rva));
            self.redirect_error.clone()
        }

        fn resolve(&mut self, literal: u64, key: u32) -> Option<u64> {
            self.resolve_calls.push((literal, key));
            if self.resolve_fault {
                None
            } else {
                Some(self.resolve_name)
            }
        }

        fn next_caption(&mut self, cursor: u64, label: u64, text: Option<&[u8]>, key: u32) {
            self.next_calls
                .push((cursor, label, text.map(<[u8]>::to_vec), key));
        }
    }

    #[test]
    fn init_rejects_bad_build_image_and_each_missing_head() {
        let mut host = Mock::new();
        let mut tip = MapTooltip::new();
        assert_eq!(
            tip.init(&mut host, 0, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            tip.init(&mut host, IMAGE, K_BUILD + 1),
            Some("unsupported game build".to_string())
        );
        let too_high = u64::MAX - K_IMAGE_SPAN + 1;
        assert_eq!(
            tip.init(&mut host, too_high, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert!(host.reads.is_empty());
        assert!(host.redirects.is_empty());

        let highest = u64::MAX - K_IMAGE_SPAN;
        assert_eq!(
            tip.init(&mut host, highest, K_BUILD),
            Some("caption check failed at 0x2323356".to_string())
        );
        assert_eq!(
            host.reads,
            vec![(highest + u64::from(K_HEAD_1_RVA), K_HEAD_1.len())]
        );

        for fail in 0..K_HEAD_CHECKS.len() {
            let mut host = Mock::new();
            for &(rva, bytes) in &K_HEAD_CHECKS[..fail] {
                host.put(IMAGE + u64::from(rva), bytes);
            }
            let mut tip = MapTooltip::new();
            let (rva, bytes) = K_HEAD_CHECKS[fail];
            assert_eq!(
                tip.init(&mut host, IMAGE, K_BUILD),
                Some(format!("caption check failed at 0x{:X}", rva))
            );
            assert_eq!(host.reads.len(), fail + 1);
            assert_eq!(
                host.reads[fail],
                (IMAGE + u64::from(rva), bytes.len())
            );
            assert!(host.redirects.is_empty());
            assert!(!tip.ready());
        }

        let mut host = Mock::new();
        host.put_heads(IMAGE);
        host.put(IMAGE + u64::from(K_HEAD_2_RVA), &[0u8; K_HEAD_2.len()]);
        let mut tip = MapTooltip::new();
        assert_eq!(
            tip.init(&mut host, IMAGE, K_BUILD),
            Some("caption check failed at 0x232503A".to_string())
        );
        assert_eq!(host.reads.len(), 2);
        assert!(!tip.ready());
    }

    #[test]
    fn init_propagates_redirect_error_and_is_idempotent() {
        let mut host = Mock::new();
        host.put_heads(IMAGE);
        host.redirect_error = Some("map hook at 0x2325047: invalid map call".to_string());
        let mut tip = MapTooltip::new();
        assert_eq!(
            tip.init(&mut host, IMAGE, K_BUILD),
            Some("map hook at 0x2325047: invalid map call".to_string())
        );
        assert_eq!(
            host.redirects,
            vec![(IMAGE, K_BUILD, K_CALL_RVA, K_TARGET_RVA)]
        );
        assert_eq!(
            host.reads,
            vec![
                (IMAGE + u64::from(K_HEAD_1_RVA), K_HEAD_1.len()),
                (IMAGE + u64::from(K_HEAD_2_RVA), K_HEAD_2.len()),
                (IMAGE + u64::from(K_HEAD_3_RVA), K_HEAD_3.len()),
                (IMAGE + u64::from(K_HEAD_4_RVA), K_HEAD_4.len()),
            ]
        );
        assert!(!tip.ready());
        assert!(!tip.active());

        let mut host = Mock::new();
        host.put_heads(IMAGE);
        let mut tip = MapTooltip::new();
        assert_eq!(tip.init(&mut host, IMAGE, K_BUILD), None);
        assert!(tip.ready());
        assert!(!tip.active());
        assert_eq!(host.redirects.len(), 1);
        let reads = host.reads.len();
        assert_eq!(tip.init(&mut host, 0, 0), None);
        assert_eq!(host.reads.len(), reads);
        assert_eq!(host.redirects.len(), 1);
        assert!(tip.ready());
    }

    #[test]
    fn set_checks_inputs_before_ready_and_stores_details() {
        let mut tip = MapTooltip::new();
        assert_eq!(tip.set(0, b"x", b"none"), Some("invalid_handle"));
        assert_eq!(tip.set(-1, b"x", b"none"), Some("invalid_handle"));
        assert_eq!(tip.set(1, b"x", b"other"), Some("invalid_icon"));
        assert_eq!(tip.set(1, b"x", b""), Some("invalid_icon"));
        assert_eq!(tip.set(1, &[b'a'; 65], b"none"), Some("invalid_text"));
        assert_eq!(tip.set(1, b"bad~", b"cash"), Some("invalid_text"));
        assert_eq!(tip.set(1, &[0xFF], b"none"), Some("invalid_text"));
        assert_eq!(tip.set(1, b"bad~", b"bad"), Some("invalid_icon"));
        assert_eq!(tip.set(1, b"ok", b"none"), Some("unsupported"));
        assert_eq!(tip.set(1, b"", b"cash"), Some("unsupported"));
        assert!(!tip.ready());
        assert!(!tip.active());

        let (_host, mut tip) = Mock::ready();
        assert_eq!(tip.set(0, b"ok", b"cash"), Some("invalid_handle"));
        assert_eq!(tip.set(2, b"bad~", b"bad"), Some("invalid_icon"));
        assert_eq!(tip.set(2, b"", b"none"), None);
        assert!(!tip.active());

        assert_eq!(tip.set(5, b"Hello", b"cash"), None);
        assert!(tip.active());
        let detail = tip.detail(5).copied().unwrap();
        assert_eq!(detail.text_bytes(), b"Hello");
        assert!(detail.cash);
        assert_eq!(detail.text[5], 0);
        assert_eq!(detail.text[64], 0);

        assert_eq!(tip.set(5, b"Bye", b"none"), None);
        let detail = tip.detail(5).copied().unwrap();
        assert_eq!(detail.text_bytes(), b"Bye");
        assert!(!detail.cash);

        assert_eq!(tip.set(6, b"Two", b"cash"), None);
        assert_eq!(tip.detail(6).unwrap().text_bytes(), b"Two");
        tip.forget(6);
        assert!(tip.active());
        assert!(tip.detail(6).is_none());

        assert_eq!(tip.set(5, b"", b"cash"), None);
        assert!(!tip.active());
        assert!(tip.detail(5).is_none());

        let max = [b'Z'; 64];
        assert_eq!(tip.set(7, &max, b"none"), None);
        assert_eq!(tip.detail(7).unwrap().text_bytes(), &max[..]);
        assert!(tip.active());
        let over = [b'Z'; 65];
        assert_eq!(tip.set(7, &over, b"none"), Some("invalid_text"));
        assert_eq!(tip.detail(7).unwrap().text_bytes(), &max[..]);
        tip.forget(99);
        assert!(tip.active());
        tip.forget(7);
        assert!(!tip.active());
        tip.forget(7);
        assert!(!tip.active());
    }

    impl Mock {
        fn cursor(&mut self, cursor: u64, pin: u64, literal: u64, key: u32, id: i32) {
            self.put_u64(cursor + 0x60, pin);
            self.put_u64(pin + 0xC0, literal);
            self.put_u32(pin + 0xC8, key);
            self.put(pin + 0x140, &id.to_le_bytes());
        }
    }

    fn detail_of(text: &[u8], cash: bool) -> Detail {
        let mut detail = Detail::default();
        detail.text[..text.len()].copy_from_slice(text);
        detail.cash = cash;
        detail
    }

    const CURSOR: u64 = 0x5000;
    const PIN: u64 = 0x6000;
    const LABEL: u64 = 0x7000;
    const NAME: u64 = 0x8000;
    const KEY: u32 = 0x1234;

    #[test]
    fn selected_reads_cursor_and_disables_on_fault() {
        let (mut host, mut tip) = Mock::ready();
        host.cursor(CURSOR, PIN, LABEL, KEY, 9);
        host.reads.clear();
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 9);
        assert_eq!(
            host.reads,
            vec![
                (CURSOR + 0x60, 8),
                (PIN + 0xC0, 8),
                (PIN + 0xC8, 4),
                (PIN + 0x140, 4)
            ]
        );

        host.reads.clear();
        host.put_u64(CURSOR + 0x60, 0);
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert_eq!(host.reads, vec![(CURSOR + 0x60, 8)]);

        let pin2 = PIN + 0x100;
        host.put_u64(CURSOR + 0x60, pin2);
        host.put_u64(pin2 + 0xC0, LABEL + 1);
        host.put_u32(pin2 + 0xC8, KEY);
        host.reads.clear();
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert_eq!(host.reads, vec![(CURSOR + 0x60, 8), (pin2 + 0xC0, 8)]);
        assert!(tip.ready());

        let pin3 = PIN + 0x200;
        host.put_u64(CURSOR + 0x60, pin3);
        host.put_u64(pin3 + 0xC0, LABEL);
        host.put_u32(pin3 + 0xC8, KEY + 1);
        host.reads.clear();
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert_eq!(
            host.reads,
            vec![(CURSOR + 0x60, 8), (pin3 + 0xC0, 8), (pin3 + 0xC8, 4)]
        );
        assert!(tip.ready());

        let (mut host, mut tip) = Mock::ready();
        assert_eq!(tip.set(1, b"Text", b"none"), None);
        assert!(tip.active());
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert!(!tip.ready());
        assert!(!tip.active());
        assert_eq!(host.logs, vec![K_CURSOR_FAULT_LOG]);
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert_eq!(host.logs, vec![K_CURSOR_FAULT_LOG]);

        let (mut host, mut tip) = Mock::ready();
        host.put_u64(CURSOR + 0x60, PIN);
        host.put_u64(PIN + 0xC0, LABEL);
        host.reads.clear();
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert_eq!(
            host.reads,
            vec![(CURSOR + 0x60, 8), (PIN + 0xC0, 8), (PIN + 0xC8, 4)]
        );
        assert_eq!(host.logs, vec![K_CURSOR_FAULT_LOG]);
        assert!(!tip.ready());

        let (mut host, mut tip) = Mock::ready();
        host.put_u64(CURSOR + 0x60, PIN);
        host.put_u64(PIN + 0xC0, LABEL);
        host.put_u32(PIN + 0xC8, KEY);
        host.reads.clear();
        assert_eq!(tip.selected(&mut host, CURSOR, LABEL, KEY), 0);
        assert_eq!(
            host.reads,
            vec![
                (CURSOR + 0x60, 8),
                (PIN + 0xC0, 8),
                (PIN + 0xC8, 4),
                (PIN + 0x140, 4)
            ]
        );
        assert_eq!(host.logs, vec![K_CURSOR_FAULT_LOG]);
        assert!(!tip.ready());
    }

    #[test]
    fn compose_formats_names_and_reports_label_faults() {
        assert_eq!(K_CASH_PREFIX.len(), 33);
        let (mut host, mut tip) = Mock::ready();
        host.resolve_name = NAME;
        host.put(NAME, b"Title\0");
        let detail = detail_of(b"Detail", true);
        let out = tip
            .compose(&mut host, LABEL, KEY, &detail)
            .expect("composed cash caption");
        assert_eq!(out, b"Title~n~~BLIP_STYLE_TOOLTIP_CASH_DOLLAR~ Detail");
        assert_eq!(host.resolve_calls, vec![(LABEL, KEY)]);
        assert!(host.logs.is_empty());
        assert!(tip.ready());

        host.resolve_calls.clear();
        let plain = detail_of(b"Plain", false);
        let out = tip
            .compose(&mut host, LABEL + 1, 9, &plain)
            .expect("composed plain caption");
        assert_eq!(out, b"Title~n~Plain");
        assert_eq!(host.resolve_calls, vec![(LABEL + 1, 9)]);

        host.resolve_name = 0;
        host.reads.clear();
        assert_eq!(tip.compose(&mut host, LABEL, KEY, &detail), None);
        assert!(host.reads.is_empty());
        assert!(host.logs.is_empty());
        assert!(tip.ready());

        let (mut host, mut tip) = Mock::ready();
        host.resolve_name = NAME;
        host.put(NAME, b"\0");
        assert_eq!(tip.compose(&mut host, LABEL, KEY, &detail), None);
        assert!(host.logs.is_empty());
        assert!(tip.ready());

        let (mut host, mut tip) = Mock::ready();
        host.resolve_name = NAME;
        host.put(NAME, &[b'A'; 256]);
        host.put(NAME + 256, &[0]);
        let max_detail = detail_of(&[b'b'; 64], true);
        let out = tip
            .compose(&mut host, LABEL, KEY, &max_detail)
            .expect("max name and detail");
        let mut wanted = vec![b'A'; 256];
        wanted.extend_from_slice(b"~n~");
        wanted.extend_from_slice(K_CASH_PREFIX);
        wanted.extend_from_slice(&[b'b'; 64]);
        assert_eq!(out, wanted);
        assert_eq!(out.len(), 356);

        let (mut host, mut tip) = Mock::ready();
        host.resolve_name = NAME;
        host.put(NAME, &[b'A'; 257]);
        host.reads.clear();
        assert_eq!(tip.compose(&mut host, LABEL, KEY, &detail), None);
        assert_eq!(host.reads.len(), 257);
        assert!(host.logs.is_empty());
        assert!(tip.ready());

        let (mut host, mut tip) = Mock::ready();
        host.resolve_name = NAME;
        host.put(NAME, b"Hi");
        assert_eq!(tip.compose(&mut host, LABEL, KEY, &detail), None);
        assert_eq!(host.logs, vec![K_LABEL_FAULT_LOG]);
        assert!(!tip.ready());
        assert!(!tip.active());

        let (mut host, mut tip) = Mock::ready();
        assert_eq!(tip.set(1, b"X", b"none"), None);
        let stored = tip.detail(1).copied().unwrap();
        host.resolve_fault = true;
        assert_eq!(tip.compose(&mut host, LABEL, KEY, &stored), None);
        assert_eq!(host.logs, vec![K_LABEL_FAULT_LOG]);
        assert!(!tip.ready());
        assert!(!tip.active());
    }

    #[test]
    fn caption_decorates_matching_handle_and_falls_through() {
        let (mut host, mut tip) = Mock::ready();
        assert_eq!(tip.set(9, b"Fuel", b"cash"), None);
        host.cursor(CURSOR, PIN, LABEL, KEY, 9);
        host.resolve_name = NAME;
        host.put(NAME, b"Station\0");
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(
            host.next_calls,
            vec![(
                CURSOR,
                LABEL,
                Some(b"Station~n~~BLIP_STYLE_TOOLTIP_CASH_DOLLAR~ Fuel".to_vec()),
                KEY
            )]
        );
        assert!(host.logs.is_empty());
        assert!(tip.ready());

        assert_eq!(tip.set(9, b"Fuel", b"none"), None);
        host.next_calls.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(
            host.next_calls,
            vec![(CURSOR, LABEL, Some(b"Station~n~Fuel".to_vec()), KEY)]
        );

        host.resolve_name = 0;
        host.next_calls.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(
            host.next_calls,
            vec![(CURSOR, LABEL, None, KEY)]
        );
        assert!(tip.ready());

        host.put(PIN + 0x140, &7i32.to_le_bytes());
        host.next_calls.clear();
        host.resolve_calls.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);
        assert!(host.resolve_calls.is_empty());

        host.put(PIN + 0x140, &0i32.to_le_bytes());
        host.next_calls.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);

        host.put(PIN + 0x140, &(-3i32).to_le_bytes());
        host.next_calls.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);

        let (mut host, mut tip) = Mock::ready();
        host.reads.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);
        assert!(host.reads.is_empty());

        let (mut host, mut tip) = Mock::ready();
        host.reads.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);
        assert!(host.reads.is_empty());
    }

    #[test]
    fn caption_disables_on_cursor_and_label_faults() {
        let (mut host, mut tip) = Mock::ready();
        assert_eq!(tip.set(9, b"Fuel", b"cash"), None);
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);
        assert_eq!(host.logs, vec![K_CURSOR_FAULT_LOG]);
        assert!(!tip.ready());
        assert!(!tip.active());

        let (mut host, mut tip) = Mock::ready();
        assert_eq!(tip.set(9, b"Fuel", b"cash"), None);
        host.cursor(CURSOR, PIN, LABEL, KEY, 9);
        host.resolve_fault = true;
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);
        assert_eq!(host.logs, vec![K_LABEL_FAULT_LOG]);
        assert!(!tip.ready());
        assert!(!tip.active());

        host.next_calls.clear();
        tip.caption(&mut host, CURSOR, LABEL, KEY);
        assert_eq!(host.next_calls, vec![(CURSOR, LABEL, None, KEY)]);
        assert_eq!(host.logs, vec![K_LABEL_FAULT_LOG]);
    }
}
