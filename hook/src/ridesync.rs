use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::ridesync as rs;
use vimp_client::scripts::env::Entity as EnvEntity;

const PLAYER_PED_ID: u64 = crate::api::PLAYER_PED_ID;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const GET_ENTITY_SPEED: u64 = 0x5ACC_207E_0494_5AEF;
const GET_ENTITY_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
const GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS: u64 = 0xD365_1963_B683_94E5;
const ATTACH_ENTITY_TO_ENTITY: u64 = 0x54F8_6920_9464_42C7;
const DETACH_ENTITY: u64 = 0x4071_352C_9B32_1629;
const IS_ENTITY_ATTACHED_TO_ENTITY: u64 = 0x6B68_FAC1_EAB5_C3AD;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const IS_PED_SPRINTING: u64 = 0xD3F0_3E97_A81B_A832;
const IS_PED_RUNNING: u64 = 0xE890_D75D_3AD7_9003;
const IS_PED_WALKING: u64 = 0xD464_F8E5_21B3_E7B4;
const IS_PED_JUMPING: u64 = 0xFF5F_4068_3125_43A6;
const IS_PED_FALLING: u64 = 0x0E3B_205C_046D_5EFD;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const IS_PED_SWIMMING: u64 = 0xED6A_4B3D_621C_D89C;
const IS_PED_CLIMBING: u64 = 0xB740_19DC_AC17_34B0;
const IS_PED_VAULTING: u64 = 0x0A8C_F4A1_EE83_8F2E;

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
    fn remote_exists(&mut self, id: u16) -> bool;
    fn reset_follow(&mut self, id: u16) -> Option<String>;
    fn networked_entities(&mut self) -> Vec<rs::Networked>;
    fn vault_detect(&mut self) -> bool;

    fn player_ped(&mut self) -> rs::Ped {
        match self.call_native(PLAYER_PED_ID, &[]) {
            Some(ret) => self.key_of(ret[0], ret[1]),
            None => 0,
        }
    }

    fn ped_valid(&mut self, ped: rs::Ped) -> bool {
        let (a, b) = self.entity_of(ped);
        cells_valid(a, b)
    }

    fn native_bool(&mut self, id: u64, args: &[u64]) -> bool {
        self.call_native(id, args).is_some_and(|r| r[0] != 0)
    }

    fn entity_exists(&mut self, entity: rs::Entity) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(DOES_ENTITY_EXIST, &[a, b])
    }

    fn entity_dead(&mut self, entity: rs::Entity) -> bool {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return false;
        }
        self.native_bool(IS_ENTITY_DEAD, &[a, b])
    }

    fn entity_coords(&mut self, entity: rs::Entity) -> [f32; 3] {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return [0.0; 3];
        }
        match self.call_native(GET_ENTITY_COORDS, &[a, b, 0]) {
            Some(ret) => unpack_vec(&ret),
            None => [0.0; 3],
        }
    }

    fn entity_speed(&mut self, entity: rs::Entity) -> f32 {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return 0.0;
        }
        match self.call_native(GET_ENTITY_SPEED, &[a, b]) {
            Some(ret) => f32::from_bits(ret[0] as u32),
            None => 0.0,
        }
    }

    fn state_flags(&mut self, ped: rs::Ped) -> u8 {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return 0;
        }
        let mut f = 0u8;
        if self.native_bool(IS_PED_SPRINTING, &[a, b]) {
            f |= 3;
        } else if self.native_bool(IS_PED_RUNNING, &[a, b]) {
            f |= 2;
        } else if self.native_bool(IS_PED_WALKING, &[a, b]) {
            f |= 1;
        }
        if self.native_bool(IS_PED_JUMPING, &[a, b]) {
            f |= rs::F_JUMP;
        }
        if self.native_bool(IS_PED_FALLING, &[a, b]) || self.native_bool(IS_PED_RAGDOLL, &[a, b]) {
            f |= rs::F_FALL;
        }
        if self.native_bool(IS_PED_IN_ANY_VEHICLE, &[a, b, 0, 0, 0]) {
            f |= rs::F_VEHICLE;
        }
        if self.native_bool(IS_PED_SWIMMING, &[a, b]) {
            f |= rs::F_SWIM;
        }
        if self.native_bool(IS_PED_CLIMBING, &[a, b]) {
            f |= rs::F_CLIMB;
        }
        if self.vault_detect() && self.native_bool(IS_PED_VAULTING, &[a, b]) {
            f |= rs::F_CLIMB;
        }
        f
    }

    fn offset_from_world(
        &mut self,
        car: rs::Entity,
        coords: [f32; 3],
    ) -> Result<[f32; 3], ()> {
        let (a, b) = self.entity_of(car);
        if !cells_valid(a, b) {
            return Err(());
        }
        let v = vec_arg(coords);
        match self.call_native(GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS, &[a, b, v[0], v[1]]) {
            Some(ret) => Ok(unpack_vec(&ret)),
            None => Err(()),
        }
    }

    fn entity_rotation(&mut self, entity: rs::Entity, order: i32) -> Result<[f32; 3], ()> {
        let (a, b) = self.entity_of(entity);
        if !cells_valid(a, b) {
            return Err(());
        }
        match self.call_native(GET_ENTITY_ROTATION, &[a, b, order as u32 as u64]) {
            Some(ret) => Ok(unpack_vec(&ret)),
            None => Err(()),
        }
    }

    fn put_on(&mut self, ped: rs::Ped, car: rs::Entity, at: vimp_client::ride::Spot) -> bool {
        let (pa, pb) = self.entity_of(ped);
        let (ca, cb) = self.entity_of(car);
        if !cells_valid(pa, pb) || !cells_valid(ca, cb) {
            return false;
        }
        let off = vec_arg(at.off);
        let rot = vec_arg([0.0, 0.0, at.turn]);
        self.call_native(
            ATTACH_ENTITY_TO_ENTITY,
            &[
                pa, pb, ca, cb, 0, off[0], off[1], rot[0], rot[1], 0, 0, 0, 1, 2,
            ],
        )
        .is_some()
    }

    fn is_on(&mut self, ped: rs::Ped, car: rs::Entity) -> bool {
        let (pa, pb) = self.entity_of(ped);
        let (ca, cb) = self.entity_of(car);
        if !cells_valid(pa, pb) || !cells_valid(ca, cb) {
            return false;
        }
        self.native_bool(IS_ENTITY_ATTACHED_TO_ENTITY, &[pa, pb, ca, cb])
    }

    fn detach(&mut self, ped: rs::Ped) {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return;
        }
        let _ = self.call_native(DETACH_ENTITY, &[a, b, 1, 1]);
    }

    fn clear_tasks(&mut self, ped: rs::Ped) {
        let (a, b) = self.entity_of(ped);
        if !cells_valid(a, b) {
            return;
        }
        let _ = self.call_native(CLEAR_PED_TASKS, &[a, b, 0, 0]);
    }

    fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
        crate::session::push_node(net, node, data);
    }

    fn log(&mut self, line: &str) {
        crate::logf!("{line}");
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

    fn remote_exists(&mut self, id: u16) -> bool {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.contains_key(&id)
    }

    fn reset_follow(&mut self, id: u16) -> Option<String> {
        let state = unsafe { &mut *crate::script_worker::worker().get() };
        let rm = state.remotes.get_mut(&id)?;
        rm.follow_last_issued = 0;
        rm.follow_last_task = 0;
        rm.follow_standing = false;
        rm.spawn.timing.ps_at = 0;
        Some(rm.name.clone())
    }

    fn networked_entities(&mut self) -> Vec<rs::Networked> {
        crate::script_worker::env_networked()
            .into_iter()
            .map(|n| rs::Networked {
                entity: crate::script_worker::key_of(n.entity),
                net: n.net as u16,
                vehicle: n.vehicle,
            })
            .collect()
    }

    fn vault_detect(&mut self) -> bool {
        true
    }
}

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }

    pub fn player_ped(&mut self) -> rs::Ped {
        self.backend.player_ped()
    }
}

