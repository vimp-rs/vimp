use std::collections::BTreeMap;

use crate::emotesync::{self, EmoteSync};
use crate::refbudget::For;
use crate::scriptpeds::{self, Registry};
use crate::wire::{ENTITY_PED, ENTITY_PLAYER, ENTITY_VEHICLE};

pub const K_GAME_VERSION: u32 = 1_794_606_036;
pub const K_CELL_M: f32 = 32.0;
pub const K_POOL_LIMIT: usize = 8192;
pub const K_FAR_OFF: f32 = 1e30;
pub const K_X_OFF: u64 = 0x70;
pub const K_Y_OFF: u64 = 0x74;
pub const K_Z_OFF: u64 = 0x78;
pub const K_CELL_OFF: u64 = 0x7C;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetEntity {
    pub entity: u64,
    pub net: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldRemote {
    pub ped: u64,
    pub kind: u8,
    pub spawned: bool,
    pub left: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub my_id: i32,
    pub my_vehicles: BTreeMap<u16, NetEntity>,
    pub traffic: BTreeMap<u16, NetEntity>,
    pub npcs: BTreeMap<u16, NetEntity>,
    pub remotes: BTreeMap<u16, WorldRemote>,
    pub net_owner: BTreeMap<u16, u16>,
}

impl Default for World {
    fn default() -> Self {
        World {
            my_id: -1,
            my_vehicles: BTreeMap::new(),
            traffic: BTreeMap::new(),
            npcs: BTreeMap::new(),
            remotes: BTreeMap::new(),
            net_owner: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Networked {
    pub entity: u64,
    pub net: i32,
    pub owner: i32,
    pub vehicle: bool,
}

pub trait Host: emotesync::Host {
    fn player_ped(&mut self) -> u64;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn game_version(&mut self) -> u32;
    fn ref_broken(&mut self) -> bool;
    fn pool_entries(&mut self, kind: i32, limit: usize) -> Vec<u64>;
    fn read_f32(&mut self, addr: u64) -> Option<f32>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn ref_of(&mut self, ptr: u64, who: For) -> Option<u64>;
    fn takes_orders(&mut self, ped: u64) -> bool;
    fn play_scripted(&mut self, ped: u64, block: &[u8; scriptpeds::K_ANIM_BLOCK]) -> bool;
}

pub fn shared_vehicle_net(world: &World, v: u64) -> (u16, bool) {
    if v == 0 {
        return (0, false);
    }
    for mv in world.my_vehicles.values() {
        if mv.entity == v {
            return (mv.net, true);
        }
    }
    for sv in world.traffic.values() {
        if sv.entity == v {
            return (sv.net, true);
        }
    }
    for (net, rm) in &world.remotes {
        if rm.kind == ENTITY_VEHICLE && rm.spawned && !rm.left && rm.ped == v && *net < 0xFF00 {
            return (*net, true);
        }
    }
    (0, false)
}

fn add_networked<H: Host>(
    host: &mut H,
    world: &World,
    out: &mut Vec<Networked>,
    entity: u64,
    net: u16,
    kind: u8,
) {
    if net == 0 || net >= 0xFF00 || entity == 0 || !host.entity_exists(entity) {
        return;
    }
    let owner = if kind == ENTITY_PLAYER {
        net as i32
    } else {
        world.net_owner.get(&net).copied().unwrap_or(0) as i32
    };
    out.push(Networked {
        entity,
        net: net as i32,
        owner,
        vehicle: kind == ENTITY_VEHICLE,
    });
}

pub fn networked_entities<H: Host>(host: &mut H, world: &World) -> Vec<Networked> {
    let mut out = Vec::new();
    if world.my_id < 0 {
        return out;
    }
    let me = host.player_ped();
    add_networked(host, world, &mut out, me, world.my_id as u16, ENTITY_PLAYER);
    for (net, rm) in &world.remotes {
        if rm.spawned && !rm.left {
            add_networked(host, world, &mut out, rm.ped, *net, rm.kind);
        }
    }
    for mv in world.my_vehicles.values() {
        add_networked(host, world, &mut out, mv.entity, mv.net, ENTITY_VEHICLE);
    }
    for car in world.traffic.values() {
        add_networked(host, world, &mut out, car.entity, car.net, ENTITY_VEHICLE);
    }
    for person in world.npcs.values() {
        add_networked(host, world, &mut out, person.entity, person.net, ENTITY_PED);
    }
    out
}

pub fn cell_pos<H: Host>(host: &mut H, e: u64) -> Option<[f32; 3]> {
    let mut x = host.read_f32(e.wrapping_add(K_X_OFF))?;
    let mut y = host.read_f32(e.wrapping_add(K_Y_OFF))?;
    let z = host.read_f32(e.wrapping_add(K_Z_OFF))?;
    let cell = host.read_u32(e.wrapping_add(K_CELL_OFF))?;
    let cx = (cell & 0xFFFF) as u16 as i16;
    let cy = (cell >> 16) as u16 as i16;
    if cx == i16::MIN || cy == i16::MIN {
        return None;
    }
    x += cx as f32 * K_CELL_M;
    y += cy as f32 * K_CELL_M;
    Some([x, y, z])
}

fn push_unique(out: &mut Vec<u64>, e: u64) {
    if !out.contains(&e) {
        out.push(e);
    }
}

pub fn entities_near<H: Host>(host: &mut H, world: &World, at: [f32; 3], radius: f32) -> Vec<u64> {
    let mut out = Vec::new();
    let within = |x: f32, y: f32, z: f32| {
        let x = x - at[0];
        let y = y - at[1];
        let z = z - at[2];
        x * x + y * y + z * z <= radius * radius
    };
    for n in networked_entities(host, world) {
        let c = host.entity_coords(n.entity);
        if within(c[0], c[1], c[2]) {
            push_unique(&mut out, n.entity);
        }
    }
    if host.game_version() != K_GAME_VERSION || host.ref_broken() {
        return out;
    }
    for kind in [2, 3] {
        for p in host.pool_entries(kind, K_POOL_LIMIT) {
            if let Some([x, y, z]) = cell_pos(host, p) {
                if within(x, y, z) {
                    if let Some(e) = host.ref_of(p, For::Client) {
                        push_unique(&mut out, e);
                    }
                }
            }
        }
    }
    out
}

pub fn our_vehicle(world: &World, e: u64) -> bool {
    for mv in world.my_vehicles.values() {
        if mv.net != 0 && mv.entity == e {
            return true;
        }
    }
    world
        .traffic
        .values()
        .any(|sv| sv.net != 0 && sv.entity == e)
}

pub fn entity_pool<H: Host>(host: &mut H, world: &World, kind: i32) -> Vec<u64> {
    let mut out = Vec::new();
    if host.game_version() != K_GAME_VERSION || host.ref_broken() {
        for n in networked_entities(host, world) {
            if kind == if n.vehicle { 2 } else { 3 } {
                out.push(n.entity);
            }
        }
        return out;
    }
    let mut entries = host.pool_entries(kind, K_POOL_LIMIT);
    let me = host.player_ped();
    if me != 0 && host.entity_exists(me) {
        let at = host.entity_coords(me);
        let mut by_distance: Vec<(f32, u64)> = Vec::with_capacity(entries.len());
        for &p in &entries {
            let d = match cell_pos(host, p) {
                Some([x, y, z]) => {
                    let x = x - at[0];
                    let y = y - at[1];
                    let z = z - at[2];
                    let d = x * x + y * y + z * z;
                    if d < K_FAR_OFF {
                        d
                    } else {
                        K_FAR_OFF
                    }
                }
                None => K_FAR_OFF,
            };
            by_distance.push((d, p));
        }
        by_distance.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (i, (_, p)) in by_distance.into_iter().enumerate() {
            entries[i] = p;
        }
    }
    let who = if kind == 2 || kind == 3 {
        For::Client
    } else {
        For::List
    };
    for p in entries {
        if let Some(e) = host.ref_of(p, who) {
            out.push(e);
        }
    }
    out
}

pub fn script_ped_anim<H: Host>(
    host: &mut H,
    peds: &Registry<u64>,
    emote: &mut EmoteSync,
    ped: u64,
    dict: u32,
    clip: u32,
    duration_ms: i32,
) -> Result<(), &'static str> {
    let me = host.player_ped();
    if me != 0 && ped == me {
        return emote.play(host, me, dict, clip, duration_ms);
    }
    let slot = peds.slot_of(&ped);
    if slot < 0 {
        return Err("not your own ped, nor one CreatePed made");
    }
    if !host.entity_exists(ped) {
        return Err("the ped is gone");
    }
    if host.entity_dead(ped) {
        return Err("the ped is dead");
    }
    if !host.takes_orders(ped) {
        return Err("the ped is too far away");
    }
    if !host.dict_loaded(dict) {
        return Err("the dictionary is not loaded");
    }
    let mut block = [0u8; scriptpeds::K_ANIM_BLOCK];
    scriptpeds::anim_params(&mut block, dict, clip, duration_ms);
    if host.play_scripted(ped, &block) {
        Ok(())
    } else {
        Err("the game failed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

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
                version: K_GAME_VERSION,
                ref_broken: false,
                dead: BTreeSet::new(),
                valid_peds: BTreeSet::new(),
                dicts: BTreeMap::new(),
                play_on: true,
                orders: BTreeMap::new(),
                scripted_ok: true,
                scripted: Vec::new(),
                now: 1000,
            }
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
            self.dicts.get(&dict).copied().unwrap_or(false)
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

    impl Host for Mock {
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

    fn cell_point(at: [f32; 3], cx: i16, cy: i16) -> [f32; 3] {
        [
            at[0] + cx as f32 * K_CELL_M,
            at[1] + cy as f32 * K_CELL_M,
            at[2],
        ]
    }

    #[test]
    fn shared_vehicle_net_checks_my_vehicles_then_traffic_then_remotes() {
        let mut w = World::default();
        assert_eq!(shared_vehicle_net(&w, 0), (0, false));
        w.my_vehicles.insert(1, ent(10, 7));
        w.traffic.insert(2, ent(10, 9));
        assert_eq!(shared_vehicle_net(&w, 10), (7, true));
        w.my_vehicles.insert(1, ent(11, 0));
        assert_eq!(shared_vehicle_net(&w, 11), (0, true));

        assert_eq!(shared_vehicle_net(&w, 12), (0, false));
        w.traffic.insert(2, ent(12, 33));
        assert_eq!(shared_vehicle_net(&w, 12), (33, true));

        w.remotes.insert(0x0010, remote(50, ENTITY_VEHICLE, true, false));
        assert_eq!(shared_vehicle_net(&w, 50), (0x10, true));
        w.remotes.insert(0x0011, remote(51, ENTITY_VEHICLE, true, true));
        assert_eq!(shared_vehicle_net(&w, 51), (0, false));
        w.remotes.insert(0x0012, remote(52, ENTITY_VEHICLE, false, false));
        assert_eq!(shared_vehicle_net(&w, 52), (0, false));
        w.remotes.insert(0x0013, remote(53, ENTITY_PLAYER, true, false));
        assert_eq!(shared_vehicle_net(&w, 53), (0, false));
        w.remotes.insert(0xFF00, remote(54, ENTITY_VEHICLE, true, false));
        assert_eq!(shared_vehicle_net(&w, 54), (0, false));
    }

    #[test]
    fn networked_entities_adds_player_remotes_vehicles_and_npcs_in_order() {
        let mut h = Mock::new();
        let mut w = World::default();
        assert!(networked_entities(&mut h, &w).is_empty());

        w.my_id = 42;
        w.net_owner.insert(7, 3);
        w.net_owner.insert(8, 4);
        w.net_owner.insert(9, 5);
        h.player = 100;
        h.exists.extend([100, 101, 102, 110, 120, 130, 140]);
        w.remotes.insert(20, remote(101, ENTITY_PLAYER, true, false));
        w.remotes.insert(21, remote(102, ENTITY_PED, true, false));
        w.remotes.insert(22, remote(103, ENTITY_VEHICLE, true, false));
        w.remotes.insert(23, remote(104, ENTITY_PED, false, false));
        w.remotes.insert(24, remote(105, ENTITY_PED, true, true));
        w.remotes.insert(25, remote(106, ENTITY_PED, true, false));
        w.remotes.insert(0x40, remote(107, ENTITY_VEHICLE, true, false));
        w.remotes.insert(0, remote(108, ENTITY_PED, true, false));
        w.remotes.insert(30, remote(109, ENTITY_PLAYER, true, false));
        w.my_vehicles.insert(1, ent(110, 7));
        w.traffic.insert(2, ent(120, 8));
        w.npcs.insert(3, ent(130, 9));
        w.traffic.insert(4, ent(140, 0));

        let got = networked_entities(&mut h, &w);
        assert_eq!(
            got,
            vec![
                Networked { entity: 100, net: 42, owner: 42, vehicle: false },
                Networked { entity: 101, net: 20, owner: 20, vehicle: false },
                Networked { entity: 102, net: 21, owner: 0, vehicle: false },
                Networked { entity: 110, net: 7, owner: 3, vehicle: true },
                Networked { entity: 120, net: 8, owner: 4, vehicle: true },
                Networked { entity: 130, net: 9, owner: 5, vehicle: false },
            ]
        );
    }

    #[test]
    fn cell_pos_adds_signed_cell_offsets_and_rejects_bad_cells() {
        let mut h = Mock::new();
        let e = 0x5000u64;
        h.f32s.insert(e + K_X_OFF, 10.0);
        h.f32s.insert(e + K_Y_OFF, -4.0);
        h.f32s.insert(e + K_Z_OFF, 1.5);
        let cell = ((-2i16 as u16) as u32) | ((3u16 as u16) as u32) << 16;
        h.u32s.insert(e + K_CELL_OFF, cell);
        assert_eq!(cell_pos(&mut h, e), Some([-54.0, 92.0, 1.5]));

        h.u32s.insert(e + K_CELL_OFF, ((-32768i16 as u16) as u32) | (1u32 << 16));
        assert_eq!(cell_pos(&mut h, e), None);
        h.u32s.insert(e + K_CELL_OFF, 0 | ((32768u16 as u32) << 16));
        assert_eq!(cell_pos(&mut h, e), None);

        h.u32s.insert(e + K_CELL_OFF, 0);
        h.f32s.remove(&(e + K_Z_OFF));
        assert_eq!(cell_pos(&mut h, e), None);
        h.f32s.insert(e + K_Z_OFF, 0.0);
        h.f32s.remove(&(e + K_X_OFF));
        assert_eq!(cell_pos(&mut h, e), None);
        h.f32s.insert(e + K_X_OFF, 0.0);
        h.f32s.remove(&(e + K_Y_OFF));
        assert_eq!(cell_pos(&mut h, e), None);
        h.f32s.insert(e + K_Y_OFF, 0.0);
        h.u32s.remove(&(e + K_CELL_OFF));
        assert_eq!(cell_pos(&mut h, e), None);
    }

    #[test]
    fn entities_near_keeps_networked_then_pool_refs_within_radius_deduped() {
        let mut h = Mock::new();
        let mut w = World::default();
        w.my_id = 1;
        h.player = 100;
        h.exists.extend([100, 101, 102, 500, 600]);
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.coords.insert(101, [3.0, 4.0, 0.0]);
        h.coords.insert(102, [5.01, 0.0, 0.0]);
        w.remotes.insert(5, remote(101, ENTITY_PLAYER, true, false));
        w.remotes.insert(6, remote(102, ENTITY_PLAYER, true, false));
        w.remotes.insert(7, remote(103, ENTITY_PLAYER, true, false));

        let p1 = 0x9000u64;
        let p2 = 0x9100u64;
        h.f32s.insert(p1 + K_X_OFF, 1.0);
        h.f32s.insert(p1 + K_Y_OFF, 2.0);
        h.f32s.insert(p1 + K_Z_OFF, 0.0);
        h.u32s.insert(p1 + K_CELL_OFF, 0);
        h.f32s.insert(p2 + K_X_OFF, 2.0);
        h.f32s.insert(p2 + K_Y_OFF, 0.0);
        h.f32s.insert(p2 + K_Z_OFF, 0.0);
        h.u32s.insert(p2 + K_CELL_OFF, 0);
        h.pools.insert(2, vec![p1, p2]);
        h.pools.insert(3, vec![p2]);
        h.refs.insert(p1, Some(101));
        h.refs.insert(p2, Some(600));

        let got = entities_near(&mut h, &w, [0.0, 0.0, 0.0], 5.0);
        assert_eq!(got, vec![100, 101, 600]);
        assert_eq!(h.pool_calls, vec![(2, K_POOL_LIMIT), (3, K_POOL_LIMIT)]);
        assert_eq!(
            h.ref_calls,
            vec![(p1, For::Client), (p2, For::Client), (p2, For::Client)]
        );
    }

    #[test]
    fn entities_near_stops_after_networked_when_build_or_refs_broken() {
        let mut h = Mock::new();
        let mut w = World::default();
        w.my_id = 1;
        h.player = 100;
        h.exists.extend([100, 101]);
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        h.coords.insert(101, [1.0, 1.0, 1.0]);
        w.remotes.insert(5, remote(101, ENTITY_PLAYER, true, false));

        h.version = 1234;
        assert_eq!(entities_near(&mut h, &w, [0.0; 3], 10.0), vec![100, 101]);
        assert!(h.pool_calls.is_empty());

        h.version = K_GAME_VERSION;
        h.ref_broken = true;
        assert_eq!(entities_near(&mut h, &w, [0.0; 3], 10.0), vec![100, 101]);
        assert!(h.pool_calls.is_empty());
    }

    #[test]
    fn our_vehicle_needs_a_net_on_my_or_shared_traffic() {
        let mut w = World::default();
        w.my_vehicles.insert(1, ent(10, 0));
        w.my_vehicles.insert(2, ent(11, 4));
        w.traffic.insert(3, ent(12, 0));
        w.traffic.insert(4, ent(13, 5));
        assert!(!our_vehicle(&w, 10));
        assert!(our_vehicle(&w, 11));
        assert!(!our_vehicle(&w, 12));
        assert!(our_vehicle(&w, 13));
        assert!(!our_vehicle(&w, 14));
    }

    #[test]
    fn entity_pool_fallback_filters_networked_by_vehicle_flag() {
        let mut h = Mock::new();
        let mut w = World::default();
        w.my_id = 1;
        w.remotes.insert(20, remote(200, ENTITY_PLAYER, true, false));
        w.remotes.insert(21, remote(201, ENTITY_VEHICLE, true, false));
        w.remotes.insert(22, remote(202, ENTITY_PED, true, false));
        h.player = 100;
        h.exists.extend([100, 200, 201, 202]);
        h.version = 1;
        assert_eq!(entity_pool(&mut h, &w, 2), vec![201]);
        h.version = K_GAME_VERSION;
        h.ref_broken = true;
        assert_eq!(entity_pool(&mut h, &w, 3), vec![100, 200, 202]);
        assert!(h.pool_calls.is_empty());
    }

    #[test]
    fn entity_pool_sorts_entries_by_distance_to_player_and_refs_with_client_budget() {
        let mut h = Mock::new();
        let mut w = World::default();
        h.player = 100;
        h.exists.insert(100);
        h.coords.insert(100, [0.0, 0.0, 0.0]);
        let p_near = 0xA000u64;
        let p_far = 0xA100u64;
        let p_mid = 0xA200u64;
        let p_missing = 0xA300u64;
        let p_badcell = 0xA400u64;
        for (p, x) in [
            (p_near, 1.0),
            (p_far, 100.0),
            (p_mid, 5.0),
            (p_badcell, 2.0),
        ] {
            h.f32s.insert(p + K_X_OFF, x);
            h.f32s.insert(p + K_Y_OFF, 0.0);
            h.f32s.insert(p + K_Z_OFF, 0.0);
            h.u32s.insert(p + K_CELL_OFF, 0);
        }
        h.u32s.insert(p_badcell + K_CELL_OFF, 0x8000);
        h.f32s.remove(&(p_missing + K_X_OFF));
        h.pools.insert(2, vec![p_far, p_missing, p_near, p_badcell, p_mid]);
        h.refs.insert(p_near, Some(501));
        h.refs.insert(p_mid, Some(502));
        h.refs.insert(p_far, None);
        h.refs.insert(p_badcell, Some(503));
        h.refs.insert(p_missing, Some(504));

        let got = entity_pool(&mut h, &w, 2);
        assert_eq!(got, vec![501, 502, 504, 503]);
        assert_eq!(h.pool_calls, vec![(2, K_POOL_LIMIT)]);
        let order: Vec<u64> = h.ref_calls.iter().map(|c| c.0).collect();
        assert_eq!(order, vec![p_near, p_mid, p_far, p_missing, p_badcell]);
        assert!(h.ref_calls.iter().all(|c| c.1 == For::Client));
    }

    #[test]
    fn entity_pool_without_valid_player_keeps_pool_order_and_uses_list_budget() {
        let mut h = Mock::new();
        let w = World::default();
        let p1 = 0xB000u64;
        let p2 = 0xB100u64;
        h.pools.insert(5, vec![p2, p1]);
        h.refs.insert(p1, Some(701));
        h.refs.insert(p2, Some(702));
        assert_eq!(entity_pool(&mut h, &w, 5), vec![702, 701]);
        assert!(h.ref_calls.iter().all(|c| c.1 == For::List));

        h.ref_calls.clear();
        h.player = 100;
        h.exists.insert(100);
        h.pools.insert(2, vec![p2, p1]);
        assert_eq!(entity_pool(&mut h, &w, 2), vec![701, 702]);
        assert!(h.ref_calls.iter().all(|c| c.1 == For::Client));
    }

    fn registered_ped(ped: u64) -> Registry<u64> {
        let mut peds = Registry::<u64>::default();
        peds.ask(1, "res");
        assert!(peds.made(1, ped));
        peds
    }

    #[test]
    fn script_ped_anim_own_ped_goes_through_emote_sync() {
        let mut h = Mock::new();
        let mut emote = EmoteSync::new();
        let peds = Registry::<u64>::default();
        h.player = 100;
        h.valid_peds.insert(100);
        h.dicts.insert(0xAAAA, true);
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 100, 0xAAAA, 0xBBBB, 500),
            Ok(())
        );
        assert_eq!(emote.mine.now.dict, 0xAAAA);
        assert_eq!(emote.mine.now.clip, 0xBBBB);
        assert_eq!(emote.mine.now.ms, 500);
        assert_eq!(emote.mine.now.at, 1000);
        assert_eq!(emote.mine.since, 1000);

        h.play_on = false;
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 100, 0xAAAA, 0xCCCC, 0),
            Err("the game failed")
        );
        h.play_on = true;
        h.dicts.remove(&0xAAAA);
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 100, 0xAAAA, 0xBBBB, 0),
            Err("the dictionary is not loaded")
        );
    }

    #[test]
    fn script_ped_anim_reports_non_registry_ped_before_dead_and_order_checks() {
        let mut h = Mock::new();
        let mut emote = EmoteSync::new();
        let peds = Registry::<u64>::default();
        h.player = 100;
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 1, 2, 3),
            Err("not your own ped, nor one CreatePed made")
        );
    }

    #[test]
    fn script_ped_anim_checks_registered_ped_health_orders_dict_then_plays_block() {
        let mut h = Mock::new();
        let mut emote = EmoteSync::new();
        let peds = registered_ped(200);
        h.player = 100;
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 0x1111, 0x2222, 300),
            Err("the ped is gone")
        );
        h.exists.insert(200);
        h.dead.insert(200);
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 0x1111, 0x2222, 300),
            Err("the ped is dead")
        );
        h.dead.remove(&200);
        h.orders.insert(200, false);
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 0x1111, 0x2222, 300),
            Err("the ped is too far away")
        );
        h.orders.insert(200, true);
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 0x1111, 0x2222, 300),
            Err("the dictionary is not loaded")
        );
        h.dicts.insert(0x1111, true);
        h.scripted_ok = false;
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 0x1111, 0x2222, 300),
            Err("the game failed")
        );
        assert_eq!(h.scripted.len(), 1);

        h.scripted_ok = true;
        assert_eq!(
            script_ped_anim(&mut h, &peds, &mut emote, 200, 0x1111, 0x2222, 0),
            Ok(())
        );
        assert_eq!(h.scripted.len(), 2);
        let (ped, block) = &h.scripted[1];
        assert_eq!(*ped, 200);
        let mut want = [0u8; scriptpeds::K_ANIM_BLOCK];
        scriptpeds::anim_params(&mut want, 0x1111, 0x2222, 0);
        assert_eq!(*block, want);
    }
}
