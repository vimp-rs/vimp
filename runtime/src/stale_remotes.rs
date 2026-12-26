use std::collections::BTreeMap;

use crate::blend;
use crate::wire;

pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_STALE_MS: u64 = 5000;
pub const K_FORGOTTEN_MS: u64 = 60000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SweepRemote {
    pub name: String,
    pub kind: u8,
    pub last_seen: u64,
    pub left: bool,
    pub stale: bool,
    pub stale_since: u64,
    pub samples: Vec<u32>,
    pub events: Vec<u32>,
    pub teleports: Vec<u32>,
    pub blend: blend::Offset,
    pub player_spawn_epoch: u32,
}

pub trait Host {
    fn log(&mut self, line: String);
    fn suspend_phone(&mut self, id: u16, now: u64);
    fn delete_ped(&mut self, id: u16);
    fn bump_player_occurrence(&mut self) -> u32;
    fn csync_forget(&mut self, id: u16);
}

pub fn sweep_remotes<H: Host>(
    host: &mut H,
    remotes: &mut BTreeMap<u16, SweepRemote>,
    now: u64,
) {
    let ids: Vec<u16> = remotes.keys().copied().collect();
    for id in ids {
        let rm = remotes.get_mut(&id).unwrap();
        let stale =
            id != K_MIRROR_ID && rm.last_seen != 0 && now.wrapping_sub(rm.last_seen) > K_STALE_MS;
        if stale && !rm.left && !rm.stale {
            host.log(format!(
                "player {} ({}): no news for 5 s, removed (kept 60 s in case its news comes again)",
                id, rm.name
            ));
            host.suspend_phone(id, now);
            host.delete_ped(id);
            rm.stale = true;
            if rm.kind == wire::ENTITY_PLAYER {
                rm.player_spawn_epoch = host.bump_player_occurrence();
                host.csync_forget(id);
            }
            rm.stale_since = now;
            rm.samples.clear();
            rm.events.clear();
            rm.teleports.clear();
            blend::reset(&mut rm.blend);
        }
        if rm.left || (rm.stale && now.wrapping_sub(rm.stale_since) > K_FORGOTTEN_MS) {
            host.delete_ped(id);
            remotes.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        occurrence: u32,
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
        fn suspend_phone(&mut self, id: u16, now: u64) {
            self.calls.push(format!("suspend_phone {} {}", id, now));
        }
        fn delete_ped(&mut self, id: u16) {
            self.calls.push(format!("delete_ped {}", id));
        }
        fn bump_player_occurrence(&mut self) -> u32 {
            self.occurrence = self.occurrence.wrapping_add(1);
            self.calls.push(format!("occurrence {}", self.occurrence));
            self.occurrence
        }
        fn csync_forget(&mut self, id: u16) {
            self.calls.push(format!("csync_forget {}", id));
        }
    }

    fn remote(name: &str, kind: u8, last_seen: u64) -> SweepRemote {
        SweepRemote {
            name: name.into(),
            kind,
            last_seen,
            samples: vec![100, 200],
            events: vec![150],
            teleports: vec![175],
            blend: blend::Offset {
                off: [1.0, 2.0, 3.0],
                at: 500,
                have: true,
                blends: 4,
                largest: 0.75,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn fresh_presence_is_not_swept_and_boundary_is_strict() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(7, remote("ann", wire::ENTITY_PLAYER, 1000));
        remotes.insert(8, remote("bob", wire::ENTITY_VEHICLE, 1000));
        sweep_remotes(&mut h, &mut remotes, 6000);
        assert_eq!(remotes.len(), 2);
        assert!(h.calls.is_empty());

        sweep_remotes(&mut h, &mut remotes, 6001);
        assert_eq!(remotes.len(), 2);
        assert_eq!(h.calls.len(), 8);
        assert_eq!(
            h.logs,
            vec![
                "player 7 (ann): no news for 5 s, removed (kept 60 s in case its news comes again)",
                "player 8 (bob): no news for 5 s, removed (kept 60 s in case its news comes again)",
            ]
        );
        assert_eq!(
            h.calls,
            vec![
                "log",
                "suspend_phone 7 6001",
                "delete_ped 7",
                "occurrence 1",
                "csync_forget 7",
                "log",
                "suspend_phone 8 6001",
                "delete_ped 8",
            ]
        );
    }

    #[test]
    fn stale_copy_clears_queues_and_blend_while_keeping_counters() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(3, remote("cars", wire::ENTITY_VEHICLE, 1000));
        sweep_remotes(&mut h, &mut remotes, 7000);
        let rm = remotes.get(&3).unwrap();
        assert!(rm.stale);
        assert_eq!(rm.stale_since, 7000);
        assert!(rm.samples.is_empty());
        assert!(rm.events.is_empty());
        assert!(rm.teleports.is_empty());
        assert!(!rm.blend.have);
        assert_eq!(rm.blend.at, 0);
        assert_eq!(rm.blend.off, [0.0; 3]);
        assert_eq!(rm.blend.blends, 4);
        assert_eq!(rm.blend.largest, 0.75);
        assert_eq!(rm.player_spawn_epoch, 0);
        assert_eq!(h.occurrence, 0);
    }

    #[test]
    fn player_stale_begins_a_new_spawn_epoch_then_forgets_nothing() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(10, remote("eve", wire::ENTITY_PLAYER, 1000));
        sweep_remotes(&mut h, &mut remotes, 6001);
        assert_eq!(remotes[&10].player_spawn_epoch, 1);
        assert_eq!(h.occurrence, 1);
        assert!(h.calls.contains(&"csync_forget 10".to_string()));

        let mut h2 = Mock::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(11, remote("far", wire::ENTITY_PLAYER, 0));
        sweep_remotes(&mut h2, &mut remotes, 99999);
        assert_eq!(remotes[&11].player_spawn_epoch, 0);
        assert!(!remotes[&11].stale);
        assert!(h2.calls.is_empty());
    }

    #[test]
    fn stale_record_is_kept_until_sixty_seconds_then_erased_once() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(5, remote("pat", wire::ENTITY_PLAYER, 1000));
        sweep_remotes(&mut h, &mut remotes, 6001);
        h.calls.clear();
        sweep_remotes(&mut h, &mut remotes, 66001);
        assert_eq!(remotes.len(), 1);
        assert!(h.calls.is_empty());
        sweep_remotes(&mut h, &mut remotes, 66002);
        assert!(remotes.is_empty());
        assert_eq!(h.calls, vec!["delete_ped 5"]);
    }

    #[test]
    fn already_stale_remote_is_not_announced_again_and_mirror_is_exempt() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        let mut already = remote("old", wire::ENTITY_PLAYER, 1000);
        already.stale = true;
        already.stale_since = 4000;
        remotes.insert(1, already);
        remotes.insert(K_MIRROR_ID, remote("mirror", wire::ENTITY_PLAYER, 1000));
        sweep_remotes(&mut h, &mut remotes, 9000);
        assert!(h.calls.is_empty());
        assert_eq!(remotes.len(), 2);

        sweep_remotes(&mut h, &mut remotes, 64001);
        assert_eq!(remotes.len(), 1);
        assert_eq!(h.calls, vec!["delete_ped 1"]);
        h.calls.clear();
        sweep_remotes(&mut h, &mut remotes, 64002);
        assert!(h.calls.is_empty());
        assert_eq!(remotes.len(), 1);
        assert!(remotes.contains_key(&K_MIRROR_ID));
    }

    #[test]
    fn left_remote_is_erased_even_with_fresh_news_or_already_stale() {
        let mut h = Mock::default();
        let mut remotes = BTreeMap::new();
        let mut fresh = remote("gone", wire::ENTITY_PLAYER, 1000);
        fresh.left = true;
        remotes.insert(4, fresh);
        let mut old = remote("older", wire::ENTITY_VEHICLE, 0);
        old.left = true;
        old.stale = true;
        old.stale_since = 1;
        remotes.insert(2, old);
        sweep_remotes(&mut h, &mut remotes, 1001);
        assert!(remotes.is_empty());
        assert_eq!(h.calls, vec!["delete_ped 2", "delete_ped 4"]);
    }
}
