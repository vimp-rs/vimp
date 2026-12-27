use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::crimesync as cs;
use vimp_client::scripts::env::Entity as EnvEntity;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;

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
    fn remotes(&mut self) -> Vec<(u16, cs::Remote)>;
    fn my_vehicles(&mut self) -> Vec<cs::MyVehicle>;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn push_node(&mut self, net: u16, node: u8, data: &[u8]);
    fn log(&mut self, line: &str);

    fn player_ped_id(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_valid(&mut self, ped: u64) -> bool {
        let (a, b) = self.entity_of(ped);
        cells_valid(a, b)
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] != 0)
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

    fn get_wanted_score(&mut self, me: u64) -> Option<i32> {
        let (a, b) = self.entity_of(me);
        if !cells_valid(a, b) {
            return None;
        }
        self.call_native(cs::K_GET_WANTED_SCORE, &[a, b])
            .map(|r| r[0] as u32 as i32)
    }

    fn is_veh_alarm_active(&mut self, veh: u64) -> Option<bool> {
        let (a, b) = self.entity_of(veh);
        if !cells_valid(a, b) {
            return None;
        }
        self.call_native(cs::K_IS_VEH_ALARM_ACTIVE, &[a, b])
            .map(|r| r[0] != 0)
    }

    fn set_veh_alarm(&mut self, veh: u64, on: bool) -> bool {
        let (a, b) = self.entity_of(veh);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(cs::K_SET_VEH_ALARM, &[a, b, u64::from(on)])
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

    fn remotes(&mut self) -> Vec<(u16, cs::Remote)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .remotes
            .iter()
            .map(|(&net, rm)| {
                (
                    net,
                    cs::Remote {
                        kind: rm.spawn.kind,
                        spawned: rm.spawn.spawned,
                        ped: rm.spawn.ped,
                    },
                )
            })
            .collect()
    }

    fn my_vehicles(&mut self) -> Vec<cs::MyVehicle> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .world
            .my_vehicles
            .values()
            .map(|mv| cs::MyVehicle {
                net: mv.net,
                veh: mv.entity,
            })
            .collect()
    }

    fn send_blob(&mut self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = crate::session::app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
        crate::session::push_node(net, node, data);
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    pub fn player_ped_id(&mut self) -> u64 {
        self.backend.player_ped_id()
    }
}

impl<B: Backend> cs::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }

    fn send_blob(&mut self, kind: u8, body: Vec<u8>) {
        self.backend.send_blob(kind, &body);
    }

    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(net, node, &data);
    }

    fn ped_valid(&mut self, ped: u64) -> bool {
        self.backend.ped_valid(ped)
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        self.backend.entity_exists(entity)
    }

    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.backend.entity_coords(entity)
    }

    fn get_wanted_score(&mut self, me: u64) -> Option<i32> {
        self.backend.get_wanted_score(me)
    }

    fn is_veh_alarm_active(&mut self, veh: u64) -> Option<bool> {
        self.backend.is_veh_alarm_active(veh)
    }

    fn set_veh_alarm(&mut self, veh: u64, on: bool) -> bool {
        self.backend.set_veh_alarm(veh, on)
    }

    fn remotes(&mut self) -> Vec<(u16, cs::Remote)> {
        self.backend.remotes()
    }

    fn my_vehicles(&mut self) -> Vec<cs::MyVehicle> {
        self.backend.my_vehicles()
    }
}

static STATE: Mutex<Option<cs::State>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut cs::State, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(cs::State::default);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn hello() {
    with_state(|state, host| state.hello(host));
}

pub fn receive(kind: u8, body: &[u8]) -> bool {
    with_state(|state, host| state.on_blob(host, kind, body))
}

pub fn on_wanted_node(net: u16, data: &[u8]) {
    with_state(|state, _| state.on_wanted_node(net, data));
}

