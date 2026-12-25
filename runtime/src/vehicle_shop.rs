use crate::outfit_metaped::GameFn;
use crate::pendingguard::{
    K_OBJECT_FROM_REF_HEAD, K_OBJECT_FROM_REF_RVA, K_OBJECT_FROM_REF_WHAT,
};
use crate::tuning_pace::{Change, Pace};
use crate::tuning_replica::{
    self, Equipment, Hashes, Shop as TuningShop, Snapshot, K_MAX_INSTALLED, K_MAX_ITEMS,
    K_MAX_SLOTS,
};
use crate::vehicle_refit::{self, plausible_ptr, ShopRef};
use crate::wire::ENTITY_VEHICLE;

pub use crate::vehsync::{K_FIT_MOD_ITEM, K_PRESET_AT, K_REMOVE_MOD_ITEM};
pub use crate::vehicle_refit::{
    K_CATALOGUE, K_COUNT_AT, K_ENTER_RVA, K_GUARD, K_HASH_AT, K_INSTALL_RVA, K_ITEMS_AT,
    K_KIT_AT, K_LEAVE_RVA, K_RECORDS, K_REMOVE_RVA, K_STANDALONE,
};

pub const K_BUILD: u32 = 1_794_606_036;
pub const K_GET_ITEM_SLOT: u64 = 0xAC7E_989C_A030_3B7A;

pub const K_OBJECT_FROM_REF: GameFn = GameFn {
    rva: K_OBJECT_FROM_REF_RVA,
    head: K_OBJECT_FROM_REF_HEAD,
    what: K_OBJECT_FROM_REF_WHAT,
};

pub const K_LOOK_COMP: GameFn = GameFn {
    rva: 0x04E6_8150,
    head: [
        0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A, 0x81,
        0xE1,
    ],
    what: "appearance lookup",
};

pub const K_SLOTS: GameFn = GameFn {
    rva: 0x0381_6DB0,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC,
        0x38,
    ],
    what: "tuning slots",
};

pub const K_OPTIONS: GameFn = GameFn {
    rva: 0x0381_7190,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC,
        0x48,
    ],
    what: "slot options",
};

pub const K_FREE: GameFn = GameFn {
    rva: 0x04D9_C130,
    head: [
        0xE9, 0x1B, 0x00, 0x00, 0x00, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC,
        0xCC,
    ],
    what: "tuning list release",
};

pub const K_READ: GameFn = GameFn {
    rva: 0x0124_4DC0,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30,
        0x48,
    ],
    what: "fitted item",
};

pub const K_INSTALL: GameFn = GameFn {
    rva: 0x03D1_E560,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC,
        0x58,
    ],
    what: "install definition",
};

pub const K_REMOVE: GameFn = GameFn {
    rva: 0x03D1_E200,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x68, 0x48, 0x89, 0xCE,
        0x48,
    ],
    what: "remove definition",
};

pub const K_ENTER: GameFn = GameFn {
    rva: 0x0000_4B40,
    head: [
        0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C,
        0x48,
    ],
    what: "tuning lock",
};

pub const K_LEAVE: GameFn = GameFn {
    rva: 0x04D9_DAB0,
    head: [
        0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF,
        0xFF,
    ],
    what: "tuning unlock",
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameList {
    pub capacity: u32,
    pub count: u32,
    pub data: u64,
    pub reserved: [u64; 2],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub left: bool,
    pub spawned: bool,
    pub ped: u64,
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn head_matches(&mut self, base: u64, rva: u32) -> bool;
    fn log(&mut self, line: &str);
    fn fault(&mut self) -> &'static str;
    fn faulted(&mut self) -> bool;
    fn now_ms(&mut self) -> u64;
    fn vehicle_valid(&mut self, vehicle: u64) -> bool;
    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)>;
    fn does_entity_exist(&mut self, vehicle: u64) -> bool;
    fn vehicle_model_of(&mut self, vehicle: u64) -> Option<u64>;
    fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64>;
    fn remote(&mut self, copy_net: u16) -> Option<Remote>;
    fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool);
    fn net_owner(&mut self, net: u16) -> Option<u32>;
    fn my_id(&mut self) -> u32;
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
    fn call_slots(&mut self, addr: u64, id: u32, items: &mut GameList) -> bool;
    fn call_options(&mut self, addr: u64, id: u32, slot: u32, items: &mut GameList) -> bool;
    fn call_free(&mut self, addr: u64, data: u64) -> bool;
    fn call_read(&mut self, addr: u64, item: &mut u32, id: u32, hash: u32) -> bool;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn fit_mod(&mut self, vehicle: u64, item: u32) -> bool;
    fn remove_mod(&mut self, vehicle: u64, old: u32) -> bool;
    fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shop {
    pub vehicle: u64,
    pub base: u64,
    pub component: u64,
    pub id: u32,
    pub copy_net: u16,
}

impl Shop {
    pub fn new(vehicle: u64) -> Self {
        Shop {
            vehicle,
            ..Shop::default()
        }
    }

    fn heads_ok<H: Host + ?Sized>(&self, host: &mut H) -> bool {
        host.head_matches(self.base, K_OBJECT_FROM_REF.rva)
            && host.head_matches(self.base, K_LOOK_COMP.rva)
            && host.head_matches(self.base, K_READ.rva)
            && host.head_matches(self.base, K_SLOTS.rva)
            && host.head_matches(self.base, K_OPTIONS.rva)
            && host.head_matches(self.base, K_FREE.rva)
    }

