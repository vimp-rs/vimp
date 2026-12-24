use std::collections::BTreeMap;

use crate::arm;
use crate::reloadsync;
use crate::throwsync;
use crate::wire::{Item, ENTITY_PED, ENTITY_PLAYER, ITEM_EVENT};

pub type Ped = u64;

pub const NODE_AIRCRAFT: u8 = 18;
pub const NODE_VEH_DAMAGE: u8 = 19;
pub const NODE_PED_PROPS: u8 = 20;
pub const EVENT_PROJECTILE: u8 = 9;
pub const EVENT_RELOAD: u8 = 8;

pub const K_IS_PED_RELOADING: u64 = 0x739B_A6AE_DB4E_FF39;
pub const K_TASK_RELOAD_WEAPON: u64 = 0xA946_32D2_9D2D_6E90;
pub const K_GUID_AT_ATTACH_POINT: u64 = 0xA71A_DD9A_96D6_1DDE;
pub const K_SET_AMMO_IN_CLIP: u64 = 0x29A3_4B68_232D_56CB;
pub const K_IS_PED_DOING_DRIVEBY: u64 = 0xE407_0D40_4D3F_7933;
pub const K_GET_PARACHUTE_STATE: u64 = 0x8336_8649_8630_267D;
pub const K_IS_PARACHUTE_FREE_FALL: u64 = 0xF0E3_EDFF_8231_7425;
pub const K_TASK_PARACHUTE: u64 = 0x6811_7E54_2D0E_3AC3;
pub const K_FORCE_OPEN_PARACHUTE: u64 = 0xF4B8_DDDE_E91B_D17F;
pub const K_PROJECTILE_LAUNCHED_BY: u64 = 0x45C3_1B9F_8782_A497;
pub const K_SKY_DIVE: u64 = 0x1AC9_4F5F_9FE8_C930;
pub const K_TASK_DRIVE_BY: u64 = 0xD88C_5E8E_D075_0F17;
pub const K_LOCO_INJURED: u64 = 0xA716_7B7E_74C3_4F7E;

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub spawned: bool,
    pub stale: bool,
    pub left: bool,
    pub dead: bool,
    pub kind: u8,
    pub ped: Ped,
    pub name: String,
    pub model: u64,
    pub throw_at: u64,
    pub aim_on: bool,
    pub aim_walking: bool,
    pub follow_standing: bool,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            spawned: false,
            stale: false,
            left: false,
            dead: false,
            kind: ENTITY_PLAYER,
            ped: 0,
            name: String::new(),
            model: 0,
            throw_at: 0,
            aim_on: false,
            aim_walking: false,
            follow_standing: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Driveby {
    pub on: bool,
    pub at: [f32; 3],
    pub since: u64,
    pub checked: u64,
    pub drops: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Thrown {
    pub net: u16,
    pub f: throwsync::Flight,
    pub ticket: i32,
    pub obj: u64,
    pub shown: bool,
    pub done: bool,
}

impl Default for Thrown {
    fn default() -> Self {
        Thrown {
            net: 0,
            f: throwsync::Flight::default(),
            ticket: 0,
            obj: 0,
            shown: true,
            done: false,
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn shared_now(&mut self, now: u64) -> u32;
    fn push_item(&mut self, item: Item);
    fn log(&mut self, line: String);

    fn ped_id(&mut self, ped: Ped) -> u32;
    fn ped_valid(&mut self, ped: Ped) -> bool;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_dead(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]>;
    fn entity_health(&mut self, entity: u64) -> i32;
    fn guarded_max_health(&mut self, entity: u64) -> i32;

    fn read_current_weapon(&mut self, ped: Ped) -> Option<u32>;
    fn current_weapon(&mut self, ped: Ped) -> u64;
    fn wsync_on(&mut self) -> bool;
    fn weapon_exists(&mut self, hash: u32) -> bool;
    fn inventory_of(&mut self, ped_id: u32) -> u64;
    fn item_of_info(&mut self, inv: u64, info: u32) -> u32;

    fn guarded_reloading(&mut self, ped: Ped) -> Option<bool>;
    fn guarded_reload(&mut self, ped: Ped, weapon: u32) -> bool;
    fn guarded_driveby(&mut self, ped: Ped) -> Option<bool>;
    fn guarded_drive_by(&mut self, ped: Ped, at: [f32; 3]) -> bool;
    fn guarded_clear_ped_tasks(&mut self, ped: Ped) -> bool;
    fn guarded_chute(&mut self, ped: Ped) -> Option<(i32, bool)>;
    fn chute(&mut self, ped: Ped, state: i32) -> bool;
    fn guarded_loco_injured(&mut self, ped: Ped, on: bool) -> bool;
    fn guarded_launched(&mut self, ped: Ped) -> Option<u64>;
    fn guarded_delete_projectile(&mut self, entity: u64) -> bool;
    fn guarded_speed_vec(&mut self, entity: u64) -> Option<[f32; 3]>;
    fn guarded_ground_z(&mut self, x: f32, y: f32, z: f32) -> Option<f32>;

    fn model_key_of(&mut self, entity: u64) -> u64;
    fn delete_prop(&mut self, entity: u64);
    fn set_entity_visible(&mut self, entity: u64, visible: bool);
    fn set_entity_coords_no_offset(&mut self, entity: u64, pos: [f32; 3]);
    fn set_entity_rotation(&mut self, entity: u64, rot: [f32; 3], order: i32);
    fn ask_stand_in(&mut self, model: u64, pos: [f32; 3]) -> i32;
    fn script_prop_result(&mut self, ticket: i32) -> (i32, u64);

    fn remotes(&mut self) -> Vec<(u16, Remote)>;
    fn remote(&mut self, net: u16) -> Option<Remote>;
    fn aim_throw_it(&mut self, net: u16, to: [f32; 3], now: u64) -> bool;
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolishSync {
    pub was_reloading: bool,
    pub reload_source: Ped,
    pub was_driveby: bool,
    pub last_chute_state: i32,
    pub was_injured: bool,
    pub step_at: u64,
    pub sum_at: u64,
    pub remote_injured: BTreeMap<u16, bool>,
    pub driveby_lines: i32,
    pub remote_driveby: BTreeMap<u16, Driveby>,
    pub injured_broken: bool,
    pub remote_aircraft: BTreeMap<u16, Vec<u8>>,
    pub remote_damage: BTreeMap<u16, Vec<u8>>,
    pub remote_props: BTreeMap<u16, Vec<u8>>,
    pub reloads_tx: u32,
    pub reloads_rx: u32,
    pub driveby_count: u32,
    pub chute_tx: u32,
    pub chute_rx: u32,
    pub proj_tx: u32,
    pub proj_rx: u32,
    pub injured_count: u32,
    pub aircraft_rx: u32,
    pub damage_rx: u32,
    pub props_rx: u32,
    pub errors: u32,
    pub injured_rx: u32,
    pub driveby_rx: u32,
    pub thrown: Vec<Thrown>,
    pub measure: throwsync::Measure,
    pub measured: u64,
    pub last_launched: u64,
    pub launch_broken: bool,
    pub no_model_said: bool,
    pub thrown_shown: u32,
    pub thrown_old: u32,
    pub thrown_busy: u32,
    pub thrown_refused: u32,
    pub copy_launches: u32,
    pub copy_guard_broken: bool,
}

impl Default for PolishSync {
    fn default() -> Self {
        PolishSync {
            was_reloading: false,
            reload_source: 0,
            was_driveby: false,
            last_chute_state: -1,
            was_injured: false,
            step_at: 0,
            sum_at: 0,
            remote_injured: BTreeMap::new(),
            driveby_lines: 0,
            remote_driveby: BTreeMap::new(),
            injured_broken: false,
            remote_aircraft: BTreeMap::new(),
            remote_damage: BTreeMap::new(),
            remote_props: BTreeMap::new(),
            reloads_tx: 0,
            reloads_rx: 0,
            driveby_count: 0,
            chute_tx: 0,
            chute_rx: 0,
            proj_tx: 0,
            proj_rx: 0,
            injured_count: 0,
            aircraft_rx: 0,
            damage_rx: 0,
            props_rx: 0,
            errors: 0,
            injured_rx: 0,
            driveby_rx: 0,
            thrown: Vec::new(),
            measure: throwsync::Measure::default(),
            measured: 0,
            last_launched: 0,
            launch_broken: false,
            no_model_said: false,
            thrown_shown: 0,
            thrown_old: 0,
            thrown_busy: 0,
            thrown_refused: 0,
            copy_launches: 0,
            copy_guard_broken: false,
        }
    }
}

fn push_event<H: Host>(host: &mut H, event: u8, data: Vec<u8>, at: u64) {
    let net = host.my_id() as u16;
    let t = host.shared_now(at);
    host.push_item(Item {
        kind: ITEM_EVENT,
        net,
        t,
        event,
        data,
        ..Item::default()
    });
}

impl PolishSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_chuting(&self) -> bool {
        self.last_chute_state > 0
    }

    pub fn chute_open(&self) -> bool {
        self.last_chute_state == 2
    }

    pub fn is_injured(&self) -> bool {
        self.was_injured
    }

    pub fn reset<H: Host>(&mut self, host: &mut H) {
        self.end_thrown(host, true, 0);
        self.measure.on = false;
        self.was_reloading = false;
        self.was_driveby = false;
        self.was_injured = false;
        self.reload_source = 0;
        self.last_chute_state = -1;
        self.remote_injured.clear();
        self.remote_driveby.clear();
        self.remote_aircraft.clear();
        self.remote_damage.clear();
        self.remote_props.clear();
    }

    pub fn forget_injured_body(&mut self, net: u16) {
        self.remote_injured.remove(&net);
    }

    pub fn forget<H: Host>(&mut self, host: &mut H, net: u16) {
        self.end_thrown(host, false, net);
        self.forget_injured_body(net);
        self.remote_driveby.remove(&net);
        self.remote_aircraft.remove(&net);
        self.remote_damage.remove(&net);
        self.remote_props.remove(&net);
    }

    pub fn canonical_reload_weapon<H: Host>(
        &mut self,
        host: &mut H,
        ped: Ped,
        raw: u32,
    ) -> u32 {
        let hash = arm::normalize(raw as u64);
        if hash == 0 || !host.wsync_on() {
            return 0;
        }
        if host.weapon_exists(hash) {
            return hash;
        }
        let pid = host.ped_id(ped);
        let inv = host.inventory_of(pid);
        host.item_of_info(inv, hash)
    }

    pub fn play_reload<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        rm: &Remote,
        data: &[u8],
        late: i32,
    ) -> bool {
        self.reloads_rx += 1;
        let raw = reloadsync::decode(data);
        let ready = rm.spawned
            && !rm.stale
            && !rm.left
            && !rm.dead
            && host.ped_valid(rm.ped)
            && host.entity_exists(rm.ped)
            && !host.entity_dead(rm.ped);
        let mut wanted = 0u32;
        let mut held = 0u32;
        if raw != 0 && ready && late >= 0 && late <= reloadsync::MAX_LATENESS_MS {
            if let Some(sample) = host.read_current_weapon(rm.ped) {
                wanted = self.canonical_reload_weapon(host, rm.ped, raw);
                held = self.canonical_reload_weapon(host, rm.ped, sample);
            }
        }
        let matches = reloadsync::may_play(late, ready, wanted, held);
        let standing = if rm.aim_on {
            !rm.aim_walking
        } else {
            rm.follow_standing
        };
        let applied = matches && standing && host.guarded_reload(rm.ped, held);
        if matches && standing && !applied {
            self.errors += 1;
        }
        if self.reloads_rx <= 16 || (self.reloads_rx & (self.reloads_rx - 1)) == 0 {
            let native = if applied {
                "submitted"
            } else if !matches {
                "skipped"
            } else if standing {
                "unavailable"
            } else {
                "skipped (walking)"
            };
            host.log(format!(
                "reload: player {}: native={} event=0x{:08X} held=0x{:08X} late={}ms",
                net, native, raw, held, late
            ));
        }
        applied
    }

    pub fn chute<H: Host>(&mut self, host: &mut H, copy: Ped, state: i32) -> bool {
        if host.chute(copy, state) {
            self.chute_rx += 1;
            true
        } else {
            self.errors += 1;
            false
        }
    }

    pub fn injured_remote<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        copy: Ped,
        injured: bool,
    ) {
        if self.injured_broken || !host.entity_exists(copy) {
            return;
        }
        match self.remote_injured.get(&net) {
            Some(&was) if was == injured => return,
            None if !injured => {
                self.remote_injured.insert(net, false);
                return;
            }
            _ => {}
        }
        self.remote_injured.insert(net, injured);
        if !host.guarded_loco_injured(copy, injured) {
            self.injured_broken = true;
            self.errors += 1;
            host.log(
                "polish: injured walk off: _FAKE_SET_PED_LOCO_INJURED faulted (guarded)".to_string(),
            );
            return;
        }
        if injured {
            self.injured_rx += 1;
        }
    }

    pub fn driveby_remote<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        copy: Ped,
        aiming: bool,
        at: [f32; 3],
        now: u64,
    ) {
        if !host.entity_exists(copy) {
            return;
        }
        let mut d = self.remote_driveby.get(&net).cloned().unwrap_or_default();
        if !aiming {
            if d.on {
                d.on = false;
                if !host.guarded_clear_ped_tasks(copy) {
                    self.errors += 1;
                }
            }
            self.remote_driveby.insert(net, d);
            return;
        }
        let dx = at[0] - d.at[0];
        let dy = at[1] - d.at[1];
        let dz = at[2] - d.at[2];
        let moved = dx * dx + dy * dy + dz * dz > 9.0;
        let mut dropped = false;
        if d.on
            && !moved
            && now.wrapping_sub(d.since) > 1000
            && now.wrapping_sub(d.checked) > 500
        {
            d.checked = now;
            if let Some(doing) = host.guarded_driveby(copy) {
                dropped = !doing;
            }
            if dropped {
                d.drops += 1;
                if d.drops <= 3 && self.driveby_lines < 40 {
                    self.driveby_lines += 1;
                    let weapon = host.current_weapon(copy);
                    host.log(format!(
                        "polish: driveby: player {}'s copy is not doing a drive-by 1 s after TASK_DRIVE_BY (weapon in hand 0x{:X}): given again",
                        net, weapon
                    ));
                }
            }
        }
        if d.on && !moved && !dropped {
            self.remote_driveby.insert(net, d);
            return;
        }
        if !host.guarded_drive_by(copy, at) {
            self.errors += 1;
            self.remote_driveby.insert(net, d);
            return;
        }
        if !d.on {
            self.driveby_rx += 1;
            d.drops = 0;
            if self.driveby_lines < 40 {
                self.driveby_lines += 1;
                let weapon = host.current_weapon(copy);
                host.log(format!(
                    "polish: driveby: player {} aims from its seat: its copy leans out (TASK_DRIVE_BY at {:.1} {:.1} {:.1}, weapon in hand 0x{:X})",
                    net, at[0], at[1], at[2], weapon
                ));
            }
        }
        d.on = true;
        d.at = at;
        d.since = now;
        self.remote_driveby.insert(net, d);
    }

    pub fn copies_keep_no_projectiles<H: Host>(&mut self, host: &mut H, now: u64) {
        if self.copy_guard_broken {
            return;
        }
        for (net, rm) in host.remotes() {
            if !rm.spawned
                || (rm.kind != ENTITY_PLAYER && rm.kind != ENTITY_PED)
                || !host.ped_valid(rm.ped)
            {
                continue;
            }
            let e = match host.guarded_launched(rm.ped) {
                Some(e) => e,
                None => {
                    self.copy_guard_broken = true;
                    host.log(
                        "throw: _GET_PROJECTILE_LAUNCHED_BY_PED faulted on a copy: copies' projectiles are not looked for this session"
                            .to_string(),
                    );
                    return;
                }
            };
            if e == 0 {
                continue;
            }
            let model = host.model_key_of(e);
            if !host.guarded_delete_projectile(e) {
                self.copy_guard_broken = true;
                host.log(
                    "throw: deleting a copy's projectile faulted: copies' projectiles are left this session"
                        .to_string(),
                );
                return;
            }
            for t in &mut self.thrown {
                if t.net == net {
                    t.f.release(now);
                }
            }
            self.copy_launches += 1;
            if self.copy_launches <= 8 || (self.copy_launches & (self.copy_launches - 1)) == 0 {
                let who = if rm.kind == ENTITY_PLAYER {
                    "player"
                } else {
                    "person"
                };
                host.log(format!(
                    "throw: {} {}'s copy launched a projectile of its own (model 0x{:016X}): removed, it would go off here ({} so far)",
                    who, net, model, self.copy_launches
                ));
            }
        }
    }

    pub fn end_thrown<H: Host>(&mut self, host: &mut H, all: bool, net: u16) {
        let mut i = 0;
        while i < self.thrown.len() {
            if !all && self.thrown[i].net != net {
                i += 1;
                continue;
            }
            self.thrown[i].done = true;
            if self.thrown[i].ticket != 0 {
                i += 1;
                continue;
            }
            let obj = self.thrown[i].obj;
            host.delete_prop(obj);
            self.thrown.remove(i);
        }
    }

    pub fn on_boom(&mut self, d: &[u8], now: u64) {
        if d.len() < 12 {
            return;
        }
        let p = [
            f32::from_le_bytes([d[0], d[1], d[2], d[3]]),
            f32::from_le_bytes([d[4], d[5], d[6], d[7]]),
            f32::from_le_bytes([d[8], d[9], d[10], d[11]]),
        ];
        if p.iter().any(|v| !v.is_finite()) {
            return;
        }
        for t in &mut self.thrown {
            if !t.done && t.f.near_boom(p, now) {
                t.done = true;
            }
        }
    }

    pub fn on_event<H: Host>(
        &mut self,
        host: &mut H,
        net: u16,
        ev: u8,
        d: &[u8],
        now: u64,
    ) {
        if ev != EVENT_PROJECTILE || d.len() < throwsync::K_OLD_SIZE {
            return;
        }
        self.proj_rx += 1;
        let l = match throwsync::decode(d) {
            Some(l) => l,
            None => {
                self.thrown_old += 1;
                return;
            }
        };
        let mut live = 0u32;
        for t in &self.thrown {
            if !t.done {
                live += 1;
            }
        }
        let mut t = Thrown {
            net,
            ..Thrown::default()
        };
        t.f.l = l;
        t.f.start = now;
        if let Some(rm) = host.remote(net) {
            if rm.spawned && rm.kind == ENTITY_PLAYER {
                let to = [
                    l.pos[0] + l.vel[0],
                    l.pos[1] + l.vel[1],
                    l.pos[2] + l.vel[2] + 0.5 * l.az,
                ];
                if host.aim_throw_it(net, to, t.f.start) {
                    let since = t.f.start.wrapping_sub(rm.throw_at);
                    t.f.wait = if since < throwsync::K_RELEASE_MAX_MS {
                        throwsync::K_RELEASE_MAX_MS - since
                    } else {
                        0
                    };
                }
            }
        }
        if (live as usize) < throwsync::K_MAX_FLIGHTS {
            t.ticket = host.ask_stand_in(l.model, l.pos);
        }
        if t.ticket == 0 {
            self.thrown_busy += 1;
            return;
        }
        self.thrown.push(t);
    }

    pub fn on_node(&mut self, net: u16, node: u8, d: &[u8]) {
        if node == NODE_AIRCRAFT {
            self.remote_aircraft.insert(net, d.to_vec());
            self.aircraft_rx += 1;
        } else if node == NODE_VEH_DAMAGE {
            self.remote_damage.insert(net, d.to_vec());
            self.damage_rx += 1;
        } else if node == NODE_PED_PROPS {
            self.remote_props.insert(net, d.to_vec());
            self.props_rx += 1;
        }
    }

    pub fn throw_send<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.launch_broken {
            return;
        }
        if self.measure.due(now) {
            let mut vz = 0.0f32;
            let alive = host.entity_exists(self.measured)
                && match host.guarded_speed_vec(self.measured) {
                    Some(v) => {
                        vz = v[2];
                        true
                    }
                    None => false,
                };
            let l = self.measure.finish(alive, vz, now);
            let at = self.measure.at;
            push_event(host, EVENT_PROJECTILE, throwsync::encode(&l), at);
            self.proj_tx += 1;
            if self.proj_tx <= 8 || (self.proj_tx & (self.proj_tx - 1)) == 0 {
                host.log(format!(
                    "throw: ours sent: weapon 0x{:08X}, model 0x{:016X}, from {:.1} {:.1} {:.1} at {:.1} {:.1} {:.1} m/s, fall {:.1} m/s2{} ({} so far)",
                    l.weapon,
                    l.model,
                    l.pos[0],
                    l.pos[1],
                    l.pos[2],
                    l.vel[0],
                    l.vel[1],
                    l.vel[2],
                    l.az,
                    if alive { "" } else { " (gone in 150 ms)" },
                    self.proj_tx
                ));
            }
            self.measured = 0;
        }
        if self.measure.on {
            return;
        }
        let e = match host.guarded_launched(me) {
            Some(e) => e,
            None => {
                self.launch_broken = true;
                host.log(
                    "throw: _GET_PROJECTILE_LAUNCHED_BY_PED faulted: our throws are not sent this session"
                        .to_string(),
                );
                return;
            }
        };
        if e == 0 || e == self.last_launched || !host.entity_exists(e) {
            return;
        }
        self.last_launched = e;
        let mut l = throwsync::Launch::default();
        l.weapon = host.current_weapon(me) as u32;
        let p = match host.entity_coords(e) {
            Some(p) => p,
            None => return,
        };
        let v = match host.guarded_speed_vec(e) {
            Some(v) => v,
            None => return,
        };
        l.pos = p;
        l.vel = v;
        l.model = host.model_key_of(e);
        if l.model == 0 {
            if !self.no_model_said {
                host.log("throw: a projectile of ours with no model read: not sent".to_string());
            }
            self.no_model_said = true;
            return;
        }
        self.measure.start(&l, now);
        self.measured = e;
    }

    pub fn throw_step<H: Host>(&mut self, host: &mut H, now: u64) {
        let mut i = 0;
        while i < self.thrown.len() {
            let mut remove = false;
            {
                let t = &mut self.thrown[i];
                if t.ticket != 0 {
                    let (st, o) = host.script_prop_result(t.ticket);
                    if st == 0 {
                        if t.f.expired(now) {
                            t.done = true;
                        }
                        i += 1;
                        continue;
                    }
                    t.ticket = 0;
                    if st < 0 {
                        self.thrown_refused += 1;
                        if self.thrown_refused <= 4 {
                            host.log(format!(
                                "throw: player {}'s projectile model 0x{:016X} could not be made here: not shown",
                                t.net, t.f.l.model
                            ));
                        }
                        self.thrown.remove(i);
                        continue;
                    }
                    t.obj = o;
                    if !t.done {
                        self.thrown_shown += 1;
                        if self.thrown_shown <= 8
                            || (self.thrown_shown & (self.thrown_shown - 1)) == 0
                        {
                            let v = t.f.l.vel;
                            let speed =
                                (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                            host.log(format!(
                                "throw: player {}'s projectile shown: weapon 0x{:08X}, model 0x{:016X}, {:.1} m/s, fall {:.1} m/s2 ({} so far)",
                                t.net, t.f.l.weapon, t.f.l.model, speed, t.f.l.az, self.thrown_shown
                            ));
                        }
                    }
                }
                if t.done || t.f.expired(now) || t.obj == 0 || !host.entity_exists(t.obj) {
                    host.delete_prop(t.obj);
                    remove = true;
                } else {
                    if t.shown == t.f.hidden(now) {
                        t.shown = !t.shown;
                        host.set_entity_visible(t.obj, t.shown);
                    }
                    let mut p = t.f.where_at(now);
                    if !t.f.resting {
                        let gz = host.guarded_ground_z(p[0], p[1], p[2] + 1.0);
                        let known = gz.is_some();
                        t.f.land(now, known, gz.unwrap_or(0.0));
                        p = t.f.where_at(now);
                    }
                    host.set_entity_coords_no_offset(t.obj, p);
                    if !t.f.resting {
                        let v = t.f.velocity(now);
                        let (pitch, heading) = throwsync::facing(v);
                        host.set_entity_rotation(t.obj, [pitch, 0.0, heading], 2);
                    }
                }
            }
            if remove {
                self.thrown.remove(i);
            } else {
                i += 1;
            }
        }
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if host.my_id() < 0 || !host.ped_valid(me) {
            return;
        }
        if now.wrapping_sub(self.sum_at) >= 60000 {
            if self.sum_at != 0
                && (self.reloads_tx != 0
                    || self.reloads_rx != 0
                    || self.driveby_count != 0
                    || self.driveby_rx != 0
                    || self.chute_tx != 0
                    || self.chute_rx != 0
                    || self.proj_tx != 0
                    || self.proj_rx != 0
                    || self.injured_rx != 0
                    || self.errors != 0)
            {
                host.log(format!(
                    "polish: reload {}/{}, driveby {}/{}, chute {}/{}, proj {}/{} (shown {}, older {}, not shown {}, copies' own removed {}), injured {}/{}, air {}, dmg {}, props {}, err {}",
                    self.reloads_tx,
                    self.reloads_rx,
                    self.driveby_count,
                    self.driveby_rx,
                    self.chute_tx,
                    self.chute_rx,
                    self.proj_tx,
                    self.proj_rx,
                    self.thrown_shown,
                    self.thrown_old,
                    self.thrown_busy.wrapping_add(self.thrown_refused),
                    self.copy_launches,
                    self.injured_count,
                    self.injured_rx,
                    self.aircraft_rx,
                    self.damage_rx,
                    self.props_rx,
                    self.errors
                ));
            }
            self.sum_at = now;
        }
        self.throw_send(host, me, now);
        self.throw_step(host, now);
        self.copies_keep_no_projectiles(host, now);
        if now.wrapping_sub(self.step_at) < 100 {
            return;
        }
        self.step_at = now;
        let my_net = host.my_id() as u16;

        if self.reload_source != me || host.entity_dead(me) {
            self.reload_source = me;
            self.was_reloading = false;
        }
        if !host.entity_dead(me) {
            match host.guarded_reloading(me) {
                None => {
                    self.errors += 1;
                }
                Some(rel) => {
                    if rel && !self.was_reloading {
                        let w = match host.read_current_weapon(me) {
                            Some(raw) => self.canonical_reload_weapon(host, me, raw),
                            None => 0,
                        };
                        if arm::normalize(w as u64) != 0 {
                            let t = host.shared_now(now);
                            host.push_item(Item {
                                kind: ITEM_EVENT,
                                net: my_net,
                                t,
                                event: EVENT_RELOAD,
                                data: (w as u64).to_le_bytes().to_vec(),
                                ..Item::default()
                            });
                            self.reloads_tx += 1;
                        }
                    }
                    self.was_reloading = rel;
                }
            }
        }

        let db = match host.guarded_driveby(me) {
            Some(db) => db,
            None => {
                self.errors += 1;
                false
            }
        };
        if db && !self.was_driveby {
            self.driveby_count += 1;
        }
        self.was_driveby = db;

        let hp = if host.entity_dead(me) {
            0
        } else {
            host.entity_health(me)
        };
        let mut mx = host.guarded_max_health(me);
        if mx <= 0 {
            mx = 200;
        }
        let inj = hp > 0 && hp * 100 < mx * 30;
        if inj && !self.was_injured {
            self.injured_count += 1;
        }
        self.was_injured = inj;

        let mut st = -1;
        let mut ff = false;
        match host.guarded_chute(me) {
            Some((s, f)) => {
                st = s;
                ff = f;
            }
            None => {
                self.errors += 1;
            }
        }
        let norm = if ff {
            1
        } else if (1..=3).contains(&st) {
            2
        } else {
            0
        };
        if norm != self.last_chute_state {
            self.last_chute_state = norm;
            if norm > 0 {
                self.chute_tx += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::K_MAX_DATA;
    use std::collections::BTreeSet;

    const ME: Ped = 0x10;

    struct Mock {
        id: i32,
        shared_offset: u32,
        items: Vec<Item>,
        logs: Vec<String>,
        shared_calls: Vec<u64>,
        ped_ids: BTreeMap<Ped, u32>,
        valid: BTreeMap<Ped, bool>,
        exists: BTreeMap<u64, bool>,
        dead: BTreeMap<u64, bool>,
        coords: BTreeMap<u64, [f32; 3]>,
        health: BTreeMap<u64, i32>,
        max_health: BTreeMap<u64, i32>,
        current_weapon: BTreeMap<Ped, Option<u32>>,
        weapon_read_calls: Vec<Ped>,
        wsync_on: bool,
        weapon_exists: BTreeSet<u32>,
        inventory: BTreeMap<u32, u64>,
        item_info: BTreeMap<(u64, u32), u32>,
        reload_ok: bool,
        reload_calls: Vec<(Ped, u32)>,
        reloading: BTreeMap<Ped, bool>,
        reloading_fault: BTreeSet<Ped>,
        reload_read_calls: Vec<Ped>,
        driveby_reading: BTreeMap<Ped, Option<bool>>,
        driveby_read_calls: Vec<Ped>,
        drive_by_ok: bool,
        drive_by_calls: Vec<(Ped, [f32; 3])>,
        clear_ok: bool,
        clear_calls: Vec<Ped>,
        chute_read: BTreeMap<Ped, Option<(i32, bool)>>,
        chute_read_calls: Vec<Ped>,
        chute_ok: bool,
        chute_calls: Vec<(Ped, i32)>,
        loco_ok: bool,
        loco_calls: Vec<(Ped, bool)>,
        launched: BTreeMap<Ped, Option<u64>>,
        launched_calls: Vec<Ped>,
        delete_ok: bool,
        delete_calls: Vec<u64>,
        speed_vec: BTreeMap<u64, [f32; 3]>,
        speed_fault: BTreeSet<u64>,
        speed_calls: Vec<u64>,
        ground_z: Option<f32>,
        ground_calls: Vec<(f32, f32, f32)>,
        model_keys: BTreeMap<u64, u64>,
        model_calls: Vec<u64>,
        delete_props: Vec<u64>,
        visible_calls: Vec<(u64, bool)>,
        coords_calls: Vec<(u64, [f32; 3])>,
        rotation_calls: Vec<(u64, [f32; 3], i32)>,
        ask_ticket: i32,
        ask_calls: Vec<(u64, [f32; 3])>,
        prop_results: BTreeMap<i32, (i32, u64)>,
        prop_result_calls: Vec<i32>,
        remotes_list: Vec<(u16, Remote)>,
        aim_ok: bool,
        aim_calls: Vec<(u16, [f32; 3], u64)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                shared_offset: 0,
                items: Vec::new(),
                logs: Vec::new(),
                shared_calls: Vec::new(),
                ped_ids: BTreeMap::new(),
                valid: BTreeMap::new(),
                exists: BTreeMap::new(),
                dead: BTreeMap::new(),
                coords: BTreeMap::new(),
                health: BTreeMap::new(),
                max_health: BTreeMap::new(),
                current_weapon: BTreeMap::new(),
                weapon_read_calls: Vec::new(),
                wsync_on: true,
                weapon_exists: BTreeSet::new(),
                inventory: BTreeMap::new(),
                item_info: BTreeMap::new(),
                reload_ok: true,
                reload_calls: Vec::new(),
                reloading: BTreeMap::new(),
                reloading_fault: BTreeSet::new(),
                reload_read_calls: Vec::new(),
                driveby_reading: BTreeMap::new(),
                driveby_read_calls: Vec::new(),
                drive_by_ok: true,
                drive_by_calls: Vec::new(),
                clear_ok: true,
                clear_calls: Vec::new(),
                chute_read: BTreeMap::new(),
                chute_read_calls: Vec::new(),
                chute_ok: true,
                chute_calls: Vec::new(),
                loco_ok: true,
                loco_calls: Vec::new(),
                launched: BTreeMap::new(),
                launched_calls: Vec::new(),
                delete_ok: true,
                delete_calls: Vec::new(),
                speed_vec: BTreeMap::new(),
                speed_fault: BTreeSet::new(),
                speed_calls: Vec::new(),
                ground_z: Some(0.0),
                ground_calls: Vec::new(),
                model_keys: BTreeMap::new(),
                model_calls: Vec::new(),
                delete_props: Vec::new(),
                visible_calls: Vec::new(),
                coords_calls: Vec::new(),
                rotation_calls: Vec::new(),
                ask_ticket: 11,
                ask_calls: Vec::new(),
                prop_results: BTreeMap::new(),
                prop_result_calls: Vec::new(),
                remotes_list: Vec::new(),
                aim_ok: false,
                aim_calls: Vec::new(),
            }
        }
    }

    fn remote(net: u16, ped: Ped) -> Remote {
        Remote {
            spawned: true,
            ped,
            name: format!("P{}", net),
            ..Remote::default()
        }
    }

    fn launch() -> throwsync::Launch {
        throwsync::Launch {
            weapon: 0x999,
            pos: [10.0, 20.0, 30.0],
            vel: [1.0, 2.0, 3.0],
            model: 0x777,
            az: -2.0,
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            self.shared_calls.push(now);
            (now as u32).wrapping_add(self.shared_offset)
        }
        fn push_item(&mut self, item: Item) {
            self.items.push(item);
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn ped_id(&mut self, ped: Ped) -> u32 {
            self.ped_ids.get(&ped).copied().unwrap_or(0)
        }
        fn ped_valid(&mut self, ped: Ped) -> bool {
            self.valid.get(&ped).copied().unwrap_or(ped != 0)
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.exists.get(&entity).copied().unwrap_or(false)
        }
        fn entity_dead(&mut self, entity: u64) -> bool {
            self.dead.get(&entity).copied().unwrap_or(false)
        }
        fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]> {
            self.coords.get(&entity).copied()
        }
        fn entity_health(&mut self, entity: u64) -> i32 {
            self.health.get(&entity).copied().unwrap_or(0)
        }
        fn guarded_max_health(&mut self, entity: u64) -> i32 {
            self.max_health.get(&entity).copied().unwrap_or(200)
        }
        fn read_current_weapon(&mut self, ped: Ped) -> Option<u32> {
            self.weapon_read_calls.push(ped);
            self.current_weapon.get(&ped).copied().unwrap_or(Some(0))
        }
        fn current_weapon(&mut self, ped: Ped) -> u64 {
            self.current_weapon
                .get(&ped)
                .copied()
                .flatten()
                .unwrap_or(0) as u64
        }
        fn wsync_on(&mut self) -> bool {
            self.wsync_on
        }
        fn weapon_exists(&mut self, hash: u32) -> bool {
            self.weapon_exists.contains(&hash)
        }
        fn inventory_of(&mut self, ped_id: u32) -> u64 {
            self.inventory.get(&ped_id).copied().unwrap_or(0)
        }
        fn item_of_info(&mut self, inv: u64, info: u32) -> u32 {
            self.item_info.get(&(inv, info)).copied().unwrap_or(0)
        }
        fn guarded_reloading(&mut self, ped: Ped) -> Option<bool> {
            self.reload_read_calls.push(ped);
            if self.reloading_fault.contains(&ped) {
                None
            } else {
                Some(self.reloading.get(&ped).copied().unwrap_or(false))
            }
        }
        fn guarded_reload(&mut self, ped: Ped, weapon: u32) -> bool {
            self.reload_calls.push((ped, weapon));
            self.reload_ok
        }
        fn guarded_driveby(&mut self, ped: Ped) -> Option<bool> {
            self.driveby_read_calls.push(ped);
            self.driveby_reading
                .get(&ped)
                .copied()
                .unwrap_or(Some(false))
        }
        fn guarded_drive_by(&mut self, ped: Ped, at: [f32; 3]) -> bool {
            self.drive_by_calls.push((ped, at));
            self.drive_by_ok
        }
        fn guarded_clear_ped_tasks(&mut self, ped: Ped) -> bool {
            self.clear_calls.push(ped);
            self.clear_ok
        }
        fn guarded_chute(&mut self, ped: Ped) -> Option<(i32, bool)> {
            self.chute_read_calls.push(ped);
            self.chute_read.get(&ped).copied().unwrap_or(Some((0, false)))
        }
        fn chute(&mut self, ped: Ped, state: i32) -> bool {
            self.chute_calls.push((ped, state));
            self.chute_ok
        }
        fn guarded_loco_injured(&mut self, ped: Ped, on: bool) -> bool {
            self.loco_calls.push((ped, on));
            self.loco_ok
        }
        fn guarded_launched(&mut self, ped: Ped) -> Option<u64> {
            self.launched_calls.push(ped);
            self.launched.get(&ped).copied().unwrap_or(Some(0))
        }
        fn guarded_delete_projectile(&mut self, entity: u64) -> bool {
            self.delete_calls.push(entity);
            self.delete_ok
        }
        fn guarded_speed_vec(&mut self, entity: u64) -> Option<[f32; 3]> {
            self.speed_calls.push(entity);
            if self.speed_fault.contains(&entity) {
                None
            } else {
                Some(self.speed_vec.get(&entity).copied().unwrap_or([0.0; 3]))
            }
        }
        fn guarded_ground_z(&mut self, x: f32, y: f32, z: f32) -> Option<f32> {
            self.ground_calls.push((x, y, z));
            self.ground_z
        }
        fn model_key_of(&mut self, entity: u64) -> u64 {
            self.model_calls.push(entity);
            self.model_keys.get(&entity).copied().unwrap_or(0)
        }
        fn delete_prop(&mut self, entity: u64) {
            self.delete_props.push(entity);
        }
        fn set_entity_visible(&mut self, entity: u64, visible: bool) {
            self.visible_calls.push((entity, visible));
        }
        fn set_entity_coords_no_offset(&mut self, entity: u64, pos: [f32; 3]) {
            self.coords_calls.push((entity, pos));
        }
        fn set_entity_rotation(&mut self, entity: u64, rot: [f32; 3], order: i32) {
            self.rotation_calls.push((entity, rot, order));
        }
        fn ask_stand_in(&mut self, model: u64, pos: [f32; 3]) -> i32 {
            self.ask_calls.push((model, pos));
            self.ask_ticket
        }
        fn script_prop_result(&mut self, ticket: i32) -> (i32, u64) {
            self.prop_result_calls.push(ticket);
            self.prop_results
                .get(&ticket)
                .copied()
                .unwrap_or((0, 0))
        }
        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes_list.clone()
        }
        fn remote(&mut self, net: u16) -> Option<Remote> {
            self.remotes_list
                .iter()
                .find(|(n, _)| *n == net)
                .map(|(_, rm)| rm.clone())
        }
        fn aim_throw_it(&mut self, net: u16, to: [f32; 3], now: u64) -> bool {
            self.aim_calls.push((net, to, now));
            self.aim_ok
        }
    }

    fn ready_remote(m: &mut Mock, net: u16) -> Remote {
        let rm = Remote {
            follow_standing: true,
            ..remote(net, 0x40)
        };
        m.valid.insert(0x40, true);
        m.exists.insert(0x40, true);
        rm
    }

    fn hash_packet(hash: u32) -> [u8; 8] {
        (hash as u64).to_le_bytes()
    }

    #[test]
    fn constants_helpers_and_reset_forget_clear() {
        assert_eq!(NODE_AIRCRAFT, 18);
        assert_eq!(NODE_VEH_DAMAGE, 19);
        assert_eq!(NODE_PED_PROPS, 20);
        assert_eq!(EVENT_PROJECTILE, 9);
        assert_eq!(EVENT_RELOAD, 8);
        assert_eq!(K_IS_PED_RELOADING, 0x739B_A6AE_DB4E_FF39);
        assert_eq!(K_LOCO_INJURED, 0xA716_7B7E_74C3_4F7E);

        let mut g = PolishSync::new();
        assert!(!g.is_chuting());
        assert!(!g.chute_open());
        assert!(!g.is_injured());
        g.last_chute_state = 1;
        assert!(g.is_chuting());
        assert!(!g.chute_open());
        g.last_chute_state = 2;
        assert!(g.is_chuting());
        assert!(g.chute_open());
        g.last_chute_state = 0;
        assert!(!g.is_chuting());
        g.was_injured = true;
        assert!(g.is_injured());

        let mut m = Mock::new();
        g.remote_injured.insert(1, true);
        g.remote_driveby.insert(1, Driveby::default());
        g.remote_aircraft.insert(1, vec![1]);
        g.remote_damage.insert(1, vec![2]);
        g.remote_props.insert(1, vec![3]);
        g.measure.on = true;
        g.measure.at = 77;
        g.was_reloading = true;
        g.was_driveby = true;
        g.was_injured = true;
        g.reload_source = 0x99;
        g.last_chute_state = 2;
        g.reloads_tx = 5;
        g.thrown.push(Thrown {
            net: 1,
            ticket: 0,
            obj: 0x200,
            ..Thrown::default()
        });
        g.thrown.push(Thrown {
            net: 1,
            ticket: 9,
            obj: 0,
            ..Thrown::default()
        });
        g.thrown.push(Thrown {
            net: 2,
            ticket: 0,
            obj: 0x201,
            ..Thrown::default()
        });
        g.reset(&mut m);
        assert_eq!(m.delete_props, vec![0x200, 0x201]);
        assert_eq!(g.thrown.len(), 1);
        assert_eq!(g.thrown[0].ticket, 9);
        assert!(g.thrown[0].done);
        assert!(!g.measure.on);
        assert_eq!(g.measure.at, 77);
        assert!(!g.was_reloading && !g.was_driveby && !g.was_injured);
        assert_eq!(g.reload_source, 0);
        assert_eq!(g.last_chute_state, -1);
        assert!(g.remote_injured.is_empty());
        assert!(g.remote_driveby.is_empty());
        assert!(g.remote_aircraft.is_empty());
        assert!(g.remote_damage.is_empty());
        assert!(g.remote_props.is_empty());
        assert_eq!(g.reloads_tx, 5);
        assert_eq!(g.thrown_busy, 0);

        let mut g = PolishSync::new();
        g.remote_injured.insert(1, true);
        g.remote_injured.insert(2, false);
        g.forget_injured_body(1);
        assert!(!g.remote_injured.contains_key(&1));
        assert!(g.remote_injured.contains_key(&2));

        let mut m = Mock::new();
        g.remote_injured.insert(1, true);
        g.remote_injured.insert(2, false);
        g.remote_driveby.insert(1, Driveby::default());
        g.remote_driveby.insert(2, Driveby::default());
        g.remote_aircraft.insert(1, vec![1]);
        g.remote_damage.insert(1, vec![2]);
        g.remote_props.insert(1, vec![3]);
        g.thrown.push(Thrown {
            net: 1,
            ticket: 0,
            obj: 0x300,
            ..Thrown::default()
        });
        g.thrown.push(Thrown {
            net: 1,
            ticket: 4,
            obj: 0,
            ..Thrown::default()
        });
        g.thrown.push(Thrown {
            net: 2,
            ticket: 0,
            obj: 0x301,
            ..Thrown::default()
        });
        g.forget(&mut m, 1);
        assert_eq!(m.delete_props, vec![0x300]);
        assert_eq!(g.thrown.len(), 2);
        assert!(g.thrown[0].done && g.thrown[0].ticket == 4);
        assert_eq!(g.thrown[1].net, 2);
        assert!(!g.remote_injured.contains_key(&1));
        assert!(g.remote_injured.contains_key(&2));
        assert!(!g.remote_driveby.contains_key(&1));
        assert!(g.remote_driveby.contains_key(&2));
        assert!(g.remote_aircraft.is_empty());
        assert!(g.remote_damage.is_empty());
        assert!(g.remote_props.is_empty());
    }

    #[test]
    fn on_node_collects_blobs_and_counts() {
        let mut g = PolishSync::new();
        g.on_node(5, NODE_AIRCRAFT, &[1, 2]);
        g.on_node(5, NODE_AIRCRAFT, &[3]);
        g.on_node(6, NODE_VEH_DAMAGE, &[4]);
        g.on_node(7, NODE_PED_PROPS, &[5, 6]);
        g.on_node(8, 42, &[9]);
        assert_eq!(g.remote_aircraft[&5], vec![3]);
        assert_eq!(g.remote_damage[&6], vec![4]);
        assert_eq!(g.remote_props[&7], vec![5, 6]);
        assert_eq!(g.aircraft_rx, 2);
        assert_eq!(g.damage_rx, 1);
        assert_eq!(g.props_rx, 1);
        assert!(!g.remote_aircraft.contains_key(&8));
    }

    #[test]
    fn play_reload_ready_late_match_walking_and_unavailable() {
        const H: u32 = 0x362C_337E;
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        let rm = ready_remote(&mut m, 5);
        m.current_weapon.insert(0x40, Some(H));
        m.weapon_exists.insert(H);
        let pkt = hash_packet(H);
        assert!(g.play_reload(&mut m, 5, &rm, &pkt, 100));
        assert_eq!(m.reload_calls, vec![(0x40, H)]);
        assert_eq!(m.weapon_read_calls, vec![0x40]);
        assert_eq!(
            m.logs,
            vec![format!(
                "reload: player 5: native=submitted event=0x{:08X} held=0x{:08X} late=100ms",
                H, H
            )]
        );
        assert_eq!(g.reloads_rx, 1);
        assert_eq!(g.errors, 0);

        assert!(!g.play_reload(&mut m, 5, &rm, &pkt, 501));
        assert_eq!(g.reloads_rx, 2);
        assert_eq!(m.reload_calls.len(), 1);
        assert_eq!(
            m.logs.last().unwrap(),
            &format!(
                "reload: player 5: native=skipped event=0x{:08X} held=0x{:08X} late=501ms",
                H, 0
            )
        );
        assert!(!g.play_reload(&mut m, 5, &rm, &pkt, -1));
        assert_eq!(g.reloads_rx, 3);

        let mut dead_rm = rm.clone();
        dead_rm.dead = true;
        let before = m.weapon_read_calls.len();
        assert!(!g.play_reload(&mut m, 5, &dead_rm, &pkt, 10));
        assert_eq!(m.weapon_read_calls.len(), before);
        assert_eq!(g.errors, 0);

        let mut walk_rm = rm.clone();
        walk_rm.aim_on = true;
        walk_rm.aim_walking = true;
        assert!(!g.play_reload(&mut m, 5, &walk_rm, &pkt, 10));
        assert_eq!(g.errors, 0);
        assert!(m
            .logs
            .last()
            .unwrap()
            .contains("native=skipped (walking)"));

        m.reload_ok = false;
        let calls = m.reload_calls.len();
        assert!(!g.play_reload(&mut m, 5, &rm, &pkt, 10));
        assert_eq!(m.reload_calls.len(), calls + 1);
        assert_eq!(g.errors, 1);
        assert!(m.logs.last().unwrap().contains("native=unavailable"));

        m.reload_ok = true;
        assert!(!g.play_reload(&mut m, 5, &rm, &[0; 7], 10));
        assert_eq!(
            m.logs.last().unwrap(),
            "reload: player 5: native=skipped event=0x00000000 held=0x00000000 late=10ms"
        );
        assert_eq!(g.reloads_rx, 7);
        let calls = m.reload_calls.len();
        assert!(!g.play_reload(&mut m, 5, &rm, &[0; 8], 10));
        assert_eq!(m.reload_calls.len(), calls);
    }

    #[test]
    fn play_reload_canonical_mapping_walking_override_and_log_rate() {
        const RAW: u32 = 0x1111_1111;
        const HELD_INFO: u32 = 0x2222_2222;
        const ITEM: u32 = 0x3333_3333;
        const HANDS: u32 = 0x5595_784F;
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        let rm = ready_remote(&mut m, 9);
        m.ped_ids.insert(0x40, 7);
        m.inventory.insert(7, 0x999);
        m.current_weapon.insert(0x40, Some(HELD_INFO));
        m.item_info.insert((0x999, RAW), ITEM);
        m.weapon_exists.insert(HELD_INFO);
        let pkt = hash_packet(RAW);
        assert!(!g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(m.reload_calls.len(), 0);
        assert_eq!(
            m.logs.last().unwrap(),
            &format!(
                "reload: player 9: native=skipped event=0x{:08X} held=0x{:08X} late=10ms",
                RAW, HELD_INFO
            )
        );

        m.item_info.insert((0x999, HELD_INFO), ITEM);
        m.weapon_exists.remove(&HELD_INFO);
        assert!(g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(m.reload_calls.last(), Some(&(0x40, ITEM)));
        assert_eq!(
            m.logs.last().unwrap(),
            &format!(
                "reload: player 9: native=submitted event=0x{:08X} held=0x{:08X} late=10ms",
                RAW, ITEM
            )
        );

        m.wsync_on = false;
        let calls = m.reload_calls.len();
        assert!(!g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(m.reload_calls.len(), calls);
        m.wsync_on = true;

        let hands = hash_packet(HANDS);
        let reads = m.weapon_read_calls.len();
        assert!(!g.play_reload(&mut m, 9, &rm, &hands, 10));
        assert_eq!(m.weapon_read_calls.len(), reads);

        let mut aim_stand = rm.clone();
        aim_stand.aim_on = true;
        aim_stand.aim_walking = false;
        aim_stand.follow_standing = false;
        assert!(g.play_reload(&mut m, 9, &aim_stand, &pkt, 10));

        let mut g = PolishSync::new();
        let mut m = Mock::new();
        let rm = ready_remote(&mut m, 9);
        m.weapon_exists.insert(RAW);
        m.current_weapon.insert(0x40, Some(RAW));
        let pkt = hash_packet(RAW);
        g.reloads_rx = 15;
        assert!(g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(g.reloads_rx, 16);
        assert_eq!(m.logs.len(), 1);
        assert!(g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(g.reloads_rx, 17);
        assert_eq!(m.logs.len(), 1);
        g.reloads_rx = 31;
        assert!(g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(g.reloads_rx, 32);
        assert_eq!(m.logs.len(), 2);
        assert!(g.play_reload(&mut m, 9, &rm, &pkt, 10));
        assert_eq!(m.logs.len(), 2);
    }

    #[test]
    fn chute_and_injured_remote_latch_and_log_once() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        assert!(g.chute(&mut m, 0x50, 1));
        assert!(g.chute(&mut m, 0x50, 2));
        assert_eq!(m.chute_calls, vec![(0x50, 1), (0x50, 2)]);
        assert_eq!(g.chute_rx, 2);
        m.chute_ok = false;
        assert!(!g.chute(&mut m, 0x50, 1));
        assert_eq!(g.chute_rx, 2);
        assert_eq!(g.errors, 1);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        g.injured_remote(&mut m, 1, 0x60, true);
        assert!(m.loco_calls.is_empty());
        assert!(g.remote_injured.is_empty());

        m.exists.insert(0x60, true);
        g.injured_remote(&mut m, 1, 0x60, false);
        assert_eq!(g.remote_injured[&1], false);
        assert!(m.loco_calls.is_empty());

        g.injured_remote(&mut m, 1, 0x60, true);
        assert_eq!(m.loco_calls, vec![(0x60, true)]);
        assert_eq!(g.injured_rx, 1);
        assert_eq!(g.remote_injured[&1], true);

        g.injured_remote(&mut m, 1, 0x60, true);
        assert_eq!(m.loco_calls.len(), 1);

        g.injured_remote(&mut m, 1, 0x60, false);
        assert_eq!(m.loco_calls, vec![(0x60, true), (0x60, false)]);
        assert_eq!(g.injured_rx, 1);
        assert_eq!(g.remote_injured[&1], false);

        g.injured_remote(&mut m, 2, 0x60, false);
        assert_eq!(g.remote_injured[&2], false);
        assert_eq!(m.loco_calls.len(), 2);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x60, true);
        m.loco_ok = false;
        g.injured_remote(&mut m, 3, 0x60, true);
        assert!(g.injured_broken);
        assert_eq!(g.errors, 1);
        assert_eq!(g.remote_injured[&3], true);
        assert_eq!(
            m.logs,
            vec!["polish: injured walk off: _FAKE_SET_PED_LOCO_INJURED faulted (guarded)"]
        );
        g.injured_remote(&mut m, 4, 0x60, true);
        g.injured_remote(&mut m, 3, 0x60, false);
        assert_eq!(m.loco_calls, vec![(0x60, true)]);
        assert_eq!(m.logs.len(), 1);
        assert!(!g.remote_injured.contains_key(&4));
    }

    #[test]
    fn driveby_remote_apply_move_drift_clear_and_refusals() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        g.driveby_remote(&mut m, 7, 0x70, true, [1.0, 2.0, 3.0], 100);
        assert!(g.remote_driveby.is_empty());
        assert!(m.drive_by_calls.is_empty());

        m.exists.insert(0x70, true);
        m.current_weapon.insert(0x70, Some(0x1234));
        g.driveby_remote(&mut m, 7, 0x70, true, [1.0, 2.0, 3.0], 100);
        assert_eq!(m.drive_by_calls, vec![(0x70, [1.0, 2.0, 3.0])]);
        assert_eq!(g.driveby_rx, 1);
        let d = g.remote_driveby[&7].clone();
        assert!(d.on);
        assert_eq!(d.at, [1.0, 2.0, 3.0]);
        assert_eq!(d.since, 100);
        assert_eq!(d.checked, 0);
        assert_eq!(
            m.logs,
            vec!["polish: driveby: player 7 aims from its seat: its copy leans out (TASK_DRIVE_BY at 1.0 2.0 3.0, weapon in hand 0x1234)"]
        );
        assert_eq!(g.driveby_lines, 1);

        g.driveby_remote(&mut m, 7, 0x70, true, [1.1, 2.1, 3.1], 500);
        assert_eq!(m.drive_by_calls.len(), 1);
        assert_eq!(g.driveby_rx, 1);

        g.driveby_remote(&mut m, 7, 0x70, true, [5.0, 2.0, 3.0], 600);
        assert_eq!(m.drive_by_calls.len(), 2);
        assert_eq!(m.drive_by_calls[1], (0x70, [5.0, 2.0, 3.0]));
        assert_eq!(g.driveby_rx, 1);
        assert_eq!(g.remote_driveby[&7].since, 600);
        assert_eq!(g.remote_driveby[&7].at, [5.0, 2.0, 3.0]);
        assert_eq!(m.logs.len(), 1);

        g.driveby_remote(&mut m, 7, 0x70, false, [5.0, 2.0, 3.0], 700);
        assert_eq!(m.clear_calls, vec![0x70]);
        assert!(!g.remote_driveby[&7].on);
        assert_eq!(g.errors, 0);
        let calls = m.drive_by_calls.len();
        g.driveby_remote(&mut m, 7, 0x70, false, [5.0, 2.0, 3.0], 800);
        assert_eq!(m.clear_calls.len(), 1);
        assert_eq!(m.drive_by_calls.len(), calls);

        g.driveby_remote(&mut m, 7, 0x70, true, [10.0, 20.0, 30.0], 1000);
        assert_eq!(g.driveby_rx, 2);
        assert_eq!(m.drive_by_calls.len(), calls + 1);
        assert_eq!(
            m.logs.last().unwrap(),
            "polish: driveby: player 7 aims from its seat: its copy leans out (TASK_DRIVE_BY at 10.0 20.0 30.0, weapon in hand 0x1234)"
        );
        assert_eq!(g.driveby_lines, 2);

        m.driveby_reading.insert(0x70, Some(false));
        let calls = m.drive_by_calls.len();
        g.driveby_remote(&mut m, 7, 0x70, true, [10.0, 20.0, 30.0], 2100);
        assert_eq!(m.driveby_read_calls.len(), 1);
        assert_eq!(g.remote_driveby[&7].checked, 2100);
        assert_eq!(g.remote_driveby[&7].drops, 1);
        assert_eq!(m.drive_by_calls.len(), calls + 1);
        assert_eq!(
            m.logs.last().unwrap(),
            "polish: driveby: player 7's copy is not doing a drive-by 1 s after TASK_DRIVE_BY (weapon in hand 0x1234): given again"
        );
        assert_eq!(m.logs.len(), 3);
        assert_eq!(g.remote_driveby[&7].since, 2100);
        assert_eq!(g.driveby_lines, 3);

        g.driveby_remote(&mut m, 7, 0x70, true, [10.0, 20.0, 30.0], 2200);
        assert_eq!(m.driveby_read_calls.len(), 1);
        assert_eq!(m.drive_by_calls.len(), calls + 1);

        for (t, expect) in [(3200u64, 2), (4300, 3)] {
            g.driveby_remote(&mut m, 7, 0x70, true, [10.0, 20.0, 30.0], t);
            assert_eq!(g.remote_driveby[&7].drops, expect);
            assert_eq!(g.remote_driveby[&7].since, t);
            assert_eq!(g.driveby_lines, 2 + expect);
        }
        assert_eq!(m.logs.len(), 5);
        g.driveby_remote(&mut m, 7, 0x70, true, [10.0, 20.0, 30.0], 5400);
        assert_eq!(g.remote_driveby[&7].drops, 4);
        assert_eq!(g.driveby_lines, 5);
        assert_eq!(m.logs.len(), 5);
    }

    #[test]
    fn driveby_remote_reading_fault_refusals_and_line_cap() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x70, true);
        g.remote_driveby.insert(
            7,
            Driveby {
                on: true,
                at: [1.0, 1.0, 1.0],
                since: 100,
                checked: 0,
                drops: 0,
            },
        );
        m.driveby_reading.insert(0x70, None);
        g.driveby_remote(&mut m, 7, 0x70, true, [1.0, 1.0, 1.0], 1200);
        assert_eq!(g.remote_driveby[&7].checked, 1200);
        assert_eq!(g.remote_driveby[&7].drops, 0);
        assert!(m.drive_by_calls.is_empty());
        assert!(m.logs.is_empty());

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x70, true);
        g.remote_driveby.insert(
            7,
            Driveby {
                on: true,
                at: [1.0, 1.0, 1.0],
                since: 100,
                checked: 0,
                drops: 0,
            },
        );
        m.drive_by_ok = false;
        g.driveby_remote(&mut m, 7, 0x70, true, [9.0, 1.0, 1.0], 500);
        assert_eq!(g.errors, 1);
        assert!(g.remote_driveby[&7].on);
        assert_eq!(g.remote_driveby[&7].at, [1.0, 1.0, 1.0]);
        assert_eq!(g.driveby_rx, 0);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x70, true);
        g.remote_driveby.insert(
            7,
            Driveby {
                on: true,
                at: [0.0; 3],
                since: 0,
                checked: 0,
                drops: 0,
            },
        );
        m.clear_ok = false;
        g.driveby_remote(&mut m, 7, 0x70, false, [0.0; 3], 10);
        assert_eq!(g.errors, 1);
        assert!(!g.remote_driveby[&7].on);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x70, true);
        g.driveby_lines = 40;
        g.driveby_remote(&mut m, 7, 0x70, true, [1.0, 2.0, 3.0], 100);
        assert_eq!(g.driveby_rx, 1);
        assert!(m.logs.is_empty());
        assert_eq!(g.driveby_lines, 40);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x70, true);
        g.remote_driveby.insert(
            7,
            Driveby {
                on: true,
                at: [1.0, 1.0, 1.0],
                since: 100,
                checked: 500,
                drops: 0,
            },
        );
        m.driveby_reading.insert(0x70, Some(true));
        g.driveby_remote(&mut m, 7, 0x70, true, [1.0, 1.0, 1.0], 600);
        assert_eq!(g.remote_driveby[&7].checked, 500);
        assert_eq!(m.driveby_read_calls.len(), 0);
        g.driveby_remote(&mut m, 7, 0x70, true, [1.0, 1.0, 1.0], 1200);
        assert_eq!(g.remote_driveby[&7].checked, 1200);
        assert_eq!(g.remote_driveby[&7].drops, 0);
        assert!(m.drive_by_calls.is_empty());
    }

    #[test]
    fn copies_keep_no_projectiles_removes_releases_and_logs() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        let mut unspawned = remote(1, 0x11);
        unspawned.spawned = false;
        let mut other_kind = remote(2, 0x21);
        other_kind.kind = 4;
        let mut invalid = remote(3, 0x31);
        invalid.spawned = true;
        m.valid.insert(0x31, false);
        let player4 = remote(4, 0x40);
        let mut ped5 = remote(5, 0x50);
        ped5.kind = ENTITY_PED;
        let player6 = remote(6, 0x60);
        m.remotes_list = vec![
            (1, unspawned),
            (2, other_kind),
            (3, invalid),
            (4, player4),
            (5, ped5),
            (6, player6),
        ];
        m.launched.insert(0x40, Some(0));
        m.launched.insert(0x50, Some(0xE1));
        m.model_keys.insert(0xE1, 0xAAAA);
        m.launched.insert(0x60, Some(0xE2));
        m.model_keys.insert(0xE2, 0xBBBB);
        g.thrown.push(Thrown {
            net: 5,
            f: throwsync::Flight {
                start: 1000,
                wait: 900,
                ..throwsync::Flight::default()
            },
            ..Thrown::default()
        });
        g.thrown.push(Thrown {
            net: 6,
            f: throwsync::Flight {
                start: 1000,
                wait: 900,
                ..throwsync::Flight::default()
            },
            ..Thrown::default()
        });
        g.copies_keep_no_projectiles(&mut m, 1500);
        assert_eq!(m.delete_calls, vec![0xE1, 0xE2]);
        assert_eq!(g.copy_launches, 2);
        assert_eq!(g.thrown[0].f.wait, 500);
        assert_eq!(g.thrown[1].f.wait, 500);
        assert_eq!(
            m.logs,
            vec![
                "throw: person 5's copy launched a projectile of its own (model 0x000000000000AAAA): removed, it would go off here (1 so far)",
                "throw: player 6's copy launched a projectile of its own (model 0x000000000000BBBB): removed, it would go off here (2 so far)",
            ]
        );
        assert_eq!(m.launched_calls, vec![0x40, 0x50, 0x60]);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.remotes_list = vec![(7, remote(7, 0x70))];
        m.launched.insert(0x70, None);
        g.copies_keep_no_projectiles(&mut m, 10);
        assert!(g.copy_guard_broken);
        assert_eq!(
            m.logs,
            vec!["throw: _GET_PROJECTILE_LAUNCHED_BY_PED faulted on a copy: copies' projectiles are not looked for this session"]
        );
        let calls = m.launched_calls.len();
        g.copies_keep_no_projectiles(&mut m, 20);
        assert_eq!(m.launched_calls.len(), calls);
        assert_eq!(m.delete_calls.len(), 0);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.remotes_list = vec![(8, remote(8, 0x80))];
        m.launched.insert(0x80, Some(0xE8));
        m.model_keys.insert(0xE8, 0xCCCC);
        m.delete_ok = false;
        g.copies_keep_no_projectiles(&mut m, 10);
        assert!(g.copy_guard_broken);
        assert_eq!(g.copy_launches, 0);
        assert_eq!(
            m.logs,
            vec!["throw: deleting a copy's projectile faulted: copies' projectiles are left this session"]
        );
        let calls = m.launched_calls.len();
        g.copies_keep_no_projectiles(&mut m, 20);
        assert_eq!(m.launched_calls.len(), calls);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.remotes_list = vec![(9, remote(9, 0x90))];
        m.launched.insert(0x90, Some(0xE9));
        m.model_keys.insert(0xE9, 0xDDDD);
        for _ in 0..9 {
            g.copies_keep_no_projectiles(&mut m, 100);
        }
        assert_eq!(g.copy_launches, 9);
        assert_eq!(m.logs.len(), 8);
        g.copies_keep_no_projectiles(&mut m, 200);
        assert_eq!(g.copy_launches, 10);
        assert_eq!(m.logs.len(), 8);
        g.copy_launches = 15;
        g.copies_keep_no_projectiles(&mut m, 300);
        assert_eq!(g.copy_launches, 16);
        assert_eq!(m.logs.len(), 9);
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-3
    }

    #[test]
    fn throw_send_measures_ours_and_sends_event() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.id = 4;
        m.shared_offset = 1000;
        m.launched.insert(ME, Some(0));
        g.throw_send(&mut m, ME, 100);
        assert_eq!(g.last_launched, 0);
        assert!(m.items.is_empty());
        assert!(!g.measure.on);

        m.launched.insert(ME, Some(0x500));
        m.exists.insert(0x500, true);
        m.coords.insert(0x500, [1.0, 2.0, 3.0]);
        m.speed_vec.insert(0x500, [4.0, 5.0, 6.0]);
        m.model_keys.insert(0x500, 0xABC);
        m.current_weapon.insert(ME, Some(0x100));
        g.throw_send(&mut m, ME, 200);
        assert!(g.measure.on);
        assert_eq!(g.measured, 0x500);
        assert_eq!(g.last_launched, 0x500);
        assert_eq!(g.measure.at, 200);
        assert_eq!(
            g.measure.l,
            throwsync::Launch {
                weapon: 0x100,
                pos: [1.0, 2.0, 3.0],
                vel: [4.0, 5.0, 6.0],
                model: 0xABC,
                az: 0.0,
            }
        );
        assert_eq!(m.launched_calls, vec![ME, ME]);

        let reads = m.launched_calls.len();
        g.throw_send(&mut m, ME, 210);
        assert_eq!(m.launched_calls.len(), reads);
        assert!(m.items.is_empty());

        m.speed_vec.insert(0x500, [4.0, 5.0, 3.0]);
        g.throw_send(&mut m, ME, 350);
        assert!(!g.measure.on);
        assert_eq!(g.measured, 0);
        assert_eq!(g.proj_tx, 1);
        assert_eq!(m.items.len(), 1);
        let item = &m.items[0];
        assert_eq!(item.kind, ITEM_EVENT);
        assert_eq!(item.net, 4);
        assert_eq!(item.event, EVENT_PROJECTILE);
        assert_eq!(item.t, 1200);
        let l = throwsync::decode(&item.data).unwrap();
        assert_eq!(l.weapon, 0x100);
        assert_eq!(l.pos, [1.0, 2.0, 3.0]);
        assert_eq!(l.vel, [4.0, 5.0, 6.0]);
        assert_eq!(l.model, 0xABC);
        assert_eq!(l.az, -20.0);
        assert_eq!(
            m.logs,
            vec!["throw: ours sent: weapon 0x00000100, model 0x0000000000000ABC, from 1.0 2.0 3.0 at 4.0 5.0 6.0 m/s, fall -20.0 m/s2 (1 so far)"]
        );
        assert_eq!(m.shared_calls, vec![200]);
        assert!(item.data.len() <= K_MAX_DATA);

        m.launched.insert(ME, Some(0x501));
        m.exists.insert(0x501, true);
        m.coords.insert(0x501, [7.0, 8.0, 9.0]);
        m.speed_vec.insert(0x501, [4.0, 5.0, 6.0]);
        m.model_keys.insert(0x501, 0xDEF);
        m.current_weapon.insert(ME, Some(0x200));
        g.throw_send(&mut m, ME, 900);
        assert!(g.measure.on);
        assert_eq!(g.measured, 0x501);
        m.exists.insert(0x501, false);
        g.throw_send(&mut m, ME, 1050);
        assert_eq!(g.proj_tx, 2);
        let l = throwsync::decode(&m.items[1].data).unwrap();
        assert_eq!(l.az, 0.0);
        assert_eq!(l.vel, [4.0, 5.0, 6.0]);
        assert_eq!(m.items[1].t, 1900);
        assert_eq!(
            m.logs.last().unwrap(),
            "throw: ours sent: weapon 0x00000200, model 0x0000000000000DEF, from 7.0 8.0 9.0 at 4.0 5.0 6.0 m/s, fall 0.0 m/s2 (gone in 150 ms) (2 so far)"
        );
    }

    #[test]
    fn throw_send_detection_gates_model_zero_and_broken() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.launched.insert(ME, Some(0x500));
        m.exists.insert(0x500, true);
        g.throw_send(&mut m, ME, 0);
        assert_eq!(g.last_launched, 0x500);
        assert!(!g.measure.on);
        assert_eq!(m.launched_calls.len(), 1);
        g.throw_send(&mut m, ME, 10);
        assert_eq!(m.launched_calls.len(), 2);
        assert_eq!(g.last_launched, 0x500);

        m.launched.insert(ME, Some(0x503));
        m.exists.insert(0x503, false);
        g.throw_send(&mut m, ME, 20);
        assert_eq!(g.last_launched, 0x500);
        assert_eq!(m.launched_calls.len(), 3);

        m.launched.insert(ME, Some(0x504));
        m.exists.insert(0x504, true);
        m.coords.insert(0x504, [1.0, 1.0, 1.0]);
        m.speed_fault.insert(0x504);
        g.throw_send(&mut m, ME, 100);
        assert_eq!(g.last_launched, 0x504);
        assert!(!g.measure.on);
        assert!(m.logs.is_empty());
        let reads = m.launched_calls.len();
        g.throw_send(&mut m, ME, 150);
        assert_eq!(m.launched_calls.len(), reads + 1);

        m.launched.insert(ME, Some(0x505));
        m.exists.insert(0x505, true);
        g.throw_send(&mut m, ME, 200);
        assert_eq!(g.last_launched, 0x505);
        assert!(!g.measure.on);

        m.launched.insert(ME, Some(0x506));
        m.exists.insert(0x506, true);
        m.coords.insert(0x506, [1.0, 1.0, 1.0]);
        m.speed_vec.insert(0x506, [1.0, 0.0, 0.0]);
        m.model_keys.insert(0x506, 0);
        g.throw_send(&mut m, ME, 300);
        assert_eq!(g.last_launched, 0x506);
        assert!(!g.measure.on);
        assert!(g.no_model_said);
        assert_eq!(
            m.logs,
            vec!["throw: a projectile of ours with no model read: not sent"]
        );
        m.launched.insert(ME, Some(0x507));
        m.exists.insert(0x507, true);
        m.coords.insert(0x507, [1.0, 1.0, 1.0]);
        m.speed_vec.insert(0x507, [1.0, 0.0, 0.0]);
        g.throw_send(&mut m, ME, 400);
        assert_eq!(m.logs.len(), 1);

        m.launched.insert(ME, Some(0x508));
        m.exists.insert(0x508, true);
        m.coords.insert(0x508, [2.0, 3.0, 4.0]);
        m.speed_vec.insert(0x508, [5.0, 6.0, 7.0]);
        m.model_keys.insert(0x508, 0xABC);
        m.current_weapon.insert(ME, Some(0x1234));
        g.throw_send(&mut m, ME, 500);
        assert!(g.measure.on);
        assert_eq!(g.measured, 0x508);
        assert_eq!(g.last_launched, 0x508);
        assert_eq!(g.measure.l.weapon, 0x1234);
        assert_eq!(g.measure.l.model, 0xABC);

        let mut g = PolishSync::new();
        let mut m = Mock::new();
        m.launched.insert(ME, None);
        g.throw_send(&mut m, ME, 600);
        assert!(g.launch_broken);
        assert_eq!(
            m.logs.last().unwrap(),
            "throw: _GET_PROJECTILE_LAUNCHED_BY_PED faulted: our throws are not sent this session"
        );
        let calls = m.launched_calls.len();
        g.throw_send(&mut m, ME, 700);
        assert_eq!(m.launched_calls.len(), calls);
    }

    #[test]
    fn on_event_projectile_validates_aim_wait_and_ticket_gates() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        g.on_event(&mut m, 5, 8, &[0u8; 40], 100);
        assert_eq!(g.proj_rx, 0);
        g.on_event(&mut m, 5, EVENT_PROJECTILE, &[0u8; 27], 100);
        assert_eq!(g.proj_rx, 0);
        g.on_event(&mut m, 5, EVENT_PROJECTILE, &[0u8; 28], 100);
        assert_eq!(g.proj_rx, 1);
        assert_eq!(g.thrown_old, 1);
        assert_eq!(g.thrown_busy, 0);

        let l = launch();
        let d = throwsync::encode(&l);
        m.ask_ticket = 0;
        g.on_event(&mut m, 5, EVENT_PROJECTILE, &d, 100);
        assert_eq!(g.proj_rx, 2);
        assert_eq!(g.thrown_busy, 1);
        assert_eq!(m.ask_calls, vec![(0x777, [10.0, 20.0, 30.0])]);
        assert!(g.thrown.is_empty());

        let mut g = PolishSync::new();
        let mut m = Mock::new();
        m.ask_ticket = 11;
        g.on_event(&mut m, 5, EVENT_PROJECTILE, &d, 100);
        assert_eq!(g.thrown.len(), 1);
        let t = &g.thrown[0];
        assert_eq!(t.net, 5);
        assert_eq!(t.f.l, l);
        assert_eq!(t.f.start, 100);
        assert_eq!(t.f.wait, 0);
        assert_eq!(t.ticket, 11);
        assert_eq!(t.obj, 0);
        assert!(t.shown && !t.done);

        for (throw_at, expect_wait) in [(500u64, 400u64), (100, 0), (2000, 0)] {
            let mut m = Mock::new();
            let mut g = PolishSync::new();
            let mut rm = remote(6, 0x60);
            rm.throw_at = throw_at;
            m.remotes_list.push((6, rm));
            m.aim_ok = true;
            g.on_event(&mut m, 6, EVENT_PROJECTILE, &d, 1000);
            assert_eq!(m.aim_calls, vec![(6, [11.0, 22.0, 32.0], 1000)]);
            assert_eq!(g.thrown[0].f.start, 1000);
            assert_eq!(g.thrown[0].f.wait, expect_wait);
        }

        for (spawned, kind, aim_ok) in [
            (false, ENTITY_PLAYER, true),
            (true, 4u8, true),
            (true, ENTITY_PLAYER, false),
        ] {
            let mut m = Mock::new();
            let mut g = PolishSync::new();
            let mut rm = remote(6, 0x60);
            rm.spawned = spawned;
            rm.kind = kind;
            m.remotes_list.push((6, rm));
            m.aim_ok = aim_ok;
            g.on_event(&mut m, 6, EVENT_PROJECTILE, &d, 1000);
            if spawned && kind == ENTITY_PLAYER {
                assert_eq!(m.aim_calls.len(), 1);
            } else {
                assert!(m.aim_calls.is_empty());
            }
            assert_eq!(g.thrown[0].f.wait, 0);
        }

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        for i in 0..throwsync::K_MAX_FLIGHTS {
            g.thrown.push(Thrown {
                net: i as u16,
                ticket: 1,
                ..Thrown::default()
            });
        }
        g.on_event(&mut m, 9, EVENT_PROJECTILE, &d, 1000);
        assert!(m.ask_calls.is_empty());
        assert_eq!(g.thrown_busy, 1);
        assert_eq!(g.thrown.len(), throwsync::K_MAX_FLIGHTS);

        let mut g = PolishSync::new();
        let mut m = Mock::new();
        g.thrown.push(Thrown {
            net: 1,
            ticket: 1,
            done: true,
            ..Thrown::default()
        });
        g.on_event(&mut m, 9, EVENT_PROJECTILE, &d, 1000);
        assert_eq!(m.ask_calls.len(), 1);
        assert_eq!(g.thrown.len(), 2);
    }

    #[test]
    fn on_boom_ends_only_live_near_flights() {
        let mut g = PolishSync::new();
        let l = throwsync::Launch {
            pos: [0.0, 0.0, 0.0],
            vel: [0.0, 0.0, 0.0],
            model: 1,
            ..throwsync::Launch::default()
        };
        for (net, done, pos) in [
            (1u16, false, 0.0f32),
            (2, false, 100.0),
            (3, true, 0.0),
            (4, false, 5.9),
        ] {
            let mut ll = l;
            ll.pos[0] = pos;
            g.thrown.push(Thrown {
                net,
                f: throwsync::Flight {
                    l: ll,
                    start: 100,
                    ..throwsync::Flight::default()
                },
                done,
                ..Thrown::default()
            });
        }
        let mut nan = [0u8; 12];
        nan[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
        g.on_boom(&nan, 100);
        assert!(!g.thrown[0].done);
        g.on_boom(&[0u8; 11], 100);
        assert!(!g.thrown[0].done);
        g.on_boom(&[0u8; 12], 100);
        assert!(g.thrown[0].done);
        assert!(!g.thrown[1].done);
        assert!(g.thrown[2].done);
        assert!(g.thrown[3].done);
    }

    #[test]
    fn throw_step_resolves_ticket_shows_and_lands() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x900, true);
        m.ground_z = Some(0.0);
        m.prop_results.insert(11, (1, 0x900));
        g.thrown.push(Thrown {
            net: 5,
            ticket: 11,
            f: throwsync::Flight {
                l: throwsync::Launch {
                    weapon: 0x1234,
                    pos: [2.0, 3.0, 0.5],
                    vel: [1.0, 0.0, 0.0],
                    model: 0xABC,
                    az: -10.0,
                },
                start: 1000,
                wait: 0,
                ..throwsync::Flight::default()
            },
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1300);
        assert_eq!(g.thrown.len(), 1);
        assert_eq!(g.thrown[0].ticket, 0);
        assert_eq!(g.thrown[0].obj, 0x900);
        assert_eq!(g.thrown_shown, 1);
        assert_eq!(
            m.logs,
            vec!["throw: player 5's projectile shown: weapon 0x00001234, model 0x0000000000000ABC, 1.0 m/s, fall -10.0 m/s2 (1 so far)"]
        );
        assert_eq!(m.ground_calls.len(), 1);
        assert_eq!(m.ground_calls[0].0, 2.3);
        assert_eq!(m.ground_calls[0].1, 3.0);
        assert_eq!(m.ground_calls[0].2, 1.05);
        assert!(g.thrown[0].f.resting);
        assert_eq!(m.coords_calls.len(), 1);
        assert_eq!(m.coords_calls[0].0, 0x900);
        assert!(near(m.coords_calls[0].1[0], 2.3));
        assert!(near(m.coords_calls[0].1[1], 3.0));
        assert!(near(m.coords_calls[0].1[2], 0.05));
        assert!(m.rotation_calls.is_empty());
        assert!(m.visible_calls.is_empty());

        g.throw_step(&mut m, 1400);
        assert_eq!(g.thrown.len(), 1);
        assert_eq!(m.ground_calls.len(), 1);
        assert_eq!(m.coords_calls.len(), 2);
        assert!(m.rotation_calls.is_empty());

        g.throw_step(&mut m, 1300 + throwsync::K_REST_MAX_MS);
        assert_eq!(m.delete_props, vec![0x900]);
        assert!(g.thrown.is_empty());
    }

    #[test]
    fn throw_step_flying_visibility_rotation_and_expiry() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x901, true);
        m.ground_z = Some(-100.0);
        g.thrown.push(Thrown {
            obj: 0x901,
            f: throwsync::Flight {
                l: throwsync::Launch {
                    weapon: 0x1234,
                    pos: [0.0, 0.0, 10.0],
                    vel: [0.0, 1.0, 0.0],
                    model: 0xABC,
                    az: -10.0,
                },
                start: 1000,
                wait: 500,
                ..throwsync::Flight::default()
            },
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1200);
        assert_eq!(m.visible_calls, vec![(0x901, false)]);
        assert!(!g.thrown[0].shown);
        assert_eq!(m.coords_calls.last().unwrap().1, [0.0, 0.0, 10.0]);
        assert_eq!(m.rotation_calls.len(), 1);
        assert_eq!(m.rotation_calls[0].0, 0x901);
        assert_eq!(m.rotation_calls[0].2, 2);
        assert!(near(m.rotation_calls[0].1[0], 0.0));
        assert!(near(m.rotation_calls[0].1[1], 0.0));
        assert!(near(m.rotation_calls[0].1[2], 0.0));

        g.throw_step(&mut m, 1500);
        assert_eq!(m.visible_calls, vec![(0x901, false), (0x901, true)]);
        assert!(g.thrown[0].shown);
        assert_eq!(m.coords_calls.last().unwrap().1, [0.0, 0.0, 10.0]);

        g.throw_step(&mut m, 2000);
        assert_eq!(m.visible_calls.len(), 2);
        let p = m.coords_calls.last().unwrap().1;
        assert!(near(p[0], 0.0) && near(p[1], 1.0) && near(p[2], 5.0));
        let rot = m.rotation_calls.last().unwrap();
        assert!(near(rot.1[0], (-10.0f32).atan2(1.0)));
        assert!(near(rot.1[1], 0.0));
        assert!(near(rot.1[2], 0.0));
        assert_eq!(rot.2, 2);

        g.throw_step(&mut m, 1000 + throwsync::K_FLY_MAX_MS);
        assert_eq!(m.delete_props, vec![0x901]);
        assert!(g.thrown.is_empty());
    }

    #[test]
    fn throw_step_pending_refused_missing_objects_and_log_rates() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.prop_results.insert(11, (0, 0));
        let flight = throwsync::Flight {
            start: 1000,
            wait: 0,
            ..throwsync::Flight::default()
        };
        g.thrown.push(Thrown {
            net: 5,
            ticket: 11,
            f: flight.clone(),
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1200);
        assert_eq!(g.thrown.len(), 1);
        assert_eq!(g.thrown[0].ticket, 11);
        assert!(!g.thrown[0].done);
        g.throw_step(&mut m, 1000 + throwsync::K_FLY_MAX_MS);
        assert_eq!(g.thrown.len(), 1);
        assert!(g.thrown[0].done);
        assert_eq!(g.thrown[0].ticket, 11);
        assert_eq!(m.prop_result_calls, vec![11, 11]);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        for i in 0..5 {
            let ticket = 20 + i;
            m.prop_results.insert(ticket, (-1, 0));
            g.thrown.push(Thrown {
                net: 7,
                ticket,
                f: flight.clone(),
                ..Thrown::default()
            });
            g.throw_step(&mut m, 100);
            assert!(g.thrown.is_empty());
        }
        assert_eq!(g.thrown_refused, 5);
        assert_eq!(m.logs.len(), 4);
        assert!(m.delete_props.is_empty());
        assert_eq!(
            m.logs[0],
            "throw: player 7's projectile model 0x0000000000000000 could not be made here: not shown"
        );

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.prop_results.insert(30, (1, 0x950));
        g.thrown.push(Thrown {
            net: 8,
            ticket: 30,
            f: flight.clone(),
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1100);
        assert_eq!(g.thrown_shown, 1);
        assert_eq!(m.delete_props, vec![0x950]);
        assert!(g.thrown.is_empty());
        assert!(m.visible_calls.is_empty());
        assert!(m.coords_calls.is_empty());

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.prop_results.insert(31, (1, 0));
        g.thrown.push(Thrown {
            net: 8,
            ticket: 31,
            f: flight.clone(),
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1100);
        assert_eq!(g.thrown_shown, 1);
        assert_eq!(m.delete_props, vec![0]);
        assert!(g.thrown.is_empty());

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x940, true);
        m.ground_z = Some(-1000.0);
        m.prop_results.insert(40, (1, 0x940));
        g.thrown_shown = 8;
        g.thrown.push(Thrown {
            net: 8,
            ticket: 40,
            f: flight.clone(),
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1100);
        assert_eq!(g.thrown_shown, 9);
        assert_eq!(g.thrown.len(), 1);
        assert!(m.logs.is_empty());
        assert!(!g.thrown[0].done);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.exists.insert(0x941, true);
        m.ground_z = Some(-1000.0);
        m.prop_results.insert(41, (1, 0x941));
        g.thrown_shown = 15;
        g.thrown.push(Thrown {
            net: 8,
            ticket: 41,
            f: flight,
            ..Thrown::default()
        });
        g.throw_step(&mut m, 1100);
        assert_eq!(g.thrown_shown, 16);
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].ends_with("(16 so far)"));
    }

    #[test]
    fn step_gates_reload_faults_and_dead_reset() {
        const H: u32 = 0x362C_337E;
        const HANDS: u32 = 0x5595_784F;
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.id = 0x10002;
        g.step(&mut m, ME, 50);
        assert_eq!(m.launched_calls, vec![ME]);
        assert!(m.reload_read_calls.is_empty());
        assert_eq!(g.step_at, 0);
        assert_eq!(g.sum_at, 0);

        g.step(&mut m, ME, 100);
        assert_eq!(g.step_at, 100);
        assert_eq!(g.reload_source, ME);
        assert!(!g.was_reloading);
        assert_eq!(g.last_chute_state, 0);
        assert_eq!(m.reload_read_calls, vec![ME]);
        assert_eq!(m.launched_calls, vec![ME, ME]);
        assert_eq!(g.errors, 0);
        assert!(m.items.is_empty());

        g.step(&mut m, ME, 150);
        assert_eq!(g.step_at, 100);
        assert_eq!(m.reload_read_calls, vec![ME]);

        m.reloading_fault.insert(ME);
        g.step(&mut m, ME, 200);
        assert_eq!(g.step_at, 200);
        assert_eq!(g.errors, 1);
        assert!(!g.was_reloading);
        assert_eq!(m.reload_read_calls, vec![ME, ME]);

        m.reloading_fault.remove(&ME);
        m.reloading.insert(ME, true);
        m.current_weapon.insert(ME, Some(H));
        m.weapon_exists.insert(H);
        g.step(&mut m, ME, 300);
        assert_eq!(m.items.len(), 1);
        let item = &m.items[0];
        assert_eq!(item.kind, ITEM_EVENT);
        assert_eq!(item.net, 2);
        assert_eq!(item.t, 300);
        assert_eq!(item.event, EVENT_RELOAD);
        assert_eq!(item.data, (H as u64).to_le_bytes());
        assert_eq!(g.reloads_tx, 1);
        assert!(g.was_reloading);
        assert_eq!(m.weapon_read_calls, vec![ME]);

        g.step(&mut m, ME, 400);
        assert_eq!(m.items.len(), 1);
        assert_eq!(g.reloads_tx, 1);
        assert_eq!(m.weapon_read_calls.len(), 1);
        assert!(g.was_reloading);

        m.reloading.insert(ME, false);
        g.step(&mut m, ME, 500);
        assert!(!g.was_reloading);

        m.reloading.insert(ME, true);
        m.current_weapon.insert(ME, None);
        g.step(&mut m, ME, 600);
        assert!(g.was_reloading);
        assert_eq!(m.items.len(), 1);
        assert_eq!(g.reloads_tx, 1);
        assert_eq!(m.weapon_read_calls.len(), 2);

        m.reloading.insert(ME, false);
        g.step(&mut m, ME, 700);
        assert!(!g.was_reloading);
        m.reloading.insert(ME, true);
        m.current_weapon.insert(ME, Some(HANDS));
        g.step(&mut m, ME, 800);
        assert!(g.was_reloading);
        assert_eq!(m.items.len(), 1);
        assert_eq!(g.reloads_tx, 1);
        assert_eq!(m.weapon_read_calls.len(), 3);

        m.reloading.insert(ME, false);
        m.dead.insert(ME, true);
        m.health.insert(ME, 5);
        g.was_reloading = true;
        g.reload_source = 0x55;
        let reads = m.reload_read_calls.len();
        g.step(&mut m, ME, 900);
        assert!(!g.was_reloading);
        assert_eq!(g.reload_source, ME);
        assert_eq!(m.reload_read_calls.len(), reads);
        assert!(!g.was_injured);
        assert_eq!(m.items.len(), 1);

        g.was_reloading = true;
        g.step(&mut m, ME, 1000);
        assert!(!g.was_reloading);
        assert_eq!(m.reload_read_calls.len(), reads);
    }

    #[test]
    fn step_canonical_mapping_and_source_change_rearms() {
        const RAW: u32 = 0x1111_1111;
        const ITEM: u32 = 0x3333_3333;
        const HANDS: u32 = 0x5595_784F;
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.id = 5;
        m.ped_ids.insert(ME, 42);
        m.inventory.insert(42, 0x777);
        m.current_weapon.insert(ME, Some(RAW));
        m.item_info.insert((0x777, RAW), ITEM);
        m.reloading.insert(ME, true);
        g.step(&mut m, ME, 100);
        assert_eq!(m.items.len(), 1);
        let item = &m.items[0];
        assert_eq!(item.kind, ITEM_EVENT);
        assert_eq!(item.net, 5);
        assert_eq!(item.t, 100);
        assert_eq!(item.event, EVENT_RELOAD);
        assert_eq!(item.data, (ITEM as u64).to_le_bytes());
        assert_eq!(g.reloads_tx, 1);
        assert!(g.was_reloading);
        assert_eq!(m.weapon_read_calls, vec![ME]);

        g.step(&mut m, ME, 200);
        assert_eq!(m.items.len(), 1);
        assert_eq!(g.reloads_tx, 1);
        assert_eq!(m.weapon_read_calls, vec![ME]);

        g.reload_source = 0x77;
        g.step(&mut m, ME, 300);
        assert_eq!(m.items.len(), 2);
        assert_eq!(m.items[1].t, 300);
        assert_eq!(m.items[1].data, (ITEM as u64).to_le_bytes());
        assert_eq!(g.reloads_tx, 2);
        assert!(g.was_reloading);
        assert_eq!(m.weapon_read_calls, vec![ME, ME]);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.ped_ids.insert(ME, 42);
        m.inventory.insert(42, 0x777);
        m.current_weapon.insert(ME, Some(RAW));
        m.item_info.insert((0x777, RAW), HANDS);
        m.reloading.insert(ME, true);
        g.step(&mut m, ME, 100);
        assert!(m.items.is_empty());
        assert_eq!(g.reloads_tx, 0);
        assert!(g.was_reloading);
    }

    #[test]
    fn step_summary_logs_at_60s_with_nonzero_counters() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        g.reloads_tx = 2;
        g.reloads_rx = 3;
        g.driveby_count = 4;
        g.driveby_rx = 5;
        g.chute_tx = 6;
        g.chute_rx = 7;
        g.proj_tx = 8;
        g.proj_rx = 9;
        g.thrown_shown = 10;
        g.thrown_old = 11;
        g.thrown_busy = 12;
        g.thrown_refused = 13;
        g.copy_launches = 14;
        g.injured_count = 15;
        g.injured_rx = 16;
        g.aircraft_rx = 17;
        g.damage_rx = 18;
        g.props_rx = 19;
        g.errors = 20;
        g.sum_at = 1000;
        g.step(&mut m, ME, 61000);
        assert_eq!(g.sum_at, 61000);
        assert_eq!(
            m.logs,
            vec!["polish: reload 2/3, driveby 4/5, chute 6/7, proj 8/9 (shown 10, older 11, not shown 25, copies' own removed 14), injured 15/16, air 17, dmg 18, props 19, err 20"]
        );
        g.step(&mut m, ME, 120999);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(g.sum_at, 61000);
        g.step(&mut m, ME, 121000);
        assert_eq!(g.sum_at, 121000);
        assert_eq!(m.logs.len(), 2);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        g.sum_at = 1000;
        g.step(&mut m, ME, 61000);
        assert!(m.logs.is_empty());
        assert_eq!(g.sum_at, 61000);

        let mut m = Mock::new();
        let mut g = PolishSync::new();
        g.reloads_tx = 1;
        g.step(&mut m, ME, 60000);
        assert!(m.logs.is_empty());
        assert_eq!(g.sum_at, 60000);
        g.step(&mut m, ME, 120000);
        assert_eq!(m.logs.len(), 1);
        assert!(m.logs[0].starts_with("polish: reload 1/"));
        assert_eq!(g.sum_at, 120000);
    }

    #[test]
    fn step_health_driveby_chute_norm_and_faults() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.driveby_reading.insert(ME, Some(true));
        m.health.insert(ME, 59);
        m.chute_read.insert(ME, Some((3, false)));
        g.step(&mut m, ME, 100);
        assert_eq!(g.driveby_count, 1);
        assert!(g.was_driveby);
        assert_eq!(g.injured_count, 1);
        assert!(g.was_injured);
        assert_eq!(g.last_chute_state, 2);
        assert_eq!(g.chute_tx, 1);
        assert!(g.is_chuting() && g.chute_open());
        assert_eq!(g.errors, 0);

        m.health.insert(ME, 60);
        m.chute_read.insert(ME, Some((1, false)));
        g.step(&mut m, ME, 200);
        assert_eq!(g.driveby_count, 1);
        assert!(!g.was_injured);
        assert_eq!(g.injured_count, 1);
        assert_eq!(g.last_chute_state, 2);
        assert_eq!(g.chute_tx, 1);

        m.health.insert(ME, 0);
        m.chute_read.insert(ME, Some((0, true)));
        m.driveby_reading.insert(ME, None);
        g.step(&mut m, ME, 300);
        assert_eq!(g.errors, 1);
        assert!(!g.was_driveby);
        assert_eq!(g.driveby_count, 1);
        assert!(!g.was_injured);
        assert_eq!(g.last_chute_state, 1);
        assert_eq!(g.chute_tx, 2);
        assert!(g.is_chuting() && !g.chute_open());

        m.driveby_reading.insert(ME, Some(true));
        m.health.insert(ME, 29);
        m.max_health.insert(ME, 100);
        m.chute_read.insert(ME, Some((1, false)));
        g.step(&mut m, ME, 400);
        assert_eq!(g.driveby_count, 2);
        assert!(g.was_driveby);
        assert_eq!(g.injured_count, 2);
        assert!(g.was_injured);
        assert_eq!(g.last_chute_state, 2);
        assert_eq!(g.chute_tx, 3);
        assert_eq!(g.errors, 1);

        m.health.insert(ME, 30);
        m.chute_read.insert(ME, None);
        g.step(&mut m, ME, 500);
        assert_eq!(g.driveby_count, 2);
        assert!(!g.was_injured);
        assert_eq!(g.injured_count, 2);
        assert_eq!(g.errors, 2);
        assert_eq!(g.last_chute_state, 0);
        assert_eq!(g.chute_tx, 3);

        m.dead.insert(ME, true);
        m.health.insert(ME, 1);
        m.driveby_reading.insert(ME, Some(false));
        m.chute_read.insert(ME, Some((0, false)));
        let reads = m.reload_read_calls.len();
        g.step(&mut m, ME, 600);
        assert!(!g.was_driveby);
        assert!(!g.was_injured);
        assert_eq!(m.reload_read_calls.len(), reads);
        assert_eq!(g.last_chute_state, 0);
        assert_eq!(g.chute_tx, 3);
        assert!(!g.is_chuting());

        m.dead.remove(&ME);
        m.health.insert(ME, 59);
        m.max_health.insert(ME, 0);
        m.driveby_reading.insert(ME, Some(true));
        m.chute_read.insert(ME, Some((-1, false)));
        g.step(&mut m, ME, 700);
        assert_eq!(g.driveby_count, 3);
        assert_eq!(g.injured_count, 3);
        assert!(g.was_injured);
        assert_eq!(g.last_chute_state, 0);
        assert_eq!(g.chute_tx, 3);

        m.health.insert(ME, 59);
        m.max_health.insert(ME, -5);
        m.driveby_reading.insert(ME, Some(false));
        m.chute_read.insert(ME, Some((0, true)));
        g.step(&mut m, ME, 800);
        assert!(!g.was_driveby);
        assert_eq!(g.injured_count, 3);
        assert!(g.was_injured);
        assert_eq!(g.last_chute_state, 1);
        assert_eq!(g.chute_tx, 4);
        assert_eq!(g.errors, 2);
    }

    #[test]
    fn step_refuses_without_id_or_local_ped() {
        let mut m = Mock::new();
        let mut g = PolishSync::new();
        m.id = -1;
        g.step(&mut m, ME, 500);
        assert_eq!(g.step_at, 0);
        assert_eq!(g.sum_at, 0);
        assert!(m.launched_calls.is_empty());
        assert!(m.reload_read_calls.is_empty());

        m.id = 1;
        m.valid.insert(ME, false);
        g.step(&mut m, ME, 500);
        assert_eq!(g.step_at, 0);
        assert_eq!(g.sum_at, 0);
        assert!(m.launched_calls.is_empty());
        assert!(m.reload_read_calls.is_empty());

        m.valid.insert(ME, true);
        g.step(&mut m, ME, 500);
        assert_eq!(g.step_at, 500);
        assert_eq!(g.reload_source, ME);
        assert_eq!(m.reload_read_calls, vec![ME]);
    }
}
