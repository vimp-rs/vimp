use crate::emotesync;
use crate::script_world;
use crate::scriptpeds;
use crate::scripts::env::{Entity, Networked};

pub trait Host: script_world::Host {
    fn to_key(&mut self, entity: Entity) -> u64;
    fn to_entity(&mut self, key: u64) -> Entity;
}

pub fn networked<H: Host>(host: &mut H, world: &script_world::World) -> Vec<Networked> {
    let raw = script_world::networked_entities(host, world);
    let mut out = Vec::with_capacity(raw.len());
    for n in raw {
        out.push(Networked {
            entity: host.to_entity(n.entity),
            net: n.net,
            owner: n.owner,
            vehicle: n.vehicle,
        });
    }
    out
}

pub fn pool<H: Host>(host: &mut H, world: &script_world::World, kind: i32) -> Vec<Entity> {
    let raw = script_world::entity_pool(host, world, kind);
    let mut out = Vec::with_capacity(raw.len());
    for key in raw {
        out.push(host.to_entity(key));
    }
    out
}

pub fn play_ped_anim<H: Host>(
    host: &mut H,
    peds: &scriptpeds::Registry<u64>,
    emote: &mut emotesync::EmoteSync,
    ped: Entity,
    dict: u32,
    clip: u32,
    duration_ms: i32,
) -> Result<(), &'static str> {
    let key = host.to_key(ped);
    script_world::script_ped_anim(host, peds, emote, key, dict, clip, duration_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refbudget::For;
    use crate::script_world::{NetEntity, World, WorldRemote};
    use crate::wire::{ENTITY_PED, ENTITY_PLAYER};
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        logs: Vec<String>,
        player: u64,
        exists: BTreeSet<u64>,
        coords: BTreeMap<u64, [f32; 3]>,
        f32s: BTreeMap<u64, f32>,
        u32s: BTreeMap<u64, u32>,
        pools: BTreeMap<i32, Vec<u64>>,
        pool_calls: Vec<(i32, usize)>,
        refs: BTreeMap<u64, Option<u64>>,
        ref_calls: Vec<(u64, For)>,
        version: u32,
        ref_broken: bool,
        dead: BTreeSet<u64>,
        valid_peds: BTreeSet<u64>,
        dicts: BTreeMap<u32, bool>,
        play_on: bool,
        orders: BTreeMap<u64, bool>,
        scripted_ok: bool,
        scripted: Vec<(u64, [u8; scriptpeds::K_ANIM_BLOCK])>,
        now: u64,
        entities: BTreeMap<u64, Entity>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                player: 0,
                exists: BTreeSet::new(),
                coords: BTreeMap::new(),
                f32s: BTreeMap::new(),
                u32s: BTreeMap::new(),
                pools: BTreeMap::new(),
                pool_calls: Vec::new(),
                refs: BTreeMap::new(),
                ref_calls: Vec::new(),
                version: script_world::K_GAME_VERSION,
                ref_broken: false,
                dead: BTreeSet::new(),
                valid_peds: BTreeSet::new(),
                dicts: BTreeMap::new(),
                play_on: true,
                orders: BTreeMap::new(),
                scripted_ok: true,
                scripted: Vec::new(),
                now: 500,
                entities: BTreeMap::new(),
            }
        }

        fn bind(&mut self, key: u64, b: u64) {
            self.entities.insert(key, Entity { a: key, b });
        }
    }

    impl emotesync::Host for Mock {
        fn my_id(&mut self) -> i32 {
            1
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            now as u32
        }
        fn ped_valid(&mut self, ped: u64) -> bool {
            self.valid_peds.contains(&ped)
        }
        fn entity_dead(&mut self, ped: u64) -> bool {
            self.dead.contains(&ped)
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            false
        }
        fn ped_ragdoll(&mut self, _ped: u64) -> bool {
            false
        }
        fn dict_exists(&mut self, dict: u32) -> bool {
            self.dicts.contains_key(&dict)
        }
        fn dict_loaded(&mut self, dict: u32) -> bool {
            self.dicts.get(&dict).copied().unwrap_or(false)
        }
        fn playing_anim(&mut self, _ped: u64, _dict: u32, _clip: u32) -> i32 {
            0
        }
        fn play_on(&mut self, _ped: u64, _dict: u32, _clip: u32, _duration_ms: i32) -> bool {
            self.play_on
        }
        fn request_dict(&mut self, _dict: u32) -> bool {
            true
        }
        fn stop_anim(&mut self, _ped: u64, _dict: u32, _clip: u32) -> bool {
            true
        }
        fn ped_id(&mut self, ped: u64) -> u32 {
            ped as u32
        }
        fn push_node(&mut self, _to: u16, _node: u8, _data: Vec<u8>) {}
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    impl script_world::Host for Mock {
        fn player_ped(&mut self) -> u64 {
            self.player
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.coords
                .get(&entity)
                .copied()
                .unwrap_or([0.0, 0.0, 0.0])
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn ref_broken(&mut self) -> bool {
            self.ref_broken
        }
        fn pool_entries(&mut self, kind: i32, limit: usize) -> Vec<u64> {
            self.pool_calls.push((kind, limit));
            self.pools.get(&kind).cloned().unwrap_or_default()
        }
        fn read_f32(&mut self, addr: u64) -> Option<f32> {
            self.f32s.get(&addr).copied()
        }
        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.u32s.get(&addr).copied()
        }
        fn ref_of(&mut self, ptr: u64, who: For) -> Option<u64> {
            self.ref_calls.push((ptr, who));
            self.refs.get(&ptr).copied().flatten()
        }
        fn takes_orders(&mut self, ped: u64) -> bool {
            self.orders.get(&ped).copied().unwrap_or(true)
        }
        fn play_scripted(&mut self, ped: u64, block: &[u8; scriptpeds::K_ANIM_BLOCK]) -> bool {
            self.scripted.push((ped, *block));
            self.scripted_ok
        }
    }

    impl Host for Mock {
        fn to_key(&mut self, entity: Entity) -> u64 {
            self.entities
                .iter()
                .find(|(_, e)| **e == entity)
                .map(|(k, _)| *k)
                .unwrap_or(0)
        }
        fn to_entity(&mut self, key: u64) -> Entity {
            self.entities.get(&key).copied().unwrap_or_default()
        }
    }

    fn ent(entity: u64, net: u16) -> NetEntity {
        NetEntity { entity, net }
    }

    fn remote(ped: u64, kind: u8, spawned: bool, left: bool) -> WorldRemote {
        WorldRemote {
            ped,
            kind,
            spawned,
            left,
        }
    }

    #[test]
    fn networked_maps_world_keys_to_env_entities() {
        let mut h = Mock::new();
        let mut w = World::default();
        assert!(networked(&mut h, &w).is_empty());

        w.my_id = 42;
        w.net_owner.insert(7, 3);
        w.net_owner.insert(8, 4);
        h.player = 100;
        w.remotes.insert(20, remote(101, ENTITY_PLAYER, true, false));
        w.remotes.insert(21, remote(102, ENTITY_PED, true, false));
        w.my_vehicles.insert(1, ent(110, 7));
        w.traffic.insert(2, ent(120, 8));
        for (k, b) in [(100, 1), (101, 2), (102, 3), (110, 4), (120, 5)] {
            h.bind(k, b);
            h.exists.insert(k);
        }
        let got = networked(&mut h, &w);
        assert_eq!(
            got,
            vec![
                Networked {
                    entity: Entity { a: 100, b: 1 },
                    net: 42,
                    owner: 42,
                    vehicle: false,
                },
                Networked {
                    entity: Entity { a: 101, b: 2 },
                    net: 20,
                    owner: 20,
                    vehicle: false,
                },
                Networked {
                    entity: Entity { a: 102, b: 3 },
                    net: 21,
                    owner: 0,
                    vehicle: false,
                },
                Networked {
                    entity: Entity { a: 110, b: 4 },
                    net: 7,
                    owner: 3,
                    vehicle: true,
                },
                Networked {
                    entity: Entity { a: 120, b: 5 },
                    net: 8,
                    owner: 4,
                    vehicle: true,
                },
            ]
        );
    }

    #[test]
    fn pool_maps_pool_entries_and_falls_back_to_networked_on_wrong_build() {
        let mut h = Mock::new();
        let mut w = World::default();
        h.bind(40, 9);
        h.pools.insert(2, vec![40]);
        h.refs.insert(40, Some(40));
        h.exists.insert(40);
        assert_eq!(pool(&mut h, &w, 2), vec![Entity { a: 40, b: 9 }]);
        assert_eq!(h.pool_calls, vec![(2, script_world::K_POOL_LIMIT)]);
        assert_eq!(h.ref_calls, vec![(40, For::Client)]);

        let mut h = Mock::new();
        h.version = 1;
        h.bind(60, 3);
        h.exists.insert(60);
        w.my_id = 2;
        w.traffic.insert(1, ent(60, 7));
        w.npcs.insert(2, ent(61, 8));
        assert_eq!(pool(&mut h, &w, 2), vec![Entity { a: 60, b: 3 }]);
        assert!(h.pool_calls.is_empty());
        assert!(pool(&mut h, &w, 3).is_empty());
    }

    #[test]
    fn play_ped_anim_routes_own_ped_through_emote_sync() {
        let mut h = Mock::new();
        h.player = 100;
        h.valid_peds.insert(100);
        h.dicts.insert(0xAAAA, true);
        h.bind(100, 5);
        let peds = scriptpeds::Registry::<u64>::default();
        let mut emote = emotesync::EmoteSync::new();
        let ped = Entity { a: 100, b: 5 };
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 500),
            Ok(())
        );
        assert_eq!(h.scripted.len(), 0);

        let mut h = Mock::new();
        h.player = 100;
        h.valid_peds.insert(100);
        h.bind(100, 5);
        let mut emote = emotesync::EmoteSync::new();
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 500),
            Err("the dictionary is not loaded")
        );
    }

    #[test]
    fn play_ped_anim_checks_script_peds_and_reports_reasons() {
        let mut h = Mock::new();
        h.player = 100;
        h.bind(100, 1);
        h.bind(200, 2);
        let mut peds = scriptpeds::Registry::<u64>::default();
        peds.ask(7, "res");
        assert!(peds.made(7, 200));
        let ped = Entity { a: 200, b: 2 };
        let mut emote = emotesync::EmoteSync::new();
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 300),
            Err("the ped is gone")
        );
        assert_eq!(
            play_ped_anim(
                &mut h,
                &peds,
                &mut emote,
                Entity { a: 300, b: 0 },
                0xAAAA,
                0xBBBB,
                300
            ),
            Err("not your own ped, nor one CreatePed made")
        );
        h.exists.insert(200);
        h.dead.insert(200);
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 300),
            Err("the ped is dead")
        );
        h.dead.remove(&200);
        h.orders.insert(200, false);
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 300),
            Err("the ped is too far away")
        );
        h.orders.insert(200, true);
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 300),
            Err("the dictionary is not loaded")
        );
        h.dicts.insert(0xAAAA, true);
        assert_eq!(
            play_ped_anim(&mut h, &peds, &mut emote, ped, 0xAAAA, 0xBBBB, 300),
            Ok(())
        );
        let (played, block) = &h.scripted[0];
        assert_eq!(*played, 200);
        let mut want = [0u8; scriptpeds::K_ANIM_BLOCK];
        scriptpeds::anim_params(&mut want, 0xAAAA, 0xBBBB, 300);
        assert_eq!(*block, want);
    }
}
