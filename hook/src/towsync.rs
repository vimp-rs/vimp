use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use vimp_client::scripts::env::Entity as EnvEntity;
use vimp_client::tow;
use vimp_client::towsync as ts;
use vimp_client::wire::{Item, ITEM_NODE};

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const GET_VEHICLE_TRAILER_VEHICLE: u64 = 0x613C_F8BE_3079_85DC;
const ATTACH_VEHICLE_TO_TRAILER: u64 = 0x7423_906E_9A96_3923;
const DETACH_VEHICLE_FROM_TRAILER: u64 = 0xC2AA_01AE_8644_5C34;
const SET_ENTITY_NO_COLLISION_ENTITY: u64 = 0x7DDC_3C72_1FC8_40F9;
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1_A791_23E6_3D77;

fn cells_valid(a: u64, b: u64) -> bool {
    a != 0 || b != 0
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn my_vehicles(&mut self) -> Vec<ts::MyVehicle>;
    fn remotes(&mut self) -> Vec<(u16, ts::Remote)>;
    fn srv_pushes(&mut self) -> bool;
    fn share_vehicle(&mut self, vehicle: ts::Vehicle, now: u64, connected: bool) -> u16;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn push_item(&mut self, item: Item);
    fn log(&mut self, line: &str);

    fn player_ped_id(&mut self) -> ts::Ped {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_in_any_vehicle(&mut self, ped: ts::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
            .is_some_and(|r| r[0] != 0)
    }

    fn vehicle_ped_is_using(&mut self, ped: ts::Ped) -> ts::Vehicle {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return 0;
        }
        match self.call_native(GET_VEHICLE_PED_IS_USING, &[a, b, 0]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_in_seat(&mut self, vehicle: ts::Vehicle, seat: i32) -> ts::Ped {
        let (a, b) = self.entity_of(vehicle);
        if !cells_valid(a, b) {
            return 0;
        }
        match self.call_native(
            GET_PED_IN_VEHICLE_SEAT,
            &[a, b, seat as u32 as u64],
        ) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_exists(&mut self, entity: ts::Vehicle) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn trailer_of(&mut self, truck: ts::Vehicle) -> Result<ts::Vehicle, ()> {
        let (a, b) = self.entity_of(truck);
        let mut out = [0u64; 2];
        let ptr = out.as_mut_ptr() as usize as u64;
        match self.call_native(GET_VEHICLE_TRAILER_VEHICLE, &[a, b, ptr]) {
            Some(ret) => {
                if ret[0] != 0 {
                    Ok(self.key_of(out[0], out[1]))
                } else {
                    Ok(0)
                }
            }
            None => Err(()),
        }
    }

    fn hook(&mut self, truck: ts::Vehicle, trailer: ts::Vehicle, on: bool) -> bool {
        let (ta, tb) = self.entity_of(truck);
        if on {
            let (ra, rb) = self.entity_of(trailer);
            self.call_native(
                ATTACH_VEHICLE_TO_TRAILER,
                &[
                    ta,
                    tb,
                    ra,
                    rb,
                    u64::from(tow::K_HOOK_M.to_bits()),
                ],
            )
            .is_some()
        } else {
            self.call_native(DETACH_VEHICLE_FROM_TRAILER, &[ta, tb])
                .is_some()
        }
    }

    fn no_hit(&mut self, a: ts::Vehicle, b: ts::Vehicle) {
        let (aa, ab) = self.entity_of(a);
        let (ba, bb) = self.entity_of(b);
        let _ = self.call_native(
            SET_ENTITY_NO_COLLISION_ENTITY,
            &[aa, ab, ba, bb, 1],
        );
    }
}

pub struct ProdBackend;

impl ProdBackend {
    fn native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        let mut inv = crate::session::app().invoker.lock().ok()?;
        if !inv.native_exists(id) {
            return None;
        }
        let ret = inv.invoke(id, args);
        if inv.last_fault() != 0 {
            return None;
        }
        let mut out = [0u64; 4];
        out.copy_from_slice(&ret[..4]);
        Some(out)
    }
}

impl Backend for ProdBackend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
        self.native(id, args)
    }

    fn entity_of(&mut self, key: u64) -> (u64, u64) {
        let e = crate::script_worker::entity_of(key);
        (e.a, e.b)
    }

    fn key_of(&mut self, a: u64, b: u64) -> u64 {
        crate::script_worker::key_of(EnvEntity { a, b })
    }

    fn my_id(&mut self) -> i32 {
        crate::session::app().my_id.load(Ordering::Relaxed)
    }

    fn my_vehicles(&mut self) -> Vec<ts::MyVehicle> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .world
            .my_vehicles
            .values()
            .map(|mv| ts::MyVehicle {
                net: mv.net,
                vehicle: mv.entity,
            })
            .collect()
    }

    fn remotes(&mut self) -> Vec<(u16, ts::Remote)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .world
            .remotes
            .iter()
            .map(|(&net, rm)| {
                (
                    net,
                    ts::Remote {
                        kind: rm.kind,
                        spawned: rm.spawned,
                        left: rm.left,
                        ped: rm.ped,
                    },
                )
            })
            .collect()
    }

    fn srv_pushes(&mut self) -> bool {
        crate::push_stage::srv_pushes()
    }

    fn share_vehicle(&mut self, vehicle: ts::Vehicle, _now: u64, connected: bool) -> u16 {
        let slot = NEXT_LOCAL
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.wrapping_add(1) % 250)
            })
            .unwrap_or(0);
        let local = (slot + 1) as u16;
        let (a, b) = self.entity_of(vehicle);
        if cells_valid(a, b) {
            let _ = self.call_native(SET_ENTITY_AS_MISSION_ENTITY, &[a, b, 1, 1]);
        }
        let state = unsafe { &mut *crate::script_worker::worker().get() };
        state.my_vehicles.insert(vehicle);
        state
            .world
            .my_vehicles
            .insert(local, vimp_client::script_world::NetEntity {
                entity: vehicle,
                net: 0,
            });
        if connected {
            crate::session::push_claim(local, vimp_client::wire::ENTITY_VEHICLE);
        }
        local
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn push_item(&mut self, item: Item) {
        if item.kind == ITEM_NODE {
            crate::session::push_node_version(item.net, item.node, item.version, &item.data);
        }
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

static NEXT_LOCAL: AtomicU32 = AtomicU32::new(0);

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    pub fn player_ped_id(&mut self) -> ts::Ped {
        self.backend.player_ped_id()
    }
}

