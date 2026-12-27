use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use vimp_client::carry as cr;
use vimp_client::scripts::env::Entity as EnvEntity;
use vimp_client::wire::{ENTITY_PED, ENTITY_PLAYER};

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const IS_ENTITY_ATTACHED: u64 = 0x40A6_3F48_1195_29C5;
const K_FIRST_CARRIED: u64 = 0xB0D3_D669_27F9_32D5;
const K_ATTACH: u64 = 0x54F8_6920_9464_42C7;
const K_DETACH: u64 = 0x4071_352C_9B32_1629;
const K_ATTACHED_TO: u64 = 0x6B68_FAC1_EAB5_C3AD;
const K_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
const K_OFFSET_FROM_WORLD: u64 = 0xD365_1963_B683_94E5;

static CARRY_SYNC: AtomicBool = AtomicBool::new(true);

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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub stale: bool,
    pub left: bool,
    pub ped: u64,
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn carry_sync(&mut self) -> bool;
    fn remote(&mut self, id: u16) -> Option<Remote>;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn npcs(&mut self) -> Vec<(u16, u64)>;
    fn push_node(&mut self, net: u16, node: u8, data: &[u8]);
    fn log(&mut self, line: &str);

    fn native_bool(&mut self, id: u64, args: &[u64]) -> bool {
        self.call_native(id, args).is_some_and(|r| r[0] != 0)
    }

    fn player_ped(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_valid(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        cells_valid(a, b)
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

    fn attached_to(&mut self, a: u64, b: u64) -> bool {
        let (pa, pb) = self.entity_of(a);
        let (ca, cb) = self.entity_of(b);
        if !cells_valid(pa, pb) || !cells_valid(ca, cb) {
            return false;
        }
        self.native_bool(K_ATTACHED_TO, &[pa, pb, ca, cb])
    }

    fn entity_attached(&mut self, entity: u64) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_ENTITY_ATTACHED, &[a, b])
    }

    fn first_carried(&mut self, me: u64) -> Result<u64, ()> {
        let (a, b) = self.entity_of(me);
        if !cells_valid(a, b) {
            return Err(());
        }
        match self.call_native(K_FIRST_CARRIED, &[a, b]) {
            Some(ret) => Ok(self.key_of(ret[0], ret[1])),
            None => Err(()),
        }
    }

    fn offset_from_world(&mut self, entity: u64, coords: [f32; 3]) -> Result<[f32; 3], ()> {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return Err(());
        }
        let v = vec_arg(coords);
        match self.call_native(K_OFFSET_FROM_WORLD, &[a, b, v[0], v[1]]) {
            Some(ret) => Ok(unpack_vec(&ret)),
            None => Err(()),
        }
    }

    fn entity_rotation(&mut self, entity: u64, order: i32) -> Result<[f32; 3], ()> {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return Err(());
        }
        match self.call_native(K_ROTATION, &[a, b, order as u32 as u64]) {
            Some(ret) => Ok(unpack_vec(&ret)),
            None => Err(()),
        }
    }

    fn attach(&mut self, person: u64, to: u64, node: &cr::Node) -> bool {
        let (pa, pb) = self.entity_of(person);
        let (ca, cb) = self.entity_of(to);
        if !cells_valid(pa, pb) || !cells_valid(ca, cb) {
            return false;
        }
        let off = vec_arg(node.off);
        let rot = vec_arg(node.rot);
        let _ = self.call_native(
            K_ATTACH,
            &[
                pa, pb, ca, cb, 0, off[0], off[1], rot[0], rot[1], 0, 0, 0, 1, 2,
            ],
        );
        self.attached_to(person, to)
    }

    fn detach(&mut self, person: u64) {
        let (a, b) = self.entity_of(person);
        if !cells_valid(a, b) {
            return;
        }
        let _ = self.call_native(K_DETACH, &[a, b, 1, 1]);
    }

    fn carrier(&mut self, carrier: u16) -> cr::CarrierStatus {
        let Some(rm) = self.remote(carrier) else {
            return cr::CarrierStatus::default();
        };
        if rm.kind != ENTITY_PLAYER || rm.left {
            return cr::CarrierStatus::default();
        }
        let ready = !rm.stale && rm.spawned && self.entity_exists(rm.ped);
        cr::CarrierStatus {
            present: true,
            ready,
            ped: rm.ped,
        }
    }

    fn person_of(&mut self, net: u16) -> Option<u64> {
        if net == 0 {
            return None;
        }
        let npcs = self.npcs();
        for (n, key) in npcs {
            if n == net && key != 0 && self.entity_exists(key) {
                return Some(key);
            }
        }
        let remotes = self.remotes();
        for (id, rm) in remotes {
            if id == net
                && rm.kind == ENTITY_PED
                && rm.spawned
                && rm.ped != 0
                && self.entity_exists(rm.ped)
            {
                return Some(rm.ped);
            }
        }
        None
    }

    fn person_net(&mut self, entity: u64) -> u16 {
        if entity == 0 || !self.entity_valid(entity) {
            return 0;
        }
        let remotes = self.remotes();
        for (id, rm) in remotes {
            if rm.kind == ENTITY_PED && rm.spawned && rm.ped == entity {
                return id;
            }
        }
        let npcs = self.npcs();
        for (net, key) in npcs {
            if net != 0 && key == entity {
                return net;
            }
        }
        0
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

fn make_remote(kind: u8, spawned: bool, stale: bool, left: bool, ped: u64) -> Remote {
    Remote {
        kind,
        spawned,
        stale,
        left,
        ped,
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

    fn carry_sync(&mut self) -> bool {
        CARRY_SYNC.load(Ordering::Relaxed)
    }

    fn remote(&mut self, id: u16) -> Option<Remote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.get(&id).map(|rm| {
            make_remote(
                rm.spawn.kind,
                rm.spawn.spawned,
                rm.spawn.stale,
                rm.spawn.left,
                rm.spawn.ped,
            )
        })
    }

    fn remotes(&mut self) -> Vec<(u16, Remote)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .remotes
            .iter()
            .map(|(&id, rm)| {
                (
                    id,
                    make_remote(
                        rm.spawn.kind,
                        rm.spawn.spawned,
                        rm.spawn.stale,
                        rm.spawn.left,
                        rm.spawn.ped,
                    ),
                )
            })
            .collect()
    }

    fn npcs(&mut self) -> Vec<(u16, u64)> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .world
            .npcs
            .values()
            .map(|n| (n.net, n.entity))
            .collect()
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

    pub fn player_ped(&mut self) -> u64 {
        self.backend.player_ped()
    }
}

