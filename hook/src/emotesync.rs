use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::emotesync as es;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const K_DICT_LOADED: u64 = 0xFF64_BF35_D800_9017;
const K_REQUEST_DICT: u64 = 0xCDE0_6B4B_579D_5D52;
const K_PLAY_SCRIPTED: u64 = 0xB818_030E_885E_113A;
const K_PLAYING_ANIM: u64 = 0x593B_6EB7_211B_62A3;
const K_STOP_ANIM: u64 = 0x2BF1_5FF5_6800_C95E;
const K_POINT_BLEND_OUT: f32 = 0.125;
const K_ANIM_BLOCK: usize = 0x200;

#[repr(align(16))]
struct AnimBlock([u8; K_ANIM_BLOCK]);

impl AnimBlock {
    fn new(dict: u32, clip: u32, duration_ms: i32) -> Self {
        let mut block = AnimBlock([0u8; K_ANIM_BLOCK]);
        block.0[0x08..0x0C].copy_from_slice(&dict.to_le_bytes());
        block.0[0x0C..0x10].copy_from_slice(&clip.to_le_bytes());
        block.0[0x18..0x1C].copy_from_slice(&1.0f32.to_bits().to_le_bytes());
        block.0[0x1C..0x20].copy_from_slice(&1.0f32.to_bits().to_le_bytes());
        let duration = if duration_ms > 0 {
            duration_ms as u32
        } else {
            0xFFFF_FFFF
        };
        block.0[0x28..0x2C].copy_from_slice(&duration.to_le_bytes());
        block.0[0x38..0x3C].copy_from_slice(&0x4000u32.to_le_bytes());
        block
    }
}

