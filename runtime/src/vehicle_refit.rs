use std::collections::BTreeMap;

use crate::tuning_replica::{Hashes, Snapshot, K_MAX_INSTALLED};

pub const K_KIT_AT: u64 = 0x2E0;
pub const K_PRESET_AT: u64 = 0x2E4;
pub const K_COUNT_AT: u64 = 0x304;
pub const K_ITEMS_AT: u64 = 0x308;
pub const K_HASH_AT: u64 = 0x20;
pub const K_STANDALONE: u64 = 0x19;
pub const K_CATALOGUE: u64 = 0xAB83EB8;
pub const K_RECORDS: u64 = 0xAB83EC0;
pub const K_GUARD: u64 = 0xAAD44E0;

pub const K_ENTER_RVA: u32 = 0x4B40;
pub const K_LEAVE_RVA: u32 = 0x4D9DAB0;
pub const K_INSTALL_RVA: u32 = 0x03D1E560;
pub const K_REMOVE_RVA: u32 = 0x03D1E200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sig {
    Enter,
    Leave,
    Install,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShopRef {
    pub vehicle: u64,
    pub base: u64,
    pub component: u64,
    pub id: u32,
}

pub trait Host {
    fn head_matches(&mut self, sig: Sig) -> bool;
    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)>;
    fn look_component(&mut self, id: u32) -> Option<u64>;
    fn read_u8(&mut self, addr: u64) -> Option<u8>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_u8(&mut self, addr: u64, value: u8) -> bool;
    fn flag_usable(&mut self, definition: u64) -> Option<bool>;
    fn lock_enter(&mut self, guard: u64) -> bool;
    fn lock_leave(&mut self, guard: u64) -> bool;
    fn remove(&mut self, component: u64, hash: u32) -> bool;
    fn install(&mut self, component: u64, definition: u64, expand: u8) -> bool;
    fn writable(&mut self, shop: &ShopRef) -> bool;
    fn fault(&mut self) -> &'static str;
    fn log(&mut self, line: &str);
}

pub fn plausible_ptr(ptr: u64) -> bool {
    ptr > 0x10000 && ptr < 0x7FFF_FFFF_FFFF && (ptr & 7) == 0
}

struct Marked {
    flags: Vec<u64>,
}

impl Marked {
    fn new() -> Self {
        Marked { flags: Vec::new() }
    }

    fn enable<H: Host>(&mut self, host: &mut H, definition: u64) -> Result<(), ()> {
        let addr = definition.wrapping_add(K_STANDALONE);
        let Some(v) = host.read_u8(addr) else {
            return Err(());
        };
        if v == 0 {
            self.flags.push(addr);
            if !host.write_u8(addr, 1) {
                return Err(());
            }
        }
        Ok(())
    }

    fn reset<H: Host>(&mut self, host: &mut H) {
        while let Some(addr) = self.flags.pop() {
            let _ = host.write_u8(addr, 0);
        }
    }
}

struct Refit<'a> {
    shop: &'a ShopRef,
    now: &'a Snapshot,
    records: &'a BTreeMap<u32, u64>,
    remove: &'a [u32],
    add: &'a [u32],
}

