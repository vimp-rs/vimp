use crate::map_heap::Tab;

pub const K_BUILD: u32 = 1794606036;
pub const K_IMAGE_SIZE: u64 = 0x0B06D000;
pub const K_IMAGE_RVA: u64 = 0x619DBA0;
pub const K_STRIPE_RVA: u64 = 0x61A0F90;
pub const K_STRIPE_COLOUR: u32 = 0x291B1928;
pub const K_GLYPH_COLOUR: u32 = 0x067FA8F3;
pub const K_COLOUR_DIRTY: u32 = 0x10;
pub const K_TAB_LIMIT: usize = 7;
pub const K_STOCK_LIMIT: usize = 32;
pub const K_DETOUR_RVA: u32 = 0x591A70;
pub const K_REDIRECT_CALL_RVA: u32 = 0x22CA5A6;
pub const K_REDIRECT_TARGET_RVA: u32 = 0x76C100;

pub const K_HIERARCHY_FAULT_LOG: &str = "tab colours disabled after a UI hierarchy fault at 0x593240";
pub const K_IMAGE_FAULT_LOG: &str = "tab colours disabled after an image fault at 0x22CA5A6";
pub const K_WIDGET_FAULT_LOG: &str = "tab colours disabled after a widget fault at 0x591A70";
pub const K_COLOUR_FAULT_LOG: &str = "tab colours disabled after a colour access fault at 0x591A70";
pub const K_REFRESH_FAULT_LOG: &str = "tab colours disabled after a stripe refresh fault at 0x76C100";

pub const K_HEAD_1: [u8; 17] = [
    0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D, 0x7C, 0x24, 0x24, 0x48, 0x89, 0xCE, 0x48, 0x89,
    0xF9,
];
pub const K_HEAD_2: [u8; 18] = [
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x81, 0x4C, 0x01, 0x00, 0x00, 0x48, 0x89, 0xCE,
    0x89, 0xD7,
];
pub const K_HEAD_3: [u8; 8] = [0x48, 0x89, 0xF1, 0xBA, 0x00, 0x02, 0x00, 0x00];
pub const K_HEAD_4: [u8; 7] = [0x48, 0x8D, 0x05, 0x8C, 0x25, 0xE7, 0x04];
pub const K_HEAD_5: [u8; 15] = [
    0x48, 0x8B, 0x96, 0x98, 0x01, 0x00, 0x00, 0x49, 0x89, 0xD8, 0xE8, 0xA4, 0x00, 0x00, 0x00,
];
pub const K_TINT_PREFIX: [u8; 12] = [
    0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xD6, 0x48, 0x89, 0xCF,
];

pub const K_LAYOUT_CHECKS: [(u32, &[u8], &str); 5] = [
    (0x593240, &K_HEAD_1, "tab colour check failed at 0x593240"),
    (0x76C100, &K_HEAD_2, "tab colour check failed at 0x76C100"),
    (0x22CA59E, &K_HEAD_3, "tab colour check failed at 0x22CA59E"),
    (0x132B60D, &K_HEAD_4, "tab colour check failed at 0x132B60D"),
    (0x13B889D, &K_HEAD_5, "tab colour check failed at 0x13B889D"),
];

pub fn convert(rgb: u32, native: u32) -> u32 {
    (native & 0xFF00_0000) | ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub stripe: u64,
    pub icon: u32,
    pub highlight: u32,
}

