use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::push_stage as ps;
use vimp_client::pushask;
use vimp_client::scripts::env::Entity as EnvEntity;
use vimp_client::vehicle_blob::{self, VehicleBlobState};
use vimp_client::vehicle_owner::{self, VehInfo};

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const IS_ENTITY_TOUCHING_ENTITY: u64 = 0xB3C3_7BDC_65DC_FB59;
const CLEAR_AREA: u64 = 0x1588_2A4E_C477_D569;
const GET_ENTITY_SPEED_VECTOR: u64 = 0x95BE_623A_0D24_F67E;

fn pack_pos(pos: [f32; 3], w: f32) -> [u64; 2] {
    [
        u64::from(pos[0].to_bits()) | (u64::from(pos[1].to_bits()) << 32),
        u64::from(pos[2].to_bits()) | (u64::from(w.to_bits()) << 32),
    ]
}

fn unpack_vec(ret: &[u64; 4]) -> [f32; 3] {
    [
        f32::from_bits(ret[0] as u32),
        f32::from_bits((ret[0] >> 32) as u32),
        f32::from_bits(ret[1] as u32),
    ]
}

fn cells_valid(a: u64, b: u64) -> bool {
    a != 0 || b != 0
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn remote(&mut self, net: u16) -> Option<ps::PushRemote>;
    fn remotes(&mut self) -> Vec<(u16, ps::PushRemote)>;
    fn my_vehicles(&mut self) -> Vec<ps::MyVehicle>;
    fn now_ms(&mut self) -> u64;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: &str);

    fn player_ped_id(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
            .is_some_and(|r| r[0] != 0)
    }

    fn vehicle_ped_is_using(&mut self, ped: u64) -> u64 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return 0;
        }
        match self.call_native(GET_VEHICLE_PED_IS_USING, &[a, b, 0]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
        let (a, b) = self.entity_of(vehicle);
        if !cells_valid(a, b) {
            return 0;
        }
        match self.call_native(GET_PED_IN_VEHICLE_SEAT, &[a, b, seat as u32 as u64]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return [0.0; 3];
        }
        match self.call_native(GET_ENTITY_COORDS, &[a, b, 0]) {
            Some(ret) => unpack_vec(&ret),
            None => [0.0; 3],
        }
    }

    fn does_entity_exist(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn speed_vec_raw(&mut self, vehicle: u64) -> Option<[f32; 3]> {
        let (a, b) = self.entity_of(vehicle);
        if !cells_valid(a, b) {
            return None;
        }
        let ret = self.call_native(GET_ENTITY_SPEED_VECTOR, &[a, b, 0])?;
        Some(unpack_vec(&ret))
    }

    fn is_entity_touching(&mut self, a: u64, b: u64) -> bool {
        let (aa, ab) = self.entity_of(a);
        let (ba, bb) = self.entity_of(b);
        if !cells_valid(aa, ab) || !cells_valid(ba, bb) {
            return false;
        }
        self.call_native(IS_ENTITY_TOUCHING_ENTITY, &[aa, ab, ba, bb])
            .is_some_and(|r| r[0] != 0)
    }

    fn clear_area(&mut self, at: [f32; 3], radius: f32) -> bool {
        let p = pack_pos(at, 0.0);
        self.call_native(
            CLEAR_AREA,
            &[p[0], p[1], u64::from(radius.to_bits()), 0],
        )
        .is_some()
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

    fn remote(&mut self, net: u16) -> Option<ps::PushRemote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        let rm = state.remotes.get(&net)?;
        Some(ps::PushRemote {
            kind: rm.spawn.kind,
            spawned: rm.spawn.spawned,
            ped: rm.spawn.ped,
            veh_net: state.remote_veh_net.get(&net).copied().unwrap_or(0),
            first_seen: rm.spawn.first_seen,
        })
    }

    fn remotes(&mut self) -> Vec<(u16, ps::PushRemote)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .remotes
            .iter()
            .map(|(&net, rm)| {
                (
                    net,
                    ps::PushRemote {
                        kind: rm.spawn.kind,
                        spawned: rm.spawn.spawned,
                        ped: rm.spawn.ped,
                        veh_net: state.remote_veh_net.get(&net).copied().unwrap_or(0),
                        first_seen: rm.spawn.first_seen,
                    },
                )
            })
            .collect()
    }

    fn my_vehicles(&mut self) -> Vec<ps::MyVehicle> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .world
            .my_vehicles
            .values()
            .map(|mv| ps::MyVehicle {
                net: mv.net,
                veh: mv.entity,
            })
            .collect()
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
    blobs: &'a VehicleBlobState,
    speed_state: &'a mut i32,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(
        backend: &'a mut B,
        blobs: &'a VehicleBlobState,
        speed_state: &'a mut i32,
    ) -> Self {
        Host {
            backend,
            blobs,
            speed_state,
        }
    }
}

impl<B: Backend> ps::Host for Host<'_, B> {
    fn srv_pushes(&mut self) -> bool {
        self.blobs.srv_pushes
    }

    fn srv_rams(&mut self) -> bool {
        self.blobs.srv_rams
    }

    fn srv_vehicles(&mut self) -> bool {
        self.blobs.srv_vehicles
    }

    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn player_ped_id(&mut self) -> u64 {
        self.backend.player_ped_id()
    }

    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.backend.ped_in_any_vehicle(ped)
    }

    fn vehicle_ped_is_using(&mut self, ped: u64) -> u64 {
        self.backend.vehicle_ped_is_using(ped)
    }

    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
        self.backend.ped_in_seat(vehicle, seat)
    }

    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.backend.entity_coords(entity)
    }

    fn does_entity_exist(&mut self, entity: u64) -> bool {
        self.backend.does_entity_exist(entity)
    }

    fn guarded_speed_vec(&mut self, vehicle: u64) -> Option<[f32; 3]> {
        if *self.speed_state < 0 {
            return None;
        }
        match self.backend.speed_vec_raw(vehicle) {
            Some(v) => {
                if *self.speed_state == 0 {
                    *self.speed_state = 1;
                    self.backend
                        .log("vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)");
                }
                Some(v)
            }
            None => {
                if *self.speed_state == 0 {
                    *self.speed_state = -1;
                    self.backend
                        .log("vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back");
                }
                None
            }
        }
    }

    fn remote(&mut self, net: u16) -> Option<ps::PushRemote> {
        self.backend.remote(net)
    }

    fn remotes(&mut self) -> Vec<(u16, ps::PushRemote)> {
        self.backend.remotes()
    }

    fn my_vehicles(&mut self) -> Vec<ps::MyVehicle> {
        self.backend.my_vehicles()
    }

    fn veh_info(&mut self, net: u16) -> Option<VehInfo> {
        self.blobs.veh_info.get(&net).cloned()
    }

    fn is_entity_touching(&mut self, a: u64, b: u64) -> bool {
        self.backend.is_entity_touching(a, b)
    }

    fn clear_area(&mut self, at: [f32; 3], radius: f32) -> bool {
        self.backend.clear_area(at, radius)
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        self.backend.send_blob(kind, body);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

#[derive(Default)]
struct PushState {
    stage: ps::PushStage,
    blobs: VehicleBlobState,
    speed_state: i32,
}

static STATE: Mutex<Option<PushState>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut PushState) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(PushState::default);
    f(state)
}

