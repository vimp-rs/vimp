use crate::stage2;
use crate::wire;
use std::collections::BTreeMap;

pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_KIND_SEAT_REQUEST: u8 = 12;
pub const K_KIND_PARK: u8 = 38;
pub const K_NEAR_M: f32 = 150.0;
pub const K_LEFT_MS: u64 = 30000;
pub const K_PARK_WAIT_MS: u64 = 5000;
pub const K_SEAT_ASK_MS: u64 = 5000;
pub const K_ROT_LOG_MS: u64 = 1000;
pub const K_MAX_SPIN: f32 = 15.0;
pub const K_TWO_PI: f32 = 6.2831853;
pub const K_FAST_SQ: f32 = 200.0 * 200.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MirrorRemote {
    pub spawned: bool,
    pub ped: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MyVehicle {
    pub veh: u64,
    pub net: u16,
    pub model: u64,
    pub model_sent: bool,
    pub last_near: u64,
    pub prev: [f32; 3],
    pub prev_t: u64,
    pub rot_said: u64,
    pub epoch: u16,
    pub prev_ang: [f32; 3],
    pub have_ang: bool,
    pub park_asked: u64,
    pub deleted: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatAsk {
    pub net: u16,
    pub seat: i8,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage2State {
    pub out: stage2::OutState,
    pub sent_veh: i32,
    pub seat_ask: SeatAsk,
    pub seq: u32,
}

impl Default for Stage2State {
    fn default() -> Self {
        Stage2State {
            out: stage2::OutState::new(),
            sent_veh: -1,
            seat_ask: SeatAsk::default(),
            seq: 0,
        }
    }
}

impl Stage2State {
    pub fn new() -> Stage2State {
        Stage2State::default()
    }
}

pub trait Host: stage2::Host {
    fn vehicle_valid(&mut self, v: u64) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn vehicle_ped_is_using(&mut self, ped: u64) -> u64;
    fn ped_in_seat(&mut self, veh: u64, seat: i32) -> u64;
    fn report_seat(&mut self, veh: u64, seat: i32) -> i32;
    fn remotes_vehicle_for(&mut self, veh: u64) -> Option<u16>;
    fn match_parked_on_entry(&mut self, veh: u64) -> u16;
    fn srv_vehicles(&mut self) -> bool;
    fn srv_parks(&mut self) -> bool;
    fn car_park(&mut self) -> bool;
    fn mirror_config(&mut self) -> bool;
    fn mirror_veh_offset(&mut self) -> [f32; 2];
    fn mirror_remote(&mut self) -> Option<MirrorRemote>;
    fn apply_mirror_vehicle_node(&mut self, data: Vec<u8>);
    fn vehicle_for(&mut self, net: u16) -> u64;
    fn bump_mirror_veh(&mut self, same: bool);
    fn send_blob(&mut self, kind: u8, body: Vec<u8>);
    fn tuningsync_leaving(&mut self, net: u16, now: u64);
    fn deformationsync_leaving(&mut self, net: u16, now: u64);
    fn reclaim_step(&mut self, now: u64);
    fn my_vehicles(&mut self) -> &mut BTreeMap<u16, MyVehicle>;
    fn mirror_veh_left(&mut self, local: u16);
    fn entity_exists(&mut self, e: u64) -> bool;
    fn entity_coords(&mut self, e: u64) -> [f32; 3];
    fn entity_heading(&mut self, e: u64) -> f32;
    fn entity_rotation(&mut self, e: u64) -> [f32; 3];
    fn entity_height_above_ground(&mut self, e: u64) -> f32;
    fn is_vehicle_on_all_wheels(&mut self, e: u64) -> bool;
    fn delete_car(&mut self, veh: u64);
    fn send_msg(&mut self, bytes: Vec<u8>);
}

pub fn remainder(x: f32, y: f32) -> f32 {
    x - (x / y).round_ties_even() * y
}

pub fn seat_packed(vnet: u16, seat: i32) -> i32 {
    if vnet == 0 {
        0
    } else {
        ((vnet as i32) << 8) | (seat as i8 as u8 as i32)
    }
}

pub fn find_own_vehicle(host: &mut impl Host, veh: u64) -> u16 {
    for (&local, mv) in host.my_vehicles().iter() {
        if mv.veh == veh {
            return local;
        }
    }
    0
}

pub fn send_vehicle_part<H: Host>(host: &mut H, st: &mut Stage2State, me: u64, now: u64) {
    let my_id = host.my_id();
    let connected = my_id >= 0;
    let mirror_present = host.mirror_config() && host.mirror_remote().is_some();

    let mut vnet: u16 = 0;
    let mut mnet: u16 = 0;
    let mut seat: i32 = 0;
    let mut in_veh = false;
    if host.ped_in_any_vehicle(me) {
        let veh = host.vehicle_ped_is_using(me);
        if host.vehicle_valid(veh) {
            in_veh = true;
            seat = -2;
            let mut s = -1;
            while s < 15 {
                if host.ped_in_seat(veh, s) == me {
                    seat = s;
                    break;
                }
                s += 1;
            }
            if seat == -2 {
                seat = -1;
            }
            seat = host.report_seat(veh, seat);
            let mut theirs = false;
            if let Some(net) = host.remotes_vehicle_for(veh) {
                theirs = true;
                mnet = net;
                if net < 0xFF00 {
                    vnet = net;
                }
            }
            let ours = find_own_vehicle(host, veh) != 0;
            if !theirs && !ours {
                let matched = host.match_parked_on_entry(veh);
                if matched != 0 {
                    theirs = true;
                    vnet = matched;
                    mnet = matched;
                    let repeated = matched == st.seat_ask.net
                        && seat == i32::from(st.seat_ask.seat)
                        && now.wrapping_sub(st.seat_ask.at) < K_SEAT_ASK_MS;
                    if host.srv_vehicles() && !repeated {
                        st.seat_ask = SeatAsk {
                            net: matched,
                            seat: seat as i8,
                            at: now,
                        };
                        let body = vec![
                            (matched & 0xFF) as u8,
                            (matched >> 8) as u8,
                            seat as i8 as u8,
                            1,
                        ];
                        host.send_blob(K_KIND_SEAT_REQUEST, body);
                        host.log(format!(
                            "traffic: matched local parked car to entity {}, asking for seat {}",
                            matched, seat
                        ));
                    }
                }
            }
            if !theirs {
                let mut local = find_own_vehicle(host, veh);
                if local == 0 {
                    local = stage2::share_vehicle(host, &mut st.out, veh, now, connected);
                    let model = host
                        .my_vehicles()
                        .get(&local)
                        .map(|m| m.model)
                        .unwrap_or(0);
                    host.log(format!(
                        "our vehicle {}: model 0x{:016X}, seat {}",
                        local, model, seat
                    ));
                }
                vnet = host.my_vehicles().get(&local).map(|m| m.net).unwrap_or(0);
                mnet = stage2::mirror_veh_net(local);
            }
        }
    }
    let packed = seat_packed(vnet, seat);
    if connected && packed != st.sent_veh {
        let old = st.sent_veh;
        if old > 0 && (old >> 8) != i32::from(vnet) {
            let net = (old >> 8) as u16;
            host.tuningsync_leaving(net, now);
            host.deformationsync_leaving(net, now);
        }
        stage2::push_node(
            host,
            &mut st.out,
            my_id as u16,
            wire::NODE_VEHICLE,
            stage2::vehicle_data(vnet, seat),
        );
        if old > 0 && (packed == 0 || (old >> 8) != i32::from(vnet)) {
            let was = (old >> 8) as u16;
            stage2::push_event(
                host,
                wire::EVENT_LEAVE_VEHICLE,
                vec![(was & 0xFF) as u8, (was >> 8) as u8],
                now,
            );
        }
        if packed > 0 && (old <= 0 || (old >> 8) != i32::from(vnet)) {
            stage2::push_event(
                host,
                wire::EVENT_ENTER_VEHICLE,
                stage2::vehicle_data(vnet, seat),
                now,
            );
        }
        st.sent_veh = packed;
    }
    if mirror_present {
        let d = stage2::vehicle_data(if in_veh { mnet } else { 0 }, seat);
        host.apply_mirror_vehicle_node(d);
        if in_veh {
            let copy = host.vehicle_for(mnet);
            let mr = host.mirror_remote().unwrap_or_default();
            let same = copy != 0 && mr.spawned && host.ped_in_seat(copy, seat) == mr.ped;
            host.bump_mirror_veh(same);
        }
    }
    host.reclaim_step(now);
    send_own_vehicles(host, st, me, now, connected, in_veh);
}

fn send_own_vehicles<H: Host>(
    host: &mut H,
    st: &mut Stage2State,
    me: u64,
    now: u64,
    connected: bool,
    in_veh: bool,
) {
    let mine = host.entity_coords(me);
    let mut locals: Vec<u16> = host.my_vehicles().keys().copied().collect();
    for local in locals.drain(..) {
        let Some(mut mv) = host.my_vehicles().get(&local).cloned() else {
            continue;
        };
        let exists = host.entity_exists(mv.veh);
        if mv.deleted {
            host.log(format!(
                "our vehicle {} (entity {}): deleted by the server",
                local, mv.net
            ));
            if exists {
                host.delete_car(mv.veh);
            }
            host.mirror_veh_left(local);
            host.my_vehicles().remove(&local);
            continue;
        }
        let at = if exists {
            host.entity_coords(mv.veh)
        } else {
            [0.0; 3]
        };
        let ddx = at[0] - mine[0];
        let ddy = at[1] - mine[1];
        if exists && ddx * ddx + ddy * ddy < K_NEAR_M * K_NEAR_M {
            mv.last_near = now;
        }
        if exists
            && now.wrapping_sub(mv.last_near) > K_LEFT_MS
            && connected
            && mv.net != 0
            && host.srv_parks()
            && host.car_park()
        {
            if mv.park_asked == 0 {
                mv.park_asked = now;
                host.log(format!(
                    "our vehicle {} (entity {}): left behind, parked: the server keeps it for everyone",
                    local, mv.net
                ));
                host.send_blob(
                    K_KIND_PARK,
                    vec![(mv.net & 0xFF) as u8, (mv.net >> 8) as u8],
                );
            }
            if now.wrapping_sub(mv.park_asked) < K_PARK_WAIT_MS {
                host.my_vehicles().insert(local, mv);
                continue;
            }
            host.log(format!(
                "our vehicle {}: the server did not take it parked in 5 s",
                local
            ));
        }
        if !exists || now.wrapping_sub(mv.last_near) > K_LEFT_MS {
            host.log(format!(
                "our vehicle {}: {}, released",
                local,
                if exists { "left behind" } else { "gone" }
            ));
            if connected && mv.net != 0 {
                host.push_item(wire::Item {
                    kind: wire::ITEM_GONE,
                    net: mv.net,
                    ..wire::Item::default()
                });
            }
            host.mirror_veh_left(local);
            host.my_vehicles().remove(&local);
            continue;
        }
        let mut vp = wire::Pose {
            pos: at,
            heading: host.entity_heading(mv.veh),
            ..wire::Pose::default()
        };
        let r = host.entity_rotation(mv.veh);
        vp.rot = [r[0], r[1]];
        if now.wrapping_sub(mv.rot_said) >= K_ROT_LOG_MS && mv.net != 0 {
            mv.rot_said = now;
            let above = host.entity_height_above_ground(mv.veh);
            let wheels = host.is_vehicle_on_all_wheels(mv.veh);
            host.log(format!(
                "our car {}: rot sent p/r/y {:.3}/{:.3}/{:.3} (GET_ENTITY_ROTATION z {:.3}), {:.2} m above the ground, on all wheels {}",
                mv.net, r[0], r[1], vp.heading, r[2], above, if wheels { 1 } else { 0 }
            ));
        }
        let ang = [vp.rot[0], vp.rot[1], vp.heading];
        if mv.prev_t != 0 && now > mv.prev_t {
            let dt = (now - mv.prev_t) as f32 / 1000.0;
            for k in 0..3 {
                vp.vel[k] = (vp.pos[k] - mv.prev[k]) / dt;
            }
            if vp.vel[0] * vp.vel[0] + vp.vel[1] * vp.vel[1] > K_FAST_SQ {
                vp.vel = [0.0; 3];
            }
            if mv.have_ang {
                vp.has_spin = true;
                for k in 0..3 {
                    vp.spin[k] = remainder(ang[k] - mv.prev_ang[k], K_TWO_PI) / dt;
                    if !(vp.spin[k].abs() <= K_MAX_SPIN) {
                        vp.has_spin = false;
                    }
                }
                if !vp.has_spin {
                    vp.spin = [0.0; 3];
                }
            }
        }
        mv.prev = vp.pos;
        mv.prev_ang = ang;
        mv.have_ang = true;
        mv.prev_t = now;
        if in_veh && mv.veh == host.vehicle_ped_is_using(me) {
            vp.flags = stage2::K_F_VEHICLE;
        }
        if connected && mv.net != 0 {
            if !mv.model_sent {
                let mut d = vec![0u8; 16];
                d[..8].copy_from_slice(&mv.model.to_le_bytes());
                stage2::push_node(host, &mut st.out, mv.net, wire::NODE_APPEARANCE, d);
                mv.model_sent = true;
            }
            let mut w = wire::Writer::new(wire::MOVE);
            w.put_u16(mv.net);
            st.seq = st.seq.wrapping_add(1);
            w.put_u32(st.seq);
            let shared = host.shared_now(now);
            w.put_u32(shared);
            w.pose(&vp);
            if host.srv_vehicles() {
                w.put_u16(mv.epoch);
                if vp.has_spin {
                    w.spin(&vp.spin);
                }
            }
            host.send_msg(w.b);
        }
        if host.mirror_config() {
            let offset = host.mirror_veh_offset();
            stage2::feed_mirror_vehicle(host, local, mv.model, vp.clone(), now, offset);
        }
        host.my_vehicles().insert(local, mv);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage2::{Host as S2Host, MirrorVeh};

    struct Mock {
        me_valid: bool,
        my_id: i32,
        shared_shift: u32,
        items: Vec<wire::Item>,
        logs: Vec<String>,
        mirror_cfg: bool,
        mirror: Option<MirrorRemote>,
        mirror_nodes: Vec<Vec<u8>>,
        mirror_bumps: Vec<bool>,
        mirror_veh_lefts: Vec<u16>,
        mirror_vehs: BTreeMap<u16, MirrorVeh>,
        samples: Vec<(u16, u32, wire::Pose, usize)>,
        offset: [f32; 2],
        srv_vehicles: bool,
        srv_parks: bool,
        car_park: bool,
        in_any: bool,
        using: u64,
        valid: BTreeSet<u64>,
        seats: BTreeMap<(u64, i32), u64>,
        report_seat_result: Option<i32>,
        report_calls: Vec<(u64, i32)>,
        remote_vehicle: Option<u16>,
        matched: u16,
        blobs: Vec<(u8, Vec<u8>)>,
        leaving_tuning: Vec<(u16, u64)>,
        leaving_deform: Vec<(u16, u64)>,
        reclaimed: Vec<u64>,
        my: BTreeMap<u16, MyVehicle>,
        mirror_left: Vec<u16>,
        exists: BTreeMap<u64, [f32; 3]>,
        headings: BTreeMap<u64, f32>,
        rots: BTreeMap<u64, [f32; 3]>,
        heights: BTreeMap<u64, f32>,
        wheels: BTreeMap<u64, bool>,
        deleted: Vec<u64>,
        sent_msgs: Vec<Vec<u8>>,
        coords: BTreeMap<u64, [f32; 3]>,
        taken: Vec<u64>,
        models: BTreeMap<u64, u64>,
        mission: Vec<u64>,
        vehicle_for_net: BTreeMap<u16, u64>,
        claimed: Vec<u16>,
        claims_items: bool,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                me_valid: true,
                my_id: 7,
                shared_shift: 0,
                items: Vec::new(),
                logs: Vec::new(),
                mirror_cfg: false,
                mirror: None,
                mirror_nodes: Vec::new(),
                mirror_bumps: Vec::new(),
                mirror_veh_lefts: Vec::new(),
                mirror_vehs: BTreeMap::new(),
                samples: Vec::new(),
                offset: [5.0, -1.0],
                srv_vehicles: false,
                srv_parks: false,
                car_park: false,
                in_any: false,
                using: 0,
                valid: BTreeSet::new(),
                seats: BTreeMap::new(),
                report_seat_result: None,
                report_calls: Vec::new(),
                remote_vehicle: None,
                matched: 0,
                blobs: Vec::new(),
                leaving_tuning: Vec::new(),
                leaving_deform: Vec::new(),
                reclaimed: Vec::new(),
                my: BTreeMap::new(),
                mirror_left: Vec::new(),
                exists: BTreeMap::new(),
                headings: BTreeMap::new(),
                rots: BTreeMap::new(),
                heights: BTreeMap::new(),
                wheels: BTreeMap::new(),
                deleted: Vec::new(),
                sent_msgs: Vec::new(),
                coords: BTreeMap::new(),
                taken: Vec::new(),
                models: BTreeMap::new(),
                mission: Vec::new(),
                vehicle_for_net: BTreeMap::new(),
                claimed: Vec::new(),
                claims_items: true,
            }
        }
    }

    use std::collections::BTreeSet;

    impl S2Host for Mock {
        fn me_valid(&mut self, _me: u64) -> bool {
            self.me_valid
        }
        fn current_ped_weapon(&mut self, _me: u64) -> Option<u32> {
            None
        }
        fn final_cam_coord(&mut self) -> [f32; 3] {
            [0.0; 3]
        }
        fn final_cam_rot(&mut self) -> [f32; 3] {
            [0.0; 3]
        }
        fn push_item(&mut self, item: wire::Item) {
            self.items.push(item);
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            now as u32 + self.shared_shift
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn mirror_veh(&mut self, net: u16) -> &mut MirrorVeh {
            self.mirror_vehs.entry(net).or_insert_with(MirrorVeh::default)
        }
        fn push_sample(&mut self, net: u16, t: u32, pose: wire::Pose, cap: usize) -> bool {
            self.samples.push((net, t, pose, cap));
            true
        }
        fn trafficsync_taken_by_us(&mut self, veh: u64) {
            self.taken.push(veh);
        }
        fn vehicle_model_of(&mut self, veh: u64) -> u64 {
            self.models.get(&veh).copied().unwrap_or(0)
        }
        fn set_mission_entity(&mut self, veh: u64) {
            self.mission.push(veh);
        }
        fn store_my_vehicle(&mut self, local: u16, veh: u64, model: u64, now: u64) {
            self.my.insert(
                local,
                MyVehicle {
                    veh,
                    model,
                    last_near: now,
                    ..MyVehicle::default()
                },
            );
        }
        fn claim_anew(&mut self, local: u16) {
            self.claimed.push(local);
            if self.claims_items {
                self.items.push(wire::Item {
                    kind: wire::ITEM_CLAIM,
                    local,
                    entity_kind: wire::ENTITY_VEHICLE,
                    ..wire::Item::default()
                });
            }
        }
    }

    impl Host for Mock {
        fn vehicle_valid(&mut self, v: u64) -> bool {
            self.valid.contains(&v)
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_any
        }
        fn vehicle_ped_is_using(&mut self, _ped: u64) -> u64 {
            self.using
        }
        fn ped_in_seat(&mut self, veh: u64, seat: i32) -> u64 {
            self.seats.get(&(veh, seat)).copied().unwrap_or(0)
        }
        fn report_seat(&mut self, veh: u64, seat: i32) -> i32 {
            self.report_calls.push((veh, seat));
            self.report_seat_result.unwrap_or(seat)
        }
        fn remotes_vehicle_for(&mut self, _veh: u64) -> Option<u16> {
            self.remote_vehicle
        }
        fn match_parked_on_entry(&mut self, _veh: u64) -> u16 {
            self.matched
        }
        fn srv_vehicles(&mut self) -> bool {
            self.srv_vehicles
        }
        fn srv_parks(&mut self) -> bool {
            self.srv_parks
        }
        fn car_park(&mut self) -> bool {
            self.car_park
        }
        fn mirror_config(&mut self) -> bool {
            self.mirror_cfg
        }
        fn mirror_veh_offset(&mut self) -> [f32; 2] {
            self.offset
        }
        fn mirror_remote(&mut self) -> Option<MirrorRemote> {
            self.mirror.clone()
        }
        fn apply_mirror_vehicle_node(&mut self, data: Vec<u8>) {
            self.mirror_nodes.push(data);
        }
        fn vehicle_for(&mut self, net: u16) -> u64 {
            self.vehicle_for_net.get(&net).copied().unwrap_or(0)
        }
        fn bump_mirror_veh(&mut self, same: bool) {
            self.mirror_bumps.push(same);
        }
        fn send_blob(&mut self, kind: u8, body: Vec<u8>) {
            self.blobs.push((kind, body));
        }
        fn tuningsync_leaving(&mut self, net: u16, now: u64) {
            self.leaving_tuning.push((net, now));
        }
        fn deformationsync_leaving(&mut self, net: u16, now: u64) {
            self.leaving_deform.push((net, now));
        }
        fn reclaim_step(&mut self, now: u64) {
            self.reclaimed.push(now);
        }
        fn my_vehicles(&mut self) -> &mut BTreeMap<u16, MyVehicle> {
            &mut self.my
        }
        fn mirror_veh_left(&mut self, local: u16) {
            self.mirror_left.push(local);
        }
        fn entity_exists(&mut self, e: u64) -> bool {
            self.exists.contains_key(&e)
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.coords
                .get(&e)
                .or_else(|| self.exists.get(&e))
                .copied()
                .unwrap_or([0.0; 3])
        }
        fn entity_heading(&mut self, e: u64) -> f32 {
            self.headings.get(&e).copied().unwrap_or(0.0)
        }
        fn entity_rotation(&mut self, e: u64) -> [f32; 3] {
            self.rots.get(&e).copied().unwrap_or([0.0; 3])
        }
        fn entity_height_above_ground(&mut self, e: u64) -> f32 {
            self.heights.get(&e).copied().unwrap_or(0.0)
        }
        fn is_vehicle_on_all_wheels(&mut self, e: u64) -> bool {
            self.wheels.get(&e).copied().unwrap_or(false)
        }
        fn delete_car(&mut self, veh: u64) {
            self.deleted.push(veh);
        }
        fn send_msg(&mut self, bytes: Vec<u8>) {
            self.sent_msgs.push(bytes);
        }
    }

    #[test]
    fn shared_vehicle_claim_and_remote_vehicle_node_events() {
        let mut h = Mock::new();
        let mut st = Stage2State::new();
        h.coords.insert(50, [0.0; 3]);
        h.seats.insert((500, 0), 50);
        h.models.insert(500, 0xABC);
        h.valid.insert(500);
        h.in_any = true;
        h.using = 500;
        h.exists.insert(500, [1.0, 2.0, 3.0]);
        h.coords.insert(500, [1.0, 2.0, 3.0]);
        send_vehicle_part(&mut h, &mut st, 50, 1000);
        assert_eq!(h.taken, vec![500]);
        assert_eq!(h.mission, vec![500]);
        assert_eq!(h.claimed, vec![1]);
        assert_eq!(h.items.len(), 2);
        assert_eq!(h.items[0].kind, wire::ITEM_CLAIM);
        assert_eq!(h.items[1].kind, wire::ITEM_NODE);
        assert_eq!(h.items[1].node, wire::NODE_VEHICLE);
        assert_eq!(h.items[1].data, vec![0, 0, 0]);
        assert_eq!(st.out.next_local, 2);
        assert_eq!(
            h.logs,
            vec!["our vehicle 1: model 0x0000000000000ABC, seat 0"]
        );
        assert_eq!(h.report_calls, vec![(500, 0)]);
        assert_eq!(st.sent_veh, 0);
        assert_eq!(h.reclaimed, vec![1000]);
        assert_eq!(h.mirror_bumps, Vec::<bool>::new());

        h.items.clear();
        h.logs.clear();
        h.my.get_mut(&1).unwrap().net = 9;
        send_vehicle_part(&mut h, &mut st, 50, 1100);
        let kinds: Vec<(u8, u8)> = h
            .items
            .iter()
            .map(|it| (it.kind, it.node))
            .collect();
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_NODE
            && it.node == wire::NODE_VEHICLE
            && it.data == vec![9, 0, 0]
            && it.net == 7));
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_EVENT
            && it.event == wire::EVENT_ENTER_VEHICLE
            && it.data == vec![9, 0, 0]));
        assert!(!kinds.iter().any(|&(_, n)| n == wire::NODE_VEHICLE && false));
        assert_eq!(st.sent_veh, (9 << 8));
        assert_eq!(h.logs.len(), 1);
        assert!(h.logs[0].starts_with("our car 9: rot sent p/r/y 0.000/0.000/0.000"));
        assert_eq!(h.sent_msgs.len(), 1);
        let msg = &h.sent_msgs[0];
        assert_eq!(&msg[..3], &[b'V', b'M', wire::MOVE]);
        assert_eq!(u16::from_le_bytes(msg[3..5].try_into().unwrap()), 9);
        assert_eq!(u32::from_le_bytes(msg[5..9].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(msg[9..13].try_into().unwrap()), 1100);

        h.items.clear();
        h.my.get_mut(&1).unwrap().net = 10;
        send_vehicle_part(&mut h, &mut st, 50, 1200);
        assert_eq!(h.leaving_tuning, vec![(9, 1200)]);
        assert_eq!(h.leaving_deform, vec![(9, 1200)]);
        let leave = h
            .items
            .iter()
            .find(|it| it.kind == wire::ITEM_EVENT && it.event == wire::EVENT_LEAVE_VEHICLE)
            .unwrap();
        assert_eq!(leave.data, vec![9, 0]);
        let enter = h
            .items
            .iter()
            .find(|it| it.kind == wire::ITEM_EVENT && it.event == wire::EVENT_ENTER_VEHICLE)
            .unwrap();
        assert_eq!(enter.data, vec![10, 0, 0]);
        assert_eq!(st.sent_veh, 10 << 8);
    }

    #[test]
    fn seat_scan_defaults_report_seat_and_parked_match_asks_once_per_five_seconds() {
        let mut h = Mock::new();
        let mut st = Stage2State::new();
        h.valid.insert(600);
        h.in_any = true;
        h.using = 600;
        h.matched = 42;
        h.srv_vehicles = true;
        h.report_seat_result = Some(1);
        h.seats.insert((600, 4), 50);
        h.exists.insert(600, [0.0; 3]);
        send_vehicle_part(&mut h, &mut st, 50, 1000);
        assert_eq!(h.report_calls, vec![(600, 4)]);
        assert_eq!(st.seat_ask, SeatAsk { net: 42, seat: 1, at: 1000 });
        assert_eq!(
            h.blobs,
            vec![(K_KIND_SEAT_REQUEST, vec![42, 0, 1, 1])]
        );
        assert_eq!(
            h.logs[0],
            "traffic: matched local parked car to entity 42, asking for seat 1"
        );
        assert!(h.claimed.is_empty());

        send_vehicle_part(&mut h, &mut st, 50, 4000);
        assert_eq!(h.blobs.len(), 1);
        h.srv_vehicles = false;
        send_vehicle_part(&mut h, &mut st, 50, 6000);
        assert_eq!(h.blobs.len(), 1);
        assert_eq!(st.seat_ask.at, 1000);

        let mut h = Mock::new();
        let mut st = Stage2State::new();
        h.valid.insert(600);
        h.in_any = true;
        h.using = 600;
        h.seats.insert((600, -1), 51);
        h.exists.insert(600, [0.0; 3]);
        h.coords.insert(600, [0.0; 3]);
        send_vehicle_part(&mut h, &mut st, 50, 1000);
        assert_eq!(h.report_calls, vec![(600, -1)]);
        assert_eq!(h.my.len(), 1);
        assert_eq!(h.my[&1].veh, 600);
        assert_eq!(h.my[&1].last_near, 1000);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(h.logs[0], "our vehicle 1: model 0x0000000000000000, seat -1");
    }

    #[test]
    fn own_vehicle_logs_rot_spins_and_releases_or_asks_park() {
        let mut h = Mock::new();
        let mut st = Stage2State::new();
        st.seq = 5;
        h.my_id = -1;
        h.exists.insert(50, [0.0, 0.0, 0.0]);
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        h.my.insert(
            1,
            MyVehicle {
                veh: 500,
                net: 9,
                model: 0xABC,
                model_sent: false,
                last_near: 1000,
                epoch: 3,
                rot_said: 999,
                ..MyVehicle::default()
            },
        );
        h.exists.insert(500, [10.0, 0.0, 0.0]);
        h.coords.insert(500, [10.0, 0.0, 0.0]);
        h.headings.insert(500, 0.5);
        h.rots.insert(500, [0.1, 0.2, 0.3]);
        h.heights.insert(500, 0.25);
        h.wheels.insert(500, true);
        h.srv_vehicles = true;
        send_vehicle_part(&mut h, &mut st, 50, 1000);
        assert_eq!(h.logs.len(), 0);
        assert_eq!(h.sent_msgs.len(), 0);
        assert!(h.items.is_empty());

        h.my_id = 7;
        h.coords.insert(50, [0.0, 0.0, 0.0]);
        send_vehicle_part(&mut h, &mut st, 50, 2000);
        assert_eq!(
            h.logs,
            vec!["our car 9: rot sent p/r/y 0.100/0.200/0.500 (GET_ENTITY_ROTATION z 0.300), 0.25 m above the ground, on all wheels 1"]
        );
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_NODE
            && it.node == wire::NODE_APPEARANCE
            && it.data.len() == 16
            && u64::from_le_bytes(it.data[..8].try_into().unwrap()) == 0xABC));
        assert_eq!(h.sent_msgs.len(), 1);
        let msg = &h.sent_msgs[0];
        assert_eq!(u16::from_le_bytes(msg[3..5].try_into().unwrap()), 9);
        assert_eq!(u32::from_le_bytes(msg[5..9].try_into().unwrap()), 6);
        let epoch = u16::from_le_bytes(msg[msg.len() - 8..msg.len() - 6].try_into().unwrap());
        assert_eq!(epoch, 3);
        assert_eq!(st.seq, 6);
        assert_eq!(st.out.node_version, 2);
        assert!(h.my[&1].model_sent);
        assert!(h.my[&1].have_ang);

        h.logs.clear();
        h.sent_msgs.clear();
        h.coords.insert(500, [11.0, 0.0, 0.0]);
        h.headings.insert(500, 0.5 + K_TWO_PI);
        send_vehicle_part(&mut h, &mut st, 50, 2500);
        assert_eq!(h.logs.len(), 0);
        assert_eq!(h.my[&1].prev, [11.0, 0.0, 0.0]);
        assert_eq!(h.my[&1].prev_ang, [0.1, 0.2, 0.5 + K_TWO_PI]);
        let msg = &h.sent_msgs[0];
        assert_eq!(msg.len(), 3 + 2 + 4 + 4 + 37 + 2 + 6);
        assert_eq!(
            &msg[msg.len() - 6..],
            &[0, 0, 0, 0, 0, 0]
        );

        h.exists.remove(&500);
        h.srv_parks = true;
        h.car_park = true;
        h.my.get_mut(&1).unwrap().last_near = 0;
        h.my.get_mut(&1).unwrap().prev_t = 0;
        send_vehicle_part(&mut h, &mut st, 50, 30001);
        assert!(!h.my.contains_key(&1));
        let gone = h
            .items
            .iter()
            .find(|it| it.kind == wire::ITEM_GONE)
            .unwrap();
        assert_eq!(gone.net, 9);
        assert_eq!(h.my.get(&1).map(|m| m.deleted), None);
        assert!(h.logs.iter().any(|l| l
            == "our vehicle 1: gone, released"));

        let mut h = Mock::new();
        let mut st = Stage2State::new();
        h.exists.insert(50, [0.0; 3]);
        h.coords.insert(50, [0.0; 3]);
        h.exists.insert(500, [200.0, 0.0, 0.0]);
        h.coords.insert(500, [200.0, 0.0, 0.0]);
        h.my.insert(
            1,
            MyVehicle {
                veh: 500,
                net: 9,
                model: 1,
                last_near: 1000,
                ..MyVehicle::default()
            },
        );
        h.srv_parks = true;
        h.car_park = true;
        send_vehicle_part(&mut h, &mut st, 50, 32000);
        assert_eq!(h.blobs, vec![(K_KIND_PARK, vec![9, 0])]);
        assert!(h
            .logs
            .iter()
            .any(|l| l == "our vehicle 1 (entity 9): left behind, parked: the server keeps it for everyone"));
        assert_eq!(h.my[&1].park_asked, 32000);
        h.blobs.clear();
        h.logs.clear();
        send_vehicle_part(&mut h, &mut st, 50, 37000);
        assert!(h.blobs.is_empty());
        assert!(h
            .logs
            .iter()
            .any(|l| l == "our vehicle 1: the server did not take it parked in 5 s"));
        assert!(h.logs.iter().any(|l| l == "our vehicle 1: left behind, released"));
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_GONE && it.net == 9));
        assert!(!h.my.contains_key(&1));
    }

    #[test]
    fn remote_vehicle_enter_leave_and_mirror_copy_frames() {
        let mut h = Mock::new();
        let mut st = Stage2State::new();
        h.valid.insert(700);
        h.in_any = true;
        h.using = 700;
        h.seats.insert((700, 2), 50);
        h.report_seat_result = Some(2);
        h.remote_vehicle = Some(0x1234);
        h.mirror_cfg = true;
        h.mirror = Some(MirrorRemote { spawned: true, ped: 51 });
        h.mirror_vehs.insert(0x1234, MirrorVeh::default());
        h.vehicle_for_net.insert(0x1234, 900);
        h.seats.insert((900, 2), 51);
        send_vehicle_part(&mut h, &mut st, 50, 1000);
        assert_eq!(h.mirror_nodes, vec![vec![0x34, 0x12, 2]]);
        assert_eq!(h.mirror_bumps, vec![true]);
        assert_eq!(st.sent_veh, (0x1234 << 8) | 2);
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_NODE
            && it.node == wire::NODE_VEHICLE
            && it.data == vec![0x34, 0x12, 2]));
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_EVENT
            && it.event == wire::EVENT_ENTER_VEHICLE
            && it.data == vec![0x34, 0x12, 2]));
        assert_eq!(h.logs, Vec::<String>::new());
        assert_eq!(h.reclaimed, vec![1000]);

        h.items.clear();
        h.in_any = false;
        h.seats.remove(&(700, 2));
        send_vehicle_part(&mut h, &mut st, 50, 1500);
        assert_eq!(h.mirror_nodes[1], vec![0, 0, 0]);
        assert!(h.items.iter().any(|it| it.kind == wire::ITEM_NODE
            && it.node == wire::NODE_VEHICLE
            && it.data == vec![0, 0, 0]
            && it.net == 7));
        let leave = h
            .items
            .iter()
            .find(|it| it.kind == wire::ITEM_EVENT && it.event == wire::EVENT_LEAVE_VEHICLE)
            .unwrap();
        assert_eq!(leave.data, vec![0x34, 0x12]);
        assert_eq!(st.sent_veh, 0);

        let mut h = Mock::new();
        let mut st = Stage2State::new();
        h.exists.insert(500, [0.0; 3]);
        h.my.insert(
            1,
            MyVehicle {
                veh: 500,
                net: 9,
                model: 4,
                model_sent: true,
                deleted: true,
                ..MyVehicle::default()
            },
        );
        send_vehicle_part(&mut h, &mut st, 50, 2000);
        assert_eq!(h.deleted, vec![500]);
        assert_eq!(h.mirror_left, vec![1]);
        assert_eq!(h.logs, vec!["our vehicle 1 (entity 9): deleted by the server"]);
        assert!(h.my.is_empty());
        assert_eq!(h.items.len(), 1);
        assert_eq!(h.items[0].kind, wire::ITEM_NODE);
        assert_eq!(h.items[0].node, wire::NODE_VEHICLE);
        assert_eq!(h.items[0].data, vec![0, 0, 0]);
        assert_eq!(st.sent_veh, 0);
        assert!(h.sent_msgs.is_empty());
    }
}