impl Default for Hit {
    fn default() -> Self {
        Hit {
            stripe: 0,
            icon: u32::MAX,
            highlight: u32::MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relevance {
    pub relevant: bool,
    pub glyph: bool,
}

#[derive(Debug, Clone)]
struct Sidebar {
    stock: usize,
    tabs: Vec<Tab>,
}

#[derive(Debug, Default)]
pub struct MapTint {
    base: u64,
    ready: bool,
    active: bool,
    current: Option<Sidebar>,
}

impl MapTint {
    pub fn new() -> Self {
        MapTint::default()
    }

    pub fn available(&self) -> bool {
        self.ready
    }

    pub fn base(&self) -> u64 {
        self.base
    }
}

pub trait Host {
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool;
    fn log(&mut self, line: String);
    fn detour(
        &mut self,
        image: u64,
        build: u32,
        rva: u32,
        prefix: &[u8],
    ) -> Option<String>;
    fn redirect(
        &mut self,
        image: u64,
        build: u32,
        call_rva: u32,
        target_rva: u32,
    ) -> Option<String>;
    fn panel(&mut self, value: u64) -> Option<u64>;
    fn original_colour(&mut self, e: u64, out: u64);
    fn invalidate(&mut self, target: u64, flags: u32) -> bool;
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

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let mut raw = [0u8; 8];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(u64::from_le_bytes(raw))
}

fn write_u32<H: Host + ?Sized>(host: &mut H, addr: u64, value: u32) -> bool {
    host.write_bytes(addr, &value.to_le_bytes())
}

impl MapTint {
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
        if image == 0 || image > u64::MAX - K_IMAGE_SIZE || build != K_BUILD {
            return Some("unsupported game build".to_string());
        }
        for &(rva, expected, message) in &K_LAYOUT_CHECKS {
            let mut head = vec![0u8; expected.len()];
            let ok = host.read_bytes(image.wrapping_add(u64::from(rva)), &mut head) && head == expected;
            if !ok {
                return Some(message.to_string());
            }
        }
        self.base = image;
        if let Some(error) = host.detour(image, build, K_DETOUR_RVA, &K_TINT_PREFIX) {
            return Some(error);
        }
        if let Some(error) = host.redirect(image, build, K_REDIRECT_CALL_RVA, K_REDIRECT_TARGET_RVA) {
            return Some(error);
        }
        self.ready = true;
        None
    }

    pub fn close(&mut self) {
        self.active = false;
        self.current = None;
    }

    pub fn open(&mut self, stock: usize, tabs: &[Tab]) {
        self.close();
        if !self.ready || stock > K_STOCK_LIMIT || tabs.len() > K_TAB_LIMIT {
            return;
        }
        for tab in tabs {
            if tab.icon_color == u32::MAX && (!tab.marked || tab.highlight_color == u32::MAX) {
                continue;
            }
            self.current = Some(Sidebar {
                stock,
                tabs: tabs.to_vec(),
            });
            self.active = true;
            break;
        }
    }

    fn find<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        view: &Sidebar,
        e: u64,
        glyph: bool,
    ) -> Hit {
        let row = match read_u64(host, e.wrapping_add(0x70)) {
            Some(row) => row,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if row == 0 {
            return Hit::default();
        }
        let panel_row = match host.panel(row) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if panel_row != row {
            return Hit::default();
        }
        let kind = match read_i32(host, row.wrapping_add(0x16C)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if kind != 5 {
            return Hit::default();
        }
        let parts = match read_u64(host, row.wrapping_add(0x170)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if parts == 0 {
            return Hit::default();
        }
        let stripe = match read_u64(host, parts) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        let image = match read_u64(host, parts.wrapping_add(16)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if stripe == 0 || image == 0 || (if glyph { image } else { stripe }) != e {
            return Hit::default();
        }
        let stripe_tag = match read_u64(host, stripe) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if stripe_tag != self.base.wrapping_add(K_STRIPE_RVA) {
            return Hit::default();
        }
        let image_tag = match read_u64(host, image) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if image_tag != self.base.wrapping_add(K_IMAGE_RVA) {
            return Hit::default();
        }
        let stripe_row = match read_u64(host, stripe.wrapping_add(0x70)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if stripe_row != row {
            return Hit::default();
        }
        let image_row = match read_u64(host, image.wrapping_add(0x70)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if image_row != row {
            return Hit::default();
        }
        let list = match read_u64(host, row.wrapping_add(0x70)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if list == 0 {
            return Hit::default();
        }
        let panel_list = match host.panel(list) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        if panel_list != list {
            return Hit::default();
        }
        let count = match read_u32(host, list.wrapping_add(0x16C)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        let rows = match read_u64(host, list.wrapping_add(0x170)) {
            Some(value) => value,
            None => {
                self.disable(host, K_HIERARCHY_FAULT_LOG);
                return Hit::default();
            }
        };
        let count = count as usize;
        if rows == 0 || count <= view.stock || count > view.stock + view.tabs.len() {
            return Hit::default();
        }
        for i in 0..(count - view.stock) {
            let offset = (view.stock + i) as u64 * 8;
            let slot = match read_u64(host, rows.wrapping_add(offset)) {
                Some(value) => value,
                None => {
                    self.disable(host, K_HIERARCHY_FAULT_LOG);
                    return Hit::default();
                }
            };
            if slot != row {
                continue;
            }
            let tab = &view.tabs[i];
            let picture = match read_u64(host, image.wrapping_add(0x198)) {
                Some(value) => value,
                None => {
                    self.disable(host, K_HIERARCHY_FAULT_LOG);
                    return Hit::default();
                }
            };
            if picture != 0 {
                let mismatched = if tab.picture > u64::from(u32::MAX) {
                    picture != tab.picture
                } else {
                    u64::from(picture as u32) != tab.picture
                };
                if mismatched {
                    return Hit::default();
                }
            }
            return Hit {
                stripe,
                icon: tab.icon_color,
                highlight: if tab.marked { tab.highlight_color } else { u32::MAX },
            };
        }
        Hit::default()
    }

    fn relevant<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        e: u64,
        picture_change: bool,
    ) -> Relevance {
        let fault_log = if picture_change {
            K_IMAGE_FAULT_LOG
        } else {
            K_WIDGET_FAULT_LOG
        };
        let vt = match read_u64(host, e) {
            Some(value) => value,
            None => {
                self.disable(host, fault_log);
                return Relevance {
                    relevant: false,
                    glyph: false,
                };
            }
        };
        let glyph = vt == self.base.wrapping_add(K_IMAGE_RVA);
        if picture_change {
            return Relevance {
                relevant: glyph,
                glyph,
            };
        }
        if !glyph && vt != self.base.wrapping_add(K_STRIPE_RVA) {
            return Relevance {
                relevant: false,
                glyph,
            };
        }
        let colour = match read_u32(host, e.wrapping_add(0x13C)) {
            Some(value) => value,
            None => {
                self.disable(host, fault_log);
                return Relevance {
                    relevant: false,
                    glyph,
                };
            }
        };
        let wanted = if glyph { K_GLYPH_COLOUR } else { K_STRIPE_COLOUR };
        Relevance {
            relevant: colour == wanted,
            glyph,
        }
    }

    fn tint<H: Host + ?Sized>(&mut self, host: &mut H, out: u64, rgb: u32) {
        let native = match read_u32(host, out) {
            Some(value) => value,
            None => {
                self.disable(host, K_COLOUR_FAULT_LOG);
                return;
            }
        };
        let converted = convert(rgb, native);
        if !write_u32(host, out, converted) {
            self.disable(host, K_COLOUR_FAULT_LOG);
        }
    }

    fn refresh_stripe<H: Host + ?Sized>(&mut self, host: &mut H, stripe: u64) {
        if !host.invalidate(stripe, K_COLOUR_DIRTY) {
            self.disable(host, K_REFRESH_FAULT_LOG);
        }
    }

    pub fn on_colour<H: Host + ?Sized>(&mut self, host: &mut H, e: u64, out: u64) {
        host.original_colour(e, out);
        if !self.active || e == 0 || out == 0 {
            return;
        }
        let relevance = self.relevant(host, e, false);
        if !relevance.relevant {
            return;
        }
        let Some(view) = self.current.clone() else {
            return;
        };
        let hit = self.find(host, &view, e, relevance.glyph);
        let rgb = if relevance.glyph {
            hit.icon
        } else {
            hit.highlight
        };
        if rgb != u32::MAX {
            self.tint(host, out, rgb);
        }
    }

    pub fn on_picture_change<H: Host + ?Sized>(&mut self, host: &mut H, e: u64, mut flags: u32) {
        let mut stripe = 0u64;
        if self.active && e != 0 && self.relevant(host, e, true).relevant {
            if let Some(view) = self.current.clone() {
                let hit = self.find(host, &view, e, true);
                if hit.stripe != 0 {
                    flags |= K_COLOUR_DIRTY;
                    stripe = hit.stripe;
                }
            }
        }
        let _ = host.invalidate(e, flags);
        if stripe != 0 {
            self.refresh_stripe(host, stripe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const IMAGE: u64 = 0x1_4000_0000;
    const STRIPE: u64 = 0x2_0003_0000;
    const IMAGE_W: u64 = 0x2_0004_0000;
    const ROW: u64 = 0x2_0001_0000;
    const PARTS: u64 = 0x2_0002_0000;
    const LIST: u64 = 0x2_0005_0000;
    const ROWS: u64 = 0x2_0006_0000;
    const OUT: u64 = 0x2_0007_0000;

    fn tab(icon: u32, marked: bool, highlight: u32, picture: u64) -> Tab {
        Tab {
            label: 0,
            picture,
            marked,
            icon_color: icon,
            highlight_color: highlight,
        }
    }

    struct Mock {
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        writes: Vec<(u64, Vec<u8>)>,
        write_fail: BTreeSet<u64>,
        logs: Vec<String>,
        detours: Vec<(u64, u32, u32, Vec<u8>)>,
        detour_error: Option<String>,
        redirects: Vec<(u64, u32, u32, u32)>,
        redirect_error: Option<String>,
        panel_calls: Vec<u64>,
        panel_faults: BTreeSet<u64>,
        panel_mismatch: BTreeSet<u64>,
        colour_calls: Vec<(u64, u64)>,
        invalidate_calls: Vec<(u64, u32)>,
        invalidate_fail: BTreeSet<u64>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                reads: Vec::new(),
                writes: Vec::new(),
                write_fail: BTreeSet::new(),
                logs: Vec::new(),
                detours: Vec::new(),
                detour_error: None,
                redirects: Vec::new(),
                redirect_error: None,
                panel_calls: Vec::new(),
                panel_faults: BTreeSet::new(),
                panel_mismatch: BTreeSet::new(),
                colour_calls: Vec::new(),
                invalidate_calls: Vec::new(),
                invalidate_fail: BTreeSet::new(),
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

        fn put_layout(&mut self, image: u64) {
            for &(rva, bytes, _) in &K_LAYOUT_CHECKS {
                self.put(image + u64::from(rva), bytes);
            }
        }

        fn ready() -> (Self, MapTint) {
            let mut host = Mock::new();
            host.put_layout(IMAGE);
            let mut tint = MapTint::new();
            assert_eq!(tint.init(&mut host, IMAGE, K_BUILD), None);
            (host, tint)
        }

        fn mem_u32(&self, addr: u64) -> Option<u32> {
            let mut raw = [0u8; 4];
            for i in 0..4u64 {
                raw[i as usize] = *self.mem.get(&addr.wrapping_add(i))?;
            }
            Some(u32::from_le_bytes(raw))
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

        fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool {
            self.writes.push((addr, data.to_vec()));
            if self.write_fail.contains(&addr) {
                return false;
            }
            self.put(addr, data);
            true
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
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

        fn panel(&mut self, value: u64) -> Option<u64> {
            self.panel_calls.push(value);
            if self.panel_faults.contains(&value) {
                return None;
            }
            if self.panel_mismatch.contains(&value) {
                return Some(value.wrapping_add(1));
            }
            Some(value)
        }

        fn original_colour(&mut self, e: u64, out: u64) {
            self.colour_calls.push((e, out));
        }

        fn invalidate(&mut self, target: u64, flags: u32) -> bool {
            self.invalidate_calls.push((target, flags));
            !self.invalidate_fail.contains(&target)
        }
    }

    #[test]
    fn convert_swaps_red_and_blue_keeping_green_and_alpha() {
        assert_eq!(convert(0x1122_3344, 0xAABB_CCDD), 0xAA44_3322);
        assert_eq!(convert(0, 0), 0);
        assert_eq!(convert(0x0011_2233, 0xAA00_0000), 0xAA33_2211);
        assert_eq!(convert(0x00FF_FFFF, 0x7F12_3456), 0x7FFF_FFFF);
        assert_eq!(convert(0x0000_0000, 0x1234_5678), 0x1200_0000);
    }

    #[test]
    fn init_validates_build_image_and_layout_heads() {
        let mut host = Mock::new();
        let mut tint = MapTint::new();
        assert_eq!(
            tint.init(&mut host, 0, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert_eq!(
            tint.init(&mut host, IMAGE, K_BUILD + 1),
            Some("unsupported game build".to_string())
        );
        let too_high = u64::MAX - K_IMAGE_SIZE + 1;
        assert_eq!(
            tint.init(&mut host, too_high, K_BUILD),
            Some("unsupported game build".to_string())
        );
        assert!(host.reads.is_empty());
        assert!(host.detours.is_empty());

        let highest = u64::MAX - K_IMAGE_SIZE;
        assert_eq!(
            tint.init(&mut host, highest, K_BUILD),
            Some("tab colour check failed at 0x593240".to_string())
        );
        assert_eq!(
            host.reads,
            vec![(highest + 0x593240, K_HEAD_1.len())]
        );
        assert_eq!(tint.base(), 0);

        for fail in 0..K_LAYOUT_CHECKS.len() {
            let mut host = Mock::new();
            for &(rva, bytes, _) in &K_LAYOUT_CHECKS[..fail] {
                host.put(IMAGE + u64::from(rva), bytes);
            }
            let mut tint = MapTint::new();
            let (rva, bytes, message) = K_LAYOUT_CHECKS[fail];
            assert_eq!(
                tint.init(&mut host, IMAGE, K_BUILD),
                Some(message.to_string())
            );
            assert_eq!(host.reads.len(), fail + 1);
            assert_eq!(host.reads[fail], (IMAGE + u64::from(rva), bytes.len()));
            assert!(host.detours.is_empty());
            assert!(host.redirects.is_empty());
            assert!(!tint.available());
            assert_eq!(tint.base(), 0);
        }

        let mut host = Mock::new();
        host.put_layout(IMAGE);
        host.put(IMAGE + 0x132B60D, &[0u8; K_HEAD_4.len()]);
        let mut tint = MapTint::new();
        assert_eq!(
            tint.init(&mut host, IMAGE, K_BUILD),
            Some("tab colour check failed at 0x132B60D".to_string())
        );
        assert_eq!(host.reads.len(), 4);
    }

    #[test]
    fn init_installs_detour_and_redirect_once() {
        let mut host = Mock::new();
        host.put_layout(IMAGE);
        host.detour_error = Some("map hook at 0x591A70: unexpected map instruction".to_string());
        let mut tint = MapTint::new();
        assert_eq!(
            tint.init(&mut host, IMAGE, K_BUILD),
            Some("map hook at 0x591A70: unexpected map instruction".to_string())
        );
        assert_eq!(
            host.detours,
            vec![(IMAGE, K_BUILD, K_DETOUR_RVA, K_TINT_PREFIX.to_vec())]
        );
        assert!(host.redirects.is_empty());
        assert!(!tint.available());
        assert_eq!(tint.base(), IMAGE);

        let mut host = Mock::new();
        host.put_layout(IMAGE);
        host.redirect_error = Some("map hook at 0x22CA5A6: invalid map call".to_string());
        let mut tint = MapTint::new();
        assert_eq!(
            tint.init(&mut host, IMAGE, K_BUILD),
            Some("map hook at 0x22CA5A6: invalid map call".to_string())
        );
        assert_eq!(host.detours.len(), 1);
        assert_eq!(
            host.redirects,
            vec![(IMAGE, K_BUILD, K_REDIRECT_CALL_RVA, K_REDIRECT_TARGET_RVA)]
        );
        assert!(!tint.available());

        let mut host = Mock::new();
        host.put_layout(IMAGE);
        let mut tint = MapTint::new();
        assert_eq!(tint.init(&mut host, IMAGE, K_BUILD), None);
        assert!(tint.available());
        assert_eq!(tint.base(), IMAGE);
        assert_eq!(host.detours.len(), 1);
        assert_eq!(host.redirects.len(), 1);
        assert_eq!(tint.init(&mut host, 0, 0), None);
        assert_eq!(host.detours.len(), 1);
        assert_eq!(host.redirects.len(), 1);
        assert!(tint.available());
    }

    #[test]
    fn open_filters_tabs_limits_stock_and_closes_first() {
        let (mut host, mut tint) = Mock::ready();
        host.reads.clear();
        let skip_unmarked = tab(u32::MAX, false, 0x1111, 0);
        let skip_no_highlight = tab(u32::MAX, true, u32::MAX, 0);
        let icon_tab = tab(0x2233_4455, false, u32::MAX, 0);
        let high_tab = tab(u32::MAX, true, 0x5566_7788, 0);

        tint.open(0, &[skip_unmarked, skip_no_highlight]);
        assert!(!tint.active);
        assert!(tint.current.is_none());

        tint.open(4, &[skip_unmarked, icon_tab, high_tab]);
        assert!(tint.active);
        let view = tint.current.as_ref().unwrap();
        assert_eq!(view.stock, 4);
        assert_eq!(view.tabs, vec![skip_unmarked, icon_tab, high_tab]);
        assert!(host.reads.is_empty());

        tint.open(33, &[icon_tab]);
        assert!(!tint.active);
        assert!(tint.current.is_none());

        tint.open(32, &[icon_tab]);
        assert!(tint.active);
        assert_eq!(tint.current.as_ref().unwrap().stock, 32);

        let eight: Vec<Tab> = (0..8).map(|_| icon_tab).collect();
        tint.open(0, &eight);
        assert!(!tint.active);
        assert!(tint.current.is_none());

        let seven: Vec<Tab> = (0..7).map(|_| icon_tab).collect();
        tint.open(0, &seven);
        assert!(tint.active);
        assert_eq!(tint.current.as_ref().unwrap().tabs.len(), 7);

        tint.open(0, &[high_tab]);
        assert!(tint.active);
        assert_eq!(tint.current.as_ref().unwrap().tabs, vec![high_tab]);

        tint.close();
        assert!(!tint.active);
        assert!(tint.current.is_none());

        let mut fresh = MapTint::new();
        let mut empty_host = Mock::new();
        fresh.open(0, &[icon_tab]);
        assert!(!fresh.active);
        assert!(fresh.current.is_none());
        assert_eq!(fresh.init(&mut empty_host, 0, K_BUILD), Some("unsupported game build".to_string()));
    }

    impl Mock {
        fn arm(&mut self, stock: usize, tabs: &[Tab], image: u64) {
            self.put_u64(IMAGE_W + 0x198, 0);
            if let Some(tab) = tabs.first() {
                if tab.picture != 0 {
                    self.put_u64(IMAGE_W + 0x198, tab.picture);
                }
            }
            self.configure_row(image, stock, tabs.len(), tabs.first().map(|t| t.picture).unwrap_or(0));
        }

        fn configure_row(&mut self, image: u64, stock: usize, tab_count: usize, picture: u64) {
            self.put_u64(STRIPE, image.wrapping_add(K_STRIPE_RVA));
            self.put_u64(IMAGE_W, image.wrapping_add(K_IMAGE_RVA));
            self.put_u64(STRIPE + 0x70, ROW);
            self.put_u64(IMAGE_W + 0x70, ROW);
            self.put_u32(STRIPE + 0x13C, K_STRIPE_COLOUR);
            self.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
            self.put_u64(PARTS, STRIPE);
            self.put_u64(PARTS + 16, IMAGE_W);
            self.put_u64(ROW + 0x70, LIST);
            self.put_u64(ROW + 0x170, PARTS);
            self.put_u32(ROW + 0x16C, 5);
            self.put_u64(LIST + 0x170, ROWS);
            let count = stock + tab_count;
            self.put_u32(LIST + 0x16C, count as u32);
            for i in 0..count {
                let value = if i >= stock {
                    ROW
                } else {
                    0xDEAD_0000 + i as u64
                };
                self.put_u64(ROWS + i as u64 * 8, value);
            }
            self.put_u64(IMAGE_W + 0x198, picture);
        }
    }

    const GLYPH_NATIVE: u32 = 0xAA00_0000;
    const STRIPE_NATIVE: u32 = 0x5512_3456;
    const TAB_ICON: u32 = 0x00AA_BBCC;
    const TAB_HIGHLIGHT: u32 = 0x00DD_EEFF;

    #[test]
    fn on_colour_converts_glyph_and_stripe_only_when_referenced() {
        let (mut host, mut tint) = Mock::ready();
        let icon_tab = tab(TAB_ICON, false, TAB_HIGHLIGHT, 0);
        tint.open(2, &[icon_tab]);
        host.arm(2, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
        host.put_u32(OUT, GLYPH_NATIVE);
        host.colour_calls.clear();
        host.reads.clear();
        tint.on_colour(&mut host, IMAGE_W, OUT);
        assert_eq!(host.colour_calls, vec![(IMAGE_W, OUT)]);
        assert_eq!(host.mem_u32(OUT), Some(convert(TAB_ICON, GLYPH_NATIVE)));
        assert!(host.logs.is_empty());
        assert!(tint.available());
        assert!(host.writes.len() == 1);
        assert_eq!(host.writes[0], (OUT, convert(TAB_ICON, GLYPH_NATIVE).to_le_bytes().to_vec()));

        let marked_tab = tab(0x0001, true, TAB_HIGHLIGHT, 0);
        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[marked_tab]);
        host.arm(0, &[marked_tab], IMAGE);
        host.put_u64(STRIPE, IMAGE + K_STRIPE_RVA);
        host.put_u32(STRIPE + 0x13C, K_STRIPE_COLOUR);
        host.put_u32(OUT, STRIPE_NATIVE);
        tint.on_colour(&mut host, STRIPE, OUT);
        assert_eq!(host.mem_u32(OUT), Some(convert(TAB_HIGHLIGHT, STRIPE_NATIVE)));
        assert!(host.logs.is_empty());

        let (mut host, mut tint) = Mock::ready();
        host.put_u32(OUT, GLYPH_NATIVE);
        tint.on_colour(&mut host, IMAGE_W, OUT);
        assert_eq!(host.colour_calls, vec![(IMAGE_W, OUT)]);
        assert!(host.writes.is_empty());
        assert!(host.logs.is_empty());
        assert_eq!(host.mem_u32(OUT), Some(GLYPH_NATIVE));

        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[tab(TAB_ICON, false, u32::MAX, 0)]);
        host.arm(0, &[tab(TAB_ICON, false, u32::MAX, 0)], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
        host.put_u32(OUT, GLYPH_NATIVE);
        tint.on_colour(&mut host, IMAGE_W + 1, OUT);
        assert!(host.writes.is_empty());
        assert_eq!(host.mem_u32(OUT), Some(GLYPH_NATIVE));
    }

    #[test]
    fn on_colour_disables_on_widget_colour_and_refresh_faults() {
        let (mut host, mut tint) = Mock::ready();
        let icon_tab = tab(TAB_ICON, false, u32::MAX, 0);
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.put_u64(STRIPE, IMAGE + K_STRIPE_RVA);
        tint.on_colour(&mut host, STRIPE + 0x13C, OUT);
        assert_eq!(host.colour_calls, vec![(STRIPE + 0x13C, OUT)]);
        assert_eq!(host.logs, vec![K_WIDGET_FAULT_LOG]);
        assert!(!tint.available());
        assert!(!tint.active);

        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
        host.put_u32(OUT, GLYPH_NATIVE);
        host.put(OUT, &[0u8; 4]);
        host.mem.remove(&OUT);
        host.write_fail.insert(OUT);
        tint.on_colour(&mut host, IMAGE_W, OUT);
        assert_eq!(host.logs, vec![K_COLOUR_FAULT_LOG]);
        assert!(!tint.available());
        assert!(!tint.active);

        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
        host.put_u32(OUT, GLYPH_NATIVE);
        host.put(OUT, &[0u8; 4]);
        host.mem.remove(&OUT);
        host.colour_calls.clear();
        host.reads.clear();
        tint.on_colour(&mut host, IMAGE_W, OUT);
        assert_eq!(host.colour_calls, vec![(IMAGE_W, OUT)]);
        assert_eq!(host.logs, vec![K_COLOUR_FAULT_LOG]);
        assert!(host.writes.is_empty());
        assert!(!tint.available());
    }

    #[test]
    fn on_picture_change_marks_dirty_and_refreshes_stripe() {
        let (mut host, mut tint) = Mock::ready();
        let icon_tab = tab(TAB_ICON, false, 0x9999, 0);
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
        host.put_u32(STRIPE + 0x13C, K_STRIPE_COLOUR);
        host.invalidate_calls.clear();
        tint.on_picture_change(&mut host, IMAGE_W, 0x2);
        assert_eq!(
            host.invalidate_calls,
            vec![(IMAGE_W, 0x2 | K_COLOUR_DIRTY), (STRIPE, K_COLOUR_DIRTY)]
        );
        assert!(host.logs.is_empty());
        assert!(tint.available());

        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u64(IMAGE_W, IMAGE + K_STRIPE_RVA);
        host.invalidate_calls.clear();
        tint.on_picture_change(&mut host, IMAGE_W, 0);
        assert_eq!(host.invalidate_calls, vec![(IMAGE_W, 0)]);
        assert!(host.logs.is_empty());
        assert!(tint.available());

        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W, IMAGE + K_IMAGE_RVA);
        host.put_u32(IMAGE_W + 0x13C, K_GLYPH_COLOUR);
        host.invalidate_fail.insert(STRIPE);
        host.invalidate_calls.clear();
        tint.on_picture_change(&mut host, IMAGE_W, 0);
        assert_eq!(
            host.invalidate_calls,
            vec![(IMAGE_W, K_COLOUR_DIRTY), (STRIPE, K_COLOUR_DIRTY)]
        );
        assert_eq!(host.logs, vec![K_REFRESH_FAULT_LOG]);
        assert!(!tint.available());
        assert!(!tint.active);

        let mut fresh_host = Mock::new();
        let mut fresh = MapTint::new();
        fresh.on_picture_change(&mut fresh_host, IMAGE_W, 0x4);
        assert_eq!(fresh_host.invalidate_calls, vec![(IMAGE_W, 0x4)]);
    }

    #[test]
    fn find_requires_matching_slot_tags_and_picture() {
        let icon_tab = tab(TAB_ICON, false, 0x4444, 0x0000_0000_0000_1234);
        let (mut host, mut tint) = Mock::ready();
        tint.open(1, &[icon_tab]);
        host.arm(1, &[icon_tab], IMAGE);
        host.put_u64(IMAGE_W + 0x198, 0x1234);
        let view = tint.current.clone().unwrap();
        host.reads.clear();
        let hit = tint.find(&mut host, &view, IMAGE_W, true);
        assert_eq!(
            hit,
            Hit {
                stripe: STRIPE,
                icon: TAB_ICON,
                highlight: u32::MAX
            }
        );
        let hit = tint.find(&mut host, &view, STRIPE, false);
        assert_eq!(
            hit,
            Hit {
                stripe: STRIPE,
                icon: TAB_ICON,
                highlight: u32::MAX
            }
        );

        let marked = tab(TAB_ICON, true, TAB_HIGHLIGHT, 0x1234);
        let (mut host, mut tint) = Mock::ready();
        tint.open(1, &[marked]);
        host.arm(1, &[marked], IMAGE);
        host.put_u64(IMAGE_W + 0x198, 0x1234);
        let view = tint.current.clone().unwrap();
        let hit = tint.find(&mut host, &view, STRIPE, false);
        assert_eq!(hit.highlight, TAB_HIGHLIGHT);

        host.put_u64(IMAGE_W + 0x198, 0x1235);
        assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());

        let mut literal = marked;
        literal.picture = 0x1234;
        let (mut host, mut tint) = Mock::ready();
        tint.open(1, &[literal]);
        host.arm(1, &[literal], IMAGE);
        host.put_u64(IMAGE_W + 0x198, 0x0000_0000_0000_1234);
        let view = tint.current.clone().unwrap();
        let hit = tint.find(&mut host, &view, STRIPE, false);
        assert_eq!(hit.highlight, TAB_HIGHLIGHT);

        host.put_u64(IMAGE_W + 0x198, 0);
        assert_eq!(tint.find(&mut host, &view, STRIPE, false).stripe, STRIPE);

        host.put_u64(ROWS + 8, 0);
        assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());

        host.put_u64(ROWS + 8, ROW);
        host.put_u64(ROW + 0x70, 0);
        let hit = tint.find(&mut host, &view, STRIPE, false);
        assert_eq!(hit, Hit::default());
    }

    #[test]
    fn find_disables_on_hierarchy_faults() {
        let icon_tab = tab(TAB_ICON, false, 0x4444, 0);
        let breakers: Vec<Box<dyn Fn(&mut Mock)>> = vec![
            Box::new(|h| {
                h.mem.remove(&(ROW + 0x70));
            }),
            Box::new(|h| {
                h.panel_faults.insert(LIST);
            }),
            Box::new(|h| {
                h.mem.remove(&(LIST + 0x16C));
            }),
            Box::new(|h| {
                h.mem.remove(&(ROWS + 7));
            }),
            Box::new(|h| {
                h.mem.remove(&(ROW + 0x170));
            }),
        ];
        for (idx, breaker) in breakers.iter().enumerate() {
            let (mut host, mut tint) = Mock::ready();
            tint.open(0, &[icon_tab]);
            host.arm(0, &[icon_tab], IMAGE);
            let view = tint.current.clone().unwrap();
            breaker(&mut host);
            assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());
            assert_eq!(host.logs, vec![K_HIERARCHY_FAULT_LOG], "breaker {idx}");
            assert!(!tint.available(), "breaker {idx}");
            assert!(!tint.active, "breaker {idx}");
        }

        let (mut host, mut tint) = Mock::ready();
        tint.open(0, &[icon_tab]);
        host.arm(0, &[icon_tab], IMAGE);
        host.panel_mismatch.insert(LIST);
        let view = tint.current.clone().unwrap();
        assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());
        assert!(host.logs.is_empty());
        assert!(tint.available());

        let (mut host, mut tint) = Mock::ready();
        tint.open(4, &[icon_tab]);
        host.arm(4, &[icon_tab], IMAGE);
        host.put_u32(ROW + 0x16C, 4);
        let view = tint.current.clone().unwrap();
        assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());
        assert!(host.logs.is_empty());

        let (mut host, mut tint) = Mock::ready();
        tint.open(4, &[icon_tab]);
        host.arm(4, &[icon_tab], IMAGE);
        host.put_u32(ROW + 0x16C, 6);
        let view = tint.current.clone().unwrap();
        assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());
        assert!(host.logs.is_empty());

        let (mut host, mut tint) = Mock::ready();
        tint.open(4, &[icon_tab]);
        host.arm(4, &[icon_tab], IMAGE);
        host.put_u64(PARTS, IMAGE_W);
        let view = tint.current.clone().unwrap();
        assert_eq!(tint.find(&mut host, &view, STRIPE, false), Hit::default());
        assert!(host.logs.is_empty());
        assert!(tint.available());
    }
}
