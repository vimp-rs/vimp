use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::fuelsync as fs;
use vimp_client::wire::{Item, ITEM_NODE};

const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;

pub trait Backend {
    fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]>;
    fn entity_of(&mut self, key: u64) -> (u64, u64);
    fn my_id(&mut self) -> i32;
    fn my_vehicles(&mut self) -> Vec<fs::MyVehicle>;
    fn remote_vehicle(&mut self, net: u16) -> Option<fs::Remote>;
    fn push_item(&mut self, item: Item);
    fn log(&mut self, line: &str);

    fn vehicle_valid(&mut self, vehicle: u64) -> bool {
        let (a, b) = self.entity_of(vehicle);
        a != 0 || b != 0
    }

    fn entity_exists(&mut self, vehicle: u64) -> bool {
        let (a, b) = self.entity_of(vehicle);
        if a == 0 && b == 0 {
            return false;
        }
        self.call_native(DOES_ENTITY_EXIST, &[a, b])
            .is_some_and(|r| r[0] != 0)
    }

    fn fuel_level(&mut self, vehicle: u64) -> fs::FuelLevel {
        let (a, b) = self.entity_of(vehicle);
        if a == 0 && b == 0 {
            return fs::FuelLevel::NoTank;
        }
        let mut cap = -1.0f32;
        let mut inside = -1.0f32;
        let args = [
            a,
            b,
            std::ptr::addr_of_mut!(cap) as usize as u64,
            std::ptr::addr_of_mut!(inside) as usize as u64,
        ];
        if self.call_native(fs::K_GET, &args).is_none() {
            return fs::FuelLevel::Fault;
        }
        match fs::full_from(cap, inside) {
            Some(full) => fs::FuelLevel::Full(full),
            None => fs::FuelLevel::NoTank,
        }
    }

    fn fuel_fill(&mut self, vehicle: u64, full: f32) -> bool {
        let (a, b) = self.entity_of(vehicle);
        if a == 0 && b == 0 {
            return false;
        }
        self.call_native(fs::K_SET, &[a, b, u64::from(full.to_bits())])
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

    fn my_id(&mut self) -> i32 {
        crate::session::app().my_id.load(Ordering::Relaxed)
    }

    fn my_vehicles(&mut self) -> Vec<fs::MyVehicle> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state
            .world
            .my_vehicles
            .values()
            .map(|mv| fs::MyVehicle {
                net: mv.net,
                vehicle: mv.entity,
            })
            .collect()
    }

    fn remote_vehicle(&mut self, net: u16) -> Option<fs::Remote> {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.world.remotes.get(&net).map(|rm| fs::Remote {
            kind: rm.kind,
            spawned: rm.spawned,
            left: rm.left,
            ped: rm.ped,
        })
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

pub struct Host<'a, B: Backend> {
    backend: &'a mut B,
}

impl<'a, B: Backend> Host<'a, B> {
    pub fn new(backend: &'a mut B) -> Self {
        Host { backend }
    }
}

impl<B: Backend> fs::Host for Host<'_, B> {
    fn my_id(&mut self) -> i32 {
        self.backend.my_id()
    }

    fn my_vehicles(&mut self) -> Vec<fs::MyVehicle> {
        self.backend.my_vehicles()
    }

    fn vehicle_valid(&mut self, vehicle: fs::Vehicle) -> bool {
        self.backend.vehicle_valid(vehicle)
    }

    fn entity_exists(&mut self, vehicle: fs::Vehicle) -> bool {
        self.backend.entity_exists(vehicle)
    }

    fn fuel_level(&mut self, vehicle: fs::Vehicle) -> fs::FuelLevel {
        self.backend.fuel_level(vehicle)
    }

    fn fuel_fill(&mut self, vehicle: fs::Vehicle, full: f32) -> bool {
        self.backend.fuel_fill(vehicle, full)
    }

    fn remote_vehicle(&mut self, net: u16) -> Option<fs::Remote> {
        self.backend.remote_vehicle(net)
    }

    fn push_item(&mut self, item: Item) {
        self.backend.push_item(item);
    }

    fn log(&mut self, line: String) {
        self.backend.log(&line);
    }
}

static STATE: Mutex<Option<fs::FuelSync>> = Mutex::new(None);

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

