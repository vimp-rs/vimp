pub const K_POOL_VEHICLES: i32 = 2;
pub const K_POOL_PEDS: i32 = 3;

pub const K_DISABLE_ROAD_POPULATION: u64 = 0x577DA37A39233D5C;
pub const K_INSERT_POP_SPHERE: u64 = 0x2E89A454BD6A8373;
pub const K_REMOVE_POP_SPHERE: u64 = 0xE6869BECDD8F2403;
pub const K_GENERATORS_IN_AREA: u64 = 0x62AF3F33444ECB04;
pub const K_AMBIENT_VEHICLE_RANGE: u64 = 0xFA3FF61B2CBDA50C;

pub const K_RANDOM_TRAINS: u64 = 0x817D5675EEA93911;
pub const K_RANDOM_BOATS: u64 = 0xB1C924780BB2BB92;
pub const K_RANDOM_COPS: u64 = 0xFDB2AC92EFD1974D;

pub const K_CLEAR_RADIUS: f32 = 400.0;
pub const K_COUNT_RADIUS: f32 = 150.0;
pub const K_POOL_LIMIT: usize = 8192;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub players_only: bool,
    pub empty_world: bool,
    pub npc_density: f32,
    pub freeroam_on: bool,
    pub freeroam_peds: i32,
    pub freeroam_cars: i32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            players_only: true,
            empty_world: true,
            npc_density: 1.0,
            freeroam_on: false,
            freeroam_peds: 0,
            freeroam_cars: 0,
        }
    }
}

