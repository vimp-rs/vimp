use crate::jitter;
use crate::player_spawn;
use crate::remote_state;
use crate::vehicle_owner::VehInfo;
use crate::wire;
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forgot {
    Vs,
    Plates,
    PedActivity,
    Emote,
    Traffic,
    Polish,
    Carry,
    CombatSync,
    OutfitSync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Introduced {
    Tuning,
    Deformation,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn forget(&mut self, what: Forgot, net: u16, now: u64);
    fn introduce(&mut self, what: Introduced, net: u16, vehicle: bool);
    fn fuel_on_entity(&mut self, net: u16);
    fn npcsync_on_entity(&mut self, net: u16, local: u16) -> bool;
    fn trafficsync_on_entity(&mut self, net: u16, local: u16) -> bool;
    fn delete_ped(&mut self, net: u16);
    fn blend_reset(&mut self, net: u16);
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug)]
pub struct EntityRemote {
    pub name: String,
    pub kind: u8,
    pub owner: u16,
    pub left: bool,
    pub stale: bool,
    pub first_seen: u64,
    pub last_seen: u64,
    pub npc_reaction: u8,
    pub player_spawn: player_spawn::Stamp,
    pub player_baseline_at: Option<u32>,
    pub samples: VecDeque<(u32, wire::Pose)>,
    pub events: VecDeque<(u32, u8, Vec<u8>)>,
    pub teleports: VecDeque<u32>,
    pub interval: jitter::Interval,
    pub pose_stats: remote_state::PoseStats,
    pub last_data: u64,
}

