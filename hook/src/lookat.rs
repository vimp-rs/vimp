use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use vimp_client::lookat as la;
use vimp_client::scripts::env::Entity as EnvEntity;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const IS_PLAYER_FREE_AIMING: u64 = 0xB41E_3162_6C90_6982;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const GET_FINAL_RENDERED_CAM_COORD: u64 = 0x13D4_BE90_ACAD_1FDA;
const GET_FINAL_RENDERED_CAM_ROT: u64 = 0x7A22_D935_9FD9_7A42;
const SET_IK_TARGET: u64 = 0x9031_1326_3CD8_863E;

fn cells_valid(a: u64, b: u64) -> bool {
    a != 0 || b != 0
}

fn unpack_vec(ret: &[u64; 4]) -> [f32; 3] {
    [
        f32::from_bits(ret[0] as u32),
        f32::from_bits((ret[0] >> 32) as u32),
        f32::from_bits(ret[1] as u32),
    ]
}

fn vec_arg(p: [f32; 3]) -> [u64; 2] {
    [
        u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
        u64::from(p[2].to_bits()),
    ]
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn look_sync(&mut self) -> bool;
    fn remote(&mut self, id: u16) -> Option<la::Remote>;

    fn native_bool(&mut self, id: u64, args: &[u64]) -> bool {
        self.call_native(id, args).is_some_and(|r| r[0] != 0)
    }

    fn player_ped(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(DOES_ENTITY_EXIST, &[a, b])
    }

    fn entity_dead(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_ENTITY_DEAD, &[a, b])
    }

    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
    }

    fn ped_ragdoll(&mut self, ped: u64) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_PED_RAGDOLL, &[a, b])
    }

    fn player_free_aiming(&mut self) -> bool {
        let Some(idx) = self.call_native(GET_PLAYER_INDEX, &[]) else {
            return false;
        };
        let player = idx[0] & 0xFFFF_FFFF;
        self.native_bool(IS_PLAYER_FREE_AIMING, &[player])
    }

    fn aim_point(&mut self) -> [f32; 3] {
        let Some(cam) = self.call_native(GET_FINAL_RENDERED_CAM_COORD, &[]) else {
            return [f32::NAN, 0.0, 0.0];
        };
        let Some(rot) = self.call_native(GET_FINAL_RENDERED_CAM_ROT, &[2]) else {
            return [f32::NAN, 0.0, 0.0];
        };
        let c = unpack_vec(&cam);
        let r = unpack_vec(&rot);
        let yaw = r[2];
        let pitch = r[0];
        [
            c[0] - yaw.sin() * pitch.cos() * 60.0,
            c[1] + yaw.cos() * pitch.cos() * 60.0,
            c[2] + pitch.sin() * 60.0,
        ]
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

    fn entity_heading(&mut self, entity: u64) -> f32 {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return 0.0;
        }
        match self.call_native(GET_ENTITY_HEADING, &[a, b]) {
            Some(ret) => f32::from_bits(ret[0] as u32),
            None => 0.0,
        }
    }

    fn set_ik_target(&mut self, ped: u64, part: i32, at: [f32; 3]) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        let v = vec_arg(at);
        let minus_one = (-1i32) as u32 as u64;
        self.call_native(
            SET_IK_TARGET,
            &[
                a,
                b,
                part as u32 as u64,
                0,
                0,
                minus_one,
                v[0],
                v[1],
                0,
                minus_one,
                minus_one,
            ],
        )
        .is_some()
    }

    fn push_node(&mut self, from: u16, node: u8, data: &[u8]) {
        crate::session::push_node(from, node, data);
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
    }
}

static LOOK_SYNC: AtomicBool = AtomicBool::new(true);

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

    fn look_sync(&mut self) -> bool {
        LOOK_SYNC.load(Ordering::Relaxed)
    }

    fn remote(&mut self, id: u16) -> Option<la::Remote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        let rm = state.remotes.get(&id)?;
        Some(la::Remote {
            kind: rm.spawn.kind,
            spawned: rm.spawn.spawned,
            stale: rm.spawn.stale,
            ped: rm.spawn.ped,
            dead: false,
            veh_net: state.remote_veh_net.get(&id).copied().unwrap_or(0) != 0,
            aiming: false,
        })
    }
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    pub fn player_ped(&mut self) -> u64 {
        self.backend.player_ped()
    }
}

