use std::collections::BTreeMap;

use crate::aim;
use crate::arm;
use crate::blast;
use crate::burst;
use crate::combat;
use crate::stun;
use crate::syncreport::{SyncCounts, K_ENTITY_PLAYER, K_MIRROR_ID, K_SHOT_SKIP_NAME, SKIP_N};
use crate::wire::{ENTITY_PED, ENTITY_VEHICLE};

pub const KIND_HELLO_COMBAT: u8 = 16;
pub const KIND_HIT: u8 = 17;
pub const KIND_HURT: u8 = 18;
pub const KIND_NPC_HIT: u8 = 28;
pub const PVP_OFF: u8 = 0;
pub const PVP_OPT_IN: u8 = 1;
pub const PVP_ON: u8 = 2;
pub const PVP_TEAMS: u8 = 3;
pub const K_CIVILIANS: u64 = 0xFFFF_FFFF_E884_F9B9;
pub const K_NO_WEAPON: u32 = 0x4C9E_F866;
pub const K_HEALTH_PART_RVA: u32 = 0x504_9640;
pub const K_DAMAGE_PART_RVA: u32 = 0x4F0_3110;
pub const K_ONLY_DAMAGED_BY_PLAYER: u64 = 0xCF6A_2BCF_B8CA_6797;
pub const K_RESPAWN_MS: u64 = 1500;
pub const K_REACT_SHOT_MS: u64 = 800;
pub const K_REACT_SHOT_M: f32 = 2.5;
pub const K_REACT_REACH_M: f32 = 2.2;
pub const K_PLAY_PAIN: u64 = 0xFC75_A313_4365_1E99;
pub const K_APPLY_FORCE: u64 = 0xCCC0_F63B_0EA1_70A2;
pub const K_DEFAULT_GUN: u32 = 0x2F82_4957;
pub const K_IS_WEAPON_A_GUN: u64 = 0x1142_46A2_8FA4_1D68;
pub const SKIP_OFF: usize = 0;
pub const SKIP_NO_COPY: usize = 1;
pub const SKIP_DEAD: usize = 2;
pub const SKIP_VEHICLE: usize = 3;
pub const SKIP_BAD: usize = 4;
pub const SKIP_TOO_SOON: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub copy_target: bool,
    pub damage_sync: bool,
    pub damage_by_me: i32,
    pub hurt_apply: i32,
    pub melee_react: i32,
    pub copy_hit_guard: bool,
    pub death_sync: bool,
    pub respawn_ms: i32,
    pub copy_health_floor: i32,
    pub melee_blame: bool,
    pub shot_sync: bool,
    pub shot_vehicle: bool,
    pub aim_extrap_ms: i32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            copy_target: true,
            damage_sync: true,
            damage_by_me: 1,
            hurt_apply: 1,
            melee_react: 1,
            copy_hit_guard: true,
            death_sync: true,
            respawn_ms: 400,
            copy_health_floor: 100,
            melee_blame: true,
            shot_sync: true,
            shot_vehicle: true,
            aim_extrap_ms: 80,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Remote {
    pub name: String,
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
    pub have_health: bool,
    pub health: i32,
    pub dead: bool,
    pub stance: u8,
    pub weapon: u64,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
    pub aim_state_on: bool,
    pub aim_ped: u64,
    pub sync: SyncCounts,
    pub frozen: bool,
    pub struck: bool,
    pub move_misses: i32,
    pub frozen_at: u64,
    pub next_spawn_try: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub hits: u32,
    pub damage: u32,
    pub hurts: u32,
    pub hurt_set: u32,
    pub no_part: u32,
    pub unheld: u32,
    pub tamed: u32,
    pub killed: u32,
    pub respawned: u32,
    pub under_min: u32,
    pub unconfirmed: u32,
    pub copy_hits_undone: u32,
    pub npc_hits: u32,
    pub npc_damage: u32,
    pub npc_no_part: u32,
    pub reacts: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BurstCounts {
    pub submitted: u32,
    pub expired: u32,
    pub overflow: u32,
    pub invalidated: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShotCounts {
    pub played: u32,
    pub skipped: u32,
}

#[derive(Debug, Clone)]
pub struct Track {
    pub ped: u64,
    pub health: combat::HealthTrack,
    pub tamed: i32,
    pub last_shot: u64,
    pub killed_ped: u64,
    pub no_part_said: bool,
    pub shot_at: [f32; 3],
    pub react: combat::HitReact,
    pub stun_fire: stun::Fire,
}

impl Default for Track {
    fn default() -> Self {
        Track {
            ped: 0,
            health: combat::HealthTrack::default(),
            tamed: -1,
            last_shot: 0,
            killed_ped: 0,
            no_part_said: false,
            shot_at: [0.0; 3],
            react: combat::HitReact::default(),
            stun_fire: stun::Fire::default(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PendingBurst {
    pub ped: u64,
    pub shots: burst::Pending,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn player_ped_id(&mut self) -> u64;
    fn ped_valid(&mut self, ped: u64) -> bool;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn entity_dead(&mut self, entity: u64) -> bool;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_health(&mut self, entity: u64) -> i32;
    fn set_entity_health(&mut self, ped: u64, health: i32, killer: u64);
    fn has_been_damaged_by(&mut self, ped: u64, by: u64) -> bool;
    fn clear_last_damage(&mut self, entity: u64);
    fn ped_id(&mut self, ped: u64) -> u32;
    fn game_base(&mut self) -> u64;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn head_text(&mut self, rva: u32) -> String;
    fn part_lookup(&mut self, rva: u32, id: u32) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn ped_ragdoll(&mut self, ped: u64) -> bool;
    fn ped_climbing(&mut self, ped: u64) -> bool;
    fn ped_swimming(&mut self, ped: u64) -> bool;
    fn set_relationship_group(&mut self, ped: u64, group: u64);
    fn set_invincible(&mut self, ped: u64, on: bool);
    fn set_can_be_damaged(&mut self, ped: u64, on: bool);
    fn set_proofs(&mut self, ped: u64);
    fn set_only_damaged_by_player(&mut self, ped: u64, on: bool);
    fn apply_damage_to_ped(&mut self, ped: u64, dmg: i32, by: u64, weapon: u32);
    fn set_entity_velocity(&mut self, entity: u64, vel: [f32; 3]);
    fn set_entity_heading(&mut self, entity: u64, heading: f32);
    fn shoot_bullet(&mut self, from: [f32; 3], to: [f32; 3], weapon: u32, ignore: u64);
    fn aim_point(&mut self) -> [f32; 3];
    fn current_weapon(&mut self, ped: u64) -> u64;
    fn weapon_sendable(&mut self, ped: u64, weapon: u64) -> u64;
    fn ped_shooting(&mut self, ped: u64) -> bool;
    fn melee_on(&mut self) -> bool;
    fn melee_now(&mut self, ped: u64) -> (bool, bool);
    fn vehicle_ped_is_using(&mut self, ped: u64) -> Option<u64>;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn play_pain(&mut self, ped: u64) -> bool;
    fn apply_force(&mut self, ped: u64, force: [f32; 3]) -> bool;
    fn armour_read(&mut self, ped: u64) -> Option<[f32; combat::K_ARMOUR_PARTS]>;
    fn armour_write(&mut self, ped: u64, parts: &[f32; combat::K_ARMOUR_PARTS], was: &[f32; combat::K_ARMOUR_PARTS]) -> bool;
    fn ped_stunned(&mut self, ped: u64) -> Option<bool>;
    fn stun_order(&mut self, ped: u64, down: bool) -> bool;
    fn is_weapon_a_gun(&mut self, weapon: u32) -> Option<bool>;
    fn delete_ped(&mut self, ped: u64);
    fn aimsync_shot(&mut self, id: u16, rm: &mut Remote, at: [f32; 3], now: u64) -> bool;
    fn aimsync_muzzle(&mut self, ped: u64, copy: [f32; 3], at: [f32; 3], hand: &mut [f32; 3], gun: &mut u64) -> bool;
    fn npc_damage_on(&mut self) -> bool;
    fn aim_every_ms(&mut self) -> f64;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: String);
}

pub struct CombatSync {
    pub cfg: Config,
    pub srv: bool,
    pub rule: u8,
    pub said: bool,
    pub lookups: i32,
    pub base: u64,
    pub tracks: BTreeMap<u16, Track>,
    pub blame: combat::Blame,
    pub hurt: combat::HurtCheck,
    pub hurt_since_guard: i32,
    pub n: Counts,
    pub npc_hit_at: BTreeMap<u16, u64>,
    pub death_said: bool,
    pub armour_broken: bool,
    pub armour_said: u32,
    pub stun: stun::Down,
    pub stun_ped: u64,
    pub stun_broken: bool,
    pub blast: blast::Down,
    pub blast_ped: u64,
    pub blasts: blast::Blasts,
    pub bursts: BTreeMap<u16, PendingBurst>,
    pub burst_counts: BurstCounts,
    pub shots: ShotCounts,
    pub react_said: bool,
    pub guard_last_hp: i32,
    pub guard_last_me: u64,
    pub shot_said: bool,
    pub pain: i32,
    pub push: i32,
    pub react_pain: i32,
    pub react_push: i32,
    pub stun_told: u32,
}

impl Default for CombatSync {
    fn default() -> Self {
        CombatSync::new()
    }
}

impl CombatSync {
    pub fn new() -> Self {
        CombatSync {
            cfg: Config::default(),
            srv: false,
            rule: PVP_OFF,
            said: false,
            lookups: -1,
            base: 0,
            tracks: BTreeMap::new(),
            blame: combat::Blame::default(),
            hurt: combat::HurtCheck::default(),
            hurt_since_guard: 0,
            n: Counts::default(),
            npc_hit_at: BTreeMap::new(),
            death_said: false,
            armour_broken: false,
            armour_said: 0,
            stun: stun::Down::default(),
            stun_ped: 0,
            stun_broken: false,
            blast: blast::Down::default(),
            blast_ped: 0,
            blasts: blast::Blasts::default(),
            bursts: BTreeMap::new(),
            burst_counts: BurstCounts::default(),
            shots: ShotCounts::default(),
            react_said: false,
            guard_last_hp: -1,
            guard_last_me: 0,
            shot_said: false,
            pain: -1,
            push: -1,
            react_pain: -1,
            react_push: -1,
            stun_told: 0,
        }
    }

    pub fn pvp_on(&self) -> bool {
        self.srv && self.rule != PVP_OFF
    }

    pub fn rule_name(r: u8) -> &'static str {
        match r {
            PVP_OFF => "off",
            PVP_OPT_IN => "opt-in",
            PVP_ON => "on",
            PVP_TEAMS => "teams",
            _ => "?",
        }
    }

    pub fn often(n: u32) -> bool {
        n <= 8 || (n & (n - 1)) == 0
    }

    fn set_health<H: Host>(host: &mut H, ped: u64, h: i32, killer: u64) {
        host.set_entity_health(ped, h.max(0), killer);
    }

    fn lookups_ok<H: Host>(&mut self, host: &mut H) -> bool {
        if self.lookups >= 0 {
            return self.lookups == 1;
        }
        self.base = host.game_base();
        if self.base == 0 {
            self.lookups = 0;
            host.log("combat: no game image: copies' damage and health are left alone".to_string());
            return false;
        }
        for (rva, what) in [
            (K_HEALTH_PART_RVA, "health part"),
            (K_DAMAGE_PART_RVA, "damage"),
        ] {
            if !host.head_matches(rva) {
                self.lookups = 0;
                let text = host.head_text(rva);
                host.log(format!(
                    "combat: the {} lookup at +0x{:X} is not what the dump has ({}): copies' damage and health are left alone",
                    what, rva, text
                ));
                return false;
            }
        }
        self.lookups = 1;
        true
    }

    fn has_part<H: Host>(&mut self, host: &mut H, ped: u64, rva: u32) -> bool {
        if !self.lookups_ok(host) {
            return false;
        }
        let id = host.ped_id(ped);
        if id == 0 || (id & 0x3E0000) != 0x60000 {
            return false;
        }
        host.part_lookup(rva, id)
    }

    pub fn has_health<H: Host>(&mut self, host: &mut H, ped: u64) -> bool {
        self.has_part(host, ped, K_HEALTH_PART_RVA)
    }

    pub fn has_damage<H: Host>(&mut self, host: &mut H, ped: u64) -> bool {
        self.has_part(host, ped, K_DAMAGE_PART_RVA)
    }

    pub fn tame<H: Host>(&mut self, host: &mut H, id: u16, rm: &Remote) {
        let npc = rm.kind == ENTITY_PED;
        if !self.cfg.copy_target
            || id == K_MIRROR_ID
            || (rm.kind != K_ENTITY_PLAYER && !npc)
            || !rm.spawned
        {
            return;
        }
        if !host.entity_exists(rm.ped) {
            return;
        }
        let want = if npc {
            host.npc_damage_on()
        } else {
            self.pvp_on()
        };
        let want = if want { 1 } else { 0 };
        let tamed = self
            .tracks
            .get(&id)
            .filter(|t| t.ped == rm.ped)
            .map(|t| t.tamed)
            .unwrap_or(-1);
        if tamed == want {
            return;
        }
        if tamed < 0 && !npc {
            host.set_relationship_group(rm.ped, K_CIVILIANS);
        }
        if want == 1 {
            host.set_invincible(rm.ped, false);
            host.set_can_be_damaged(rm.ped, true);
            host.set_proofs(rm.ped);
            if !npc {
                host.set_only_damaged_by_player(rm.ped, true);
            }
        } else {
            host.set_invincible(rm.ped, true);
        }
        let entry = self.tracks.entry(id).or_default();
        if entry.ped != rm.ped {
            *entry = Track {
                ped: rm.ped,
                ..Track::default()
            };
        }
        entry.tamed = want;
        if npc {
            return;
        }
        self.n.tamed = self.n.tamed.wrapping_add(1);
        if Self::often(self.n.tamed) {
            let what = if want == 1 {
                "can be hurt"
            } else {
                "invincible (the server's PvP is off or not known)"
            };
            host.log(format!(
                "pvp: player {} ({}): copy in the civilians' group, {} ({} so far)",
                id, rm.name, what, self.n.tamed
            ));
        }
    }

    pub fn reset_bursts<H: Host>(&mut self, host: &mut H) {
        let ids: Vec<u16> = self.bursts.keys().copied().collect();
        for id in ids {
            let dropped = self.bursts.get(&id).map(|b| b.shots.size()).unwrap_or(0);
            Self::burst_drops(
                host,
                id,
                dropped,
                &mut self.burst_counts.invalidated,
                "session reset",
            );
        }
        self.bursts.clear();
    }

    pub fn hello<H: Host>(&mut self, host: &mut H) {
        self.srv = false;
        self.rule = PVP_OFF;
        self.tracks.clear();
        self.reset_bursts(host);
        self.hurt = combat::HurtCheck::default();
        if !self.said {
            self.said = true;
            let by_me = match self.cfg.damage_by_me {
                2 => "only drops of 2+ the game's damage record puts on us",
                1 => "drops of 2+ the damage record puts on us, or on our shot's line",
                _ => "the record, our shot's line, a punch in reach or a car we drove past",
            };
            host.log(format!(
                "pvp: copy_target {}, damage_sync {}, damage_by_me {} ({}), hurt_apply {} (copies stay invincible until the server says its rule)",
                self.cfg.copy_target as i32,
                self.cfg.damage_sync as i32,
                self.cfg.damage_by_me,
                by_me,
                self.cfg.hurt_apply
            ));
        }
        if self.cfg.copy_target || self.cfg.damage_sync {
            host.send_blob(KIND_HELLO_COMBAT, &[]);
        }
    }

    pub fn blow_felt<H: Host>(&mut self, host: &mut H, me: u64, by: u64, dmg: i32) {
        if self.cfg.melee_react <= 0 {
            return;
        }
        if self.pain < 0 {
            self.pain = if host.native_exists(K_PLAY_PAIN) { 1 } else { 0 };
        }
        if self.push < 0 {
            self.push = if host.native_exists(K_APPLY_FORCE) { 1 } else { 0 };
        }
        if self.pain == 1 && !host.play_pain(me) {
            self.pain = 0;
            host.log(
                "combat: PLAY_PAIN faulted (guarded): no cry on a blow from now on".to_string(),
            );
        }
        if self.push != 1 || by == 0 || host.ped_in_any_vehicle(me) {
            return;
        }
        let a = host.entity_coords(by);
        let b = host.entity_coords(me);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l = 0.1f32.max((dx * dx + dy * dy).sqrt());
        let f = if dmg >= 40 { 8.0 } else { 4.0 };
        let force = [dx / l * f, dy / l * f, f * 0.25];
        if !host.apply_force(me, force) {
            self.push = 0;
            host.log(
                "combat: APPLY_FORCE_TO_ENTITY faulted (guarded): no push on a blow from now on"
                    .to_string(),
            );
        }
    }

    pub fn read_armour<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
    ) -> Option<[f32; combat::K_ARMOUR_PARTS]> {
        if self.armour_broken {
            return None;
        }
        match host.armour_read(me) {
            Some(parts) => Some(parts),
            None => {
                self.armour_broken = true;
                None
            }
        }
    }

    pub fn write_armour<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        parts: &[f32; combat::K_ARMOUR_PARTS],
        was: &[f32; combat::K_ARMOUR_PARTS],
    ) -> bool {
        if host.armour_write(me, parts, was) {
            true
        } else {
            self.armour_broken = true;
            false
        }
    }

    pub fn armour_takes<H: Host>(&mut self, host: &mut H, me: u64, dmg: i32, from: u16) -> i32 {
        let Some(mut parts) = self.read_armour(host, me) else {
            return dmg;
        };
        let was = parts;
        let left = combat::absorb(&mut parts, dmg);
        if left == dmg {
            return dmg;
        }
        if !self.write_armour(host, me, &parts, &was) {
            host.log("combat: armour off: setting it faulted (guarded)".to_string());
            return dmg;
        }
        self.armour_said = self.armour_said.wrapping_add(1);
        if Self::often(self.armour_said) {
            host.log(format!(
                "combat: hurt by player {}: our armour took {} of {} (torso now {:.0}; {} so far)",
                from,
                dmg - left,
                dmg,
                parts[1],
                self.armour_said
            ));
        }
        left
    }

    fn stun_broke<H: Host>(&mut self, host: &mut H, what: &str) {
        if !self.stun_broken {
            host.log(format!(
                "stun: {} faulted (guarded): the stun gun knocks no one down from now on",
                what
            ));
        }
        self.stun_broken = true;
    }

    pub fn stun_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.stun.hit_at == 0 && self.stun.down_at == 0 {
            return;
        }
        let able = host.ped_valid(me)
            && me == self.stun_ped
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me);
        let mut down = false;
        if able && !self.stun_broken {
            match host.ped_stunned(me) {
                Some(v) => down = v,
                None => self.stun_broke(host, "IS_PED_BEING_STUNNED"),
            }
        }
        if able {
            down = down || host.ped_ragdoll(me);
        }
        let left = self.stun.left;
        let what = self.stun.step(able, down, now);
        if self.stun.left != left {
            host.log(format!(
                "stun: the game put us down by itself ({} so far)",
                self.stun.left
            ));
        }
        if what == stun::Do::None {
            return;
        }
        if what == stun::Do::PutDown && self.stun_broken {
            self.stun = stun::Down::default();
            return;
        }
        let put_down = what == stun::Do::PutDown;
        if !host.stun_order(me, put_down) {
            self.stun_broke(host, if put_down { "putting us down" } else { "getting us up" });
        } else {
            host.log(format!(
                "stun: {}",
                if put_down { "we go down" } else { "we get up" }
            ));
        }
    }

    pub fn stun_tell<H: Host>(
        &mut self,
        host: &mut H,
        f: &mut stun::Fire,
        copy: u64,
        fired: bool,
        hit_told: bool,
        now: u64,
    ) -> bool {
        if self.stun_broken || (!fired && f.shot_at == 0) {
            return false;
        }
        let on = match host.ped_stunned(copy) {
            Some(v) => v,
            None => {
                self.stun_broke(host, "IS_PED_BEING_STUNNED");
                return false;
            }
        };
        if fired {
            if let Some((_, from, to)) = self.blame.last_shot() {
                let c = host.entity_coords(copy);
                f.shot(stun::off_line(from, to, c), on, now);
            }
        }
        f.step(on, hit_told, now)
    }

    pub fn blast_throw<H: Host>(&mut self, host: &mut H, me: u64, from: u16, dmg: i32, now: u64) {
        if self.stun_broken || self.stun.down_at != 0 || host.ped_in_any_vehicle(me) {
            return;
        }
        let at = host.entity_coords(me);
        let mut v = [0.0f32; 3];
        if !self.blasts.hurt(from, dmg, at, now, &mut v) {
            return;
        }
        if host.entity_dead(me) {
            return;
        }
        if !host.stun_order(me, true) {
            self.stun_broke(host, "putting us down");
            return;
        }
        host.set_entity_velocity(me, v);
        self.blast.start(now);
        self.blast_ped = me;
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        host.log(format!(
            "blast: player {}'s explosion throws us, {:.1} m/s ({} damage)",
            from, speed, dmg
        ));
    }

    pub fn blast_step<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        if self.blast.at == 0 {
            return;
        }
        let able = host.ped_valid(me)
            && me == self.blast_ped
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me);
        if self.blast.up(able, now) && self.stun.down_at == 0 && !host.stun_order(me, false) {
            self.stun_broke(host, "getting us up");
        }
    }

    pub fn on_hurt<H: Host>(
        &mut self,
        host: &mut H,
        b: &[u8],
        now: u64,
        remotes: &BTreeMap<u16, Remote>,
    ) {
        if b.len() < 12 {
            return;
        }
        let from = u16::from_le_bytes(b[0..2].try_into().unwrap());
        let dmg = u16::from_le_bytes(b[2..4].try_into().unwrap());
        let weapon = u64::from_le_bytes(b[4..12].try_into().unwrap());
        self.n.hurts = self.n.hurts.wrapping_add(1);
        let me = host.player_ped_id();
        if !self.cfg.damage_sync || !host.ped_valid(me) || host.entity_dead(me) {
            if Self::often(self.n.hurts) {
                let why = if self.cfg.damage_sync {
                    "we are dead"
                } else {
                    "damage_sync=0"
                };
                host.log(format!(
                    "combat: hurt by player {} ({} damage) not taken: {}",
                    from, dmg, why
                ));
            }
            return;
        }
        let mut by = 0u64;
        if let Some(f) = remotes.get(&from) {
            if f.spawned && host.entity_exists(f.ped) {
                by = f.ped;
            }
        }
        let before = host.entity_health(me);
        let left = self.armour_takes(host, me, i32::from(dmg), from);
        if left > 0 && self.cfg.hurt_apply != 0 {
            let w = (weapon & 0xFFFF_FFFF) as u32;
            host.apply_damage_to_ped(me, left, by, if w != 0 { w } else { K_NO_WEAPON });
            self.hurt.given(before, left, now);
        } else if left > 0 {
            Self::set_health(host, me, before - left, by);
        }
        self.hurt_since_guard += left.max(0);
        let w32 = weapon as u32;
        let blow = w32 != 0 && combat::is_melee(arm::normalize(u64::from(w32)));
        if blow {
            self.blow_felt(host, me, by, i32::from(dmg));
        } else if !stun::is_stun_gun(weapon) {
            self.blast_throw(host, me, from, i32::from(dmg), now);
        }
        if stun::is_stun_gun(weapon)
            && !host.ped_in_any_vehicle(me)
            && self.stun.hit(now)
        {
            self.stun_ped = me;
            host.log(format!("stun: player {}'s stun gun reached us", from));
        }
        if Self::often(self.n.hurts) {
            let name = remotes
                .get(&from)
                .map(|r| r.name.as_str())
                .unwrap_or("?");
            let blow_txt = if blow {
                if self.cfg.melee_react != 0 {
                    " (a blow: felt)"
                } else {
                    " (a blow)"
                }
            } else {
                ""
            };
            host.log(format!(
                "combat: hurt by player {} ({}): {} damage, weapon 0x{:X}{}, health {} before ({} so far)",
                from, name, dmg, weapon, blow_txt, before, self.n.hurts
            ));
        }
    }

    pub fn on_blob<H: Host>(
        &mut self,
        host: &mut H,
        kind: u8,
        b: &[u8],
        now: u64,
        remotes: &mut BTreeMap<u16, Remote>,
    ) -> bool {
        if kind == KIND_HELLO_COMBAT {
            self.srv = true;
            self.rule = if b.is_empty() { PVP_ON } else { b[0] };
            let copies = if !self.cfg.copy_target {
                "are left as made (copy_target=0)"
            } else if self.pvp_on() {
                "can be hurt"
            } else {
                "stay invincible"
            };
            host.log(format!(
                "pvp: the server takes hits; its rule is {}: copies {}",
                Self::rule_name(self.rule),
                copies
            ));
            let ids: Vec<u16> = remotes.keys().copied().collect();
            for id in ids {
                let rm = remotes.get(&id).unwrap().clone();
                self.tame(host, id, &rm);
            }
            return true;
        }
        if kind == KIND_HURT {
            self.on_hurt(host, b, now, remotes);
            return true;
        }
        false
    }

    pub fn burst_drops<H: Host>(
        host: &mut H,
        id: u16,
        dropped: u32,
        total: &mut u32,
        reason: &str,
    ) {
        if dropped == 0 {
            return;
        }
        let before = *total;
        *total = total.wrapping_add(dropped);
        if before < 8 || (*total ^ before) > before {
            host.log(format!(
                "burst: player {}: {} extra shots skipped ({}; {} total)",
                id, dropped, reason, *total
            ));
        }
    }

    pub fn forget<H: Host>(&mut self, host: &mut H, id: u16) {
        self.tracks.remove(&id);
        if let Some(b) = self.bursts.remove(&id) {
            Self::burst_drops(
                host,
                id,
                b.shots.size(),
                &mut self.burst_counts.invalidated,
                "copy removed",
            );
        }
    }

    fn take_track(&mut self, id: u16, ped: u64) -> Track {
        let mut t = self.tracks.remove(&id).unwrap_or_default();
        if t.ped != ped {
            t = Track {
                ped,
                ..Track::default()
            };
        }
        t
    }

    pub fn hit_from<H: Host>(
        &self,
        host: &mut H,
        victim: u16,
        v: [f32; 3],
        now: u64,
        remotes: &BTreeMap<u16, Remote>,
    ) -> Option<[f32; 3]> {
        let mut best = 1e9f32;
        let mut found: Option<[f32; 3]> = None;
        for (&id, rm) in remotes {
            if id == victim
                || id == K_MIRROR_ID
                || rm.kind != K_ENTITY_PLAYER
                || !rm.spawned
                || !host.entity_exists(rm.ped)
            {
                continue;
            }
            let c = host.entity_coords(rm.ped);
            let dist = (c[0] - v[0]).hypot(c[1] - v[1]);
            let shot = match self.tracks.get(&id) {
                Some(t) => {
                    t.last_shot != 0
                        && now.wrapping_sub(t.last_shot) < K_REACT_SHOT_MS
                        && (t.shot_at[0] - v[0]).hypot(t.shot_at[1] - v[1]) < K_REACT_SHOT_M
                        && (t.shot_at[2] - v[2]).abs() < K_REACT_SHOT_M
                }
                None => false,
            };
            let score = if shot {
                0.0
            } else if dist < K_REACT_REACH_M {
                dist
            } else {
                1e9
            };
            if score < best {
                best = score;
                found = Some(c);
            }
        }
        found
    }

    pub fn hit_react<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        now: u64,
        remotes: &BTreeMap<u16, Remote>,
    ) {
        let mut t = self.take_track(id, rm.ped);
        let owner = if rm.have_health { rm.health } else { 0 };
        let drop = t.react.update(owner, rm.have_health && rm.dead, t.health.ours_at, now);
        if drop == 0 || host.entity_dead(rm.ped) {
            self.tracks.insert(id, t);
            return;
        }
        if self.react_pain < 0 {
            self.react_pain = if host.native_exists(K_PLAY_PAIN) { 1 } else { 0 };
        }
        if self.react_push < 0 {
            self.react_push = if host.native_exists(K_APPLY_FORCE) { 1 } else { 0 };
        }
        let mut cried = false;
        let mut pushed = false;
        if self.react_pain == 1 {
            cried = host.play_pain(rm.ped);
            if !cried {
                self.react_pain = 0;
                host.log(
                    "react: PLAY_PAIN faulted on a copy (guarded): no cry on a copy's hit from now on"
                        .to_string(),
                );
            }
        }
        let v = host.entity_coords(rm.ped);
        let from = self.hit_from(host, id, v, now, remotes);
        let still = host.ped_in_any_vehicle(rm.ped)
            || host.ped_ragdoll(rm.ped)
            || host.ped_climbing(rm.ped)
            || host.ped_swimming(rm.ped)
            || rm.stance != 0;
        if self.react_push == 1 {
            if let Some(f0) = from {
                if !still {
                    let dx = v[0] - f0[0];
                    let dy = v[1] - f0[1];
                    let l = 0.1f32.max((dx * dx + dy * dy).sqrt());
                    let f = if drop >= 40 { 5.0 } else { 3.0 };
                    let force = [dx / l * f, dy / l * f, f * 0.25];
                    pushed = host.apply_force(rm.ped, force);
                    if !pushed {
                        self.react_push = 0;
                        host.log(
                            "react: APPLY_FORCE_TO_ENTITY faulted on a copy (guarded): no push on a copy's hit from now on"
                                .to_string(),
                        );
                    }
                }
            }
        }
        self.n.reacts = self.n.reacts.wrapping_add(1);
        if Self::often(self.n.reacts) {
            let mut how = String::from(if cried { "cries" } else { "does not cry" });
            if pushed {
                how.push_str(", pushed away from where the hit came from");
            } else if from.is_some() {
                if still {
                    how.push_str(", not pushed (seated, down, climbing or swimming)");
                }
            } else {
                how.push_str(", not pushed (where from is not known)");
            }
            host.log(format!(
                "react: player {} ({}) lost {} health (not by us): its copy {} ({} so far)",
                id, rm.name, drop, how, self.n.reacts
            ));
        }
        self.tracks.insert(id, t);
    }

    pub fn react_step<H: Host>(
        &mut self,
        host: &mut H,
        now: u64,
        remotes: &BTreeMap<u16, Remote>,
    ) {
        if !self.react_said {
            self.react_said = true;
            host.log(format!(
                "react: on: a player's health dropping by {} or more, not by us, makes its copy cry and step back from the hit",
                combat::K_REACT_MIN_DROP
            ));
        }
        let ids: Vec<u16> = remotes.keys().copied().collect();
        for id in ids {
            let Some(rm) = remotes.get(&id) else {
                continue;
            };
            if id == K_MIRROR_ID
                || rm.kind != K_ENTITY_PLAYER
                || !rm.spawned
                || !host.entity_exists(rm.ped)
            {
                continue;
            }
            self.hit_react(host, id, rm, now, remotes);
        }
    }

    pub fn copy_hit_guard<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        now: u64,
        remotes: &BTreeMap<u16, Remote>,
    ) {
        if !self.cfg.copy_hit_guard || !host.ped_valid(me) {
            self.guard_last_hp = -1;
            return;
        }
        if me != self.guard_last_me {
            self.guard_last_me = me;
            self.guard_last_hp = -1;
        }
        let mut hp = host.entity_health(me);
        let dead = host.entity_dead(me);
        let real = self.hurt_since_guard;
        self.hurt_since_guard = 0;
        if self.guard_last_hp > 0 && hp < self.guard_last_hp - real && !dead {
            for (&id, rm) in remotes {
                if id == K_MIRROR_ID || !rm.spawned || !host.entity_exists(rm.ped) {
                    continue;
                }
                if !host.has_been_damaged_by(me, rm.ped) {
                    continue;
                }
                let keep = self.guard_last_hp - real;
                Self::set_health(host, me, keep, 0);
                host.clear_last_damage(me);
                self.n.copy_hits_undone = self.n.copy_hits_undone.wrapping_add(1);
                if Self::often(self.n.copy_hits_undone) {
                    let who = if rm.kind == ENTITY_VEHICLE {
                        "the copy of car"
                    } else {
                        "the copy of player"
                    };
                    host.log(format!(
                        "combat: {} {} ({}) took {} health from us here: given back (its player's game reports its real hits; {} so far)",
                        who, id, rm.name, keep - hp, self.n.copy_hits_undone
                    ));
                }
                hp = keep;
                break;
            }
        }
        if real > 0 {
            host.clear_last_damage(me);
        }
        self.guard_last_hp = if dead { -1 } else { hp };
        let _ = now;
    }

    pub fn note_me<H: Host>(&mut self, host: &mut H, me: u64, now: u64) {
        let mut m = combat::Me::default();
        m.ped = host.ped_valid(me) && !host.entity_dead(me);
        if m.ped {
            m.pos = host.entity_coords(me);
            m.weapon = arm::normalize(host.current_weapon(me));
            m.in_vehicle = host.ped_in_any_vehicle(me);
            m.melee = host.melee_on();
            let (moved, reaction) = host.melee_now(me);
            m.blow = moved && !reaction;
            if host.ped_shooting(me) {
                m.shot = true;
                m.to = host.aim_point();
                let mut from = [0.0f32; 3];
                combat::muzzle(&m.pos, &m.to, &mut from);
                m.from = from;
            }
            if m.in_vehicle {
                if let Some(v) = host.vehicle_ped_is_using(me) {
                    if v != 0 && host.ped_in_seat(v, -1) == me {
                        m.driving = true;
                        m.car_pos = host.entity_coords(v);
                        m.car_speed = host.entity_speed(v);
                    }
                }
            }
        }
        self.blame.note(now, &m);
    }

    pub fn step<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        now: u64,
        remotes: &mut BTreeMap<u16, Remote>,
    ) {
        self.burst_step(host, now, remotes);
        self.copy_hit_guard(host, me, now, remotes);
        if host.ped_valid(me) {
            let want = self
                .hurt
                .due(host.entity_health(me), host.entity_dead(me), now);
            if want >= 0 {
                Self::set_health(host, me, want, 0);
                self.n.hurt_set = self.n.hurt_set.wrapping_add(1);
                if Self::often(self.n.hurt_set) {
                    host.log(format!(
                        "combat: the game did not take a hurt: our health set to {} ({} so far)",
                        want, self.n.hurt_set
                    ));
                }
            }
        }
        self.stun_step(host, me, now);
        self.blast_step(host, me, now);
        if host.my_id() != 0 {
            self.react_step(host, now, remotes);
        }
        let report = self.cfg.damage_sync && self.pvp_on();
        let npc_report = self.cfg.damage_sync && host.npc_damage_on();
        if (!report && !npc_report && !self.cfg.death_sync) || host.my_id() == 0 {
            return;
        }
        if self.cfg.death_sync && !self.death_said {
            self.death_said = true;
            host.log(format!(
                "death: on (death_sync=1): a dead player's copy falls and stays down; a copy dead here while its player lives is made again after {} ms, after its player's respawn {} ms (respawn_ms); a living player's copy is kept at {} health at least (copy_health_floor)",
                K_RESPAWN_MS, self.cfg.respawn_ms, self.cfg.copy_health_floor
            ));
        }
        let mut weapon = 0u64;
        let mut car = 0u64;
        if report || npc_report {
            self.note_me(host, me, now);
            let raw = host.current_weapon(me);
            weapon = host.weapon_sendable(me, raw);
            if host.ped_in_any_vehicle(me) {
                car = host.vehicle_ped_is_using(me).unwrap_or(0);
            }
        }
        let base_cfg = combat::Config {
            report,
            mirror: report,
            death: self.cfg.death_sync,
            respawn_ms: K_RESPAWN_MS,
            respawn_after_death_ms: self.cfg.respawn_ms as u64,
            floor: self.cfg.copy_health_floor,
            by_me: self.cfg.damage_by_me,
            melee_blame: self.cfg.melee_blame,
        };
        let stun_fired = report
            && stun::is_stun_gun(u64::from(self.blame.weapon))
            && self
                .blame
                .last_shot()
                .map(|(t, _, _)| t == now)
                .unwrap_or(false);
        let ids: Vec<u16> = remotes.keys().copied().collect();
        for id in ids {
            let Some(snap) = remotes.get(&id).cloned() else {
                continue;
            };
            let npc = snap.kind == ENTITY_PED;
            if id == K_MIRROR_ID
                || (snap.kind != K_ENTITY_PLAYER && !(npc && npc_report))
                || !snap.spawned
                || !host.entity_exists(snap.ped)
            {
                continue;
            }
            let mut cfg = base_cfg;
            cfg.report = if npc { npc_report } else { report };
            cfg.mirror = cfg.report;
            let mut t = self.take_track(id, snap.ped);
            let owner_dead = snap.have_health && snap.dead;
            if owner_dead && cfg.death && !host.entity_dead(snap.ped) && t.tamed != 1 {
                host.set_invincible(snap.ped, false);
                t.tamed = 2;
            }
            if !owner_dead && t.tamed == 2 {
                t.tamed = -1;
                self.tracks.insert(id, t);
                if self.cfg.copy_target {
                    self.tame(host, id, &snap);
                } else {
                    host.set_invincible(snap.ped, true);
                }
                t = self.take_track(id, snap.ped);
            }
            let dmg = self.has_damage(host, snap.ped);
            let hp = self.has_health(host, snap.ped);
            let mut g = GameCopy {
                host,
                n: &mut self.n,
                remotes,
                ped: snap.ped,
                me,
                car,
                id,
                dmg,
                hp,
                quiet: false,
            };
            if npc && !hp {
                if !t.no_part_said {
                    t.no_part_said = true;
                    g.n.npc_no_part = g.n.npc_no_part.wrapping_add(1);
                    if Self::often(g.n.npc_no_part) {
                        g.host.log(format!(
                            "npcs: person {}'s copy has no health part: its owner's health is not put on it; our hits on it still count ({} copies so far)",
                            id, g.n.npc_no_part
                        ));
                    }
                }
                cfg.mirror = false;
                g.quiet = true;
            }
            let owner = if snap.have_health { snap.health } else { 0 };
            let o = t.health.update(&mut g, &cfg, &self.blame, owner, owner_dead, now);
            drop(g);
            if o.killed && t.killed_ped != snap.ped {
                t.killed_ped = snap.ped;
                self.n.killed = self.n.killed.wrapping_add(1);
                if Self::often(self.n.killed) {
                    host.log(format!(
                        "death: player {} ({}) is dead: its copy falls and stays down ({} so far)",
                        id, snap.name, self.n.killed
                    ));
                }
            }
            if o.respawn {
                self.n.respawned = self.n.respawned.wrapping_add(1);
                if Self::often(self.n.respawned) {
                    host.log(format!(
                        "death: player {} ({}) is alive but its copy is dead here: made again ({} so far)",
                        id, snap.name, self.n.respawned
                    ));
                }
                host.delete_ped(snap.ped);
                if let Some(rm) = remotes.get_mut(&id) {
                    rm.spawned = false;
                    rm.ped = 0;
                    rm.next_spawn_try = now;
                }
                self.tracks.remove(&id);
                continue;
            }
            if snap.frozen {
                host.log(format!(
                    "melee: player {} ({})'s copy starts no move since it was struck ({} missed): made again",
                    id, snap.name, snap.move_misses
                ));
                host.delete_ped(snap.ped);
                if let Some(rm) = remotes.get_mut(&id) {
                    rm.frozen = false;
                    rm.struck = false;
                    rm.move_misses = 0;
                    rm.frozen_at = now;
                    rm.spawned = false;
                    rm.ped = 0;
                    rm.next_spawn_try = now;
                }
                self.tracks.remove(&id);
                continue;
            }
            if o.under_min > 0 {
                self.n.under_min = self.n.under_min.wrapping_add(1);
                if Self::often(self.n.under_min) {
                    host.log(format!(
                        "combat: player {} ({}): its copy lost {} here, near us: NOT counted as our hit (under 2; damage_by_me={}; {} so far)",
                        id, snap.name, o.under_min, self.cfg.damage_by_me, self.n.under_min
                    ));
                }
            }
            if o.unconfirmed > 0 {
                self.n.unconfirmed = self.n.unconfirmed.wrapping_add(1);
                if Self::often(self.n.unconfirmed) {
                    let extra = if self.cfg.damage_by_me == 1 {
                        " and no shot of ours passed by"
                    } else {
                        ""
                    };
                    host.log(format!(
                        "combat: player {} ({}): its copy lost {} here, near us: NOT counted as our hit (the game's damage record did not name us{}; damage_by_me={}; {} so far)",
                        id, snap.name, o.unconfirmed, extra, self.cfg.damage_by_me, self.n.unconfirmed
                    ));
                }
            }
            if o.unheld {
                self.n.unheld = self.n.unheld.wrapping_add(1);
                if Self::often(self.n.unheld) {
                    host.log(format!(
                        "combat: player {} ({}): its health {} did not hold on the copy ({} so far)",
                        id, snap.name, owner, self.n.unheld
                    ));
                }
            }
            if !npc && cfg.report {
                let fired = stun_fired && !owner_dead;
                let hit_told = o.damage > 0;
                if self.stun_tell(host, &mut t.stun_fire, snap.ped, fired, hit_told, now) {
                    let body = hit_body(id, 1, u64::from(stun::stun_gun()));
                    host.send_blob(KIND_HIT, &body);
                    self.stun_told = self.stun_told.wrapping_add(1);
                    if Self::often(self.stun_told) {
                        host.log(format!(
                            "stun: our stun gun reached player {} ({}): told ({} so far)",
                            id, snap.name, self.stun_told
                        ));
                    }
                }
            }
            if o.damage > 0 && npc {
                let mut w = if o.by_car { 0 } else { weapon };
                if o.melee {
                    w = combat::blow_weapon(w);
                }
                let body = hit_body(id, o.damage as u16, w);
                host.send_blob(KIND_NPC_HIT, &body);
                self.npc_hit_at.insert(id, now);
                self.n.npc_hits = self.n.npc_hits.wrapping_add(1);
                self.n.npc_damage = self.n.npc_damage.wrapping_add(o.damage as u32);
                if Self::often(self.n.npc_hits) {
                    let how = if o.by_car {
                        "our car"
                    } else if o.melee {
                        "our blow"
                    } else {
                        "our weapon"
                    };
                    host.log(format!(
                        "npcs: hit person {}: {} damage by {} ({} hits, {} damage so far)",
                        id, o.damage, how, self.n.npc_hits, self.n.npc_damage
                    ));
                }
            } else if o.damage > 0 {
                let mut w = if o.by_car { 0 } else { weapon };
                if o.melee {
                    w = combat::blow_weapon(w);
                }
                let body = hit_body(id, o.damage as u16, w);
                host.send_blob(KIND_HIT, &body);
                self.n.hits = self.n.hits.wrapping_add(1);
                self.n.damage = self.n.damage.wrapping_add(o.damage as u32);
                if Self::often(self.n.hits) {
                    let how = if o.by_car {
                        "our car"
                    } else if o.melee {
                        "our blow"
                    } else {
                        "our weapon"
                    };
                    host.log(format!(
                        "combat: hit player {} ({}): {} damage by {} (damage record named us: {}; {} hits, {} damage so far)",
                        id,
                        snap.name,
                        o.damage,
                        how,
                        if o.recorded { "yes" } else { "no" },
                        self.n.hits,
                        self.n.damage
                    ));
                }
            }
            self.tracks.insert(id, t);
        }
    }

    pub fn shot_skipped<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, why: usize) {
        rm.sync.skipped = rm.sync.skipped.wrapping_add(1);
        rm.sync.skipped_new = rm.sync.skipped_new.wrapping_add(1);
        if why < SKIP_N {
            rm.sync.skip_why[why] = rm.sync.skip_why[why].wrapping_add(1);
        }
        self.shots.skipped = self.shots.skipped.wrapping_add(1);
        if Self::often(self.shots.skipped) {
            let name = if why < SKIP_N { K_SHOT_SKIP_NAME[why] } else { "?" };
            host.log(format!(
                "shot: player {} ({}): a shot NOT shown: {} ({} not shown so far)",
                id, rm.name, name, self.shots.skipped
            ));
        }
    }

    pub fn bullet_weapon<H: Host>(host: &mut H, w: u32) -> bool {
        if w == 0 {
            return true;
        }
        host.is_weapon_a_gun(w).unwrap_or(true)
    }

    pub fn shot_play<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &mut Remote,
        at: [f32; 3],
        now: u64,
    ) {
        if id == K_MIRROR_ID || rm.kind != K_ENTITY_PLAYER {
            return;
        }
        if !self.cfg.shot_sync {
            self.shot_skipped(host, id, rm, SKIP_OFF);
            return;
        }
        if !rm.spawned {
            self.shot_skipped(host, id, rm, SKIP_NO_COPY);
            return;
        }
        if !self.shot_said {
            self.shot_said = true;
            host.log(
                "shot: on (shot_sync=1): the others' shots fire a bullet of 0 damage from their copy"
                    .to_string(),
            );
        }
        {
            let t = self.tracks.entry(id).or_default();
            if t.ped != rm.ped {
                *t = Track {
                    ped: rm.ped,
                    ..Track::default()
                };
            }
        }
        if !host.entity_exists(rm.ped) {
            self.shot_skipped(host, id, rm, SKIP_NO_COPY);
            return;
        }
        if host.entity_dead(rm.ped) {
            self.shot_skipped(host, id, rm, SKIP_DEAD);
            return;
        }
        let in_car = host.ped_in_any_vehicle(rm.ped);
        if in_car && !self.cfg.shot_vehicle {
            self.shot_skipped(host, id, rm, SKIP_VEHICLE);
            return;
        }
        if !at.iter().all(|v| v.is_finite()) {
            self.shot_skipped(host, id, rm, SKIP_BAD);
            return;
        }
        if rm.sync.last_shot_t != 0
            && (rm.sync.shot_t.wrapping_sub(rm.sync.last_shot_t) as i32) < 40
        {
            self.shot_skipped(host, id, rm, SKIP_TOO_SOON);
            return;
        }
        rm.sync.last_shot_t = if rm.sync.shot_t != 0 {
            rm.sync.shot_t
        } else {
            1
        };
        {
            let t = self.tracks.entry(id).or_default();
            t.last_shot = now;
            t.shot_at = at;
        }
        rm.sync.shown = rm.sync.shown.wrapping_add(1);
        rm.sync.shown_new = rm.sync.shown_new.wrapping_add(1);
        let copy = host.entity_coords(rm.ped);
        let mut hand = [0.0f32; 3];
        let mut h = 0.0f32;
        combat::gun_hand(&copy, &at, &mut hand, &mut h);
        let was_aiming = rm.aim_state_on && rm.aim_ped == rm.ped;
        let w = rm.weapon as u32;
        let bullet = Self::bullet_weapon(host, w);
        if in_car {
            if !bullet {
                return;
            }
            let car = host.vehicle_ped_is_using(rm.ped).unwrap_or(0);
            let mut gun = 0u64;
            let from_muzzle = host.aimsync_muzzle(rm.ped, copy, at, &mut hand, &mut gun);
            if !from_muzzle {
                rm.sync.from_hand = rm.sync.from_hand.wrapping_add(1);
            }
            host.shoot_bullet(
                hand,
                at,
                if w != 0 { w } else { K_DEFAULT_GUN },
                car,
            );
            self.shots.played = self.shots.played.wrapping_add(1);
            if Self::often(self.shots.played) {
                host.log(format!(
                    "shot: player {} ({}) fires from its car at {:.1} {:.1} {:.1}, weapon 0x{:08X} ({} shown so far)",
                    id,
                    rm.name,
                    at[0],
                    at[1],
                    at[2],
                    if w != 0 { w } else { K_DEFAULT_GUN },
                    self.shots.played
                ));
            }
            return;
        }
        let covered = rm.stance == 9;
        if !covered && host.aimsync_shot(id, rm, at, now) {
            self.shots.played = self.shots.played.wrapping_add(1);
            if Self::often(self.shots.played) {
                host.log(format!(
                    "shot: player {} ({}) fires at {:.1} {:.1} {:.1} with its own weapon ({} shown so far)",
                    id, rm.name, at[0], at[1], at[2], self.shots.played
                ));
            }
            return;
        }
        if !was_aiming && !covered {
            host.set_entity_heading(rm.ped, h);
        }
        if !bullet {
            return;
        }
        let mut gun = 0u64;
        let from_muzzle = host.aimsync_muzzle(rm.ped, copy, at, &mut hand, &mut gun);
        if !from_muzzle {
            rm.sync.from_hand = rm.sync.from_hand.wrapping_add(1);
        }
        let from = hand;
        host.shoot_bullet(
            from,
            at,
            if w != 0 { w } else { K_DEFAULT_GUN },
            gun,
        );
        self.shots.played = self.shots.played.wrapping_add(1);
        if Self::often(self.shots.played) {
            host.log(format!(
                "shot: player {} ({}) fires at {:.1} {:.1} {:.1}, weapon 0x{:08X}, from {} {:.1} {:.1} {:.1} ({} shown so far)",
                id,
                rm.name,
                at[0],
                at[1],
                at[2],
                if w != 0 { w } else { K_DEFAULT_GUN },
                if from_muzzle { "the muzzle" } else { "the gun hand" },
                hand[0],
                hand[1],
                hand[2],
                self.shots.played
            ));
        }
    }

    pub fn burst_start<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        count: i32,
        gap_ms: u32,
        at: [f32; 3],
        now: u64,
    ) {
        if id == K_MIRROR_ID || rm.kind != K_ENTITY_PLAYER || !self.cfg.shot_sync {
            return;
        }
        let mut pending = self.bursts.remove(&id).unwrap_or_default();
        if pending.ped != rm.ped {
            Self::burst_drops(
                host,
                id,
                pending.shots.size(),
                &mut self.burst_counts.invalidated,
                "copy replaced",
            );
            pending = PendingBurst::default();
            pending.ped = rm.ped;
        }
        let dropped = pending.shots.push(count, gap_ms, at, now);
        Self::burst_drops(
            host,
            id,
            dropped,
            &mut self.burst_counts.overflow,
            "queue full",
        );
        self.bursts.insert(id, pending);
    }

    pub fn burst_shot<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        shoot_at: [f32; 3],
        now: u64,
    ) {
        if !Self::bullet_weapon(host, rm.weapon as u32) {
            return;
        }
        let mut ain = aim::Input::default();
        aim::input_from(
            arm::normalize(rm.weapon) != 0,
            rm.aiming,
            &rm.aim_at,
            rm.aim_at_when,
            &rm.shot_at,
            rm.shot_at_when,
            &mut ain,
        );
        let copy = host.entity_coords(rm.ped);
        let mut live = [0.0f32; 3];
        let have_live = rm.aiming
            && aim::resolved_at(
                &ain,
                &rm.aim_prev,
                rm.aim_prev_when,
                now,
                self.cfg.aim_extrap_ms,
                host.aim_every_ms(),
                &copy,
                &mut live,
            );
        let at = burst::shot_target(shoot_at, have_live, live);
        let in_car = host.ped_in_any_vehicle(rm.ped);
        let mut hand = [0.0f32; 3];
        let mut h = 0.0f32;
        combat::gun_hand(&copy, &at, &mut hand, &mut h);
        let mut gun = 0u64;
        host.aimsync_muzzle(rm.ped, copy, at, &mut hand, &mut gun);
        let ignore = if in_car {
            host.vehicle_ped_is_using(rm.ped).unwrap_or(0)
        } else {
            gun
        };
        let w = rm.weapon as u32;
        host.shoot_bullet(
            hand,
            at,
            if w != 0 { w } else { K_DEFAULT_GUN },
            ignore,
        );
        let t = self.tracks.entry(id).or_default();
        if t.ped != rm.ped {
            *t = Track {
                ped: rm.ped,
                ..Track::default()
            };
        }
        t.last_shot = now;
        t.shot_at = at;
        self.burst_counts.submitted = self.burst_counts.submitted.wrapping_add(1);
        if Self::often(self.burst_counts.submitted) {
            host.log(format!(
                "shot: player {} ({}): one more shot of its burst at {:.1} {:.1} {:.1} ({}; {} such shots so far)",
                id,
                rm.name,
                at[0],
                at[1],
                at[2],
                if have_live {
                    "where it aims now"
                } else {
                    "the SHOOT's point"
                },
                self.burst_counts.submitted
            ));
        }
    }

    pub fn burst_step<H: Host>(
        &mut self,
        host: &mut H,
        now: u64,
        remotes: &mut BTreeMap<u16, Remote>,
    ) {
        let ids: Vec<u16> = self.bursts.keys().copied().collect();
        for id in ids {
            let live = self.cfg.shot_sync
                && remotes.get(&id).map(|r| {
                    r.spawned
                        && r.ped
                            == self
                                .bursts
                                .get(&id)
                                .map(|b| b.ped)
                                .unwrap_or_default()
                        && host.entity_exists(r.ped)
                        && !host.entity_dead(r.ped)
                }).unwrap_or(false);
            if !live {
                if let Some(b) = self.bursts.remove(&id) {
                    Self::burst_drops(
                        host,
                        id,
                        b.shots.size(),
                        &mut self.burst_counts.invalidated,
                        "copy or sync no longer active",
                    );
                }
                continue;
            }
            let Some(mut pending) = self.bursts.remove(&id) else {
                continue;
            };
            let next = pending.shots.step(now);
            Self::burst_drops(
                host,
                id,
                next.expired,
                &mut self.burst_counts.expired,
                "playback deadline",
            );
            if next.fire {
                let in_car = remotes
                    .get(&id)
                    .map(|r| host.ped_in_any_vehicle(r.ped))
                    .unwrap_or(false);
                if !self.cfg.shot_vehicle && in_car {
                    Self::burst_drops(
                        host,
                        id,
                        1,
                        &mut self.burst_counts.invalidated,
                        "vehicle shots disabled",
                    );
                } else if let Some(rm) = remotes.get(&id) {
                    self.burst_shot(host, id, rm, next.at, now);
                }
            }
            if pending.shots.size() != 0 {
                self.bursts.insert(id, pending);
            }
        }
    }

    pub fn hold_dead<H: Host>(&self, host: &mut H, id: u16, rm: &Remote) -> bool {
        self.cfg.death_sync
            && id != K_MIRROR_ID
            && rm.kind == K_ENTITY_PLAYER
            && rm.spawned
            && rm.have_health
            && rm.dead
            && host.entity_dead(rm.ped)
    }
}

