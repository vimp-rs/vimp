use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::script_world;
use vimp_client::tuning_replica::{Hashes, Snapshot};
use vimp_client::tuningsync;
use vimp_client::vehicle_shop as vs;
use vimp_client::wire;

pub trait Backend: crate::vehicleshop::Backend {
    fn after_preset(&mut self, net: u16, now: u64);
    fn invalidate_deformation(&mut self, net: u16, now: u64);
    fn refit_copy(&mut self, net: u16, vehicle: u64, now: u64);
    fn sent_vehicle_net(&mut self) -> u16;
}

pub use crate::vehicleshop::ProdBackend;

impl Backend for ProdBackend {
    fn after_preset(&mut self, net: u16, now: u64) {
        crate::plate::after_preset(net, now);
    }

    fn invalidate_deformation(&mut self, net: u16, now: u64) {
        crate::deformation::invalidate(net, now);
    }

    fn refit_copy(&mut self, _net: u16, _vehicle: u64, _now: u64) {}

    fn sent_vehicle_net(&mut self) -> u16 {
        0
    }
}

const K_GUARDS: [vimp_client::outfit_metaped::GameFn; 10] = [
    vs::K_OBJECT_FROM_REF,
    vs::K_LOOK_COMP,
    vs::K_SLOTS,
    vs::K_OPTIONS,
    vs::K_READ,
    vs::K_FREE,
    vs::K_ENTER,
    vs::K_LEAVE,
    vs::K_INSTALL,
    vs::K_REMOVE,
];

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
    shop: Option<vs::Shop>,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host {
            backend,
            shop: None,
        }
    }

    fn open_vehicle(&mut self, vehicle: u64) -> Option<&'static str> {
        let mut shop = vs::Shop::new(vehicle);
        let result = {
            let mut h = crate::vehicleshop::Host::new(&mut *self.backend);
            shop.open(&mut h)
        };
        if result.is_some() {
            self.shop = None;
        } else {
            self.shop = Some(shop);
        }
        result
    }

    fn ready(&mut self, vehicle: u64) -> Option<&'static str> {
        let cached = self
            .shop
            .as_ref()
            .is_some_and(|s| s.vehicle == vehicle && s.component != 0);
        if cached {
            None
        } else {
            self.open_vehicle(vehicle)
        }
    }
}

impl<'a, B: Backend> tuningsync::Host for Host<'a, B> {
    fn available(&mut self) -> bool {
        if self.backend.faulted() {
            return false;
        }
        let base = self.backend.game_base();
        if base == 0 || self.backend.game_version() != vs::K_BUILD {
            return false;
        }
        for f in K_GUARDS {
            let mut h = crate::vehicleshop::Host::new(&mut *self.backend);
            if !vs::Host::head_matches(&mut h, base, f.rva) {
                return false;
            }
        }
        true
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }

    fn is_owner(&mut self, net: u16) -> bool {
        let me = self.backend.my_id();
        me > 0 && self.backend.net_owner(net) == Some(me)
    }

    fn faulted(&mut self) -> bool {
        self.backend.faulted()
    }

    fn rel_pending(&mut self) -> usize {
        crate::session::app().net_pending.load(Ordering::Relaxed)
    }

    fn sent_vehicle_net(&mut self) -> u16 {
        self.backend.sent_vehicle_net()
    }

    fn shared_vehicle_net(&mut self, vehicle: u64) -> (u16, bool) {
        match self.backend.shared_vehicle_net(vehicle) {
            Some(net) => (net, true),
            None => (0, false),
        }
    }

    fn vehicle_valid(&mut self, vehicle: u64) -> bool {
        let (a, b) = self.backend.entity_of(vehicle);
        a != 0 || b != 0
    }

