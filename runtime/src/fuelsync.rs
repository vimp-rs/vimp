use std::collections::BTreeMap;

use crate::fuel::{self, Tank};
use crate::wire::{Item, ITEM_NODE};

pub const K_GET: u64 = 0x9D38_25FF_88C2_ACF0;
pub const K_SET: u64 = 0x27AF_2B2C_B362_AC7B;
pub const K_VEHICLE_MIX: u64 = 0x9E37_79B9_7F4A_7C15;
pub const K_ENTITY_VEHICLE: u8 = 2;

pub type Vehicle = u64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FuelLevel {
    Full(f32),
    NoTank,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MyVehicle {
    pub net: u16,
    pub vehicle: Vehicle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub left: bool,
    pub ped: Vehicle,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn my_vehicles(&mut self) -> Vec<MyVehicle>;
    fn vehicle_valid(&mut self, vehicle: Vehicle) -> bool;
    fn entity_exists(&mut self, vehicle: Vehicle) -> bool;
    fn fuel_level(&mut self, vehicle: Vehicle) -> FuelLevel;
    fn fuel_fill(&mut self, vehicle: Vehicle, full: f32) -> bool;
    fn remote_vehicle(&mut self, net: u16) -> Option<Remote>;
    fn push_item(&mut self, item: Item);
    fn log(&mut self, line: String);
}

pub fn full_from(capacity: f32, inside: f32) -> Option<f32> {
    if !(capacity > 0.0 && capacity < 100000.0 && inside >= 0.0) {
        return None;
    }
    Some(if inside < capacity {
        inside / capacity
    } else {
        1.0
    })
}

pub fn vehicle_key(vehicle: Vehicle) -> u64 {
    let a = vehicle as u32;
    let b = (vehicle >> 32) as u32;
    u64::from(a) ^ u64::from(b).wrapping_mul(K_VEHICLE_MIX)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shared {
    pub tank: Tank,
    pub version: u16,
    pub next_at: u64,
}

#[derive(Debug, Default)]
pub struct FuelSync {
    pub tanks: BTreeMap<u16, Shared>,
    pub broken: bool,
    pub lines: i32,
}

fn look<H: Host>(
    host: &mut H,
    net: u16,
    vehicle: Vehicle,
    ours: bool,
    t: &mut Shared,
    now: u64,
    broken: &mut bool,
    lines: &mut i32,
) {
    if now < t.next_at || !host.vehicle_valid(vehicle) || !host.entity_exists(vehicle) {
        return;
    }
    t.next_at = now + fuel::K_LOOK_MS;
    let full = match host.fuel_level(vehicle) {
        FuelLevel::Full(full) => full,
        FuelLevel::NoTank => return,
        FuelLevel::Fault => {
            host.log(
                "fuel: GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL faulted (guarded): petrol is not shared"
                    .to_string(),
            );
            *broken = true;
            return;
        }
    };
    let what = t.tank.step(vehicle_key(vehicle), ours, full, now);
    if what == fuel::Do::Fill {
        let to = fuel::unpack(t.tank.said);
        if !host.fuel_fill(vehicle, to) {
            host.log(
                "fuel: SET_PETROL_LEVEL_FRACTION faulted (guarded): petrol is not shared".to_string(),
            );
            *broken = true;
        } else {
            *lines += 1;
            if *lines <= 60 {
                host.log(format!(
                    "fuel: vehicle {}'s tank set from {:.1} % to its owner's {:.1} %",
                    net,
                    full * 100.0,
                    to * 100.0
                ));
            }
        }
    } else if what == fuel::Do::Say {
        t.version = t.version.wrapping_add(1);
        host.push_item(Item {
            kind: ITEM_NODE,
            net,
            node: fuel::NODE_FUEL,
            version: t.version,
            data: fuel::write(t.tank.said),
            ..Item::default()
        });
        *lines += 1;
        if *lines <= 60 {
            host.log(format!(
                "fuel: our vehicle {} has {:.1} % in its tank; sent",
                net,
                full * 100.0
            ));
        }
    }
}

impl FuelSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step<H: Host>(&mut self, host: &mut H, now: u64) {
        if self.broken || host.my_id() < 0 {
            return;
        }
        let my = host.my_vehicles();
        for mv in my {
            if mv.net == 0 {
                continue;
            }
            let t = self.tanks.entry(mv.net).or_default();
            look(
                host,
                mv.net,
                mv.vehicle,
                true,
                t,
                now,
                &mut self.broken,
                &mut self.lines,
            );
            if self.broken {
                return;
            }
        }
        for (&net, t) in self.tanks.iter_mut() {
            if now < t.next_at {
                continue;
            }
            let Some(remote) = host.remote_vehicle(net) else {
                continue;
            };
            if remote.kind != K_ENTITY_VEHICLE || !remote.spawned || remote.left {
                continue;
            }
            look(
                host,
                net,
                remote.ped,
                false,
                t,
                now,
                &mut self.broken,
                &mut self.lines,
            );
            if self.broken {
                return;
            }
        }
    }

    pub fn on_node(
        &mut self,
        net: u16,
        node: u8,
        version: u16,
        data: &[u8],
        now: u64,
    ) -> bool {
        if node != fuel::NODE_FUEL {
            return false;
        }
        let Some(v) = fuel::read(data) else {
            return true;
        };
        let t = self.tanks.entry(net).or_default();
        t.version = version;
        t.tank.heard(v, now);
        t.next_at = 0;
        true
    }

    pub fn on_entity(&mut self, net: u16) {
        self.tanks.remove(&net);
    }

    pub fn hello(&mut self) {
        self.tanks.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fuel::{pack, unpack, Do};
    use crate::wire::ITEM_NODE;

    struct Mock {
        id: i32,
        my: Vec<MyVehicle>,
        remote: BTreeMap<u16, Remote>,
        valid: BTreeMap<Vehicle, bool>,
        exists: BTreeMap<Vehicle, bool>,
        fuel: BTreeMap<Vehicle, (f32, f32)>,
        fault_level: bool,
        fault_fill: bool,
        fills: Vec<(Vehicle, f32)>,
        items: Vec<Item>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                my: Vec::new(),
                remote: BTreeMap::new(),
                valid: BTreeMap::new(),
                exists: BTreeMap::new(),
                fuel: BTreeMap::new(),
                fault_level: false,
                fault_fill: false,
                fills: Vec::new(),
                items: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn add_vehicle(&mut self, veh: Vehicle, full: f32) {
            self.valid.insert(veh, true);
            self.exists.insert(veh, true);
            self.fuel.insert(veh, (50.0, full * 50.0));
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            self.my.clone()
        }

        fn vehicle_valid(&mut self, vehicle: Vehicle) -> bool {
            self.valid.get(&vehicle).copied().unwrap_or(false)
        }

        fn entity_exists(&mut self, vehicle: Vehicle) -> bool {
            self.exists.get(&vehicle).copied().unwrap_or(false)
        }

        fn fuel_level(&mut self, vehicle: Vehicle) -> FuelLevel {
            if self.fault_level {
                return FuelLevel::Fault;
            }
            match self.fuel.get(&vehicle) {
                Some(&(cap, inside)) => match full_from(cap, inside) {
                    Some(full) => FuelLevel::Full(full),
                    None => FuelLevel::NoTank,
                },
                None => FuelLevel::NoTank,
            }
        }

        fn fuel_fill(&mut self, vehicle: Vehicle, full: f32) -> bool {
            if self.fault_fill {
                return false;
            }
            self.fills.push((vehicle, full));
            if let Some((cap, inside)) = self.fuel.get_mut(&vehicle) {
                *inside = full * *cap;
            }
            true
        }

        fn remote_vehicle(&mut self, net: u16) -> Option<Remote> {
            self.remote.get(&net).cloned()
        }

        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn level_math_bounds_and_vehicle_key() {
        assert_eq!(full_from(50.0, 25.0), Some(0.5));
        assert_eq!(full_from(50.0, 75.0), Some(1.0));
        assert_eq!(full_from(50.0, 50.0), Some(1.0));
        assert_eq!(full_from(0.0, 0.0), None);
        assert_eq!(full_from(100000.0, 1.0), None);
        assert_eq!(full_from(50.0, -0.1), None);
        assert_eq!(full_from(f32::NAN, 1.0), None);
        assert_eq!(full_from(50.0, f32::NAN), None);
        assert_eq!(full_from(50.0, f32::INFINITY), Some(1.0));
        let v = (0x1234_5678u64 << 32) | 0x9ABC_DEF0u64;
        assert_eq!(
            vehicle_key(v),
            0x9ABC_DEF0u64 ^ 0x1234_5678u64.wrapping_mul(K_VEHICLE_MIX)
        );
        assert_eq!(vehicle_key(7), 7);
    }

    #[test]
    fn own_vehicle_says_and_throttles_look() {
        let mut host = Mock::new();
        host.my.push(MyVehicle { net: 0, vehicle: 4 });
        host.my.push(MyVehicle { net: 12, vehicle: 0xAA });
        host.add_vehicle(0xAA, 0.5);
        let mut sync = FuelSync::new();
        sync.step(&mut host, 100);
        assert_eq!(host.items.len(), 1);
        let item = &host.items[0];
        assert_eq!(item.kind, ITEM_NODE);
        assert_eq!(item.net, 12);
        assert_eq!(item.node, fuel::NODE_FUEL);
        assert_eq!(item.version, 1);
        assert_eq!(item.data, fuel::write(pack(0.5)));
        assert_eq!(host.logs.len(), 1);
        assert_eq!(host.logs[0], "fuel: our vehicle 12 has 50.0 % in its tank; sent");
        assert_eq!(sync.tanks[&12].next_at, 100 + fuel::K_LOOK_MS);
        sync.step(&mut host, 1099);
        assert_eq!(host.items.len(), 1);
        host.fuel.insert(0xAA, (50.0, 30.0));
        sync.step(&mut host, 1100);
        assert_eq!(host.items.len(), 2);
        assert_eq!(host.items[1].version, 2);
        assert_eq!(host.items[1].data, fuel::write(pack(0.6)));
        host.id = -1;
        host.fuel.insert(0xAA, (50.0, 10.0));
        sync.step(&mut host, 2200);
        assert_eq!(host.items.len(), 2);
        assert_eq!(host.logs.len(), 2);
    }

    #[test]
    fn remote_tanks_heard_node_fill_and_entity_reset() {
        let mut host = Mock::new();
        host.remote.insert(
            9,
            Remote {
                kind: K_ENTITY_VEHICLE,
                spawned: true,
                left: false,
                ped: 0x99,
            },
        );
        host.add_vehicle(0x99, 1.0);
        let mut sync = FuelSync::new();
        assert!(!sync.on_node(9, 99, 1, &[0, 0], 10));
        assert!(sync.tanks.is_empty());
        assert!(sync.on_node(9, fuel::NODE_FUEL, 3, &[1], 10));
        assert!(sync.tanks.is_empty());
        assert!(sync.on_node(9, fuel::NODE_FUEL, 4, &fuel::write(pack(0.5)), 20));
        assert_eq!(sync.tanks[&9].version, 4);
        assert_eq!(sync.tanks[&9].next_at, 0);
        assert_eq!(sync.tanks[&9].tank.said, pack(0.5));
        sync.step(&mut host, 30);
        assert_eq!(host.fills, vec![(0x99, unpack(pack(0.5)))]);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "fuel: vehicle 9's tank set from 100.0 % to its owner's 50.0 %"
        );
        assert_eq!(sync.tanks[&9].next_at, 30 + fuel::K_LOOK_MS);
        assert!(!sync.tanks[&9].tank.taken);
        assert_eq!(
            sync.tanks
                .get_mut(&9)
                .unwrap()
                .tank
                .step(vehicle_key(0x99), false, 0.5, 30),
            Do::None
        );
        assert!(sync.tanks[&9].tank.taken);
        host.remote.get_mut(&9).unwrap().left = true;
        sync.step(&mut host, 5000);
        assert_eq!(host.fills.len(), 1);
        host.remote.get_mut(&9).unwrap().left = false;
        host.remote.get_mut(&9).unwrap().spawned = false;
        sync.step(&mut host, 6000);
        assert_eq!(host.fills.len(), 1);
        sync.on_entity(9);
        assert!(sync.tanks.is_empty());
        sync.on_node(4, fuel::NODE_FUEL, 1, &fuel::write(1), 10);
        sync.on_node(5, fuel::NODE_FUEL, 1, &fuel::write(2), 10);
        sync.hello();
        assert!(sync.tanks.is_empty());
    }

    #[test]
    fn faults_latch_broken_and_missing_tanks_are_quiet() {
        let mut host = Mock::new();
        host.my.push(MyVehicle { net: 1, vehicle: 10 });
        host.add_vehicle(10, 0.2);
        host.fault_level = true;
        let mut sync = FuelSync::new();
        sync.step(&mut host, 100);
        assert!(sync.broken);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "fuel: GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL faulted (guarded): petrol is not shared"
        );
        assert_eq!(sync.tanks[&1].next_at, 1100);
        host.fault_level = false;
        host.fault_fill = true;
        let mut sync2 = FuelSync::new();
        assert!(sync2.on_node(1, fuel::NODE_FUEL, 1, &fuel::write(pack(0.9)), 50));
        host.logs.clear();
        sync2.step(&mut host, 100);
        assert!(sync2.broken);
        assert_eq!(
            host.logs[0],
            "fuel: SET_PETROL_LEVEL_FRACTION faulted (guarded): petrol is not shared"
        );

        let mut host3 = Mock::new();
        host3.my.push(MyVehicle { net: 2, vehicle: 20 });
        host3.valid.insert(20, true);
        host3.exists.insert(20, true);
        let mut sync3 = FuelSync::new();
        sync3.step(&mut host3, 100);
        assert!(!sync3.broken);
        assert!(host3.logs.is_empty());
        assert_eq!(sync3.tanks[&2].next_at, 1100);
        host3.valid.insert(20, false);
        sync3.step(&mut host3, 1200);
        assert_eq!(sync3.tanks[&2].next_at, 1100);
        assert!(host3.fills.is_empty());
    }

    #[test]
    fn logs_stop_after_sixty_lines_but_state_continues() {
        let mut host = Mock::new();
        host.my.push(MyVehicle { net: 1, vehicle: 10 });
        host.add_vehicle(10, 0.1);
        let mut sync = FuelSync::default();
        for i in 0..65u64 {
            let inside = if i % 2 == 0 { 90.0 } else { 10.0 };
            host.fuel.insert(10, (100.0, inside));
            sync.step(&mut host, 1000 + (i + 1) * 2000);
        }
        assert_eq!(host.items.len(), 65);
        assert_eq!(host.logs.len(), 60);
        assert_eq!(sync.lines, 65);
        assert_eq!(host.items[64].version, 65);
        assert_eq!(host.items[64].data, fuel::write(pack(0.9)));
    }
}
