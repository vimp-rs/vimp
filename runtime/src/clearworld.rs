use std::collections::BTreeSet;

use crate::population::Population;
use crate::refbudget::{self, For};
use crate::settings::atof_prefix;

pub const K_RADIUS: f32 = 150.0;
pub const K_PER_FRAME: usize = 4;
pub const K_MAKE_REF_RVA: u64 = 0x2A6520;
pub const K_REF_TABLE_RVA: u64 = 0x98F84A0;
pub const K_BUILD: u32 = 1_794_606_036;
pub const K_NEW_PER_FRAME: usize = 16;
pub const K_NEW_CAR_WAIT_MS: u64 = 1500;
pub const K_NEW_CARS_SAID: usize = 12;
pub const K_MISSION_ENTITY_HASH: u64 = 0xB24B442EEC7E6F09;
pub const K_PED_A_PLAYER_HASH: u64 = 0x73934974EDACB3CB;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub clear_world_every: i32,
    pub world_sweep: i32,
    pub world_sweep_radius: f32,
    pub players_only: bool,
    pub empty_world: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            clear_world_every: 0,
            world_sweep: 2,
            world_sweep_radius: 300.0,
            players_only: true,
            empty_world: true,
        }
    }
}

fn atoi_prefix(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign = 1i64;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        if bytes[i] == b'-' {
            sign = -1;
        }
        i += 1;
    }
    let mut value: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value.saturating_mul(10).saturating_add(i64::from(bytes[i] - b'0'));
        i += 1;
    }
    let v = sign.saturating_mul(value);
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl Config {
    pub fn from_ini(
        clear_world_every: Option<&str>,
        world_sweep: Option<&str>,
        world_sweep_radius: Option<&str>,
        players_only: Option<&str>,
        empty_world: Option<&str>,
    ) -> Config {
        let every = atoi_prefix(clear_world_every.unwrap_or("0"));
        let sweep = atoi_prefix(world_sweep.unwrap_or("2")).max(0);
        let radius = (atof_prefix(world_sweep_radius.unwrap_or("300")) as f32).clamp(50.0, 1000.0);
        Config {
            clear_world_every: every,
            world_sweep: sweep,
            world_sweep_radius: radius,
            players_only: players_only.unwrap_or("1") != "0",
            empty_world: empty_world.unwrap_or("1") != "0",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub spawned: bool,
    pub vehicle: bool,
    pub ped: u64,
}

pub trait Host: crate::population::Host {
    fn game_version(&mut self) -> u32;
    fn game_base(&mut self) -> u64;
    fn make_ref(&mut self, obj: u64, mode: i32) -> u64;
    fn delete_guarded(&mut self, entity: u64, vehicle: bool) -> bool;
    fn guarded_bool(&mut self, hash: u64, entity: u64) -> Option<bool>;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_model(&mut self, entity: u64) -> u64;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn my_vehicles(&mut self) -> Vec<u64>;
    fn remotes(&mut self) -> Vec<Remote>;
    fn player_ped_id(&mut self) -> u64;
    fn now_ms(&mut self) -> u64;
    fn chat_note(&mut self, tag: &str, text: &str);
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn freeroam_on(&mut self) -> bool;
    fn freeroam_peds(&mut self) -> i32;
    fn freeroam_cars(&mut self) -> i32;
    fn npcsync_active(&mut self) -> bool;
    fn npcsync_shares(&mut self, ptr: u64) -> bool;
    fn npcsync_keeps_new(&mut self, ptr: u64, me: u64) -> bool;
    fn npcsync_radius(&mut self) -> f32;
    fn npcsync_full(&mut self) -> bool;
    fn npcsync_yields_at(&mut self, x: f32, y: f32, z: f32) -> bool;
    fn trafficsync_active(&mut self) -> bool;
    fn trafficsync_shares(&mut self, ptr: u64) -> bool;
    fn trafficsync_radius(&mut self) -> f32;
    fn trafficsync_full(&mut self) -> bool;
    fn trafficsync_yields_at(&mut self, x: f32, y: f32, z: f32) -> bool;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub entity: u64,
    pub ptr: u64,
    pub vehicle: bool,
    pub model: u64,
    pub dist: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub on: bool,
    pub quiet: bool,
    pub radius: f32,
    pub peds: bool,
    pub cars: bool,
    pub list: Vec<Target>,
    pub at: usize,
    pub deleted: i32,
    pub failed: i32,
    pub gone: i32,
    pub occupied: i32,
    pub skip_own: i32,
    pub skip_remote: i32,
    pub skip_mission: i32,
    pub skip_player: i32,
    pub skip_far: i32,
    pub skip_bad: i32,
    pub skip_shared: i32,
    pub before_peds: i32,
    pub before_vehs: i32,
    pub done_at: u64,
    pub after_said: bool,
    pub why: String,
}

impl Default for Job {
    fn default() -> Self {
        Job {
            on: false,
            quiet: false,
            radius: K_RADIUS,
            peds: true,
            cars: true,
            list: Vec::new(),
            at: 0,
            deleted: 0,
            failed: 0,
            gone: 0,
            occupied: 0,
            skip_own: 0,
            skip_remote: 0,
            skip_mission: 0,
            skip_player: 0,
            skip_far: 0,
            skip_bad: 0,
            skip_shared: 0,
            before_peds: 0,
            before_vehs: 0,
            done_at: 0,
            after_said: true,
            why: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sweep {
    pub last: u64,
    pub said_at: u64,
    pub runs: i32,
    pub peds: i32,
    pub cars: i32,
    pub failed: i32,
    pub fail_said: i32,
    pub start_said: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewPeds {
    pub seen: BTreeSet<u64>,
    pub waiting: Vec<u64>,
    pub said_at: u64,
    pub deleted: i32,
    pub kept: i32,
    pub failed: i32,
    pub fail_said: i32,
    pub start_said: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewCars {
    pub seen: BTreeSet<u64>,
    pub waiting: Vec<(u64, u64)>,
    pub mission_said: BTreeSet<u64>,
    pub said_at: u64,
    pub deleted: i32,
    pub people: i32,
    pub kept: i32,
    pub mission: i32,
    pub failed: i32,
    pub fail_said: i32,
    pub start_said: bool,
}

#[derive(Debug, Clone)]
pub struct ClearWorld {
    pub config: Config,
    pub population: Population,
    pub job: Job,
    pub last_auto: u64,
    pub ref_broken: bool,
    pub sweep: Sweep,
    pub new_peds: NewPeds,
    pub new_cars: NewCars,
    pub ref_said: [bool; 2],
}

impl Default for ClearWorld {
    fn default() -> Self {
        ClearWorld::new()
    }
}

fn plausible_ptr(ptr: u64) -> bool {
    ptr > 0x10000 && ptr < 0x7FFF_FFFF_FFFF && (ptr & 7) == 0
}

impl ClearWorld {
    pub fn new() -> Self {
        ClearWorld {
            config: Config::default(),
            population: Population::new(),
            job: Job::default(),
            last_auto: 0,
            ref_broken: false,
            sweep: Sweep::default(),
            new_peds: NewPeds::default(),
            new_cars: NewCars::default(),
            ref_said: [false; 2],
        }
    }

    pub fn ref_table<H: Host>(&mut self, host: &mut H, capacity: &mut u32, used: &mut u32) -> bool {
        *capacity = 0;
        *used = 0;
        let base = host.game_base();
        if base == 0 {
            return false;
        }
        let Some(table) = host.read_u64(base.wrapping_add(K_REF_TABLE_RVA)) else {
            return false;
        };
        if !plausible_ptr(table) {
            return false;
        }
        let Some(cap) = host.read_u32(table.wrapping_add(0xC)) else {
            return false;
        };
        let Some(u) = host.read_u32(table.wrapping_add(0x10)) else {
            return false;
        };
        *capacity = cap;
        *used = u;
        true
    }

    pub fn ref_room<H: Host>(&mut self, host: &mut H, who: For) -> bool {
        let mut capacity = 0u32;
        let mut used = 0u32;
        self.ref_table(host, &mut capacity, &mut used);
        let room = refbudget::room(capacity, used, who);
        let idx = match who {
            For::List => 1,
            For::Client => 0,
        };
        if room == 0 && !self.ref_said[idx] {
            self.ref_said[idx] = true;
            let what = match who {
                For::List => "the objects of GetGamePool",
                For::Client => "the game's own entities",
            };
            host.log(&format!(
                "references: {} of {} in use: no new ones for {} until some are free",
                used, capacity, what
            ));
        } else if self.ref_said[idx] && room > capacity / 8 {
            self.ref_said[idx] = false;
        }
        room > 0
    }

    pub fn guarded_make_ref<H: Host>(&mut self, host: &mut H, obj: u64, who: For) -> Option<u64> {
        if host.game_base() == 0 || obj == 0 {
            return None;
        }
        let out = host.make_ref(obj, 0);
        if out != 0 {
            return Some(out);
        }
        if !self.ref_room(host, who) {
            return None;
        }
        let made = host.make_ref(obj, 2);
        if made != 0 {
            Some(made)
        } else {
            None
        }
    }

    pub fn ref_of<H: Host>(&mut self, host: &mut H, obj: u64, who: For) -> Option<u64> {
        let entity = self.guarded_make_ref(host, obj, who)?;
        let resolved = host.resolve_entity(entity).unwrap_or(0);
        if resolved == obj && host.entity_exists(entity) {
            Some(entity)
        } else {
            None
        }
    }

    pub fn guarded_delete<H: Host>(&mut self, host: &mut H, entity: u64, vehicle: bool) -> bool {
        host.delete_guarded(entity, vehicle)
    }

    pub fn count_near<H: Host>(&mut self, host: &mut H, me: u64) -> (i32, i32) {
        if self.population.state.pos_at == -1 {
            self.population.find_pos(host, me);
        }
        let at = host.entity_coords(me);
        let mut all = 0;
        let peds = self.population.near_count(host, 3, at, K_RADIUS, &mut all);
        let vehs = self.population.near_count(host, 2, at, K_RADIUS, &mut all);
        (peds, vehs)
    }

    fn add_pointer<H: Host>(
        host: &mut H,
        keep: &mut BTreeSet<u64>,
        ours: &mut BTreeSet<u64>,
        mine_now: bool,
        entity: u64,
    ) {
        if entity == 0 {
            return;
        }
        if let Some(p) = host.resolve_entity(entity) {
            if p != 0 {
                keep.insert(p);
                if mine_now {
                    ours.insert(p);
                }
            }
        }
    }

    fn add_with_car<H: Host>(
        host: &mut H,
        keep: &mut BTreeSet<u64>,
        ours: &mut BTreeSet<u64>,
        mine_now: bool,
        ped: u64,
    ) {
        Self::add_pointer(host, keep, ours, mine_now, ped);
        if ped != 0 && host.ped_in_any_vehicle(ped) {
            if let Some(v) = host.vehicle_ped_is_using(ped) {
                if v != 0 {
                    Self::add_pointer(host, keep, ours, mine_now, v);
                }
            }
        }
    }

    pub fn kept_pointers<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        n: &mut i32,
        ours: &mut BTreeSet<u64>,
    ) -> BTreeSet<u64> {
        let mut keep = BTreeSet::new();
        ours.clear();
        Self::add_with_car(host, &mut keep, ours, true, me);
        for v in host.my_vehicles() {
            Self::add_pointer(host, &mut keep, ours, true, v);
        }
        for r in host.remotes() {
            if !r.spawned {
                continue;
            }
            if r.vehicle {
                Self::add_pointer(host, &mut keep, ours, false, r.ped);
            } else {
                Self::add_with_car(host, &mut keep, ours, false, r.ped);
            }
        }
        *n = keep.len() as i32;
        keep
    }

    pub fn start<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        peds: bool,
        cars: bool,
        why: &str,
        radius: f32,
        quiet: bool,
    ) -> bool {
        if self.job.on && self.job.quiet && !quiet {
            host.log(&format!(
                "clearworld: a world sweep was under way ({} of {} done): this one takes over",
                self.job.at,
                self.job.list.len()
            ));
            self.job.on = false;
        }
        if self.job.on {
            if quiet {
                return false;
            }
            host.log("clearworld: already clearing: not started again");
            host.chat_note("clearworld", "already clearing");
            return false;
        }
        if host.game_version() != K_BUILD {
            if quiet {
                if !self.sweep.start_said {
                    host.log("world sweep: only build 1.0.2.1 is known (0x2A6520); off");
                }
                self.sweep.start_said = true;
                return false;
            }
            host.log("clearworld: only build 1.0.2.1 is known (0x2A6520); nothing done");
            host.chat_note("clearworld", "only game build 1.0.2.1 is known: nothing done");
            return false;
        }
        if self.ref_broken {
            if quiet {
                return false;
            }
            host.log("clearworld: off since the reference check failed: nothing done");
            host.chat_note("clearworld", "off: the reference check failed earlier (see the log)");
            return false;
        }
        let mut j = Job {
            peds,
            cars,
            why: why.to_string(),
            quiet,
            radius,
            ..Job::default()
        };
        if self.population.state.pos_at == -1 {
            self.population.find_pos(host, me);
        }
        if !quiet {
            let (bp, bv) = self.count_near(host, me);
            j.before_peds = bp;
            j.before_vehs = bv;
            host.log(&format!(
                "clearworld: start ({}, {}{}): {} people, {} vehicles within {:.0} m",
                why,
                if peds { "people" } else { "" },
                if cars {
                    if peds { " and cars" } else { "cars" }
                } else {
                    ""
                },
                j.before_peds,
                j.before_vehs,
                K_RADIUS
            ));
        }
        let mine = host.resolve_entity(me).unwrap_or(0);
        let back = self.guarded_make_ref(host, mine, For::Client);
        let made = back.is_some();
        let back_v = back.unwrap_or(0);
        if mine == 0 || !made || back_v != me {
            self.ref_broken = true;
            host.log(&format!(
                "clearworld: our ped's pointer 0x{:X} made into a reference gave {:016X}:{:016X} ({}), PLAYER_PED_ID() is {:016X}:{:016X}: the reference function is not what we think; nothing deleted, clearworld off",
                mine, back_v, 0u64, if made { "made" } else { "failed" }, me, 0u64
            ));
            host.log("clearworld: done (nothing deleted)");
            if !quiet {
                host.chat_note("clearworld", "the reference check failed: nothing deleted (see the log)");
            } else {
                host.log("world sweep: off (the reference check failed)");
            }
            return false;
        }
        let mut kept_n = 0;
        let mut ours = BTreeSet::new();
        let keep = self.kept_pointers(host, me, &mut kept_n, &mut ours);
        let at = host.entity_coords(me);
        for kind in [3, 2] {
            if (kind == 3 && !peds) || (kind == 2 && !cars) {
                continue;
            }
            for p in host.pool_entries(kind, 8192) {
                let pos = if self.population.state.pos_at < 0 {
                    None
                } else {
                    self.population.entity_pos(host, p)
                };
                let Some(pos) = pos else {
                    j.skip_bad += 1;
                    continue;
                };
                let dx = pos[0] - at[0];
                let dy = pos[1] - at[1];
                let dz = pos[2] - at[2];
                let d = (dx * dx + dy * dy + dz * dz).sqrt();
                if d > j.radius {
                    j.skip_far += 1;
                    continue;
                }
                if keep.contains(&p) {
                    if ours.contains(&p) {
                        j.skip_own += 1;
                    } else {
                        j.skip_remote += 1;
                    }
                    continue;
                }
                let sharing = quiet && kind == 3 && host.npcsync_active();
                if sharing && host.npcsync_shares(p) {
                    j.skip_own += 1;
                    continue;
                }
                let sharing_veh = quiet && kind == 2 && host.trafficsync_active();
                if sharing_veh && host.trafficsync_shares(p) {
                    j.skip_own += 1;
                    continue;
                }
                let Some(entity) = self.ref_of(host, p, For::Client) else {
                    j.skip_bad += 1;
                    continue;
                };
                let mission = match host.guarded_bool(K_MISSION_ENTITY_HASH, entity) {
                    Some(v) => v,
                    None => {
                        if !quiet {
                            host.log(&format!(
                                "clearworld: IS_ENTITY_A_MISSION_ENTITY failed (guarded) on 0x{:X}: skipped",
                                p
                            ));
                        }
                        j.skip_bad += 1;
                        continue;
                    }
                };
                if mission {
                    j.skip_mission += 1;
                    continue;
                }
                if sharing_veh
                    && (d > host.trafficsync_radius() || !host.trafficsync_full())
                    && !host.trafficsync_yields_at(pos[0], pos[1], pos[2])
                {
                    j.skip_shared += 1;
                    continue;
                }
                if kind == 3 {
                    let player = match host.guarded_bool(K_PED_A_PLAYER_HASH, entity) {
                        Some(v) => v,
                        None => {
                            j.skip_player += 1;
                            continue;
                        }
                    };
                    if player {
                        j.skip_player += 1;
                        continue;
                    }
                    let in_any = host.ped_in_any_vehicle(entity);
                    if sharing
                        && !in_any
                        && (d > host.npcsync_radius() || !host.npcsync_full())
                        && !host.npcsync_yields_at(pos[0], pos[1], pos[2])
                    {
                        j.skip_shared += 1;
                        continue;
                    }
                    if in_any {
                        let v = host.vehicle_ped_is_using(entity).unwrap_or(0);
                        let vp = if v != 0 {
                            host.resolve_entity(v).unwrap_or(0)
                        } else {
                            0
                        };
                        if vp != 0 && (keep.contains(&vp) || host.trafficsync_shares(vp)) {
                            j.skip_remote += 1;
                            continue;
                        }
                    }
                }
                let model = host.entity_model(entity);
                j.list.push(Target {
                    entity,
                    ptr: p,
                    vehicle: kind == 2,
                    model,
                    dist: d,
                });
            }
        }
        if !quiet {
            host.log(&format!(
                "clearworld: {} to delete; skipped {} ours, {} remote players' and cars' (and their cars), {} mission entities, {} players, {} beyond {:.0} m, {} unreadable or not resolving ({} pointers kept)",
                j.list.len(),
                j.skip_own,
                j.skip_remote,
                j.skip_mission,
                j.skip_player,
                j.skip_far,
                K_RADIUS,
                j.skip_bad,
                kept_n
            ));
        }
        if quiet {
            self.sweep.runs += 1;
            if !self.sweep.start_said {
                self.sweep.start_said = true;
                host.log(&format!(
                    "world sweep: the first: {} to delete within {:.0} m ({}{}); skipped {} ours, {} remote copies, {} mission entities, {} players",
                    j.list.len(),
                    radius,
                    if peds { "people" } else { "" },
                    if cars {
                        if peds { " and cars" } else { "cars" }
                    } else {
                        ""
                    },
                    j.skip_own,
                    j.skip_remote,
                    j.skip_mission,
                    j.skip_player
                ));
            }
        }
        j.on = true;
        self.job = j;
        if self.job.list.is_empty() {
            self.job.on = false;
            if quiet {
                return true;
            }
            self.job.done_at = host.now_ms();
            self.job.after_said = false;
            host.log("clearworld: done: nothing to delete");
        }
        true
    }

    pub fn new_peds_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.config.players_only || !self.config.empty_world || self.ref_broken {
            return;
        }
        if host.freeroam_on() && host.freeroam_peds() >= 0 {
            return;
        }
        if host.game_version() != K_BUILD {
            if !self.new_peds.start_said {
                host.log("world sweep new: only build 1.0.2.1 is known (0x2A6520); off");
            }
            self.new_peds.start_said = true;
            return;
        }
        if !self.new_peds.start_said {
            let mine = host.resolve_entity(me).unwrap_or(0);
            let back = self.guarded_make_ref(host, mine, For::Client);
            if mine == 0 || back != Some(me) {
                self.ref_broken = true;
                host.log("world sweep new: our ped's reference did not come back as PLAYER_PED_ID(): off");
                return;
            }
            self.new_peds.start_said = true;
            self.new_peds.said_at = now;
            host.log(&format!(
                "world sweep new: on (a new person of the game's own is deleted the frame it appears, {} a frame at most)",
                K_NEW_PER_FRAME
            ));
        }
        let mut now_set = BTreeSet::new();
        for p in host.pool_entries(3, 8192) {
            now_set.insert(p);
            if !self.new_peds.seen.contains(&p) {
                self.new_peds.waiting.push(p);
            }
        }
        self.new_peds.seen = now_set;
        if !self.new_peds.waiting.is_empty() {
            let mut kept_n = 0;
            let mut ours = BTreeSet::new();
            let keep = self.kept_pointers(host, me, &mut kept_n, &mut ours);
            let mut done = 0usize;
            let mut i = 0usize;
            while i < self.new_peds.waiting.len() && done < K_NEW_PER_FRAME {
                let p = self.new_peds.waiting[i];
                if !self.new_peds.seen.contains(&p) {
                    i += 1;
                    continue;
                }
                done += 1;
                let npc_active = host.npcsync_active();
                if keep.contains(&p)
                    || (npc_active && (host.npcsync_shares(p) || host.npcsync_keeps_new(p, me)))
                {
                    self.new_peds.kept += 1;
                    i += 1;
                    continue;
                }
                let Some(entity) = self.ref_of(host, p, For::Client) else {
                    self.new_peds.kept += 1;
                    i += 1;
                    continue;
                };
                let mission = match host.guarded_bool(K_MISSION_ENTITY_HASH, entity) {
                    Some(v) => v,
                    None => {
                        self.new_peds.kept += 1;
                        i += 1;
                        continue;
                    }
                };
                if mission {
                    self.new_peds.kept += 1;
                    i += 1;
                    continue;
                }
                let player = match host.guarded_bool(K_PED_A_PLAYER_HASH, entity) {
                    Some(v) => v,
                    None => {
                        self.new_peds.kept += 1;
                        i += 1;
                        continue;
                    }
                };
                if player {
                    self.new_peds.kept += 1;
                    i += 1;
                    continue;
                }
                if host.ped_in_any_vehicle(entity) {
                    let v = host.vehicle_ped_is_using(entity).unwrap_or(0);
                    let vp = if v != 0 {
                        host.resolve_entity(v).unwrap_or(0)
                    } else {
                        0
                    };
                    if vp != 0 && (keep.contains(&vp) || host.trafficsync_shares(vp)) {
                        self.new_peds.kept += 1;
                        i += 1;
                        continue;
                    }
                }
                let ok = self.guarded_delete(host, entity, false);
                if !ok || host.entity_exists(entity) {
                    self.new_peds.failed += 1;
                    if self.new_peds.fail_said < 5 {
                        let model = host.entity_model(entity);
                        host.log(&format!(
                            "world sweep new: a new person (model 0x{:016X}) could not be deleted",
                            model
                        ));
                    }
                    self.new_peds.fail_said += 1;
                    i += 1;
                    continue;
                }
                self.new_peds.deleted += 1;
                i += 1;
            }
            self.new_peds.waiting.drain(0..i);
        }
        if now.wrapping_sub(self.new_peds.said_at) >= 60000 {
            if self.new_peds.deleted != 0 || self.new_peds.failed != 0 {
                host.log(&format!(
                    "world sweep new: {} new people deleted as they appeared in the last {} s ({} kept: ours, players' or shared; {} failed; {} waiting)",
                    self.new_peds.deleted,
                    now.wrapping_sub(self.new_peds.said_at) / 1000,
                    self.new_peds.kept,
                    self.new_peds.failed,
                    self.new_peds.waiting.len()
                ));
            }
            self.new_peds.said_at = now;
            self.new_peds.deleted = 0;
            self.new_peds.kept = 0;
            self.new_peds.failed = 0;
        }
    }

    pub fn new_cars_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if !self.config.players_only
            || !self.config.empty_world
            || self.ref_broken
            || host.trafficsync_active()
        {
            return;
        }
        if host.freeroam_on() && host.freeroam_cars() >= 0 {
            return;
        }
        if host.game_version() != K_BUILD {
            if !self.new_cars.start_said {
                host.log("world sweep cars: only build 1.0.2.1 is known (0x2A6520); off");
            }
            self.new_cars.start_said = true;
            return;
        }
        if !self.new_cars.start_said {
            let mine = host.resolve_entity(me).unwrap_or(0);
            let back = self.guarded_make_ref(host, mine, For::Client);
            if mine == 0 || back != Some(me) {
                self.ref_broken = true;
                host.log("world sweep cars: our ped's reference did not come back as PLAYER_PED_ID(): off");
                return;
            }
            self.new_cars.start_said = true;
            self.new_cars.said_at = now;
            host.log(&format!(
                "world sweep cars: on (a car of the game's own is deleted {} ms after it appears, anywhere, {} a frame at most)",
                K_NEW_CAR_WAIT_MS, K_NEW_PER_FRAME
            ));
        }
        let mut now_set = BTreeSet::new();
        for p in host.pool_entries(2, 8192) {
            now_set.insert(p);
            if !self.new_cars.seen.contains(&p) {
                self.new_cars.waiting.push((p, now));
            }
        }
        self.new_cars.seen = now_set;
        if self.new_cars.waiting.is_empty() {
            return;
        }
        let mut kept_n = 0;
        let mut ours = BTreeSet::new();
        let keep = self.kept_pointers(host, me, &mut kept_n, &mut ours);
        let mut done = 0usize;
        let mut later: Vec<(u64, u64)> = Vec::new();
        let waiting = std::mem::take(&mut self.new_cars.waiting);
        for (p, since) in waiting {
            if !self.new_cars.seen.contains(&p) {
                continue;
            }
            if done >= K_NEW_PER_FRAME || now.wrapping_sub(since) < K_NEW_CAR_WAIT_MS {
                later.push((p, since));
                continue;
            }
            done += 1;
            if keep.contains(&p) {
                self.new_cars.kept += 1;
                continue;
            }
            let Some(entity) = self.ref_of(host, p, For::Client) else {
                self.new_cars.kept += 1;
                continue;
            };
            let mission = match host.guarded_bool(K_MISSION_ENTITY_HASH, entity) {
                Some(v) => v,
                None => {
                    self.new_cars.kept += 1;
                    continue;
                }
            };
            if mission {
                self.new_cars.mission += 1;
                let model = host.entity_model(entity);
                if self.new_cars.mission_said.len() < K_NEW_CARS_SAID
                    && self.new_cars.mission_said.insert(model)
                {
                    host.log(&format!(
                        "world sweep cars: a car of model 0x{:016X} kept: a mission entity (a script's)",
                        model
                    ));
                }
                continue;
            }
            let mut riders: Vec<u64> = Vec::new();
            let mut keep_car = false;
            for seat in -1..=15 {
                if keep_car {
                    break;
                }
                let r = host.ped_in_seat(entity, seat);
                if r == 0 || !host.entity_exists(r) {
                    continue;
                }
                let rp = host.resolve_entity(r).unwrap_or(0);
                if rp == 0 || keep.contains(&rp) {
                    keep_car = true;
                    break;
                }
                let r_mission = match host.guarded_bool(K_MISSION_ENTITY_HASH, r) {
                    Some(v) => v,
                    None => {
                        keep_car = true;
                        break;
                    }
                };
                if r_mission {
                    keep_car = true;
                    break;
                }
                let r_player = match host.guarded_bool(K_PED_A_PLAYER_HASH, r) {
                    Some(v) => v,
                    None => {
                        keep_car = true;
                        break;
                    }
                };
                if r_player {
                    keep_car = true;
                    break;
                }
                riders.push(r);
            }
            if keep_car {
                self.new_cars.kept += 1;
                continue;
            }
            for r in riders {
                if self.guarded_delete(host, r, false) && !host.entity_exists(r) {
                    self.new_cars.people += 1;
                }
            }
            let model = host.entity_model(entity);
            let ok = self.guarded_delete(host, entity, true);
            if !ok || host.entity_exists(entity) {
                self.new_cars.failed += 1;
                if self.new_cars.fail_said < 5 {
                    host.log(&format!(
                        "world sweep cars: a car (model 0x{:016X}) could not be deleted",
                        model
                    ));
                }
                self.new_cars.fail_said += 1;
                continue;
            }
            self.new_cars.deleted += 1;
        }
        self.new_cars.waiting = later;
        if now.wrapping_sub(self.new_cars.said_at) >= 60000 {
            if self.new_cars.deleted != 0 || self.new_cars.failed != 0 || self.new_cars.mission != 0 {
                host.log(&format!(
                    "world sweep cars: {} cars of the game's own deleted in the last {} s (with {} people in them; {} kept: ours, players' or with a player in them; {} kept as mission entities; {} failed; {} waiting)",
                    self.new_cars.deleted,
                    now.wrapping_sub(self.new_cars.said_at) / 1000,
                    self.new_cars.people,
                    self.new_cars.kept,
                    self.new_cars.mission,
                    self.new_cars.failed,
                    self.new_cars.waiting.len()
                ));
            }
            self.new_cars.said_at = now;
            self.new_cars.deleted = 0;
            self.new_cars.people = 0;
            self.new_cars.kept = 0;
            self.new_cars.mission = 0;
            self.new_cars.failed = 0;
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        {
            let up_new = me != 0 && !host.loading_screen() && host.screen_faded_in();
            if up_new {
                self.new_peds_step(host, me, now);
                self.new_cars_step(host, me, now);
            }
        }
        if self.job.on {
            for _ in 0..K_PER_FRAME {
                if self.job.at >= self.job.list.len() {
                    break;
                }
                let t = self.job.list[self.job.at].clone();
                self.job.at += 1;
                if host.resolve_entity(t.entity).unwrap_or(0) != t.ptr || !host.entity_exists(t.entity) {
                    self.job.gone += 1;
                    continue;
                }
                if t.vehicle {
                    let mut who = 0u64;
                    for seat in -1..=6 {
                        let p = host.ped_in_seat(t.entity, seat);
                        if p != 0 && host.entity_exists(p) {
                            who = p;
                            break;
                        }
                    }
                    if who != 0 {
                        self.job.occupied += 1;
                        if !self.job.quiet {
                            host.log(&format!(
                                "clearworld: vehicle model 0x{:016X} at {:.1} m kept: someone is still in it",
                                t.model, t.dist
                            ));
                        }
                        continue;
                    }
                }
                if !self.guarded_delete(host, t.entity, t.vehicle) {
                    self.job.failed += 1;
                    let suppress = if self.job.quiet {
                        let prior = self.sweep.fail_said;
                        self.sweep.fail_said += 1;
                        prior >= 5
                    } else {
                        false
                    };
                    if !suppress {
                        host.log(&format!(
                            "clearworld: deleting {} model 0x{:016X} at {:.1} m failed (guarded)",
                            if t.vehicle { "vehicle" } else { "ped" },
                            t.model,
                            t.dist
                        ));
                    }
                    continue;
                }
                if host.entity_exists(t.entity) {
                    self.job.failed += 1;
                    let suppress = if self.job.quiet {
                        let prior = self.sweep.fail_said;
                        self.sweep.fail_said += 1;
                        prior >= 5
                    } else {
                        false
                    };
                    if !suppress {
                        host.log(&format!(
                            "clearworld: {} model 0x{:016X} at {:.1} m is still there after DELETE",
                            if t.vehicle { "vehicle" } else { "ped" },
                            t.model,
                            t.dist
                        ));
                    }
                    continue;
                }
                self.job.deleted += 1;
                if self.job.quiet {
                    if t.vehicle {
                        self.sweep.cars += 1;
                    } else {
                        self.sweep.peds += 1;
                    }
                    continue;
                }
                host.log(&format!(
                    "clearworld: deleted {} model 0x{:016X} at {:.1} m",
                    if t.vehicle { "vehicle" } else { "ped" },
                    t.model,
                    t.dist
                ));
            }
            if self.job.at >= self.job.list.len() {
                self.job.on = false;
                if self.job.quiet {
                    self.sweep.failed += self.job.failed;
                    return;
                }
                self.job.done_at = now;
                self.job.after_said = false;
                let tried = self.job.list.len();
                let deleted = self.job.deleted;
                let failed = self.job.failed;
                host.log(&format!(
                    "clearworld: done: {} tried, {} deleted, {} failed, {} gone before their turn, {} cars kept with someone in them",
                    tried, deleted, failed, self.job.gone, self.job.occupied
                ));
                host.chat_note(
                    "clearworld",
                    &format!("deleted {} of {} ({} failed)", deleted, tried, failed),
                );
            }
            return;
        }
        if !self.job.after_said
            && now.wrapping_sub(self.job.done_at) >= 1000
            && me != 0
        {
            self.job.after_said = true;
            let (peds, vehs) = self.count_near(host, me);
            host.log(&format!(
                "clearworld: 1 s after: {} people, {} vehicles within {:.0} m (before: {}, {})",
                peds, vehs, K_RADIUS, self.job.before_peds, self.job.before_vehs
            ));
        }
        let up = me != 0 && !host.loading_screen() && host.screen_faded_in();
        if self.config.world_sweep > 0 && self.config.players_only && self.config.empty_world && up {
            let peds = !(host.freeroam_on() && host.freeroam_peds() >= 0);
            let cars = !(host.freeroam_on() && host.freeroam_cars() >= 0);
            if self.sweep.last == 0 {
                self.sweep.last = now;
                self.sweep.said_at = now;
            }
            if (peds || cars)
                && now.wrapping_sub(self.sweep.last) >= (self.config.world_sweep as u64) * 1000
            {
                self.sweep.last = now;
                let radius = self.config.world_sweep_radius;
                self.start(host, me, peds, cars, "world_sweep", radius, true);
            }
            if now.wrapping_sub(self.sweep.said_at) >= 60000 {
                if self.sweep.peds != 0 || self.sweep.cars != 0 || self.sweep.failed != 0 {
                    host.log(&format!(
                        "world sweep: deleted {} people and {} cars within {:.0} m in the last {} s ({} sweeps, {} failed)",
                        self.sweep.peds,
                        self.sweep.cars,
                        self.config.world_sweep_radius,
                        now.wrapping_sub(self.sweep.said_at) / 1000,
                        self.sweep.runs,
                        self.sweep.failed
                    ));
                }
                self.sweep.said_at = now;
                self.sweep.peds = 0;
                self.sweep.cars = 0;
                self.sweep.failed = 0;
                self.sweep.runs = 0;
            }
        }
        if self.config.clear_world_every > 0
            && me != 0
            && !host.loading_screen()
            && host.screen_faded_in()
        {
            if self.last_auto == 0 {
                self.last_auto = now;
            }
            if now.wrapping_sub(self.last_auto)
                >= (self.config.clear_world_every as u64) * 1000
            {
                self.last_auto = now;
                self.start(host, me, true, true, "clear_world_every", K_RADIUS, false);
            }
        }
    }

    pub fn command<H: Host>(&mut self, host: &mut H, line: &str) -> bool {
        let l = line.strip_prefix('/').unwrap_or(line);
        if !l.starts_with("clearworld") {
            return false;
        }
        let mut arg = if l.len() > 10 { &l[10..] } else { "" };
        while let Some(rest) = arg.strip_prefix(' ') {
            arg = rest;
        }
        let peds = arg.is_empty() || arg == "peds" || arg == "people";
        let cars = arg.is_empty() || arg == "cars" || arg == "vehicles";
        if !peds && !cars {
            host.chat_note("clearworld", "clearworld, clearworld peds or clearworld cars");
            return true;
        }
        host.log(&format!("clearworld: asked in the chat ({})", line));
        let me = host.player_ped_id();
        if me == 0 {
            host.log("clearworld: PLAYER_PED_ID invalid: nothing done");
            host.chat_note("clearworld", "no ped of ours yet: nothing done");
            return true;
        }
        if self.start(host, me, peds, cars, "chat", K_RADIUS, false) {
            if !self.job.list.is_empty() {
                let b = format!(
                    "deleting {} within {:.0} m (log: clearworld)",
                    self.job.list.len(),
                    K_RADIUS
                );
                host.chat_note("clearworld", &b);
            } else {
                host.chat_note("clearworld", "nothing to delete");
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::population::Host as PopHost;
    use std::collections::BTreeMap;

    const POS_AT: i32 = 0x100;
    const BASE: u64 = 0x1000_0000;
    const TABLE: u64 = 0x2000_0000;
    const ME: u64 = 0xA001;
    const ME_PTR: u64 = 0x5000;
    const CAR_PTR: u64 = 0x5100;
    const PED_PTR: u64 = 0x5200;
    const VEH_PTR: u64 = 0x5300;

    struct Mock {
        version: u32,
        base: u64,
        me: u64,
        refs: BTreeMap<u64, u64>,
        by_ptr: BTreeMap<u64, u64>,
        next_ref: u64,
        exists: BTreeSet<u64>,
        peds: Vec<u64>,
        vehicles: Vec<u64>,
        mem_u64: BTreeMap<u64, u64>,
        mem_u32: BTreeMap<u64, u32>,
        mem_f32: BTreeMap<u64, f32>,
        coords: BTreeMap<u64, [f32; 3]>,
        my_vehicles: Vec<u64>,
        remotes: Vec<Remote>,
        mission: BTreeSet<u64>,
        players: BTreeSet<u64>,
        bad_bool: BTreeSet<u64>,
        models: BTreeMap<u64, u64>,
        seats: BTreeMap<(u64, i32), u64>,
        in_vehicle: BTreeMap<u64, u64>,
        fail_delete: BTreeSet<u64>,
        fail_make: bool,
        delete_calls: Vec<(u64, bool)>,
        logs: Vec<String>,
        notes: Vec<(String, String)>,
        freeroam_on: bool,
        freeroam_peds: i32,
        freeroam_cars: i32,
        npc_active: bool,
        npc_shares: BTreeSet<u64>,
        npc_keeps_new: BTreeSet<u64>,
        npc_radius: f32,
        npc_full: bool,
        npc_yields: bool,
        traffic_active: bool,
        traffic_shares: BTreeSet<u64>,
        traffic_radius: f32,
        traffic_full: bool,
        traffic_yields: bool,
        loading: bool,
        faded_in: bool,
        now: u64,
    }

    impl Mock {
        fn new() -> Self {
            let mut m = Mock {
                version: K_BUILD,
                base: BASE,
                me: ME,
                refs: BTreeMap::new(),
                by_ptr: BTreeMap::new(),
                next_ref: 0xA100,
                exists: BTreeSet::new(),
                peds: Vec::new(),
                vehicles: Vec::new(),
                mem_u64: BTreeMap::new(),
                mem_u32: BTreeMap::new(),
                mem_f32: BTreeMap::new(),
                coords: BTreeMap::new(),
                my_vehicles: Vec::new(),
                remotes: Vec::new(),
                mission: BTreeSet::new(),
                players: BTreeSet::new(),
                bad_bool: BTreeSet::new(),
                models: BTreeMap::new(),
                seats: BTreeMap::new(),
                in_vehicle: BTreeMap::new(),
                fail_delete: BTreeSet::new(),
                fail_make: false,
                delete_calls: Vec::new(),
                logs: Vec::new(),
                notes: Vec::new(),
                freeroam_on: false,
                freeroam_peds: 0,
                freeroam_cars: 0,
                npc_active: false,
                npc_shares: BTreeSet::new(),
                npc_keeps_new: BTreeSet::new(),
                npc_radius: 100.0,
                npc_full: false,
                npc_yields: false,
                traffic_active: false,
                traffic_shares: BTreeSet::new(),
                traffic_radius: 100.0,
                traffic_full: false,
                traffic_yields: false,
                loading: false,
                faded_in: true,
                now: 1000,
            };
            m.mem_u64.insert(BASE + K_REF_TABLE_RVA, TABLE);
            m.mem_u32.insert(TABLE + 0xC, 1000);
            m.mem_u32.insert(TABLE + 0x10, 100);
            m.bind(ME_PTR, ME);
            m.set_pos(ME_PTR, [0.0, 0.0, 0.0]);
            m
        }

        fn bind(&mut self, ptr: u64, entity: u64) {
            self.refs.insert(entity, ptr);
            self.by_ptr.insert(ptr, entity);
            self.exists.insert(entity);
        }

        fn entity_for(&mut self, ptr: u64) -> u64 {
            if let Some(e) = self.by_ptr.get(&ptr) {
                return *e;
            }
            let e = self.next_ref;
            self.next_ref += 1;
            self.bind(ptr, e);
            e
        }

        fn set_pos(&mut self, ptr: u64, pos: [f32; 3]) {
            let a = ptr + POS_AT as u64;
            self.mem_f32.insert(a, pos[0]);
            self.mem_f32.insert(a + 4, pos[1]);
            self.mem_f32.insert(a + 8, pos[2]);
            self.coords.insert(ptr, pos);
        }

        fn ped(&mut self, ptr: u64, pos: [f32; 3]) -> u64 {
            let e = self.entity_for(ptr);
            self.set_pos(ptr, pos);
            self.peds.push(ptr);
            e
        }

        fn car(&mut self, ptr: u64, pos: [f32; 3]) -> u64 {
            let e = self.entity_for(ptr);
            self.set_pos(ptr, pos);
            self.vehicles.push(ptr);
            e
        }

        fn raw_ped(&mut self, ptr: u64, pos: [f32; 3]) {
            self.set_pos(ptr, pos);
            self.peds.push(ptr);
        }

        fn logs_with(&self, text: &str) -> usize {
            self.logs.iter().filter(|l| l.as_str() == text).count()
        }

        fn logs_contain(&self, text: &str) -> usize {
            self.logs.iter().filter(|l| l.contains(text)).count()
        }

        fn notes_with(&self, text: &str) -> usize {
            self.notes.iter().filter(|(_, t)| t == text).count()
        }
    }

    impl PopHost for Mock {
        fn npcs_active(&mut self) -> bool {
            self.npc_active
        }
        fn traffics_active(&mut self) -> bool {
            self.traffic_active
        }
        fn driven_active(&mut self) -> bool {
            false
        }
        fn parked_active(&mut self) -> bool {
            false
        }
        fn set_ped_density(&mut self, _v: f32) {}
        fn set_scenario_ped_density(&mut self, _v: f32) {}
        fn set_wandering_ped_density(&mut self, _v: f32) {}
        fn set_vehicle_density(&mut self, _v: f32) {}
        fn set_random_vehicle_density(&mut self, _v: f32) {}
        fn set_parked_vehicle_density(&mut self, _v: f32) {}
        fn set_ambient_vehicle_range(&mut self, _v: f32) -> bool {
            true
        }
        fn disable_ambient_road_population(&mut self, _v: bool) -> bool {
            true
        }
        fn set_random_trains(&mut self, _v: bool) {}
        fn set_random_boats(&mut self, _v: bool) {}
        fn set_create_random_cops(&mut self, _v: bool) {}
        fn ped_valid(&mut self, me: u64) -> bool {
            me != 0
        }
        fn loading_screen(&mut self) -> bool {
            self.loading
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded_in
        }
        fn ped_in_any_vehicle(&mut self, me: u64) -> bool {
            self.in_vehicle.contains_key(&me)
        }
        fn vehicle_ped_is_using(&mut self, me: u64) -> Option<u64> {
            self.in_vehicle.get(&me).copied()
        }
        fn set_entity_as_mission_entity(&mut self, _v: u64) {}
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            let ptr = self.refs.get(&entity).copied().unwrap_or(0);
            self.coords.get(&ptr).copied().unwrap_or([0.0; 3])
        }
        fn clear_area(&mut self, _at: [f32; 3], _r: f32) -> bool {
            true
        }
        fn resolve_entity(&mut self, me: u64) -> Option<u64> {
            self.refs.get(&me).copied()
        }
        fn read_f32(&mut self, addr: u64) -> Option<f32> {
            self.mem_f32.get(&addr).copied()
        }
        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.mem_u64.get(&addr).copied()
        }
        fn pool_entries(&mut self, kind: i32, limit: usize) -> Vec<u64> {
            let src = if kind == 3 { &self.peds } else { &self.vehicles };
            let mut v = src.clone();
            v.truncate(limit);
            v
        }
        fn native_exists(&mut self, _hash: u64) -> bool {
            true
        }
        fn insert_pop_sphere(&mut self) -> Option<i32> {
            None
        }
        fn remove_pop_sphere(&mut self, _id: i32) -> bool {
            true
        }
        fn generators(&mut self, _on: bool) -> bool {
            true
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    impl Host for Mock {
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn game_base(&mut self) -> u64 {
            self.base
        }
        fn make_ref(&mut self, obj: u64, mode: i32) -> u64 {
            if self.fail_make {
                return 0;
            }
            if let Some(e) = self.by_ptr.get(&obj) {
                return *e;
            }
            if mode == 2 {
                return self.entity_for(obj);
            }
            0
        }
        fn delete_guarded(&mut self, entity: u64, vehicle: bool) -> bool {
            self.delete_calls.push((entity, vehicle));
            if self.fail_delete.contains(&entity) {
                return false;
            }
            if let Some(ptr) = self.refs.get(&entity).copied() {
                self.peds.retain(|p| *p != ptr);
                self.vehicles.retain(|p| *p != ptr);
            }
            self.exists.remove(&entity);
            true
        }
        fn guarded_bool(&mut self, hash: u64, entity: u64) -> Option<bool> {
            if self.bad_bool.contains(&entity) {
                return None;
            }
            if hash == K_MISSION_ENTITY_HASH {
                Some(self.mission.contains(&entity))
            } else {
                Some(self.players.contains(&entity))
            }
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.contains(&entity)
        }
        fn entity_model(&mut self, entity: u64) -> u64 {
            self.models.get(&entity).copied().unwrap_or(0)
        }
        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            self.seats.get(&(vehicle, seat)).copied().unwrap_or(0)
        }
        fn my_vehicles(&mut self) -> Vec<u64> {
            self.my_vehicles.clone()
        }
        fn remotes(&mut self) -> Vec<Remote> {
            self.remotes.clone()
        }
        fn player_ped_id(&mut self) -> u64 {
            self.me
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn chat_note(&mut self, tag: &str, text: &str) {
            self.notes.push((tag.to_string(), text.to_string()));
        }
        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.mem_u32.get(&addr).copied()
        }
        fn freeroam_on(&mut self) -> bool {
            self.freeroam_on
        }
        fn freeroam_peds(&mut self) -> i32 {
            self.freeroam_peds
        }
        fn freeroam_cars(&mut self) -> i32 {
            self.freeroam_cars
        }
        fn npcsync_active(&mut self) -> bool {
            self.npc_active
        }
        fn npcsync_shares(&mut self, ptr: u64) -> bool {
            self.npc_shares.contains(&ptr)
        }
        fn npcsync_keeps_new(&mut self, ptr: u64, _me: u64) -> bool {
            self.npc_keeps_new.contains(&ptr)
        }
        fn npcsync_radius(&mut self) -> f32 {
            self.npc_radius
        }
        fn npcsync_full(&mut self) -> bool {
            self.npc_full
        }
        fn npcsync_yields_at(&mut self, _x: f32, _y: f32, _z: f32) -> bool {
            self.npc_yields
        }
        fn trafficsync_active(&mut self) -> bool {
            self.traffic_active
        }
        fn trafficsync_shares(&mut self, ptr: u64) -> bool {
            self.traffic_shares.contains(&ptr)
        }
        fn trafficsync_radius(&mut self) -> f32 {
            self.traffic_radius
        }
        fn trafficsync_full(&mut self) -> bool {
            self.traffic_full
        }
        fn trafficsync_yields_at(&mut self, _x: f32, _y: f32, _z: f32) -> bool {
            self.traffic_yields
        }
    }

    fn with_pos(host: &mut Mock, cw: &mut ClearWorld) {
        host.set_pos(ME_PTR, [0.0, 0.0, 0.0]);
        cw.population.state.pos_at = POS_AT;
        cw.population.state.pos_ptr = -1;
    }

    #[test]
    fn config_and_reference_checks() {
        let d = Config::default();
        assert_eq!(d.clear_world_every, 0);
        assert_eq!(d.world_sweep, 2);
        assert_eq!(d.world_sweep_radius, 300.0);
        assert!(d.players_only);
        assert!(d.empty_world);
        let p = Config::from_ini(Some("15"), Some("-3"), Some("9999"), Some("0"), Some("0"));
        assert_eq!(p.clear_world_every, 15);
        assert_eq!(p.world_sweep, 0);
        assert_eq!(p.world_sweep_radius, 1000.0);
        assert!(!p.players_only);
        assert!(!p.empty_world);
        let q = Config::from_ini(None, None, Some("10"), None, None);
        assert_eq!(q.world_sweep_radius, 50.0);
        assert!(q.players_only);
        assert!(q.empty_world);
        assert_eq!(q.world_sweep, 2);
        let r = Config::from_ini(Some("abc"), Some("7x"), Some("abc"), None, None);
        assert_eq!(r.clear_world_every, 0);
        assert_eq!(r.world_sweep, 7);
        assert_eq!(r.world_sweep_radius, 50.0);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        let mut cap = 0u32;
        let mut used = 0u32;
        assert!(cw.ref_table(&mut host, &mut cap, &mut used));
        assert_eq!((cap, used), (1000, 100));
        host.mem_u32.insert(TABLE + 0x10, 1000);
        assert!(!cw.ref_room(&mut host, For::Client));
        assert_eq!(
            host.logs_with("references: 1000 of 1000 in use: no new ones for the game's own entities until some are free"),
            1
        );
        host.mem_u32.insert(TABLE + 0x10, 1000);
        assert!(!cw.ref_room(&mut host, For::Client));
        assert_eq!(host.logs_contain("no new ones for the game's own entities"), 1);
        host.mem_u32.insert(TABLE + 0x10, 100);
        assert!(cw.ref_room(&mut host, For::Client));
        host.mem_u32.insert(TABLE + 0x10, 1000);
        assert!(!cw.ref_room(&mut host, For::Client));
        assert_eq!(host.logs_contain("no new ones for the game's own entities"), 2);
        host.mem_u32.insert(TABLE + 0x10, 500);
        assert!(!cw.ref_room(&mut host, For::List));
        assert_eq!(
            host.logs_with("references: 500 of 1000 in use: no new ones for the objects of GetGamePool until some are free"),
            1
        );
        host.mem_u32.insert(TABLE + 0x10, 100);
        host.raw_ped(0x6000, [5.0, 0.0, 0.0]);
        let e = cw.guarded_make_ref(&mut host, 0x6000, For::Client).unwrap();
        assert_eq!(host.resolve_entity(e), Some(0x6000));
        assert!(host.entity_exists(e));
        assert_eq!(cw.guarded_make_ref(&mut host, 0x6000, For::Client), Some(e));
        assert_eq!(cw.ref_of(&mut host, 0x6000, For::Client), Some(e));
        host.exists.remove(&e);
        assert_eq!(cw.ref_of(&mut host, 0x6000, For::Client), None);
        assert_eq!(cw.guarded_make_ref(&mut host, 0x6000, For::Client), Some(e));
        host.mem_u32.insert(TABLE + 0x10, 1000);
        assert_eq!(cw.guarded_make_ref(&mut host, 0x6000, For::Client), Some(e));
        host.mem_u32.insert(TABLE + 0x10, 100);
        host.fail_make = true;
        assert_eq!(cw.guarded_make_ref(&mut host, 0x6100, For::Client), None);
        host.fail_make = false;
        let new_e = cw.guarded_make_ref(&mut host, 0x6100, For::Client).unwrap();
        assert_eq!(host.resolve_entity(new_e), Some(0x6100));
        host.base = 0;
        assert_eq!(cw.guarded_make_ref(&mut host, 0x6100, For::Client), None);
        assert!(!cw.ref_table(&mut host, &mut cap, &mut used));
        assert_eq!((cap, used), (0, 0));
        host.base = BASE;
        host.mem_u64.remove(&(BASE + K_REF_TABLE_RVA));
        assert!(!cw.ref_table(&mut host, &mut cap, &mut used));
        host.mem_u64.insert(BASE + K_REF_TABLE_RVA, 0x1234);
        assert!(!cw.ref_table(&mut host, &mut cap, &mut used));
    }

    #[test]
    fn command_errors_ref_check_and_takeover() {
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        with_pos(&mut host, &mut cw);
        assert!(!cw.command(&mut host, "clear"));
        assert!(cw.command(&mut host, "/clearworld foo"));
        assert_eq!(host.notes_with("clearworld, clearworld peds or clearworld cars"), 1);
        assert_eq!(host.logs_contain("asked in the chat"), 0);

        host.me = 0;
        assert!(cw.command(&mut host, "clearworld peds"));
        assert_eq!(host.logs_with("clearworld: PLAYER_PED_ID invalid: nothing done"), 1);
        assert_eq!(host.notes_with("no ped of ours yet: nothing done"), 1);
        host.me = ME;

        host.version = 1;
        assert!(cw.command(&mut host, "clearworld cars"));
        assert_eq!(
            host.logs_with("clearworld: only build 1.0.2.1 is known (0x2A6520); nothing done"),
            1
        );
        assert_eq!(host.notes_with("only game build 1.0.2.1 is known: nothing done"), 1);
        assert!(!cw.job.on);
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert_eq!(
            host.logs_with("world sweep: only build 1.0.2.1 is known (0x2A6520); off"),
            1
        );
        assert!(cw.sweep.start_said);
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert_eq!(host.logs_contain("world sweep: only build 1.0.2.1 is known"), 1);
        host.version = K_BUILD;
        cw.sweep.start_said = false;

        cw.ref_broken = true;
        assert!(cw.command(&mut host, "clearworld"));
        assert_eq!(
            host.logs_with("clearworld: off since the reference check failed: nothing done"),
            1
        );
        assert_eq!(host.notes_with("off: the reference check failed earlier (see the log)"), 1);
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        cw.ref_broken = false;

        assert!(cw.command(&mut host, "clearworld"));
        assert_eq!(host.logs_with("clearworld: asked in the chat (clearworld)"), 2);
        assert_eq!(host.logs_contain("clearworld: asked in the chat"), 4);
        assert_eq!(
            host.logs_with("clearworld: start (chat, people and cars): 0 people, 0 vehicles within 150 m"),
            1
        );
        assert_eq!(
            host.logs_with(
                "clearworld: 0 to delete; skipped 0 ours, 0 remote players' and cars' (and their cars), 0 mission entities, 0 players, 0 beyond 150 m, 0 unreadable or not resolving (1 pointers kept)"
            ),
            1
        );
        assert_eq!(host.logs_with("clearworld: done: nothing to delete"), 1);
        assert_eq!(host.notes_with("nothing to delete"), 1);
        assert!(!cw.job.on);
        assert_eq!(cw.job.done_at, 1000);
        assert!(!cw.job.after_said);

        let entity = host.ped(PED_PTR, [5.0, 0.0, 0.0]);
        let _ = entity;
        assert!(cw.command(&mut host, "clearworld"));
        assert!(cw.job.on);
        assert_eq!(cw.job.list.len(), 1);
        assert!(!cw.start(&mut host, ME, true, true, "chat", K_RADIUS, false));
        assert_eq!(host.logs_with("clearworld: already clearing: not started again"), 1);
        assert_eq!(host.notes_with("already clearing"), 1);
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert_eq!(host.logs_contain("already clearing"), 1);

        cw.job.on = false;
        assert!(cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert!(cw.job.on && cw.job.quiet);
        assert!(cw.start(&mut host, ME, true, true, "chat", K_RADIUS, false));
        assert_eq!(
            host.logs_with("clearworld: a world sweep was under way (0 of 1 done): this one takes over"),
            1
        );
        assert!(cw.job.on && !cw.job.quiet);
        assert_eq!(cw.job.why, "chat");

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        with_pos(&mut host, &mut cw);
        host.refs.remove(&ME);
        assert!(!cw.start(&mut host, ME, true, true, "chat", K_RADIUS, false));
        assert!(cw.ref_broken);
        assert_eq!(
            host.logs_with(
                "clearworld: our ped's pointer 0x0 made into a reference gave 0000000000000000:0000000000000000 (failed), PLAYER_PED_ID() is 000000000000A001:0000000000000000: the reference function is not what we think; nothing deleted, clearworld off"
            ),
            1
        );
        assert_eq!(host.logs_with("clearworld: done (nothing deleted)"), 1);
        assert_eq!(host.notes_with("the reference check failed: nothing deleted (see the log)"), 1);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        with_pos(&mut host, &mut cw);
        host.refs.remove(&ME);
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert!(cw.ref_broken);
        assert_eq!(host.logs_with("world sweep: off (the reference check failed)"), 1);
        assert!(host.notes.is_empty());
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert_eq!(host.logs_contain("world sweep: off"), 1);
    }

    #[test]
    fn selection_deletion_and_after_count() {
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        cw.config.players_only = false;
        cw.config.empty_world = false;
        with_pos(&mut host, &mut cw);
        host.peds.push(ME_PTR);
        let car = host.car(CAR_PTR, [0.0, 0.0, 0.0]);
        host.in_vehicle.insert(ME, car);
        let my_car = host.car(0x5400, [2.0, 0.0, 0.0]);
        host.my_vehicles.push(my_car);
        let ped = host.ped(PED_PTR, [5.0, 0.0, 0.0]);
        let veh = host.car(VEH_PTR, [5.0, 0.0, 0.0]);
        host.in_vehicle.insert(ped, veh);
        host.remotes.push(Remote {
            spawned: true,
            vehicle: false,
            ped,
        });
        let remote_veh = host.car(0x5500, [6.0, 0.0, 0.0]);
        host.remotes.push(Remote {
            spawned: true,
            vehicle: true,
            ped: remote_veh,
        });
        let amb = host.ped(0x5600, [10.0, 0.0, 0.0]);
        let mission = host.ped(0x5700, [10.0, 0.0, 0.0]);
        host.mission.insert(mission);
        let player = host.ped(0x5800, [10.0, 0.0, 0.0]);
        host.players.insert(player);
        host.ped(0x5900, [200.0, 0.0, 0.0]);
        let badb = host.ped(0x5A00, [10.0, 0.0, 0.0]);
        host.bad_bool.insert(badb);
        let badref = host.ped(0x5B00, [10.0, 0.0, 0.0]);
        host.exists.remove(&badref);
        let target = host.car(0x5C00, [20.0, 0.0, 0.0]);
        host.models.insert(target, 0x222);
        let occ = host.car(0x5D00, [21.0, 0.0, 0.0]);
        host.models.insert(occ, 0x333);
        let rider = host.entity_for(0x5E00);
        host.seats.insert((target, -1), rider);
        let fail = host.car(0x5F00, [22.0, 0.0, 0.0]);
        host.models.insert(fail, 0x444);
        host.fail_delete.insert(fail);
        let gone = host.ped(0x6000, [9.0, 0.0, 0.0]);
        host.models.insert(amb, 0x555);
        let _ = gone;

        assert!(cw.command(&mut host, "/clearworld"));
        assert_eq!(
            host.logs_with("clearworld: start (chat, people and cars): 8 people, 7 vehicles within 150 m"),
            1
        );
        assert_eq!(
            host.logs_with(
                "clearworld: 5 to delete; skipped 3 ours, 3 remote players' and cars' (and their cars), 1 mission entities, 1 players, 1 beyond 150 m, 2 unreadable or not resolving (6 pointers kept)"
            ),
            1
        );
        assert_eq!(
            host.logs_with("clearworld: IS_ENTITY_A_MISSION_ENTITY failed (guarded) on 0x5A00: skipped"),
            1
        );
        assert_eq!(cw.job.list.len(), 5);
        assert_eq!(cw.job.list[0].entity, amb);
        assert_eq!(cw.job.list[0].ptr, 0x5600);
        assert!(!cw.job.list[0].vehicle);
        assert_eq!(cw.job.list[1].entity, gone);
        assert_eq!(cw.job.list[2].entity, target);
        assert!(cw.job.list[2].vehicle);
        assert_eq!(cw.job.list[3].entity, occ);
        assert_eq!(cw.job.list[4].entity, fail);
        assert_eq!(cw.job.list[4].dist, 22.0);
        assert_eq!(cw.job.why, "chat");
        assert_eq!(cw.job.before_peds, 8);
        assert_eq!(cw.job.before_vehs, 7);

        host.now = 1000;
        host.exists.remove(&gone);
        cw.step(&mut host, ME, 1000);
        assert_eq!(cw.job.at, 4);
        assert!(cw.job.on);
        assert_eq!(cw.job.deleted, 2);
        assert_eq!(cw.job.gone, 1);
        assert_eq!(cw.job.occupied, 1);
        assert_eq!(cw.job.failed, 0);
        assert_eq!(
            host.logs_with("clearworld: deleted ped model 0x0000000000000555 at 10.0 m"),
            1
        );
        assert_eq!(
            host.logs_with("clearworld: vehicle model 0x0000000000000222 at 20.0 m kept: someone is still in it"),
            1
        );
        assert_eq!(
            host.logs_with("clearworld: deleted vehicle model 0x0000000000000333 at 21.0 m"),
            1
        );
        assert_eq!(host.delete_calls, vec![(amb, false), (occ, true)]);

        cw.step(&mut host, ME, 1100);
        assert!(!cw.job.on);
        assert_eq!(cw.job.deleted, 2);
        assert_eq!(cw.job.failed, 1);
        assert_eq!(cw.job.done_at, 1100);
        assert!(!cw.job.after_said);
        assert_eq!(
            host.logs_with("clearworld: deleting vehicle model 0x0000000000000444 at 22.0 m failed (guarded)"),
            1
        );
        assert_eq!(
            host.logs_with(
                "clearworld: done: 5 tried, 2 deleted, 1 failed, 1 gone before their turn, 1 cars kept with someone in them"
            ),
            1
        );
        assert_eq!(host.notes_with("deleted 2 of 5 (1 failed)"), 1);

        host.now = 2101;
        cw.step(&mut host, ME, 2101);
        assert!(cw.job.after_said);
        assert_eq!(
            host.logs_with("clearworld: 1 s after: 7 people, 6 vehicles within 150 m (before: 8, 7)"),
            1
        );
    }

    #[test]
    fn quiet_sweep_sharing_and_suppressed_logs() {
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        with_pos(&mut host, &mut cw);
        let amb1 = host.ped(0x8000, [5.0, 0.0, 0.0]);
        let _amb2 = host.ped(0x8100, [9.0, 0.0, 0.0]);
        let share = host.ped(0x8200, [11.0, 0.0, 0.0]);
        let _ = share;
        let mission = host.ped(0x8300, [5.0, 0.0, 0.0]);
        host.mission.insert(mission);
        host.npc_active = true;
        host.npc_shares.insert(0x8200);
        host.npc_radius = 8.0;
        host.npc_full = true;
        host.npc_yields = false;
        let _c1 = host.car(0x8400, [12.0, 0.0, 0.0]);
        let _c2 = host.car(0x8500, [14.0, 0.0, 0.0]);
        host.traffic_shares.insert(0x8500);
        let _c3 = host.car(0x8600, [20.0, 0.0, 0.0]);
        host.traffic_active = true;
        host.traffic_radius = 15.0;
        host.traffic_full = false;
        host.traffic_yields = false;

        assert!(cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert!(cw.job.on && cw.job.quiet);
        assert_eq!(cw.job.why, "world_sweep");
        assert_eq!(cw.job.radius, 300.0);
        assert_eq!(cw.job.list.len(), 1);
        assert_eq!(cw.job.list[0].entity, amb1);
        assert_eq!(cw.sweep.runs, 1);
        assert!(cw.sweep.start_said);
        assert_eq!(
            host.logs_with(
                "world sweep: the first: 1 to delete within 300 m (people and cars); skipped 2 ours, 0 remote copies, 1 mission entities, 0 players"
            ),
            1
        );
        assert_eq!(host.logs_contain("clearworld: start"), 0);
        assert!(!cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert_eq!(cw.sweep.runs, 1);

        cw.config.players_only = false;
        cw.step(&mut host, ME, 1000);
        assert!(!cw.job.on);
        assert_eq!(cw.job.deleted, 1);
        assert_eq!(cw.sweep.peds, 1);
        assert_eq!(cw.sweep.cars, 0);
        assert_eq!(host.logs_contain("clearworld: deleted"), 0);
        assert!(host.notes.is_empty());
        assert_eq!(cw.job.list.len(), 1);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        with_pos(&mut host, &mut cw);
        host.ped(0x8700, [9.0, 0.0, 0.0]);
        host.car(0x8800, [20.0, 0.0, 0.0]);
        host.car(0x8900, [10.0, 0.0, 0.0]);
        host.npc_active = true;
        host.npc_radius = 8.0;
        host.npc_full = true;
        host.npc_yields = true;
        host.traffic_active = true;
        host.traffic_radius = 15.0;
        host.traffic_full = true;
        host.traffic_yields = true;
        assert!(cw.start(&mut host, ME, true, true, "world_sweep", 300.0, true));
        assert_eq!(cw.job.list.len(), 3);
        assert_eq!(cw.job.skip_shared, 0);
    }

    #[test]
    fn new_peds_batches_keeps_and_failures() {
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        for i in 0..20u64 {
            host.raw_ped(0x7000 + i * 0x10, [i as f32, 0.0, 0.0]);
        }
        cw.new_peds_step(&mut host, ME, 1000);
        assert!(cw.new_peds.start_said);
        assert_eq!(cw.new_peds.deleted, 16);
        assert_eq!(cw.new_peds.seen.len(), 20);
        assert_eq!(cw.new_peds.waiting.len(), 4);
        assert_eq!(
            host.logs_with(
                "world sweep new: on (a new person of the game's own is deleted the frame it appears, 16 a frame at most)"
            ),
            1
        );
        cw.new_peds_step(&mut host, ME, 1100);
        assert_eq!(cw.new_peds.deleted, 20);
        assert!(cw.new_peds.waiting.is_empty());
        assert_eq!(host.delete_calls.len(), 20);
        cw.new_peds_step(&mut host, ME, 61000);
        assert_eq!(
            host.logs_with(
                "world sweep new: 20 new people deleted as they appeared in the last 60 s (0 kept: ours, players' or shared; 0 failed; 0 waiting)"
            ),
            1
        );
        assert_eq!(cw.new_peds.deleted, 0);
        assert_eq!(cw.new_peds.kept, 0);
        assert_eq!(cw.new_peds.failed, 0);
        assert_eq!(cw.new_peds.said_at, 61000);

        host.freeroam_on = true;
        host.freeroam_peds = 0;
        host.raw_ped(0x7200, [1.0, 0.0, 0.0]);
        cw.new_peds_step(&mut host, ME, 62000);
        assert_eq!(host.delete_calls.len(), 20);
        assert_eq!(cw.new_peds.seen.len(), 0);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.version = 1;
        cw.new_peds_step(&mut host, ME, 1000);
        assert!(cw.new_peds.start_said);
        assert_eq!(
            host.logs_with("world sweep new: only build 1.0.2.1 is known (0x2A6520); off"),
            1
        );
        cw.new_peds_step(&mut host, ME, 1100);
        assert_eq!(
            host.logs_with("world sweep new: only build 1.0.2.1 is known (0x2A6520); off"),
            1
        );
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.refs.remove(&ME);
        cw.new_peds_step(&mut host, ME, 1000);
        assert!(cw.ref_broken);
        assert_eq!(
            host.logs_with("world sweep new: our ped's reference did not come back as PLAYER_PED_ID(): off"),
            1
        );
        cw.new_peds_step(&mut host, ME, 1100);
        assert_eq!(host.logs_contain("did not come back"), 1);
        host.refs.remove(&ME);
        cw.ref_broken = false;
        cw.new_peds_step(&mut host, ME, 1200);
        assert!(cw.ref_broken);
        assert_eq!(host.logs_contain("did not come back"), 2);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        cw.config.players_only = false;
        cw.new_peds_step(&mut host, ME, 1000);
        assert!(!cw.new_peds.start_said);
        let mut cw = ClearWorld::new();
        cw.config.empty_world = false;
        cw.new_peds_step(&mut host, ME, 1000);
        assert!(!cw.new_peds.start_said);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.peds.push(ME_PTR);
        host.ped(0x6200, [0.0; 3]);
        host.npc_active = true;
        host.npc_shares.insert(0x6200);
        host.ped(0x6300, [0.0; 3]);
        host.npc_keeps_new.insert(0x6300);
        let player = host.ped(0x6400, [0.0; 3]);
        host.players.insert(player);
        let mission = host.ped(0x6500, [0.0; 3]);
        host.mission.insert(mission);
        let bad = host.ped(0x6600, [0.0; 3]);
        host.bad_bool.insert(bad);
        let in_my = host.ped(0x6700, [0.0; 3]);
        let my_veh = host.entity_for(0x6800);
        host.my_vehicles.push(my_veh);
        host.in_vehicle.insert(in_my, my_veh);
        let in_traffic = host.ped(0x6900, [0.0; 3]);
        let traffic_veh = host.entity_for(0x6A00);
        host.traffic_shares.insert(0x6A00);
        host.in_vehicle.insert(in_traffic, traffic_veh);
        let badref = host.ped(0x6B00, [0.0; 3]);
        host.exists.remove(&badref);
        let fail = host.ped(0x6C00, [0.0; 3]);
        host.models.insert(fail, 0x777);
        host.fail_delete.insert(fail);
        let amb = host.ped(0x6D00, [0.0; 3]);
        host.models.insert(amb, 0x888);
        cw.new_peds_step(&mut host, ME, 1000);
        assert_eq!(cw.new_peds.deleted, 1);
        assert_eq!(cw.new_peds.kept, 9);
        assert_eq!(cw.new_peds.failed, 1);
        assert_eq!(cw.new_peds.fail_said, 1);
        assert!(cw.new_peds.waiting.is_empty());
        assert_eq!(host.delete_calls, vec![(fail, false), (amb, false)]);
        assert_eq!(
            host.logs_with(
                "world sweep new: a new person (model 0x0000000000000777) could not be deleted"
            ),
            1
        );

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        for i in 0..7u64 {
            let e = host.ped(0x6E00 + i * 0x10, [0.0; 3]);
            host.fail_delete.insert(e);
        }
        cw.new_peds_step(&mut host, ME, 1000);
        assert_eq!(cw.new_peds.failed, 7);
        assert_eq!(cw.new_peds.fail_said, 7);
        assert_eq!(host.logs_contain("could not be deleted"), 5);
    }

    #[test]
    fn new_cars_wait_riders_keeps_and_limits() {
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        let t = host.car(0x9000, [10.0, 0.0, 0.0]);
        host.models.insert(t, 0x111);
        cw.new_cars_step(&mut host, ME, 1000);
        assert!(cw.new_cars.start_said);
        assert_eq!(
            host.logs_with(
                "world sweep cars: on (a car of the game's own is deleted 1500 ms after it appears, anywhere, 16 a frame at most)"
            ),
            1
        );
        assert_eq!(cw.new_cars.waiting, vec![(0x9000, 1000)]);
        assert_eq!(cw.new_cars.deleted, 0);
        assert!(host.delete_calls.is_empty());
        cw.new_cars_step(&mut host, ME, 2499);
        assert_eq!(cw.new_cars.waiting, vec![(0x9000, 1000)]);
        assert_eq!(cw.new_cars.deleted, 0);
        cw.new_cars_step(&mut host, ME, 2500);
        assert!(cw.new_cars.waiting.is_empty());
        assert_eq!(cw.new_cars.deleted, 1);
        assert_eq!(host.delete_calls, vec![(t, true)]);
        let second = host.car(0x9100, [11.0, 0.0, 0.0]);
        assert_eq!(second, host.by_ptr[&0x9100]);
        cw.new_cars_step(&mut host, ME, 61000);
        assert_eq!(cw.new_cars.waiting, vec![(0x9100, 61000)]);
        assert_eq!(
            host.logs_with(
                "world sweep cars: 1 cars of the game's own deleted in the last 60 s (with 0 people in them; 0 kept: ours, players' or with a player in them; 0 kept as mission entities; 0 failed; 1 waiting)"
            ),
            1
        );
        assert_eq!(cw.new_cars.said_at, 61000);
        assert_eq!(cw.new_cars.deleted, 0);
        cw.new_cars_step(&mut host, ME, 62500);
        assert_eq!(cw.new_cars.deleted, 1);
        assert!(cw.new_cars.waiting.is_empty());

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        let rcar = host.car(0xA100, [10.0, 0.0, 0.0]);
        host.models.insert(rcar, 0x201);
        let r1 = host.entity_for(0x9100);
        let r2 = host.entity_for(0x9200);
        host.seats.insert((rcar, -1), r1);
        host.seats.insert((rcar, 0), r2);
        let fail_rcar = host.car(0xA200, [11.0, 0.0, 0.0]);
        host.models.insert(fail_rcar, 0x202);
        let r3 = host.entity_for(0x9300);
        host.seats.insert((fail_rcar, -1), r3);
        host.fail_delete.insert(fail_rcar);
        let mcar1 = host.car(0xA300, [12.0, 0.0, 0.0]);
        host.models.insert(mcar1, 0x203);
        host.mission.insert(mcar1);
        let mcar2 = host.car(0xA400, [13.0, 0.0, 0.0]);
        host.models.insert(mcar2, 0x203);
        host.mission.insert(mcar2);
        let mcar3 = host.car(0xA500, [14.0, 0.0, 0.0]);
        host.models.insert(mcar3, 0x204);
        host.mission.insert(mcar3);
        let pcar = host.car(0xA600, [15.0, 0.0, 0.0]);
        let pplayer = host.entity_for(0x9400);
        host.players.insert(pplayer);
        host.seats.insert((pcar, 1), pplayer);
        let ocar = host.car(0xA700, [16.0, 0.0, 0.0]);
        host.seats.insert((ocar, 0), ME);
        let mrcar = host.car(0xA800, [17.0, 0.0, 0.0]);
        let rmission = host.entity_for(0x9500);
        host.mission.insert(rmission);
        host.seats.insert((mrcar, -1), rmission);
        let brcar = host.car(0xA900, [18.0, 0.0, 0.0]);
        let rbad = host.entity_for(0x9600);
        host.bad_bool.insert(rbad);
        host.seats.insert((brcar, 0), rbad);
        let norefcar = host.car(0xAA00, [19.0, 0.0, 0.0]);
        host.exists.insert(0xDEAD);
        host.seats.insert((norefcar, -1), 0xDEAD);
        let plain = host.car(0xB000, [20.0, 0.0, 0.0]);
        host.models.insert(plain, 0x206);

        cw.new_cars_step(&mut host, ME, 1000);
        cw.new_cars_step(&mut host, ME, 2500);
        assert_eq!(cw.new_cars.deleted, 2);
        assert_eq!(cw.new_cars.people, 3);
        assert_eq!(cw.new_cars.failed, 1);
        assert_eq!(cw.new_cars.mission, 3);
        assert_eq!(cw.new_cars.kept, 5);
        assert!(cw.new_cars.waiting.is_empty());
        assert_eq!(
            host.delete_calls,
            vec![
                (r1, false),
                (r2, false),
                (rcar, true),
                (r3, false),
                (fail_rcar, true),
                (plain, true)
            ]
        );
        assert_eq!(
            host.logs_with(
                "world sweep cars: a car of model 0x0000000000000203 kept: a mission entity (a script's)"
            ),
            1
        );
        assert_eq!(
            host.logs_with(
                "world sweep cars: a car of model 0x0000000000000204 kept: a mission entity (a script's)"
            ),
            1
        );
        assert_eq!(host.logs_contain("kept: a mission entity"), 2);
        assert_eq!(
            host.logs_with("world sweep cars: a car (model 0x0000000000000202) could not be deleted"),
            1
        );
        assert_eq!(cw.new_cars.mission_said.len(), 2);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.traffic_active = true;
        host.car(0xB100, [0.0; 3]);
        cw.new_cars_step(&mut host, ME, 1000);
        assert!(!cw.new_cars.start_said);
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.freeroam_on = true;
        host.freeroam_cars = 0;
        host.car(0xB200, [0.0; 3]);
        cw.new_cars_step(&mut host, ME, 1000);
        assert!(!cw.new_cars.start_said);
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.version = 1;
        cw.new_cars_step(&mut host, ME, 1000);
        assert_eq!(
            host.logs_with("world sweep cars: only build 1.0.2.1 is known (0x2A6520); off"),
            1
        );
        cw.new_cars_step(&mut host, ME, 1100);
        assert_eq!(
            host.logs_with("world sweep cars: only build 1.0.2.1 is known (0x2A6520); off"),
            1
        );
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.refs.remove(&ME);
        cw.new_cars_step(&mut host, ME, 1000);
        assert!(cw.ref_broken);
        assert_eq!(
            host.logs_with("world sweep cars: our ped's reference did not come back as PLAYER_PED_ID(): off"),
            1
        );
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        cw.config.empty_world = false;
        host.car(0xB300, [0.0; 3]);
        cw.new_cars_step(&mut host, ME, 1000);
        assert!(!cw.new_cars.start_said);

        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        for i in 0..20u64 {
            host.vehicles.push(0xC000 + i * 0x10);
        }
        cw.new_cars_step(&mut host, ME, 1000);
        assert_eq!(cw.new_cars.waiting.len(), 20);
        cw.new_cars_step(&mut host, ME, 2500);
        assert_eq!(cw.new_cars.deleted, 16);
        assert_eq!(cw.new_cars.waiting.len(), 4);
        cw.new_cars_step(&mut host, ME, 2600);
        assert_eq!(cw.new_cars.deleted, 20);
        assert!(cw.new_cars.waiting.is_empty());
    }

    #[test]
    fn step_schedules_sweeps_and_auto_clear() {
        let mut host = Mock::new();
        let mut cw = ClearWorld::new();
        host.ped(0x7200, [5.0, 0.0, 0.0]);
        cw.new_peds.seen.insert(0x7200);
        host.loading = true;
        cw.step(&mut host, ME, 500);
        assert!(host.logs.is_empty());
        assert!(!cw.new_peds.start_said);
        assert_eq!(cw.sweep.last, 0);
        host.loading = false;
        host.faded_in = false;
        cw.step(&mut host, ME, 600);
        assert!(host.logs.is_empty());
        host.faded_in = true;
        cw.step(&mut host, 0, 700);
        assert!(host.logs.is_empty());
        assert!(!cw.new_peds.start_said);

        host.now = 1000;
        cw.step(&mut host, ME, 1000);
        assert!(cw.new_peds.start_said);
        assert!(cw.new_cars.start_said);
        assert_eq!(cw.sweep.last, 1000);
        assert_eq!(cw.sweep.said_at, 1000);
        assert!(!cw.job.on);
        assert_eq!(host.delete_calls.len(), 0);

        cw.step(&mut host, ME, 3000);
        assert_eq!(cw.population.state.pos_at, POS_AT);
        assert!(cw.job.on && cw.job.quiet);
        assert_eq!(cw.job.list.len(), 1);
        assert_eq!(cw.job.radius, 300.0);
        assert_eq!(cw.sweep.last, 3000);
        assert_eq!(cw.sweep.runs, 1);
        assert_eq!(
            host.logs_with(
                "world sweep: the first: 1 to delete within 300 m (people and cars); skipped 0 ours, 0 remote copies, 0 mission entities, 0 players"
            ),
            1
        );

        cw.step(&mut host, ME, 3100);
        assert!(!cw.job.on);
        assert_eq!(cw.job.deleted, 1);
        assert_eq!(cw.sweep.peds, 1);
        assert_eq!(host.logs_contain("clearworld: deleted"), 0);

        cw.sweep.last = 60000;
        cw.sweep.said_at = 1000;
        cw.sweep.peds = 2;
        cw.sweep.cars = 3;
        cw.sweep.failed = 1;
        cw.sweep.runs = 4;
        cw.step(&mut host, ME, 61000);
        assert_eq!(
            host.logs_with(
                "world sweep: deleted 2 people and 3 cars within 300 m in the last 60 s (4 sweeps, 1 failed)"
            ),
            1
        );
        assert_eq!(cw.sweep.said_at, 61000);
        assert_eq!(cw.sweep.peds, 0);
        assert_eq!(cw.sweep.cars, 0);
        assert_eq!(cw.sweep.failed, 0);
        assert_eq!(cw.sweep.runs, 0);

        cw.config.world_sweep = 0;
        cw.config.clear_world_every = 5;
        cw.last_auto = 0;
        host.now = 70000;
        cw.step(&mut host, ME, 70000);
        assert_eq!(cw.last_auto, 70000);
        cw.step(&mut host, ME, 74999);
        assert_eq!(cw.last_auto, 70000);
        host.now = 75000;
        cw.step(&mut host, ME, 75000);
        assert_eq!(cw.last_auto, 75000);
        assert_eq!(
            host.logs_with("clearworld: start (clear_world_every, people and cars): 0 people, 0 vehicles within 150 m"),
            1
        );
        assert_eq!(host.logs_with("clearworld: done: nothing to delete"), 1);
        assert!(!cw.job.on);
        assert_eq!(cw.job.done_at, 75000);
        assert!(!cw.job.after_said);
    }
}

