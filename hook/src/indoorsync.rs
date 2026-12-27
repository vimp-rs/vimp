use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::indoorsync as ins;
use vimp_client::scripts::env::Entity as EnvEntity;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn key_of(&mut self, a: u64, b: u64) -> u64;
    fn my_id(&mut self) -> i32;
    fn remote(&mut self, net: u16) -> Option<ins::Remote>;
    fn push_node(&mut self, net: u16, node: u8, data: &[u8]);
    fn log(&mut self, line: &str);

    fn player_ped(&mut self) -> u64 {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn entity_exists(&mut self, ped: ins::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if a == 0 && b == 0 {
            return false;
        }
        self.call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn entity_dead(&mut self, ped: ins::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if a == 0 && b == 0 {
            return false;
        }
        self.call_native(IS_ENTITY_DEAD, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn in_vehicle(&mut self, ped: ins::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        if a == 0 && b == 0 {
            return false;
        }
        self.call_native(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0])
            .is_some_and(|r| r[0] != 0)
    }

    fn read_room(&mut self, ped: ins::Ped) -> Result<u32, ()> {
        let (a, b) = self.entity_of(ped);
        if a == 0 && b == 0 {
            return Err(());
        }
        self.call_native(ins::K_ROOM_OF, &[a, b])
            .map(|r| r[0] as u32)
            .ok_or(())
    }

    fn copy_interior(&mut self, ped: ins::Ped) -> Result<i32, ()> {
        let (a, b) = self.entity_of(ped);
        if a == 0 && b == 0 {
            return Err(());
        }
        let coords = self.call_native(GET_ENTITY_COORDS, &[a, b, 0]).ok_or(())?;
        let xy = coords[0];
        let z = u64::from(coords[1] as u32);
        let interior = self
            .call_native(ins::K_INTERIOR_AT, &[xy, z])
            .ok_or(())?[0] as u32 as i32;
        if interior != 0 {
            let arg = [interior as u32 as u64];
            let valid = self.call_native(ins::K_VALID, &arg).ok_or(())?;
            let ready = self.call_native(ins::K_READY, &arg).ok_or(())?;
            if valid[0] == 0 || ready[0] == 0 {
                return Ok(0);
            }
        }
        Ok(interior)
    }

    fn put_copy(&mut self, ped: ins::Ped, interior: i32) -> bool {
        let (a, b) = self.entity_of(ped);
        if a == 0 && b == 0 {
            return false;
        }
        if interior != 0 {
            self.call_native(ins::K_PUT_IN, &[a, b, interior as u32 as u64, 0])
                .is_some()
        } else {
            self.call_native(ins::K_PUT_OUT, &[a, b]).is_some()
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

    fn remote(&mut self, net: u16) -> Option<ins::Remote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.get(&net).map(|rm| ins::Remote {
            kind: rm.spawn.kind,
            spawned: rm.spawn.spawned,
            stale: rm.spawn.stale,
            dead: false,
            veh_net: state.remote_veh_net.get(&net).copied().unwrap_or(0),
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

impl<B: Backend> ins::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn remote(&mut self, net: u16) -> Option<ins::Remote> {
        self.backend.remote(net)
    }

    fn entity_exists(&mut self, ped: ins::Ped) -> bool {
        self.backend.entity_exists(ped)
    }

    fn entity_dead(&mut self, ped: ins::Ped) -> bool {
        self.backend.entity_dead(ped)
    }

    fn in_vehicle(&mut self, ped: ins::Ped) -> bool {
        self.backend.in_vehicle(ped)
    }

    fn read_room(&mut self, ped: ins::Ped) -> Result<u32, ()> {
        self.backend.read_room(ped)
    }

    fn copy_interior(&mut self, ped: ins::Ped) -> Result<i32, ()> {
        self.backend.copy_interior(ped)
    }

    fn put_copy(&mut self, ped: ins::Ped, interior: i32) -> bool {
        self.backend.put_copy(ped, interior)
    }

    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(net, node, &data);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<ins::IndoorsSync>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut ins::IndoorsSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(ins::IndoorsSync::new);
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
    with_state(|state, _| state.on_node(from, node, data))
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
    use vimp_client::indoors::{self, Copy, Sender, NODE_INDOORS};
    use vimp_client::wire::ENTITY_PLAYER;

    struct Mock {
        id: i32,
        me: u64,
        entities: BTreeMap<u64, (u64, u64)>,
        cells_to_key: BTreeMap<(u64, u64), u64>,
        exists: BTreeSet<(u64, u64)>,
        dead: BTreeSet<(u64, u64)>,
        in_veh: BTreeSet<(u64, u64)>,
        rooms: BTreeMap<(u64, u64), u32>,
        room_fault: BTreeSet<(u64, u64)>,
        coords: BTreeMap<(u64, u64), [f32; 3]>,
        coords_fault: BTreeSet<(u64, u64)>,
        interior_at: BTreeMap<(u64, u64), i32>,
        interior_at_fault: bool,
        interior_valid: BTreeMap<i32, bool>,
        interior_ready: BTreeMap<i32, bool>,
        valid_fault: bool,
        ready_fault: bool,
        put_fault: BTreeSet<(u64, u64)>,
        puts: Vec<((u64, u64), i32)>,
        remotes: BTreeMap<u16, ins::Remote>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
        calls: Vec<(u64, Vec<u64>)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                me: 0,
                entities: BTreeMap::new(),
                cells_to_key: BTreeMap::new(),
                exists: BTreeSet::new(),
                dead: BTreeSet::new(),
                in_veh: BTreeSet::new(),
                rooms: BTreeMap::new(),
                room_fault: BTreeSet::new(),
                coords: BTreeMap::new(),
                coords_fault: BTreeSet::new(),
                interior_at: BTreeMap::new(),
                interior_at_fault: false,
                interior_valid: BTreeMap::new(),
                interior_ready: BTreeMap::new(),
                valid_fault: false,
                ready_fault: false,
                put_fault: BTreeSet::new(),
                puts: Vec::new(),
                remotes: BTreeMap::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
                calls: Vec::new(),
            }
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

        fn set_room(&mut self, key: u64, room: u32) {
            let cells = self.cells_of(key);
            self.rooms.insert(cells, room);
        }

        fn set_coords(&mut self, key: u64, pos: [f32; 3]) {
            let cells = self.cells_of(key);
            self.coords.insert(cells, pos);
        }

        fn interior_cells(key_pos: [f32; 3]) -> (u64, u64) {
            let xy = u64::from(key_pos[0].to_bits()) | (u64::from(key_pos[1].to_bits()) << 32);
            let z = u64::from(key_pos[2].to_bits());
            (xy, z)
        }

        fn set_interior(&mut self, key: u64, interior: i32) {
            let cells = self.cells_of(key);
            let pos = self.coords.get(&cells).copied().unwrap_or([0.0; 3]);
            self.interior_at
                .insert(Self::interior_cells(pos), interior);
        }

        fn add_remote(&mut self, net: u16, ped: u64, name: &str) -> ins::Remote {
            let rm = ins::Remote {
                kind: ENTITY_PLAYER,
                spawned: true,
                stale: false,
                dead: false,
                veh_net: 0,
                ped,
                name: name.to_string(),
            };
            self.remotes.insert(net, rm.clone());
            let cells = self.cells_of(ped);
            self.exists.insert(cells);
            self.rooms.entry(cells).or_insert(0);
            rm
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            match id {
                PLAYER_PED_ID => {
                    let (a, b) = self.cells_of(self.me);
                    Some([a, b, 0, 0])
                }
                DOES_ENTITY_EXIST => {
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.exists.contains(&cells)), 0, 0, 0])
                }
                IS_ENTITY_DEAD => {
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.dead.contains(&cells)), 0, 0, 0])
                }
                IS_PED_IN_ANY_VEHICLE => {
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.in_veh.contains(&cells)), 0, 0, 0])
                }
                GET_ENTITY_COORDS => {
                    let cells = (args[0], args[1]);
                    if self.coords_fault.contains(&cells) {
                        return None;
                    }
                    let p = self.coords.get(&cells).copied().unwrap_or([0.0; 3]);
                    let xy = u64::from(p[0].to_bits()) | (u64::from(p[1].to_bits()) << 32);
                    let z = u64::from(p[2].to_bits());
                    Some([xy, z, 0, 0])
                }
                ins::K_ROOM_OF => {
                    let cells = (args[0], args[1]);
                    if self.room_fault.contains(&cells) {
                        return None;
                    }
                    let room = self.rooms.get(&cells).copied().unwrap_or(0);
                    Some([u64::from(room), 0, 0, 0])
                }
                ins::K_INTERIOR_AT => {
                    if self.interior_at_fault {
                        return None;
                    }
                    let vec = (args[0], args[1]);
                    let interior = self.interior_at.get(&vec).copied().unwrap_or(0);
                    Some([interior as u32 as u64, 0, 0, 0])
                }
                ins::K_VALID => {
                    if self.valid_fault {
                        return None;
                    }
                    let handle = args[0] as u32 as i32;
                    let ok = self.interior_valid.get(&handle).copied().unwrap_or(true);
                    Some([u64::from(ok), 0, 0, 0])
                }
                ins::K_READY => {
                    if self.ready_fault {
                        return None;
                    }
                    let handle = args[0] as u32 as i32;
                    let ok = self.interior_ready.get(&handle).copied().unwrap_or(true);
                    Some([u64::from(ok), 0, 0, 0])
                }
                ins::K_PUT_IN => {
                    let cells = (args[0], args[1]);
                    if self.put_fault.contains(&cells) {
                        return None;
                    }
                    self.puts.push((cells, args[2] as u32 as i32));
                    Some([0; 4])
                }
                ins::K_PUT_OUT => {
                    let cells = (args[0], args[1]);
                    if self.put_fault.contains(&cells) {
                        return None;
                    }
                    self.puts.push((cells, 0));
                    Some([0; 4])
                }
                _ => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            if key == 0 {
                return (0, 0);
            }
            self.entities.get(&key).copied().unwrap_or((key, 0))
        }

        fn key_of(&mut self, a: u64, b: u64) -> u64 {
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

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn remote(&mut self, net: u16) -> Option<ins::Remote> {
            self.remotes.get(&net).cloned()
        }

        fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
            self.nodes.push((net, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn default_backend_maps_natives_vector_layout_and_faults() {
        let mut b = Mock::new();
        b.me = 7;
        b.add_entity(7, 0x50, 0x51);
        b.exists.insert((0x50, 0x51));
        b.set_room(7, 0xABCD);
        b.set_coords(7, [1.5, -2.5, 3.25]);
        b.set_interior(7, 0x55);
        assert_eq!(b.player_ped(), 7);
        assert!(b.entity_exists(7));
        assert!(!b.entity_dead(7));
        assert!(!b.in_vehicle(7));
        assert_eq!(b.read_room(7), Ok(0xABCD));
        assert_eq!(b.copy_interior(7), Ok(0x55));

        let pos = [1.5f32, -2.5, 3.25];
        let xy = u64::from(pos[0].to_bits()) | (u64::from(pos[1].to_bits()) << 32);
        let z = u64::from(pos[2].to_bits());
        assert!(b
            .calls
            .contains(&(GET_ENTITY_COORDS, vec![0x50, 0x51, 0])));
        assert!(b.calls.contains(&(ins::K_ROOM_OF, vec![0x50, 0x51])));
        assert!(b.calls.contains(&(ins::K_INTERIOR_AT, vec![xy, z])));
        assert!(b.calls.contains(&(ins::K_VALID, vec![0x55])));
        assert!(b.calls.contains(&(ins::K_READY, vec![0x55])));
        assert!(b.calls.contains(&(
            IS_PED_IN_ANY_VEHICLE,
            vec![0x50, 0x51, 0, 0, 0]
        )));

        b.interior_valid.insert(0x55, false);
        assert_eq!(b.copy_interior(7), Ok(0));
        b.interior_valid.insert(0x55, true);
        b.interior_ready.insert(0x55, false);
        assert_eq!(b.copy_interior(7), Ok(0));
        b.interior_ready.insert(0x55, true);
        b.set_interior(7, 0);
        let valid_calls = b
            .calls
            .iter()
            .filter(|(id, _)| *id == ins::K_VALID)
            .count();
        assert_eq!(b.copy_interior(7), Ok(0));
        assert_eq!(
            b.calls
                .iter()
                .filter(|(id, _)| *id == ins::K_VALID)
                .count(),
            valid_calls
        );

        assert!(b.put_copy(7, 0x55));
        assert!(b.put_copy(7, 0));
        assert_eq!(b.puts, vec![((0x50, 0x51), 0x55), ((0x50, 0x51), 0)]);
        assert!(b
            .calls
            .contains(&(ins::K_PUT_IN, vec![0x50, 0x51, 0x55, 0])));
        assert!(b.calls.contains(&(ins::K_PUT_OUT, vec![0x50, 0x51])));

        assert!(!b.entity_exists(0));
        assert!(!b.entity_dead(0));
        assert!(!b.in_vehicle(0));
        assert_eq!(b.read_room(0), Err(()));
        assert_eq!(b.copy_interior(0), Err(()));
        assert!(!b.put_copy(0, 5));
        assert!(!b.entity_exists(9));

        b.dead.insert((0x50, 0x51));
        b.in_veh.insert((0x50, 0x51));
        assert!(b.entity_dead(7));
        assert!(b.in_vehicle(7));

        b.room_fault.insert((0x50, 0x51));
        assert_eq!(b.read_room(7), Err(()));
        b.room_fault.clear();
        b.coords_fault.insert((0x50, 0x51));
        assert_eq!(b.copy_interior(7), Err(()));
        b.coords_fault.clear();
        b.interior_at_fault = true;
        assert_eq!(b.copy_interior(7), Err(()));
        b.interior_at_fault = false;
        b.set_interior(7, 0x55);
        b.valid_fault = true;
        assert_eq!(b.copy_interior(7), Err(()));
        b.valid_fault = false;
        b.ready_fault = true;
        assert_eq!(b.copy_interior(7), Err(()));
        b.ready_fault = false;
        b.put_fault.insert((0x50, 0x51));
        assert!(!b.put_copy(7, 0x55));
        assert!(!b.put_copy(7, 0));

        b.me = 0;
        assert_eq!(b.player_ped(), 0);
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 9;
        b.add_entity(7, 0x50, 0x51);
        b.exists.insert((0x50, 0x51));
        b.set_room(7, 0x1234);
        b.set_interior(7, 0x66);
        b.remotes.insert(
            3,
            ins::Remote {
                kind: ENTITY_PLAYER,
                spawned: true,
                stale: false,
                dead: false,
                veh_net: 0,
                ped: 7,
                name: "bob".to_string(),
            },
        );
        {
            let mut h = Host::new(&mut b);
            assert_eq!(ins::Host::my_id(&mut h), 9);
            assert_eq!(
                ins::Host::remote(&mut h, 3),
                Some(ins::Remote {
                    kind: ENTITY_PLAYER,
                    spawned: true,
                    stale: false,
                    dead: false,
                    veh_net: 0,
                    ped: 7,
                    name: "bob".to_string(),
                })
            );
            assert_eq!(ins::Host::remote(&mut h, 4), None);
            assert!(ins::Host::entity_exists(&mut h, 7));
            assert!(!ins::Host::entity_dead(&mut h, 7));
            assert!(!ins::Host::in_vehicle(&mut h, 7));
            assert_eq!(ins::Host::read_room(&mut h, 7), Ok(0x1234));
            assert_eq!(ins::Host::copy_interior(&mut h, 7), Ok(0x66));
            assert!(ins::Host::put_copy(&mut h, 7, 0x66));
            ins::Host::push_node(&mut h, 5, NODE_INDOORS, vec![1, 2, 3, 4]);
            ins::Host::log(&mut h, "line".to_string());
        }
        assert_eq!(b.nodes, vec![(5, NODE_INDOORS, vec![1, 2, 3, 4])]);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.puts, vec![((0x50, 0x51), 0x66)]);
    }

    #[test]
    fn own_room_settle_cadence_and_hello_restart() {
        let mut b = Mock::new();
        let me = 7;
        b.exists.insert((me, 0));
        b.set_room(me, 0xABCD);
        let mut sync = ins::IndoorsSync::default();
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 100);
        }
        assert_eq!(sync.next_at, 300);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 300);
            sync.step(&mut h, me, 400);
        }
        assert!(b.nodes.is_empty());
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 500);
        }
        assert_eq!(b.nodes.len(), 1);
        assert_eq!(b.nodes[0], (1, NODE_INDOORS, indoors::write(0xABCD)));
        assert_eq!(b.logs[0], "indoors: we are in room 0x0000ABCD; sent");
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 700);
        }
        assert_eq!(b.nodes.len(), 1);
        b.set_room(me, 0);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 900);
            sync.step(&mut h, me, 1100);
        }
        assert_eq!(b.nodes.len(), 1);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 1300);
        }
        assert_eq!(b.nodes.len(), 2);
        assert_eq!(b.nodes[1], (1, NODE_INDOORS, indoors::write(0)));
        assert_eq!(b.logs[1], "indoors: we are outside (0x00000000); sent");
        sync.hello();
        assert_eq!(sync.sent, Sender::default());
        sync.next_at = 0;
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 1400);
            sync.step(&mut h, me, 1600);
            sync.step(&mut h, me, 1800);
        }
        assert_eq!(b.nodes.len(), 3);
        b.in_veh.insert((me, 0));
        sync.next_at = 0;
        b.set_room(me, 0x99);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 2000);
            sync.step(&mut h, me, 2400);
        }
        assert_eq!(b.nodes.len(), 3);
        b.id = -1;
        sync.next_at = 0;
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 3000);
        }
        assert_eq!(sync.next_at, 0);
    }

    #[test]
    fn theirs_puts_in_out_filters_and_ped_reset() {
        let mut b = Mock::new();
        let mut sync = ins::IndoorsSync::default();
        assert!(!sync.on_node(9, 99, &[]));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(9, NODE_INDOORS, &[1, 2]));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(9, NODE_INDOORS, &indoors::write(0x11)));
        assert_eq!(sync.theirs[&9].c.want, 0x11);
        b.add_remote(9, 100, "bob");
        b.set_room(100, 0);
        b.set_interior(100, 0x55);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 1000);
        }
        assert!(b.puts.is_empty());
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 2000);
        }
        assert_eq!(b.puts, vec![((100, 0), 0x55)]);
        assert_eq!(
            b.logs[0],
            "indoors: player 9 (bob) is in room 0x00000011, its copy in 0x00000000: put in (try 1)"
        );
        assert_eq!(sync.theirs[&9].c.tries, 1);

        b.remotes.get_mut(&9).unwrap().veh_net = 3;
        b.puts.clear();
        sync.theirs.get_mut(&9).unwrap().c = Copy {
            want: 0x22,
            ..Copy::default()
        };
        sync.theirs.get_mut(&9).unwrap().c.told(0x22);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 4000);
        }
        assert!(b.puts.is_empty());
        b.remotes.get_mut(&9).unwrap().veh_net = 0;
        b.remotes.get_mut(&9).unwrap().stale = true;
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 6000);
        }
        assert!(b.puts.is_empty());

        b.remotes.get_mut(&9).unwrap().stale = false;
        b.add_remote(9, 101, "carol");
        b.set_room(101, 0x22);
        {
            let t = sync.theirs.get_mut(&9).unwrap();
            t.c.tries = 2;
            t.c.wrong_at = 77;
            t.c.tried_at = 88;
        }
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 8000);
        }
        let t = &sync.theirs[&9];
        assert_eq!(t.ped, 101);
        assert_eq!(t.c.want, 0x22);
        assert_eq!(t.c.tries, 0);
        assert_eq!(t.c.wrong_at, 0);
        assert_eq!(t.c.tried_at, 0);

        {
            let c = &mut sync.theirs.get_mut(&9).unwrap().c;
            c.want = 0x33;
            c.wrong_at = 0;
            c.tried_at = 0;
            c.tries = 0;
        }
        b.remotes.remove(&9);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 10000);
        }
        assert!(sync.theirs.is_empty());
    }

    #[test]
    fn copy_put_out_and_fault_latches() {
        let mut b = Mock::new();
        let mut sync = ins::IndoorsSync::default();
        assert!(sync.on_node(4, NODE_INDOORS, &indoors::write(0)));
        b.add_remote(4, 50, "dan");
        b.set_room(50, 0x77);
        b.set_interior(50, 0);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 1000);
        }
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 9999, 2100);
        }
        assert_eq!(b.puts, vec![((50, 0), 0)]);
        assert_eq!(
            b.logs[0],
            "indoors: player 4 (dan) is in room 0x00000000, its copy in 0x00000077: put out (try 1)"
        );

        let mut h1 = Mock::new();
        h1.exists.insert((7, 0));
        h1.room_fault.insert((7, 0));
        let mut s1 = ins::IndoorsSync::default();
        {
            let mut h = Host::new(&mut h1);
            s1.step(&mut h, 7, 100);
        }
        assert!(s1.broken);
        assert_eq!(
            h1.logs,
            vec!["indoors: reading our room faulted (guarded): rooms are not shared"]
        );
        s1.next_at = 0;
        {
            let mut h = Host::new(&mut h1);
            s1.step(&mut h, 7, 1000);
        }
        assert_eq!(h1.logs.len(), 1);

        let mut h2 = Mock::new();
        let mut s2 = ins::IndoorsSync::default();
        s2.on_node(5, NODE_INDOORS, &indoors::write(0x44));
        h2.add_remote(5, 60, "eve");
        h2.room_fault.insert((60, 0));
        {
            let mut h = Host::new(&mut h2);
            s2.step(&mut h, 9999, 100);
        }
        assert!(s2.broken);
        assert_eq!(
            h2.logs,
            vec!["indoors: reading a copy's room faulted (guarded): rooms are not shared"]
        );

        let mut h3 = Mock::new();
        let mut s3 = ins::IndoorsSync::default();
        s3.on_node(5, NODE_INDOORS, &indoors::write(0x44));
        h3.add_remote(5, 60, "eve");
        h3.interior_at_fault = true;
        {
            let mut h = Host::new(&mut h3);
            s3.step(&mut h, 9999, 100);
        }
        assert!(s3.broken);
        assert_eq!(
            h3.logs,
            vec!["indoors: reading the interior at a copy faulted (guarded): rooms are not shared"]
        );

        let mut h4 = Mock::new();
        let mut s4 = ins::IndoorsSync::default();
        s4.on_node(5, NODE_INDOORS, &indoors::write(0x44));
        h4.add_remote(5, 60, "eve");
        h4.set_interior(60, 10);
        h4.put_fault.insert((60, 0));
        {
            let mut h = Host::new(&mut h4);
            s4.step(&mut h, 9999, 100);
        }
        {
            let mut h = Host::new(&mut h4);
            s4.step(&mut h, 9999, 1200);
        }
        assert!(s4.broken);
        assert_eq!(
            h4.logs,
            vec!["indoors: putting a copy in or out faulted (guarded): rooms are not shared"]
        );

        s1.hello();
        assert!(s1.theirs.is_empty());
        assert_eq!(s1.sent, Sender::default());
    }

    #[test]
    fn global_reset_clears_remote_state_and_keeps_broken_and_line_latch() {
        let _guard = lock_tests();
        reset_for_tests();
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = ins::IndoorsSync::default();
            state.broken = true;
            state.lines = 42;
            state.next_at = 777;
            state.sent = Sender {
                said: true,
                sent: 5,
                seen: 5,
                since: 10,
            };
            state.theirs.insert(3, ins::Theirs::default());
            state.theirs.insert(4, ins::Theirs::default());
            *guard = Some(state);
        }
        assert_eq!(theirs_count(), 2);
        assert!(broken());
        assert_eq!(lines(), 42);
        reset();
        assert_eq!(theirs_count(), 0);
        assert!(broken());
        assert_eq!(lines(), 42);
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert_eq!(state.next_at, 777);
            assert_eq!(state.sent, Sender::default());
        }
        assert!(!on_node(9, 99, &[]));
        assert!(on_node(9, NODE_INDOORS, &[1, 2, 3]));
        assert_eq!(theirs_count(), 0);
        assert!(on_node(9, NODE_INDOORS, &indoors::write(0x11)));
        assert_eq!(theirs_count(), 1);
        on_node(10, NODE_INDOORS, &indoors::write(0x12));
        assert_eq!(theirs_count(), 2);
        hello();
        assert_eq!(theirs_count(), 0);
        assert!(broken());
        assert_eq!(lines(), 42);
        reset_for_tests();
    }
}