fn receive_state<L: FnMut(String)>(
    state: &mut PushState,
    kind: u8,
    body: &[u8],
    _now: u64,
    log: &mut L,
) -> bool {
    let blobs = &mut state.blobs;
    if kind == vehicle_blob::K_KIND_HELLO_VEHICLES {
        let (parks, pushes, rams) = vehicle_owner::hello_vehicle_flags(body);
        if !blobs.srv_vehicles {
            log(vehicle_owner::hello_vehicle_line(parks, pushes));
        }
        blobs.srv_vehicles = true;
        blobs.srv_parks = parks;
        blobs.srv_pushes = pushes;
        blobs.srv_rams = rams;
        return true;
    }
    if kind == vehicle_blob::K_KIND_OWNER {
        if let Some((net, owner, epoch, reason)) = vehicle_owner::parse_owner(body) {
            let vi = blobs.veh_info.entry(net).or_default();
            let changed = vi.owner != owner || vi.epoch != epoch;
            vi.owner = owner;
            vi.epoch = epoch;
            if changed || reason != 0 {
                log(vehicle_owner::owner_log_line(net, owner, epoch, reason));
            }
        }
        return true;
    }
    if kind == vehicle_blob::K_KIND_SEAT {
        if let Some((net, seat, player, result)) = vehicle_owner::parse_seat(body) {
            if result == 0 {
                let vi = blobs.veh_info.entry(net).or_default();
                if player != 0 {
                    vi.seats.insert(seat, player);
                } else {
                    vi.seats.remove(&seat);
                }
                log(format!(
                    "seat: vehicle {} seat {}: {}",
                    net,
                    seat,
                    if player != 0 {
                        format!("#{}", player)
                    } else {
                        "free".to_string()
                    }
                ));
            }
        }
        return true;
    }
    false
}

pub fn receive(kind: u8, body: &[u8], now: u64) -> bool {
    with_state(|state| {
        receive_state(state, kind, body, now, &mut |line| {
            crate::logf!("{line}");
        })
    })
}

pub fn push_step(now: u64) {
    with_state(|state| {
        let PushState {
            stage,
            blobs,
            speed_state,
        } = state;
        let mut backend = ProdBackend;
        let me = backend.player_ped_id();
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::push_step(&mut host, stage, me, now);
    });
}

pub fn ask_control(net: i32) {
    with_state(|state| {
        let PushState {
            stage,
            blobs,
            speed_state,
        } = state;
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::ask_control(&mut host, stage, net);
    });
}

pub fn reset() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn srv_pushes() -> bool {
    with_state(|state| state.blobs.srv_pushes)
}

pub fn vehicle_for(net: u16) -> u64 {
    with_state(|state| {
        let PushState {
            blobs, speed_state, ..
        } = state;
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::vehicle_for(&mut host, net)
    })
}

pub fn push_read(
    net: u16,
    rm: &ps::PushRemote,
    at: [f32; 3],
    server_takes: bool,
) -> pushask::In {
    with_state(|state| {
        let PushState {
            blobs, speed_state, ..
        } = state;
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::push_read(&mut host, net, rm, at, server_takes)
    })
}

pub fn clear_for_copy(id: u16, at: [f32; 3], car_clear: f32) {
    with_state(|state| {
        let PushState {
            blobs, speed_state, ..
        } = state;
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::clear_for_copy(&mut host, id, at, car_clear);
    });
}

pub fn set_state(id: u16, e: &mut ps::EntityLabel, st: &str, now: u64) {
    with_state(|state| {
        let PushState {
            blobs, speed_state, ..
        } = state;
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::set_state(&mut host, id, e, st, now);
    });
}