impl<B: Backend> rs::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn ped_valid(&mut self, ped: rs::Ped) -> bool {
        self.backend.ped_valid(ped)
    }

    fn state_flags(&mut self, ped: rs::Ped) -> u8 {
        self.backend.state_flags(ped)
    }

    fn entity_dead(&mut self, entity: rs::Entity) -> bool {
        self.backend.entity_dead(entity)
    }

    fn entity_exists(&mut self, entity: rs::Entity) -> bool {
        self.backend.entity_exists(entity)
    }

    fn entity_coords(&mut self, entity: rs::Entity) -> [f32; 3] {
        self.backend.entity_coords(entity)
    }

    fn entity_speed(&mut self, entity: rs::Entity) -> f32 {
        self.backend.entity_speed(entity)
    }

    fn networked_entities(&mut self) -> Vec<rs::Networked> {
        self.backend.networked_entities()
    }

    fn offset_from_world(&mut self, car: rs::Entity, coords: [f32; 3]) -> Result<[f32; 3], ()> {
        self.backend.offset_from_world(car, coords)
    }

    fn entity_rotation(&mut self, entity: rs::Entity, order: i32) -> Result<[f32; 3], ()> {
        self.backend.entity_rotation(entity, order)
    }

    fn put_on(&mut self, ped: rs::Ped, car: rs::Entity, at: vimp_client::ride::Spot) -> bool {
        self.backend.put_on(ped, car, at)
    }

    fn is_on(&mut self, ped: rs::Ped, car: rs::Entity) -> bool {
        self.backend.is_on(ped, car)
    }

    fn detach(&mut self, ped: rs::Ped) {
        self.backend.detach(ped);
    }

    fn clear_tasks(&mut self, ped: rs::Ped) {
        self.backend.clear_tasks(ped);
    }

    fn reset_follow(&mut self, id: u16) -> Option<String> {
        self.backend.reset_follow(id)
    }

    fn remote_exists(&mut self, id: u16) -> bool {
        self.backend.remote_exists(id)
    }

    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
        self.backend.push_node(net, node, &data);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<rs::RideSync>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut rs::RideSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(rs::RideSync::new);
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

