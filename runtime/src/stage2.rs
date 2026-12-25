use crate::anim;
use crate::wire;
use std::collections::BTreeMap;

pub const K_MIRROR_VEH_BASE: u16 = 0xFF00;
pub const K_F_VEHICLE: u8 = 1 << 5;
pub const K_MIRROR_NAME: &str = "mirror (car)";
pub const K_WEAPON_COST: f32 = 60.0;

pub fn mirror_veh_net(local: u16) -> u16 {
    K_MIRROR_VEH_BASE | (local & 0xFF)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirrorVeh {
    pub exists: bool,
    pub first_seen: u64,
    pub name: String,
    pub kind: u8,
    pub model: u64,
    pub have_info: bool,
    pub local_clock: bool,
    pub last_seen: u64,
    pub sample_count: u32,
    pub last_sample_t: u32,
    pub last_sample_pos: [f32; 3],
}

impl Default for MirrorVeh {
    fn default() -> Self {
        MirrorVeh {
            exists: false,
            first_seen: 0,
            name: String::new(),
            kind: 0,
            model: 0,
            have_info: false,
            local_clock: false,
            last_seen: 0,
            sample_count: 0,
            last_sample_t: 0,
            last_sample_pos: [0.0; 3],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MyVehicleShare {
    pub veh: u64,
    pub model: u64,
    pub last_near: u64,
    pub net: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutState {
    pub node_version: u16,
    pub controls_version: BTreeMap<u16, u16>,
    pub next_local: u16,
}

impl OutState {
    pub fn new() -> OutState {
        OutState {
            node_version: 0,
            controls_version: BTreeMap::new(),
            next_local: 1,
        }
    }
}

pub trait Host {
    fn me_valid(&mut self, me: u64) -> bool;
    fn current_ped_weapon(&mut self, me: u64) -> Option<u32>;
    fn final_cam_coord(&mut self) -> [f32; 3];
    fn final_cam_rot(&mut self) -> [f32; 3];
    fn push_item(&mut self, item: wire::Item);
    fn my_id(&mut self) -> i32;
    fn shared_now(&mut self, now: u64) -> u32;
    fn log(&mut self, line: String);
    fn mirror_veh(&mut self, net: u16) -> &mut MirrorVeh;
    fn push_sample(&mut self, net: u16, t: u32, pose: wire::Pose, cap: usize) -> bool;
    fn trafficsync_taken_by_us(&mut self, veh: u64);
    fn vehicle_model_of(&mut self, veh: u64) -> u64;
    fn set_mission_entity(&mut self, veh: u64);
    fn store_my_vehicle(&mut self, local: u16, veh: u64, model: u64, now: u64);
    fn claim_anew(&mut self, local: u16);
}

pub fn read_current_weapon<H: Host>(host: &mut H, me: u64) -> Option<u32> {
    if !host.me_valid(me) {
        return None;
    }
    host.current_ped_weapon(me)
}

pub fn current_weapon<H: Host>(host: &mut H, me: u64) -> u64 {
    u64::from(read_current_weapon(host, me).unwrap_or(0))
}

pub fn aim_point<H: Host>(host: &mut H) -> [f32; 3] {
    let cam = host.final_cam_coord();
    let rot = host.final_cam_rot();
    let yaw = rot[2];
    let pitch = rot[0];
    [
        cam[0] - yaw.sin() * pitch.cos() * K_WEAPON_COST,
        cam[1] + yaw.cos() * pitch.cos() * K_WEAPON_COST,
        cam[2] + pitch.sin() * K_WEAPON_COST,
    ]
}

pub fn push_node<H: Host>(host: &mut H, st: &mut OutState, net: u16, node: u8, data: Vec<u8>) {
    st.node_version = st.node_version.wrapping_add(1);
    host.push_item(wire::Item {
        kind: wire::ITEM_NODE,
        net,
        node,
        version: st.node_version,
        data,
        ..wire::Item::default()
    });
}

pub fn push_controls<H: Host>(host: &mut H, st: &mut OutState, net: u16, data: Vec<u8>) {
    let v = st.controls_version.entry(net).or_insert(0);
    *v = v.wrapping_add(1);
    let version = *v;
    host.push_item(wire::Item {
        kind: wire::ITEM_NODE,
        net,
        node: anim::NODE_CONTROLS,
        version,
        data,
        ..wire::Item::default()
    });
}

pub fn push_event<H: Host>(host: &mut H, event: u8, data: Vec<u8>, now: u64) {
    let net = host.my_id() as u16;
    let t = host.shared_now(now);
    host.push_item(wire::Item {
        kind: wire::ITEM_EVENT,
        net,
        t,
        event,
        data,
        ..wire::Item::default()
    });
}

pub fn vehicle_data(net: u16, seat: i32) -> Vec<u8> {
    vec![
        (net & 0xFF) as u8,
        (net >> 8) as u8,
        seat as i8 as u8,
    ]
}

pub fn feed_mirror_vehicle<H: Host>(
    host: &mut H,
    local: u16,
    model: u64,
    mut pose: wire::Pose,
    now: u64,
    offset: [f32; 2],
) {
    let net = mirror_veh_net(local);
    let first = {
        let rm = host.mirror_veh(net);
        if !rm.exists {
            rm.exists = true;
            rm.first_seen = now;
            rm.name = K_MIRROR_NAME.to_string();
            rm.kind = wire::ENTITY_VEHICLE;
            rm.model = model;
            rm.have_info = true;
            rm.local_clock = true;
            true
        } else {
            false
        }
    };
    if first {
        host.log(format!(
            "mirror: a copy of our vehicle {}, {:.1} {:.1} m aside",
            local, offset[0], offset[1]
        ));
    }
    pose.pos[0] += offset[0];
    pose.pos[1] += offset[1];
    let t = now as u32;
    host.push_sample(net, t, pose.clone(), 200);
    let rm = host.mirror_veh(net);
    rm.last_seen = now;
    rm.sample_count += 1;
    rm.last_sample_t = t;
    rm.last_sample_pos = pose.pos;
}

pub fn share_vehicle<H: Host>(
    host: &mut H,
    st: &mut OutState,
    veh: u64,
    now: u64,
    connected: bool,
) -> u16 {
    host.trafficsync_taken_by_us(veh);
    let local = st.next_local;
    st.next_local = st.next_local % 250 + 1;
    let model = host.vehicle_model_of(veh);
    host.store_my_vehicle(local, veh, model, now);
    host.set_mission_entity(veh);
    if connected {
        host.claim_anew(local);
    }
    local
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        me_valid: bool,
        weapon_ok: Option<u32>,
        cam: [f32; 3],
        rot: [f32; 3],
        items: Vec<wire::Item>,
        my_id: i32,
        shared_shift: u32,
        logs: Vec<String>,
        mirror: BTreeMap<u16, MirrorVeh>,
        samples: Vec<(u16, u32, wire::Pose, usize)>,
        taken: Vec<u64>,
        models: BTreeMap<u64, u64>,
        mission: Vec<u64>,
        stored: Vec<(u16, u64, u64, u64)>,
        claimed: Vec<u16>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                me_valid: true,
                weapon_ok: Some(0x1A2B),
                cam: [1.0, 2.0, 3.0],
                rot: [0.0, 0.0, 0.0],
                items: Vec::new(),
                my_id: 7,
                shared_shift: 0,
                logs: Vec::new(),
                mirror: BTreeMap::new(),
                samples: Vec::new(),
                taken: Vec::new(),
                models: BTreeMap::new(),
                mission: Vec::new(),
                stored: Vec::new(),
                claimed: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn me_valid(&mut self, _me: u64) -> bool {
            self.me_valid
        }
        fn current_ped_weapon(&mut self, _me: u64) -> Option<u32> {
            self.weapon_ok
        }
        fn final_cam_coord(&mut self) -> [f32; 3] {
            self.cam
        }
        fn final_cam_rot(&mut self) -> [f32; 3] {
            self.rot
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
            self.mirror.entry(net).or_insert_with(MirrorVeh::default)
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
            self.stored.push((local, veh, model, now));
        }
        fn claim_anew(&mut self, local: u16) {
            self.claimed.push(local);
        }
    }

    #[test]
    fn mirror_net_uses_high_byte_and_low_local_byte() {
        assert_eq!(mirror_veh_net(1), 0xFF01);
        assert_eq!(mirror_veh_net(255), 0xFFFF);
        assert_eq!(mirror_veh_net(250), 0xFFFA);
    }

    #[test]
    fn current_weapon_requires_valid_ped_and_reports_none_on_failure() {
        let mut h = Mock::new();
        assert_eq!(read_current_weapon(&mut h, 50), Some(0x1A2B));
        assert_eq!(current_weapon(&mut h, 50), 0x1A2B);
        h.me_valid = false;
        assert_eq!(read_current_weapon(&mut h, 50), None);
        assert_eq!(current_weapon(&mut h, 50), 0);
        h.me_valid = true;
        h.weapon_ok = None;
        assert_eq!(read_current_weapon(&mut h, 50), None);
        assert_eq!(current_weapon(&mut h, 50), 0);
    }

    #[test]
    fn aim_point_projects_sixty_metres_along_camera_axes() {
        let mut h = Mock::new();
        assert_eq!(aim_point(&mut h), [1.0, 62.0, 3.0]);
        h.rot = [0.0, 0.0, std::f32::consts::FRAC_PI_2];
        let p = aim_point(&mut h);
        assert!((p[0] - (-59.0)).abs() < 1e-3);
        assert!((p[1] - 2.0).abs() < 1e-3);
        assert!((p[2] - 3.0).abs() < 1e-3);
        h.rot = [std::f32::consts::FRAC_PI_2, 0.0, 0.0];
        let p = aim_point(&mut h);
        assert!((p[0] - 1.0).abs() < 1e-3);
        assert!((p[1] - 2.0).abs() < 1e-3);
        assert!((p[2] - 63.0).abs() < 1e-3);
    }

    #[test]
    fn push_node_controls_and_event_match_wire_items() {
        let mut h = Mock::new();
        let mut st = OutState::new();
        assert_eq!(st.next_local, 1);
        push_node(&mut h, &mut st, 12, wire::NODE_VEHICLE, vec![1, 2, 3]);
        push_node(&mut h, &mut st, 12, wire::NODE_APPEARANCE, vec![4]);
        push_controls(&mut h, &mut st, 12, vec![9]);
        push_controls(&mut h, &mut st, 12, vec![8]);
        push_controls(&mut h, &mut st, 13, vec![7]);
        push_event(&mut h, wire::EVENT_SHOOT, vec![5, 6], 1000);
        assert_eq!(h.items.len(), 6);
        assert_eq!(h.items[0].kind, wire::ITEM_NODE);
        assert_eq!(h.items[0].net, 12);
        assert_eq!(h.items[0].node, wire::NODE_VEHICLE);
        assert_eq!(h.items[0].version, 1);
        assert_eq!(h.items[1].version, 2);
        assert_eq!(h.items[2].node, anim::NODE_CONTROLS);
        assert_eq!(h.items[2].version, 1);
        assert_eq!(h.items[3].version, 2);
        assert_eq!(h.items[4].version, 1);
        assert_eq!(h.items[5].kind, wire::ITEM_EVENT);
        assert_eq!(h.items[5].net, 7);
        assert_eq!(h.items[5].t, 1000);
        assert_eq!(h.items[5].event, wire::EVENT_SHOOT);
        assert_eq!(h.items[5].data, vec![5, 6]);
        h.shared_shift = 5;
        push_event(&mut h, wire::EVENT_ENTER_VEHICLE, vec![1], 1000);
        assert_eq!(h.items[6].t, 1005);
        st.node_version = u16::MAX;
        push_node(&mut h, &mut st, 12, wire::NODE_HEALTH, vec![]);
        assert_eq!(st.node_version, 0);
        assert_eq!(h.items[7].version, 0);
        st.controls_version.insert(12, u16::MAX);
        push_controls(&mut h, &mut st, 12, vec![]);
        assert_eq!(st.controls_version[&12], 0);
    }

    #[test]
    fn vehicle_data_encodes_net_little_endian_and_signed_seat() {
        assert_eq!(vehicle_data(0x1234, 0), vec![0x34, 0x12, 0]);
        assert_eq!(vehicle_data(0x00FF, -2), vec![0xFF, 0x00, 0xFE]);
        assert_eq!(vehicle_data(1, 14), vec![1, 0, 14]);
    }

    #[test]
    fn feed_mirror_vehicle_initialises_once_and_offsets_pose() {
        let mut h = Mock::new();
        let mut pose = wire::Pose::default();
        pose.pos = [10.0, 20.0, 30.0];
        feed_mirror_vehicle(&mut h, 3, 0xABC, pose.clone(), 5000, [5.0, -1.0]);
        assert_eq!(
            h.logs,
            vec!["mirror: a copy of our vehicle 3, 5.0 -1.0 m aside"]
        );
        let net = 0xFF03;
        let rm = &h.mirror[&net];
        assert!(rm.exists);
        assert_eq!(rm.first_seen, 5000);
        assert_eq!(rm.name, "mirror (car)");
        assert_eq!(rm.kind, wire::ENTITY_VEHICLE);
        assert_eq!(rm.model, 0xABC);
        assert!(rm.have_info);
        assert!(rm.local_clock);
        assert_eq!(rm.last_seen, 5000);
        assert_eq!(rm.sample_count, 1);
        assert_eq!(rm.last_sample_t, 5000);
        assert_eq!(rm.last_sample_pos, [15.0, 19.0, 30.0]);
        assert_eq!(h.samples.len(), 1);
        assert_eq!(h.samples[0].0, net);
        assert_eq!(h.samples[0].1, 5000);
        assert_eq!(h.samples[0].2.pos, [15.0, 19.0, 30.0]);
        assert_eq!(h.samples[0].3, 200);

        feed_mirror_vehicle(&mut h, 3, 0xABC, pose, 5100, [5.0, -1.0]);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(h.mirror[&net].sample_count, 2);
        assert_eq!(h.mirror[&net].last_seen, 5100);
    }

    #[test]
    fn share_vehicle_wraps_local_range_marks_mission_and_claims_when_connected() {
        let mut h = Mock::new();
        h.models.insert(500, 0xDEAD);
        let mut st = OutState::new();
        st.next_local = 1;
        assert_eq!(share_vehicle(&mut h, &mut st, 500, 100, true), 1);
        assert_eq!(st.next_local, 2);
        assert_eq!(h.taken, vec![500]);
        assert_eq!(h.stored, vec![(1, 500, 0xDEAD, 100)]);
        assert_eq!(h.mission, vec![500]);
        assert_eq!(h.claimed, vec![1]);

        st.next_local = 250;
        assert_eq!(share_vehicle(&mut h, &mut st, 501, 200, false), 250);
        assert_eq!(st.next_local, 1);
        assert_eq!(h.claimed, vec![1]);

        st.next_local = 3;
        assert_eq!(share_vehicle(&mut h, &mut st, 502, 300, false), 3);
        assert_eq!(st.next_local, 4);
        assert_eq!(h.stored.len(), 3);
    }
}