pub trait Host {
    fn npcs_active(&mut self) -> bool;
    fn traffics_active(&mut self) -> bool;
    fn driven_active(&mut self) -> bool;
    fn parked_active(&mut self) -> bool;
    fn set_ped_density(&mut self, value: f32);
    fn set_scenario_ped_density(&mut self, value: f32);
    fn set_wandering_ped_density(&mut self, value: f32);
    fn set_vehicle_density(&mut self, value: f32);
    fn set_random_vehicle_density(&mut self, value: f32);
    fn set_parked_vehicle_density(&mut self, value: f32);
    fn set_ambient_vehicle_range(&mut self, value: f32) -> bool;
    fn disable_ambient_road_population(&mut self, disable: bool) -> bool;
    fn set_random_trains(&mut self, on: bool);
    fn set_random_boats(&mut self, on: bool);
    fn set_create_random_cops(&mut self, on: bool);
    fn ped_valid(&mut self, me: u64) -> bool;
    fn loading_screen(&mut self) -> bool;
    fn screen_faded_in(&mut self) -> bool;
    fn ped_in_any_vehicle(&mut self, me: u64) -> bool;
    fn vehicle_ped_is_using(&mut self, me: u64) -> Option<u64>;
    fn set_entity_as_mission_entity(&mut self, vehicle: u64);
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn clear_area(&mut self, at: [f32; 3], radius: f32) -> bool;
    fn resolve_entity(&mut self, me: u64) -> Option<u64>;
    fn read_f32(&mut self, addr: u64) -> Option<f32>;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn pool_entries(&mut self, kind: i32, limit: usize) -> Vec<u64>;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn insert_pop_sphere(&mut self) -> Option<i32>;
    fn remove_pop_sphere(&mut self, id: i32) -> bool;
    fn generators(&mut self, on: bool) -> bool;
    fn log(&mut self, line: &str);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub started: bool,
    pub up_since: u64,
    pub last_clear: u64,
    pub last_count: u64,
    pub clears: i32,
    pub after_logged: bool,
    pub pos_at: i32,
    pub pos_ptr: i32,
    pub before_peds: i32,
    pub before_vehs: i32,
    pub one_sec_logged: bool,
    pub roads_off: bool,
    pub range_ok: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            started: false,
            up_since: 0,
            last_clear: 0,
            last_count: 0,
            clears: 0,
            after_logged: false,
            pos_at: -1,
            pos_ptr: -1,
            before_peds: 0,
            before_vehs: 0,
            one_sec_logged: true,
            roads_off: false,
            range_ok: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Empty {
    pub sphere: i32,
    pub sphere_broken: bool,
    pub generators_broken: bool,
    pub said: bool,
}

impl Default for Empty {
    fn default() -> Self {
        Empty {
            sphere: -1,
            sphere_broken: false,
            generators_broken: false,
            said: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Population {
    pub state: State,
    pub empty: Empty,
}

fn plausible_ptr(ptr: u64) -> bool {
    ptr > 0x10000 && ptr < 0x7FFF_FFFF_FFFF && (ptr & 7) == 0
}

impl Population {
    pub fn new() -> Self {
        Population::default()
    }

    fn pos_near<H: Host>(host: &mut H, addr: u64, at: [f32; 3]) -> bool {
        let Some(x) = host.read_f32(addr) else {
            return false;
        };
        let Some(y) = host.read_f32(addr + 4) else {
            return false;
        };
        let Some(z) = host.read_f32(addr + 8) else {
            return false;
        };
        (x - at[0]).abs() < 0.5 && (y - at[1]).abs() < 0.5 && (z - at[2]).abs() < 0.5
    }

    pub fn find_pos<H: Host>(&mut self, host: &mut H, me: u64) {
        let entity = host.resolve_entity(me);
        let at = host.entity_coords(me);
        self.state.pos_at = -2;
        let Some(e) = entity else {
            host.log("population: our ped did not resolve to an entity; counting whole pools");
            return;
        };
        let mut o = 0i64;
        while o < 0x1000 && self.state.pos_at < 0 {
            if Self::pos_near(host, e.wrapping_add(o as u64), at) {
                self.state.pos_at = o as i32;
                self.state.pos_ptr = -1;
            }
            o += 4;
        }
        let mut a = 0i64;
        while a < 0x200 && self.state.pos_at < 0 {
            if let Some(q) = host.read_u64(e.wrapping_add(a as u64)) {
                if plausible_ptr(q) {
                    let mut o = 0i64;
                    while o < 0x200 {
                        if Self::pos_near(host, q.wrapping_add(o as u64), at) {
                            self.state.pos_at = o as i32;
                            self.state.pos_ptr = a as i32;
                            break;
                        }
                        o += 4;
                    }
                }
            }
            a += 8;
        }
        if self.state.pos_at >= 0 && self.state.pos_ptr < 0 {
            host.log(&format!(
                "population: an entity's position is at +0x{:X} (from our ped)",
                self.state.pos_at
            ));
        } else if self.state.pos_at >= 0 {
            host.log(&format!(
                "population: an entity's position is at [+0x{:X}]+0x{:X} (from our ped)",
                self.state.pos_ptr, self.state.pos_at
            ));
        } else {
            host.log(&format!(
                "population: our position ({:.1} {:.1} {:.1}) not found in our entity at 0x{:016X}; counting whole pools",
                at[0], at[1], at[2], e
            ));
        }
    }

    pub fn entity_pos<H: Host>(&self, host: &mut H, e: u64) -> Option<[f32; 3]> {
        if self.state.pos_at < 0 {
            return None;
        }
        let mut base = e;
        if self.state.pos_ptr >= 0 {
            let q = host.read_u64(e.wrapping_add(self.state.pos_ptr as u64))?;
            if !plausible_ptr(q) {
                return None;
            }
            base = q;
        }
        let offset = self.state.pos_at as u64;
        let x = host.read_f32(base.wrapping_add(offset))?;
        let y = host.read_f32(base.wrapping_add(offset + 4))?;
        let z = host.read_f32(base.wrapping_add(offset + 8))?;
        Some([x, y, z])
    }

    pub fn near_count<H: Host>(
        &self,
        host: &mut H,
        kind: i32,
        at: [f32; 3],
        radius: f32,
        total: &mut i32,
    ) -> i32 {
        let all = host.pool_entries(kind, K_POOL_LIMIT);
        *total = all.len() as i32;
        if self.state.pos_at < 0 {
            return *total;
        }
        let mut n = 0;
        for e in all {
            let Some(p) = self.entity_pos(host, e) else {
                continue;
            };
            let dx = p[0] - at[0];
            let dy = p[1] - at[1];
            let dz = p[2] - at[2];
            if dx * dx + dy * dy + dz * dz <= radius * radius {
                n += 1;
            }
        }
        n
    }

    pub fn count<H: Host>(&mut self, host: &mut H, me: u64, when: &str) {
        if self.state.pos_at == -1 {
            self.find_pos(host, me);
        }
        let at = host.entity_coords(me);
        let mut peds_all = 0;
        let mut vehs_all = 0;
        let peds = self.near_count(host, K_POOL_PEDS, at, K_COUNT_RADIUS, &mut peds_all);
        let vehs = self.near_count(host, K_POOL_VEHICLES, at, K_COUNT_RADIUS, &mut vehs_all);
        if when == "1 s after clearing" {
            host.log(&format!(
                "population: the clear took away {} people and {} vehicles within 150 m ({} and {} left)",
                self.state.before_peds - peds,
                self.state.before_vehs - vehs,
                peds,
                vehs
            ));
            return;
        }
        if when.contains("before clearing") {
            self.state.before_peds = peds;
            self.state.before_vehs = vehs;
        }
        host.log(&format!(
            "population: {} people, {} vehicles within 150 m (pools {}, {}) ({})",
            peds, vehs, peds_all, vehs_all, when
        ));
    }

    pub fn empty_world<H: Host>(&mut self, host: &mut H, cfg: &Config) {
        if !cfg.empty_world {
            if self.empty.sphere >= 0 {
                let ok = host.native_exists(K_REMOVE_POP_SPHERE)
                    && host.remove_pop_sphere(self.empty.sphere);
                host.log(&format!(
                    "population: empty_world off: the population sphere {} {}",
                    self.empty.sphere,
                    if ok { "removed" } else { "could not be removed" }
                ));
                self.empty.sphere = -1;
            }
            return;
        }
        if self.empty.sphere < 0
            && !self.empty.sphere_broken
            && !host.npcs_active()
            && !host.traffics_active()
        {
            if !host.native_exists(K_INSERT_POP_SPHERE) {
                self.empty.sphere_broken = true;
                host.log("population: _INSERT_POP_MULTIPLIER_SPHERE is not in this game: no population sphere");
            } else {
                match host.insert_pop_sphere() {
                    None => {
                        self.empty.sphere_broken = true;
                        host.log("population: _INSERT_POP_MULTIPLIER_SPHERE faulted (guarded): not called again");
                    }
                    Some(id) if id < 0 => {
                        self.empty.sphere_broken = true;
                        host.log(&format!(
                            "population: the game made no population sphere (id {}): people are not stopped from spawning; world_sweep and world_sweep_new remove them",
                            id
                        ));
                    }
                    Some(id) => {
                        self.empty.sphere = id;
                        host.log(&format!(
                            "population: a population sphere over the whole map, no people and no traffic (id {})",
                            id
                        ));
                    }
                }
            }
        }
        if !self.empty.generators_broken {
            if host.parked_active() {
                if self.empty.said
                    && host.native_exists(K_GENERATORS_IN_AREA)
                    && host.generators(true)
                {
                    self.empty.said = false;
                    host.log("population: parked cars are shared: vehicle generators re-enabled");
                }
            } else if !host.native_exists(K_GENERATORS_IN_AREA) {
                self.empty.generators_broken = true;
                host.log("population: SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA is not in this game: parked cars stay");
            } else if !host.generators(false) {
                self.empty.generators_broken = true;
                host.log("population: SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA faulted (guarded): not called again");
            } else if !self.empty.said {
                self.empty.said = true;
                host.log("population: the vehicle generators (parked cars) are off over the whole map (again with every clear)");
            }
        }
    }

    pub fn clear_around<H: Host>(&mut self, host: &mut H, me: u64, cfg: &Config) {
        if host.ped_in_any_vehicle(me) {
            if let Some(v) = host.vehicle_ped_is_using(me) {
                host.set_entity_as_mission_entity(v);
            }
        }
        let at = host.entity_coords(me);
        let ok = host.clear_area(at, K_CLEAR_RADIUS);
        if !(cfg.freeroam_on && cfg.freeroam_cars >= 0) {
            let _ = host.disable_ambient_road_population(true);
        }
        self.state.clears += 1;
        if !ok || self.state.clears <= 2 {
            host.log(&format!(
                "population: cleared 400 m around us{}",
                if ok {
                    ""
                } else {
                    " (CLEAR_AREA failed, guarded)"
                }
            ));
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: u64, now: u64, cfg: &Config) {
        if !cfg.players_only {
            if self.empty.sphere >= 0 {
                let mut temp = cfg.clone();
                temp.empty_world = false;
                self.empty_world(host, &temp);
            }
            return;
        }
        let our_peds = !(cfg.freeroam_on && cfg.freeroam_peds >= 0);
        let our_cars = !(cfg.freeroam_on && cfg.freeroam_cars >= 0);
        if our_peds {
            let d = if host.npcs_active() {
                cfg.npc_density
            } else {
                0.0
            };
            host.set_ped_density(d);
            host.set_scenario_ped_density(d);
            host.set_wandering_ped_density(d);
        }
        if (host.npcs_active() || host.traffics_active()) && self.empty.sphere >= 0 {
            let ok = host.native_exists(K_REMOVE_POP_SPHERE)
                && host.remove_pop_sphere(self.empty.sphere);
            host.log(&format!(
                "population: shared world active: the population sphere {} {}",
                self.empty.sphere,
                if ok { "removed" } else { "could not be removed" }
            ));
            self.empty.sphere = -1;
        }
        if our_cars {
            let vd = if host.driven_active() { 0.5 } else { 0.0 };
            let pd = if host.parked_active() { 0.5 } else { 0.0 };
            host.set_vehicle_density(vd);
            host.set_random_vehicle_density(vd);
            host.set_parked_vehicle_density(pd);
            if host.parked_active()
                && self.empty.said
                && !self.empty.generators_broken
                && host.native_exists(K_GENERATORS_IN_AREA)
                && host.generators(true)
            {
                self.empty.said = false;
                host.log("population: parked cars are shared: vehicle generators re-enabled");
            }
            if host.driven_active() && self.state.roads_off {
                self.state.roads_off = false;
                let ok = host.disable_ambient_road_population(false);
                host.log(&format!(
                    "population: driven traffic is shared: DISABLE_AMBIENT_ROAD_POPULATION(FALSE) {}",
                    if ok { "called" } else { "failed (guarded)" }
                ));
            }
            if !host.driven_active() && !host.parked_active() {
                if self.state.range_ok && !host.set_ambient_vehicle_range(0.0) {
                    self.state.range_ok = false;
                    host.log("population: SET_AMBIENT_VEHICLE_RANGE_MULTIPLIER_THIS_FRAME failed (guarded); not called again");
                }
                if !self.state.roads_off {
                    self.state.roads_off = true;
                    let ok = host.disable_ambient_road_population(true);
                    host.log(&format!(
                        "population: DISABLE_AMBIENT_ROAD_POPULATION {}",
                        if ok { "called" } else { "failed (guarded)" }
                    ));
                }
            }
        }
        if !self.state.started {
            self.state.started = true;
            host.set_random_trains(false);
            host.set_random_boats(false);
            host.set_create_random_cops(false);
            host.log(&format!(
                "population: players only (people {}, cars {}; players_only=0 for the game's own)",
                if our_peds {
                    "off"
                } else {
                    "as freeroam_peds says"
                },
                if our_cars {
                    "off"
                } else {
                    "as freeroam_cars says"
                }
            ));
        }
        let up = host.ped_valid(me) && !host.loading_screen() && host.screen_faded_in();
        if !up {
            self.state.up_since = 0;
            return;
        }
        if self.state.up_since == 0 {
            self.state.up_since = now;
        }
        if now.wrapping_sub(self.state.up_since) < 3000 {
            return;
        }
        if self.state.last_clear == 0
            || now.wrapping_sub(self.state.last_clear) >= 60000
        {
            let when = if self.state.last_clear != 0 {
                "before clearing again"
            } else {
                "world up, before clearing"
            };
            self.count(host, me, when);
            self.empty_world(host, cfg);
            if !host.npcs_active() && !host.traffics_active() {
                self.clear_around(host, me, cfg);
            }
            self.state.last_clear = now;
            self.state.last_count = now;
            self.state.after_logged = false;
            self.state.one_sec_logged = false;
        }
        if !self.state.one_sec_logged && now.wrapping_sub(self.state.last_clear) >= 1000 {
            self.state.one_sec_logged = true;
            self.count(host, me, "1 s after clearing");
        }
        if !self.state.after_logged && now.wrapping_sub(self.state.last_clear) >= 10000 {
            self.state.after_logged = true;
            self.count(host, me, "10 s after clearing");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet, VecDeque};

    const ME: u64 = 99;
    const E: u64 = 0x5000_0000;
    const DIRECT_OFFSET: u64 = 0x120;
    const PTR_OFFSET: u64 = 0x40;
    const PTR_POS: u64 = 0x30;

    struct Mock {
        mem: BTreeMap<u64, u8>,
        npcs: bool,
        traffics: bool,
        driven: bool,
        parked: bool,
        ped_density: Vec<f32>,
        scenario_density: Vec<f32>,
        wandering_density: Vec<f32>,
        vehicle_density: Vec<f32>,
        random_vehicle_density: Vec<f32>,
        parked_vehicle_density: Vec<f32>,
        ambient_range_calls: Vec<f32>,
        ambient_range_ok: bool,
        roads_calls: Vec<bool>,
        roads_ok: bool,
        trains: Vec<bool>,
        boats: Vec<bool>,
        cops: Vec<bool>,
        ped_valid: bool,
        loading: bool,
        faded: bool,
        in_vehicle: bool,
        ped_vehicle: Option<u64>,
        mission: Vec<u64>,
        coords: [f32; 3],
        clear_calls: Vec<([f32; 3], f32)>,
        clear_ok: bool,
        entity: Option<u64>,
        pools: BTreeMap<i32, Vec<u64>>,
        natives: HashSet<u64>,
        insert_results: VecDeque<Option<i32>>,
        insert_calls: usize,
        remove_ok: bool,
        remove_calls: Vec<i32>,
        generators_ok: bool,
        generators_calls: Vec<bool>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            let mut natives = HashSet::new();
            for hash in [
                K_DISABLE_ROAD_POPULATION,
                K_INSERT_POP_SPHERE,
                K_REMOVE_POP_SPHERE,
                K_GENERATORS_IN_AREA,
                K_AMBIENT_VEHICLE_RANGE,
            ] {
                natives.insert(hash);
            }
            Mock {
                mem: BTreeMap::new(),
                npcs: false,
                traffics: false,
                driven: false,
                parked: false,
                ped_density: Vec::new(),
                scenario_density: Vec::new(),
                wandering_density: Vec::new(),
                vehicle_density: Vec::new(),
                random_vehicle_density: Vec::new(),
                parked_vehicle_density: Vec::new(),
                ambient_range_calls: Vec::new(),
                ambient_range_ok: true,
                roads_calls: Vec::new(),
                roads_ok: true,
                trains: Vec::new(),
                boats: Vec::new(),
                cops: Vec::new(),
                ped_valid: true,
                loading: false,
                faded: true,
                in_vehicle: false,
                ped_vehicle: None,
                mission: Vec::new(),
                coords: [0.0, 0.0, 0.0],
                clear_calls: Vec::new(),
                clear_ok: true,
                entity: Some(E),
                pools: BTreeMap::new(),
                natives,
                insert_results: VecDeque::new(),
                insert_calls: 0,
                remove_ok: true,
                remove_calls: Vec::new(),
                generators_ok: true,
                generators_calls: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn write_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, &b) in bytes.iter().enumerate() {
                self.mem.insert(addr + i as u64, b);
            }
        }

        fn write_f32(&mut self, addr: u64, value: f32) {
            self.write_bytes(addr, &value.to_le_bytes());
        }

        fn write_u64(&mut self, addr: u64, value: u64) {
            self.write_bytes(addr, &value.to_le_bytes());
        }

        fn set_pos(&mut self, entity: u64, pos: [f32; 3]) {
            for i in 0..3 {
                self.write_f32(entity + DIRECT_OFFSET + i as u64 * 4, pos[i]);
            }
        }

        fn set_ptr_pos(&mut self, entity: u64, target: u64, pos: [f32; 3]) {
            self.write_u64(entity + PTR_OFFSET, target);
            for i in 0..3 {
                self.write_f32(target + PTR_POS + i as u64 * 4, pos[i]);
            }
        }

        fn read_f32_bytes(&self, addr: u64) -> Option<f32> {
            let mut b = [0u8; 4];
            for i in 0..4 {
                b[i] = *self.mem.get(&(addr + i as u64))?;
            }
            Some(f32::from_le_bytes(b))
        }

        fn read_u64_bytes(&self, addr: u64) -> Option<u64> {
            let mut b = [0u8; 8];
            for i in 0..8 {
                b[i] = *self.mem.get(&(addr + i as u64))?;
            }
            Some(u64::from_le_bytes(b))
        }

        fn logs_with(&self, needle: &str) -> usize {
            self.logs.iter().filter(|l| l.contains(needle)).count()
        }
    }

    impl Host for Mock {
        fn npcs_active(&mut self) -> bool {
            self.npcs
        }
        fn traffics_active(&mut self) -> bool {
            self.traffics
        }
        fn driven_active(&mut self) -> bool {
            self.driven
        }
        fn parked_active(&mut self) -> bool {
            self.parked
        }
        fn set_ped_density(&mut self, value: f32) {
            self.ped_density.push(value);
        }
        fn set_scenario_ped_density(&mut self, value: f32) {
            self.scenario_density.push(value);
        }
        fn set_wandering_ped_density(&mut self, value: f32) {
            self.wandering_density.push(value);
        }
        fn set_vehicle_density(&mut self, value: f32) {
            self.vehicle_density.push(value);
        }
        fn set_random_vehicle_density(&mut self, value: f32) {
            self.random_vehicle_density.push(value);
        }
        fn set_parked_vehicle_density(&mut self, value: f32) {
            self.parked_vehicle_density.push(value);
        }
        fn set_ambient_vehicle_range(&mut self, value: f32) -> bool {
            self.ambient_range_calls.push(value);
            self.ambient_range_ok
        }
        fn disable_ambient_road_population(&mut self, disable: bool) -> bool {
            self.roads_calls.push(disable);
            self.roads_ok
        }
        fn set_random_trains(&mut self, on: bool) {
            self.trains.push(on);
        }
        fn set_random_boats(&mut self, on: bool) {
            self.boats.push(on);
        }
        fn set_create_random_cops(&mut self, on: bool) {
            self.cops.push(on);
        }
        fn ped_valid(&mut self, me: u64) -> bool {
            me == ME && self.ped_valid
        }
        fn loading_screen(&mut self) -> bool {
            self.loading
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded
        }
        fn ped_in_any_vehicle(&mut self, me: u64) -> bool {
            me == ME && self.in_vehicle
        }
        fn vehicle_ped_is_using(&mut self, me: u64) -> Option<u64> {
            if me == ME {
                self.ped_vehicle
            } else {
                None
            }
        }
        fn set_entity_as_mission_entity(&mut self, vehicle: u64) {
            self.mission.push(vehicle);
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            if entity == ME {
                self.coords
            } else {
                [0.0; 3]
            }
        }
        fn clear_area(&mut self, at: [f32; 3], radius: f32) -> bool {
            self.clear_calls.push((at, radius));
            self.clear_ok
        }
        fn resolve_entity(&mut self, me: u64) -> Option<u64> {
            if me == ME {
                self.entity
            } else {
                None
            }
        }
        fn read_f32(&mut self, addr: u64) -> Option<f32> {
            self.read_f32_bytes(addr)
        }
        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.read_u64_bytes(addr)
        }
        fn pool_entries(&mut self, kind: i32, limit: usize) -> Vec<u64> {
            self.pools
                .get(&kind)
                .map(|v| v.iter().copied().take(limit).collect())
                .unwrap_or_default()
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }
        fn insert_pop_sphere(&mut self) -> Option<i32> {
            self.insert_calls += 1;
            self.insert_results.pop_front().unwrap_or(Some(5))
        }
        fn remove_pop_sphere(&mut self, id: i32) -> bool {
            self.remove_calls.push(id);
            self.remove_ok
        }
        fn generators(&mut self, on: bool) -> bool {
            self.generators_calls.push(on);
            self.generators_ok
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn find_pos_direct_counts_near_and_clear_delta() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        host.set_pos(E, [0.0, 0.0, 0.0]);
        let e2 = 0x5000_0100u64;
        let e3 = 0x5000_0200u64;
        let e4 = 0x5000_0300u64;
        host.set_pos(e2, [10.0, 0.0, 0.0]);
        host.set_pos(e3, [200.0, 0.0, 0.0]);
        let v1 = 0x5100_0000u64;
        let v2 = 0x5100_0100u64;
        host.set_pos(v1, [5.0, 0.0, 5.0]);
        host.set_pos(v2, [500.0, 0.0, 0.0]);
        host.pools.insert(K_POOL_PEDS, vec![E, e2, e3, e4]);
        host.pools.insert(K_POOL_VEHICLES, vec![v1, v2]);

        pop.count(&mut host, ME, "manual");
        assert_eq!(pop.state.pos_at, 0x120);
        assert_eq!(pop.state.pos_ptr, -1);
        assert_eq!(host.logs_with("population: an entity's position is at +0x120 (from our ped)"), 1);
        assert_eq!(
            host.logs_with("population: 2 people, 1 vehicles within 150 m (pools 4, 2) (manual)"),
            1
        );

        pop.count(&mut host, ME, "before clearing");
        assert_eq!(pop.state.before_peds, 2);
        assert_eq!(pop.state.before_vehs, 1);
        assert_eq!(
            host.logs_with("population: 2 people, 1 vehicles within 150 m (pools 4, 2) (before clearing)"),
            1
        );

        host.pools.insert(K_POOL_PEDS, vec![E, e3, e4]);
        pop.count(&mut host, ME, "1 s after clearing");
        assert_eq!(
            host.logs_with("population: the clear took away 1 people and 0 vehicles within 150 m (1 and 1 left)"),
            1
        );
        assert_eq!(pop.state.before_peds, 2);

        pop.count(&mut host, ME, "10 s after clearing");
        assert_eq!(
            host.logs_with("population: 1 people, 1 vehicles within 150 m (pools 3, 2) (10 s after clearing)"),
            1
        );
    }

    #[test]
    fn find_pos_indirect_and_fallback_counts() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        let q = 0x6000_0000u64;
        host.set_ptr_pos(E, q, [1.0, 2.0, 3.0]);
        host.coords = [1.0, 2.0, 3.0];
        let e2 = 0x5000_0100u64;
        let q2 = 0x6000_1000u64;
        host.set_ptr_pos(e2, q2, [11.0, 2.0, 3.0]);
        let e3 = 0x5000_0200u64;
        host.write_u64(e3 + PTR_OFFSET, 0x10);
        let e4 = 0x5000_0300u64;
        let v1 = 0x5100_0000u64;
        let q3 = 0x6000_2000u64;
        host.set_ptr_pos(v1, q3, [400.0, 2.0, 3.0]);
        host.pools.insert(K_POOL_PEDS, vec![E, e2, e3, e4]);
        host.pools.insert(K_POOL_VEHICLES, vec![v1]);

        pop.count(&mut host, ME, "manual");
        assert_eq!(pop.state.pos_ptr, 0x40);
        assert_eq!(pop.state.pos_at, 0x30);
        assert_eq!(
            host.logs_with("population: an entity's position is at [+0x40]+0x30 (from our ped)"),
            1
        );
        assert_eq!(
            host.logs_with("population: 2 people, 0 vehicles within 150 m (pools 4, 1) (manual)"),
            1
        );

        let mut host = Mock::new();
        let mut pop = Population::new();
        host.entity = None;
        host.pools.insert(K_POOL_PEDS, vec![E, 1, 2]);
        host.pools.insert(K_POOL_VEHICLES, vec![3, 4]);
        pop.count(&mut host, ME, "manual");
        assert_eq!(pop.state.pos_at, -2);
        assert_eq!(host.logs_with("population: our ped did not resolve to an entity; counting whole pools"), 1);
        assert_eq!(
            host.logs_with("population: 3 people, 2 vehicles within 150 m (pools 3, 2) (manual)"),
            1
        );

        let mut host = Mock::new();
        let mut pop = Population::new();
        host.coords = [7.0, 8.0, 9.0];
        host.pools.insert(K_POOL_PEDS, vec![E, E + 0x100]);
        host.pools.insert(K_POOL_VEHICLES, vec![E + 0x200]);
        pop.count(&mut host, ME, "manual");
        assert_eq!(pop.state.pos_at, -2);
        assert_eq!(
            host.logs_with("our position (7.0 8.0 9.0) not found in our entity at 0x0000000050000000; counting whole pools"),
            1
        );
        assert_eq!(
            host.logs_with("population: 2 people, 1 vehicles within 150 m (pools 2, 1) (manual)"),
            1
        );
    }

    #[test]
    fn empty_world_sphere_generators_and_fallbacks() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        let cfg = Config::default();
        pop.empty_world(&mut host, &cfg);
        assert_eq!(pop.empty.sphere, 5);
        assert!(pop.empty.said);
        assert_eq!(
            host.logs_with("population: a population sphere over the whole map, no people and no traffic (id 5)"),
            1
        );
        assert_eq!(
            host.logs_with("population: the vehicle generators (parked cars) are off over the whole map (again with every clear)"),
            1
        );
        assert_eq!(host.generators_calls, vec![false]);

        pop.empty_world(&mut host, &cfg);
        assert_eq!(host.generators_calls, vec![false, false]);
        assert_eq!(host.logs_with("vehicle generators (parked cars) are off"), 1);
        assert_eq!(host.insert_calls, 1);

        host.parked = true;
        pop.empty_world(&mut host, &cfg);
        assert!(!pop.empty.said);
        assert_eq!(host.generators_calls, vec![false, false, true]);
        assert_eq!(
            host.logs_with("population: parked cars are shared: vehicle generators re-enabled"),
            1
        );
        pop.empty_world(&mut host, &cfg);
        assert_eq!(host.generators_calls, vec![false, false, true]);
        assert_eq!(
            host.logs_with("parked cars are shared: vehicle generators re-enabled"),
            1
        );

        host.parked = false;
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.said);
        assert_eq!(host.generators_calls, vec![false, false, true, false]);
        assert_eq!(host.logs_with("vehicle generators (parked cars) are off"), 2);

        let off = Config {
            empty_world: false,
            ..Config::default()
        };
        pop.empty_world(&mut host, &off);
        assert_eq!(pop.empty.sphere, -1);
        assert_eq!(host.remove_calls, vec![5]);
        assert_eq!(
            host.logs_with("population: empty_world off: the population sphere 5 removed"),
            1
        );
        pop.empty.sphere = 8;
        host.remove_ok = false;
        pop.empty_world(&mut host, &off);
        assert_eq!(pop.empty.sphere, -1);
        assert_eq!(
            host.logs_with("population: empty_world off: the population sphere 8 could not be removed"),
            1
        );
    }

    #[test]
    fn empty_world_insert_and_generator_failures() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        let cfg = Config::default();
        host.natives.remove(&K_INSERT_POP_SPHERE);
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.sphere_broken);
        assert_eq!(host.insert_calls, 0);
        assert_eq!(
            host.logs_with("population: _INSERT_POP_MULTIPLIER_SPHERE is not in this game: no population sphere"),
            1
        );
        pop.empty_world(&mut host, &cfg);
        assert_eq!(
            host.logs_with("_INSERT_POP_MULTIPLIER_SPHERE is not in this game"),
            1
        );

