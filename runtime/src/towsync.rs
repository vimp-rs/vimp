use std::collections::BTreeMap;

use crate::tow;
use crate::wire::{Item, ENTITY_VEHICLE, ITEM_NODE};

pub const KIND_PUSH: u8 = 60;
pub const K_STEP_MS: u64 = 200;
pub const K_LINES: i32 = 40;

pub type Vehicle = u64;
pub type Ped = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Says {
    pub trailer: u16,
    pub version: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MyVehicle {
    pub net: u16,
    pub vehicle: Vehicle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub left: bool,
    pub ped: Vehicle,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn my_vehicles(&mut self) -> Vec<MyVehicle>;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn srv_pushes(&mut self) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool;
    fn vehicle_ped_is_using(&mut self, ped: Ped) -> Vehicle;
    fn ped_in_seat(&mut self, vehicle: Vehicle, seat: i32) -> Ped;
    fn entity_exists(&mut self, entity: Vehicle) -> bool;
    fn trailer_of(&mut self, truck: Vehicle) -> Result<Vehicle, ()>;
    fn hook(&mut self, truck: Vehicle, trailer: Vehicle, on: bool) -> bool;
    fn share_vehicle(&mut self, vehicle: Vehicle, now: u64, connected: bool) -> u16;
    fn no_hit(&mut self, a: Vehicle, b: Vehicle);
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn push_item(&mut self, item: Item);
    fn log(&mut self, line: String);
}

#[derive(Debug, Default)]
pub struct TowSync {
    pub says: BTreeMap<u16, Says>,
    pub driver: tow::Driver,
    pub next_at: u64,
    pub broken: bool,
    pub lines: i32,
}

impl TowSync {
    pub fn new() -> Self {
        Self::default()
    }

    fn fault<H: Host>(&mut self, host: &mut H, what: &str) {
        if !self.broken {
            host.log(format!(
                "tow: {} faulted (guarded): trailers are not shared",
                what
            ));
        }
        self.broken = true;
    }

    fn ask<H: Host>(host: &mut H, net: u16) {
        if host.srv_pushes() {
            host.send_blob(KIND_PUSH, &tow::write(net));
        }
    }

    fn my_by_vehicle<H: Host>(host: &mut H, vehicle: Vehicle) -> Option<MyVehicle> {
        host.my_vehicles()
            .into_iter()
            .find(|mv| mv.vehicle == vehicle)
    }

    fn ours_by_net<H: Host>(host: &mut H, net: u16) -> bool {
        host.my_vehicles().into_iter().any(|mv| mv.net == net)
    }

    fn vehicle_for<H: Host>(host: &mut H, net: u16) -> Vehicle {
        if net == 0 {
            return 0;
        }
        if let Some((_, rm)) = host.remotes().into_iter().find(|(n, _)| *n == net) {
            if rm.kind == ENTITY_VEHICLE && rm.spawned {
                return rm.ped;
            }
        }
        host.my_vehicles()
            .into_iter()
            .find(|mv| mv.net == net)
            .map(|mv| mv.vehicle)
            .unwrap_or(0)
    }

    fn ours<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        let mut truck = 0;
        if host.ped_in_any_vehicle(me) {
            truck = host.vehicle_ped_is_using(me);
        }
        let mt_net = if truck != 0 && host.ped_in_seat(truck, -1) == me {
            Self::my_by_vehicle(host, truck).map(|mv| mv.net)
        } else {
            None
        };
        let Some(truck_net) = mt_net else {
            self.driver.left();
            return;
        };
        let mut i = tow::In {
            truck: truck_net,
            ..tow::In::default()
        };
        let trailer = match host.trailer_of(truck) {
            Ok(trailer) => trailer,
            Err(()) => return self.fault(host, "GET_VEHICLE_TRAILER_VEHICLE"),
        };
        i.tows = trailer != 0 && host.entity_exists(trailer);
        if i.tows {
            if let Some(t) = Self::my_by_vehicle(host, trailer) {
                i.trailer_ours = true;
                i.trailer = t.net;
            } else {
                let mut remotes = host.remotes();
                remotes.sort_by_key(|(net, _)| *net);
                for (net, rm) in remotes {
                    if rm.kind == ENTITY_VEHICLE && rm.spawned && net < 0xFF00 && rm.ped == trailer {
                        i.trailer = net;
                    }
                }
            }
        }
        if let Some(s) = self.says.get(&i.truck) {
            i.said = s.trailer;
        }
        if i.said != 0 {
            i.said_ours = Self::ours_by_net(host, i.said);
            i.said_here = i.said_ours || Self::vehicle_for(host, i.said) != 0;
        }
        let mut changes = false;
        let mut say = 0u16;
        let what = self.driver.step(&i, now, &mut changes, &mut say);
        match what {
            tow::Do::Share => {
                let local = host.share_vehicle(trailer, now, true);
                host.log(format!(
                    "tow: the trailer on our truck {} is our vehicle {}",
                    i.truck, local
                ));
            }
            tow::Do::Ask => {
                let net = if i.tows { i.trailer } else { i.said };
                Self::ask(host, net);
                self.lines += 1;
                if self.lines <= K_LINES {
                    host.log(format!(
                        "tow: trailer {} goes with our truck {}: asked for",
                        net, i.truck
                    ));
                }
            }
            tow::Do::Hook => {
                let target = Self::vehicle_for(host, i.said);
                if !host.hook(truck, target, true) {
                    return self.fault(host, "ATTACH_VEHICLE_TO_TRAILER");
                }
                self.lines += 1;
                if self.lines <= K_LINES {
                    host.log(format!(
                        "tow: trailer {} hooked on our truck {}, as it was",
                        i.said, i.truck
                    ));
                }
            }
            tow::Do::None => {}
        }
        if changes {
            let s = self.says.entry(i.truck).or_default();
            s.trailer = say;
            s.version = s.version.wrapping_add(1);
            let version = s.version;
            host.push_item(Item {
                kind: ITEM_NODE,
                net: i.truck,
                node: tow::NODE_TOW,
                version,
                data: tow::write(say),
                ..Item::default()
            });
            self.lines += 1;
            if self.lines <= K_LINES {
                if say != 0 {
                    host.log(format!(
                        "tow: our truck {} tows trailer {}; sent",
                        i.truck, say
                    ));
                } else {
                    host.log(format!(
                        "tow: our truck {} tows nothing now ({}); sent",
                        i.truck, say
                    ));
                }
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.broken || host.my_id() < 0 {
            return;
        }
        let look = now >= self.next_at;
        if look {
            self.next_at = now + K_STEP_MS;
            self.ours(host, me, now);
            if self.broken {
                return;
            }
        }
        let keys: Vec<u16> = self.says.keys().copied().collect();
        for truck_net in keys {
            let Some(s) = self.says.get(&truck_net) else {
                continue;
            };
            let trailer_net = s.trailer;
            let mine = Self::ours_by_net(host, truck_net);
            let remote = host
                .remotes()
                .into_iter()
                .find(|(net, _)| *net == truck_net)
                .map(|(_, r)| r);
            if !mine && remote.as_ref().map_or(true, |r| r.left) {
                self.says.remove(&truck_net);
                continue;
            }
            if trailer_net == 0 {
                continue;
            }
            let truck = Self::vehicle_for(host, truck_net);
            let trailer = Self::vehicle_for(host, trailer_net);
            if truck == 0
                || trailer == 0
                || !host.entity_exists(truck)
                || !host.entity_exists(trailer)
            {
                continue;
            }
            if mine && Self::ours_by_net(host, trailer_net) {
                continue;
            }
            host.no_hit(truck, trailer);
            if !look || mine {
                continue;
            }
            let on = match host.trailer_of(truck) {
                Ok(on) => on,
                Err(()) => {
                    self.fault(host, "GET_VEHICLE_TRAILER_VEHICLE");
                    return;
                }
            };
            if on != 0 && !host.hook(truck, on, false) {
                self.fault(host, "DETACH_VEHICLE_FROM_TRAILER");
                return;
            }
        }
    }

    pub fn on_node<H: Host>(
        &mut self,
        host: &mut H,
        truck: u16,
        node: u8,
        version: u16,
        d: &[u8],
    ) -> bool {
        if node != tow::NODE_TOW {
            return false;
        }
        let Some(trailer) = tow::read(d) else {
            return true;
        };
        if trailer == truck {
            return true;
        }
        let s = self.says.entry(truck).or_default();
        if s.trailer != trailer {
            self.lines += 1;
            if self.lines <= K_LINES {
                if trailer != 0 {
                    host.log(format!("tow: truck {} tows trailer {}", truck, trailer));
                } else {
                    host.log(format!(
                        "tow: truck {} tows nothing now ({})",
                        truck, trailer
                    ));
                }
            }
        }
        *s = Says { trailer, version };
        true
    }

    pub fn hello(&mut self) {
        self.says.clear();
        self.driver = tow::Driver::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{ENTITY_PLAYER, ITEM_NODE};

    struct Mock {
        id: i32,
        my: Vec<MyVehicle>,
        remotes: BTreeMap<u16, Remote>,
        pushes: bool,
        in_any_vehicle: BTreeMap<Ped, bool>,
        using: BTreeMap<Ped, Vehicle>,
        seats: BTreeMap<(Vehicle, i32), Ped>,
        exists: BTreeMap<Vehicle, bool>,
        trailers: BTreeMap<Vehicle, Result<Vehicle, ()>>,
        trailer_calls: Vec<Vehicle>,
        hook_ok: bool,
        hooks: Vec<(Vehicle, Vehicle, bool)>,
        shares: Vec<(Vehicle, u64, bool)>,
        next_local: u16,
        no_hits: Vec<(Vehicle, Vehicle)>,
        blobs: Vec<(u8, Vec<u8>)>,
        items: Vec<Item>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                my: Vec::new(),
                remotes: BTreeMap::new(),
                pushes: false,
                in_any_vehicle: BTreeMap::new(),
                using: BTreeMap::new(),
                seats: BTreeMap::new(),
                exists: BTreeMap::new(),
                trailers: BTreeMap::new(),
                trailer_calls: Vec::new(),
                hook_ok: true,
                hooks: Vec::new(),
                shares: Vec::new(),
                next_local: 300,
                no_hits: Vec::new(),
                blobs: Vec::new(),
                items: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn drive(&mut self, me: Ped, truck: Vehicle, net: u16) {
            self.my.push(MyVehicle {
                net,
                vehicle: truck,
            });
            self.in_any_vehicle.insert(me, true);
            self.using.insert(me, truck);
            self.seats.insert((truck, -1), me);
            self.exists.insert(truck, true);
        }

        fn remote(&mut self, net: u16, kind: u8, spawned: bool, left: bool, ped: Vehicle) {
            self.remotes.insert(
                net,
                Remote {
                    kind,
                    spawned,
                    left,
                    ped,
                },
            );
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            self.my.clone()
        }

        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(&n, &r)| (n, r)).collect()
        }

        fn srv_pushes(&mut self) -> bool {
            self.pushes
        }

        fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool {
            self.in_any_vehicle.get(&ped).copied().unwrap_or(false)
        }

        fn vehicle_ped_is_using(&mut self, ped: Ped) -> Vehicle {
            self.using.get(&ped).copied().unwrap_or(0)
        }

        fn ped_in_seat(&mut self, vehicle: Vehicle, seat: i32) -> Ped {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }

        fn entity_exists(&mut self, entity: Vehicle) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }

        fn trailer_of(&mut self, truck: Vehicle) -> Result<Vehicle, ()> {
            self.trailer_calls.push(truck);
            self.trailers.get(&truck).copied().unwrap_or(Ok(0))
        }

        fn hook(&mut self, truck: Vehicle, trailer: Vehicle, on: bool) -> bool {
            self.hooks.push((truck, trailer, on));
            self.hook_ok
        }

        fn share_vehicle(&mut self, vehicle: Vehicle, now: u64, connected: bool) -> u16 {
            self.shares.push((vehicle, now, connected));
            self.my.push(MyVehicle {
                net: 0,
                vehicle,
            });
            let local = self.next_local;
            self.next_local = self.next_local.wrapping_add(1);
            local
        }

        fn no_hit(&mut self, a: Vehicle, b: Vehicle) {
            self.no_hits.push((a, b));
        }

        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }

        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn own_truck_share_say_unsay_and_node() {
        let mut host = Mock::new();
        let me = 50;
        host.drive(me, 100, 10);
        host.trailers.insert(100, Ok(101));
        host.exists.insert(101, true);
        let mut sync = TowSync::new();
        sync.step(&mut host, me, 1000);
        assert_eq!(sync.next_at, 1200);
        assert_eq!(host.trailer_calls, vec![100]);
        assert_eq!(host.shares, vec![(101, 1000, true)]);
        assert_eq!(
            host.my,
            vec![
                MyVehicle {
                    net: 10,
                    vehicle: 100
                },
                MyVehicle {
                    net: 0,
                    vehicle: 101
                }
            ]
        );
        assert_eq!(
            host.logs,
            vec!["tow: the trailer on our truck 10 is our vehicle 300".to_string()]
        );
        assert_eq!(sync.lines, 0);
        assert!(host.items.is_empty());
        assert!(host.blobs.is_empty());
        assert_eq!(sync.driver.truck, 10);
        assert_eq!(sync.driver.since, 1000);
        assert_eq!(sync.driver.asked_at, 1000);
        assert!(sync.driver.towed);
        assert!(sync.says.is_empty());

        sync.step(&mut host, me, 1100);
        assert_eq!(sync.next_at, 1200);
        assert_eq!(host.trailer_calls, vec![100]);

        host.my[1].net = 20;
        sync.step(&mut host, me, 1200);
        assert_eq!(sync.next_at, 1400);
        assert_eq!(host.items.len(), 1);
        assert_eq!(host.items[0].kind, ITEM_NODE);
        assert_eq!(host.items[0].net, 10);
        assert_eq!(host.items[0].node, tow::NODE_TOW);
        assert_eq!(host.items[0].version, 1);
        assert_eq!(host.items[0].data, vec![20, 0]);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(host.logs[1], "tow: our truck 10 tows trailer 20; sent");
        assert_eq!(sync.lines, 1);
        assert_eq!(sync.says[&10], Says { trailer: 20, version: 1 });
        assert!(host.no_hits.is_empty());

        sync.step(&mut host, me, 1300);
        assert_eq!(sync.next_at, 1400);
        assert_eq!(host.items.len(), 1);
        sync.step(&mut host, me, 1400);
        assert_eq!(host.items.len(), 1);
        assert_eq!(host.logs.len(), 2);

        host.trailers.insert(100, Ok(0));
        sync.step(&mut host, me, 1600);
        assert_eq!(sync.driver.off_at, 1600);
        assert_eq!(host.items.len(), 1);
        sync.step(&mut host, me, 1800);
        assert_eq!(host.items.len(), 1);
        sync.step(&mut host, me, 2000);
        assert_eq!(host.items.len(), 1);
        sync.step(&mut host, me, 2200);
        assert_eq!(host.items.len(), 2);
        assert_eq!(host.items[1].version, 2);
        assert_eq!(host.items[1].data, vec![0, 0]);
        assert_eq!(
            host.logs[2],
            "tow: our truck 10 tows nothing now (0); sent"
        );
        assert_eq!(sync.lines, 2);
        assert_eq!(sync.says[&10], Says { trailer: 0, version: 2 });

        sync.step(&mut host, me, 2400);
        assert_eq!(host.items.len(), 2);
        assert_eq!(host.logs.len(), 3);
        assert!(host.no_hits.is_empty());
    }

    #[test]
    fn own_truck_remote_trailer_ask_throttle_and_push_gate() {
        let mut host = Mock::new();
        let me = 50;
        host.drive(me, 100, 10);
        host.trailers.insert(100, Ok(201));
        host.exists.insert(201, true);
        host.remote(7, ENTITY_VEHICLE, true, false, 201);
        host.pushes = true;
        let mut sync = TowSync::new();
        sync.step(&mut host, me, 1000);
        assert_eq!(sync.next_at, 1200);
        assert_eq!(host.blobs, vec![(KIND_PUSH, vec![7, 0])]);
        assert_eq!(
            host.logs,
            vec!["tow: trailer 7 goes with our truck 10: asked for".to_string()]
        );
        assert_eq!(sync.lines, 1);
        assert_eq!(sync.driver.asked_at, 1000);
        assert!(host.shares.is_empty());
        assert!(host.items.is_empty());

        sync.step(&mut host, me, 1200);
        assert_eq!(host.blobs.len(), 1);
        assert_eq!(sync.lines, 1);
        assert_eq!(sync.driver.asked_at, 1000);

        sync.step(&mut host, me, 2000);
        assert_eq!(host.blobs.len(), 2);
        assert_eq!(host.blobs[1], (KIND_PUSH, vec![7, 0]));
        assert_eq!(host.logs.len(), 2);
        assert_eq!(sync.lines, 2);
        assert_eq!(sync.driver.asked_at, 2000);

        sync.step(&mut host, me, 2100);
        assert_eq!(host.blobs.len(), 2);
        assert_eq!(sync.driver.asked_at, 2000);

        host.pushes = false;
        sync.step(&mut host, me, 3000);
        assert_eq!(host.blobs.len(), 2);
        assert_eq!(host.logs.len(), 3);
        assert_eq!(sync.lines, 3);
        assert_eq!(sync.driver.asked_at, 3000);

        let mut hc = Mock::new();
        hc.drive(me, 100, 10);
        hc.trailers.insert(100, Ok(201));
        hc.exists.insert(201, true);
        hc.remote(7, ENTITY_VEHICLE, true, false, 201);
        let mut sc = TowSync::new();
        for i in 1..=45u64 {
            sc.step(&mut hc, me, 1000 + i * 1000);
        }
        assert_eq!(sc.lines, 45);
        assert_eq!(hc.logs.len(), 40);
        assert!(hc.blobs.is_empty());
        assert_eq!(sc.driver.asked_at, 46_000);
    }

    #[test]
    fn own_truck_said_trailer_asks_hooks_and_gives_up() {
        let mut host = Mock::new();
        let me = 50;
        host.drive(me, 100, 10);
        host.trailers.insert(100, Ok(0));
        host.remote(7, ENTITY_VEHICLE, true, false, 200);
        host.exists.insert(200, true);
        host.pushes = true;
        let mut sync = TowSync::new();
        assert!(sync.on_node(&mut host, 10, tow::NODE_TOW, 3, &tow::write(7)));
        assert_eq!(sync.lines, 1);
        assert_eq!(host.logs, vec!["tow: truck 10 tows trailer 7".to_string()]);

        sync.step(&mut host, me, 1000);
        assert_eq!(host.blobs, vec![(KIND_PUSH, vec![7, 0])]);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "tow: trailer 7 goes with our truck 10: asked for"
        );
        assert_eq!(sync.lines, 2);
        assert_eq!(host.no_hits, vec![(100, 200)]);
        assert!(host.hooks.is_empty());

        sync.step(&mut host, me, 1200);
        assert_eq!(host.blobs.len(), 1);
        assert_eq!(sync.lines, 2);
        assert_eq!(host.no_hits.len(), 2);

        sync.step(&mut host, me, 2000);
        assert_eq!(host.blobs.len(), 2);
        assert_eq!(sync.lines, 3);
        assert_eq!(sync.driver.asked_at, 2000);

        host.my.push(MyVehicle {
            net: 7,
            vehicle: 200,
        });
        sync.step(&mut host, me, 2500);
        assert_eq!(host.hooks, vec![(100, 200, true)]);
        assert_eq!(host.logs.len(), 4);
        assert_eq!(
            host.logs[3],
            "tow: trailer 7 hooked on our truck 10, as it was"
        );
        assert_eq!(sync.lines, 4);
        let hits_before = host.no_hits.len();

        sync.step(&mut host, me, 2700);
        assert_eq!(host.hooks.len(), 1);
        assert_eq!(sync.lines, 4);

        sync.step(&mut host, me, 3200);
        assert_eq!(host.hooks.len(), 2);
        assert_eq!(sync.lines, 5);
        assert_eq!(sync.driver.hooked_at, 3200);
        assert_eq!(host.no_hits.len(), hits_before);

        let mut host = Mock::new();
        host.drive(me, 100, 10);
        host.trailers.insert(100, Ok(0));
        let mut sync = TowSync::new();
        sync.says.insert(
            10,
            Says {
                trailer: 7,
                version: 3,
            },
        );
        sync.step(&mut host, me, 1000);
        assert!(!sync.driver.gave_up);
        assert_eq!(sync.driver.off_at, 0);
        assert!(host.logs.is_empty());
        for t in (1200..=13_000u64).step_by(200) {
            sync.step(&mut host, me, t);
        }
        assert!(sync.driver.gave_up);
        assert_eq!(sync.driver.off_at, 13_000);
        assert!(host.logs.is_empty());
        assert!(host.items.is_empty());
        sync.step(&mut host, me, 13_200);
        sync.step(&mut host, me, 13_400);
        assert!(host.items.is_empty());
        sync.step(&mut host, me, 13_600);
        assert_eq!(host.items.len(), 1);
        assert_eq!(host.items[0].kind, ITEM_NODE);
        assert_eq!(host.items[0].net, 10);
        assert_eq!(host.items[0].node, tow::NODE_TOW);
        assert_eq!(host.items[0].version, 4);
        assert_eq!(host.items[0].data, vec![0, 0]);
        assert_eq!(
            host.logs,
            vec!["tow: our truck 10 tows nothing now (0); sent".to_string()]
        );
        assert_eq!(sync.lines, 1);
        assert_eq!(sync.says[&10], Says { trailer: 0, version: 4 });
        assert!(host.blobs.is_empty());
        assert!(host.hooks.is_empty());
        sync.step(&mut host, me, 13_800);
        assert_eq!(host.items.len(), 1);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn step_nohit_detach_erase_and_own_pair_skip() {
        let mut host = Mock::new();
        host.remote(20, ENTITY_VEHICLE, true, false, 200);
        host.remote(30, ENTITY_VEHICLE, true, false, 300);
        host.exists.insert(200, true);
        host.exists.insert(300, true);
        host.trailers.insert(200, Ok(400));
        host.remote(40, ENTITY_VEHICLE, true, true, 400);
        host.remote(60, ENTITY_VEHICLE, true, false, 600);
        host.exists.insert(600, true);
        host.my.push(MyVehicle {
            net: 70,
            vehicle: 700,
        });
        host.my.push(MyVehicle {
            net: 80,
            vehicle: 800,
        });
        host.exists.insert(700, true);
        host.exists.insert(800, true);
        host.remote(90, ENTITY_VEHICLE, true, false, 900);
        host.exists.insert(900, true);

        let mut sync = TowSync::new();
        sync.says.insert(
            20,
            Says {
                trailer: 30,
                version: 1,
            },
        );
        sync.says.insert(
            40,
            Says {
                trailer: 50,
                version: 1,
            },
        );
        sync.says.insert(
            60,
            Says {
                trailer: 0,
                version: 1,
            },
        );
        sync.says.insert(
            70,
            Says {
                trailer: 80,
                version: 1,
            },
        );
        sync.says.insert(
            90,
            Says {
                trailer: 91,
                version: 1,
            },
        );
        sync.says.insert(
            110,
            Says {
                trailer: 120,
                version: 1,
            },
        );

        sync.step(&mut host, 1, 1000);
        assert_eq!(sync.next_at, 1200);
        assert_eq!(host.no_hits, vec![(200, 300)]);
        assert_eq!(host.trailer_calls, vec![200]);
        assert_eq!(host.hooks, vec![(200, 400, false)]);
        assert!(!sync.broken);
        assert!(host.logs.is_empty());
        let keys: Vec<u16> = sync.says.keys().copied().collect();
        assert_eq!(keys, vec![20, 60, 70, 90]);

        sync.step(&mut host, 1, 1100);
        assert_eq!(sync.next_at, 1200);
        assert_eq!(host.no_hits, vec![(200, 300), (200, 300)]);
        assert_eq!(host.trailer_calls, vec![200]);
        assert_eq!(host.hooks.len(), 1);

        host.hook_ok = false;
        sync.step(&mut host, 1, 1200);
        assert_eq!(sync.next_at, 1400);
        assert!(sync.broken);
        assert_eq!(host.no_hits.len(), 3);
        assert_eq!(host.trailer_calls, vec![200, 200]);
        assert_eq!(host.hooks.len(), 2);
        assert_eq!(host.hooks[1], (200, 400, false));
        assert_eq!(
            host.logs,
            vec!["tow: DETACH_VEHICLE_FROM_TRAILER faulted (guarded): trailers are not shared"]
        );
        sync.step(&mut host, 1, 2000);
        assert_eq!(sync.next_at, 1400);
        assert_eq!(host.no_hits.len(), 3);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn faults_and_trailer_lookup_rules() {
        let mut host = Mock::new();
        let me = 50;
        host.drive(me, 100, 10);
        host.trailers.insert(100, Ok(201));
        host.exists.insert(201, true);
        host.pushes = true;
        host.remote(0xFF01, ENTITY_VEHICLE, true, false, 201);
        host.remote(5, ENTITY_PLAYER, true, false, 201);
        host.remote(6, ENTITY_VEHICLE, false, false, 201);
        host.remote(7, ENTITY_VEHICLE, true, false, 999);
        host.remote(8, ENTITY_VEHICLE, true, true, 201);
        host.remote(9, ENTITY_VEHICLE, true, false, 201);
        let mut sync = TowSync::new();
        sync.step(&mut host, me, 1000);
        assert_eq!(host.blobs, vec![(KIND_PUSH, vec![9, 0])]);
        assert_eq!(
            host.logs,
            vec!["tow: trailer 9 goes with our truck 10: asked for".to_string()]
        );
        assert_eq!(sync.lines, 1);
        assert_eq!(sync.driver.asked_at, 1000);
        assert!(host.shares.is_empty());
        assert!(sync.says.is_empty());

        let mut host2 = Mock::new();
        host2.drive(me, 100, 10);
        host2.trailers.insert(100, Ok(201));
        host2.exists.insert(201, true);
        host2.remote(9, ENTITY_VEHICLE, true, false, 201);
        host2.my.push(MyVehicle {
            net: 0,
            vehicle: 201,
        });
        let mut sync2 = TowSync::new();
        sync2.step(&mut host2, me, 1000);
        assert_eq!(host2.trailer_calls, vec![100]);
        assert!(host2.blobs.is_empty());
        assert!(host2.logs.is_empty());
        assert!(host2.shares.is_empty());
        assert!(host2.items.is_empty());
        assert_eq!(sync2.lines, 0);

        let mut host3 = Mock::new();
        host3.drive(me, 100, 10);
        host3.trailers.insert(100, Err(()));
        let mut sync3 = TowSync::new();
        sync3.step(&mut host3, me, 1000);
        assert!(sync3.broken);
        assert_eq!(sync3.next_at, 1200);
        assert_eq!(
            host3.logs,
            vec!["tow: GET_VEHICLE_TRAILER_VEHICLE faulted (guarded): trailers are not shared"]
        );
        assert!(host3.blobs.is_empty());
        let calls = host3.trailer_calls.len();
        sync3.step(&mut host3, me, 2000);
        assert_eq!(sync3.next_at, 1200);
        assert_eq!(host3.trailer_calls.len(), calls);
        assert_eq!(host3.logs.len(), 1);

        let mut host4 = Mock::new();
        host4.drive(me, 100, 10);
        host4.trailers.insert(100, Ok(0));
        host4.my.push(MyVehicle {
            net: 7,
            vehicle: 200,
        });
        host4.hook_ok = false;
        let mut sync4 = TowSync::new();
        sync4.says.insert(
            10,
            Says {
                trailer: 7,
                version: 2,
            },
        );
        sync4.step(&mut host4, me, 1000);
        assert!(sync4.broken);
        assert_eq!(host4.hooks, vec![(100, 200, true)]);
        assert_eq!(
            host4.logs,
            vec!["tow: ATTACH_VEHICLE_TO_TRAILER faulted (guarded): trailers are not shared"]
        );
        assert!(host4.items.is_empty());
        assert_eq!(sync4.lines, 0);
        assert_eq!(
            sync4.says[&10],
            Says {
                trailer: 7,
                version: 2
            }
        );

        let mut host5 = Mock::new();
        host5.remote(20, ENTITY_VEHICLE, true, false, 200);
        host5.remote(30, ENTITY_VEHICLE, true, false, 300);
        host5.exists.insert(200, true);
        host5.exists.insert(300, true);
        host5.trailers.insert(200, Err(()));
        let mut sync5 = TowSync::new();
        sync5.says.insert(
            20,
            Says {
                trailer: 30,
                version: 1,
            },
        );
        sync5.step(&mut host5, 1, 1000);
        assert!(sync5.broken);
        assert_eq!(host5.no_hits, vec![(200, 300)]);
        assert_eq!(host5.trailer_calls, vec![200]);
        assert!(host5.hooks.is_empty());
        assert_eq!(host5.logs.len(), 1);
        assert_eq!(sync5.next_at, 1200);

        let mut host6 = Mock::new();
        host6.id = -1;
        host6.drive(1, 100, 10);
        let mut sync6 = TowSync::new();
        sync6.step(&mut host6, 1, 1000);
        assert_eq!(sync6.next_at, 0);
        assert!(host6.trailer_calls.is_empty());
        assert!(host6.logs.is_empty());
    }

    #[test]
    fn on_node_hello_and_line_caps() {
        let mut host = Mock::new();
        let mut sync = TowSync::new();
        assert!(!sync.on_node(&mut host, 10, 31, 1, &tow::write(7)));
        assert!(sync.says.is_empty());
        assert_eq!(sync.lines, 0);
        assert!(sync.on_node(&mut host, 10, tow::NODE_TOW, 1, &[7]));
        assert!(sync.says.is_empty());
        assert_eq!(sync.lines, 0);
        assert!(sync.on_node(&mut host, 10, tow::NODE_TOW, 1, &tow::write(10)));
        assert!(sync.says.is_empty());
        assert_eq!(sync.lines, 0);
        assert!(host.logs.is_empty());

        assert!(sync.on_node(&mut host, 10, tow::NODE_TOW, 3, &tow::write(7)));
        assert_eq!(sync.says[&10], Says { trailer: 7, version: 3 });
        assert_eq!(sync.lines, 1);
        assert_eq!(host.logs, vec!["tow: truck 10 tows trailer 7".to_string()]);
        assert!(sync.on_node(&mut host, 10, tow::NODE_TOW, 4, &tow::write(7)));
        assert_eq!(sync.says[&10], Says { trailer: 7, version: 4 });
        assert_eq!(sync.lines, 1);
        assert_eq!(host.logs.len(), 1);
        assert!(sync.on_node(&mut host, 10, tow::NODE_TOW, 5, &tow::write(0)));
        assert_eq!(sync.says[&10], Says { trailer: 0, version: 5 });
        assert_eq!(sync.lines, 2);
        assert_eq!(host.logs[1], "tow: truck 10 tows nothing now (0)");
        assert!(sync.on_node(&mut host, 20, tow::NODE_TOW, 1, &tow::write(0)));
        assert_eq!(sync.says[&20], Says { trailer: 0, version: 1 });
        assert_eq!(sync.lines, 2);
        assert!(sync.on_node(&mut host, 30, tow::NODE_TOW, 1, &[40, 0, 99]));
        assert_eq!(sync.says[&30], Says { trailer: 40, version: 1 });
        assert_eq!(sync.lines, 3);

        let mut host2 = Mock::new();
        let mut sync2 = TowSync::new();
        for i in 1..=45u16 {
            let trailer = if i % 2 == 1 { 100 + i } else { 0 };
            assert!(sync2.on_node(&mut host2, 1, tow::NODE_TOW, i, &tow::write(trailer)));
        }
        assert_eq!(sync2.lines, 45);
        assert_eq!(host2.logs.len(), 40);
        assert_eq!(sync2.says[&1], Says { trailer: 145, version: 45 });
        assert_eq!(host2.logs[0], "tow: truck 1 tows trailer 101");
        assert_eq!(host2.logs[1], "tow: truck 1 tows nothing now (0)");
        assert_eq!(host2.logs[39], "tow: truck 1 tows nothing now (0)");

        sync2.next_at = 1234;
        sync2.broken = true;
        sync2.driver.truck = 9;
        sync2.driver.since = 5;
        let lines_before = sync2.lines;
        sync2.hello();
        assert!(sync2.says.is_empty());
        assert_eq!(sync2.driver, tow::Driver::default());
        assert_eq!(sync2.next_at, 1234);
        assert!(sync2.broken);
        assert_eq!(sync2.lines, lines_before);
    }
}
