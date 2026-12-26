use crate::stage2_combat::{self, CombatState};
use crate::stage2_vehicle::{self, Stage2State};

pub trait Host: stage2_vehicle::Host + stage2_combat::Host {}

pub fn tick_stage2<H: Host>(
    host: &mut H,
    st: &mut Stage2State,
    combat: &mut CombatState,
    me: u64,
    now: u64,
) {
    stage2_vehicle::send_vehicle_part(host, st, me, now);
    stage2_combat::send_combat_part(host, &mut st.out, combat, me, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage2::{self, MirrorVeh, OutState};
    use crate::stage2_combat::{MirrorCombat, MirrorCombatStats};
    use crate::stage2_vehicle::{MirrorRemote, MyVehicle};
    use crate::syncreport;
    use crate::wire;
    use std::collections::BTreeMap;

    struct Mock {
        my_id: i32,
        me_valid: bool,
        ped_alive: bool,
        weapon: Option<u32>,
        health: i32,
        shooting: bool,
        mirror_cfg: bool,
        mirror_remote: Option<MirrorRemote>,
        items: Vec<wire::Item>,
        logs: Vec<String>,
        mirror_vehs: BTreeMap<u16, MirrorVeh>,
        my: BTreeMap<u16, MyVehicle>,
        mirror_combat: MirrorCombat,
        mirror_stats: MirrorCombatStats,
        held: u64,
        sync_out: syncreport::FrameOut,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                my_id: 7,
                me_valid: true,
                ped_alive: true,
                weapon: Some(0),
                health: 100,
                shooting: false,
                mirror_cfg: false,
                mirror_remote: None,
                items: Vec::new(),
                logs: Vec::new(),
                mirror_vehs: BTreeMap::new(),
                my: BTreeMap::new(),
                mirror_combat: MirrorCombat::default(),
                mirror_stats: MirrorCombatStats::default(),
                held: 0,
                sync_out: syncreport::FrameOut::default(),
            }
        }
    }

    impl stage2::Host for Mock {
        fn me_valid(&mut self, _me: u64) -> bool {
            self.me_valid
        }
        fn current_ped_weapon(&mut self, _me: u64) -> Option<u32> {
            self.weapon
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
            now as u32
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn mirror_veh(&mut self, net: u16) -> &mut MirrorVeh {
            self.mirror_vehs.entry(net).or_insert_with(MirrorVeh::default)
        }
        fn push_sample(&mut self, _net: u16, _t: u32, _pose: wire::Pose, _cap: usize) -> bool {
            true
        }
        fn trafficsync_taken_by_us(&mut self, _veh: u64) {}
        fn vehicle_model_of(&mut self, _veh: u64) -> u64 {
            0
        }
        fn set_mission_entity(&mut self, _veh: u64) {}
        fn store_my_vehicle(&mut self, _local: u16, _veh: u64, _model: u64, _now: u64) {}
        fn claim_anew(&mut self, _local: u16) {}
    }

    impl stage2_vehicle::Host for Mock {
        fn vehicle_valid(&mut self, _v: u64) -> bool {
            false
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            false
        }
        fn vehicle_ped_is_using(&mut self, _ped: u64) -> u64 {
            0
        }
        fn ped_in_seat(&mut self, _veh: u64, _seat: i32) -> u64 {
            0
        }
        fn report_seat(&mut self, _veh: u64, seat: i32) -> i32 {
            seat
        }
        fn remotes_vehicle_for(&mut self, _veh: u64) -> Option<u16> {
            None
        }
        fn match_parked_on_entry(&mut self, _veh: u64) -> u16 {
            0
        }
        fn srv_vehicles(&mut self) -> bool {
            false
        }
        fn srv_parks(&mut self) -> bool {
            false
        }
        fn car_park(&mut self) -> bool {
            false
        }
        fn mirror_config(&mut self) -> bool {
            self.mirror_cfg
        }
        fn mirror_veh_offset(&mut self) -> [f32; 2] {
            [0.0; 2]
        }
        fn mirror_remote(&mut self) -> Option<MirrorRemote> {
            self.mirror_remote.clone()
        }
        fn apply_mirror_vehicle_node(&mut self, _data: Vec<u8>) {}
        fn vehicle_for(&mut self, _net: u16) -> u64 {
            0
        }
        fn bump_mirror_veh(&mut self, _same: bool) {}
        fn send_blob(&mut self, _kind: u8, _body: Vec<u8>) {}
        fn tuningsync_leaving(&mut self, _net: u16, _now: u64) {}
        fn deformationsync_leaving(&mut self, _net: u16, _now: u64) {}
        fn reclaim_step(&mut self, _now: u64) {}
        fn my_vehicles(&mut self) -> &mut BTreeMap<u16, MyVehicle> {
            &mut self.my
        }
        fn mirror_veh_left(&mut self, _local: u16) {}
        fn entity_exists(&mut self, _e: u64) -> bool {
            false
        }
        fn entity_coords(&mut self, _e: u64) -> [f32; 3] {
            [0.0; 3]
        }
        fn entity_heading(&mut self, _e: u64) -> f32 {
            0.0
        }
        fn entity_rotation(&mut self, _e: u64) -> [f32; 3] {
            [0.0; 3]
        }
        fn entity_height_above_ground(&mut self, _e: u64) -> f32 {
            0.0
        }
        fn is_vehicle_on_all_wheels(&mut self, _e: u64) -> bool {
            false
        }
        fn delete_car(&mut self, _veh: u64) {}
        fn send_msg(&mut self, _bytes: Vec<u8>) {}
    }

    impl stage2_combat::Host for Mock {
        fn entity_dead(&mut self, _me: u64) -> bool {
            !self.ped_alive
        }
        fn entity_health(&mut self, _me: u64) -> i32 {
            self.health
        }
        fn ped_shooting(&mut self, _me: u64) -> bool {
            self.shooting
        }
        fn wsync_sendable(&mut self, _me: u64, raw: u32, _now: u64) -> u64 {
            u64::from(raw)
        }
        fn player_index(&mut self) -> i32 {
            0
        }
        fn player_free_aiming(&mut self, _player: i32) -> bool {
            false
        }
        fn binoculars_up(&mut self, _me: u64, _weapon: u64) -> bool {
            false
        }
        fn aim_every_ms(&mut self) -> f64 {
            100.0
        }
        fn set_held_item(&mut self, item: u64) {
            self.held = item;
        }
        fn mirror_present(&mut self) -> bool {
            self.mirror_cfg && self.mirror_remote.is_some()
        }
        fn mirror_combat(&mut self) -> &mut MirrorCombat {
            &mut self.mirror_combat
        }
        fn mirror_stats(&mut self) -> &mut MirrorCombatStats {
            &mut self.mirror_stats
        }
        fn syncrep_frame(
            &mut self,
            _now: u64,
            _connected: bool,
            _shots: syncreport::OwnShots,
            _aim_blips: u32,
        ) -> syncreport::FrameOut {
            self.sync_out.clone()
        }
        fn send_blob(&mut self, _kind: u8, _body: Vec<u8>) {}
    }

    impl Host for Mock {}

    #[test]
    fn vehicle_then_combat_share_one_output_version_sequence() {
        let mut h = Mock::new();
        let mut st = Stage2State::new();
        let mut combat = CombatState::default();
        tick_stage2(&mut h, &mut st, &mut combat, 50, 1000);
        let nodes: Vec<(u8, u16, u16)> = h
            .items
            .iter()
            .filter(|it| it.kind == wire::ITEM_NODE)
            .map(|it| (it.node, it.net, it.version))
            .collect();
        assert_eq!(
            nodes,
            vec![
                (wire::NODE_VEHICLE, 7, 1),
                (wire::NODE_WEAPON, 7, 2),
                (wire::NODE_HEALTH, 7, 3),
            ]
        );
        assert_eq!(st.out, OutState { node_version: 3, ..OutState::new() });
        assert_eq!(st.sent_veh, 0);
        assert_eq!(combat.sent_health, 100);
        assert!(h.held == 0);
        assert!(h
            .logs
            .iter()
            .any(|l| l == "our weapon 0x0000000000000000"));
    }

    #[test]
    fn disconnected_ped_skips_all_nodes_and_leaves_versions_untouched() {
        let mut h = Mock::new();
        h.my_id = -1;
        h.weapon = None;
        let mut st = Stage2State::new();
        let mut combat = CombatState::default();
        tick_stage2(&mut h, &mut st, &mut combat, 50, 1000);
        assert!(h.items.is_empty());
        assert_eq!(st.out.node_version, 0);
        assert_eq!(st.sent_veh, -1);
        assert_eq!(combat.sent_health, i32::MIN);
    }
}