    pub fn open<H: Host + ?Sized>(&mut self, host: &mut H) -> Option<&'static str> {
        if host.faulted() {
            return Some("tuning disabled after engine fault");
        }
        self.base = host.game_base();
        if self.base == 0 || host.game_version() != K_BUILD || !self.heads_ok(host) {
            return Some("unverified game build");
        }
        if !host.vehicle_valid(self.vehicle) {
            return Some("invalid vehicle");
        }
        let Some((object, id)) = host.vehicle_object(self.vehicle) else {
            return Some("invalid vehicle");
        };
        self.id = id;
        if !plausible_ptr(object) || !host.does_entity_exist(self.vehicle) {
            return Some("invalid vehicle");
        }
        let addr = self.base.wrapping_add(u64::from(K_LOOK_COMP.rva));
        let Some(component) = host.call_look_comp(addr, self.id) else {
            return Some(host.fault());
        };
        self.component = component;
        if !plausible_ptr(self.component) {
            return Some("vehicle has no tuning component");
        }
        None
    }

    pub fn writable<H: Host + ?Sized>(&self, host: &mut H) -> bool {
        if self.copy_net != 0 {
            return match host.remote(self.copy_net) {
                Some(rm) => {
                    rm.kind == ENTITY_VEHICLE
                        && !rm.left
                        && rm.spawned
                        && rm.ped == self.vehicle
                }
                None => false,
            };
        }
        let (net, shared) = host.shared_vehicle_net(self.vehicle);
        let owner = host.net_owner(net);
        if !shared {
            return true;
        }
        if net == 0 {
            return false;
        }
        let my = host.my_id();
        my > 0 && owner == Some(my)
    }

    pub fn identity<H: Host + ?Sized>(
        &self,
        host: &mut H,
        out: &mut Snapshot,
    ) -> Option<&'static str> {
        let Some(model) = host.vehicle_model_of(self.vehicle) else {
            return Some(host.fault());
        };
        out.model = model;
        if out.model == 0 {
            return Some("unreadable tuning identity");
        }
        let Some(kit) = host.read_u32(self.component.wrapping_add(K_KIT_AT)) else {
            return Some("unreadable tuning identity");
        };
        out.kit = kit;
        let Some(preset) = host.read_u32(self.component.wrapping_add(u64::from(K_PRESET_AT))) else {
            return Some("unreadable tuning identity");
        };
        out.preset = preset;
        None
    }

    pub fn installed<H: Host + ?Sized>(
        &self,
        host: &mut H,
        out: &mut Hashes,
    ) -> Option<&'static str> {
        let Some(count) = host.read_u32(self.component.wrapping_add(K_COUNT_AT)) else {
            return Some("invalid fitted item list");
        };
        if count as usize > K_MAX_INSTALLED {
            return Some("invalid fitted item list");
        }
        let Some(definitions) = host.read_u64(self.component.wrapping_add(K_ITEMS_AT)) else {
            return Some("invalid fitted item list");
        };
        if count != 0 && !plausible_ptr(definitions) {
            return Some("invalid fitted item list");
        }
        out.resize(count as usize, 0);
        for i in 0..count as usize {
            let Some(def) = host.read_u64(definitions.wrapping_add(i as u64 * 8)) else {
                return Some("unreadable fitted item");
            };
            if !plausible_ptr(def) {
                return Some("unreadable fitted item");
            }
            let Some(hash) = host.read_u32(def.wrapping_add(K_HASH_AT)) else {
                return Some("unreadable fitted item");
            };
            out[i] = hash;
        }
        None
    }

    pub fn waiting<H: Host + ?Sized>(
        &self,
        host: &mut H,
        pending: &mut bool,
    ) -> Option<&'static str> {
        *pending = false;
        for offset in [0x288u64, 0x290u64] {
            let Some(queue) = host.read_u64(self.component.wrapping_add(offset)) else {
                return Some("invalid tuning queue");
            };
            let mut n = 0u32;
            if queue != 0 {
                if !plausible_ptr(queue) {
                    return Some("invalid tuning queue");
                }
                let Some(count) = host.read_u32(queue.wrapping_add(0xC)) else {
                    return Some("invalid tuning queue");
                };
                if count > 4096 {
                    return Some("invalid tuning queue");
                }
                n = count;
            }
            if n != 0 {
                *pending = true;
            }
        }
        None
    }

    pub fn catalogue_each<H: Host + ?Sized, F: FnMut(u32, u64, bool) -> bool>(
        &self,
        host: &mut H,
        mut visit: F,
    ) -> bool {
        let Some(fitted) = host.read_u32(self.component.wrapping_add(K_COUNT_AT)) else {
            return false;
        };
        if fitted == 0 || fitted as usize > K_MAX_INSTALLED {
            return false;
        }
        let Some(definitions) = host.read_u64(self.component.wrapping_add(K_ITEMS_AT)) else {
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
        let Some(catalogue) = host.read_u64(self.base.wrapping_add(K_CATALOGUE)) else {
            return false;
        };
        if !plausible_ptr(catalogue) {
            return false;
        }
        let Some(records) = host.read_u64(self.base.wrapping_add(K_RECORDS)) else {
            return false;
        };
        if !plausible_ptr(records) {
            return false;
        }
        let Some(count) = host.read_u32(catalogue.wrapping_add(0x14)) else {
            return false;
        };
        if count == 0 || count > 262144 {
            return false;
        }
        let Some(offsets) = host.read_u64(catalogue.wrapping_add(0x18)) else {
            return false;
        };
        if !plausible_ptr(offsets) {
            return false;
        }
        let mut raw = vec![0u8; count as usize * 4];
        if !host.read_bytes(offsets, &mut raw) {
            return false;
        }
        let mut table = Vec::with_capacity(count as usize);
        for chunk in raw.chunks_exact(4) {
            table.push(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        let mut anchored = false;
        for &off in &table {
            if off != 0 && records.wrapping_add(u64::from(off)) == anchor {
                anchored = true;
                break;
            }
        }
        if !anchored {
            return false;
        }
        for &off in &table {
            if off == 0 {
                continue;
            }
            let definition = records.wrapping_add(u64::from(off));
            if !plausible_ptr(definition) {
                return false;
            }
            let Some(alone) = host.read_u8(definition.wrapping_add(K_STANDALONE)) else {
                return false;
            };
            if alone > 1 {
                return false;
            }
            let Some(hash) = host.read_u32(definition.wrapping_add(K_HASH_AT)) else {
                return false;
            };
            if hash != 0 && !visit(hash, definition, alone != 0) {
                return false;
            }
        }
        true
    }

    pub fn links<H: Host + ?Sized>(&self, host: &mut H, linked: &mut Hashes) -> bool {
        let mut result = Hashes::new();
        let ok = self.catalogue_each(host, |hash, _, alone| {
            if !alone {
                result.push(hash);
            }
            true
        });
        if !ok {
            return false;
        }
        *linked = result;
        true
    }

    pub fn apply<H: Host + ?Sized>(
        &self,
        host: &mut H,
        now: &Snapshot,
        remove: &Hashes,
        add: &Hashes,
    ) -> Option<&'static str> {
        let shop_ref = ShopRef {
            vehicle: self.vehicle,
            base: self.base,
            component: self.component,
            id: self.id,
        };
        let mut adapter = RefitHost { shop: self, host };
        vehicle_refit::apply(&mut adapter, &shop_ref, now, remove, add)
    }

    pub fn unchanged<H: Host + ?Sized>(
        &self,
        host: &mut H,
        before: &Snapshot,
    ) -> Option<&'static str> {
        let mut after = Shop::new(self.vehicle);
        if let Some(error) = after.open(host) {
            return Some(error);
        }
        let mut check = Snapshot::default();
        if let Some(error) = after.identity(host, &mut check) {
            return Some(error);
        }
        if let Some(error) = after.installed(host, &mut check.installed) {
            return Some(error);
        }
        if self.id != after.id
            || self.component != after.component
            || before.model != check.model
            || before.kit != check.kit
            || before.preset != check.preset
            || before.installed != check.installed
        {
            return Some("tuning changed while reading");
        }
        None
    }

    pub fn read_item<H: Host + ?Sized>(
        &self,
        host: &mut H,
        hash: u32,
        item: &mut u32,
    ) -> Option<&'static str> {
        *item = 0;
        let addr = self.base.wrapping_add(u64::from(K_READ.rva));
        if !host.call_read(addr, item, self.id, hash) {
            return Some(host.fault());
        }
        None
    }

    pub fn query<H: Host + ?Sized>(
        &self,
        host: &mut H,
        slot: u32,
        items: &mut GameList,
    ) -> Option<&'static str> {
        let faulted = if slot != 0 {
            let addr = self.base.wrapping_add(u64::from(K_OPTIONS.rva));
            !host.call_options(addr, self.id, slot, items)
        } else {
            let addr = self.base.wrapping_add(u64::from(K_SLOTS.rva));
            !host.call_slots(addr, self.id, items)
        };
        if faulted {
            Some(host.fault())
        } else {
            None
        }
    }

    pub fn release<H: Host + ?Sized>(
        &self,
        host: &mut H,
        data: u64,
    ) -> Option<&'static str> {
        let addr = self.base.wrapping_add(u64::from(K_FREE.rva));
        if !host.call_free(addr, data) {
            return Some(host.fault());
        }
        None
    }

    pub fn list<H: Host + ?Sized>(
        &self,
        host: &mut H,
        slot: u32,
        out: &mut Hashes,
    ) -> Option<&'static str> {
        let mut items = GameList::default();
        if let Some(error) = self.query(host, slot, &mut items) {
            return Some(error);
        }
        if items.data != 0 && !plausible_ptr(items.data) {
            return Some("invalid tuning list address");
        }
        let limit = if slot != 0 { K_MAX_ITEMS } else { K_MAX_SLOTS };
        let valid = items.count <= items.capacity
            && (items.count == 0 || items.data != 0)
            && (items.count as usize) <= limit;
        let mut copied = false;
        if valid {
            out.resize(items.count as usize, 0);
            if out.is_empty() {
                copied = true;
            } else {
                let mut raw = vec![0u8; items.count as usize * 4];
                if host.read_bytes(items.data, &mut raw) {
                    for (i, chunk) in raw.chunks_exact(4).enumerate() {
                        out[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    }
                    copied = true;
                }
            }
        }
        if items.data != 0 {
            if let Some(error) = self.release(host, items.data) {
                return Some(error);
            }
        }
        if !valid {
            return Some("invalid tuning list size");
        }
        if copied {
            None
        } else {
            Some("unreadable tuning list")
        }
    }

    pub fn replace<H: Host + ?Sized>(
        &self,
        host: &mut H,
        old: u32,
        item: u32,
    ) -> Option<&'static str> {
        let hash = if item != 0 {
            K_FIT_MOD_ITEM
        } else {
            K_REMOVE_MOD_ITEM
        };
        if !host.native_exists(hash) {
            return Some("tuning native unavailable");
        }
        if item == 0 {
            if !host.remove_mod(self.vehicle, old) {
                return Some(host.fault());
            }
        } else if !host.fit_mod(self.vehicle, item) {
            return Some(host.fault());
        }
        None
    }
}

struct RefitHost<'a, H: Host + ?Sized> {
    shop: &'a Shop,
    host: &'a mut H,
}

impl<H: Host + ?Sized> vehicle_refit::Host for RefitHost<'_, H> {
    fn head_matches(&mut self, sig: vehicle_refit::Sig) -> bool {
        let rva = match sig {
            vehicle_refit::Sig::Enter => K_ENTER_RVA,
            vehicle_refit::Sig::Leave => K_LEAVE_RVA,
            vehicle_refit::Sig::Install => K_INSTALL_RVA,
            vehicle_refit::Sig::Remove => K_REMOVE_RVA,
        };
        self.host.head_matches(self.shop.base, rva)
    }

    fn vehicle_object(&mut self, vehicle: u64) -> Option<(u64, u32)> {
        self.host.vehicle_object(vehicle)
    }

    fn look_component(&mut self, id: u32) -> Option<u64> {
        let addr = self.shop.base.wrapping_add(u64::from(K_LOOK_COMP.rva));
        self.host.call_look_comp(addr, id)
    }

    fn read_u8(&mut self, addr: u64) -> Option<u8> {
        self.host.read_u8(addr)
    }

    fn read_u32(&mut self, addr: u64) -> Option<u32> {
        self.host.read_u32(addr)
    }

    fn read_u64(&mut self, addr: u64) -> Option<u64> {
        self.host.read_u64(addr)
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        self.host.read_bytes(addr, out)
    }

    fn write_u8(&mut self, addr: u64, value: u8) -> bool {
        self.host.write_u8(addr, value)
    }

    fn flag_usable(&mut self, definition: u64) -> Option<bool> {
        self.host.flag_usable(definition)
    }

    fn lock_enter(&mut self, guard: u64) -> bool {
        self.host.lock_enter(guard)
    }

    fn lock_leave(&mut self, guard: u64) -> bool {
        self.host.lock_leave(guard)
    }

    fn remove(&mut self, component: u64, hash: u32) -> bool {
        self.host.remove(component, hash)
    }

    fn install(&mut self, component: u64, definition: u64, expand: u8) -> bool {
        self.host.install(component, definition, expand)
    }

    fn writable(&mut self, _shop: &ShopRef) -> bool {
        self.shop.writable(self.host)
    }

    fn fault(&mut self) -> &'static str {
        self.host.fault()
    }

    fn log(&mut self, line: &str) {
        self.host.log(line);
    }
}

struct ShopView<'a, H: Host + ?Sized> {
    shop: &'a Shop,
    host: &'a mut H,
}

impl<H: Host + ?Sized> TuningShop for ShopView<'_, H> {
    fn list(&mut self, slot: u32, out: &mut Hashes) -> Option<&'static str> {
        self.shop.list(self.host, slot, out)
    }

    fn writable(&mut self) -> bool {
        self.shop.writable(self.host)
    }

    fn identity(&mut self, out: &mut Snapshot) -> Option<&'static str> {
        self.shop.identity(self.host, out)
    }

    fn waiting(&mut self, pending: &mut bool) -> Option<&'static str> {
        self.shop.waiting(self.host, pending)
    }

    fn installed(&mut self, out: &mut Hashes) -> Option<&'static str> {
        self.shop.installed(self.host, out)
    }

    fn links(&mut self, linked: &mut Hashes) -> bool {
        self.shop.links(self.host, linked)
    }

    fn apply(&mut self, now: &Snapshot, remove: &Hashes, add: &Hashes) -> Option<&'static str> {
        self.shop.apply(self.host, now, remove, add)
    }

    fn unchanged(&mut self, before: &Snapshot) -> Option<&'static str> {
        self.shop.unchanged(self.host, before)
    }

    fn read(&mut self, slot: u32, item: &mut u32) -> Option<&'static str> {
        self.shop.read_item(self.host, slot, item)
    }

    fn replace(&mut self, old: u32, item: u32) -> Option<&'static str> {
        self.shop.replace(self.host, old, item)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VehicleShop {
    pub pace: Pace<u64>,
}

impl VehicleShop {
    pub fn new() -> Self {
        VehicleShop::default()
    }

    pub fn slot_of<H: Host + ?Sized>(&mut self, host: &mut H, item: u32) -> u32 {
        if item == 0
            || host.faulted()
            || host.game_version() != K_BUILD
            || !host.native_exists(K_GET_ITEM_SLOT)
        {
            return 0;
        }
        match host.call_get_item_slot(K_GET_ITEM_SLOT, item) {
            None => {
                let _ = host.fault();
                0
            }
            Some(slot) if slot == u32::MAX => 0,
            Some(slot) => slot,
        }
    }