impl<B: Backend> ts::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn my_vehicles(&mut self) -> Vec<ts::MyVehicle> {
        self.backend.my_vehicles()
    }

    fn remotes(&mut self) -> Vec<(u16, ts::Remote)> {
        self.backend.remotes()
    }

    fn srv_pushes(&mut self) -> bool {
        self.backend.srv_pushes()
    }

    fn ped_in_any_vehicle(&mut self, ped: ts::Ped) -> bool {
        self.backend.ped_in_any_vehicle(ped)
    }

    fn vehicle_ped_is_using(&mut self, ped: ts::Ped) -> ts::Vehicle {
        self.backend.vehicle_ped_is_using(ped)
    }

    fn ped_in_seat(&mut self, vehicle: ts::Vehicle, seat: i32) -> ts::Ped {
        self.backend.ped_in_seat(vehicle, seat)
    }

    fn entity_exists(&mut self, entity: ts::Vehicle) -> bool {
        self.backend.entity_exists(entity)
    }

    fn trailer_of(&mut self, truck: ts::Vehicle) -> Result<ts::Vehicle, ()> {
        self.backend.trailer_of(truck)
    }

    fn hook(&mut self, truck: ts::Vehicle, trailer: ts::Vehicle, on: bool) -> bool {
        self.backend.hook(truck, trailer, on)
    }

    fn share_vehicle(&mut self, vehicle: ts::Vehicle, now: u64, connected: bool) -> u16 {
        self.backend.share_vehicle(vehicle, now, connected)
    }

    fn no_hit(&mut self, a: ts::Vehicle, b: ts::Vehicle) {
        self.backend.no_hit(a, b);
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        self.backend.send_blob(kind, body);
    }

    fn push_item(&mut self, item: Item) {
        self.backend.push_item(item);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<ts::TowSync>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut ts::TowSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(ts::TowSync::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn hello() {
    with_state(|state, _| state.hello());
}

pub fn on_node(truck: u16, node: u8, version: u16, d: &[u8]) -> bool {
    with_state(|state, host| state.on_node(host, truck, node, version, d))
}

pub fn step(now: u64) {
    with_state(|state, host| {
        let me = host.player_ped_id();
        state.step(host, me, now);
    });
}

pub fn reset() {
    with_state(|state, _| state.hello());
}

pub fn broken() -> bool {
    with_state(|state, _| state.broken)
}

pub fn lines() -> i32 {
    with_state(|state, _| state.lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::wire::ENTITY_VEHICLE;

    struct Mock {
        id: i32,
        ped: (u64, u64),
        entities: BTreeMap<u64, (u64, u64)>,
        in_any: BTreeMap<u64, bool>,
        using: BTreeMap<u64, u64>,
        seats: BTreeMap<(u64, i32), u64>,
        exists: BTreeMap<u64, bool>,
        trailers: BTreeMap<u64, Result<u64, ()>>,
        hook_ok: bool,
        my: Vec<ts::MyVehicle>,
        remotes: BTreeMap<u16, ts::Remote>,
        pushes: bool,
        shares: Vec<(u64, u64, bool)>,
        next_local: u16,
        blobs: Vec<(u8, Vec<u8>)>,
        items: Vec<Item>,
        logs: Vec<String>,
        calls: Vec<(u64, Vec<u64>)>,
        faults: BTreeSet<u64>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                ped: (0, 0),
                entities: BTreeMap::new(),
                in_any: BTreeMap::new(),
                using: BTreeMap::new(),
                seats: BTreeMap::new(),
                exists: BTreeMap::new(),
                trailers: BTreeMap::new(),
                hook_ok: true,
                my: Vec::new(),
                remotes: BTreeMap::new(),
                pushes: false,
                shares: Vec::new(),
                next_local: 300,
                blobs: Vec::new(),
                items: Vec::new(),
                logs: Vec::new(),
                calls: Vec::new(),
                faults: BTreeSet::new(),
            }
        }

        fn add_entity(&mut self, key: u64, a: u64, b: u64) {
            self.entities.insert(key, (a, b));
            if key == 50 {
                self.ped = (a, b);
            }
        }

        fn entity_key(&self, a: u64, b: u64) -> u64 {
            self.entities
                .iter()
                .find(|(_, cells)| **cells == (a, b))
                .map(|(&key, _)| key)
                .unwrap_or(0)
        }

        fn cells(&self, key: u64) -> (u64, u64) {
            self.entities.get(&key).copied().unwrap_or((0, 0))
        }

        fn drive(&mut self, me: u64, truck: u64, net: u16) {
            self.my.push(ts::MyVehicle {
                net,
                vehicle: truck,
            });
            self.in_any.insert(me, true);
            self.using.insert(me, truck);
            self.seats.insert((truck, -1), me);
            self.exists.insert(truck, true);
        }

        fn remote(&mut self, net: u16, kind: u8, spawned: bool, left: bool, ped: u64) {
            self.remotes.insert(
                net,
                ts::Remote {
                    kind,
                    spawned,
                    left,
                    ped,
                },
            );
        }

        fn last_args(&self, id: u64) -> Vec<u64> {
            self.calls
                .iter()
                .rev()
                .find(|(call, _)| *call == id)
                .map(|(_, args)| args.clone())
                .unwrap_or_default()
        }

        fn count_calls(&self, id: u64) -> usize {
            self.calls.iter().filter(|(call, _)| *call == id).count()
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            if self.faults.contains(&id) {
                return None;
            }
            match id {
                PLAYER_PED_ID => Some([self.ped.0, self.ped.1, 0, 0]),
                IS_PED_IN_ANY_VEHICLE => {
                    let key = self.entity_key(args[0], args[1]);
                    let on = self.in_any.get(&key).copied().unwrap_or(false);
                    Some([u64::from(on), 0, 0, 0])
                }
                GET_VEHICLE_PED_IS_USING => {
                    let key = self.entity_key(args[0], args[1]);
                    let veh = self.using.get(&key).copied().unwrap_or(0);
                    let (a, b) = self.cells(veh);
                    Some([a, b, 0, 0])
                }
                GET_PED_IN_VEHICLE_SEAT => {
                    let key = self.entity_key(args[0], args[1]);
                    let seat = args[2] as u32 as i32;
                    let ped = self.seats.get(&(key, seat)).copied().unwrap_or(0);
                    let (a, b) = self.cells(ped);
                    Some([a, b, 0, 0])
                }
                DOES_ENTITY_EXIST => {
                    let key = self.entity_key(args[0], args[1]);
                    let exists = self.exists.get(&key).copied().unwrap_or(false);
                    Some([u64::from(exists), 0, 0, 0])
                }
                GET_VEHICLE_TRAILER_VEHICLE => {
                    let key = self.entity_key(args[0], args[1]);
                    match self.trailers.get(&key).copied().unwrap_or(Ok(0)) {
                        Err(()) => None,
                        Ok(0) => Some([0, 0, 0, 0]),
                        Ok(trailer) => {
                            let (a, b) = self.cells(trailer);
                            if args[2] != 0 {
                                unsafe {
                                    let out = args[2] as usize as *mut u64;
                                    out.write(a);
                                    out.add(1).write(b);
                                }
                            }
                            Some([1, 0, 0, 0])
                        }
                    }
                }
                ATTACH_VEHICLE_TO_TRAILER | DETACH_VEHICLE_FROM_TRAILER => {
                    if self.hook_ok {
                        Some([0; 4])
                    } else {
                        None
                    }
                }
                SET_ENTITY_NO_COLLISION_ENTITY | SET_ENTITY_AS_MISSION_ENTITY => Some([0; 4]),
                _ => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.cells(key)
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
            if a == 0 && b == 0 {
                return 0;
            }
            self.entity_key(a, b)
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn my_vehicles(&mut self) -> Vec<ts::MyVehicle> {
            self.my.clone()
        }

        fn remotes(&mut self) -> Vec<(u16, ts::Remote)> {
            self.remotes.iter().map(|(&net, &rm)| (net, rm)).collect()
        }

        fn srv_pushes(&mut self) -> bool {
            self.pushes
        }

        fn share_vehicle(&mut self, vehicle: ts::Vehicle, now: u64, connected: bool) -> u16 {
            self.shares.push((vehicle, now, connected));
            let local = self.next_local;
            self.next_local = self.next_local % 250 + 1;
            self.my.push(ts::MyVehicle {
                net: 0,
                vehicle,
            });
            local
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn add(mock: &mut Mock, key: u64, base: u64) {
        mock.add_entity(key, base + key, base + key);
    }

    #[test]
    fn default_backend_maps_native_args_and_faults() {
        let mut b = Mock::new();
        for key in [10u64, 20, 30, 50] {
            add(&mut b, key, 0x100);
        }
        b.in_any.insert(50, true);
        b.using.insert(50, 20);
        b.seats.insert((20, -1), 50);
        b.exists.insert(20, true);
        b.trailers.insert(20, Ok(30));

        assert_eq!(b.player_ped_id(), 50);
        assert_eq!(b.last_args(PLAYER_PED_ID), Vec::<u64>::new());
        b.faults.insert(PLAYER_PED_ID);
        assert_eq!(b.player_ped_id(), 0);
        b.faults.remove(&PLAYER_PED_ID);

        assert!(b.ped_in_any_vehicle(50));
        assert_eq!(b.last_args(IS_PED_IN_ANY_VEHICLE), vec![0x132, 0x132, 0, 0, 0]);
        b.in_any.insert(50, false);
        assert!(!b.ped_in_any_vehicle(50));
        assert!(!b.ped_in_any_vehicle(999));
        assert!(!b.ped_in_any_vehicle(0));
        b.in_any.insert(50, true);
        b.faults.insert(IS_PED_IN_ANY_VEHICLE);
        assert!(!b.ped_in_any_vehicle(50));
        b.faults.remove(&IS_PED_IN_ANY_VEHICLE);

        assert_eq!(b.vehicle_ped_is_using(50), 20);
        assert_eq!(b.last_args(GET_VEHICLE_PED_IS_USING), vec![0x132, 0x132, 0]);
        assert_eq!(b.vehicle_ped_is_using(0), 0);
        b.faults.insert(GET_VEHICLE_PED_IS_USING);
        assert_eq!(b.vehicle_ped_is_using(50), 0);
        b.faults.remove(&GET_VEHICLE_PED_IS_USING);

        assert_eq!(b.ped_in_seat(20, -1), 50);
        assert_eq!(
            b.last_args(GET_PED_IN_VEHICLE_SEAT),
            vec![0x114, 0x114, u64::from(-1i32 as u32)]
        );
        assert_eq!(b.ped_in_seat(0, 0), 0);
        b.faults.insert(GET_PED_IN_VEHICLE_SEAT);
        assert_eq!(b.ped_in_seat(20, -1), 0);
        b.faults.remove(&GET_PED_IN_VEHICLE_SEAT);

        assert!(b.entity_exists(20));
        assert_eq!(b.last_args(DOES_ENTITY_EXIST), vec![0x114, 0x114]);
        assert!(!b.entity_exists(0));
        b.faults.insert(DOES_ENTITY_EXIST);
        assert!(!b.entity_exists(20));
        b.faults.remove(&DOES_ENTITY_EXIST);

        assert_eq!(b.trailer_of(20), Ok(30));
        let args = b.last_args(GET_VEHICLE_TRAILER_VEHICLE);
        assert_eq!(&args[..2], &[0x114, 0x114]);
        assert_ne!(args[2], 0);
        b.trailers.insert(20, Ok(0));
        assert_eq!(b.trailer_of(20), Ok(0));
        b.trailers.insert(20, Err(()));
        assert_eq!(b.trailer_of(20), Err(()));
        b.faults.insert(GET_VEHICLE_TRAILER_VEHICLE);
        assert_eq!(b.trailer_of(20), Err(()));
        b.faults.remove(&GET_VEHICLE_TRAILER_VEHICLE);
        b.trailers.insert(20, Ok(30));

        assert!(b.hook(20, 30, true));
        assert_eq!(
            b.last_args(ATTACH_VEHICLE_TO_TRAILER),
            vec![
                0x114,
                0x114,
                0x11E,
                0x11E,
                u64::from(tow::K_HOOK_M.to_bits())
            ]
        );
        assert!(b.hook(20, 30, false));
        assert_eq!(b.last_args(DETACH_VEHICLE_FROM_TRAILER), vec![0x114, 0x114]);
        b.faults.insert(ATTACH_VEHICLE_TO_TRAILER);
        assert!(!b.hook(20, 30, true));
        b.faults.remove(&ATTACH_VEHICLE_TO_TRAILER);
        b.faults.insert(DETACH_VEHICLE_FROM_TRAILER);
        assert!(!b.hook(20, 30, false));
        b.faults.remove(&DETACH_VEHICLE_FROM_TRAILER);

        b.no_hit(20, 30);
        assert_eq!(
            b.last_args(SET_ENTITY_NO_COLLISION_ENTITY),
            vec![0x114, 0x114, 0x11E, 0x11E, 1]
        );
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        for key in [10u64, 20, 30, 50] {
            add(&mut b, key, 0x100);
        }
        b.ped = b.cells(50);
        b.id = 9;
        b.in_any.insert(50, true);
        b.using.insert(50, 20);
        b.seats.insert((20, -1), 50);
        b.exists.insert(20, true);
        b.trailers.insert(20, Ok(30));
        b.my.push(ts::MyVehicle {
            net: 5,
            vehicle: 20,
        });
        b.remote(6, ENTITY_VEHICLE, true, false, 20);
        b.pushes = true;
        {
            let mut h = Host::new(&mut b);
            assert_eq!(ts::Host::my_id(&mut h), 9);
            assert_eq!(
                ts::Host::my_vehicles(&mut h),
                vec![ts::MyVehicle {
                    net: 5,
                    vehicle: 20
                }]
            );
            assert_eq!(
                ts::Host::remotes(&mut h),
                vec![(
                    6,
                    ts::Remote {
                        kind: ENTITY_VEHICLE,
                        spawned: true,
                        left: false,
                        ped: 20
                    }
                )]
            );
            assert!(ts::Host::srv_pushes(&mut h));
            assert!(ts::Host::ped_in_any_vehicle(&mut h, 50));
            assert_eq!(ts::Host::vehicle_ped_is_using(&mut h, 50), 20);
            assert_eq!(ts::Host::ped_in_seat(&mut h, 20, -1), 50);
            assert!(ts::Host::entity_exists(&mut h, 20));
            assert_eq!(ts::Host::trailer_of(&mut h, 20), Ok(30));
            assert!(ts::Host::hook(&mut h, 20, 30, true));
            assert_eq!(ts::Host::share_vehicle(&mut h, 20, 123, true), 300);
            ts::Host::no_hit(&mut h, 20, 30);
            ts::Host::send_blob(&mut h, 60, &[7, 0]);
            ts::Host::push_item(
                &mut h,
                Item {
                    kind: ITEM_NODE,
                    ..Item::default()
                },
            );
            ts::Host::log(&mut h, "line".to_string());
        }
        assert_eq!(b.shares, vec![(20, 123, true)]);
        assert_eq!(b.blobs, vec![(60, vec![7, 0])]);
        assert_eq!(b.items.len(), 1);
        assert_eq!(b.items[0].kind, ITEM_NODE);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.count_calls(SET_ENTITY_NO_COLLISION_ENTITY), 1);
    }

    #[test]
    fn state_shares_says_nodes_and_asks_with_push_gate() {
        let mut b = Mock::new();
        for key in [50u64, 100, 101] {
            add(&mut b, key, 0x100);
        }
        b.ped = b.cells(50);
        b.drive(50, 100, 10);
        b.trailers.insert(100, Ok(101));
        b.exists.insert(101, true);
        b.pushes = true;
        let mut sync = ts::TowSync::new();
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 50, 1000);
            assert_eq!(sync.next_at, 1200);
            assert_eq!(h.backend.shares, vec![(101, 1000, true)]);
            assert_eq!(h.backend.logs, vec!["tow: the trailer on our truck 10 is our vehicle 300".to_string()]);
            assert!(h.backend.items.is_empty());
            assert_eq!(sync.driver.truck, 10);
            assert_eq!(sync.driver.since, 1000);

            h.backend.my[1].net = 20;
            sync.step(&mut h, 50, 1200);
            assert_eq!(sync.next_at, 1400);
            assert_eq!(h.backend.items.len(), 1);
            assert_eq!(h.backend.items[0].kind, ITEM_NODE);
            assert_eq!(h.backend.items[0].net, 10);
            assert_eq!(h.backend.items[0].node, tow::NODE_TOW);
            assert_eq!(h.backend.items[0].version, 1);
            assert_eq!(h.backend.items[0].data, vec![20, 0]);
            assert_eq!(h.backend.logs[1], "tow: our truck 10 tows trailer 20; sent");
            assert_eq!(sync.lines, 1);
            assert_eq!(
                sync.says[&10],
                ts::Says {
                    trailer: 20,
                    version: 1
                }
            );
        }

        let mut b2 = Mock::new();
        for key in [50u64, 100, 201] {
            add(&mut b2, key, 0x200);
        }
        b2.drive(50, 100, 10);
        b2.trailers.insert(100, Ok(201));
        b2.exists.insert(201, true);
        b2.remote(7, ENTITY_VEHICLE, true, false, 201);
        let mut sync2 = ts::TowSync::new();
        {
            let mut h = Host::new(&mut b2);
            sync2.step(&mut h, 50, 1000);
            assert!(h.backend.blobs.is_empty());
            assert_eq!(
                h.backend.logs,
                vec!["tow: trailer 7 goes with our truck 10: asked for".to_string()]
            );
            assert_eq!(sync2.lines, 1);
            h.backend.pushes = true;
            sync2.step(&mut h, 50, 2000);
            assert_eq!(h.backend.blobs, vec![(ts::KIND_PUSH, vec![7, 0])]);
            assert_eq!(sync2.lines, 2);
        }
    }

    #[test]
    fn state_on_node_nohit_detach_faults_and_hello() {
        let mut b = Mock::new();
        for key in [1u64, 20, 30, 200, 300, 400, 600] {
            add(&mut b, key, 0x300);
        }
        b.remote(20, ENTITY_VEHICLE, true, false, 200);
        b.remote(30, ENTITY_VEHICLE, true, false, 300);
        b.remote(40, ENTITY_VEHICLE, true, true, 400);
        b.remote(60, ENTITY_VEHICLE, true, false, 600);
        b.exists.insert(200, true);
        b.exists.insert(300, true);
        b.exists.insert(600, true);
        b.trailers.insert(200, Ok(400));
        b.my.push(ts::MyVehicle {
            net: 70,
            vehicle: 200,
        });
        let mut sync = ts::TowSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(!sync.on_node(&mut h, 10, 31, 1, &tow::write(7)));
            assert!(sync.says.is_empty());
            assert!(sync.on_node(&mut h, 10, tow::NODE_TOW, 1, &[7]));
            assert!(sync.says.is_empty());
            assert!(sync.on_node(&mut h, 10, tow::NODE_TOW, 1, &tow::write(10)));
            assert!(sync.says.is_empty());
            assert!(sync.on_node(&mut h, 10, tow::NODE_TOW, 3, &tow::write(7)));
            assert_eq!(
                sync.says[&10],
                ts::Says {
                    trailer: 7,
                    version: 3
                }
            );
            assert_eq!(h.backend.logs, vec!["tow: truck 10 tows trailer 7".to_string()]);
            assert!(sync.on_node(&mut h, 10, tow::NODE_TOW, 4, &tow::write(7)));
            assert_eq!(sync.says[&10].version, 4);
            assert_eq!(sync.lines, 1);
            assert_eq!(h.backend.logs.len(), 1);
            assert!(sync.on_node(&mut h, 10, tow::NODE_TOW, 5, &tow::write(0)));
            assert_eq!(h.backend.logs[1], "tow: truck 10 tows nothing now (0)");
            assert!(sync.on_node(&mut h, 20, tow::NODE_TOW, 1, &tow::write(30)));
            assert!(sync.on_node(&mut h, 40, tow::NODE_TOW, 1, &tow::write(50)));
            assert!(sync.on_node(&mut h, 60, tow::NODE_TOW, 1, &tow::write(0)));
            assert!(sync.on_node(&mut h, 70, tow::NODE_TOW, 1, &tow::write(80)));
            assert!(sync.on_node(&mut h, 110, tow::NODE_TOW, 1, &tow::write(120)));
            assert_eq!(sync.says[&20], ts::Says { trailer: 30, version: 1 });

            sync.step(&mut h, 1, 1000);
            assert_eq!(sync.next_at, 1200);
            assert_eq!(h.backend.count_calls(SET_ENTITY_NO_COLLISION_ENTITY), 1);
            assert_eq!(h.backend.count_calls(GET_VEHICLE_TRAILER_VEHICLE), 1);
            assert!(h.backend.count_calls(DETACH_VEHICLE_FROM_TRAILER) == 1);
            let keys: Vec<u16> = sync.says.keys().copied().collect();
            assert_eq!(keys, vec![20, 60, 70]);
            assert!(!sync.broken);

            h.backend.hook_ok = false;
            sync.step(&mut h, 1, 1200);
            assert!(sync.broken);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("tow: DETACH_VEHICLE_FROM_TRAILER faulted (guarded): trailers are not shared")
            );
        }

        let mut b2 = Mock::new();
        for key in [1u64, 20, 30, 200, 300] {
            add(&mut b2, key, 0x400);
        }
        b2.remote(20, ENTITY_VEHICLE, true, false, 200);
        b2.remote(30, ENTITY_VEHICLE, true, false, 300);
        b2.exists.insert(200, true);
        b2.exists.insert(300, true);
        b2.trailers.insert(200, Err(()));
        let mut sync2 = ts::TowSync::new();
        sync2.says.insert(
            20,
            ts::Says {
                trailer: 30,
                version: 1,
            },
        );
        sync2.says.insert(
            900,
            ts::Says {
                trailer: 901,
                version: 1,
            },
        );
        sync2.next_at = 1234;
        sync2.lines = 9;
        {
            let mut h = Host::new(&mut b2);
            sync2.step(&mut h, 30, 5000);
            assert_eq!(sync2.next_at, 5200);
            assert!(sync2.broken);
            assert_eq!(
                h.backend.logs.last().map(String::as_str),
                Some("tow: GET_VEHICLE_TRAILER_VEHICLE faulted (guarded): trailers are not shared")
            );
            assert_eq!(sync2.lines, 9);
            assert_eq!(
                sync2.says[&20],
                ts::Says {
                    trailer: 30,
                    version: 1
                }
            );
            sync2.next_at = 1234;
            sync2.hello();
            assert!(sync2.says.is_empty());
            assert_eq!(sync2.driver, tow::Driver::default());
            assert_eq!(sync2.next_at, 1234);
            assert!(sync2.broken);
            assert_eq!(sync2.lines, 9);
        }
    }

    #[test]
    fn step_erases_gone_and_left_and_caps_lines() {
        let mut b = Mock::new();
        for key in [1u64, 30, 200, 300] {
            add(&mut b, key, 0x500);
        }
        b.remote(20, ENTITY_VEHICLE, true, false, 200);
        b.remote(30, ENTITY_VEHICLE, true, false, 300);
        b.exists.insert(200, true);
        b.exists.insert(300, true);
        b.remote(40, ENTITY_VEHICLE, true, true, 400);
        let mut sync = ts::TowSync::new();
        sync.says.insert(
            20,
            ts::Says {
                trailer: 30,
                version: 1,
            },
        );
        sync.says.insert(
            40,
            ts::Says {
                trailer: 30,
                version: 1,
            },
        );
        sync.says.insert(
            80,
            ts::Says {
                trailer: 0,
                version: 1,
            },
        );
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 1, 1000);
            assert_eq!(sync.next_at, 1200);
            let keys: Vec<u16> = sync.says.keys().copied().collect();
            assert_eq!(keys, vec![20]);
            assert_eq!(h.backend.count_calls(SET_ENTITY_NO_COLLISION_ENTITY), 1);
        }

        let mut b2 = Mock::new();
        let mut sync2 = ts::TowSync::new();
        {
            let mut h = Host::new(&mut b2);
            for i in 1..=45u16 {
                let trailer = if i % 2 == 1 { 100 + i } else { 0 };
                assert!(sync2.on_node(&mut h, 1, tow::NODE_TOW, i, &tow::write(trailer)));
            }
            assert_eq!(sync2.lines, 45);
            assert_eq!(h.backend.logs.len(), 40);
            assert_eq!(h.backend.logs[0], "tow: truck 1 tows trailer 101");
            assert_eq!(h.backend.logs[1], "tow: truck 1 tows nothing now (0)");
            assert_eq!(
                sync2.says[&1],
                ts::Says {
                    trailer: 145,
                    version: 45
                }
            );
        }
    }

    #[test]
    fn global_reset_clears_says_and_driver_and_keeps_latch() {
        let _guard = lock_tests();
        reset_for_tests();
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = ts::TowSync::new();
            state.says.insert(
                10,
                ts::Says {
                    trailer: 20,
                    version: 3,
                },
            );
            state.driver.truck = 10;
            state.driver.since = 55;
            state.next_at = 77;
            state.broken = true;
            state.lines = 5;
            *guard = Some(state);
        }
        assert!(broken());
        assert_eq!(lines(), 5);
        reset();
        assert!(broken());
        assert_eq!(lines(), 5);
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert!(state.says.is_empty());
            assert_eq!(state.driver, tow::Driver::default());
            assert_eq!(state.next_at, 77);
            assert!(state.broken);
            assert_eq!(state.lines, 5);
        }
        reset_for_tests();
    }
}