fn with_state<R>(f: impl FnOnce(&mut fs::FuelSync, &mut Host<'_, ProdBackend>) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(fs::FuelSync::new);
    let mut backend = ProdBackend;
    let mut host = Host::new(&mut backend);
    f(state, &mut host)
}

pub fn step(now: u64) {
    with_state(|state, host| state.step(host, now));
}

pub fn on_node(net: u16, node: u8, version: u16, data: &[u8], now: u64) -> bool {
    with_state(|state, _| state.on_node(net, node, version, data, now))
}

pub fn on_entity(net: u16) {
    with_state(|state, _| state.on_entity(net));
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

pub fn tank_count() -> usize {
    with_state(|state, _| state.tanks.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use vimp_client::fuel::{self, pack, unpack, NODE_FUEL};

    struct Mock {
        id: i32,
        entities: BTreeMap<u64, (u64, u64)>,
        exists: BTreeSet<(u64, u64)>,
        tanks: BTreeMap<(u64, u64), (f32, f32)>,
        get_fault: bool,
        set_fault: bool,
        exists_fault: bool,
        fills: Vec<((u64, u64), f32)>,
        my: Vec<fs::MyVehicle>,
        remotes: BTreeMap<u16, fs::Remote>,
        items: Vec<Item>,
        logs: Vec<String>,
        calls: Vec<(u64, Vec<u64>)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                entities: BTreeMap::new(),
                exists: BTreeSet::new(),
                tanks: BTreeMap::new(),
                get_fault: false,
                set_fault: false,
                exists_fault: false,
                fills: Vec::new(),
                my: Vec::new(),
                remotes: BTreeMap::new(),
                items: Vec::new(),
                logs: Vec::new(),
                calls: Vec::new(),
            }
        }

        fn add_vehicle(&mut self, key: u64, a: u64, b: u64, cap: f32, inside: f32) {
            self.entities.insert(key, (a, b));
            self.exists.insert((a, b));
            self.tanks.insert((a, b), (cap, inside));
        }
    }

    impl Backend for Mock {
        fn call_native(&mut self, id: u64, args: &[u64]) -> Option<[u64; 4]> {
            self.calls.push((id, args.to_vec()));
            match id {
                DOES_ENTITY_EXIST => {
                    if self.exists_fault {
                        return None;
                    }
                    let cells = (args[0], args[1]);
                    Some([u64::from(self.exists.contains(&cells)), 0, 0, 0])
                }
                fs::K_GET => {
                    if self.get_fault {
                        return None;
                    }
                    if args.len() == 4 && args[2] != 0 && args[3] != 0 {
                        if let Some(&(cap, inside)) = self.tanks.get(&(args[0], args[1])) {
                            unsafe {
                                (args[2] as usize as *mut f32).write(cap);
                                (args[3] as usize as *mut f32).write(inside);
                            }
                        }
                    }
                    Some([0; 4])
                }
                fs::K_SET => {
                    if self.set_fault {
                        return None;
                    }
                    let full = f32::from_bits(args[2] as u32);
                    let cells = (args[0], args[1]);
                    if args.len() == 3 {
                        self.fills.push((cells, full));
                        if let Some(t) = self.tanks.get_mut(&cells) {
                            t.1 = full * t.0;
                        }
                    }
                    Some([0; 4])
                }
                _ => None,
            }
        }

        fn entity_of(&mut self, key: u64) -> (u64, u64) {
            self.entities.get(&key).copied().unwrap_or((0, 0))
        }

        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn my_vehicles(&mut self) -> Vec<fs::MyVehicle> {
            self.my.clone()
        }

        fn remote_vehicle(&mut self, net: u16) -> Option<fs::Remote> {
            self.remotes.get(&net).cloned()
        }

        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn default_backend_maps_natives_pointers_and_faults() {
        let mut b = Mock::new();
        b.add_vehicle(7, 0x50, 0x51, 60.0, 30.0);
        assert!(b.vehicle_valid(7));
        assert!(b.entity_exists(7));
        assert_eq!(b.fuel_level(7), fs::FuelLevel::Full(0.5));
        let get = b
            .calls
            .iter()
            .find(|(id, _)| *id == fs::K_GET)
            .unwrap();
        assert_eq!(get.1.len(), 4);
        assert_eq!(get.1[0], 0x50);
        assert_eq!(get.1[1], 0x51);
        assert_ne!(get.1[2], 0);
        assert_ne!(get.1[3], 0);
        assert_eq!(
            b.calls
                .iter()
                .find(|(id, _)| *id == DOES_ENTITY_EXIST)
                .unwrap()
                .1,
            vec![0x50, 0x51]
        );

        assert!(b.fuel_fill(7, 0.25));
        assert_eq!(b.tanks[&(0x50, 0x51)].1, 15.0);
        let set = b.calls.iter().find(|(id, _)| *id == fs::K_SET).unwrap();
        assert_eq!(
            set.1,
            vec![0x50, 0x51, u64::from(0.25f32.to_bits())]
        );
        assert_eq!(b.fuel_level(7), fs::FuelLevel::Full(0.25));

        b.entities.insert(8, (0x60, 0x61));
        b.exists.insert((0x60, 0x61));
        assert_eq!(b.fuel_level(8), fs::FuelLevel::NoTank);
        assert!(!b.entity_exists(9));
        assert!(!b.vehicle_valid(9));
        assert_eq!(b.fuel_level(9), fs::FuelLevel::NoTank);
        assert!(!b.fuel_fill(9, 0.5));

        let before = b.calls.len();
        assert!(!b.entity_exists(10));
        assert_eq!(b.calls.len(), before);

        b.entities.insert(10, (0x70, 0x71));
        assert!(!b.entity_exists(10));
        assert!(b.vehicle_valid(10));

        b.get_fault = true;
        assert_eq!(b.fuel_level(7), fs::FuelLevel::Fault);
        b.set_fault = true;
        assert!(!b.fuel_fill(7, 0.5));
        b.exists_fault = true;
        assert!(!b.entity_exists(7));
    }

    #[test]
    fn host_delegates_every_call() {
        let mut b = Mock::new();
        b.id = 9;
        b.add_vehicle(7, 0x50, 0x51, 60.0, 30.0);
        b.my.push(fs::MyVehicle { net: 5, vehicle: 7 });
        b.remotes.insert(
            3,
            fs::Remote {
                kind: fs::K_ENTITY_VEHICLE,
                spawned: true,
                left: false,
                ped: 7,
            },
        );
        let item = Item {
            kind: ITEM_NODE,
            net: 5,
            node: NODE_FUEL,
            version: 2,
            data: vec![1, 2],
            ..Item::default()
        };
        {
            let mut h = Host::new(&mut b);
            assert_eq!(fs::Host::my_id(&mut h), 9);
            assert_eq!(
                fs::Host::my_vehicles(&mut h),
                vec![fs::MyVehicle { net: 5, vehicle: 7 }]
            );
            assert!(fs::Host::vehicle_valid(&mut h, 7));
            assert!(fs::Host::entity_exists(&mut h, 7));
            assert_eq!(fs::Host::fuel_level(&mut h, 7), fs::FuelLevel::Full(0.5));
            assert!(fs::Host::fuel_fill(&mut h, 7, 0.5));
            assert_eq!(
                fs::Host::remote_vehicle(&mut h, 3),
                Some(fs::Remote {
                    kind: fs::K_ENTITY_VEHICLE,
                    spawned: true,
                    left: false,
                    ped: 7,
                })
            );
            assert_eq!(fs::Host::remote_vehicle(&mut h, 4), None);
            fs::Host::push_item(&mut h, item.clone());
            fs::Host::log(&mut h, "line".to_string());
        }
        assert_eq!(b.items, vec![item]);
        assert_eq!(b.logs, vec!["line".to_string()]);
        assert_eq!(b.fills.len(), 1);
    }

    #[test]
    fn own_vehicle_says_with_version_and_throttles_look() {
        let mut b = Mock::new();
        b.id = 1;
        b.my.push(fs::MyVehicle { net: 0, vehicle: 99 });
        b.my.push(fs::MyVehicle { net: 12, vehicle: 7 });
        b.add_vehicle(7, 0x50, 0x51, 50.0, 25.0);
        let mut sync = fs::FuelSync::new();
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 100);
        }
        assert_eq!(b.items.len(), 1);
        let item = &b.items[0];
        assert_eq!(item.kind, ITEM_NODE);
        assert_eq!(item.net, 12);
        assert_eq!(item.node, NODE_FUEL);
        assert_eq!(item.version, 1);
        assert_eq!(item.data, fuel::write(pack(0.5)));
        assert_eq!(
            b.logs,
            vec!["fuel: our vehicle 12 has 50.0 % in its tank; sent".to_string()]
        );
        assert_eq!(sync.tanks[&12].next_at, 100 + fuel::K_LOOK_MS);
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 1099);
        }
        assert_eq!(b.items.len(), 1);
        b.tanks.insert((0x50, 0x51), (50.0, 30.0));
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 1100);
        }
        assert_eq!(b.items.len(), 2);
        assert_eq!(b.items[1].version, 2);
        assert_eq!(b.items[1].data, fuel::write(pack(0.6)));
        assert_eq!(
            b.logs[1],
            "fuel: our vehicle 12 has 60.0 % in its tank; sent"
        );
        b.id = -1;
        b.tanks.insert((0x50, 0x51), (50.0, 10.0));
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 2200);
        }
        assert_eq!(b.items.len(), 2);
        assert_eq!(b.logs.len(), 2);
    }

    #[test]
    fn remote_tanks_heard_node_fill_and_entity_reset() {
        let mut b = Mock::new();
        b.id = 1;
        b.add_vehicle(0xAA, 0xA0, 0xA1, 50.0, 50.0);
        b.remotes.insert(
            9,
            fs::Remote {
                kind: fs::K_ENTITY_VEHICLE,
                spawned: true,
                left: false,
                ped: 0xAA,
            },
        );
        let mut sync = fs::FuelSync::new();
        assert!(!sync.on_node(9, 99, 1, &[0, 0], 10));
        assert!(sync.tanks.is_empty());
        assert!(sync.on_node(9, NODE_FUEL, 3, &[1], 10));
        assert!(sync.tanks.is_empty());
        assert!(sync.on_node(9, NODE_FUEL, 4, &fuel::write(pack(0.5)), 20));
        assert_eq!(sync.tanks[&9].version, 4);
        assert_eq!(sync.tanks[&9].next_at, 0);
        assert_eq!(sync.tanks[&9].tank.said, pack(0.5));
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 30);
        }
        assert_eq!(b.fills.len(), 1);
        assert_eq!(b.fills[0].0, (0xA0, 0xA1));
        assert_eq!(b.fills[0].1.to_bits(), unpack(pack(0.5)).to_bits());
        assert_eq!(
            b.logs.last().unwrap(),
            "fuel: vehicle 9's tank set from 100.0 % to its owner's 50.0 %"
        );
        assert_eq!(sync.tanks[&9].next_at, 30 + fuel::K_LOOK_MS);
        assert!(!sync.tanks[&9].tank.taken);
        assert_eq!(
            sync.tanks
                .get_mut(&9)
                .unwrap()
                .tank
                .step(fs::vehicle_key(0xAA), false, 0.5, 30),
            fuel::Do::None
        );
        assert!(sync.tanks[&9].tank.taken);

        let calls = b.calls.len();
        b.remotes.get_mut(&9).unwrap().left = true;
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 5000);
        }
        assert_eq!(b.fills.len(), 1);
        assert_eq!(b.calls.len(), calls);
        b.remotes.get_mut(&9).unwrap().left = false;
        b.remotes.get_mut(&9).unwrap().spawned = false;
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 6000);
        }
        assert_eq!(b.fills.len(), 1);
        b.remotes.get_mut(&9).unwrap().spawned = true;
        b.remotes.get_mut(&9).unwrap().kind = 1;
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 7000);
        }
        assert_eq!(b.fills.len(), 1);

        sync.on_entity(9);
        assert!(sync.tanks.is_empty());
        sync.on_node(4, NODE_FUEL, 1, &fuel::write(1), 10);
        sync.on_node(5, NODE_FUEL, 1, &fuel::write(2), 10);
        sync.hello();
        assert!(sync.tanks.is_empty());
    }

    #[test]
    fn faults_latch_broken_and_missing_tanks_are_quiet() {
        let mut b = Mock::new();
        b.id = 1;
        b.my.push(fs::MyVehicle { net: 1, vehicle: 7 });
        b.add_vehicle(7, 0x50, 0x51, 50.0, 25.0);
        b.get_fault = true;
        let mut sync = fs::FuelSync::new();
        {
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 100);
        }
        assert!(sync.broken);
        assert!(b.items.is_empty());
        assert_eq!(
            b.logs,
            vec![
                "fuel: GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL faulted (guarded): petrol is not shared"
                    .to_string()
            ]
        );
        assert_eq!(sync.tanks[&1].next_at, 1100);

        let mut b2 = Mock::new();
        b2.id = 1;
        b2.add_vehicle(7, 0x50, 0x51, 50.0, 50.0);
        b2.remotes.insert(
            9,
            fs::Remote {
                kind: fs::K_ENTITY_VEHICLE,
                spawned: true,
                left: false,
                ped: 7,
            },
        );
        b2.set_fault = true;
        let mut sync2 = fs::FuelSync::new();
        {
            let mut h = Host::new(&mut b2);
            assert!(sync2.on_node(9, NODE_FUEL, 1, &fuel::write(pack(0.4)), 50));
            sync2.step(&mut h, 100);
        }
        assert!(sync2.broken);
        assert_eq!(
            b2.logs,
            vec![
                "fuel: SET_PETROL_LEVEL_FRACTION faulted (guarded): petrol is not shared"
                    .to_string()
            ]
        );

        let mut b3 = Mock::new();
        b3.id = 1;
        b3.my.push(fs::MyVehicle { net: 2, vehicle: 8 });
        b3.entities.insert(8, (0x60, 0x61));
        b3.exists.insert((0x60, 0x61));
        let mut sync3 = fs::FuelSync::new();
        {
            let mut h = Host::new(&mut b3);
            sync3.step(&mut h, 100);
        }
        assert!(!sync3.broken);
        assert!(b3.logs.is_empty());
        assert!(b3.items.is_empty());
        assert_eq!(sync3.tanks[&2].next_at, 1100);
        b3.exists.remove(&(0x60, 0x61));
        {
            let mut h = Host::new(&mut b3);
            sync3.step(&mut h, 1200);
        }
        assert_eq!(sync3.tanks[&2].next_at, 1100);
        assert!(b3.fills.is_empty());

        let mut b4 = Mock::new();
        b4.id = 1;
        b4.my.push(fs::MyVehicle { net: 3, vehicle: 9 });
        let mut sync4 = fs::FuelSync::new();
        {
            let mut h = Host::new(&mut b4);
            sync4.step(&mut h, 100);
        }
        assert!(!sync4.broken);
        assert!(b4.calls.is_empty());
        assert_eq!(sync4.tanks[&3].next_at, 0);
    }

    #[test]
    fn logs_stop_after_sixty_lines_but_state_continues() {
        let mut b = Mock::new();
        b.id = 1;
        b.my.push(fs::MyVehicle { net: 1, vehicle: 7 });
        b.add_vehicle(7, 0x50, 0x51, 100.0, 10.0);
        let mut sync = fs::FuelSync::default();
        for i in 0..65u64 {
            let inside = if i % 2 == 0 { 90.0 } else { 10.0 };
            b.tanks.insert((0x50, 0x51), (100.0, inside));
            let mut h = Host::new(&mut b);
            sync.step(&mut h, 1000 + (i + 1) * 2000);
        }
        assert_eq!(b.items.len(), 65);
        assert_eq!(b.logs.len(), 60);
        assert_eq!(sync.lines, 65);
        assert_eq!(b.items[64].version, 65);
        assert_eq!(b.items[64].data, fuel::write(pack(0.9)));
    }

    #[test]
    fn global_reset_clears_tanks_and_keeps_broken_and_line_latch() {
        let _guard = lock_tests();
        reset_for_tests();
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let mut state = fs::FuelSync::default();
            state.broken = true;
            state.lines = 42;
            state.tanks.insert(3, fs::Shared::default());
            state.tanks.insert(4, fs::Shared::default());
            *guard = Some(state);
        }
        assert_eq!(tank_count(), 2);
        assert!(broken());
        assert_eq!(lines(), 42);
        reset();
        assert_eq!(tank_count(), 0);
        assert!(broken());
        assert_eq!(lines(), 42);
        assert!(on_node(9, NODE_FUEL, 2, &fuel::write(7), 5));
        assert_eq!(tank_count(), 1);
        assert!(!on_node(9, 99, 1, &[], 5));
        assert!(on_node(9, NODE_FUEL, 3, &[1], 5));
        assert_eq!(tank_count(), 1);
        on_entity(9);
        assert_eq!(tank_count(), 0);
        hello();
        assert_eq!(tank_count(), 0);
        assert!(broken());
        assert_eq!(lines(), 42);
        reset_for_tests();
    }
}
