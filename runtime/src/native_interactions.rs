use crate::blip_text::valid_text;

pub const K_BUILD: u32 = 1794606036;
pub const K_LOCK: u64 = 0x4B40;
pub const K_UNLOCK: u64 = 0x4D9DAB0;
pub const K_GUARD: u64 = 0xAAD44E0;
pub const K_APPLY_TEXT: u64 = 0x20F48D0;
pub const K_ACTION_POOL: u64 = 0xA9B3F48;
pub const K_UI_APP_INIT: u64 = 0x4EC8B40;
pub const K_LIST_MGR_GET: u64 = 0x4C2BA0;
pub const K_LIST_INSERT: u64 = 0x225E620;
pub const K_HIDE_BITS: u32 = (1 << 5) | (1 << 28);
pub const K_MIN_STRIDE: u32 = 0x300;
pub const K_MAX_STRIDE: u32 = 0x2000;
pub const K_MAX_ACTIONS: u32 = 32768;

pub const K_HEAD_LOCK: [u8; 12] = [
    0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28,
];
pub const K_HEAD_UNLOCK: [u8; 10] = [0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8];
pub const K_HEAD_APPLY_TEXT: [u8; 12] = [
    0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xD3,
];
pub const K_HEAD_UI_APP_INIT: [u8; 12] = [
    0xE9, 0x1B, 0x00, 0x00, 0x00, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
];
pub const K_HEAD_LIST_MGR_GET: [u8; 8] = [0x48, 0x8B, 0x05, 0x41, 0x5F, 0x03, 0x07, 0xC3];
pub const K_HEAD_LIST_INSERT: [u8; 12] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
];