    fn visits(&mut self) -> Vec<tuningsync::Visit> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        visits_of(&state.world)
    }

    fn has_remote(&mut self, net: u16) -> bool {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.contains_key(&net)
    }

    fn slot_of(&mut self, item: u32) -> u32 {
        let mut shop = vs::VehicleShop::new();
        let mut h = crate::vehicleshop::Host::new(&mut *self.backend);
        shop.slot_of(&mut h, item)
    }

    fn after_preset(&mut self, net: u16, now: u64) {
        self.backend.after_preset(net, now);
    }

    fn invalidate_deformation(&mut self, net: u16, now: u64) {
        self.backend.invalidate_deformation(net, now);
    }

    fn refit_copy(&mut self, net: u16, vehicle: u64, now: u64) {
        self.backend.refit_copy(net, vehicle, now);
    }

    fn shop_open(&mut self, vehicle: u64) -> Option<&'static str> {
        self.open_vehicle(vehicle)
    }

    fn shop_identity(&mut self, vehicle: u64, out: &mut Snapshot) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.identity(&mut h, out)
    }

    fn shop_waiting(&mut self, vehicle: u64, pending: &mut bool) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.waiting(&mut h, pending)
    }

    fn shop_installed(&mut self, vehicle: u64, out: &mut Hashes) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.installed(&mut h, out)
    }

    fn shop_list(&mut self, vehicle: u64, slot: u32, out: &mut Hashes) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.list(&mut h, slot, out)
    }

    fn shop_unchanged(&mut self, vehicle: u64, before: &Snapshot) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.unchanged(&mut h, before)
    }

    fn shop_writable(&mut self, vehicle: u64, copy_net: Option<u16>) -> bool {
        if self.ready(vehicle).is_some() {
            return false;
        }
        let Self { backend, shop } = self;
        let shop = shop.as_mut().unwrap();
        shop.copy_net = copy_net.unwrap_or(0);
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.writable(&mut h)
    }

    fn shop_links(&mut self, vehicle: u64, out: &mut Hashes) -> bool {
        if self.ready(vehicle).is_some() {
            return false;
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.links(&mut h, out)
    }

    fn shop_read(&mut self, vehicle: u64, slot: u32, item: &mut u32) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.read_item(&mut h, slot, item)
    }

    fn shop_replace(&mut self, vehicle: u64, old: u32, item: u32) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_ref().unwrap();
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.replace(&mut h, old, item)
    }

    fn shop_apply(
        &mut self,
        vehicle: u64,
        copy_net: Option<u16>,
        now: &Snapshot,
        remove: &Hashes,
        add: &Hashes,
    ) -> Option<&'static str> {
        if let Some(error) = self.ready(vehicle) {
            return Some(error);
        }
        let Self { backend, shop } = self;
        let shop = shop.as_mut().unwrap();
        shop.copy_net = copy_net.unwrap_or(0);
        let mut h = crate::vehicleshop::Host::new(&mut **backend);
        shop.apply(&mut h, now, remove, add)
    }
}

fn visits_of(world: &script_world::World) -> Vec<tuningsync::Visit> {
    let mut out = Vec::new();
    for mv in world.my_vehicles.values() {
        out.push(tuningsync::Visit {
            net: mv.net,
            vehicle: mv.entity,
            local: true,
            traffic: false,
        });
    }
    for tv in world.traffic.values() {
        out.push(tuningsync::Visit {
            net: tv.net,
            vehicle: tv.entity,
            local: true,
            traffic: true,
        });
    }
    for (&net, rm) in &world.remotes {
        if net < 0xFF00
            && rm.kind == wire::ENTITY_VEHICLE
            && !rm.left
            && rm.spawned
        {
            out.push(tuningsync::Visit {
                net,
                vehicle: rm.ped,
                local: false,
                traffic: false,
            });
        }
    }
    out
}

