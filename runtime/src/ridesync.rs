use std::collections::BTreeMap;

use crate::ride;

pub const K_CHECK_MS: u64 = 500;
pub const K_NEAR_M: f32 = 12.0;
pub const GAIT_MASK: u8 = 3;
pub const F_JUMP: u8 = 1 << 2;
pub const F_FALL: u8 = 1 << 3;
pub const F_DUCK: u8 = 1 << 4;
pub const F_VEHICLE: u8 = 1 << 5;
pub const F_SWIM: u8 = 1 << 6;
pub const F_CLIMB: u8 = 1 << 7;

pub type Entity = u64;
pub type Ped = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Networked {
    pub entity: Entity,
    pub net: u16,
    pub vehicle: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    pub n: ride::Node,
    pub copy: ride::Copy,
    pub ped: Ped,
    pub to: Entity,
    pub at: u64,
    pub check_at: u64,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn ped_valid(&mut self, ped: Ped) -> bool;
    fn state_flags(&mut self, ped: Ped) -> u8;
    fn entity_dead(&mut self, entity: Entity) -> bool;
    fn entity_exists(&mut self, entity: Entity) -> bool;
    fn entity_coords(&mut self, entity: Entity) -> [f32; 3];
    fn entity_speed(&mut self, entity: Entity) -> f32;
    fn networked_entities(&mut self) -> Vec<Networked>;
    fn offset_from_world(&mut self, car: Entity, coords: [f32; 3]) -> Result<[f32; 3], ()>;
    fn entity_rotation(&mut self, entity: Entity, order: i32) -> Result<[f32; 3], ()>;
    fn put_on(&mut self, ped: Ped, car: Entity, at: ride::Spot) -> bool;
    fn is_on(&mut self, ped: Ped, car: Entity) -> bool;
    fn detach(&mut self, ped: Ped);
    fn clear_tasks(&mut self, ped: Ped);
    fn reset_follow(&mut self, id: u16) -> Option<String>;
    fn remote_exists(&mut self, id: u16) -> bool;
    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>);
    fn log(&mut self, line: String);
}

#[derive(Debug, Default)]
pub struct RideSync {
    pub ours: ride::Ours,
    pub look_at: u64,
    pub broken: bool,
    pub held: BTreeMap<u16, Held>,
}

impl RideSync {
    pub fn new() -> Self {
        Self::default()
    }

    fn spot_on<H: Host>(host: &mut H, car: Entity, ped: Ped, s: &mut ride::Spot) -> bool {
        let coords = host.entity_coords(ped);
        let off = match host.offset_from_world(car, coords) {
            Ok(off) => off,
            Err(()) => return false,
        };
        let rp = match host.entity_rotation(ped, 2) {
            Ok(r) => r,
            Err(()) => return false,
        };
        let rc = match host.entity_rotation(car, 2) {
            Ok(r) => r,
            Err(()) => return false,
        };
        s.off = off;
        s.turn = ride::turn_to(rc[2], rp[2]);
        (off[0] + off[1] + off[2] + s.turn).is_finite()
    }

    fn fault<H: Host>(host: &mut H, broken: &mut bool, what: &str) {
        if !*broken {
            host.log(format!(
                "ride: {} faulted (guarded): players on cars are shown as before",
                what
            ));
        }
        *broken = true;
    }

    fn let_go<H: Host>(host: &mut H, id: u16, h: &mut Held) {
        if h.to == 0 {
            return;
        }
        if host.entity_exists(h.ped)
            && host.entity_exists(h.to)
            && host.is_on(h.ped, h.to)
        {
            host.detach(h.ped);
        }
        h.to = 0;
        h.ped = 0;
        h.copy = ride::Copy::default();
        if let Some(name) = host.reset_follow(id) {
            host.log(format!("ride: player {} ({}) is off it", id, name));
        }
    }

