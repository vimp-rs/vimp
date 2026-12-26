use crate::push_stage;

pub fn ask_control<H: push_stage::Host>(host: &mut H, state: &mut push_stage::PushStage, net: i32) {
    push_stage::ask_control(host, state, net);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::push_stage::{MyVehicle, PushRemote};
    use crate::wire::ENTITY_VEHICLE;
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        pushes: bool,
        rams: bool,
        srv_vehicles: bool,
        my_id: i32,
        me_ped: u64,
        now: u64,
        seats: BTreeMap<(u64, i32), u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        exists: BTreeSet<u64>,
        remotes: BTreeMap<u16, PushRemote>,
        infos: BTreeMap<u16, crate::vehicle_owner::VehInfo>,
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
                seats: BTreeMap::new(),
                coords: BTreeMap::new(),
                exists: BTreeSet::new(),
                remotes: BTreeMap::new(),
                infos: BTreeMap::new(),
                blobs: Vec::new(),
                remote_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl push_stage::Host for Mock {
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
            false
        }
        fn vehicle_ped_is_using(&mut self, _ped: u64) -> u64 {
            0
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
            None
        }
        fn remote(&mut self, net: u16) -> Option<PushRemote> {
            self.remote_calls.push(net);
            self.remotes.get(&net).cloned()
        }
        fn remotes(&mut self) -> Vec<(u16, PushRemote)> {
            self.remotes.iter().map(|(k, v)| (*k, v.clone())).collect()
        }
        fn my_vehicles(&mut self) -> Vec<MyVehicle> {
            Vec::new()
        }
        fn veh_info(&mut self, net: u16) -> Option<crate::vehicle_owner::VehInfo> {
            self.infos.get(&net).cloned()
        }
        fn is_entity_touching(&mut self, _a: u64, _b: u64) -> bool {
            false
        }
        fn clear_area(&mut self, _at: [f32; 3], _radius: f32) -> bool {
            true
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

    fn info(owner: u16, epoch: u16, wheel: bool) -> crate::vehicle_owner::VehInfo {
        let mut seats = BTreeMap::new();
        if wheel {
            seats.insert(-1, 9);
        }
        crate::vehicle_owner::VehInfo {
            owner,
            epoch,
            seats,
        }
    }

    #[test]
    fn ask_control_gates_before_touching_the_remote_table() {
        let mut h = Mock::new();
        let mut st = push_stage::PushStage::default();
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
    }

    #[test]
    fn ask_control_sends_push_blob_and_logs_up_to_thirty_asks() {
        let mut h = Mock::new();
        h.now = 30000;
        h.me_ped = 1;
        h.coords.insert(40, [3.0, 4.0, 0.0]);
        h.remotes.insert(
            5,
            PushRemote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: 40,
                veh_net: 0,
                first_seen: 0,
            },
        );
        h.exists.insert(40);
        h.infos.insert(5, info(0, 2, false));
        let mut st = push_stage::PushStage::default();
        ask_control(&mut h, &mut st, 5);
        assert_eq!(h.blobs, vec![(60u8, vec![5u8, 0u8])]);
        assert_eq!(st.control_asker.asks, 1);
        assert_eq!(
            h.logs,
            vec!["push: a script asked for vehicle 5 (owner server epoch 2): asked the server for it (1 so far)"]
        );

        h.logs.clear();
        h.now = 31000;
        st.control_asker.asks = 30;
        h.infos.remove(&5);
        h.srv_vehicles = true;
        ask_control(&mut h, &mut st, 5);
        assert_eq!(h.blobs.len(), 2);
        assert_eq!(st.control_asker.asks, 31);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn ask_control_skips_occupied_or_missing_vehicles() {
        let mut h = Mock::new();
        h.coords.insert(40, [3.0, 4.0, 0.0]);
        h.remotes.insert(
            5,
            PushRemote {
                kind: ENTITY_VEHICLE,
                spawned: true,
                ped: 40,
                veh_net: 0,
                first_seen: 0,
            },
        );
        let mut st = push_stage::PushStage::default();
        ask_control(&mut h, &mut st, 5);
        assert!(h.blobs.is_empty());
        h.exists.insert(40);
        h.seats.insert((40, -1), 77);
        ask_control(&mut h, &mut st, 5);
        assert!(h.blobs.is_empty());
        assert_eq!(st.control_asker.asks, 0);
    }
}
