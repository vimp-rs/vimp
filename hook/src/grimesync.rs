use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::grime;
use vimp_client::grimesync as gs;
use vimp_client::scripts::env::Entity as EnvEntity;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const K_GET_WETNESS: u64 = 0x4C68_AA23_7855_126A;
const K_SET_WET_HEIGHT: u64 = 0x2DA8_E55F_BB34_9BB8;
const K_SET_WETNESS: u64 = 0x8F17_5D34_0630_0A44;
const K_CLEAR_WET: u64 = 0x255B_C181_638D_F889;
const K_IS_BLOODY: u64 = 0xE63E_AC6E_775A_A9B4;
const K_CLEAR_BLOOD: u64 = 0x5A5B_A7E8_701D_D98A;
const K_DAMAGE_PACK: u64 = 0x7734_F6C0_B920_6E78;
const K_IS_ON_FIRE: u64 = 0x31DA_83C1_E428_3C8E;
const K_LIGHT: u64 = 0x5BB2_97DD_3B23_8BE7;
const K_PUT_OUT: u64 = 0x3BF3_E167_7C6F_8AE2;

fn cells_valid(a: u64, b: u64) -> bool {
    a != 0 || b != 0
}

fn f32_bits(v: f32) -> u64 {
    u64::from(v.to_bits())
}