pub fn spot_taken(id: u16, at: [f32; 3]) -> Option<&'static str> {
    with_state(|state| {
        let PushState {
            blobs, speed_state, ..
        } = state;
        let mut backend = ProdBackend;
        let mut host = Host::new(&mut backend, blobs, speed_state);
        ps::spot_taken(&mut host, id, at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::push_stage::Host as _;
    use vimp_client::wire;

    struct Mock {
        entities: BTreeMap<u64, (u64, u64)>,
        cells_to_key: BTreeMap<(u64, u64), u64>,
        next_key: u64,
        exists: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        in_any: BTreeSet<u64>,
        using: BTreeMap<u64, u64>,
        seats: BTreeMap<(u64, i32), u64>,
        touching: BTreeSet<(u64, u64)>,
        touching_calls: Vec<(u64, u64)>,
        speed_vec: Option<[f32; 3]>,
        clear_ok: bool,
        clear_calls: Vec<([f32; 3], f32)>,
        missing_natives: BTreeSet<u64>,
        native_calls: Vec<(u64, Vec<u64>)>,
        my_id: i32,
        me_ped: u64,
        remotes: BTreeMap<u16, ps::PushRemote>,
        my_vehicles_list: Vec<ps::MyVehicle>,
        remote_calls: Vec<u16>,
        now: u64,
        blobs: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            let mut m = Mock {
                entities: BTreeMap::new(),
                cells_to_key: BTreeMap::new(),
                next_key: 10_000,
                exists: BTreeSet::new(),
                coords: BTreeMap::new(),
                in_any: BTreeSet::new(),
                using: BTreeMap::new(),
                seats: BTreeMap::new(),
                touching: BTreeSet::new(),
                touching_calls: Vec::new(),
                speed_vec: None,
                clear_ok: true,
                clear_calls: Vec::new(),
                missing_natives: BTreeSet::new(),
                native_calls: Vec::new(),
                my_id: 2,
                me_ped: 1,
                remotes: BTreeMap::new(),
                my_vehicles_list: Vec::new(),
                remote_calls: Vec::new(),
                now: 0,
                blobs: Vec::new(),
                logs: Vec::new(),
            };
            m.add_entity(1, 1, 0);
            m
        }

        fn add_entity(&mut self, key: u64, a: u64, b: u64) {
            self.entities.insert(key, (a, b));
            self.cells_to_key.insert((a, b), key);
        }

        fn cells_of(&self, key: u64) -> (u64, u64) {
            if key == 0 {
                return (0, 0);
            }
            self.entities.get(&key).copied().unwrap_or((key, 0))
        }

        fn key_of_cells(&self, a: u64, b: u64) -> u64 {
            if a == 0 && b == 0 {
                return 0;
            }
            if let Some(&k) = self.cells_to_key.get(&(a, b)) {
                return k;
            }
            if b == 0 {
                return a;
            }
            0
        }

        fn ret_cells(&self, key: u64) -> [u64; 4] {
            if key == 0 {
                return [0; 4];
            }
            let (a, b) = self.cells_of(key);
            [a, b, 0, 0]
        }

        fn add_remote(&mut self, net: u16, kind: u8, spawned: bool, ped: u64, veh_net: u16) {
            self.remotes.insert(
                net,
                ps::PushRemote {
                    kind,
                    spawned,
                    ped,
                    veh_net,
                    first_seen: 0,
                },
            );
        }
    }

    fn pack_ret(p: [f32; 3]) -> [u64; 4] {
        [
            u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
            u64::from(p[2].to_bits()),
            0,
            0,
        ]
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.native_calls.push((id, args.to_vec()));
            if self.missing_natives.contains(&id) {
                return None;
            }
            match id {
                PLAYER_PED_ID => Some(self.ret_cells(self.me_ped)),
                DOES_ENTITY_EXIST => {
                    let k = self.key_of_cells(args[0], args[1]);
                    Some([u64::from(k != 0 && self.exists.contains(&k)), 0, 0, 0])
                }
                IS_PED_IN_ANY_VEHICLE => {
                    let k = self.key_of_cells(args[0], args[1]);
                    Some([u64::from(self.in_any.contains(&k)), 0, 0, 0])
                }
                GET_VEHICLE_PED_IS_USING => {
                    let k = self.key_of_cells(args[0], args[1]);
                    let v = self.using.get(&k).copied().unwrap_or(0);
                    Some(self.ret_cells(v))
                }
                GET_PED_IN_VEHICLE_SEAT => {
                    let k = self.key_of_cells(args[0], args[1]);
                    let seat = args[2] as u32 as i32;
                    let p = self.seats.get(&(k, seat)).copied().unwrap_or(0);
                    Some(self.ret_cells(p))
                }
                GET_ENTITY_COORDS => {
                    let k = self.key_of_cells(args[0], args[1]);
                    let p = self.coords.get(&k).copied().unwrap_or([0.0; 3]);
                    Some(pack_ret(p))
                }
                GET_ENTITY_SPEED_VECTOR => {
                    let p = self.speed_vec?;
                    Some(pack_ret(p))
                }
                IS_ENTITY_TOUCHING_ENTITY => {
                    let ka = self.key_of_cells(args[0], args[1]);
                    let kb = self.key_of_cells(args[2], args[3]);
                    self.touching_calls.push((ka, kb));
                    Some([u64::from(self.touching.contains(&(ka, kb))), 0, 0, 0])
                }
                CLEAR_AREA => {
                    let at = [
                        f32::from_bits(args[0] as u32),
                        f32::from_bits((args[0] >> 32) as u32),
                        f32::from_bits(args[1] as u32),
                    ];
                    let radius = f32::from_bits(args[2] as u32);
                    self.clear_calls.push((at, radius));
                    if self.clear_ok {
                        Some([0; 4])
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.cells_of(key)
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
            if a == 0 && b == 0 {
                return 0;
            }
            if let Some(&k) = self.cells_to_key.get(&(a, b)) {
                return k;
            }
            if b == 0 {
                self.cells_to_key.insert((a, b), a);
                return a;
            }
            self.next_key += 1;
            let k = self.next_key;
            self.cells_to_key.insert((a, b), k);
            self.entities.insert(k, (a, b));
            k
        }

        fn my_id(&mut self) -> i32 {
            self.my_id
        }

        fn remote(&mut self, net: u16) -> Option<ps::PushRemote> {
            self.remote_calls.push(net);
            self.remotes.get(&net).cloned()
        }

        fn remotes(&mut self) -> Vec<(u16, ps::PushRemote)> {
            self.remotes.iter().map(|(k, v)| (*k, v.clone())).collect()
        }

        fn my_vehicles(&mut self) -> Vec<ps::MyVehicle> {
            self.my_vehicles_list.clone()
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn info(owner: u16, epoch: u16, seats: &[(i8, u16)]) -> VehInfo {
        let mut map = BTreeMap::new();
        for (s, p) in seats {
            map.insert(*s, *p);
        }
        VehInfo {
            owner,
            epoch,
            seats: map,
        }
    }

    fn vehicle_for_h(b: &mut Mock, blobs: &VehicleBlobState, speed: &mut i32, net: u16) -> u64 {
        let mut h = Host::new(b, blobs, speed);
        ps::vehicle_for(&mut h, net)
    }

    fn push_read_h(
        b: &mut Mock,
        blobs: &VehicleBlobState,
        speed: &mut i32,
        net: u16,
        rm: &ps::PushRemote,
        at: [f32; 3],
        takes: bool,
    ) -> pushask::In {
        let mut h = Host::new(b, blobs, speed);
        ps::push_read(&mut h, net, rm, at, takes)
    }

    fn step_h(
        b: &mut Mock,
        blobs: &VehicleBlobState,
        speed: &mut i32,
        st: &mut ps::PushStage,
        me: u64,
        now: u64,
    ) {
        let mut h = Host::new(b, blobs, speed);
        ps::push_step(&mut h, st, me, now);
    }

    fn ask_h(
        b: &mut Mock,
        blobs: &VehicleBlobState,
        speed: &mut i32,
        st: &mut ps::PushStage,
        net: i32,
    ) {
        let mut h = Host::new(b, blobs, speed);
        ps::ask_control(&mut h, st, net);
    }

    fn set_state_h(
        b: &mut Mock,
        blobs: &VehicleBlobState,
        speed: &mut i32,
        id: u16,
        e: &mut ps::EntityLabel,
        st: &str,
        now: u64,
    ) {
        let mut h = Host::new(b, blobs, speed);
        ps::set_state(&mut h, id, e, st, now);
    }

    fn spot_h(
        b: &mut Mock,
        blobs: &VehicleBlobState,
        speed: &mut i32,
        id: u16,
        at: [f32; 3],
    ) -> Option<&'static str> {
        let mut h = Host::new(b, blobs, speed);
        ps::spot_taken(&mut h, id, at)
    }

    fn clear_h(
        b: &mut Mock,
        blobs: &VehicleBlobState,
        speed: &mut i32,
        id: u16,
        at: [f32; 3],
        car_clear: f32,
    ) {
        let mut h = Host::new(b, blobs, speed);
        ps::clear_for_copy(&mut h, id, at, car_clear);
    }

    #[test]
    fn vehicle_for_finds_remote_copy_then_our_vehicle() {
        let mut b = Mock::new();
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        assert_eq!(vehicle_for_h(&mut b, &blobs, &mut speed, 0), 0);
        assert!(b.remote_calls.is_empty());
        b.add_remote(4, wire::ENTITY_VEHICLE, true, 40, 0);
        assert_eq!(vehicle_for_h(&mut b, &blobs, &mut speed, 4), 40);
        b.add_remote(5, wire::ENTITY_VEHICLE, false, 50, 0);
        b.my_vehicles_list.push(ps::MyVehicle { net: 5, veh: 500 });
        assert_eq!(vehicle_for_h(&mut b, &blobs, &mut speed, 5), 500);
        b.add_remote(6, wire::ENTITY_PLAYER, true, 60, 0);
        b.my_vehicles_list.push(ps::MyVehicle { net: 6, veh: 600 });
        assert_eq!(vehicle_for_h(&mut b, &blobs, &mut speed, 6), 600);
        assert_eq!(vehicle_for_h(&mut b, &blobs, &mut speed, 9), 0);
    }

    #[test]
    fn push_read_fills_flags_distance_and_vehicle_info() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        let mut speed = 0;
        blobs.srv_rams = true;
        b.my_id = 2;
        b.coords.insert(40, [3.0, 4.0, 0.0]);
        blobs.veh_info.insert(5, info(2, 1, &[(-1, 7), (0, 9)]));
        let rm = ps::PushRemote {
            kind: wire::ENTITY_VEHICLE,
            spawned: true,
            ped: 40,
            veh_net: 0,
            first_seen: 0,
        };
        let input = push_read_h(&mut b, &blobs, &mut speed, 5, &rm, [0.0; 3], true);
        assert!(input.server_takes);
        assert!(input.server_rams);
        assert!((input.dist - 5.0).abs() < 1e-4);
        assert!(input.ours);
        assert!(input.driven);
        assert!(!input.we_sit);
        assert!(!input.we_drive);

        blobs.srv_rams = false;
        blobs.veh_info.insert(6, info(3, 1, &[(0, 9)]));
        let input2 = push_read_h(&mut b, &blobs, &mut speed, 6, &rm, [0.0; 3], false);
        assert!(!input2.server_takes);
        assert!(!input2.server_rams);
        assert!(!input2.ours);
        assert!(!input2.driven);

        let input3 = push_read_h(&mut b, &blobs, &mut speed, 99, &rm, [3.0, 0.0, 0.0], true);
        assert!(!input3.ours);
        assert!(!input3.driven);
        assert!((input3.dist - 4.0).abs() < 1e-4);
    }

    #[test]
    fn set_state_logs_changes_once() {
        let mut b = Mock::new();
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        let mut e = ps::EntityLabel {
            vehicle: true,
            name: "bob".to_string(),
            state: "standing".to_string(),
            state_since: 5,
        };
        set_state_h(&mut b, &blobs, &mut speed, 12, &mut e, "standing", 100);
        assert!(b.logs.is_empty());
        assert_eq!(e.state_since, 5);
        set_state_h(&mut b, &blobs, &mut speed, 12, &mut e, "creating", 200);
        assert_eq!(b.logs, vec!["entity 12 (car): standing -> creating"]);
        assert_eq!(e.state, "creating");
        assert_eq!(e.state_since, 200);
        e.vehicle = false;
        set_state_h(&mut b, &blobs, &mut speed, 12, &mut e, "ready", 300);
        assert_eq!(b.logs[1], "entity 12 (bob): creating -> ready");
        assert_eq!(e.state_since, 300);
    }

    #[test]
    fn spot_taken_reports_nearby_player_cars_and_remotes() {
        let mut b = Mock::new();
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        let at = [0.0, 0.0, 0.0];
        b.coords.insert(1, [2.9, 0.0, 0.0]);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("we stand there")
        );

        b.coords.insert(1, [3.0, 0.0, 0.0]);
        b.my_vehicles_list.push(ps::MyVehicle { net: 3, veh: 2 });
        b.coords.insert(2, [0.0, 2.9, 0.0]);
        assert_eq!(spot_h(&mut b, &blobs, &mut speed, 4, at), None);
        b.coords.insert(1, [10.0, 0.0, 0.0]);
        assert_eq!(spot_h(&mut b, &blobs, &mut speed, 4, at), None);
        b.exists.insert(2);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("our own car is there")
        );

        b.exists.remove(&2);
        b.exists.insert(9);
        b.add_remote(8, wire::ENTITY_VEHICLE, true, 9, 0);
        b.coords.insert(9, [0.0, 0.0, -2.0]);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("another car is there")
        );

        b.exists.insert(11);
        b.add_remote(10, wire::ENTITY_PLAYER, true, 11, 0);
        b.coords.insert(11, [9.0, 0.0, 0.0]);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("another car is there")
        );
        b.coords.insert(9, [20.0, 0.0, 0.0]);
        assert_eq!(spot_h(&mut b, &blobs, &mut speed, 4, at), None);
        b.coords.insert(11, [1.0, 0.0, 0.0]);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("a player stands there")
        );

        b.add_remote(4, wire::ENTITY_VEHICLE, true, 20, 0);
        b.exists.insert(20);
        b.coords.insert(20, [0.0, 1.0, 0.0]);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("a player stands there")
        );
        b.coords.insert(11, [30.0, 0.0, 0.0]);
        assert_eq!(spot_h(&mut b, &blobs, &mut speed, 4, at), None);

        b.add_remote(13, wire::ENTITY_VEHICLE, true, 30, 0);
        b.exists.insert(30);
        b.coords.insert(30, [0.0, 0.0, 1.0]);
        b.add_remote(14, wire::ENTITY_PLAYER, true, 31, 4);
        b.exists.insert(31);
        b.coords.insert(31, [0.0, 0.0, 1.0]);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 4, at),
            Some("another car is there")
        );

        b.exists.insert(41);
        b.add_remote(15, wire::ENTITY_PLAYER, true, 41, 15);
        b.coords.insert(41, [1.0, 1.0, 1.0]);
        b.add_remote(16, wire::ENTITY_VEHICLE, true, 42, 0);
        b.exists.insert(42);
        b.coords.insert(42, [20.0, 0.0, 0.0]);
        b.exists.remove(&30);
        assert_eq!(
            spot_h(&mut b, &blobs, &mut speed, 15, at),
            Some("another car is there")
        );
        b.exists.insert(30);
        b.coords.insert(30, [20.0, 0.0, 0.0]);
        b.coords.insert(20, [20.0, 0.0, 0.0]);
        b.coords.insert(31, [20.0, 0.0, 0.0]);
        assert_eq!(spot_h(&mut b, &blobs, &mut speed, 15, at), None);
    }

    #[test]
    fn clear_for_copy_logs_skip_reasons_and_clears_or_notes_failure() {
        let mut b = Mock::new();
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        b.coords.insert(1, [7.0, 0.0, 0.0]);
        clear_h(&mut b, &blobs, &mut speed, 4, [0.0; 3], 0.0);
        assert!(b.logs.is_empty());
        assert!(b.clear_calls.is_empty());
        clear_h(&mut b, &blobs, &mut speed, 4, [0.0; 3], 5.0);
        assert_eq!(
            b.logs,
            vec!["vehicle 4: not clearing its spot, we are 7.0 m from it"]
        );
        assert!(b.clear_calls.is_empty());

        let mut b2 = Mock::new();
        let mut speed2 = 0;
        b2.coords.insert(1, [100.0, 0.0, 0.0]);
        b2.add_remote(4, wire::ENTITY_VEHICLE, true, 20, 0);
        b2.exists.insert(20);
        b2.coords.insert(20, [0.0, 0.0, 0.0]);
        b2.add_remote(5, wire::ENTITY_PLAYER, true, 21, 4);
        b2.exists.insert(21);
        b2.coords.insert(21, [0.0, 0.0, 1.0]);
        b2.add_remote(7, wire::ENTITY_VEHICLE, true, 22, 0);
        b2.exists.insert(22);
        b2.coords.insert(22, [7.0, 0.0, 0.0]);
        clear_h(&mut b2, &blobs, &mut speed2, 4, [0.0; 3], 5.0);
        assert_eq!(
            b2.logs,
            vec!["vehicle 4: not clearing its spot, remote car 7 is there"]
        );
        b2.logs.clear();
        b2.coords.insert(22, [0.0, 0.0, 70.0]);
        b2.add_remote(9, wire::ENTITY_PLAYER, true, 23, 0);
        b2.exists.insert(23);
        b2.coords.insert(23, [7.0, 0.0, 0.0]);
        clear_h(&mut b2, &blobs, &mut speed2, 4, [0.0; 3], 5.0);
        assert_eq!(
            b2.logs,
            vec!["vehicle 4: not clearing its spot, player 9 is there"]
        );
        b2.logs.clear();
        b2.coords.insert(23, [0.0, 0.0, 70.0]);
        b2.add_remote(11, wire::ENTITY_VEHICLE, true, 24, 0);
        b2.coords.insert(24, [0.0, 0.0, 2.0]);
        b2.add_remote(13, wire::ENTITY_PLAYER, true, 25, 4);
        b2.exists.insert(25);
        b2.coords.insert(25, [0.0, 0.0, 2.0]);
        b2.clear_ok = false;
        clear_h(&mut b2, &blobs, &mut speed2, 4, [0.0; 3], 5.0);
        assert_eq!(
            b2.logs,
            vec!["vehicle 4: cleared 5.0 m around its spot (CLEAR_AREA failed, guarded)"]
        );
        assert_eq!(b2.clear_calls, vec![([0.0, 0.0, 0.0], 5.0)]);
        b2.logs.clear();
        b2.clear_ok = true;
        clear_h(&mut b2, &blobs, &mut speed2, 4, [1.0, 2.0, 3.0], 5.0);
        assert_eq!(
            b2.logs,
            vec!["vehicle 4: cleared 5.0 m around its spot"]
        );
        assert_eq!(b2.clear_calls[1], ([1.0, 2.0, 3.0], 5.0));
    }

    #[test]
    fn push_step_gates_on_server_pushes_id_and_tick() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        let mut speed = 0;
        let mut st = ps::PushStage::default();
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1000);
        assert_eq!(st.last, 0);
        blobs.srv_pushes = true;
        b.my_id = -1;
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1000);
        assert_eq!(st.last, 0);
        b.my_id = 2;
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1000);
        assert_eq!(st.last, 1000);
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1050);
        assert_eq!(st.last, 1000);
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1099);
        assert_eq!(st.last, 1000);
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1100);
        assert_eq!(st.last, 1100);
    }

    #[test]
    fn push_step_ped_touch_asks_once_per_interval_and_caps_logs() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        blobs.srv_pushes = true;
        let mut speed = 0;
        b.my_id = 2;
        b.coords.insert(1, [0.0, 0.0, 0.0]);
        b.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b.exists.insert(40);
        b.coords.insert(40, [3.0, 4.0, 0.0]);
        blobs.veh_info.insert(5, info(7, 3, &[(0, 9)]));
        b.touching.insert((1, 40));
        let mut st = ps::PushStage::default();
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1000);
        assert_eq!(b.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(st.step_asker.asks, 1);
        assert_eq!(
            b.logs,
            vec!["push: our ped touches vehicle 5 (owner #7 epoch 3 | seat 0: #9), no one at its wheel: asked the server for it (1 so far)"]
        );

        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1100);
        assert_eq!(b.blobs.len(), 1);
        assert_eq!(b.logs.len(), 1);
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 2000);
        assert_eq!(b.blobs.len(), 2);
        assert_eq!(st.step_asker.asks, 2);
        assert_eq!(
            b.logs[1],
            "push: our ped touches vehicle 5 (owner #7 epoch 3 | seat 0: #9), no one at its wheel: asked the server for it (2 so far)"
        );

        st.step_asker.asks = 30;
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 3100);
        assert_eq!(b.blobs.len(), 3);
        assert_eq!(st.step_asker.asks, 31);
        assert_eq!(b.logs.len(), 2);

        let mut b2 = Mock::new();
        let mut blobs2 = VehicleBlobState::default();
        blobs2.srv_pushes = true;
        let mut speed2 = 0;
        b2.my_id = 2;
        b2.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b2.exists.insert(40);
        blobs2.veh_info.insert(5, info(7, 3, &[]));
        b2.seats.insert((40, -1), 99);
        b2.touching.insert((1, 40));
        let mut st2 = ps::PushStage::default();
        step_h(&mut b2, &blobs2, &mut speed2, &mut st2, 1, 1000);
        assert!(b2.blobs.is_empty());
        assert!(b2.touching_calls.is_empty());
        assert_eq!(st2.step_asker.asks, 0);

        let mut b3 = Mock::new();
        let mut blobs3 = VehicleBlobState::default();
        blobs3.srv_pushes = true;
        blobs3.srv_vehicles = true;
        let mut speed3 = 0;
        b3.my_id = 2;
        b3.add_remote(0xFF00, wire::ENTITY_VEHICLE, true, 40, 0);
        b3.exists.insert(40);
        b3.touching.insert((1, 40));
        let mut st3 = ps::PushStage::default();
        step_h(&mut b3, &blobs3, &mut speed3, &mut st3, 1, 1000);
        assert!(b3.blobs.is_empty());

        let mut b4 = Mock::new();
        let mut blobs4 = VehicleBlobState::default();
        blobs4.srv_pushes = true;
        let mut speed4 = 0;
        b4.my_id = 2;
        b4.add_remote(6, wire::ENTITY_PLAYER, true, 40, 0);
        b4.exists.insert(40);
        b4.touching.insert((1, 40));
        let mut st4 = ps::PushStage::default();
        step_h(&mut b4, &blobs4, &mut speed4, &mut st4, 1, 1000);
        assert!(b4.blobs.is_empty());

        let mut b5 = Mock::new();
        let mut blobs5 = VehicleBlobState::default();
        blobs5.srv_pushes = true;
        let mut speed5 = 0;
        b5.my_id = 2;
        b5.add_remote(7, wire::ENTITY_VEHICLE, true, 40, 0);
        b5.coords.insert(40, [5.0, 0.0, 0.0]);
        b5.touching.insert((1, 40));
        let mut st5 = ps::PushStage::default();
        step_h(&mut b5, &blobs5, &mut speed5, &mut st5, 1, 1000);
        assert!(b5.blobs.is_empty());
    }

    #[test]
    fn push_step_we_sit_skips_and_driver_uses_car_as_pusher() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        blobs.srv_pushes = true;
        let mut speed = 0;
        b.my_id = 2;
        b.in_any.insert(1);
        b.using.insert(1, 100);
        b.seats.insert((100, -1), 99);
        b.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b.exists.insert(40);
        b.touching.insert((1, 40));
        b.touching.insert((100, 40));
        let mut st = ps::PushStage::default();
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1000);
        assert!(b.blobs.is_empty());
        assert!(b.touching_calls.is_empty());

        b.seats.insert((100, -1), 1);
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1100);
        assert_eq!(b.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(b.touching_calls, vec![(100, 40)]);
        assert_eq!(
            b.logs,
            vec!["push: our car touches vehicle 5 (owner fixed (older server)), no one at its wheel: asked the server for it (1 so far)"]
        );

        let mut b2 = Mock::new();
        let mut blobs2 = VehicleBlobState::default();
        blobs2.srv_pushes = true;
        let mut speed2 = 0;
        b2.my_id = 2;
        b2.in_any.insert(1);
        b2.using.insert(1, 0);
        b2.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b2.exists.insert(40);
        b2.touching.insert((1, 40));
        let mut st2 = ps::PushStage::default();
        step_h(&mut b2, &blobs2, &mut speed2, &mut st2, 1, 1000);
        assert!(b2.blobs.is_empty());
        assert!(b2.touching_calls.is_empty());
    }

    #[test]
    fn push_step_ram_asks_before_crash_then_touch_asks_again() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        blobs.srv_pushes = true;
        blobs.srv_rams = true;
        let mut speed = 0;
        b.my_id = 2;
        b.in_any.insert(1);
        b.using.insert(1, 100);
        b.seats.insert((100, -1), 1);
        b.coords.insert(1, [0.0, 0.0, 0.0]);
        b.coords.insert(100, [0.0, 0.0, 0.0]);
        b.coords.insert(40, [7.0, 0.0, 0.0]);
        b.speed_vec = Some([5.0, 0.0, 0.0]);
        b.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b.exists.insert(40);
        blobs.veh_info.insert(5, info(0, 1, &[]));
        let mut st = ps::PushStage::default();
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1000);
        assert_eq!(b.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(
            b.logs,
            vec![
                "vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)",
                "push: our car is about to hit vehicle 5 (owner server epoch 1), 7 m away, no one at its wheel: asked the server for it (1 so far)"
            ]
        );
        assert_eq!(st.step_asker.asks, 1);
        assert_eq!(b.touching_calls, vec![(100, 40)]);

        b.logs.clear();
        b.touching.insert((100, 40));
        step_h(&mut b, &blobs, &mut speed, &mut st, 1, 1100);
        assert_eq!(b.blobs.len(), 2);
        assert_eq!(st.step_asker.asks, 2);
        assert_eq!(
            b.logs,
            vec!["push: our car touches vehicle 5 (owner server epoch 1), no one at its wheel: asked the server for it (2 so far)"]
        );

        let mut b2 = Mock::new();
        let mut blobs2 = VehicleBlobState::default();
        blobs2.srv_pushes = true;
        blobs2.srv_rams = true;
        let mut speed2 = 0;
        b2.my_id = 2;
        b2.in_any.insert(1);
        b2.using.insert(1, 100);
        b2.seats.insert((100, -1), 1);
        b2.coords.insert(40, [7.0, 0.0, 0.0]);
        b2.speed_vec = None;
        b2.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b2.exists.insert(40);
        blobs2.veh_info.insert(5, info(0, 1, &[]));
        let mut st2 = ps::PushStage::default();
        step_h(&mut b2, &blobs2, &mut speed2, &mut st2, 1, 1000);
        assert!(b2.blobs.is_empty());
        assert_eq!(
            b2.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back"]
        );
        assert_eq!(speed2, -1);

        let mut b3 = Mock::new();
        let mut blobs3 = VehicleBlobState::default();
        blobs3.srv_pushes = true;
        blobs3.srv_rams = true;
        let mut speed3 = 0;
        b3.my_id = 2;
        b3.in_any.insert(1);
        b3.using.insert(1, 100);
        b3.seats.insert((100, -1), 1);
        b3.seats.insert((40, -1), 77);
        b3.coords.insert(40, [7.0, 0.0, 0.0]);
        b3.speed_vec = Some([5.0, 0.0, 0.0]);
        b3.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b3.exists.insert(40);
        blobs3.veh_info.insert(5, info(0, 1, &[]));
        let mut st3 = ps::PushStage::default();
        step_h(&mut b3, &blobs3, &mut speed3, &mut st3, 1, 1000);
        assert!(b3.blobs.is_empty());
        assert_eq!(st3.step_asker.asks, 0);
    }

    #[test]
    fn ask_control_forgets_gates_and_asks_for_touched_vehicle() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        let mut speed = 0;
        let mut st = ps::PushStage::default();
        st.control_asker.last_ask.insert(9, 100);
        b.now = 20000;
        ask_h(&mut b, &blobs, &mut speed, &mut st, 5);
        assert!(st.control_asker.last_ask.is_empty());
        assert!(b.remote_calls.is_empty());

        blobs.srv_pushes = true;
        b.my_id = -1;
        ask_h(&mut b, &blobs, &mut speed, &mut st, 5);
        assert!(b.remote_calls.is_empty());
        b.my_id = 2;
        ask_h(&mut b, &blobs, &mut speed, &mut st, 0);
        ask_h(&mut b, &blobs, &mut speed, &mut st, -5);
        ask_h(&mut b, &blobs, &mut speed, &mut st, 0xFF00);
        assert!(b.remote_calls.is_empty());
        ask_h(&mut b, &blobs, &mut speed, &mut st, 5);
        assert_eq!(b.remote_calls, vec![5]);

        let mut b2 = Mock::new();
        let mut blobs2 = VehicleBlobState::default();
        blobs2.srv_pushes = true;
        let mut speed2 = 0;
        b2.my_id = 2;
        b2.now = 30000;
        b2.me_ped = 1;
        b2.coords.insert(40, [3.0, 4.0, 0.0]);
        b2.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b2.exists.insert(40);
        blobs2.veh_info.insert(5, info(0, 2, &[]));
        let mut st2 = ps::PushStage::default();
        ask_h(&mut b2, &blobs2, &mut speed2, &mut st2, 5);
        assert_eq!(b2.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(st2.control_asker.asks, 1);
        assert_eq!(
            b2.logs,
            vec!["push: a script asked for vehicle 5 (owner server epoch 2): asked the server for it (1 so far)"]
        );

        b2.logs.clear();
        b2.now = 31000;
        st2.control_asker.asks = 30;
        blobs2.veh_info.remove(&5);
        blobs2.srv_vehicles = true;
        ask_h(&mut b2, &blobs2, &mut speed2, &mut st2, 5);
        assert_eq!(b2.blobs.len(), 2);
        assert_eq!(st2.control_asker.asks, 31);
        assert!(b2.logs.is_empty());

        b2.logs.clear();
        b2.now = 32000;
        st2.control_asker.asks = 0;
        ask_h(&mut b2, &blobs2, &mut speed2, &mut st2, 5);
        assert_eq!(b2.blobs.len(), 3);
        assert_eq!(
            b2.logs,
            vec!["push: a script asked for vehicle 5 (owner ?): asked the server for it (1 so far)"]
        );

        let mut b3 = Mock::new();
        let mut blobs3 = VehicleBlobState::default();
        blobs3.srv_pushes = true;
        let mut speed3 = 0;
        b3.my_id = 2;
        b3.now = 30000;
        b3.add_remote(5, wire::ENTITY_PLAYER, true, 40, 0);
        b3.exists.insert(40);
        let mut st3 = ps::PushStage::default();
        ask_h(&mut b3, &blobs3, &mut speed3, &mut st3, 5);
        assert!(b3.blobs.is_empty());

        b3.add_remote(5, wire::ENTITY_VEHICLE, false, 40, 0);
        ask_h(&mut b3, &blobs3, &mut speed3, &mut st3, 5);
        assert!(b3.blobs.is_empty());

        b3.add_remote(5, wire::ENTITY_VEHICLE, true, 40, 0);
        b3.seats.insert((40, -1), 99);
        ask_h(&mut b3, &blobs3, &mut speed3, &mut st3, 5);
        assert!(b3.blobs.is_empty());

        b3.seats.remove(&(40, -1));
        blobs3.veh_info.insert(5, info(0, 2, &[(-1, 8)]));
        ask_h(&mut b3, &blobs3, &mut speed3, &mut st3, 5);
        assert!(b3.blobs.is_empty());
        b3.seats.insert((40, -1), 99);
        blobs3.veh_info.insert(5, info(0, 2, &[]));
        b3.coords.insert(40, [50.0, 0.0, 0.0]);
        ask_h(&mut b3, &blobs3, &mut speed3, &mut st3, 5);
        assert!(b3.blobs.is_empty());
    }

    #[test]
    fn receive_hello_vehicles_logs_once_and_updates_flags() {
        let mut state = PushState::default();
        let mut logs = Vec::new();
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_HELLO_VEHICLES,
            &[1 | 2 | 4],
            5,
            &mut |l| logs.push(l)
        ));
        assert!(state.blobs.srv_vehicles);
        assert!(state.blobs.srv_parks);
        assert!(state.blobs.srv_pushes);
        assert!(state.blobs.srv_rams);
        assert_eq!(
            logs,
            vec!["owner: the server hands vehicles over and checks seats, and keeps cars we leave parked, and gives a car no one drives to whoever pushes it"]
        );
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_HELLO_VEHICLES,
            &[4],
            6,
            &mut |l| logs.push(l)
        ));
        assert!(!state.blobs.srv_parks);
        assert!(!state.blobs.srv_pushes);
        assert!(!state.blobs.srv_rams);
        assert_eq!(logs.len(), 1);
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_HELLO_VEHICLES,
            &[],
            7,
            &mut |l| logs.push(l)
        ));
        assert_eq!(logs.len(), 1);
        assert!(!state.blobs.srv_rams);
    }

    #[test]
    fn receive_owner_and_seat_update_vehicle_info() {
        let mut state = PushState::default();
        let mut logs = Vec::new();
        let owner_body = [0x2C, 0x01, 0x07, 0x00, 0x03, 0x00, 2];
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_OWNER,
            &owner_body,
            700,
            &mut |l| logs.push(l)
        ));
        let vi = state.blobs.veh_info.get(&300).unwrap();
        assert_eq!(vi.owner, 7);
        assert_eq!(vi.epoch, 3);
        assert_eq!(
            logs,
            vec!["owner: vehicle 300 -> #7 (epoch 3: its driver got out: the nearest)"]
        );
        logs.clear();
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_OWNER,
            &[0x2C, 0x01, 0x07, 0x00, 0x03, 0x00, 0],
            701,
            &mut |l| logs.push(l)
        ));
        assert!(logs.is_empty());
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_OWNER,
            &[0x2C, 0x01, 0x07, 0x00, 0x03, 0x00, 1],
            702,
            &mut |l| logs.push(l)
        ));
        assert_eq!(logs.len(), 1);
        logs.clear();
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_OWNER,
            &[0x2C, 0x01, 0x00, 0x00, 0x04, 0x00, 0],
            703,
            &mut |l| logs.push(l)
        ));
        assert_eq!(
            logs,
            vec!["owner: vehicle 300 -> the server (epoch 4: as it is)"]
        );
        assert_eq!(state.blobs.veh_info[&300].owner, 0);
        assert_eq!(state.blobs.veh_info[&300].epoch, 4);
        logs.clear();
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_OWNER,
            &[1, 2, 3, 4, 5, 6],
            704,
            &mut |l| logs.push(l)
        ));
        assert!(logs.is_empty());

        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_SEAT,
            &[0x0A, 0x00, 0xFF, 0x09, 0x00, 0],
            800,
            &mut |l| logs.push(l)
        ));
        assert_eq!(state.blobs.veh_info[&10].seats.get(&-1), Some(&9));
        assert_eq!(logs, vec!["seat: vehicle 10 seat -1: #9"]);
        logs.clear();
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_SEAT,
            &[0x0A, 0x00, 0xFF, 0x00, 0x00, 0],
            801,
            &mut |l| logs.push(l)
        ));
        assert!(state.blobs.veh_info[&10].seats.get(&-1).is_none());
        assert_eq!(logs, vec!["seat: vehicle 10 seat -1: free"]);
        logs.clear();
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_SEAT,
            &[0x0A, 0x00, 0x00, 0x09, 0x00, 3],
            802,
            &mut |l| logs.push(l)
        ));
        assert!(logs.is_empty());
        assert!(state.blobs.veh_info[&10].seats.is_empty());
        assert!(receive_state(
            &mut state,
            vehicle_blob::K_KIND_SEAT,
            &[1, 2, 3, 4, 5],
            803,
            &mut |l| logs.push(l)
        ));
        assert!(logs.is_empty());
    }

    #[test]
    fn receive_unknown_kind_returns_false_and_leaves_state() {
        let mut state = PushState::default();
        let mut logs = Vec::new();
        assert!(!receive_state(&mut state, 12, &[1, 2, 3], 1, &mut |l| {
            logs.push(l)
        }));
        assert!(!receive_state(&mut state, 0, &[], 1, &mut |l| logs.push(l)));
        assert!(!receive_state(&mut state, 255, &[1], 1, &mut |l| {
            logs.push(l)
        }));
        assert!(logs.is_empty());
        assert_eq!(state.blobs, VehicleBlobState::default());
    }

    #[test]
    fn global_receive_and_reset_clear_vehicle_state() {
        let _guard = lock_tests();
        reset_for_tests();
        assert!(receive(vehicle_blob::K_KIND_HELLO_VEHICLES, &[1 | 2 | 4], 1));
        assert!(!receive(200, &[], 2));
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            assert!(guard.as_ref().is_some_and(|s| s.blobs.srv_pushes));
        }
        reset();
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            assert!(guard.is_none());
        }
        reset_for_tests();
    }

    #[test]
    fn host_reads_blob_flags_and_vehicle_info() {
        let mut b = Mock::new();
        let mut blobs = VehicleBlobState::default();
        blobs.srv_pushes = true;
        blobs.srv_rams = true;
        blobs.srv_vehicles = true;
        blobs.veh_info.insert(5, info(2, 4, &[(-1, 9)]));
        let mut speed = 0;
        let mut h = Host::new(&mut b, &blobs, &mut speed);
        assert!(ps::Host::srv_pushes(&mut h));
        assert!(ps::Host::srv_rams(&mut h));
        assert!(ps::Host::srv_vehicles(&mut h));
        assert_eq!(ps::Host::veh_info(&mut h, 5), Some(info(2, 4, &[(-1, 9)])));
        assert_eq!(ps::Host::veh_info(&mut h, 6), None);
        assert_eq!(ps::Host::my_id(&mut h), 2);
    }

    #[test]
    fn host_maps_entity_natives_and_key_conversion() {
        let mut b = Mock::new();
        b.add_entity(40, 0xAAA, 0xBBB);
        b.add_entity(70, 0xCCC, 0xDDD);
        b.exists.insert(40);
        b.in_any.insert(40);
        b.using.insert(40, 70);
        b.seats.insert((70, -1), 40);
        b.seats.insert((70, 0), 99);
        b.coords.insert(40, [1.5, 2.5, 3.5]);
        b.coords.insert(70, [4.5, 5.5, 6.5]);
        b.touching.insert((40, 70));
        b.speed_vec = Some([7.5, 8.5, 9.5]);
        b.me_ped = 70;
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        let mut h = Host::new(&mut b, &blobs, &mut speed);
        assert_eq!(h.player_ped_id(), 70);
        assert!(h.ped_in_any_vehicle(40));
        assert_eq!(h.vehicle_ped_is_using(40), 70);
        assert_eq!(h.ped_in_seat(70, -1), 40);
        assert_eq!(h.ped_in_seat(70, 0), 99);
        assert_eq!(h.entity_coords(40), [1.5, 2.5, 3.5]);
        assert!(h.does_entity_exist(40));
        assert!(!h.does_entity_exist(70));
        assert!(h.is_entity_touching(40, 70));
        assert_eq!(h.guarded_speed_vec(70), Some([7.5, 8.5, 9.5]));
        assert!(h.clear_area([1.5, 2.5, 3.5], 4.0));
        drop(h);
        let p = pack_pos([1.5, 2.5, 3.5], 0.0);
        assert_eq!(
            b.native_calls,
            vec![
                (PLAYER_PED_ID, vec![]),
                (IS_PED_IN_ANY_VEHICLE, vec![0xAAA, 0xBBB, 0, 0, 0]),
                (GET_VEHICLE_PED_IS_USING, vec![0xAAA, 0xBBB, 0]),
                (GET_PED_IN_VEHICLE_SEAT, vec![0xCCC, 0xDDD, 0xFFFF_FFFF]),
                (GET_PED_IN_VEHICLE_SEAT, vec![0xCCC, 0xDDD, 0]),
                (GET_ENTITY_COORDS, vec![0xAAA, 0xBBB, 0]),
                (DOES_ENTITY_EXIST, vec![0xAAA, 0xBBB]),
                (DOES_ENTITY_EXIST, vec![0xCCC, 0xDDD]),
                (IS_ENTITY_TOUCHING_ENTITY, vec![0xAAA, 0xBBB, 0xCCC, 0xDDD]),
                (GET_ENTITY_SPEED_VECTOR, vec![0xCCC, 0xDDD, 0]),
                (
                    CLEAR_AREA,
                    vec![p[0], p[1], u64::from(4.0f32.to_bits()), 0]
                ),
            ]
        );
        assert_eq!(b.touching_calls, vec![(40, 70)]);
        assert_eq!(b.clear_calls, vec![([1.5, 2.5, 3.5], 4.0)]);
        assert_eq!(
            b.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)"]
        );
    }

    #[test]
    fn host_fails_closed_on_missing_natives_and_invalid_keys() {
        let mut b = Mock::new();
        b.add_entity(40, 0xAAA, 0xBBB);
        for id in [
            PLAYER_PED_ID,
            IS_PED_IN_ANY_VEHICLE,
            GET_VEHICLE_PED_IS_USING,
            GET_PED_IN_VEHICLE_SEAT,
            GET_ENTITY_COORDS,
            DOES_ENTITY_EXIST,
            IS_ENTITY_TOUCHING_ENTITY,
            CLEAR_AREA,
            GET_ENTITY_SPEED_VECTOR,
        ] {
            b.missing_natives.insert(id);
        }
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        let mut h = Host::new(&mut b, &blobs, &mut speed);
        assert_eq!(h.player_ped_id(), 0);
        assert!(!h.ped_in_any_vehicle(40));
        assert_eq!(h.vehicle_ped_is_using(40), 0);
        assert_eq!(h.ped_in_seat(70, -1), 0);
        assert_eq!(h.entity_coords(40), [0.0; 3]);
        assert!(!h.does_entity_exist(40));
        assert!(!h.is_entity_touching(40, 41));
        assert_eq!(h.guarded_speed_vec(70), None);
        assert!(!h.clear_area([0.0; 3], 5.0));
        drop(h);
        assert_eq!(speed, -1);
        assert_eq!(
            b.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back"]
        );

        let mut b2 = Mock::new();
        let blobs2 = VehicleBlobState::default();
        let mut speed2 = 0;
        let mut h2 = Host::new(&mut b2, &blobs2, &mut speed2);
        assert!(!h2.ped_in_any_vehicle(0));
        assert_eq!(h2.vehicle_ped_is_using(0), 0);
        assert_eq!(h2.ped_in_seat(0, -1), 0);
        assert_eq!(h2.entity_coords(0), [0.0; 3]);
        assert!(!h2.does_entity_exist(0));
        assert!(!h2.is_entity_touching(0, 40));
        assert!(!h2.is_entity_touching(40, 0));
        assert_eq!(h2.guarded_speed_vec(0), None);
        assert_eq!(h2.remote(4), None);
        assert!(h2.remotes().is_empty());
        assert!(h2.my_vehicles().is_empty());
        drop(h2);
        assert!(b2.native_calls.is_empty());
        assert_eq!(speed2, -1);
        assert_eq!(
            b2.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back"]
        );
    }

    #[test]
    fn host_guarded_speed_vec_caches_state_and_logs() {
        let mut b = Mock::new();
        b.speed_vec = Some([1.0, 2.0, 3.0]);
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        {
            let mut h = Host::new(&mut b, &blobs, &mut speed);
            assert_eq!(h.guarded_speed_vec(70), Some([1.0, 2.0, 3.0]));
            assert_eq!(h.guarded_speed_vec(70), Some([1.0, 2.0, 3.0]));
        }
        assert_eq!(speed, 1);
        assert_eq!(
            b.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR ok (using physics velocity)"]
        );
        assert_eq!(b.native_calls.len(), 2);
        b.speed_vec = None;
        {
            let mut h = Host::new(&mut b, &blobs, &mut speed);
            assert_eq!(h.guarded_speed_vec(70), None);
        }
        assert_eq!(speed, 1);
        assert_eq!(b.logs.len(), 1);
        assert_eq!(b.native_calls.len(), 3);

        let mut b2 = Mock::new();
        b2.speed_vec = None;
        let mut speed2 = 0;
        {
            let mut h = Host::new(&mut b2, &blobs, &mut speed2);
            assert_eq!(h.guarded_speed_vec(70), None);
        }
        assert_eq!(speed2, -1);
        assert_eq!(
            b2.logs,
            vec!["vehicle: GET_ENTITY_SPEED_VECTOR faulted: falling back"]
        );
        let calls = b2.native_calls.len();
        b2.speed_vec = Some([4.0, 5.0, 6.0]);
        {
            let mut h = Host::new(&mut b2, &blobs, &mut speed2);
            assert_eq!(h.guarded_speed_vec(70), None);
            assert_eq!(h.guarded_speed_vec(71), None);
        }
        assert_eq!(speed2, -1);
        assert_eq!(b2.native_calls.len(), calls);
        assert_eq!(b2.logs.len(), 1);
    }

    #[test]
    fn host_forwards_state_and_transport() {
        let mut b = Mock::new();
        b.my_id = 9;
        b.remotes.insert(
            4,
            ps::PushRemote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                ped: 40,
                veh_net: 3,
                first_seen: 11,
            },
        );
        b.my_vehicles_list.push(ps::MyVehicle { net: 5, veh: 500 });
        b.now = 1234;
        let blobs = VehicleBlobState::default();
        let mut speed = 0;
        let mut h = Host::new(&mut b, &blobs, &mut speed);
        assert_eq!(h.my_id(), 9);
        assert_eq!(h.now_ms(), 1234);
        assert_eq!(h.remote(4).unwrap().ped, 40);
        assert_eq!(h.remote(4).unwrap().veh_net, 3);
        assert_eq!(
            h.remotes(),
            vec![(
                4,
                ps::PushRemote {
                    kind: wire::ENTITY_VEHICLE,
                    spawned: true,
                    ped: 40,
                    veh_net: 3,
                    first_seen: 11,
                }
            )]
        );
        assert_eq!(h.my_vehicles(), vec![ps::MyVehicle { net: 5, veh: 500 }]);
        h.send_blob(60, &[5, 0]);
        h.log("line".to_string());
        drop(h);
        assert_eq!(b.remote_calls, vec![4, 4]);
        assert_eq!(b.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(b.logs, vec!["line"]);
    }
}
