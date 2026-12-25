use std::collections::BTreeMap;

pub const K_POOL_TABLE: u64 = 0xABBE7C0;
pub const K_IS_MODEL_A_VEHICLE: u64 = 0xD21824F5CAB09D98;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyPath {
    pub depth: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PoolModel {
    pub key: u64,
    pub name_hash: u32,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoolScan {
    pub models: Vec<PoolModel>,
    pub used: i32,
    pub valid: i32,
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn model_info_of(&mut self, index: u32) -> u64;
    fn resolve_entity(&mut self, entity: u64) -> u64;
    fn model_of(&mut self, entity: u64) -> u64;
    fn is_model_a_vehicle(&mut self, model: u64) -> bool;
    fn log(&mut self, line: String);
}

pub fn plausible_ptr(v: u64) -> bool {
    v > 0x10000 && v < 0x7FFF_FFFF_FFFF && (v & 7) == 0
}

fn pool_header<H: Host>(host: &mut H, ty: i32) -> Option<(u64, u32, u32, u64, u32)> {
    let base = host.game_base();
    if base == 0 {
        return None;
    }
    let slot = base
        .wrapping_add(K_POOL_TABLE)
        .wrapping_add(8u64.wrapping_mul((ty & 0x1F) as u64));
    let pool = host.read_u64(slot)?;
    if pool == 0 {
        return None;
    }
    let entries = host.read_u64(pool)?;
    let item = host.read_u32(pool.wrapping_add(8))?;
    let used_count = host.read_u32(pool.wrapping_add(0x10))?;
    let flags_ptr = host.read_u64(pool.wrapping_add(0x28))?;
    let mask = host.read_u32(pool.wrapping_add(0x30))?;
    if entries == 0 || item == 0 || flags_ptr == 0 {
        return None;
    }
    Some((entries, item, used_count, flags_ptr, mask))
}

pub fn pool_models<H: Host>(host: &mut H, ty: i32, max_slots: i32, key_path: KeyPath) -> PoolScan {
    let mut out: Vec<PoolModel> = Vec::new();
    let mut used = 0i32;
    let mut valid = 0i32;
    let (entries, item, used_count, flags_ptr, mask) = match pool_header(host, ty) {
        Some(h) => h,
        None => {
            return PoolScan {
                models: out,
                used,
                valid,
            }
        }
    };
    used = used_count as i32;
    let mut i = 0i32;
    while i < max_slots && valid < used {
        let fl = match host.read_u32(flags_ptr.wrapping_add(4u64.wrapping_mul(i as u64))) {
            Some(v) => v,
            None => break,
        };
        if mask == 0 || (fl & mask) != mask {
            i += 1;
            continue;
        }
        let e = entries.wrapping_add((i as u64).wrapping_mul(item as u64));
        let et = match host.read_u32(e.wrapping_add(0x30)) {
            Some(v) => v,
            None => {
                i += 1;
                continue;
            }
        };
        if (et & 0xFF) != ty as u32 {
            i += 1;
            continue;
        }
        valid += 1;
        let mut mi = 0u64;
        if let Some(dynp) = host.read_u64(e.wrapping_add(0x20)) {
            if dynp != 0 {
                if let Some(idx) = host.read_u32(dynp.wrapping_add(0x5C)) {
                    mi = host.model_info_of(idx);
                }
            }
        }
        let mut nh = 0u32;
        let mut key = 0u64;
        let mut have_mi = false;
        if mi != 0 {
            if let Some(k) = host.read_u64(mi.wrapping_add(0x60)) {
                key = k;
                if let Some(n) = host.read_u32(mi.wrapping_add(0x68)) {
                    nh = n;
                    have_mi = true;
                }
            }
        }
        if !have_mi || key == 0 {
            let mut p1 = 0u64;
            let mut p2 = 0u64;
            key = 0;
            let ok = match key_path.depth {
                1 => match host.read_u64(e.wrapping_add(key_path.a as u64)) {
                    Some(k) => {
                        key = k;
                        true
                    }
                    None => false,
                },
                2 => {
                    if let Some(v) = host.read_u64(e.wrapping_add(key_path.a as u64)) {
                        p1 = v;
                        plausible_ptr(p1)
                            && match host.read_u64(p1.wrapping_add(key_path.b as u64)) {
                                Some(k) => {
                                    key = k;
                                    true
                                }
                                None => false,
                            }
                    } else {
                        false
                    }
                }
                3 => {
                    if let Some(v) = host.read_u64(e.wrapping_add(key_path.a as u64)) {
                        p1 = v;
                        plausible_ptr(p1)
                            && match host.read_u64(p1.wrapping_add(key_path.b as u64)) {
                                Some(v2) => {
                                    p2 = v2;
                                    plausible_ptr(p2)
                                        && match host.read_u64(p2.wrapping_add(key_path.c as u64)) {
                                            Some(k) => {
                                                key = k;
                                                true
                                            }
                                            None => false,
                                        }
                                }
                                None => false,
                            }
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if !ok || key == 0 {
                i += 1;
                continue;
            }
        }
        let mut seen = false;
        for m in out.iter_mut() {
            if m.key == key {
                m.count += 1;
                seen = true;
            }
        }
        if !seen {
            out.push(PoolModel {
                key,
                name_hash: nh,
                count: 1,
            });
        }
        i += 1;
    }
    PoolScan {
        models: out,
        used,
        valid,
    }
}

pub fn pool_entries<H: Host>(host: &mut H, ty: i32, max_slots: i32) -> Vec<u64> {
    let mut out = Vec::new();
    let (entries, item, used_count, flags_ptr, mask) = match pool_header(host, ty) {
        Some(h) => h,
        None => return out,
    };
    let mut i = 0i32;
    while i < max_slots && (out.len() as u64) < u64::from(used_count) {
        let fl = match host.read_u32(flags_ptr.wrapping_add(4u64.wrapping_mul(i as u64))) {
            Some(v) => v,
            None => break,
        };
        if mask == 0 || (fl & mask) != mask {
            i += 1;
            continue;
        }
        let e = entries.wrapping_add((i as u64).wrapping_mul(item as u64));
        let et = match host.read_u32(e.wrapping_add(0x30)) {
            Some(v) => v,
            None => {
                i += 1;
                continue;
            }
        };
        if (et & 0xFF) != ty as u32 {
            i += 1;
            continue;
        }
        out.push(e);
        i += 1;
    }
    out
}

pub fn model_key_of<H: Host>(host: &mut H, entity: u64) -> u64 {
    let e = host.resolve_entity(entity);
    if e == 0 {
        return 0;
    }
    let dyn_ptr = match host.read_u64(e.wrapping_add(0x20)) {
        Some(v) if v != 0 => v,
        _ => return 0,
    };
    let idx = match host.read_u32(dyn_ptr.wrapping_add(0x5C)) {
        Some(v) => v,
        None => return 0,
    };
    let mi = host.model_info_of(idx);
    if mi == 0 {
        return 0;
    }
    host.read_u64(mi.wrapping_add(0x60)).unwrap_or(0)
}

pub fn model_name_hash_of<H: Host>(host: &mut H, entity: u64) -> u32 {
    let e = host.resolve_entity(entity);
    if e == 0 {
        return 0;
    }
    let dyn_ptr = match host.read_u64(e.wrapping_add(0x20)) {
        Some(v) if v != 0 => v,
        _ => return 0,
    };
    let idx = match host.read_u32(dyn_ptr.wrapping_add(0x5C)) {
        Some(v) => v,
        None => return 0,
    };
    let mi = host.model_info_of(idx);
    if mi == 0 {
        return 0;
    }
    host.read_u32(mi.wrapping_add(0x68)).unwrap_or(0)
}

pub fn vehicle_model_of<H: Host>(host: &mut H, veh: u64, report_fallback: bool) -> u64 {
    let by_native = host.model_of(veh);
    if by_native != 0 && host.is_model_a_vehicle(by_native) {
        return by_native;
    }
    let by_reader = model_key_of(host, veh);
    if report_fallback {
        host.log(format!(
            "vehicle model: GET_ENTITY_MODEL gave 0x{:016X} (not a vehicle model), the entity reader 0x{:016X}",
            by_native, by_reader
        ));
    }
    if by_reader != 0 {
        by_reader
    } else {
        by_native
    }
}

pub fn scan_for_key<H: Host>(host: &mut H, e: u64, key: u64, what: &str, key_path: &mut KeyPath) {
    let mut found = 0i32;
    host.log(format!("keyscan {}: entity at {:016X}", what, e));
    let mut o = 0i32;
    while o < 0x60 {
        let v = host.read_u64(e.wrapping_add(o as u64)).unwrap_or(0);
        host.log(format!(
            "keyscan {}:   +0x{:02X} = 0x{:016X}",
            what, o, v
        ));
        o += 8;
    }
    let mut a = 0i32;
    while a < 0x400 && found < 24 {
        let v1 = match host.read_u64(e.wrapping_add(a as u64)) {
            Some(v) => v,
            None => break,
        };
        if v1 == key {
            host.log(format!("keyscan {}: key at +0x{:X}", what, a));
            if found == 0 {
                *key_path = KeyPath {
                    depth: 1,
                    a,
                    b: 0,
                    c: 0,
                };
            }
            found += 1;
        }
        if !plausible_ptr(v1) {
            a += 8;
            continue;
        }
        let mut b = 0i32;
        while b < 0x400 && found < 24 {
            let v2 = match host.read_u64(v1.wrapping_add(b as u64)) {
                Some(v) => v,
                None => break,
            };
            if v2 == key {
                host.log(format!(
                    "keyscan {}: key at [+0x{:X}]+0x{:X}",
                    what, a, b
                ));
                if found == 0 {
                    *key_path = KeyPath {
                        depth: 2,
                        a,
                        b,
                        c: 0,
                    };
                }
                found += 1;
            }
            if !plausible_ptr(v2) || a >= 0x200 {
                b += 8;
                continue;
            }
            let mut c = 0i32;
            while c < 0x200 && found < 24 {
                let v3 = match host.read_u64(v2.wrapping_add(c as u64)) {
                    Some(v) => v,
                    None => break,
                };
                if v3 == key {
                    host.log(format!(
                        "keyscan {}: key at [[+0x{:X}]+0x{:X}]+0x{:X}",
                        what, a, b, c
                    ));
                    if found == 0 {
                        *key_path = KeyPath {
                            depth: 3,
                            a,
                            b,
                            c,
                        };
                    }
                    found += 1;
                }
                c += 8;
            }
            b += 8;
        }
        a += 8;
    }
    host.log(format!("keyscan {}: {} paths", what, found));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        base: u64,
        u64s: BTreeMap<u64, u64>,
        u32s: BTreeMap<u64, u32>,
        mi: BTreeMap<u32, u64>,
        resolved: BTreeMap<u64, u64>,
        models: BTreeMap<u64, u64>,
        vehicles: BTreeMap<u64, bool>,
        model_calls: Vec<u64>,
        vehicle_calls: Vec<u64>,
        read_u64_calls: Vec<u64>,
        read_u32_calls: Vec<u64>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                base: 0x100000,
                u64s: BTreeMap::new(),
                u32s: BTreeMap::new(),
                mi: BTreeMap::new(),
                resolved: BTreeMap::new(),
                models: BTreeMap::new(),
                vehicles: BTreeMap::new(),
                model_calls: Vec::new(),
                vehicle_calls: Vec::new(),
                read_u64_calls: Vec::new(),
                read_u32_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }
        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.read_u64_calls.push(addr);
            self.u64s.get(&addr).copied()
        }
        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.read_u32_calls.push(addr);
            self.u32s.get(&addr).copied()
        }
        fn model_info_of(&mut self, index: u32) -> u64 {
            self.mi.get(&index).copied().unwrap_or(0)
        }
        fn resolve_entity(&mut self, entity: u64) -> u64 {
            self.resolved.get(&entity).copied().unwrap_or(0)
        }
        fn model_of(&mut self, entity: u64) -> u64 {
            self.model_calls.push(entity);
            self.models.get(&entity).copied().unwrap_or(0)
        }
        fn is_model_a_vehicle(&mut self, model: u64) -> bool {
            self.vehicle_calls.push(model);
            self.vehicles.get(&model).copied().unwrap_or(false)
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn fill(h: &mut Mock, base: u64, len: u64) {
        let mut a = 0;
        while a < len {
            h.u64s.entry(base + a).or_insert(0);
            a += 8;
        }
    }

    fn fixture(h: &mut Mock, ty: i32) -> (u64, u64) {
        let pool_addr = 0x200000u64;
        let entries = 0x300000u64;
        let flags = 0x400000u64;
        let item = 0x100u32;
        let table = h.base + K_POOL_TABLE + 8 * (ty & 0x1F) as u64;
        h.u64s.insert(table, pool_addr);
        h.u64s.insert(pool_addr, entries);
        h.u32s.insert(pool_addr + 8, item);
        h.u64s.insert(pool_addr + 0x28, flags);
        h.u32s.insert(pool_addr + 0x30, 0x4);
        (entries, flags)
    }

    fn slot(h: &mut Mock, entries: u64, flags: u64, i: u64, ty: u32, valid: bool, dynp: u64) -> u64 {
        if valid {
            h.u32s.insert(flags + 4 * i, 0x4);
        }
        let e = entries + i * 0x100;
        h.u32s.insert(e + 0x30, ty | 0xAA00);
        if dynp != 0 {
            h.u64s.insert(e + 0x20, dynp);
        }
        e
    }

    #[test]
    fn plausible_ptr_checks_range_and_alignment() {
        assert!(!plausible_ptr(0));
        assert!(!plausible_ptr(0x10000));
        assert!(!plausible_ptr(0x10001));
        assert!(plausible_ptr(0x10008));
        assert!(plausible_ptr(0x7FFF_FFFF_FFF8));
        assert!(!plausible_ptr(0x8000_0000_0000));
        assert!(!plausible_ptr(0x10004));
    }

    #[test]
    fn pool_models_reads_headers_filters_counts_and_falls_back() {
        let mut h = Mock::new();
        let (entries, flags) = fixture(&mut h, 2);
        let pool = 0x200000u64;
        h.u32s.insert(pool + 0x10, 6);
        h.mi.insert(11, 0x500000);
        h.u64s.insert(0x500000 + 0x60, 0xCAFE);
        h.u32s.insert(0x500000 + 0x68, 0x1234);
        h.mi.insert(12, 0);
        let _e0 = slot(&mut h, entries, flags, 0, 2, true, 0x600000);
        h.u32s.insert(0x60005C, 11);
        let _e1 = slot(&mut h, entries, flags, 1, 2, true, 0x600100);
        h.u32s.insert(0x60015C, 11);
        let e2 = slot(&mut h, entries, flags, 2, 2, true, 0);
        h.u64s.insert(e2 + 0x10, 0xBEEF);
        slot(&mut h, entries, flags, 3, 3, true, 0x600000);
        slot(&mut h, entries, flags, 4, 2, true, 0x600200);
        h.u32s.insert(0x60025C, 12);
        h.u32s.remove(&(flags + 16));

        let kp = KeyPath {
            depth: 1,
            a: 0x10,
            b: 0,
            c: 0,
        };
        let scan = pool_models(&mut h, 2, 10, kp);
        assert_eq!(scan.used, 6);
        assert_eq!(scan.valid, 3);
        assert_eq!(
            scan.models,
            vec![
                PoolModel {
                    key: 0xCAFE,
                    name_hash: 0x1234,
                    count: 2,
                },
                PoolModel {
                    key: 0xBEEF,
                    name_hash: 0,
                    count: 1,
                },
            ]
        );

        let mut h2 = Mock::new();
        let (entries2, flags2) = fixture(&mut h2, 3);
        h2.u32s.insert(0x200000 + 0x10, 5);
        let e0 = slot(&mut h2, entries2, flags2, 0, 3, true, 0);
        h2.u64s.insert(e0 + 0x8, 0x800000);
        h2.u64s.insert(0x800000 + 0x18, 0x900000);
        h2.u64s.insert(0x900000 + 0x20, 0x77);
        let kp3 = KeyPath {
            depth: 3,
            a: 8,
            b: 0x18,
            c: 0x20,
        };
        let scan2 = pool_models(&mut h2, 3, 1, kp3);
        assert_eq!(scan2.valid, 1);
        assert_eq!(scan2.models.len(), 1);
        assert_eq!(scan2.models[0].key, 0x77);

        let mut h3 = Mock::new();
        assert_eq!(pool_models(&mut h3, 2, 10, kp), PoolScan::default());
        h3.base = 0;
        assert_eq!(pool_models(&mut h3, 2, 10, kp), PoolScan::default());
        let mut h4 = Mock::new();
        let (_e, _f) = fixture(&mut h4, 2);
        h4.u32s.remove(&(0x200000u64 + 8));
        assert_eq!(pool_models(&mut h4, 2, 10, kp), PoolScan::default());
    }

    #[test]
    fn pool_models_fallback_missing_key_skips_and_slot_limit() {
        let mut h = Mock::new();
        let (entries, flags) = fixture(&mut h, 2);
        h.u32s.insert(0x200000 + 0x10, 4);
        let e0 = slot(&mut h, entries, flags, 0, 2, true, 0);
        h.u64s.insert(e0 + 0x60, 0);
        let _ = e0;
        h.u64s.insert(e0 + 0x0, 0);
        let e1 = slot(&mut h, entries, flags, 1, 2, true, 0);
        h.u64s.insert(e1 + 0x0, 0);
        slot(&mut h, entries, flags, 2, 2, true, 0);
        let scan = pool_models(&mut h, 2, 1, KeyPath { depth: 1, a: 0, b: 0, c: 0 });
        assert_eq!(scan.used, 4);
        assert_eq!(scan.valid, 1);
        assert!(scan.models.is_empty());

        let mut h2 = Mock::new();
        let (entries2, flags2) = fixture(&mut h2, 2);
        h2.u32s.insert(0x200000 + 0x10, 2);
        h2.mi.insert(5, 0x500000);
        h2.u64s.insert(0x500000 + 0x60, 0);
        let e = slot(&mut h2, entries2, flags2, 0, 2, true, 0x600000);
        h2.u32s.insert(0x600000 + 0x5C, 5);
        h2.u64s.insert(e + 0x10, 0xABC);
        let scan2 = pool_models(
            &mut h2,
            2,
            10,
            KeyPath {
                depth: 1,
                a: 0x10,
                b: 0,
                c: 0,
            },
        );
        assert_eq!(scan2.valid, 1);
        assert_eq!(scan2.models[0].key, 0xABC);
        assert_eq!(scan2.models[0].name_hash, 0);
    }

    #[test]
    fn pool_entries_lists_matching_slots_and_respects_used_count() {
        let mut h = Mock::new();
        let (entries, flags) = fixture(&mut h, 3);
        h.u32s.insert(0x200000 + 0x10, 2);
        slot(&mut h, entries, flags, 0, 3, true, 0);
        slot(&mut h, entries, flags, 1, 2, true, 0);
        let e2 = slot(&mut h, entries, flags, 2, 3, true, 0);
        slot(&mut h, entries, flags, 3, 3, true, 0);
        let list = pool_entries(&mut h, 3, 10);
        assert_eq!(list, vec![entries, e2]);

        let mut h2 = Mock::new();
        assert!(pool_entries(&mut h2, 3, 10).is_empty());
        let (entries2, flags2) = fixture(&mut h2, 3);
        h2.u32s.insert(0x200000 + 0x10, 1);
        slot(&mut h2, entries2, flags2, 0, 3, true, 0);
        h2.u32s.remove(&flags2);
        assert!(pool_entries(&mut h2, 3, 10).is_empty());
    }

    #[test]
    fn model_readers_follow_entity_dynamic_model_info_path() {
        let mut h = Mock::new();
        h.resolved.insert(7, 0);
        assert_eq!(model_key_of(&mut h, 7), 0);
        h.resolved.insert(7, 0xA00000);
        assert_eq!(model_key_of(&mut h, 7), 0);
        h.u64s.insert(0xA00000 + 0x20, 0);
        assert_eq!(model_key_of(&mut h, 7), 0);
        h.u64s.insert(0xA00000 + 0x20, 0xB00000);
        assert_eq!(model_key_of(&mut h, 7), 0);
        assert_eq!(model_name_hash_of(&mut h, 7), 0);
        h.u32s.insert(0xB00000 + 0x5C, 9);
        assert_eq!(model_key_of(&mut h, 7), 0);
        h.mi.insert(9, 0xC00000);
        assert_eq!(model_key_of(&mut h, 7), 0);
        assert_eq!(model_name_hash_of(&mut h, 7), 0);
        h.u64s.insert(0xC00000 + 0x60, 0x1122_3344_5566_7788);
        h.u32s.insert(0xC00000 + 0x68, 0x99AA);
        assert_eq!(model_key_of(&mut h, 7), 0x1122_3344_5566_7788);
        assert_eq!(model_name_hash_of(&mut h, 7), 0x99AA);
    }

    #[test]
    fn vehicle_model_prefers_native_then_reader_and_logs_fallback() {
        let mut h = Mock::new();
        h.models.insert(55, 0xAAA);
        h.vehicles.insert(0xAAA, true);
        assert_eq!(vehicle_model_of(&mut h, 55, true), 0xAAA);
        assert!(h.logs.is_empty());
        assert_eq!(h.vehicle_calls, vec![0xAAA]);

        let mut h2 = Mock::new();
        h2.models.insert(55, 0xBBB);
        h2.vehicles.insert(0xBBB, false);
        h2.resolved.insert(55, 0xD00000);
        h2.u64s.insert(0xD00000 + 0x20, 0xE00000);
        h2.u32s.insert(0xE00000 + 0x5C, 4);
        h2.mi.insert(4, 0xF00000);
        h2.u64s.insert(0xF00000 + 0x60, 0xCCC);
        assert_eq!(vehicle_model_of(&mut h2, 55, true), 0xCCC);
        assert_eq!(
            h2.logs,
            vec!["vehicle model: GET_ENTITY_MODEL gave 0x0000000000000BBB (not a vehicle model), the entity reader 0x0000000000000CCC"]
        );

        let mut h3 = Mock::new();
        h3.models.insert(55, 0xDDD);
        assert_eq!(vehicle_model_of(&mut h3, 55, false), 0xDDD);
        assert!(h3.logs.is_empty());
        assert_eq!(h3.vehicle_calls, vec![0xDDD]);
        assert_eq!(
            vehicle_model_of(&mut h3, 55, true),
            0xDDD
        );
        assert_eq!(h3.logs.len(), 1);
    }

    #[test]
    fn scan_for_key_logs_entity_window_and_finds_first_path() {
        let mut h = Mock::new();
        let e = 0x1000000u64;
        let key = 0xCAFEBABEu64;
        fill(&mut h, e, 0x400);
        h.u64s.insert(e + 0x8, 0x1234_5678_9ABC_DEF0);
        h.u64s.insert(e + 0x10, key);
        h.u64s.insert(e + 0x20, 0x2000000);
        fill(&mut h, 0x2000000, 0x400);
        h.u64s.insert(0x2000000 + 0x8, 0x3000000);
        fill(&mut h, 0x3000000, 0x200);
        h.u64s.insert(0x3000000 + 0x10, key);
        h.u64s.insert(0x2000000 + 0x18, key);
        let mut kp = KeyPath::default();
        scan_for_key(&mut h, e, key, "ped", &mut kp);
        assert_eq!(h.logs.len(), 17);
        assert_eq!(h.logs[0], "keyscan ped: entity at 0000000001000000");
        assert_eq!(h.logs[1], "keyscan ped:   +0x00 = 0x0000000000000000");
        assert_eq!(h.logs[2], "keyscan ped:   +0x08 = 0x123456789ABCDEF0");
        assert_eq!(h.logs[3], "keyscan ped:   +0x10 = 0x00000000CAFEBABE");
        assert_eq!(h.logs[5], "keyscan ped:   +0x20 = 0x0000000002000000");
        assert_eq!(h.logs[13], "keyscan ped: key at +0x10");
        assert_eq!(h.logs[14], "keyscan ped: key at [[+0x20]+0x8]+0x10");
        assert_eq!(h.logs[15], "keyscan ped: key at [+0x20]+0x18");
        assert_eq!(h.logs[16], "keyscan ped: 3 paths");
        assert_eq!(
            kp,
            KeyPath {
                depth: 1,
                a: 0x10,
                b: 0,
                c: 0,
            }
        );

        let mut h2 = Mock::new();
        let mut kp2 = KeyPath::default();
        scan_for_key(&mut h2, 0x4000000, 0x55, "x", &mut kp2);
        assert_eq!(h2.logs[13], "keyscan x: 0 paths");
        assert_eq!(kp2, KeyPath::default());
        assert_eq!(h2.read_u64_calls.len(), 13);

        let mut h3 = Mock::new();
        let e3 = 0x5000000u64;
        fill(&mut h3, e3, 0x400);
        h3.u64s.insert(e3 + 0x200, 0x6000000);
        fill(&mut h3, 0x6000000, 0x400);
        h3.u64s.insert(0x6000000 + 0x0, 0x7000000);
        fill(&mut h3, 0x7000000, 0x200);
        h3.u64s.insert(0x7000000 + 0x0, 0x88);
        let mut kp3 = KeyPath::default();
        scan_for_key(&mut h3, e3, 0x99, "y", &mut kp3);
        assert_eq!(
            h3.logs.last().unwrap(),
            "keyscan y: 0 paths"
        );
        assert_eq!(kp3, KeyPath::default());

        let mut h4 = Mock::new();
        let e4 = 0x8000000u64;
        h4.u64s.insert(e4 + 0x0, 0x111);
        h4.u64s.insert(e4 + 0x8, 0x222);
        h4.u64s.insert(e4 + 0x10, 0x333);
        let mut kp4 = KeyPath::default();
        scan_for_key(&mut h4, e4, 0x222, "z", &mut kp4);
        assert_eq!(
            kp4,
            KeyPath {
                depth: 1,
                a: 8,
                b: 0,
                c: 0,
            }
        );
        let mut h5 = Mock::new();
        let e5 = 0x9000000u64;
        fill(&mut h5, e5, 0x20);
        h5.u64s.insert(e5 + 0x10, 0xA00000);
        fill(&mut h5, 0xA00000, 0x20);
        h5.u64s.insert(0xA00000 + 0x10, 0xB00000);
        fill(&mut h5, 0xB00000, 0x20);
        h5.u64s.insert(0xB00000 + 0x10, 0x777);
        let mut kp5 = KeyPath::default();
        scan_for_key(&mut h5, e5, 0x777, "w", &mut kp5);
        assert_eq!(
            kp5,
            KeyPath {
                depth: 3,
                a: 0x10,
                b: 0x10,
                c: 0x10,
            }
        );
        assert!(h5.logs.iter().any(|l| l == "keyscan w: key at [[+0x10]+0x10]+0x10"));
    }
}