fn minus_one() -> u64 {
    (-1i32) as u32 as u64
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn remote(&mut self, net: u16) -> Option<gs::Remote>;
    fn push_node(&mut self, net: u16, node: u8, data: &[u8]);
    fn log(&mut self, line: &str);

    fn player_ped(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_exists(&mut self, ped: gs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn entity_dead(&mut self, ped: gs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(IS_ENTITY_DEAD, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn read_grime(&mut self, ped: gs::Ped) -> Result<(f32, bool), ()> {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return Err(());
        }
        let wet = self.call_native(K_GET_WETNESS, &[a, b]).ok_or(())?;
        let bloody = self.call_native(K_IS_BLOODY, &[a, b]).ok_or(())?;
        Ok((f32::from_bits(wet[0] as u32), bloody[0] != 0))
    }

    fn is_on_fire(&mut self, ped: gs::Ped) -> Result<bool, ()> {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return Err(());
        }
        self.call_native(K_IS_ON_FIRE, &[a, b])
            .map(|r| r[0] != 0)
            .ok_or(())
    }

    fn wet_copy(&mut self, ped: gs::Ped, what: grime::WetDo, step: u8) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        if what == grime::WetDo::Clear {
            self.call_native(K_CLEAR_WET, &[a, b]).is_some()
        } else {
            if self
                .call_native(K_SET_WET_HEIGHT, &[a, b, f32_bits(1.0)])
                .is_none()
            {
                return false;
            }
            self.call_native(
                K_SET_WETNESS,
                &[a, b, f32_bits(grime::wet_amount(step))],
            )
            .is_some()
        }
    }

    fn blood_copy(&mut self, ped: gs::Ped, what: grime::BloodDo) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        if what == grime::BloodDo::Clear {
            self.call_native(K_CLEAR_BLOOD, &[a, b]).is_some()
        } else {
            self.call_native(
                K_DAMAGE_PACK,
                &[
                    a,
                    b,
                    gs::K_BLOOD_PACK as u64,
                    f32_bits(0.0),
                    f32_bits(1.0),
                ],
            )
            .is_some()
        }
    }

    fn fire_copy(&mut self, ped: gs::Ped, what: grime::FireDo) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        if what == grime::FireDo::Light {
            self.call_native(
                K_LIGHT,
                &[a, b, f32_bits(1.0), minus_one(), 0],
            )
            .is_some()
        } else {
            self.call_native(K_PUT_OUT, &[a, b, 0, 0]).is_some()
        }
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

    fn remote(&mut self, net: u16) -> Option<gs::Remote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.get(&net).map(|rm| gs::Remote {
            kind: rm.spawn.kind,
            spawned: rm.spawn.spawned,
            stale: rm.spawn.stale,
            dead: false,
            ped: rm.spawn.ped,
            name: rm.name.clone(),
        })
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

impl<B: Backend> gs::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn entity_exists(&mut self, entity: gs::Ped) -> bool {
        self.backend.entity_exists(entity)
    }

    fn entity_dead(&mut self, entity: gs::Ped) -> bool {
        self.backend.entity_dead(entity)
    }

    fn remote(&mut self, net: u16) -> Option<gs::Remote> {
        self.backend.remote(net)
    }

    fn read_grime(&mut self, ped: gs::Ped) -> Result<(f32, bool), ()> {
        self.backend.read_grime(ped)
    }

    fn is_on_fire(&mut self, ped: gs::Ped) -> Result<bool, ()> {
        self.backend.is_on_fire(ped)
    }

    fn wet_copy(&mut self, ped: gs::Ped, what: grime::WetDo, step: u8) -> bool {
        self.backend.wet_copy(ped, what, step)
    }

    fn blood_copy(&mut self, ped: gs::Ped, what: grime::BloodDo) -> bool {
        self.backend.blood_copy(ped, what)
    }

    fn fire_copy(&mut self, ped: gs::Ped, what: grime::FireDo) -> bool {
        self.backend.fire_copy(ped, what)
    }

    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(net, node, &data);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<gs::GrimeSync>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut gs::GrimeSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(gs::GrimeSync::new);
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

pub fn broken() -> bool {
    with_state(|state, _| state.broken)
}

pub fn fire_broken() -> bool {
    with_state(|state, _| state.fire_broken)
}

pub fn theirs_count() -> usize {
    with_state(|state, _| state.theirs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::grimesync::{Host as _, Remote};
    use vimp_client::wire::ENTITY_PLAYER;

    struct NativeMock {
        calls: Vec<(u64, Vec<u64>)>,
        native: BTreeMap<u64, Option<[u64; 4]>>,
        cells: BTreeMap<u64, (u64, u64)>,
        keys: BTreeMap<(u64, u64), u64>,
    }

    impl NativeMock {
        fn new() -> Self {
            NativeMock {
                calls: Vec::new(),
                native: BTreeMap::new(),
                cells: BTreeMap::new(),
                keys: BTreeMap::new(),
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

        fn remote(&mut self, _net: u16) -> Option<Remote> {
            None
        }

        fn push_node(&mut self, _net: u16, _node: u8, _data: &[u8]) {}

        fn log(&mut self, _line: &str) {}
    }

    struct Mock {
        id: i32,
        me: u64,
        remotes: BTreeMap<u16, Remote>,
        exists: BTreeSet<gs::Ped>,
        dead: BTreeSet<gs::Ped>,
        reads: BTreeMap<gs::Ped, Result<(f32, bool), ()>>,
        fires: BTreeMap<gs::Ped, Result<bool, ()>>,
        fail_wet: BTreeSet<gs::Ped>,
        fail_blood: BTreeSet<gs::Ped>,
        fail_fire: BTreeSet<gs::Ped>,
        read_calls: Vec<gs::Ped>,
        fire_read_calls: Vec<gs::Ped>,
        wet_calls: Vec<(gs::Ped, grime::WetDo, u8)>,
        blood_calls: Vec<(gs::Ped, grime::BloodDo)>,
        fire_calls: Vec<(gs::Ped, grime::FireDo)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                me: 50,
                remotes: BTreeMap::new(),
                exists: BTreeSet::new(),
                dead: BTreeSet::new(),
                reads: BTreeMap::new(),
                fires: BTreeMap::new(),
                fail_wet: BTreeSet::new(),
                fail_blood: BTreeSet::new(),
                fail_fire: BTreeSet::new(),
                read_calls: Vec::new(),
                fire_read_calls: Vec::new(),
                wet_calls: Vec::new(),
                blood_calls: Vec::new(),
                fire_calls: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn remote(&mut self, id: u16, ped: gs::Ped, name: &str) {
            self.remotes.insert(
                id,
                Remote {
                    kind: ENTITY_PLAYER,
                    spawned: true,
                    stale: false,
                    dead: false,
                    ped,
                    name: name.to_string(),
                },
            );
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

        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes.get(&net).cloned()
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

        fn entity_exists(&mut self, ped: gs::Ped) -> bool {
            self.exists.contains(&ped)
        }

        fn entity_dead(&mut self, ped: gs::Ped) -> bool {
            self.dead.contains(&ped)
        }

        fn read_grime(&mut self, ped: gs::Ped) -> Result<(f32, bool), ()> {
            self.read_calls.push(ped);
            self.reads.get(&ped).copied().unwrap_or(Ok((0.0, false)))
        }

        fn is_on_fire(&mut self, ped: gs::Ped) -> Result<bool, ()> {
            self.fire_read_calls.push(ped);
            self.fires.get(&ped).copied().unwrap_or(Ok(false))
        }

        fn wet_copy(&mut self, ped: gs::Ped, what: grime::WetDo, step: u8) -> bool {
            self.wet_calls.push((ped, what, step));
            !self.fail_wet.contains(&ped)
        }

        fn blood_copy(&mut self, ped: gs::Ped, what: grime::BloodDo) -> bool {
            self.blood_calls.push((ped, what));
            !self.fail_blood.contains(&ped)
        }

        fn fire_copy(&mut self, ped: gs::Ped, what: grime::FireDo) -> bool {
            self.fire_calls.push((ped, what));
            if self.fail_fire.contains(&ped) {
                return false;
            }
            match what {
                grime::FireDo::Light => {
                    self.fires.insert(ped, Ok(true));
                }
                grime::FireDo::PutOut => {
                    self.fires.insert(ped, Ok(false));
                }
                grime::FireDo::None => {}
            }
            true
        }
    }

    fn state(wet: u8, bloody: bool, on_fire: bool, tells_fire: bool) -> grime::State {
        grime::State {
            wet,
            bloody,
            on_fire,
            tells_fire,
        }
    }

    #[test]
    fn default_backend_maps_natives_packs_args_and_faults() {
        let mut b = NativeMock::new();
        b.add(10, 0x10);
        b.add(20, 0x20);
        b.set(PLAYER_PED_ID, Some([0x10, 0x11, 0, 0]));
        assert_eq!(b.player_ped(), 10);
        assert_eq!(b.calls.last().unwrap(), &(PLAYER_PED_ID, vec![]));

        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        assert!(b.entity_exists(10));
        assert_eq!(b.calls.last().unwrap(), &(DOES_ENTITY_EXIST, vec![0x10, 0x11]));
        let before = b.calls.len();
        assert!(!b.entity_exists(0));
        assert!(!b.entity_exists(999));
        assert_eq!(b.calls.len(), before);

        b.set(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
        assert!(b.entity_dead(20));
        assert_eq!(b.calls.last().unwrap(), &(IS_ENTITY_DEAD, vec![0x20, 0x21]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        assert!(!b.entity_dead(20));
        assert!(!b.entity_dead(999));

        b.set(K_GET_WETNESS, Some([f32_bits(0.5), 0, 0, 0]));
        b.set(K_IS_BLOODY, Some([0, 0, 0, 0]));
        assert_eq!(b.read_grime(10), Ok((0.5, false)));
        assert_eq!(b.calls[b.calls.len() - 2], (K_GET_WETNESS, vec![0x10, 0x11]));
        assert_eq!(b.calls.last().unwrap(), &(K_IS_BLOODY, vec![0x10, 0x11]));
        let before = b.calls.len();
        assert_eq!(b.read_grime(999), Err(()));
        assert_eq!(b.calls.len(), before);
        b.set(K_GET_WETNESS, None);
        let bloody_calls = b.count(K_IS_BLOODY);
        assert_eq!(b.read_grime(10), Err(()));
        assert_eq!(b.count(K_IS_BLOODY), bloody_calls);
        b.set(K_GET_WETNESS, Some([f32_bits(1.0), 0, 0, 0]));
        b.set(K_IS_BLOODY, Some([1, 0, 0, 0]));
        assert_eq!(b.read_grime(10), Ok((1.0, true)));
        b.set(K_IS_BLOODY, None);
        assert_eq!(b.read_grime(10), Err(()));

        b.set(K_IS_ON_FIRE, Some([1, 0, 0, 0]));
        assert_eq!(b.is_on_fire(10), Ok(true));
        assert_eq!(b.calls.last().unwrap(), &(K_IS_ON_FIRE, vec![0x10, 0x11]));
        b.set(K_IS_ON_FIRE, None);
        assert_eq!(b.is_on_fire(10), Err(()));
        assert_eq!(b.is_on_fire(999), Err(()));

        let one = f32_bits(1.0);
        let zero = f32_bits(0.0);
        let m1 = minus_one();
        let amount = f32_bits(grime::wet_amount(5));
        b.set(K_SET_WET_HEIGHT, Some([0, 0, 0, 0]));
        b.set(K_SET_WETNESS, Some([0, 0, 0, 0]));
        assert!(b.wet_copy(10, grime::WetDo::Set, 5));
        assert_eq!(
            b.calls[b.calls.len() - 2],
            (K_SET_WET_HEIGHT, vec![0x10, 0x11, one])
        );
        assert_eq!(
            b.calls.last().unwrap(),
            &(K_SET_WETNESS, vec![0x10, 0x11, amount])
        );
        b.set(K_SET_WET_HEIGHT, None);
        let wet_calls = b.count(K_SET_WETNESS);
        assert!(!b.wet_copy(10, grime::WetDo::Set, 5));
        assert_eq!(b.count(K_SET_WETNESS), wet_calls);
        b.set(K_CLEAR_WET, Some([0, 0, 0, 0]));
        assert!(b.wet_copy(10, grime::WetDo::Clear, 0));
        assert_eq!(b.calls.last().unwrap(), &(K_CLEAR_WET, vec![0x10, 0x11]));
        b.set(K_CLEAR_WET, None);
        assert!(!b.wet_copy(10, grime::WetDo::Clear, 0));
        assert!(!b.wet_copy(999, grime::WetDo::Set, 5));

        b.set(K_DAMAGE_PACK, Some([0, 0, 0, 0]));
        assert!(b.blood_copy(10, grime::BloodDo::Apply));
        assert_eq!(
            b.calls.last().unwrap(),
            &(
                K_DAMAGE_PACK,
                vec![0x10, 0x11, gs::K_BLOOD_PACK as u64, zero, one]
            )
        );
        b.set(K_DAMAGE_PACK, None);
        assert!(!b.blood_copy(10, grime::BloodDo::Apply));
        b.set(K_CLEAR_BLOOD, Some([0, 0, 0, 0]));
        assert!(b.blood_copy(10, grime::BloodDo::Clear));
        assert_eq!(b.calls.last().unwrap(), &(K_CLEAR_BLOOD, vec![0x10, 0x11]));
        b.set(K_CLEAR_BLOOD, None);
        assert!(!b.blood_copy(10, grime::BloodDo::Clear));
        assert!(!b.blood_copy(999, grime::BloodDo::Apply));

        b.set(K_LIGHT, Some([0, 0, 0, 0]));
        assert!(b.fire_copy(10, grime::FireDo::Light));
        assert_eq!(
            b.calls.last().unwrap(),
            &(K_LIGHT, vec![0x10, 0x11, one, m1, 0])
        );
        b.set(K_LIGHT, None);
        assert!(!b.fire_copy(10, grime::FireDo::Light));
        b.set(K_PUT_OUT, Some([0, 0, 0, 0]));
        assert!(b.fire_copy(10, grime::FireDo::PutOut));
        assert_eq!(
            b.calls.last().unwrap(),
            &(K_PUT_OUT, vec![0x10, 0x11, 0, 0])
        );
        b.set(K_PUT_OUT, None);
        assert!(!b.fire_copy(10, grime::FireDo::PutOut));
        assert!(!b.fire_copy(999, grime::FireDo::Light));
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 5;
        b.me = 10;
        b.exists.insert(10);
        b.remotes.insert(
            3,
            Remote {
                kind: ENTITY_PLAYER,
                spawned: true,
                stale: false,
                dead: false,
                ped: 30,
                name: "casey".to_string(),
            },
        );
        b.fires.insert(10, Ok(false));
        {
            let mut h = Host::new(&mut b);
            assert_eq!(h.player_ped(), 10);
            assert_eq!(h.my_id(), 5);
            assert!(h.entity_exists(10));
            assert!(!h.entity_dead(10));
            assert_eq!(h.remote(3).unwrap().ped, 30);
            assert!(h.remote(99).is_none());
            assert_eq!(h.read_grime(10), Ok((0.0, false)));
            assert_eq!(h.is_on_fire(10), Ok(false));
            assert!(h.wet_copy(10, grime::WetDo::Set, 4));
            assert!(h.blood_copy(10, grime::BloodDo::Apply));
            assert!(h.fire_copy(10, grime::FireDo::Light));
            h.push_node(5, grime::NODE_GRIME, vec![5, 4]);
            h.log("line".to_string());
        }
        assert_eq!(b.wet_calls, vec![(10, grime::WetDo::Set, 4)]);
        assert_eq!(b.blood_calls, vec![(10, grime::BloodDo::Apply)]);
        assert_eq!(b.fire_calls, vec![(10, grime::FireDo::Light)]);
        assert_eq!(b.nodes, vec![(5, grime::NODE_GRIME, vec![5, 4])]);
        assert_eq!(b.logs, vec!["line".to_string()]);
    }

    #[test]
    fn state_ours_gates_sends_cadence_and_latches_faults() {
        let me = 50;
        let mut b = Mock::new();
        b.id = -1;
        b.exists.insert(me);
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            st.ours(&mut h, me, 1000);
            assert!(h.backend.read_calls.is_empty());
            assert!(h.backend.fire_read_calls.is_empty());
            assert!(h.backend.nodes.is_empty());

            h.backend.id = 3;
            h.backend.exists.remove(&me);
            st.ours(&mut h, me, 1000);
            assert!(h.backend.read_calls.is_empty());
            assert!(h.backend.nodes.is_empty());

            h.backend.exists.insert(me);
            h.backend.dead.insert(me);
            st.ours(&mut h, me, 1000);
            assert!(h.backend.read_calls.is_empty());
            assert!(h.backend.nodes.is_empty());

            h.backend.dead.remove(&me);
            h.backend.reads.insert(me, Ok((0.5, false)));
            h.backend.fires.insert(me, Ok(false));
            st.ours(&mut h, me, 1000);
            assert_eq!(h.backend.nodes, vec![(3, grime::NODE_GRIME, vec![8, 4])]);
            assert_eq!(h.backend.read_calls, vec![me]);
            assert_eq!(h.backend.fire_read_calls, vec![me]);

            h.backend.reads.insert(me, Ok((0.8, false)));
            st.ours(&mut h, me, 1200);
            assert_eq!(h.backend.nodes.len(), 1);
            st.ours(&mut h, me, 1500);
            assert_eq!(h.backend.nodes.len(), 2);
            assert_eq!(h.backend.nodes[1].2, vec![12, 4]);

            h.backend.reads.insert(me, Ok((1.0, true)));
            h.backend.fires.insert(me, Ok(true));
            st.ours(&mut h, me, 1700);
            assert_eq!(h.backend.nodes.len(), 2);
            st.ours(&mut h, me, 2000);
            assert_eq!(h.backend.nodes.len(), 3);
            assert_eq!(h.backend.nodes[2].2, vec![15, 7]);

            h.backend.reads.insert(me, Ok((0.0, false)));
            h.backend.fires.insert(me, Ok(false));
            st.ours(&mut h, me, 2500);
            assert_eq!(h.backend.nodes.len(), 4);
            assert_eq!(h.backend.nodes[3].2, vec![0, 4]);
            st.ours(&mut h, me, 12500);
            assert_eq!(h.backend.nodes.len(), 5);
            assert_eq!(h.backend.nodes[4].2, vec![0, 4]);
            assert_eq!(st.sent.sent_when, 12500);

            h.backend.fires.insert(me, Err(()));
            let fire_reads = h.backend.fire_read_calls.len();
            st.ours(&mut h, me, 12600);
            assert!(st.fire_broken);
            assert!(!st.broken);
            assert_eq!(h.backend.nodes.len(), 5);
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: reading whether we burn faulted (guarded): players on fire are not shared"
                        .to_string()
                ]
            );
            assert_eq!(h.backend.fire_read_calls.len(), fire_reads + 1);
            st.ours(&mut h, me, 13000);
            assert_eq!(h.backend.nodes.len(), 6);
            assert_eq!(h.backend.nodes[5].2, vec![0, 0]);
            assert_eq!(h.backend.fire_read_calls.len(), fire_reads + 1);

            h.backend.reads.insert(me, Err(()));
            let reads = h.backend.read_calls.len();
            st.ours(&mut h, me, 14000);
            assert!(st.broken);
            assert_eq!(h.backend.read_calls.len(), reads + 1);
            assert_eq!(h.backend.nodes.len(), 6);
            assert_eq!(h.backend.logs.len(), 2);
            assert_eq!(
                h.backend.logs[1],
                "grime: reading our wetness or blood faulted (guarded): wet and bloody clothes are not shared"
            );
            st.ours(&mut h, me, 20000);
            assert_eq!(h.backend.read_calls.len(), reads + 1);
        }
    }

    #[test]
    fn state_theirs_wet_cadence_clear_new_copy_and_prune() {
        let id = 7;
        let ped = 30;
        let mut b = Mock::new();
        b.remote(id, ped, "alice");
        b.exists.insert(ped);
        b.reads.insert(ped, Ok((0.0, false)));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(5, false, false, true))
            ));
            assert_eq!(
                h.backend.logs,
                vec!["grime: player 7 is wet (5 of 15): its copy is wetted".to_string()]
            );
            assert_eq!(st.theirs[&id].s.wet, 5);
            assert!(st.theirs[&id].have);
            assert!(st.theirs[&id].said_wet);
            assert!(!st.theirs[&id].said_bloody);

            st.theirs(&mut h, 1000);
            assert_eq!(st.theirs[&id].ped, ped);
            assert_eq!(st.theirs[&id].wet_at, 1000);
            assert_eq!(h.backend.wet_calls, vec![(ped, grime::WetDo::Set, 5)]);
            assert!(h.backend.blood_calls.is_empty());
            assert!(h.backend.fire_calls.is_empty());
            assert_eq!(h.backend.fire_read_calls, vec![ped]);
            assert_eq!(h.backend.logs.len(), 1);

            st.theirs(&mut h, 1500);
            assert_eq!(h.backend.wet_calls.len(), 1);
            st.theirs(&mut h, 2000);
            assert_eq!(h.backend.wet_calls.len(), 2);
            assert_eq!(st.theirs[&id].wet_at, 2000);

            h.backend
                .reads
                .insert(ped, Ok((grime::wet_amount(5) + 0.05, false)));
            st.theirs(&mut h, 3500);
            assert_eq!(h.backend.wet_calls.len(), 2);
            assert_eq!(st.theirs[&id].wet_at, 2000);

            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, true))
            ));
            h.backend.reads.insert(ped, Ok((0.5, false)));
            st.theirs(&mut h, 4000);
            assert_eq!(
                h.backend.wet_calls.last(),
                Some(&(ped, grime::WetDo::Clear, 0))
            );
            assert_eq!(h.backend.wet_calls.len(), 3);
            assert_eq!(st.theirs[&id].wet_at, 4000);
            st.theirs(&mut h, 4500);
            assert_eq!(h.backend.wet_calls.len(), 3);

            let ped2 = 31;
            h.backend.remotes.get_mut(&id).unwrap().ped = ped2;
            h.backend.exists.insert(ped2);
            h.backend.reads.insert(ped2, Ok((0.0, false)));
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(5, false, false, true))
            ));
            assert_eq!(h.backend.logs.len(), 1);
            st.theirs(&mut h, 4600);
            assert_eq!(st.theirs[&id].ped, ped2);
            assert_eq!(st.theirs[&id].wet_at, 4600);
            assert_eq!(
                h.backend.wet_calls.last(),
                Some(&(ped2, grime::WetDo::Set, 5))
            );
            assert_eq!(h.backend.wet_calls.len(), 4);
            assert_eq!(h.backend.logs.len(), 1);
        }


    }

    #[test]
    fn state_theirs_blood_and_fire_apply_clear_and_log_cap() {
        let id = 8;
        let ped = 40;
        let mut b = Mock::new();
        b.remote(id, ped, "bob");
        b.exists.insert(ped);
        b.reads.insert(ped, Ok((0.0, false)));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, true, false, false))
            ));
            assert_eq!(
                h.backend.logs,
                vec!["grime: player 8 is bloody: its copy is bloodied".to_string()]
            );
            st.theirs(&mut h, 1000);
            assert_eq!(h.backend.blood_calls, vec![(ped, grime::BloodDo::Apply)]);
            assert_eq!(st.theirs[&id].blood.tries, 1);
            assert_eq!(st.theirs[&id].blood.tried_at, 1000);
            assert!(h.backend.fire_read_calls.is_empty());
            st.theirs(&mut h, 1500);
            assert_eq!(h.backend.blood_calls.len(), 1);
            st.theirs(&mut h, 6000);
            assert_eq!(h.backend.blood_calls.len(), 2);
            assert_eq!(st.theirs[&id].blood.tries, 2);
            st.theirs(&mut h, 12000);
            assert_eq!(h.backend.blood_calls.len(), 2);
            h.backend.reads.insert(ped, Ok((0.0, true)));
            st.theirs(&mut h, 13000);
            assert_eq!(h.backend.blood_calls.len(), 2);

            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, false))
            ));
            assert!(st.theirs[&id].blood.clear);
            assert!(!st.theirs[&id].blood.want);
            st.theirs(&mut h, 14000);
            assert_eq!(h.backend.blood_calls.len(), 3);
            assert_eq!(h.backend.blood_calls[2], (ped, grime::BloodDo::Clear));
            assert!(!st.theirs[&id].blood.clear);

            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, true, false, false))
            ));
            assert_eq!(st.theirs[&id].blood.tries, 0);
            h.backend.reads.insert(ped, Ok((0.0, false)));
            st.theirs(&mut h, 16000);
            assert_eq!(h.backend.blood_calls.len(), 4);
            assert_eq!(h.backend.blood_calls[3], (ped, grime::BloodDo::Apply));
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, false))
            ));
            st.theirs(&mut h, 17000);
            assert_eq!(h.backend.blood_calls.len(), 4);
            assert!(!st.theirs[&id].blood.clear);
            assert_eq!(h.backend.logs.len(), 1);
        }

        let id = 9;
        let ped = 50;
        let mut b = Mock::new();
        b.remote(id, ped, "carol");
        b.exists.insert(ped);
        b.reads.insert(ped, Ok((0.0, false)));
        b.fires.insert(ped, Ok(false));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, true, true))
            ));
            assert!(h.backend.logs.is_empty());
            st.theirs(&mut h, 1000);
            assert_eq!(h.backend.fire_calls, vec![(ped, grime::FireDo::Light)]);
            assert_eq!(h.backend.fire_read_calls, vec![ped]);
            assert_eq!(
                h.backend.logs,
                vec!["grime: player 9 (carol): its copy is set on fire, as its player".to_string()]
            );
            assert_eq!(st.said, 1);
            st.theirs(&mut h, 1500);
            assert_eq!(h.backend.fire_calls.len(), 1);
            h.backend.fires.insert(ped, Ok(false));
            st.theirs(&mut h, 2600);
            assert_eq!(h.backend.fire_calls.len(), 2);
            assert_eq!(h.backend.fire_calls[1], (ped, grime::FireDo::Light));
            assert_eq!(st.said, 2);
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, true))
            ));
            st.theirs(&mut h, 3000);
            assert_eq!(h.backend.fire_calls.len(), 3);
            assert_eq!(h.backend.fire_calls[2], (ped, grime::FireDo::PutOut));
            assert_eq!(
                h.backend.logs[2],
                "grime: player 9 (carol): its copy is put out, as its player"
            );
            h.backend.fires.insert(ped, Ok(true));
            st.theirs(&mut h, 4000);
            st.theirs(&mut h, 5000);
            assert_eq!(h.backend.fire_calls.len(), 3);
            st.theirs(&mut h, 5500);
            assert_eq!(h.backend.fire_calls.len(), 4);
            assert_eq!(h.backend.fire_calls[3], (ped, grime::FireDo::PutOut));
            assert_eq!(
                h.backend.logs[3],
                "grime: player 9 (carol): its copy is put out, as its player"
            );
            h.backend.fires.insert(ped, Ok(false));
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, true, false))
            ));
            let reads = h.backend.fire_read_calls.len();
            st.theirs(&mut h, 6000);
            assert_eq!(h.backend.fire_read_calls.len(), reads);
            assert_eq!(h.backend.fire_calls.len(), 4);
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, true, true))
            ));
            st.theirs(&mut h, 6100);
            assert_eq!(h.backend.fire_calls.len(), 5);
            assert_eq!(h.backend.logs.len(), 5);
            assert_eq!(st.said, 5);
        }

        let id = 12;
        let ped = 70;
        let mut b = Mock::new();
        b.remote(id, ped, "dan");
        b.exists.insert(ped);
        b.reads.insert(ped, Ok((0.0, false)));
        b.fires.insert(ped, Ok(false));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                id,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, true, true))
            ));
            for i in 0..45u64 {
                h.backend.fires.insert(ped, Ok(false));
                st.theirs(&mut h, 1000 + i * 1500);
            }
            assert_eq!(h.backend.fire_calls.len(), 45);
            assert_eq!(h.backend.logs.len(), 40);
            assert_eq!(st.said, 45);
            assert_eq!(
                h.backend.logs[0],
                "grime: player 12 (dan): its copy is set on fire, as its player"
            );
            assert_eq!(
                h.backend.logs[39],
                "grime: player 12 (dan): its copy is set on fire, as its player"
            );
            let theirs_before = st.theirs.clone();
            st.hello();
            assert_eq!(st.said, 45);
            assert_eq!(st.theirs, theirs_before);
            h.backend.fires.insert(ped, Ok(false));
            st.theirs(&mut h, 1000 + 45 * 1500);
            assert_eq!(h.backend.fire_calls.len(), 46);
            assert_eq!(st.said, 46);
            assert_eq!(h.backend.logs.len(), 40);
        }
    }

    #[test]
    fn state_theirs_prunes_removed_ineligible_and_broken() {
        let mut b = Mock::new();
        b.remote(2, 20, "two");
        b.remote(3, 30, "three");
        b.remote(4, 40, "four");
        b.remote(5, 50, "five");
        b.remote(6, 60, "six");
        b.remote(7, 70, "seven");
        b.remotes.get_mut(&3).unwrap().kind = 3;
        b.remotes.get_mut(&4).unwrap().spawned = false;
        b.remotes.get_mut(&5).unwrap().stale = true;
        b.remotes.get_mut(&6).unwrap().dead = true;
        for ped in [20, 30, 40, 50, 60] {
            b.exists.insert(ped);
        }
        b.exists.insert(70);
        b.exists.remove(&70);
        let mut st = gs::GrimeSync::new();
        st.theirs.insert(1, gs::Theirs::default());
        st.theirs.insert(
            2,
            gs::Theirs {
                have: false,
                ..gs::Theirs::default()
            },
        );
        for id in 3..=7u16 {
            st.theirs.insert(
                id,
                gs::Theirs {
                    have: true,
                    ..gs::Theirs::default()
                },
            );
        }
        st.theirs.insert(
            9,
            gs::Theirs {
                have: true,
                ..gs::Theirs::default()
            },
        );
        {
            let mut h = Host::new(&mut b);
            st.theirs(&mut h, 1000);
        }
        let keys: Vec<u16> = st.theirs.keys().copied().collect();
        assert_eq!(keys, vec![2, 3, 4, 5, 6, 7]);
        assert!(b.read_calls.is_empty());
        assert!(b.fire_read_calls.is_empty());
        assert!(b.wet_calls.is_empty());
        assert!(b.blood_calls.is_empty());
        assert!(b.fire_calls.is_empty());
        assert!(b.logs.is_empty());

        let mut b = Mock::new();
        b.remote(2, 20, "two");
        let mut st = gs::GrimeSync::new();
        st.broken = true;
        st.theirs.insert(1, gs::Theirs::default());
        st.theirs.insert(
            2,
            gs::Theirs {
                have: true,
                ..gs::Theirs::default()
            },
        );
        {
            let mut h = Host::new(&mut b);
            st.theirs(&mut h, 1000);
        }
        let keys: Vec<u16> = st.theirs.keys().copied().collect();
        assert_eq!(keys, vec![2]);
        assert!(b.read_calls.is_empty());
        assert!(b.fire_read_calls.is_empty());
        assert!(b.logs.is_empty());
    }

    #[test]
    fn state_theirs_faults_latch_and_log_once() {
        let mut b = Mock::new();
        b.remote(7, 30, "a");
        b.exists.insert(30);
        b.reads.insert(30, Err(()));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                7,
                grime::NODE_GRIME,
                &grime::write(&state(5, false, false, true))
            ));
            h.backend.logs.clear();
            st.theirs(&mut h, 1000);
            assert!(st.broken);
            assert_eq!(st.theirs[&7].ped, 30);
            assert_eq!(st.theirs[&7].wet_at, 0);
            assert_eq!(st.theirs[&7].blood, grime::Blood::default());
            assert_eq!(st.theirs[&7].fire, grime::Fire::default());
            assert!(h.backend.wet_calls.is_empty());
            assert!(h.backend.blood_calls.is_empty());
            assert!(h.backend.fire_calls.is_empty());
            assert!(h.backend.fire_read_calls.is_empty());
            assert_eq!(h.backend.read_calls, vec![30]);
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: reading a copy's wetness or blood faulted (guarded): wet and bloody clothes are not shared"
                        .to_string()
                ]
            );
            st.theirs(&mut h, 2000);
            assert_eq!(h.backend.read_calls, vec![30]);
            assert_eq!(h.backend.logs.len(), 1);
        }

        let mut b = Mock::new();
        b.remote(7, 30, "a");
        b.exists.insert(30);
        b.reads.insert(30, Ok((0.0, false)));
        b.fail_wet.insert(30);
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                7,
                grime::NODE_GRIME,
                &grime::write(&state(5, false, false, true))
            ));
            h.backend.logs.clear();
            st.theirs(&mut h, 1000);
            assert!(st.broken);
            assert_eq!(st.theirs[&7].wet_at, 1000);
            assert_eq!(st.theirs[&7].blood, grime::Blood::default());
            assert_eq!(h.backend.wet_calls, vec![(30, grime::WetDo::Set, 5)]);
            assert!(h.backend.blood_calls.is_empty());
            assert!(h.backend.fire_read_calls.is_empty());
            assert!(h.backend.fire_calls.is_empty());
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: wetting a copy faulted (guarded): wet and bloody clothes are not shared"
                        .to_string()
                ]
            );
        }

        let mut b = Mock::new();
        b.remote(8, 40, "b");
        b.exists.insert(40);
        b.reads.insert(40, Ok((0.0, false)));
        b.fail_blood.insert(40);
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                8,
                grime::NODE_GRIME,
                &grime::write(&state(0, true, false, false))
            ));
            h.backend.logs.clear();
            st.theirs(&mut h, 1000);
            assert!(st.broken);
            assert_eq!(st.theirs[&8].blood.tries, 1);
            assert_eq!(st.theirs[&8].blood.tried_at, 1000);
            assert_eq!(h.backend.blood_calls, vec![(40, grime::BloodDo::Apply)]);
            assert!(h.backend.fire_read_calls.is_empty());
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: putting blood on a copy faulted (guarded): wet and bloody clothes are not shared"
                        .to_string()
                ]
            );
        }

        let mut b = Mock::new();
        b.remote(8, 40, "b");
        b.exists.insert(40);
        b.reads.insert(40, Ok((0.0, true)));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                8,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, false))
            ));
            st.theirs(&mut h, 1000);
            assert_eq!(st.theirs[&8].ped, 40);
            assert!(st.on_node(
                &mut h,
                8,
                grime::NODE_GRIME,
                &grime::write(&state(0, true, false, false))
            ));
            assert!(st.on_node(
                &mut h,
                8,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, false))
            ));
            assert!(st.theirs[&8].blood.clear);
            h.backend.fail_blood.insert(40);
            h.backend.logs.clear();
            st.theirs(&mut h, 2000);
            assert!(st.broken);
            assert!(!st.theirs[&8].blood.clear);
            assert!(!st.theirs[&8].blood.want);
            assert_eq!(h.backend.blood_calls, vec![(40, grime::BloodDo::Clear)]);
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: washing a copy's blood faulted (guarded): wet and bloody clothes are not shared"
                        .to_string()
                ]
            );
        }

        let mut b = Mock::new();
        b.remote(9, 50, "c");
        b.exists.insert(50);
        b.reads.insert(50, Ok((0.0, false)));
        b.fires.insert(50, Ok(false));
        b.fail_fire.insert(50);
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                9,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, true, true))
            ));
            st.theirs(&mut h, 1000);
            assert!(!st.broken);
            assert!(st.fire_broken);
            assert_eq!(h.backend.fire_calls, vec![(50, grime::FireDo::Light)]);
            assert_eq!(h.backend.fire_read_calls, vec![50]);
            assert_eq!(h.backend.logs.len(), 1);
            assert_eq!(
                h.backend.logs[0],
                "grime: setting a copy on fire faulted (guarded): players on fire are not shared"
            );
            h.backend.fail_fire.remove(&50);
            h.backend.fires.insert(50, Ok(false));
            st.theirs(&mut h, 2000);
            assert_eq!(h.backend.fire_read_calls.len(), 1);
            assert_eq!(h.backend.fire_calls.len(), 1);
            assert_eq!(h.backend.logs.len(), 1);
        }

        let mut b = Mock::new();
        b.remote(9, 50, "c");
        b.exists.insert(50);
        b.reads.insert(50, Ok((0.0, false)));
        b.fires.insert(50, Ok(true));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                9,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, true))
            ));
            st.theirs(&mut h, 1000);
            assert!(h.backend.fire_calls.is_empty());
            h.backend.fail_fire.insert(50);
            st.theirs(&mut h, 2500);
            assert!(st.fire_broken);
            assert!(!st.broken);
            assert_eq!(h.backend.fire_calls, vec![(50, grime::FireDo::PutOut)]);
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: putting a copy's fire out faulted (guarded): players on fire are not shared"
                        .to_string()
                ]
            );
            assert!(!st.theirs[&9].fire.lit);
        }

        let mut b = Mock::new();
        b.remote(10, 60, "e");
        b.exists.insert(60);
        b.reads.insert(60, Ok((0.0, false)));
        b.fires.insert(60, Err(()));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                10,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, true, true))
            ));
            st.theirs(&mut h, 1000);
            assert!(!st.broken);
            assert!(st.fire_broken);
            assert_eq!(h.backend.fire_read_calls, vec![60]);
            assert!(h.backend.fire_calls.is_empty());
            assert_eq!(
                h.backend.logs,
                vec![
                    "grime: reading whether a copy burns faulted (guarded): players on fire are not shared"
                        .to_string()
                ]
            );
            h.backend.fires.insert(60, Ok(true));
            st.theirs(&mut h, 2000);
            assert_eq!(h.backend.fire_read_calls.len(), 1);
            assert!(h.backend.fire_calls.is_empty());
            assert_eq!(h.backend.logs.len(), 1);
        }
    }

    #[test]
    fn state_on_node_logs_first_turns_and_hello() {
        let mut b = Mock::new();
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(!st.on_node(
                &mut h,
                11,
                31,
                &grime::write(&state(3, false, false, false))
            ));
            assert!(st.theirs.is_empty());
            assert!(st.on_node(&mut h, 11, grime::NODE_GRIME, &[3]));
            assert!(st.theirs.is_empty());
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(3, false, false, false))
            ));
            assert_eq!(h.backend.logs.len(), 1);
            assert_eq!(
                h.backend.logs[0],
                "grime: player 11 is wet (3 of 15): its copy is wetted"
            );
            assert!(st.theirs[&11].said_wet);
            assert!(!st.theirs[&11].said_bloody);
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(0, false, false, false))
            ));
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(9, false, false, false))
            ));
            assert_eq!(h.backend.logs.len(), 1);
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(9, true, false, false))
            ));
            assert_eq!(h.backend.logs.len(), 2);
            assert_eq!(
                h.backend.logs[1],
                "grime: player 11 is bloody: its copy is bloodied"
            );
            assert!(st.theirs[&11].said_bloody);
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(9, false, false, false))
            ));
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(9, true, false, false))
            ));
            assert_eq!(h.backend.logs.len(), 2);
            assert!(st.on_node(
                &mut h,
                12,
                grime::NODE_GRIME,
                &grime::write(&state(2, false, false, false))
            ));
            assert_eq!(h.backend.logs.len(), 3);
            assert_eq!(
                h.backend.logs[2],
                "grime: player 12 is wet (2 of 15): its copy is wetted"
            );
            st.sent.done(&state(2, false, false, true), 500);
            st.hello();
            assert_eq!(st.sent, grime::Sender::default());
            assert!(st.theirs.contains_key(&11));
            assert!(st.on_node(
                &mut h,
                11,
                grime::NODE_GRIME,
                &grime::write(&state(5, false, false, false))
            ));
            assert_eq!(h.backend.logs.len(), 3);
        }
    }

    #[test]
    fn state_step_sends_ours_and_steps_theirs() {
        let me = 50;
        let mut b = Mock::new();
        b.id = 1;
        b.me = me;
        b.exists.insert(me);
        b.reads.insert(me, Ok((0.5, false)));
        b.fires.insert(me, Ok(false));
        b.remote(7, 30, "alice");
        b.exists.insert(30);
        b.reads.insert(30, Ok((0.0, false)));
        let mut st = gs::GrimeSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(st.on_node(
                &mut h,
                7,
                grime::NODE_GRIME,
                &grime::write(&state(5, false, false, false))
            ));
            st.step(&mut h, me, 1000);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(h.backend.nodes[0].2, vec![8, 4]);
            assert_eq!(h.backend.wet_calls, vec![(30, grime::WetDo::Set, 5)]);
            assert_eq!(st.sent.sent_when, 1000);
            let theirs_before = st.theirs.clone();
            st.hello();
            assert_eq!(st.sent, grime::Sender::default());
            assert_eq!(st.theirs, theirs_before);
            st.step(&mut h, me, 1100);
            assert_eq!(h.backend.nodes.len(), 2);
            assert_eq!(h.backend.nodes[1].2, vec![8, 4]);
            assert_eq!(st.sent.sent_when, 1100);
            assert_eq!(h.backend.wet_calls.len(), 1);
        }
    }
    #[test]
    fn global_state_node_reset_and_lock() {
        let _guard = lock_tests();
        reset_for_tests();
        assert!(!on_node(3, 31, &grime::write(&state(3, false, false, true))));
        assert_eq!(theirs_count(), 0);
        assert!(on_node(3, grime::NODE_GRIME, &grime::write(&state(3, false, false, true))));
        assert_eq!(theirs_count(), 1);
        assert!(!broken());
        assert!(!fire_broken());
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let st = guard.as_mut().unwrap();
            assert_eq!(st.theirs[&3].s.wet, 3);
            assert!(st.theirs[&3].said_wet);
            st.broken = true;
            st.fire_broken = true;
            st.said = 5;
            st.sent.done(&state(3, false, false, true), 777);
        }
        reset();
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let st = guard.as_ref().unwrap();
            assert_eq!(st.sent, grime::Sender::default());
            assert!(st.broken);
            assert!(st.fire_broken);
            assert_eq!(st.said, 5);
            assert_eq!(st.theirs.len(), 1);
        }
        assert!(broken());
        assert!(fire_broken());
        reset_for_tests();
    }
}