fn hit_body(target: u16, dmg: u16, weapon: u64) -> [u8; 12] {
    let mut body = [0u8; 12];
    body[0..2].copy_from_slice(&target.to_le_bytes());
    body[2..4].copy_from_slice(&dmg.to_le_bytes());
    body[4..12].copy_from_slice(&weapon.to_le_bytes());
    body
}

struct GameCopy<'a, H: Host> {
    host: &'a mut H,
    n: &'a mut Counts,
    remotes: &'a BTreeMap<u16, Remote>,
    ped: u64,
    me: u64,
    car: u64,
    id: u16,
    dmg: bool,
    hp: bool,
    quiet: bool,
}

impl<H: Host> combat::CopyView for GameCopy<'_, H> {
    fn health(&mut self, h: &mut i32) -> bool {
        *h = self.host.entity_health(self.ped);
        true
    }

    fn dead(&mut self) -> bool {
        self.host.entity_dead(self.ped)
    }

    fn damaged_by_me(&mut self) -> bool {
        self.dmg && self.me != 0 && self.host.has_been_damaged_by(self.ped, self.me)
    }

    fn damaged_by_my_car(&mut self) -> bool {
        self.dmg && self.car != 0 && self.host.has_been_damaged_by(self.ped, self.car)
    }

    fn damaged_by_other(&mut self) -> bool {
        if !self.dmg {
            return false;
        }
        for (&n, o) in self.remotes {
            if n != self.id
                && n != K_MIRROR_ID
                && (o.kind == K_ENTITY_PLAYER || o.kind == ENTITY_PED)
                && o.spawned
                && o.ped != 0
                && self.host.entity_exists(o.ped)
                && self.host.has_been_damaged_by(self.ped, o.ped)
            {
                return true;
            }
        }
        false
    }

    fn clear_damage(&mut self) {
        if self.dmg {
            self.host.clear_last_damage(self.ped);
        }
    }

    fn set_health(&mut self, h: i32) {
        if !self.hp {
            if self.quiet {
                return;
            }
            self.n.no_part = self.n.no_part.wrapping_add(1);
            if CombatSync::often(self.n.no_part) {
                self.host.log(format!(
                    "combat: a copy has no health part now: not set ({} so far)",
                    self.n.no_part
                ));
            }
            return;
        }
        CombatSync::set_health(self.host, self.ped, h, 0);
    }

    fn pos(&mut self, out: &mut [f32; 3]) -> bool {
        let c = self.host.entity_coords(self.ped);
        out[0] = c[0];
        out[1] = c[1];
        out[2] = c[2];
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[derive(Debug, Clone)]
    struct MockPed {
        exists: bool,
        dead: bool,
        coords: [f32; 3],
        health: i32,
        id: u32,
        in_vehicle: bool,
        ragdoll: bool,
        climbing: bool,
        swimming: bool,
        stunned: Option<bool>,
    }

    impl Default for MockPed {
        fn default() -> Self {
            MockPed {
                exists: true,
                dead: false,
                coords: [0.0; 3],
                health: 100,
                id: 0x60001,
                in_vehicle: false,
                ragdoll: false,
                climbing: false,
                swimming: false,
                stunned: Some(false),
            }
        }
    }

    struct Mock {
        logs: Vec<String>,
        sent: Vec<(u8, Vec<u8>)>,
        my_id: i32,
        player_ped: u64,
        peds: BTreeMap<u64, MockPed>,
        set_health_calls: Vec<(u64, i32, u64)>,
        health_sticks: bool,
        damaged: BTreeSet<(u64, u64)>,
        clear_damage_calls: Vec<u64>,
        game_base: u64,
        bad_rva: Option<u32>,
        part_ok: BTreeMap<u32, bool>,
        part_calls: Vec<(u32, u32)>,
        rel_groups: Vec<(u64, u64)>,
        invincible: Vec<(u64, bool)>,
        can_damaged: Vec<(u64, bool)>,
        proofs: Vec<u64>,
        only_by: Vec<(u64, bool)>,
        apply_damage_calls: Vec<(u64, i32, u64, u32)>,
        velocity_calls: Vec<(u64, [f32; 3])>,
        heading_calls: Vec<(u64, f32)>,
        bullet_calls: Vec<([f32; 3], [f32; 3], u32, u64)>,
        aim: [f32; 3],
        weapon: BTreeMap<u64, u64>,
        sendable: Option<u64>,
        shooting: BTreeSet<u64>,
        melee_on: bool,
        melee_now_val: (bool, bool),
        vehicle_using: Option<u64>,
        seat_ped: Option<(u64, i32, u64)>,
        speed: f32,
        native_pain: bool,
        native_push: bool,
        play_pain_ok: bool,
        force_ok: bool,
        play_pain_calls: Vec<u64>,
        force_calls: Vec<(u64, [f32; 3])>,
        armour: Option<[f32; combat::K_ARMOUR_PARTS]>,
        armour_write_ok: bool,
        armour_writes: Vec<[f32; combat::K_ARMOUR_PARTS]>,
        stun_order_ok: bool,
        stun_order_calls: Vec<(u64, bool)>,
        gun_ok: Option<bool>,
        delete_calls: Vec<u64>,
        aimsync_shot_result: bool,
        aimsync_shot_calls: Vec<(u16, [f32; 3], u64)>,
        muzzle_result: bool,
        muzzle_override: Option<([f32; 3], u64)>,
        muzzle_calls: Vec<(u64, [f32; 3], [f32; 3])>,
        npc_damage: bool,
        aim_every: f64,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                logs: Vec::new(),
                sent: Vec::new(),
                my_id: 1,
                player_ped: 100,
                peds: BTreeMap::new(),
                set_health_calls: Vec::new(),
                health_sticks: true,
                damaged: BTreeSet::new(),
                clear_damage_calls: Vec::new(),
                game_base: 0x1000_0000,
                bad_rva: None,
                part_ok: BTreeMap::new(),
                part_calls: Vec::new(),
                rel_groups: Vec::new(),
                invincible: Vec::new(),
                can_damaged: Vec::new(),
                proofs: Vec::new(),
                only_by: Vec::new(),
                apply_damage_calls: Vec::new(),
                velocity_calls: Vec::new(),
                heading_calls: Vec::new(),
                bullet_calls: Vec::new(),
                aim: [0.0; 3],
                weapon: BTreeMap::new(),
                sendable: None,
                shooting: BTreeSet::new(),
                melee_on: false,
                melee_now_val: (false, false),
                vehicle_using: None,
                seat_ped: None,
                speed: 0.0,
                native_pain: true,
                native_push: true,
                play_pain_ok: true,
                force_ok: true,
                play_pain_calls: Vec::new(),
                force_calls: Vec::new(),
                armour: Some([-1.0; combat::K_ARMOUR_PARTS]),
                armour_write_ok: true,
                armour_writes: Vec::new(),
                stun_order_ok: true,
                stun_order_calls: Vec::new(),
                gun_ok: None,
                delete_calls: Vec::new(),
                aimsync_shot_result: false,
                aimsync_shot_calls: Vec::new(),
                muzzle_result: false,
                muzzle_override: None,
                muzzle_calls: Vec::new(),
                npc_damage: false,
                aim_every: 100.0,
            }
        }

        fn add_ped(&mut self, ped: u64, coords: [f32; 3], health: i32) {
            self.peds.insert(
                ped,
                MockPed {
                    coords,
                    health,
                    ..MockPed::default()
                },
            );
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn player_ped_id(&mut self) -> u64 {
            self.player_ped
        }
        fn ped_valid(&mut self, ped: u64) -> bool {
            ped != 0
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            self.peds.get(&entity).map(|p| p.exists).unwrap_or(false)
        }
        fn entity_dead(&mut self, entity: u64) -> bool {
            self.peds
                .get(&entity)
                .map(|p| p.dead || p.health <= 0)
                .unwrap_or(true)
        }
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.peds.get(&entity).map(|p| p.coords).unwrap_or([0.0; 3])
        }
        fn entity_health(&mut self, entity: u64) -> i32 {
            self.peds.get(&entity).map(|p| p.health).unwrap_or(0)
        }
        fn set_entity_health(&mut self, ped: u64, health: i32, killer: u64) {
            self.set_health_calls.push((ped, health, killer));
            if self.health_sticks {
                if let Some(p) = self.peds.get_mut(&ped) {
                    p.health = health;
                }
            }
        }
        fn has_been_damaged_by(&mut self, ped: u64, by: u64) -> bool {
            self.damaged.contains(&(ped, by))
        }
        fn clear_last_damage(&mut self, entity: u64) {
            self.clear_damage_calls.push(entity);
        }
        fn ped_id(&mut self, ped: u64) -> u32 {
            self.peds.get(&ped).map(|p| p.id).unwrap_or(0)
        }
        fn game_base(&mut self) -> u64 {
            self.game_base
        }
        fn head_matches(&mut self, rva: u32) -> bool {
            self.bad_rva != Some(rva)
        }
        fn head_text(&mut self, _rva: u32) -> String {
            "deadbeef".to_string()
        }
        fn part_lookup(&mut self, rva: u32, id: u32) -> bool {
            self.part_calls.push((rva, id));
            self.part_ok.get(&rva).copied().unwrap_or(true)
        }
        fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.peds.get(&ped).map(|p| p.in_vehicle).unwrap_or(false)
        }
        fn ped_ragdoll(&mut self, ped: u64) -> bool {
            self.peds.get(&ped).map(|p| p.ragdoll).unwrap_or(false)
        }
        fn ped_climbing(&mut self, ped: u64) -> bool {
            self.peds.get(&ped).map(|p| p.climbing).unwrap_or(false)
        }
        fn ped_swimming(&mut self, ped: u64) -> bool {
            self.peds.get(&ped).map(|p| p.swimming).unwrap_or(false)
        }
        fn set_relationship_group(&mut self, ped: u64, group: u64) {
            self.rel_groups.push((ped, group));
        }
        fn set_invincible(&mut self, ped: u64, on: bool) {
            self.invincible.push((ped, on));
        }
        fn set_can_be_damaged(&mut self, ped: u64, on: bool) {
            self.can_damaged.push((ped, on));
        }
        fn set_proofs(&mut self, ped: u64) {
            self.proofs.push(ped);
        }
        fn set_only_damaged_by_player(&mut self, ped: u64, on: bool) {
            self.only_by.push((ped, on));
        }
        fn apply_damage_to_ped(&mut self, ped: u64, dmg: i32, by: u64, weapon: u32) {
            self.apply_damage_calls.push((ped, dmg, by, weapon));
        }
        fn set_entity_velocity(&mut self, entity: u64, vel: [f32; 3]) {
            self.velocity_calls.push((entity, vel));
        }
        fn set_entity_heading(&mut self, entity: u64, heading: f32) {
            self.heading_calls.push((entity, heading));
        }
        fn shoot_bullet(&mut self, from: [f32; 3], to: [f32; 3], weapon: u32, ignore: u64) {
            self.bullet_calls.push((from, to, weapon, ignore));
        }
        fn aim_point(&mut self) -> [f32; 3] {
            self.aim
        }
        fn current_weapon(&mut self, ped: u64) -> u64 {
            self.weapon.get(&ped).copied().unwrap_or(0)
        }
        fn weapon_sendable(&mut self, _ped: u64, weapon: u64) -> u64 {
            self.sendable.unwrap_or(weapon)
        }
        fn ped_shooting(&mut self, ped: u64) -> bool {
            self.shooting.contains(&ped)
        }
        fn melee_on(&mut self) -> bool {
            self.melee_on
        }
        fn melee_now(&mut self, _ped: u64) -> (bool, bool) {
            self.melee_now_val
        }
        fn vehicle_ped_is_using(&mut self, _ped: u64) -> Option<u64> {
            self.vehicle_using
        }
        fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64 {
            match self.seat_ped {
                Some((v, s, p)) if v == vehicle && s == seat => p,
                _ => 0,
            }
        }
        fn entity_speed(&mut self, _entity: u64) -> f32 {
            self.speed
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            if hash == K_PLAY_PAIN {
                self.native_pain
            } else if hash == K_APPLY_FORCE {
                self.native_push
            } else {
                false
            }
        }
        fn play_pain(&mut self, ped: u64) -> bool {
            self.play_pain_calls.push(ped);
            self.play_pain_ok
        }
        fn apply_force(&mut self, ped: u64, force: [f32; 3]) -> bool {
            self.force_calls.push((ped, force));
            self.force_ok
        }
        fn armour_read(&mut self, _ped: u64) -> Option<[f32; combat::K_ARMOUR_PARTS]> {
            self.armour
        }
        fn armour_write(
            &mut self,
            _ped: u64,
            parts: &[f32; combat::K_ARMOUR_PARTS],
            _was: &[f32; combat::K_ARMOUR_PARTS],
        ) -> bool {
            self.armour_writes.push(*parts);
            if self.armour_write_ok {
                self.armour = Some(*parts);
                true
            } else {
                false
            }
        }
        fn ped_stunned(&mut self, ped: u64) -> Option<bool> {
            self.peds.get(&ped).and_then(|p| p.stunned)
        }
        fn stun_order(&mut self, ped: u64, down: bool) -> bool {
            self.stun_order_calls.push((ped, down));
            self.stun_order_ok
        }
        fn is_weapon_a_gun(&mut self, _weapon: u32) -> Option<bool> {
            self.gun_ok
        }
        fn delete_ped(&mut self, ped: u64) {
            self.delete_calls.push(ped);
            if let Some(p) = self.peds.get_mut(&ped) {
                p.exists = false;
            }
        }
        fn aimsync_shot(&mut self, id: u16, _rm: &mut Remote, at: [f32; 3], now: u64) -> bool {
            self.aimsync_shot_calls.push((id, at, now));
            self.aimsync_shot_result
        }
        fn aimsync_muzzle(
            &mut self,
            ped: u64,
            copy: [f32; 3],
            at: [f32; 3],
            hand: &mut [f32; 3],
            gun: &mut u64,
        ) -> bool {
            self.muzzle_calls.push((ped, copy, at));
            if let Some((h, g)) = self.muzzle_override {
                *hand = h;
                *gun = g;
            }
            self.muzzle_result
        }
        fn npc_damage_on(&mut self) -> bool {
            self.npc_damage
        }
        fn aim_every_ms(&mut self) -> f64 {
            self.aim_every
        }
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.sent.push((kind, body.to_vec()));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn player_remote(ped: u64) -> Remote {
        Remote {
            name: "bob".to_string(),
            kind: K_ENTITY_PLAYER,
            spawned: true,
            ped,
            have_health: true,
            health: 100,
            ..Remote::default()
        }
    }

    fn hurt_blob(from: u16, dmg: u16, weapon: u64) -> Vec<u8> {
        let mut b = vec![0u8; 12];
        b[0..2].copy_from_slice(&from.to_le_bytes());
        b[2..4].copy_from_slice(&dmg.to_le_bytes());
        b[4..12].copy_from_slice(&weapon.to_le_bytes());
        b
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn pvp_rule_names_and_often() {
        let mut c = CombatSync::new();
        assert_eq!(CombatSync::rule_name(PVP_OFF), "off");
        assert_eq!(CombatSync::rule_name(PVP_OPT_IN), "opt-in");
        assert_eq!(CombatSync::rule_name(PVP_ON), "on");
        assert_eq!(CombatSync::rule_name(PVP_TEAMS), "teams");
        assert_eq!(CombatSync::rule_name(9), "?");
        assert!(!c.pvp_on());
        c.srv = true;
        assert!(!c.pvp_on());
        c.rule = PVP_OPT_IN;
        assert!(c.pvp_on());
        c.srv = false;
        assert!(!c.pvp_on());
        assert!(CombatSync::often(0));
        assert!(CombatSync::often(8));
        assert!(!CombatSync::often(9));
        assert!(CombatSync::often(16));
        assert!(!CombatSync::often(17));
    }

    #[test]
    fn lookups_are_checked_once_and_ped_ids_filtered() {
        let mut h = Mock::new();
        h.game_base = 0;
        let mut c = CombatSync::new();
        assert!(!c.has_health(&mut h, 100));
        assert_eq!(c.lookups, 0);
        assert_eq!(
            h.logs,
            vec!["combat: no game image: copies' damage and health are left alone".to_string()]
        );
        h.game_base = 0x1234;
        assert!(!c.has_damage(&mut h, 100));
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        h.bad_rva = Some(K_DAMAGE_PART_RVA);
        let mut c = CombatSync::new();
        assert!(!c.has_health(&mut h, 100));
        assert_eq!(c.lookups, 0);
        assert_eq!(
            h.logs,
            vec![
                "combat: the damage lookup at +0x4F03110 is not what the dump has (deadbeef): copies' damage and health are left alone"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        let mut c = CombatSync::new();
        assert!(c.has_health(&mut h, 100));
        assert!(c.has_damage(&mut h, 100));
        assert_eq!(c.lookups, 1);
        assert_eq!(c.base, 0x1000_0000);
        assert_eq!(
            h.part_calls,
            vec![
                (K_HEALTH_PART_RVA, 0x60001),
                (K_DAMAGE_PART_RVA, 0x60001)
            ]
        );
        h.peds.get_mut(&100).unwrap().id = 0;
        h.part_calls.clear();
        assert!(!c.has_health(&mut h, 100));
        h.peds.get_mut(&100).unwrap().id = 0x10001;
        assert!(!c.has_health(&mut h, 100));
        assert!(h.part_calls.is_empty());
        h.peds.get_mut(&100).unwrap().id = 0x60001;
        h.part_ok.insert(K_HEALTH_PART_RVA, false);
        assert!(!c.has_health(&mut h, 100));
    }

    #[test]
    fn tame_players_npcs_and_resets_on_new_copy() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.add_ped(300, [0.0; 3], 100);
        h.add_ped(400, [0.0; 3], 100);
        let rm = player_remote(200);
        let mut c = CombatSync::new();
        c.tame(&mut h, 2, &rm);
        assert_eq!(h.rel_groups, vec![(200, K_CIVILIANS)]);
        assert_eq!(h.invincible, vec![(200, true)]);
        assert!(h.can_damaged.is_empty());
        assert!(h.proofs.is_empty());
        assert!(h.only_by.is_empty());
        assert_eq!(c.tracks[&2].tamed, 0);
        assert_eq!(c.tracks[&2].ped, 200);
        assert_eq!(c.n.tamed, 1);
        assert_eq!(
            h.logs,
            vec![
                "pvp: player 2 (bob): copy in the civilians' group, invincible (the server's PvP is off or not known) (1 so far)"
                    .to_string()
            ]
        );
        c.tame(&mut h, 2, &rm);
        assert_eq!(h.rel_groups.len(), 1);
        assert_eq!(h.invincible.len(), 1);
        assert_eq!(h.logs.len(), 1);

        c.srv = true;
        c.rule = PVP_ON;
        c.tame(&mut h, 2, &rm);
        assert_eq!(h.rel_groups.len(), 1);
        assert_eq!(h.invincible, vec![(200, true), (200, false)]);
        assert_eq!(h.can_damaged, vec![(200, true)]);
        assert_eq!(h.proofs, vec![200]);
        assert_eq!(h.only_by, vec![(200, true)]);
        assert_eq!(c.tracks[&2].tamed, 1);
        assert_eq!(c.n.tamed, 2);
        assert_eq!(
            h.logs[1],
            "pvp: player 2 (bob): copy in the civilians' group, can be hurt (2 so far)"
        );

        let mut npc = player_remote(300);
        npc.kind = ENTITY_PED;
        npc.name = "npc".to_string();
        c.tame(&mut h, 3, &npc);
        assert_eq!(h.rel_groups.len(), 1);
        assert_eq!(h.invincible.last().copied(), Some((300, true)));
        assert_eq!(c.tracks[&3].tamed, 0);
        assert_eq!(c.n.tamed, 2);
        assert_eq!(h.logs.len(), 2);

        h.npc_damage = true;
        c.tame(&mut h, 3, &npc);
        assert_eq!(h.invincible.last().copied(), Some((300, false)));
        assert_eq!(h.can_damaged.last().copied(), Some((300, true)));
        assert_eq!(h.proofs.last().copied(), Some(300));
        assert_eq!(h.only_by, vec![(200, true)]);
        assert_eq!(c.tracks[&3].tamed, 1);
        assert_eq!(c.n.tamed, 2);
        assert_eq!(h.logs.len(), 2);

        c.tracks.get_mut(&2).unwrap().ped = 999;
        c.tracks.get_mut(&2).unwrap().tamed = 1;
        c.tame(&mut h, 2, &rm);
        assert_eq!(c.tracks[&2].ped, 200);
        assert_eq!(c.tracks[&2].tamed, 1);
        assert_eq!(h.rel_groups.len(), 2);

        let before = (
            h.rel_groups.len(),
            h.invincible.len(),
            h.can_damaged.len(),
            h.only_by.len(),
        );
        let mut off = player_remote(400);
        c.cfg.copy_target = false;
        c.tame(&mut h, 4, &off);
        assert_eq!(
            before,
            (
                h.rel_groups.len(),
                h.invincible.len(),
                h.can_damaged.len(),
                h.only_by.len()
            )
        );
        c.cfg.copy_target = true;
        c.tame(&mut h, K_MIRROR_ID, &off);
        off.spawned = false;
        c.tame(&mut h, 4, &off);
        off.spawned = true;
        off.ped = 401;
        c.tame(&mut h, 4, &off);
        assert_eq!(
            before,
            (
                h.rel_groups.len(),
                h.invincible.len(),
                h.can_damaged.len(),
                h.only_by.len()
            )
        );
    }

    #[test]
    fn hello_clears_state_sends_blob_and_resets_bursts() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        let rm = player_remote(200);
        let mut c = CombatSync::new();
        c.burst_start(&mut h, 2, &rm, 3, 240, [1.0, 2.0, 3.0], 1000);
        assert_eq!(c.bursts[&2].shots.size(), 2);
        c.hurt.given(80, 15, 1000);
        c.srv = true;
        c.rule = PVP_ON;
        c.tracks.insert(2, Track::default());
        h.logs.clear();
        c.hello(&mut h);
        assert!(!c.srv);
        assert_eq!(c.rule, PVP_OFF);
        assert!(c.tracks.is_empty());
        assert!(c.bursts.is_empty());
        assert_eq!(c.burst_counts.invalidated, 2);
        assert_eq!(c.hurt, combat::HurtCheck::default());
        assert_eq!(h.sent, vec![(KIND_HELLO_COMBAT, Vec::new())]);
        assert_eq!(
            h.logs[0],
            "burst: player 2: 2 extra shots skipped (session reset; 2 total)"
        );
        assert_eq!(
            h.logs[1],
            "pvp: copy_target 1, damage_sync 1, damage_by_me 1 (drops of 2+ the damage record puts on us, or on our shot's line), hurt_apply 1 (copies stay invincible until the server says its rule)"
        );
        c.hello(&mut h);
        assert_eq!(h.sent.len(), 2);
        assert_eq!(h.logs.len(), 2);

        let mut h = Mock::new();
        let mut c = CombatSync::new();
        c.cfg.copy_target = false;
        c.cfg.damage_sync = false;
        c.cfg.damage_by_me = 2;
        c.hello(&mut h);
        assert!(h.sent.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "pvp: copy_target 0, damage_sync 0, damage_by_me 2 (only drops of 2+ the game's damage record puts on us), hurt_apply 1 (copies stay invincible until the server says its rule)"
                    .to_string()
            ]
        );
        let mut c = CombatSync::new();
        c.cfg.damage_by_me = 0;
        let mut h = Mock::new();
        c.hello(&mut h);
        assert!(h.logs[0].contains(
            "damage_by_me 0 (the record, our shot's line, a punch in reach or a car we drove past)"
        ));
    }

    #[test]
    fn blow_felt_cries_pushes_and_turns_off_faulted_natives() {
        let mut h = Mock::new();
        h.add_ped(100, [3.0, 4.0, 0.0], 100);
        h.add_ped(200, [0.0, 0.0, 0.0], 100);
        let mut c = CombatSync::new();
        h.play_pain_ok = false;
        c.blow_felt(&mut h, 100, 200, 40);
        assert_eq!(c.pain, 0);
        assert_eq!(c.push, 1);
        assert_eq!(h.play_pain_calls, vec![100]);
        assert_eq!(h.force_calls.len(), 1);
        let force = h.force_calls[0].1;
        assert!(approx(force[0], 4.8) && approx(force[1], 6.4) && approx(force[2], 2.0));
        assert_eq!(
            h.logs[0],
            "combat: PLAY_PAIN faulted (guarded): no cry on a blow from now on"
        );
        h.force_ok = false;
        c.blow_felt(&mut h, 100, 200, 10);
        assert_eq!(c.push, 0);
        assert_eq!(h.play_pain_calls.len(), 1);
        assert_eq!(h.force_calls.len(), 2);
        let force = h.force_calls[1].1;
        assert!(approx(force[0], 2.4) && approx(force[1], 3.2) && approx(force[2], 1.0));
        assert_eq!(
            h.logs[1],
            "combat: APPLY_FORCE_TO_ENTITY faulted (guarded): no push on a blow from now on"
        );
        c.blow_felt(&mut h, 100, 200, 10);
        assert_eq!(h.play_pain_calls.len(), 1);
        assert_eq!(h.force_calls.len(), 2);

        let mut h = Mock::new();
        h.add_ped(100, [3.0, 4.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        h.peds.get_mut(&100).unwrap().in_vehicle = true;
        let mut c = CombatSync::new();
        c.blow_felt(&mut h, 100, 200, 40);
        assert_eq!(h.play_pain_calls, vec![100]);
        assert!(h.force_calls.is_empty());
        c.blow_felt(&mut h, 100, 0, 40);
        c.blow_felt(&mut h, 100, 200, 40);
        assert!(h.force_calls.is_empty());

        let mut h = Mock::new();
        h.add_ped(100, [3.0, 4.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.cfg.melee_react = 0;
        c.blow_felt(&mut h, 100, 200, 40);
        assert!(h.play_pain_calls.is_empty());
        assert!(h.force_calls.is_empty());

        let mut h = Mock::new();
        h.add_ped(100, [3.0, 4.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        h.native_pain = false;
        h.native_push = false;
        let mut c = CombatSync::new();
        c.blow_felt(&mut h, 100, 200, 40);
        assert_eq!(c.pain, 0);
        assert_eq!(c.push, 0);
        assert!(h.play_pain_calls.is_empty());
        assert!(h.force_calls.is_empty());
    }

    #[test]
    fn armour_absorbs_writes_once_broken_and_logs() {
        let mut h = Mock::new();
        h.armour = Some([0.0, 10.0, 0.0, 0.0, 0.0, 0.0]);
        let mut c = CombatSync::new();
        assert_eq!(c.armour_takes(&mut h, 100, 4, 2), 0);
        assert_eq!(h.armour_writes.len(), 1);
        assert_eq!(h.armour_writes[0][1], 6.0);
        assert_eq!(c.armour_said, 1);
        assert_eq!(
            h.logs[0],
            "combat: hurt by player 2: our armour took 4 of 4 (torso now 6; 1 so far)"
        );
        assert_eq!(c.armour_takes(&mut h, 100, 20, 3), 14);
        assert_eq!(h.armour_writes.len(), 2);
        assert_eq!(h.armour_writes[1][1], 0.0);
        assert_eq!(c.armour_said, 2);
        assert_eq!(
            h.logs[1],
            "combat: hurt by player 3: our armour took 6 of 20 (torso now 0; 2 so far)"
        );
        assert_eq!(c.armour_takes(&mut h, 100, 5, 2), 5);
        assert_eq!(h.armour_writes.len(), 2);
        assert_eq!(c.armour_said, 2);

        h.armour = None;
        assert_eq!(c.armour_takes(&mut h, 100, 5, 2), 5);
        assert!(c.armour_broken);
        h.armour = Some([0.0, 50.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(c.armour_takes(&mut h, 100, 5, 2), 5);
        assert_eq!(h.armour_writes.len(), 2);

        let mut h = Mock::new();
        h.armour = Some([0.0, 10.0, 0.0, 0.0, 0.0, 0.0]);
        h.armour_write_ok = false;
        let mut c = CombatSync::new();
        assert_eq!(c.armour_takes(&mut h, 100, 20, 2), 20);
        assert!(c.armour_broken);
        assert_eq!(h.armour_writes.len(), 1);
        assert_eq!(h.logs, vec!["combat: armour off: setting it faulted (guarded)".to_string()]);
    }

    #[test]
    fn stun_step_puts_gets_up_and_breaks_on_faults() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        let mut c = CombatSync::new();
        assert!(c.stun.hit(1000));
        c.stun_ped = 100;
        c.stun_step(&mut h, 100, 1149);
        assert!(h.stun_order_calls.is_empty());
        c.stun_step(&mut h, 100, 1150);
        assert_eq!(h.stun_order_calls, vec![(100, true)]);
        assert_eq!(h.logs, vec!["stun: we go down".to_string()]);
        c.stun_step(&mut h, 100, 5149);
        assert_eq!(h.stun_order_calls.len(), 1);
        c.stun_step(&mut h, 100, 5150);
        assert_eq!(h.stun_order_calls, vec![(100, true), (100, false)]);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[1], "stun: we get up");

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.peds.get_mut(&100).unwrap().stunned = None;
        let mut c = CombatSync::new();
        c.stun.hit(1000);
        c.stun_ped = 100;
        c.stun_step(&mut h, 100, 1150);
        assert!(c.stun_broken);
        assert!(c.stun.hit_at == 0 && c.stun.down_at == 0);
        assert!(h.stun_order_calls.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "stun: IS_PED_BEING_STUNNED faulted (guarded): the stun gun knocks no one down from now on"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.peds.get_mut(&100).unwrap().stunned = Some(true);
        let mut c = CombatSync::new();
        c.stun.hit(1000);
        c.stun_ped = 100;
        c.stun_step(&mut h, 100, 1010);
        assert_eq!(c.stun.left, 1);
        assert!(c.stun.hit_at == 0);
        assert!(h.stun_order_calls.is_empty());
        assert_eq!(
            h.logs,
            vec!["stun: the game put us down by itself (1 so far)".to_string()]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.stun_order_ok = false;
        let mut c = CombatSync::new();
        c.stun.hit(1000);
        c.stun_ped = 100;
        c.stun_step(&mut h, 100, 1150);
        assert_eq!(h.stun_order_calls, vec![(100, true)]);
        assert!(c.stun_broken);
        assert_eq!(
            h.logs,
            vec![
                "stun: putting us down faulted (guarded): the stun gun knocks no one down from now on"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.stun_order_ok = false;
        let mut c = CombatSync::new();
        c.stun.down_at = 1000;
        c.stun_ped = 100;
        c.stun_step(&mut h, 100, 5000);
        assert!(c.stun_broken);
        assert_eq!(h.stun_order_calls, vec![(100, false)]);

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.peds.get_mut(&100).unwrap().in_vehicle = true;
        let mut c = CombatSync::new();
        c.stun.hit(1000);
        c.stun_ped = 100;
        c.stun_step(&mut h, 100, 1200);
        assert!(h.stun_order_calls.is_empty());
        assert!(c.stun.hit_at == 0);
    }

    #[test]
    fn stun_tell_fires_once_and_reports_faults() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0, 5.0, 1.0], 100);
        let mut c = CombatSync::new();
        let mut m = combat::Me::default();
        m.ped = true;
        m.shot = true;
        m.from = [0.0, 0.0, 1.0];
        m.to = [0.0, 20.0, 1.0];
        c.blame.note(1000, &m);
        let mut f = stun::Fire::default();
        assert!(!c.stun_tell(&mut h, &mut f, 200, true, false, 1000));
        assert_eq!(f.shot_at, 1000);
        assert!(f.on_line);
        assert!(c.stun_tell(&mut h, &mut f, 200, false, false, 1250));
        assert!(f.shot_at == 0);
        assert!(!c.stun_tell(&mut h, &mut f, 200, false, false, 1300));

        let mut h = Mock::new();
        h.add_ped(200, [0.0, 5.0, 1.0], 100);
        h.peds.get_mut(&200).unwrap().stunned = None;
        let mut c = CombatSync::new();
        c.blame.note(1000, &m);
        let mut f = stun::Fire::default();
        assert!(!c.stun_tell(&mut h, &mut f, 200, true, false, 1000));
        assert!(c.stun_broken);
        assert_eq!(
            h.logs,
            vec![
                "stun: IS_PED_BEING_STUNNED faulted (guarded): the stun gun knocks no one down from now on"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(200, [0.0, 5.0, 1.0], 100);
        let mut c = CombatSync::new();
        let mut f = stun::Fire::default();
        assert!(!c.stun_tell(&mut h, &mut f, 200, false, false, 1000));
        f.shot_at = 900;
        f.shot(0.3, false, 1000);
        assert_eq!(f.shot_at, 900);
        c.stun_broken = true;
        assert!(!c.stun_tell(&mut h, &mut f, 200, true, false, 1300));
    }

    #[test]
    fn blast_throw_and_step_throw_up_and_break() {
        let mut h = Mock::new();
        h.add_ped(100, [13.0, 4.0, 0.0], 100);
        let mut c = CombatSync::new();
        c.blasts.add(2, [10.0, 0.0, 0.0], 1000);
        c.blast_throw(&mut h, 100, 2, 20, 1000);
        assert_eq!(h.velocity_calls.len(), 1);
        assert_eq!(h.velocity_calls[0].0, 100);
        assert!(h.velocity_calls[0].1[2] > 0.0);
        assert_eq!(h.stun_order_calls, vec![(100, true)]);
        assert_eq!(c.blast.at, 1000);
        assert_eq!(c.blast_ped, 100);
        assert!(h.logs[0].starts_with("blast: player 2's explosion throws us,"));
        assert!(h.logs[0].ends_with("(20 damage)"));
        h.stun_order_ok = false;
        c.blast_step(&mut h, 100, 2800);
        assert_eq!(h.stun_order_calls, vec![(100, true), (100, false)]);
        assert!(c.stun_broken);
        assert_eq!(
            h.logs[1],
            "stun: getting us up faulted (guarded): the stun gun knocks no one down from now on"
        );

        let mut h = Mock::new();
        h.add_ped(100, [13.0, 4.0, 0.0], 100);
        let mut c = CombatSync::new();
        c.blasts.add(2, [10.0, 0.0, 0.0], 1000);
        c.stun.down_at = 1;
        c.blast_throw(&mut h, 100, 2, 20, 1000);
        assert!(h.velocity_calls.is_empty());
        c.stun.down_at = 0;
        c.stun_broken = true;
        c.blast_throw(&mut h, 100, 2, 20, 1000);
        assert!(h.velocity_calls.is_empty());
        c.stun_broken = false;
        h.peds.get_mut(&100).unwrap().in_vehicle = true;
        c.blast_throw(&mut h, 100, 2, 20, 1000);
        assert!(h.velocity_calls.is_empty());
        h.peds.get_mut(&100).unwrap().in_vehicle = false;
        c.blast_throw(&mut h, 100, 2, 10, 1000);
        assert!(h.velocity_calls.is_empty());
        c.blast_throw(&mut h, 100, 2, 20, 1000);
        assert_eq!(h.velocity_calls.len(), 1);
        h.peds.get_mut(&100).unwrap().dead = true;
        assert_eq!(c.blast_step(&mut h, 100, 2800), ());
        assert!(c.blast.at == 0);
    }

    #[test]
    fn on_hurt_applies_or_sets_damage_and_feels_blows_stuns_blasts() {
        let mut h = Mock::new();
        h.add_ped(100, [2.0, 0.0, 0.0], 100);
        h.add_ped(200, [0.0, 0.0, 0.0], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.on_hurt(&mut h, &hurt_blob(2, 20, 0x29E4_8687), 1000, &remotes);
        assert_eq!(h.apply_damage_calls, vec![(100, 20, 200, 0x29E4_8687)]);
        assert_eq!(h.play_pain_calls, vec![100]);
        assert_eq!(h.force_calls.len(), 1);
        let force = h.force_calls[0].1;
        assert!(approx(force[0], 4.0) && approx(force[1], 0.0) && approx(force[2], 1.0));
        assert_eq!(c.hurt_since_guard, 20);
        assert_eq!(c.n.hurts, 1);
        assert_eq!(
            h.logs,
            vec![
                "combat: hurt by player 2 (bob): 20 damage, weapon 0x29E48687 (a blow: felt), health 100 before (1 so far)"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.on_hurt(&mut h, &hurt_blob(2, 20, u64::from(stun::stun_gun())), 1000, &remotes);
        assert_eq!(h.apply_damage_calls, vec![(100, 20, 200, stun::stun_gun())]);
        assert_eq!(c.stun.hit_at, 1000);
        assert_eq!(c.stun_ped, 100);
        assert_eq!(h.logs[0], "stun: player 2's stun gun reached us");
        assert!(h.logs[1].contains("weapon 0x"));

        let mut h = Mock::new();
        h.add_ped(100, [4.0, 0.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.blasts.add(2, [0.0; 3], 1000);
        c.on_hurt(&mut h, &hurt_blob(2, 20, 0x2F82_4957), 1000, &remotes);
        assert_eq!(h.velocity_calls.len(), 1);
        assert_eq!(h.stun_order_calls, vec![(100, true)]);
        assert_eq!(c.blast.at, 1000);
        assert!(h.logs[0].starts_with("blast: player 2's explosion throws us,"));
        assert_eq!(
            h.logs[1],
            "combat: hurt by player 2 (bob): 20 damage, weapon 0x2F824957, health 100 before (1 so far)"
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.cfg.hurt_apply = 0;
        c.on_hurt(&mut h, &hurt_blob(9, 20, 0), 1000, &remotes);
        assert!(h.apply_damage_calls.is_empty());
        assert_eq!(h.set_health_calls, vec![(100, 80, 0)]);
        assert_eq!(c.hurt_since_guard, 20);
        assert_eq!(
            h.logs[0],
            "combat: hurt by player 9 (?): 20 damage, weapon 0x0, health 100 before (1 so far)"
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.cfg.damage_sync = false;
        c.on_hurt(&mut h, &hurt_blob(2, 20, 0), 1000, &remotes);
        assert!(h.apply_damage_calls.is_empty());
        assert!(h.set_health_calls.is_empty());
        assert_eq!(
            h.logs,
            vec!["combat: hurt by player 2 (20 damage) not taken: damage_sync=0".to_string()]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.peds.get_mut(&100).unwrap().dead = true;
        let mut c = CombatSync::new();
        c.on_hurt(&mut h, &hurt_blob(2, 20, 0), 1000, &remotes);
        assert_eq!(
            h.logs,
            vec!["combat: hurt by player 2 (20 damage) not taken: we are dead".to_string()]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.on_hurt(&mut h, &vec![0u8; 11], 1000, &remotes);
        assert_eq!(c.n.hurts, 0);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.on_hurt(&mut h, &hurt_blob(2, 20, 0), 1000, &remotes);
        assert_eq!(h.apply_damage_calls, vec![(100, 20, 0, K_NO_WEAPON)]);
    }

    #[test]
    fn hit_react_cries_pushes_and_stays_quiet_when_still_or_unknown() {
        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        h.add_ped(300, [5.0, 0.0, 0.0], 100);
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        remotes.insert(3, player_remote(300));
        let mut c = CombatSync::new();
        c.tracks.insert(
            3,
            Track {
                ped: 300,
                last_shot: 1500,
                shot_at: [10.0, 0.0, 0.0],
                ..Track::default()
            },
        );
        c.hit_react(&mut h, 2, &rm, 1000, &remotes);
        assert_eq!(c.n.reacts, 0);
        rm.health = 88;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert_eq!(c.n.reacts, 1);
        assert_eq!(h.play_pain_calls, vec![200]);
        assert_eq!(h.force_calls.len(), 1);
        let f = h.force_calls[0].1;
        assert!(approx(f[0], 3.0) && approx(f[1], 0.0) && approx(f[2], 0.75));
        assert_eq!(
            h.logs,
            vec![
                "react: player 2 (bob) lost 12 health (not by us): its copy cries, pushed away from where the hit came from (1 so far)"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        h.add_ped(300, [9.0, 0.0, 0.0], 100);
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        remotes.insert(3, player_remote(300));
        let mut c = CombatSync::new();
        c.hit_react(&mut h, 2, &rm, 1000, &remotes);
        rm.health = 90;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert_eq!(h.force_calls.len(), 1);
        let f = h.force_calls[0].1;
        assert!(approx(f[0], 3.0) && approx(f[1], 0.0) && approx(f[2], 0.75));

        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        let mut c = CombatSync::new();
        c.hit_react(&mut h, 2, &rm, 1000, &remotes);
        rm.health = 90;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert!(h.force_calls.is_empty());
        assert_eq!(
            h.logs[0],
            "react: player 2 (bob) lost 10 health (not by us): its copy cries, not pushed (where from is not known) (1 so far)"
        );

        for still in ["vehicle", "ragdoll", "climbing", "swimming", "stance"] {
            let mut h = Mock::new();
            h.add_ped(200, [10.0, 0.0, 0.0], 100);
            h.add_ped(300, [11.0, 0.0, 0.0], 100);
            if still == "vehicle" {
                h.peds.get_mut(&200).unwrap().in_vehicle = true;
            } else if still == "ragdoll" {
                h.peds.get_mut(&200).unwrap().ragdoll = true;
            } else if still == "climbing" {
                h.peds.get_mut(&200).unwrap().climbing = true;
            } else if still == "swimming" {
                h.peds.get_mut(&200).unwrap().swimming = true;
            }
            let mut remotes = BTreeMap::new();
            let mut rm = player_remote(200);
            if still == "stance" {
                rm.stance = 9;
            }
            remotes.insert(2, rm.clone());
            remotes.insert(3, player_remote(300));
            let mut c = CombatSync::new();
            c.hit_react(&mut h, 2, &rm, 1000, &remotes);
            rm.health = 90;
            c.hit_react(&mut h, 2, &rm, 2000, &remotes);
            assert!(h.force_calls.is_empty(), "{still}");
            assert!(
                h.logs[0].ends_with(", not pushed (seated, down, climbing or swimming) (1 so far)"),
                "{still}: {}",
                h.logs[0]
            );
        }

        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        h.add_ped(300, [8.0, 0.0, 0.0], 100);
        h.play_pain_ok = false;
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        remotes.insert(3, player_remote(300));
        let mut c = CombatSync::new();
        c.hit_react(&mut h, 2, &rm, 1000, &remotes);
        rm.health = 90;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert_eq!(c.react_pain, 0);
        assert_eq!(h.play_pain_calls, vec![200]);
        assert_eq!(h.force_calls.len(), 1);
        assert_eq!(
            h.logs[0],
            "react: PLAY_PAIN faulted on a copy (guarded): no cry on a copy's hit from now on"
        );
        assert!(h.logs[1].contains("its copy does not cry, pushed away"));

        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        let mut c = CombatSync::new();
        c.hit_react(&mut h, 2, &rm, 1000, &remotes);
        rm.health = 90;
        c.tracks.get_mut(&2).unwrap().health.ours_at = 1900;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert_eq!(c.n.reacts, 0);
        c.tracks.get_mut(&2).unwrap().health.ours_at = 0;
        rm.health = 80;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert_eq!(c.n.reacts, 1);
        rm.health = 70;
        c.hit_react(&mut h, 2, &rm, 2500, &remotes);
        assert_eq!(c.n.reacts, 1);

        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        h.peds.get_mut(&200).unwrap().dead = true;
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        let mut c = CombatSync::new();
        c.hit_react(&mut h, 2, &rm, 1000, &remotes);
        rm.health = 90;
        c.hit_react(&mut h, 2, &rm, 2000, &remotes);
        assert_eq!(c.n.reacts, 0);
        assert!(h.play_pain_calls.is_empty());
    }

    #[test]
    fn react_step_says_on_once_and_skips_non_players() {
        let mut h = Mock::new();
        h.add_ped(200, [10.0, 0.0, 0.0], 100);
        let mut remotes = BTreeMap::new();
        let mut rm = player_remote(200);
        remotes.insert(2, rm.clone());
        remotes.insert(K_MIRROR_ID, player_remote(200));
        let mut npc = player_remote(200);
        npc.kind = ENTITY_PED;
        remotes.insert(3, npc);
        let mut off = player_remote(200);
        off.spawned = false;
        remotes.insert(4, off);
        let mut missing = player_remote(999);
        missing.name = "ghost".to_string();
        remotes.insert(5, missing);
        let mut c = CombatSync::new();
        c.react_step(&mut h, 1000, &remotes);
        assert_eq!(c.n.reacts, 0);
        assert_eq!(c.tracks.len(), 1);
        assert!(c.tracks.contains_key(&2));
        assert_eq!(
            h.logs,
            vec![
                "react: on: a player's health dropping by 5 or more, not by us, makes its copy cry and step back from the hit"
                    .to_string()
            ]
        );
        rm.health = 90;
        remotes.insert(2, rm);
        c.react_step(&mut h, 2000, &remotes);
        assert_eq!(c.n.reacts, 1);
        assert_eq!(h.logs.len(), 2);
        assert!(h.logs[1].contains("player 2 (bob) lost 10 health"));
    }

    #[test]
    fn copy_hit_guard_gives_back_copy_damage_and_keeps_real_hurts() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.copy_hit_guard(&mut h, 100, 1000, &remotes);
        assert_eq!(c.guard_last_hp, 100);
        assert_eq!(c.guard_last_me, 100);
        h.damaged.insert((100, 200));
        h.peds.get_mut(&100).unwrap().health = 85;
        c.hurt_since_guard = 10;
        c.copy_hit_guard(&mut h, 100, 1100, &remotes);
        assert_eq!(h.set_health_calls, vec![(100, 90, 0)]);
        assert_eq!(h.clear_damage_calls, vec![100, 100]);
        assert_eq!(c.hurt_since_guard, 0);
        assert_eq!(c.n.copy_hits_undone, 1);
        assert_eq!(c.guard_last_hp, 90);
        assert_eq!(
            h.logs,
            vec![
                "combat: the copy of player 2 (bob) took 5 health from us here: given back (its player's game reports its real hits; 1 so far)"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        let mut car = player_remote(200);
        car.kind = ENTITY_VEHICLE;
        car.name = "car".to_string();
        remotes.insert(2, car);
        let mut c = CombatSync::new();
        c.copy_hit_guard(&mut h, 100, 1000, &remotes);
        h.damaged.insert((100, 200));
        h.peds.get_mut(&100).unwrap().health = 95;
        c.copy_hit_guard(&mut h, 100, 1100, &remotes);
        assert_eq!(h.set_health_calls, vec![(100, 100, 0)]);
        assert_eq!(h.clear_damage_calls, vec![100]);
        assert_eq!(
            h.logs,
            vec![
                "combat: the copy of car 2 (car) took 5 health from us here: given back (its player's game reports its real hits; 1 so far)"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.copy_hit_guard(&mut h, 100, 1000, &remotes);
        h.damaged.insert((100, 200));
        h.peds.get_mut(&100).unwrap().health = 90;
        c.hurt_since_guard = 10;
        c.copy_hit_guard(&mut h, 100, 1100, &remotes);
        assert!(h.set_health_calls.is_empty());
        assert_eq!(h.clear_damage_calls, vec![100]);
        assert_eq!(c.guard_last_hp, 90);
        assert_eq!(c.hurt_since_guard, 0);

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.copy_hit_guard(&mut h, 100, 1000, &remotes);
        h.peds.get_mut(&100).unwrap().health = 80;
        c.copy_hit_guard(&mut h, 100, 1100, &remotes);
        assert!(h.set_health_calls.is_empty());
        assert_eq!(c.guard_last_hp, 80);

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.copy_hit_guard(&mut h, 100, 1000, &remotes);
        h.damaged.insert((100, 200));
        h.peds.get_mut(&100).unwrap().health = 0;
        h.peds.get_mut(&100).unwrap().dead = true;
        c.copy_hit_guard(&mut h, 100, 1100, &remotes);
        assert!(h.set_health_calls.is_empty());
        assert_eq!(c.guard_last_hp, -1);

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.cfg.copy_hit_guard = false;
        c.guard_last_hp = 50;
        h.damaged.insert((100, 200));
        h.peds.get_mut(&100).unwrap().health = 10;
        c.copy_hit_guard(&mut h, 100, 1100, &remotes);
        assert_eq!(c.guard_last_hp, -1);
        assert!(h.set_health_calls.is_empty());
        assert!(h.clear_damage_calls.is_empty());

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 100);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        let mut c = CombatSync::new();
        c.copy_hit_guard(&mut h, 100, 1000, &remotes);
        h.damaged.insert((100, 200));
        h.add_ped(101, [0.0; 3], 80);
        c.copy_hit_guard(&mut h, 101, 1100, &remotes);
        assert!(h.set_health_calls.is_empty());
        assert_eq!(c.guard_last_me, 101);
        assert_eq!(c.guard_last_hp, 80);
        c.hurt_since_guard = 5;
        c.copy_hit_guard(&mut h, 0, 1200, &remotes);
        assert_eq!(c.guard_last_hp, -1);
        assert_eq!(c.hurt_since_guard, 5);
    }

    #[test]
    fn note_me_blames_weapon_blows_shots_and_the_car() {
        let mut h = Mock::new();
        h.add_ped(100, [1.0, 2.0, 3.0], 100);
        h.weapon.insert(100, 0xA271_9263);
        h.melee_on = true;
        h.melee_now_val = (true, false);
        let mut c = CombatSync::new();
        c.note_me(&mut h, 100, 1000);
        assert!(c.blame.ped);
        assert_eq!(c.blame.pos, [1.0, 2.0, 3.0]);
        assert_eq!(c.blame.weapon, 0);
        assert!(c.blame.melee_hit(&[1.0, 2.0, 3.0], 1000));
        assert!(c.blame.last_shot().is_none());
        assert!(!c.blame.rammed(&[1.0, 2.0, 3.0], 1000));

        h.add_ped(300, [5.0, 6.0, 7.0], 100);
        h.peds.get_mut(&100).unwrap().in_vehicle = true;
        h.peds.get_mut(&100).unwrap().coords = [5.0, 6.0, 7.0];
        h.weapon.insert(100, 0x2F82_4957);
        h.vehicle_using = Some(300);
        h.seat_ped = Some((300, -1, 100));
        h.speed = 5.0;
        h.shooting.insert(100);
        h.aim = [10.0, 6.0, 7.0];
        c.note_me(&mut h, 100, 2000);
        assert!(c.blame.ped);
        assert!(c.blame.in_vehicle);
        assert_eq!(c.blame.weapon, 0x2F82_4957);
        let mut from = [0.0f32; 3];
        combat::muzzle(&[5.0, 6.0, 7.0], &[10.0, 6.0, 7.0], &mut from);
        let (when, shot_from, shot_to) = c.blame.last_shot().unwrap();
        assert_eq!(when, 2000);
        assert!(approx(shot_from[0], from[0]) && approx(shot_from[2], from[2]));
        assert_eq!(shot_to, [10.0, 6.0, 7.0]);
        assert!(c.blame.rammed(&[5.0, 7.0, 7.0], 2000));

        h.seat_ped = Some((300, -1, 999));
        let mut c = CombatSync::new();
        c.note_me(&mut h, 100, 3000);
        assert!(c.blame.ped);
        assert!(c.blame.in_vehicle);
        assert!(!c.blame.rammed(&[5.0, 6.0, 7.0], 3000));

        h.peds.get_mut(&100).unwrap().dead = true;
        let mut c = CombatSync::new();
        c.note_me(&mut h, 100, 4000);
        assert!(!c.blame.ped);
        assert!(c.blame.last_shot().is_none());
        assert!(!c.blame.rammed(&[5.0, 6.0, 7.0], 4000));

        let mut h = Mock::new();
        h.add_ped(100, [1.0, 2.0, 3.0], 100);
        h.weapon.insert(100, 0x29E4_8687);
        h.melee_on = true;
        h.melee_now_val = (false, false);
        let mut c = CombatSync::new();
        c.note_me(&mut h, 100, 1000);
        assert!(c.blame.melee_hit(&[1.0, 2.0, 3.0], 1000));
    }

    #[test]
    fn step_reports_weapon_melee_and_car_hits_on_copies() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 100);
        h.weapon.insert(100, 0x2F82_4957);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        assert!(h.sent.is_empty());
        h.peds.get_mut(&200).unwrap().health = 90;
        h.damaged.insert((200, 100));
        c.step(&mut h, 100, 700, &mut remotes);
        assert!(h.sent.is_empty());
        assert_eq!(h.peds[&200].health, 100);
        assert!(h.clear_damage_calls.contains(&200));
        c.step(&mut h, 100, 900, &mut remotes);
        assert_eq!(h.sent.len(), 1);
        assert_eq!(h.sent[0].0, KIND_HIT);
        assert_eq!(
            h.sent[0].1,
            hit_body(2, 10, 0x2F82_4957).to_vec()
        );
        assert_eq!(c.n.hits, 1);
        assert_eq!(c.n.damage, 10);
        assert!(h.logs.iter().any(|l| l
            == "combat: hit player 2 (bob): 10 damage by our weapon (damage record named us: yes; 1 hits, 10 damage so far)"));

        let mut h = Mock::new();
        h.add_ped(100, [1.0, 0.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        h.melee_on = true;
        h.melee_now_val = (true, false);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        h.peds.get_mut(&200).unwrap().health = 90;
        c.step(&mut h, 100, 700, &mut remotes);
        c.step(&mut h, 100, 900, &mut remotes);
        assert_eq!(h.sent.len(), 1);
        assert_eq!(
            h.sent[0].1,
            hit_body(2, 10, 0xA271_9263).to_vec()
        );
        assert!(h.logs.iter().any(|l| l
            == "combat: hit player 2 (bob): 10 damage by our blow (damage record named us: no; 1 hits, 10 damage so far)"));

        let mut h = Mock::new();
        h.add_ped(100, [10.0, 0.0, 0.0], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 100);
        h.add_ped(300, [10.0, 0.0, 0.0], 100);
        h.peds.get_mut(&100).unwrap().in_vehicle = true;
        h.vehicle_using = Some(300);
        h.seat_ped = Some((300, -1, 100));
        h.speed = 10.0;
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        h.peds.get_mut(&200).unwrap().health = 90;
        h.damaged.insert((200, 300));
        c.step(&mut h, 100, 700, &mut remotes);
        c.step(&mut h, 100, 900, &mut remotes);
        assert_eq!(h.sent.len(), 1);
        assert_eq!(h.sent[0].1, hit_body(2, 10, 0).to_vec());
        assert!(h.logs.iter().any(|l| l
            == "combat: hit player 2 (bob): 10 damage by our car (damage record named us: yes; 1 hits, 10 damage so far)"));
    }

    #[test]
    fn step_logs_under_min_unconfirmed_and_unheld() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 100);
        h.weapon.insert(100, 0x2F82_4957);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        h.peds.get_mut(&200).unwrap().health = 99;
        h.damaged.insert((200, 100));
        c.step(&mut h, 100, 700, &mut remotes);
        assert_eq!(c.n.under_min, 1);
        assert!(h.sent.is_empty());
        assert!(h.logs.iter().any(|l| l
            == "combat: player 2 (bob): its copy lost 1 here, near us: NOT counted as our hit (under 2; damage_by_me=1; 1 so far)"));
        assert_eq!(h.peds[&200].health, 100);

        let mut h = Mock::new();
        h.add_ped(100, [1.0, 0.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        h.weapon.insert(100, 0x5595_784F);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        c.cfg.damage_by_me = 2;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        h.peds.get_mut(&200).unwrap().health = 90;
        c.step(&mut h, 100, 700, &mut remotes);
        assert_eq!(c.n.unconfirmed, 1);
        assert!(h.sent.is_empty());
        assert!(h.logs.iter().any(|l| l
            == "combat: player 2 (bob): its copy lost 10 here, near us: NOT counted as our hit (the game's damage record did not name us; damage_by_me=2; 1 so far)"));

        let mut h = Mock::new();
        h.add_ped(100, [1.0, 0.0, 0.0], 100);
        h.add_ped(200, [0.0; 3], 100);
        h.weapon.insert(100, 0x5595_784F);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        h.peds.get_mut(&200).unwrap().health = 90;
        c.step(&mut h, 100, 700, &mut remotes);
        assert_eq!(c.n.unconfirmed, 1);
        assert!(h.logs.iter().any(|l| l
            == "combat: player 2 (bob): its copy lost 10 here, near us: NOT counted as our hit (the game's damage record did not name us and no shot of ours passed by; damage_by_me=1; 1 so far)"));

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [0.0; 3], 80);
        h.health_sticks = false;
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        assert_eq!(c.n.unheld, 1);
        assert!(h.logs.iter().any(|l| l
            == "combat: player 2 (bob): its health 100 did not hold on the copy (1 so far)"));
    }

    #[test]
    fn step_death_kills_once_respawns_and_deletes_frozen_copies() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 100);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        remotes.get_mut(&2).unwrap().dead = true;
        c.step(&mut h, 100, 600, &mut remotes);
        assert_eq!(h.invincible.last().copied(), Some((200, false)));
        assert_eq!(c.tracks[&2].tamed, 2);
        assert_eq!(c.n.killed, 1);
        assert_eq!(h.peds[&200].health, 0);
        assert_eq!(
            h.logs.iter().filter(|l| l.contains("is dead: its copy falls")).count(),
            1
        );
        assert!(h.logs.iter().any(|l| l
            == "death: player 2 (bob) is dead: its copy falls and stays down (1 so far)"));
        c.step(&mut h, 100, 700, &mut remotes);
        assert_eq!(c.n.killed, 1);
        assert_eq!(
            h.logs.iter().filter(|l| l.contains("is dead: its copy falls")).count(),
            1
        );

        remotes.get_mut(&2).unwrap().dead = false;
        c.step(&mut h, 100, 1000, &mut remotes);
        assert_eq!(c.n.respawned, 0);
        c.step(&mut h, 100, 1399, &mut remotes);
        assert_eq!(c.n.respawned, 0);
        assert!(h.delete_calls.is_empty());
        c.step(&mut h, 100, 1400, &mut remotes);
        assert_eq!(c.n.respawned, 1);
        assert_eq!(h.delete_calls, vec![200]);
        assert!(!remotes[&2].spawned);
        assert_eq!(remotes[&2].ped, 0);
        assert_eq!(remotes[&2].next_spawn_try, 1400);
        assert!(!c.tracks.contains_key(&2));
        assert!(h.logs.iter().any(|l| l
            == "death: player 2 (bob) is alive but its copy is dead here: made again (1 so far)"));

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 0);
        h.peds.get_mut(&200).unwrap().dead = true;
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        c.step(&mut h, 100, 1999, &mut remotes);
        assert_eq!(c.n.respawned, 0);
        c.step(&mut h, 100, 2000, &mut remotes);
        assert_eq!(c.n.respawned, 1);
        assert_eq!(h.delete_calls, vec![200]);

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 100);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 500, &mut remotes);
        let rm = remotes.get_mut(&2).unwrap();
        rm.frozen = true;
        rm.struck = true;
        rm.move_misses = 3;
        c.step(&mut h, 100, 700, &mut remotes);
        assert_eq!(h.delete_calls, vec![200]);
        let rm = &remotes[&2];
        assert!(!rm.frozen && !rm.struck);
        assert_eq!(rm.move_misses, 0);
        assert_eq!(rm.frozen_at, 700);
        assert!(!rm.spawned);
        assert_eq!(rm.ped, 0);
        assert_eq!(rm.next_spawn_try, 700);
        assert!(!c.tracks.contains_key(&2));
        assert!(h.logs.iter().any(|l| l.starts_with(
            "melee: player 2 (bob)'s copy starts no move since it was struck (3 missed): made again"
        )));
    }

    #[test]
    fn step_npc_hits_and_missing_health_parts() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(300, [50.0, 0.0, 0.0], 100);
        h.npc_damage = true;
        h.weapon.insert(100, 0x2F82_4957);
        let mut c = CombatSync::new();
        let mut remotes = BTreeMap::new();
        let mut npc = player_remote(300);
        npc.kind = ENTITY_PED;
        npc.name = "ped".to_string();
        remotes.insert(3, npc);
        c.step(&mut h, 100, 500, &mut remotes);
        h.peds.get_mut(&300).unwrap().health = 90;
        h.damaged.insert((300, 100));
        c.step(&mut h, 100, 700, &mut remotes);
        c.step(&mut h, 100, 900, &mut remotes);
        assert_eq!(h.sent.len(), 1);
        assert_eq!(h.sent[0].0, KIND_NPC_HIT);
        assert_eq!(h.sent[0].1, hit_body(3, 10, 0x2F82_4957).to_vec());
        assert_eq!(c.npc_hit_at[&3], 900);
        assert_eq!(c.n.npc_hits, 1);
        assert_eq!(c.n.npc_damage, 10);
        assert!(h.logs.iter().any(|l| l
            == "npcs: hit person 3: 10 damage by our weapon (1 hits, 10 damage so far)"));

        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(300, [50.0, 0.0, 0.0], 100);
        h.npc_damage = true;
        h.weapon.insert(100, 0x2F82_4957);
        h.part_ok.insert(K_HEALTH_PART_RVA, false);
        let mut c = CombatSync::new();
        let mut remotes = BTreeMap::new();
        let mut npc = player_remote(300);
        npc.kind = ENTITY_PED;
        npc.name = "ped".to_string();
        remotes.insert(3, npc);
        c.step(&mut h, 100, 500, &mut remotes);
        assert_eq!(c.n.npc_no_part, 1);
        assert_eq!(c.n.no_part, 0);
        assert!(h.logs.iter().any(|l| l
            == "npcs: person 3's copy has no health part: its owner's health is not put on it; our hits on it still count (1 copies so far)"));
        h.peds.get_mut(&300).unwrap().health = 90;
        h.damaged.insert((300, 100));
        c.step(&mut h, 100, 700, &mut remotes);
        assert_eq!(c.n.npc_no_part, 1);
        assert_eq!(c.n.no_part, 0);
        assert!(h.set_health_calls.is_empty());
        assert_eq!(h.logs.iter().filter(|l| l.contains("has no health part")).count(), 1);
    }

    #[test]
    fn step_tells_the_stun_gun_hit_once() {
        let mut h = Mock::new();
        h.add_ped(100, [0.0; 3], 100);
        h.add_ped(200, [50.0, 0.0, 0.0], 100);
        let mut c = CombatSync::new();
        c.srv = true;
        c.rule = PVP_ON;
        c.tracks.insert(
            2,
            Track {
                ped: 200,
                stun_fire: stun::Fire {
                    shot_at: 1000,
                    on_line: true,
                    ..stun::Fire::default()
                },
                ..Track::default()
            },
        );
        let mut remotes = BTreeMap::new();
        remotes.insert(2, player_remote(200));
        c.step(&mut h, 100, 1300, &mut remotes);
        assert_eq!(h.sent.len(), 1);
        assert_eq!(h.sent[0].0, KIND_HIT);
        assert_eq!(
            h.sent[0].1,
            hit_body(2, 1, u64::from(stun::stun_gun())).to_vec()
        );
        assert_eq!(c.stun_told, 1);
        assert_eq!(c.tracks[&2].stun_fire.shot_at, 0);
        assert!(h.logs.iter().any(|l| l
            == "stun: our stun gun reached player 2 (bob): told (1 so far)"));
        c.step(&mut h, 100, 1320, &mut remotes);
        assert_eq!(h.sent.len(), 1);
    }

    #[test]
    fn shot_play_skips_bad_shots_and_counts_reasons() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        c.shot_play(&mut h, K_MIRROR_ID, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skipped, 0);
        let mut npc = rm.clone();
        npc.kind = ENTITY_PED;
        c.shot_play(&mut h, 2, &mut npc, [1.0, 0.0, 0.0], 1000);
        assert_eq!(npc.sync.skipped, 0);

        c.cfg.shot_sync = false;
        let mut rm = player_remote(200);
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!((rm.sync.skipped, rm.sync.skipped_new, rm.sync.skip_why[SKIP_OFF]), (1, 1, 1));
        assert_eq!((c.shots.skipped, c.shots.played), (1, 0));
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob): a shot NOT shown: shot_sync off (1 not shown so far)"
        );

        c.cfg.shot_sync = true;
        let mut rm = player_remote(200);
        rm.spawned = false;
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skip_why[SKIP_NO_COPY], 1);
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob): a shot NOT shown: no copy here (2 not shown so far)"
        );

        let mut h = Mock::new();
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skip_why[SKIP_NO_COPY], 1);
        assert_eq!(c.shot_said, true);
        assert_eq!(
            h.logs,
            vec![
                "shot: on (shot_sync=1): the others' shots fire a bullet of 0 damage from their copy"
                    .to_string(),
                "shot: player 2 (bob): a shot NOT shown: no copy here (1 not shown so far)"
                    .to_string()
            ]
        );

        h.add_ped(200, [0.0; 3], 100);
        h.peds.get_mut(&200).unwrap().dead = true;
        let mut rm = player_remote(200);
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skip_why[SKIP_DEAD], 1);
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob): a shot NOT shown: copy dead (2 not shown so far)"
        );

        h.peds.get_mut(&200).unwrap().dead = false;
        h.peds.get_mut(&200).unwrap().in_vehicle = true;
        c.cfg.shot_vehicle = false;
        let mut rm = player_remote(200);
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skip_why[SKIP_VEHICLE], 1);
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob): a shot NOT shown: copy in a vehicle (3 not shown so far)"
        );
        c.cfg.shot_vehicle = true;

        let mut rm = player_remote(200);
        c.shot_play(&mut h, 2, &mut rm, [f32::NAN, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skip_why[SKIP_BAD], 1);

        h.peds.get_mut(&200).unwrap().in_vehicle = false;
        let mut rm = player_remote(200);
        rm.sync.shot_t = 100;
        rm.sync.last_shot_t = 80;
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skip_why[SKIP_TOO_SOON], 1);
        assert_eq!(rm.sync.shown, 0);
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob): a shot NOT shown: under 40 ms after the last (5 not shown so far)"
        );

        let mut rm = player_remote(200);
        rm.sync.shot_t = 100;
        rm.sync.last_shot_t = 60;
        h.gun_ok = Some(false);
        h.add_ped(300, [0.0; 3], 0);
        rm.weapon = 0x2F82_4957;
        c.shot_play(&mut h, 2, &mut rm, [1.0, 0.0, 0.0], 1000);
        assert_eq!(rm.sync.skipped, 0);
        assert_eq!(rm.sync.shown, 1);
        assert_eq!(rm.sync.last_shot_t, 100);
        assert_eq!(c.shots.played, 0);
        assert_eq!(c.shots.skipped, 5);
    }

    #[test]
    fn shot_play_on_foot_car_cover_and_muzzle_paths() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.add_ped(300, [5.0, 0.0, 0.0], 0);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        rm.sync.shot_t = 500;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert_eq!(
            h.logs[0],
            "shot: on (shot_sync=1): the others' shots fire a bullet of 0 damage from their copy"
        );
        assert_eq!(rm.sync.last_shot_t, 500);
        assert_eq!((rm.sync.shown, rm.sync.shown_new, rm.sync.from_hand), (1, 1, 1));
        assert_eq!(c.shots.played, 1);
        let mut hand = [0.0f32; 3];
        let mut heading = 0.0f32;
        combat::gun_hand(&[0.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &mut hand, &mut heading);
        assert_eq!(h.heading_calls, vec![(200, heading)]);
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(h.bullet_calls[0].1, [10.0, 0.0, 0.0]);
        assert_eq!(h.bullet_calls[0].2, 0x2F82_4957);
        assert_eq!(h.bullet_calls[0].3, 0);
        assert!(approx(h.bullet_calls[0].0[0], hand[0]));
        assert!(approx(h.bullet_calls[0].0[1], hand[1]));
        assert!(approx(h.bullet_calls[0].0[2], hand[2]));
        assert_eq!(h.aimsync_shot_calls.len(), 1);
        assert_eq!(h.aimsync_shot_calls[0].0, 2);
        assert_eq!(h.aimsync_shot_calls[0].2, 1000);
        assert_eq!(
            h.logs[1],
            format!(
                "shot: player 2 (bob) fires at 10.0 0.0 0.0, weapon 0x2F824957, from the gun hand {:.1} {:.1} {:.1} (1 shown so far)",
                hand[0], hand[1], hand[2]
            )
        );
        let t = c.tracks.get(&2).unwrap();
        assert_eq!(t.last_shot, 1000);
        assert_eq!(t.shot_at, [10.0, 0.0, 0.0]);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.aimsync_shot_result = true;
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert_eq!(h.aimsync_shot_calls.len(), 1);
        assert!(h.heading_calls.is_empty());
        assert!(h.bullet_calls.is_empty());
        assert_eq!(rm.sync.from_hand, 0);
        assert_eq!(c.shots.played, 1);
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob) fires at 10.0 0.0 0.0 with its own weapon (1 shown so far)"
        );

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        rm.stance = 9;
        h.aimsync_shot_result = true;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert!(h.aimsync_shot_calls.is_empty());
        assert!(h.heading_calls.is_empty());
        assert_eq!(h.bullet_calls.len(), 1);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(false);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert_eq!(h.heading_calls.len(), 1);
        assert!(h.muzzle_calls.is_empty());
        assert!(h.bullet_calls.is_empty());
        assert_eq!(rm.sync.from_hand, 0);
        assert_eq!(rm.sync.shown, 1);
        assert_eq!(c.shots.played, 0);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(false);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(h.bullet_calls[0].2, K_DEFAULT_GUN);
        assert_eq!(rm.sync.last_shot_t, 1);

        let mut h = Mock::new();
        h.add_ped(200, [5.0, 0.0, 0.0], 100);
        h.peds.get_mut(&200).unwrap().in_vehicle = true;
        h.add_ped(300, [5.0, 0.0, 0.0], 0);
        h.vehicle_using = Some(300);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        h.muzzle_override = Some(([1.0, 2.0, 3.0], 777));
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert!(h.aimsync_shot_calls.is_empty());
        assert!(h.heading_calls.is_empty());
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(h.bullet_calls[0].0, [1.0, 2.0, 3.0]);
        assert_eq!(h.bullet_calls[0].2, 0x2F82_4957);
        assert_eq!(h.bullet_calls[0].3, 300);
        assert_eq!(rm.sync.from_hand, 1);
        assert_eq!(c.shots.played, 1);
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob) fires from its car at 10.0 0.0 0.0, weapon 0x2F824957 (1 shown so far)"
        );

        let mut h = Mock::new();
        h.add_ped(200, [5.0, 0.0, 0.0], 100);
        h.peds.get_mut(&200).unwrap().in_vehicle = true;
        h.gun_ok = Some(false);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert!(h.bullet_calls.is_empty());
        assert!(h.muzzle_calls.is_empty());
        assert_eq!(rm.sync.from_hand, 0);
        assert_eq!(rm.sync.shown, 1);
        assert_eq!(c.shots.played, 0);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(true);
        h.muzzle_result = true;
        h.muzzle_override = Some(([1.0, 2.0, 3.0], 888));
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        rm.aim_state_on = true;
        rm.aim_ped = 200;
        c.shot_play(&mut h, 2, &mut rm, [10.0, 0.0, 0.0], 1000);
        assert!(h.heading_calls.is_empty());
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(h.bullet_calls[0].0, [1.0, 2.0, 3.0]);
        assert_eq!(h.bullet_calls[0].3, 888);
        assert_eq!(rm.sync.from_hand, 0);
    }

    #[test]
    fn burst_start_replaces_overflows_resets_and_forgets() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.cfg.shot_sync = false;
        let rm = player_remote(200);
        c.burst_start(&mut h, 2, &rm, 3, 240, [1.0, 2.0, 3.0], 1000);
        assert!(c.bursts.is_empty());
        c.cfg.shot_sync = true;
        c.burst_start(&mut h, K_MIRROR_ID, &rm, 3, 240, [1.0, 2.0, 3.0], 1000);
        let mut npc = rm.clone();
        npc.kind = ENTITY_PED;
        c.burst_start(&mut h, 2, &npc, 3, 240, [1.0, 2.0, 3.0], 1000);
        assert!(c.bursts.is_empty());

        c.burst_start(&mut h, 2, &rm, 3, 240, [1.0, 2.0, 3.0], 1000);
        assert_eq!(c.bursts[&2].ped, 200);
        assert_eq!(c.bursts[&2].shots.size(), 2);
        let mut moved = rm.clone();
        moved.ped = 201;
        c.burst_start(&mut h, 2, &moved, 2, 200, [4.0, 5.0, 6.0], 1100);
        assert_eq!(c.burst_counts.invalidated, 2);
        assert_eq!(c.bursts[&2].ped, 201);
        assert_eq!(c.bursts[&2].shots.size(), 1);
        assert_eq!(
            h.logs[0],
            "burst: player 2: 2 extra shots skipped (copy replaced; 2 total)"
        );
        c.reset_bursts(&mut h);
        assert!(c.bursts.is_empty());
        assert_eq!(c.burst_counts.invalidated, 3);
        assert_eq!(
            h.logs[1],
            "burst: player 2: 1 extra shots skipped (session reset; 3 total)"
        );

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        let mut c = CombatSync::new();
        c.tracks.insert(2, Track { ped: 200, ..Track::default() });
        c.burst_start(&mut h, 2, &rm, 2, 200, [1.0, 2.0, 3.0], 1000);
        c.forget(&mut h, 2);
        assert!(!c.tracks.contains_key(&2));
        assert!(c.bursts.is_empty());
        assert_eq!(c.burst_counts.invalidated, 1);
        assert_eq!(
            h.logs,
            vec!["burst: player 2: 1 extra shots skipped (copy removed; 1 total)".to_string()]
        );

        let mut h = Mock::new();
        let mut c = CombatSync::new();
        for _ in 0..8 {
            c.burst_start(&mut h, 2, &rm, 2, 200, [1.0, 2.0, 3.0], 1000);
        }
        assert_eq!(c.bursts[&2].shots.size(), 8);
        c.burst_start(&mut h, 2, &rm, 3, 200, [1.0, 2.0, 3.0], 1000);
        assert_eq!(c.burst_counts.overflow, 2);
        assert_eq!(
            h.logs,
            vec!["burst: player 2: 2 extra shots skipped (queue full; 2 total)".to_string()]
        );
    }

    #[test]
    fn burst_drops_logs_early_and_at_powers_of_two() {
        let mut h = Mock::new();
        let mut total = 0u32;
        for _ in 0..16 {
            CombatSync::burst_drops(&mut h, 2, 1, &mut total, "test");
        }
        assert_eq!(total, 16);
        assert_eq!(h.logs.len(), 9);
        assert_eq!(h.logs[0], "burst: player 2: 1 extra shots skipped (test; 1 total)");
        assert_eq!(h.logs[7], "burst: player 2: 1 extra shots skipped (test; 8 total)");
        assert_eq!(h.logs[8], "burst: player 2: 1 extra shots skipped (test; 16 total)");
        CombatSync::burst_drops(&mut h, 2, 0, &mut total, "test");
        assert_eq!(total, 16);
        assert_eq!(h.logs.len(), 9);
    }

    #[test]
    fn burst_step_drops_invalid_expires_and_fires_live_shots() {
        let rm = player_remote(200);
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1000);
        let mut remotes = BTreeMap::new();
        c.burst_step(&mut h, 1100, &mut remotes);
        assert!(c.bursts.is_empty());
        assert_eq!(c.burst_counts.invalidated, 1);
        assert_eq!(
            h.logs,
            vec!["burst: player 2: 1 extra shots skipped (copy or sync no longer active; 1 total)".to_string()]
        );

        let mut c = CombatSync::new();
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1000);
        remotes.insert(2, rm.clone());
        c.cfg.shot_sync = false;
        c.burst_step(&mut h, 1100, &mut remotes);
        assert!(c.bursts.is_empty());
        assert_eq!(c.burst_counts.invalidated, 1);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1000);
        let mut remotes = BTreeMap::new();
        remotes.insert(2, rm.clone());
        c.burst_step(&mut h, 1100, &mut remotes);
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(c.burst_counts.submitted, 1);
        assert_eq!(c.bursts.len(), 0);
        let mut hand = [0.0f32; 3];
        let mut heading = 0.0f32;
        combat::gun_hand(&[0.0, 0.0, 0.0], &[10.0, 0.0, 0.0], &mut hand, &mut heading);
        let shot = &h.bullet_calls[0];
        assert_eq!(shot.1, [10.0, 0.0, 0.0]);
        assert_eq!(shot.2, 0x2F82_4957);
        assert_eq!(shot.3, 0);
        assert!(approx(shot.0[0], hand[0]) && approx(shot.0[1], hand[1]));
        assert_eq!(
            h.logs.last().unwrap(),
            "shot: player 2 (bob): one more shot of its burst at 10.0 0.0 0.0 (the SHOOT's point; 1 such shots so far)"
        );
        assert_eq!(c.tracks[&2].last_shot, 1100);
        assert_eq!(c.tracks[&2].shot_at, [10.0, 0.0, 0.0]);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        let mut rm = player_remote(200);
        rm.weapon = 0x2F82_4957;
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 1000;
        rm.aim_prev = [15.0, 0.0, 0.0];
        rm.aim_prev_when = 900;
        rm.shot_at = [10.0, 0.0, 0.0];
        rm.shot_at_when = 900;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, rm.clone());
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1100);
        c.burst_step(&mut h, 1200, &mut remotes);
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(h.bullet_calls[0].1, [24.0, 0.0, 0.0]);
        assert_eq!(c.burst_counts.submitted, 1);
        assert!(h.logs.last().unwrap().contains("(where it aims now; 1 such shots so far)"));
        assert_eq!(c.tracks[&2].shot_at, [24.0, 0.0, 0.0]);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.peds.get_mut(&200).unwrap().in_vehicle = true;
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        c.cfg.shot_vehicle = false;
        let mut remotes = BTreeMap::new();
        remotes.insert(2, rm.clone());
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1000);
        c.burst_step(&mut h, 1100, &mut remotes);
        assert!(h.bullet_calls.is_empty());
        assert_eq!(c.burst_counts.invalidated, 1);
        assert!(c.bursts.is_empty());
        assert_eq!(
            h.logs.last().unwrap(),
            "burst: player 2: 1 extra shots skipped (vehicle shots disabled; 1 total)"
        );

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(true);
        let mut c = CombatSync::new();
        let mut remotes = BTreeMap::new();
        remotes.insert(2, rm.clone());
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1000);
        c.burst_step(&mut h, 1281, &mut remotes);
        assert!(h.bullet_calls.is_empty());
        assert_eq!(c.burst_counts.expired, 1);
        assert!(c.bursts.is_empty());
        assert_eq!(
            h.logs.last().unwrap(),
            "burst: player 2: 1 extra shots skipped (playback deadline; 1 total)"
        );

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.peds.get_mut(&200).unwrap().in_vehicle = true;
        h.add_ped(300, [0.0; 3], 0);
        h.vehicle_using = Some(300);
        h.gun_ok = Some(true);
        h.muzzle_override = Some(([1.0, 1.0, 1.0], 777));
        let mut c = CombatSync::new();
        let mut remotes = BTreeMap::new();
        remotes.insert(2, rm.clone());
        c.burst_start(&mut h, 2, &rm, 2, 200, [10.0, 0.0, 0.0], 1000);
        c.burst_step(&mut h, 1100, &mut remotes);
        assert_eq!(h.bullet_calls.len(), 1);
        assert_eq!(h.bullet_calls[0].0, [1.0, 1.0, 1.0]);
        assert_eq!(h.bullet_calls[0].3, 300);

        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 100);
        h.gun_ok = Some(false);
        let mut c = CombatSync::new();
        assert!(CombatSync::bullet_weapon(&mut h, 0));
        assert!(!CombatSync::bullet_weapon(&mut h, 0x2F82_4957));
        c.burst_shot(&mut h, 2, &rm, [10.0, 0.0, 0.0], 1000);
        assert!(h.bullet_calls.is_empty());
        assert_eq!(c.burst_counts.submitted, 0);
        assert!(!c.tracks.contains_key(&2));
        h.gun_ok = None;
        assert!(CombatSync::bullet_weapon(&mut h, 0x2F82_4957));
    }

    #[test]
    fn hold_dead_needs_every_condition() {
        let mut h = Mock::new();
        h.add_ped(200, [0.0; 3], 0);
        h.peds.get_mut(&200).unwrap().dead = true;
        let mut rm = player_remote(200);
        rm.dead = true;
        let mut c = CombatSync::new();
        assert!(c.hold_dead(&mut h, 2, &rm));
        c.cfg.death_sync = false;
        assert!(!c.hold_dead(&mut h, 2, &rm));
        c.cfg.death_sync = true;
        assert!(!c.hold_dead(&mut h, K_MIRROR_ID, &rm));
        let mut npc = rm.clone();
        npc.kind = ENTITY_PED;
        assert!(!c.hold_dead(&mut h, 2, &npc));
        let mut unspawned = rm.clone();
        unspawned.spawned = false;
        assert!(!c.hold_dead(&mut h, 2, &unspawned));
        let mut no_health = rm.clone();
        no_health.have_health = false;
        assert!(!c.hold_dead(&mut h, 2, &no_health));
        let mut alive = rm.clone();
        alive.dead = false;
        assert!(!c.hold_dead(&mut h, 2, &alive));
        h.peds.get_mut(&200).unwrap().health = 100;
        h.peds.get_mut(&200).unwrap().dead = false;
        assert!(!c.hold_dead(&mut h, 2, &rm));
    }
}

