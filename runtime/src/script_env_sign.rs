use crate::signtext::{self, Item, Short, State};

pub const K_SLOT: u32 = 0x0DE0_15EA;
pub const K_ITEMS: u32 = 0x0AB8_3EB8;
pub const K_ITEM_BASE: u32 = 0x0AB8_3EC0;
pub const K_TEXT_TRAIT: u32 = 0x48;
pub const K_STICKER_TRAIT: u32 = 0x64;
pub const K_LOOK_COMP_RVA: u32 = crate::vehicle_shop::K_LOOK_COMP.rva;
pub const K_OBJECT_FROM_REF_RVA: u32 = crate::vehicle_shop::K_OBJECT_FROM_REF.rva;
pub const K_BUILD: u32 = crate::vehicle_shop::K_BUILD;

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn does_entity_exist(&mut self, vehicle: u64) -> bool;
    fn is_entity_a_vehicle(&mut self, vehicle: u64) -> bool;
    fn head_matches(&mut self, base: u64, rva: u32) -> bool;
    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)>;
    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool;
    fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool;
    fn plausible_ptr(&mut self, value: u64) -> bool;
    fn in_slot(&mut self, vehicle: u64) -> u32;
    fn fit(&mut self, vehicle: u64, item: u32);
    fn take_off(&mut self, vehicle: u64, item: u32);
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: String);
}

fn read_u32<H: Host>(host: &mut H, at: u64) -> Option<u32> {
    let mut b = [0u8; 4];
    if !host.read_bytes(at, &mut b) {
        return None;
    }
    Some(u32::from_le_bytes(b))
}

fn read_u64<H: Host>(host: &mut H, at: u64) -> Option<u64> {
    let mut b = [0u8; 8];
    if !host.read_bytes(at, &mut b) {
        return None;
    }
    Some(u64::from_le_bytes(b))
}

fn read_short<H: Host>(host: &mut H, at: u64) -> Option<Short> {
    let mut raw = [0u8; 16];
    if !host.read_bytes(at, &mut raw) {
        return None;
    }
    Some(Short { raw })
}

fn read_item<H: Host>(host: &mut H, at: u64, item: &mut Item) -> bool {
    let mut valid = [0u8; 1];
    if !host.read_bytes(at.wrapping_add(0x19), &mut valid) || valid[0] != 1 {
        return false;
    }
    let Some(hash) = read_u32(host, at.wrapping_add(0x20)) else {
        return false;
    };
    let Some(count) = read_u32(host, at.wrapping_add(0x2C)) else {
        return false;
    };
    let Some(components) = read_u64(host, at.wrapping_add(0x30)) else {
        return false;
    };
    let Some(traits) = read_u64(host, at.wrapping_add(0x50)) else {
        return false;
    };
    let mut flags = [0u8; 2];
    if !host.read_bytes(at.wrapping_add(0x70), &mut flags) {
        return false;
    }
    if count > 64
        || count <= u32::from(flags[0])
        || !host.plausible_ptr(components)
        || traits < 0x10000
    {
        return false;
    }
    let mut found: Vec<(u64, Short)> = Vec::new();
    let mut i = 0u32;
    while i + u32::from(flags[0]) < count {
        let Some(trait_id) = read_u32(
            host,
            traits.wrapping_add(4 * (u64::from(flags[1]) + u64::from(i))),
        ) else {
            return false;
        };
        if trait_id != K_TEXT_TRAIT && trait_id != K_STICKER_TRAIT {
            i += 1;
            continue;
        }
        let Some(component) = read_u64(
            host,
            components.wrapping_add(8 * (u64::from(flags[0]) + u64::from(i))),
        ) else {
            return false;
        };
        if !host.plausible_ptr(component) {
            return false;
        }
        let Some(record) = read_u64(host, component.wrapping_add(0x10)) else {
            return false;
        };
        if !host.plausible_ptr(record) {
            return false;
        }
        let end = if trait_id == K_TEXT_TRAIT { 0x10 } else { 0x30 };
        let mut off = 0x10u64;
        while off <= end {
            let Some(s) = read_short(host, record.wrapping_add(off)) else {
                return false;
            };
            if s.inlined() {
                found.push((record.wrapping_add(off), s));
            }
            off += 0x10;
        }
        i += 1;
    }
    if found.is_empty() {
        return false;
    }
    let mut text = found[0].1;
    for f in &found {
        if f.1.text().len() > text.text().len() {
            text = f.1;
        }
    }
    item.hash = hash;
    item.own = text;
    item.text = text.text();
    item.strings.clear();
    for f in &found {
        if f.1 == item.own {
            item.strings.push(f.0 as usize);
        }
    }
    true
}