pub const K_HEAD_CHECKS: [(u64, &[u8], &str); 6] = [
    (K_LOCK, &K_HEAD_LOCK, "lock at 0x4B40"),
    (K_UNLOCK, &K_HEAD_UNLOCK, "unlock at 0x4D9DAB0"),
    (K_APPLY_TEXT, &K_HEAD_APPLY_TEXT, "applyText at 0x20F48D0"),
    (K_UI_APP_INIT, &K_HEAD_UI_APP_INIT, "uiAppInit at 0x4EC8B40"),
    (K_LIST_MGR_GET, &K_HEAD_LIST_MGR_GET, "listMgrGet at 0x4C2BA0"),
    (K_LIST_INSERT, &K_HEAD_LIST_INSERT, "listInsert at 0x225E620"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub handle: i32,
    pub was1: u16,
    pub was2: u16,
    pub set1: u16,
    pub set2: u16,
    pub resource: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hidden {
    pub index: u32,
    pub handle: i32,
    pub name: u32,
    pub bits: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hider {
    pub name: u32,
    pub resource: String,
}

#[derive(Debug, Default)]
pub struct NativeInteractions {
    base: u64,
    inputs: Vec<Input>,
    hidden: Vec<Hidden>,
    hiders: Vec<Hider>,
}

pub trait Host {
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool;
    fn lock(&mut self, guard: u64) -> bool;
    fn unlock(&mut self, guard: u64) -> bool;
    fn apply_label(&mut self, handle: i32, text: &[u8]) -> bool;
    fn ui_app_init(&mut self) -> bool;
    fn list_mgr_get(&mut self) -> Result<Option<u64>, ()>;
    fn list_insert(&mut self, mgr: u64, text: &[u8], b1: u8, b2: u8, b3: u8, index: i32) -> bool;
}

fn read_u16<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u16> {
    let mut raw = [0u8; 2];
    if !host.read_bytes(addr, &mut raw) {
        return None;
    }
    Some(u16::from_le_bytes(raw))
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

impl NativeInteractions {
    pub fn new() -> Self {
        NativeInteractions::default()
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn inputs(&self) -> &[Input] {
        &self.inputs
    }

    pub fn hidden(&self) -> &[Hidden] {
        &self.hidden
    }

    pub fn hiders(&self) -> &[Hider] {
        &self.hiders
    }

    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        image: u64,
        build: u32,
    ) -> Option<&'static str> {
        self.base = 0;
        if image == 0 || build != K_BUILD {
            return Some("unsupported game build");
        }
        for &(offset, expected, error) in &K_HEAD_CHECKS {
            let mut raw = vec![0u8; expected.len()];
            if !host.read_bytes(image.wrapping_add(offset), &mut raw) || raw != expected {
                return Some(error);
            }
        }
        self.base = image;
        None
    }

    fn find_action_slot<H: Host + ?Sized>(
        &self,
        host: &mut H,
        action_handle: i32,
    ) -> Result<Option<u64>, ()> {
        let base = self.base;
        let pool = read_u64(host, base.wrapping_add(K_ACTION_POOL)).ok_or(())?;
        if pool == 0 {
            return Ok(None);
        }
        let items = read_u64(host, pool).ok_or(())?;
        let stride = read_u32(host, pool.wrapping_add(8)).ok_or(())?;
        let max_n = read_u32(host, pool.wrapping_add(0xC)).ok_or(())?;
        if items == 0
            || stride < K_MIN_STRIDE
            || stride > K_MAX_STRIDE
            || max_n == 0
            || max_n > K_MAX_ACTIONS
        {
            return Ok(None);
        }
        for i in 0..max_n {
            let slot = items.wrapping_add(u64::from(i).wrapping_mul(u64::from(stride)));
            let handle = read_i32(host, slot.wrapping_add(0x248)).ok_or(())?;
            if handle == action_handle {
                return Ok(Some(slot));
            }
        }
        Ok(None)
    }

    fn get_action_input_raw<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        action_handle: i32,
    ) -> Result<Option<(u16, u16)>, ()> {
        let slot = match self.find_action_slot(host, action_handle) {
            Ok(Some(slot)) => slot,
            Ok(None) => return Ok(None),
            Err(()) => {
                self.base = 0;
                return Err(());
            }
        };
        let id1 = match read_u16(host, slot.wrapping_add(0x2E8)) {
            Some(value) => value,
            None => {
                self.base = 0;
                return Err(());
            }
        };
        let id2 = match read_u16(host, slot.wrapping_add(0x2EA)) {
            Some(value) => value,
            None => {
                self.base = 0;
                return Err(());
            }
        };
        Ok(Some((id1, id2)))
    }

    fn set_action_input_raw<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        action_handle: i32,
        id1: u16,
        id2: u16,
    ) -> Option<&'static str> {
        let guard = self.base.wrapping_add(K_GUARD);
        if !host.lock(guard) {
            self.base = 0;
            return Some("game_fault");
        }
        let inner: Result<Option<&'static str>, ()> = match self.find_action_slot(host, action_handle) {
            Err(()) => Err(()),
            Ok(None) => Ok(Some("not_found")),
            Ok(Some(slot)) => {
                let wrote = host.write_bytes(slot.wrapping_add(0x2E8), &id1.to_le_bytes())
                    && host.write_bytes(slot.wrapping_add(0x2EA), &id2.to_le_bytes());
                if wrote {
                    Ok(None)
                } else {
                    Err(())
                }
            }
        };
        let unlocked = host.unlock(guard);
        if inner.is_err() || !unlocked {
            self.base = 0;
            return Some("game_fault");
        }
        inner.unwrap()
    }

    fn note_hidden(&mut self, index: u32, handle: i32, name: u32, bits: u32) {
        for h in &mut self.hidden {
            if h.index != index {
                continue;
            }
            if h.handle == handle && h.name == name {
                h.bits |= bits;
            } else {
                *h = Hidden {
                    index,
                    handle,
                    name,
                    bits,
                };
            }
            return;
        }
        self.hidden.push(Hidden {
            index,
            handle,
            name,
            bits,
        });
    }

    fn hide_raw_inner<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        name_hash: u32,
        hidden: bool,
    ) -> Result<i32, ()> {
        let base = self.base;
        let pool = read_u64(host, base.wrapping_add(K_ACTION_POOL)).ok_or(())?;
        if pool == 0 {
            return Ok(0);
        }
        let items = read_u64(host, pool).ok_or(())?;
        let stride = read_u32(host, pool.wrapping_add(8)).ok_or(())?;
        let max_n = read_u32(host, pool.wrapping_add(0xC)).ok_or(())?;
        if items == 0
            || stride < K_MIN_STRIDE
            || stride > K_MAX_STRIDE
            || max_n == 0
            || max_n > K_MAX_ACTIONS
        {
            return Ok(0);
        }
        let mut updated = 0i32;
        for i in 0..max_n {
            let slot = items.wrapping_add(u64::from(i).wrapping_mul(u64::from(stride)));
            if read_u32(host, slot.wrapping_add(0x24)).ok_or(())? != name_hash {
                continue;
            }
            let flags = read_u32(host, slot.wrapping_add(0x8C)).ok_or(())?;
            if hidden {
                let bits = K_HIDE_BITS & !flags;
                if bits != 0 {
                    let handle = read_i32(host, slot.wrapping_add(0x248)).ok_or(())?;
                    self.note_hidden(i, handle, name_hash, bits);
                    if !write_u32(host, slot.wrapping_add(0x8C), flags | bits) {
                        return Err(());
                    }
                }
            } else if !write_u32(host, slot.wrapping_add(0x8C), flags & !K_HIDE_BITS) {
                return Err(());
            }
            updated += 1;
        }
        Ok(updated)
    }

    fn set_actions_by_name_hidden_raw<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        name_hash: u32,
        hidden: bool,
    ) -> i32 {
        let guard = self.base.wrapping_add(K_GUARD);
        if !host.lock(guard) {
            self.base = 0;
            return -1;
        }
        let inner = self.hide_raw_inner(host, name_hash, hidden);
        let unlocked = host.unlock(guard);
        match (inner, unlocked) {
            (Ok(value), true) => value,
            _ => {
                self.base = 0;
                -1
            }
        }
    }

    fn show_raw_inner<H: Host + ?Sized>(
        &self,
        host: &mut H,
        list: &[Hidden],
        name_hash: u32,
    ) -> Result<(), ()> {
        let base = self.base;
        let pool = read_u64(host, base.wrapping_add(K_ACTION_POOL)).ok_or(())?;
        if pool == 0 {
            return Ok(());
        }
        let items = read_u64(host, pool).ok_or(())?;
        let stride = read_u32(host, pool.wrapping_add(8)).ok_or(())?;
        let max_n = read_u32(host, pool.wrapping_add(0xC)).ok_or(())?;
        if items == 0 || stride < K_MIN_STRIDE || stride > K_MAX_STRIDE {
            return Ok(());
        }
        for h in list {
            if h.name != name_hash || h.index >= max_n {
                continue;
            }
            let slot = items.wrapping_add(u64::from(h.index).wrapping_mul(u64::from(stride)));
            if read_u32(host, slot.wrapping_add(0x24)).ok_or(())? != name_hash {
                continue;
            }
            if read_i32(host, slot.wrapping_add(0x248)).ok_or(())? != h.handle {
                continue;
            }
            let flags = read_u32(host, slot.wrapping_add(0x8C)).ok_or(())?;
            if !write_u32(host, slot.wrapping_add(0x8C), flags & !h.bits) {
                return Err(());
            }
        }
        Ok(())
    }

    fn show_raw<H: Host + ?Sized>(&mut self, host: &mut H, list: &[Hidden], name_hash: u32) {
        let guard = self.base.wrapping_add(K_GUARD);
        if !host.lock(guard) {
            self.base = 0;
            return;
        }
        let inner = self.show_raw_inner(host, list, name_hash);
        let unlocked = host.unlock(guard);
        if inner.is_err() || !unlocked {
            self.base = 0;
        }
    }

    fn forget_hidden(&mut self, name_hash: u32) {
        self.hidden.retain(|h| h.name != name_hash);
    }

    fn submit_label<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        action_handle: i32,
        text: &[u8],
    ) -> Option<&'static str> {
        let guard = self.base.wrapping_add(K_GUARD);
        if !host.lock(guard) {
            self.base = 0;
            return Some("game_fault");
        }
        let applied = host.apply_label(action_handle, text);
        let unlocked = host.unlock(guard);
        if !applied || !unlocked {
            self.base = 0;
            return Some("game_fault");
        }
        None
    }

    fn insert_list_item_raw<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        text: &[u8],
        b1: bool,
        b2: bool,
        b3: bool,
        index: i32,
    ) -> Option<&'static str> {
        let guard = self.base.wrapping_add(K_GUARD);
        if !host.lock(guard) {
            self.base = 0;
            return Some("game_fault");
        }
        let inner: Result<Option<&'static str>, ()> = if !host.ui_app_init() {
            Err(())
        } else {
            match host.list_mgr_get() {
                Err(()) => Err(()),
                Ok(None) => Ok(Some("no_list_mgr")),
                Ok(Some(mgr)) => {
                    let ok = host.list_insert(
                        mgr,
                        text,
                        if b1 { 1 } else { 0 },
                        if b2 { 1 } else { 0 },
                        if b3 { 1 } else { 0 },
                        index,
                    );
                    if ok {
                        Ok(None)
                    } else {
                        Err(())
                    }
                }
            }
        };
        let unlocked = host.unlock(guard);
        if inner.is_err() || !unlocked {
            self.base = 0;
            return Some("game_fault");
        }
        inner.unwrap()
    }

    pub fn set_label_text<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        action_handle: i32,
        text: &[u8],
    ) -> Option<&'static str> {
        if action_handle <= 0 {
            return Some("invalid_handle");
        }
        if !valid_text(text) {
            return Some("invalid_text");
        }
        if self.base == 0 {
            return Some("unsupported");
        }
        let mut buf = [0u8; 65];
        buf[..text.len()].copy_from_slice(text);
        self.submit_label(host, action_handle, &buf[..=text.len()])
    }

    pub fn insert_list_menu_item<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        text: &[u8],
        b1: bool,
        b2: bool,
        b3: bool,
        index: i32,
    ) -> Option<&'static str> {
        if !valid_text(text) {
            return Some("invalid_text");
        }
        if self.base == 0 {
            return Some("unsupported");
        }
        let mut buf = [0u8; 65];
        buf[..text.len()].copy_from_slice(text);
        self.insert_list_item_raw(host, &buf[..=text.len()], b1, b2, b3, index)
    }

    pub fn get_action_input<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        action_handle: i32,
    ) -> Option<(u16, u16)> {
        if action_handle <= 0 || self.base == 0 {
            return None;
        }
        match self.get_action_input_raw(host, action_handle) {
            Ok(Some(ids)) => Some(ids),
            _ => None,
        }
    }

    pub fn set_action_input<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        resource: &str,
        action_handle: i32,
        id1: u16,
        id2: u16,
    ) -> Option<&'static str> {
        if action_handle <= 0 {
            return Some("invalid_handle");
        }
        if self.base == 0 {
            return Some("unsupported");
        }
        let (was1, was2) = match self.get_action_input_raw(host, action_handle) {
            Ok(Some(ids)) => ids,
            Err(()) => return Some("game_fault"),
            Ok(None) => {
                return Some(if self.base != 0 {
                    "not_found"
                } else {
                    "game_fault"
                });
            }
        };
        if let Some(error) = self.set_action_input_raw(host, action_handle, id1, id2) {
            return Some(error);
        }
        if let Some(it) = self.inputs.iter_mut().find(|i| i.handle == action_handle) {
            if was1 != it.set1 || was2 != it.set2 {
                it.was1 = was1;
                it.was2 = was2;
            }
            it.set1 = id1;
            it.set2 = id2;
            it.resource = resource.to_string();
        } else {
            self.inputs.push(Input {
                handle: action_handle,
                was1,
                was2,
                set1: id1,
                set2: id2,
                resource: resource.to_string(),
            });
        }
        None
    }

    pub fn set_actions_by_name_hidden<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        resource: &str,
        name_hash: u32,
        hidden: bool,
    ) -> i32 {
        if name_hash == 0 || self.base == 0 {
            return -1;
        }
        let updated = self.set_actions_by_name_hidden_raw(host, name_hash, hidden);
        if updated < 0 {
            return updated;
        }
        if hidden {
            let known = self
                .hiders
                .iter()
                .any(|h| h.name == name_hash && h.resource == resource);
            if !known {
                self.hiders.push(Hider {
                    name: name_hash,
                    resource: resource.to_string(),
                });
            }
        } else {
            self.hiders.retain(|h| h.name != name_hash);
            self.forget_hidden(name_hash);
        }
        updated
    }

    pub fn resource_stopped<H: Host + ?Sized>(&mut self, host: &mut H, resource: &str) {
        let mut i = 0;
        while i < self.inputs.len() {
            if self.inputs[i].resource != resource {
                i += 1;
                continue;
            }
            let handle = self.inputs[i].handle;
            let was1 = self.inputs[i].was1;
            let was2 = self.inputs[i].was2;
            let set1 = self.inputs[i].set1;
            let set2 = self.inputs[i].set2;
            let mut restore = false;
            if self.base != 0 {
                if let Ok(Some((id1, id2))) = self.get_action_input_raw(host, handle) {
                    restore = id1 == set1 && id2 == set2;
                }
            }
            if restore {
                let _ = self.set_action_input_raw(host, handle, was1, was2);
            }
            self.inputs.remove(i);
        }
        let mut names = Vec::new();
        let mut j = 0;
        while j < self.hiders.len() {
            if self.hiders[j].resource != resource {
                j += 1;
                continue;
            }
            names.push(self.hiders[j].name);
            self.hiders.remove(j);
        }
        for name in names {
            if self.hiders.iter().any(|h| h.name == name) {
                continue;
            }
            if self.base != 0 {
                let list = self.hidden.clone();
                self.show_raw(host, &list, name);
            }
            self.forget_hidden(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    const IMAGE: u64 = 0x1_4000_0000;
    const POOL: u64 = 0x2_0000_0000;
    const ITEMS: u64 = 0x2_1000_0000;
    const STRIDE: u32 = 0x300;
    const MAX_N: u32 = 4;
    const MGR: u64 = 0x3_0000_0000;
    const NAME: u32 = 0xAABB_CCDD;
    const OTHER_NAME: u32 = 0x1122_3344;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        writes: Vec<(u64, Vec<u8>)>,
        events: Vec<&'static str>,
        lock_calls: Vec<u64>,
        unlock_calls: Vec<u64>,
        apply_calls: Vec<(i32, Vec<u8>)>,
        insert_calls: Vec<(u64, Vec<u8>, u8, u8, u8, i32)>,
        ui_init_calls: usize,
        mgr_calls: usize,
        mgr_next: VecDeque<Result<Option<u64>, ()>>,
        lock_ok: bool,
        unlock_ok: bool,
        apply_ok: bool,
        ui_ok: bool,
        insert_ok: bool,
        fail_reads: BTreeSet<u64>,
        fail_writes: BTreeSet<u64>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                reads: Vec::new(),
                writes: Vec::new(),
                events: Vec::new(),
                lock_calls: Vec::new(),
                unlock_calls: Vec::new(),
                apply_calls: Vec::new(),
                insert_calls: Vec::new(),
                ui_init_calls: 0,
                mgr_calls: 0,
                mgr_next: VecDeque::new(),
                lock_ok: true,
                unlock_ok: true,
                apply_ok: true,
                ui_ok: true,
                insert_ok: true,
                fail_reads: BTreeSet::new(),
                fail_writes: BTreeSet::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u16(&mut self, addr: u64, value: u16) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_u32(&mut self, addr: u64, value: u32) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_i32(&mut self, addr: u64, value: i32) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, value: u64) {
            self.put(addr, &value.to_le_bytes());
        }

        fn put_heads(&mut self) {
            for &(offset, bytes, _) in &K_HEAD_CHECKS {
                self.put(IMAGE + offset, bytes);
            }
        }

        fn remove(&mut self, addr: u64) {
            self.mem.remove(&addr);
        }

        fn ready() -> (Self, NativeInteractions) {
            let mut host = Mock::new();
            host.put_heads();
            let mut api = NativeInteractions::new();
            assert_eq!(api.init(&mut host, IMAGE, K_BUILD), None);
            (host, api)
        }

        fn put_pool(&mut self) {
            self.put_u64(IMAGE + K_ACTION_POOL, POOL);
            self.put_u64(POOL, ITEMS);
            self.put_u32(POOL + 8, STRIDE);
            self.put_u32(POOL + 0xC, MAX_N);
        }

        fn slot(i: u32) -> u64 {
            ITEMS + u64::from(i) * u64::from(STRIDE)
        }

        fn put_action(&mut self, i: u32, handle: i32, name: u32, flags: u32, id1: u16, id2: u16) {
            let s = Self::slot(i);
            self.put_u32(s + 0x24, name);
            self.put_u32(s + 0x8C, flags);
            self.put_i32(s + 0x248, handle);
            self.put_u16(s + 0x2E8, id1);
            self.put_u16(s + 0x2EA, id2);
        }

        fn mem_u16(&self, addr: u64) -> u16 {
            let mut raw = [0u8; 2];
            for i in 0..2 {
                raw[i] = *self.mem.get(&(addr + i as u64)).unwrap_or(&0);
            }
            u16::from_le_bytes(raw)
        }

        fn mem_u32(&self, addr: u64) -> u32 {
            let mut raw = [0u8; 4];
            for i in 0..4 {
                raw[i] = *self.mem.get(&(addr + i as u64)).unwrap_or(&0);
            }
            u32::from_le_bytes(raw)
        }
    }

    impl Host for Mock {
        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.reads.push((addr, out.len()));
            if self.fail_reads.contains(&addr) {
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

        fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool {
            self.writes.push((addr, data.to_vec()));
            if self.fail_writes.contains(&addr) {
                return false;
            }
            self.put(addr, data);
            true
        }

        fn lock(&mut self, guard: u64) -> bool {
            self.events.push("lock");
            self.lock_calls.push(guard);
            self.lock_ok
        }

        fn unlock(&mut self, guard: u64) -> bool {
            self.events.push("unlock");
            self.unlock_calls.push(guard);
            self.unlock_ok
        }

        fn apply_label(&mut self, handle: i32, text: &[u8]) -> bool {
            self.events.push("apply");
            self.apply_calls.push((handle, text.to_vec()));
            self.apply_ok
        }

        fn ui_app_init(&mut self) -> bool {
            self.events.push("ui_init");
            self.ui_init_calls += 1;
            self.ui_ok
        }

        fn list_mgr_get(&mut self) -> Result<Option<u64>, ()> {
            self.events.push("mgr");
            self.mgr_calls += 1;
            self.mgr_next.pop_front().unwrap_or(Ok(Some(MGR)))
        }

        fn list_insert(
            &mut self,
            mgr: u64,
            text: &[u8],
            b1: u8,
            b2: u8,
            b3: u8,
            index: i32,
        ) -> bool {
            self.events.push("insert");
            self.insert_calls.push((mgr, text.to_vec(), b1, b2, b3, index));
            self.insert_ok
        }
    }

    #[test]
    fn init_checks_build_image_and_all_six_heads() {
        let mut host = Mock::new();
        let mut api = NativeInteractions::new();
        assert_eq!(
            api.init(&mut host, 0, K_BUILD),
            Some("unsupported game build")
        );
        assert_eq!(
            api.init(&mut host, IMAGE, K_BUILD + 1),
            Some("unsupported game build")
        );
        assert!(host.reads.is_empty());
        assert_eq!(api.base(), 0);

        for fail in 0..K_HEAD_CHECKS.len() {
            let mut host = Mock::new();
            for &(offset, bytes, _) in &K_HEAD_CHECKS[..fail] {
                host.put(IMAGE + offset, bytes);
            }
            let mut api = NativeInteractions::new();
            let (offset, bytes, error) = K_HEAD_CHECKS[fail];
            assert_eq!(api.init(&mut host, IMAGE, K_BUILD), Some(error));
            assert_eq!(host.reads.len(), fail + 1);
            assert_eq!(host.reads[fail], (IMAGE + offset, bytes.len()));
            assert_eq!(api.base(), 0);
        }

        let mut host = Mock::new();
        host.put_heads();
        host.put(IMAGE + K_LOCK, &[0u8; K_HEAD_LOCK.len()]);
        let mut api = NativeInteractions::new();
        assert_eq!(
            api.init(&mut host, IMAGE, K_BUILD),
            Some("lock at 0x4B40")
        );
        assert_eq!(host.reads, vec![(IMAGE + K_LOCK, K_HEAD_LOCK.len())]);

        let mut host = Mock::new();
        host.put_heads();
        let mut api = NativeInteractions::new();
        assert_eq!(api.init(&mut host, IMAGE, K_BUILD), None);
        assert_eq!(api.base(), IMAGE);
        assert_eq!(host.reads.len(), 6);
        for (idx, &(offset, bytes, _)) in K_HEAD_CHECKS.iter().enumerate() {
            assert_eq!(host.reads[idx], (IMAGE + offset, bytes.len()));
        }

        host.remove(IMAGE + K_HEAD_CHECKS[2].0 + 3);
        assert_eq!(
            api.init(&mut host, IMAGE, K_BUILD),
            Some("applyText at 0x20F48D0")
        );
        assert_eq!(api.base(), 0);
    }

    #[test]
    fn set_label_text_validates_submits_and_handles_faults() {
        let mut host = Mock::new();
        let mut api = NativeInteractions::new();
        assert_eq!(api.set_label_text(&mut host, 0, b"x"), Some("invalid_handle"));
        assert_eq!(api.set_label_text(&mut host, -1, b"x"), Some("invalid_handle"));
        assert_eq!(api.set_label_text(&mut host, 1, b""), Some("invalid_text"));
        assert_eq!(api.set_label_text(&mut host, 1, b"   "), Some("invalid_text"));
        assert_eq!(api.set_label_text(&mut host, 1, b"bad~"), Some("invalid_text"));
        assert_eq!(
            api.set_label_text(&mut host, 1, &[b'a'; 65]),
            Some("invalid_text")
        );
        assert_eq!(api.set_label_text(&mut host, 1, b"ok"), Some("unsupported"));
        assert!(host.events.is_empty());
        assert!(host.writes.is_empty());

        let (mut host, mut api) = Mock::ready();
        assert_eq!(api.set_label_text(&mut host, 7, b"Hello"), None);
        assert_eq!(host.events, vec!["lock", "apply", "unlock"]);
        assert_eq!(host.lock_calls, vec![IMAGE + K_GUARD]);
        assert_eq!(host.unlock_calls, vec![IMAGE + K_GUARD]);
        assert_eq!(host.apply_calls, vec![(7, b"Hello\0".to_vec())]);
        assert_eq!(api.base(), IMAGE);

        let max = [b'Z'; 64];
        assert_eq!(api.set_label_text(&mut host, 8, &max), None);
        assert_eq!(host.apply_calls[1].0, 8);
        assert_eq!(host.apply_calls[1].1.len(), 65);
        assert_eq!(&host.apply_calls[1].1[..64], &max);
        assert_eq!(host.apply_calls[1].1[64], 0);

        let cafe = "Caf\u{00e9}".as_bytes();
        assert_eq!(api.set_label_text(&mut host, 9, cafe), None);
        let mut wanted = cafe.to_vec();
        wanted.push(0);
        assert_eq!(host.apply_calls[2].1, wanted);

        let (mut host, mut api) = Mock::ready();
        host.apply_ok = false;
        assert_eq!(
            api.set_label_text(&mut host, 7, b"Hello"),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock", "apply", "unlock"]);
        assert_eq!(api.base(), 0);
        assert_eq!(api.set_label_text(&mut host, 7, b"Hello"), Some("unsupported"));

        let (mut host, mut api) = Mock::ready();
        host.unlock_ok = false;
        assert_eq!(
            api.set_label_text(&mut host, 7, b"Hello"),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock", "apply", "unlock"]);
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.lock_ok = false;
        assert_eq!(
            api.set_label_text(&mut host, 7, b"Hello"),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock"]);
        assert!(host.apply_calls.is_empty());
        assert!(host.unlock_calls.is_empty());
        assert_eq!(api.base(), 0);
    }

    #[test]
    fn insert_list_menu_item_drives_ui_flow_and_errors() {
        let mut host = Mock::new();
        let mut api = NativeInteractions::new();
        assert_eq!(api.insert_list_menu_item(&mut host, b"", true, true, true, 0), Some("invalid_text"));
        assert_eq!(api.insert_list_menu_item(&mut host, b"Item", true, true, true, 0), Some("unsupported"));
        assert!(host.events.is_empty());

        let (mut host, mut api) = Mock::ready();
        assert_eq!(api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3), None);
        assert_eq!(
            host.events,
            vec!["lock", "ui_init", "mgr", "insert", "unlock"]
        );
        assert_eq!(host.lock_calls, vec![IMAGE + K_GUARD]);
        assert_eq!(host.ui_init_calls, 1);
        assert_eq!(host.mgr_calls, 1);
        assert_eq!(
            host.insert_calls,
            vec![(MGR, b"Item\0".to_vec(), 1, 0, 1, 3)]
        );
        assert_eq!(api.base(), IMAGE);

        let max = [b'Q'; 64];
        assert_eq!(
            api.insert_list_menu_item(&mut host, &max, false, false, false, -2),
            None
        );
        let call = &host.insert_calls[1];
        assert_eq!(call.0, MGR);
        assert_eq!(call.1.len(), 65);
        assert_eq!(&call.1[..64], &max);
        assert_eq!(call.1[64], 0);
        assert_eq!((call.2, call.3, call.4, call.5), (0, 0, 0, -2));

        let (mut host, mut api) = Mock::ready();
        host.mgr_next.push_back(Ok(None));
        assert_eq!(
            api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3),
            Some("no_list_mgr")
        );
        assert_eq!(
            host.events,
            vec!["lock", "ui_init", "mgr", "unlock"]
        );
        assert!(host.insert_calls.is_empty());
        assert_eq!(api.base(), IMAGE);

        let (mut host, mut api) = Mock::ready();
        host.mgr_next.push_back(Err(()));
        assert_eq!(
            api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3),
            Some("game_fault")
        );
        assert_eq!(
            host.events,
            vec!["lock", "ui_init", "mgr", "unlock"]
        );
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.ui_ok = false;
        assert_eq!(
            api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock", "ui_init", "unlock"]);
        assert_eq!(host.mgr_calls, 0);
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.insert_ok = false;
        assert_eq!(
            api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3),
            Some("game_fault")
        );
        assert_eq!(
            host.events,
            vec!["lock", "ui_init", "mgr", "insert", "unlock"]
        );
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.lock_ok = false;
        assert_eq!(
            api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock"]);
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.mgr_next.push_back(Ok(None));
        host.unlock_ok = false;
        assert_eq!(
            api.insert_list_menu_item(&mut host, b"Item", true, false, true, 3),
            Some("game_fault")
        );
        assert_eq!(
            host.events,
            vec!["lock", "ui_init", "mgr", "unlock"]
        );
        assert_eq!(api.base(), 0);
    }

    impl Mock {
        fn put_pool_custom(&mut self, items: u64, stride: u32, max_n: u32) {
            self.put_u64(IMAGE + K_ACTION_POOL, POOL);
            self.put_u64(POOL, items);
            self.put_u32(POOL + 8, stride);
            self.put_u32(POOL + 0xC, max_n);
        }
    }

    #[test]
    fn get_action_input_validates_handles_and_pool_limits() {
        let mut host = Mock::new();
        let mut api = NativeInteractions::new();
        assert_eq!(api.get_action_input(&mut host, 1), None);
        assert!(host.reads.is_empty());

        let (mut host, mut api) = Mock::ready();
        host.reads.clear();
        assert_eq!(api.get_action_input(&mut host, 0), None);
        assert_eq!(api.get_action_input(&mut host, -4), None);
        assert!(host.reads.is_empty());

        host.put_u64(IMAGE + K_ACTION_POOL, 0);
        assert_eq!(api.get_action_input(&mut host, 10), None);
        assert_eq!(api.base(), IMAGE);

        let (mut host, mut api) = Mock::ready();
        assert_eq!(api.get_action_input(&mut host, 10), None);
        assert_eq!(api.base(), 0);

        for &(items, stride, max_n) in &[
            (ITEMS, 0x2FFu32, 1u32),
            (ITEMS, 0x2001, 1),
            (ITEMS, 0x300, 0),
            (ITEMS, 0x300, 32769),
            (0, 0x300, 1),
        ] {
            let (mut host, mut api) = Mock::ready();
            host.put_pool_custom(items, stride, max_n);
            host.reads.clear();
            assert_eq!(api.get_action_input(&mut host, 10), None);
            assert_eq!(api.base(), IMAGE);
            assert_eq!(host.reads.len(), 4);
        }

        for &(stride, max_n) in &[(0x300u32, 32768u32), (0x2000, 1)] {
            let (mut host, mut api) = Mock::ready();
            host.put_pool_custom(ITEMS, stride, max_n);
            let s = ITEMS;
            host.put_i32(s + 0x248, 10);
            host.put_u16(s + 0x2E8, 41);
            host.put_u16(s + 0x2EA, 42);
            assert_eq!(api.get_action_input(&mut host, 10), Some((41, 42)));
            assert_eq!(api.base(), IMAGE);
        }
    }

    #[test]
    fn get_action_input_scans_slots_and_reports_faults() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 1, NAME, 0, 0, 0);
        host.put_action(1, 10, NAME, 0, 0x1234, 0x5678);
        host.put_action(2, 11, NAME, 0, 9, 9);
        host.put_action(3, 13, NAME, 0, 9, 9);
        host.reads.clear();
        assert_eq!(api.get_action_input(&mut host, 10), Some((0x1234, 0x5678)));
        assert_eq!(
            host.reads,
            vec![
                (IMAGE + K_ACTION_POOL, 8),
                (POOL, 8),
                (POOL + 8, 4),
                (POOL + 0xC, 4),
                (ITEMS + 0x248, 4),
                (ITEMS + u64::from(STRIDE) + 0x248, 4),
                (ITEMS + u64::from(STRIDE) + 0x2E8, 2),
                (ITEMS + u64::from(STRIDE) + 0x2EA, 2),
            ]
        );
        assert_eq!(api.base(), IMAGE);

        assert_eq!(api.get_action_input(&mut host, 12), None);
        assert_eq!(api.base(), IMAGE);

        host.fail_reads
            .insert(ITEMS + u64::from(STRIDE) + 0x248);
        assert_eq!(api.get_action_input(&mut host, 10), None);
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.fail_reads.insert(ITEMS + 0x2EA);
        assert_eq!(api.get_action_input(&mut host, 10), None);
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.fail_reads.insert(ITEMS + 0x2E8);
        host.reads.clear();
        assert_eq!(api.get_action_input(&mut host, 10), None);
        assert_eq!(api.base(), 0);
        assert_eq!(host.reads.last(), Some(&(ITEMS + 0x2E8, 2)));
    }

    #[test]
    fn set_action_input_validates_and_tracks_original_values() {
        let mut host = Mock::new();
        let mut api = NativeInteractions::new();
        assert_eq!(
            api.set_action_input(&mut host, "r", 0, 1, 2),
            Some("invalid_handle")
        );
        assert_eq!(
            api.set_action_input(&mut host, "r", 10, 1, 2),
            Some("unsupported")
        );
        assert!(host.reads.is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        let s = ITEMS;

        assert_eq!(api.set_action_input(&mut host, "resA", 10, 7, 8), None);
        assert_eq!(host.mem_u16(s + 0x2E8), 7);
        assert_eq!(host.mem_u16(s + 0x2EA), 8);
        assert_eq!(
            host.writes,
            vec![
                (s + 0x2E8, 7u16.to_le_bytes().to_vec()),
                (s + 0x2EA, 8u16.to_le_bytes().to_vec()),
            ]
        );
        assert_eq!(host.lock_calls, vec![IMAGE + K_GUARD]);
        assert_eq!(host.unlock_calls, vec![IMAGE + K_GUARD]);
        assert_eq!(
            api.inputs(),
            &[Input {
                handle: 10,
                was1: 5,
                was2: 6,
                set1: 7,
                set2: 8,
                resource: "resA".to_string(),
            }]
        );
        assert_eq!(api.get_action_input(&mut host, 10), Some((7, 8)));

        assert_eq!(api.set_action_input(&mut host, "resA", 10, 11, 12), None);
        let rec = &api.inputs()[0];
        assert_eq!((rec.was1, rec.was2, rec.set1, rec.set2), (5, 6, 11, 12));
        assert_eq!(rec.resource, "resA");

        host.put_u16(s + 0x2E8, 20);
        host.put_u16(s + 0x2EA, 21);
        assert_eq!(api.set_action_input(&mut host, "resB", 10, 30, 31), None);
        let rec = &api.inputs()[0];
        assert_eq!((rec.was1, rec.was2, rec.set1, rec.set2), (20, 21, 30, 31));
        assert_eq!(rec.resource, "resB");
        assert_eq!(host.mem_u16(s + 0x2E8), 30);
        assert_eq!(host.mem_u16(s + 0x2EA), 31);
        assert_eq!(api.inputs().len(), 1);
    }

    #[test]
    fn set_action_input_reports_missing_faults_and_leaves_record_clean() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 5, 6);
        assert_eq!(api.set_action_input(&mut host, "r", 99, 1, 2), Some("not_found"));
        assert_eq!(api.base(), IMAGE);
        assert!(host.lock_calls.is_empty());
        assert!(host.writes.is_empty());
        assert!(api.inputs().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.fail_reads.insert(ITEMS + 0x2E8);
        assert_eq!(
            api.set_action_input(&mut host, "r", 10, 1, 2),
            Some("game_fault")
        );
        assert_eq!(api.base(), 0);
        assert!(host.lock_calls.is_empty());
        assert!(host.writes.is_empty());
        assert!(api.inputs().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.fail_writes.insert(ITEMS + 0x2EA);
        assert_eq!(
            api.set_action_input(&mut host, "r", 10, 1, 2),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(api.base(), 0);
        assert!(api.inputs().is_empty());
        assert_eq!(host.mem_u16(ITEMS + 0x2E8), 1);
        assert_eq!(host.mem_u16(ITEMS + 0x2EA), 6);

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.lock_ok = false;
        assert_eq!(
            api.set_action_input(&mut host, "r", 10, 1, 2),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock"]);
        assert!(host.writes.is_empty());
        assert_eq!(api.base(), 0);
        assert!(api.inputs().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.unlock_ok = false;
        assert_eq!(
            api.set_action_input(&mut host, "r", 10, 1, 2),
            Some("game_fault")
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(host.mem_u16(ITEMS + 0x2E8), 1);
        assert_eq!(host.mem_u16(ITEMS + 0x2EA), 2);
        assert_eq!(api.base(), 0);
        assert!(api.inputs().is_empty());
    }

    #[test]
    fn hide_actions_by_name_sets_bits_records_and_locks_once() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.put_action(1, 11, NAME, 1 << 5, 0, 0);
        host.put_action(2, 12, OTHER_NAME, 0, 0, 0);
        host.put_action(3, 13, NAME, K_HIDE_BITS | 1, 0, 0);
        host.writes.clear();
        host.events.clear();

        let updated = api.set_actions_by_name_hidden(&mut host, "resA", NAME, true);
        assert_eq!(updated, 3);
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(host.lock_calls, vec![IMAGE + K_GUARD]);
        assert_eq!(
            host.writes,
            vec![
                (ITEMS + 0x8C, K_HIDE_BITS.to_le_bytes().to_vec()),
                (
                    ITEMS + u64::from(STRIDE) + 0x8C,
                    K_HIDE_BITS.to_le_bytes().to_vec()
                ),
            ]
        );
        assert_eq!(host.mem_u32(ITEMS + 0x8C), K_HIDE_BITS);
        assert_eq!(
            host.mem_u32(ITEMS + u64::from(STRIDE) + 0x8C),
            K_HIDE_BITS
        );
        assert_eq!(
            host.mem_u32(ITEMS + 2 * u64::from(STRIDE) + 0x8C),
            0
        );
        assert_eq!(
            host.mem_u32(ITEMS + 3 * u64::from(STRIDE) + 0x8C),
            K_HIDE_BITS | 1
        );
        assert_eq!(
            api.hidden(),
            &[
                Hidden {
                    index: 0,
                    handle: 10,
                    name: NAME,
                    bits: K_HIDE_BITS
                },
                Hidden {
                    index: 1,
                    handle: 11,
                    name: NAME,
                    bits: 1 << 28
                },
            ]
        );
        assert_eq!(
            api.hiders(),
            &[Hider {
                name: NAME,
                resource: "resA".to_string()
            }]
        );
        assert_eq!(api.base(), IMAGE);

        host.writes.clear();
        host.events.clear();
        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resB", NAME, true),
            3
        );
        assert!(host.writes.is_empty());
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(
            api.hiders(),
            &[
                Hider {
                    name: NAME,
                    resource: "resA".to_string()
                },
                Hider {
                    name: NAME,
                    resource: "resB".to_string()
                },
            ]
        );
        assert_eq!(api.hidden().len(), 2);

        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resA", NAME, true),
            3
        );
        assert_eq!(api.hiders().len(), 2);

        let mut fresh_host = Mock::new();
        let mut fresh = NativeInteractions::new();
        assert_eq!(fresh.set_actions_by_name_hidden(&mut fresh_host, "r", NAME, true), -1);
        assert!(fresh_host.reads.is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.reads.clear();
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "r", 0, true), -1);
        assert!(host.reads.is_empty());
        assert!(host.lock_calls.is_empty());
    }

    #[test]
    fn hide_actions_reports_faults_and_preserves_unlock() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.fail_reads.insert(ITEMS + 0x8C);
        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resA", NAME, true),
            -1
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(api.base(), 0);
        assert!(api.hidden().is_empty());
        assert!(api.hiders().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.fail_writes.insert(ITEMS + 0x8C);
        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resA", NAME, true),
            -1
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(api.base(), 0);
        assert_eq!(
            api.hidden(),
            &[Hidden {
                index: 0,
                handle: 10,
                name: NAME,
                bits: K_HIDE_BITS
            }]
        );
        assert_eq!(host.mem_u32(ITEMS + 0x8C), 0);
        assert!(api.hiders().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.lock_ok = false;
        host.reads.clear();
        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resA", NAME, true),
            -1
        );
        assert_eq!(host.events, vec!["lock"]);
        assert!(host.reads.is_empty());
        assert_eq!(api.base(), 0);

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.unlock_ok = false;
        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resA", NAME, true),
            -1
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(api.base(), 0);
        assert_eq!(host.mem_u32(ITEMS + 0x8C), K_HIDE_BITS);
        assert_eq!(api.hidden().len(), 1);
        assert!(api.hiders().is_empty());
    }

    #[test]
    fn showing_by_name_clears_bits_and_forgets_all_hiders() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.put_action(1, 11, NAME, 1 << 5, 0, 0);
        host.put_action(2, 12, OTHER_NAME, 0, 0, 0);
        host.put_action(3, 13, NAME, K_HIDE_BITS | 1, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 3);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resB", NAME, true), 3);
        host.put_u32(ITEMS + 0x8C, K_HIDE_BITS);
        host.put_u32(ITEMS + u64::from(STRIDE) + 0x8C, K_HIDE_BITS);
        host.put_u32(ITEMS + 3 * u64::from(STRIDE) + 0x8C, K_HIDE_BITS | 1);
        host.writes.clear();
        host.events.clear();

        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resC", NAME, false),
            3
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(host.mem_u32(ITEMS + 0x8C), 0);
        assert_eq!(host.mem_u32(ITEMS + u64::from(STRIDE) + 0x8C), 0);
        assert_eq!(
            host.mem_u32(ITEMS + 2 * u64::from(STRIDE) + 0x8C),
            0
        );
        assert_eq!(
            host.mem_u32(ITEMS + 3 * u64::from(STRIDE) + 0x8C),
            1
        );
        assert_eq!(host.writes.len(), 3);
        assert!(api.hiders().is_empty());
        assert!(api.hidden().is_empty());
        assert_eq!(api.base(), IMAGE);

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 2);
        host.put_action(0, 10, NAME, 0, 0, 0);
        host.put_action(1, 11, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 2);
        host.put_action(0, 10, NAME, K_HIDE_BITS, 0, 0);
        host.put_action(1, 11, NAME, K_HIDE_BITS, 0, 0);
        host.fail_writes.insert(ITEMS + u64::from(STRIDE) + 0x8C);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resB", NAME, false), -1);
        assert_eq!(host.events.last(), Some(&"unlock"));
        assert_eq!(api.base(), 0);
        assert_eq!(host.mem_u32(ITEMS + 0x8C), 0);
        assert_eq!(
            host.mem_u32(ITEMS + u64::from(STRIDE) + 0x8C),
            K_HIDE_BITS
        );
        assert_eq!(api.hiders().len(), 1);
        assert_eq!(api.hidden().len(), 2);
    }

    fn flag(host: &Mock, index: u32) -> u32 {
        host.mem_u32(ITEMS + u64::from(index) * u64::from(STRIDE) + 0x8C)
    }

    #[test]
    fn resource_stopped_restores_inputs_and_unhides_shared_names() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        host.put_action(1, 11, OTHER_NAME, 0, 9, 9);
        host.put_action(2, 12, NAME, 0, 0, 0);
        host.put_action(3, 13, NAME, 0, 3, 4);
        assert_eq!(api.set_action_input(&mut host, "resA", 10, 7, 8), None);
        assert_eq!(api.set_action_input(&mut host, "resB", 11, 44, 55), None);
        assert_eq!(api.set_action_input(&mut host, "resA", 12, 1, 2), None);
        host.put_u16(ITEMS + 2 * u64::from(STRIDE) + 0x2E8, 99);
        host.put_u16(ITEMS + 2 * u64::from(STRIDE) + 0x2EA, 98);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 3);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resB", NAME, true), 3);
        assert_eq!(
            api.set_actions_by_name_hidden(&mut host, "resB", OTHER_NAME, true),
            1
        );
        host.put_action(3, 77, NAME, 5, 0, 0);
        assert_eq!(flag(&host, 0), K_HIDE_BITS);
        assert_eq!(flag(&host, 1), K_HIDE_BITS);
        assert_eq!(flag(&host, 2), K_HIDE_BITS);
        assert_eq!(flag(&host, 3), 5);
        assert_eq!(api.hidden().len(), 4);
        assert_eq!(api.hiders().len(), 3);

        host.events.clear();
        host.writes.clear();
        host.lock_calls.clear();
        host.unlock_calls.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(api.base(), IMAGE);
        assert_eq!(host.mem_u16(ITEMS + 0x2E8), 5);
        assert_eq!(host.mem_u16(ITEMS + 0x2EA), 6);
        assert_eq!(host.mem_u16(ITEMS + u64::from(STRIDE) + 0x2E8), 44);
        assert_eq!(host.mem_u16(ITEMS + u64::from(STRIDE) + 0x2EA), 55);
        assert_eq!(host.mem_u16(ITEMS + 2 * u64::from(STRIDE) + 0x2E8), 99);
        assert_eq!(host.mem_u16(ITEMS + 2 * u64::from(STRIDE) + 0x2EA), 98);
        assert_eq!(
            host.writes,
            vec![
                (
                    ITEMS + 0x2E8,
                    5u16.to_le_bytes().to_vec()
                ),
                (
                    ITEMS + 0x2EA,
                    6u16.to_le_bytes().to_vec()
                ),
            ]
        );
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(
            api.inputs(),
            &[Input {
                handle: 11,
                was1: 9,
                was2: 9,
                set1: 44,
                set2: 55,
                resource: "resB".to_string(),
            }]
        );
        assert_eq!(
            api.hiders(),
            &[
                Hider {
                    name: NAME,
                    resource: "resB".to_string()
                },
                Hider {
                    name: OTHER_NAME,
                    resource: "resB".to_string()
                },
            ]
        );
        assert_eq!(api.hidden().len(), 4);

        host.events.clear();
        host.writes.clear();
        api.resource_stopped(&mut host, "resA");
        assert!(host.events.is_empty());
        assert!(host.writes.is_empty());
        assert_eq!(api.hidden().len(), 4);

        host.events.clear();
        host.writes.clear();
        host.lock_calls.clear();
        host.unlock_calls.clear();
        api.resource_stopped(&mut host, "resB");
        assert_eq!(api.base(), IMAGE);
        assert!(api.inputs().is_empty());
        assert!(api.hiders().is_empty());
        assert!(api.hidden().is_empty());
        assert_eq!(host.mem_u16(ITEMS + u64::from(STRIDE) + 0x2E8), 9);
        assert_eq!(host.mem_u16(ITEMS + u64::from(STRIDE) + 0x2EA), 9);
        assert_eq!(host.mem_u16(ITEMS + 2 * u64::from(STRIDE) + 0x2E8), 99);
        assert_eq!(flag(&host, 0), 0);
        assert_eq!(flag(&host, 1), 0);
        assert_eq!(flag(&host, 2), 0);
        assert_eq!(flag(&host, 3), 5);
        assert_eq!(host.lock_calls.len(), 3);
        assert_eq!(host.unlock_calls.len(), 3);
        assert_eq!(host.events, vec!["lock", "unlock", "lock", "unlock", "lock", "unlock"]);
        assert_eq!(
            host.writes,
            vec![
                (ITEMS + u64::from(STRIDE) + 0x2E8, 9u16.to_le_bytes().to_vec()),
                (ITEMS + u64::from(STRIDE) + 0x2EA, 9u16.to_le_bytes().to_vec()),
                (ITEMS + 0x8C, 0u32.to_le_bytes().to_vec()),
                (ITEMS + 2 * u64::from(STRIDE) + 0x8C, 0u32.to_le_bytes().to_vec()),
                (ITEMS + u64::from(STRIDE) + 0x8C, 0u32.to_le_bytes().to_vec()),
            ]
        );
    }

    #[test]
    fn show_raw_skips_changed_slots_and_uses_unchecked_max_count() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        for i in 0..4u32 {
            host.put_action(i, 10 + i as i32, NAME, 0, 0, 0);
        }
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 4);
        host.put_i32(ITEMS + 0x248, 77);
        host.put_u32(ITEMS + u64::from(STRIDE) + 0x24, OTHER_NAME);
        host.put_u32(POOL + 0xC, 2);
        host.events.clear();
        host.writes.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(api.base(), IMAGE);
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert!(host.writes.is_empty());
        for i in 0..4 {
            assert_eq!(flag(&host, i), K_HIDE_BITS, "slot {i}");
        }
        assert!(api.hidden().is_empty());
        assert!(api.hiders().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
        host.put_u32(POOL + 0xC, 0);
        host.writes.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(flag(&host, 0), K_HIDE_BITS);
        assert!(api.hidden().is_empty());
        assert_eq!(api.base(), IMAGE);

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
        host.put_u32(POOL + 0xC, 32769);
        host.writes.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(flag(&host, 0), 0);
        assert!(api.hidden().is_empty());
        assert_eq!(api.base(), IMAGE);
    }

    #[test]
    fn show_raw_skips_bad_stride_and_handles_faults_and_zero_base() {
        for &(items, stride) in &[(ITEMS, 0x2001u32), (0, 0x300u32), (ITEMS, 0x2FFu32)] {
            let (mut host, mut api) = Mock::ready();
            host.put_pool_custom(ITEMS, STRIDE, 1);
            host.put_action(0, 10, NAME, 0, 0, 0);
            assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
            host.put_u64(POOL, items);
            host.put_u32(POOL + 8, stride);
            host.writes.clear();
            host.events.clear();
            api.resource_stopped(&mut host, "resA");
            assert_eq!(api.base(), IMAGE);
            assert_eq!(flag(&host, 0), K_HIDE_BITS);
            assert_eq!(host.events, vec!["lock", "unlock"]);
            assert!(host.writes.is_empty());
            assert!(api.hidden().is_empty());
            assert!(api.hiders().is_empty());
        }

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
        host.fail_reads.insert(ITEMS + 0x8C);
        host.events.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(api.base(), 0);
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(flag(&host, 0), K_HIDE_BITS);
        assert!(api.hidden().is_empty());
        assert!(api.hiders().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
        host.lock_ok = false;
        host.events.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(api.base(), 0);
        assert_eq!(host.events, vec!["lock"]);
        assert_eq!(flag(&host, 0), K_HIDE_BITS);
        assert!(api.hidden().is_empty());
        assert!(api.hiders().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
        host.unlock_ok = false;
        host.events.clear();
        api.resource_stopped(&mut host, "resA");
        assert_eq!(api.base(), 0);
        assert_eq!(host.events, vec!["lock", "unlock"]);
        assert_eq!(flag(&host, 0), 0);
        assert!(api.hidden().is_empty());
        assert!(api.hiders().is_empty());

        let (mut host, mut api) = Mock::ready();
        host.put_pool_custom(ITEMS, STRIDE, 1);
        host.put_action(0, 10, NAME, 0, 0, 0);
        assert_eq!(api.set_actions_by_name_hidden(&mut host, "resA", NAME, true), 1);
        api.base = 0;
        host.events.clear();
        host.writes.clear();
        api.resource_stopped(&mut host, "resA");
        assert!(host.events.is_empty());
        assert!(host.writes.is_empty());
        assert_eq!(flag(&host, 0), K_HIDE_BITS);
        assert!(api.hidden().is_empty());
        assert!(api.hiders().is_empty());
    }

    #[test]
    fn resource_stopped_without_base_drops_input_records() {
        let (mut host, mut api) = Mock::ready();
        host.put_pool();
        host.put_action(0, 10, NAME, 0, 5, 6);
        assert_eq!(api.set_action_input(&mut host, "resA", 10, 7, 8), None);
        api.base = 0;
        host.events.clear();
        host.writes.clear();
        api.resource_stopped(&mut host, "resA");
        assert!(host.events.is_empty());
        assert!(host.writes.is_empty());
        assert_eq!(host.mem_u16(ITEMS + 0x2E8), 7);
        assert_eq!(host.mem_u16(ITEMS + 0x2EA), 8);
        assert!(api.inputs().is_empty());
    }
}