    pub fn restore<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        vehicle: u64,
        saved: &Equipment,
    ) -> Option<&'static str> {
        let now = host.now_ms();
        if self.pace.recent(vehicle, now) {
            return Some("tuning pending");
        }
        let mut shop = Shop::new(vehicle);
        if let Some(error) = shop.open(host) {
            return Some(error);
        }
        {
            let mut view = ShopView { shop: &shop, host };
            if let Some(error) = tuning_replica::restore(&mut view, saved) {
                return Some(error);
            }
        }
        let now = host.now_ms();
        self.pace.replaced(vehicle, now);
        None
    }

    pub fn get<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        vehicle: u64,
        out: &mut Snapshot,
    ) -> Option<&'static str> {
        let mut shop = Shop::new(vehicle);
        if let Some(error) = shop.open(host) {
            return Some(error);
        }
        {
            let mut view = ShopView { shop: &shop, host };
            if let Some(error) = tuning_replica::snapshot(&mut view, out) {
                return Some(error);
            }
        }
        if self.pace.waiting(vehicle) {
            out.pending = true;
        }
        None
    }

    pub fn get_slot<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        vehicle: u64,
        slot: u32,
        item: &mut u32,
    ) -> Option<&'static str> {
        let mut shop = Shop::new(vehicle);
        if let Some(error) = shop.open(host) {
            return Some(error);
        }
        let mut view = ShopView { shop: &shop, host };
        tuning_replica::current(&mut view, slot, item)
    }

    pub fn set_part<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        vehicle: u64,
        slot: u32,
        item: u32,
    ) -> Option<&'static str> {
        let mut shop = Shop::new(vehicle);
        if let Some(error) = shop.open(host) {
            return Some(error);
        }
        {
            let mut view = ShopView { shop: &shop, host };
            if let Some(error) = tuning_replica::change(&mut view, slot, item, false) {
                return Some(error);
            }
        }
        self.pace.put(vehicle, Change { slot, item });
        None
    }

    pub fn fit<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        vehicle: u64,
        change: &Change,
    ) -> Option<&'static str> {
        let mut shop = Shop::new(vehicle);
        if let Some(error) = shop.open(host) {
            return Some(error);
        }
        let mut view = ShopView { shop: &shop, host };
        tuning_replica::change(&mut view, change.slot, change.item, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning_replica::Slot;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x1000_0000;
    const VEH: u64 = 0x100;
    const OBJECT: u64 = 0x2000_0000;
    const ID: u32 = 0x2A;
    const COMP: u64 = 0x3000_0000;
    const MODEL: u64 = 0xFEDC_BA98_7654_3210;
    const KIT: u32 = 0xABCD;
    const PRESET: u32 = 7;
    const RECORDS_BASE: u64 = 0x4000_0000;
    const DEF1: u64 = RECORDS_BASE + 0x100;
    const DEF2: u64 = RECORDS_BASE + 0x200;
    const DEF3: u64 = RECORDS_BASE + 0x300;
    const LIST: u64 = 0x5000_0000;
    const CATALOGUE: u64 = 0x6000_0000;
    const OFFSETS: u64 = 0x7000_0000;
    const SLOT_LIST: u64 = 0x8000_0000;
    const OPTIONS_LIST: u64 = 0x8000_0100;
    const SLOT_HASH: u32 = 0x5555_AAAA;
    const ITEM: u32 = 0x1111_2222;
    const H1: u32 = 0x1111_1111;
    const H2: u32 = 0x2222_2222;
    const H3: u32 = 0x3333_3333;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        bad_reads: Vec<(u64, u64)>,
        bad_writes: Vec<(u64, u64)>,
        base: u64,
        version: u32,
        bad_heads: BTreeSet<u32>,
        head_calls: Vec<(u64, u32)>,
        logs: Vec<String>,
        faulted: bool,
        fault_calls: usize,
        now: u64,
        now_calls: usize,
        vehicle_valid: bool,
        vehicle_object: Option<(u64, u32)>,
        entity_exists: bool,
        model_result: Option<u64>,
        look_result: Option<u64>,
        look_calls: Vec<(u64, u32)>,
        remotes: BTreeMap<u16, Remote>,
        remote_calls: Vec<u16>,
        shared: (u16, bool),
        shared_calls: Vec<u64>,
        owners: BTreeMap<u16, u32>,
        owner_calls: Vec<u16>,
        my_id: u32,
        my_id_calls: usize,
        slots_reply: GameList,
        options_reply: BTreeMap<u32, GameList>,
        slots_fault: bool,
        options_fault: bool,
        slots_calls: Vec<(u64, u32)>,
        options_calls: Vec<(u64, u32, u32)>,
        free_fault: bool,
        free_calls: Vec<(u64, u64)>,
        read_fault: bool,
        read_replies: BTreeMap<u32, u32>,
        read_default: u32,
        read_calls: Vec<(u64, u32, u32)>,
        absent_natives: BTreeSet<u64>,
        native_calls: Vec<u64>,
        fit_fault: bool,
        fit_calls: Vec<(u64, u32)>,
        remove_fault: bool,
        remove_calls: Vec<(u64, u32)>,
        item_slot_result: Option<u32>,
        item_slot_calls: Vec<(u64, u32)>,
        flag_fault: Option<u64>,
        not_usable: BTreeSet<u64>,
        writable_pages: BTreeSet<u64>,
        lock_enter_ok: bool,
        lock_leave_ok: bool,
        remove_ok: bool,
        install_ok: bool,
        entered: Vec<u64>,
        left: Vec<u64>,
        removed: Vec<(u64, u32)>,
        installed: Vec<(u64, u64, u8)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                mem: BTreeMap::new(),
                bad_reads: Vec::new(),
                bad_writes: Vec::new(),
                base: BASE,
                version: K_BUILD,
                bad_heads: BTreeSet::new(),
                head_calls: Vec::new(),
                logs: Vec::new(),
                faulted: false,
                fault_calls: 0,
                now: 1000,
                now_calls: 0,
                vehicle_valid: true,
                vehicle_object: Some((OBJECT, ID)),
                entity_exists: true,
                model_result: Some(MODEL),
                look_result: Some(COMP),
                look_calls: Vec::new(),
                remotes: BTreeMap::new(),
                remote_calls: Vec::new(),
                shared: (0, false),
                shared_calls: Vec::new(),
                owners: BTreeMap::new(),
                owner_calls: Vec::new(),
                my_id: 0,
                my_id_calls: 0,
                slots_reply: GameList::default(),
                options_reply: BTreeMap::new(),
                slots_fault: false,
                options_fault: false,
                slots_calls: Vec::new(),
                options_calls: Vec::new(),
                free_fault: false,
                free_calls: Vec::new(),
                read_fault: false,
                read_replies: BTreeMap::new(),
                read_default: 0,
                read_calls: Vec::new(),
                absent_natives: BTreeSet::new(),
                native_calls: Vec::new(),
                fit_fault: false,
                fit_calls: Vec::new(),
                remove_fault: false,
                remove_calls: Vec::new(),
                item_slot_result: None,
                item_slot_calls: Vec::new(),
                flag_fault: None,
                not_usable: BTreeSet::new(),
                writable_pages: BTreeSet::new(),
                lock_enter_ok: true,
                lock_leave_ok: true,
                remove_ok: true,
                install_ok: true,
                entered: Vec::new(),
                left: Vec::new(),
                removed: Vec::new(),
                installed: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u8(&mut self, addr: u64, v: u8) {
            self.mem.insert(addr, v);
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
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

        fn blocked(&self, addr: u64, len: usize) -> bool {
            let end = addr.wrapping_add(len as u64);
            self.bad_reads
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn block_read(&mut self, addr: u64, len: usize) {
            self.bad_reads.push((addr, addr + len as u64));
        }

        fn set_flag_writable(&mut self, def: u64) {
            let page = (def + K_STANDALONE) & !0xFFF;
            self.writable_pages.insert(page);
        }

        fn open_shop(&mut self) -> Shop {
            let mut shop = Shop::new(VEH);
            assert_eq!(shop.open(self), None);
            shop
        }
    }

    fn fixture() -> Mock {
        let mut host = Mock::new();
        host.put_u32(COMP + K_KIT_AT, KIT);
        host.put_u32(COMP + u64::from(K_PRESET_AT), PRESET);
        host.put_u32(COMP + K_COUNT_AT, 2);
        host.put_u64(COMP + K_ITEMS_AT, LIST);
        host.put_u64(LIST, DEF1);
        host.put_u64(LIST + 8, DEF2);
        for (def, hash) in [(DEF1, H1), (DEF2, H2), (DEF3, H3)] {
            host.put_u32(def + K_HASH_AT, hash);
            host.put_u8(def + K_STANDALONE, 0);
            host.set_flag_writable(def);
        }
        host.put_u64(BASE + K_CATALOGUE, CATALOGUE);
        host.put_u64(BASE + K_RECORDS, RECORDS_BASE);
        host.put_u32(CATALOGUE + 0x14, 3);
        host.put_u64(CATALOGUE + 0x18, OFFSETS);
        host.put_u32(OFFSETS, 0x100);
        host.put_u32(OFFSETS + 4, 0x200);
        host.put_u32(OFFSETS + 8, 0x300);
        host.slots_reply = GameList {
            capacity: 1,
            count: 1,
            data: SLOT_LIST,
            reserved: [0; 2],
        };
        host.put_u32(SLOT_LIST, SLOT_HASH);
        host.put_u32(OPTIONS_LIST, ITEM);
        host.read_replies.insert(SLOT_HASH, ITEM);
        host
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn head_matches(&mut self, base: u64, rva: u32) -> bool {
            self.head_calls.push((base, rva));
            !self.bad_heads.contains(&rva)
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn fault(&mut self) -> &'static str {
            self.fault_calls += 1;
            if !self.faulted {
                self.faulted = true;
                self.logs
                    .push("vehicle tuning: engine call faulted, disabled for this process".to_string());
            }
            "tuning engine fault"
        }

        fn faulted(&mut self) -> bool {
            self.faulted
        }

        fn now_ms(&mut self) -> u64 {
            self.now_calls += 1;
            self.now
        }

        fn vehicle_valid(&mut self, _vehicle: u64) -> bool {
            self.vehicle_valid
        }

        fn vehicle_object(&mut self, _vehicle: u64) -> Option<(u64, u32)> {
            self.vehicle_object
        }

        fn does_entity_exist(&mut self, _vehicle: u64) -> bool {
            self.entity_exists
        }

        fn vehicle_model_of(&mut self, _vehicle: u64) -> Option<u64> {
            self.model_result
        }

        fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
            self.look_calls.push((addr, id));
            self.look_result
        }

        fn remote(&mut self, copy_net: u16) -> Option<Remote> {
            self.remote_calls.push(copy_net);
            self.remotes.get(&copy_net).copied()
        }

        fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool) {
            self.shared_calls.push(vehicle);
            self.shared
        }

        fn net_owner(&mut self, net: u16) -> Option<u32> {
            self.owner_calls.push(net);
            self.owners.get(&net).copied()
        }

        fn my_id(&mut self) -> u32 {
            self.my_id_calls += 1;
            self.my_id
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
                *b = self.raw_u8(addr.wrapping_add(i as u64));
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
            if self.flag_fault == Some(definition) {
                return None;
            }
            if self.not_usable.contains(&definition) {
                return Some(false);
            }
            let addr = definition + K_STANDALONE;
            match self.read_u8(addr) {
                None => None,
                Some(1) => Some(true),
                Some(0) => Some(self.writable_pages.contains(&(addr & !0xFFF))),
                Some(_) => Some(false),
            }
        }

        fn lock_enter(&mut self, guard: u64) -> bool {
            if !self.lock_enter_ok {
                return false;
            }
            self.entered.push(guard);
            true
        }

        fn lock_leave(&mut self, guard: u64) -> bool {
            if !self.lock_leave_ok {
                return false;
            }
            self.left.push(guard);
            true
        }

        fn remove(&mut self, component: u64, hash: u32) -> bool {
            if !self.remove_ok {
                return false;
            }
            self.removed.push((component, hash));
            true
        }

        fn install(&mut self, component: u64, definition: u64, expand: u8) -> bool {
            if !self.install_ok {
                return false;
            }
            self.installed.push((component, definition, expand));
            true
        }

        fn call_slots(&mut self, addr: u64, id: u32, items: &mut GameList) -> bool {
            self.slots_calls.push((addr, id));
            if self.slots_fault {
                return false;
            }
            *items = self.slots_reply;
            true
        }

        fn call_options(
            &mut self,
            addr: u64,
            id: u32,
            slot: u32,
            items: &mut GameList,
        ) -> bool {
            self.options_calls.push((addr, id, slot));
            if self.options_fault {
                return false;
            }
            *items = self.options_reply.get(&slot).copied().unwrap_or_default();
            true
        }

        fn call_free(&mut self, addr: u64, data: u64) -> bool {
            self.free_calls.push((addr, data));
            !self.free_fault
        }

        fn call_read(&mut self, addr: u64, item: &mut u32, id: u32, hash: u32) -> bool {
            self.read_calls.push((addr, id, hash));
            if self.read_fault {
                return false;
            }
            *item = self.read_replies.get(&hash).copied().unwrap_or(self.read_default);
            true
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.native_calls.push(hash);
            !self.absent_natives.contains(&hash)
        }

        fn fit_mod(&mut self, vehicle: u64, item: u32) -> bool {
            self.fit_calls.push((vehicle, item));
            !self.fit_fault
        }

        fn remove_mod(&mut self, vehicle: u64, old: u32) -> bool {
            self.remove_calls.push((vehicle, old));
            !self.remove_fault
        }

        fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32> {
            self.item_slot_calls.push((hash, item));
            self.item_slot_result
        }
    }

    #[test]
    fn constants_match_client_tables() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_GET_ITEM_SLOT, 0xAC7E_989C_A030_3B7A);
        assert_eq!(K_KIT_AT, 0x2E0);
        assert_eq!(K_PRESET_AT, 0x2E4);
        assert_eq!(K_COUNT_AT, 0x304);
        assert_eq!(K_ITEMS_AT, 0x308);
        assert_eq!(K_HASH_AT, 0x20);
        assert_eq!(K_CATALOGUE, 0xAB83EB8);
        assert_eq!(K_RECORDS, 0xAB83EC0);
        assert_eq!(K_GUARD, 0xAAD44E0);
        assert_eq!(K_STANDALONE, 0x19);
        assert_eq!(K_FIT_MOD_ITEM, 0xF8D9_720A_B963_3C40);
        assert_eq!(K_REMOVE_MOD_ITEM, 0xBAF4_5734_DD93_7C4E);
        let funcs = [
            K_OBJECT_FROM_REF,
            K_LOOK_COMP,
            K_READ,
            K_SLOTS,
            K_OPTIONS,
            K_FREE,
        ];
        let rvas = [
            0xC51680u32,
            0x04E6_8150,
            0x0124_4DC0,
            0x0381_6DB0,
            0x0381_7190,
            0x04D9_C130,
        ];
        let whats = [
            "object lookup",
            "appearance lookup",
            "fitted item",
            "tuning slots",
            "slot options",
            "tuning list release",
        ];
        for ((f, rva), what) in funcs.iter().zip(rvas).zip(whats) {
            assert_eq!(f.rva, rva);
            assert_eq!(f.what, what);
            assert_eq!(f.head.len(), 16);
        }
        assert_eq!(K_SLOTS.head[0], 0x41);
        assert_eq!(K_OPTIONS.head[15], 0x48);
        assert_eq!(K_FREE.head[0], 0xE9);
        assert_eq!(K_FREE.head[5], 0xCC);
        assert_eq!(K_READ.head[13], 0xEC);
        assert_eq!(K_READ.head[14], 0x30);
        assert_eq!(K_INSTALL.rva, 0x03D1_E560);
        assert_eq!(K_INSTALL.what, "install definition");
        assert_eq!(K_INSTALL.head[13], 0x81);
        assert_eq!(K_REMOVE.rva, 0x03D1_E200);
        assert_eq!(K_REMOVE.what, "remove definition");
        assert_eq!(K_REMOVE.head[11], 0x68);
        assert_eq!(K_ENTER.rva, 0x4B40);
        assert_eq!(K_ENTER.what, "tuning lock");
        assert_eq!(K_ENTER.head[12], 0x8B);
        assert_eq!(K_LEAVE.rva, 0x04D9_DAB0);
        assert_eq!(K_LEAVE.what, "tuning unlock");
        assert_eq!(K_LEAVE.head[0], 0x48);
        assert_eq!(K_ENTER_RVA, K_ENTER.rva);
        assert_eq!(K_LEAVE_RVA, K_LEAVE.rva);
        assert_eq!(K_INSTALL_RVA, K_INSTALL.rva);
        assert_eq!(K_REMOVE_RVA, K_REMOVE.rva);
    }

    #[test]
    fn open_checks_fault_build_heads_and_vehicle() {
        let want_heads = [
            K_OBJECT_FROM_REF.rva,
            K_LOOK_COMP.rva,
            K_READ.rva,
            K_SLOTS.rva,
            K_OPTIONS.rva,
            K_FREE.rva,
        ];
        let mut host = Mock::new();
        host.faulted = true;
        let mut shop = Shop::new(VEH);
        assert_eq!(
            shop.open(&mut host),
            Some("tuning disabled after engine fault")
        );
        assert!(host.head_calls.is_empty());
        assert!(host.look_calls.is_empty());
        assert_eq!(shop.base, 0);

        let mut host = Mock::new();
        host.base = 0;
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("unverified game build"));
        assert_eq!(shop.base, 0);
        assert!(host.head_calls.is_empty());

        let mut host = Mock::new();
        host.version = K_BUILD + 1;
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("unverified game build"));
        assert_eq!(shop.base, BASE);
        assert!(host.head_calls.is_empty());

        for (i, rva) in want_heads.iter().enumerate() {
            let mut host = Mock::new();
            host.bad_heads.insert(*rva);
            let mut shop = Shop::new(VEH);
            assert_eq!(shop.open(&mut host), Some("unverified game build"));
            assert_eq!(
                host.head_calls,
                want_heads[..=i]
                    .iter()
                    .map(|&r| (BASE, r))
                    .collect::<Vec<_>>()
            );
            assert_eq!(shop.base, BASE);
            assert_eq!(shop.component, 0);
            assert_eq!(shop.id, 0);
        }

        let mut host = Mock::new();
        host.vehicle_valid = false;
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("invalid vehicle"));
        assert_eq!(shop.id, 0);
        assert!(host.look_calls.is_empty());

        let mut host = Mock::new();
        host.vehicle_object = None;
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("invalid vehicle"));
        assert_eq!(shop.id, 0);
        assert!(host.look_calls.is_empty());

        let mut host = Mock::new();
        host.vehicle_object = Some((0x100, ID));
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("invalid vehicle"));
        assert_eq!(shop.id, ID);
        assert!(host.look_calls.is_empty());

        let mut host = Mock::new();
        host.entity_exists = false;
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("invalid vehicle"));
        assert_eq!(shop.id, ID);
        assert!(host.look_calls.is_empty());

        let mut host = Mock::new();
        host.look_result = None;
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("tuning engine fault"));
        assert_eq!(host.fault_calls, 1);
        assert_eq!(
            host.logs,
            vec!["vehicle tuning: engine call faulted, disabled for this process"]
        );
        assert_eq!(shop.component, 0);
        assert_eq!(
            host.look_calls,
            vec![(BASE + u64::from(K_LOOK_COMP.rva), ID)]
        );

        let mut host = Mock::new();
        host.look_result = Some(0x1234);
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), Some("vehicle has no tuning component"));
        assert_eq!(shop.component, 0x1234);
        assert_eq!(host.fault_calls, 0);

        let mut host = Mock::new();
        let mut shop = Shop::new(VEH);
        assert_eq!(shop.open(&mut host), None);
        assert_eq!(
            host.head_calls,
            want_heads
                .iter()
                .map(|&r| (BASE, r))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            host.look_calls,
            vec![(BASE + u64::from(K_LOOK_COMP.rva), ID)]
        );
        assert_eq!(shop.base, BASE);
        assert_eq!(shop.id, ID);
        assert_eq!(shop.component, COMP);
        assert!(host.logs.is_empty());
        assert!(!host.faulted);
    }

    #[test]
    fn writable_prefers_copy_remote_and_checks_shared_owner() {
        let mut host = Mock::new();
        let mut shop = Shop::new(VEH);
        shop.copy_net = 0x55;
        assert!(!shop.writable(&mut host));
        assert_eq!(host.remote_calls, vec![0x55]);
        assert!(host.shared_calls.is_empty());

        host.remotes.insert(
            0x55,
            Remote {
                kind: 1,
                left: false,
                spawned: true,
                ped: VEH,
            },
        );
        assert!(!shop.writable(&mut host));
        host.remotes.insert(
            0x55,
            Remote {
                kind: ENTITY_VEHICLE,
                left: true,
                spawned: true,
                ped: VEH,
            },
        );
        assert!(!shop.writable(&mut host));
        host.remotes.insert(
            0x55,
            Remote {
                kind: ENTITY_VEHICLE,
                left: false,
                spawned: false,
                ped: VEH,
            },
        );
        assert!(!shop.writable(&mut host));
        host.remotes.insert(
            0x55,
            Remote {
                kind: ENTITY_VEHICLE,
                left: false,
                spawned: true,
                ped: VEH + 1,
            },
        );
        assert!(!shop.writable(&mut host));
        host.remotes.insert(
            0x55,
            Remote {
                kind: ENTITY_VEHICLE,
                left: false,
                spawned: true,
                ped: VEH,
            },
        );
        assert!(shop.writable(&mut host));
        assert_eq!(host.remote_calls.len(), 6);
        assert!(host.shared_calls.is_empty());
        assert_eq!(host.my_id_calls, 0);

        let mut host = Mock::new();
        shop.copy_net = 0;
        assert!(shop.writable(&mut host));
        assert_eq!(host.shared_calls, vec![VEH]);

        host.shared = (0x99, true);
        host.owners.insert(0x99, 3);
        host.my_id = 0;
        assert!(!shop.writable(&mut host));
        host.my_id = 4;
        assert!(!shop.writable(&mut host));
        host.owners.insert(0x99, 4);
        assert!(shop.writable(&mut host));
        assert_eq!(host.owner_calls, vec![0, 0x99, 0x99, 0x99]);
        assert_eq!(host.my_id_calls, 3);

        host.shared = (0, true);
        host.owners.insert(0, 4);
        assert!(!shop.writable(&mut host));
        assert_eq!(host.my_id_calls, 3);
        host.shared = (0x99, false);
        host.my_id = 0;
        host.owners.remove(&0x99);
        assert!(shop.writable(&mut host));
        assert_eq!(host.my_id_calls, 3);
    }

    #[test]
    fn identity_checks_model_kit_and_preset() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut snap = Snapshot::default();
        assert_eq!(shop.identity(&mut host, &mut snap), None);
        assert_eq!(snap.model, MODEL);
        assert_eq!(snap.kit, KIT);
        assert_eq!(snap.preset, PRESET);

        let mut host = fixture();
        let shop = host.open_shop();
        host.model_result = None;
        let mut snap = Snapshot::default();
        assert_eq!(
            shop.identity(&mut host, &mut snap),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert_eq!(
            host.logs,
            vec!["vehicle tuning: engine call faulted, disabled for this process"]
        );
        assert_eq!(snap.model, 0);
        assert_eq!(snap.kit, 0);

        let mut host = fixture();
        let shop = host.open_shop();
        host.model_result = Some(0);
        let mut snap = Snapshot {
            model: 123,
            ..Snapshot::default()
        };
        assert_eq!(
            shop.identity(&mut host, &mut snap),
            Some("unreadable tuning identity")
        );
        assert_eq!(snap.model, 0);
        assert_eq!(host.fault_calls, 0);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_KIT_AT, 4);
        let mut snap = Snapshot {
            model: 55,
            kit: 77,
            preset: 88,
            ..Snapshot::default()
        };
        assert_eq!(
            shop.identity(&mut host, &mut snap),
            Some("unreadable tuning identity")
        );
        assert_eq!(snap.model, MODEL);
        assert_eq!(snap.kit, 77);
        assert_eq!(snap.preset, 88);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + u64::from(K_PRESET_AT), 4);
        let mut snap = Snapshot::default();
        assert_eq!(
            shop.identity(&mut host, &mut snap),
            Some("unreadable tuning identity")
        );
        assert_eq!(snap.model, MODEL);
        assert_eq!(snap.kit, KIT);
        assert_eq!(snap.preset, 0);
        assert_eq!(host.fault_calls, 0);
    }

    #[test]
    fn installed_checks_list_and_item_reads() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut out = vec![9u32; 5];
        assert_eq!(shop.installed(&mut host, &mut out), None);
        assert_eq!(out, vec![H1, H2]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(COMP + K_COUNT_AT, 0);
        host.put_u64(COMP + K_ITEMS_AT, 0x1234);
        let mut out = vec![9u32; 5];
        assert_eq!(shop.installed(&mut host, &mut out), None);
        assert!(out.is_empty());

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_COUNT_AT, 4);
        let mut out = vec![9u32; 2];
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("invalid fitted item list")
        );
        assert_eq!(out, vec![9, 9]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(COMP + K_COUNT_AT, K_MAX_INSTALLED as u32 + 1);
        let mut out = vec![9u32; 2];
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("invalid fitted item list")
        );
        assert_eq!(out, vec![9, 9]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_ITEMS_AT, 8);
        let mut out = vec![9u32; 2];
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("invalid fitted item list")
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + K_ITEMS_AT, 0x1234);
        let mut out = vec![9u32; 2];
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("invalid fitted item list")
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(LIST + 8, 0x1234);
        let mut out = Vec::new();
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("unreadable fitted item")
        );
        assert_eq!(out, vec![H1, 0]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(LIST, 8);
        let mut out = Vec::new();
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("unreadable fitted item")
        );
        assert_eq!(out, vec![0, 0]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(DEF2 + K_HASH_AT, 4);
        let mut out = Vec::new();
        assert_eq!(
            shop.installed(&mut host, &mut out),
            Some("unreadable fitted item")
        );
        assert_eq!(out, vec![H1, 0]);
    }

    #[test]
    fn waiting_scans_both_queues_with_bounds() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut pending = true;
        assert_eq!(shop.waiting(&mut host, &mut pending), None);
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x288, 0x9000_0000);
        host.put_u32(0x9000_0000 + 0xC, 5);
        let mut pending = false;
        assert_eq!(shop.waiting(&mut host, &mut pending), None);
        assert!(pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x290, 0x9000_0000);
        host.put_u32(0x9000_0000 + 0xC, 4096);
        let mut pending = false;
        assert_eq!(shop.waiting(&mut host, &mut pending), None);
        assert!(pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x290, 0x9000_0000);
        host.put_u32(0x9000_0000 + 0xC, 0);
        let mut pending = true;
        assert_eq!(shop.waiting(&mut host, &mut pending), None);
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + 0x288, 8);
        let mut pending = true;
        assert_eq!(
            shop.waiting(&mut host, &mut pending),
            Some("invalid tuning queue")
        );
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x288, 0x1234);
        let mut pending = true;
        assert_eq!(
            shop.waiting(&mut host, &mut pending),
            Some("invalid tuning queue")
        );
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x288, 0x9000_0000);
        let mut pending = true;
        assert_eq!(shop.waiting(&mut host, &mut pending), None);
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x288, 0x9000_0000);
        host.block_read(0x9000_0000 + 0xC, 4);
        let mut pending = true;
        assert_eq!(
            shop.waiting(&mut host, &mut pending),
            Some("invalid tuning queue")
        );
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x288, 0x9000_0000);
        host.put_u32(0x9000_0000 + 0xC, 4097);
        let mut pending = true;
        assert_eq!(
            shop.waiting(&mut host, &mut pending),
            Some("invalid tuning queue")
        );
        assert!(!pending);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + 0x288, 0x9000_0000);
        host.put_u32(0x9000_0000 + 0xC, 1);
        host.put_u64(COMP + 0x290, 0x1234);
        let mut pending = false;
        assert_eq!(
            shop.waiting(&mut host, &mut pending),
            Some("invalid tuning queue")
        );
        assert!(pending);
    }

    #[test]
    fn catalogue_each_checks_anchor_and_entries() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut seen = Vec::new();
        assert!(shop.catalogue_each(&mut host, |hash, def, alone| {
            seen.push((hash, def, alone));
            true
        }));
        assert_eq!(
            seen,
            vec![(H1, DEF1, false), (H2, DEF2, false), (H3, DEF3, false)]
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u8(DEF2 + K_STANDALONE, 1);
        let mut seen = Vec::new();
        assert!(shop.catalogue_each(&mut host, |hash, def, alone| {
            seen.push((hash, def, alone));
            true
        }));
        assert_eq!(seen[1], (H2, DEF2, true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u8(DEF3 + K_STANDALONE, 1);
        let mut linked = vec![0xDEADu32];
        assert!(shop.links(&mut host, &mut linked));
        assert_eq!(linked, vec![H1, H2]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_COUNT_AT, 4);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        for bad in [0u32, K_MAX_INSTALLED as u32 + 1] {
            let mut host = fixture();
            let shop = host.open_shop();
            host.put_u32(COMP + K_COUNT_AT, bad);
            assert!(!shop.catalogue_each(&mut host, |_, _, _| true));
        }

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_ITEMS_AT, 8);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(COMP + K_ITEMS_AT, 0x1234);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(LIST, 8);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(LIST, 0x1234);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(BASE + K_CATALOGUE, 8);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(BASE + K_CATALOGUE, 0x1234);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(BASE + K_RECORDS, 8);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(BASE + K_RECORDS, 0x1234);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(CATALOGUE + 0x14, 4);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        for bad in [0u32, 262145] {
            let mut host = fixture();
            let shop = host.open_shop();
            host.put_u32(CATALOGUE + 0x14, bad);
            assert!(!shop.catalogue_each(&mut host, |_, _, _| true));
        }

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(CATALOGUE + 0x18, 8);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(CATALOGUE + 0x18, 0x1234);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(OFFSETS, 12);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(OFFSETS, 0x999);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(OFFSETS + 4, 0);
        let mut seen = Vec::new();
        assert!(shop.catalogue_each(&mut host, |hash, def, _| {
            seen.push((hash, def));
            true
        }));
        assert_eq!(seen, vec![(H1, DEF1), (H3, DEF3)]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(RECORDS_BASE + 0x100 + K_HASH_AT, 0);
        let mut seen = Vec::new();
        assert!(shop.catalogue_each(&mut host, |hash, def, _| {
            seen.push((hash, def));
            true
        }));
        assert_eq!(seen, vec![(H2, DEF2), (H3, DEF3)]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u8(DEF1 + K_STANDALONE, 2);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(DEF1 + K_STANDALONE, 1);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(DEF1 + K_HASH_AT, 4);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));

        let mut host = fixture();
        let shop = host.open_shop();
        let mut seen = Vec::new();
        assert!(!shop.catalogue_each(&mut host, |hash, def, alone| {
            seen.push((hash, def, alone));
            false
        }));
        assert_eq!(seen, vec![(H1, DEF1, false)]);

        let mut host = fixture();
        let shop = host.open_shop();
        let mut linked = vec![0xDEADu32];
        host.put_u32(OFFSETS, 0x999);
        assert!(!shop.links(&mut host, &mut linked));
        assert_eq!(linked, vec![0xDEAD]);

        let high_records = 0x7FFF_FFFF_0000u64;
        let anchor = high_records + 0xF000;
        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u64(BASE + K_RECORDS, high_records);
        host.put_u32(CATALOGUE + 0x14, 2);
        host.put_u32(OFFSETS, 0xF000);
        host.put_u32(OFFSETS + 4, 0x1_0000);
        host.put_u64(LIST, anchor);
        assert!(!shop.catalogue_each(&mut host, |_, _, _| true));
    }

    #[test]
    fn unchanged_compares_reopened_identity_and_installed() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut before = Snapshot::default();
        assert_eq!(shop.identity(&mut host, &mut before), None);
        assert_eq!(shop.installed(&mut host, &mut before.installed), None);
        assert_eq!(shop.unchanged(&mut host, &before), None);
        assert_eq!(host.head_calls.len(), 12);
        assert_eq!(host.look_calls.len(), 2);
        assert_eq!(host.look_calls[1], (BASE + u64::from(K_LOOK_COMP.rva), ID));

        let mut host = fixture();
        let shop = host.open_shop();
        host.bad_heads.insert(K_FREE.rva);
        assert_eq!(
            shop.unchanged(&mut host, &before),
            Some("unverified game build")
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.vehicle_valid = false;
        assert_eq!(shop.unchanged(&mut host, &before), Some("invalid vehicle"));

        let mut host = fixture();
        let shop = host.open_shop();
        host.model_result = None;
        assert_eq!(
            shop.unchanged(&mut host, &before),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_KIT_AT, 4);
        assert_eq!(
            shop.unchanged(&mut host, &before),
            Some("unreadable tuning identity")
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(COMP + K_COUNT_AT, 4);
        assert_eq!(
            shop.unchanged(&mut host, &before),
            Some("invalid fitted item list")
        );

        for mutate in [
            Box::new(|s: &mut Snapshot| s.model += 1) as Box<dyn Fn(&mut Snapshot)>,
            Box::new(|s: &mut Snapshot| s.kit += 1),
            Box::new(|s: &mut Snapshot| s.preset += 1),
            Box::new(|s: &mut Snapshot| { s.installed.pop(); }),
            Box::new(|s: &mut Snapshot| s.installed.swap(0, 1)),
        ] {
            let mut changed = before.clone();
            mutate(&mut changed);
            let mut host = fixture();
            let shop = host.open_shop();
            assert_eq!(
                shop.unchanged(&mut host, &changed),
                Some("tuning changed while reading")
            );
        }

        let mut host = fixture();
        let mut shop = host.open_shop();
        shop.id += 1;
        assert_eq!(
            shop.unchanged(&mut host, &before),
            Some("tuning changed while reading")
        );
        let mut host = fixture();
        let mut shop = host.open_shop();
        shop.component += 16;
        assert_eq!(
            shop.unchanged(&mut host, &before),
            Some("tuning changed while reading")
        );
    }

    #[test]
    fn read_item_calls_native_and_faults() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut item = 99;
        assert_eq!(shop.read_item(&mut host, SLOT_HASH, &mut item), None);
        assert_eq!(item, ITEM);
        assert_eq!(
            host.read_calls,
            vec![(BASE + u64::from(K_READ.rva), ID, SLOT_HASH)]
        );

        let mut item = 77;
        host.read_fault = true;
        assert_eq!(
            shop.read_item(&mut host, 0x1234, &mut item),
            Some("tuning engine fault")
        );
        assert_eq!(item, 0);
        assert_eq!(host.fault_calls, 1);
        assert_eq!(
            host.read_calls.last(),
            Some(&(BASE + u64::from(K_READ.rva), ID, 0x1234))
        );
        assert_eq!(
            host.logs,
            vec!["vehicle tuning: engine call faulted, disabled for this process"]
        );
        host.read_fault = false;
        assert_eq!(shop.read_item(&mut host, SLOT_HASH, &mut item), None);
        assert_eq!(item, ITEM);
        assert_eq!(host.fault_calls, 1);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn query_dispatches_by_slot_and_reports_fault() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut items = GameList::default();
        assert_eq!(shop.query(&mut host, 0, &mut items), None);
        assert_eq!(items, host.slots_reply);
        assert_eq!(
            host.slots_calls,
            vec![(BASE + u64::from(K_SLOTS.rva), ID)]
        );

        let mut items = GameList::default();
        let opt = GameList {
            capacity: 1,
            count: 1,
            data: OPTIONS_LIST,
            reserved: [0; 2],
        };
        host.options_reply.insert(SLOT_HASH, opt);
        assert_eq!(shop.query(&mut host, SLOT_HASH, &mut items), None);
        assert_eq!(items, opt);
        assert_eq!(
            host.options_calls,
            vec![(BASE + u64::from(K_OPTIONS.rva), ID, SLOT_HASH)]
        );

        host.slots_fault = true;
        assert_eq!(
            shop.query(&mut host, 0, &mut items),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        host.options_fault = true;
        assert_eq!(
            shop.query(&mut host, SLOT_HASH, &mut items),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 2);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn release_calls_free_and_faults() {
        let mut host = fixture();
        let shop = host.open_shop();
        assert_eq!(shop.release(&mut host, LIST), None);
        assert_eq!(
            host.free_calls,
            vec![(BASE + u64::from(K_FREE.rva), LIST)]
        );
        host.free_fault = true;
        assert_eq!(
            shop.release(&mut host, LIST),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
    }

    #[test]
    fn list_validates_sizes_reads_and_releases() {
        let mut host = fixture();
        let shop = host.open_shop();
        let mut out = Vec::new();
        assert_eq!(shop.list(&mut host, 0, &mut out), None);
        assert_eq!(out, vec![SLOT_HASH]);
        assert_eq!(
            host.free_calls,
            vec![(BASE + u64::from(K_FREE.rva), SLOT_LIST)]
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(OPTIONS_LIST + 4, 0x3333_4444);
        let opt = GameList {
            capacity: 2,
            count: 2,
            data: OPTIONS_LIST,
            reserved: [0; 2],
        };
        host.options_reply.insert(SLOT_HASH, opt);
        let mut out = Vec::new();
        assert_eq!(shop.list(&mut host, SLOT_HASH, &mut out), None);
        assert_eq!(out, vec![ITEM, 0x3333_4444]);
        assert_eq!(
            host.options_calls,
            vec![(BASE + u64::from(K_OPTIONS.rva), ID, SLOT_HASH)]
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_fault = true;
        let mut out = vec![7u32];
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("tuning engine fault")
        );
        assert_eq!(out, vec![7]);
        assert!(host.free_calls.is_empty());

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.data = 0x1234;
        let mut out = vec![7u32];
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("invalid tuning list address")
        );
        assert_eq!(out, vec![7]);
        assert!(host.free_calls.is_empty());

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.count = 0;
        host.slots_reply.capacity = 0;
        let mut out = vec![7u32, 8];
        assert_eq!(shop.list(&mut host, 0, &mut out), None);
        assert!(out.is_empty());
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.count = 0;
        host.slots_reply.capacity = 3;
        host.slots_reply.data = SLOT_LIST;
        let mut out = vec![7u32, 8];
        assert_eq!(shop.list(&mut host, 0, &mut out), None);
        assert!(out.is_empty());
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.count = 1;
        host.slots_reply.capacity = 0;
        let mut out = vec![7u32];
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("invalid tuning list size")
        );
        assert_eq!(out, vec![7]);
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.count = 1;
        host.slots_reply.capacity = 5;
        host.slots_reply.data = 0;
        let mut out = vec![7u32];
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("invalid tuning list size")
        );
        assert!(host.free_calls.is_empty());

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.count = 2049;
        host.slots_reply.capacity = 3000;
        let mut out = Vec::new();
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("invalid tuning list size")
        );
        assert!(out.is_empty());
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let shop = host.open_shop();
        let opt = GameList {
            capacity: 131073,
            count: 131073,
            data: OPTIONS_LIST,
            reserved: [0; 2],
        };
        host.options_reply.insert(SLOT_HASH, opt);
        let mut out = Vec::new();
        assert_eq!(
            shop.list(&mut host, SLOT_HASH, &mut out),
            Some("invalid tuning list size")
        );
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(SLOT_LIST, 4);
        let mut out = Vec::new();
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("unreadable tuning list")
        );
        assert_eq!(out, vec![0]);
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.block_read(SLOT_LIST, 4);
        host.free_fault = true;
        let mut out = Vec::new();
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("tuning engine fault")
        );
        assert_eq!(out, vec![0]);
        assert_eq!(host.fault_calls, 1);

        let mut host = fixture();
        let shop = host.open_shop();
        host.slots_reply.count = 1;
        host.slots_reply.capacity = 0;
        host.free_fault = true;
        let mut out = vec![7u32];
        assert_eq!(
            shop.list(&mut host, 0, &mut out),
            Some("tuning engine fault")
        );
        assert_eq!(out, vec![7]);
    }

    #[test]
    fn replace_checks_native_and_calls_fit_or_remove() {
        let mut host = fixture();
        let shop = host.open_shop();
        assert_eq!(shop.replace(&mut host, 0, ITEM), None);
        assert_eq!(host.native_calls, vec![K_FIT_MOD_ITEM]);
        assert_eq!(host.fit_calls, vec![(VEH, ITEM)]);
        assert!(host.remove_calls.is_empty());

        assert_eq!(shop.replace(&mut host, 0xAA, 0), None);
        assert_eq!(host.native_calls, vec![K_FIT_MOD_ITEM, K_REMOVE_MOD_ITEM]);
        assert_eq!(host.remove_calls, vec![(VEH, 0xAA)]);

        let mut host = fixture();
        let shop = host.open_shop();
        host.absent_natives.insert(K_FIT_MOD_ITEM);
        assert_eq!(
            shop.replace(&mut host, 0, ITEM),
            Some("tuning native unavailable")
        );
        assert!(host.fit_calls.is_empty());
        assert_eq!(host.fault_calls, 0);
        host.absent_natives.clear();
        host.absent_natives.insert(K_REMOVE_MOD_ITEM);
        assert_eq!(
            shop.replace(&mut host, 0, 0),
            Some("tuning native unavailable")
        );
        assert!(host.remove_calls.is_empty());

        let mut host = fixture();
        let shop = host.open_shop();
        host.fit_fault = true;
        assert_eq!(
            shop.replace(&mut host, 0, ITEM),
            Some("tuning engine fault")
        );
        assert_eq!(host.fit_calls, vec![(VEH, ITEM)]);
        assert_eq!(host.fault_calls, 1);
        host.fit_fault = false;
        host.remove_fault = true;
        assert_eq!(
            shop.replace(&mut host, 0xAA, 0),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 2);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn apply_checks_signatures_control_and_runs_refit() {
        let now = Snapshot {
            model: MODEL,
            kit: KIT,
            preset: PRESET,
            installed: vec![H1, H2],
            ..Snapshot::default()
        };
        let remove = vec![H1];
        let add = vec![H3];

        for rva in [K_ENTER_RVA, K_LEAVE_RVA, K_INSTALL_RVA, K_REMOVE_RVA] {
            let mut host = fixture();
            let shop = host.open_shop();
            host.bad_heads.insert(rva);
            assert_eq!(
                shop.apply(&mut host, &now, &remove, &add),
                Some("unverified tuning restore")
            );
            assert_eq!(host.head_calls.last(), Some(&(BASE, rva)));
            assert!(host.entered.is_empty());
            assert!(host.logs.is_empty());
        }

        let mut host = fixture();
        let shop = host.open_shop();
        host.shared = (0x99, true);
        assert_eq!(
            shop.apply(&mut host, &now, &remove, &add),
            Some("not controlled")
        );
        assert_eq!(host.head_calls.len(), 10);
        assert!(host.entered.is_empty());
        assert!(host.logs.is_empty());

        let mut host = fixture();
        let mut shop = host.open_shop();
        shop.copy_net = 0x55;
        host.remotes.insert(
            0x55,
            Remote {
                kind: ENTITY_VEHICLE,
                left: true,
                spawned: true,
                ped: VEH,
            },
        );
        assert_eq!(
            shop.apply(&mut host, &now, &remove, &add),
            Some("not controlled")
        );
        host.remotes.insert(
            0x55,
            Remote {
                kind: ENTITY_VEHICLE,
                left: false,
                spawned: true,
                ped: VEH,
            },
        );
        assert_eq!(shop.apply(&mut host, &now, &remove, &add), None);

        let mut host = fixture();
        let shop = host.open_shop();
        host.put_u32(DEF3 + K_HASH_AT, H2);
        assert_eq!(
            shop.apply(&mut host, &now, &remove, &add),
            Some("ambiguous tuning catalogue")
        );
        assert!(host.entered.is_empty());
        assert!(host.logs.is_empty());

        let mut host = fixture();
        let shop = host.open_shop();
        assert_eq!(shop.apply(&mut host, &now, &remove, &add), None);
        assert_eq!(
            host.head_calls[6..].to_vec(),
            vec![
                (BASE, K_ENTER_RVA),
                (BASE, K_LEAVE_RVA),
                (BASE, K_INSTALL_RVA),
                (BASE, K_REMOVE_RVA),
            ]
        );
        assert_eq!(host.entered, vec![BASE + K_GUARD]);
        assert_eq!(host.left, vec![BASE + K_GUARD]);
        assert_eq!(host.removed, vec![(COMP, H1)]);
        assert_eq!(host.installed, vec![(COMP, DEF3, 0)]);
        assert_eq!(host.raw_u8(DEF1 + K_STANDALONE), 0);
        assert_eq!(host.raw_u8(DEF2 + K_STANDALONE), 0);
        assert_eq!(host.raw_u8(DEF3 + K_STANDALONE), 0);
        assert_eq!(host.look_calls.len(), 2);
        assert_eq!(
            host.logs,
            vec![format!(
                "tuning restore: model={:016X} kit={:08X} fitted=2 remove=1 add=1 result=submitted",
                MODEL, KIT
            )]
        );

        let mut host = fixture();
        let shop = host.open_shop();
        host.lock_enter_ok = false;
        assert_eq!(
            shop.apply(&mut host, &now, &remove, &add),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert!(host.entered.is_empty());
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[0],
            "vehicle tuning: engine call faulted, disabled for this process"
        );
        assert!(host.logs[1].ends_with("result=tuning engine fault"));
    }

    #[test]
    fn slot_of_checks_gate_and_native_result() {
        let mut shop = VehicleShop::new();
        let mut host = fixture();
        assert_eq!(shop.slot_of(&mut host, 0), 0);
        assert!(host.native_calls.is_empty());

        host.faulted = true;
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);
        assert!(host.native_calls.is_empty());

        let mut host = fixture();
        host.version = K_BUILD + 1;
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);
        assert!(host.native_calls.is_empty());

        let mut host = fixture();
        host.absent_natives.insert(K_GET_ITEM_SLOT);
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);
        assert_eq!(host.native_calls, vec![K_GET_ITEM_SLOT]);
        assert!(host.item_slot_calls.is_empty());

        let mut host = fixture();
        host.item_slot_result = Some(0);
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);
        assert_eq!(host.item_slot_calls, vec![(K_GET_ITEM_SLOT, ITEM)]);

        let mut host = fixture();
        host.item_slot_result = Some(u32::MAX);
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);

        let mut host = fixture();
        host.item_slot_result = Some(12);
        assert_eq!(shop.slot_of(&mut host, ITEM), 12);
        assert_eq!(host.item_slot_calls, vec![(K_GET_ITEM_SLOT, ITEM)]);

        let mut host = fixture();
        host.item_slot_result = None;
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);
        assert_eq!(host.fault_calls, 1);
        assert_eq!(
            host.logs,
            vec!["vehicle tuning: engine call faulted, disabled for this process"]
        );
        assert_eq!(shop.slot_of(&mut host, ITEM), 0);
        assert_eq!(host.item_slot_calls.len(), 1);
        assert_eq!(host.fault_calls, 1);
    }

    fn options_for(host: &mut Mock, slot: u32, values: &[u32]) {
        for (i, value) in values.iter().enumerate() {
            host.put_u32(OPTIONS_LIST + i as u64 * 4, *value);
        }
        host.options_reply.insert(
            slot,
            GameList {
                capacity: values.len() as u32,
                count: values.len() as u32,
                data: OPTIONS_LIST,
                reserved: [0; 2],
            },
        );
    }

    #[test]
    fn restore_guards_pace_open_validation_and_apply() {
        let saved = Equipment {
            model: MODEL,
            kit: KIT,
            preset: PRESET,
            installed: vec![H2, H1],
        };

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        vehicle_shop.pace.replaced(VEH, 1000);
        host.now = 1000;
        assert_eq!(
            vehicle_shop.restore(&mut host, VEH, &saved),
            Some("tuning pending")
        );
        assert_eq!(host.now_calls, 1);
        assert!(host.head_calls.is_empty());

        host.now = 1350;
        assert_eq!(vehicle_shop.restore(&mut host, VEH, &saved), None);
        assert_eq!(host.now_calls, 3);
        assert_eq!(host.head_calls.len(), 6);
        assert_eq!(host.look_calls.len(), 1);
        assert!(vehicle_shop.pace.recent(VEH, 1350));
        assert!(!vehicle_shop.pace.recent(VEH, 1700));
        assert!(!vehicle_shop.pace.waiting(VEH));
        assert!(host.logs.is_empty());
        assert!(host.entered.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.faulted = true;
        assert_eq!(
            vehicle_shop.restore(&mut host, VEH, &saved),
            Some("tuning disabled after engine fault")
        );
        assert_eq!(host.now_calls, 1);
        assert!(host.head_calls.is_empty());
        assert!(!vehicle_shop.pace.recent(VEH, 1000));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.bad_heads.insert(K_READ.rva);
        assert_eq!(
            vehicle_shop.restore(&mut host, VEH, &saved),
            Some("unverified game build")
        );
        assert!(!vehicle_shop.pace.recent(VEH, 1000));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.shared = (0x99, true);
        assert_eq!(
            vehicle_shop.restore(&mut host, VEH, &saved),
            Some("not controlled")
        );
        assert_eq!(host.head_calls.len(), 6);
        assert!(!vehicle_shop.pace.recent(VEH, 1000));
        assert!(!vehicle_shop.pace.waiting(VEH));
        assert_eq!(host.fault_calls, 0);

        for (bad, expected) in [
            (
                Equipment {
                    model: 0,
                    kit: KIT,
                    preset: PRESET,
                    installed: vec![H1],
                },
                "tuning unavailable",
            ),
            (
                Equipment {
                    model: MODEL,
                    kit: KIT,
                    preset: PRESET,
                    installed: vec![H1, H1],
                },
                "duplicate tuning item",
            ),
            (
                Equipment {
                    model: MODEL + 1,
                    kit: KIT,
                    preset: PRESET,
                    installed: vec![H1],
                },
                "different model",
            ),
            (
                Equipment {
                    model: MODEL,
                    kit: KIT + 1,
                    preset: PRESET,
                    installed: vec![H1],
                },
                "different kit",
            ),
            (
                Equipment {
                    model: MODEL,
                    kit: KIT,
                    preset: PRESET + 1,
                    installed: vec![H1],
                },
                "different preset",
            ),
        ] {
            let mut host = fixture();
            let mut vehicle_shop = VehicleShop::new();
            assert_eq!(
                vehicle_shop.restore(&mut host, VEH, &bad),
                Some(expected)
            );
            assert!(!vehicle_shop.pace.recent(VEH, 1000));
            assert_eq!(host.now_calls, 1);
            assert!(host.logs.is_empty());
            assert!(host.entered.is_empty());
            assert!(host.fit_calls.is_empty());
        }

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.put_u64(COMP + 0x288, 0x9000_0000);
        host.put_u32(0x9000_0000 + 0xC, 1);
        assert_eq!(
            vehicle_shop.restore(&mut host, VEH, &saved),
            Some("tuning pending")
        );
        assert!(!vehicle_shop.pace.recent(VEH, 1000));
        assert!(host.entered.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        let add_saved = Equipment {
            model: MODEL,
            kit: KIT,
            preset: PRESET,
            installed: vec![H1, H2, H3],
        };
        assert_eq!(vehicle_shop.restore(&mut host, VEH, &add_saved), None);
        assert_eq!(host.now_calls, 2);
        assert_eq!(host.installed, vec![(COMP, DEF3, 0)]);
        assert!(host.removed.is_empty());
        assert_eq!(host.entered, vec![BASE + K_GUARD]);
        assert_eq!(host.left, vec![BASE + K_GUARD]);
        assert_eq!(host.look_calls.len(), 2);
        assert_eq!(
            host.logs,
            vec![format!(
                "tuning restore: model={:016X} kit={:08X} fitted=2 remove=0 add=1 result=submitted",
                MODEL, KIT
            )]
        );
        assert!(vehicle_shop.pace.recent(VEH, 1000));
        assert!(!vehicle_shop.pace.waiting(VEH));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        let remove_saved = Equipment {
            model: MODEL,
            kit: KIT,
            preset: PRESET,
            installed: vec![H1],
        };
        assert_eq!(vehicle_shop.restore(&mut host, VEH, &remove_saved), None);
        assert_eq!(host.removed, vec![(COMP, H2)]);
        assert!(host.installed.is_empty());
        assert_eq!(
            host.logs,
            vec![format!(
                "tuning restore: model={:016X} kit={:08X} fitted=2 remove=1 add=0 result=submitted",
                MODEL, KIT
            )]
        );

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.put_u32(DEF3 + K_HASH_AT, H2);
        assert_eq!(
            vehicle_shop.restore(&mut host, VEH, &add_saved),
            Some("ambiguous tuning catalogue")
        );
        assert_eq!(host.now_calls, 1);
        assert!(!vehicle_shop.pace.recent(VEH, 1000));
        assert!(host.entered.is_empty());
        assert!(host.logs.is_empty());
    }

    #[test]
    fn get_snapshots_tuning_and_marks_pending_from_pace() {
        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        let mut out = Snapshot::default();
        assert_eq!(vehicle_shop.get(&mut host, VEH, &mut out), None);
        assert_eq!(out.model, MODEL);
        assert_eq!(out.kit, KIT);
        assert_eq!(out.preset, PRESET);
        assert_eq!(out.installed, vec![H1, H2]);
        assert!(!out.pending);
        assert_eq!(out.linked_only, vec![H1, H2, H3]);
        assert!(out.links_known);
        assert_eq!(
            out.slots,
            vec![Slot {
                hash: SLOT_HASH,
                item: ITEM,
                options: Vec::new(),
            }]
        );
        assert_eq!(host.head_calls.len(), 12);
        assert_eq!(host.look_calls.len(), 2);
        assert_eq!(
            host.read_calls,
            vec![(BASE + u64::from(K_READ.rva), ID, SLOT_HASH)]
        );
        assert_eq!(
            host.slots_calls,
            vec![(BASE + u64::from(K_SLOTS.rva), ID)]
        );
        assert_eq!(
            host.options_calls,
            vec![(BASE + u64::from(K_OPTIONS.rva), ID, SLOT_HASH)]
        );
        assert_eq!(
            host.free_calls,
            vec![(BASE + u64::from(K_FREE.rva), SLOT_LIST)]
        );
        assert_eq!(host.now_calls, 0);
        assert!(!host.faulted);

        vehicle_shop
            .pace
            .put(VEH, Change { slot: SLOT_HASH, item: ITEM2 });
        let mut pending = Snapshot::default();
        assert_eq!(vehicle_shop.get(&mut host, VEH, &mut pending), None);
        assert!(pending.pending);
        assert!(host.logs.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.faulted = true;
        let mut out = Snapshot::default();
        assert_eq!(
            vehicle_shop.get(&mut host, VEH, &mut out),
            Some("tuning disabled after engine fault")
        );
        assert!(host.head_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.model_result = None;
        let mut out = Snapshot::default();
        assert_eq!(
            vehicle_shop.get(&mut host, VEH, &mut out),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert_eq!(
            host.logs,
            vec!["vehicle tuning: engine call faulted, disabled for this process"]
        );

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.read_fault = true;
        let mut out = Snapshot::default();
        assert_eq!(
            vehicle_shop.get(&mut host, VEH, &mut out),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert_eq!(host.read_calls.len(), 1);
        assert_eq!(
            host.read_calls[0],
            (BASE + u64::from(K_READ.rva), ID, SLOT_HASH)
        );
        assert!(out.slots.is_empty());
        assert_eq!(out.model, MODEL);
        assert_eq!(out.installed, vec![H1, H2]);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.slots_fault = true;
        let mut out = Snapshot::default();
        assert_eq!(
            vehicle_shop.get(&mut host, VEH, &mut out),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert!(out.slots.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.put_u32(SLOT_LIST, 0);
        let mut out = Snapshot::default();
        assert_eq!(
            vehicle_shop.get(&mut host, VEH, &mut out),
            Some("invalid slot list")
        );
        assert_eq!(host.fault_calls, 0);
        assert_eq!(
            host.free_calls,
            vec![(BASE + u64::from(K_FREE.rva), SLOT_LIST)]
        );
    }

    #[test]
    fn get_slot_reads_current_item_for_known_slot() {
        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        let mut item = 0xDEAD;
        assert_eq!(
            vehicle_shop.get_slot(&mut host, VEH, SLOT_HASH, &mut item),
            None
        );
        assert_eq!(item, ITEM);
        assert_eq!(
            host.read_calls,
            vec![(BASE + u64::from(K_READ.rva), ID, SLOT_HASH)]
        );
        assert_eq!(
            host.slots_calls,
            vec![(BASE + u64::from(K_SLOTS.rva), ID)]
        );
        assert_eq!(
            host.free_calls,
            vec![(BASE + u64::from(K_FREE.rva), SLOT_LIST)]
        );
        assert_eq!(host.now_calls, 0);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        let mut item = 0xDEAD;
        assert_eq!(
            vehicle_shop.get_slot(&mut host, VEH, 0, &mut item),
            Some("slot not on this vehicle")
        );
        assert_eq!(item, 0xDEAD);
        assert!(host.read_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        let mut item = 0xDEAD;
        assert_eq!(
            vehicle_shop.get_slot(&mut host, VEH, 0x999, &mut item),
            Some("slot not on this vehicle")
        );
        assert!(host.read_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.faulted = true;
        let mut item = 0xDEAD;
        assert_eq!(
            vehicle_shop.get_slot(&mut host, VEH, SLOT_HASH, &mut item),
            Some("tuning disabled after engine fault")
        );
        assert_eq!(item, 0xDEAD);
        assert!(host.head_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.read_fault = true;
        let mut item = 0xDEAD;
        assert_eq!(
            vehicle_shop.get_slot(&mut host, VEH, SLOT_HASH, &mut item),
            Some("tuning engine fault")
        );
        assert_eq!(item, 0);
        assert_eq!(host.fault_calls, 1);
        assert_eq!(host.logs.len(), 1);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.slots_fault = true;
        let mut item = 0xDEAD;
        assert_eq!(
            vehicle_shop.get_slot(&mut host, VEH, SLOT_HASH, &mut item),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert!(host.read_calls.is_empty());
    }

    const ITEM2: u32 = 0x4444_5555;

    #[test]
    fn set_part_queues_change_without_submitting() {
        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, ITEM2]);
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM2),
            None
        );
        assert!(host.fit_calls.is_empty());
        assert!(host.remove_calls.is_empty());
        assert!(host.native_calls.is_empty());
        assert_eq!(
            host.options_calls,
            vec![(BASE + u64::from(K_OPTIONS.rva), ID, SLOT_HASH)]
        );
        assert_eq!(
            host.free_calls,
            vec![
                (BASE + u64::from(K_FREE.rva), SLOT_LIST),
                (BASE + u64::from(K_FREE.rva), OPTIONS_LIST),
            ]
        );
        assert!(vehicle_shop.pace.waiting(VEH));
        let mut queued = Vec::new();
        vehicle_shop.pace.step(
            1000,
            |_| true,
            |v, c| {
                queued.push((v, *c));
                None
            },
            |_, _, _| {},
        );
        assert_eq!(
            queued,
            vec![(VEH, Change { slot: SLOT_HASH, item: ITEM2 })]
        );
        assert!(!vehicle_shop.pace.waiting(VEH));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, ITEM2]);
        assert_eq!(vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM), None);
        assert!(vehicle_shop.pace.waiting(VEH));
        assert!(host.options_calls.is_empty());
        assert_eq!(host.free_calls.len(), 1);
        let mut queued = Vec::new();
        vehicle_shop.pace.step(
            1000,
            |_| true,
            |v, c| {
                queued.push((v, *c));
                None
            },
            |_, _, _| {},
        );
        assert_eq!(queued, vec![(VEH, Change { slot: SLOT_HASH, item: ITEM })]);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        assert_eq!(vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, 0), None);
        assert!(host.options_calls.is_empty());
        assert!(vehicle_shop.pace.waiting(VEH));
        let mut queued = Vec::new();
        vehicle_shop.pace.step(
            1000,
            |_| true,
            |v, c| {
                queued.push((v, *c));
                None
            },
            |_, _, _| {},
        );
        assert_eq!(queued, vec![(VEH, Change { slot: SLOT_HASH, item: 0 })]);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, H3]);
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, H3),
            Some("part requires a preset")
        );
        assert!(!vehicle_shop.pace.waiting(VEH));
        assert_eq!(host.free_calls.len(), 2);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.read_replies.insert(SLOT_HASH, H3);
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, 0),
            Some("part requires a preset")
        );
        assert!(!vehicle_shop.pace.waiting(VEH));
    }

    #[test]
    fn set_part_and_fit_reject_bad_state_and_native_faults() {
        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM]);
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM2),
            Some("part not offered for this slot")
        );
        assert!(!vehicle_shop.pace.waiting(VEH));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.shared = (0x99, true);
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM2),
            Some("not vehicle owner")
        );
        assert!(host.slots_calls.is_empty());
        assert!(host.read_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.faulted = true;
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM2),
            Some("tuning disabled after engine fault")
        );
        assert!(!vehicle_shop.pace.waiting(VEH));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.read_fault = true;
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM2),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert!(!vehicle_shop.pace.waiting(VEH));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, ITEM2]);
        host.block_read(OPTIONS_LIST, 8);
        assert_eq!(
            vehicle_shop.set_part(&mut host, VEH, SLOT_HASH, ITEM2),
            Some("unreadable tuning list")
        );
        assert!(!vehicle_shop.pace.waiting(VEH));
        assert_eq!(host.free_calls.len(), 2);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, ITEM2]);
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM2 }),
            None
        );
        assert_eq!(host.native_calls, vec![K_FIT_MOD_ITEM]);
        assert_eq!(host.fit_calls, vec![(VEH, ITEM2)]);
        assert!(host.remove_calls.is_empty());
        assert!(!vehicle_shop.pace.waiting(VEH));
        assert_eq!(host.fault_calls, 0);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: 0 }),
            None
        );
        assert_eq!(host.native_calls, vec![K_REMOVE_MOD_ITEM]);
        assert_eq!(host.remove_calls, vec![(VEH, ITEM)]);
        assert!(host.fit_calls.is_empty());
        assert!(!vehicle_shop.pace.waiting(VEH));

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM }),
            None
        );
        assert!(host.native_calls.is_empty());
        assert!(host.fit_calls.is_empty());
        assert!(host.remove_calls.is_empty());
        assert!(host.options_calls.is_empty());
        assert_eq!(host.free_calls.len(), 1);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM]);
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM2 }),
            Some("part not offered for this slot")
        );
        assert!(host.native_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, H3]);
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: H3 }),
            Some("part requires a preset")
        );
        assert!(host.native_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.shared = (0x99, true);
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM2 }),
            Some("not vehicle owner")
        );
        assert!(host.slots_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.faulted = true;
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM2 }),
            Some("tuning disabled after engine fault")
        );
        assert!(host.head_calls.is_empty());

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, ITEM2]);
        host.fit_fault = true;
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM2 }),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert_eq!(host.fit_calls, vec![(VEH, ITEM2)]);
        assert_eq!(host.native_calls, vec![K_FIT_MOD_ITEM]);
        assert_eq!(
            host.logs,
            vec!["vehicle tuning: engine call faulted, disabled for this process"]
        );

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.remove_fault = true;
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: 0 }),
            Some("tuning engine fault")
        );
        assert_eq!(host.fault_calls, 1);
        assert_eq!(host.remove_calls, vec![(VEH, ITEM)]);
        assert_eq!(host.logs.len(), 1);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        options_for(&mut host, SLOT_HASH, &[ITEM, ITEM2]);
        host.absent_natives.insert(K_FIT_MOD_ITEM);
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: ITEM2 }),
            Some("tuning native unavailable")
        );
        assert!(host.fit_calls.is_empty());
        assert_eq!(host.fault_calls, 0);

        let mut host = fixture();
        let mut vehicle_shop = VehicleShop::new();
        host.absent_natives.insert(K_REMOVE_MOD_ITEM);
        assert_eq!(
            vehicle_shop.fit(&mut host, VEH, &Change { slot: SLOT_HASH, item: 0 }),
            Some("tuning native unavailable")
        );
        assert!(host.remove_calls.is_empty());
        assert_eq!(host.fault_calls, 0);
    }
}