pub fn look<H: Host>(host: &mut H, state: &mut State, base: u64) -> bool {
    if state.looked {
        return !state.items.is_empty();
    }
    let Some(list) = read_u64(host, base.wrapping_add(u64::from(K_ITEMS))) else {
        return false;
    };
    let Some(heap) = read_u64(host, base.wrapping_add(u64::from(K_ITEM_BASE))) else {
        return false;
    };
    if !host.plausible_ptr(list) || heap == 0 {
        return false;
    }
    let Some(count) = read_u32(host, list.wrapping_add(0x14)) else {
        return false;
    };
    let Some(offsets) = read_u64(host, list.wrapping_add(0x18)) else {
        return false;
    };
    if count == 0 || count > 200_000 {
        return false;
    }
    let mut raw = vec![0u8; 4 * count as usize];
    if !host.read_bytes(offsets, &mut raw) {
        return false;
    }
    state.looked = true;
    for chunk in raw.chunks_exact(4) {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if off == 0 {
            continue;
        }
        let Some(meta) = read_u64(host, heap.wrapping_add(u64::from(off)).wrapping_add(0x10)) else {
            continue;
        };
        if !host.plausible_ptr(meta) {
            continue;
        }
        let Some(slot) = read_u32(host, meta.wrapping_add(0x0C)) else {
            continue;
        };
        if slot == K_SLOT {
            let mut item = Item::default();
            if read_item(host, heap.wrapping_add(u64::from(off)), &mut item) {
                state.items.push(item);
            }
        }
    }
    host.log(format!(
        "signs: {} numbers in the game's list",
        state.items.len()
    ));
    !state.items.is_empty()
}

fn write_short<H: Host>(host: &mut H, at: u64, value: &Short) -> bool {
    if !host.write_bytes(at, &value.raw) {
        return false;
    }
    let mut now = [0u8; 16];
    if !host.read_bytes(at, &mut now) {
        return false;
    }
    now == value.raw
}

fn set_text<H: Host>(host: &mut H, item: &mut Item, value: Short) -> bool {
    for &at in &item.strings {
        if !write_short(host, at as u64, &value) {
            return false;
        }
    }
    item.text = value.text();
    true
}

fn borrow<H: Host>(host: &mut H, state: &mut State, text: &[u8], now: u64) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut best_used = 0u64;
    for i in 0..state.items.len() {
        if state.items[i].text == text {
            state.items[i].used = now;
            return Some(i);
        }
        let worn = state
            .worn
            .iter()
            .any(|&(_, h)| h == state.items[i].hash);
        if !worn && (best.is_none() || state.items[i].used < best_used) {
            best = Some(i);
            best_used = state.items[i].used;
        }
    }
    let idx = best?;
    if !set_text(host, &mut state.items[idx], Short::of(text)) {
        return None;
    }
    state.items[idx].used = now;
    Some(idx)
}

fn has_mods<H: Host>(host: &mut H, base: u64, vehicle: u64) -> bool {
    if !host.head_matches(base, K_LOOK_COMP_RVA)
        || !host.head_matches(base, K_OBJECT_FROM_REF_RVA)
        || host.vehicle_object(vehicle).is_none()
    {
        return false;
    }
    let Some((_object, id)) = host.vehicle_object(vehicle) else {
        return false;
    };
    let addr = base.wrapping_add(u64::from(K_LOOK_COMP_RVA));
    host.call_look_comp(addr, id).map(|p| p >= 0x10000).unwrap_or(false)
}

pub fn in_slot<H: Host>(host: &mut H, vehicle: u64) -> u32 {
    let item = host.in_slot(vehicle);
    if item == K_SLOT || item == 0xFFFF_FFFF {
        0
    } else {
        item
    }
}

pub fn vehicle_sign<H: Host>(
    state: &mut State,
    host: &mut H,
    vehicle: u64,
    text: &str,
    actual: &mut String,
) -> bool {
    let base = host.game_base();
    if base == 0
        || host.game_version() != K_BUILD
        || vehicle == 0
        || !host.does_entity_exist(vehicle)
        || !host.is_entity_a_vehicle(vehicle)
        || !has_mods(host, base, vehicle)
        || !look(host, state, base)
    {
        return false;
    }
    let fitted = in_slot(host, vehicle);
    if text.is_empty() {
        for item in &state.items {
            if fitted != 0 && item.hash == fitted {
                *actual = String::from_utf8_lossy(&item.text).into_owned();
            }
        }
        return !actual.is_empty();
    }
    let mut wanted = text.as_bytes().to_vec();
    if !signtext::normalize(&mut wanted) {
        return false;
    }
    for v in state.worn.clone() {
        if !host.does_entity_exist(v.0 as u64) {
            state.drop_worn(|w| w == v.0);
        }
    }
    let now = host.now_ms();
    let Some(idx) = borrow(host, state, &wanted, now) else {
        return false;
    };
    let hash = state.items[idx].hash;
    state.drop_worn(|w| w as u64 == vehicle);
    state.wear(vehicle as i32, hash);
    if fitted != 0 && fitted != hash {
        host.take_off(vehicle, fitted);
    }
    if fitted != hash {
        host.fit(vehicle, hash);
    }
    *actual = String::from_utf8_lossy(&wanted).into_owned();
    true
}

