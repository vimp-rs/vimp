use crate::vehicle_owner::VehInfo;
use crate::wire;
use std::collections::BTreeMap;

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn set_invincible(&mut self, entity: u64, invincible: bool);
    fn set_collision(&mut self, entity: u64);
    fn trafficsync_on_owner(&mut self, net: u16, owner: u16) -> bool;
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrantRemote {
    pub kind: u8,
    pub left: bool,
    pub stale: bool,
    pub spawned: bool,
    pub car_placed: bool,
    pub ped: u64,
    pub model: u64,
    pub spawned_model: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrantMyVehicle {
    pub veh: u64,
    pub net: u16,
    pub model: u64,
    pub model_sent: bool,
    pub last_near: u64,
    pub epoch: u16,
    pub handed: bool,
}

#[derive(Clone, Debug)]
pub struct GrantState {
    pub deferred: BTreeMap<u16, u16>,
    pub next_local: u16,
    pub my_vehicles: BTreeMap<u16, GrantMyVehicle>,
    pub remotes: BTreeMap<u16, GrantRemote>,
    pub veh_info: BTreeMap<u16, VehInfo>,
}

impl Default for GrantState {
    fn default() -> Self {
        GrantState {
            deferred: BTreeMap::new(),
            next_local: 1,
            my_vehicles: BTreeMap::new(),
            remotes: BTreeMap::new(),
            veh_info: BTreeMap::new(),
        }
    }
}

pub fn ready_vehicle_copy<H: Host>(host: &mut H, rm: &GrantRemote) -> bool {
    rm.kind == wire::ENTITY_VEHICLE
        && !rm.left
        && !rm.stale
        && rm.spawned
        && rm.car_placed
        && host.entity_exists(rm.ped)
}

pub fn promote_vehicle_copy<H: Host>(
    host: &mut H,
    st: &mut GrantState,
    net: u16,
    epoch: u16,
    now: u64,
) -> bool {
    let ready = match st.remotes.get(&net) {
        Some(rm) => ready_vehicle_copy(host, rm),
        None => false,
    };
    if !ready {
        return false;
    }
    let local = st.next_local;
    let mut probe = local;
    loop {
        if !st.my_vehicles.contains_key(&probe) {
            break;
        }
        probe = probe % 250 + 1;
        if probe == local {
            return false;
        }
    }
    st.next_local = probe % 250 + 1;
    let rm = st.remotes.remove(&net).unwrap();
    let model = if rm.spawned_model != 0 {
        rm.spawned_model
    } else {
        rm.model
    };
    st.my_vehicles.insert(
        probe,
        GrantMyVehicle {
            veh: rm.ped,
            net,
            model,
            model_sent: true,
            last_near: now,
            epoch,
            handed: true,
        },
    );
    host.set_invincible(rm.ped, false);
    host.set_collision(rm.ped);
    host.log(format!(
        "owner: vehicle {}: our copy is ours to drive now (our vehicle {})",
        net, probe
    ));
    true
}

pub fn finish_vehicle_grants<H: Host>(host: &mut H, st: &mut GrantState, now: u64) {
    let entries: Vec<(u16, u16)> = st.deferred.iter().map(|(&k, &v)| (k, v)).collect();
    let my = host.my_id();
    for (net, epoch) in entries {
        let valid = if my < 0 {
            None
        } else {
            st.veh_info.get(&net).and_then(|vi| {
                if i32::from(vi.owner) == my && vi.epoch == epoch {
                    Some(vi.owner)
                } else {
                    None
                }
            })
        };
        let Some(owner) = valid else {
            st.deferred.remove(&net);
            continue;
        };
        let ready = match st.remotes.get(&net) {
            Some(rm) => ready_vehicle_copy(host, rm),
            None => false,
        };
        if ready {
            if host.trafficsync_on_owner(net, owner) {
                st.deferred.remove(&net);
                continue;
            }
            if promote_vehicle_copy(host, st, net, epoch, now) {
                st.deferred.remove(&net);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        existing: Vec<u64>,
        traffic_owner: Option<bool>,
        logs: Vec<String>,
        events: Vec<String>,
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.existing.contains(&entity)
        }
        fn set_invincible(&mut self, entity: u64, invincible: bool) {
            self.events
                .push(format!("invincible {} {}", entity, invincible));
        }
        fn set_collision(&mut self, entity: u64) {
            self.events.push(format!("collision {}", entity));
        }
        fn trafficsync_on_owner(&mut self, net: u16, owner: u16) -> bool {
            self.events.push(format!("traffic_owner {} {}", net, owner));
            self.traffic_owner.unwrap_or(false)
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            my_id: 7,
            existing: vec![100],
            traffic_owner: None,
            logs: Vec::new(),
            events: Vec::new(),
        }
    }

    fn ready_rm() -> GrantRemote {
        GrantRemote {
            kind: wire::ENTITY_VEHICLE,
            left: false,
            stale: false,
            spawned: true,
            car_placed: true,
            ped: 100,
            model: 11,
            spawned_model: 22,
        }
    }

    #[test]
    fn ready_copy_requires_kind_flags_and_existing_entity() {
        let mut h = mock();
        let base = ready_rm();
        assert!(ready_vehicle_copy(&mut h, &base));
        let mut rm = base.clone();
        rm.kind = wire::ENTITY_PLAYER;
        assert!(!ready_vehicle_copy(&mut h, &rm));
        for skip in 0..6 {
            let mut rm = base.clone();
            match skip {
                0 => rm.left = true,
                1 => rm.stale = true,
                2 => rm.spawned = false,
                3 => rm.car_placed = false,
                4 => rm.ped = 200,
                _ => rm.kind = 0,
            }
            assert!(!ready_vehicle_copy(&mut h, &rm));
        }
    }

    #[test]
    fn promote_assigns_local_moves_copy_and_logs() {
        let mut h = mock();
        let mut st = GrantState::default();
        st.next_local = 1;
        st.remotes.insert(30, ready_rm());
        assert!(promote_vehicle_copy(&mut h, &mut st, 30, 4, 900));
        assert_eq!(st.next_local, 2);
        assert!(!st.remotes.contains_key(&30));
        let mv = &st.my_vehicles[&1];
        assert_eq!(mv.veh, 100);
        assert_eq!(mv.net, 30);
        assert_eq!(mv.model, 22);
        assert!(mv.model_sent);
        assert_eq!(mv.last_near, 900);
        assert_eq!(mv.epoch, 4);
        assert!(mv.handed);
        assert_eq!(h.events, vec!["invincible 100 false", "collision 100"]);
        assert_eq!(
            h.logs,
            vec!["owner: vehicle 30: our copy is ours to drive now (our vehicle 1)"]
        );
    }

    #[test]
    fn promote_skips_occupied_locals_and_wraps() {
        let mut h = mock();
        let mut st = GrantState::default();
        st.next_local = 249;
        for local in [249u16, 250, 1] {
            st.my_vehicles.insert(local, GrantMyVehicle::default());
        }
        st.remotes.insert(31, ready_rm());
        assert!(promote_vehicle_copy(&mut h, &mut st, 31, 1, 10));
        assert!(st.my_vehicles.contains_key(&2));
        assert_eq!(st.next_local, 3);

        let mut full = GrantState::default();
        full.next_local = 5;
        for local in 1..=250u16 {
            full.my_vehicles.insert(local, GrantMyVehicle::default());
        }
        full.remotes.insert(32, ready_rm());
        assert!(!promote_vehicle_copy(&mut h, &mut full, 32, 1, 10));
        assert!(full.remotes.contains_key(&32));
        assert_eq!(full.next_local, 5);
    }

    #[test]
    fn promote_uses_model_when_spawned_model_is_zero_and_rejects_unready() {
        let mut h = mock();
        let mut st = GrantState::default();
        let mut rm = ready_rm();
        rm.spawned_model = 0;
        rm.model = 77;
        st.remotes.insert(33, rm);
        assert!(promote_vehicle_copy(&mut h, &mut st, 33, 2, 50));
        assert_eq!(st.my_vehicles[&1].model, 77);

        let mut rm = ready_rm();
        rm.ped = 101;
        let mut st2 = GrantState::default();
        st2.remotes.insert(34, rm);
        assert!(!promote_vehicle_copy(&mut h, &mut st2, 34, 2, 50));
        assert!(st2.remotes.contains_key(&34));
        assert!(!promote_vehicle_copy(&mut h, &mut st2, 99, 2, 50));
    }

    #[test]
    fn finish_grants_prunes_invalid_and_promotes_ready() {
        let mut h = mock();
        h.existing = vec![100, 101];
        let mut st = GrantState::default();
        st.veh_info.insert(
            40,
            VehInfo {
                owner: 7,
                epoch: 5,
                seats: BTreeMap::new(),
            },
        );
        st.deferred.insert(40, 5);
        let mut rm = ready_rm();
        rm.ped = 101;
        st.remotes.insert(40, rm);

        st.veh_info.insert(
            41,
            VehInfo {
                owner: 8,
                epoch: 2,
                seats: BTreeMap::new(),
            },
        );
        st.deferred.insert(41, 2);

        st.veh_info.insert(
            42,
            VehInfo {
                owner: 7,
                epoch: 3,
                seats: BTreeMap::new(),
            },
        );
        st.deferred.insert(42, 4);

        st.veh_info.insert(
            43,
            VehInfo {
                owner: 7,
                epoch: 6,
                seats: BTreeMap::new(),
            },
        );
        st.deferred.insert(43, 6);

        finish_vehicle_grants(&mut h, &mut st, 2000);
        assert!(!st.deferred.contains_key(&40));
        assert!(!st.deferred.contains_key(&41));
        assert!(!st.deferred.contains_key(&42));
        assert!(st.deferred.contains_key(&43));
        assert_eq!(st.my_vehicles.len(), 1);
        assert_eq!(st.my_vehicles[&1].veh, 101);
        assert_eq!(st.my_vehicles[&1].epoch, 5);
        assert_eq!(h.events[0], "traffic_owner 40 7");
        assert_eq!(h.logs.len(), 1);

        let mut hm = mock();
        hm.my_id = -1;
        st.deferred.insert(43, 6);
        finish_vehicle_grants(&mut hm, &mut st, 2000);
        assert!(st.deferred.is_empty());
        assert!(hm.events.is_empty());
    }

    #[test]
    fn finish_grants_honors_trafficsync_handover_and_negative_id() {
        let mut h = mock();
        h.traffic_owner = Some(true);
        let mut st = GrantState::default();
        st.veh_info.insert(
            50,
            VehInfo {
                owner: 7,
                epoch: 1,
                seats: BTreeMap::new(),
            },
        );
        st.deferred.insert(50, 1);
        st.remotes.insert(50, ready_rm());
        finish_vehicle_grants(&mut h, &mut st, 100);
        assert!(st.deferred.is_empty());
        assert!(st.my_vehicles.is_empty());
        assert!(st.remotes.contains_key(&50));
        assert_eq!(h.events, vec!["traffic_owner 50 7"]);
        assert!(h.logs.is_empty());
    }
}