impl<'a> Refit<'a> {
    fn locked<H: Host>(&self, host: &mut H) -> Result<Option<&'static str>, ()> {
        let Some((_object, id)) = host.vehicle_object(self.shop.vehicle) else {
            return Ok(Some("vehicle changed before restore"));
        };
        if id != self.shop.id {
            return Ok(Some("vehicle changed before restore"));
        }
        let component = host.look_component(id).ok_or(())?;
        if component != self.shop.component {
            return Ok(Some("vehicle changed before restore"));
        }
        let mut pending = false;
        for offset in [0x288u64, 0x290u64] {
            let Some(queue) = host.read_u64(self.shop.component + offset) else {
                return Ok(Some("invalid tuning queue"));
            };
            let mut n = 0u32;
            if queue != 0 {
                if !plausible_ptr(queue) {
                    return Ok(Some("invalid tuning queue"));
                }
                let Some(v) = host.read_u32(queue + 0xC) else {
                    return Ok(Some("invalid tuning queue"));
                };
                if v > 4096 {
                    return Ok(Some("invalid tuning queue"));
                }
                n = v;
            }
            if n != 0 {
                pending = true;
            }
        }
        if pending {
            return Ok(Some("tuning pending"));
        }
        let Some(kit) = host.read_u32(self.shop.component + K_KIT_AT) else {
            return Ok(Some("tuning changed before restore"));
        };
        if kit != self.now.kit {
            return Ok(Some("tuning changed before restore"));
        }
        let Some(preset) = host.read_u32(self.shop.component + K_PRESET_AT) else {
            return Ok(Some("tuning changed before restore"));
        };
        if preset != self.now.preset {
            return Ok(Some("tuning changed before restore"));
        }
        let Some(count) = host.read_u32(self.shop.component + K_COUNT_AT) else {
            return Ok(Some("tuning changed before restore"));
        };
        if count as usize != self.now.installed.len() {
            return Ok(Some("tuning changed before restore"));
        }
        let Some(list) = host.read_u64(self.shop.component + K_ITEMS_AT) else {
            return Ok(Some("tuning changed before restore"));
        };
        if !plausible_ptr(list) {
            return Ok(Some("tuning changed before restore"));
        }
        for (&hash, &definition) in self.records {
            if definition == 0 {
                return Ok(Some("missing tuning definition"));
            }
            let Some(read_hash) = host.read_u32(definition + K_HASH_AT) else {
                return Ok(Some("missing tuning definition"));
            };
            if read_hash != hash {
                return Ok(Some("missing tuning definition"));
            }
        }
        for i in 0..count as usize {
            let Some(record) = host.read_u64(list + i as u64 * 8) else {
                return Ok(Some("unsupported fitted definition"));
            };
            let expected = self
                .records
                .get(&self.now.installed[i])
                .copied()
                .unwrap_or(0);
            if record != expected {
                return Ok(Some("unsupported fitted definition"));
            }
            match host.flag_usable(record) {
                None => return Err(()),
                Some(false) => return Ok(Some("unsupported fitted definition")),
                Some(true) => {}
            }
        }
        for &hash in self.remove {
            let definition = self.records.get(&hash).copied().unwrap_or(0);
            match self.submit(host, definition, hash) {
                Ok(true) => {}
                Ok(false) => return Ok(Some("removal interrupted")),
                Err(()) => return Err(()),
            }
        }
        for &hash in self.add {
            let definition = self.records.get(&hash).copied().unwrap_or(0);
            match self.submit(host, definition, 0) {
                Ok(true) => {}
                Ok(false) => return Ok(Some("fitting interrupted")),
                Err(()) => return Err(()),
            }
        }
        Ok(None)
    }

    fn mark_fitted<H: Host>(&self, host: &mut H, changed: &mut Marked) -> Result<bool, ()> {
        let Some(count) = host.read_u32(self.shop.component + K_COUNT_AT) else {
            return Ok(false);
        };
        if count as usize > K_MAX_INSTALLED {
            return Ok(false);
        }
        let Some(list) = host.read_u64(self.shop.component + K_ITEMS_AT) else {
            return Ok(false);
        };
        if count != 0 && !plausible_ptr(list) {
            return Ok(false);
        }
        for i in 0..count as usize {
            let Some(record) = host.read_u64(list + i as u64 * 8) else {
                return Ok(false);
            };
            if !plausible_ptr(record) {
                return Ok(false);
            }
            match host.flag_usable(record) {
                None => return Err(()),
                Some(false) => return Ok(false),
                Some(true) => {}
            }
            changed.enable(host, record)?;
        }
        Ok(true)
    }

    fn submit<H: Host>(
        &self,
        host: &mut H,
        definition: u64,
        removing: u32,
    ) -> Result<bool, ()> {
        let mut changed = Marked::new();
        let Some(expand) = host.read_u8(definition.wrapping_add(K_STANDALONE)) else {
            return Err(());
        };
        if expand > 1 {
            return Ok(false);
        }
        let outcome = if removing != 0 {
            match changed.enable(host, definition) {
                Err(()) => Err(()),
                Ok(()) => {
                    if host.remove(self.shop.component, removing) {
                        Ok(true)
                    } else {
                        Err(())
                    }
                }
            }
        } else {
            match self.mark_fitted(host, &mut changed) {
                Err(()) => Err(()),
                Ok(false) => Ok(false),
                Ok(true) => {
                    if host.install(self.shop.component, definition, expand) {
                        Ok(true)
                    } else {
                        Err(())
                    }
                }
            }
        };
        changed.reset(host);
        outcome
    }

    fn run<H: Host>(&self, host: &mut H) -> Option<&'static str> {
        let guard = self.shop.base + K_GUARD;
        if !host.lock_enter(guard) {
            return Some(host.fault());
        }
        let locked = self.locked(host);
        if !host.lock_leave(guard) {
            return Some(host.fault());
        }
        match locked {
            Ok(result) => result,
            Err(()) => Some(host.fault()),
        }
    }
}

