use std::collections::BTreeMap;

use crate::pass_tick::{set_step, PassState};
use crate::spawn_order::{self, CopyRemote};
use crate::vehicle_grants::{self, GrantState};

pub trait Host: spawn_order::Host + vehicle_grants::Host {}

pub fn tick_remotes<H: Host>(
    host: &mut H,
    state: &mut PassState,
    remotes: &mut BTreeMap<u16, CopyRemote>,
    grants: &mut GrantState,
    me: Option<u64>,
    now: u64,
) {
    set_step(state, "remotes");
    spawn_order::spawn_ordered_copies(host, remotes, me, now);
    vehicle_grants::finish_vehicle_grants(host, grants, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle_grants::{GrantRemote, Host as GrantHost};
    use crate::vehicle_owner::VehInfo;
    use std::collections::BTreeMap;

    struct Mock {
        events: Vec<String>,
        logs: Vec<String>,
        mine: [f32; 3],
        max_cars: i32,
        my_id: i32,
        existing: Vec<u64>,
        spawn_result: bool,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                logs: Vec::new(),
                mine: [10.0, 20.0, 3.0],
                max_cars: 10,
                my_id: 5,
                existing: vec![100],
                spawn_result: true,
            }
        }
    }

    impl spawn_order::Host for Mock {
        fn spawn_orphans(&mut self) {
            self.events.push("spawn_orphans".into());
        }
        fn entity_coords(&mut self, _me: u64) -> [f32; 3] {
            self.events.push("coords".into());
            self.mine
        }
        fn reset_order_budget(&mut self) {
            self.events.push("budget".into());
        }
        fn delay_step(&mut self, id: u16, now: u64) {
            self.events.push(format!("delay {} {}", id, now));
        }
        fn now_ms(&mut self) -> u64 {
            self.events.push("now_ms".into());
            4242
        }
        fn drive(&mut self, id: u16, now: u64, _mine: [f32; 3]) {
            self.events.push(format!("drive {} {}", id, now));
        }
        fn car_copies_max(&mut self) -> i32 {
            self.events.push("car_copies_max".into());
            self.max_cars
        }
        fn try_spawn(&mut self, id: u16, now: u64) -> bool {
            self.events.push(format!("try_spawn {} {}", id, now));
            self.spawn_result
        }
    }

    impl GrantHost for Mock {
        fn my_id(&mut self) -> i32 {
            self.events.push("my_id".into());
            self.my_id
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.events.push(format!("entity_exists {}", entity));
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
            false
        }
        fn log(&mut self, line: String) {
            self.events.push("log".into());
            self.logs.push(line);
        }
    }

    impl Host for Mock {}

    fn remote(kind: u8, spawned: bool) -> CopyRemote {
        CopyRemote {
            kind,
            spawned,
            stale: false,
            samples: Vec::new(),
        }
    }

    fn ready_vehicle() -> GrantRemote {
        GrantRemote {
            kind: crate::wire::ENTITY_VEHICLE,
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
    fn valid_me_spawns_ordered_copies_then_finishes_grants() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(1, remote(crate::wire::ENTITY_VEHICLE, true));
        remotes.insert(2, remote(crate::wire::ENTITY_PLAYER, false));
        let mut grants = GrantState::default();
        grants.deferred.insert(30, 7);
        grants.veh_info.insert(
            30,
            VehInfo {
                owner: 5,
                epoch: 7,
                seats: BTreeMap::new(),
            },
        );
        tick_remotes(&mut h, &mut s, &mut remotes, &mut grants, Some(55), 900);
        assert_eq!(s.step, "remotes");
        assert_eq!(
            h.events,
            vec![
                "spawn_orphans".to_string(),
                "coords".to_string(),
                "budget".to_string(),
                "delay 1 900".to_string(),
                "now_ms".to_string(),
                "drive 1 4242".to_string(),
                "delay 2 900".to_string(),
                "car_copies_max".to_string(),
                "try_spawn 2 900".to_string(),
                "my_id".to_string(),
            ]
        );
        assert_eq!(grants.deferred.get(&30), Some(&7));
    }

    #[test]
    fn invalid_me_still_spawns_orphans_and_finishes_grants() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(1, remote(crate::wire::ENTITY_VEHICLE, true));
        let mut grants = GrantState::default();
        tick_remotes(&mut h, &mut s, &mut remotes, &mut grants, None, 900);
        assert_eq!(s.step, "remotes");
        assert_eq!(h.events, vec!["spawn_orphans".to_string(), "my_id".to_string()]);
    }

    #[test]
    fn offline_drops_deferred_grants_after_ordered_copies() {
        let mut h = Mock::new();
        h.my_id = -1;
        let mut s = PassState::default();
        let mut remotes = BTreeMap::new();
        let mut grants = GrantState::default();
        grants.deferred.insert(30, 7);
        grants.veh_info.insert(
            30,
            VehInfo {
                owner: 5,
                epoch: 7,
                seats: BTreeMap::new(),
            },
        );
        tick_remotes(&mut h, &mut s, &mut remotes, &mut grants, None, 900);
        assert!(grants.deferred.is_empty());
        assert_eq!(h.events, vec!["spawn_orphans".to_string(), "my_id".to_string()]);
    }

    #[test]
    fn ready_deferred_copy_is_promoted_and_removed() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        let mut remotes = BTreeMap::new();
        let mut grants = GrantState::default();
        grants.deferred.insert(30, 7);
        grants.remotes.insert(30, ready_vehicle());
        grants.veh_info.insert(
            30,
            VehInfo {
                owner: 5,
                epoch: 7,
                seats: BTreeMap::new(),
            },
        );
        tick_remotes(&mut h, &mut s, &mut remotes, &mut grants, None, 900);
        assert!(grants.deferred.is_empty());
        assert_eq!(
            h.events,
            vec![
                "spawn_orphans".to_string(),
                "my_id".to_string(),
                "entity_exists 100".to_string(),
                "traffic_owner 30 5".to_string(),
                "entity_exists 100".to_string(),
                "invincible 100 false".to_string(),
                "collision 100".to_string(),
                "log".to_string(),
            ]
        );
        assert_eq!(
            h.logs,
            vec!["owner: vehicle 30: our copy is ours to drive now (our vehicle 1)"]
        );
        let mine = grants.my_vehicles.get(&1).unwrap();
        assert_eq!(mine.veh, 100);
        assert_eq!(mine.net, 30);
        assert_eq!(mine.model, 22);
        assert_eq!(mine.last_near, 900);
        assert_eq!(mine.epoch, 7);
        assert!(mine.handed);
        assert_eq!(grants.next_local, 2);
    }
}