    pub fn follow<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        ped: Ped,
        in_vehicle: bool,
        now: u64,
    ) -> bool {
        let Some(net) = self.held.get(&id).map(|h| h.n.net) else {
            return false;
        };
        let mut car = 0;
        if net != 0 && !in_vehicle && !self.broken {
            for e in host.networked_entities() {
                if e.net == net && e.vehicle {
                    car = e.entity;
                }
            }
        }
        if car == 0 {
            if let Some(h) = self.held.get_mut(&id) {
                Self::let_go(host, id, h);
            }
            return false;
        }
        let Some(h) = self.held.get_mut(&id) else {
            return false;
        };
        let k = ride::Params::default();
        let dt = if h.at != 0 {
            now.wrapping_sub(h.at) as f32
        } else {
            0.0
        };
        h.at = now;
        let mut put = false;
        if h.to != car || h.ped != ped {
            Self::let_go(host, id, h);
            let mut here = ride::Spot::default();
            if !Self::spot_on(host, car, ped, &mut here) {
                Self::fault(host, &mut self.broken, "reading where a copy is");
                return false;
            }
            h.copy.start(&k, &here, &h.n.at);
            host.clear_tasks(ped);
            host.log(format!(
                "ride: player {} stands on vehicle {}, at {:.1} {:.1} {:.1} from its middle",
                id, h.n.net, h.n.at.off[0], h.n.at.off[1], h.n.at.off[2]
            ));
            h.to = car;
            h.ped = ped;
            put = true;
        } else if now >= h.check_at {
            h.check_at = now + K_CHECK_MS;
            put = !host.is_on(ped, car);
        }
        if h.copy.step(&k, &h.n.at, dt) {
            put = true;
        }
        if put && !host.put_on(ped, car, h.copy.at) {
            Self::fault(host, &mut self.broken, "attaching a copy");
            Self::let_go(host, id, h);
            return false;
        }
        true
    }

    fn step_ours<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        let k = ride::Params::default();
        if now.wrapping_sub(self.look_at) < k.look_ms as u64 || self.broken {
            return;
        }
        self.look_at = now;
        let f = host.state_flags(me);
        let can = !host.entity_dead(me)
            && (f & (F_VEHICLE | F_JUMP | F_FALL | F_SWIM | F_CLIMB)) == 0;
        let mut best = ride::Look::default();
        if can {
            let at = host.entity_coords(me);
            let mut nearest = 1e9f32;
            for e in host.networked_entities() {
                if !e.vehicle {
                    continue;
                }
                let c = host.entity_coords(e.entity);
                if (c[0] - at[0])
                    .hypot(c[1] - at[1])
                    .hypot(c[2] - at[2])
                    > K_NEAR_M
                {
                    continue;
                }
                let mut l = ride::Look {
                    net: e.net,
                    ..ride::Look::default()
                };
                if !Self::spot_on(host, e.entity, me, &mut l.at) {
                    Self::fault(host, &mut self.broken, "reading where we stand");
                    return;
                }
                let d = if l.net == self.ours.on {
                    -1.0
                } else {
                    ride::away(&k, &l.at)
                };
                if d >= nearest || !ride::within(&k, &l.at, k.room) {
                    continue;
                }
                nearest = d;
                l.speed = host.entity_speed(e.entity);
                best = l;
            }
        }
        let mut n = ride::Node::default();
        let was = self.ours.on;
        if !self
            .ours
            .step(&k, &best, can, (f & GAIT_MASK) <= 1, now, &mut n)
        {
            return;
        }
        let id = host.my_id() as u16;
        host.push_node(id, ride::NODE_RIDE, ride::write(&n));
        if n.net != was {
            if n.net != 0 {
                host.log(format!("ride: we stand on vehicle {}; sent", n.net));
            } else {
                host.log(format!("ride: we are off vehicle {}; sent", was));
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if host.my_id() >= 0 && host.ped_valid(me) {
            self.step_ours(host, me, now);
        }
        let ids: Vec<u16> = self.held.keys().copied().collect();
        for id in ids {
            let gone = !host.remote_exists(id);
            let net = match self.held.get(&id) {
                Some(h) => h.n.net,
                None => continue,
            };
            if !gone && net != 0 {
                continue;
            }
            if let Some(h) = self.held.get_mut(&id) {
                Self::let_go(host, id, h);
            }
            self.held.remove(&id);
        }
    }

    pub fn on_node(&mut self, from: u16, node: u8, d: &[u8]) -> bool {
        if node != ride::NODE_RIDE {
            return false;
        }
        if let Some(n) = ride::read(d) {
            self.held.entry(from).or_default().n = n;
        }
        true
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.ours = ride::Ours::default();
        let ids: Vec<u16> = self.held.keys().copied().collect();
        for id in ids {
            if let Some(h) = self.held.get_mut(&id) {
                Self::let_go(host, id, h);
            }
        }
        self.held.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct RemoteState {
        name: String,
        last_issued: u64,
        last_task: u64,
        standing: bool,
        ps_at: u64,
    }

    struct Mock {
        id: i32,
        valid_peds: BTreeMap<Ped, bool>,
        flags: BTreeMap<Ped, u8>,
        dead: BTreeMap<Ped, bool>,
        exists: BTreeMap<Entity, bool>,
        coords: BTreeMap<Entity, [f32; 3]>,
        speeds: BTreeMap<Entity, f32>,
        networked: Vec<Networked>,
        offsets: BTreeMap<Entity, Result<[f32; 3], ()>>,
        rotations: BTreeMap<Entity, Result<[f32; 3], ()>>,
        offset_calls: Vec<(Entity, [f32; 3])>,
        rotation_calls: Vec<(Entity, i32)>,
        coords_calls: Vec<Entity>,
        speed_calls: Vec<Entity>,
        networked_calls: usize,
        put_ok: bool,
        puts: Vec<(Ped, Entity, ride::Spot)>,
        attached: BTreeMap<(Ped, Entity), bool>,
        is_on_calls: Vec<(Ped, Entity)>,
        is_on_force: BTreeMap<(Ped, Entity), bool>,
        detaches: Vec<Ped>,
        cleared: Vec<Ped>,
        remotes: BTreeMap<u16, RemoteState>,
        reset_calls: Vec<u16>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                valid_peds: BTreeMap::new(),
                flags: BTreeMap::new(),
                dead: BTreeMap::new(),
                exists: BTreeMap::new(),
                coords: BTreeMap::new(),
                speeds: BTreeMap::new(),
                networked: Vec::new(),
                offsets: BTreeMap::new(),
                rotations: BTreeMap::new(),
                offset_calls: Vec::new(),
                rotation_calls: Vec::new(),
                coords_calls: Vec::new(),
                speed_calls: Vec::new(),
                networked_calls: 0,
                put_ok: true,
                puts: Vec::new(),
                attached: BTreeMap::new(),
                is_on_calls: Vec::new(),
                is_on_force: BTreeMap::new(),
                detaches: Vec::new(),
                cleared: Vec::new(),
                remotes: BTreeMap::new(),
                reset_calls: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn remote(&mut self, id: u16, name: &str) {
            self.remotes.insert(
                id,
                RemoteState {
                    name: name.to_string(),
                    last_issued: 11,
                    last_task: 12,
                    standing: true,
                    ps_at: 13,
                },
            );
        }

        fn vehicle(&mut self, entity: Entity, net: u16, at: [f32; 3], speed: f32) {
            self.coords.insert(entity, at);
            self.speeds.insert(entity, speed);
            self.networked.push(Networked {
                entity,
                net,
                vehicle: true,
            });
        }

        fn spot(
            &mut self,
            car: Entity,
            ped: Ped,
            off: [f32; 3],
            car_z: f32,
            ped_z: f32,
        ) {
            self.offsets.insert(car, Ok(off));
            self.rotations.insert(car, Ok([0.0, 0.0, car_z]));
            self.rotations.insert(ped, Ok([0.0, 0.0, ped_z]));
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn ped_valid(&mut self, ped: Ped) -> bool {
            self.valid_peds.get(&ped).copied().unwrap_or(false)
        }

        fn state_flags(&mut self, ped: Ped) -> u8 {
            self.flags.get(&ped).copied().unwrap_or(0)
        }

        fn entity_dead(&mut self, entity: Entity) -> bool {
            self.dead.get(&entity).copied().unwrap_or(false)
        }

        fn entity_exists(&mut self, entity: Entity) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }

        fn entity_coords(&mut self, entity: Entity) -> [f32; 3] {
            self.coords_calls.push(entity);
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }

        fn entity_speed(&mut self, entity: Entity) -> f32 {
            self.speed_calls.push(entity);
            self.speeds.get(&entity).copied().unwrap_or(0.0)
        }

        fn networked_entities(&mut self) -> Vec<Networked> {
            self.networked_calls += 1;
            self.networked.clone()
        }

        fn offset_from_world(
            &mut self,
            car: Entity,
            coords: [f32; 3],
        ) -> Result<[f32; 3], ()> {
            self.offset_calls.push((car, coords));
            self.offsets.get(&car).copied().unwrap_or(Err(()))
        }

        fn entity_rotation(&mut self, entity: Entity, order: i32) -> Result<[f32; 3], ()> {
            self.rotation_calls.push((entity, order));
            self.rotations.get(&entity).copied().unwrap_or(Err(()))
        }

        fn put_on(&mut self, ped: Ped, car: Entity, at: ride::Spot) -> bool {
            self.puts.push((ped, car, at));
            if self.put_ok {
                self.attached.insert((ped, car), true);
                true
            } else {
                false
            }
        }

        fn is_on(&mut self, ped: Ped, car: Entity) -> bool {
            self.is_on_calls.push((ped, car));
            if let Some(v) = self.is_on_force.get(&(ped, car)) {
                return *v;
            }
            self.attached.get(&(ped, car)).copied().unwrap_or(false)
        }

        fn detach(&mut self, ped: Ped) {
            self.detaches.push(ped);
            let keys: Vec<(Ped, Entity)> = self
                .attached
                .keys()
                .copied()
                .filter(|(p, _)| *p == ped)
                .collect();
            for key in keys {
                self.attached.insert(key, false);
            }
        }

        fn clear_tasks(&mut self, ped: Ped) {
            self.cleared.push(ped);
        }

        fn reset_follow(&mut self, id: u16) -> Option<String> {
            let rm = self.remotes.get_mut(&id)?;
            rm.last_issued = 0;
            rm.last_task = 0;
            rm.standing = false;
            rm.ps_at = 0;
            self.reset_calls.push(id);
            Some(rm.name.clone())
        }

        fn remote_exists(&mut self, id: u16) -> bool {
            self.remotes.contains_key(&id)
        }

        fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
            self.nodes.push((net, node, data));
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn spot_on_math_and_guard_failures() {
        let mut host = Mock::new();
        host.coords.insert(30, [1.0, 2.0, 3.0]);
        host.offsets.insert(70, Ok([0.5, -0.25, 1.25]));
        host.rotations.insert(70, Ok([0.2, 0.4, 1.0]));
        host.rotations.insert(30, Ok([0.0, 0.0, 4.0]));
        let mut s = ride::Spot::default();
        assert!(RideSync::spot_on(&mut host, 70, 30, &mut s));
        assert_eq!(host.coords_calls, vec![30]);
        assert_eq!(host.offset_calls, vec![(70, [1.0, 2.0, 3.0])]);
        assert_eq!(host.rotation_calls, vec![(30, 2), (70, 2)]);
        assert_eq!(s.off, [0.5, -0.25, 1.25]);
        assert_eq!(s.turn, ride::turn_to(1.0, 4.0));

        let sentinel = ride::Spot {
            off: [9.0, 8.0, 7.0],
            turn: 6.0,
        };
        host.offsets.insert(70, Err(()));
        let mut s2 = sentinel;
        let before = host.rotation_calls.len();
        assert!(!RideSync::spot_on(&mut host, 70, 30, &mut s2));
        assert_eq!(s2, sentinel);
        assert_eq!(host.rotation_calls.len(), before);

        host.offsets.insert(70, Ok([0.5, -0.25, 1.25]));
        host.rotations.insert(30, Err(()));
        assert!(!RideSync::spot_on(&mut host, 70, 30, &mut s2));
        assert_eq!(s2, sentinel);
        assert_eq!(host.rotation_calls.last(), Some(&(30, 2)));

        host.rotations.insert(30, Ok([0.0, 0.0, 4.0]));
        host.rotations.insert(70, Err(()));
        assert!(!RideSync::spot_on(&mut host, 70, 30, &mut s2));
        assert_eq!(s2, sentinel);
        assert_eq!(host.rotation_calls.last(), Some(&(70, 2)));

        host.rotations.insert(70, Ok([0.0, 0.0, 1.0]));
        host.offsets.insert(70, Ok([f32::NAN, 0.0, 0.0]));
        let mut s3 = ride::Spot::default();
        assert!(!RideSync::spot_on(&mut host, 70, 30, &mut s3));
        assert!(s3.off[0].is_nan());
        assert_eq!(s3.off[1], 0.0);
        assert_eq!(s3.turn, ride::turn_to(1.0, 4.0));
    }

    #[test]
    fn step_ours_rides_reports_and_leaves_with_logs() {
        let me = 50;
        let car = 70;
        let mut host = Mock::new();
        host.id = 1;
        host.valid_peds.insert(me, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 5.0);
        host.spot(car, me, [0.0, 0.0, 1.2], 1.0, 0.0);
        let mut sync = RideSync::new();

        sync.step(&mut host, me, 1000);
        assert_eq!(sync.look_at, 1000);
        assert!(host.nodes.is_empty());
        assert_eq!(sync.ours.by, 7);
        assert_eq!(sync.ours.at, 1000);
        assert_eq!(host.offset_calls.len(), 1);

        sync.step(&mut host, me, 1040);
        assert_eq!(sync.look_at, 1000);
        assert_eq!(host.offset_calls.len(), 1);

        sync.step(&mut host, me, 1100);
        assert_eq!(sync.look_at, 1100);
        assert_eq!(sync.ours.since, 1100);
        assert!(host.nodes.is_empty());
        assert_eq!(sync.ours.by, 7);

        sync.step(&mut host, me, 1200);
        sync.step(&mut host, me, 1300);
        assert_eq!(sync.look_at, 1300);
        assert!(host.nodes.is_empty());
        assert_eq!(sync.ours.on, 0);

        sync.step(&mut host, me, 1400);
        assert_eq!(sync.look_at, 1400);
        assert_eq!(sync.ours.on, 7);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(host.nodes[0].0, 1);
        assert_eq!(host.nodes[0].1, ride::NODE_RIDE);
        let expected = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.0, 0.0, 1.2],
                turn: ride::turn_to(1.0, 0.0),
            },
        };
        assert_eq!(host.nodes[0].2, ride::write(&expected));
        assert_eq!(
            host.logs,
            vec!["ride: we stand on vehicle 7; sent".to_string()]
        );

        sync.step(&mut host, me, 1500);
        sync.step(&mut host, me, 1600);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(sync.ours.said_at, 1400);

        host.flags.insert(me, F_VEHICLE);
        sync.step(&mut host, me, 1700);
        assert_eq!(sync.look_at, 1700);
        assert_eq!(sync.ours.on, 0);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.nodes[1].0, 1);
        assert_eq!(host.nodes[1].1, ride::NODE_RIDE);
        assert_eq!(host.nodes[1].2, ride::write(&ride::Node::default()));
        assert_eq!(
            host.logs[1],
            "ride: we are off vehicle 7; sent"
        );

        host.flags.insert(me, 0);
        let calls = host.offset_calls.len();
        sync.step(&mut host, me, 1800);
        assert_eq!(host.offset_calls.len(), calls + 1);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.logs.len(), 2);

        let mut host2 = Mock::new();
        host2.id = -1;
        host2.valid_peds.insert(me, true);
        host2.vehicle(car, 7, [0.0, 0.0, 0.0], 5.0);
        host2.spot(car, me, [0.0, 0.0, 1.2], 1.0, 0.0);
        let mut sync2 = RideSync::new();
        sync2.step(&mut host2, me, 2000);
        assert_eq!(sync2.look_at, 0);
        assert!(host2.offset_calls.is_empty());
        assert_eq!(host2.networked_calls, 0);
        assert!(host2.nodes.is_empty());

        host2.id = 1;
        host2.valid_peds.insert(me, false);
        sync2.step(&mut host2, me, 2000);
        assert_eq!(sync2.look_at, 0);
        assert!(host2.offset_calls.is_empty());
        assert_eq!(host2.networked_calls, 0);
        assert!(host2.nodes.is_empty());
    }

    #[test]
    fn step_ours_selection_gates_and_fault_latch() {
        let me = 50;
        let mut host = Mock::new();
        host.id = 1;
        host.valid_peds.insert(me, true);
        host.coords.insert(me, [0.0, 0.0, 0.0]);
        host.coords.insert(60, [0.0, 0.0, 0.0]);
        host.vehicle(80, 8, [0.0, 13.0, 0.0], 5.0);
        host.vehicle(70, 7, [0.0, 0.0, 0.0], 5.0);
        host.vehicle(71, 5, [0.0, 0.0, 0.0], 4.0);
        host.vehicle(72, 9, [0.0, 0.0, 0.0], 4.0);
        host.networked.insert(
            0,
            Networked {
                entity: 60,
                net: 6,
                vehicle: false,
            },
        );
        host.offsets.insert(70, Ok([1.0, 0.0, 0.0]));
        host.offsets.insert(71, Ok([0.0, 8.5, 2.0]));
        host.offsets.insert(72, Ok([5.0, 0.0, 1.0]));
        host.rotations.insert(70, Ok([0.0, 0.0, 0.0]));
        host.rotations.insert(71, Ok([0.0, 0.0, 0.0]));
        host.rotations.insert(72, Ok([0.0, 0.0, 0.0]));
        host.rotations.insert(me, Ok([0.0, 0.0, 0.0]));
        let mut sync = RideSync::new();
        sync.ours = ride::Ours {
            on: 5,
            by: 5,
            at: 100,
            ..ride::Ours::default()
        };
        sync.step(&mut host, me, 1000);
        assert_eq!(sync.ours.by, 5);
        assert_eq!(sync.ours.on, 5);
        assert_eq!(
            host.offset_calls,
            vec![
                (70, [0.0, 0.0, 0.0]),
                (71, [0.0, 0.0, 0.0]),
                (72, [0.0, 0.0, 0.0])
            ]
        );
        assert_eq!(host.speed_calls, vec![70, 71]);
        assert!(!host.coords_calls.contains(&60));
        assert_eq!(host.coords_calls.iter().filter(|&&e| e == 80).count(), 1);

        let mut host_alone = Mock::new();
        host_alone.id = 1;
        host_alone.valid_peds.insert(me, true);
        host_alone.coords.insert(me, [0.0, 0.0, 0.0]);
        host_alone.vehicle(72, 9, [0.0, 0.0, 0.0], 4.0);
        host_alone.offsets.insert(72, Ok([5.0, 0.0, 1.0]));
        host_alone.rotations.insert(72, Ok([0.0, 0.0, 0.0]));
        host_alone.rotations.insert(me, Ok([0.0, 0.0, 0.0]));
        let mut sync_alone = RideSync::new();
        sync_alone.step(&mut host_alone, me, 1000);
        assert_eq!(sync_alone.ours.by, 0);
        assert_eq!(sync_alone.ours.on, 0);
        assert_eq!(host_alone.offset_calls.len(), 1);
        assert!(host_alone.speed_calls.is_empty());
        assert!(host_alone.nodes.is_empty());

        let mut host_calm = Mock::new();
        host_calm.id = 1;
        host_calm.valid_peds.insert(me, true);
        host_calm.vehicle(70, 7, [0.0, 0.0, 0.0], 5.0);
        host_calm.spot(70, me, [0.0, 0.0, 1.2], 1.0, 0.0);
        host_calm.flags.insert(me, 2);
        let mut sync_calm = RideSync::new();
        for t in (1000..=2000u64).step_by(100) {
            sync_calm.step(&mut host_calm, me, t);
        }
        assert_eq!(sync_calm.ours.on, 0);
        assert_eq!(sync_calm.ours.by, 7);
        assert!(host_calm.nodes.is_empty());
        assert!(host_calm.logs.is_empty());
        host_calm.flags.insert(me, 1);
        for t in (2100..=2400u64).step_by(100) {
            sync_calm.step(&mut host_calm, me, t);
        }
        assert_eq!(sync_calm.ours.on, 7);
        assert_eq!(host_calm.nodes.len(), 1);
        assert_eq!(
            host_calm.logs,
            vec!["ride: we stand on vehicle 7; sent".to_string()]
        );

        for bit in [F_VEHICLE, F_JUMP, F_FALL, F_SWIM, F_CLIMB] {
            let mut h = Mock::new();
            h.id = 1;
            h.valid_peds.insert(me, true);
            h.vehicle(70, 7, [0.0, 0.0, 0.0], 5.0);
            h.spot(70, me, [0.0, 0.0, 1.2], 1.0, 0.0);
            h.flags.insert(me, bit);
            let mut s = RideSync::new();
            s.step(&mut h, me, 1000);
            assert_eq!(s.ours.by, 0);
            assert_eq!(h.networked_calls, 0);
            assert!(h.offset_calls.is_empty());
            assert!(h.nodes.is_empty());
        }

        let mut host_dead = Mock::new();
        host_dead.id = 1;
        host_dead.valid_peds.insert(me, true);
        host_dead.vehicle(70, 7, [0.0, 0.0, 0.0], 5.0);
        host_dead.spot(70, me, [0.0, 0.0, 1.2], 1.0, 0.0);
        host_dead.dead.insert(me, true);
        let mut sync_dead = RideSync::new();
        sync_dead.step(&mut host_dead, me, 1000);
        assert_eq!(sync_dead.ours.by, 0);
        assert_eq!(host_dead.networked_calls, 0);
        assert!(host_dead.offset_calls.is_empty());
        assert!(host_dead.nodes.is_empty());

        let mut host_duck = Mock::new();
        host_duck.id = 1;
        host_duck.valid_peds.insert(me, true);
        host_duck.vehicle(70, 7, [0.0, 0.0, 0.0], 5.0);
        host_duck.spot(70, me, [0.0, 0.0, 1.2], 1.0, 0.0);
        host_duck.flags.insert(me, F_DUCK);
        let mut sync_duck = RideSync::new();
        sync_duck.step(&mut host_duck, me, 1000);
        assert_eq!(host_duck.networked_calls, 1);
        assert_eq!(sync_duck.ours.by, 7);

        let mut host_bad = Mock::new();
        host_bad.id = 1;
        host_bad.valid_peds.insert(me, true);
        host_bad.vehicle(90, 9, [0.0, 0.0, 0.0], 5.0);
        host_bad.offsets.insert(90, Err(()));
        host_bad.rotations.insert(90, Ok([0.0, 0.0, 0.0]));
        host_bad.rotations.insert(me, Ok([0.0, 0.0, 0.0]));
        let mut sync_bad = RideSync::new();
        sync_bad.step(&mut host_bad, me, 1000);
        assert!(sync_bad.broken);
        assert_eq!(sync_bad.look_at, 1000);
        assert_eq!(host_bad.offset_calls.len(), 1);
        assert!(host_bad.nodes.is_empty());
        assert_eq!(
            host_bad.logs,
            vec![
                "ride: reading where we stand faulted (guarded): players on cars are shown as before"
                    .to_string()
            ]
        );
        sync_bad.step(&mut host_bad, me, 2000);
        assert_eq!(sync_bad.look_at, 1000);
        assert_eq!(host_bad.offset_calls.len(), 1);
        assert_eq!(host_bad.logs.len(), 1);
        assert_eq!(host_bad.networked_calls, 1);
    }

    #[test]
    fn follow_attaches_tracks_and_lets_go() {
        let id = 3;
        let ped = 30;
        let car = 70;
        let node = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.0, 0.0, 1.2],
                turn: 0.25,
            },
        };
        let here = ride::Spot {
            off: [0.1, 0.2, 0.3],
            turn: ride::turn_to(0.5, 0.0),
        };
        let mut host = Mock::new();
        host.remote(id, "casey");
        host.exists.insert(ped, true);
        host.exists.insert(car, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 0.0);
        host.spot(car, ped, [0.1, 0.2, 0.3], 0.5, 0.0);
        let mut sync = RideSync::new();
        assert!(sync.on_node(id, ride::NODE_RIDE, &ride::write(&node)));
        assert_eq!(sync.held[&id].n, node);

        assert!(sync.follow(&mut host, id, ped, false, 1000));
        let h = sync.held[&id];
        assert_eq!(h.to, car);
        assert_eq!(h.ped, ped);
        assert_eq!(h.at, 1000);
        assert_eq!(h.check_at, 0);
        assert_eq!(h.copy.at, here);
        assert!(h.copy.placed);
        assert_eq!(h.n, node);
        assert_eq!(host.cleared, vec![ped]);
        assert_eq!(host.puts, vec![(ped, car, here)]);
        assert_eq!(
            host.logs,
            vec!["ride: player 3 stands on vehicle 7, at 0.0 0.0 1.2 from its middle".to_string()]
        );
        assert!(host.reset_calls.is_empty());
        assert!(host.is_on_calls.is_empty());
        assert_eq!(host.remotes[&id].last_issued, 11);
        assert_eq!(host.remotes[&id].last_task, 12);
        assert!(host.remotes[&id].standing);
        assert_eq!(host.remotes[&id].ps_at, 13);

        assert!(sync.follow(&mut host, id, ped, false, 1100));
        let h = sync.held[&id];
        assert_eq!(h.at, 1100);
        assert_eq!(h.check_at, 1600);
        assert_eq!(host.is_on_calls, vec![(ped, car)]);
        assert_eq!(host.puts.len(), 2);
        let moved = host.puts[1].2;
        assert!(moved.off[0] > 0.0 && moved.off[0] < 0.1);
        assert!(moved.off[1] > 0.0 && moved.off[1] < 0.2);
        assert!(moved.off[2] > 0.3 && moved.off[2] < 1.2);
        assert!(moved.turn > -0.5 && moved.turn < 0.25);
        assert_eq!(host.logs.len(), 1);
        assert!(host.reset_calls.is_empty());

        assert!(!sync.follow(&mut host, id, ped, true, 2000));
        let h = sync.held[&id];
        assert_eq!(h.to, 0);
        assert_eq!(h.ped, 0);
        assert_eq!(h.copy, ride::Copy::default());
        assert_eq!(h.n, node);
        assert_eq!(h.at, 1100);
        assert_eq!(h.check_at, 1600);
        assert_eq!(host.detaches, vec![ped]);
        assert_eq!(host.reset_calls, vec![id]);
        assert_eq!(
            host.logs[1],
            "ride: player 3 (casey) is off it"
        );
        let rm = &host.remotes[&id];
        assert_eq!(rm.name, "casey");
        assert_eq!(rm.last_issued, 0);
        assert_eq!(rm.last_task, 0);
        assert!(!rm.standing);
        assert_eq!(rm.ps_at, 0);

        let detaches = host.detaches.len();
        let resets = host.reset_calls.len();
        let logs = host.logs.len();
        assert!(!sync.follow(&mut host, id, ped, true, 2100));
        assert_eq!(host.detaches.len(), detaches);
        assert_eq!(host.reset_calls.len(), resets);
        assert_eq!(host.logs.len(), logs);
        assert_eq!(sync.held[&id].to, 0);
    }

    #[test]
    fn follow_missing_car_broken_and_fault_paths() {
        let id = 3;
        let ped = 30;
        let car = 70;
        let node = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.0, 0.0, 1.2],
                turn: 0.25,
            },
        };

        let mut host = Mock::new();
        host.remote(id, "casey");
        host.exists.insert(ped, true);
        host.exists.insert(car, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 0.0);
        host.spot(car, ped, [0.1, 0.2, 0.3], 0.5, 0.0);
        let mut sync = RideSync::new();
        assert!(sync.on_node(id, ride::NODE_RIDE, &ride::write(&node)));
        assert!(sync.follow(&mut host, id, ped, false, 1000));
        assert_eq!(sync.held[&id].to, car);
        host.networked[0].vehicle = false;
        let offsets = host.offset_calls.len();
        assert!(!sync.follow(&mut host, id, ped, false, 2000));
        assert_eq!(host.offset_calls.len(), offsets);
        assert_eq!(sync.held[&id].to, 0);
        assert_eq!(sync.held[&id].n, node);
        assert_eq!(host.detaches, vec![ped]);
        assert_eq!(host.reset_calls, vec![id]);
        assert_eq!(
            host.logs.last().unwrap(),
            "ride: player 3 (casey) is off it"
        );

        let detaches = host.detaches.len();
        let resets = host.reset_calls.len();
        let logs = host.logs.len();
        let offsets = host.offset_calls.len();
        assert!(!sync.follow(&mut host, id, ped, true, 2100));
        assert_eq!(host.detaches.len(), detaches);
        assert_eq!(host.reset_calls.len(), resets);
        assert_eq!(host.logs.len(), logs);
        assert_eq!(host.offset_calls.len(), offsets);

        let mut host = Mock::new();
        host.remote(id, "casey");
        host.exists.insert(ped, true);
        host.exists.insert(car, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 0.0);
        host.spot(car, ped, [0.1, 0.2, 0.3], 0.5, 0.0);
        let mut sync = RideSync::new();
        assert!(sync.on_node(id, ride::NODE_RIDE, &ride::write(&node)));
        assert!(sync.follow(&mut host, id, ped, false, 1000));
        let offsets = host.offset_calls.len();
        sync.broken = true;
        assert!(!sync.follow(&mut host, id, ped, false, 2000));
        assert_eq!(host.offset_calls.len(), offsets);
        assert_eq!(sync.held[&id].to, 0);
        assert_eq!(host.detaches.last(), Some(&ped));
        assert_eq!(host.reset_calls.last(), Some(&id));

        let mut host = Mock::new();
        host.remote(4, "d");
        host.exists.insert(ped, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 0.0);
        host.offsets.insert(car, Err(()));
        host.rotations.insert(car, Ok([0.0, 0.0, 0.0]));
        host.rotations.insert(ped, Ok([0.0, 0.0, 0.0]));
        let mut sync = RideSync::new();
        assert!(sync.on_node(4, ride::NODE_RIDE, &ride::write(&node)));
        assert!(!sync.follow(&mut host, 4, ped, false, 1000));
        assert!(sync.broken);
        let h = sync.held[&4];
        assert_eq!(h.to, 0);
        assert_eq!(h.ped, 0);
        assert_eq!(h.at, 1000);
        assert_eq!(h.check_at, 0);
        assert_eq!(h.copy, ride::Copy::default());
        assert_eq!(h.n, node);
        assert!(host.cleared.is_empty());
        assert!(host.puts.is_empty());
        assert!(host.reset_calls.is_empty());
        assert_eq!(host.offset_calls.len(), 1);
        assert_eq!(
            host.logs,
            vec![
                "ride: reading where a copy is faulted (guarded): players on cars are shown as before"
                    .to_string()
            ]
        );
        assert!(!sync.follow(&mut host, 4, ped, false, 2000));
        assert_eq!(host.offset_calls.len(), 1);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.remote(5, "e");
        host.exists.insert(ped, true);
        host.exists.insert(car, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 0.0);
        host.spot(car, ped, [0.1, 0.2, 0.3], 0.5, 0.0);
        host.put_ok = false;
        let mut sync = RideSync::new();
        assert!(sync.on_node(5, ride::NODE_RIDE, &ride::write(&node)));
        assert!(!sync.follow(&mut host, 5, ped, false, 1000));
        assert!(sync.broken);
        let h = sync.held[&5];
        assert_eq!(h.to, 0);
        assert_eq!(h.ped, 0);
        assert_eq!(h.n.net, 7);
        assert_eq!(h.at, 1000);
        assert_eq!(h.check_at, 0);
        assert_eq!(h.copy, ride::Copy::default());
        assert_eq!(host.cleared, vec![ped]);
        assert_eq!(host.puts.len(), 1);
        assert_eq!(host.is_on_calls, vec![(ped, car)]);
        assert!(host.detaches.is_empty());
        assert_eq!(host.reset_calls, vec![5]);
        assert_eq!(host.logs.len(), 3);
        assert_eq!(
            host.logs[0],
            "ride: player 5 stands on vehicle 7, at 0.0 0.0 1.2 from its middle"
        );
        assert_eq!(
            host.logs[1],
            "ride: attaching a copy faulted (guarded): players on cars are shown as before"
        );
        assert_eq!(host.logs[2], "ride: player 5 (e) is off it");
    }

    #[test]
    fn follow_check_attach_settled_and_let_go_without_attach() {
        let id = 6;
        let ped = 30;
        let car = 70;
        let node = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.0, 0.0, 1.2],
                turn: 0.25,
            },
        };
        let mut host = Mock::new();
        host.remote(id, "faye");
        host.exists.insert(ped, true);
        host.exists.insert(car, true);
        host.vehicle(car, 7, [0.0, 0.0, 0.0], 0.0);
        let mut sync = RideSync::new();
        assert!(sync.on_node(id, ride::NODE_RIDE, &ride::write(&node)));
        {
            let h = sync.held.get_mut(&id).unwrap();
            h.to = car;
            h.ped = ped;
            h.copy = ride::Copy {
                at: node.at,
                placed: true,
            };
            h.at = 900;
            h.check_at = 0;
        }

        assert!(sync.follow(&mut host, id, ped, false, 1000));
        assert_eq!(sync.held[&id].check_at, 1500);
        assert_eq!(sync.held[&id].at, 1000);
        assert_eq!(host.is_on_calls, vec![(ped, car)]);
        assert_eq!(host.puts, vec![(ped, car, node.at)]);
        assert!(host.logs.is_empty());
        assert!(host.cleared.is_empty());

        assert!(sync.follow(&mut host, id, ped, false, 1200));
        assert_eq!(sync.held[&id].check_at, 1500);
        assert_eq!(sync.held[&id].at, 1200);
        assert_eq!(host.is_on_calls.len(), 1);
        assert_eq!(host.puts.len(), 1);
        assert!(host.logs.is_empty());

        assert!(sync.follow(&mut host, id, ped, false, 1500));
        assert_eq!(sync.held[&id].check_at, 2000);
        assert_eq!(host.is_on_calls.len(), 2);
        assert_eq!(host.puts.len(), 1);
        assert!(host.logs.is_empty());

        host.is_on_force.insert((ped, car), false);
        assert!(!sync.follow(&mut host, id, ped, true, 1600));
        assert!(!sync.broken);
        let h = sync.held[&id];
        assert_eq!(h.to, 0);
        assert_eq!(h.ped, 0);
        assert_eq!(h.copy, ride::Copy::default());
        assert_eq!(h.n, node);
        assert_eq!(h.at, 1500);
        assert_eq!(h.check_at, 2000);
        assert!(host.detaches.is_empty());
        assert_eq!(host.reset_calls, vec![id]);
        assert_eq!(host.logs, vec!["ride: player 6 (faye) is off it".to_string()]);
        assert_eq!(host.is_on_calls.len(), 3);
        let rm = &host.remotes[&id];
        assert_eq!(rm.last_issued, 0);
        assert_eq!(rm.last_task, 0);
        assert!(!rm.standing);
        assert_eq!(rm.ps_at, 0);
    }

    #[test]
    fn cleanup_on_node_and_hello() {
        let mut sync = RideSync::new();
        let node = ride::Node {
            net: 7,
            at: ride::Spot {
                off: [0.5, -0.25, 2.0],
                turn: 1.5,
            },
        };
        assert!(!sync.on_node(3, 31, &ride::write(&node)));
        assert!(sync.held.is_empty());
        assert!(sync.on_node(3, ride::NODE_RIDE, &[7]));
        assert!(sync.held.is_empty());
        assert!(sync.on_node(3, ride::NODE_RIDE, &[]));
        assert!(sync.held.is_empty());
        assert!(sync.on_node(3, ride::NODE_RIDE, &ride::write(&node)));
        assert_eq!(sync.held[&3].n, node);
        assert_eq!(sync.held[&3].to, 0);
        {
            let h = sync.held.get_mut(&3).unwrap();
            h.to = 70;
            h.ped = 30;
            h.at = 44;
            h.check_at = 55;
            h.copy.placed = true;
        }
        let node2 = ride::Node {
            net: 9,
            at: ride::Spot::default(),
        };
        assert!(sync.on_node(3, ride::NODE_RIDE, &ride::write(&node2)));
        let h = sync.held[&3];
        assert_eq!(h.n, node2);
        assert_eq!(h.to, 70);
        assert_eq!(h.ped, 30);
        assert_eq!(h.at, 44);
        assert_eq!(h.check_at, 55);
        assert!(h.copy.placed);
        assert!(sync.on_node(4, ride::NODE_RIDE, &[0, 0]));
        assert_eq!(sync.held[&4].n, ride::Node::default());
        assert!(sync.on_node(5, ride::NODE_RIDE, &[1, 2, 3]));
        assert!(!sync.held.contains_key(&5));

        let mut host = Mock::new();
        host.id = -1;
        host.remote(1, "a");
        host.remote(2, "b");
        host.remote(5, "ivy");
        for (ped, car) in [(40, 70), (50, 71)] {
            host.exists.insert(ped, true);
            host.exists.insert(car, true);
            host.attached.insert((ped, car), true);
        }
        let mut sync = RideSync::new();
        sync.held.insert(
            1,
            Held {
                n: ride::Node::default(),
                ..Held::default()
            },
        );
        sync.held.insert(
            2,
            Held {
                n: ride::Node {
                    net: 5,
                    at: ride::Spot::default(),
                },
                ..Held::default()
            },
        );
        sync.held.insert(3, Held::default());
        sync.held.insert(
            4,
            Held {
                n: ride::Node {
                    net: 7,
                    at: ride::Spot::default(),
                },
                to: 70,
                ped: 40,
                ..Held::default()
            },
        );
        sync.held.insert(
            5,
            Held {
                n: ride::Node::default(),
                to: 71,
                ped: 50,
                ..Held::default()
            },
        );
        sync.step(&mut host, 50, 1000);
        assert_eq!(sync.look_at, 0);
        assert!(host.nodes.is_empty());
        let keys: Vec<u16> = sync.held.keys().copied().collect();
        assert_eq!(keys, vec![2]);
        assert_eq!(host.detaches, vec![40, 50]);
        assert_eq!(host.reset_calls, vec![5]);
        assert_eq!(
            host.logs,
            vec!["ride: player 5 (ivy) is off it".to_string()]
        );
        assert_eq!(host.remotes[&1].last_issued, 11);
        assert_eq!(host.remotes[&1].last_task, 12);
        assert!(host.remotes[&1].standing);
        assert_eq!(host.remotes[&1].ps_at, 13);
        assert_eq!(host.remotes[&5].last_issued, 0);
        assert!(!host.remotes[&5].standing);

        let mut host = Mock::new();
        host.remote(1, "one");
        host.remote(2, "two");
        for (ped, car) in [(40, 70), (50, 71)] {
            host.exists.insert(ped, true);
            host.exists.insert(car, true);
            host.attached.insert((ped, car), true);
        }
        let mut sync = RideSync::new();
        sync.ours = ride::Ours {
            on: 5,
            by: 5,
            at: 100,
            since: 50,
            ..ride::Ours::default()
        };
        sync.look_at = 1234;
        sync.broken = true;
        sync.held.insert(
            1,
            Held {
                n: ride::Node {
                    net: 7,
                    at: ride::Spot::default(),
                },
                to: 70,
                ped: 40,
                at: 900,
                check_at: 800,
                copy: ride::Copy {
                    at: ride::Spot {
                        off: [1.0, 2.0, 3.0],
                        turn: 0.5,
                    },
                    placed: true,
                },
            },
        );
        sync.held.insert(
            2,
            Held {
                n: ride::Node {
                    net: 8,
                    at: ride::Spot::default(),
                },
                to: 71,
                ped: 50,
                ..Held::default()
            },
        );
        sync.held.insert(3, Held::default());
        sync.hello(&mut host);
        assert_eq!(sync.ours, ride::Ours::default());
        assert!(sync.held.is_empty());
        assert_eq!(sync.look_at, 1234);
        assert!(sync.broken);
        assert_eq!(host.detaches, vec![40, 50]);
        assert_eq!(host.reset_calls, vec![1, 2]);
        assert_eq!(
            host.logs,
            vec![
                "ride: player 1 (one) is off it".to_string(),
                "ride: player 2 (two) is off it".to_string()
            ]
        );
        for id in [1u16, 2u16] {
            let rm = &host.remotes[&id];
            assert_eq!(rm.last_issued, 0);
            assert_eq!(rm.last_task, 0);
            assert!(!rm.standing);
            assert_eq!(rm.ps_at, 0);
        }
    }
}