impl<B: Backend> cr::Host for Host<'_, B> {
    fn carrier(&mut self, carrier: u16) -> cr::CarrierStatus {
        self.backend.carrier(carrier)
    }

    fn person_of(&mut self, net: u16) -> Option<u64> {
        self.backend.person_of(net)
    }

    fn player_ped(&mut self) -> u64 {
        self.backend.player_ped()
    }

    fn entity_exists(&mut self, entity: u64) -> bool {
        self.backend.entity_exists(entity)
    }

    fn attached_to(&mut self, a: u64, b: u64) -> bool {
        self.backend.attached_to(a, b)
    }

    fn attach(&mut self, person: u64, to: u64, node: &cr::Node) -> bool {
        self.backend.attach(person, to, node)
    }

    fn detach(&mut self, person: u64) {
        self.backend.detach(person);
    }
}

fn carried<B: Backend>(backend: &mut B, ours: &mut cr::Ours, me: u64) -> u16 {
    if !ours.first_broken {
        match backend.first_carried(me) {
            Ok(entity) => {
                let n = backend.person_net(entity);
                if n != 0 {
                    return n;
                }
            }
            Err(()) => {
                if ours.mark_first_broken() {
                    backend.log(cr::FIRST_BROKEN_LINE);
                }
            }
        }
    }
    let at = backend.entity_coords(me);
    let remotes = backend.remotes();
    for (net, rm) in remotes {
        if rm.kind == ENTITY_PED && rm.spawned && backend.entity_exists(rm.ped) {
            let c = backend.entity_coords(rm.ped);
            if cr::near_attached(at, c, true) && backend.attached_to(rm.ped, me) {
                return net;
            }
        }
    }
    let npcs = backend.npcs();
    for (net, entity) in npcs {
        if net != 0 && backend.entity_exists(entity) {
            let c = backend.entity_coords(entity);
            if cr::near_attached(at, c, true) && backend.attached_to(entity, me) {
                return net;
            }
        }
    }
    0
}

#[derive(Default)]
struct CarryState {
    ours: cr::Ours,
    theirs: cr::Theirs,
}

impl CarryState {
    fn hello(&mut self) {
        self.ours = cr::Ours::default();
        self.theirs.held.clear();
    }

    fn on_node<B: Backend>(&mut self, backend: &mut B, from: u16, node: u8, data: &[u8]) -> bool {
        if node != cr::NODE_CARRY {
            return false;
        }
        let line = {
            let mut host = Host::new(backend);
            self.theirs.on_node(from, data, &mut host)
        };
        if let Some(line) = line {
            backend.log(&line);
        }
        true
    }

    fn forget_carrier<B: Backend>(&mut self, backend: &mut B, carrier: u16) {
        let mut host = Host::new(backend);
        self.theirs.forget_carrier(carrier, &mut host);
    }

    fn step_ours<B: Backend>(&mut self, backend: &mut B, me: u64, now: u64) {
        if now.wrapping_sub(self.ours.last_check) < cr::K_CHECK_MS {
            return;
        }
        let carried = if me != 0
            && backend.entity_valid(me)
            && !backend.entity_dead(me)
            && !backend.ped_in_any_vehicle(me)
        {
            carried(backend, &mut self.ours, me)
        } else {
            0
        };
        let send = {
            let sample = |net: u16| -> Option<([f32; 3], [f32; 3])> {
                let p = backend.person_of(net)?;
                let c = backend.entity_coords(p);
                let off = backend.offset_from_world(me, c).ok()?;
                let rp = backend.entity_rotation(p, 2).ok()?;
                let rm = backend.entity_rotation(me, 2).ok()?;
                Some((off, [rp[0] - rm[0], rp[1] - rm[1], rp[2] - rm[2]]))
            };
            self.ours.step(now, carried, sample)
        };
        if let Some(send) = send {
            let id = backend.my_id();
            backend.push_node(id as u16, cr::NODE_CARRY, &send.bytes);
            backend.log(&send.log);
        }
    }

    fn step<B: Backend>(&mut self, backend: &mut B, now: u64) {
        if !backend.carry_sync() || backend.my_id() < 0 {
            return;
        }
        if now.wrapping_sub(self.ours.last_check) >= cr::K_CHECK_MS {
            let me = backend.player_ped();
            self.step_ours(backend, me, now);
        }
        let logs = {
            let mut host = Host::new(backend);
            self.theirs.step(now, &mut host)
        };
        for line in logs {
            backend.log(&line);
        }
    }
}

static STATE: Mutex<Option<CarryState>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    CARRY_SYNC.store(true, Ordering::Relaxed);
}

fn with_state<R>(f: impl FnOnce(&mut CarryState, &mut ProdBackend) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(CarryState::default);
    let mut backend = ProdBackend;
    f(state, &mut backend)
}

pub fn configure(on: bool) {
    CARRY_SYNC.store(on, Ordering::Relaxed);
}

pub fn step(now: u64) {
    with_state(|state, backend| state.step(backend, now));
}