pub fn follow(id: u16, ped: rs::Ped, in_vehicle: bool, now: u64) -> bool {
    with_state(|state, host| state.follow(host, id, ped, in_vehicle, now))
}

pub fn on_node(from: u16, node: u8, d: &[u8]) -> bool {
    with_state(|state, _| state.on_node(from, node, d))
}

pub fn hello() {
    with_state(|state, host| state.hello(host));
}

pub fn reset() {
    with_state(|state, host| state.hello(host));
}

pub fn broken() -> bool {
    with_state(|state, _| state.broken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vimp_client::ride;
    use vimp_client::ridesync::{Held, Host as _, Networked};

    struct Mock {
        calls: Vec<(u64, Vec<u64>)>,
        native: BTreeMap<u64, Option<[u64; 4]>>,
        cells: BTreeMap<u64, (u64, u64)>,
        keys: BTreeMap<(u64, u64), u64>,
        id: i32,
        remotes: BTreeMap<u16, String>,
        reset_calls: Vec<u16>,
        networked: Vec<Networked>,
        vault: bool,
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
                id: 1,
                remotes: BTreeMap::new(),
                reset_calls: Vec::new(),
                networked: Vec::new(),
                vault: true,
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

        fn call_count(&self, id: u64) -> u64 {
            self.count(id) as u64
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

        fn remote_exists(&mut self, id: u16) -> bool {
            self.remotes.contains_key(&id)
        }

        fn reset_follow(&mut self, id: u16) -> Option<String> {
            let name = self.remotes.get(&id)?.clone();
            self.reset_calls.push(id);
            Some(name)
        }

        fn networked_entities(&mut self) -> Vec<Networked> {
            self.networked.clone()
        }

        fn vault_detect(&mut self) -> bool {
            self.vault
        }

        fn push_node(&mut self, net: u16, node: u8, data: &[u8]) {
            self.nodes.push((net, node, data.to_vec()));
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }

        fn state_flags(&mut self, ped: u64) -> u8 {
            let (a, b) = self.entity_of(ped);
            if !cells_valid(a, b) {
                return 0;
            }
            let flag = |m: &mut Self, id: u64, extra: &[u64]| -> bool {
                let mut args = vec![a, b];
                args.extend_from_slice(extra);
                m.native_bool(id, &args)
            };
            let mut f = 0u8;
            if flag(self, IS_PED_SPRINTING, &[]) {
                f |= 3;
            } else if flag(self, IS_PED_RUNNING, &[]) {
                f |= 2;
            } else if flag(self, IS_PED_WALKING, &[]) {
                f |= 1;
            }
            if flag(self, IS_PED_JUMPING, &[]) {
                f |= rs::F_JUMP;
            }
            if flag(self, IS_PED_FALLING, &[]) || flag(self, IS_PED_RAGDOLL, &[]) {
                f |= rs::F_FALL;
            }
            if flag(self, IS_PED_IN_ANY_VEHICLE, &[0, 0, 0]) {
                f |= rs::F_VEHICLE;
            }
            if flag(self, IS_PED_SWIMMING, &[]) {
                f |= rs::F_SWIM;
            }
            if flag(self, IS_PED_CLIMBING, &[]) {
                f |= rs::F_CLIMB;
            }
            if self.vault && flag(self, IS_PED_VAULTING, &[]) {
                f |= rs::F_CLIMB;
            }
            f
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

    #[test]
    fn default_backend_maps_natives_and_faults() {
        let mut b = Mock::new();
        b.add(10, 0x10);
        b.add(20, 0x20);
        b.set(PLAYER_PED_ID, Some([0x10, 0x11, 0, 0]));
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(GET_ENTITY_COORDS, Some(pack([1.5, -2.5, 3.25])));
        b.set(GET_ENTITY_SPEED, Some([u64::from(5.5f32.to_bits()), 0, 0, 0]));
        b.set(
            GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS,
            Some(pack([0.5, -0.25, 1.25])),
        );
        b.set(GET_ENTITY_ROTATION, Some(pack([0.1, 0.2, 1.5])));

        let (a, bb) = b.entity_of(10);
        assert_eq!((a, bb), (0x10, 0x11));
        assert_eq!(b.key_of(0x10, 0x11), 10);
        assert_eq!(b.key_of(0, 0), 0);
        assert_eq!(b.entity_of(0), (0, 0));
        assert_eq!(b.entity_of(999), (0, 0));
        assert_eq!(b.player_ped(), 10);
        assert_eq!(b.calls.last().unwrap().0, PLAYER_PED_ID);
        assert!(b.ped_valid(10));
        assert!(!b.ped_valid(999));
        assert!(!b.ped_valid(0));

        assert!(b.entity_exists(10));
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11]);
        assert!(!b.entity_exists(999));
        assert!(!b.entity_dead(10));
        b.set(IS_ENTITY_DEAD, Some([1, 0, 0, 0]));
        assert!(b.entity_dead(10));
        assert!(!b.entity_dead(999));

        assert_eq!(b.entity_coords(10), [1.5, -2.5, 3.25]);
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11, 0]);
        assert_eq!(b.entity_coords(999), [0.0; 3]);
        assert_eq!(b.entity_speed(10), 5.5);
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11]);
        assert_eq!(b.entity_speed(999), 0.0);

        assert_eq!(
            b.offset_from_world(10, [1.0, 2.0, 3.0]),
            Ok([0.5, -0.25, 1.25])
        );
        let v = vec_arg([1.0, 2.0, 3.0]);
        assert_eq!(
            b.calls.last().unwrap().1,
            vec![0x10, 0x11, v[0], v[1]]
        );
        assert_eq!(b.offset_from_world(999, [0.0; 3]), Err(()));
        b.set(GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS, None);
        assert_eq!(b.offset_from_world(10, [0.0; 3]), Err(()));

        assert_eq!(b.entity_rotation(10, 2), Ok([0.1, 0.2, 1.5]));
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11, 2]);
        assert_eq!(b.entity_rotation(999, 2), Err(()));
        b.set(GET_ENTITY_ROTATION, None);
        assert_eq!(b.entity_rotation(10, 2), Err(()));

        let spot = ride::Spot {
            off: [0.25, -0.5, 1.75],
            turn: 0.5,
        };
        b.set(ATTACH_ENTITY_TO_ENTITY, Some([0, 0, 0, 0]));
        assert!(b.put_on(10, 20, spot));
        let off = vec_arg(spot.off);
        let rot = vec_arg([0.0, 0.0, spot.turn]);
        assert_eq!(
            b.calls.last().unwrap().1,
            vec![
                0x10, 0x11, 0x20, 0x21, 0, off[0], off[1], rot[0], rot[1], 0, 0, 0, 1, 2
            ]
        );
        b.set(ATTACH_ENTITY_TO_ENTITY, None);
        assert!(!b.put_on(10, 20, spot));
        assert!(!b.put_on(0, 20, spot));
        assert!(!b.put_on(10, 999, spot));

        b.set(IS_ENTITY_ATTACHED_TO_ENTITY, Some([1, 0, 0, 0]));
        assert!(b.is_on(10, 20));
        assert_eq!(
            b.calls.last().unwrap().1,
            vec![0x10, 0x11, 0x20, 0x21]
        );
        assert!(!b.is_on(999, 20));
        b.set(IS_ENTITY_ATTACHED_TO_ENTITY, None);
        assert!(!b.is_on(10, 20));

        let before = b.calls.len();
        b.detach(10);
        assert_eq!(b.calls.last().unwrap().0, DETACH_ENTITY);
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11, 1, 1]);
        b.clear_tasks(10);
        assert_eq!(b.calls.last().unwrap().0, CLEAR_PED_TASKS);
        assert_eq!(b.calls.last().unwrap().1, vec![0x10, 0x11, 0, 0]);
        b.detach(999);
        b.clear_tasks(999);
        assert_eq!(b.calls.len(), before + 2);
    }

    #[test]
    fn default_state_flags_and_vault_toggle() {
        let mut b = Mock::new();
        b.add(10, 0x10);
        for id in [
            IS_PED_SPRINTING,
            IS_PED_RUNNING,
            IS_PED_WALKING,
            IS_PED_JUMPING,
            IS_PED_FALLING,
            IS_PED_RAGDOLL,
            IS_PED_SWIMMING,
            IS_PED_CLIMBING,
            IS_PED_VAULTING,
        ] {
            b.set(id, Some([0, 0, 0, 0]));
        }
        b.set(IS_PED_IN_ANY_VEHICLE, Some([0, 0, 0, 0]));
        assert_eq!(b.state_flags(0), 0);
        assert_eq!(b.state_flags(999), 0);
        assert_eq!(b.state_flags(10), 0);

        b.calls.clear();
        b.set(IS_PED_SPRINTING, Some([1, 0, 0, 0]));
        assert_eq!(b.state_flags(10), 3);
        assert_eq!(b.call_count(IS_PED_RUNNING), 0);
        assert_eq!(b.call_count(IS_PED_WALKING), 0);
        b.calls.clear();
        b.set(IS_PED_SPRINTING, Some([0, 0, 0, 0]));
        b.set(IS_PED_RUNNING, Some([1, 0, 0, 0]));
        assert_eq!(b.state_flags(10), 2);
        assert_eq!(b.call_count(IS_PED_WALKING), 0);
        b.set(IS_PED_RUNNING, Some([0, 0, 0, 0]));
        b.set(IS_PED_WALKING, Some([1, 0, 0, 0]));
        assert_eq!(b.state_flags(10), 1);

        b.set(IS_PED_WALKING, Some([0, 0, 0, 0]));
        b.set(IS_PED_JUMPING, Some([1, 0, 0, 0]));
        b.set(IS_PED_FALLING, Some([1, 0, 0, 0]));
        b.set(IS_PED_RAGDOLL, Some([1, 0, 0, 0]));
        b.set(IS_PED_IN_ANY_VEHICLE, Some([1, 0, 0, 0]));
        b.set(IS_PED_SWIMMING, Some([1, 0, 0, 0]));
        b.set(IS_PED_CLIMBING, Some([1, 0, 0, 0]));
        b.set(IS_PED_VAULTING, Some([1, 0, 0, 0]));
        let all = rs::F_JUMP
            | rs::F_FALL
            | rs::F_VEHICLE
            | rs::F_SWIM
            | rs::F_CLIMB;
        assert_eq!(b.state_flags(10), all);
        assert!(b
            .calls
            .contains(&(IS_PED_IN_ANY_VEHICLE, vec![0x10, 0x11, 0, 0, 0])));
        b.set(IS_PED_FALLING, Some([0, 0, 0, 0]));
        b.set(IS_PED_RAGDOLL, Some([0, 0, 0, 0]));
        b.set(IS_PED_CLIMBING, Some([0, 0, 0, 0]));
        b.vault = false;
        assert_eq!(
            b.state_flags(10),
            rs::F_JUMP | rs::F_VEHICLE | rs::F_SWIM
        );
        b.set(IS_PED_FALLING, None);
        b.set(IS_PED_RAGDOLL, None);
        assert_eq!(b.state_flags(10), rs::F_JUMP | rs::F_VEHICLE | rs::F_SWIM);
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.add(10, 0x10);
        b.add(20, 0x20);
        b.id = 5;
        b.vault = false;
        b.remotes.insert(3, "casey".to_string());
        b.set(PLAYER_PED_ID, Some([0x10, 0x11, 0, 0]));
        b.networked.push(Networked {
            entity: 20,
            net: 7,
            vehicle: true,
        });
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(IS_ENTITY_DEAD, Some([0, 0, 0, 0]));
        b.set(GET_ENTITY_COORDS, Some(pack([1.0, 2.0, 3.0])));
        b.set(GET_ENTITY_SPEED, Some([u64::from(2.5f32.to_bits()), 0, 0, 0]));
        b.set(
            GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS,
            Some(pack([4.0, 5.0, 6.0])),
        );
        b.set(GET_ENTITY_ROTATION, Some(pack([7.0, 8.0, 9.0])));
        b.set(ATTACH_ENTITY_TO_ENTITY, Some([0, 0, 0, 0]));
        b.set(IS_ENTITY_ATTACHED_TO_ENTITY, Some([1, 0, 0, 0]));
        {
            let mut h = Host::new(&mut b);
            assert_eq!(h.player_ped(), 10);
            assert_eq!(rs::Host::my_id(&mut h), 5);
            assert!(h.ped_valid(10));
            assert_eq!(h.state_flags(10), 0);
            assert!(!h.entity_dead(10));
            assert!(h.entity_exists(10));
            assert_eq!(h.entity_coords(10), [1.0, 2.0, 3.0]);
            assert_eq!(h.entity_speed(10), 2.5);
            assert_eq!(h.networked_entities().len(), 1);
            assert_eq!(h.offset_from_world(10, [1.0, 2.0, 3.0]), Ok([4.0, 5.0, 6.0]));
            assert_eq!(h.entity_rotation(10, 2), Ok([7.0, 8.0, 9.0]));
            assert!(h.put_on(10, 20, ride::Spot::default()));
            assert!(h.is_on(10, 20));
            h.detach(10);
            h.clear_tasks(10);
            assert_eq!(h.reset_follow(3), Some("casey".to_string()));
            assert_eq!(h.reset_follow(99), None);
            assert!(h.remote_exists(3));
            assert!(!h.remote_exists(99));
            h.push_node(5, ride::NODE_RIDE, vec![1, 2]);
            h.log("line".to_string());
        }
        assert_eq!(b.reset_calls, vec![3]);
        assert_eq!(b.nodes, vec![(5, ride::NODE_RIDE, vec![1, 2])]);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.call_count(DETACH_ENTITY), 1);
        assert_eq!(b.call_count(CLEAR_PED_TASKS), 1);
    }

    fn ride_setup(b: &mut Mock) -> u64 {
        let me = 10u64;
        let car = 20u64;
        b.add(me, 0x10);
        b.add(car, 0x20);
        b.set(PLAYER_PED_ID, Some([0x10, 0x11, 0, 0]));
        b.id = 1;
        b.set(GET_ENTITY_COORDS, Some(pack([0.0, 0.0, 0.0])));
        b.set(GET_ENTITY_SPEED, Some([u64::from(5.0f32.to_bits()), 0, 0, 0]));
        b.set(
            GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS,
            Some(pack([0.0, 0.0, 1.2])),
        );
        b.set(GET_ENTITY_ROTATION, Some(pack([0.0, 0.0, 0.0])));
        b.networked.push(Networked {
            entity: car,
            net: 7,
            vehicle: true,
        });
        me
    }

    #[test]
    fn state_step_rides_reports_leaves_and_resets() {
        let mut b = Mock::new();
        let me = ride_setup(&mut b);
        let mut sync = rs::RideSync::new();
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, me, 1000);
            assert_eq!(sync.look_at, 1000);
            assert_eq!(sync.ours.by, 7);
            assert!(h.backend.nodes.is_empty());
            sync.step(&mut h, me, 1040);
            assert_eq!(sync.look_at, 1000);
            sync.step(&mut h, me, 1100);
            sync.step(&mut h, me, 1200);
            sync.step(&mut h, me, 1300);
            sync.step(&mut h, me, 1400);
            assert_eq!(sync.ours.on, 7);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(h.backend.nodes[0].0, 1);
            assert_eq!(h.backend.nodes[0].1, ride::NODE_RIDE);
            assert_eq!(
                h.backend.nodes[0].2,
                ride::write(&ride::Node {
                    net: 7,
                    at: ride::Spot {
                        off: [0.0, 0.0, 1.2],
                        turn: ride::turn_to(0.0, 0.0),
                    },
                })
            );
            assert_eq!(
                h.backend.logs,
                vec!["ride: we stand on vehicle 7; sent".to_string()]
            );
            h.backend.calls.clear();
            sync.step(&mut h, me, 1500);
            assert_eq!(h.backend.count(GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS), 1);
            assert_eq!(h.backend.nodes.len(), 1);
            assert_eq!(h.backend.logs.len(), 1);
        }
    }

    #[test]
    fn state_follow_attaches_faults_lets_go_and_hello() {
        let id = 3u16;
        let ped = 30u64;
        let car = 70u64;
        let node = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.0, 0.0, 1.2],
                turn: 0.25,
            },
        };
        let mut b = Mock::new();
        b.add(ped, 0x30);
        b.add(car, 0x70);
        b.remotes.insert(id, "casey".to_string());
        b.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b.set(IS_ENTITY_ATTACHED_TO_ENTITY, Some([0, 0, 0, 0]));
        b.set(ATTACH_ENTITY_TO_ENTITY, Some([0, 0, 0, 0]));
        b.set(GET_ENTITY_COORDS, Some(pack([0.0, 0.0, 0.0])));
        b.set(
            GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS,
            Some(pack([0.1, 0.2, 0.3])),
        );
        b.set(GET_ENTITY_ROTATION, Some(pack([0.0, 0.0, 0.5])));
        b.networked.push(Networked {
            entity: car,
            net: 7,
            vehicle: true,
        });
        let mut sync = rs::RideSync::new();
        {
            let mut h = Host::new(&mut b);
            assert!(sync.on_node(id, ride::NODE_RIDE, &ride::write(&node)));
            assert!(sync.follow(&mut h, id, ped, false, 1000));
            let held = sync.held[&id];
            assert_eq!(held.to, car);
            assert_eq!(held.ped, ped);
            assert_eq!(held.at, 1000);
            assert!(held.copy.placed);
            assert_eq!(h.backend.count(CLEAR_PED_TASKS), 1);
            assert_eq!(h.backend.count(ATTACH_ENTITY_TO_ENTITY), 1);
            assert_eq!(
                h.backend.logs[0],
                "ride: player 3 stands on vehicle 7, at 0.0 0.0 1.2 from its middle"
            );
            assert!(sync.follow(&mut h, id, ped, false, 1100));
            assert_eq!(sync.held[&id].check_at, 1600);
            assert_eq!(h.backend.count(IS_ENTITY_ATTACHED_TO_ENTITY), 1);
            assert_eq!(h.backend.count(ATTACH_ENTITY_TO_ENTITY), 2);
            h.backend.native.insert(IS_ENTITY_ATTACHED_TO_ENTITY, Some([0, 0, 0, 0]));
            h.backend.native.insert(ATTACH_ENTITY_TO_ENTITY, None);
            assert!(!sync.follow(&mut h, id, ped, false, 1600));
            assert_eq!(sync.held[&id].to, 0);
            assert_eq!(sync.held[&id].ped, 0);
            assert_eq!(h.backend.reset_calls, vec![id]);
            assert_eq!(h.backend.count(DETACH_ENTITY), 0);
            assert_eq!(
                h.backend.logs[1],
                "ride: attaching a copy faulted (guarded): players on cars are shown as before"
            );
            assert_eq!(
                h.backend.logs[2],
                "ride: player 3 (casey) is off it"
            );
            assert!(sync.broken);
            sync.broken = false;
            h.backend.native.insert(ATTACH_ENTITY_TO_ENTITY, Some([0, 0, 0, 0]));
            h.backend.native.insert(IS_ENTITY_ATTACHED_TO_ENTITY, Some([0, 0, 0, 0]));
            assert!(sync.follow(&mut h, id, ped, false, 2200));
            assert_eq!(sync.held[&id].to, car);
            assert_eq!(h.backend.count(ATTACH_ENTITY_TO_ENTITY), 4);
            assert_eq!(h.backend.logs.len(), 4);
            h.backend.native.insert(IS_ENTITY_ATTACHED_TO_ENTITY, Some([1, 0, 0, 0]));
            assert!(!sync.follow(&mut h, id, ped, true, 2300));
            assert_eq!(h.backend.count(DETACH_ENTITY), 1);
            assert_eq!(sync.held[&id].to, 0);
            assert_eq!(h.backend.reset_calls, vec![id, id]);
            assert_eq!(
                h.backend.logs.last().unwrap(),
                "ride: player 3 (casey) is off it"
            );
            sync.hello(&mut h);
            assert!(sync.held.is_empty());
            assert_eq!(sync.ours, ride::Ours::default());
        }

        let mut b2 = Mock::new();
        b2.add(ped, 0x30);
        b2.add(car, 0x70);
        b2.remotes.insert(4, "d".to_string());
        b2.set(DOES_ENTITY_EXIST, Some([1, 0, 0, 0]));
        b2.set(IS_ENTITY_ATTACHED_TO_ENTITY, Some([0, 0, 0, 0]));
        b2.set(GET_ENTITY_COORDS, Some(pack([0.0, 0.0, 0.0])));
        b2.set(GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS, None);
        b2.set(GET_ENTITY_ROTATION, Some(pack([0.0, 0.0, 0.0])));
        b2.networked.push(Networked {
            entity: car,
            net: 7,
            vehicle: true,
        });
        let mut sync2 = rs::RideSync::new();
        {
            let mut h = Host::new(&mut b2);
            assert!(sync2.on_node(4, ride::NODE_RIDE, &ride::write(&node)));
            assert!(!sync2.follow(&mut h, 4, ped, false, 1000));
            assert!(sync2.broken);
            assert_eq!(
                h.backend.logs,
                vec![
                    "ride: reading where a copy is faulted (guarded): players on cars are shown as before"
                        .to_string()
                ]
            );
            assert_eq!(sync2.held[&4].to, 0);
            sync2.ours.on = 7;
            sync2.ours.by = 7;
            sync2.held.insert(
                1,
                Held {
                    n: ride::Node {
                        net: 7,
                        at: ride::Spot::default(),
                    },
                    to: 0,
                    ..Held::default()
                },
            );
            sync2.held.insert(2, Held::default());
            sync2.hello(&mut h);
            assert!(sync2.held.is_empty());
            assert_eq!(sync2.ours, ride::Ours::default());
            assert!(sync2.broken);
        }
    }

    #[test]
    fn global_state_node_reset_and_lock() {
        let _guard = lock_tests();
        reset_for_tests();
        let node = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.5, -0.25, 2.0],
                turn: 1.5,
            },
        };
        assert!(!on_node(3, 31, &ride::write(&node)));
        assert!(!broken());
        assert!(on_node(3, ride::NODE_RIDE, &ride::write(&node)));
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_mut().unwrap();
            assert_eq!(state.held[&3].n, node);
            assert_eq!(state.held[&3].to, 0);
        }
        reset();
        {
            let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_ref().unwrap();
            assert!(state.held.is_empty());
            assert_eq!(state.ours, ride::Ours::default());
        }
        reset_for_tests();
    }
}