fn cells_valid(a: u64, b: u64) -> bool {
    a != 0 || b != 0
}

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;
    fn shared_now(&mut self, now: u64) -> u32;
    fn ped_id(&mut self, ped: es::Ped) -> u32;
    fn push_node(&mut self, to: u16, node: u8, data: &[u8]);
    fn log(&mut self, line: &str);

    fn player_ped(&mut self) -> es::Ped {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_valid(&mut self, ped: es::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        cells_valid(a, b)
    }

    fn entity_dead(&mut self, ped: es::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(IS_ENTITY_DEAD, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn ped_in_any_vehicle(&mut self, ped: es::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
            .is_some_and(|r| r[0] != 0)
    }

    fn ped_ragdoll(&mut self, ped: es::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return false;
        }
        self.call_native(IS_PED_RAGDOLL, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn dict_exists(&mut self, dict: u32) -> bool {
        self.call_native(es::K_DICT_EXISTS, &[u64::from(dict)])
            .is_some_and(|r| r[0] != 0)
    }

    fn dict_loaded(&mut self, dict: u32) -> bool {
        self.call_native(K_DICT_LOADED, &[u64::from(dict)])
            .is_some_and(|r| r[0] != 0)
    }

    fn playing_anim(&mut self, ped: es::Ped, dict: u32, clip: u32) -> i32 {
        let (a, b) = self.entity_of(ped);
        match self.call_native(
            K_PLAYING_ANIM,
            &[a, b, u64::from(dict), u64::from(clip), 1],
        ) {
            Some(ret) => {
                if ret[0] != 0 {
                    1
                } else {
                    0
                }
            }
            None => -1,
        }
    }

    fn play_on(&mut self, ped: es::Ped, dict: u32, clip: u32, duration_ms: i32) -> bool {
        let (a, b) = self.entity_of(ped);
        let block = AnimBlock::new(dict, clip, duration_ms);
        let ptr = block.0.as_ptr() as usize as u64;
        self.call_native(K_PLAY_SCRIPTED, &[a, b, ptr]).is_some()
    }

    fn request_dict(&mut self, dict: u32) -> bool {
        self.call_native(K_REQUEST_DICT, &[u64::from(dict)])
            .is_some()
    }

    fn stop_anim(&mut self, ped: es::Ped, dict: u32, clip: u32) -> bool {
        let (a, b) = self.entity_of(ped);
        self.call_native(
            K_STOP_ANIM,
            &[
                a,
                b,
                u64::from(dict),
                u64::from(clip),
                u64::from(K_POINT_BLEND_OUT.to_bits()),
            ],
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
        crate::script_worker::key_of(vimp_client::scripts::env::Entity { a, b })
    }

    fn my_id(&mut self) -> i32 {
        crate::session::app().my_id.load(Ordering::Relaxed)
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }

    fn shared_now(&mut self, now: u64) -> u32 {
        let app = crate::session::app();
        if app.clock_have.load(Ordering::Relaxed) {
            let offset = app.clock_offset.load(Ordering::Relaxed);
            now.wrapping_add(offset as u64) as u32
        } else {
            now as u32
        }
    }

    fn ped_id(&mut self, ped: es::Ped) -> u32 {
        crate::script_worker::ped_id_of(ped)
    }

    fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
        crate::session::push_node(to, node, data);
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

    pub fn player_ped(&mut self) -> es::Ped {
        self.backend.player_ped()
    }
}

impl<B: Backend> es::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn now_ms(&mut self) -> u64 {
        self.backend.now_ms()
    }

    fn shared_now(&mut self, now: u64) -> u32 {
        self.backend.shared_now(now)
    }

    fn ped_valid(&mut self, ped: es::Ped) -> bool {
        self.backend.ped_valid(ped)
    }

    fn entity_dead(&mut self, ped: es::Ped) -> bool {
        self.backend.entity_dead(ped)
    }

    fn ped_in_any_vehicle(&mut self, ped: es::Ped) -> bool {
        self.backend.ped_in_any_vehicle(ped)
    }

    fn ped_ragdoll(&mut self, ped: es::Ped) -> bool {
        self.backend.ped_ragdoll(ped)
    }

    fn dict_exists(&mut self, dict: u32) -> bool {
        self.backend.dict_exists(dict)
    }

    fn dict_loaded(&mut self, dict: u32) -> bool {
        self.backend.dict_loaded(dict)
    }

    fn playing_anim(&mut self, ped: es::Ped, dict: u32, clip: u32) -> i32 {
        self.backend.playing_anim(ped, dict, clip)
    }

    fn play_on(&mut self, ped: es::Ped, dict: u32, clip: u32, duration_ms: i32) -> bool {
        self.backend.play_on(ped, dict, clip, duration_ms)
    }

    fn request_dict(&mut self, dict: u32) -> bool {
        self.backend.request_dict(dict)
    }

    fn stop_anim(&mut self, ped: es::Ped, dict: u32, clip: u32) -> bool {
        self.backend.stop_anim(ped, dict, clip)
    }

    fn ped_id(&mut self, ped: es::Ped) -> u32 {
        self.backend.ped_id(ped)
    }

    fn push_node(&mut self, to: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(to, node, &data);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<es::EmoteSync>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut es::EmoteSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(es::EmoteSync::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn play(dict: u32, clip: u32, duration_ms: i32) -> Result<(), &'static str> {
    with_state(|state, host| {
        let me = host.player_ped();
        state.play(host, me, dict, clip, duration_ms)
    })
}

pub fn step(now: u64) {
    with_state(|state, host| {
        let me = host.player_ped();
        state.step(host, me, now);
    });
}

pub fn on_node(from: u16, node: u8, data: &[u8]) -> bool {
    with_state(|state, _| state.on_node(from, node, data))
}

pub fn forget(id: u16) {
    with_state(|state, _| state.forget(id));
}

pub fn hello() {
    with_state(|state, _| state.hello());
}

pub fn reset() {
    with_state(|state, _| state.hello());
}

pub fn lines() -> i32 {
    with_state(|state, _| state.lines)
}

pub fn theirs_count() -> usize {
    with_state(|state, _| state.theirs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::emote::{self, Clip, Do, Mine, NODE_EMOTE, Theirs};
    use vimp_client::emotesync::Remote;

    struct Mock {
        id: i32,
        now: u64,
        shared_off: u32,
        me: u64,
        entities: BTreeMap<u64, (u64, u64)>,
        cells_to_key: BTreeMap<(u64, u64), u64>,
        dead: BTreeSet<(u64, u64)>,
        in_veh: BTreeSet<(u64, u64)>,
        ragdoll: BTreeSet<(u64, u64)>,
        dict_exists: BTreeMap<u32, bool>,
        dict_loaded: BTreeMap<u32, bool>,
        ped_ids: BTreeMap<u64, u32>,
        playing: BTreeMap<(u64, u32, u32), i32>,
        plays: Vec<(u64, u32, u32, i32)>,
        blocks: Vec<(u64, Vec<u8>)>,
        requests: Vec<u32>,
        stops: Vec<(u64, u32, u32)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
        calls: Vec<(u64, Vec<u64>)>,
        faults: BTreeSet<u64>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now: 0,
                shared_off: 0,
                me: 0,
                entities: BTreeMap::new(),
                cells_to_key: BTreeMap::new(),
                dead: BTreeSet::new(),
                in_veh: BTreeSet::new(),
                ragdoll: BTreeSet::new(),
                dict_exists: BTreeMap::new(),
                dict_loaded: BTreeMap::new(),
                ped_ids: BTreeMap::new(),
                playing: BTreeMap::new(),
                plays: Vec::new(),
                blocks: Vec::new(),
                requests: Vec::new(),
                stops: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
                calls: Vec::new(),
                faults: BTreeSet::new(),
            }
        }

        fn add_entity(&mut self, key: u64, a: u64, b: u64) {
            self.entities.insert(key, (a, b));
            self.cells_to_key.insert((a, b), key);
        }

        fn cells(&self, key: u64) -> (u64, u64) {
            if key == 0 {
                return (0, 0);
            }
            self.entities.get(&key).copied().unwrap_or((0, 0))
        }

        fn mark_dead(&mut self, key: u64) {
            let cells = self.cells(key);
            self.dead.insert(cells);
        }

        fn mark_in_veh(&mut self, key: u64) {
            let cells = self.cells(key);
            self.in_veh.insert(cells);
        }

        fn mark_ragdoll(&mut self, key: u64) {
            let cells = self.cells(key);
            self.ragdoll.insert(cells);
        }

        fn key(&self, a: u64, b: u64) -> u64 {
            if a == 0 && b == 0 {
                return 0;
            }
            self.cells_to_key.get(&(a, b)).copied().unwrap_or(0)
        }

        fn last_args(&self, id: u64) -> Option<Vec<u64>> {
            self.calls
                .iter()
                .rev()
                .find(|(call, _)| *call == id)
                .map(|(_, args)| args.clone())
        }

        fn count_calls(&self, id: u64) -> usize {
            self.calls.iter().filter(|(call, _)| *call == id).count()
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            if id != K_PLAY_SCRIPTED && self.faults.contains(&id) {
                return None;
            }
            match id {
                PLAYER_PED_ID => {
                    let (a, b) = self.cells(self.me);
                    Some([a, b, 0, 0])
                }
                IS_ENTITY_DEAD => {
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.dead.contains(&cells)), 0, 0, 0])
                }
                IS_PED_IN_ANY_VEHICLE => {
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.in_veh.contains(&cells)), 0, 0, 0])
                }
                IS_PED_RAGDOLL => {
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.ragdoll.contains(&cells)), 0, 0, 0])
                }
                es::K_DICT_EXISTS => {
                    let dict = args[0] as u32;
                    Some([u64::from(self.dict_exists.get(&dict).copied().unwrap_or(false)), 0, 0, 0])
                }
                K_DICT_LOADED => {
                    let dict = args[0] as u32;
                    Some([u64::from(self.dict_loaded.get(&dict).copied().unwrap_or(false)), 0, 0, 0])
                }
                K_PLAYING_ANIM => {
                    let key = self.key(args[0], args[1]);
                    let dict = args[2] as u32;
                    let clip = args[3] as u32;
                    let value = self.playing.get(&(key, dict, clip)).copied().unwrap_or(0);
                    Some([value as u32 as u64, 0, 0, 0])
                }
                K_PLAY_SCRIPTED => {
                    if args.len() >= 3 && args[2] != 0 {
                        let start = args[2] as usize as *const u8;
                        let mut bytes = vec![0u8; K_ANIM_BLOCK];
                        unsafe {
                            std::ptr::copy_nonoverlapping(start, bytes.as_mut_ptr(), K_ANIM_BLOCK);
                        }
                        let u32_at = |b: &[u8], off: usize| {
                            u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
                        };
                        let dur = u32_at(&bytes, 0x28) as i32;
                        let dict = u32_at(&bytes, 0x08);
                        let clip = u32_at(&bytes, 0x0C);
                        self.blocks.push((args[2], bytes));
                        self.plays
                            .push((self.key(args[0], args[1]), dict, clip, dur));
                    }
                    if self.faults.contains(&K_PLAY_SCRIPTED) {
                        return None;
                    }
                    Some([0; 4])
                }
                K_REQUEST_DICT => {
                    self.requests.push(args[0] as u32);
                    Some([0; 4])
                }
                K_STOP_ANIM => {
                    let key = self.key(args[0], args[1]);
                    self.stops.push((key, args[2] as u32, args[3] as u32));
                    Some([0; 4])
                }
                _ => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.cells(key)
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
            self.key(a, b)
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn shared_now(&mut self, now: u64) -> u32 {
            (now as u32).wrapping_add(self.shared_off)
        }

        fn ped_id(&mut self, ped: es::Ped) -> u32 {
            self.ped_ids.get(&ped).copied().unwrap_or(0)
        }

        fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
            self.nodes.push((to, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn default_backend_maps_natives_block_and_faults() {
        let mut b = Mock::new();
        for key in [7u64, 50] {
            b.add_entity(key, 0x100 + key, 0x200 + key);
        }
        b.me = 50;
        assert_eq!(b.player_ped(), 50);
        assert_eq!(b.last_args(PLAYER_PED_ID), Some(Vec::new()));

        let cells7 = b.cells(7);
        assert!(b.ped_valid(7));
        assert!(!b.ped_valid(0));
        assert!(!b.ped_valid(99));
        b.dead.insert(cells7);
        assert!(b.entity_dead(7));
        assert_eq!(b.last_args(IS_ENTITY_DEAD), Some(vec![cells7.0, cells7.1]));
        b.in_veh.insert(cells7);
        assert!(b.ped_in_any_vehicle(7));
        assert_eq!(
            b.last_args(IS_PED_IN_ANY_VEHICLE),
            Some(vec![cells7.0, cells7.1, 0, 0, 0])
        );
        b.ragdoll.insert(cells7);
        assert!(b.ped_ragdoll(7));
        assert_eq!(b.last_args(IS_PED_RAGDOLL), Some(vec![cells7.0, cells7.1]));

        let calls = b.calls.len();
        assert!(!b.entity_dead(0));
        assert!(!b.ped_in_any_vehicle(0));
        assert!(!b.ped_ragdoll(0));
        assert_eq!(b.calls.len(), calls);
        b.dead.clear();
        b.in_veh.clear();
        b.ragdoll.clear();

        b.dict_exists.insert(0x1234, true);
        b.dict_loaded.insert(0x1234, true);
        assert!(b.dict_exists(0x1234));
        assert_eq!(b.last_args(es::K_DICT_EXISTS), Some(vec![0x1234]));
        assert!(b.dict_loaded(0x1234));
        assert_eq!(b.last_args(K_DICT_LOADED), Some(vec![0x1234]));
        b.faults.insert(es::K_DICT_EXISTS);
        assert!(!b.dict_exists(0x1234));
        b.faults.remove(&es::K_DICT_EXISTS);
        b.faults.insert(K_DICT_LOADED);
        assert!(!b.dict_loaded(0x1234));
        b.faults.remove(&K_DICT_LOADED);

        b.playing.insert((7, 0xA, 0xB), 1);
        assert_eq!(b.playing_anim(7, 0xA, 0xB), 1);
        assert_eq!(
            b.last_args(K_PLAYING_ANIM),
            Some(vec![cells7.0, cells7.1, 0xA, 0xB, 1])
        );
        b.playing.insert((7, 0xA, 0xB), 0);
        assert_eq!(b.playing_anim(7, 0xA, 0xB), 0);
        b.faults.insert(K_PLAYING_ANIM);
        assert_eq!(b.playing_anim(7, 0xA, 0xB), -1);
        b.faults.remove(&K_PLAYING_ANIM);

        assert!(b.play_on(7, 0x1111, 0x2222, 1500));
        let args = b.last_args(K_PLAY_SCRIPTED).unwrap();
        assert_eq!(&args[..2], &[cells7.0, cells7.1]);
        assert_ne!(args[2], 0);
        assert_eq!(args[2] % 16, 0);
        assert_eq!(b.plays, vec![(7, 0x1111, 0x2222, 1500)]);
        let (_, block) = &b.blocks[0];
        assert_eq!(block.len(), K_ANIM_BLOCK);
        assert_eq!(&block[0x18..0x1C], &1.0f32.to_bits().to_le_bytes());
        assert_eq!(&block[0x1C..0x20], &1.0f32.to_bits().to_le_bytes());
        assert_eq!(&block[0x38..0x3C], &0x4000u32.to_le_bytes());
        assert_eq!(block.iter().filter(|&&x| x != 0).count(), 11);
        assert!(b.play_on(7, 0x1111, 0x2222, 0));
        assert_eq!(b.plays[1], (7, 0x1111, 0x2222, -1));
        assert!(b.play_on(7, 0x1111, 0x2222, -5));
        assert_eq!(b.plays[2], (7, 0x1111, 0x2222, -1));
        b.faults.insert(K_PLAY_SCRIPTED);
        assert!(!b.play_on(7, 0x1111, 0x2222, 1500));
        b.faults.remove(&K_PLAY_SCRIPTED);

        assert!(b.request_dict(0x3333));
        assert_eq!(b.last_args(K_REQUEST_DICT), Some(vec![0x3333]));
        assert_eq!(b.requests, vec![0x3333]);
        b.faults.insert(K_REQUEST_DICT);
        assert!(!b.request_dict(0x3333));
        b.faults.remove(&K_REQUEST_DICT);

        assert!(b.stop_anim(7, 0x1111, 0x2222));
        assert_eq!(
            b.last_args(K_STOP_ANIM),
            Some(vec![
                cells7.0,
                cells7.1,
                0x1111,
                0x2222,
                u64::from(0.125f32.to_bits())
            ])
        );
        assert_eq!(b.stops, vec![(7, 0x1111, 0x2222)]);
        b.faults.insert(K_STOP_ANIM);
        assert!(!b.stop_anim(7, 0x1111, 0x2222));
        b.faults.remove(&K_STOP_ANIM);

        b.faults.insert(PLAYER_PED_ID);
        assert_eq!(b.player_ped(), 0);
        b.me = 0;
        b.faults.clear();
        assert_eq!(b.player_ped(), 0);
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 9;
        b.now = 1234;
        b.shared_off = 77;
        b.add_entity(7, 0x50, 0x51);
        b.dict_exists.insert(0xA, true);
        b.dict_loaded.insert(0xA, true);
        b.ped_ids.insert(7, 55);
        b.playing.insert((7, 0xA, 0xB), 1);
        b.nodes.clear();
        {
            let mut h = Host::new(&mut b);
            assert_eq!(es::Host::my_id(&mut h), 9);
            assert_eq!(es::Host::now_ms(&mut h), 1234);
            assert_eq!(es::Host::shared_now(&mut h, 1000), 1077);
            assert!(es::Host::ped_valid(&mut h, 7));
            assert!(!es::Host::entity_dead(&mut h, 7));
            assert!(!es::Host::ped_in_any_vehicle(&mut h, 7));
            assert!(!es::Host::ped_ragdoll(&mut h, 7));
            assert!(es::Host::dict_exists(&mut h, 0xA));
            assert!(es::Host::dict_loaded(&mut h, 0xA));
            assert_eq!(es::Host::playing_anim(&mut h, 7, 0xA, 0xB), 1);
            assert!(es::Host::play_on(&mut h, 7, 0xA, 0xB, 900));
            assert!(es::Host::request_dict(&mut h, 0xA));
            assert!(es::Host::stop_anim(&mut h, 7, 0xA, 0xB));
            assert_eq!(es::Host::ped_id(&mut h, 7), 55);
            es::Host::push_node(&mut h, 3, NODE_EMOTE, vec![1, 2]);
            es::Host::log(&mut h, "line".to_string());
        }
        assert_eq!(b.nodes, vec![(3, NODE_EMOTE, vec![1, 2])]);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.plays, vec![(7, 0xA, 0xB, 900)]);
        assert_eq!(b.requests, vec![0xA]);
        assert_eq!(b.stops, vec![(7, 0xA, 0xB)]);
        assert_eq!(b.nodes.len(), 1);
        assert_eq!(b.logs.len(), 1);
    }

    #[test]
    fn play_guards_and_step_sends_clip() {
        let mut b = Mock::new();
        let me = 100u64;
        b.add_entity(me, 0x300, 0x301);
        let mut sync = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b);
            assert_eq!(
                sync.play(&mut h, me, 0x1111, 0x2222, 1500),
                Err("the dictionary is not loaded")
            );
            h.backend.mark_dead(me);
            assert_eq!(
                sync.play(&mut h, me, 0x1111, 0x2222, 1500),
                Err("you are dead, down or in a vehicle")
            );
            h.backend.dead.clear();
            h.backend.mark_in_veh(me);
            assert_eq!(
                sync.play(&mut h, me, 0x1111, 0x2222, 1500),
                Err("you are dead, down or in a vehicle")
            );
            h.backend.in_veh.clear();
            h.backend.mark_ragdoll(me);
            assert_eq!(
                sync.play(&mut h, me, 0x1111, 0x2222, 1500),
                Err("you are dead, down or in a vehicle")
            );
            h.backend.ragdoll.clear();
            assert_eq!(
                sync.play(&mut h, me, 0x1111, 0x2222, 1500),
                Err("the dictionary is not loaded")
            );
            h.backend.dict_loaded.insert(0x1111, true);
            h.backend.faults.insert(K_PLAY_SCRIPTED);
            assert_eq!(
                sync.play(&mut h, me, 0x1111, 0x2222, 1500),
                Err("the game failed")
            );
            assert_eq!(sync.mine.now, Clip::default());
            h.backend.faults.remove(&K_PLAY_SCRIPTED);
            h.backend.plays.clear();

            h.backend.now = 1000;
            h.backend.shared_off = 5000;
            assert_eq!(sync.play(&mut h, me, 0x1111, 0x2222, 1500), Ok(()));
            assert_eq!(
                sync.mine.now,
                Clip {
                    dict: 0x1111,
                    clip: 0x2222,
                    at: 6000,
                    ms: 1500
                }
            );
            assert_eq!(sync.mine.since, 1000);
            assert_eq!(h.backend.plays, vec![(me, 0x1111, 0x2222, 1500)]);
            h.backend.id = 1;
            h.backend.playing.insert((me, 0x1111, 0x2222), 1);
            h.backend.nodes.clear();
            h.backend.logs.clear();
            sync.step(&mut h, me, 1000);
            assert_eq!(sync.next_at, 1100);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(h.backend.nodes[0], (1, NODE_EMOTE, emote::write(&sync.said)));
            assert_eq!(h.backend.logs, vec!["emote: we play 0x00001111/0x00002222 (1500 ms, 0: until stopped); sent".to_string()]);
            assert_eq!(sync.lines, 1);

            sync.step(&mut h, me, 1099);
            assert_eq!(sync.next_at, 1100);
            assert_eq!(h.backend.nodes.len(), 1);

            sync.said = Clip::default();
            h.backend.id = -1;
            sync.step(&mut h, me, 1100);
            assert_eq!(sync.next_at, 1200);
            assert_eq!(sync.said, Clip::default());
            assert_eq!(h.backend.nodes.len(), 1);

            h.backend.id = 2;
            h.backend.dict_loaded.insert(0x3333, true);
            h.backend.now = 2000;
            assert_eq!(sync.play(&mut h, me, 0x3333, 0x4444, 0), Ok(()));
            sync.step(&mut h, me, 2000);
            assert_eq!(h.backend.nodes.len(), 2);
            assert_eq!(
                h.backend.nodes[1],
                (
                    2,
                    NODE_EMOTE,
                    emote::write(&Clip {
                        dict: 0x3333,
                        clip: 0x4444,
                        at: 7000,
                        ms: 0
                    })
                )
            );
            assert_eq!(
                h.backend.logs[1],
                "emote: we play 0x00003333/0x00004444 (0 ms, 0: until stopped); sent"
            );
        }
    }

    #[test]
    fn step_look_clears_over_and_caps_lines() {
        let mut b = Mock::new();
        let me = 7u64;
        b.add_entity(me, 0x10, 0x11);
        b.dict_loaded.insert(0xA, true);
        b.id = 1;
        b.now = 1000;
        let mut sync = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b);
            assert_eq!(sync.play(&mut h, me, 0xA, 0xB, 0), Ok(()));
            sync.step(&mut h, me, 1000);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(sync.next_at, 1100);
            h.backend.playing.insert((me, 0xA, 0xB), 1);
            sync.step(&mut h, me, 1100);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(sync.mine.seen_at, 1100);
            h.backend.playing.insert((me, 0xA, 0xB), 0);
            sync.step(&mut h, me, 1400);
            assert_eq!(sync.next_at, 1500);
            assert_eq!(sync.mine.now, Clip::default());
            assert_eq!(h.backend.nodes.len(), 2);
            assert_eq!(h.backend.nodes[1], (1, NODE_EMOTE, Vec::new()));
            assert_eq!(sync.said, Clip::default());
            assert_eq!(h.backend.logs.len(), 2);
            assert_eq!(h.backend.logs[1], "emote: ours is over; sent");
            sync.step(&mut h, me, 1500);
            assert_eq!(h.backend.nodes.len(), 2);
        }

        let mut b2 = Mock::new();
        let me2 = 8u64;
        b2.add_entity(me2, 0x20, 0x21);
        b2.dict_loaded.insert(0xA, true);
        b2.id = 1;
        b2.now = 1000;
        let mut sync2 = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b2);
            assert_eq!(sync2.play(&mut h, me2, 0xA, 0xB, 0), Ok(()));
            sync2.step(&mut h, me2, 1000);
            h.backend.playing.insert((me2, 0xA, 0xB), 1);
            h.backend.mark_dead(me2);
            sync2.step(&mut h, me2, 1100);
            assert_eq!(sync2.mine.now, Clip::default());
            assert_eq!(h.backend.nodes.len(), 2);
            assert_eq!(h.backend.logs[1], "emote: ours is over; sent");
        }

        let mut b3 = Mock::new();
        let me3 = 1u64;
        b3.add_entity(me3, 0x30, 0x31);
        b3.id = 3;
        let mut sync3 = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b3);
            for i in 1..=65u32 {
                let now = 10_000 + u64::from(i) * 1000;
                h.backend.now = now;
                h.backend.dict_loaded.insert(i, true);
                assert_eq!(sync3.play(&mut h, me3, i, i + 1, 0), Ok(()));
                sync3.step(&mut h, me3, now);
            }
        }
        assert_eq!(b3.nodes.len(), 65);
        assert_eq!(sync3.lines, 65);
        assert_eq!(b3.logs.len(), 60);
        assert_eq!(
            b3.logs[0],
            "emote: we play 0x00000001/0x00000002 (0 ms, 0: until stopped); sent"
        );
        assert_eq!(
            b3.logs[59],
            "emote: we play 0x0000003C/0x0000003D (0 ms, 0: until stopped); sent"
        );
        assert_eq!(
            b3.nodes[64],
            (
                3,
                NODE_EMOTE,
                emote::write(&Clip {
                    dict: 65,
                    clip: 66,
                    at: 75_000,
                    ms: 0
                })
            )
        );
    }

    #[test]
    fn copy_ask_play_stop_forget_and_hello() {
        let mut b = Mock::new();
        let ped = 100u64;
        b.add_entity(ped, 0x900, 0x901);
        b.ped_ids.insert(ped, 55);
        let rm = Remote { ped };
        let mut sync = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b);
            assert_eq!(sync.copy(&mut h, 9, &rm, true, true, true, 1000), Do::Stop);
            assert_eq!(sync.copy(&mut h, 9, &rm, false, true, true, 1000), Do::None);
            assert!(!sync.on_node(9, 77, &[]));
            assert!(sync.theirs.is_empty());
            assert!(sync.on_node(9, NODE_EMOTE, &[1, 2]));
            assert!(sync.theirs.is_empty());
            let c = Clip {
                dict: 0x1111,
                clip: 0x2222,
                at: 1000,
                ms: 2000,
            };
            assert!(sync.on_node(9, NODE_EMOTE, &emote::write(&c)));
            assert_eq!(sync.theirs[&9].want, c);
            h.backend.dict_exists.insert(0x1111, true);
            assert_eq!(sync.copy(&mut h, 9, &rm, false, true, true, 1000), Do::Ask);
            assert_eq!(h.backend.requests, vec![0x1111]);
            assert_eq!(sync.theirs[&9].ped, 55);
            assert_eq!(sync.lines, 0);
            assert!(h.backend.logs.is_empty());
            assert!(h.backend.plays.is_empty());
            assert_eq!(sync.copy(&mut h, 9, &rm, false, true, true, 1100), Do::None);
            assert_eq!(h.backend.requests, vec![0x1111]);
            assert!(h.backend.logs.is_empty());

            h.backend.dict_loaded.insert(0x1111, true);
            assert_eq!(sync.copy(&mut h, 9, &rm, false, true, true, 1200), Do::Play);
            assert_eq!(h.backend.plays, vec![(ped, 0x1111, 0x2222, 1800)]);
            assert_eq!(sync.lines, 1);
            assert_eq!(h.backend.logs.len(), 1);
            assert_eq!(
                h.backend.logs[0],
                "emote: player 9's copy plays 0x00001111/0x00002222, 1800 ms (-1: until stopped)"
            );
            assert!(sync.theirs[&9].on);
            assert_eq!(sync.theirs[&9].left, 1800);

            assert_eq!(sync.copy(&mut h, 9, &rm, true, true, true, 1200), Do::None);
            assert_eq!(h.backend.plays.len(), 1);
            assert_eq!(h.backend.requests.len(), 1);
            assert_eq!(h.backend.logs.len(), 1);
            assert_eq!(h.backend.count_calls(K_PLAYING_ANIM), 0);

            assert_eq!(
                sync.copy(&mut h, 9, &rm, true, true, false, 1200),
                Do::Stop
            );
            assert_eq!(h.backend.stops, vec![(ped, 0x1111, 0x2222)]);
            assert_eq!(sync.lines, 2);
            assert_eq!(h.backend.logs.len(), 2);
            assert_eq!(h.backend.logs[1], "emote: player 9's copy stops");
            assert!(!sync.theirs[&9].on);

            assert!(sync.on_node(4, NODE_EMOTE, &emote::write(&c)));
            assert!(sync.on_node(5, NODE_EMOTE, &emote::write(&c)));
            sync.forget(4);
            assert!(!sync.theirs.contains_key(&4));
            assert!(sync.theirs.contains_key(&5));
            let mine_before = sync.mine;
            let lines_before = sync.lines;
            sync.said = c;
            sync.hello();
            assert!(sync.theirs.is_empty());
            assert_eq!(sync.said, Clip::default());
            assert_eq!(sync.mine, mine_before);
            assert_eq!(sync.lines, lines_before);
        }
    }

    #[test]
    fn copy_give_up_over_fault_logs_and_cap() {
        let mut b = Mock::new();
        let ped20 = 200u64;
        b.add_entity(ped20, 0x920, 0x921);
        b.ped_ids.insert(ped20, 77);
        let rm20 = Remote { ped: ped20 };
        let mut sync = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b);
            let missing = Clip {
                dict: 0x3333,
                clip: 0x4444,
                at: 2000,
                ms: 0,
            };
            assert!(sync.on_node(10, NODE_EMOTE, &emote::write(&missing)));
            assert_eq!(
                sync.copy(&mut h, 10, &rm20, false, true, true, 2000),
                Do::GiveUp
            );
            assert!(h.backend.requests.is_empty());
            assert!(h.backend.plays.is_empty());
            assert_eq!(
                h.backend.logs,
                vec!["emote: player 10's 0x00003333/0x00004444 is not in this game: not played"]
            );
            assert_eq!(sync.lines, 1);
            assert!(sync.theirs[&10].done);
            assert_eq!(sync.theirs[&10].ped, 77);

            let slow = Clip {
                dict: 0x5555,
                clip: 0x6666,
                at: 3000,
                ms: 0,
            };
            h.backend.dict_exists.insert(0x5555, true);
            assert!(sync.on_node(11, NODE_EMOTE, &emote::write(&slow)));
            assert_eq!(
                sync.copy(&mut h, 11, &rm20, false, true, true, 3000),
                Do::Ask
            );
            assert_eq!(h.backend.requests, vec![0x5555]);
            assert_eq!(sync.lines, 1);
            assert_eq!(
                sync.copy(&mut h, 11, &rm20, false, true, true, 10_999),
                Do::None
            );
            assert_eq!(
                sync.copy(&mut h, 11, &rm20, false, true, true, 11_000),
                Do::GiveUp
            );
            assert_eq!(sync.lines, 2);
            assert_eq!(h.backend.logs.len(), 2);
            assert_eq!(
                h.backend.logs[1],
                "emote: player 11's 0x00005555/0x00006666 did not load in 8 s: not played"
            );
        }

        let mut b2 = Mock::new();
        let ped30 = 300u64;
        b2.add_entity(ped30, 0x930, 0x931);
        b2.ped_ids.insert(ped30, 88);
        let rm30 = Remote { ped: ped30 };
        let mut sync2 = es::EmoteSync::new();
        {
            let mut h = Host::new(&mut b2);
            let held = Clip {
                dict: 0x7777,
                clip: 0x8888,
                at: 1000,
                ms: 0,
            };
            h.backend.dict_exists.insert(0x7777, true);
            h.backend.dict_loaded.insert(0x7777, true);
            assert!(sync2.on_node(30, NODE_EMOTE, &emote::write(&held)));
            assert_eq!(sync2.copy(&mut h, 30, &rm30, true, true, true, 1000), Do::Ask);
            assert_eq!(h.backend.requests, vec![0x7777]);
            assert_eq!(sync2.copy(&mut h, 30, &rm30, true, true, true, 1000), Do::Play);
            assert_eq!(h.backend.plays, vec![(ped30, 0x7777, 0x8888, -1)]);
            assert_eq!(sync2.lines, 1);
            assert_eq!(
                h.backend.logs[0],
                "emote: player 30's copy plays 0x00007777/0x00008888, -1 ms (-1: until stopped)"
            );
            for t in [1500u64, 2000, 2500] {
                assert_eq!(sync2.copy(&mut h, 30, &rm30, true, true, true, t), Do::Play);
            }
            assert_eq!(h.backend.plays.len(), 4);
            assert_eq!(sync2.lines, 4);
            assert_eq!(sync2.theirs[&30].again, 3);
            assert_eq!(sync2.copy(&mut h, 30, &rm30, true, true, true, 3000), Do::Over);
            assert_eq!(sync2.lines, 5);
            assert_eq!(h.backend.logs.len(), 5);
            assert_eq!(
                h.backend.logs[4],
                "emote: player 30's 0x00007777/0x00008888 is over on its copy"
            );
            assert!(!sync2.theirs[&30].on);
            assert!(sync2.theirs[&30].done);
            assert_eq!(h.backend.plays.len(), 4);

            h.backend.faults.insert(K_PLAY_SCRIPTED);
            h.backend.dict_exists.insert(0x9999, true);
            h.backend.dict_loaded.insert(0x9999, true);
            h.backend.logs.clear();
            let clip = Clip {
                dict: 0x9999,
                clip: 0xAAAA,
                at: 500,
                ms: 1000,
            };
            assert!(sync2.on_node(40, NODE_EMOTE, &emote::write(&clip)));
            assert_eq!(sync2.copy(&mut h, 40, &rm30, false, true, true, 500), Do::Ask);
            assert_eq!(h.backend.requests.last(), Some(&0x9999));
            assert_eq!(sync2.copy(&mut h, 40, &rm30, false, true, true, 500), Do::Play);
            assert_eq!(sync2.lines, 6);
            assert_eq!(
                h.backend.logs,
                vec![
                    "emote: PLAY_ENTITY_SCRIPTED_ANIM faulted (guarded)".to_string(),
                    "emote: player 40's copy plays 0x00009999/0x0000AAAA, 1000 ms (-1: until stopped)"
                        .to_string()
                ]
            );

            sync2.lines = 60;
            h.backend.logs.clear();
            h.backend.faults.clear();
            h.backend.faults.insert(K_PLAY_SCRIPTED);
            h.backend.dict_exists.insert(0xBBBB, true);
            h.backend.dict_loaded.insert(0xBBBB, true);
            let capped = Clip {
                dict: 0xBBBB,
                clip: 0xCCCC,
                at: 600,
                ms: 1000,
            };
            assert!(sync2.on_node(41, NODE_EMOTE, &emote::write(&capped)));
            assert_eq!(sync2.copy(&mut h, 41, &rm30, false, true, true, 600), Do::Ask);
            assert_eq!(sync2.copy(&mut h, 41, &rm30, false, true, true, 600), Do::Play);
            assert_eq!(sync2.lines, 61);
            assert_eq!(h.backend.logs, vec!["emote: PLAY_ENTITY_SCRIPTED_ANIM faulted (guarded)".to_string()]);
            assert_eq!(h.backend.plays.last(), Some(&(ped30, 0xBBBB, 0xCCCC, 1000)));
        }
    }

    #[test]
    fn global_reset_and_entrypoints_track_state() {
        let _guard = lock_tests();
        reset_for_tests();
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = es::EmoteSync::new();
            state.mine = Mine {
                now: Clip {
                    dict: 1,
                    clip: 2,
                    at: 3,
                    ms: 4,
                },
                since: 5,
                seen_at: 6,
            };
            state.said = Clip {
                dict: 7,
                clip: 8,
                at: 9,
                ms: 10,
            };
            state.next_at = 777;
            state.lines = 42;
            state.theirs.insert(3, Theirs::default());
            state.theirs.insert(4, Theirs::default());
            *guard = Some(state);
        }
        assert_eq!(theirs_count(), 2);
        assert_eq!(lines(), 42);
        assert!(!on_node(9, 99, &[]));
        assert!(on_node(9, NODE_EMOTE, &[1, 2]));
        assert_eq!(theirs_count(), 2);
        assert!(on_node(9, NODE_EMOTE, &emote::write(&Clip {
            dict: 1,
            clip: 2,
            at: 3,
            ms: 4,
        })));
        assert_eq!(theirs_count(), 3);
        forget(3);
        assert_eq!(theirs_count(), 2);
        reset();
        assert_eq!(theirs_count(), 0);
        assert_eq!(lines(), 42);
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert_eq!(state.said, Clip::default());
            assert_eq!(state.next_at, 777);
            assert_eq!(state.mine.since, 5);
            assert_eq!(state.mine.now.dict, 1);
        }
        reset_for_tests();
    }
}