        let mut host = Mock::new();
        let mut pop = Population::new();
        host.insert_results.push_back(None);
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.sphere_broken);
        assert_eq!(host.insert_calls, 1);
        assert_eq!(
            host.logs_with("population: _INSERT_POP_MULTIPLIER_SPHERE faulted (guarded): not called again"),
            1
        );
        pop.empty_world(&mut host, &cfg);
        assert_eq!(host.insert_calls, 1);

        let mut host = Mock::new();
        let mut pop = Population::new();
        host.insert_results.push_back(Some(-1));
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.sphere_broken);
        assert_eq!(pop.empty.sphere, -1);
        assert_eq!(
            host.logs_with("population: the game made no population sphere (id -1): people are not stopped from spawning; world_sweep and world_sweep_new remove them"),
            1
        );

        let mut host = Mock::new();
        let mut pop = Population::new();
        host.natives.remove(&K_GENERATORS_IN_AREA);
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.generators_broken);
        assert_eq!(host.generators_calls.len(), 0);
        assert_eq!(
            host.logs_with("population: SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA is not in this game: parked cars stay"),
            1
        );
        pop.empty_world(&mut host, &cfg);
        assert_eq!(host.logs_with("parked cars stay"), 1);

        let mut host = Mock::new();
        let mut pop = Population::new();
        host.generators_ok = false;
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.generators_broken);
        assert_eq!(host.generators_calls, vec![false]);
        assert_eq!(
            host.logs_with("population: SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA faulted (guarded): not called again"),
            1
        );
        host.generators_ok = true;
        pop.empty_world(&mut host, &cfg);
        assert_eq!(host.generators_calls, vec![false]);

        let mut host = Mock::new();
        let mut pop = Population::new();
        pop.empty.said = true;
        host.parked = true;
        host.generators_ok = false;
        pop.empty_world(&mut host, &cfg);
        assert!(pop.empty.said);
        assert_eq!(host.generators_calls, vec![true]);
        assert_eq!(host.logs_with("parked cars are shared"), 0);
        host.generators_ok = true;
        pop.empty_world(&mut host, &cfg);
        assert!(!pop.empty.said);
        assert_eq!(host.generators_calls, vec![true, true]);
        assert_eq!(host.logs_with("parked cars are shared"), 1);
    }

    #[test]
    fn step_densities_roads_generators_and_players_only_off() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        let cfg = Config::default();
        host.ped_valid = false;
        pop.step(&mut host, ME, 1000, &cfg);
        assert!(pop.state.started);
        assert_eq!(host.ped_density, vec![0.0]);
        assert_eq!(host.scenario_density, vec![0.0]);
        assert_eq!(host.wandering_density, vec![0.0]);
        assert_eq!(host.vehicle_density, vec![0.0]);
        assert_eq!(host.random_vehicle_density, vec![0.0]);
        assert_eq!(host.parked_vehicle_density, vec![0.0]);
        assert_eq!(host.ambient_range_calls, vec![0.0]);
        assert_eq!(host.roads_calls, vec![true]);
        assert_eq!(host.trains, vec![false]);
        assert_eq!(host.boats, vec![false]);
        assert_eq!(host.cops, vec![false]);
        assert!(pop.state.roads_off);
        assert_eq!(
            host.logs_with("population: players only (people off, cars off; players_only=0 for the game's own)"),
            1
        );
        assert_eq!(host.logs_with("population: DISABLE_AMBIENT_ROAD_POPULATION called"), 1);

        pop.step(&mut host, ME, 1100, &cfg);
        assert_eq!(host.ambient_range_calls, vec![0.0, 0.0]);
        assert_eq!(host.roads_calls, vec![true]);

        host.ambient_range_ok = false;
        pop.step(&mut host, ME, 1200, &cfg);
        assert!(!pop.state.range_ok);
        assert_eq!(
            host.logs_with("population: SET_AMBIENT_VEHICLE_RANGE_MULTIPLIER_THIS_FRAME failed (guarded); not called again"),
            1
        );
        pop.step(&mut host, ME, 1300, &cfg);
        assert_eq!(host.ambient_range_calls, vec![0.0, 0.0, 0.0]);

        host.driven = true;
        pop.step(&mut host, ME, 1400, &cfg);
        assert_eq!(host.vehicle_density.last(), Some(&0.5));
        assert_eq!(host.random_vehicle_density.last(), Some(&0.5));
        assert_eq!(host.parked_vehicle_density.last(), Some(&0.0));
        assert_eq!(host.roads_calls, vec![true, false]);
        assert!(!pop.state.roads_off);
        assert_eq!(
            host.logs_with("population: driven traffic is shared: DISABLE_AMBIENT_ROAD_POPULATION(FALSE) called"),
            1
        );

        host.driven = false;
        host.roads_ok = false;
        pop.step(&mut host, ME, 1500, &cfg);
        assert_eq!(host.roads_calls, vec![true, false, true]);
        assert!(pop.state.roads_off);
        assert_eq!(
            host.logs_with("population: DISABLE_AMBIENT_ROAD_POPULATION failed (guarded)"),
            1
        );

        host.roads_ok = true;
        host.parked = true;
        pop.empty.said = true;
        pop.step(&mut host, ME, 1600, &cfg);
        assert!(!pop.empty.said);
        assert_eq!(host.generators_calls, vec![true]);
        assert_eq!(host.logs_with("population: parked cars are shared: vehicle generators re-enabled"), 1);
        assert_eq!(host.parked_vehicle_density.last(), Some(&0.5));

        let dense = Config {
            npc_density: 0.35,
            ..Config::default()
        };
        host.npcs = true;
        pop.step(&mut host, ME, 1700, &dense);
        assert_eq!(host.ped_density.last(), Some(&0.35));
        assert_eq!(host.scenario_density.last(), Some(&0.35));
        assert_eq!(host.wandering_density.last(), Some(&0.35));

        let free = Config {
            freeroam_on: true,
            freeroam_peds: 2,
            freeroam_cars: 3,
            ..Config::default()
        };
        let mut host2 = Mock::new();
        let mut pop2 = Population::new();
        host2.ped_valid = false;
        pop2.step(&mut host2, ME, 1000, &free);
        assert!(host2.ped_density.is_empty());
        assert!(host2.vehicle_density.is_empty());
        assert!(host2.roads_calls.is_empty());
        assert_eq!(
            host2.logs_with("population: players only (people as freeroam_peds says, cars as freeroam_cars says; players_only=0 for the game's own)"),
            1
        );

        let mixed = Config {
            freeroam_on: true,
            freeroam_peds: 2,
            freeroam_cars: -1,
            ..Config::default()
        };
        let mut host3 = Mock::new();
        let mut pop3 = Population::new();
        host3.ped_valid = false;
        pop3.step(&mut host3, ME, 1000, &mixed);
        assert!(host3.ped_density.is_empty());
        assert_eq!(host3.vehicle_density, vec![0.0]);
        assert_eq!(host3.roads_calls, vec![true]);
        assert_eq!(
            host3.logs_with("population: players only (people as freeroam_peds says, cars off; players_only=0 for the game's own)"),
            1
        );

        let no_players = Config {
            players_only: false,
            ..Config::default()
        };
        let mut host4 = Mock::new();
        let mut pop4 = Population::new();
        pop4.empty.sphere = 5;
        pop4.step(&mut host4, ME, 1000, &no_players);
        assert_eq!(pop4.empty.sphere, -1);
        assert_eq!(host4.remove_calls, vec![5]);
        assert!(host4.ped_density.is_empty());
        assert_eq!(
            host4.logs_with("population: empty_world off: the population sphere 5 removed"),
            1
        );
        assert!(!pop4.state.started);

        let mut host5 = Mock::new();
        let mut pop5 = Population::new();
        pop5.step(&mut host5, ME, 1000, &no_players);
        assert!(host5.logs.is_empty());
    }

    #[test]
    fn step_world_ready_clear_cadence_and_shared_skip() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        let cfg = Config::default();
        host.set_pos(E, [0.0, 0.0, 0.0]);
        host.pools.insert(K_POOL_PEDS, vec![E]);

        pop.step(&mut host, ME, 1000, &cfg);
        assert_eq!(pop.state.up_since, 1000);
        assert_eq!(pop.state.last_clear, 0);
        assert!(host.clear_calls.is_empty());

        pop.step(&mut host, ME, 3999, &cfg);
        assert_eq!(pop.state.last_clear, 0);
        assert!(host.clear_calls.is_empty());

        pop.step(&mut host, ME, 4000, &cfg);
        assert_eq!(pop.state.last_clear, 4000);
        assert_eq!(pop.state.last_count, 4000);
        assert_eq!(pop.state.clears, 1);
        assert_eq!(pop.empty.sphere, 5);
        assert!(pop.empty.said);
        assert_eq!(host.clear_calls, vec![([0.0, 0.0, 0.0], 400.0)]);
        assert_eq!(host.mission.len(), 0);
        assert_eq!(pop.state.pos_at, 0x120);
        assert_eq!(
            host.logs_with("population: 1 people, 0 vehicles within 150 m (pools 1, 0) (world up, before clearing)"),
            1
        );
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 1);
        assert_eq!(host.roads_calls, vec![true, true]);
        assert_eq!(pop.state.before_peds, 1);
        assert_eq!(pop.state.before_vehs, 0);
        assert!(!pop.state.one_sec_logged);
        assert!(!pop.state.after_logged);

        pop.step(&mut host, ME, 4001, &cfg);
        assert_eq!(host.clear_calls.len(), 1);

        pop.step(&mut host, ME, 5000, &cfg);
        assert!(pop.state.one_sec_logged);
        assert_eq!(
            host.logs_with("population: the clear took away 0 people and 0 vehicles within 150 m (1 and 0 left)"),
            1
        );

        pop.step(&mut host, ME, 14000, &cfg);
        assert!(pop.state.after_logged);
        assert_eq!(
            host.logs_with("population: 1 people, 0 vehicles within 150 m (pools 1, 0) (10 s after clearing)"),
            1
        );
        pop.step(&mut host, ME, 15000, &cfg);
        assert_eq!(host.logs_with("10 s after clearing"), 1);

        pop.step(&mut host, ME, 64000, &cfg);
        assert_eq!(pop.state.last_clear, 64000);
        assert_eq!(pop.state.clears, 2);
        assert_eq!(
            host.logs_with("population: 1 people, 0 vehicles within 150 m (pools 1, 0) (before clearing again)"),
            1
        );
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 2);

        pop.step(&mut host, ME, 124000, &cfg);
        assert_eq!(pop.state.clears, 3);
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 2);
        assert_eq!(host.insert_calls, 1);

        host.clear_ok = false;
        pop.step(&mut host, ME, 184000, &cfg);
        assert_eq!(pop.state.clears, 4);
        assert_eq!(
            host.logs_with("population: cleared 400 m around us (CLEAR_AREA failed, guarded)"),
            1
        );

        host.npcs = true;
        pop.step(&mut host, ME, 244000, &cfg);
        assert_eq!(pop.state.clears, 4);
        assert_eq!(pop.empty.sphere, -1);
        assert_eq!(
            host.logs_with("population: shared world active: the population sphere 5 removed"),
            1
        );
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 3);
        assert_eq!(host.insert_calls, 1);

        let mut host2 = Mock::new();
        let mut pop2 = Population::new();
        host2.set_pos(E, [0.0, 0.0, 0.0]);
        host2.pools.insert(K_POOL_PEDS, vec![E]);
        host2.ped_valid = false;
        pop2.step(&mut host2, ME, 1000, &cfg);
        assert_eq!(pop2.state.up_since, 0);
        host2.ped_valid = true;
        host2.loading = true;
        pop2.step(&mut host2, ME, 2000, &cfg);
        assert_eq!(pop2.state.up_since, 0);
        host2.loading = false;
        host2.faded = false;
        pop2.step(&mut host2, ME, 3000, &cfg);
        assert_eq!(pop2.state.up_since, 0);
        host2.faded = true;
        pop2.step(&mut host2, ME, 4000, &cfg);
        assert_eq!(pop2.state.up_since, 4000);
        pop2.step(&mut host2, ME, 6999, &cfg);
        assert_eq!(pop2.state.last_clear, 0);
        pop2.step(&mut host2, ME, 7000, &cfg);
        assert_eq!(pop2.state.last_clear, 7000);
    }

    #[test]
    fn clear_around_keeps_driven_vehicle_and_road_rule() {
        let mut host = Mock::new();
        let mut pop = Population::new();
        let cfg = Config::default();
        host.in_vehicle = true;
        host.ped_vehicle = Some(77);
        host.coords = [3.0, 4.0, 5.0];
        pop.clear_around(&mut host, ME, &cfg);
        assert_eq!(host.mission, vec![77]);
        assert_eq!(host.clear_calls, vec![([3.0, 4.0, 5.0], 400.0)]);
        assert_eq!(host.roads_calls, vec![true]);
        assert_eq!(pop.state.clears, 1);
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 1);

        host.ped_vehicle = None;
        pop.clear_around(&mut host, ME, &cfg);
        assert_eq!(host.mission, vec![77]);
        assert_eq!(pop.state.clears, 2);
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 2);

        pop.clear_around(&mut host, ME, &cfg);
        assert_eq!(pop.state.clears, 3);
        assert_eq!(host.logs_with("population: cleared 400 m around us"), 2);
        assert_eq!(host.roads_calls, vec![true, true, true]);

        let free = Config {
            freeroam_on: true,
            freeroam_cars: 1,
            ..Config::default()
        };
        let mut host2 = Mock::new();
        let mut pop2 = Population::new();
        pop2.clear_around(&mut host2, ME, &free);
        assert!(host2.roads_calls.is_empty());
        assert_eq!(pop2.state.clears, 1);
    }
}