impl<B: Backend> la::Host for Host<'_, B> {
    fn look_sync(&mut self) -> bool {
        self.backend.look_sync()
    }

    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        self.backend.entity_exists(entity)
    }

    fn entity_dead(&mut self, entity: u64) -> bool {
        self.backend.entity_dead(entity)
    }

    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
        self.backend.ped_in_any_vehicle(ped)
    }

    fn ped_ragdoll(&mut self, ped: u64) -> bool {
        self.backend.ped_ragdoll(ped)
    }

    fn player_free_aiming(&mut self) -> bool {
        self.backend.player_free_aiming()
    }

    fn aim_point(&mut self) -> [f32; 3] {
        self.backend.aim_point()
    }

    fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
        self.backend.entity_coords(entity)
    }

    fn entity_heading(&mut self, entity: u64) -> f32 {
        self.backend.entity_heading(entity)
    }

    fn push_node(&mut self, from: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(from, node, &data);
    }

    fn remote(&mut self, id: u16) -> Option<la::Remote> {
        self.backend.remote(id)
    }

    fn set_ik_target(&mut self, ped: u64, part: i32, at: [f32; 3]) -> bool {
        self.backend.set_ik_target(ped, part, at)
    }

    fn log(&mut self, line: &str) {
        self.backend.log(line);
    }
}

static STATE: Mutex<Option<la::State>> = Mutex::new(None);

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

pub fn configure(on: bool) {
    LOOK_SYNC.store(on, Ordering::Relaxed);
}

