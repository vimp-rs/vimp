use crate::vehicle_owner::{self, Reclaim, VehInfo};
use crate::wire;
use std::collections::BTreeMap;

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn render_time(&mut self, net: u16, now: u64) -> u32;
    fn pose_pos(&mut self, net: u16, t: u32) -> Option<[f32; 3]>;
    fn delete_ped(&mut self, ped: u64);
    fn player_ped(&mut self) -> u64;
    fn ped_in_vehicle(&mut self, me: u64, veh: u64) -> bool;
    fn task_leave_any_vehicle(&mut self, me: u64);
    fn set_invincible(&mut self, entity: u64, invincible: bool);
    fn set_collision(&mut self, entity: u64);
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnedVehicle {
    pub veh: u64,
    pub net: u16,
    pub model: u64,
    pub model_sent: bool,
    pub last_near: u64,
    pub epoch: u16,
    pub handed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedRemote {
    pub name: String,
    pub kind: u8,
    pub owner: u16,
    pub ped: u64,
    pub spawned: bool,
    pub model: u64,
    pub spawned_model: u64,
    pub have_info: bool,
    pub left: bool,
    pub stale: bool,
    pub first_seen: u64,
    pub last_seen: u64,
    pub car_placed: bool,
    pub car_prev_t: u32,
    pub car_boat: i8,
    pub car_air_since: u64,
    pub state: String,
    pub state_since: u64,
}

impl Default for OwnedRemote {
    fn default() -> Self {
        OwnedRemote {
            name: String::new(),
            kind: 0,
            owner: 0,
            ped: 0,
            spawned: false,
            model: 0,
            spawned_model: 0,
            have_info: false,
            left: false,
            stale: false,
            first_seen: 0,
            last_seen: 0,
            car_placed: false,
            car_prev_t: 0,
            car_boat: -1,
            car_air_since: 0,
            state: String::new(),
            state_since: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OwnerState {
    pub veh_info: BTreeMap<u16, VehInfo>,
    pub reclaim: BTreeMap<u16, Reclaim>,
    pub my_vehicles: BTreeMap<u16, OwnedVehicle>,
    pub remotes: BTreeMap<u16, OwnedRemote>,
    pub deferred: BTreeMap<u16, u16>,
    pub next_local: u16,
}

impl Default for OwnerState {
    fn default() -> Self {
        OwnerState {
            veh_info: BTreeMap::new(),
            reclaim: BTreeMap::new(),
            my_vehicles: BTreeMap::new(),
            remotes: BTreeMap::new(),
            deferred: BTreeMap::new(),
            next_local: 1,
        }
    }
}

fn set_state<H: Host>(host: &mut H, net: u16, rm: &mut OwnedRemote, st: &str, now: u64) {
    if rm.state == st {
        return;
    }
    let what = if rm.kind == wire::ENTITY_VEHICLE {
        "car".to_string()
    } else {
        rm.name.clone()
    };
    host.log(format!("entity {} ({}): {} -> {}", net, what, rm.state, st));
    rm.state = st.to_string();
    rm.state_since = now;
}

fn ready_copy<H: Host>(host: &mut H, rm: &OwnedRemote) -> bool {
    rm.kind == wire::ENTITY_VEHICLE
        && !rm.left
        && !rm.stale
        && rm.spawned
        && rm.car_placed
        && host.entity_exists(rm.ped)
}

fn promote_copy<H: Host>(
    host: &mut H,
    st: &mut OwnerState,
    net: u16,
    epoch: u16,
    now: u64,
) -> bool {
    let ready = match st.remotes.get(&net) {
        Some(rm) => ready_copy(host, rm),
        None => false,
    };
    if !ready {
        return false;
    }
    let start = st.next_local;
    let mut local = start;
    loop {
        if !st.my_vehicles.contains_key(&local) {
            break;
        }
        local = local % 250 + 1;
        if local == start {
            return false;
        }
    }
    st.next_local = local % 250 + 1;
    let rm = st.remotes.remove(&net).unwrap();
    let model = if rm.spawned_model != 0 {
        rm.spawned_model
    } else {
        rm.model
    };
    st.my_vehicles.insert(
        local,
        OwnedVehicle {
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
        net, local
    ));
    true
}

pub fn on_owner<H: Host>(
    host: &mut H,
    st: &mut OwnerState,
    sender: &mut wire::RelSend,
    net: u16,
    owner: u16,
    epoch: u16,
    reason: u8,
    now: u64,
) {
    let changed = {
        let vi = st.veh_info.entry(net).or_default();
        let changed = vi.owner != owner || vi.epoch != epoch;
        vi.owner = owner;
        vi.epoch = epoch;
        changed
    };
    if changed || reason != 0 {
        host.log(vehicle_owner::owner_log_line(net, owner, epoch, reason));
    }
    if let Some(rc) = st.reclaim.remove(&net) {
        let local = rc.local;
        let exists = match st.my_vehicles.get(&local) {
            Some(mv) => host.entity_exists(mv.veh),
            None => false,
        };
        if exists {
            let (mv_veh, mv_model) = {
                let mv = &st.my_vehicles[&local];
                (mv.veh, mv.model)
            };
            let has_remote = st.remotes.contains_key(&net);
            let mut not_ours: Option<&'static str> = None;
            if let Some(f) = st.remotes.get(&net) {
                if f.have_info && f.model != 0 && f.model != mv_model {
                    not_ours = Some("another model");
                }
            }
            if not_ours.is_none() && has_remote {
                let rt = host.render_time(net, now);
                if let Some(p) = host.pose_pos(net, rt) {
                    let c = host.entity_coords(mv_veh);
                    let dx = c[0] - p[0];
                    let dy = c[1] - p[1];
                    let dz = c[2] - p[2];
                    if dx * dx + dy * dy + dz * dz > 25.0 * 25.0 {
                        not_ours = Some("more than 25 m from ours");
                    }
                }
            }
            if let Some(why) = not_ours {
                host.log(format!(
                    "our vehicle {}: entity {} is not it ({}): claimed anew",
                    local, net, why
                ));
                vehicle_owner::claim_anew(sender, local);
            } else {
                if let Some(f) = st.remotes.get(&net) {
                    if f.spawned && f.ped != mv_veh {
                        host.delete_ped(f.ped);
                    }
                }
                if has_remote {
                    st.remotes.remove(&net);
                }
                if let Some(mv) = st.my_vehicles.get_mut(&local) {
                    mv.net = net;
                    mv.model_sent = true;
                    mv.epoch = epoch;
                }
                let my = host.my_id() as u16;
                if owner == my {
                    host.log(format!(
                        "our vehicle {} is entity {} again (ours, epoch {})",
                        local, net, epoch
                    ));
                } else if owner == 0 {
                    host.log(format!(
                        "our vehicle {} is entity {} again: the server keeps it, we ask for the wheel",
                        local, net
                    ));
                    vehicle_owner::ask_wheel(sender, net);
                    return;
                } else {
                    host.log(format!(
                        "our vehicle {} was entity {}, which #{} drives now: it is theirs, we get out",
                        local, net, owner
                    ));
                    let me = host.player_ped();
                    if host.ped_in_vehicle(me, mv_veh) {
                        host.task_leave_any_vehicle(me);
                    }
                }
            }
        }
    }
    let mut mine_local: Option<u16> = None;
    for (&local, mv) in st.my_vehicles.iter() {
        if mv.net == net {
            mine_local = Some(local);
        }
    }
    let my = host.my_id() as u16;
    if owner == my {
        if let Some(local) = mine_local {
            if let Some(mv) = st.my_vehicles.get_mut(&local) {
                mv.epoch = epoch;
            }
            return;
        }
        if !promote_copy(host, st, net, epoch, now) {
            st.deferred.insert(net, epoch);
            host.log(format!(
                "owner: waiting for vehicle {}'s copy (epoch {})",
                net, epoch
            ));
        }
        return;
    }
    if let Some(local) = mine_local {
        let mv = st.my_vehicles.remove(&local).unwrap();
        let rm = st.remotes.entry(net).or_default();
        rm.kind = wire::ENTITY_VEHICLE;
        rm.owner = owner;
        rm.ped = mv.veh;
        rm.spawned = true;
        rm.model = mv.model;
        rm.spawned_model = mv.model;
        rm.have_info = true;
        rm.left = false;
        rm.first_seen = now;
        rm.last_seen = now;
        rm.car_placed = true;
        rm.car_prev_t = 0;
        rm.car_boat = -1;
        rm.car_air_since = 0;
        set_state(
            host,
            net,
            rm,
            &format!("made (was ours, now #{}'s)", owner),
            now,
        );
        host.log(format!(
            "owner: our vehicle {} (entity {}) is driven by {} now: we draw it from the network",
            local,
            net,
            if owner != 0 {
                format!("#{}", owner)
            } else {
                "no one (the server keeps it still)".to_string()
            }
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        existing: Vec<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        pose: Option<[f32; 3]>,
        render: u32,
        me: u64,
        in_vehicle: bool,
        logs: Vec<String>,
        deleted: Vec<u64>,
        calls: Vec<String>,
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.existing.contains(&entity)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords.get(&entity).copied().unwrap_or([0.0; 3])
        }
        fn render_time(&mut self, _net: u16, _now: u64) -> u32 {
            self.render
        }
        fn pose_pos(&mut self, _net: u16, _t: u32) -> Option<[f32; 3]> {
            self.pose
        }
        fn delete_ped(&mut self, ped: u64) {
            self.deleted.push(ped);
        }
        fn player_ped(&mut self) -> u64 {
            self.me
        }
        fn ped_in_vehicle(&mut self, me: u64, veh: u64) -> bool {
            self.calls.push(format!("in_vehicle {} {}", me, veh));
            self.in_vehicle
        }
        fn task_leave_any_vehicle(&mut self, me: u64) {
            self.calls.push(format!("leave {}", me));
        }
        fn set_invincible(&mut self, entity: u64, invincible: bool) {
            self.calls
                .push(format!("invincible {} {}", entity, invincible));
        }
        fn set_collision(&mut self, entity: u64) {
            self.calls.push(format!("collision {}", entity));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            my_id: 7,
            existing: Vec::new(),
            coords: BTreeMap::new(),
            pose: None,
            render: 100,
            me: 500,
            in_vehicle: false,
            logs: Vec::new(),
            deleted: Vec::new(),
            calls: Vec::new(),
        }
    }

    fn owned(veh: u64, net: u16, model: u64) -> OwnedVehicle {
        OwnedVehicle {
            veh,
            net,
            model,
            model_sent: true,
            last_near: 1,
            epoch: 1,
            handed: false,
        }
    }

    #[test]
    fn owner_change_logs_only_on_change_or_reason() {
        let mut h = mock();
        let mut st = OwnerState::default();
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 10, 0, 0, 0, 1);
        assert!(h.logs.is_empty());
        assert_eq!(st.veh_info[&10], VehInfo::default());
        on_owner(&mut h, &mut st, &mut sender, 10, 5, 2, 3, 2);
        assert_eq!(
            h.logs,
            vec!["owner: vehicle 10 -> #5 (epoch 2: its owner left)"]
        );
        on_owner(&mut h, &mut st, &mut sender, 10, 5, 2, 0, 3);
        assert_eq!(h.logs.len(), 1);
        on_owner(&mut h, &mut st, &mut sender, 10, 5, 2, 7, 4);
        assert_eq!(
            h.logs[1],
            "owner: vehicle 10 -> #5 (epoch 2: a player pushes it)"
        );
        on_owner(&mut h, &mut st, &mut sender, 10, 0, 3, 0, 5);
        assert_eq!(h.logs[2], "owner: vehicle 10 -> the server (epoch 3: as it is)");
    }

    #[test]
    fn reclaim_model_mismatch_claims_anew() {
        let mut h = mock();
        h.existing = vec![700];
        let mut st = OwnerState::default();
        st.my_vehicles.insert(2, owned(700, 44, 11));
        st.reclaim.insert(44, Reclaim { local: 2, since: 1 });
        st.remotes.insert(
            44,
            OwnedRemote {
                have_info: true,
                model: 12,
                ..OwnedRemote::default()
            },
        );
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 44, 8, 1, 1, 900);
        assert!(h.logs.contains(&"our vehicle 2: entity 44 is not it (another model): claimed anew".to_string()));
        assert!(!st.reclaim.contains_key(&44));
        assert!(st.my_vehicles.is_empty());
        let rm = &st.remotes[&44];
        assert_eq!(rm.owner, 8);
        assert_eq!(rm.ped, 700);
        assert!(rm.spawned);
        assert_eq!(rm.model, 11);
        assert_eq!(rm.spawned_model, 11);
        assert!(h.logs.iter().any(|l| l
            == "owner: our vehicle 2 (entity 44) is driven by #8 now: we draw it from the network"));
        assert_eq!(sender.pending.len(), 1);
        assert_eq!(sender.pending.values().next().unwrap().0.local, 2);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn reclaim_distance_check_and_missing_pose() {
        let mut h = mock();
        h.existing = vec![700];
        h.coords.insert(700, [30.0, 0.0, 0.0]);
        h.pose = Some([0.0, 0.0, 0.0]);
        let mut st = OwnerState::default();
        st.my_vehicles.insert(1, owned(700, 45, 20));
        st.reclaim.insert(45, Reclaim { local: 1, since: 1 });
        st.remotes.insert(
            45,
            OwnedRemote {
                have_info: true,
                model: 20,
                ..OwnedRemote::default()
            },
        );
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 45, 9, 1, 1, 950);
        assert!(h.logs.iter().any(|l| l
            == "our vehicle 1: entity 45 is not it (more than 25 m from ours): claimed anew"));
        assert_eq!(sender.pending.len(), 1);

        h.logs.clear();
        h.coords.insert(700, [25.0, 0.0, 0.0]);
        st.reclaim.insert(45, Reclaim { local: 1, since: 1 });
        let mut sender2 = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender2, 45, 9, 1, 1, 960);
        assert!(sender2.pending.is_empty());
        assert_eq!(st.my_vehicles.len(), 0);
        assert!(st.remotes.contains_key(&45));

        let mut h2 = mock();
        h2.existing = vec![700];
        h2.pose = None;
        let mut st2 = OwnerState::default();
        st2.my_vehicles.insert(1, owned(700, 46, 20));
        st2.reclaim.insert(46, Reclaim { local: 1, since: 1 });
        st2.remotes.insert(46, OwnedRemote::default());
        let mut sender3 = wire::RelSend::default();
        on_owner(&mut h2, &mut st2, &mut sender3, 46, 0, 1, 1, 970);
        assert!(sender3.pending.len() == 1);
        assert!(st2.my_vehicles.contains_key(&1));
        assert!(!st2.remotes.contains_key(&46));
    }

    #[test]
    fn reclaim_accepted_updates_vehicle_deletes_old_ped_and_returns_for_my_id() {
        let mut h = mock();
        h.existing = vec![700];
        let mut st = OwnerState::default();
        st.my_vehicles.insert(3, owned(700, 47, 30));
        st.reclaim.insert(47, Reclaim { local: 3, since: 1 });
        st.remotes.insert(
            47,
            OwnedRemote {
                spawned: true,
                ped: 777,
                ..OwnedRemote::default()
            },
        );
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 47, 7, 5, 1, 1000);
        assert_eq!(h.deleted, vec![777]);
        assert!(!st.remotes.contains_key(&47));
        assert_eq!(st.my_vehicles[&3].net, 47);
        assert!(st.my_vehicles[&3].model_sent);
        assert_eq!(st.my_vehicles[&3].epoch, 5);
        assert_eq!(
            h.logs,
            vec![
                "owner: vehicle 47 -> #7 (epoch 5: its new driver)",
                "our vehicle 3 is entity 47 again (ours, epoch 5)"
            ]
        );
        assert!(st.deferred.is_empty());
        assert!(h.calls.is_empty());
    }

    #[test]
    fn reclaim_owner_server_asks_wheel_and_stops() {
        let mut h = mock();
        h.existing = vec![700];
        let mut st = OwnerState::default();
        st.veh_info.insert(
            48,
            VehInfo {
                owner: 2,
                epoch: 1,
                seats: BTreeMap::new(),
            },
        );
        st.my_vehicles.insert(4, owned(700, 48, 31));
        st.reclaim.insert(48, Reclaim { local: 4, since: 1 });
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 48, 0, 2, 3, 1100);
        assert_eq!(st.my_vehicles[&4].net, 48);
        assert!(st.remotes.is_empty());
        assert_eq!(
            h.logs[1],
            "our vehicle 4 is entity 48 again: the server keeps it, we ask for the wheel"
        );
        assert_eq!(sender.pending.len(), 1);
        let item = &sender.pending.values().next().unwrap().0;
        assert_eq!(item.blob_kind, 12);
        assert_eq!(item.data, vec![48, 0, 0xFF, 1]);
        assert!(st.deferred.is_empty());
    }

    #[test]
    fn reclaim_other_owner_leaves_vehicle_then_converts_to_remote() {
        let mut h = mock();
        h.existing = vec![700];
        h.in_vehicle = true;
        let mut st = OwnerState::default();
        st.my_vehicles.insert(5, owned(700, 49, 40));
        st.reclaim.insert(49, Reclaim { local: 5, since: 1 });
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 49, 9, 2, 1, 1200);
        assert_eq!(h.calls, vec!["in_vehicle 500 700", "leave 500"]);
        assert_eq!(
            h.logs,
            vec![
                "owner: vehicle 49 -> #9 (epoch 2: its new driver)",
                "our vehicle 5 was entity 49, which #9 drives now: it is theirs, we get out",
                "entity 49 (car):  -> made (was ours, now #9's)",
                "owner: our vehicle 5 (entity 49) is driven by #9 now: we draw it from the network"
            ]
        );
        assert!(!st.my_vehicles.contains_key(&5));
        let rm = &st.remotes[&49];
        assert_eq!(rm.kind, wire::ENTITY_VEHICLE);
        assert_eq!(rm.owner, 9);
        assert_eq!(rm.ped, 700);
        assert!(rm.spawned);
        assert_eq!(rm.model, 40);
        assert_eq!(rm.spawned_model, 40);
        assert!(rm.have_info);
        assert!(!rm.left);
        assert_eq!((rm.first_seen, rm.last_seen), (1200, 1200));
        assert!(rm.car_placed);
        assert_eq!(rm.car_prev_t, 0);
        assert_eq!(rm.car_boat, -1);
        assert_eq!(rm.car_air_since, 0);
        assert_eq!(rm.state, "made (was ours, now #9's)");
        assert_eq!(rm.state_since, 1200);
    }

    #[test]
    fn owner_my_id_promotes_ready_copy_or_defers() {
        let mut h = mock();
        h.existing = vec![800];
        let mut st = OwnerState::default();
        st.remotes.insert(
            50,
            OwnedRemote {
                kind: wire::ENTITY_VEHICLE,
                spawned: true,
                car_placed: true,
                ped: 800,
                model: 5,
                spawned_model: 6,
                ..OwnedRemote::default()
            },
        );
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 50, 7, 3, 1, 1300);
        assert!(!st.remotes.contains_key(&50));
        assert_eq!(st.next_local, 2);
        let mv = &st.my_vehicles[&1];
        assert_eq!(mv.veh, 800);
        assert_eq!(mv.net, 50);
        assert_eq!(mv.model, 6);
        assert!(mv.model_sent);
        assert_eq!(mv.last_near, 1300);
        assert_eq!(mv.epoch, 3);
        assert!(mv.handed);
        assert_eq!(h.calls, vec!["invincible 800 false", "collision 800"]);
        assert_eq!(
            h.logs.last().unwrap(),
            "owner: vehicle 50: our copy is ours to drive now (our vehicle 1)"
        );

        h.logs.clear();
        h.calls.clear();
        st.remotes.insert(
            51,
            OwnedRemote {
                kind: wire::ENTITY_VEHICLE,
                spawned: false,
                car_placed: true,
                ped: 801,
                ..OwnedRemote::default()
            },
        );
        on_owner(&mut h, &mut st, &mut sender, 51, 7, 4, 1, 1400);
        assert_eq!(st.deferred.get(&51), Some(&4));
        assert_eq!(
            h.logs,
            vec![
                "owner: vehicle 51 -> #7 (epoch 4: its new driver)",
                "owner: waiting for vehicle 51's copy (epoch 4)"
            ]
        );
        assert!(h.calls.is_empty());
    }

    #[test]
    fn owner_my_id_existing_vehicle_only_updates_epoch() {
        let mut h = mock();
        let mut st = OwnerState::default();
        st.my_vehicles.insert(9, owned(900, 60, 1));
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 60, 7, 12, 0, 1500);
        assert_eq!(st.my_vehicles[&9].epoch, 12);
        assert_eq!(st.veh_info[&60].owner, 7);
        assert_eq!(h.logs, vec!["owner: vehicle 60 -> #7 (epoch 12: as it is)"]);
        assert!(st.remotes.is_empty());
        assert!(st.deferred.is_empty());
        assert!(h.calls.is_empty());
    }

    #[test]
    fn owner_other_owner_uses_server_keeps_wording() {
        let mut h = mock();
        h.existing = vec![900];
        let mut st = OwnerState::default();
        st.my_vehicles.insert(2, owned(900, 61, 8));
        let mut sender = wire::RelSend::default();
        on_owner(&mut h, &mut st, &mut sender, 61, 0, 2, 3, 1600);
        assert_eq!(
            h.logs.last().unwrap(),
            "owner: our vehicle 2 (entity 61) is driven by no one (the server keeps it still) now: we draw it from the network"
        );
        assert!(!st.my_vehicles.contains_key(&2));
        assert_eq!(st.remotes[&61].spawned_model, 8);
    }
}