fn catalogue_each<H: Host>(
    host: &mut H,
    shop: &ShopRef,
    records: &mut BTreeMap<u32, u64>,
) -> bool {
    let Some(fitted) = host.read_u32(shop.component + K_COUNT_AT) else {
        return false;
    };
    if fitted == 0 || fitted as usize > K_MAX_INSTALLED {
        return false;
    }
    let Some(definitions) = host.read_u64(shop.component + K_ITEMS_AT) else {
        return false;
    };
    if !plausible_ptr(definitions) {
        return false;
    }
    let Some(anchor) = host.read_u64(definitions) else {
        return false;
    };
    if !plausible_ptr(anchor) {
        return false;
    }
    let Some(catalogue) = host.read_u64(shop.base + K_CATALOGUE) else {
        return false;
    };
    if !plausible_ptr(catalogue) {
        return false;
    }
    let Some(base_records) = host.read_u64(shop.base + K_RECORDS) else {
        return false;
    };
    if !plausible_ptr(base_records) {
        return false;
    }
    let Some(count) = host.read_u32(catalogue + 0x14) else {
        return false;
    };
    if count == 0 || count > 262144 {
        return false;
    }
    let Some(offsets) = host.read_u64(catalogue + 0x18) else {
        return false;
    };
    if !plausible_ptr(offsets) {
        return false;
    }
    let mut bytes = vec![0u8; count as usize * 4];
    if !host.read_bytes(offsets, &mut bytes) {
        return false;
    }
    let mut anchored = false;
    for chunk in bytes.chunks_exact(4) {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if off != 0 && base_records.wrapping_add(off as u64) == anchor {
            anchored = true;
            break;
        }
    }
    if !anchored {
        return false;
    }
    for chunk in bytes.chunks_exact(4) {
        let off = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if off == 0 {
            continue;
        }
        let definition = base_records.wrapping_add(off as u64);
        if !plausible_ptr(definition) {
            return false;
        }
        let Some(alone) = host.read_u8(definition + K_STANDALONE) else {
            return false;
        };
        if alone > 1 {
            return false;
        }
        let Some(hash) = host.read_u32(definition + K_HASH_AT) else {
            return false;
        };
        if hash == 0 {
            continue;
        }
        if let Some(existing) = records.get_mut(&hash) {
            if *existing != 0 && *existing != definition {
                return false;
            }
            *existing = definition;
        }
    }
    true
}