pub fn report_crime(ckind: u8, loc_hash: u32, x: f32, y: f32, z: f32, state: u8) {
    with_state(|crimes, host| {
        crimes.report_crime(host, ckind, loc_hash, x, y, z, state);
    });
}

pub fn step(now: u64) {
    with_state(|state, host| {
        let me = host.player_ped_id();
        state.step(host, me, now);
    });
}

pub fn reset() {
    with_state(|state, _| state.reset());
}

pub fn crime_count() -> usize {
    with_state(|state, _| state.crime_states.len())
}

pub fn wanted_on() -> bool {
    with_state(|state, _| state.wanted_on())
}

pub fn alarm_on() -> bool {
    with_state(|state, _| state.alarm_on())
}

pub fn robbery_on() -> bool {
    with_state(|state, _| state.robbery_on())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::wire;

    struct Mock {
        id: i32,
        me_ped: u64,
        entities: BTreeMap<u64, (u64, u64)>,
        cells_to_key: BTreeMap<(u64, u64), u64>,
        exists: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        wanted: BTreeMap<u64, Option<i32>>,
        alarm_active: BTreeMap<u64, Option<bool>>,
        set_alarm_fail: BTreeSet<u64>,
        set_alarm_calls: Vec<(u64, bool)>,
        remotes: BTreeMap<u16, cs::Remote>,
        vehicles: Vec<cs::MyVehicle>,
        blobs: Vec<(u8, Vec<u8>)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
        native_calls: Vec<(u64, Vec<u64>)>,
    }

    impl Mock {
        fn new() -> Self {
            let mut m = Mock {
                id: 1,
                me_ped: 1,
                entities: BTreeMap::new(),
                cells_to_key: BTreeMap::new(),
                exists: BTreeSet::new(),
                coords: BTreeMap::new(),
                wanted: BTreeMap::new(),
                alarm_active: BTreeMap::new(),
                set_alarm_fail: BTreeSet::new(),
                set_alarm_calls: Vec::new(),
                remotes: BTreeMap::new(),
                vehicles: Vec::new(),
                blobs: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
                native_calls: Vec::new(),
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
            match id {
                PLAYER_PED_ID => Some(self.ret_cells(self.me_ped)),
                DOES_ENTITY_EXIST => {
                    let k = self.key_of_cells(args[0], args[1]);
                    Some([u64::from(self.exists.contains(&k)), 0, 0, 0])
                }
                GET_ENTITY_COORDS => {
                    let k = self.key_of_cells(args[0], args[1]);
                    let p = self.coords.get(&k).copied().unwrap_or([0.0; 3]);
                    Some(pack_ret(p))
                }
                cs::K_GET_WANTED_SCORE => {
                    let k = self.key_of_cells(args[0], args[1]);
                    match self.wanted.get(&k).copied().unwrap_or(Some(0)) {
                        Some(score) => Some([score as u32 as u64, 0, 0, 0]),
                        None => None,
                    }
                }
                cs::K_IS_VEH_ALARM_ACTIVE => {
                    let k = self.key_of_cells(args[0], args[1]);
                    match self.alarm_active.get(&k).copied().unwrap_or(Some(false)) {
                        Some(on) => Some([u64::from(on), 0, 0, 0]),
                        None => None,
                    }
                }
                cs::K_SET_VEH_ALARM => {
                    let k = self.key_of_cells(args[0], args[1]);
                    let on = args[2] != 0;
                    self.set_alarm_calls.push((k, on));
                    if self.set_alarm_fail.contains(&k) {
                        None
                    } else {
                        Some([0; 4])
                    }
                }
                _ => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.cells_of(key)
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
            self.key_of_cells(a, b)
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn remotes(&mut self) -> Vec<(u16, cs::Remote)> {
            self.remotes.iter().map(|(&net, &rm)| (net, rm)).collect()
        }

        fn my_vehicles(&mut self) -> Vec<cs::MyVehicle> {
            self.vehicles.clone()
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
            self.nodes.push((net, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn event(ckind: u8, loc: u32, pos: [f32; 3], st: u8, me: u16) -> Vec<u8> {
        let mut b = vec![0u8; 20];
        b[0] = ckind;
        b[1..5].copy_from_slice(&loc.to_le_bytes());
        for i in 0..3 {
            b[5 + 4 * i..9 + 4 * i].copy_from_slice(&pos[i].to_le_bytes());
        }
        b[17] = st;
        b[18..20].copy_from_slice(&me.to_le_bytes());
        b
    }

    fn wanted_node(stars: u8, score: u32, pos: [f32; 3], flags: u8) -> Vec<u8> {
        let mut d = vec![0u8; 18];
        d[0] = stars;
        d[1..5].copy_from_slice(&score.to_le_bytes());
        for i in 0..3 {
            d[5 + 4 * i..9 + 4 * i].copy_from_slice(&pos[i].to_le_bytes());
        }
        d[17] = flags;
        d
    }

    fn step_mock(b: &mut Mock, st: &mut cs::State, me: u64, now: u64) {
        let mut h = Host::new(b);
        st.step(&mut h, me, now);
    }

    #[test]
    fn backend_native_methods_map_entities_and_guarded_faults() {
        let mut b = Mock::new();
        b.add_entity(5, 0x50, 0x51);
        b.exists.insert(5);
        b.coords.insert(5, [1.5, 2.5, 3.5]);
        b.wanted.insert(5, Some(250));
        b.alarm_active.insert(5, Some(true));

        assert_eq!(b.player_ped_id(), 1);
        assert!(b.ped_valid(1));
        assert!(!b.ped_valid(0));
        assert!(b.entity_exists(5));
        assert!(!b.entity_exists(0));
        assert_eq!(b.entity_coords(5), [1.5, 2.5, 3.5]);
        assert_eq!(b.entity_coords(0), [0.0; 3]);
        assert_eq!(b.get_wanted_score(5), Some(250));
        assert_eq!(b.get_wanted_score(0), None);
        assert_eq!(b.is_veh_alarm_active(5), Some(true));
        assert_eq!(b.is_veh_alarm_active(0), None);
        assert!(b.set_veh_alarm(5, true));
        assert!(!b.set_veh_alarm(0, true));

        b.wanted.insert(5, None);
        b.alarm_active.insert(5, None);
        b.set_alarm_fail.insert(5);
        assert_eq!(b.get_wanted_score(5), None);
        assert_eq!(b.is_veh_alarm_active(5), None);
        assert!(!b.set_veh_alarm(5, false));
        assert_eq!(b.set_alarm_calls, vec![(5, true), (5, false)]);

        let calls = b.native_calls;
        assert!(calls.contains(&(PLAYER_PED_ID, vec![])));
        assert!(calls.contains(&(DOES_ENTITY_EXIST, vec![0x50, 0x51])));
        assert!(calls.contains(&(GET_ENTITY_COORDS, vec![0x50, 0x51, 0])));
        assert!(calls.contains(&(cs::K_GET_WANTED_SCORE, vec![0x50, 0x51])));
        assert!(calls.contains(&(cs::K_IS_VEH_ALARM_ACTIVE, vec![0x50, 0x51])));
        assert!(calls.contains(&(cs::K_SET_VEH_ALARM, vec![0x50, 0x51, 1])));
        assert!(calls.contains(&(cs::K_SET_VEH_ALARM, vec![0x50, 0x51, 0])));
        assert!(!calls
            .iter()
            .any(|(id, args)| *id == DOES_ENTITY_EXIST && args[0] == 0 && args[1] == 0));
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 9;
        b.add_entity(7, 0x70, 0x71);
        b.exists.insert(7);
        b.coords.insert(7, [4.0, 5.0, 6.0]);
        b.wanted.insert(7, Some(320));
        b.alarm_active.insert(7, Some(true));
        b.remotes.insert(
            3,
            cs::Remote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                ped: 7,
            },
        );
        b.vehicles.push(cs::MyVehicle { net: 5, veh: 7 });
        {
            let mut h = Host::new(&mut b);
            assert_eq!(cs::Host::my_id(&mut h), 9);
            cs::Host::log(&mut h, "line".to_string());
            cs::Host::send_blob(&mut h, 47, vec![1, 2]);
            cs::Host::push_node(&mut h, 9, cs::NODE_WANTED, vec![3, 4]);
            assert!(cs::Host::ped_valid(&mut h, 7));
            assert!(!cs::Host::ped_valid(&mut h, 0));
            assert!(cs::Host::entity_exists(&mut h, 7));
            assert_eq!(cs::Host::entity_coords(&mut h, 7), [4.0, 5.0, 6.0]);
            assert_eq!(cs::Host::get_wanted_score(&mut h, 7), Some(320));
            assert_eq!(cs::Host::is_veh_alarm_active(&mut h, 7), Some(true));
            assert!(cs::Host::set_veh_alarm(&mut h, 7, true));
            assert_eq!(
                cs::Host::remotes(&mut h),
                vec![(
                    3,
                    cs::Remote {
                        kind: wire::ENTITY_VEHICLE,
                        spawned: true,
                        ped: 7,
                    }
                )]
            );
            assert_eq!(
                cs::Host::my_vehicles(&mut h),
                vec![cs::MyVehicle { net: 5, veh: 7 }]
            );
        }
        assert_eq!(b.logs, vec!["line"]);
        assert_eq!(b.blobs, vec![(47, vec![1, 2])]);
        assert_eq!(b.nodes, vec![(9, cs::NODE_WANTED, vec![3, 4])]);
        assert_eq!(b.set_alarm_calls, vec![(7, true)]);
    }

    #[test]
    fn hello_resets_and_sends_hello_crime_blob() {
        let mut b = Mock::new();
        let mut st = cs::State::new();
        st.active = true;
        st.sent_score = 12;
        st.wanted_tx = 4;
        st.remote_wanted.insert(9, cs::WantedInfo::default());
        st.crime_states.insert(1, 2);
        st.alarm_sent.insert(3);
        {
            let mut h = Host::new(&mut b);
            st.hello(&mut h);
        }
        assert!(!st.active);
        assert_eq!(st.sent_score, 0);
        assert!(st.remote_wanted.is_empty());
        assert!(st.crime_states.is_empty());
        assert!(st.alarm_sent.is_empty());
        assert_eq!(st.wanted_tx, 4);
        assert_eq!(b.blobs, vec![(cs::KIND_HELLO_CRIME, Vec::new())]);
    }

    #[test]
    fn receive_hello_and_crime_events_apply_nearby_alarms() {
        let mut b = Mock::new();
        b.add_entity(40, 0x40, 0x41);
        b.add_entity(41, 0x42, 0x43);
        b.add_entity(44, 0x44, 0x45);
        b.add_entity(45, 0x46, 0x47);
        b.exists.extend([40, 41, 44, 45]);
        b.coords.insert(40, [2.0, 2.0, 3.0]);
        b.coords.insert(41, [2.0, 2.0, 3.0]);
        b.coords.insert(44, [1.0, 2.0, 3.0]);
        b.coords.insert(45, [10.0, 2.0, 3.0]);
        b.remotes.insert(
            7,
            cs::Remote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                ped: 40,
            },
        );
        b.remotes.insert(
            8,
            cs::Remote {
                kind: wire::ENTITY_PLAYER,
                spawned: true,
                ped: 41,
            },
        );
        b.remotes.insert(
            9,
            cs::Remote {
                kind: wire::ENTITY_VEHICLE,
                spawned: false,
                ped: 41,
            },
        );
        b.remotes.insert(
            10,
            cs::Remote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                ped: 44,
            },
        );
        b.remotes.insert(
            11,
            cs::Remote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                ped: 45,
            },
        );
        b.remotes.insert(
            12,
            cs::Remote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                ped: 46,
            },
        );
        let mut st = cs::State::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_blob(&mut h, cs::KIND_HELLO_CRIME, &[]));
        }
        assert!(st.active);
        assert_eq!(b.logs, vec!["crime: server syncs wanted/crime/alarms"]);
        {
            let mut h = Host::new(&mut b);
            assert!(!st.on_blob(&mut h, cs::KIND_CRIME_EVENT, &[0; 19]));
        }
        assert!(st.crime_states.is_empty());
        assert_eq!(st.events_rx, 0);

        let ev = event(cs::CRIME_ALARM, 0x0102_0304, [1.0, 2.0, 3.0], 1, 5);
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_blob(&mut h, cs::KIND_CRIME_EVENT, &ev));
        }
        assert_eq!(st.crime_states.get(&0x0102_0304), Some(&1));
        assert_eq!(st.events_rx, 1);
        assert_eq!(b.set_alarm_calls, vec![(40, true), (44, true)]);
        assert_eq!(st.alarms_applied, 2);

        b.set_alarm_calls.clear();
        b.set_alarm_fail.insert(40);
        let ev0 = event(cs::CRIME_ALARM, 0x0202_0304, [1.0, 2.0, 3.0], 0, 5);
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_blob(&mut h, cs::KIND_CRIME_EVENT, &ev0));
        }
        assert_eq!(b.set_alarm_calls, vec![(40, false), (44, false)]);
        assert_eq!(st.alarms_applied, 3);
        assert_eq!(st.crime_states.get(&0x0202_0304), Some(&0));
        assert_eq!(st.events_rx, 2);

        b.set_alarm_calls.clear();
        let ev_other = event(cs::CRIME_REGISTER_LOOTED, 7, [1.0, 2.0, 3.0], 1, 5);
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_blob(&mut h, cs::KIND_CRIME_EVENT, &ev_other));
        }
        assert!(b.set_alarm_calls.is_empty());
        assert_eq!(st.crime_states.get(&7), Some(&1));
        assert_eq!(st.events_rx, 3);
    }

    #[test]
    fn on_wanted_node_parses_and_ignores_short() {
        let mut st = cs::State::new();
        st.on_wanted_node(9, &[1, 2, 3]);
        assert!(st.remote_wanted.is_empty());
        assert_eq!(st.wanted_rx, 0);
        let d = wanted_node(3, 456, [1.0, 2.0, 3.0], 2);
        st.on_wanted_node(9, &d);
        assert_eq!(st.wanted_rx, 1);
        assert_eq!(
            st.remote_wanted.get(&9),
            Some(&cs::WantedInfo {
                stars: 3,
                score: 456,
                pos: [1.0, 2.0, 3.0],
                flags: 2,
            })
        );
    }

    #[test]
    fn report_crime_gates_and_writes_me_id_tail() {
        let mut b = Mock::new();
        let mut st = cs::State::new();
        {
            let mut h = Host::new(&mut b);
            st.report_crime(&mut h, cs::CRIME_ROBBERY_PROGRESS, 0x0102_0304, 1.0, 2.0, 3.0, 2);
        }
        assert!(b.blobs.is_empty());
        assert_eq!(st.events_tx, 0);

        st.active = true;
        b.id = -1;
        {
            let mut h = Host::new(&mut b);
            st.report_crime(&mut h, cs::CRIME_ALARM, 9, 0.0, 0.0, 0.0, 1);
        }
        assert!(b.blobs.is_empty());

        b.id = 0x1_2345;
        {
            let mut h = Host::new(&mut b);
            st.report_crime(&mut h, cs::CRIME_ROBBERY_PROGRESS, 0x0102_0304, 1.0, 2.0, 3.0, 2);
        }
        assert_eq!(st.events_tx, 1);
        assert_eq!(b.blobs.len(), 1);
        let (kind, body) = &b.blobs[0];
        assert_eq!(*kind, cs::KIND_CRIME_EVENT);
        assert_eq!(body.len(), 20);
        assert_eq!(body[0], cs::CRIME_ROBBERY_PROGRESS);
        assert_eq!(u32::from_le_bytes(body[1..5].try_into().unwrap()), 0x0102_0304);
        assert_eq!(f32::from_le_bytes(body[5..9].try_into().unwrap()), 1.0);
        assert_eq!(f32::from_le_bytes(body[9..13].try_into().unwrap()), 2.0);
        assert_eq!(f32::from_le_bytes(body[13..17].try_into().unwrap()), 3.0);
        assert_eq!(body[17], 2);
        assert_eq!(u16::from_le_bytes([body[18], body[19]]), 0x2345);
    }

    #[test]
    fn step_wanted_score_pushes_nodes_on_change_only() {
        let mut b = Mock::new();
        b.id = 0x1_0007;
        b.add_entity(100, 0x100, 0x101);
        b.coords.insert(100, [1.0, 2.0, 3.0]);
        let mut st = cs::State::new();
        st.active = true;
        let mut now = 500;
        step_mock(&mut b, &mut st, 100, now);
        assert!(b.nodes.is_empty());
        assert_eq!(st.wanted_tx, 0);
        assert_eq!(st.sent_score, 0);

        for (score, stars) in [
            (99, 1u8),
            (100, 2),
            (299, 2),
            (300, 3),
            (599, 3),
            (600, 4),
            (999, 4),
            (1000, 5),
            (5000, 5),
            (0, 0),
            (-42, 0),
        ] {
            b.wanted.insert(100, Some(score));
            now += 500;
            let before = st.wanted_tx;
            step_mock(&mut b, &mut st, 100, now);
            let u = if score > 0 { score as u32 } else { 0 };
            assert_eq!(st.sent_score, u);
            if before == st.wanted_tx {
                continue;
            }
            assert_eq!(st.wanted_tx, before + 1);
            let (net, node, d) = b.nodes.last().unwrap();
            assert_eq!(*net, 7);
            assert_eq!(*node, cs::NODE_WANTED);
            assert_eq!(d.len(), 18);
            assert_eq!(d[0], stars);
            assert_eq!(u32::from_le_bytes(d[1..5].try_into().unwrap()), u);
            assert_eq!(f32::from_le_bytes(d[5..9].try_into().unwrap()), 1.0);
            assert_eq!(f32::from_le_bytes(d[9..13].try_into().unwrap()), 2.0);
            assert_eq!(f32::from_le_bytes(d[13..17].try_into().unwrap()), 3.0);
            assert_eq!(d[17], 0);
        }
        assert_eq!(st.wanted_tx, 10);
        let count = b.nodes.len();
        now += 500;
        step_mock(&mut b, &mut st, 100, now);
        assert_eq!(b.nodes.len(), count);
        assert_eq!(st.wanted_tx, 10);

        now += 100;
        step_mock(&mut b, &mut st, 100, now);
        let calls = b
            .native_calls
            .iter()
            .filter(|(id, _)| *id == cs::K_GET_WANTED_SCORE)
            .count();
        now += 400;
        step_mock(&mut b, &mut st, 100, now);
        let after = b
            .native_calls
            .iter()
            .filter(|(id, _)| *id == cs::K_GET_WANTED_SCORE)
            .count();
        assert_eq!(after, calls + 1);
    }

    #[test]
    fn step_wanted_fault_latches_broken_and_skips_alarms() {
        let mut b = Mock::new();
        b.id = 5;
        b.add_entity(100, 0x100, 0x101);
        b.wanted.insert(100, None);
        b.add_entity(900, 0x900, 0x901);
        b.exists.insert(900);
        b.alarm_active.insert(900, Some(true));
        b.coords.insert(900, [4.0, 5.0, 6.0]);
        b.vehicles.push(cs::MyVehicle { net: 9, veh: 900 });
        let mut st = cs::State::new();
        st.active = true;
        st.wanted_tx = 1;
        st.sum_at = 1000;
        step_mock(&mut b, &mut st, 100, 61_000);
        assert!(st.broken);
        assert_eq!(
            b.logs,
            vec![
                "crime: wanted tx 1 rx 0, events tx 0 rx 0, alarms 0".to_string(),
                "crime: off: GET_WANTED_SCORE failed (guarded)".to_string(),
            ]
        );
        assert!(b.nodes.is_empty());
        assert!(b.blobs.is_empty());
        assert!(b.set_alarm_calls.is_empty());
        assert_eq!(st.step_at, 61_000);
        assert_eq!(st.sent_score, 0);

        b.logs.clear();
        let calls = b
            .native_calls
            .iter()
            .filter(|(id, _)| *id == cs::K_GET_WANTED_SCORE)
            .count();
        step_mock(&mut b, &mut st, 100, 61_500);
        assert!(b.logs.is_empty());
        assert_eq!(
            b.native_calls
                .iter()
                .filter(|(id, _)| *id == cs::K_GET_WANTED_SCORE)
                .count(),
            calls
        );
    }

    #[test]
    fn step_alarm_changes_report_high_bit_loc_and_faults_skip() {
        let mut b = Mock::new();
        b.id = 0x10005;
        b.add_entity(100, 0x100, 0x101);
        b.wanted.insert(100, Some(0));
        b.coords.insert(100, [0.0; 3]);
        b.add_entity(899, 0x899, 0x89A);
        b.add_entity(900, 0x900, 0x901);
        b.add_entity(901, 0x901, 0x902);
        b.exists.extend([899, 900, 901]);
        b.coords.insert(900, [4.0, 5.0, 6.0]);
        b.alarm_active.insert(900, Some(false));
        b.alarm_active.insert(901, None);
        b.vehicles = vec![
            cs::MyVehicle { net: 0, veh: 899 },
            cs::MyVehicle { net: 8, veh: 898 },
            cs::MyVehicle { net: 10, veh: 900 },
            cs::MyVehicle { net: 11, veh: 901 },
        ];
        let mut st = cs::State::new();
        st.active = true;
        step_mock(&mut b, &mut st, 100, 500);
        assert!(b.blobs.is_empty());
        assert_eq!(st.events_tx, 0);
        assert!(b
            .native_calls
            .iter()
            .any(|(id, args)| *id == cs::K_IS_VEH_ALARM_ACTIVE && args[0] == 0x900));
        assert!(!b
            .native_calls
            .iter()
            .any(|(id, args)| *id == cs::K_IS_VEH_ALARM_ACTIVE && args[0] == 0x899));

        b.alarm_active.insert(900, Some(true));
        step_mock(&mut b, &mut st, 100, 1000);
        assert!(st.alarm_sent.contains(&10));
        assert_eq!(st.events_tx, 1);
        assert_eq!(b.blobs.len(), 1);
        let (kind, body) = &b.blobs[0];
        assert_eq!(*kind, cs::KIND_CRIME_EVENT);
        assert_eq!(body[0], cs::CRIME_ALARM);
        assert_eq!(
            u32::from_le_bytes(body[1..5].try_into().unwrap()),
            10u32 | 0xA1A0_0000
        );
        assert_eq!(f32::from_le_bytes(body[5..9].try_into().unwrap()), 4.0);
        assert_eq!(f32::from_le_bytes(body[9..13].try_into().unwrap()), 5.0);
        assert_eq!(f32::from_le_bytes(body[13..17].try_into().unwrap()), 6.0);
        assert_eq!(body[17], 1);
        assert_eq!(u16::from_le_bytes([body[18], body[19]]), 5);

        step_mock(&mut b, &mut st, 100, 1500);
        assert_eq!(st.events_tx, 1);
        assert_eq!(b.blobs.len(), 1);
        assert!(st.alarm_sent.contains(&10));

        b.alarm_active.insert(900, Some(false));
        step_mock(&mut b, &mut st, 100, 2000);
        assert!(!st.alarm_sent.contains(&10));
        assert_eq!(st.events_tx, 2);
        assert_eq!(
            u32::from_le_bytes(b.blobs[1].1[1..5].try_into().unwrap()),
            10u32 | 0xA1A0_0000
        );
        assert_eq!(b.blobs[1].1[17], 0);

        b.alarm_active.insert(900, Some(true));
        step_mock(&mut b, &mut st, 100, 2500);
        assert!(st.alarm_sent.contains(&10));
        assert_eq!(st.events_tx, 3);
        assert_eq!(b.blobs[2].1[17], 1);
    }

    #[test]
    fn step_summarises_counters_at_sixty_seconds() {
        let mut b = Mock::new();
        b.id = 5;
        b.add_entity(100, 0x100, 0x101);
        let mut st = cs::State::new();
        st.active = true;
        st.sum_at = 1000;
        st.step_at = 61_000;
        st.wanted_tx = 2;
        st.wanted_rx = 3;
        st.events_tx = 4;
        st.events_rx = 5;
        st.alarms_applied = 6;
        step_mock(&mut b, &mut st, 100, 61_000);
        assert_eq!(st.sum_at, 61_000);
        assert_eq!(
            b.logs,
            vec!["crime: wanted tx 2 rx 3, events tx 4 rx 5, alarms 6".to_string()]
        );
        assert!(b.nodes.is_empty());
        assert_eq!(
            (st.wanted_tx, st.wanted_rx, st.events_tx, st.events_rx, st.alarms_applied),
            (2, 3, 4, 5, 6)
        );

        b.logs.clear();
        st.step_at = 121_500;
        step_mock(&mut b, &mut st, 100, 121_500);
        assert_eq!(st.sum_at, 121_500);
        assert_eq!(b.logs.len(), 1);

        b.logs.clear();
        st.wanted_tx = 0;
        st.wanted_rx = 0;
        st.events_tx = 0;
        st.events_rx = 0;
        st.alarms_applied = 0;
        st.step_at = 181_500;
        step_mock(&mut b, &mut st, 100, 181_500);
        assert!(b.logs.is_empty());
        assert_eq!(st.sum_at, 181_500);

        let mut b = Mock::new();
        b.add_entity(100, 0x100, 0x101);
        let mut st = cs::State::new();
        st.active = true;
        st.sum_at = 0;
        st.wanted_tx = 7;
        st.step_at = 100;
        step_mock(&mut b, &mut st, 100, 60_000);
        assert!(b.logs.is_empty());
        assert_eq!(st.sum_at, 60_000);
    }

    #[test]
    fn global_reset_keeps_counters_and_clears_active_state() {
        let _guard = lock_tests();
        reset_for_tests();
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = cs::State::new();
            state.active = true;
            state.sent_score = 5;
            state.remote_wanted.insert(9, cs::WantedInfo::default());
            state.crime_states.insert(1, 2);
            state.alarm_sent.insert(3);
            state.wanted_tx = 7;
            *guard = Some(state);
        }
        reset();
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert!(!state.active);
            assert_eq!(state.sent_score, 0);
            assert!(state.remote_wanted.is_empty());
            assert!(state.crime_states.is_empty());
            assert!(state.alarm_sent.is_empty());
            assert_eq!(state.wanted_tx, 7);
        }
        assert_eq!(crime_count(), 0);
        assert!(!wanted_on());
        assert!(!alarm_on());
        assert!(!robbery_on());
        reset_for_tests();
    }
}