pub fn reset<H: Host>(state: &mut State, host: &mut H) -> usize {
    let mut back = 0usize;
    for item in state.items.iter_mut() {
        let own = item.own.text();
        if item.text != own && set_text(host, item, item.own) {
            item.used = 0;
            back += 1;
        }
    }
    if back != 0 {
        host.log(format!("signs: {} texts put back", back));
    }
    state.worn.clear();
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x10_0000;
    const LIST: u64 = 0x20_0000;
    const HEAP: u64 = 0x30_0000;
    const OFFSETS: u64 = 0x40_0000;
    const META: u64 = 0x50_0000;
    const COMPONENTS: u64 = 0x60_0000;
    const TRAITS: u64 = 0x70_0000;
    const COMPONENT: u64 = 0x80_0000;
    const RECORD: u64 = 0x90_0000;
    const ITEM: u64 = HEAP + 0x100;
    const STRING_AT: u64 = RECORD + 0x10;
    const HASH: u32 = 0x1122_3344;
    const VEHICLE: u64 = 0x5000;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        plausible: BTreeSet<u64>,
        now: u64,
        fitted: u32,
        fits: Vec<(u64, u32)>,
        take_offs: Vec<(u64, u32)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            let mut m = Mock {
                mem: BTreeMap::new(),
                plausible: BTreeSet::new(),
                now: 500,
                fitted: 0,
                fits: Vec::new(),
                take_offs: Vec::new(),
                logs: Vec::new(),
            };
            m.put_u64(BASE + u64::from(K_ITEMS), LIST);
            m.put_u64(BASE + u64::from(K_ITEM_BASE), HEAP);
            m.put_u32(LIST + 0x14, 1);
            m.put_u64(LIST + 0x18, OFFSETS);
            m.put_u32(OFFSETS, 0x100);
            m.put_u64(HEAP + 0x110, META);
            m.put_u32(META + 0x0C, K_SLOT);
            m.put(ITEM + 0x19, &[1]);
            m.put_u32(ITEM + 0x20, HASH);
            m.put_u32(ITEM + 0x2C, 1);
            m.put_u64(ITEM + 0x30, COMPONENTS);
            m.put_u64(ITEM + 0x50, TRAITS);
            m.put(ITEM + 0x70, &[0, 0]);
            m.put_u32(TRAITS, K_TEXT_TRAIT);
            m.put_u64(COMPONENTS, COMPONENT);
            m.put_u64(COMPONENT + 0x10, RECORD);
            m.put(STRING_AT, &Short::of(b"AB").raw);
            for p in [LIST, META, COMPONENTS, COMPONENT, RECORD] {
                m.plausible.insert(p);
            }
            m
        }

        fn put(&mut self, at: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(at + i as u64, *b);
            }
        }

        fn put_u32(&mut self, at: u64, value: u32) {
            self.put(at, &value.to_le_bytes());
        }

        fn put_u64(&mut self, at: u64, value: u64) {
            self.put(at, &value.to_le_bytes());
        }

        fn string_at(&self, at: u64) -> Short {
            let mut raw = [0u8; 16];
            for i in 0..16 {
                raw[i] = self.mem.get(&(at + i as u64)).copied().unwrap_or(0);
            }
            Short { raw }
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            BASE
        }
        fn game_version(&mut self) -> u32 {
            K_BUILD
        }
        fn does_entity_exist(&mut self, vehicle: u64) -> bool {
            vehicle == VEHICLE
        }
        fn is_entity_a_vehicle(&mut self, vehicle: u64) -> bool {
            vehicle == VEHICLE
        }
        fn head_matches(&mut self, _base: u64, _rva: u32) -> bool {
            true
        }
        fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)> {
            if vehicle == VEHICLE {
                Some((0x1234, 7))
            } else {
                None
            }
        }
        fn call_look_comp(&mut self, _addr: u64, _id: u32) -> Option<u64> {
            Some(0x10000)
        }
        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&(at + i as u64)) else {
                    return false;
                };
                out[i] = *b;
            }
            true
        }
        fn write_bytes(&mut self, at: u64, data: &[u8]) -> bool {
            self.put(at, data);
            true
        }
        fn plausible_ptr(&mut self, value: u64) -> bool {
            self.plausible.contains(&value)
        }
        fn in_slot(&mut self, _vehicle: u64) -> u32 {
            self.fitted
        }
        fn fit(&mut self, vehicle: u64, item: u32) {
            self.fits.push((vehicle, item));
        }
        fn take_off(&mut self, vehicle: u64, item: u32) {
            self.take_offs.push((vehicle, item));
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn look_reads_items_once_and_logs_the_count() {
        let mut h = Mock::new();
        let mut st = State::new();
        assert!(look(&mut h, &mut st, BASE));
        assert!(st.looked);
        assert_eq!(st.items.len(), 1);
        assert_eq!(st.items[0].hash, HASH);
        assert_eq!(st.items[0].own, Short::of(b"AB"));
        assert_eq!(st.items[0].text, b"AB");
        assert_eq!(st.items[0].strings, vec![STRING_AT as usize]);
        assert_eq!(h.logs, vec!["signs: 1 numbers in the game's list"]);
        assert!(look(&mut h, &mut st, BASE));
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn sign_empty_text_reads_fitted_item_and_missing_item_returns_false() {
        let mut h = Mock::new();
        let mut st = State::new();
        h.fitted = HASH;
        let mut actual = String::new();
        assert!(vehicle_sign(&mut st, &mut h, VEHICLE, "", &mut actual));
        assert_eq!(actual, "AB");
        h.fitted = 0x99;
        let mut actual = String::new();
        assert!(!vehicle_sign(&mut st, &mut h, VEHICLE, "", &mut actual));
        assert!(actual.is_empty());
    }

    #[test]
    fn sign_write_normalizes_borrows_writes_memory_and_fits_item() {
        let mut h = Mock::new();
        let mut st = State::new();
        h.fitted = 0x99;
        let mut actual = String::new();
        assert!(vehicle_sign(&mut st, &mut h, VEHICLE, "ab1", &mut actual));
        assert_eq!(actual, "AB1");
        assert_eq!(h.string_at(STRING_AT), Short::of(b"AB1"));
        assert_eq!(h.take_offs, vec![(VEHICLE, 0x99)]);
        assert_eq!(h.fits, vec![(VEHICLE, HASH)]);
        assert_eq!(st.worn, vec![(VEHICLE as i32, HASH)]);
        assert_eq!(st.items[0].text, b"AB1");
        assert_eq!(st.items[0].used, 500);

        h.fitted = HASH;
        let mut actual = String::new();
        assert!(vehicle_sign(&mut st, &mut h, VEHICLE, "AB1", &mut actual));
        assert_eq!(actual, "AB1");
        assert_eq!(h.fits, vec![(VEHICLE, HASH)]);
        assert_eq!(h.take_offs, vec![(VEHICLE, 0x99)]);
    }

    #[test]
    fn reset_writes_every_borrowed_text_back_and_logs_once() {
        let mut h = Mock::new();
        let mut st = State::new();
        let mut actual = String::new();
        assert!(vehicle_sign(&mut st, &mut h, VEHICLE, "AB1", &mut actual));
        assert_eq!(h.string_at(STRING_AT), Short::of(b"AB1"));
        assert_eq!(reset(&mut st, &mut h), 1);
        assert_eq!(h.string_at(STRING_AT), Short::of(b"AB"));
        assert_eq!(st.items[0].text, b"AB");
        assert_eq!(st.items[0].used, 0);
        assert!(st.worn.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "signs: 1 numbers in the game's list",
                "signs: 1 texts put back"
            ]
        );
        assert_eq!(reset(&mut st, &mut h), 0);
        assert_eq!(h.logs.len(), 2);
    }

    #[test]
    fn sign_rejects_bad_text_and_unavailable_vehicle_paths() {
        let mut h = Mock::new();
        let mut st = State::new();
        let mut actual = String::new();
        assert!(!vehicle_sign(&mut st, &mut h, VEHICLE, "TOOLONG", &mut actual));
        assert!(!vehicle_sign(&mut st, &mut h, VEHICLE, "a_b", &mut actual));
        assert!(h.fits.is_empty());
        assert!(!vehicle_sign(&mut st, &mut h, VEHICLE + 1, "AB", &mut actual));
        assert!(!vehicle_sign(&mut st, &mut h, 0, "AB", &mut actual));
        let mut st2 = State::new();
        h.fitted = HASH;
        let mut actual = String::new();
        assert!(vehicle_sign(&mut st2, &mut h, VEHICLE, "", &mut actual));
        assert_eq!(actual, "AB");
    }
}