static STATE: Mutex<Option<tuningsync::State>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn with_state<R>(f: impl FnOnce(&mut tuningsync::State, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(tuningsync::State::default);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn hello() {
    with_state(|state, host| state.hello(host));
}

pub fn introduce(net: u16, vehicle: bool) {
    with_state(|state, _| state.introduce(net, vehicle));
}

pub fn appearance(net: u16, model: u64) {
    with_state(|state, _| state.appearance(net, model));
}

pub fn handover(net: u16, epoch: u16, now: u64) {
    with_state(|state, _| state.handover(net, epoch, now));
}

pub fn receive(kind: u8, body: &[u8]) {
    with_state(|state, host| state.receive(kind, body, host));
}

pub fn leaving(net: u16, now: u64) {
    with_state(|state, host| state.leaving(net, now, host));
}

pub fn step(now: u64) {
    with_state(|state, host| state.step(now, host));
}

pub fn reset() {
    with_state(|state, _| state.reset());
}

pub fn invalidate(net: u16, now: u64) {
    with_state(|state, _| state.invalidate(net, now));
}

pub fn blocked(net: u16, now: u64) -> bool {
    with_state(|state, host| state.blocked(host, net, now))
}

pub fn equipped(net: u16) -> bool {
    with_state(|state, host| state.equipped(host, net))
}

pub fn slot_of(item: u32) -> u32 {
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    tuningsync::Host::slot_of(&mut host, item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::script_world::{NetEntity, World, WorldRemote};

    use vimp_client::tuningsync::Host as _;
    use vimp_client::vehicle_shop::{
        GameList, K_CATALOGUE, K_COUNT_AT, K_FIT_MOD_ITEM, K_HASH_AT,
        K_ITEMS_AT, K_KIT_AT, K_PRESET_AT, K_RECORDS, K_REMOVE_MOD_ITEM, K_STANDALONE,
    };

    const BASE: u64 = 0x1_4000_0000;
    const VKEY: u64 = 7;
    const CELL_A: u64 = 0x100;
    const CELL_B: u64 = 0x200;
    const OBJECT: u64 = 0x3000_0000;
    const ID: u32 = 0x4_002A;
    const COMP: u64 = 0x4000_0000;
    const MODEL: u64 = 0xFEDC_BA98_7654_3210;
    const KIT: u32 = 0xABCD;
    const PRESET: u32 = 7;
    const RECORDS_BASE: u64 = 0x5000_0000;
    const DEF1: u64 = RECORDS_BASE + 0x100;
    const DEF2: u64 = RECORDS_BASE + 0x200;
    const DEF3: u64 = RECORDS_BASE + 0x300;
    const LIST: u64 = 0x6000_0000;
    const CATALOGUE: u64 = 0x7000_0000;
    const OFFSETS: u64 = 0x7100_0000;
    const SLOT_LIST: u64 = 0x8000_0000;
    const OPTIONS_LIST: u64 = 0x8000_0100;
    const SLOT_HASH: u32 = 0x5555_AAAA;
    const ITEM: u32 = 0x4444_4444;
    const OLD: u32 = 0x9999_9999;
    const H1: u32 = 0x1111_1111;
    const H2: u32 = 0x2222_2222;
    const H3: u32 = 0x3333_3333;

    struct Mock {
        base: u64,
        version: u32,
        mem: BTreeMap<u64, u8>,
        entities: BTreeMap<u64, (u64, u64)>,
        resolve_reply: u64,
        model_info_reply: u64,
        native_replies: BTreeMap<u64, Option<[u64; 4]>>,
        missing_natives: BTreeSet<u64>,
        remote_reply: Option<(u8, bool, bool, u64)>,
        shared_reply: Option<u16>,
        owner_reply: Option<u32>,
        my: u32,
        now: u64,
        flag_reply: Option<bool>,
        look_reply: Option<u64>,
        lock_ok: bool,
        remove_ok: bool,
        install_ok: bool,
        slots_reply: GameList,
        options_reply: BTreeMap<u32, GameList>,
        read_replies: BTreeMap<u32, u32>,
        fit_fault: bool,
        remove_fault: bool,
        item_slot_reply: Option<u32>,
        faulted: bool,
        fault_calls: usize,
        logs: Vec<String>,
        look_calls: Vec<(u64, u32)>,
        lock_calls: Vec<(u64, u64)>,
        remove_calls: Vec<(u64, u64, u32)>,
        install_calls: Vec<(u64, u64, u64, u8)>,
        fit_calls: Vec<(u64, u32)>,
        remove_mod_calls: Vec<(u64, u32)>,
        after_preset_calls: Vec<(u16, u64)>,
        invalidate_calls: Vec<(u16, u64)>,
        refit_calls: Vec<(u16, u64, u64)>,
        sent: u16,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                version: vs::K_BUILD,
                mem: BTreeMap::new(),
                entities: BTreeMap::new(),
                resolve_reply: 0,
                model_info_reply: 0,
                native_replies: BTreeMap::new(),
                missing_natives: BTreeSet::new(),
                remote_reply: None,
                shared_reply: None,
                owner_reply: None,
                my: 0,
                now: 1000,
                flag_reply: Some(true),
                look_reply: None,
                lock_ok: true,
                remove_ok: true,
                install_ok: true,
                slots_reply: GameList::default(),
                options_reply: BTreeMap::new(),
                read_replies: BTreeMap::new(),
                fit_fault: false,
                remove_fault: false,
                item_slot_reply: None,
                faulted: false,
                fault_calls: 0,
                logs: Vec::new(),
                look_calls: Vec::new(),
                lock_calls: Vec::new(),
                remove_calls: Vec::new(),
                install_calls: Vec::new(),
                fit_calls: Vec::new(),
                remove_mod_calls: Vec::new(),
                after_preset_calls: Vec::new(),
                invalidate_calls: Vec::new(),
                refit_calls: Vec::new(),
                sent: 0,
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn native(&mut self, id: u64, reply: Option<[u64; 4]>) {
            self.native_replies.insert(id, reply);
        }

        fn fixture() -> Self {
            let mut m = Mock::new();
            for f in K_GUARDS {
                m.put(BASE.wrapping_add(u64::from(f.rva)), &f.head);
            }
            m.entities.insert(VKEY, (CELL_A, CELL_B));
            m.resolve_reply = OBJECT;
            m.put_u32(OBJECT.wrapping_add(0x9C), ID);
            m.look_reply = Some(COMP);
            m.native(GET_ENTITY_MODEL, Some([MODEL, 0, 0, 0]));
            m.native(IS_MODEL_A_VEHICLE, Some([1, 0, 0, 0]));
            m.native(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
            m.put_u32(COMP.wrapping_add(K_KIT_AT), KIT);
            m.put_u32(COMP.wrapping_add(u64::from(K_PRESET_AT)), PRESET);
            m.put_u32(COMP.wrapping_add(K_COUNT_AT), 2);
            m.put_u64(COMP.wrapping_add(K_ITEMS_AT), LIST);
            m.put_u64(LIST, DEF1);
            m.put_u64(LIST.wrapping_add(8), DEF2);
            for (def, hash) in [(DEF1, H1), (DEF2, H2), (DEF3, H3)] {
                m.put_u32(def.wrapping_add(K_HASH_AT), hash);
                m.put(def.wrapping_add(K_STANDALONE), &[0]);
            }
            m.put_u64(BASE.wrapping_add(K_CATALOGUE), CATALOGUE);
            m.put_u64(BASE.wrapping_add(K_RECORDS), RECORDS_BASE);
            m.put_u32(CATALOGUE.wrapping_add(0x14), 3);
            m.put_u64(CATALOGUE.wrapping_add(0x18), OFFSETS);
            m.put_u32(OFFSETS, 0x100);
            m.put_u32(OFFSETS.wrapping_add(4), 0x200);
            m.put_u32(OFFSETS.wrapping_add(8), 0x300);
            m.slots_reply = GameList {
                capacity: 1,
                count: 1,
                data: SLOT_LIST,
                reserved: [0; 2],
            };
            m.put_u32(SLOT_LIST, SLOT_HASH);
            m.put_u32(OPTIONS_LIST, ITEM);
            m.options_reply.insert(
                SLOT_HASH,
                GameList {
                    capacity: 1,
                    count: 1,
                    data: OPTIONS_LIST,
                    reserved: [0; 2],
                },
            );
            m.read_replies.insert(SLOT_HASH, OLD);
            m
        }
    }

    impl crate::vehicleshop::Backend for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.entities.get(&key).copied().unwrap_or((0, 0))
        }

        fn read_bytes(&mut self, at: u64, out: &mut [u8]) -> bool {
            for (i, b) in out.iter_mut().enumerate() {
                *b = self
                    .mem
                    .get(&at.wrapping_add(i as u64))
                    .copied()
                    .unwrap_or(0);
            }
            true
        }

        fn write_byte(&mut self, at: u64, value: u8) -> bool {
            self.mem.insert(at, value);
            true
        }

        fn native_exists(&mut self, id: u64) -> bool {
            !self.missing_natives.contains(&id)
        }

        fn call_native(&mut self, id: u64, _args: &[u64]) -> Option<[u64; 4]> {
            self.native_replies.get(&id).copied().flatten()
        }

        fn resolve_entity(&mut self, _a: u64, _b: u64) -> u64 {
            self.resolve_reply
        }

        fn model_info_of(&mut self, _index: u32) -> u64 {
            self.model_info_reply
        }

        fn remote_copy(&mut self, _net: u16) -> Option<(u8, bool, bool, u64)> {
            self.remote_reply
        }

        fn shared_vehicle_net(&mut self, _key: u64) -> Option<u16> {
            self.shared_reply
        }

        fn net_owner(&mut self, _net: u16) -> Option<u32> {
            self.owner_reply
        }

        fn my_id(&mut self) -> u32 {
            self.my
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn flag_usable(&mut self, definition: u64) -> Option<bool> {
            if self.faulted {
                return None;
            }
            self.flag_reply.or(Some(definition != 0))
        }

        fn call_look_comp(&mut self, addr: u64, id: u32) -> Option<u64> {
            self.look_calls.push((addr, id));
            self.look_reply
        }

        fn lock_call(&mut self, addr: u64, guard: u64) -> bool {
            self.lock_calls.push((addr, guard));
            self.lock_ok
        }

        fn remove_call(&mut self, addr: u64, component: u64, hash: u32) -> bool {
            self.remove_calls.push((addr, component, hash));
            self.remove_ok
        }

        fn install_call(
            &mut self,
            addr: u64,
            component: u64,
            definition: u64,
            expand: u8,
        ) -> bool {
            self.install_calls
                .push((addr, component, definition, expand));
            self.install_ok
        }

        fn call_slots(&mut self, _addr: u64, _id: u32, items: &mut GameList) -> bool {
            *items = self.slots_reply;
            true
        }

        fn call_options(
            &mut self,
            _addr: u64,
            _id: u32,
            slot: u32,
            items: &mut GameList,
        ) -> bool {
            if let Some(reply) = self.options_reply.get(&slot) {
                *items = *reply;
                true
            } else {
                false
            }
        }

        fn call_free(&mut self, _addr: u64, _data: u64) -> bool {
            true
        }

        fn call_read(&mut self, _addr: u64, item: &mut u32, _id: u32, hash: u32) -> bool {
            *item = self.read_replies.get(&hash).copied().unwrap_or(0);
            true
        }

        fn fit_mod(&mut self, key: u64, item: u32) -> bool {
            self.fit_calls.push((key, item));
            !self.fit_fault
        }

        fn remove_mod(&mut self, key: u64, old: u32) -> bool {
            self.remove_mod_calls.push((key, old));
            !self.remove_fault
        }

        fn call_get_item_slot(&mut self, _hash: u64, item: u32) -> Option<u32> {
            if item == 0 {
                None
            } else {
                self.item_slot_reply
            }
        }

        fn faulted(&mut self) -> bool {
            self.faulted
        }

        fn fault(&mut self) -> &'static str {
            self.fault_calls += 1;
            self.faulted = true;
            self.logs
                .push("vehicle tuning: engine call faulted, disabled for this process".to_string());
            "tuning engine fault"
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    impl Backend for Mock {
        fn after_preset(&mut self, net: u16, now: u64) {
            self.after_preset_calls.push((net, now));
        }

        fn invalidate_deformation(&mut self, net: u16, now: u64) {
            self.invalidate_calls.push((net, now));
        }

        fn refit_copy(&mut self, net: u16, vehicle: u64, now: u64) {
            self.refit_calls.push((net, vehicle, now));
        }

        fn sent_vehicle_net(&mut self) -> u16 {
            self.sent
        }
    }

    const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
    const IS_MODEL_A_VEHICLE: u64 = 0xD218_24F5_CAB0_9D98;
    const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;

    #[test]
    fn available_requires_build_heads_and_unfaulted_shop() {
        let mut mock = Mock::fixture();
        let mut host = Host::new(&mut mock);
        assert!(host.available());
        assert_eq!(host.sent_vehicle_net(), 0);
        assert_eq!(host.rel_pending(), 0);

        for bad in 0..K_GUARDS.len() {
            let mut mock = Mock::fixture();
            let f = K_GUARDS[bad];
            mock.mem.remove(&BASE.wrapping_add(u64::from(f.rva)));
            let mut host = Host::new(&mut mock);
            assert!(!host.available(), "{}", f.what);
        }

        let mut mock = Mock::fixture();
        mock.base = 0;
        assert!(!Host::new(&mut mock).available());

        let mut mock = Mock::fixture();
        mock.version = vs::K_BUILD + 1;
        assert!(!Host::new(&mut mock).available());

        let mut mock = Mock::fixture();
        mock.faulted = true;
        let mut host = Host::new(&mut mock);
        assert!(!host.available());
        assert!(host.faulted());
        assert_eq!(host.after_preset(9, 50), ());
        assert_eq!(host.invalidate_deformation(9, 51), ());
        assert_eq!(host.refit_copy(9, VKEY, 52), ());
        assert_eq!(host.backend.after_preset_calls, vec![(9, 50)]);
        assert_eq!(host.backend.invalidate_calls, vec![(9, 51)]);
        assert_eq!(host.backend.refit_calls, vec![(9, VKEY, 52)]);
    }

    #[test]
    fn ownership_shared_remote_and_entity_queries() {
        let mut mock = Mock::fixture();
        mock.my = 1;
        mock.owner_reply = Some(1);
        mock.shared_reply = Some(9);
        mock.sent = 0x1234;
        let mut host = Host::new(&mut mock);
        assert!(host.is_owner(9));
        assert_eq!(host.shared_vehicle_net(VKEY), (9, true));
        assert_eq!(host.shared_vehicle_net(99), (9, true));
        assert!(host.vehicle_valid(VKEY));
        assert!(!host.vehicle_valid(99));
        assert_eq!(host.sent_vehicle_net(), 0x1234);
        assert_eq!(host.log("tuning line"), ());
        assert_eq!(host.backend.logs, vec!["tuning line".to_string()]);

        let mut mock = Mock::fixture();
        mock.my = 1;
        mock.owner_reply = Some(2);
        mock.shared_reply = None;
        let mut host = Host::new(&mut mock);
        assert!(!host.is_owner(9));
        assert_eq!(host.shared_vehicle_net(VKEY), (0, false));
        mock.my = 0;
        mock.owner_reply = Some(0);
        assert!(!Host::new(&mut mock).is_owner(9));
    }

    #[test]
    fn slot_of_uses_native_and_maps_missing_natives_and_faults() {
        let mut mock = Mock::fixture();
        mock.item_slot_reply = Some(11);
        let mut host = Host::new(&mut mock);
        assert_eq!(host.slot_of(0), 0);
        assert_eq!(host.slot_of(ITEM), 11);

        let mut mock = Mock::fixture();
        mock.missing_natives.insert(vs::K_GET_ITEM_SLOT);
        mock.item_slot_reply = Some(11);
        let mut host = Host::new(&mut mock);
        assert_eq!(host.slot_of(ITEM), 0);

        let mut mock = Mock::fixture();
        mock.item_slot_reply = None;
        let mut host = Host::new(&mut mock);
        assert_eq!(host.slot_of(ITEM), 0);
        assert!(host.faulted());
        assert_eq!(host.backend.fault_calls, 1);
        assert_eq!(host.backend.logs.len(), 1);
    }

    #[test]
    fn visits_include_owned_traffic_and_live_vehicle_remotes() {
        let mut world = World::default();
        world.my_vehicles.insert(
            9,
            NetEntity {
                entity: 100,
                net: 9,
            },
        );
        world.traffic.insert(
            4,
            NetEntity {
                entity: 200,
                net: 4,
            },
        );
        world.npcs.insert(
            5,
            NetEntity {
                entity: 300,
                net: 5,
            },
        );
        world.remotes.insert(
            12,
            WorldRemote {
                ped: 400,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                left: false,
            },
        );
        world.remotes.insert(
            13,
            WorldRemote {
                ped: 500,
                kind: wire::ENTITY_VEHICLE,
                spawned: false,
                left: false,
            },
        );
        world.remotes.insert(
            14,
            WorldRemote {
                ped: 600,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                left: true,
            },
        );
        world.remotes.insert(
            15,
            WorldRemote {
                ped: 700,
                kind: wire::ENTITY_PLAYER,
                spawned: true,
                left: false,
            },
        );
        world.remotes.insert(
            0xFF01,
            WorldRemote {
                ped: 800,
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                left: false,
            },
        );
        let visits = visits_of(&world);
        assert_eq!(
            visits,
            vec![
                tuningsync::Visit {
                    net: 9,
                    vehicle: 100,
                    local: true,
                    traffic: false,
                },
                tuningsync::Visit {
                    net: 4,
                    vehicle: 200,
                    local: true,
                    traffic: true,
                },
                tuningsync::Visit {
                    net: 12,
                    vehicle: 400,
                    local: false,
                    traffic: false,
                },
            ]
        );
    }

    #[test]
    fn shop_methods_forward_identity_waiting_installed_lists_links_and_write_checks() {
        let mut mock = Mock::fixture();
        let mut host = Host::new(&mut mock);
        assert_eq!(host.shop_open(VKEY), None);
        let mut snap = Snapshot::default();
        assert_eq!(host.shop_identity(VKEY, &mut snap), None);
        assert_eq!(snap.model, MODEL);
        assert_eq!(snap.kit, KIT);
        assert_eq!(snap.preset, PRESET);
        let mut pending = true;
        assert_eq!(host.shop_waiting(VKEY, &mut pending), None);
        assert!(!pending);
        assert_eq!(host.shop_installed(VKEY, &mut snap.installed), None);
        assert_eq!(snap.installed, vec![H1, H2]);
        assert!(host.shop_writable(VKEY, None));
        assert!(!host.shop_writable(VKEY, Some(9)));
        let mut slots = Vec::new();
        assert_eq!(host.shop_list(VKEY, 0, &mut slots), None);
        assert_eq!(slots, vec![SLOT_HASH]);
        let mut options = Vec::new();
        assert_eq!(host.shop_list(VKEY, SLOT_HASH, &mut options), None);
        assert_eq!(options, vec![ITEM]);
        let mut linked = Vec::new();
        assert!(host.shop_links(VKEY, &mut linked));
        assert_eq!(linked, vec![H1, H2, H3]);
        let mut item = 0;
        assert_eq!(host.shop_read(VKEY, SLOT_HASH, &mut item), None);
        assert_eq!(item, OLD);
        assert_eq!(host.shop_unchanged(VKEY, &snap), None);
        assert_eq!(host.shop_replace(VKEY, OLD, ITEM), None);
        assert_eq!(host.shop_replace(VKEY, OLD, 0), None);
        assert_eq!(host.backend.logs, Vec::<String>::new());
        assert_eq!(host.backend.fit_calls, vec![(VKEY, ITEM)]);
        assert_eq!(host.backend.remove_mod_calls, vec![(VKEY, OLD)]);

    }

    #[test]
    fn shop_errors_faults_and_changed_snapshot_are_reported() {
        let mut mock = Mock::fixture();
        mock.base = 0;
        let mut host = Host::new(&mut mock);
        assert_eq!(host.shop_open(VKEY), Some("unverified game build"));
        let mut snap = Snapshot::default();
        assert_eq!(
            host.shop_identity(VKEY, &mut snap),
            Some("unverified game build")
        );

        let mut mock = Mock::fixture();
        mock.entities.clear();
        let mut host = Host::new(&mut mock);
        assert_eq!(host.shop_open(VKEY), Some("invalid vehicle"));

        let mut mock = Mock::fixture();
        let mut host = Host::new(&mut mock);
        assert_eq!(host.shop_open(VKEY), None);
        let mut snap = Snapshot::default();
        assert_eq!(host.shop_identity(VKEY, &mut snap), None);
        host.backend.put_u32(COMP.wrapping_add(K_KIT_AT), KIT + 1);
        assert_eq!(
            host.shop_identity(VKEY, &mut snap),
            None
        );
        assert_eq!(snap.kit, KIT + 1);

        let mut mock = Mock::fixture();
        mock.missing_natives.insert(K_FIT_MOD_ITEM);
        mock.missing_natives.insert(K_REMOVE_MOD_ITEM);
        let mut host = Host::new(&mut mock);
        assert_eq!(
            host.shop_replace(VKEY, OLD, ITEM),
            Some("tuning native unavailable")
        );

        let mut mock = Mock::fixture();
        mock.fit_fault = true;
        let mut host = Host::new(&mut mock);
        assert_eq!(host.shop_replace(VKEY, OLD, ITEM), Some("tuning engine fault"));
        assert!(host.faulted());
    }

    #[test]
    fn shop_apply_checks_writability_and_forwards_copy_net() {
        let mut mock = Mock::fixture();
        mock.shared_reply = Some(9);
        mock.my = 1;
        mock.owner_reply = Some(2);
        let mut host = Host::new(&mut mock);
        let mut snap = Snapshot::default();
        assert_eq!(host.shop_identity(VKEY, &mut snap), None);
        assert_eq!(host.shop_installed(VKEY, &mut snap.installed), None);
        let remove = vec![H2];
        let add = vec![ITEM];
        assert_eq!(
            host.shop_apply(VKEY, None, &snap, &remove, &add),
            Some("not controlled")
        );
        assert_eq!(
            host.shop_apply(VKEY, Some(9), &snap, &remove, &add),
            Some("not controlled")
        );

        let mut mock = Mock::fixture();
        mock.remote_reply = Some((wire::ENTITY_VEHICLE, false, true, VKEY));
        let mut host = Host::new(&mut mock);
        let mut snap = Snapshot::default();
        assert_eq!(host.shop_identity(VKEY, &mut snap), None);
        assert_eq!(host.shop_installed(VKEY, &mut snap.installed), None);
        assert!(host.shop_writable(VKEY, Some(9)));
    }

    #[test]
    fn tuningsync_state_flows_through_host() {
        let _serial = lock_tests();
        reset_for_tests();
        let mut mock = Mock::fixture();
        mock.my = 1;
        mock.owner_reply = Some(1);
        mock.shared_reply = Some(9);
        mock.sent = 0x1234;
        let mut host = Host::new(&mut mock);
        let mut state = tuningsync::State::default();
        state.hello(&mut host);
        assert!(state.requested);
        assert_eq!(host.backend.sent_vehicle_net(), 0x1234);
        let mut out = crate::session::app().script_out.lock().unwrap();
        out.clear();
        drop(out);
        state.receive(tuningsync::KIND_HELLO_TUNING, &[], &mut host);
        assert!(state.active);
        assert_eq!(
            host.backend.logs,
            vec!["tuning: negotiated vehicle equipment".to_string()]
        );
        state.introduce(9, true);
        state.appearance(9, MODEL);
        assert_eq!(state.cars[&9].replica.model, MODEL);
        let (net, shared) = host.shared_vehicle_net(VKEY);
        assert_eq!((net, shared), (9, true));
        reset_for_tests();
    }

    #[test]
    fn global_blocked_and_equipped_start_inactive() {
        let _serial = lock_tests();
        reset_for_tests();
        assert!(!blocked(9, 100));
        assert!(!equipped(9));
        reset_for_tests();
    }
}