fn with_state<R>(f: impl FnOnce(&mut la::State, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(la::State::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn step(now: u64) {
    with_state(|state, host| {
        let me = host.player_ped();
        state.step(host, me, now);
    });
}

pub fn on_node(from: u16, node: u8, data: &[u8]) -> bool {
    with_state(|state, host| state.on_node(host, from, node, data))
}

pub fn hello() {
    with_state(|state, _| state.hello());
}

pub fn reset() {
    with_state(|state, _| state.hello());
}

pub fn ik_broken() -> bool {
    with_state(|state, _| state.ik_broken)
}

pub fn theirs_count() -> usize {
    with_state(|state, _| state.theirs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_client::look;
    use vimp_client::lookat::{Host as _, Remote};

    struct Mock {
        calls: Vec<(u64, Vec<u64>)>,
        native: BTreeMap<u64, Option<[u64; 4]>>,
        cells: BTreeMap<u64, (u64, u64)>,
        keys: BTreeMap<(u64, u64), u64>,
        id: i32,
        sync: bool,
        missing: Vec<u64>,
        remotes: BTreeMap<u16, Remote>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                calls: Vec::new(),
                native: BTreeMap::new(),
                cells: BTreeMap::new(),
                keys: BTreeMap::new(),
                id: 7,
                sync: true,
                missing: Vec::new(),
                remotes: BTreeMap::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn add(&mut self, key: u64, base: u64) {
            let cells = (base, base + 1);
            self.cells.insert(key, cells);
            self.keys.insert(cells, key);
        }

        fn set(&mut self, id: u64, ret: Option<[u64; 4]>) {
            self.native.insert(id, ret);
        }

        fn count(&self, id: u64) -> usize {
            self.calls.iter().filter(|(c, _)| *c == id).count()
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            match self.native.get(&id) {
                Some(v) => *v,
                None => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            if key == 0 {
                return (0, 0);
            }
            self.cells.get(&key).copied().unwrap_or((0, 0))
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
            if a == 0 && b == 0 {
                return 0;
            }
            self.keys.get(&(a, b)).copied().unwrap_or(0)
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn look_sync(&mut self) -> bool {
            self.sync
        }

        fn entity_exists(&mut self, entity: u64) -> bool {
            if self.missing.contains(&entity) {
                return false;
            }
            let (a, b) = self.entity_of(entity);
            if !cells_valid(a, b) {
                return false;
            }
            self.native_bool(DOES_ENTITY_EXIST, &[a, b])
        }

        fn remote(&mut self, id: u16) -> Option<Remote> {
            self.remotes.get(&id).copied()
        }

        fn push_node(&mut self, from: u16, node: u8, data: &[u8]) {
            self.nodes.push((from, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    fn pack(p: [f32; 3]) -> [u64; 4] {
        [
            u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32),
            u64::from(p[2].to_bits()),
            0,
            0,
        ]
    }

    fn player(ped: u64) -> Remote {
        Remote {
            kind: lookat_kind(),
            spawned: true,
            stale: false,
            ped,
            dead: false,
            veh_net: false,
            aiming: false,
        }
    }

    fn lookat_kind() -> u8 {
        vimp_client::lookat::ENTITY_PLAYER
    }

    #[test]
    fn default_backend_maps_natives_faults_and_aim_math() {
        let mut b = Mock::new();
        b.add(10, 0x10);
        b.add(20, 0x20);
        b.set(PLAYER_PED_ID, Some([0x10, 0x11, 0, 0]));
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(IS_PED_IN_ANY_VEHICLE, Some([1, 0, 0, 0]));
        b.set(IS_PED_RAGDOLL, Some([1, 0, 0, 0]));
        b.set(GET_ENTITY_COORDS, Some(pack([1.5, -2.5, 3.25])));
        b.set(GET_ENTITY_HEADING, Some([u64::from(90.0f32.to_bits()), 0, 0, 0]));
        b.set(GET_PLAYER_INDEX, Some([0x1_0000_0003, 0, 0, 0]));
        b.set(IS_PLAYER_FREE_AIMING, Some([1, 0, 0, 0]));
        let cam = [10.0f32, 20.0, 30.0];
        let rot = [0.25f32, 0.0, 1.0];
        b.set(GET_FINAL_RENDERED_CAM_COORD, Some(pack(cam)));
        b.set(GET_FINAL_RENDERED_CAM_ROT, Some(pack(rot)));
        b.set(SET_IK_TARGET, Some([0, 0, 0, 0]));

        assert_eq!(b.player_ped(), 10);
        assert_eq!(b.calls.last().unwrap().0, PLAYER_PED_ID);
        assert!(b.entity_exists(10));
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11]);
        assert!(!b.entity_exists(999));
        assert!(!b.entity_dead(10));
        assert!(!b.entity_dead(999));
        assert!(b.ped_in_any_vehicle(10));
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11, 0, 0, 0]);
        assert!(!b.ped_in_any_vehicle(999));
        assert!(b.ped_ragdoll(10));
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11]);
        assert!(!b.ped_ragdoll(999));
        assert!(b.player_free_aiming());
        assert_eq!(
            b.calls[b.calls.len() - 2],
            (GET_PLAYER_INDEX, vec![])
        );
        assert_eq!(
            b.calls.last().unwrap(),
            &(IS_PLAYER_FREE_AIMING, vec![3])
        );
        b.set(GET_PLAYER_INDEX, Some([0xFFFF_FFFF, 0, 0, 0]));
        assert!(b.player_free_aiming());
        assert_eq!(
            b.calls.last().unwrap().1,
            vec![0xFFFF_FFFFu64]
        );
        b.set(IS_PLAYER_FREE_AIMING, Some([0, 0, 0, 0]));
        assert!(!b.player_free_aiming());
        b.set(GET_PLAYER_INDEX, None);
        assert!(!b.player_free_aiming());

        assert_eq!(b.entity_coords(10), [1.5, -2.5, 3.25]);
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11, 0]);
        assert_eq!(b.entity_coords(999), [0.0; 3]);
        assert_eq!(b.entity_heading(10), 90.0);
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11]);
        assert_eq!(b.entity_heading(999), 0.0);

        let yaw = rot[2];
        let pitch = rot[0];
        let want = [
            cam[0] - yaw.sin() * pitch.cos() * 60.0,
            cam[1] + yaw.cos() * pitch.cos() * 60.0,
            cam[2] + pitch.sin() * 60.0,
        ];
        assert_eq!(b.aim_point(), want);
        assert_eq!(
            b.calls[b.calls.len() - 2],
            (GET_FINAL_RENDERED_CAM_COORD, vec![])
        );
        assert_eq!(
            b.calls.last().unwrap(),
            &(GET_FINAL_RENDERED_CAM_ROT, vec![2])
        );
        b.set(GET_FINAL_RENDERED_CAM_COORD, None);
        assert!(b.aim_point()[0].is_nan());
        b.set(GET_FINAL_RENDERED_CAM_COORD, Some(pack(cam)));
        b.set(GET_FINAL_RENDERED_CAM_ROT, None);
        assert!(b.aim_point()[0].is_nan());

        let at = [1.25, -2.5, 60.75];
        assert!(b.set_ik_target(10, look::IK_HEAD, at));
        let v = vec_arg(at);
        let m1 = (-1i32) as u32 as u64;
        assert_eq!(
            b.calls.last().unwrap(),
            &(
                SET_IK_TARGET,
                vec![0x10, 0x11, 1, 0, 0, m1, v[0], v[1], 0, m1, m1]
            )
        );
        b.set(SET_IK_TARGET, None);
        assert!(!b.set_ik_target(10, look::IK_HEAD, at));
        assert!(!b.set_ik_target(999, look::IK_HEAD, at));
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.add(10, 0x10);
        b.set(PLAYER_PED_ID, Some([0x10, 0x11, 0, 0]));
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(GET_ENTITY_COORDS, Some(pack([1.0, 2.0, 3.0])));
        b.set(GET_ENTITY_HEADING, Some([u64::from(45.0f32.to_bits()), 0, 0, 0]));
        b.set(GET_FINAL_RENDERED_CAM_COORD, Some(pack([4.0, 5.0, 6.0])));
        b.set(GET_FINAL_RENDERED_CAM_ROT, Some(pack([0.0, 0.0, 0.0])));
        b.set(SET_IK_TARGET, Some([0, 0, 0, 0]));
        b.remotes.insert(3, player(30));
        {
            let mut h = Host::new(&mut b);
            assert_eq!(h.player_ped(), 10);
            assert_eq!(la::Host::look_sync(&mut h), true);
            assert_eq!(la::Host::my_id(&mut h), 7);
            assert!(h.entity_exists(10));
            assert!(!h.entity_dead(10));
            assert!(!h.ped_in_any_vehicle(10));
            assert!(!h.ped_ragdoll(10));
            assert!(!h.player_free_aiming());
            assert_eq!(h.entity_coords(10), [1.0, 2.0, 3.0]);
            assert_eq!(h.entity_heading(10), 45.0);
            let at = [4.0, 5.0, 6.0];
            assert!(h.set_ik_target(10, look::IK_HEAD, at));
            h.push_node(7, look::NODE_LOOK, look::write(true, at));
            assert_eq!(h.remote(3), Some(player(30)));
            assert_eq!(h.remote(99), None);
            h.log("line");
        }
        assert_eq!(b.nodes, vec![(7, look::NODE_LOOK, look::write(true, [4.0, 5.0, 6.0]))]);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.count(GET_ENTITY_COORDS), 1);
        assert_eq!(b.count(GET_ENTITY_HEADING), 1);
        assert_eq!(b.count(SET_IK_TARGET), 1);
        assert_eq!(b.aim_point(), [4.0, 5.0 + 60.0, 6.0]);
    }

    fn setup_ours(b: &mut Mock) {
        b.add(100, 0x100);
        b.id = 7;
        b.set(PLAYER_PED_ID, Some([0x100, 0x101, 0, 0]));
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(IS_PED_IN_ANY_VEHICLE, Some([0, 0, 0, 0]));
        b.set(IS_PED_RAGDOLL, Some([0, 0, 0, 0]));
        b.set(GET_PLAYER_INDEX, Some([1, 0, 0, 0]));
        b.set(IS_PLAYER_FREE_AIMING, Some([0, 0, 0, 0]));
        b.set(GET_ENTITY_COORDS, Some(pack([0.0, 0.0, 0.0])));
        b.set(GET_ENTITY_HEADING, Some([0u64, 0, 0, 0]));
        b.set(GET_FINAL_RENDERED_CAM_COORD, Some(pack([0.0, 0.0, 1.0])));
        b.set(GET_FINAL_RENDERED_CAM_ROT, Some(pack([0.0, 0.0, 0.0])));
    }

    #[test]
    fn state_ours_sends_look_nodes_and_uses_config_flag() {
        let mut b = Mock::new();
        setup_ours(&mut b);
        let mut st = la::State::new();
        {
            let mut h = Host::new(&mut b);
            st.ours(&mut h, 100, 1000);
            assert_eq!(h.backend.nodes.len(), 1);
            let (on, at) = look::read(&h.backend.nodes[0].2).unwrap();
            assert!(on);
            assert!((at[0] - 0.0).abs() < 0.001);
            assert!((at[1] - 60.0).abs() < 0.001);
            assert!((at[2] - 1.0).abs() < 0.001);
            assert_eq!(h.backend.nodes[0].0, 7);
            assert_eq!(h.backend.nodes[0].1, look::NODE_LOOK);
            assert!(h.backend.count(GET_PLAYER_INDEX) == 1);

            h.backend.sync = false;
            st.ours(&mut h, 100, 1200);
            assert_eq!(h.backend.nodes.len(), 2);
            assert_eq!(
                h.backend.nodes[1].2,
                look::write(false, [0.0; 3])
            );
            h.backend.sync = true;
            h.backend.native.insert(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
            st.ours(&mut h, 100, 1400);
            assert_eq!(h.backend.nodes.len(), 2);
            h.backend.native.insert(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
            h.backend.native.insert(IS_PED_RAGDOLL, Some([1, 0, 0, 0]));
            st.ours(&mut h, 100, 1600);
            assert_eq!(
                h.backend.nodes.last().unwrap().2,
                look::write(false, [0.0; 3])
            );
            h.backend.native.insert(IS_PED_RAGDOLL, Some([0, 0, 0, 0]));
            h.backend.nodes.clear();
            h.backend.logs.clear();
            st.hello();
            st.ours(&mut h, 100, 5000);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(
                h.backend.nodes[0].2,
                look::write(true, [0.0, 60.0, 1.0])
            );
        }
    }

    #[test]
    fn state_theirs_ik_gates_latch_and_remote_pruning() {
        let mut b = Mock::new();
        for key in [1001u64, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010] {
            b.add(key, key * 0x10);
        }
        let at = [10.0, 20.0, 30.0];
        let bytes = look::write(true, at);
        let mut st = la::State::new();
        {
            let mut h = Host::new(&mut b);
            for id in 1..=10u16 {
                assert!(st.on_node(&mut h, id, look::NODE_LOOK, &bytes));
            }
            assert_eq!(h.backend.logs.len(), 10);
            h.backend.logs.clear();
        }
        b.remotes.insert(1, player(1001));
        b.remotes.insert(3, player(1003));
        b.remotes.insert(4, player(1004));
        b.remotes.insert(5, player(1005));
        b.remotes.insert(6, player(1006));
        b.remotes.insert(7, player(1007));
        b.remotes.insert(8, player(1008));
        b.remotes.insert(9, player(1009));
        b.remotes.insert(
            10,
            Remote {
                kind: 3,
                ..player(1010)
            },
        );
        b.remotes.get_mut(&4).unwrap().aiming = true;
        b.remotes.get_mut(&5).unwrap().dead = true;
        b.remotes.get_mut(&6).unwrap().veh_net = true;
        b.remotes.get_mut(&7).unwrap().stale = true;
        b.remotes.get_mut(&8).unwrap().spawned = false;
        b.missing.push(1009);
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(SET_IK_TARGET, Some([0, 0, 0, 0]));
        {
            let mut h = Host::new(&mut b);
            st.theirs(&mut h);
            assert_eq!(h.backend.count(SET_IK_TARGET), 2);
            let v = vec_arg(at);
            let m1 = (-1i32) as u32 as u64;
            let ik: Vec<&(u64, Vec<u64>)> = h
                .backend
                .calls
                .iter()
                .filter(|(c, _)| *c == SET_IK_TARGET)
                .collect();
            assert_eq!(
                *ik[0],
                (
                    SET_IK_TARGET,
                    vec![0x3E90, 0x3E91, 1, 0, 0, m1, v[0], v[1], 0, m1, m1]
                )
            );
            assert_eq!(
                *ik[1],
                (
                    SET_IK_TARGET,
                    vec![0x3EB0, 0x3EB1, 1, 0, 0, m1, v[0], v[1], 0, m1, m1]
                )
            );
            assert!(!st.theirs.contains_key(&2));
            assert_eq!(st.theirs.len(), 9);
            assert!(!st.ik_broken);
            assert!(h.backend.logs.is_empty());

            h.backend.sync = false;
            h.backend.calls.clear();
            st.theirs(&mut h);
            assert_eq!(h.backend.count(SET_IK_TARGET), 0);

            h.backend.sync = true;
            h.backend.set(SET_IK_TARGET, None);
            st.theirs(&mut h);
            assert!(st.ik_broken);
            assert_eq!(
                h.backend.logs.iter().filter(|l| l.contains("SET_IK_TARGET faulted")).count(),
                1
            );
            assert_eq!(st.theirs.len(), 9);
            h.backend.calls.clear();
            st.theirs(&mut h);
            assert_eq!(h.backend.count(SET_IK_TARGET), 0);
            assert_eq!(
                h.backend.logs.iter().filter(|l| l.contains("SET_IK_TARGET faulted")).count(),
                1
            );

            h.backend.remotes.remove(&3);
            st.theirs(&mut h);
            assert_eq!(st.theirs.len(), 8);
            assert!(!st.theirs.contains_key(&3));
        }

        let mut b2 = Mock::new();
        b2.add(1001, 0x3E90);
        b2.set(DOES_ENTITY_EXIST, Some([0, 0, 0, 0]));
        b2.set(SET_IK_TARGET, Some([0, 0, 0, 0]));
        b2.remotes.insert(1, player(1001));
        let mut st2 = la::State::new();
        {
            let mut h = Host::new(&mut b2);
            assert!(st2.on_node(&mut h, 1, look::NODE_LOOK, &bytes));
            st2.theirs(&mut h);
            assert_eq!(h.backend.count(SET_IK_TARGET), 0);
            assert!(st2.theirs.contains_key(&1));
        }
    }

    #[test]
    fn state_on_node_logs_first_start_stop_and_hello() {
        let mut b = Mock::new();
        let mut st = la::State::new();
        {
            let mut h = Host::new(&mut b);
            assert!(!st.on_node(&mut h, 3, 99, &[]));
            assert!(st.theirs.is_empty());
            assert!(st.on_node(&mut h, 3, look::NODE_LOOK, &[1, 0]));
            assert!(st.theirs.is_empty());
            let at = [1.0, 60.0, 2.0];
            assert!(st.on_node(&mut h, 3, look::NODE_LOOK, &look::write(true, at)));
            assert!(st.theirs[&3].on);
            assert_eq!(st.theirs[&3].at, at);
            assert!(!st.theirs[&3].said);
            assert_eq!(
                h.backend.logs,
                vec!["look: player 3 looks where its camera points: its copy's head follows".to_string()]
            );
            assert!(st.on_node(&mut h, 3, look::NODE_LOOK, &look::write(true, [0.0, 60.0, 0.0])));
            assert_eq!(st.theirs[&3].at, [0.0, 60.0, 0.0]);
            assert_eq!(h.backend.logs.len(), 1);
            let off = look::write(false, [0.0; 3]);
            assert!(st.on_node(&mut h, 3, look::NODE_LOOK, &off));
            assert!(!st.theirs[&3].on);
            assert!(st.theirs[&3].said);
            assert_eq!(st.theirs[&3].at, [0.0, 60.0, 0.0]);
            assert_eq!(
                h.backend.logs.last().unwrap(),
                "look: player 3 looks ahead again"
            );
            assert!(st.on_node(&mut h, 3, look::NODE_LOOK, &look::write(true, at)));
            assert!(st.theirs[&3].said);
            assert!(st.on_node(&mut h, 3, look::NODE_LOOK, &off));
            assert_eq!(h.backend.logs.len(), 2);
            assert!(st.on_node(&mut h, 4, look::NODE_LOOK, &look::write(true, at)));
            assert_eq!(h.backend.logs.len(), 3);
        }
        st.sent.sent(true, [1.0, 60.0, 2.0], 1234);
        st.theirs.insert(9, la::Theirs::default());
        st.hello();
        assert_eq!(st.sent.sent_when, 0);
        assert!(!st.sent.sent_on);
        assert_eq!(st.theirs.len(), 3);
    }

    #[test]
    fn global_state_on_node_config_and_reset() {
        let _guard = lock_tests();
        reset_for_tests();
        configure(true);
        assert!(!on_node(3, 99, &[]));
        assert_eq!(theirs_count(), 0);
        assert!(on_node(3, look::NODE_LOOK, &[1, 0]));
        assert_eq!(theirs_count(), 0);
        let at = [2.0, 60.0, 3.0];
        assert!(on_node(3, look::NODE_LOOK, &look::write(true, at)));
        assert_eq!(theirs_count(), 1);
        assert!(!ik_broken());
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_mut().unwrap();
            assert_eq!(state.theirs[&3].at, at);
            state.sent.sent(true, at, 777);
            state.ik_broken = true;
        }
        reset();
        assert_eq!(theirs_count(), 1);
        assert!(ik_broken());
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert_eq!(state.sent.sent_when, 0);
            assert!(!state.sent.sent_on);
        }
        configure(false);
        assert!(!look_sync_flag_for_tests());
        configure(true);
        assert!(look_sync_flag_for_tests());
        reset_for_tests();
    }

    fn look_sync_flag_for_tests() -> bool {
        LOOK_SYNC.load(Ordering::Relaxed)
    }
}
