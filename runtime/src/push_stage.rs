use std::collections::BTreeMap;

use crate::pushask;
use crate::vehicle_owner;
use crate::wire::{ENTITY_PLAYER, ENTITY_VEHICLE};

pub const KIND_PUSH: u8 = 60;
pub const K_NET_CAP: u16 = 0xFF00;
pub const K_PUSH_STEP_MS: u64 = 100;
pub const K_RAM_RANGE_M: f32 = 60.0;
pub const K_CLEAR_MARGIN_M: f32 = 3.0;
pub const K_SPOT_RADIUS_M: f32 = 3.0;
pub const K_ASK_LOG_CAP: u32 = 30;
pub const K_FORGET_MS: u64 = 10000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PushRemote {
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
    pub veh_net: u16,
    pub first_seen: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MyVehicle {
    pub net: u16,
    pub veh: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntityLabel {
    pub vehicle: bool,
    pub name: String,
    pub state: String,
    pub state_since: u64,
}

#[derive(Debug, Default)]
pub struct PushStage {
    pub params: pushask::Params,
    pub step_asker: pushask::Asker,
    pub control_asker: pushask::Asker,
    pub last: u64,
}

pub trait Host {
    fn srv_pushes(&mut self) -> bool;
    fn srv_rams(&mut self) -> bool;
    fn srv_vehicles(&mut self) -> bool;
    fn my_id(&mut self) -> i32;
    fn player_ped_id(&mut self) -> u64;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn vehicle_ped_is_using(&mut self, ped: u64) -> u64;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn does_entity_exist(&mut self, entity: u64) -> bool;
    fn guarded_speed_vec(&mut self, vehicle: u64) -> Option<[f32; 3]>;
    fn remote(&mut self, net: u16) -> Option<PushRemote>;
    fn remotes(&mut self) -> Vec<(u16, PushRemote)>;
    fn my_vehicles(&mut self) -> Vec<MyVehicle>;
    fn veh_info(&mut self, net: u16) -> Option<vehicle_owner::VehInfo>;
    fn is_entity_touching(&mut self, a: u64, b: u64) -> bool;
    fn clear_area(&mut self, at: [f32; 3], radius: f32) -> bool;
    fn now_ms(&mut self) -> u64;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: String);
}

pub fn vehicle_for<H: Host>(host: &mut H, net: u16) -> u64 {
    if net == 0 {
        return 0;
    }
    if let Some(rm) = host.remote(net) {
        if rm.kind == ENTITY_VEHICLE && rm.spawned {
            return rm.ped;
        }
    }
    for mv in host.my_vehicles() {
        if mv.net == net {
            return mv.veh;
        }
    }
    0
}

pub fn push_read<H: Host>(
    host: &mut H,
    net: u16,
    rm: &PushRemote,
    at: [f32; 3],
    server_takes: bool,
) -> pushask::In {
    let mut input = pushask::In::default();
    input.server_takes = server_takes;
    input.server_rams = host.srv_rams();
    let c = host.entity_coords(rm.ped);
    input.dist = ((c[0] - at[0]) * (c[0] - at[0])
        + (c[1] - at[1]) * (c[1] - at[1])
        + (c[2] - at[2]) * (c[2] - at[2]))
        .sqrt();
    if let Some(vi) = host.veh_info(net) {
        input.ours = vi.owner == host.my_id() as u16;
        input.driven = vi.seats.contains_key(&-1);
    }
    input
}

fn info_text<H: Host>(host: &mut H, net: u16) -> String {
    let info = host.veh_info(net);
    let srv = host.srv_vehicles();
    let mut map = BTreeMap::new();
    if let Some(i) = info {
        map.insert(net, i);
    }
    vehicle_owner::veh_info_text(net, srv, &map)
}

fn push_body(net: u16) -> [u8; 2] {
    [(net & 0xFF) as u8, (net >> 8) as u8]
}

pub fn push_step<H: Host>(host: &mut H, st: &mut PushStage, me: u64, now: u64) {
    if !host.srv_pushes() || host.my_id() < 0 || now.wrapping_sub(st.last) < K_PUSH_STEP_MS {
        return;
    }
    st.last = now;
    st.step_asker.forget(now, K_FORGET_MS);
    let mut pusher = me;
    let mut we_sit = false;
    if host.ped_in_any_vehicle(me) {
        let cur = host.vehicle_ped_is_using(me);
        if cur != 0 && host.ped_in_seat(cur, -1) == me {
            pusher = cur;
        } else {
            we_sit = true;
        }
    }
    let at = host.entity_coords(me);
    let mut speed = [0.0f32; 3];
    let we_drive = host.srv_rams()
        && pusher != me
        && match host.guarded_speed_vec(pusher) {
            Some(v) => {
                speed = v;
                true
            }
            None => false,
        };
    let remotes = host.remotes();
    for (net, rm) in remotes {
        if rm.kind != ENTITY_VEHICLE
            || !rm.spawned
            || net >= K_NET_CAP
            || !host.does_entity_exist(rm.ped)
        {
            continue;
        }
        let pushes = host.srv_pushes();
        let mut input = push_read(host, net, &rm, at, pushes);
        input.we_sit = we_sit;
        if we_drive && input.dist <= K_RAM_RANGE_M {
            let c = host.entity_coords(rm.ped);
            let p = host.entity_coords(pusher);
            input.we_drive = true;
            input.to = [c[0] - p[0], c[1] - p[1], c[2] - p[2]];
            input.vel = speed;
            if pushask::about_to_hit(&st.params, &input)
                && host.ped_in_seat(rm.ped, -1) == 0
                && st.step_asker.ram(&st.params, net, &input, now)
            {
                host.send_blob(KIND_PUSH, &push_body(net));
                if st.step_asker.asks <= K_ASK_LOG_CAP {
                    let text = info_text(host, net);
                    host.log(format!(
                        "push: our car is about to hit vehicle {} ({}), {:.0} m away, no one at its wheel: asked the server for it ({} so far)",
                        net, text, input.dist, st.step_asker.asks
                    ));
                }
            }
        }
        if !pushask::worth_touch(&st.params, &input) {
            continue;
        }
        if host.ped_in_seat(rm.ped, -1) != 0 {
            continue;
        }
        input.touching = host.is_entity_touching(pusher, rm.ped);
        if !st.step_asker.step(&st.params, net, &input, now) {
            continue;
        }
        host.send_blob(KIND_PUSH, &push_body(net));
        if st.step_asker.asks <= K_ASK_LOG_CAP {
            let text = info_text(host, net);
            host.log(format!(
                "push: {} touches vehicle {} ({}), no one at its wheel: asked the server for it ({} so far)",
                if pusher == me { "our ped" } else { "our car" },
                net,
                text,
                st.step_asker.asks
            ));
        }
    }
}

pub fn ask_control<H: Host>(host: &mut H, st: &mut PushStage, net: i32) {
    let now = host.now_ms();
    st.control_asker.forget(now, K_FORGET_MS);
    if !host.srv_pushes() || host.my_id() < 0 || net <= 0 || net >= i32::from(K_NET_CAP) {
        return;
    }
    let key = net as u16;
    let rm = match host.remote(key) {
        Some(r) => r,
        None => return,
    };
    if rm.kind != ENTITY_VEHICLE || !rm.spawned || !host.does_entity_exist(rm.ped) {
        return;
    }
    let me_ped = host.player_ped_id();
    let at = host.entity_coords(me_ped);
    let pushes = host.srv_pushes();
    let mut input = push_read(host, key, &rm, at, pushes);
    input.touching = true;
    if !pushask::worth_touch(&st.params, &input)
        || host.ped_in_seat(rm.ped, -1) != 0
        || !st.control_asker.step(&st.params, key, &input, now)
    {
        return;
    }
    host.send_blob(KIND_PUSH, &push_body(key));
    if st.control_asker.asks <= K_ASK_LOG_CAP {
        let text = info_text(host, key);
        host.log(format!(
            "push: a script asked for vehicle {} ({}): asked the server for it ({} so far)",
            net, text, st.control_asker.asks
        ));
    }
}

pub fn clear_for_copy<H: Host>(host: &mut H, id: u16, at: [f32; 3], car_clear: f32) {
    if car_clear <= 0.0 {
        return;
    }
    let me = host.player_ped_id();
    let m = host.entity_coords(me);
    let dx = m[0] - at[0];
    let dy = m[1] - at[1];
    let dz = m[2] - at[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if dist < car_clear + K_CLEAR_MARGIN_M {
        host.log(format!(
            "vehicle {}: not clearing its spot, we are {:.1} m from it",
            id, dist
        ));
        return;
    }
    let remotes = host.remotes();
    for (oid, o) in remotes {
        if oid == id || !o.spawned || !host.does_entity_exist(o.ped) {
            continue;
        }
        if o.kind == ENTITY_PLAYER && o.veh_net == id {
            continue;
        }
        let c = host.entity_coords(o.ped);
        let ox = c[0] - at[0];
        let oy = c[1] - at[1];
        let oz = c[2] - at[2];
        let od = (ox * ox + oy * oy + oz * oz).sqrt();
        if od < car_clear + K_CLEAR_MARGIN_M {
            host.log(format!(
                "vehicle {}: not clearing its spot, {} {} is there",
                id,
                if o.kind == ENTITY_VEHICLE {
                    "remote car"
                } else {
                    "player"
                },
                oid
            ));
            return;
        }
    }
    let ok = host.clear_area(at, car_clear);
    host.log(format!(
        "vehicle {}: cleared {:.1} m around its spot{}",
        id,
        car_clear,
        if ok {
            ""
        } else {
            " (CLEAR_AREA failed, guarded)"
        }
    ));
}

pub fn set_state<H: Host>(
    host: &mut H,
    id: u16,
    e: &mut EntityLabel,
    st: &str,
    now: u64,
) {
    if e.state == st {
        return;
    }
    host.log(format!(
        "entity {} ({}): {} -> {}",
        id,
        if e.vehicle { "car" } else { &e.name },
        e.state,
        st
    ));
    e.state = st.to_string();
    e.state_since = now;
}

pub fn spot_taken<H: Host>(host: &mut H, id: u16, at: [f32; 3]) -> Option<&'static str> {
    let me = host.player_ped_id();
    let c = host.entity_coords(me);
    let dx = c[0] - at[0];
    let dy = c[1] - at[1];
    let dz = c[2] - at[2];
    if dx * dx + dy * dy + dz * dz < K_SPOT_RADIUS_M * K_SPOT_RADIUS_M {
        return Some("we stand there");
    }
    for mv in host.my_vehicles() {
        if host.does_entity_exist(mv.veh) {
            let c = host.entity_coords(mv.veh);
            let dx = c[0] - at[0];
            let dy = c[1] - at[1];
            let dz = c[2] - at[2];
            if dx * dx + dy * dy + dz * dz < K_SPOT_RADIUS_M * K_SPOT_RADIUS_M {
                return Some("our own car is there");
            }
        }
    }
    let remotes = host.remotes();
    for (oid, o) in remotes {
        if oid == id || !o.spawned || !host.does_entity_exist(o.ped) {
            continue;
        }
        if o.kind == ENTITY_PLAYER && o.veh_net == id {
            continue;
        }
        let c = host.entity_coords(o.ped);
        let dx = c[0] - at[0];
        let dy = c[1] - at[1];
        let dz = c[2] - at[2];
        if dx * dx + dy * dy + dz * dz < K_SPOT_RADIUS_M * K_SPOT_RADIUS_M {
            return Some(if o.kind == ENTITY_VEHICLE {
                "another car is there"
            } else {
                "a player stands there"
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    struct Mock {
        pushes: bool,
        rams: bool,
        srv_vehicles: bool,
        my_id: i32,
        me_ped: u64,
        now: u64,
        in_any_vehicle: bool,
        using: u64,
        seats: BTreeMap<(u64, i32), u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        exists: BTreeSet<u64>,
        speed_vec: Option<[f32; 3]>,
        remotes: BTreeMap<u16, PushRemote>,
        my_vehicles: Vec<MyVehicle>,
        infos: BTreeMap<u16, vehicle_owner::VehInfo>,
        touching: BTreeSet<(u64, u64)>,
        touching_calls: Vec<(u64, u64)>,
        clear_ok: bool,
        clear_calls: Vec<([f32; 3], f32)>,
        blobs: Vec<(u8, Vec<u8>)>,
        remote_calls: Vec<u16>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                pushes: true,
                rams: false,
                srv_vehicles: false,
                my_id: 2,
                me_ped: 1,
                now: 0,
                in_any_vehicle: false,
                using: 0,
                seats: BTreeMap::new(),
                coords: BTreeMap::new(),
                exists: BTreeSet::new(),
                speed_vec: None,
                remotes: BTreeMap::new(),
                my_vehicles: Vec::new(),
                infos: BTreeMap::new(),
                touching: BTreeSet::new(),
                touching_calls: Vec::new(),
                clear_ok: true,
                clear_calls: Vec::new(),
                blobs: Vec::new(),
                remote_calls: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn add_remote(&mut self, net: u16, kind: u8, spawned: bool, ped: u64, veh_net: u16) {
            self.remotes.insert(
                net,
                PushRemote {
                    kind,
                    spawned,
                    ped,
                    veh_net,
                    first_seen: 0,
                },
            );
        }
    }

    impl Host for Mock {
        fn srv_pushes(&mut self) -> bool {
            self.pushes
        }
        fn srv_rams(&mut self) -> bool {
            self.rams
        }
        fn srv_vehicles(&mut self) -> bool {
            self.srv_vehicles
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn player_ped_id(&mut self) -> u64 {
            self.me_ped
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_any_vehicle
        }
        fn vehicle_ped_is_using(&mut self, _ped: u64) -> u64 {
            self.using
        }
        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn does_entity_exist(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }
        fn guarded_speed_vec(&mut self, _vehicle: u64) -> Option<[f32; 3]> {
            self.speed_vec
        }
        fn remote(&mut self, net: u16) -> Option<PushRemote> {
            self.remote_calls.push(net);
            self.remotes.get(&net).cloned()
        }
        fn remotes(&mut self) -> Vec<(u16, PushRemote)> {
            self.remotes.iter().map(|(k, v)| (*k, v.clone())).collect()
        }
        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            self.my_vehicles.clone()
        }
        fn veh_info(&mut self, net: u16) -> Option<vehicle_owner::VehInfo> {
            self.infos.get(&net).cloned()
        }
        fn is_entity_touching(&mut self, a: u64, b: u64) -> bool {
            self.touching_calls.push((a, b));
            self.touching.contains(&(a, b))
        }
        fn clear_area(&mut self, at: [f32; 3], radius: f32) -> bool {
            self.clear_calls.push((at, radius));
            self.clear_ok
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.blobs.push((kind, body.to_vec()));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn info(owner: u16, epoch: u16, seats: &[(i8, u16)]) -> vehicle_owner::VehInfo {
        let mut map = BTreeMap::new();
        for (s, p) in seats {
            map.insert(*s, *p);
        }
        vehicle_owner::VehInfo {
            owner,
            epoch,
            seats: map,
        }
    }

    #[test]
    fn vehicle_for_finds_remote_copy_then_our_vehicle() {
        let mut h = Mock::new();
        assert_eq!(vehicle_for(&mut h, 0), 0);
        assert!(h.remote_calls.is_empty());
        h.add_remote(4, ENTITY_VEHICLE, true, 40, 0);
        assert_eq!(vehicle_for(&mut h, 4), 40);
        h.add_remote(5, ENTITY_VEHICLE, false, 50, 0);
        h.my_vehicles.push(MyVehicle { net: 5, veh: 500 });
        assert_eq!(vehicle_for(&mut h, 5), 500);
        h.add_remote(6, ENTITY_PLAYER, true, 60, 0);
        h.my_vehicles.push(MyVehicle { net: 6, veh: 600 });
        assert_eq!(vehicle_for(&mut h, 6), 600);
        assert_eq!(vehicle_for(&mut h, 9), 0);
    }

    #[test]
    fn push_read_fills_flags_distance_and_vehicle_info() {
        let mut h = Mock::new();
        h.rams = true;
        h.my_id = 2;
        h.coords.insert(40, [3.0, 4.0, 0.0]);
        h.infos.insert(5, info(2, 1, &[(-1, 7), (0, 9)]));
        let rm = PushRemote {
            kind: ENTITY_VEHICLE,
            spawned: true,
            ped: 40,
            veh_net: 0,
            first_seen: 0,
        };
        let input = push_read(&mut h, 5, &rm, [0.0, 0.0, 0.0], true);
        assert!(input.server_takes);
        assert!(input.server_rams);
        assert!((input.dist - 5.0).abs() < 1e-4);
        assert!(input.ours);
        assert!(input.driven);
        assert!(!input.we_sit);
        assert!(!input.we_drive);

        h.rams = false;
        h.infos.insert(6, info(3, 1, &[(0, 9)]));
        let rm6 = PushRemote {
            kind: ENTITY_VEHICLE,
            spawned: true,
            ped: 40,
            veh_net: 0,
            first_seen: 0,
        };
        let input2 = push_read(&mut h, 6, &rm6, [0.0, 0.0, 0.0], false);
        assert!(!input2.server_takes);
        assert!(!input2.server_rams);
        assert!(!input2.ours);
        assert!(!input2.driven);

        let input3 = push_read(&mut h, 99, &rm6, [3.0, 0.0, 0.0], true);
        assert!(!input3.ours);
        assert!(!input3.driven);
        assert!((input3.dist - 4.0).abs() < 1e-4);
    }

    #[test]
    fn set_state_logs_changes_once() {
        let mut h = Mock::new();
        let mut e = EntityLabel {
            vehicle: true,
            name: "bob".to_string(),
            state: "standing".to_string(),
            state_since: 5,
        };
        set_state(&mut h, 12, &mut e, "standing", 100);
        assert!(h.logs.is_empty());
        assert_eq!(e.state_since, 5);
        set_state(&mut h, 12, &mut e, "creating", 200);
        assert_eq!(h.logs, vec!["entity 12 (car): standing -> creating"]);
        assert_eq!(e.state, "creating");
        assert_eq!(e.state_since, 200);
        e.vehicle = false;
        set_state(&mut h, 12, &mut e, "ready", 300);
        assert_eq!(h.logs[1], "entity 12 (bob): creating -> ready");
        assert_eq!(e.state_since, 300);
    }

    #[test]
    fn spot_taken_reports_nearby_player_cars_and_remotes() {
        let mut h = Mock::new();
        let at = [0.0, 0.0, 0.0];
        h.coords.insert(1, [2.9, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), Some("we stand there"));

        h.coords.insert(1, [3.0, 0.0, 0.0]);
        h.my_vehicles.push(MyVehicle { net: 3, veh: 2 });
        h.coords.insert(2, [0.0, 2.9, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), None);
        h.coords.insert(1, [10.0, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), None);
        h.exists.insert(2);
        assert_eq!(spot_taken(&mut h, 4, at), Some("our own car is there"));

        h.exists.remove(&2);
        h.exists.insert(9);
        h.add_remote(8, ENTITY_VEHICLE, true, 9, 0);
        h.coords.insert(9, [0.0, 0.0, -2.0]);
        assert_eq!(spot_taken(&mut h, 4, at), Some("another car is there"));

        h.exists.insert(11);
        h.add_remote(10, ENTITY_PLAYER, true, 11, 0);
        h.coords.insert(11, [9.0, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), Some("another car is there"));
        h.coords.insert(9, [20.0, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), None);
        h.coords.insert(11, [1.0, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), Some("a player stands there"));

        h.add_remote(4, ENTITY_VEHICLE, true, 20, 0);
        h.exists.insert(20);
        h.coords.insert(20, [0.0, 1.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), Some("a player stands there"));
        h.coords.insert(11, [30.0, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 4, at), None);

        h.add_remote(13, ENTITY_VEHICLE, true, 30, 0);
        h.exists.insert(30);
        h.coords.insert(30, [0.0, 0.0, 1.0]);
        h.add_remote(14, ENTITY_PLAYER, true, 31, 4);
        h.exists.insert(31);
        h.coords.insert(31, [0.0, 0.0, 1.0]);
        assert_eq!(spot_taken(&mut h, 4, at), Some("another car is there"));

        h.exists.insert(41);
        h.add_remote(15, ENTITY_PLAYER, true, 41, 15);
        h.coords.insert(41, [1.0, 1.0, 1.0]);
        h.add_remote(16, ENTITY_VEHICLE, true, 42, 0);
        h.exists.insert(42);
        h.coords.insert(42, [20.0, 0.0, 0.0]);
        let _ = h.exists.remove(&30);
        assert_eq!(spot_taken(&mut h, 15, at), Some("another car is there"));
        h.exists.insert(30);
        h.coords.insert(30, [20.0, 0.0, 0.0]);
        h.coords.insert(20, [20.0, 0.0, 0.0]);
        h.coords.insert(31, [20.0, 0.0, 0.0]);
        assert_eq!(spot_taken(&mut h, 15, at), None);
    }

    #[test]
    fn clear_for_copy_logs_skip_reasons_and_clears_or_notes_failure() {
        let mut h = Mock::new();
        h.coords.insert(1, [7.0, 0.0, 0.0]);
        clear_for_copy(&mut h, 4, [0.0, 0.0, 0.0], 0.0);
        assert!(h.logs.is_empty());
        assert!(h.clear_calls.is_empty());
        clear_for_copy(&mut h, 4, [0.0, 0.0, 0.0], 5.0);
        assert_eq!(
            h.logs,
            vec!["vehicle 4: not clearing its spot, we are 7.0 m from it"]
        );
        assert!(h.clear_calls.is_empty());

        let mut h2 = Mock::new();
        h2.coords.insert(1, [100.0, 0.0, 0.0]);
        h2.add_remote(4, ENTITY_VEHICLE, true, 20, 0);
        h2.exists.insert(20);
        h2.coords.insert(20, [0.0, 0.0, 0.0]);
        h2.add_remote(5, ENTITY_PLAYER, true, 21, 4);
        h2.exists.insert(21);
        h2.coords.insert(21, [0.0, 0.0, 1.0]);
        h2.add_remote(7, ENTITY_VEHICLE, true, 22, 0);
        h2.exists.insert(22);
        h2.coords.insert(22, [7.0, 0.0, 0.0]);
        clear_for_copy(&mut h2, 4, [0.0, 0.0, 0.0], 5.0);
        assert_eq!(
            h2.logs,
            vec!["vehicle 4: not clearing its spot, remote car 7 is there"]
        );
        h2.logs.clear();
        h2.coords.insert(22, [0.0, 0.0, 70.0]);
        h2.add_remote(9, ENTITY_PLAYER, true, 23, 0);
        h2.exists.insert(23);
        h2.coords.insert(23, [7.0, 0.0, 0.0]);
        clear_for_copy(&mut h2, 4, [0.0, 0.0, 0.0], 5.0);
        assert_eq!(
            h2.logs,
            vec!["vehicle 4: not clearing its spot, player 9 is there"]
        );
        h2.logs.clear();
        h2.coords.insert(23, [0.0, 0.0, 70.0]);
        h2.add_remote(11, ENTITY_VEHICLE, true, 24, 0);
        h2.coords.insert(24, [0.0, 0.0, 2.0]);
        h2.add_remote(13, ENTITY_PLAYER, true, 25, 4);
        h2.exists.insert(25);
        h2.coords.insert(25, [0.0, 0.0, 2.0]);
        h2.clear_ok = false;
        clear_for_copy(&mut h2, 4, [0.0, 0.0, 0.0], 5.0);
        assert_eq!(
            h2.logs,
            vec!["vehicle 4: cleared 5.0 m around its spot (CLEAR_AREA failed, guarded)"]
        );
        assert_eq!(h2.clear_calls, vec![([0.0, 0.0, 0.0], 5.0)]);
        h2.logs.clear();
        h2.clear_ok = true;
        clear_for_copy(&mut h2, 4, [1.0, 2.0, 3.0], 5.0);
        assert_eq!(
            h2.logs,
            vec!["vehicle 4: cleared 5.0 m around its spot"]
        );
        assert_eq!(h2.clear_calls[1], ([1.0, 2.0, 3.0], 5.0));
    }

    #[test]
    fn push_step_gates_on_server_pushes_id_and_tick() {
        let mut h = Mock::new();
        let mut st = PushStage::default();
        h.pushes = false;
        push_step(&mut h, &mut st, 1, 1000);
        assert_eq!(st.last, 0);
        h.pushes = true;
        h.my_id = -1;
        push_step(&mut h, &mut st, 1, 1000);
        assert_eq!(st.last, 0);
        h.my_id = 2;
        push_step(&mut h, &mut st, 1, 1000);
        assert_eq!(st.last, 1000);
        push_step(&mut h, &mut st, 1, 1050);
        assert_eq!(st.last, 1000);
        push_step(&mut h, &mut st, 1, 1099);
        assert_eq!(st.last, 1000);
        push_step(&mut h, &mut st, 1, 1100);
        assert_eq!(st.last, 1100);
    }

    #[test]
    fn push_step_ped_touch_asks_once_per_interval_and_caps_logs() {
        let mut h = Mock::new();
        h.my_id = 2;
        h.coords.insert(1, [0.0, 0.0, 0.0]);
        h.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h.exists.insert(40);
        h.coords.insert(40, [3.0, 4.0, 0.0]);
        h.infos.insert(5, info(7, 3, &[(0, 9)]));
        h.touching.insert((1, 40));
        let mut st = PushStage::default();
        push_step(&mut h, &mut st, 1, 1000);
        assert_eq!(h.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(st.step_asker.asks, 1);
        assert_eq!(
            h.logs,
            vec!["push: our ped touches vehicle 5 (owner #7 epoch 3 | seat 0: #9), no one at its wheel: asked the server for it (1 so far)"]
        );

        push_step(&mut h, &mut st, 1, 1100);
        assert_eq!(h.blobs.len(), 1);
        assert_eq!(h.logs.len(), 1);
        push_step(&mut h, &mut st, 1, 2000);
        assert_eq!(h.blobs.len(), 2);
        assert_eq!(st.step_asker.asks, 2);
        assert_eq!(
            h.logs[1],
            "push: our ped touches vehicle 5 (owner #7 epoch 3 | seat 0: #9), no one at its wheel: asked the server for it (2 so far)"
        );

        st.step_asker.asks = 30;
        push_step(&mut h, &mut st, 1, 3100);
        assert_eq!(h.blobs.len(), 3);
        assert_eq!(st.step_asker.asks, 31);
        assert_eq!(h.logs.len(), 2);

        let mut h2 = Mock::new();
        h2.my_id = 2;
        h2.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h2.exists.insert(40);
        h2.infos.insert(5, info(7, 3, &[]));
        h2.seats.insert((40, -1), 99);
        h2.touching.insert((1, 40));
        let mut st2 = PushStage::default();
        push_step(&mut h2, &mut st2, 1, 1000);
        assert!(h2.blobs.is_empty());
        assert!(h2.touching_calls.is_empty());
        assert_eq!(st2.step_asker.asks, 0);

        let mut h3 = Mock::new();
        h3.my_id = 2;
        h3.srv_vehicles = true;
        h3.add_remote(0xFF00, ENTITY_VEHICLE, true, 40, 0);
        h3.exists.insert(40);
        h3.touching.insert((1, 40));
        let mut st3 = PushStage::default();
        push_step(&mut h3, &mut st3, 1, 1000);
        assert!(h3.blobs.is_empty());

        let mut h4 = Mock::new();
        h4.my_id = 2;
        h4.add_remote(6, ENTITY_PLAYER, true, 40, 0);
        h4.exists.insert(40);
        h4.touching.insert((1, 40));
        let mut st4 = PushStage::default();
        push_step(&mut h4, &mut st4, 1, 1000);
        assert!(h4.blobs.is_empty());

        let mut h5 = Mock::new();
        h5.my_id = 2;
        h5.add_remote(7, ENTITY_VEHICLE, true, 40, 0);
        h5.coords.insert(40, [5.0, 0.0, 0.0]);
        h5.touching.insert((1, 40));
        let mut st5 = PushStage::default();
        push_step(&mut h5, &mut st5, 1, 1000);
        assert!(h5.blobs.is_empty());
    }

    #[test]
    fn push_step_we_sit_skips_and_driver_uses_car_as_pusher() {
        let mut h = Mock::new();
        h.my_id = 2;
        h.in_any_vehicle = true;
        h.using = 100;
        h.seats.insert((100, -1), 99);
        h.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h.exists.insert(40);
        h.touching.insert((1, 40));
        h.touching.insert((100, 40));
        let mut st = PushStage::default();
        push_step(&mut h, &mut st, 1, 1000);
        assert!(h.blobs.is_empty());
        assert!(h.touching_calls.is_empty());

        h.seats.insert((100, -1), 1);
        push_step(&mut h, &mut st, 1, 1100);
        assert_eq!(h.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(h.touching_calls, vec![(100, 40)]);
        assert_eq!(
            h.logs,
            vec!["push: our car touches vehicle 5 (owner fixed (older server)), no one at its wheel: asked the server for it (1 so far)"]
        );

        let mut h2 = Mock::new();
        h2.my_id = 2;
        h2.in_any_vehicle = true;
        h2.using = 0;
        h2.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h2.exists.insert(40);
        h2.touching.insert((1, 40));
        let mut st2 = PushStage::default();
        push_step(&mut h2, &mut st2, 1, 1000);
        assert!(h2.blobs.is_empty());
        assert!(h2.touching_calls.is_empty());
    }

    #[test]
    fn push_step_ram_asks_before_crash_then_touch_asks_again() {
        let mut h = Mock::new();
        h.my_id = 2;
        h.rams = true;
        h.in_any_vehicle = true;
        h.using = 100;
        h.seats.insert((100, -1), 1);
        h.coords.insert(1, [0.0, 0.0, 0.0]);
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.coords.insert(40, [7.0, 0.0, 0.0]);
        h.speed_vec = Some([5.0, 0.0, 0.0]);
        h.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h.exists.insert(40);
        h.infos.insert(5, info(0, 1, &[]));
        let mut st = PushStage::default();
        push_step(&mut h, &mut st, 1, 1000);
        assert_eq!(h.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(
            h.logs,
            vec!["push: our car is about to hit vehicle 5 (owner server epoch 1), 7 m away, no one at its wheel: asked the server for it (1 so far)"]
        );
        assert_eq!(st.step_asker.asks, 1);
        assert_eq!(h.touching_calls, vec![(100, 40)]);

        h.logs.clear();
        h.touching.insert((100, 40));
        push_step(&mut h, &mut st, 1, 1100);
        assert_eq!(h.blobs.len(), 2);
        assert_eq!(st.step_asker.asks, 2);
        assert_eq!(
            h.logs,
            vec!["push: our car touches vehicle 5 (owner server epoch 1), no one at its wheel: asked the server for it (2 so far)"]
        );

        let mut h2 = Mock::new();
        h2.my_id = 2;
        h2.rams = true;
        h2.in_any_vehicle = true;
        h2.using = 100;
        h2.seats.insert((100, -1), 1);
        h2.coords.insert(40, [7.0, 0.0, 0.0]);
        h2.speed_vec = None;
        h2.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h2.exists.insert(40);
        h2.infos.insert(5, info(0, 1, &[]));
        let mut st2 = PushStage::default();
        push_step(&mut h2, &mut st2, 1, 1000);
        assert!(h2.blobs.is_empty());

        let mut h3 = Mock::new();
        h3.my_id = 2;
        h3.rams = true;
        h3.in_any_vehicle = true;
        h3.using = 100;
        h3.seats.insert((100, -1), 1);
        h3.seats.insert((40, -1), 77);
        h3.coords.insert(40, [7.0, 0.0, 0.0]);
        h3.speed_vec = Some([5.0, 0.0, 0.0]);
        h3.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h3.exists.insert(40);
        h3.infos.insert(5, info(0, 1, &[]));
        let mut st3 = PushStage::default();
        push_step(&mut h3, &mut st3, 1, 1000);
        assert!(h3.blobs.is_empty());
        assert_eq!(st3.step_asker.asks, 0);
    }

    #[test]
    fn ask_control_forgets_gates_and_asks_for_touched_vehicle() {
        let mut h = Mock::new();
        let mut st = PushStage::default();
        st.control_asker.last_ask.insert(9, 100);
        h.pushes = false;
        h.now = 20000;
        ask_control(&mut h, &mut st, 5);
        assert!(st.control_asker.last_ask.is_empty());
        assert!(h.remote_calls.is_empty());

        h.pushes = true;
        h.my_id = -1;
        ask_control(&mut h, &mut st, 5);
        assert!(h.remote_calls.is_empty());
        h.my_id = 2;
        ask_control(&mut h, &mut st, 0);
        ask_control(&mut h, &mut st, -5);
        ask_control(&mut h, &mut st, 0xFF00);
        assert!(h.remote_calls.is_empty());
        ask_control(&mut h, &mut st, 5);
        assert_eq!(h.remote_calls, vec![5]);

        let mut h2 = Mock::new();
        h2.my_id = 2;
        h2.now = 30000;
        h2.me_ped = 1;
        h2.coords.insert(40, [3.0, 4.0, 0.0]);
        h2.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h2.exists.insert(40);
        h2.infos.insert(5, info(0, 2, &[]));
        let mut st2 = PushStage::default();
        ask_control(&mut h2, &mut st2, 5);
        assert_eq!(h2.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(st2.control_asker.asks, 1);
        assert_eq!(
            h2.logs,
            vec!["push: a script asked for vehicle 5 (owner server epoch 2): asked the server for it (1 so far)"]
        );

        h2.logs.clear();
        h2.now = 31000;
        st2.control_asker.asks = 30;
        h2.infos.remove(&5);
        h2.srv_vehicles = true;
        ask_control(&mut h2, &mut st2, 5);
        assert_eq!(h2.blobs.len(), 2);
        assert_eq!(st2.control_asker.asks, 31);
        assert!(h2.logs.is_empty());

        h2.logs.clear();
        h2.now = 32000;
        st2.control_asker.asks = 0;
        ask_control(&mut h2, &mut st2, 5);
        assert_eq!(h2.blobs.len(), 3);
        assert_eq!(
            h2.logs,
            vec!["push: a script asked for vehicle 5 (owner ?): asked the server for it (1 so far)"]
        );

        let mut h3 = Mock::new();
        h3.my_id = 2;
        h3.now = 30000;
        h3.add_remote(5, ENTITY_PLAYER, true, 40, 0);
        h3.exists.insert(40);
        let mut st3 = PushStage::default();
        ask_control(&mut h3, &mut st3, 5);
        assert!(h3.blobs.is_empty());

        h3.add_remote(5, ENTITY_VEHICLE, false, 40, 0);
        ask_control(&mut h3, &mut st3, 5);
        assert!(h3.blobs.is_empty());

        h3.add_remote(5, ENTITY_VEHICLE, true, 40, 0);
        h3.seats.insert((40, -1), 99);
        ask_control(&mut h3, &mut st3, 5);
        assert!(h3.blobs.is_empty());

        h3.seats.remove(&(40, -1));
        h3.infos.insert(5, info(0, 2, &[(-1, 8)]));
        ask_control(&mut h3, &mut st3, 5);
        assert!(h3.blobs.is_empty());
        h3.seats.insert((40, -1), 99);
        h3.infos.insert(5, info(0, 2, &[]));
        h3.coords.insert(40, [50.0, 0.0, 0.0]);
        ask_control(&mut h3, &mut st3, 5);
        assert!(h3.blobs.is_empty());
    }
}
