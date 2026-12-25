use std::collections::{BTreeMap, BTreeSet};

use crate::globalblips;
use crate::wire::ENTITY_PLAYER;

pub const K_STYLE_BUDDY: u32 = 0x811F_9939;
pub const K_ENTITY_BLIP: u32 = 0xEA2B_E367;
pub const K_ADD_FOR_ENTITY: u64 = 0x2591_839E_DC08_B3D0;
pub const K_DOES_BLIP_EXIST: u64 = 0xBF7F_4C4E_327D_05E8;
pub const K_ADD_FOR_COORDS: u64 = 0x0969_2FFD_AAB2_62AC;
pub const K_SET_BLIP_COORDS: u64 = 0x1DC2_B631_B009_8B0A;
pub const K_REMOVE_BLIP: u64 = 0xB855_5AB5_0D3C_3625;
pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_BLIP_STEP_MS: u64 = 500;
pub const K_SUMMARY_MS: u64 = 60_000;
pub const K_LOG_FIRST: u32 = 8;

pub type Ped = u64;

pub const LOG_ON: &str =
    "blips: on (the server runs playerblips): every other player's copy has a blip on the minimap and the map";
pub const LOG_OFF_SERVER: &str = "blips: off (the server does not run playerblips)";
pub const LOG_OFF_NATIVE: &str = "blips: off (BLIP_ADD_FOR_ENTITY is not in this game)";
pub const LOG_NO_COORD_NATIVES: &str = "blips: global coordinate blips are unavailable in this game build";

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub name: String,
    pub kind: u8,
    pub left: bool,
    pub spawned: bool,
    pub stale: bool,
    pub ped: Ped,
    pub blip: i32,
    pub blip_ped: Ped,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            name: String::new(),
            kind: ENTITY_PLAYER,
            left: false,
            spawned: false,
            stale: false,
            ped: 0,
            blip: 0,
            blip_ped: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlobalCounts {
    pub sent: u32,
    pub received: u32,
    pub applied: u32,
    pub errors: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CoordBlip {
    pub handle: i32,
    pub pos: [f32; 3],
}

pub trait Host {
    fn srv_global_blips(&mut self) -> bool;
    fn ui_blips_off(&mut self) -> bool;
    fn global_positions(&mut self) -> &mut globalblips::State;
    fn global_counts(&mut self) -> &mut GlobalCounts;
    fn global_blips_log_at(&mut self) -> u64;
    fn set_global_blips_log_at(&mut self, at: u64);
    fn native_exists(&mut self, hash: u64) -> bool;
    fn my_id(&mut self) -> i32;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn log(&mut self, line: String);

    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn set_remote_blip(&mut self, net: u16, blip: i32, blip_ped: Ped);

    fn guarded_add(&mut self, ped: Ped) -> Option<i32>;
    fn guarded_exists(&mut self, blip: i32) -> Option<bool>;
    fn guarded_add_coords(&mut self, pos: [f32; 3]) -> Option<i32>;
    fn guarded_set_coords(&mut self, blip: i32, pos: [f32; 3]) -> Option<bool>;
    fn guarded_remove_blip(&mut self, blip: i32) -> bool;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blips {
    pub on_state: i8,
    pub next: u64,
    pub added: u32,
    pub failed: u32,
    pub coord_blips: BTreeMap<u16, CoordBlip>,
    pub coord_unavailable_logged: bool,
    pub coord_added: u32,
    pub coord_failed: u32,
}

impl Default for Blips {
    fn default() -> Self {
        Blips {
            on_state: -1,
            next: 0,
            added: 0,
            failed: 0,
            coord_blips: BTreeMap::new(),
            coord_unavailable_logged: false,
            coord_added: 0,
            coord_failed: 0,
        }
    }
}

fn log_throttled(n: u32) -> bool {
    n <= K_LOG_FIRST || (n & (n - 1)) == 0
}

fn guarded_remove<H: Host + ?Sized>(host: &mut H, blip: i32) {
    if blip == 0 {
        return;
    }
    host.guarded_remove_blip(blip);
}

fn drop_blip<H: Host + ?Sized>(host: &mut H, rm: &mut Remote) {
    if rm.blip != 0 {
        host.guarded_remove_blip(rm.blip);
    }
    rm.blip = 0;
    rm.blip_ped = 0;
}

fn coord_natives_available<H: Host + ?Sized>(host: &mut H) -> bool {
    host.native_exists(K_ADD_FOR_COORDS)
        && host.native_exists(K_SET_BLIP_COORDS)
        && host.native_exists(K_DOES_BLIP_EXIST)
        && host.native_exists(K_REMOVE_BLIP)
}

impl Blips {
    pub fn new() -> Self {
        Blips::default()
    }

    pub fn clear_global<H: Host + ?Sized>(&mut self, host: &mut H) {
        for (_, blip) in &self.coord_blips {
            guarded_remove(host, blip.handle);
        }
        self.coord_blips.clear();
        host.global_positions().reset();
    }

    pub fn global_step<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        if !host.srv_global_blips() {
            self.clear_global(host);
            return;
        }
        if !coord_natives_available(host) {
            self.clear_global(host);
            if !self.coord_unavailable_logged {
                host.global_counts().errors = host.global_counts().errors.wrapping_add(1);
                host.log(LOG_NO_COORD_NATIVES.to_string());
                self.coord_unavailable_logged = true;
            }
            return;
        }
        host.global_positions().expire(now);
        let mut live = BTreeSet::new();
        for (id, rm) in host.remotes() {
            if rm.kind == ENTITY_PLAYER
                && !rm.left
                && rm.spawned
                && !rm.stale
                && host.entity_exists(rm.ped)
            {
                live.insert(id);
            }
        }
        let outside = host.global_positions().outside_range(|id| live.contains(&id));
        let my_id = host.my_id();
        let mut keep = BTreeSet::new();
        for p in outside {
            if i32::from(p.id) == my_id {
                continue;
            }
            keep.insert(p.id);
            let pos = [p.x, p.y, p.z];
            if !self.coord_blips.contains_key(&p.id) {
                match host.guarded_add_coords(pos) {
                    Some(handle) if handle != 0 => {
                        self.coord_blips.insert(p.id, CoordBlip { handle, pos });
                        self.coord_added = self.coord_added.wrapping_add(1);
                        if log_throttled(self.coord_added) {
                            host.log(format!(
                                "blips: far player {}: coordinate blip {} ({} so far)",
                                p.id, handle, self.coord_added
                            ));
                        }
                    }
                    _ => {
                        host.global_counts().errors =
                            host.global_counts().errors.wrapping_add(1);
                        self.coord_failed = self.coord_failed.wrapping_add(1);
                        if log_throttled(self.coord_failed) {
                            host.log(format!(
                                "blips: far player {}: the game made no coordinate blip ({} so far)",
                                p.id, self.coord_failed
                            ));
                        }
                    }
                }
                continue;
            }
            let (handle, stored) = {
                let b = &self.coord_blips[&p.id];
                (b.handle, b.pos)
            };
            if !matches!(host.guarded_exists(handle), Some(true)) {
                guarded_remove(host, handle);
                self.coord_blips.remove(&p.id);
                continue;
            }
            if pos[0] == stored[0] && pos[1] == stored[1] && pos[2] == stored[2] {
                continue;
            }
            if !matches!(host.guarded_set_coords(handle, pos), Some(true)) {
                host.global_counts().errors = host.global_counts().errors.wrapping_add(1);
                guarded_remove(host, handle);
                self.coord_blips.remove(&p.id);
                continue;
            }
            if let Some(b) = self.coord_blips.get_mut(&p.id) {
                b.pos = pos;
            }
        }
        let stale: Vec<u16> = self
            .coord_blips
            .keys()
            .filter(|id| !keep.contains(id))
            .copied()
            .collect();
        for id in stale {
            if let Some(blip) = self.coord_blips.remove(&id) {
                guarded_remove(host, blip.handle);
            }
        }
    }

    pub fn on<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        let off = host.ui_blips_off();
        let want = !off && host.native_exists(K_ADD_FOR_ENTITY);
        let state = if want { 1 } else { 0 };
        if self.on_state == state {
            return want;
        }
        self.on_state = state;
        if want {
            host.log(LOG_ON.to_string());
        } else {
            host.log(if off { LOG_OFF_SERVER } else { LOG_OFF_NATIVE }.to_string());
            let remotes = host.remotes();
            for (id, mut rm) in remotes {
                if rm.blip != 0 {
                    drop_blip(host, &mut rm);
                    host.set_remote_blip(id, rm.blip, rm.blip_ped);
                }
            }
            self.clear_global(host);
        }
        want
    }

    pub fn step<H: Host + ?Sized>(&mut self, host: &mut H, now: u64) {
        if now < self.next {
            return;
        }
        self.next = now + K_BLIP_STEP_MS;
        let mut log_at = host.global_blips_log_at();
        if log_at == 0 {
            log_at = now;
            host.set_global_blips_log_at(now);
        }
        if now >= log_at && now - log_at >= K_SUMMARY_MS {
            let counts = *host.global_counts();
            if counts.sent != 0 || counts.received != 0 || counts.applied != 0 || counts.errors != 0 {
                host.log(format!(
                    "blips: global summary: sent {}, received {}, applied {}, errors {}",
                    counts.sent, counts.received, counts.applied, counts.errors
                ));
            }
            *host.global_counts() = GlobalCounts::default();
            host.set_global_blips_log_at(now);
        }
        if !self.on(host) {
            return;
        }
        self.global_step(host, now);
        let remotes = host.remotes();
        for (id, mut rm) in remotes {
            if id == K_MIRROR_ID || rm.kind != ENTITY_PLAYER {
                continue;
            }
            let mut changed = false;
            let alive = !rm.left && rm.spawned && !rm.stale && host.entity_exists(rm.ped);
            if rm.blip != 0 && (!alive || rm.blip_ped != rm.ped) {
                drop_blip(host, &mut rm);
                changed = true;
            }
            if rm.blip != 0 && matches!(host.guarded_exists(rm.blip), Some(false)) {
                drop_blip(host, &mut rm);
                changed = true;
            }
            if !alive || rm.blip != 0 {
                if changed {
                    host.set_remote_blip(id, rm.blip, rm.blip_ped);
                }
                continue;
            }
            match host.guarded_add(rm.ped) {
                Some(b) if b != 0 => {
                    rm.blip = b;
                    rm.blip_ped = rm.ped;
                    self.added = self.added.wrapping_add(1);
                    if log_throttled(self.added) {
                        host.log(format!(
                            "blips: player {} ({}): blip {} on its copy ({} so far)",
                            id, rm.name, b, self.added
                        ));
                    }
                    changed = true;
                }
                _ => {
                    self.failed = self.failed.wrapping_add(1);
                    if log_throttled(self.failed) {
                        host.log(format!(
                            "blips: player {} ({}): the game made no blip ({} so far)",
                            id, rm.name, self.failed
                        ));
                    }
                }
            }
            if changed {
                host.set_remote_blip(id, rm.blip, rm.blip_ped);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globalblips::{ApplyResult, Packet, Position};

    const ALL_NATIVES: [u64; 5] = [
        K_ADD_FOR_ENTITY,
        K_DOES_BLIP_EXIST,
        K_ADD_FOR_COORDS,
        K_SET_BLIP_COORDS,
        K_REMOVE_BLIP,
    ];

    struct Mock {
        srv_global: bool,
        ui_off: bool,
        positions: globalblips::State,
        counts: GlobalCounts,
        log_at: u64,
        natives: BTreeSet<u64>,
        my_id: i32,
        entities: BTreeSet<u64>,
        remotes: BTreeMap<u16, Remote>,
        logs: Vec<String>,
        removed: Vec<i32>,
        add_calls: Vec<Ped>,
        exists_calls: Vec<i32>,
        coord_adds: Vec<[f32; 3]>,
        coords_set: Vec<(i32, [f32; 3])>,
        remote_updates: Vec<(u16, i32, Ped)>,
        native_checks: Vec<u64>,
        next_entity_handle: i32,
        next_coord_handle: i32,
        add_fault: BTreeSet<Ped>,
        add_zero: BTreeSet<Ped>,
        exists_overrides: BTreeMap<i32, Option<bool>>,
        coord_add_fault: bool,
        coord_add_zero: bool,
        set_coords_fault: bool,
        set_coords_zero: bool,
        remove_fault: bool,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                srv_global: false,
                ui_off: false,
                positions: globalblips::State::default(),
                counts: GlobalCounts::default(),
                log_at: 0,
                natives: ALL_NATIVES.into_iter().collect(),
                my_id: -1,
                entities: BTreeSet::new(),
                remotes: BTreeMap::new(),
                logs: Vec::new(),
                removed: Vec::new(),
                add_calls: Vec::new(),
                exists_calls: Vec::new(),
                coord_adds: Vec::new(),
                coords_set: Vec::new(),
                remote_updates: Vec::new(),
                native_checks: Vec::new(),
                next_entity_handle: 100,
                next_coord_handle: 200,
                add_fault: BTreeSet::new(),
                add_zero: BTreeSet::new(),
                exists_overrides: BTreeMap::new(),
                coord_add_fault: false,
                coord_add_zero: false,
                set_coords_fault: false,
                set_coords_zero: false,
                remove_fault: false,
            }
        }

        fn place(&mut self, id: u16, name: &str, ped: Ped) {
            self.entities.insert(ped);
            self.remotes.insert(
                id,
                Remote {
                    name: name.to_string(),
                    kind: ENTITY_PLAYER,
                    spawned: true,
                    ped,
                    ..Remote::default()
                },
            );
        }

        fn log_last(&self) -> &str {
            self.logs.last().map(|s| s.as_str()).unwrap_or("")
        }
    }

    impl Host for Mock {
        fn srv_global_blips(&mut self) -> bool {
            self.srv_global
        }

        fn ui_blips_off(&mut self) -> bool {
            self.ui_off
        }

        fn global_positions(&mut self) -> &mut globalblips::State {
            &mut self.positions
        }

        fn global_counts(&mut self) -> &mut GlobalCounts {
            &mut self.counts
        }

        fn global_blips_log_at(&mut self) -> u64 {
            self.log_at
        }

        fn set_global_blips_log_at(&mut self, at: u64) {
            self.log_at = at;
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.native_checks.push(hash);
            self.natives.contains(&hash)
        }

        fn my_id(&mut self) -> i32 {
            self.my_id
        }

        fn entity_exists(&mut self, entity: u64) -> bool {
            self.entities.contains(&entity)
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes.iter().map(|(id, rm)| (*id, rm.clone())).collect()
        }

        fn set_remote_blip(&mut self, net: u16, blip: i32, blip_ped: Ped) {
            self.remote_updates.push((net, blip, blip_ped));
            if let Some(rm) = self.remotes.get_mut(&net) {
                rm.blip = blip;
                rm.blip_ped = blip_ped;
            }
        }

        fn guarded_add(&mut self, ped: Ped) -> Option<i32> {
            self.add_calls.push(ped);
            if self.add_fault.contains(&ped) {
                return None;
            }
            if self.add_zero.contains(&ped) {
                return Some(0);
            }
            let b = self.next_entity_handle;
            self.next_entity_handle += 1;
            Some(b)
        }

        fn guarded_exists(&mut self, blip: i32) -> Option<bool> {
            self.exists_calls.push(blip);
            self.exists_overrides.get(&blip).copied().unwrap_or(Some(true))
        }

        fn guarded_add_coords(&mut self, pos: [f32; 3]) -> Option<i32> {
            self.coord_adds.push(pos);
            if self.coord_add_fault {
                return None;
            }
            if self.coord_add_zero {
                return Some(0);
            }
            let b = self.next_coord_handle;
            self.next_coord_handle += 1;
            Some(b)
        }

        fn guarded_set_coords(&mut self, blip: i32, pos: [f32; 3]) -> Option<bool> {
            self.coords_set.push((blip, pos));
            if self.set_coords_fault {
                return None;
            }
            if self.set_coords_zero {
                return Some(false);
            }
            Some(true)
        }

        fn guarded_remove_blip(&mut self, blip: i32) -> bool {
            self.removed.push(blip);
            !self.remove_fault
        }
    }

    fn player_remote(name: &str, ped: Ped) -> Remote {
        Remote {
            name: name.to_string(),
            kind: ENTITY_PLAYER,
            spawned: true,
            ped,
            ..Remote::default()
        }
    }

    fn feed(h: &mut Mock, seq: u32, players: &[(u16, f32, f32, f32)], now: u64) {
        let packet = Packet {
            seq,
            part: 0,
            parts: 1,
            players: players
                .iter()
                .map(|&(id, x, y, z)| Position { id, x, y, z })
                .collect(),
        };
        assert_eq!(h.positions.accept(&packet, now), ApplyResult::Applied);
    }

    #[test]
    fn on_off_logs_once_per_state_and_drops_blips() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        assert_eq!(b.on_state, -1);
        assert!(b.on(&mut h));
        assert_eq!(b.on_state, 1);
        assert_eq!(h.logs, vec![LOG_ON.to_string()]);
        assert!(b.on(&mut h));
        assert_eq!(h.logs.len(), 1);

        let mut rm = player_remote("Bob", 400);
        rm.blip = 77;
        rm.blip_ped = 400;
        h.remotes.insert(4, rm);
        h.remotes.insert(K_MIRROR_ID, {
            let mut m = player_remote("mirror", 1);
            m.blip = 88;
            m
        });
        h.ui_off = true;
        assert!(!b.on(&mut h));
        assert_eq!(b.on_state, 0);
        assert_eq!(h.log_last(), LOG_OFF_SERVER);
        assert_eq!(h.removed, vec![77, 88]);
        let r = h.remotes.get(&4).unwrap();
        assert_eq!(r.blip, 0);
        assert_eq!(r.blip_ped, 0);
        assert_eq!(
            h.remote_updates,
            vec![(4, 0, 0), (K_MIRROR_ID, 0, 0)]
        );
        assert!(!b.on(&mut h));
        assert_eq!(h.logs.len(), 2);

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.natives.remove(&K_ADD_FOR_ENTITY);
        assert!(!b.on(&mut h));
        assert_eq!(b.on_state, 0);
        assert_eq!(h.logs, vec![LOG_OFF_NATIVE.to_string()]);
        assert_eq!(h.native_checks, vec![K_ADD_FOR_ENTITY]);
    }

    #[test]
    fn step_adds_blips_to_live_player_copies_only() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        for i in 1..=9u16 {
            h.place(i, &format!("P{}", i), 100 + u64::from(i));
        }
        let mut mirror = player_remote("mirror", 900);
        mirror.spawned = true;
        h.entities.insert(900);
        h.remotes.insert(K_MIRROR_ID, mirror);
        let mut vehicle = player_remote("car", 500);
        vehicle.kind = 2;
        h.entities.insert(500);
        h.remotes.insert(20, vehicle);
        let mut left = player_remote("left", 501);
        left.left = true;
        h.entities.insert(501);
        h.remotes.insert(21, left);
        let mut stale = player_remote("stale", 502);
        stale.stale = true;
        h.entities.insert(502);
        h.remotes.insert(22, stale);
        h.remotes.insert(23, player_remote("gone", 503));
        let mut unspawned = player_remote("unspawned", 504);
        unspawned.spawned = false;
        h.entities.insert(504);
        h.remotes.insert(24, unspawned);

        b.step(&mut h, 1000);
        assert_eq!(b.next, 1500);
        assert_eq!(b.added, 9);
        assert_eq!(b.failed, 0);
        assert_eq!(h.logs.len(), 9);
        assert_eq!(h.logs[0], LOG_ON);
        assert_eq!(
            h.logs[1],
            "blips: player 1 (P1): blip 100 on its copy (1 so far)"
        );
        assert_eq!(
            h.logs[8],
            "blips: player 8 (P8): blip 107 on its copy (8 so far)"
        );
        assert_eq!(
            h.add_calls,
            (0..9).map(|i| 101 + i as u64).collect::<Vec<_>>()
        );
        for i in 1..=9u16 {
            let rm = h.remotes.get(&i).unwrap();
            assert_eq!(rm.blip, 99 + i32::from(i));
            assert_eq!(rm.blip_ped, 100 + u64::from(i));
        }
        for id in [20, 21, 22, 23, 24, K_MIRROR_ID] {
            let rm = h.remotes.get(&id).unwrap();
            assert_eq!(rm.blip, 0);
            assert_eq!(rm.blip_ped, 0);
        }

        b.step(&mut h, 1499);
        assert_eq!(h.add_calls.len(), 9);
        assert_eq!(h.exists_calls.len(), 0);
        b.step(&mut h, 1500);
        assert_eq!(b.next, 2000);
        let want_blips: Vec<i32> = (100..=108).collect();
        assert_eq!(h.exists_calls, want_blips);
        assert_eq!(h.add_calls.len(), 9);
        assert_eq!(h.logs.len(), 9);
        assert_eq!(b.added, 9);
    }

    #[test]
    fn step_drops_and_remakes_blips_on_missing_changed_and_gone() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.place(1, "A", 101);
        h.place(2, "B", 102);
        h.place(3, "C", 103);
        h.place(4, "D", 104);
        {
            let r = h.remotes.get_mut(&1).unwrap();
            r.blip = 50;
            r.blip_ped = 101;
        }
        {
            let r = h.remotes.get_mut(&2).unwrap();
            r.blip = 51;
            r.blip_ped = 999;
        }
        {
            let r = h.remotes.get_mut(&3).unwrap();
            r.blip = 52;
            r.blip_ped = 103;
        }
        {
            let r = h.remotes.get_mut(&4).unwrap();
            r.blip = 53;
            r.blip_ped = 104;
        }
        h.entities.remove(&103);
        h.exists_overrides.insert(50, Some(false));
        h.exists_overrides.insert(54, None);

        b.step(&mut h, 1000);
        assert_eq!(h.removed, vec![50, 51, 52]);
        assert_eq!(h.add_calls, vec![101, 102]);
        assert_eq!(b.added, 2);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(
            h.logs[1],
            "blips: player 1 (A): blip 100 on its copy (1 so far)"
        );
        assert_eq!(
            h.logs[2],
            "blips: player 2 (B): blip 101 on its copy (2 so far)"
        );
        assert_eq!(h.remotes[&1].blip, 100);
        assert_eq!(h.remotes[&1].blip_ped, 101);
        assert_eq!(h.remotes[&2].blip, 101);
        assert_eq!(h.remotes[&2].blip_ped, 102);
        assert_eq!(h.remotes[&3].blip, 0);
        assert_eq!(h.remotes[&3].blip_ped, 0);
        assert_eq!(h.remotes[&4].blip, 53);
        assert_eq!(h.remotes[&4].blip_ped, 104);

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.place(1, "A", 101);
        {
            let r = h.remotes.get_mut(&1).unwrap();
            r.blip = 54;
            r.blip_ped = 101;
        }
        b.step(&mut h, 1000);
        assert!(h.removed.is_empty());
        assert!(h.add_calls.is_empty());
        assert_eq!(h.remotes[&1].blip, 54);
        assert_eq!(h.exists_calls, vec![54]);
    }

    #[test]
    fn step_failed_adds_throttle_logs_and_zero_handle_fails() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        for i in 1..=16u16 {
            let ped = 1000 + u64::from(i);
            h.place(i, &format!("P{}", i), ped);
            h.add_fault.insert(ped);
        }
        b.step(&mut h, 1000);
        assert_eq!(b.added, 0);
        assert_eq!(b.failed, 16);
        assert_eq!(h.logs.len(), 1 + 9);
        assert_eq!(h.logs[0], LOG_ON);
        assert_eq!(
            h.logs[1],
            "blips: player 1 (P1): the game made no blip (1 so far)"
        );
        assert_eq!(
            h.logs[8],
            "blips: player 8 (P8): the game made no blip (8 so far)"
        );
        assert_eq!(
            h.logs[9],
            "blips: player 16 (P16): the game made no blip (16 so far)"
        );
        assert!(h.remote_updates.is_empty());

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.place(1, "Z", 101);
        h.add_zero.insert(101);
        b.step(&mut h, 1000);
        assert_eq!(b.failed, 1);
        assert_eq!(b.added, 0);
        assert_eq!(
            h.logs[1],
            "blips: player 1 (Z): the game made no blip (1 so far)"
        );
        assert_eq!(h.remotes[&1].blip, 0);
    }

    #[test]
    fn step_summary_logs_every_minute_and_clears_counters() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.ui_off = true;
        assert!(!b.on(&mut h));
        h.logs.clear();
        h.counts = GlobalCounts {
            sent: 3,
            received: 4,
            applied: 5,
            errors: 6,
        };
        b.step(&mut h, 1000);
        assert_eq!(h.log_at, 1000);
        assert!(h.logs.is_empty());
        b.step(&mut h, 60999);
        assert_eq!(h.log_at, 1000);
        assert!(h.logs.is_empty());
        b.step(&mut h, 61500);
        assert_eq!(
            h.logs,
            vec!["blips: global summary: sent 3, received 4, applied 5, errors 6".to_string()]
        );
        assert_eq!(h.counts, GlobalCounts::default());
        assert_eq!(h.log_at, 61500);
        b.step(&mut h, 122000);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(h.log_at, 122000);
        assert_eq!(h.counts, GlobalCounts::default());
    }

    #[test]
    fn global_step_requires_server_global_and_coord_natives() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        feed(&mut h, 1, &[(2, 10.0, 20.0, 30.0)], 1000);
        b.global_step(&mut h, 1000);
        assert_eq!(b.coord_blips.len(), 1);
        assert_eq!(
            b.coord_blips[&2],
            CoordBlip {
                handle: 200,
                pos: [10.0, 20.0, 30.0]
            }
        );
        assert_eq!(
            h.logs,
            vec!["blips: far player 2: coordinate blip 200 (1 so far)".to_string()]
        );
        assert_eq!(h.positions.positions().len(), 1);
        h.srv_global = false;
        b.global_step(&mut h, 1100);
        assert!(b.coord_blips.is_empty());
        assert_eq!(h.removed, vec![200]);
        assert!(h.positions.positions().is_empty());

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        h.natives.remove(&K_SET_BLIP_COORDS);
        feed(&mut h, 1, &[(2, 1.0, 2.0, 3.0)], 1000);
        b.global_step(&mut h, 1000);
        assert!(b.coord_unavailable_logged);
        assert_eq!(h.counts.errors, 1);
        assert_eq!(h.logs, vec![LOG_NO_COORD_NATIVES.to_string()]);
        assert!(h.positions.positions().is_empty());
        assert_eq!(
            h.native_checks,
            vec![K_ADD_FOR_COORDS, K_SET_BLIP_COORDS]
        );
        b.global_step(&mut h, 1100);
        assert_eq!(h.counts.errors, 1);
        assert_eq!(h.logs.len(), 1);

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        h.natives.remove(&K_REMOVE_BLIP);
        b.global_step(&mut h, 1000);
        assert_eq!(
            h.native_checks,
            vec![
                K_ADD_FOR_COORDS,
                K_SET_BLIP_COORDS,
                K_DOES_BLIP_EXIST,
                K_REMOVE_BLIP
            ]
        );
        assert_eq!(h.logs, vec![LOG_NO_COORD_NATIVES.to_string()]);
        assert_eq!(h.counts.errors, 1);
    }

    #[test]
    fn global_step_adds_moves_and_expires_coord_blips() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        h.my_id = 1;
        h.place(4, "Near", 400);
        feed(
            &mut h,
            1,
            &[
                (1, 99.0, 99.0, 99.0),
                (2, 1.0, 2.0, 3.0),
                (3, 4.0, 5.0, 6.0),
                (4, 7.0, 8.0, 9.0),
            ],
            1000,
        );
        b.global_step(&mut h, 1000);
        assert_eq!(h.coord_adds, vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
        assert_eq!(
            h.logs,
            vec![
                "blips: far player 2: coordinate blip 200 (1 so far)".to_string(),
                "blips: far player 3: coordinate blip 201 (2 so far)".to_string(),
            ]
        );
        assert_eq!(b.coord_added, 2);
        assert_eq!(b.coord_blips.len(), 2);
        assert_eq!(
            b.coord_blips[&2],
            CoordBlip {
                handle: 200,
                pos: [1.0, 2.0, 3.0]
            }
        );
        assert_eq!(
            b.coord_blips[&3],
            CoordBlip {
                handle: 201,
                pos: [4.0, 5.0, 6.0]
            }
        );
        assert!(!b.coord_blips.contains_key(&1));
        assert!(!b.coord_blips.contains_key(&4));

        b.global_step(&mut h, 1100);
        assert_eq!(h.exists_calls, vec![200, 201]);
        assert!(h.coords_set.is_empty());
        assert_eq!(b.coord_blips.len(), 2);
        assert_eq!(h.logs.len(), 2);

        feed(&mut h, 2, &[(2, 2.0, 2.5, 3.5)], 2000);
        b.global_step(&mut h, 2000);
        assert_eq!(h.coords_set, vec![(200, [2.0, 2.5, 3.5])]);
        assert_eq!(b.coord_blips[&2].pos, [2.0, 2.5, 3.5]);
        assert!(!b.coord_blips.contains_key(&3));
        assert_eq!(h.removed, vec![201]);
        assert_eq!(h.logs.len(), 2);

        b.global_step(&mut h, 5001);
        assert!(b.coord_blips.is_empty());
        assert_eq!(h.removed, vec![201, 200]);
        assert!(h.positions.positions().is_empty());
    }

    #[test]
    fn global_step_drops_broken_coord_blips_and_counts_set_failures() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        feed(&mut h, 1, &[(2, 1.0, 2.0, 3.0)], 1000);
        b.global_step(&mut h, 1000);
        h.exists_overrides.insert(200, Some(false));
        b.global_step(&mut h, 1100);
        assert_eq!(h.removed, vec![200]);
        assert!(b.coord_blips.is_empty());
        b.global_step(&mut h, 1200);
        assert_eq!(b.coord_blips[&2].handle, 201);
        assert_eq!(
            h.logs,
            vec![
                "blips: far player 2: coordinate blip 200 (1 so far)".to_string(),
                "blips: far player 2: coordinate blip 201 (2 so far)".to_string(),
            ]
        );

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        feed(&mut h, 1, &[(2, 1.0, 2.0, 3.0)], 1000);
        b.global_step(&mut h, 1000);
        h.exists_overrides.insert(200, None);
        b.global_step(&mut h, 1100);
        assert_eq!(h.removed, vec![200]);
        assert!(b.coord_blips.is_empty());

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        feed(&mut h, 1, &[(2, 1.0, 2.0, 3.0)], 1000);
        b.global_step(&mut h, 1000);
        feed(&mut h, 2, &[(2, 9.0, 2.0, 3.0)], 2000);
        h.set_coords_zero = true;
        b.global_step(&mut h, 2000);
        assert_eq!(h.counts.errors, 1);
        assert_eq!(h.removed, vec![200]);
        assert!(b.coord_blips.is_empty());
        assert_eq!(h.logs.len(), 1);

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        feed(&mut h, 1, &[(2, 1.0, 2.0, 3.0)], 1000);
        b.global_step(&mut h, 1000);
        feed(&mut h, 2, &[(2, 9.0, 2.0, 3.0)], 2000);
        h.set_coords_fault = true;
        b.global_step(&mut h, 2000);
        assert_eq!(h.counts.errors, 1);
        assert_eq!(h.removed, vec![200]);
        assert!(b.coord_blips.is_empty());
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn global_step_coord_add_failures_throttle_and_retry() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        h.coord_add_fault = true;
        let players: Vec<(u16, f32, f32, f32)> =
            (10..26u16).map(|i| (i, i as f32, 0.0, 0.0)).collect();
        feed(&mut h, 1, &players, 1000);
        b.global_step(&mut h, 1000);
        assert_eq!(h.coord_adds.len(), 16);
        assert_eq!(h.counts.errors, 16);
        assert_eq!(b.coord_failed, 16);
        assert_eq!(b.coord_added, 0);
        assert!(b.coord_blips.is_empty());
        assert_eq!(h.logs.len(), 9);
        assert_eq!(
            h.logs[0],
            "blips: far player 10: the game made no coordinate blip (1 so far)"
        );
        assert_eq!(
            h.logs[7],
            "blips: far player 17: the game made no coordinate blip (8 so far)"
        );
        assert_eq!(
            h.logs[8],
            "blips: far player 25: the game made no coordinate blip (16 so far)"
        );

        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        feed(&mut h, 1, &[(2, 1.0, 2.0, 3.0)], 1000);
        h.coord_add_zero = true;
        b.global_step(&mut h, 1000);
        assert_eq!(b.coord_failed, 1);
        assert_eq!(h.counts.errors, 1);
        assert_eq!(
            h.logs,
            vec!["blips: far player 2: the game made no coordinate blip (1 so far)".to_string()]
        );
        b.global_step(&mut h, 1100);
        assert_eq!(b.coord_failed, 2);
        assert_eq!(h.counts.errors, 2);
        assert_eq!(
            h.logs[1],
            "blips: far player 2: the game made no coordinate blip (2 so far)"
        );
    }

    #[test]
    fn step_orders_blips_and_server_off_drops_everything() {
        let mut b = Blips::new();
        let mut h = Mock::new();
        h.srv_global = true;
        h.my_id = 1;
        h.place(4, "Near", 400);
        feed(&mut h, 1, &[(2, 12.0, 13.0, 14.0), (4, 0.0, 0.0, 0.0)], 1000);
        b.step(&mut h, 1000);
        assert_eq!(
            h.logs,
            vec![
                LOG_ON.to_string(),
                "blips: far player 2: coordinate blip 200 (1 so far)".to_string(),
                "blips: player 4 (Near): blip 100 on its copy (1 so far)".to_string(),
            ]
        );
        assert_eq!(b.coord_blips.len(), 1);
        assert_eq!(h.remotes[&4].blip, 100);
        assert_eq!(b.next, 1500);

        h.ui_off = true;
        b.step(&mut h, 1500);
        assert_eq!(b.on_state, 0);
        assert_eq!(h.log_last(), LOG_OFF_SERVER);
        assert_eq!(h.removed, vec![100, 200]);
        assert_eq!(h.remotes[&4].blip, 0);
        assert_eq!(h.remotes[&4].blip_ped, 0);
        assert!(b.coord_blips.is_empty());
        assert!(h.positions.positions().is_empty());
    }
}