pub fn on_node(from: u16, node: u8, data: &[u8]) -> bool {
    with_state(|state, backend| state.on_node(backend, from, node, data))
}

pub fn forget_carrier(carrier: u16) {
    with_state(|state, backend| state.forget_carrier(backend, carrier));
}

pub fn hello() {
    with_state(|state, _| state.hello());
}

pub fn reset() {
    with_state(|state, _| state.hello());
}

pub fn theirs_count() -> usize {
    with_state(|state, _| state.theirs.held.len())
}

fn held_with<B: Backend>(backend: &mut B, entity: u64) -> bool {
    let sync = backend.carry_sync();
    if !sync {
        return false;
    }
    let valid = backend.entity_valid(entity);
    if !valid {
        return false;
    }
    cr::held(sync, valid, backend.entity_attached(entity))
}

pub fn held(entity: u64) -> bool {
    let mut backend = ProdBackend;
    held_with(&mut backend, entity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::carry::Host as _;

    struct NativeMock {
        calls: Vec<(u64, Vec<u64>)>,
        native: BTreeMap<u64, Option<[u64; 4]>>,
        cells: BTreeMap<u64, (u64, u64)>,
        keys: BTreeMap<(u64, u64), u64>,
        remotes: BTreeMap<u16, Remote>,
        npcs: Vec<(u16, u64)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl NativeMock {
        fn new() -> Self {
            NativeMock {
                calls: Vec::new(),
                native: BTreeMap::new(),
                cells: BTreeMap::new(),
                keys: BTreeMap::new(),
                remotes: BTreeMap::new(),
                npcs: Vec::new(),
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
    }

    impl Backend for NativeMock {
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
            1
        }

        fn carry_sync(&mut self) -> bool {
            true
        }

        fn remote(&mut self, id: u16) -> Option<Remote> {
            self.remotes.get(&id).cloned()
        }

        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(&id, rm)| (id, rm.clone())).collect()
        }

        fn npcs(&mut self) -> Vec<(u16, u64)> {
            self.npcs.clone()
        }

        fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
            self.nodes.push((net, node, data.to_vec()));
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

    fn remote(kind: u8, spawned: bool, stale: bool, left: bool, ped: u64) -> Remote {
        Remote {
            kind,
            spawned,
            stale,
            left,
            ped,
        }
    }

    #[test]
    fn default_backend_maps_natives_args_and_faults() {
        let mut b = NativeMock::new();
        b.add(10, 0x100);
        b.add(20, 0x200);
        b.add(30, 0x300);
        b.set(PLAYER_PED_ID, Some([0x100, 0x101, 0, 0]));
        assert_eq!(b.player_ped(), 10);
        assert_eq!(b.calls.last().unwrap(), &(PLAYER_PED_ID, vec![]));
        b.set(PLAYER_PED_ID, None);
        assert_eq!(b.player_ped(), 0);
        b.set(PLAYER_PED_ID, Some([0xDEAD, 0xBEEF, 0, 0]));
        assert_eq!(b.player_ped(), 0);

        assert!(b.entity_valid(10));
        assert!(!b.entity_valid(0));
        assert!(!b.entity_valid(999));

        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        assert!(b.entity_exists(10));
        assert_eq!(b.calls.last().unwrap(), &(DOES_ENTITY_EXIST, vec![0x100, 0x101]));
        let before = b.calls.len();
        assert!(!b.entity_exists(0));
        assert!(!b.entity_exists(999));
        assert_eq!(b.calls.len(), before);
        b.set(DOES_ENTITY_EXIST, None);
        assert!(!b.entity_exists(10));
        b.set(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
        assert!(b.entity_dead(20));
        assert_eq!(b.calls.last().unwrap(), &(IS_ENTITY_DEAD, vec![0x200, 0x201]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        assert!(!b.entity_dead(20));
        b.set(IS_ENTITY_DEAD, None);
        assert!(!b.entity_dead(20));
        assert!(!b.entity_dead(999));

        b.set(IS_PED_IN_ANY_VEHICLE, Some([1, 0, 0, 0]));
        assert!(b.ped_in_any_vehicle(10));
        assert_eq!(
            b.calls.last().unwrap(),
            &(IS_PED_IN_ANY_VEHICLE, vec![0x100, 0x101, 0, 0, 0])
        );
        b.set(IS_PED_IN_ANY_VEHICLE, None);
        assert!(!b.ped_in_any_vehicle(10));
        let before = b.calls.len();
        assert!(!b.ped_in_any_vehicle(999));
        assert_eq!(b.calls.len(), before);

        b.set(GET_ENTITY_COORDS, Some(pack([1.0, -2.0, 3.5])));
        assert_eq!(b.entity_coords(10), [1.0, -2.0, 3.5]);
        assert_eq!(b.calls.last().unwrap(), &(GET_ENTITY_COORDS, vec![0x100, 0x101, 0]));
        b.set(GET_ENTITY_COORDS, None);
        assert_eq!(b.entity_coords(10), [0.0; 3]);
        let before = b.calls.len();
        assert_eq!(b.entity_coords(999), [0.0; 3]);
        assert_eq!(b.calls.len(), before);

        b.set(K_ATTACHED_TO, Some([1, 0, 0, 0]));
        assert!(b.attached_to(10, 20));
        assert_eq!(
            b.calls.last().unwrap(),
            &(K_ATTACHED_TO, vec![0x100, 0x101, 0x200, 0x201])
        );
        b.set(K_ATTACHED_TO, Some([0, 0, 0, 0]));
        assert!(!b.attached_to(10, 20));
        b.set(K_ATTACHED_TO, None);
        assert!(!b.attached_to(10, 20));
        let before = b.calls.len();
        assert!(!b.attached_to(10, 999));
        assert!(!b.attached_to(0, 20));
        assert_eq!(b.calls.len(), before);

        b.set(IS_ENTITY_ATTACHED, Some([1, 0, 0, 0]));
        assert!(b.entity_attached(10));
        assert_eq!(b.calls.last().unwrap(), &(IS_ENTITY_ATTACHED, vec![0x100, 0x101]));
        b.set(IS_ENTITY_ATTACHED, None);
        assert!(!b.entity_attached(10));
        let before = b.calls.len();
        assert!(!b.entity_attached(0));
        assert!(!b.entity_attached(999));
        assert_eq!(b.calls.len(), before);

        b.set(K_FIRST_CARRIED, Some([0x200, 0x201, 0, 0]));
        assert_eq!(b.first_carried(10), Ok(20));
        assert_eq!(b.calls.last().unwrap(), &(K_FIRST_CARRIED, vec![0x100, 0x101]));
        b.set(K_FIRST_CARRIED, Some([0, 0, 0, 0]));
        assert_eq!(b.first_carried(10), Ok(0));
        b.set(K_FIRST_CARRIED, None);
        assert_eq!(b.first_carried(10), Err(()));
        let before = b.calls.len();
        assert_eq!(b.first_carried(0), Err(()));
        assert_eq!(b.calls.len(), before);

        let coord_arg = vec_arg([1.0, 2.0, 3.0]);
        b.set(K_OFFSET_FROM_WORLD, Some(pack([4.0, 5.0, 6.0])));
        assert_eq!(b.offset_from_world(10, [1.0, 2.0, 3.0]), Ok([4.0, 5.0, 6.0]));
        assert_eq!(
            b.calls.last().unwrap(),
            &(K_OFFSET_FROM_WORLD, vec![0x100, 0x101, coord_arg[0], coord_arg[1]])
        );
        b.set(K_OFFSET_FROM_WORLD, None);
        assert_eq!(b.offset_from_world(10, [1.0, 2.0, 3.0]), Err(()));
        let before = b.calls.len();
        assert_eq!(b.offset_from_world(0, [1.0, 2.0, 3.0]), Err(()));
        assert_eq!(b.calls.len(), before);

        b.set(K_ROTATION, Some(pack([0.1, 0.2, 1.5])));
        assert_eq!(b.entity_rotation(10, 2), Ok([0.1, 0.2, 1.5]));
        assert_eq!(b.calls.last().unwrap(), &(K_ROTATION, vec![0x100, 0x101, 2]));
        b.set(K_ROTATION, None);
        assert_eq!(b.entity_rotation(10, 2), Err(()));
        let before = b.calls.len();
        assert_eq!(b.entity_rotation(999, 2), Err(()));
        assert_eq!(b.calls.len(), before);

        let n = cr::Node {
            net: 44,
            off: [1.25, -2.5, 0.5],
            rot: [0.1, 0.2, 6.5],
        };
        let off = vec_arg(n.off);
        let rot = vec_arg(n.rot);
        b.set(K_ATTACH, Some([0, 0, 0, 0]));
        b.set(K_ATTACHED_TO, Some([1, 0, 0, 0]));
        assert!(b.attach(10, 20, &n));
        let attach_call = b
            .calls
            .iter()
            .rev()
            .find(|(id, _)| *id == K_ATTACH)
            .unwrap();
        assert_eq!(
            attach_call,
            &(
                K_ATTACH,
                vec![
                    0x100, 0x101, 0x200, 0x201, 0, off[0], off[1], rot[0], rot[1], 0, 0, 0, 1, 2
                ]
            )
        );
        assert_eq!(
            b.calls.last().unwrap(),
            &(K_ATTACHED_TO, vec![0x100, 0x101, 0x200, 0x201])
        );
        b.set(K_ATTACH, None);
        b.set(K_ATTACHED_TO, Some([1, 0, 0, 0]));
        assert!(b.attach(10, 20, &n));
        b.set(K_ATTACHED_TO, Some([0, 0, 0, 0]));
        assert!(!b.attach(10, 20, &n));
        b.set(K_ATTACHED_TO, None);
        assert!(!b.attach(10, 20, &n));
        let before = b.calls.len();
        assert!(!b.attach(0, 20, &n));
        assert!(!b.attach(10, 999, &n));
        assert_eq!(b.calls.len(), before);

        b.set(K_DETACH, Some([0, 0, 0, 0]));
        b.detach(10);
        assert_eq!(b.calls.last().unwrap(), &(K_DETACH, vec![0x100, 0x101, 1, 1]));
        b.set(K_DETACH, None);
        b.detach(10);
        let before = b.calls.len();
        b.detach(0);
        b.detach(999);
        assert_eq!(b.calls.len(), before);

        b.remotes.insert(3, remote(ENTITY_PLAYER, true, false, false, 20));
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        let cs = b.carrier(3);
        assert!(cs.present && cs.ready);
        assert_eq!(cs.ped, 20);
        assert_eq!(b.carrier(99), cr::CarrierStatus::default());
        b.remotes.insert(4, remote(ENTITY_PED, true, false, false, 20));
        assert_eq!(b.carrier(4), cr::CarrierStatus::default());
        b.remotes.insert(5, remote(ENTITY_PLAYER, true, false, true, 20));
        assert_eq!(b.carrier(5), cr::CarrierStatus::default());
        b.remotes.insert(6, remote(ENTITY_PLAYER, true, true, false, 20));
        let cs = b.carrier(6);
        assert!(cs.present && !cs.ready);
        b.remotes.insert(7, remote(ENTITY_PLAYER, false, false, false, 20));
        let cs = b.carrier(7);
        assert!(cs.present && !cs.ready);
        b.set(DOES_ENTITY_EXIST, Some([0, 0, 0, 0]));
        let cs = b.carrier(3);
        assert!(cs.present && !cs.ready);
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.remotes.remove(&4);
        b.remotes.remove(&5);
        b.remotes.remove(&6);
        b.remotes.remove(&7);

        b.npcs.push((44, 30));
        b.remotes.insert(45, remote(ENTITY_PED, true, false, false, 20));
        b.remotes.insert(46, remote(ENTITY_PED, false, false, false, 30));
        assert_eq!(b.person_of(44), Some(30));
        assert_eq!(b.person_of(45), Some(20));
        assert_eq!(b.person_of(46), None);
        assert_eq!(b.person_of(0), None);
        assert_eq!(b.person_of(77), None);
        b.set(DOES_ENTITY_EXIST, Some([0, 0, 0, 0]));
        assert_eq!(b.person_of(44), None);
        assert_eq!(b.person_of(45), None);
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));

        assert_eq!(b.person_net(20), 45);
        assert_eq!(b.person_net(30), 44);
        assert_eq!(b.person_net(10), 0);
        assert_eq!(b.person_net(0), 0);
        b.remotes.insert(1, remote(ENTITY_PED, true, false, false, 10));
        assert_eq!(b.person_net(10), 1);
        b.remotes.remove(&1);
        let _ = b.push_node(1, 2, &[3]);
        let _ = b.log("x");
        assert_eq!(b.nodes, vec![(1, 2, vec![3])]);
        assert_eq!(b.logs, vec!["x".to_string()]);
    }

    struct Mock {
        id: i32,
        sync: bool,
        me: u64,
        remotes: BTreeMap<u16, Remote>,
        npcs: Vec<(u16, u64)>,
        exists: BTreeSet<u64>,
        dead: BTreeSet<u64>,
        in_vehicle: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        coords_calls: Vec<u64>,
        attached_pairs: BTreeSet<(u64, u64)>,
        attached_calls: Vec<(u64, u64)>,
        is_attached: BTreeSet<u64>,
        is_attached_calls: Vec<u64>,
        attach_ok: bool,
        attaches: Vec<(u64, u64, cr::Node)>,
        detaches: Vec<u64>,
        first: Result<u64, ()>,
        first_calls: usize,
        offsets: BTreeMap<u64, Result<[f32; 3], ()>>,
        rotations: BTreeMap<u64, Result<[f32; 3], ()>>,
        offset_calls: Vec<(u64, [f32; 3])>,
        rotation_calls: Vec<(u64, i32)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 7,
                sync: true,
                me: 50,
                remotes: BTreeMap::new(),
                npcs: Vec::new(),
                exists: BTreeSet::new(),
                dead: BTreeSet::new(),
                in_vehicle: BTreeSet::new(),
                coords: BTreeMap::new(),
                coords_calls: Vec::new(),
                attached_pairs: BTreeSet::new(),
                attached_calls: Vec::new(),
                is_attached: BTreeSet::new(),
                is_attached_calls: Vec::new(),
                attach_ok: true,
                attaches: Vec::new(),
                detaches: Vec::new(),
                first: Ok(0),
                first_calls: 0,
                offsets: BTreeMap::new(),
                rotations: BTreeMap::new(),
                offset_calls: Vec::new(),
                rotation_calls: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn carrier_remote(&mut self, id: u16, ped: u64) {
            self.remotes
                .insert(id, remote(ENTITY_PLAYER, true, false, false, ped));
            self.exists.insert(ped);
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, _id: u64, _args: &[u64]) -> Option<[u64; 4]> {
            None
        }

        fn entity_of(&mut self, _key: u64) -> (u64, u64) {
            (0, 0)
        }

        fn key_of(&mut self, _a: u64, _b: u64) -> u64 {
            0
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn carry_sync(&mut self) -> bool {
            self.sync
        }

        fn remote(&mut self, id: u16) -> Option<Remote> {
            self.remotes.get(&id).cloned()
        }

        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(&id, rm)| (id, rm.clone())).collect()
        }

        fn npcs(&mut self) -> Vec<(u16, u64)> {
            self.npcs.clone()
        }

        fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
            self.nodes.push((net, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn player_ped(&mut self) -> u64 {
            self.me
        }

        fn entity_valid(&mut self, entity: u64) -> bool {
            entity != 0
        }

        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }

        fn entity_dead(&mut self, entity: u64) -> bool {
            self.dead.contains(&entity)
        }

        fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.in_vehicle.contains(&ped)
        }

        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords_calls.push(entity);
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }

        fn attached_to(&mut self, a: u64, b: u64) -> bool {
            self.attached_calls.push((a, b));
            self.attached_pairs.contains(&(a, b))
        }

        fn entity_attached(&mut self, entity: u64) -> bool {
            self.is_attached_calls.push(entity);
            self.is_attached.contains(&entity)
        }

        fn first_carried(&mut self, _me: u64) -> Result<u64, ()> {
            self.first_calls += 1;
            self.first
        }

        fn offset_from_world(&mut self, entity: u64, coords: [f32; 3]) -> Result<[f32; 3], ()> {
            self.offset_calls.push((entity, coords));
            self.offsets.get(&entity).copied().unwrap_or(Ok([0.0; 3]))
        }

        fn entity_rotation(&mut self, entity: u64, order: i32) -> Result<[f32; 3], ()> {
            self.rotation_calls.push((entity, order));
            self.rotations.get(&entity).copied().unwrap_or(Ok([0.0; 3]))
        }

        fn attach(&mut self, person: u64, to: u64, node: &cr::Node) -> bool {
            self.attaches.push((person, to, *node));
            if self.attach_ok {
                self.attached_pairs.insert((person, to));
                true
            } else {
                false
            }
        }

        fn detach(&mut self, person: u64) {
            self.detaches.push(person);
            self.attached_pairs.retain(|&(p, _)| p != person);
        }
    }

    fn node(net: u16) -> cr::Node {
        cr::Node {
            net,
            off: [1.25, -2.5, 0.5],
            rot: [0.1, 0.2, 6.5],
        }
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 5;
        b.me = 10;
        b.carrier_remote(3, 30);
        b.exists.insert(10);
        b.attached_pairs.insert((10, 30));
        b.npcs.push((44, 10));
        {
            let mut h = Host::new(&mut b);
            assert_eq!(h.player_ped(), 10);
            assert_eq!(h.backend.my_id(), 5);
            assert!(h.backend.carry_sync());
            assert_eq!(h.backend.remote(3).unwrap().ped, 30);
            assert_eq!(h.backend.remotes().len(), 1);
            assert_eq!(h.backend.npcs(), vec![(44, 10)]);
            let cs = h.carrier(3);
            assert!(cs.present && cs.ready);
            assert_eq!(cs.ped, 30);
            assert_eq!(h.person_of(44), Some(10));
            assert!(h.entity_exists(10));
            let n = node(44);
            assert!(h.attach(10, 30, &n));
            assert!(h.attached_to(10, 30));
            h.detach(10);
        }
        assert_eq!(b.attaches.len(), 1);
        assert_eq!(b.attaches[0].0, 10);
        assert_eq!(b.attaches[0].1, 30);
        assert_eq!(b.detaches, vec![10]);
    }

    #[test]
    fn carried_first_person_net_fault_latch_and_near_fallback() {
        let mut b = Mock::new();
        b.me = 50;
        b.exists.insert(50);
        b.exists.insert(200);
        b.coords.insert(50, [0.0, 0.0, 0.0]);
        b.coords.insert(200, [1.0, 0.0, 0.0]);
        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 200));
        b.first = Ok(200);
        let mut ours = cr::Ours::default();
        assert_eq!(carried(&mut b, &mut ours, 50), 44);
        assert_eq!(b.first_calls, 1);
        assert!(b.coords_calls.is_empty());
        assert!(b.attached_calls.is_empty());

        b.first = Ok(0);
        b.attached_pairs.insert((200, 50));
        assert_eq!(carried(&mut b, &mut ours, 50), 44);
        assert_eq!(b.coords_calls, vec![50, 200]);
        assert_eq!(b.attached_calls, vec![(200, 50)]);

        b.attached_calls.clear();
        b.coords_calls.clear();
        b.coords.insert(200, [3.0, 0.0, 0.0]);
        b.npcs.push((45, 300));
        b.exists.insert(300);
        b.coords.insert(300, [2.0, 0.0, 0.0]);
        b.attached_pairs.insert((300, 50));
        assert_eq!(carried(&mut b, &mut ours, 50), 45);
        assert_eq!(b.coords_calls, vec![50, 200, 300]);
        assert_eq!(b.attached_calls, vec![(300, 50)]);

        b.attached_calls.clear();
        b.coords_calls.clear();
        b.remotes.remove(&44);
        b.npcs.clear();
        b.first = Err(());
        assert_eq!(carried(&mut b, &mut ours, 50), 0);
        assert!(ours.first_broken);
        assert_eq!(b.logs, vec![cr::FIRST_BROKEN_LINE.to_string()]);
        assert_eq!(b.first_calls, 4);
        assert_eq!(b.coords_calls, vec![50]);
        assert_eq!(carried(&mut b, &mut ours, 50), 0);
        assert_eq!(b.logs.len(), 1);
        assert_eq!(b.first_calls, 4);
        assert_eq!(b.coords_calls, vec![50, 50]);
    }

    #[test]
    fn state_ours_gate_hold_send_release_and_filters() {
        let mut b = Mock::new();
        b.id = 5;
        b.me = 50;
        b.exists.insert(50);
        b.exists.insert(200);
        b.coords.insert(200, [1.0, 2.0, 0.5]);
        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 200));
        b.first = Ok(200);
        b.offsets.insert(50, Ok([1.25, -2.5, 0.5]));
        b.rotations.insert(200, Ok([0.0, 0.0, 6.5]));
        b.rotations.insert(50, Ok([0.0, 0.0, 0.0]));
        let mut st = CarryState::default();

        st.step(&mut b, 0);
        assert_eq!(b.first_calls, 0);
        assert!(b.nodes.is_empty());
        st.step(&mut b, 99);
        assert_eq!(b.first_calls, 0);
        st.step(&mut b, 100);
        assert_eq!(b.first_calls, 1);
        assert_eq!(st.ours.seen, 44);
        assert_eq!(st.ours.since, 100);
        assert!(b.nodes.is_empty());
        assert!(b.logs.is_empty());

        st.step(&mut b, 199);
        assert_eq!(b.first_calls, 1);
        st.step(&mut b, 200);
        assert_eq!(b.first_calls, 2);
        assert!(b.nodes.is_empty());
        st.step(&mut b, 700);
        assert_eq!(b.nodes.len(), 1);
        let (net, kind, bytes) = &b.nodes[0];
        assert_eq!((*net, *kind), (5, cr::NODE_CARRY));
        let sent = cr::read(bytes).unwrap();
        assert_eq!(sent.net, 44);
        assert_eq!(sent.off, [1.25, -2.5, 0.5]);
        assert!((sent.rot[2] - 0.216_814_7).abs() < 1e-5);
        assert_eq!(
            b.logs,
            vec!["carry: we carry person 44 (at 1.25 -2.50 0.50 from us); sent".to_string()]
        );
        assert_eq!(st.ours.sends, 1);
        assert_eq!(st.ours.sent, 44);
        assert_eq!(b.offset_calls, vec![(50, [1.0, 2.0, 0.5])]);
        assert_eq!(b.rotation_calls, vec![(200, 2), (50, 2)]);
        assert_eq!(b.coords_calls, vec![200]);

        st.step(&mut b, 799);
        assert_eq!(b.nodes.len(), 1);
        st.step(&mut b, 800);
        assert_eq!(b.nodes.len(), 1);

        b.dead.insert(50);
        let first_before = b.first_calls;
        st.step(&mut b, 900);
        assert_eq!(b.first_calls, first_before);
        assert_eq!(b.nodes.len(), 2);
        let (net, kind, bytes) = &b.nodes[1];
        assert_eq!((*net, *kind), (5, cr::NODE_CARRY));
        let sent = cr::read(bytes).unwrap();
        assert_eq!(sent.net, 0);
        assert_eq!(sent.off, [0.0; 3]);
        assert_eq!(sent.rot, [0.0; 3]);
        assert_eq!(b.logs.last().unwrap(), "carry: we let person 44 go; sent");
        assert_eq!(st.ours.sends, 2);
        assert_eq!(st.ours.sent, 0);

        b.dead.remove(&50);
        b.in_vehicle.insert(50);
        st.step(&mut b, 1000);
        assert_eq!(b.nodes.len(), 2);
        assert_eq!(st.ours.seen, 0);
        assert_eq!(st.ours.sent, 0);
        b.in_vehicle.clear();
        b.me = 0;
        st.step(&mut b, 1100);
        assert_eq!(b.nodes.len(), 2);
        assert_eq!(b.first_calls, first_before);
    }

    #[test]
    fn state_step_gates_config_id_and_always_steps_theirs() {
        let mut b = Mock::new();
        b.id = 5;
        b.me = 50;
        b.exists.insert(50);
        b.first = Err(());
        let mut st = CarryState::default();
        b.sync = false;
        st.step(&mut b, 1000);
        assert_eq!(b.first_calls, 0);
        assert!(b.logs.is_empty());
        b.sync = true;
        b.id = -1;
        st.step(&mut b, 1000);
        assert_eq!(b.first_calls, 0);
        assert!(b.logs.is_empty());

        b.id = 5;
        b.carrier_remote(3, 300);
        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 400));
        b.exists.insert(400);
        st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44)));
        st.ours.last_check = 1000;
        st.step(&mut b, 1000);
        assert_eq!(b.first_calls, 0);
        assert_eq!(b.attaches.len(), 1);
        assert_eq!(b.attaches[0].0, 400);
        assert_eq!(b.attaches[0].1, 300);
        assert_eq!(
            b.logs.last().unwrap(),
            "carry: person 44 put on player 3's copy here (1 so far)"
        );
    }

    #[test]
    fn state_ours_sample_fault_skips_send_and_retries() {
        let mut b = Mock::new();
        b.id = 5;
        b.me = 50;
        b.exists.insert(50);
        b.exists.insert(200);
        b.coords.insert(200, [1.0, 2.0, 0.5]);
        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 200));
        b.first = Ok(200);
        b.offsets.insert(50, Err(()));
        let mut st = CarryState::default();
        st.step(&mut b, 100);
        st.step(&mut b, 700);
        assert!(b.nodes.is_empty());
        assert!(b.logs.is_empty());
        assert_eq!(st.ours.seen, 44);
        assert_eq!(st.ours.sent, 0);
        assert_eq!(st.ours.sends, 0);
        b.offsets.insert(50, Ok([1.25, -2.5, 0.5]));
        b.rotations.insert(200, Ok([0.0, 0.0, 6.5]));
        b.rotations.insert(50, Ok([0.0, 0.0, 0.0]));
        st.step(&mut b, 800);
        assert_eq!(b.nodes.len(), 1);
        assert_eq!(st.ours.sends, 1);
        assert_eq!(b.rotation_calls, vec![(200, 2), (50, 2)]);

        b.nodes.clear();
        b.logs.clear();
        b.offsets.insert(50, Ok([1.25, -2.5, 0.5]));
        b.rotations.insert(200, Err(()));
        b.rotations.insert(50, Ok([0.0, 0.0, 0.0]));
        b.rotation_calls.clear();
        let mut st = CarryState::default();
        st.step(&mut b, 100);
        st.step(&mut b, 700);
        assert!(b.nodes.is_empty());
        assert_eq!(st.ours.sent, 0);
        assert_eq!(b.rotation_calls, vec![(200, 2)]);
        b.rotations.insert(200, Ok([0.0, 0.0, 6.5]));
        st.step(&mut b, 800);
        assert_eq!(b.nodes.len(), 1);
        assert_eq!(st.ours.sends, 1);

        b.nodes.clear();
        b.logs.clear();
        b.rotations.insert(50, Err(()));
        b.rotation_calls.clear();
        let mut st = CarryState::default();
        st.step(&mut b, 100);
        st.step(&mut b, 700);
        assert!(b.nodes.is_empty());
        assert_eq!(st.ours.sent, 0);
        assert_eq!(b.rotation_calls, vec![(200, 2), (50, 2)]);
        b.rotations.insert(50, Ok([0.0, 0.0, 0.0]));
        st.step(&mut b, 800);
        assert_eq!(b.nodes.len(), 1);
        assert_eq!(st.ours.sends, 1);
    }

    #[test]
    fn state_theirs_on_node_attach_retry_miss_and_release() {
        let mut b = Mock::new();
        b.id = 5;
        b.carrier_remote(3, 300);
        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 400));
        b.exists.insert(400);
        let mut st = CarryState::default();
        assert!(!st.on_node(&mut b, 3, 99, &[]));
        assert!(st.on_node(&mut b, 3, cr::NODE_CARRY, &[1]));
        assert!(st.theirs.held.is_empty());
        assert!(st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44))));
        assert_eq!(b.logs, vec!["carry: player 3 carries person 44".to_string()]);
        assert_eq!(st.theirs.held.len(), 1);
        assert!(st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44))));
        assert_eq!(b.logs.len(), 1);
        assert!(st.on_node(&mut b, 9, cr::NODE_CARRY, &cr::write(&node(44))));
        assert_eq!(st.theirs.held.len(), 1);
        assert_eq!(b.logs.len(), 1);

        b.attach_ok = false;
        st.step(&mut b, 2000);
        assert_eq!(b.attaches.len(), 1);
        assert_eq!(
            b.logs.last().unwrap(),
            "carry: person 44 could not be put on player 3's copy (1 so far)"
        );
        assert_eq!(st.theirs.attach_fails, 1);
        assert_eq!(st.theirs.held[&3].tried_at, 2000);
        st.step(&mut b, 2999);
        assert_eq!(b.attaches.len(), 1);
        b.attach_ok = true;
        st.step(&mut b, 3000);
        assert_eq!(b.attaches.len(), 2);
        assert_eq!(st.theirs.attaches, 1);
        assert!(st.theirs.held[&3].attached);
        assert_eq!(
            b.logs.last().unwrap(),
            "carry: person 44 put on player 3's copy here (1 so far)"
        );
        st.step(&mut b, 3100);
        assert_eq!(b.attaches.len(), 2);

        b.remotes.remove(&44);
        st.step(&mut b, 3200);
        assert_eq!(
            b.logs.last().unwrap(),
            "carry: player 3 carries person 44, not seen here"
        );
        let log_len = b.logs.len();
        st.step(&mut b, 3300);
        assert_eq!(b.logs.len(), log_len);
        assert!(!st.theirs.held[&3].attached);

        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 400));
        st.step(&mut b, 4200);
        assert!(st.theirs.held[&3].attached);
        assert_eq!(b.attaches.len(), 3);
        st.forget_carrier(&mut b, 3);
        assert!(st.theirs.held.is_empty());
        assert_eq!(b.detaches, vec![400]);

        st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44)));
        st.step(&mut b, 6300);
        assert!(st.theirs.held[&3].attached);
        b.attached_pairs.remove(&(400, 300));
        let detaches_before = b.detaches.len();
        st.forget_carrier(&mut b, 3);
        assert!(st.theirs.held.is_empty());
        assert_eq!(b.detaches.len(), detaches_before);

        st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44)));
        st.step(&mut b, 7400);
        assert!(st.theirs.held[&3].attached);
        assert!(st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(0))));
        assert!(st.theirs.held.is_empty());
        assert_eq!(b.detaches.len(), detaches_before + 1);

        b.remotes.remove(&3);
        st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44)));
        assert!(st.theirs.held.is_empty());
        st.theirs.held.insert(3, cr::Held::default());
        st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(0)));
        assert!(st.theirs.held.is_empty());
    }

    #[test]
    fn state_hello_reset_forget_preserve_counters_and_held_helper() {
        let mut b = Mock::new();
        b.carrier_remote(3, 300);
        b.remotes.insert(44, remote(ENTITY_PED, true, false, false, 400));
        b.exists.insert(400);
        let mut st = CarryState::default();
        st.ours.seen = 44;
        st.ours.sent = 43;
        st.ours.sends = 9;
        st.ours.first_broken = true;
        st.ours.since = 12;
        st.on_node(&mut b, 3, cr::NODE_CARRY, &cr::write(&node(44)));
        st.theirs.attaches = 4;
        st.theirs.attach_fails = 2;
        let h = st.theirs.held.get_mut(&3).unwrap();
        h.person = 400;
        h.to = 300;
        h.attached = true;
        h.tried_at = 77;
        b.attached_pairs.insert((400, 300));
        st.hello();
        assert_eq!(st.ours, cr::Ours::default());
        assert!(st.theirs.held.is_empty());
        assert_eq!(st.theirs.attaches, 4);
        assert_eq!(st.theirs.attach_fails, 2);
        assert!(b.detaches.is_empty());
        assert!(b.attached_pairs.contains(&(400, 300)));

        b.sync = false;
        b.is_attached.insert(10);
        assert!(!held_with(&mut b, 10));
        assert!(b.is_attached_calls.is_empty());
        b.sync = true;
        assert!(!held_with(&mut b, 0));
        assert!(b.is_attached_calls.is_empty());
        assert!(!held_with(&mut b, 11));
        assert_eq!(b.is_attached_calls, vec![11]);
        assert!(held_with(&mut b, 10));
        assert_eq!(b.is_attached_calls, vec![11, 10]);
    }

    #[test]
    fn global_state_on_node_config_and_reset() {
        let _guard = lock_tests();
        reset_for_tests();
        assert!(!on_node(3, 99, &[]));
        assert!(on_node(3, cr::NODE_CARRY, &[1]));
        assert_eq!(theirs_count(), 0);
        assert!(!held(0));
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.get_or_insert_with(CarryState::default);
            state.ours.seen = 9;
            state.ours.sent = 8;
            state.ours.sends = 3;
            state.theirs.held.insert(3, cr::Held::default());
            state.theirs.attaches = 5;
            state.theirs.attach_fails = 2;
        }
        assert_eq!(theirs_count(), 1);
        hello();
        assert_eq!(theirs_count(), 0);
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert_eq!(state.ours, cr::Ours::default());
            assert_eq!(state.theirs.attaches, 5);
            assert_eq!(state.theirs.attach_fails, 2);
        }
        configure(false);
        assert!(!CARRY_SYNC.load(Ordering::Relaxed));
        configure(true);
        assert!(CARRY_SYNC.load(Ordering::Relaxed));
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.get_or_insert_with(CarryState::default);
            state.ours.seen = 4;
            state.theirs.held.insert(8, cr::Held::default());
        }
        reset();
        assert_eq!(theirs_count(), 0);
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            assert_eq!(guard.as_ref().unwrap().ours, cr::Ours::default());
        }
        reset_for_tests();
    }
}