impl Default for EntityRemote {
    fn default() -> Self {
        EntityRemote {
            name: String::new(),
            kind: 0,
            owner: 0,
            left: false,
            stale: false,
            first_seen: 0,
            last_seen: 0,
            npc_reaction: 0,
            player_spawn: player_spawn::Stamp::default(),
            player_baseline_at: None,
            samples: VecDeque::new(),
            events: VecDeque::new(),
            teleports: VecDeque::new(),
            interval: jitter::Interval::default(),
            pose_stats: remote_state::PoseStats::default(),
            last_data: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntityMyVehicle {
    pub net: u16,
    pub deleted: bool,
}

#[derive(Clone, Debug, Default)]
pub struct EntityState {
    pub net_owner: BTreeMap<u16, u16>,
    pub veh_info: BTreeMap<u16, VehInfo>,
    pub controls_version: BTreeMap<u16, u16>,
    pub remotes: BTreeMap<u16, EntityRemote>,
    pub my_vehicles: BTreeMap<u16, EntityMyVehicle>,
    pub player_occurrences: u64,
    pub deferred: BTreeMap<u16, u16>,
    pub net_want: u8,
}

pub fn on_entity<H: Host>(
    host: &mut H,
    st: &mut EntityState,
    net: u16,
    owner: u16,
    kind: u8,
    local: u16,
    now: u64,
) {
    st.net_owner.insert(net, owner);
    let vehicle = kind == wire::ENTITY_VEHICLE;
    host.introduce(Introduced::Tuning, net, vehicle);
    host.introduce(Introduced::Deformation, net, vehicle);
    host.forget(Forgot::Vs, net, now);
    host.forget(Forgot::Plates, net, now);
    host.forget(Forgot::PedActivity, net, now);
    host.forget(Forgot::Emote, net, now);
    host.forget(Forgot::Traffic, net, now);
    host.forget(Forgot::Polish, net, now);
    st.controls_version.remove(&net);
    host.fuel_on_entity(net);
    let my = host.my_id();
    if i32::from(owner) == my && local != 0 {
        if kind == wire::ENTITY_PED {
            if host.npcsync_on_entity(net, local) {
                return;
            }
        } else if host.trafficsync_on_entity(net, local) {
            return;
        }
        if let Some(mv) = st.my_vehicles.get_mut(&local) {
            mv.net = net;
            let vi = st.veh_info.entry(net).or_default();
            if vi.owner == 0 && vi.epoch == 0 {
                vi.owner = my as u16;
            }
            host.log(format!("our vehicle {} is entity {}", local, net));
        }
        return;
    }
    if i32::from(net) == my {
        return;
    }
    let mut rm = st.remotes.remove(&net).unwrap_or_default();
    if kind == wire::ENTITY_PLAYER {
        if rm.left {
            host.delete_ped(net);
            rm = EntityRemote::default();
        }
        if rm.player_spawn.occurrence == 0 {
            st.player_occurrences += 1;
            rm.player_spawn.begin(st.player_occurrences);
        }
    }
    if rm.left || rm.stale {
        rm.samples.clear();
        rm.events.clear();
        rm.teleports.clear();
        host.blend_reset(net);
        rm.stale = false;
    }
    rm.owner = owner;
    rm.kind = kind;
    rm.left = false;
    if rm.first_seen == 0 {
        rm.first_seen = now;
    }
    rm.last_seen = now;
    if kind == wire::ENTITY_PED {
        if rm.name.is_empty() {
            rm.name = "npc".to_string();
        }
        st.remotes.insert(net, rm);
        return;
    }
    host.log(format!(
        "entity {}: kind {}, owner {}",
        net, kind, owner
    ));
    st.remotes.insert(net, rm);
}

pub fn on_gone<H: Host>(host: &mut H, st: &mut EntityState, net: u16, now: u64) {
    st.deferred.remove(&net);
    let my = host.my_id();
    if let Some(&owner) = st.net_owner.get(&net) {
        if i32::from(owner) == my {
            for mv in st.my_vehicles.values_mut() {
                if mv.net == net {
                    mv.deleted = true;
                }
            }
        }
    }
    st.veh_info.remove(&net);
    st.net_owner.remove(&net);
    host.forget(Forgot::Plates, net, now);
    host.introduce(Introduced::Tuning, net, false);
    host.introduce(Introduced::Deformation, net, false);
    host.forget(Forgot::Carry, net, now);
    host.forget(Forgot::PedActivity, net, now);
    host.forget(Forgot::Emote, net, now);
    host.forget(Forgot::Traffic, net, now);
    host.forget(Forgot::Polish, net, now);
    if let Some(rm) = st.remotes.get_mut(&net) {
        if !rm.left {
            rm.left = true;
            rm.npc_reaction = 0;
            if rm.kind == wire::ENTITY_PLAYER {
                host.forget(Forgot::CombatSync, net, now);
                host.forget(Forgot::OutfitSync, net, now);
            }
            host.log(format!("entity {} ({}) gone", net, rm.name));
        }
    }
}

pub fn on_player_baseline<H: Host>(
    host: &mut H,
    st: &mut EntityState,
    net: u16,
    t: u32,
    baseline: wire::Pose,
    now: u64,
) {
    if (st.net_want & wire::NET_PLAYER_BASELINE) == 0 || i32::from(net) == host.my_id() {
        return;
    }
    on_entity(host, st, net, net, wire::ENTITY_PLAYER, 0, now);
    let rm = match st.remotes.get_mut(&net) {
        Some(rm) if !rm.left => rm,
        _ => return,
    };
    rm.player_baseline_at = Some(t);
    remote_state::push_sample(
        &mut rm.samples,
        &mut rm.interval,
        &mut rm.pose_stats,
        &mut rm.last_data,
        now,
        t,
        baseline,
        64,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        npc: bool,
        traffic: bool,
        calls: Vec<String>,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn forget(&mut self, what: Forgot, net: u16, now: u64) {
            self.calls.push(format!("forget {:?} {} {}", what, net, now));
        }
        fn introduce(&mut self, what: Introduced, net: u16, vehicle: bool) {
            self.calls
                .push(format!("introduce {:?} {} {}", what, net, vehicle));
        }
        fn fuel_on_entity(&mut self, net: u16) {
            self.calls.push(format!("fuel {}", net));
        }
        fn npcsync_on_entity(&mut self, net: u16, local: u16) -> bool {
            self.calls.push(format!("npc_entity {} {}", net, local));
            self.npc
        }
        fn trafficsync_on_entity(&mut self, net: u16, local: u16) -> bool {
            self.calls.push(format!("traffic_entity {} {}", net, local));
            self.traffic
        }
        fn delete_ped(&mut self, net: u16) {
            self.calls.push(format!("delete_ped {}", net));
        }
        fn blend_reset(&mut self, net: u16) {
            self.calls.push(format!("blend_reset {}", net));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            my_id: 7,
            npc: false,
            traffic: false,
            calls: Vec::new(),
            logs: Vec::new(),
        }
    }

    #[test]
    fn entity_notifies_subsystems_clears_controls_and_logs() {
        let mut h = mock();
        let mut st = EntityState::default();
        st.controls_version.insert(10, 5);
        on_entity(&mut h, &mut st, 10, 2, wire::ENTITY_VEHICLE, 0, 900);
        let expected_calls = vec![
            "introduce Tuning 10 true".to_string(),
            "introduce Deformation 10 true".to_string(),
            "forget Vs 10 900".to_string(),
            "forget Plates 10 900".to_string(),
            "forget PedActivity 10 900".to_string(),
            "forget Emote 10 900".to_string(),
            "forget Traffic 10 900".to_string(),
            "forget Polish 10 900".to_string(),
            "fuel 10".to_string(),
        ];
        assert_eq!(h.calls, expected_calls);
        assert!(st.controls_version.is_empty());
        assert_eq!(st.net_owner[&10], 2);
        assert_eq!(h.logs, vec!["entity 10: kind 2, owner 2"]);
        let rm = &st.remotes[&10];
        assert_eq!(rm.owner, 2);
        assert_eq!(rm.kind, wire::ENTITY_VEHICLE);
        assert!(!rm.left);
        assert_eq!(rm.first_seen, 900);
        assert_eq!(rm.last_seen, 900);
        assert_eq!(rm.name, "");
    }

    #[test]
    fn entity_our_claim_routes_by_kind_and_sets_vehicle_net() {
        let mut h = mock();
        let mut st = EntityState::default();
        st.my_vehicles.insert(
            5,
            EntityMyVehicle {
                net: 0,
                deleted: false,
            },
        );
        h.npc = true;
        on_entity(&mut h, &mut st, 10, 7, wire::ENTITY_PED, 5, 100);
        assert!(h.calls.iter().any(|c| c == "npc_entity 10 5"));
        assert!(!h.calls.iter().any(|c| c == "traffic_entity 10 5"));
        assert_eq!(st.my_vehicles[&5].net, 0);
        assert!(!st.veh_info.contains_key(&10));
        assert!(!st.remotes.contains_key(&10));
        assert!(h.logs.is_empty());

        let mut h = mock();
        let mut st = EntityState::default();
        st.my_vehicles.insert(
            5,
            EntityMyVehicle {
                net: 0,
                deleted: false,
            },
        );
        on_entity(&mut h, &mut st, 10, 7, wire::ENTITY_PED, 5, 100);
        assert!(h.calls.iter().any(|c| c == "npc_entity 10 5"));
        assert_eq!(st.my_vehicles[&5].net, 10);
        assert_eq!(st.veh_info[&10].owner, 7);
        assert_eq!(h.logs, vec!["our vehicle 5 is entity 10"]);
        assert!(!st.remotes.contains_key(&10));

        let mut h = mock();
        let mut st = EntityState::default();
        st.my_vehicles.insert(
            6,
            EntityMyVehicle {
                net: 0,
                deleted: false,
            },
        );
        h.traffic = true;
        on_entity(&mut h, &mut st, 11, 7, wire::ENTITY_VEHICLE, 6, 101);
        assert!(h.calls.iter().any(|c| c == "traffic_entity 11 6"));
        assert_eq!(st.my_vehicles[&6].net, 0);
        assert!(!st.veh_info.contains_key(&11));
        assert!(h.logs.is_empty());

        let mut h = mock();
        let mut st = EntityState::default();
        st.my_vehicles.insert(
            6,
            EntityMyVehicle {
                net: 0,
                deleted: false,
            },
        );
        st.veh_info.insert(
            11,
            VehInfo {
                owner: 0,
                epoch: 3,
                seats: BTreeMap::new(),
            },
        );
        on_entity(&mut h, &mut st, 11, 7, wire::ENTITY_VEHICLE, 6, 102);
        assert_eq!(st.my_vehicles[&6].net, 11);
        assert_eq!(st.veh_info[&11].owner, 0);
        assert_eq!(h.logs, vec!["our vehicle 6 is entity 11"]);
    }

    #[test]
    fn entity_own_net_is_ignored_after_subsystem_notifications() {
        let mut h = mock();
        let mut st = EntityState::default();
        on_entity(&mut h, &mut st, 7, 3, wire::ENTITY_PLAYER, 0, 300);
        assert!(h.calls.iter().any(|c| c == "fuel 7"));
        assert!(h.calls.iter().any(|c| c == "introduce Tuning 7 false"));
        assert_eq!(st.net_owner[&7], 3);
        assert!(!st.remotes.contains_key(&7));
        assert!(h.logs.is_empty());
    }

    #[test]
    fn entity_player_resets_left_copy_and_assigns_occurrence() {
        let mut h = mock();
        let mut st = EntityState::default();
        st.player_occurrences = 4;
        let old = EntityRemote {
            name: "Old".to_string(),
            kind: wire::ENTITY_PLAYER,
            left: true,
            stale: true,
            first_seen: 111,
            npc_reaction: 3,
            samples: VecDeque::from([(1u32, wire::Pose::default())]),
            events: VecDeque::from([(1u32, 4u8, vec![1u8])]),
            teleports: VecDeque::from([1u32]),
            ..EntityRemote::default()
        };
        st.remotes.insert(10, old);
        on_entity(&mut h, &mut st, 10, 3, wire::ENTITY_PLAYER, 0, 900);
        assert_eq!(st.player_occurrences, 5);
        assert!(h.calls.contains(&"delete_ped 10".to_string()));
        assert!(!h.calls.iter().any(|c| c == "blend_reset 10"));
        let rm = &st.remotes[&10];
        assert_eq!(rm.name, "");
        assert_eq!(rm.owner, 3);
        assert_eq!(rm.kind, wire::ENTITY_PLAYER);
        assert!(!rm.left);
        assert!(!rm.stale);
        assert_eq!(rm.first_seen, 900);
        assert_eq!(rm.last_seen, 900);
        assert_eq!(rm.npc_reaction, 0);
        assert_eq!(rm.player_spawn.occurrence, 5);
        assert_eq!(rm.player_spawn.appearance, 0);
        assert!(rm.samples.is_empty());
        assert!(rm.events.is_empty());
        assert!(rm.teleports.is_empty());
        assert_eq!(h.logs, vec!["entity 10: kind 1, owner 3"]);
    }

    #[test]
    fn entity_stale_player_clears_without_deleting_and_keeps_stamp() {
        let mut h = mock();
        let mut st = EntityState::default();
        let mut old = EntityRemote {
            name: "Ann".to_string(),
            kind: wire::ENTITY_PLAYER,
            owner: 2,
            stale: true,
            first_seen: 111,
            samples: VecDeque::from([(1u32, wire::Pose::default())]),
            events: VecDeque::from([(1u32, 4u8, vec![1u8])]),
            teleports: VecDeque::from([1u32]),
            ..EntityRemote::default()
        };
        old.player_spawn.begin(9);
        st.remotes.insert(12, old);
        on_entity(&mut h, &mut st, 12, 4, wire::ENTITY_PLAYER, 0, 1000);
        assert!(!h.calls.iter().any(|c| c == "delete_ped 12"));
        assert!(h.calls.contains(&"blend_reset 12".to_string()));
        let rm = &st.remotes[&12];
        assert!(!rm.stale);
        assert_eq!(rm.name, "Ann");
        assert_eq!(rm.first_seen, 111);
        assert_eq!(rm.last_seen, 1000);
        assert_eq!(rm.player_spawn.occurrence, 9);
        assert!(rm.samples.is_empty());
        assert!(rm.events.is_empty());
        assert!(rm.teleports.is_empty());
        assert_eq!(rm.owner, 4);
        assert_eq!(h.logs, vec!["entity 12: kind 1, owner 4"]);
    }

    #[test]
    fn entity_ped_names_and_staleness_rules() {
        let mut h = mock();
        let mut st = EntityState::default();
        on_entity(&mut h, &mut st, 20, 4, wire::ENTITY_PED, 0, 700);
        assert_eq!(st.remotes[&20].name, "npc");
        assert_eq!(st.remotes[&20].first_seen, 700);
        assert!(h.logs.is_empty());

        st.remotes.insert(
            21,
            EntityRemote {
                name: "Bob".to_string(),
                kind: wire::ENTITY_PED,
                stale: true,
                first_seen: 50,
                ..EntityRemote::default()
            },
        );
        on_entity(&mut h, &mut st, 21, 4, wire::ENTITY_PED, 0, 800);
        assert_eq!(st.remotes[&21].name, "Bob");
        assert!(!st.remotes[&21].stale);
        assert_eq!(st.remotes[&21].first_seen, 50);
        assert!(h.calls.contains(&"blend_reset 21".to_string()));
        assert!(h.logs.is_empty());
    }

    #[test]
    fn gone_prunes_tables_marks_our_vehicle_and_remote() {
        let mut h = mock();
        let mut st = EntityState::default();
        st.deferred.insert(10, 2);
        st.veh_info.insert(10, VehInfo::default());
        st.net_owner.insert(10, 7);
        st.my_vehicles.insert(
            1,
            EntityMyVehicle {
                net: 10,
                deleted: false,
            },
        );
        st.my_vehicles.insert(
            2,
            EntityMyVehicle {
                net: 10,
                deleted: false,
            },
        );
        st.my_vehicles.insert(
            3,
            EntityMyVehicle {
                net: 11,
                deleted: false,
            },
        );
        st.remotes.insert(
            10,
            EntityRemote {
                name: "Bob".to_string(),
                kind: wire::ENTITY_PLAYER,
                npc_reaction: 5,
                ..EntityRemote::default()
            },
        );
        on_gone(&mut h, &mut st, 10, 500);
        assert!(!st.deferred.contains_key(&10));
        assert!(!st.veh_info.contains_key(&10));
        assert!(!st.net_owner.contains_key(&10));
        assert!(st.my_vehicles[&1].deleted);
        assert!(st.my_vehicles[&2].deleted);
        assert!(!st.my_vehicles[&3].deleted);
        let calls: Vec<String> = h
            .calls
            .iter()
            .filter(|c| !c.starts_with("forget CombatSync") && !c.starts_with("forget OutfitSync"))
            .cloned()
            .collect();
        assert_eq!(
            calls,
            vec![
                "forget Plates 10 500".to_string(),
                "introduce Tuning 10 false".to_string(),
                "introduce Deformation 10 false".to_string(),
                "forget Carry 10 500".to_string(),
                "forget PedActivity 10 500".to_string(),
                "forget Emote 10 500".to_string(),
                "forget Traffic 10 500".to_string(),
                "forget Polish 10 500".to_string()
            ]
        );
        assert!(h.calls.contains(&"forget CombatSync 10 500".to_string()));
        assert!(h.calls.contains(&"forget OutfitSync 10 500".to_string()));
        let rm = &st.remotes[&10];
        assert!(rm.left);
        assert_eq!(rm.npc_reaction, 0);
        assert_eq!(h.logs, vec!["entity 10 (Bob) gone"]);
    }

    #[test]
    fn gone_vehicle_remote_skips_combat_outfit_and_already_left_is_quiet() {
        let mut h = mock();
        let mut st = EntityState::default();
        st.net_owner.insert(30, 2);
        st.my_vehicles.insert(
            4,
            EntityMyVehicle {
                net: 30,
                deleted: false,
            },
        );
        st.remotes.insert(
            30,
            EntityRemote {
                name: "Car".to_string(),
                kind: wire::ENTITY_VEHICLE,
                ..EntityRemote::default()
            },
        );
        on_gone(&mut h, &mut st, 30, 600);
        assert!(!st.my_vehicles[&4].deleted);
        assert!(!h.calls.iter().any(|c| c.starts_with("forget CombatSync")));
        assert!(!h.calls.iter().any(|c| c.starts_with("forget OutfitSync")));
        assert_eq!(h.logs, vec!["entity 30 (Car) gone"]);

        h.calls.clear();
        h.logs.clear();
        on_gone(&mut h, &mut st, 30, 700);
        assert!(h.calls.iter().any(|c| c == "introduce Tuning 30 false"));
        assert!(h.logs.is_empty());
        assert_eq!(st.remotes[&30].npc_reaction, 0);

        h.calls.clear();
        on_gone(&mut h, &mut st, 99, 800);
        assert!(h.calls.iter().any(|c| c == "forget Plates 99 800"));
        assert!(h.logs.is_empty());
        assert!(!st.remotes.contains_key(&99));
    }

    #[test]
    fn player_baseline_requires_capability_and_other_net() {
        let mut h = mock();
        let mut st = EntityState::default();
        on_player_baseline(&mut h, &mut st, 10, 50, wire::Pose::default(), 100);
        assert!(h.calls.is_empty());
        assert!(st.remotes.is_empty());

        st.net_want = wire::NET_PLAYER_BASELINE;
        on_player_baseline(&mut h, &mut st, 7, 50, wire::Pose::default(), 100);
        assert!(h.calls.is_empty());
        assert!(st.remotes.is_empty());
    }

    #[test]
    fn player_baseline_applies_entity_and_pushes_sample_cap_64() {
        let mut h = mock();
        let mut st = EntityState::default();
        st.net_want = wire::NET_PLAYER_BASELINE;
        let mut pose = wire::Pose::default();
        pose.pos = [1.0, 2.0, 3.0];
        on_player_baseline(&mut h, &mut st, 10, 50, pose, 100);
        let rm = &st.remotes[&10];
        assert_eq!(rm.kind, wire::ENTITY_PLAYER);
        assert_eq!(rm.owner, 10);
        assert_eq!(rm.player_baseline_at, Some(50));
        assert_eq!(rm.pose_stats.poses, 1);
        assert_eq!(rm.samples.len(), 1);
        assert_eq!(rm.samples[0].0, 50);
        assert_eq!(rm.samples[0].1.pos, [1.0, 2.0, 3.0]);
        assert_eq!(rm.last_data, 100);
        assert_eq!(h.logs, vec!["entity 10: kind 1, owner 10"]);

        on_player_baseline(&mut h, &mut st, 10, 60, wire::Pose::default(), 110);
        assert_eq!(st.remotes[&10].pose_stats.poses, 2);
        assert_eq!(st.remotes[&10].player_baseline_at, Some(60));
        on_player_baseline(&mut h, &mut st, 10, 60, wire::Pose::default(), 120);
        assert_eq!(st.remotes[&10].pose_stats.poses, 2);
        assert_eq!(st.remotes[&10].last_data, 120);
        assert_eq!(h.logs.len(), 3);

        for i in 0..70u32 {
            on_player_baseline(&mut h, &mut st, 11, 1000 + i, wire::Pose::default(), 200);
        }
        assert_eq!(st.remotes[&11].samples.len(), 64);
        assert_eq!(st.remotes[&11].samples.front().unwrap().0, 1000 + 6);
        assert_eq!(st.remotes[&11].samples.back().unwrap().0, 1069);
        assert_eq!(st.remotes[&11].pose_stats.poses, 70);
    }
}
