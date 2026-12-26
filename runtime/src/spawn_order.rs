use std::collections::BTreeMap;

use crate::wire;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CopyRemote {
    pub kind: u8,
    pub spawned: bool,
    pub stale: bool,
    pub samples: Vec<[f32; 3]>,
}

pub trait Host {
    fn spawn_orphans(&mut self);
    fn entity_coords(&mut self, me: u64) -> [f32; 3];
    fn reset_order_budget(&mut self);
    fn delay_step(&mut self, id: u16, now: u64);
    fn now_ms(&mut self) -> u64;
    fn drive(&mut self, id: u16, now: u64, mine: [f32; 3]);
    fn car_copies_max(&mut self) -> i32;
    fn try_spawn(&mut self, id: u16, now: u64) -> bool;
}

pub fn spawn_ordered_copies<H: Host>(
    host: &mut H,
    remotes: &mut BTreeMap<u16, CopyRemote>,
    me: Option<u64>,
    now: u64,
) {
    host.spawn_orphans();
    let Some(me) = me else {
        return;
    };
    let mine = host.entity_coords(me);
    let mut pending: Vec<(f32, u16)> = Vec::new();
    let mut cars_made: i32 = 0;
    host.reset_order_budget();
    for (&id, rm) in remotes.iter_mut() {
        host.delay_step(id, now);
        if rm.stale {
            continue;
        }
        if !rm.spawned {
            let mut d = 0.0f32;
            if let Some(at) = rm.samples.last() {
                let dx = at[0] - mine[0];
                let dy = at[1] - mine[1];
                let dz = at[2] - mine[2];
                d = dx * dx + dy * dy + dz * dz;
            }
            pending.push((d, id));
            continue;
        }
        if rm.kind == wire::ENTITY_VEHICLE {
            cars_made += 1;
        }
        let t = host.now_ms();
        host.drive(id, t, mine);
    }
    pending.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    let max_cars = host.car_copies_max();
    for (_, id) in pending {
        let rm = remotes.get(&id).unwrap();
        if rm.kind == wire::ENTITY_VEHICLE && cars_made >= max_cars {
            continue;
        }
        if host.try_spawn(id, now) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        mine: [f32; 3],
        now_ms: u64,
        max_cars: i32,
        spawn_results: BTreeMap<u16, bool>,
    }

    impl Host for Mock {
        fn spawn_orphans(&mut self) {
            self.calls.push("spawn_orphans".into());
        }
        fn entity_coords(&mut self, me: u64) -> [f32; 3] {
            self.calls.push(format!("coords {}", me));
            self.mine
        }
        fn reset_order_budget(&mut self) {
            self.calls.push("reset_order_budget".into());
        }
        fn delay_step(&mut self, id: u16, now: u64) {
            self.calls.push(format!("delay {} {}", id, now));
        }
        fn now_ms(&mut self) -> u64 {
            self.now_ms += 1;
            self.calls.push("now_ms".into());
            self.now_ms
        }
        fn drive(&mut self, id: u16, now: u64, mine: [f32; 3]) {
            self.calls.push(format!(
                "drive {} {} {:.1},{:.1},{:.1}",
                id, now, mine[0], mine[1], mine[2]
            ));
        }
        fn car_copies_max(&mut self) -> i32 {
            self.calls.push("car_copies_max".into());
            self.max_cars
        }
        fn try_spawn(&mut self, id: u16, now: u64) -> bool {
            self.calls.push(format!("try_spawn {} {}", id, now));
            *self.spawn_results.get(&id).unwrap_or(&false)
        }
    }

    fn remote(kind: u8, spawned: bool, sample: Option<[f32; 3]>) -> CopyRemote {
        CopyRemote {
            kind,
            spawned,
            stale: false,
            samples: sample.into_iter().collect(),
        }
    }

    #[test]
    fn spawns_nearest_first_with_zero_distance_without_samples() {
        let mut h = Mock {
            mine: [10.0, 0.0, 0.0],
            ..Default::default()
        };
        let mut remotes = BTreeMap::new();
        remotes.insert(1, remote(wire::ENTITY_PED, false, Some([20.0, 0.0, 0.0])));
        remotes.insert(2, remote(wire::ENTITY_PED, false, None));
        remotes.insert(3, remote(wire::ENTITY_PED, false, Some([11.0, 0.0, 0.0])));
        remotes.insert(4, remote(wire::ENTITY_PED, false, Some([20.0, 0.0, 0.0])));
        spawn_ordered_copies(&mut h, &mut remotes, Some(9), 500);
        assert_eq!(h.calls[0], "spawn_orphans");
        assert_eq!(h.calls[1], "coords 9");
        assert_eq!(h.calls[2], "reset_order_budget");
        let spawns: Vec<&String> = h.calls.iter().filter(|c| c.starts_with("try_spawn")).collect();
        assert_eq!(
            spawns,
            vec![
                &"try_spawn 2 500".to_string(),
                &"try_spawn 3 500".to_string(),
                &"try_spawn 1 500".to_string(),
                &"try_spawn 4 500".to_string(),
            ]
        );
        assert!(h.calls.contains(&"delay 1 500".to_string()));
        assert!(h.calls.contains(&"delay 4 500".to_string()));
    }

    #[test]
    fn first_successful_spawn_breaks_the_pending_loop() {
        let mut h = Mock {
            mine: [0.0; 3],
            spawn_results: [(2, true)].into_iter().collect(),
            ..Default::default()
        };
        let mut remotes = BTreeMap::new();
        remotes.insert(1, remote(wire::ENTITY_PED, false, Some([1.0, 0.0, 0.0])));
        remotes.insert(2, remote(wire::ENTITY_PED, false, Some([2.0, 0.0, 0.0])));
        remotes.insert(3, remote(wire::ENTITY_PED, false, Some([3.0, 0.0, 0.0])));
        spawn_ordered_copies(&mut h, &mut remotes, Some(1), 10);
        let spawns: Vec<&String> = h.calls.iter().filter(|c| c.starts_with("try_spawn")).collect();
        assert_eq!(spawns.len(), 2);
        assert_eq!(spawns[0], "try_spawn 1 10");
        assert_eq!(spawns[1], "try_spawn 2 10");
    }

    #[test]
    fn stale_remote_is_delayed_only_and_never_driven_or_spawned() {
        let mut h = Mock {
            mine: [0.0; 3],
            ..Default::default()
        };
        let mut remotes = BTreeMap::new();
        let mut stale_spawned = remote(wire::ENTITY_PLAYER, true, None);
        stale_spawned.stale = true;
        remotes.insert(1, stale_spawned);
        let mut stale_pending = remote(wire::ENTITY_PED, false, Some([0.0; 3]));
        stale_pending.stale = true;
        remotes.insert(2, stale_pending);
        spawn_ordered_copies(&mut h, &mut remotes, Some(9), 20);
        assert!(h.calls.contains(&"delay 1 20".to_string()));
        assert!(h.calls.contains(&"delay 2 20".to_string()));
        assert!(!h.calls.iter().any(|c| c.starts_with("drive") || c.starts_with("try_spawn")));
        assert!(!h.calls.contains(&"now_ms".to_string()));
    }

    #[test]
    fn spawned_remotes_are_driven_with_own_mine_coords_while_unspawned_queue() {
        let mut h = Mock {
            mine: [3.0, 4.0, 5.0],
            now_ms: 1000,
            ..Default::default()
        };
        let mut remotes = BTreeMap::new();
        remotes.insert(4, remote(wire::ENTITY_VEHICLE, true, None));
        remotes.insert(5, remote(wire::ENTITY_PED, false, Some([0.0; 3])));
        remotes.insert(6, remote(wire::ENTITY_PLAYER, true, None));
        remotes.insert(7, remote(wire::ENTITY_PLAYER, true, None));
        spawn_ordered_copies(&mut h, &mut remotes, Some(9), 50);
        let drives: Vec<&String> = h.calls.iter().filter(|c| c.starts_with("drive")).collect();
        assert_eq!(
            drives,
            vec![
                &"drive 4 1001 3.0,4.0,5.0".to_string(),
                &"drive 6 1002 3.0,4.0,5.0".to_string(),
                &"drive 7 1003 3.0,4.0,5.0".to_string(),
            ]
        );
        let spawns: Vec<&String> = h.calls.iter().filter(|c| c.starts_with("try_spawn")).collect();
        assert_eq!(spawns, vec![&"try_spawn 5 50".to_string()]);
    }

    #[test]
    fn car_copy_cap_skips_far_vehicles_but_still_spawns_peds() {
        let mut h = Mock {
            mine: [0.0; 3],
            max_cars: 2,
            ..Default::default()
        };
        let mut remotes = BTreeMap::new();
        remotes.insert(1, remote(wire::ENTITY_VEHICLE, true, None));
        remotes.insert(2, remote(wire::ENTITY_VEHICLE, true, None));
        remotes.insert(3, remote(wire::ENTITY_VEHICLE, false, Some([1.0, 0.0, 0.0])));
        remotes.insert(4, remote(wire::ENTITY_PED, false, Some([2.0, 0.0, 0.0])));
        remotes.insert(5, remote(wire::ENTITY_VEHICLE, false, Some([0.5, 0.0, 0.0])));
        spawn_ordered_copies(&mut h, &mut remotes, Some(1), 30);
        let spawns: Vec<&String> = h.calls.iter().filter(|c| c.starts_with("try_spawn")).collect();
        assert_eq!(spawns, vec![&"try_spawn 4 30".to_string()]);
    }

    #[test]
    fn empty_remotes_still_runs_frame_setup_and_missing_player_does_it_all() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(1, remote(wire::ENTITY_PED, false, None));
        spawn_ordered_copies(&mut h, &mut remotes, None, 5);
        assert_eq!(h.calls, vec!["spawn_orphans"]);

        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        spawn_ordered_copies(&mut h, &mut remotes, Some(1), 5);
        assert_eq!(
            h.calls,
            vec!["spawn_orphans", "coords 1", "reset_order_budget", "car_copies_max"]
        );
    }
}