pub fn apply<H: Host>(
    host: &mut H,
    shop: &ShopRef,
    now: &Snapshot,
    remove: &Hashes,
    add: &Hashes,
) -> Option<&'static str> {
    for sig in [Sig::Enter, Sig::Leave, Sig::Install, Sig::Remove] {
        if !host.head_matches(sig) {
            return Some("unverified tuning restore");
        }
    }
    let mut records: BTreeMap<u32, u64> = BTreeMap::new();
    for &hash in now.installed.iter().chain(add.iter()) {
        records.insert(hash, 0);
    }
    if !catalogue_each(host, shop, &mut records) {
        return Some("ambiguous tuning catalogue");
    }
    if !host.writable(shop) {
        return Some("not controlled");
    }
    let refit = Refit {
        shop,
        now,
        records: &records,
        remove,
        add,
    };
    let result = refit.run(host);
    let result_text = match result {
        Some(error) => error,
        None => "submitted",
    };
    host.log(&format!(
        "tuning restore: model={:016X} kit={:08X} fitted={} remove={} add={} result={}",
        now.model,
        now.kit,
        now.installed.len(),
        remove.len(),
        add.len(),
        result_text
    ));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet, VecDeque};

    const BASE: u64 = 0x1000_0000;
    const COMP: u64 = 0x2000_0000;
    const VEH: u64 = 77;
    const ID: u32 = 42;
    const OBJECT: u64 = 0x4000_0000;
    const RECORDS_BASE: u64 = 0x6000_0000;
    const DEF1: u64 = RECORDS_BASE + 0x100;
    const DEF2: u64 = RECORDS_BASE + 0x200;
    const DEF3: u64 = RECORDS_BASE + 0x300;
    const LIST: u64 = 0x7000_0000;
    const OFFSETS: u64 = 0x8000_0000;
    const CATALOGUE: u64 = 0x9000_0000;
    const H1: u32 = 0x1111_1111;
    const H2: u32 = 0x2222_2222;
    const H3: u32 = 0x3333_3333;
    const MODEL: u64 = 0xABCD_EF01_2345_6789;
    const KIT: u32 = 0xBEEF;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        bad_writes: Vec<(u64, u64)>,
        failed_sigs: Vec<Sig>,
        object: Option<(u64, u32)>,
        look_fault: bool,
        look_value: Option<u64>,
        look_calls: Vec<u32>,
        writable: bool,
        usable_queue: VecDeque<Option<bool>>,
        flag_fault: Option<u64>,
        not_usable: Vec<u64>,
        writable_pages: HashSet<u64>,
        lock_enter_ok: bool,
        lock_leave_ok: bool,
        remove_ok: bool,
        install_ok: bool,
        entered: Vec<u64>,
        left: Vec<u64>,
        removed: Vec<(u64, u32)>,
        installed: Vec<(u64, u64, u8)>,
        events: Vec<String>,
        tracked: Vec<u64>,
        snapshots: Vec<Vec<u8>>,
        leave_snapshot: Vec<u8>,
        faulted: bool,
        fault_calls: usize,
        fault_logs: usize,
        logs: Vec<String>,
        head_calls: usize,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                bad_writes: Vec::new(),
                failed_sigs: Vec::new(),
                object: Some((OBJECT, ID)),
                look_fault: false,
                look_value: None,
                look_calls: Vec::new(),
                writable: true,
                usable_queue: VecDeque::new(),
                flag_fault: None,
                not_usable: Vec::new(),
                writable_pages: HashSet::new(),
                lock_enter_ok: true,
                lock_leave_ok: true,
                remove_ok: true,
                install_ok: true,
                entered: Vec::new(),
                left: Vec::new(),
                removed: Vec::new(),
                installed: Vec::new(),
                events: Vec::new(),
                tracked: Vec::new(),
                snapshots: Vec::new(),
                leave_snapshot: Vec::new(),
                faulted: false,
                fault_calls: 0,
                fault_logs: 0,
                logs: Vec::new(),
                head_calls: 0,
            }
        }

        fn write_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, &b) in bytes.iter().enumerate() {
                self.mem.insert(addr + i as u64, b);
            }
        }

        fn write_u8(&mut self, addr: u64, v: u8) {
            self.mem.insert(addr, v);
        }

        fn write_u32(&mut self, addr: u64, v: u32) {
            self.write_bytes(addr, &v.to_le_bytes());
        }

        fn write_u64(&mut self, addr: u64, v: u64) {
            self.write_bytes(addr, &v.to_le_bytes());
        }

        fn raw_u8(&self, addr: u64) -> u8 {
            self.mem.get(&addr).copied().unwrap_or(0)
        }

        fn raw_u32(&self, addr: u64) -> u32 {
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            u32::from_le_bytes(b)
        }

        fn raw_u64(&self, addr: u64) -> u64 {
            let mut b = [0u8; 8];
            for i in 0..8 {
                b[i] = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            u64::from_le_bytes(b)
        }

        fn set_flag_writable(&mut self, def: u64) {
            let page = (def + K_STANDALONE) & !0xFFF;
            self.writable_pages.insert(page);
        }

        fn flag_snapshot(&self) -> Vec<u8> {
            self.tracked
                .iter()
                .map(|&def| self.raw_u8(def + K_STANDALONE))
                .collect()
        }

        fn blocked(&self, addr: u64, len: usize) -> bool {
            let end = addr + len as u64;
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }
    }

    impl Host for Mock {
        fn head_matches(&mut self, sig: Sig) -> bool {
            self.head_calls += 1;
            !self.failed_sigs.contains(&sig)
        }

        fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)> {
            if vehicle != VEH {
                return None;
            }
            self.object
        }

        fn look_component(&mut self, id: u32) -> Option<u64> {
            self.look_calls.push(id);
            if self.look_fault {
                return None;
            }
            Some(self.look_value.unwrap_or(COMP))
        }

        fn read_u8(&mut self, addr: u64) -> Option<u8> {
            if self.blocked(addr, 1) {
                return None;
            }
            Some(self.raw_u8(addr))
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            if self.blocked(addr, 4) {
                return None;
            }
            Some(self.raw_u32(addr))
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            if self.blocked(addr, 8) {
                return None;
            }
            Some(self.raw_u64(addr))
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            if self.blocked(addr, out.len()) {
                return false;
            }
            for (i, b) in out.iter_mut().enumerate() {
                *b = self.mem.get(&(addr + i as u64)).copied().unwrap_or(0);
            }
            true
        }

        fn write_u8(&mut self, addr: u64, value: u8) -> bool {
            if self
                .bad_writes
                .iter()
                .any(|&(lo, hi)| addr >= lo && addr < hi)
            {
                return false;
            }
            self.mem.insert(addr, value);
            true
        }

        fn flag_usable(&mut self, definition: u64) -> Option<bool> {
            if let Some(result) = self.usable_queue.pop_front() {
                return result;
            }
            if self.flag_fault == Some(definition) {
                return None;
            }
            if self.not_usable.contains(&definition) {
                return Some(false);
            }
            let addr = definition + K_STANDALONE;
            let Some(v) = self.read_u8(addr) else {
                return None;
            };
            if v == 1 {
                return Some(true);
            }
            if v != 0 {
                return Some(false);
            }
            Some(self.writable_pages.contains(&(addr & !0xFFF)))
        }

        fn lock_enter(&mut self, guard: u64) -> bool {
            self.events.push("enter".to_string());
            if !self.lock_enter_ok {
                return false;
            }
            self.entered.push(guard);
            true
        }

        fn lock_leave(&mut self, guard: u64) -> bool {
            self.events.push("leave".to_string());
            self.leave_snapshot = self.flag_snapshot();
            if !self.lock_leave_ok {
                return false;
            }
            self.left.push(guard);
            true
        }

        fn remove(&mut self, component: u64, hash: u32) -> bool {
            self.events.push(format!("remove:{:X}", hash));
            self.snapshots.push(self.flag_snapshot());
            if !self.remove_ok {
                return false;
            }
            self.removed.push((component, hash));
            true
        }

        fn install(&mut self, component: u64, definition: u64, expand: u8) -> bool {
            self.events
                .push(format!("install:{:X}:{}", definition, expand));
            self.snapshots.push(self.flag_snapshot());
            if !self.install_ok {
                return false;
            }
            self.installed.push((component, definition, expand));
            true
        }

        fn writable(&mut self, _shop: &ShopRef) -> bool {
            self.writable
        }

        fn fault(&mut self) -> &'static str {
            self.fault_calls += 1;
            if !self.faulted {
                self.faulted = true;
                self.fault_logs += 1;
                self.logs
                    .push("vehicle tuning: engine call faulted, disabled for this process".to_string());
            }
            "tuning engine fault"
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    struct Fixture {
        host: Mock,
        shop: ShopRef,
        now: Snapshot,
        remove: Hashes,
        add: Hashes,
    }

    fn fixture() -> Fixture {
        let mut host = Mock::new();
        for (def, hash) in [(DEF1, H1), (DEF2, H2), (DEF3, H3)] {
            host.set_flag_writable(def);
            host.write_u32(def + K_HASH_AT, hash);
            host.write_u8(def + K_STANDALONE, 0);
            host.tracked.push(def);
        }
        host.write_u64(BASE + K_CATALOGUE, CATALOGUE);
        host.write_u64(BASE + K_RECORDS, RECORDS_BASE);
        host.write_u32(CATALOGUE + 0x14, 3);
        host.write_u64(CATALOGUE + 0x18, OFFSETS);
        host.write_u32(OFFSETS, 0x100);
        host.write_u32(OFFSETS + 4, 0x200);
        host.write_u32(OFFSETS + 8, 0x300);
        host.write_u64(LIST, DEF1);
        host.write_u64(LIST + 8, DEF2);
        host.write_u32(COMP + K_KIT_AT, KIT);
        host.write_u32(COMP + K_PRESET_AT, 7);
        host.write_u32(COMP + K_COUNT_AT, 2);
        host.write_u64(COMP + K_ITEMS_AT, LIST);
        let shop = ShopRef {
            vehicle: VEH,
            base: BASE,
            component: COMP,
            id: ID,
        };
        let now = Snapshot {
            model: MODEL,
            kit: KIT,
            preset: 7,
            installed: vec![H1, H2],
            ..Snapshot::default()
        };
        Fixture {
            host,
            shop,
            now,
            remove: vec![H1],
            add: vec![H3],
        }
    }

    fn apply_fixture(f: &mut Fixture) -> Option<&'static str> {
        apply(&mut f.host, &f.shop, &f.now, &f.remove, &f.add)
    }

    #[test]
    fn preflight_signature_catalogue_and_control() {
        for sig in [Sig::Enter, Sig::Leave, Sig::Install, Sig::Remove] {
            let mut f = fixture();
            f.host.failed_sigs = vec![sig];
            assert_eq!(apply_fixture(&mut f), Some("unverified tuning restore"));
            assert!(f.host.logs.is_empty());
            assert!(f.host.entered.is_empty());
        }

        let mut f = fixture();
        f.host.write_u32(CATALOGUE + 0x14, 0);
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));
        assert!(f.host.logs.is_empty());

        let mut f = fixture();
        f.host.write_u32(CATALOGUE + 0x14, 262145);
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));

        let mut f = fixture();
        f.host.write_u64(LIST, RECORDS_BASE + 0x900);
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));
        assert!(f.host.logs.is_empty());

        let mut f = fixture();
        f.host.write_u32(DEF3 + K_HASH_AT, H1);
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));
        assert!(f.host.entered.is_empty());

        let mut f = fixture();
        f.host.write_u8(DEF2 + K_STANDALONE, 2);
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));

        let mut f = fixture();
        f.host.write_u8(DEF3 + K_STANDALONE, 2);
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));

        let mut f = fixture();
        f.host.bad_reads = vec![(OFFSETS, OFFSETS + 12)];
        assert_eq!(apply_fixture(&mut f), Some("ambiguous tuning catalogue"));

        let mut f = fixture();
        f.host.writable = false;
        assert_eq!(apply_fixture(&mut f), Some("not controlled"));
        assert!(f.host.entered.is_empty());
        assert!(f.host.logs.is_empty());
    }

    #[test]
    fn apply_success_marks_flags_under_lock_and_logs() {
        let mut f = fixture();
        assert_eq!(apply_fixture(&mut f), None);
        assert_eq!(f.host.entered, vec![BASE + K_GUARD]);
        assert_eq!(f.host.left, vec![BASE + K_GUARD]);
        assert_eq!(f.host.removed, vec![(COMP, H1)]);
        assert_eq!(f.host.installed, vec![(COMP, DEF3, 0)]);
        assert_eq!(
            f.host.events,
            vec![
                "enter".to_string(),
                format!("remove:{:X}", H1),
                format!("install:{:X}:0", DEF3),
                "leave".to_string()
            ]
        );
        assert_eq!(f.host.snapshots[0], vec![1, 0, 0]);
        assert_eq!(f.host.snapshots[1], vec![1, 1, 0]);
        assert_eq!(f.host.leave_snapshot, vec![0, 0, 0]);
        for def in [DEF1, DEF2, DEF3] {
            assert_eq!(f.host.raw_u8(def + K_STANDALONE), 0);
        }
        assert_eq!(
            f.host.logs,
            vec!["tuning restore: model=ABCDEF0123456789 kit=0000BEEF fitted=2 remove=1 add=1 result=submitted".to_string()]
        );
        assert!(!f.host.faulted);
        assert_eq!(f.now.installed, vec![H1, H2]);
    }

    #[test]
    fn apply_pre_expand_flag_and_empty_sets() {
        let mut f = fixture();
        f.host.write_u8(DEF2 + K_STANDALONE, 1);
        assert_eq!(apply_fixture(&mut f), None);
        assert_eq!(f.host.snapshots[0], vec![1, 1, 0]);
        assert_eq!(f.host.snapshots[1], vec![1, 1, 0]);
        assert_eq!(f.host.leave_snapshot, vec![0, 1, 0]);

        let mut f = fixture();
        f.remove.clear();
        f.add.clear();
        assert_eq!(apply_fixture(&mut f), None);
        assert!(f.host.removed.is_empty());
        assert!(f.host.installed.is_empty());
        assert_eq!(
            f.host.logs,
            vec!["tuning restore: model=ABCDEF0123456789 kit=0000BEEF fitted=2 remove=0 add=0 result=submitted".to_string()]
        );
    }

    fn check_locked(modify: impl FnOnce(&mut Fixture), expected: &'static str) {
        let mut f = fixture();
        modify(&mut f);
        assert_eq!(apply_fixture(&mut f), Some(expected));
        assert_eq!(f.host.left.len(), 1);
        let needle = format!("result={}", expected);
        assert!(
            f.host.logs.iter().any(|l| l.contains(&needle)),
            "missing {} in {:?}",
            needle,
            f.host.logs
        );
    }

    #[test]
    fn locked_identity_queue_and_tuning_checks() {
        let mut f = fixture();
        f.host.object = None;
        assert_eq!(apply_fixture(&mut f), Some("vehicle changed before restore"));
        assert!(f.host.look_calls.is_empty());
        assert_eq!(f.host.left.len(), 1);

        let mut f = fixture();
        f.host.object = Some((OBJECT, 99));
        assert_eq!(apply_fixture(&mut f), Some("vehicle changed before restore"));
        assert!(f.host.look_calls.is_empty());

        let mut f = fixture();
        f.host.look_fault = true;
        assert_eq!(apply_fixture(&mut f), Some("tuning engine fault"));
        assert_eq!(f.host.fault_logs, 1);
        assert_eq!(f.host.left.len(), 1);

        let mut f = fixture();
        f.host.look_value = Some(COMP + 0x100);
        assert_eq!(apply_fixture(&mut f), Some("vehicle changed before restore"));

        check_locked(|f| f.host.write_u64(COMP + 0x288, 0x5000_0001), "invalid tuning queue");

        let mut f = fixture();
        f.host.write_u64(COMP + 0x288, 0x5000_0000);
        f.host.write_u32(0x5000_0000 + 0xC, 0);
        assert_eq!(apply_fixture(&mut f), None);
        assert_eq!(f.host.removed.len(), 1);

        check_locked(
            |f| {
                f.host.write_u64(COMP + 0x288, 0x5000_0000);
                f.host.write_u32(0x5000_0000 + 0xC, 2);
            },
            "tuning pending",
        );
        check_locked(
            |f| {
                f.host.write_u64(COMP + 0x288, 0x5000_0000);
                f.host.write_u32(0x5000_0000 + 0xC, 4097);
            },
            "invalid tuning queue",
        );
        check_locked(
            |f| {
                f.host.write_u64(COMP + 0x290, 0x5000_0000);
                f.host.bad_reads = vec![(0x5000_0000 + 0xC, 0x5000_0000 + 0x10)];
            },
            "invalid tuning queue",
        );
        check_locked(
            |f| {
                f.host.write_u64(COMP + 0x290, 0x5000_0000);
                f.host.write_u32(0x5000_0000 + 0xC, 1);
            },
            "tuning pending",
        );

        check_locked(|f| f.host.write_u32(COMP + K_KIT_AT, KIT + 1), "tuning changed before restore");
        check_locked(|f| f.host.write_u32(COMP + K_PRESET_AT, 8), "tuning changed before restore");
        check_locked(|f| f.host.write_u32(COMP + K_COUNT_AT, 1), "tuning changed before restore");
        let records: BTreeMap<u32, u64> =
            [(H1, DEF1), (H2, DEF2), (H3, DEF3)].into_iter().collect();
        for bad_list in [0u64, LIST + 3] {
            let mut f = fixture();
            f.host.write_u64(COMP + K_ITEMS_AT, bad_list);
            let refit = Refit {
                shop: &f.shop,
                now: &f.now,
                records: &records,
                remove: &[],
                add: &[],
            };
            assert_eq!(refit.locked(&mut f.host), Ok(Some("tuning changed before restore")));
        }
        check_locked(
            |f| f.host.write_u32(DEF2 + K_HASH_AT, 0xDEAD_BEEF),
            "missing tuning definition",
        );
        check_locked(|f| f.host.write_u64(LIST + 8, DEF1), "unsupported fitted definition");
        check_locked(|f| f.host.not_usable = vec![DEF2], "unsupported fitted definition");
        check_locked(|f| f.host.flag_fault = Some(DEF2), "tuning engine fault");

        let mut f = fixture();
        f.host.bad_reads = vec![(LIST + 8, LIST + 16)];
        assert_eq!(apply_fixture(&mut f), Some("unsupported fitted definition"));
        assert_eq!(f.host.fault_logs, 0);
    }

    #[test]
    fn submit_faults_expansion_and_mark_fitted() {
        let mut f = fixture();
        f.host.remove_ok = false;
        assert_eq!(apply_fixture(&mut f), Some("tuning engine fault"));
        assert_eq!(f.host.fault_logs, 1);
        assert_eq!(f.host.left.len(), 1);
        assert_eq!(f.host.raw_u8(DEF1 + K_STANDALONE), 0);

        let mut f = fixture();
        f.host.install_ok = false;
        assert_eq!(apply_fixture(&mut f), Some("tuning engine fault"));
        assert_eq!(f.host.raw_u8(DEF1 + K_STANDALONE), 0);
        assert_eq!(f.host.raw_u8(DEF2 + K_STANDALONE), 0);
        assert!(f.host.installed.is_empty());

        let mut f = fixture();
        f.host.lock_enter_ok = false;
        assert_eq!(apply_fixture(&mut f), Some("tuning engine fault"));
        assert!(f.host.look_calls.is_empty());
        assert!(f.host.left.is_empty());
        assert_eq!(f.host.fault_logs, 1);

        let mut f = fixture();
        f.host.lock_leave_ok = false;
        assert_eq!(apply_fixture(&mut f), Some("tuning engine fault"));
        assert_eq!(f.host.removed.len(), 1);
        assert_eq!(f.host.installed.len(), 1);
        assert_eq!(f.host.raw_u8(DEF1 + K_STANDALONE), 0);
        assert_eq!(f.host.raw_u8(DEF2 + K_STANDALONE), 0);

        let mut f = fixture();
        f.host.usable_queue.extend([Some(true), Some(true), Some(false)]);
        assert_eq!(apply_fixture(&mut f), Some("fitting interrupted"));
        assert!(f.host.installed.is_empty());
        assert_eq!(f.host.raw_u8(DEF1 + K_STANDALONE), 0);
        assert_eq!(f.host.raw_u8(DEF2 + K_STANDALONE), 0);

        let mut f = fixture();
        f.host.bad_writes = vec![(DEF1 + K_STANDALONE, DEF1 + K_STANDALONE + 1)];
        assert_eq!(apply_fixture(&mut f), Some("tuning engine fault"));
        assert!(f.host.removed.is_empty());

        let mut f = fixture();
        let mut records = BTreeMap::new();
        records.insert(H1, DEF1);
        records.insert(H2, DEF2);
        records.insert(H3, DEF3);
        f.host.write_u8(DEF3 + K_STANDALONE, 2);
        let refit = Refit {
            shop: &f.shop,
            now: &f.now,
            records: &records,
            remove: &[H3],
            add: &[],
        };
        assert_eq!(refit.locked(&mut f.host), Ok(Some("removal interrupted")));
        assert!(f.host.removed.is_empty());

        let mut f = fixture();
        let mut records = BTreeMap::new();
        records.insert(H1, DEF1);
        records.insert(H2, DEF2);
        records.insert(H3, DEF3);
        f.host.write_u8(DEF3 + K_STANDALONE, 2);
        let refit = Refit {
            shop: &f.shop,
            now: &f.now,
            records: &records,
            remove: &[],
            add: &[H3],
        };
        assert_eq!(refit.locked(&mut f.host), Ok(Some("fitting interrupted")));
        assert!(f.host.installed.is_empty());

        let mut f = fixture();
        let records = BTreeMap::new();
        let refit = Refit {
            shop: &f.shop,
            now: &f.now,
            records: &records,
            remove: &[],
            add: &[],
        };
        f.host.write_u32(COMP + K_COUNT_AT, (K_MAX_INSTALLED + 1) as u32);
        let mut marked = Marked::new();
        assert_eq!(refit.mark_fitted(&mut f.host, &mut marked), Ok(false));
        f.host.write_u32(COMP + K_COUNT_AT, 0);
        f.host.write_u64(COMP + K_ITEMS_AT, 0);
        assert_eq!(refit.mark_fitted(&mut f.host, &mut marked), Ok(true));
        assert!(marked.flags.is_empty());
        f.host.write_u32(COMP + K_COUNT_AT, 1);
        f.host.write_u64(COMP + K_ITEMS_AT, 1);
        assert_eq!(refit.mark_fitted(&mut f.host, &mut marked), Ok(false));
        f.host.write_u64(COMP + K_ITEMS_AT, LIST);
        f.host.write_u64(LIST, 0);
        assert_eq!(refit.mark_fitted(&mut f.host, &mut marked), Ok(false));
        f.host.write_u64(LIST, DEF1);
        f.host.not_usable = vec![DEF1];
        assert_eq!(refit.mark_fitted(&mut f.host, &mut marked), Ok(false));
        f.host.not_usable.clear();
        f.host.flag_fault = Some(DEF1);
        assert_eq!(refit.mark_fitted(&mut f.host, &mut marked), Err(()));
    }
}
